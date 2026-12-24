//! Page storage on disk, per origin (SPEC-5.2.9, SPEC-9.5.1, SPEC-9.5.2):
//! what a tab's `state_put` saved, handed to the next instance of a page
//! at that origin and to no one else.
//!
//! One file per origin under the data directory, named by the SHA-256 of
//! the origin so no origin can name another's file. The file is the
//! entries in order: `u32 key length, key, u32 value length, value`.
//! A file that does not parse is an empty storage; nothing is guessed.

use crate::ipc::Entry;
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
    std::fs::read(storage_path(dir, origin))
        .ok()
        .and_then(|b| decode(&b))
        .unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-9.3.2: the storage caps the main process holds a tab's
    /// messages to (`ipc`'s test of the caps) hold for the file the shell
    /// reads back.
    #[test]
    fn spec_9_3_2_the_storage_file_is_held_to_the_caps() {
        let big = encode(&[(
            Vec::new(),
            vec![0; vy_abi::limits::MAX_STATE_VALUE_BYTES as usize + 1],
        )]);
        assert_eq!(decode(&big), None);
    }

    /// SPEC-9.5.4 (granskning 0017:6): a save is a temporary file renamed
    /// over the origin's, and a client ended between the two leaves the
    /// temporary one. The next client removes those that are old, and
    /// nothing else: not an origin's file, not a temporary file another
    /// client may be writing right now.
    #[test]
    fn spec_9_5_4_left_over_temporary_files_are_swept() {
        let dir = std::env::temp_dir().join(format!("vy-storage-sweep-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let origin = "vy://sweep.example";
        save(&dir, origin, &[(b"k".to_vec(), b"v".to_vec())]).unwrap();
        let kept = storage_path(&dir, origin);
        let left = kept.with_extension("tmp4711");
        let fresh = kept.with_extension("tmp4712");
        std::fs::write(&left, b"half").unwrap();
        std::fs::write(&fresh, b"half").unwrap();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
        std::fs::File::options()
            .write(true)
            .open(&left)
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        sweep(&dir);
        assert!(!left.exists(), "an old temporary file is removed");
        assert!(fresh.exists(), "one that may be in use is not");
        assert_eq!(load(&dir, origin), vec![(b"k".to_vec(), b"v".to_vec())]);
        sweep(&dir.join("no-such-directory"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-9.5.1, SPEC-9.5.2, SPEC-5.2.9: storage round-trips through
    /// the file, each origin has its own file and reads nothing of
    /// another's, and a damaged file is empty storage.
    #[test]
    fn spec_9_5_2_storage_is_per_origin_on_disk() {
        let dir = std::env::temp_dir().join(format!("vy-storage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = vec![
            (b"theme".to_vec(), b"dark".to_vec()),
            (vec![], vec![0, 1, 2]),
        ];
        save(&dir, "vy://a.example", &a).unwrap();
        save(&dir, "vy://b.example", &[(b"x".to_vec(), b"y".to_vec())]).unwrap();
        assert_eq!(load(&dir, "vy://a.example"), a);
        assert_eq!(
            load(&dir, "vy://b.example"),
            vec![(b"x".to_vec(), b"y".to_vec())]
        );
        assert_eq!(load(&dir, "vy://c.example"), vec![]);
        assert_ne!(
            storage_path(&dir, "vy://a.example"),
            storage_path(&dir, "vy://a.example:8443"),
            "the port is part of the origin"
        );
        assert!(storage_path(&dir, "vy://../x")
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .ends_with(".bin"));
        std::fs::write(storage_path(&dir, "vy://a.example"), [9, 9, 9]).unwrap();
        assert_eq!(load(&dir, "vy://a.example"), vec![], "damaged is empty");
        save(&dir, "vy://b.example", &[]).unwrap();
        assert!(!storage_path(&dir, "vy://b.example").exists());
        assert_eq!(decode(&encode(&a)), Some(a));
        assert_eq!(decode(&[1, 0, 0, 0]), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
