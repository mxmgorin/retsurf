//! Persistence of the download list: finished entries (done or failed) go to
//! `downloads.toml` in the user data dir, mirroring `bookmarks.toml` /
//! `history.toml`. Active downloads are never written — they can't be resumed
//! across a restart, so they simply vanish from the list.

use super::{Download, State};
use serde::{Deserialize, Serialize};

/// On-disk shape of a finished download.
#[derive(Serialize, Deserialize)]
struct DiskEntry {
    url: String,
    path: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    time: u64,
    /// `None` for a successful download.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

/// On-disk shape (a TOML table can't be a bare array, so wrap the list).
#[derive(Default, Serialize, Deserialize)]
struct Store {
    #[serde(default)]
    entries: Vec<DiskEntry>,
}

/// Load the saved entries; a missing or invalid file yields none.
pub(super) fn load() -> Vec<Download> {
    crate::data::DataDir::user()
        .load::<Store>("downloads.toml")
        .entries
        .into_iter()
        .map(into_download)
        .collect()
}

/// Best-effort persist of the finished entries; failures are logged, not fatal.
pub(super) fn save(items: &[Download]) {
    let store = Store {
        entries: items
            .iter()
            .filter(|d| !d.is_active())
            .map(|d| DiskEntry {
                url: d.url.clone(),
                path: d.path.clone(),
                size: d.received,
                time: d.time,
                error: match &d.state {
                    State::Failed(e) => Some(e.clone()),
                    _ => None,
                },
            })
            .collect(),
    };
    crate::data::DataDir::user().save("downloads.toml", &store, "downloads");
}

fn into_download(entry: DiskEntry) -> Download {
    Download {
        filename: entry_filename(&entry),
        url: entry.url,
        received: entry.size,
        total: entry.size,
        time: entry.time,
        state: match entry.error {
            Some(e) => State::Failed(e),
            None => State::Done,
        },
        path: entry.path,
        shared: None,
        cancelled: false,
    }
}

/// Row name for a restored entry. A download that failed before its file existed
/// was saved with an empty path, so falling back to the URL keeps the row from
/// coming back nameless.
fn entry_filename(entry: &DiskEntry) -> String {
    let from_path = super::file_name_of(&entry.path);
    if from_path.is_empty() {
        super::naming::filename_from_url(&entry.url)
    } else {
        from_path
    }
}
