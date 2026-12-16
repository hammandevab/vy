//! Where a client keeps its identity between runs, and the assertion a
//! client gives a page (SPEC-G.2.4): one with a certificate in its time.
//!
//! The file holds the key. It is its owner's alone from before the first
//! byte of the key is in it, it is replaced whole (a reader finds the
//! old identity or the new, never half of one), and forgetting it writes
//! over it before it is removed.

use crate::client::{renew, Failure, Identity, Transport};
use std::io::Write;
use std::path::{Path, PathBuf};

/// How long before its certificate runs out an identity asks for a new
/// one, when it is used: a day of the certificate's week. A client that
/// is used every day never shows a page's server a certificate about to
/// run out, and one that was away a week renews at its first use.
pub const RENEW_AHEAD_S: u64 = 24 * 3600;

/// The file a client keeps its identity in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keep {
    path: PathBuf,
}

impl Keep {
    /// The identity is kept in `path`.
    pub fn at(path: impl Into<PathBuf>) -> Keep {
        Keep { path: path.into() }
    }

    /// The file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The identity kept, or `None` when none is. A file that is there
    /// and is not an identity is an error, not nobody: a client that
    /// took it for nobody would write a new identity over it.
    pub fn load(&self) -> std::io::Result<Option<Identity>> {
        let bytes = match std::fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        match Identity::from_bytes(&bytes) {
            Some(identity) => Ok(Some(identity)),
            None => Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "not an identity",
            )),
        }
    }

    /// Keep `identity`, in place of what was kept. Written beside the
    /// file and moved over it, so that what is read is one identity
    /// whole; the new file is its owner's alone before anything of the
    /// key is in it, whatever a file that was there let others do.
    pub fn save(&self, identity: &Identity) -> std::io::Result<()> {
        write_whole(&self.path, &identity.to_bytes())
    }

    /// The file beside the identity's that the wallet keeps Brev's
    /// devices and sessions in (`crate::brev`): the identity's name with
    /// `.brev` after it. Forgotten with the identity.
    pub fn brev_path(&self) -> PathBuf {
        let mut name = self.path.file_name().unwrap_or_default().to_os_string();
        name.push(".brev");
        self.path.with_file_name(name)
    }

    /// Keep nothing: the file is written over and removed, and Brev's
    /// beside it (`crate::brev`). `Ok` when there was none.
    pub fn forget(&self) -> std::io::Result<()> {
        forget_file(&self.brev_path())?;
        wipe(&self.beside());
        match std::fs::metadata(&self.path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
            Ok(_) => {
                wipe(&self.path);
                match std::fs::metadata(&self.path) {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                    Err(e) => Err(e),
                    Ok(_) => Err(std::io::Error::other("the identity's file is still there")),
                }
            }
        }
    }

    /// The name a new identity is written under before it is moved into
    /// place: in the same directory, so that the move is one step.
    fn beside(&self) -> PathBuf {
        beside(&self.path)
    }
}

/// The name a new file is written under before it is moved into place:
/// in the same directory, so that the move is one step.
fn beside(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".new");
    path.with_file_name(name)
}

/// `bytes` in `path`, in place of what was: written beside the file and
/// moved over it, so that what is read is one whole or the other; the new
/// file is its owner's alone before anything of a key is in it, whatever
/// a file that was there let others do.
pub(crate) fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let beside = beside(path);
    // One that a run that died left is in the way of `create_new`.
    let _ = std::fs::remove_file(&beside);
    let written = (|| {
        let mut file = owner_only().write(true).create_new(true).open(&beside)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    let moved = written.and_then(|()| std::fs::rename(&beside, path));
    if moved.is_err() {
        wipe(&beside);
    }
    moved
}

/// `path` written over and removed, and what was being written beside
/// it. `Ok` when there was none.
pub(crate) fn forget_file(path: &Path) -> std::io::Result<()> {
    wipe(&beside(path));
    match std::fs::metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
        Ok(_) => {
            wipe(path);
            match std::fs::metadata(path) {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(e),
                Ok(_) => Err(std::io::Error::other("a file of keys is still there")),
            }
        }
    }
}

/// Write zeros over a file as long as it is, and remove it. What the
/// disk does with the old bytes is the disk's; what a program that reads
/// the file's name finds is not the key.
fn wipe(path: &Path) {
    if let Ok(len) = std::fs::metadata(path).map(|m| m.len()) {
        if let Ok(mut file) = std::fs::OpenOptions::new().write(true).open(path) {
            let _ = file.write_all(&vec![0u8; len.min(1 << 20) as usize]);
            let _ = file.sync_all();
        }
    }
    let _ = std::fs::remove_file(path);
}

/// How a file that holds the key is made: for its owner alone, where the
/// system has such a thing.
#[cfg(unix)]
fn owner_only() -> std::fs::OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.mode(0o600);
    options
}

/// Where a file has no mode, what keeps it the owner's is the directory
/// it lies in: a user's own data directory.
#[cfg(not(unix))]
fn owner_only() -> std::fs::OpenOptions {
    std::fs::OpenOptions::new()
}

/// What [`assertion_now`] gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asserted {
    /// The assertion, for the page.
    pub assertion: Vec<u8>,
    /// The identity got a new certificate on the way: the one who keeps
    /// it saves it.
    pub renewed: bool,
    /// A new certificate was due and none came, and the one there is
    /// still held: why none came.
    pub failed: Option<Failure>,
}

/// An assertion for the page at `origin` and its server's `challenge`
/// that a server takes at `now` (seconds since 1970): made with a
/// certificate in its time. A certificate that has run out, or does
/// within [`RENEW_AHEAD_S`], is asked for anew first, with the identity
/// key and no password, when the caller lets it (`renew`: a client that
/// was just told that the service is away does not ask it again at every
/// request). When no new certificate comes, one still in its time is
/// used as it is, and one that has run out is the failure: the page is
/// told that there is no certificate, not shown one no server takes
/// (SPEC-G.2.3).
///
/// `None` in `Ok` is an origin or a challenge no identity signs
/// ([`Identity::assert`]). `failed` is what a try for a new certificate
/// gave when it gave none, also when the assertion was made without.
pub fn assertion_now(
    t: &mut dyn Transport,
    identity: &mut Identity,
    origin: &str,
    challenge: &[u8],
    now: u64,
    renew_now: bool,
) -> Result<Option<Asserted>, Failure> {
    let expires = identity.who().expires;
    let mut renewed = false;
    let mut failed = None;
    if now.saturating_add(RENEW_AHEAD_S) >= expires {
        let tried = if renew_now {
            renew(t, identity, now)
        } else {
            Err(Failure::Network("not asked again so soon".into()))
        };
        match tried {
            Ok(()) => renewed = true,
            Err(why) if now < expires => failed = Some(why),
            Err(why) => return Err(why),
        }
    }
    Ok(identity
        .assert(origin, challenge)
        .map(|assertion| Asserted {
            assertion,
            renewed,
            failed,
        }))
}
