//! Bakes the build identity into the binary as compile-time env vars:
//!
//! * `RETSURF_GIT_HASH` / `RETSURF_BUILD_DATE`: short hash and committer date of `HEAD`.
//! * `RETSURF_VERSION`: the crate version, plus `-nightly.<commit date>` on a nightly
//!   build; must match the release name `nightly.yml` gives it.
//! * `RETSURF_VER_<SUFFIX>`: resolved versions of key dependencies, from `Cargo.lock`.
//!
//! With the `eink` feature it also links the prebuilt FBInk archive.
//!
//! Every var is always emitted, `"unknown"` when its source is missing, so `env!` compiles.

use std::process::Command;

/// Marks a nightly build in `GITHUB_WORKFLOW_REF`, which names the caller even
/// inside a called workflow.
const NIGHTLY_WORKFLOW: &str = "/.github/workflows/nightly.yml@";

/// Dependencies whose resolved version is baked in, as
/// `(Cargo.lock package name, env-var suffix)`.
const COMPONENTS: &[(&str, &str)] = &[
    ("servo", "SERVO"),
    ("egui", "EGUI"),
    ("surfman", "SURFMAN"),
    ("sdl2", "SDL2"),
];

fn main() {
    let hash = git(&["rev-parse", "--short", "HEAD"]);
    let date = git(&["show", "-s", "--format=%cs", "HEAD"]);
    println!("cargo:rustc-env=RETSURF_GIT_HASH={hash}");
    println!("cargo:rustc-env=RETSURF_BUILD_DATE={date}");
    println!("cargo:rustc-env=RETSURF_VERSION={}", version(&date));
    println!("cargo:rerun-if-env-changed=GITHUB_WORKFLOW_REF");

    link_eink();

    let lock = std::fs::read_to_string("Cargo.lock").unwrap_or_default();
    for (pkg, suffix) in COMPONENTS {
        let ver = lock_version(&lock, pkg).unwrap_or_else(|| "unknown".to_string());
        println!("cargo:rustc-env=RETSURF_VER_{suffix}={ver}");
    }

    // A commit rewrites the branch's ref file, not `.git/HEAD`: watch both.
    println!("cargo:rerun-if-changed=Cargo.lock");
    rerun_if_exists(".git/HEAD");
    if let Some(git_ref) = std::fs::read_to_string(".git/HEAD")
        .ok()
        .and_then(|head| head.trim().strip_prefix("ref: ").map(str::to_string))
    {
        rerun_if_exists(&format!(".git/{git_ref}"));
        // Where the tip lives once the ref is packed away.
        rerun_if_exists(".git/packed-refs");
    }
}

/// Links the prebuilt static FBInk archive when the `eink` feature is on.
fn link_eink() {
    if std::env::var_os("CARGO_FEATURE_EINK").is_none() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target/fbink");
    let lib = dir.join("libretsurf_eink.a");
    assert!(
        lib.exists(),
        "{} missing: run tools/kindle/fbink.sh",
        lib.display()
    );
    println!("cargo:rerun-if-changed={}", lib.display());
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=retsurf_eink");
}

/// Returns the crate version, with the commit date on a nightly build.
fn version(commit_date: &str) -> String {
    let crate_version =
        std::env::var("CARGO_PKG_VERSION").expect("cargo sets it for build scripts");
    let nightly = std::env::var("GITHUB_WORKFLOW_REF").is_ok_and(|r| r.contains(NIGHTLY_WORKFLOW));
    match nightly && commit_date != "unknown" {
        true => format!("{crate_version}-nightly.{}", commit_date.replace('-', "")),
        false => crate_version,
    }
}

/// Emits `rerun-if-changed` for `path` if it exists: cargo treats a missing path
/// as always changed.
fn rerun_if_exists(path: &str) {
    if std::path::Path::new(path).exists() {
        println!("cargo:rerun-if-changed={path}");
    }
}

/// Runs `git <args>`; returns its trimmed stdout, or `"unknown"` when git or the
/// repository is unavailable.
fn git(args: &[&str]) -> String {
    Command::new("git")
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

/// Returns the resolved version of `pkg` from `Cargo.lock` text.
/// Hand-rolled to keep build dependencies at zero.
fn lock_version(lock: &str, pkg: &str) -> Option<String> {
    let needle = format!("name = \"{pkg}\"");
    let mut lines = lock.lines();
    while let Some(line) = lines.next() {
        if line.trim() == needle {
            for next in lines.by_ref() {
                if let Some(v) = next.trim().strip_prefix("version = \"") {
                    return v.strip_suffix('"').map(str::to_string);
                }
                if next.trim() == "[[package]]" {
                    break;
                }
            }
        }
    }
    None
}
