//! Shared chrome for the Hub and settings overlays: panel metrics, the pinned
//! frame with its close button, the section bar, the bounded section scroll.

use super::OskCaret;
use super::keys::{BUTTON_HINT_FONT, CAP_GAP, HintLine, SHOULDERS, cap_size, paint_ring_cap};
use super::mark::{self, Mark};
use super::theme::{
    ICON_SIZE, ROW_FONT, Switch, corner, frame_box, icon_fill, ink, mark_divider, mix, muted_ink,
    palette, style, text_size,
};
use egui_sdl2::egui;
use egui_sdl2::egui::AtomExt as _;

/// Shared row metrics so every overlay's list reads alike.
pub(super) const ROW_RADIUS: f32 = 6.0;
pub(super) const ROW_GAP: f32 = 4.0;
pub(super) const ROW_H: f32 = 30.0;
/// Space between actions on a line, and between lines of them.
pub(super) const ACTION_GAP: f32 = 2.0 * ROW_GAP;

/// An on/off switch's track (logical px); the knob is inset by `SWITCH_INSET`.
const SWITCH_W: f32 = 34.0;
const SWITCH_H: f32 = 18.0;
const SWITCH_INSET: f32 = 3.0;

/// Panel inner padding; the sides get more room than the top and bottom.
/// [`SIDES`] is the pair, subtracted from the screen width for row widths.
pub(super) const PAD_X: f32 = 30.0;
pub(super) const PAD_Y: f32 = 16.0;
pub(super) const SIDES: f32 = PAD_X * 2.0;

/// A section button's height.
pub(super) const SECTION_H: f32 = 28.0;

/// Group headings sit under the rows they name, in size as in weight.
const HEADING_FONT: f32 = ROW_FONT - 3.0;

/// The full-screen panel shell. `constrain(false)`: the frame fills the screen
/// exactly, so an egui "fit" shift would cancel the left padding. The close
/// button is painted outside the content flow so it can't shift it.
pub(super) fn panel(
    ctx: &egui::Context,
    id: &str,
    screen: egui::Rect,
    add_contents: impl FnOnce(&mut egui::Ui),
) -> bool {
    let mut closed = false;
    // An area's first show is an invisible sizing pass, which would leave the
    // page on screen for that frame; a painted layer needs no such pass.
    ctx.layer_painter(egui::LayerId::background())
        .rect_filled(screen, 0.0, palette().panel);
    egui::Area::new(egui::Id::unique(id))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain(false)
        // egui fades a freshly shown area in, which over a full-screen panel is
        // the page showing through it for the length of the fade.
        .fade_in(false)
        .show(ctx, |ui| {
            egui::Frame::default()
                .fill(palette().panel)
                .inner_margin(egui::Margin::symmetric(PAD_X as i8, PAD_Y as i8))
                .show(ui, |ui| {
                    ui.set_min_size(screen.size() - egui::vec2(SIDES, PAD_Y * 2.0));
                    let close_rect = egui::Rect::from_min_size(
                        egui::pos2(screen.right() - PAD_X - CLOSE_SIZE, screen.top() + PAD_Y),
                        egui::vec2(CLOSE_SIZE, CLOSE_SIZE),
                    );
                    closed =
                        close_button(ui, close_rect, egui::Id::unique((id, "close"))).clicked();
                    add_contents(ui);
                });
            frame_box(ui.painter(), screen);
        });
    closed
}

/// A selectable row: `label` left, `value` (in the accent) pushed to the
/// trailing edge — one shape, so the highlight reads identically everywhere.
pub(super) fn row(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    label: &str,
    value: &str,
) -> egui::Response {
    toned_row(ui, width, selected, label, value, Tone::Plain)
}

/// An on/off switch at the trailing edge of `row`, where a value would sit.
/// Text marks are inked as a value on a `selected` row.
pub(super) fn paint_switch(ui: &egui::Ui, row: egui::Rect, on: bool, selected: bool) {
    let right = row.right() - ui.spacing().button_padding.x;
    if let Switch::Marks { on: on_mark, off } = &style().switch {
        let (mark, color) = match on {
            true => (on_mark, palette().accent),
            false => (off, palette().dim),
        };
        ui.painter().text(
            egui::pos2(right, row.center().y),
            egui::Align2::RIGHT_CENTER,
            mark.as_ref(),
            egui::FontId::proportional(text_size(ROW_FONT)),
            ink(selected, color),
        );
        return;
    }
    let track = egui::Rect::from_min_size(
        egui::pos2(right - SWITCH_W, row.center().y - SWITCH_H / 2.0),
        egui::vec2(SWITCH_W, SWITCH_H),
    );
    let (fill, knob_fill) = if on {
        (palette().accent, palette().text)
    } else {
        (palette().hairline, palette().dim)
    };
    let painter = ui.painter();
    painter.rect_filled(track, corner(SWITCH_H / 2.0), fill);
    let r = SWITCH_H / 2.0 - SWITCH_INSET;
    let x = if on {
        track.right() - SWITCH_H / 2.0
    } else {
        track.left() + SWITCH_H / 2.0
    };
    // A fully rounded rect, not a circle: it must square along with the track.
    let knob =
        egui::Rect::from_center_size(egui::pos2(x, track.center().y), egui::vec2(r, r) * 2.0);
    painter.rect_filled(knob, r, knob_fill);
}

/// What a row wears after its value while the page has yet to load with it.
pub(super) const PENDING_ICON: &str = egui_phosphor::bold::ARROW_CLOCKWISE;

/// Paint [`PENDING_ICON`] in `row` beside the switch [`paint_switch`] puts at
/// its trailing edge.
pub(super) fn paint_pending_switch(ui: &egui::Ui, row: egui::Rect, selected: bool) {
    let right = row.right() - ui.spacing().button_padding.x - switch_width(ui) - ROW_GAP;
    ui.painter().text(
        egui::pos2(right, row.center().y),
        egui::Align2::RIGHT_CENTER,
        PENDING_ICON,
        egui::FontId::proportional(text_size(ROW_FONT)),
        ink(selected, palette().accent),
    );
}

/// The shown tab's bar: its width, and its share of the row's height.
const SHOWN_BAR_W: f32 = 3.0;
const SHOWN_BAR_SHARE: f32 = 0.6;

