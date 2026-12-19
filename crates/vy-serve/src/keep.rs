//! What a page keeps for a person on its site's server: a few bytes for
//! each account and page, that the page reads and writes once its server
//! knows who the person is (docs/identitet/README.md, "Det en sida
//! sparar"). Arena keeps its settings and keys there, so that they follow
//! an account from client to client.
//!
//! A site keeps them only when it is an ID service: it knows who a person
//! is by its own `check`, and keeps what it is given in `keep/` of the
//! service's directory, one file per page and account, named by the
//! account's number. Nothing is kept under a name a request brought.
//!
//! - `POST /_vy/keep/<page>/open` with the version 1, a nonce of the
//!   site's service (`/_vy/id/nonce`) and an assertion over it
//!   (SPEC-G.2.4) opens a session: the answer is the version, a token of
//!   [`TOKEN`] random bytes and what is kept (its length in two bytes
//!   first, none when nothing is).
//! - `POST /_vy/keep/<page>/save` with the version, the token and at
//!   most [`MOST`] bytes keeps them in place of what was.
//!
//! A session lasts [`SESSION_MS`] and is forgotten when the server
//! starts again; a page whose token is refused opens a new one. The
//! token is the session's only key: it is never logged, nor is anything
//! of a body.
//!
//! A session a browser's web certificate opened (docs/webb/W4.md, step
//! C; SPEC-7.2.7) keeps the browser's web key, and every save asks the ID
//! service whether that browser is still paired with the account: once
//! the pairing is gone (`webb-end`, `webb-remove`, a new password, the
//! account removed) the session is too (granskning 0146, fynd 1).

use crate::id;
use crate::Reply;
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Where requests to it begin.
pub const KEEP_PREFIX: &str = "/_vy/keep/";
/// The version of the bodies.
const VERSION: u8 = 1;
/// The length of a session's token.
pub const TOKEN: usize = 32;
/// The most a page keeps for an account: with the version and the token
/// a body to save is at most a kilobyte, what the server reads ahead.
pub const MOST: usize = 1024 - 1 - TOKEN;
/// How long a session lasts.
pub const SESSION_MS: u64 = 12 * 3600 * 1000;
/// The most sessions held at once, and of one account on one page: a new
/// one takes the place of the account's that runs out first, and in a
/// full table of the one of all that runs out first (granskning 0083,
/// fynd 4).
const SESSIONS: usize = 10_000;
const PER_ACCOUNT: usize = 4;
/// A session saves at most once in this long.
const SAVE_EVERY_MS: u64 = 500;
/// The length of a nonce of the ID service (`vy_id::service`).
const NONCE: usize = 88;
/// The longest page name: a package's name.
const PAGE: usize = 64;

struct Session {
    uid: [u8; 16],
    page: String,
    until: u64,
    saved: u64,
    /// The browser's web key, when a web certificate opened it.
    web_key: Option<[u8; 32]>,
}

struct Inner {
    /// `keep/` of the ID service's directory, once the site is one.
    dir: Option<PathBuf>,
    sessions: HashMap<[u8; TOKEN], Session>,
}

/// A site's keeping for its pages.
pub(crate) struct Kept {
    inner: Mutex<Inner>,
}

