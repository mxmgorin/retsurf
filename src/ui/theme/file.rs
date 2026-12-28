//! Theme files: the built-ins from `resources/themes` and the user's
//! `themes/<id>.toml` in the data dir, which shadow a built-in of the same id.
//!
//! A file holds `[meta]`, `[style]` and `[schemes.<id>]`, its color schemes in
//! the order it writes them. A scheme sets color roles, with `brand` and `wheel`
//! subtables, and `palette`, named colors its roles refer to as `$name`.
//!
//! `base` at the top names the theme a file starts from: its style and its
//! schemes, a scheme of the same id merged under the file's own key by key.
//! `[style] base` takes the style alone. A scheme's `base` names the scheme it
//! starts from, in the same theme or as `theme/scheme`. A base equal to the
//! file's own id means the built-in. Chains merge before refs resolve, so a
//! scheme that changes a `palette` entry recolors every role its base points at
//! it. The style chain ends in the built-in `modern`, which sets every style key;
//! a color role nobody sets is derived (see [`super::palette`]).
//!
//! Loading never fails: a broken file falls back to its base, the built-in or
//! [`DEFAULT`], and every problem comes back as a diagnostic line.

use super::color;
use super::palette::{self, Given, Palette};
use super::style::{
    Cursor, Font, Frames, Icons, Logo, Named, PageIconStyle, Selection, Shadows, Style, Switch,
};
use crate::config;
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The theme a missing or unusable one falls back to, and its first scheme.
pub const DEFAULT: &str = "modern";
pub const DEFAULT_SCHEME: &str = "night";
/// The built-in every style chain ends in.
const ROOT_STYLE: &str = "modern";

const DIR: &str = "themes";
const EXTENSION: &str = "toml";

/// Bases followed before a chain counts as circular.
const MAX_DEPTH: usize = 8;

/// A theme compiled into the binary.
struct BuiltIn {
    id: &'static str,
    source: &'static str,
}

macro_rules! built_in {
    ($id:literal) => {
        BuiltIn {
            id: $id,
            source: include_str!(concat!("../../../resources/themes/", $id, ".toml")),
        }
    };
}

/// The built-ins, in the order [`list`] gives them.
const BUILT_INS: &[BuiltIn] = &[built_in!("modern"), built_in!("retro")];

/// A loaded theme and what was wrong with its files.
pub struct Loaded {
    pub style: Style,
    pub palette: Palette,
    pub problems: Vec<String>,
}

/// `theme`'s style in its `scheme`'s colors: the theme's first scheme when it has
/// no such one, [`DEFAULT`] when the theme is missing or unusable.
pub fn load(theme: &str, scheme: &str) -> Loaded {
    Loader::default().load(theme, scheme)
}

/// Every theme with a color scheme as `(label, id)`: the built-ins, then the
/// user's by id. Reads the theme folder.
pub fn list() -> Vec<(String, String)> {
    names().clear();
    let mut ids: Vec<String> = BUILT_INS.iter().map(|b| b.id.to_string()).collect();
    ids.extend(user_ids().into_iter().filter(|id| builtin(id).is_none()));
    ids.into_iter()
        .filter(|id| exists(id))
        .map(|id| (label(&id), id))
        .collect()
}

/// `theme`'s color schemes as `(label, id)`, in its file's order.
pub fn schemes(theme: &str) -> Vec<(String, String)> {
    let schemes = Loader::default().schemes(theme, true, 0);
    schemes
        .into_iter()
        .map(|(id, scheme)| (scheme.name.unwrap_or_else(|| id.clone()), id))
        .collect()
}

/// Whether `theme` names a theme with a color scheme.
pub fn exists(theme: &str) -> bool {
    first_scheme(theme).is_some()
}

/// The id of `theme`'s first color scheme.
pub fn first_scheme(theme: &str) -> Option<String> {
    let schemes = Loader::default().schemes(theme, true, 0);
    schemes.into_iter().next().map(|(id, _)| id)
}

/// Whether `theme` has the color scheme `scheme`.
pub fn has_scheme(theme: &str, scheme: &str) -> bool {
    let schemes = Loader::default().schemes(theme, true, 0);
    schemes.iter().any(|(id, _)| id == scheme)
}

/// How `theme` reads in a row: its `[meta] name`, the built-in's when the file
/// adds to the built-in of its id, else the id itself.
pub fn label(theme: &str) -> String {
    let key = (theme.to_string(), String::new());
    if let Some(name) = names().get(&key) {
        return name.clone();
    }
    let name = Loader::default().label(theme);
    names().insert(key, name.clone());
    name
}