/// Mark `row` as the shown tab: an accent bar in the gutter before it, clear
/// of the row's own fill. The gutter must fit the bar and a row gap.
pub(super) fn paint_shown_bar(ui: &egui::Ui, row: egui::Rect) {
    let center = egui::pos2(row.left() - ROW_GAP - SHOWN_BAR_W / 2.0, row.center().y);
    let bar = egui::Rect::from_center_size(
        center,
        egui::vec2(SHOWN_BAR_W, row.height() * SHOWN_BAR_SHARE),
    );
    // A list clips to its rows' width.
    let clip = ui.clip_rect().with_min_x(bar.left());
    let radius = corner(SHOWN_BAR_W / 2.0);
    ui.painter()
        .with_clip_rect(clip)
        .rect_filled(bar, radius, palette().accent);
}

/// The width [`paint_switch`] takes at a row's trailing edge.
pub(super) fn switch_width(ui: &egui::Ui) -> f32 {
    let Switch::Marks { on, off } = &style().switch else {
        return SWITCH_W;
    };
    let font = egui::FontId::proportional(text_size(ROW_FONT));
    let width = |mark: &str| {
        ui.fonts_mut(|f| f.layout_no_wrap(mark.to_string(), font.clone(), egui::Color32::WHITE))
            .size()
            .x
    };
    width(on).max(width(off))
}

/// A [`row`] whose value gives way first, for a short label beside a value of
/// any length (a name the user chose), its label in `tone`'s colour.
pub(super) fn toned_named_row(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    label: &str,
    value: &str,
    tone: Tone,
) -> egui::Response {
    let (label, value) = toned_texts(label, value, tone, selected);
    let value = value.atom_shrink(true);
    ui.add_sized(
        [width, ROW_H],
        egui::Button::selectable(selected, (label, egui::Atom::grow(), value))
            .corner_radius(corner(ROW_RADIUS))
            .truncate(),
    )
}

/// The least of a row's width its label keeps beside a value shown whole.
const LABEL_KEEP: f32 = 1.0 / 3.0;

/// A [`marked_row`]'s dot: small beside the label's type.
const DOT_SIZE: f32 = ROW_FONT / 2.0;

/// What a [`marked_row`] shows at its trailing edge: its value, then a glyph
/// that never gives way.
#[derive(Clone, Copy, Default)]
pub(super) struct Trail<'a> {
    pub value: &'a str,
    pub after: Option<&'a str>,
    /// Width kept clear past the glyph, for an action put over the row there.
    pub room: f32,
}

/// What a [`marked_row`] shows at its leading edge: an icon, its label, and
/// with `dot` an accent dot after the label.
pub(super) struct Lead<'a> {
    pub icon: RowIcon<'a>,
    pub label: &'a str,
    /// Muted text run on from the label.
    pub rest: &'a str,
    pub dot: bool,
}

/// A row's leading icon: a glyph in the label's colour or a picture.
pub(super) enum RowIcon<'a> {
    Glyph(&'static str),
    /// An [`egui_phosphor::fill`] glyph in the accent: the row's "on" state.
    Fill(&'static str),
    Image(egui::Atom<'a>),
}

/// The custom atom a [`Mark`] is painted into.
fn mark_id() -> egui::IdSalt {
    egui::IdSalt::new("mark")
}

/// Show a row's `button` at `width` as `add_sized` would, painting `mark` into
/// its icon's column in `color`: only `atom_ui` reports that rect.
fn add_row_button(
    ui: &mut egui::Ui,
    width: f32,
    button: egui::Button<'_>,
    mark: Option<Mark>,
    color: egui::Color32,
) -> egui::WidgetAtomResponse {
    let layout = egui::Layout::centered_and_justified(ui.layout().main_dir());
    let resp = ui
        .allocate_ui_with_layout(egui::vec2(width, ROW_H), layout, |ui| button.atom_ui(ui))
        .inner;
    if let (Some(mark), Some(rect)) = (mark, resp.rect(mark_id())) {
        mark.paint(ui.painter(), rect, ROW_FONT, color);
    }
    resp
}

/// A row with `lead` at its leading edge and `trail` at its trailing one, its
/// label in `tone`'s colour. The wider of label and trail gives way, but
/// selected the trail shows whole while it leaves the label [`LABEL_KEEP`].
pub(super) fn marked_row(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    lead: Lead,
    trail: Trail,
    tone: Tone,
) -> egui::Response {
    let font = egui::FontId::proportional(text_size(ROW_FONT));
    let text_w = |text: String| {
        ui.fonts_mut(|f| f.layout_no_wrap(text, font.clone(), egui::Color32::WHITE))
            .size()
            .x
    };
    let trail_w = text_w(format!(
        "{}{}",
        trail.value,
        trail.after.unwrap_or_default()
    )) + trail.room;
    let label_w = text_w(format!("{}{}", lead.label, lead.rest)) + icon_column().x;
    let label_gives = (selected && trail_w <= width * (1.0 - LABEL_KEEP)) || label_w > trail_w;
    let value = value_text(trail.value, selected);
    let icon_id = ui.next_auto_id().with("icon");
    let mut atoms = lead_atoms(lead, tone, label_gives, icon_id, selected);
    atoms.push_right(egui::Atom::grow());
    atoms.push_right(match label_gives {
        true => value.into(),
        false => value.atom_shrink(true),
    });
    if let Some(glyph) = trail.after {
        atoms.push_right(
            egui::RichText::new(glyph)
                .color(ink(selected, palette().accent))
                .size(text_size(ROW_FONT)),
        );
    }
    if trail.room > 0.0 {
        let room = egui::vec2(trail.room, ROW_FONT);
        atoms.push_right(egui::Atom::custom(egui::IdSalt::new("room"), room));
    }
    let button = egui::Button::selectable(selected, atoms)
        .corner_radius(corner(ROW_RADIUS))
        .truncate();
    add_row_button(ui, width, button, None, tone_ink(selected, tone)).response
}

/// A field's ring while it is typed into.
const FIELD_STROKE: f32 = 2.0;
/// A field's ring otherwise.
const FIELD_LINE: f32 = 1.0;
/// The caret's width.
const CARET_W: f32 = 2.0;

/// The box a row that stands for a text field sits in: the field's fill
/// ringed in the accent while `typed` into, else thinly in the hairline.
pub(super) fn field_box(rect: egui::Rect, typed: bool) -> egui::Shape {
    let stroke = match typed {
        true => typed_ring(),
        false => egui::Stroke::new(FIELD_LINE, palette().hairline),
    };
    let radius = corner(ROW_RADIUS);
    let fill = palette().field;
    egui::epaint::RectShape::new(rect, radius, fill, stroke, egui::StrokeKind::Inside).into()
}

/// A typed field's ring alone, to put over a lit row that stands for a field.
pub(super) fn field_ring(rect: egui::Rect) -> egui::Shape {
    let radius = corner(ROW_RADIUS);
    egui::epaint::RectShape::stroke(rect, radius, typed_ring(), egui::StrokeKind::Inside).into()
}

/// The ring of a field typed into.
fn typed_ring() -> egui::Stroke {
    egui::Stroke::new(FIELD_STROKE, palette().accent)
}

/// A row being typed into: a ringed field `width` wide, any `icon` in the
/// rows' icon column, then `text` under the keyboard's `caret` and selection,
/// or `hint` while it is empty. The text slides to keep the caret in view.
pub(super) fn field_row(
    ui: &mut egui::Ui,
    width: f32,
    icon: Option<&str>,
    text: &str,
    hint: &str,
    caret: Option<OskCaret>,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, ROW_H), egui::Sense::click());
    let painter = ui.painter();
    painter.add(field_box(rect, true));
    let font = egui::FontId::proportional(text_size(ROW_FONT));
    let pad = ui.spacing().button_padding.x;
    let mut left = rect.left() + pad;
    if let Some(icon) = icon {
        let column = egui::Rect::from_center_size(
            egui::pos2(left + icon_column().x / 2.0, rect.center().y),
            icon_column(),
        );
        let color = palette().text;
        painter.text(
            column.center(),
            egui::Align2::CENTER_CENTER,
            icon,
            font.clone(),
            color,
        );
        left = column.right() + ui.spacing().icon_spacing;
    }
    let room = egui::Rect::from_x_y_ranges(left..=rect.right() - pad, rect.y_range());
    let painter = painter.with_clip_rect(room.intersect(painter.clip_rect()));
    let (shown, color) = match text.is_empty() {
        true => (hint, palette().dim),
        false => (text, palette().text),
    };
    let galley = painter.layout_no_wrap(shown.to_string(), font, color);
    let line = galley.size().y;
    let len = text.chars().count();
    let (anchor, at) = caret.map_or((len, len), |(a, c)| (a.min(len), c.min(len)));
    let x_of = |i: usize| match text.is_empty() {
        true => 0.0,
        false => galley.pos_from_cursor(egui::text::CCursor::new(i)).min.x,
    };
    let (from, to, caret_x) = (x_of(anchor.min(at)), x_of(anchor.max(at)), x_of(at));
    let slide = (caret_x + CARET_W - room.width()).max(0.0);
    let origin = egui::pos2(room.left() - slide, rect.center().y - line / 2.0);
    let rows = origin.y..=origin.y + line;
    if anchor != at {
        let marked = egui::Rect::from_x_y_ranges(origin.x + from..=origin.x + to, rows.clone());
        painter.rect_filled(marked, 0.0, ui.visuals().selection.bg_fill);
    }
    painter.galley(origin, galley, color);
    let x = origin.x + caret_x;
    let bar = egui::Rect::from_x_y_ranges(x..=x + CARET_W, rows);
    painter.rect_filled(bar, 0.0, ui.visuals().text_cursor.stroke.color);
    resp
}

