//! A page's files, several at a time: what the manifest names by hash, each
//! from the cache or from its URL, verified before it is anything here
//! (SPEC-7.3.1, SPEC-9.4.1).
//!
//! A big page has hundreds of small files, and asking for the next when the
//! last has come costs the way to the server and back for each: 750 files,
//! an ocean away, were a minute (`docs/notes/lang-laddning.md`).

use crate::fetch::{resolve_blob, Ask, Error, Fetcher, Reach};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::Duration;
use vy_manifest::{Hash, Manifest};

/// How many of a page's files are asked for at once.
pub(crate) const AT_ONCE: usize = 8;
/// The slowest a file may come, bytes a second, before it is given up: on
/// top of the time any request has. Several come at once now, and share a
/// slow line.
const SLOWEST: u64 = 64 * 1024;

/// One file as the manifest names it.
#[derive(Clone, Copy)]
struct Named<'a> {
    hash: &'a Hash,
    size: u64,
    url: Option<&'a str>,
}

impl Fetcher {
    /// The module and the resources of `manifest`, in its order. The first
    /// file in that order that does not come, or is not what the manifest
    /// says, is the error; no other is asked for after it.
    pub(crate) fn files(
        &self,
        manifest: &Manifest,
        base: &str,
        reach: Reach,
        requests: &mut u32,
    ) -> Result<(Vec<u8>, Vec<Vec<u8>>), Error> {
        let module = &manifest.module;
        let mut named = vec![Named {
            hash: &module.hash,
            size: module.size,
            url: module.url.as_deref(),
        }];
        named.extend(manifest.resources.iter().map(|r| Named {
            hash: &r.hash,
            size: r.size,
            url: r.url.as_deref(),
        }));
        // A file named twice is fetched once.
        let mut first: HashMap<&Hash, usize> = HashMap::new();
        let once: Vec<usize> = (0..named.len())
            .filter(|&i| *first.entry(named[i].hash).or_insert(i) == i)
            .collect();

        let got: Vec<OnceLock<Result<Vec<u8>, Error>>> =
            named.iter().map(|_| OnceLock::new()).collect();
        let (next, failed, asked) = (
            AtomicUsize::new(0),
            AtomicBool::new(false),
            AtomicU32::new(0),
        );
        let work = || {
            while !failed.load(Ordering::Acquire) {
                let Some(&i) = once.get(next.fetch_add(1, Ordering::Relaxed)) else {
                    return;
                };
                let mut n = 0;
                let file = self.file(&named[i], base, reach, &mut n);
                asked.fetch_add(n, Ordering::Relaxed);
                if file.is_err() {
                    failed.store(true, Ordering::Release);
                }
                let _ = got[i].set(file);
            }
        };
        std::thread::scope(|s| {
            for _ in 1..AT_ONCE.min(once.len()) {
                // One that does not start is one fewer: this thread works too.
                let _ = std::thread::Builder::new()
                    .name("vy-files".into())
                    .spawn_scoped(s, work);
            }
            work();
        });
        *requests += asked.into_inner();
        self.blobs().save().map_err(|e| Error::Io(e.to_string()))?;

        // They were begun in order, so whatever failed first in the
        // manifest's order was begun, and is here.
        let mut files: Vec<Option<Vec<u8>>> = Vec::with_capacity(named.len());
        for (i, slot) in got.into_iter().enumerate() {
            let file = match slot.into_inner() {
                Some(file) => file?,
                // Named before: the same bytes, if it says the same size of
                // them (SPEC-4.1.5: a file called a byte long and named some
                // hundred times is not handed out whole each time).
                None => match first.get(named[i].hash).filter(|&&k| k < i) {
                    Some(&k) => {
                        let bytes = files[k].as_ref().expect("in order");
                        sized(bytes.len(), &named[i], || own_path(named[i].hash))?;
                        bytes.clone()
                    }
                    None => break,
                },
            };
            files.push(Some(file));
        }
        debug_assert_eq!(files.len(), named.len(), "an error is returned above");
        let mut files = files.into_iter().flatten();
        let module = files.next().unwrap_or_default();
        Ok((module, files.collect()))
    }

    /// One file by hash: from the cache, else fetched from its URL and
    /// verified. The cache's list is written when they are all here.
    fn file(
        &self,
        named: &Named<'_>,
        base: &str,
        reach: Reach,
        requests: &mut u32,
    ) -> Result<Vec<u8>, Error> {
        let Named { hash, size, url } = *named;
        // Read and hashed outside the cache's lock.
        let held = self.blobs().path_of(hash);
        if let Some(path) = held {
            let bytes = std::fs::read(path).ok().filter(|b| Hash::of(b) == *hash);
            self.blobs()
                .read(hash, bytes.as_ref().map(|b| b.len() as u64));
            if let Some(bytes) = bytes {
                sized(bytes.len(), named, || own_path(hash))?;
                return Ok(bytes);
            }
        }
        let url = resolve_blob(base, hash, url)?;
        // `size` is the manifest's claim, already bounded by
        // `declared_size_problems`; the cap here is the last line of defence.
        let limit = size.min(crate::fetch::MAX_BLOB_BYTES);
        let ask = Ask {
            accept: "*/*",
            limit: &|_| limit,
            if_none_match: None,
            longer: Duration::from_secs(limit / SLOWEST),
        };
        let resp = self.get(&url, &ask, reach, requests)?;
        if resp.status != 200 {
            return Err(Error::Status {
                url: resp.url,
                status: resp.status,
            });
        }
        if Hash::of(&resp.body) != *hash {
            return Err(Error::HashMismatch {
                url: resp.url,
                expected: *hash,
            });
        }
        let path = self.blobs().new_path(hash);
        crate::cache::write_beside(&path, &resp.body).map_err(|e| Error::Io(e.to_string()))?;
        self.blobs().written(hash, resp.body.len() as u64);
        sized(resp.body.len(), named, || resp.url.clone())?;
        Ok(resp.body)
    }
}

/// Where a file without a URL of its own is.
fn own_path(hash: &Hash) -> String {
    format!("{}{}", crate::fetch::BLOB_PATH_PREFIX, hash.hex())
}

/// What the manifest says of a file's size bounds what the page takes of
/// this process's memory (SPEC-4.1.5).
fn sized(actual: usize, named: &Named<'_>, url: impl Fn() -> String) -> Result<(), Error> {
    if actual as u64 == named.size {
        return Ok(());
    }
    Err(Error::SizeMismatch {
        url: url(),
        declared: named.size,
        actual: actual as u64,
    })
}