/// How `theme`'s color scheme `scheme` reads in a row: its `name`, else the id.
pub fn scheme_label(theme: &str, scheme: &str) -> String {
    let key = (theme.to_string(), scheme.to_string());
    if let Some(name) = names().get(&key) {
        return name.clone();
    }
    let name = schemes(theme)
        .into_iter()
        .find(|(_, id)| id == scheme)
        .map_or_else(|| scheme.to_string(), |(name, _)| name);
    names().insert(key, name.clone());
    name
}

/// Labels read so far by theme and scheme, so asking again reads no file;
/// [`list`] forgets them.
fn names() -> MutexGuard<'static, BTreeMap<(String, String), String>> {
    static NAMES: Mutex<BTreeMap<(String, String), String>> = Mutex::new(BTreeMap::new());
    NAMES.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `path`'s problems as a theme file, every scheme resolved against the themes
/// it names.
pub fn check(path: &std::path::Path) -> Result<Vec<String>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let id = path
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("{}: not a theme file name", path.display()))?;
    let mut loader = Loader::default();
    let name = path.display().to_string();
    loader.overrides.insert(id.to_string(), (name, text));
    let schemes = loader.schemes(id, true, 0);
    if schemes.is_empty() {
        loader.theme(id, "");
    }
    for (scheme, _) in schemes {
        loader.theme(id, &scheme);
    }
    Ok(unique(loader.problems))
}

/// `problems` without repeats, in order: a scheme resolved twice is checked twice.
fn unique(mut problems: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    problems.retain(|p| seen.insert(p.clone()));
    problems
}

fn builtin(id: &str) -> Option<&'static BuiltIn> {
    BUILT_INS.iter().find(|b| b.id == id)
}

fn user_path(id: &str) -> String {
    format!("{}{DIR}/{id}.{EXTENSION}", config::data_dir())
}

/// The `.toml` stems in the theme folder, sorted.
fn user_ids() -> Vec<String> {
    let dir = format!("{}{DIR}", config::data_dir());
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut ids: Vec<String> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXTENSION))
        .filter_map(|p| p.file_stem()?.to_str().map(str::to_string))
        .collect();
    ids.sort();
    ids
}

/// One parsed theme file.
struct File {
    /// The file as messages name it.
    name: String,
    table: toml::Table,
    /// Its scheme ids in the order it writes them.
    order: Vec<String>,
}

impl File {
    fn parse(name: String, text: &str) -> Result<Self, String> {
        let table = text
            .parse::<toml::Table>()
            .map_err(|e| format!("{name}: {}", e.to_string().trim_end()))?;
        Ok(Self {
            name,
            table,
            order: scheme_order(text),
        })
    }

    /// The base `section` starts from: its own `base`, else the file's; the
    /// file's alone without a section.
    fn base(&self, section: Option<&str>) -> Option<String> {
        let own = section.and_then(|s| self.table.get(s)?.get("base"));
        own.or_else(|| self.table.get("base"))
            .and_then(|b| b.as_str())
            .map(str::to_string)
    }

    fn section(&self, section: &str) -> Option<&toml::Table> {
        self.table.get(section).and_then(|s| s.as_table())
    }
}

/// The keys of `[schemes]` in the order `text` writes them: TOML tables keep
/// no order of their own.
fn scheme_order(text: &str) -> Vec<String> {
    let Ok(doc) = toml::de::DeTable::parse(text) else {
        return Vec::new();
    };
    let schemes = doc
        .get_ref()
        .iter()
        .find(|(key, _)| key.get_ref().as_ref() == "schemes");
    let Some(toml::de::DeValue::Table(table)) = schemes.map(|(_, v)| v.get_ref()) else {
        return Vec::new();
    };
    let mut keys: Vec<(usize, String)> = table
        .iter()
        .map(|(key, _)| (key.span().start, key.get_ref().to_string()))
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, key)| key).collect()
}

/// A color scheme as merged so far: its label, its base, its roles by key with
/// `brand.x` and `wheel.x` flattened, and its named colors.
#[derive(Clone, Default)]
struct Scheme {
    name: Option<String>,
    base: Option<String>,
    roles: BTreeMap<String, toml::Value>,
    palette: BTreeMap<String, toml::Value>,
}

impl Scheme {
    /// `over`'s entries laid over this one's.
    fn merge(&mut self, over: Scheme) {
        self.name = over.name.or(self.name.take());
        self.base = over.base.or(self.base.take());
        self.roles.extend(over.roles);
        self.palette.extend(over.palette);
    }
}