/// `button` with no frame at all unless `selected`: a pointer that selects what
/// it moves onto would make a hover frame a second highlight.
pub(super) fn unframed_unless(button: egui::Button<'_>, selected: bool) -> egui::Button<'_> {
    match selected {
        true => button,
        false => button
            .fill(egui::Color32::TRANSPARENT)
            .stroke(egui::Stroke::NONE),
    }
}

/// What an action shows ahead of its label.
pub(super) enum ActionIcon {
    Glyph(&'static str),
    Mark(Mark),
}

/// A button `width` wide that acts on its whole list rather than standing for
/// an item in it: `icon`, then `label` unless empty, centred in `tone`'s colour.
pub(super) fn add_action(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    icon: ActionIcon,
    label: &str,
    tone: Tone,
) -> egui::Response {
    let color = tone_ink(selected, tone);
    let mut atoms = egui::Atoms::default();
    let mark = match icon {
        ActionIcon::Glyph(glyph) => {
            atoms.push_right(
                egui::RichText::new(glyph)
                    .color(color)
                    .size(text_size(ROW_FONT)),
            );
            None
        }
        ActionIcon::Mark(mark) => {
            atoms.push_right(egui::Atom::custom(mark_id(), mark.size(ROW_FONT)));
            Some(mark)
        }
    };
    if !label.is_empty() {
        atoms.push_right(label_text(label, tone, selected).atom_shrink(true));
    }
    // No grow atom: egui centres the atoms.
    let button = plate(selected, atoms).truncate();
    add_row_button(ui, width, button, mark, color).response
}

/// A button of `atoms` on a plate, or on the selection when `selected`.
pub(super) fn plate<'a>(selected: bool, atoms: impl egui::IntoAtoms<'a>) -> egui::Button<'a> {
    let button = egui::Button::selectable(selected, atoms).corner_radius(corner(ROW_RADIUS));
    // A plate at rest: a pad has no hover to show what can be pressed.
    match selected {
        true => button,
        false => button.fill(palette().button).stroke(egui::Stroke::NONE),
    }
}

/// Lay `count` actions side by side in equal shares of `width`, `add` drawing
/// the `i`th into the share it is given.
pub(super) fn action_bar(
    ui: &mut egui::Ui,
    width: f32,
    count: usize,
    mut add: impl FnMut(&mut egui::Ui, usize, f32),
) {
    let gaps = count.saturating_sub(1) as f32 * ACTION_GAP;
    let share = (width - gaps) / count.max(1) as f32;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = ACTION_GAP;
        for i in 0..count {
            add(ui, i, share);
        }
    });
}

/// The share of a [`stepper_row`]'s width its stepper takes: each side a
/// target a thumb can hit.
const STEPPER_SHARE: f32 = 0.5;