fn text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// Whether `page` is a name a page's things are kept under: what a
/// package's name may be, which is also a file's name everywhere.
fn page_ok(page: &str) -> bool {
    !page.is_empty()
        && page.len() <= PAGE
        && page
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The web key of an assertion `check` has taken, when its certificate is
/// a web certificate: one whose issuer is not the service itself,
/// `service_host` (SPEC-7.2.7). An assertion is `VYA1`, the certificate's
/// length in two bytes and the certificate (SPEC-G.2.4).
fn web_key(assertion: &[u8], service_host: &str) -> Option<[u8; 32]> {
    let rest = assertion.strip_prefix(b"VYA1")?;
    let (len, rest) = rest.split_first_chunk::<2>()?;
    let cert = rest.get(..usize::from(u16::from_le_bytes(*len)))?;
    let (cert, _, _) = vy_id::Cert::parse(cert).ok()?;
    (cert.issuer != service_host).then_some(cert.key)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Kept {
    pub(crate) fn new() -> Kept {
        Kept {
            inner: Mutex::new(Inner {
                dir: None,
                sessions: HashMap::new(),
            }),
        }
    }

    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keep things in `keep/` of `id_dir`, the ID service's directory.
    pub(crate) fn open(&self, id_dir: &Path) {
        self.inner().dir = Some(id_dir.join("keep"));
    }

    /// Forget all of account `uid`: what each page kept for it and its
    /// sessions, as the ID service has deleted it (granskning 0083, fynd
    /// 3: a deleted account keeps its name and its number, nothing else).
    pub(crate) fn forget(&self, uid: [u8; 16]) {
        let mut inner = self.inner();
        inner.sessions.retain(|_, s| s.uid != uid);
        let Some(dir) = inner.dir.clone() else {
            return;
        };
        drop(inner);
        let Ok(pages) = std::fs::read_dir(&dir) else {
            return;
        };
        for page in pages.flatten() {
            let _ = std::fs::remove_file(page.path().join(hex(&uid)));
        }
    }

    /// Answer a request under [`KEEP_PREFIX`]: `rest` is the path after
    /// it, `has_page` whether the site has a page of a name, `id` the
    /// site's ID service, `from` the asker's address when it is known.
    pub(crate) fn reply(
        &self,
        method: &str,
        rest: &str,
        body: &[u8],
        from: Option<IpAddr>,
        has_page: impl Fn(&str) -> bool,
        id: &id::Hosted,
    ) -> Reply {
        self.reply_at(method, rest, body, from, has_page, id, now_ms())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn reply_at(
        &self,
        method: &str,
        rest: &str,
        body: &[u8],
        from: Option<IpAddr>,
        has_page: impl Fn(&str) -> bool,
        id: &id::Hosted,
        now: u64,
    ) -> Reply {
        let Some(dir) = self.inner().dir.clone() else {
            return text(404, "not found");
        };
        let Some((page, verb)) = rest.split_once('/') else {
            return text(404, "not found");
        };
        if !page_ok(page) || !has_page(page) {
            return text(404, "not found");
        }
        if method != "POST" {
            return text(405, "method not allowed").header("Allow", "POST");
        }
        if body.first() != Some(&VERSION) {
            return text(400, "malformed");
        }
        match verb {
            "open" => self.open_session(page, &body[1..], from, id, &dir, now),
            "save" => self.save(page, &body[1..], id, &dir, now),
            _ => text(404, "not found"),
        }
    }

    /// Open a session for the account an assertion is from, as the ID
    /// service's `check` says: it takes the nonce, once.
    fn open_session(
        &self,
        page: &str,
        body: &[u8],
        from: Option<IpAddr>,
        id: &id::Hosted,
        dir: &Path,
        now: u64,
    ) -> Reply {
        if body.len() <= NONCE {
            return text(400, "malformed");
        }
        let checked = id.reply("POST", "check", &[&[VERSION][..], body].concat(), from);
        if checked.status != 200 {
            return checked;
        }
        // The version, the level, the account's number and its name.
        let Some(uid) = checked
            .body
            .get(2..18)
            .and_then(|u| <[u8; 16]>::try_from(u).ok())
        else {
            return text(500, "the service said nothing of use");
        };
        let web_key = id
            .issuer()
            .and_then(|(host, _)| web_key(&body[NONCE..], &host));
        let mut token = [0u8; TOKEN];
        if getrandom::getrandom(&mut token).is_err() {
            return text(503, "no randomness");
        }
        let kept = std::fs::read(dir.join(page).join(hex(&uid))).unwrap_or_default();
        let kept = &kept[..kept.len().min(MOST)];
        {
            let mut inner = self.inner();
            // The account's on this page, but the newest few.
            let mut own: Vec<([u8; TOKEN], u64)> = inner
                .sessions
                .iter()
                .filter(|(_, s)| s.uid == uid && s.page == page)
                .map(|(t, s)| (*t, s.until))
                .collect();
            own.sort_by_key(|&(_, until)| until);
            for (t, _) in own.iter().take((own.len() + 1).saturating_sub(PER_ACCOUNT)) {
                inner.sessions.remove(t);
            }
            if inner.sessions.len() >= SESSIONS {
                inner.sessions.retain(|_, s| s.until > now);
            }
            if inner.sessions.len() >= SESSIONS {
                let first = inner
                    .sessions
                    .iter()
                    .min_by_key(|(_, s)| s.until)
                    .map(|(t, _)| *t);
                if let Some(t) = first {
                    inner.sessions.remove(&t);
                }
            }
            inner.sessions.insert(
                token,
                Session {
                    uid,
                    page: page.to_string(),
                    until: now + SESSION_MS,
                    saved: 0,
                    web_key,
                },
            );
        }
        let mut out = vec![VERSION];
        out.extend_from_slice(&token);
        out.extend_from_slice(&(kept.len() as u16).to_le_bytes());
        out.extend_from_slice(kept);
        Reply::new(200, out, "application/octet-stream").header("Cache-Control", "no-store")
    }

    /// Keep what a session's page gave, in place of what was. A session
    /// of a browser that is no longer paired is ended here.
    fn save(&self, page: &str, body: &[u8], id: &id::Hosted, dir: &Path, now: u64) -> Reply {
        let Some(token) = body
            .get(..TOKEN)
            .and_then(|t| <[u8; TOKEN]>::try_from(t).ok())
        else {
            return text(400, "malformed");
        };
        let bytes = &body[TOKEN..];
        if bytes.len() > MOST {
            return text(413, "too much to keep");
        }
        let opened_by = self
            .inner()
            .sessions
            .get(&token)
            .map(|s| (s.uid, s.web_key));
        if let Some((uid, Some(key))) = opened_by {
            if !id.webb_holds(&uid, &key, now) {
                self.inner().sessions.remove(&token);
                return text(403, "no such session");
            }
        }
        let uid = {
            let mut inner = self.inner();
            let Some(session) = inner.sessions.get_mut(&token) else {
                return text(403, "no such session");
            };
            if session.until <= now || session.page != page {
                return text(403, "no such session");
            }
            if now < session.saved + SAVE_EVERY_MS {
                return text(429, "too many requests");
            }
            session.saved = now;
            session.uid
        };
        let folder = dir.join(page);
        let file = folder.join(hex(&uid));
        // A file of the session's own to write first: two clients of one
        // account may save at once, and each puts its whole in place.
        let tmp = folder.join(format!("{}.{}.tmp", hex(&uid), hex(&token[..8])));
        let written = std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, &file));
        match written {
            Ok(()) => Reply::new(200, vec![VERSION], "application/octet-stream")
                .header("Cache-Control", "no-store"),
            Err(_) => text(500, "could not keep it"),
        }
    }
}