const TOP_KEYS: &[&str] = &["base", "format", "meta", "style", "schemes"];
const META_KEYS: &[&str] = &[
    "name",
    "author",
    "license",
    "description",
    "version",
    "upstream",
];
const STYLE_KEYS: &[&str] = &[
    "base",
    "font",
    "icons",
    "corners",
    "frames",
    "shadows",
    "selection",
    "switch",
    "logo",
    "cursor",
    "page_icons",
    "drawer_opacity",
];
/// A scheme's keys besides its color roles.
const SCHEME_KEYS: &[&str] = &["name", "base", "light", "palette", "brand", "wheel"];
/// The newest `format` this build reads.
const FORMAT: i64 = 1;

struct Loader {
    problems: Vec<String>,
    /// User files read before the theme folder: id to name and text.
    overrides: BTreeMap<String, (String, String)>,
    /// Whether the theme folder is read at all.
    disk: bool,
    /// Files parsed so far, by id and whether the user's came first.
    files: HashMap<(String, bool), Option<Rc<File>>>,
}

impl Default for Loader {
    fn default() -> Self {
        Self {
            problems: Vec::new(),
            overrides: BTreeMap::new(),
            disk: true,
            files: HashMap::new(),
        }
    }
}

impl Loader {
    fn load(mut self, theme: &str, scheme: &str) -> Loaded {
        let loaded = self.theme(theme, scheme).or_else(|| {
            self.note(format!("using {DEFAULT}"));
            self.theme(DEFAULT, DEFAULT_SCHEME)
        });
        let (style, palette) = loaded.expect("the default built-in is a complete theme");
        Loaded {
            style,
            palette,
            problems: unique(self.problems),
        }
    }

    fn note(&mut self, problem: String) {
        self.problems.push(problem);
    }

    /// `id`'s file: the user's first when `user_first`, then the built-in.
    fn file(&mut self, id: &str, user_first: bool) -> Option<Rc<File>> {
        let key = (id.to_string(), user_first);
        if let Some(file) = self.files.get(&key) {
            return file.clone();
        }
        let file = self.read(id, user_first).map(Rc::new);
        self.files.insert(key, file.clone());
        file
    }

    fn read(&mut self, id: &str, user_first: bool) -> Option<File> {
        // An id names a file in the folder, never a path out of it.
        if id.is_empty() || id.contains(['/', '\\']) {
            self.note(format!("theme id `{id}` is not a file name"));
            return None;
        }
        let user = match (self.overrides.get(id), user_first && self.disk) {
            _ if !user_first => None,
            (Some(file), _) => Some(file.clone()),
            (None, true) => std::fs::read_to_string(user_path(id))
                .ok()
                .map(|text| (format!("{DIR}/{id}.{EXTENSION}"), text)),
            (None, false) => None,
        };
        if let Some((name, text)) = user {
            match File::parse(name, &text) {
                Ok(file) => return Some(self.validated(file)),
                Err(e) => self.note(e),
            }
        }
        let b = builtin(id)?;
        let name = format!("built-in {}", b.id);
        Some(File::parse(name, b.source).unwrap_or_else(|e| panic!("built-in theme parses: {e}")))
    }

    /// `file`, its unknown keys and unreadable sections noted.
    fn validated(&mut self, file: File) -> File {
        for (key, value) in &file.table {
            if !TOP_KEYS.contains(&key.as_str()) {
                self.unknown(&file.name, key, TOP_KEYS.iter().copied());
            } else if key != "base" && key != "format" && !value.is_table() {
                self.note(format!("{}: {key}: not a table", file.name));
            }
        }
        if let Some(format) = file.table.get("format").and_then(|f| f.as_integer())
            && format > FORMAT
        {
            self.note(format!(
                "{}: format {format} is newer than this build reads ({FORMAT})",
                file.name
            ));
        }
        if let Some(meta) = file.section("meta") {
            for key in meta.keys() {
                if !META_KEYS.contains(&key.as_str()) {
                    let at = format!("{}: meta", file.name);
                    self.unknown(&at, key, META_KEYS.iter().copied());
                }
            }
        }
        file
    }