/// A row with `lead` at its leading edge and a stepper over its trailing
/// [`STEPPER_SHARE`], `value` centred between carets. Returns the row's response
/// and a click's step on the stepper: -1 left of the value's centre, +1 right.
pub(super) fn stepper_row(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    lead: Lead,
    value: &str,
    tone: Tone,
) -> (egui::Response, Option<i32>) {
    let id = egui::IdSalt::new("stepper");
    let stepper_w = width * STEPPER_SHARE - ui.spacing().button_padding.x;
    let icon_id = ui.next_auto_id().with("icon");
    let mut atoms = lead_atoms(lead, tone, true, icon_id, selected);
    atoms.push_right(egui::Atom::grow());
    atoms.push_right(egui::Atom::custom(id, egui::vec2(stepper_w, ROW_FONT)));
    let button = egui::Button::selectable(selected, atoms)
        .corner_radius(corner(ROW_RADIUS))
        .truncate();
    let resp = add_row_button(ui, width, button, None, tone_ink(selected, tone));
    let Some(rect) = resp.rect(id) else {
        return (resp.response, None);
    };
    let painter = ui.painter();
    let font = egui::FontId::proportional(text_size(ROW_FONT));
    let accent = ink(selected, palette().accent);
    let (left, right) = (
        egui::pos2(rect.left(), rect.center().y),
        egui::pos2(rect.right(), rect.center().y),
    );
    let before = painter.text(
        left,
        egui::Align2::LEFT_CENTER,
        egui_phosphor::bold::CARET_LEFT,
        font.clone(),
        accent,
    );
    let after = painter.text(
        right,
        egui::Align2::RIGHT_CENTER,
        egui_phosphor::bold::CARET_RIGHT,
        font,
        accent,
    );
    let room = (after.left() - before.right() - 2.0 * ui.spacing().icon_spacing).max(0.0);
    let galley = egui::WidgetText::from(value_text(value, selected)).into_galley(
        ui,
        Some(egui::TextWrapMode::Truncate),
        room,
        egui::TextStyle::Body,
    );
    painter.galley(rect.center() - galley.size() / 2.0, galley, accent);
    let step = resp
        .clicked()
        .then(|| resp.interact_pointer_pos())
        .flatten()
        .filter(|pos| pos.x >= rect.left())
        .map(|pos| if pos.x < rect.center().x { -1 } else { 1 });
    (resp.response, step)
}

/// `lead`'s icon, label and dot, its label in `tone`'s colour and, when
/// `shrink`, giving way to what follows; `icon_id` names the icon's box.
fn lead_atoms<'a>(
    lead: Lead<'a>,
    tone: Tone,
    shrink: bool,
    icon_id: egui::Id,
    selected: bool,
) -> egui::Atoms<'a> {
    // One job: the button sets a gap between atoms.
    let label: egui::WidgetText = match lead.rest {
        "" => label_text(lead.label, tone, selected).into(),
        rest => {
            let format = |color| egui::TextFormat {
                font_id: egui::FontId::proportional(text_size(ROW_FONT)),
                color,
                ..Default::default()
            };
            let mut job = egui::text::LayoutJob::default();
            job.append(lead.label, 0.0, format(tone_ink(selected, tone)));
            job.append(rest, 0.0, format(ink(selected, palette().muted)));
            job.into()
        }
    };
    let mut atoms = egui::Atoms::default();
    let column = icon_column();
    atoms.push_right(match lead.icon {
        RowIcon::Glyph(glyph) => {
            let glyph = egui::RichText::new(glyph)
                .color(tone_ink(selected, tone))
                .size(text_size(ROW_FONT));
            centered(glyph.into(), column, icon_id)
        }
        RowIcon::Fill(glyph) => {
            let glyph = icon_fill(glyph)
                .color(ink(selected, palette().accent))
                .size(text_size(ROW_FONT));
            centered(glyph.into(), column, icon_id)
        }
        RowIcon::Image(image) => centered(image, column, icon_id),
    });
    atoms.push_right(match shrink {
        true => label.atom_shrink(true),
        false => label.into(),
    });
    if lead.dot {
        let dot = icon_fill(egui_phosphor::fill::CIRCLE)
            .size(text_size(DOT_SIZE))
            .color(ink(selected, palette().accent));
        atoms.push_right(dot);
    }
    atoms
}

/// The box every row icon is centred in, so labels line up beside the widest
/// mark: that mark with a row gap's air around it.
fn icon_column() -> egui::Vec2 {
    egui::vec2(mark::column_width(ROW_FONT) + ROW_GAP, ROW_FONT)
}

/// `atom` centred in a box of `size`. The box registers as a widget, so `id`
/// must differ from its row's, which egui would otherwise hand it too.
fn centered(atom: egui::Atom<'_>, size: egui::Vec2, id: egui::Id) -> egui::Atom<'_> {
    let layout = egui::WidgetAtom::new(atom)
        .id(id)
        .min_size(size)
        .align2(egui::Align2::CENTER_CENTER);
    egui::Atom::widget(layout)
}

/// The colour of a label in `tone`.
pub(super) fn tone_color(tone: Tone) -> egui::Color32 {
    match tone {
        Tone::Plain => palette().text,
        Tone::Action => palette().accent,
        Tone::Danger => palette().warn,
        Tone::Muted => palette().disabled,
    }
}

/// The ink of a label in `tone`, on the selection when `selected`.
pub(super) fn tone_ink(selected: bool, tone: Tone) -> egui::Color32 {
    match tone {
        Tone::Muted => muted_ink(selected),
        _ => ink(selected, tone_color(tone)),
    }
}

fn toned_texts(
    label: &str,
    value: &str,
    tone: Tone,
    selected: bool,
) -> (egui::RichText, egui::RichText) {
    (
        label_text(label, tone, selected),
        value_text(value, selected),
    )
}

fn label_text(label: &str, tone: Tone, selected: bool) -> egui::RichText {
    egui::RichText::new(label)
        .color(tone_ink(selected, tone))
        .size(text_size(ROW_FONT))
}

fn value_text(value: &str, selected: bool) -> egui::RichText {
    egui::RichText::new(value)
        .color(ink(selected, palette().accent))
        .size(text_size(ROW_FONT))
}

/// How a row's label is coloured: a value to read, a verb, a verb that
/// destroys something, or a verb with nothing to act on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Tone {
    Plain,
    Action,
    Danger,
    Muted,
}

/// One entry of a [`grouped_row_list`]: a row to select, or a heading or divider
/// between them. Neither is selectable, so the index the list is given and
/// the one it reports both count rows alone.
pub(super) enum ListItem {
    Heading(String),
    Row(String, String),
    /// A row whose label is coloured by its [`Tone`].
    Toned(String, String, Tone),
    /// A row being typed into, drawn as a [`field_row`].
    Field(Field),
    /// A hairline between the rows above and below.
    Divider,
}

