//! A page's files, several at a time: what the manifest names by hash, each
//! from the cache or from its URL, verified before it is anything here
//! (SPEC-7.3.1, SPEC-9.4.1).
//!
//! A big page has hundreds of small files, and asking for the next when the
//! last has come costs the way to the server and back for each: 750 files,
//! an ocean away, were a minute (`docs/notes/lang-laddning.md`).

use crate::cache::BlobCache;
use crate::fetch::{get, lock, resolve_blob, Ask, Error, Fetcher, Reach};
use crate::net::Net;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;
use vy_manifest::{Hash, Manifest};

/// How many of a page's files are asked for at once.
pub(crate) const AT_ONCE: usize = 8;
/// The slowest a file may come, bytes a second, before it is given up: on
/// top of the time any request has. Several come at once now, and share a
/// slow line.
const SLOWEST: u64 = 64 * 1024;

/// One file as the manifest names it.
struct Named {
    hash: Hash,
    size: u64,
    url: Option<String>,
}

/// What the threads that fetch a page's files share. It is theirs and not
/// the fetch's: a fetch that has failed answers at once, and a thread that
/// waits for a slow server ends when it is done waiting.
struct Files {
    net: Net,
    blobs: Arc<Mutex<BlobCache>>,
    base: String,
    reach: Reach,
    named: Vec<Named>,
    /// The places in `named` to fetch: a file named twice is fetched once.
    once: Vec<usize>,
    next: AtomicUsize,
    /// One has failed, or the fetch is over: no other file is begun, and
    /// the ones on their way are let go.
    over: AtomicBool,
}

/// A file's place in the manifest, the file, and the requests it took.
type Came = (usize, Result<Vec<u8>, Error>, u32);

impl Fetcher {
    /// The module and the resources of `manifest`, in its order. A file
    /// that does not come, or is not what the manifest says, is the error,
    /// as soon as it is known; no other is asked for after it.
    pub(crate) fn files(
        &self,
        manifest: &Manifest,
        base: &str,
        reach: Reach,
        requests: &mut u32,
    ) -> Result<(Vec<u8>, Vec<Vec<u8>>), Error> {
        let module = &manifest.module;
        let mut named = vec![Named {
            hash: module.hash,
            size: module.size,
            url: module.url.clone(),
        }];
        named.extend(manifest.resources.iter().map(|r| Named {
            hash: r.hash,
            size: r.size,
            url: r.url.clone(),
        }));
        let mut first: HashMap<Hash, usize> = HashMap::new();
        let once: Vec<usize> = (0..named.len())
            .filter(|&i| *first.entry(named[i].hash).or_insert(i) == i)
            .collect();
        let threads = AT_ONCE.min(once.len());
        let all = Arc::new(Files {
            net: self.net.clone(),
            blobs: Arc::clone(&self.blobs),
            base: base.to_string(),
            reach,
            named,
            once,
            next: AtomicUsize::new(0),
            over: AtomicBool::new(false),
        });

        let (tell, came) = mpsc::channel::<Came>();
        let mut started = 0;
        for _ in 0..threads {
            let (all, tell) = (Arc::clone(&all), tell.clone());
            let thread = std::thread::Builder::new().name("vy-files".into());
            started += usize::from(thread.spawn(move || all.work(&tell)).is_ok());
        }
        if started == 0 {
            // No thread to be had: one at a time, here.
            all.work(&tell);
        }
        drop(tell);
        let mut got: Vec<Option<Vec<u8>>> = all.named.iter().map(|_| None).collect();
        let mut wrong = None;
        for (i, file, asked) in came {
            *requests += asked;
            match file {
                Ok(bytes) => got[i] = Some(bytes),
                Err(e) => {
                    wrong = Some(e);
                    break;
                }
            }
        }
        // The list says when a file was last used, and is made anew from
        // the directory when it is gone: a disk without room for it does
        // not keep a page from opening.
        let _ = self.blobs().save();
        if let Some(e) = wrong {
            return Err(e);
        }

        let mut files: Vec<Vec<u8>> = Vec::with_capacity(got.len());
        for (i, file) in got.into_iter().enumerate() {
            let named = &all.named[i];
            let file = match (file, first.get(&named.hash)) {
                (Some(file), _) => file,
                // Named before: the same bytes, if it says the same size of
                // them (SPEC-4.1.5: a file called a byte long and named some
                // hundred times is not handed out whole each time).
                (None, Some(&k)) if k < i => {
                    sized(files[k].len(), named, || own_path(&named.hash))?;
                    files[k].clone()
                }
                _ => return Err(Error::Io("a file's thread ended without it".into())),
            };
            files.push(file);
        }
        let mut files = files.into_iter();
        let module = files.next().unwrap_or_default();
        Ok((module, files.collect()))
    }
}

impl Files {
    /// One file after another until there are no more, or one has failed.
    fn work(&self, tell: &mpsc::Sender<Came>) {
        while !self.over.load(Ordering::Acquire) {
            let Some(&i) = self.once.get(self.next.fetch_add(1, Ordering::Relaxed)) else {
                return;
            };
            let mut asked = 0;
            let file = self.file(&self.named[i], &mut asked);
            // The first to fail says so; the others are let go because of it.
            if file.is_err() && self.over.swap(true, Ordering::AcqRel) {
                return;
            }
            if tell.send((i, file, asked)).is_err() {
                return;
            }
        }
    }

    fn blobs(&self) -> std::sync::MutexGuard<'_, BlobCache> {
        lock(&self.blobs)
    }

    /// One file by hash: from the cache, else fetched from its URL and
    /// verified. The cache's list is written when they are all here.
    fn file(&self, named: &Named, requests: &mut u32) -> Result<Vec<u8>, Error> {
        let Named { hash, size, url } = named;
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
        let url = resolve_blob(&self.base, hash, url.as_deref())?;
        // `size` is the manifest's claim, already bounded by
        // `declared_size_problems`; the cap here is the last line of defence.
        let limit = (*size).min(crate::fetch::MAX_BLOB_BYTES);
        let ask = Ask {
            accept: "*/*",
            limit: &|_| limit,
            if_none_match: None,
            longer: Duration::from_secs(limit / SLOWEST),
            over: Some(&self.over),
        };
        let resp = get(&self.net, &url, &ask, self.reach, requests)?;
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
fn sized(actual: usize, named: &Named, url: impl Fn() -> String) -> Result<(), Error> {
    if actual as u64 == named.size {
        return Ok(());
    }
    Err(Error::SizeMismatch {
        url: url(),
        declared: named.size,
        actual: actual as u64,
    })
}