    fn unknown<'a>(&mut self, at: &str, key: &str, known: impl Iterator<Item = &'a str>) {
        let hint = known
            .filter(|k| edit_distance(k, key) <= SUGGEST_DISTANCE)
            .min_by_key(|k| edit_distance(k, key));
        self.note(match hint {
            Some(hint) => format!("{at}.{key}: unknown key; did you mean `{hint}`?"),
            None => format!("{at}.{key}: unknown key"),
        });
    }

    /// How `theme` reads in a row; see [`label`].
    fn label(&mut self, theme: &str) -> String {
        let name = |file: &File| {
            let name = file.table.get("meta")?.get("name")?.as_str()?;
            Some(name.to_string())
        };
        self.file(theme, true)
            .and_then(|file| match name(&file) {
                Some(own) => Some(own),
                None if file.base(None).as_deref() == Some(theme) => {
                    self.file(theme, false).and_then(|b| name(&b))
                }
                None => None,
            })
            .unwrap_or_else(|| theme.to_string())
    }

    /// `id`'s file at chain depth `depth`, unless the chain has gone too deep.
    fn deeper(&mut self, id: &str, user_first: bool, depth: usize) -> Option<Rc<File>> {
        if depth > MAX_DEPTH {
            self.note(format!("base `{id}`: chain too deep or circular"));
            return None;
        }
        let file = self.file(id, user_first);
        if file.is_none() {
            self.note(format!("base `{id}`: no such theme"));
        }
        file
    }

    /// `section`'s base in `file` as `(id, user_first)`, or `None` at the chain's
    /// end; a base of the file's own `id` is the built-in.
    fn base_of(file: &File, id: &str, section: Option<&str>) -> Option<(String, bool)> {
        let base = file.base(section)?;
        let user_first = base != id;
        Some((base, user_first))
    }

    /// `id`'s style keys, its bases' merged under its own.
    fn style_chain(&mut self, id: &str, user_first: bool, depth: usize) -> toml::Table {
        let Some(file) = self.deeper(id, user_first, depth) else {
            return toml::Table::new();
        };
        let mut table = match Self::base_of(&file, id, Some("style")) {
            Some((base, user)) => self.style_chain(&base, user, depth + 1),
            None => toml::Table::new(),
        };
        for (key, value) in file.section("style").into_iter().flatten() {
            if key == "base" {
                continue;
            }
            if !STYLE_KEYS.contains(&key.as_str()) {
                let at = format!("{}: style", file.name);
                self.unknown(&at, key, STYLE_KEYS.iter().copied());
                continue;
            }
            match Draft::default().set(key, value) {
                Ok(()) => {
                    table.insert(key.clone(), value.clone());
                }
                Err(e) => self.note(format!("{}: style.{key}: {e}", file.name)),
            }
        }
        table
    }

    /// `id`'s color schemes in order: its base's, then its own, a scheme of the
    /// same id merged over the base's.
    fn schemes(&mut self, id: &str, user_first: bool, depth: usize) -> Vec<(String, Scheme)> {
        let Some(file) = self.deeper(id, user_first, depth) else {
            return Vec::new();
        };
        let mut list = match Self::base_of(&file, id, None) {
            Some((base, user)) => self.schemes(&base, user, depth + 1),
            None => Vec::new(),
        };
        for scheme_id in &file.order {
            let entries = file.section("schemes").and_then(|s| s.get(scheme_id));
            let Some(entries) = entries.and_then(|e| e.as_table()) else {
                self.note(format!("{}: schemes.{scheme_id}: not a table", file.name));
                continue;
            };
            let scheme = self.scheme_entries(&file.name, scheme_id, entries);
            match list.iter_mut().find(|(known, _)| known == scheme_id) {
                Some((_, known)) => known.merge(scheme),
                None => list.push((scheme_id.clone(), scheme)),
            }
        }
        list
    }

    /// The scheme `entries` write, each entry that cannot be read noted.
    fn scheme_entries(&mut self, file: &str, id: &str, entries: &toml::Table) -> Scheme {
        let at = format!("{file}: schemes.{id}");
        let mut scheme = Scheme::default();
        for (key, value) in entries {
            match (key.as_str(), value) {
                ("name", toml::Value::String(name)) => scheme.name = Some(name.clone()),
                ("base", toml::Value::String(base)) => scheme.base = Some(base.clone()),
                ("light", toml::Value::Boolean(_)) => {
                    scheme.roles.insert(key.clone(), value.clone());
                }
                (sub @ ("brand" | "wheel"), toml::Value::Table(entries)) => {
                    for (entry, value) in entries {
                        let full = format!("{sub}.{entry}");
                        self.role(&at, &full, value, &mut scheme.roles);
                    }
                }
                ("palette", toml::Value::Table(named)) => {
                    for (name, value) in named {
                        match value.as_str().and_then(color::parse_hex) {
                            Some(_) => {
                                scheme.palette.insert(name.clone(), value.clone());
                            }
                            None => self.note(format!("{at}.palette.{name}: not a color")),
                        }
                    }
                }
                (key, _) if SCHEME_KEYS.contains(&key) => {
                    self.note(format!("{at}.{key}: not what the key takes"));
                }
                _ => self.role(&at, key, value, &mut scheme.roles),
            }
        }
        scheme
    }

    /// Note `value` for the role `key` into `roles`, unless it cannot be one.
    fn role(
        &mut self,
        at: &str,
        key: &str,
        value: &toml::Value,
        roles: &mut BTreeMap<String, toml::Value>,
    ) {
        let ok = match key {
            "brand.sun_drop" => number(value).is_some(),
            _ if !palette::is_role(key) => {
                let known = palette::role_keys()
                    .chain(["brand.sun_drop"])
                    .chain(SCHEME_KEYS.iter().copied());
                self.unknown(at, key, known);
                return;
            }
            _ => match value.as_str() {
                Some(text) if text.starts_with('$') => true,
                Some(text) => color::parse_hex(text).is_some(),
                None => false,
            },
        };
        match ok {
            true => {
                roles.insert(key.to_string(), value.clone());
            }
            false => self.note(format!("{at}.{key}: not a color")),
        }
    }

    /// `theme`'s scheme `id` with the chain of its bases merged under it.
    fn scheme(&mut self, theme: &str, id: &str, depth: usize) -> Option<Scheme> {
        if depth > MAX_DEPTH {
            self.note(format!("scheme `{theme}/{id}`: chain too deep or circular"));
            return None;
        }
        let schemes = self.schemes(theme, true, 0);
        let Some((_, own)) = schemes.into_iter().find(|(known, _)| known == id) else {
            self.note(format!("scheme `{theme}/{id}`: no such scheme"));
            return None;
        };
        let Some(base) = own.base.clone() else {
            return Some(own);
        };
        let (base_theme, base_id) = match base.split_once('/') {
            Some((t, s)) => (t.to_string(), s.to_string()),
            None => (theme.to_string(), base),
        };
        let mut merged = self
            .scheme(&base_theme, &base_id, depth + 1)
            .unwrap_or_default();
        merged.merge(own);
        Some(merged)
    }

    /// The colors `scheme` gives, refs resolved against its `palette`; problems
    /// are noted `at` it.
    fn given(&mut self, at: &str, scheme: Scheme) -> Given {
        let mut given = Given::default();
        for (key, value) in scheme.roles {
            match key.as_str() {
                "light" => given.light = value.as_bool(),
                "brand.sun_drop" => given.sun_drop = number(&value),
                _ => {
                    let text = value.as_str().unwrap_or_default();
                    let hex = match text.strip_prefix('$') {
                        Some(name) => match scheme.palette.get(name).and_then(|v| v.as_str()) {
                            Some(hex) => hex.to_string(),
                            None => {
                                self.note(format!("{at}: {key}: no palette entry `{name}`"));
                                continue;
                            }
                        },
                        None => text.to_string(),
                    };
                    if let Some(c) = color::parse_hex(&hex) {
                        given.colors.insert(key, c);
                    }
                }
            }
        }
        given
    }

    /// `theme`'s style in its color scheme `scheme`, or its first when it has no
    /// such one; `None` when there is no such theme or the scheme sets no colors.
    fn theme(&mut self, theme: &str, scheme: &str) -> Option<(Style, Palette)> {
        if self.file(theme, true).is_none() {
            self.note(format!("theme `{theme}`: no such theme"));
            return None;
        }
        let schemes = self.schemes(theme, true, 0);
        let Some((first, _)) = schemes.first() else {
            self.note(format!("theme `{theme}`: no color schemes"));
            return None;
        };
        let id = match schemes.iter().any(|(known, _)| known == scheme) {
            true => scheme.to_string(),
            false => {
                let first = first.clone();
                self.note(format!(
                    "theme `{theme}`: no scheme `{scheme}`; using {first}"
                ));
                first
            }
        };
        let at = format!("theme {theme}, scheme {id}");
        let resolved = self.scheme(theme, &id, 0)?;
        let given = self.given(&at, resolved);
        if !given.complete() {
            let required = palette::REQUIRED.join(", ");
            self.note(format!("{at}: sets no colors ({required})"));
            return None;
        }
        let (palette, warnings) = palette::resolve(&given);
        self.problems
            .extend(warnings.into_iter().map(|w| format!("{at}: {w}")));
        let mut table = self.style_chain(ROOT_STYLE, false, 0);
        table.extend(self.style_chain(theme, true, 0));
        let mut draft = Draft::default();
        for (key, value) in &table {
            draft
                .set(key, value)
                .unwrap_or_else(|e| unreachable!("style chains keep only valid values: {e}"));
        }
        let style = draft
            .finish()
            .expect("the built-in modern sets every style key");
        Some((style, palette))
    }
}