/// What a [`field_row`] shows.
pub(super) struct Field {
    pub icon: Option<&'static str>,
    pub text: String,
    pub hint: &'static str,
    pub caret: Option<OskCaret>,
}

/// A titled full-screen panel over one scrolling list that headings and
/// dividers break into groups, ending `bottom` above the screen's edge for a
/// keyboard there; `on_click` gets a clicked row's index. Returns whether it closed.
pub(super) fn grouped_row_list(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    items: Vec<ListItem>,
    selected: usize,
    bottom: f32,
    mut on_click: impl FnMut(usize),
) -> bool {
    let mut screen = ctx.content_rect();
    screen.max.y -= bottom;
    // A list cut shorter may have lost its highlight below the cut.
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(id));
    let inset_key = egui::Id::unique(("list_bottom", layer));
    if ctx.data(|d| d.get_temp::<f32>(inset_key)) != Some(bottom) {
        ctx.data_mut(|d| {
            d.insert_temp(inset_key, bottom);
            d.remove::<egui::Id>(centered_key(layer));
        });
    }
    let width = screen.width() - SIDES;
    panel(ctx, id, screen, |ui| {
        ui.label(
            egui::RichText::new(title)
                .color(palette().heading)
                .size(text_size(ROW_FONT))
                .strong(),
        );
        ui.add_space(ROW_GAP * 3.0);
        ui.spacing_mut().item_spacing.y = ROW_GAP;
        section_scroll(ui, screen, 0.0).show(ui, |ui| {
            let mut index = 0;
            for item in items {
                let is_selected = index == selected;
                let resp = match item {
                    ListItem::Heading(text) => {
                        heading(ui, &text);
                        continue;
                    }
                    ListItem::Divider => {
                        divider(ui, width);
                        continue;
                    }
                    ListItem::Row(label, value) => {
                        toned_row(ui, width, is_selected, &label, &value, Tone::Plain)
                    }
                    ListItem::Toned(label, value, tone) => {
                        toned_row(ui, width, is_selected, &label, &value, tone)
                    }
                    ListItem::Field(field) => {
                        let Field {
                            icon,
                            text,
                            hint,
                            caret,
                        } = field;
                        field_row(ui, width, icon, &text, hint, caret)
                    }
                };
                if is_selected {
                    center_selected(&resp);
                }
                if resp.clicked() {
                    on_click(index);
                }
                index += 1;
            }
        });
    })
}

/// A [`row`] whose label takes `tone`'s colour.
fn toned_row(
    ui: &mut egui::Ui,
    width: f32,
    selected: bool,
    label: &str,
    value: &str,
    tone: Tone,
) -> egui::Response {
    let (label, value) = toned_texts(label, value, tone, selected);
    ui.add_sized(
        [width, ROW_H],
        egui::Button::selectable(selected, (label, egui::Atom::grow(), value))
            .corner_radius(corner(ROW_RADIUS))
            .truncate(),
    )
}

/// A head over the rows that follow it, muted, cut to the list and set off
/// from the rows above.
pub(super) fn head(ui: &mut egui::Ui, head: &str) {
    ui.add_space(HEAD_LEAD);
    let text = egui::RichText::new(head.to_uppercase())
        .color(palette().dim)
        .font(head_font());
    ui.add(egui::Label::new(text).truncate());
}

/// [`head`]s draw and measure in this font.
pub(super) fn head_font() -> egui::FontId {
    egui::FontId::proportional(text_size(BUTTON_HINT_FONT))
}

/// The space a [`head`] leaves above itself.
pub(super) const HEAD_LEAD: f32 = ROW_GAP;

/// A hairline across the list, with a row gap's air on either side.
pub(super) fn divider(ui: &mut egui::Ui, width: f32) {
    ui.add_space(ROW_GAP);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, DIVIDER_LINE), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, palette().hairline);
    mark_divider(ui, rect);
    ui.add_space(ROW_GAP);
}

/// A [`divider`]'s line.
const DIVIDER_LINE: f32 = 1.0;
/// The height a [`divider`] takes, the space around its line included.
pub(super) const DIVIDER_H: f32 = ROW_GAP + DIVIDER_LINE + ROW_GAP;

/// A heading over the rows that follow it: dim and small, and indented to the
/// text of a row rather than to the panel's edge.
fn heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(ROW_GAP * 2.0);
    let indent = ui.spacing().button_padding.x;
    ui.horizontal(|ui| {
        ui.add_space(indent);
        ui.label(
            egui::RichText::new(text)
                .color(palette().dim)
                .size(text_size(HEADING_FONT))
                .strong(),
        );
    });
}

/// The room a [`section_bar`] has, and how its segments sit in it.
#[derive(Clone, Copy)]
pub(super) struct BarRoom {
    pub width: f32,
    pub layout: BarLayout,
    /// Whether ring caps of the shoulders that step the bar flank it.
    pub shoulders: bool,
}

/// How a [`section_bar`]'s segments sit in its room.
#[derive(Clone, Copy)]
pub(super) enum BarLayout {
    /// Lined up from the left.
    Left,
    /// Across the room, the segments sharing what is spare.
    Fill,
    /// Lined up, centred in the room over the page's background.
    Centered,
}

/// The room a full-screen panel's [`section_bar`] has: the screen's width
/// short of the sides and the close button.
pub(super) fn section_room(screen: egui::Rect, shoulders: bool) -> BarRoom {
    BarRoom {
        width: screen.width() - SIDES - (CLOSE_SIZE + 8.0),
        layout: BarLayout::Left,
        shoulders,
    }
}

/// Leave an action gap under a section bar.
pub(super) fn bar_gap(ui: &mut egui::Ui) {
    ui.add_space(ACTION_GAP - ui.spacing().item_spacing.y);
}

/// Leave the room a section bar takes, for a screen showing none.
pub(super) fn skip_section_bar(ui: &mut egui::Ui) {
    ui.allocate_exact_size(egui::vec2(0.0, section_bar_h(ui)), egui::Sense::hover());
}

/// A section bar's height: its buttons', or what a touch can hit.
fn section_bar_h(ui: &egui::Ui) -> f32 {
    SECTION_H.max(ui.spacing().interact_size.y)
}

/// A [`section_bar`] segment down to its icon: wider than the glyph, so each is
/// a target a thumb can hit.
const ICON_SECTION_W: f32 = 40.0;

