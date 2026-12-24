//! Page storage on disk, per origin (SPEC-5.2.9, SPEC-9.5.1, SPEC-9.5.2):
//! what a tab's `state_put` saved, handed to the next instance of a page
//! at that origin and to no one else.
//!
//! One file per origin under the data directory, named by the SHA-256 of
//! the origin so no origin can name another's file. The file is the
//! entries in order: `u32 key length, key, u32 value length, value`.
//! A file that does not parse is an empty storage; nothing is guessed.

use crate::ipc::Entry;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// What a tab may send of a storage and what a file of one may hold are the same.
const _: () = assert!(crate::ipc::MAX_STORAGE_BYTES == vy_runtime::kept::MAX_STORAGE_BYTES);

/// Where an origin's storage lives under `dir`.
pub fn storage_path(dir: &Path, origin: &str) -> PathBuf {
    let hash = vy_runtime::sha256(origin.as_bytes());
    dir.join(format!("{}.bin", vy_runtime::hex(&hash)))
}

/// Encode entries to the file form (`vy_runtime::kept`).
pub fn encode(entries: &[Entry]) -> Vec<u8> {
    vy_runtime::kept::encode(entries.iter().map(|(k, v)| (k, v)))
}

/// Decode the file form; `None` for what no runtime wrote.
pub fn decode(bytes: &[u8]) -> Option<Vec<Entry>> {
    vy_runtime::kept::decode(bytes)
}

/// The storage saved for `origin`, or nothing.
pub fn load(dir: &Path, origin: &str) -> Vec<Entry> {
    read(dir, origin).ok().flatten().unwrap_or_default()
}

/// The origin's file: nothing when there is none, `None` when it is
/// damaged, and an error when it could not be read just now.
fn read(dir: &Path, origin: &str) -> std::io::Result<Option<Vec<Entry>>> {
    match std::fs::read(storage_path(dir, origin)) {
        Ok(b) => Ok(decode(&b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Some(Vec::new())),
        Err(e) => Err(e),
    }
}

/// Save `entries` for `origin`; an empty storage removes the file.
pub fn save(dir: &Path, origin: &str, entries: &[Entry]) -> std::io::Result<()> {
    let path = storage_path(dir, origin);
    if entries.is_empty() {
        match std::fs::remove_file(&path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        }
    }
    std::fs::create_dir_all(dir)?;
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, encode(entries))?;
    std::fs::rename(&tmp, &path)
}

/// What a tab's page began with, or last had saved: its keys, and the
/// SHA-256 of each value. By it the client tells what the page has changed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Seen(BTreeMap<Vec<u8>, [u8; 32]>);

impl Seen {
    /// What `entries` are.
    pub fn of(entries: &[Entry]) -> Self {
        let sum = |(k, v): &Entry| (k.clone(), vy_runtime::sha256(v));
        Self(entries.iter().map(sum).collect())
    }
}

/// Save what the page has changed since `seen`, and only that: what
/// another tab of the origin saved meanwhile under other keys stays
/// (SPEC-9.5.4). `seen` is `entries` when they are saved. A file that can
/// not be read is left as it is, and a damaged one gets all of `entries`.
pub fn save_changes(
    dir: &Path,
    origin: &str,
    seen: &mut Seen,
    entries: &[Entry],
) -> std::io::Result<()> {
    let has = Seen::of(entries);
    if has.0 == seen.0 {
        return Ok(());
    }
    let mut kept: BTreeMap<_, _> = match read(dir, origin)? {
        Some(kept) => kept.into_iter().collect(),
        None => entries.iter().cloned().collect(),
    };
    kept.retain(|k, _| has.0.contains_key(k) || !seen.0.contains_key(k));
    let new = |e: &&Entry| seen.0.get(&e.0) != has.0.get(&e.0);
    kept.extend(entries.iter().filter(new).cloned());
    let kept: Vec<Entry> = kept.into_iter().collect();
    if decode(&encode(&kept)).is_none() {
        return Err(std::io::Error::other("the origin's storage would be full"));
    }
    save(dir, origin, &kept)?;
    *seen = has;
    Ok(())
}

/// Remove what a client that was ended in the middle of [`save`] left in
/// `dir`: its temporary files, which nothing else would ever remove
/// (granskning 0017:6). Only files at least a minute old, so that a
/// second client started now does not take the file another is writing.
pub fn sweep(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let old = std::time::Duration::from_secs(60);
    for entry in entries.flatten() {
        let path = entry.path();
        let temporary = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.starts_with("tmp"));
        let aged = entry
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|at| at.elapsed().ok())
            .is_some_and(|age| age >= old);
        if temporary && aged {
            let _ = std::fs::remove_file(path);
        }
    }
}