/// Key names this close to a known one are suggested in its place.
const SUGGEST_DISTANCE: usize = 2;

/// The Levenshtein distance between `a` and `b`.
fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cost = usize::from(ca != *cb);
            let next = (row[j + 1] + 1).min(row[j] + 1).min(prev + cost);
            prev = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// A style being read from a chain: each field once a file sets it.
#[derive(Default)]
struct Draft {
    font: Option<Font>,
    icons: Option<Icons>,
    corners: Option<f32>,
    frames: Option<Frames>,
    shadows: Option<Shadows>,
    selection: Option<Selection>,
    switch: Option<Switch>,
    logo: Option<Logo>,
    cursor: Option<Cursor>,
    page_icons: Option<PageIconStyle>,
    drawer_opacity: Option<f32>,
}

impl Draft {
    /// Set the field `key` from `value`; the error names what it accepts.
    fn set(&mut self, key: &str, value: &toml::Value) -> Result<(), String> {
        match key {
            "font" => self.font = Some(pick(value)?),
            "icons" => self.icons = Some(pick(value)?),
            "corners" => self.corners = Some(share(value)?),
            "frames" => self.frames = Some(pick(value)?),
            "shadows" => self.shadows = Some(pick(value)?),
            "selection" => self.selection = Some(pick(value)?),
            "logo" => self.logo = Some(pick(value)?),
            "cursor" => self.cursor = Some(pick(value)?),
            "page_icons" => self.page_icons = Some(pick(value)?),
            "drawer_opacity" => self.drawer_opacity = Some(share(value)?),
            "switch" => self.switch = Some(switch(value)?),
            _ => return Err("unknown key".to_string()),
        }
        Ok(())
    }