/// A [`section_bar`] glyph's size: over its label's, so the glyph leads.
const SECTION_GLYPH: f32 = 18.0;

/// How far the shown segment's thumb sits inside the track.
const THUMB_INSET: f32 = 2.0;

/// How far the thumb's fill moves from the track's toward the text, in OKLab.
const THUMB_MIX: f32 = 0.15;

/// One button of a [`section_bar_of`].
pub(super) struct BarItem<'a> {
    pub label: &'a str,
    /// Its glyph; an item without one, or with one another item shares, keeps
    /// its label where the bar is short of room.
    pub icon: Option<&'static str>,
    /// Painted in place of the glyph.
    pub mark: Option<Mark>,
}

impl BarItem<'_> {
    fn has_glyph(&self) -> bool {
        self.icon.is_some() || self.mark.is_some()
    }
}

/// [`section_bar_of`] over `sections`, each named by `label` and shown by
/// `icon`, or by the `mark` painted in its place. Returns the clicked one.
pub(super) fn section_bar<T: Copy + PartialEq>(
    ui: &mut egui::Ui,
    room: BarRoom,
    sections: &[T],
    active: T,
    label: fn(T) -> &'static str,
    icon: fn(T) -> &'static str,
    mark: impl Fn(T) -> Option<Mark>,
) -> Option<T> {
    let items: Vec<BarItem> = sections
        .iter()
        .map(|&section| BarItem {
            label: label(section),
            icon: Some(icon(section)),
            mark: mark(section),
        })
        .collect();
    let active = sections.iter().position(|&section| section == active);
    section_bar_of(ui, room, &items, active.unwrap_or(0)).map(|at| sections[at])
}

/// The scroll a [`section_bar_of`] too long for its room runs in.
const BAR_SALT: &str = "section_bar";

/// The top section bar: one track of a segment per item (icon and label, or just
/// the icon on an inactive one where not all fit in `room`), the `active` one on
/// a thumb and scrolled into view. Returns the clicked item's index.
pub(super) fn section_bar_of(
    ui: &mut egui::Ui,
    room: BarRoom,
    items: &[BarItem],
    active: usize,
) -> Option<usize> {
    let mut clicked = None;
    // Split off its icon, so a painted one keeps the glyph's spacing.
    let spaced = |item: &BarItem| match item.has_glyph() {
        true => format!("  {}", item.label),
        false => item.label.to_string(),
    };
    let padding = ui.spacing().button_padding.x;
    let text_w = |text: String, size: f32| {
        let font = egui::FontId::proportional(text_size(size));
        ui.fonts_mut(|f| f.layout_no_wrap(text, font, egui::Color32::WHITE))
            .size()
            .x
    };
    let icon_ws: Vec<f32> = items
        .iter()
        .map(|item| match (item.mark, item.icon) {
            (Some(mark), _) => mark.size(SECTION_GLYPH).x,
            (None, Some(icon)) => text_w(icon.to_string(), SECTION_GLYPH),
            (None, None) => 0.0,
        })
        .collect();
    let label_ws: Vec<f32> = (items.iter())
        .map(|item| text_w(spaced(item), ROW_FONT))
        .collect();
    let caps = room
        .shoulders
        .then(|| SHOULDERS.map(|key| (key, cap_size(ui, key, BUTTON_HINT_FONT).x)));
    let flanks: f32 = caps.iter().flatten().map(|(_, w)| w + CAP_GAP).sum();
    let width = (room.width - flanks).max(0.0);
    let count = items.len().max(1) as f32;
    // Filling its room, a bar's icons give way down to the glyph's own button:
    // more fit unscrolled.
    let icon_least = match room.layout {
        BarLayout::Fill => (width / count).clamp(SECTION_GLYPH + 2.0 * padding, ICON_SECTION_W),
        BarLayout::Left | BarLayout::Centered => ICON_SECTION_W,
    };
    let wanted: f32 = icon_ws
        .iter()
        .zip(&label_ws)
        .map(|(icon, label)| (icon + label + 2.0 * padding).max(icon_least))
        .sum();
    let fits = wanted <= width;
    let keeps_label = |at: usize| {
        let icon = items[at].icon;
        let sharing = items
            .iter()
            .filter(|item| icon.is_some() && item.icon == icon);
        !items[at].has_glyph() || sharing.count() > 1
    };
    let labelled =
        |at: usize| !items[at].label.is_empty() && (fits || at == active || keeps_label(at));
    // The active item lit, its glyph filled in the accent; the others muted.
    let words = |text: String, on: bool| {
        let color = match on {
            true => palette().text,
            false => palette().muted,
        };
        egui::RichText::new(text)
            .color(color)
            .size(text_size(ROW_FONT))
    };
    let glyph_ink = |on: bool| match on {
        true => palette().accent,
        false => palette().muted,
    };
    let glyph = |icon: &str, on: bool| {
        let text = match on {
            true => icon_fill(icon),
            false => egui::RichText::new(icon),
        };
        text.color(glyph_ink(on)).size(text_size(SECTION_GLYPH))
    };
    let shown = ui.make_persistent_id((BAR_SALT, "active"));
    let moved = ui.ctx().data(|d| d.get_temp::<usize>(shown)) != Some(active);
    if moved {
        ui.ctx().data_mut(|d| d.insert_temp(shown, active));
    }
    let mut add_tab = |ui: &mut egui::Ui, at: usize, min_w: f32| {
        let item = &items[at];
        let on = at == active;
        let mut atoms = egui::Atoms::default();
        match (item.mark, item.icon) {
            (Some(mark), _) => {
                atoms.push_right(egui::Atom::custom(mark_id(), mark.size(SECTION_GLYPH)))
            }
            (None, Some(icon)) => atoms.push_right(glyph(icon, on)),
            (None, None) => {}
        }
        if labelled(at) {
            atoms.push_right(words(spaced(item), on));
        }
        // The thumb marks the active one; the others frame under the pointer.
        let tab = match on {
            true => egui::Button::new(atoms).frame(false),
            false => egui::Button::selectable(false, atoms),
        };
        let tab = tab
            .corner_radius(corner(ROW_RADIUS))
            .min_size(egui::vec2(min_w, SECTION_H))
            .gap(0.0)
            .atom_ui(ui);
        if let (Some(mark), Some(rect)) = (item.mark, tab.rect(mark_id())) {
            mark.paint(ui.painter(), rect, SECTION_GLYPH, glyph_ink(on));
        }
        if on && moved {
            tab.response.scroll_to_me(None);
        }
        if tab.response.clicked() {
            clicked = Some(at);
        }
    };
    let content = |at: usize| {
        let label = if labelled(at) { label_ws[at] } else { 0.0 };
        icon_ws[at] + label
    };
    let leasts: Vec<f32> = (0..items.len())
        .map(|at| {
            let least = match !fits && !keeps_label(at) && at == active {
                // As much room either side of the active label as of the
                // icons beside it.
                true => icon_least + label_ws[at],
                false => icon_least,
            };
            least.max(content(at) + 2.0 * padding)
        })
        .collect();
    let packed: f32 = leasts.iter().sum();
    let widths: Vec<f32> = match room.layout {
        BarLayout::Fill if packed < width => {
            let even = width / count;
            match leasts.iter().all(|&least| least <= even) {
                true => vec![even; items.len()],
                false => {
                    let spare = (width - packed) / count;
                    leasts.iter().map(|least| least + spare).collect()
                }
            }
        }
        BarLayout::Fill | BarLayout::Left | BarLayout::Centered => leasts,
    };
    // Each segment's span along the track, from its start.
    let spans: Vec<egui::Rangef> = widths
        .iter()
        .scan(0.0, |x, w| {
            let span = egui::Rangef::new(*x, *x + w);
            *x += w;
            Some(span)
        })
        .collect();
    let track_w: f32 = widths.iter().sum();
    let bar_h = section_bar_h(ui);
    let mut add_bar = |ui: &mut egui::Ui| {
        let (bar, _) = ui.allocate_exact_size(egui::vec2(track_w, bar_h), egui::Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(bar, corner(ROW_RADIUS), palette().button);
        if let Some(span) = spans.get(active) {
            let x = bar.left() + span.min..=bar.left() + span.max;
            let thumb = egui::Rect::from_x_y_ranges(x, bar.y_range()).shrink(THUMB_INSET);
            let fill = mix(palette().button, palette().text, THUMB_MIX);
            painter.rect_filled(thumb, corner(ROW_RADIUS - THUMB_INSET), fill);
        }
        // A button lays its content out to its ui's alignment: centred here.
        let centred =
            egui::Layout::top_down(egui::Align::Center).with_main_align(egui::Align::Center);
        for (at, span) in spans.iter().enumerate() {
            let x = bar.left() + span.min..=bar.left() + span.max;
            let rect = egui::Rect::from_x_y_ranges(x, bar.y_range());
            let child = egui::UiBuilder::new()
                .id_salt(at)
                .max_rect(rect)
                .layout(centred);
            add_tab(&mut ui.new_child(child), at, rect.width());
        }
    };
    let add_cap = |ui: &mut egui::Ui, (key, w): (&str, f32)| {
        let (slot, _) = ui.allocate_exact_size(egui::vec2(w, bar_h), egui::Sense::hover());
        let size = cap_size(ui, key, BUTTON_HINT_FONT);
        paint_ring_cap(
            ui,
            egui::Rect::from_center_size(slot.center(), size),
            key,
            BUTTON_HINT_FONT,
        );
    };
    let lead = match room.layout {
        BarLayout::Centered => (width - track_w.min(width)) / 2.0,
        BarLayout::Left | BarLayout::Fill => 0.0,
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        ui.add_space(lead);
        if let Some([prev, _]) = caps {
            add_cap(ui, prev);
            ui.add_space(CAP_GAP);
        }
        match track_w > width + EPSILON {
            true => {
                let drawn = scroll_offset(ui, BAR_SALT);
                let scroll = egui::ScrollArea::horizontal()
                    .id_salt(BAR_SALT)
                    .max_width(width)
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .show(ui, |ui| add_bar(ui));
                settle(ui, drawn, &scroll);
                let view = scroll.inner_rect;
                let fill = match room.layout {
                    BarLayout::Centered => palette().background,
                    BarLayout::Left | BarLayout::Fill => palette().panel,
                };
                if scrolls_on(&scroll, egui::Direction::RightToLeft) {
                    let band = view.with_max_x(view.left() + FADE);
                    fade_into(ui.painter(), band, egui::Direction::RightToLeft, fill);
                }
                if scrolls_on(&scroll, egui::Direction::LeftToRight) {
                    let band = view.with_min_x(view.right() - FADE);
                    fade_into(ui.painter(), band, egui::Direction::LeftToRight, fill);
                }
            }
            false => add_bar(ui),
        }
        if let Some([_, next]) = caps {
            ui.add_space(CAP_GAP);
            add_cap(ui, next);
        }
    });
    clicked
}

/// Bring the highlighted row into view on the frame the highlight moves: egui
/// re-applies a scroll request every frame it is asked, which pins the list so
/// no drag can leave that row. Keyed per overlay — two can be open at once.
pub(super) fn center_selected(resp: &egui::Response) {
    let key = centered_key(resp.layer_id);
    if resp.ctx.data(|d| d.get_temp::<egui::Id>(key)) == Some(resp.id) {
        return;
    }
    let pointed = pointed_key(resp.layer_id);
    let by_pointer = resp.ctx.data_mut(|d| {
        d.insert_temp(key, resp.id);
        let picked = d.get_temp::<egui::Id>(pointed);
        d.remove::<egui::Id>(pointed);
        picked == Some(resp.id)
    });
    // The row under the pointer is in view already.
    if !by_pointer {
        resp.scroll_to_me(Some(egui::Align::Center));
    }
}

/// Whether the pointer moved onto `area` this frame: a pointer resting over a
/// scrolling list picks nothing. Marks `row` for [`center_selected`] to leave
/// where it is once highlighted.
pub(super) fn pointer_moved_onto(area: &egui::Response, row: &egui::Response) -> bool {
    let moved =
        area.contains_pointer() && area.ctx.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
    if moved {
        let key = pointed_key(row.layer_id);
        row.ctx.data_mut(|d| d.insert_temp(key, row.id));
    }
    moved
}

/// Where [`center_selected`] remembers the row it last brought into view.
fn centered_key(layer: egui::LayerId) -> egui::Id {
    egui::Id::unique(("centered_row", layer))
}

/// Where [`pointer_moved_onto`] marks the row the pointer picked.
fn pointed_key(layer: egui::LayerId) -> egui::Id {
    egui::Id::unique(("pointed_row", layer))
}