    /// The style, once every field is set.
    fn finish(self) -> Option<Style> {
        Some(Style {
            font: self.font?,
            icons: self.icons?,
            corners: self.corners?,
            frames: self.frames?,
            shadows: self.shadows?,
            selection: self.selection?,
            switch: self.switch?,
            logo: self.logo?,
            cursor: self.cursor?,
            page_icons: self.page_icons?,
            drawer_opacity: self.drawer_opacity?,
        })
    }
}

/// The variant `value` names.
fn pick<T: Named>(value: &toml::Value) -> Result<T, String> {
    let text = value.as_str().unwrap_or_default();
    T::NAMES
        .iter()
        .find(|(name, _)| *name == text)
        .map(|(_, v)| *v)
        .ok_or_else(|| {
            let names: Vec<&str> = T::NAMES.iter().map(|(n, _)| *n).collect();
            format!("expected one of {}", names.join(", "))
        })
}

/// `value` as a share from zero to one.
fn share(value: &toml::Value) -> Result<f32, String> {
    const EXPECTED: &str = "expected a number from 0 to 1";
    let v = number(value).ok_or(EXPECTED)?;
    match (0.0..=1.0).contains(&v) {
        true => Ok(v),
        false => Err(EXPECTED.to_string()),
    }
}

/// `value` as a number, written with or without a fraction.
fn number(value: &toml::Value) -> Option<f32> {
    value
        .as_float()
        .or(value.as_integer().map(|i| i as f64))
        .map(|f| f as f32)
}

/// `value` as a switch: `"toggle"`, or text marks `[on, off]`.
fn switch(value: &toml::Value) -> Result<Switch, String> {
    const EXPECTED: &str = "expected \"toggle\" or [on, off] marks";
    match value {
        toml::Value::String(s) if s == "toggle" => Ok(Switch::Toggle),
        toml::Value::Array(marks) => match marks.as_slice() {
            [toml::Value::String(on), toml::Value::String(off)] => Ok(Switch::Marks {
                on: Cow::Owned(on.clone()),
                off: Cow::Owned(off.clone()),
            }),
            _ => Err(EXPECTED.to_string()),
        },
        _ => Err(EXPECTED.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_sdl2::egui::Color32;

    /// A loader with `files` as the whole theme folder.
    fn loader(files: &[(&str, &str)]) -> Loader {
        let mut loader = Loader {
            disk: false,
            ..Loader::default()
        };
        for (id, text) in files {
            let name = format!("{DIR}/{id}.{EXTENSION}");
            loader
                .overrides
                .insert(id.to_string(), (name, text.to_string()));
        }
        loader
    }

    fn load_with(files: &[(&str, &str)], theme: &str, scheme: &str) -> Loaded {
        loader(files).load(theme, scheme)
    }

    fn built_in(theme: &str, scheme: &str) -> Loaded {
        load_with(&[], theme, scheme)
    }

    fn scheme_ids(files: &[(&str, &str)], theme: &str) -> Vec<String> {
        let schemes = loader(files).schemes(theme, true, 0);
        schemes.into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn built_ins_load_without_problems() {
        for b in BUILT_INS {
            for scheme in scheme_ids(&[], b.id) {
                let loaded = built_in(b.id, &scheme);
                assert_eq!(loaded.problems, Vec::<String>::new(), "{}/{scheme}", b.id);
            }
        }
    }

    #[test]
    fn schemes_keep_the_files_order() {
        let modern = ["night", "dusk", "oled", "sand", "woodgrain"];
        assert_eq!(scheme_ids(&[], "modern"), modern);
        let retro = ["surf", "amber", "dos", "shell", "dmg"];
        assert_eq!(scheme_ids(&[], "retro"), retro);
        assert_eq!(scheme_ids(&[], DEFAULT)[0], DEFAULT_SCHEME);
    }

    #[test]
    fn modern_sets_every_style_key() {
        let mut draft = Draft::default();
        for (key, value) in Loader::default().style_chain(ROOT_STYLE, false, 0) {
            draft.set(&key, &value).expect("modern's values are valid");
        }
        assert!(draft.finish().is_some());
    }

    #[test]
    fn three_colors_make_a_theme() {
        let file = r##"
            [schemes.gruvbox]
            background = "#282828"
            text = "#ebdbb2"
            accent = "#fe8019"
        "##;
        let loaded = load_with(&[("gruvbox", file)], "gruvbox", "gruvbox");
        assert_eq!(loaded.problems, Vec::<String>::new());
        assert_eq!(
            loaded.palette.background,
            Color32::from_rgb(0x28, 0x28, 0x28)
        );
        assert!(!loaded.palette.light);
        assert_eq!(loaded.style, built_in("modern", "dusk").style);
    }

    #[test]
    fn a_file_of_a_built_ins_id_adds_to_it() {
        let file = r##"
            base = "retro"
            [schemes.amber]
            accent = "#ff5555"
            [schemes.gruvbox]
            background = "#282828"
            text = "#ebdbb2"
            accent = "#fe8019"
        "##;
        let files = [("retro", file)];
        assert_eq!(
            scheme_ids(&files, "retro"),
            ["surf", "amber", "dos", "shell", "dmg", "gruvbox"]
        );
        let loaded = load_with(&files, "retro", "amber");
        assert_eq!(loaded.problems, Vec::<String>::new());
        assert_eq!(loaded.palette.accent, Color32::from_rgb(0xff, 0x55, 0x55));
        assert_eq!(
            loaded.palette.panel,
            built_in("retro", "amber").palette.panel
        );
    }

    #[test]
    fn an_addition_to_a_built_in_keeps_its_name() {
        assert_eq!(
            loader(&[("retro", "base = \"retro\"")]).label("retro"),
            "Retro"
        );
        let named = "base = \"retro\"\n[meta]\nname = \"Mine\"";
        assert_eq!(loader(&[("retro", named)]).label("retro"), "Mine");
        assert_eq!(
            loader(&[("soft", "base = \"retro\"")]).label("soft"),
            "soft"
        );
    }

    #[test]
    fn a_style_variant_keeps_its_bases_schemes() {
        let file = r##"
            base = "retro"
            [style]
            corners = 0.5
        "##;
        let files = [("soft", file)];
        assert_eq!(
            scheme_ids(&files, "soft"),
            ["surf", "amber", "dos", "shell", "dmg"]
        );
        let loaded = load_with(&files, "soft", "shell");
        assert_eq!(loaded.style.corners, 0.5);
        assert_eq!(loaded.style.font, Font::Vga);
        assert_eq!(loaded.palette, built_in("retro", "shell").palette);
    }

    #[test]
    fn a_scheme_starts_from_another_themes() {
        let file = r##"
            [style]
            base = "retro"
            [schemes.dusk]
            base = "modern/dusk"
        "##;
        let loaded = load_with(&[("retro-dusk", file)], "retro-dusk", "dusk");
        assert_eq!(loaded.problems, Vec::<String>::new());
        assert_eq!(loaded.style, built_in("retro", "dos").style);
        assert_eq!(loaded.palette, built_in("modern", "dusk").palette);
    }

    #[test]
    fn a_schemes_palette_recolors_its_bases_refs() {
        let file = r##"
            [schemes.cyan]
            base = "retro/amber"
            palette = { glow = "#00ffff" }
        "##;
        let loaded = load_with(&[("cyan", file)], "cyan", "cyan");
        let amber = built_in("retro", "amber").palette;
        assert_eq!(loaded.palette.text, Color32::from_rgb(0x00, 0xff, 0xff));
        assert_eq!(loaded.palette.background, amber.background);
    }

    #[test]
    fn a_misspelled_key_gets_a_suggestion() {
        let file = r##"
            [schemes.typo]
            base = "modern/dusk"
            acent = "#ffffff"
        "##;
        let loaded = load_with(&[("typo", file)], "typo", "typo");
        assert!(
            loaded
                .problems
                .iter()
                .any(|p| p.contains("did you mean `accent`"))
        );
    }

    #[test]
    fn a_bad_value_keeps_the_bases() {
        let file = r##"
            base = "retro"
            [style]
            corners = 2
            [schemes.amber]
            accent = "teal"
        "##;
        let loaded = load_with(&[("bad", file)], "bad", "amber");
        let amber = built_in("retro", "amber");
        assert_eq!(loaded.palette.accent, amber.palette.accent);
        assert_eq!(loaded.style.corners, amber.style.corners);
        assert_eq!(loaded.problems.len(), 2, "{:?}", loaded.problems);
    }

    #[test]
    fn a_circular_base_falls_back() {
        let files = [("a", "base = \"b\""), ("b", "base = \"a\"")];
        let loaded = load_with(&files, "a", "x");
        assert!(loaded.problems.iter().any(|p| p.contains("circular")));
        assert_eq!(loaded.palette, built_in(DEFAULT, DEFAULT_SCHEME).palette);
    }

    #[test]
    fn a_missing_theme_falls_back() {
        let loaded = built_in("nowhere", "dusk");
        assert!(!loaded.problems.is_empty());
        assert_eq!(loaded.palette, built_in(DEFAULT, DEFAULT_SCHEME).palette);
    }

    #[test]
    fn a_missing_scheme_takes_the_first() {
        let loaded = built_in("retro", "dusk");
        assert!(
            loaded
                .problems
                .iter()
                .any(|p| p.contains("no scheme `dusk`"))
        );
        assert_eq!(loaded.palette, built_in("retro", "surf").palette);
    }

    #[test]
    fn derived_roles_stand_out_and_set_ones_are_flagged() {
        let file = r##"
            [schemes.dark]
            background = "#000000"
            text = "#3a3a3a"
            accent = "#3fb8a0"
        "##;
        let loaded = load_with(&[("dark", file)], "dark", "dark");
        let p = &loaded.palette;
        assert!(color::contrast(p.muted, p.panel) >= 3.0);
        assert!(color::contrast(p.ink, p.background) >= 4.5);
        assert!(loaded.problems.iter().any(|p| p.contains("text: contrast")));
    }

    /// Muted ink on a selected row reads over the selection in every built-in scheme.
    #[test]
    fn muted_ink_reads_on_the_selection() {
        for theme in BUILT_INS.iter().map(|built_in| built_in.id) {
            for scheme in scheme_ids(&[], theme) {
                let loaded = built_in(theme, &scheme);
                let (p, selection) = (&loaded.palette, loaded.style.selection);
                let ink = super::super::muted_on_selection(p, selection);
                let over = super::super::visuals::selection_on_panel(p, selection);
                let contrast = color::contrast(ink, over);
                assert!(contrast >= palette::CONTROL_CONTRAST, "{theme}/{scheme}");
            }
        }
    }

    #[test]
    fn each_built_in_style_has_its_cursor() {
        assert_eq!(built_in("modern", "dusk").style.cursor, Cursor::Ring);
        assert_eq!(built_in("retro", "dos").style.cursor, Cursor::Arrow);
        let file = "base = \"modern\"\n[style]\ncursor = \"arrow\"";
        let loaded = load_with(&[("mine", file)], "mine", "dusk");
        assert_eq!(loaded.style.cursor, Cursor::Arrow);
    }

    #[test]
    fn retro_draws_mono_page_icons() {
        assert_eq!(
            built_in("modern", "dusk").style.page_icons,
            PageIconStyle::Color
        );
        assert_eq!(
            built_in("retro", "dos").style.page_icons,
            PageIconStyle::Mono
        );
    }

    #[test]
    fn switch_marks_are_read() {
        let file = r##"
            base = "modern"
            [style]
            switch = ["ON", "off"]
        "##;
        let loaded = load_with(&[("marks", file)], "marks", "dusk");
        let marks = Switch::Marks {
            on: Cow::Borrowed("ON"),
            off: Cow::Borrowed("off"),
        };
        assert_eq!(loaded.style.switch, marks);
    }
}