/// A section's scroll area, capped to the room down to the screen bottom less
/// `foot`, kept for a [`footer`]: the panel's `Area` auto-sizes, so an unbounded
/// `ScrollArea` would grow past the screen and clip instead of scrolling.
pub(super) fn section_scroll(ui: &egui::Ui, screen: egui::Rect, foot: f32) -> egui::ScrollArea {
    let max_h = (screen.bottom() - PAD_Y - foot - ui.cursor().top()).max(0.0);
    egui::ScrollArea::vertical()
        .auto_shrink([false; 2])
        .max_height(max_h)
}

/// The room a panel's [`footer`] keeps under the list above it: its height as
/// last drawn, one line of hints under its gap before then.
pub(super) fn footer_room(ui: &egui::Ui, id: &str) -> f32 {
    let line =
        ui.fonts_mut(|f| f.row_height(&egui::FontId::proportional(text_size(BUTTON_HINT_FONT))));
    let measured = ui.ctx().data(|d| d.get_temp(footer_key(id)));
    measured.unwrap_or(ACTION_GAP - ROW_GAP + line) + ROW_GAP
}

/// `line` at the panel's foot under an action gap. Laid out after the list it sits
/// under, so a change of height shows on the next frame.
pub(super) fn footer(ui: &mut egui::Ui, screen: egui::Rect, id: &str, line: &HintLine) {
    let width = screen.width() - SIDES;
    let bottom = screen.bottom() - PAD_Y;
    let drawn = ui.ctx().data(|d| d.get_temp::<f32>(footer_key(id)));
    let room = footer_room(ui, id) - ROW_GAP;
    let rect = egui::Rect::from_min_max(
        egui::pos2(screen.left() + PAD_X, bottom - room),
        egui::pos2(screen.left() + PAD_X + width, bottom),
    );
    let h = ui
        .scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.add_space(ACTION_GAP - ROW_GAP);
            line.show(ui, width);
        })
        .response
        .rect
        .height();
    if drawn.is_none_or(|drawn| (drawn - h).abs() > EPSILON) {
        ui.ctx().data_mut(|d| d.insert_temp(footer_key(id), h));
        ui.ctx().request_repaint();
    }
}

/// Where a panel's [`footer`] keeps its measured height.
fn footer_key(id: &str) -> egui::Id {
    egui::Id::unique(("panel_footer_h", id))
}

/// The band over a scroll viewport's edge that dissolves into the page while
/// more waits beyond it.
pub(super) const FADE: f32 = 24.0;
/// A difference in logical px under this is none: a measure that has settled,
/// a scroll at its end.
pub(super) const EPSILON: f32 = 0.5;

/// The offset the scroll area salted `salt` under `ui` was last drawn at.
pub(super) fn scroll_offset(ui: &egui::Ui, salt: &str) -> Option<egui::Vec2> {
    let id = ui.make_persistent_id(salt);
    egui::scroll_area::State::load(ui.ctx(), id).map(|state| state.unclamped_offset())
}

/// Repaint when `scroll` ended at another offset than `drawn`: egui clamps
/// after shrunken content, or reaches a target, only once the frame is built.
pub(super) fn settle<R>(
    ui: &egui::Ui,
    drawn: Option<egui::Vec2>,
    scroll: &egui::scroll_area::ScrollAreaOutput<R>,
) {
    if drawn != Some(scroll.state.unclamped_offset()) {
        ui.ctx().request_repaint();
    }
}

/// Whether `scroll` holds content past its viewport's edge in `dir`: the far
/// edge of a top-down or left-to-right scroll, the near edge of the reverse.
pub(super) fn scrolls_on<R>(
    scroll: &egui::scroll_area::ScrollAreaOutput<R>,
    dir: egui::Direction,
) -> bool {
    let (offset, span, content) = match dir {
        egui::Direction::TopDown | egui::Direction::BottomUp => (
            scroll.state.clamped_offset().y,
            scroll.inner_rect.height(),
            scroll.content_size.y,
        ),
        egui::Direction::LeftToRight | egui::Direction::RightToLeft => (
            scroll.state.clamped_offset().x,
            scroll.inner_rect.width(),
            scroll.content_size.x,
        ),
    };
    match dir {
        egui::Direction::TopDown | egui::Direction::LeftToRight => {
            offset + span < content - EPSILON
        }
        egui::Direction::BottomUp | egui::Direction::RightToLeft => offset > EPSILON,
    }
}

/// Dissolve `band` into the page along `dir`: clear where it starts, solid
/// where it ends, so clipped content fades instead of being cut.
pub(super) fn fade(painter: &egui::Painter, band: egui::Rect, dir: egui::Direction) {
    fade_into(painter, band, dir, palette().background);
}

/// [`fade`] into `fill` in place of the page's background.
pub(super) fn fade_into(
    painter: &egui::Painter,
    band: egui::Rect,
    dir: egui::Direction,
    fill: egui::Color32,
) {
    let clear = egui::Color32::TRANSPARENT;
    // Corners in mesh order: left-top, right-top, right-bottom, left-bottom.
    let colors = match dir {
        egui::Direction::TopDown => [clear, clear, fill, fill],
        egui::Direction::BottomUp => [fill, fill, clear, clear],
        egui::Direction::LeftToRight => [clear, fill, fill, clear],
        egui::Direction::RightToLeft => [fill, clear, clear, fill],
    };
    let corners = [
        band.left_top(),
        band.right_top(),
        band.right_bottom(),
        band.left_bottom(),
    ];
    let mut mesh = egui::Mesh::default();
    for (pos, color) in corners.into_iter().zip(colors) {
        mesh.colored_vertex(pos, color);
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

/// Side of the square close button: as tall as the section bar beside it.
const CLOSE_SIZE: f32 = SECTION_H;

/// A mouse-only close button drawn at `rect`; a gamepad closes the overlay with
/// B instead. `id` must be unique per call site — two overlays can be on screen
/// at once.
fn close_button(ui: &mut egui::Ui, rect: egui::Rect, id: egui::Id) -> egui::Response {
    let resp = ui.interact(rect, id, egui::Sense::click());
    let fill = match resp.hovered() {
        true => palette().button_hover,
        false => palette().button,
    };
    let painter = ui.painter();
    painter.rect_filled(rect, corner(ROW_RADIUS), fill);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        egui_phosphor::bold::X,
        egui::FontId::proportional(text_size(ICON_SIZE)),
        palette().control_ink,
    );
    resp
}
