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
//! - `POST /_vy/keep/<page>/part` with the version, the token, which part
//!   it is and of how many (a byte each) and at most [`PART`] bytes: what
//!   is more than a body holds, at most [`WHOLE`] bytes in all, sent part
//!   by part in their order. The last one keeps the whole, in place of
//!   what was; until then nothing is changed. One body a request is all
//!   the server reads, as everywhere here: it never waits for one.
//!
//! What is saved in parts is saved by who has seen what is kept: when
//! another session of the account has saved on the page since this one
//! opened, the answer is 412, and the page opens a new session and sees.
//! `save` does not ask: the last one stands, as it always did. To save
//! nothing at all, zero bytes, is to have it forgotten.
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
/// The most of a part: a body less its version, token and two numbers.
pub const PART: usize = MOST - 2;
/// The most kept for an account on a page, sent in parts.
pub const WHOLE: usize = 32 * 1024;
/// The most held of parts that wait for the rest, all sessions together,
/// how long one may take, and how long it may be silent.
const PARTS_HELD: usize = 32 * 1024 * 1024;
const PARTS_MS: u64 = 30_000;
const QUIET_MS: u64 = 5_000;
/// The most kept on a site in all, each file counted in whole blocks of
/// [`BLOCK`]: a volume is shared with the accounts, and those come first.
const KEPT: u64 = 256 * 1024 * 1024;
/// What a session is told that has not seen what is kept.
const BEHIND: &str = "another session has saved since this one opened";
const BLOCK: u64 = 4096;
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
    /// Another session of the account has saved here since this one saw
    /// what is kept.
    behind: bool,
    parts: Option<Parts>,
}

/// What has come of something sent in parts.
struct Parts {
    of: u8,
    have: u8,
    since: u64,
    /// When the last of them came.
    last: u64,
    bytes: Vec<u8>,
}

impl Parts {
    /// Whether nobody goes on with it, or it has gone on for too long.
    fn over(&self, now: u64) -> bool {
        now >= self.last + QUIET_MS || now >= self.since + PARTS_MS
    }
}

struct Inner {
    /// `keep/` of the ID service's directory, once the site is one.
    dir: Option<PathBuf>,
    sessions: HashMap<[u8; TOKEN], Session>,
    /// What the files in it take, in whole blocks, and may take at most.
    kept: u64,
    most: u64,
    /// It has been said that there is no more room.
    full: bool,
}

/// What a file of `len` bytes takes.
fn takes(len: u64) -> u64 {
    len.div_ceil(BLOCK) * BLOCK
}

/// Whether it is a file that was being written when the server stopped.
fn half(file: &Path) -> bool {
    file.extension().is_some_and(|e| e == "tmp")
}

/// What the files of `dir/<page>/` take together. What was never written to
/// the end is taken away.
fn taken(dir: &Path) -> u64 {
    let entries = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten();
    entries(dir)
        .flat_map(|page| entries(&page.path()).collect::<Vec<_>>())
        .filter(|file| !half(&file.path()) || std::fs::remove_file(file.path()).is_err())
        .filter_map(|file| file.metadata().ok())
        .map(|m| takes(m.len()))
        .sum()
}

/// A site's keeping for its pages.
pub(crate) struct Kept {
    inner: Mutex<Inner>,
    /// Held from when it is asked whether something may be kept until it is,
    /// and while what is kept is read for a session that begins: who has
    /// seen what, and how much there is, is then true of the files too
    /// (granskning 0202, fynd 2 and 3). The files are small and few at a
    /// time, so one for all of them will do. Taken before `inner`, never
    /// after.
    files: Mutex<()>,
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
/// a web certificate: one by the site's own web issuer, `webb_host`
/// (SPEC-7.2.7). An assertion is `VYA1`, the certificate's
/// length in two bytes and the certificate (SPEC-G.2.4).
fn web_key(assertion: &[u8], webb_host: &str) -> Option<[u8; 32]> {
    let rest = assertion.strip_prefix(b"VYA1")?;
    let (len, rest) = rest.split_first_chunk::<2>()?;
    let cert = rest.get(..usize::from(u16::from_le_bytes(*len)))?;
    let (cert, _, _) = vy_id::Cert::parse(cert).ok()?;
    (cert.issuer == webb_host).then_some(cert.key)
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
                kept: 0,
                most: KEPT,
                full: false,
            }),
            files: Mutex::new(()),
        }
    }

    fn files(&self) -> std::sync::MutexGuard<'_, ()> {
        self.files.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn inner(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keep things in `keep/` of `id_dir`, the ID service's directory.
    pub(crate) fn open(&self, id_dir: &Path) {
        let dir = id_dir.join("keep");
        let mut inner = self.inner();
        inner.kept = taken(&dir);
        inner.dir = Some(dir);
    }

    /// Keep at most `most` bytes in all, for a test that fills them.
    #[cfg(test)]
    pub(crate) fn at_most(&self, most: u64) {
        self.inner().most = most;
    }

    /// What is kept in all, for a test.
    #[cfg(test)]
    pub(crate) fn all_kept(&self) -> u64 {
        self.inner().kept
    }

    /// End the sessions of account `uid`: what opened them may be somebody
    /// else's now (granskning 0207, fynd 4). A page opens a new one.
    pub(crate) fn end(&self, uid: &[u8; 16]) {
        self.inner().sessions.retain(|_, s| s.uid != *uid);
    }

    /// Forget all of account `uid`: what each page kept for it and its
    /// sessions, as the ID service has deleted it (granskning 0083, fynd
    /// 3: a deleted account keeps its name and its number, nothing else).
    pub(crate) fn forget(&self, uid: [u8; 16]) {
        let _files = self.files();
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
            let _ = self.put(&page.path().join(hex(&uid)), "forgotten", &[]);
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
            "part" => self.part(page, &body[1..], id, &dir, now),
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
            .webb_host()
            .and_then(|host| web_key(&body[NONCE..], &host));
        let mut token = [0u8; TOKEN];
        if getrandom::getrandom(&mut token).is_err() {
            return text(503, "no randomness");
        }
        let _files = self.files();
        let kept = std::fs::read(dir.join(page).join(hex(&uid))).unwrap_or_default();
        let kept = &kept[..kept.len().min(WHOLE)];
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
                    behind: false,
                    parts: None,
                },
            );
        }
        let mut out = vec![VERSION];
        out.extend_from_slice(&token);
        out.extend_from_slice(&(kept.len() as u16).to_le_bytes());
        out.extend_from_slice(kept);
        Reply::new(200, out, "application/octet-stream").header("Cache-Control", "no-store")
    }

    /// Whose session `token` is, when it may save on `page` now. A session
    /// of a browser that is no longer paired is ended here.
    fn whose(
        &self,
        token: &[u8; TOKEN],
        page: &str,
        id: &id::Hosted,
        now: u64,
    ) -> Result<[u8; 16], Reply> {
        let opened_by = self.inner().sessions.get(token).map(|s| (s.uid, s.web_key));
        if let Some((uid, Some(key))) = opened_by {
            if !id.webb_holds(&uid, &key, now) {
                self.inner().sessions.remove(token);
                return Err(text(403, "no such session"));
            }
        }
        match self.inner().sessions.get(token) {
            Some(s) if s.until > now && s.page == page => Ok(s.uid),
            _ => Err(text(403, "no such session")),
        }
    }

    /// Keep what a session's page gave, in place of what was.
    fn save(&self, page: &str, body: &[u8], id: &id::Hosted, dir: &Path, now: u64) -> Reply {
        let Some((token, bytes)) = body.split_first_chunk::<TOKEN>() else {
            return text(400, "malformed");
        };
        if bytes.len() > MOST {
            return text(413, "too much to keep");
        }
        let uid = match self.whose(token, page, id, now) {
            Ok(uid) => uid,
            Err(no) => return no,
        };
        if let Some(s) = self.inner().sessions.get_mut(token) {
            if now < s.saved + SAVE_EVERY_MS {
                return text(429, "too many requests");
            }
            s.saved = now;
        }
        self.keeps(token, uid, &dir.join(page), bytes, false)
    }

    /// Take a part of what a session's page gives, and with the last of
    /// them keep the whole.
    fn part(&self, page: &str, body: &[u8], id: &id::Hosted, dir: &Path, now: u64) -> Reply {
        let Some((token, rest)) = body.split_first_chunk::<TOKEN>() else {
            return text(400, "malformed");
        };
        let Some((&[k, of], bytes)) = rest.split_first_chunk::<2>() else {
            return text(400, "malformed");
        };
        // Only the last may be of nothing: to keep nothing is to forget.
        if k >= of || bytes.is_empty() && k + 1 < of {
            return text(400, "malformed");
        }
        if bytes.len() > PART || usize::from(of) > WHOLE.div_ceil(PART) {
            return text(413, "too much to keep");
        }
        let uid = match self.whose(token, page, id, now) {
            Ok(uid) => uid,
            Err(no) => return no,
        };
        let whole = {
            let mut inner = self.inner();
            for s in inner.sessions.values_mut() {
                if s.parts.as_ref().is_some_and(|p| p.over(now)) {
                    s.parts = None;
                }
            }
            let held: usize = inner
                .sessions
                .values()
                .filter_map(|s| s.parts.as_ref())
                .map(|p| p.bytes.len())
                .sum();
            // One sending at a time for an account, whatever page and session
            // it is from (granskning 0202, fynd 5): the one that is on its
            // way is let through, and the other one waits for it (fynd 11).
            let other =
                |(t, s): (&[u8; TOKEN], &Session)| t != token && s.uid == uid && s.parts.is_some();
            let waits = k == 0 && inner.sessions.iter().any(other);
            let Some(s) = inner.sessions.get_mut(token) else {
                return text(403, "no such session");
            };
            if s.behind {
                s.parts = None;
                return text(412, BEHIND);
            }
            if waits || k == 0 && now < s.saved + SAVE_EVERY_MS {
                return text(429, "too many requests");
            }
            if held + bytes.len() > PARTS_HELD {
                return text(503, "too much waits: try again");
            }
            if k == 0 {
                s.saved = now;
                s.parts = Some(Parts {
                    of,
                    have: 0,
                    since: now,
                    last: now,
                    bytes: Vec::new(),
                });
            }
            let follows = |p: &&mut Parts| p.of == of && p.have == k;
            let Some(p) = s.parts.as_mut().filter(follows) else {
                s.parts = None;
                return text(409, "the parts do not follow each other: begin again");
            };
            p.bytes.extend_from_slice(bytes);
            p.have += 1;
            p.last = now;
            if p.bytes.len() > WHOLE {
                s.parts = None;
                return text(413, "too much to keep");
            }
            if p.have < p.of {
                return done();
            }
            s.parts.take().map(|p| p.bytes).unwrap_or_default()
        };
        self.keeps(token, uid, &dir.join(page), &whole, true)
    }

    /// Keep `bytes` for the account `uid` in `folder`, as the session
    /// `token` gave them: the account's other sessions there no longer
    /// know what is kept. Not when this one does not either, and it is to
    /// have `seen` that.
    fn keeps(
        &self,
        token: &[u8; TOKEN],
        uid: [u8; 16],
        folder: &Path,
        bytes: &[u8],
        seen: bool,
    ) -> Reply {
        let _files = self.files();
        match self.inner().sessions.get(token) {
            None => return text(403, "no such session"),
            Some(s) if seen && s.behind => return text(412, BEHIND),
            _ => {}
        }
        // A file of the session's own to write first: two clients of one
        // account may save at once, and each puts its whole in place.
        match self.put(&folder.join(hex(&uid)), &hex(&token[..8]), bytes) {
            Ok(true) => {}
            Ok(false) => return text(507, "this site keeps no more"),
            Err(_) => return text(500, "could not keep it"),
        }
        let mut inner = self.inner();
        let page = inner.sessions.get(token).map(|s| s.page.clone());
        for (t, s) in inner.sessions.iter_mut() {
            if s.uid == uid && Some(&s.page) == page.as_ref() {
                s.behind = t != token;
            }
        }
        drop(inner);
        done()
    }

    /// With `files` held: put `bytes` in `file`, by way of one with `own` in its name; none is
    /// to take the file away. Whether there was room.
    fn put(&self, file: &Path, own: &str, bytes: &[u8]) -> std::io::Result<bool> {
        let had = std::fs::metadata(file).map_or(0, |m| takes(m.len()));
        if bytes.is_empty() {
            match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
            let mut inner = self.inner();
            inner.kept = inner.kept.saturating_sub(had);
            return Ok(true);
        }
        let more = takes(bytes.len() as u64);
        {
            let mut inner = self.inner();
            let kept = inner.kept.saturating_sub(had) + more;
            if kept > inner.most && more > had {
                if !inner.full {
                    inner.full = true;
                    eprintln!(
                        "keep: full: {} bytes are kept, and no new account gets anything kept",
                        inner.kept
                    );
                }
                return Ok(false);
            }
            inner.kept = kept;
        }
        let tmp = file.with_extension(format!("{own}.tmp"));
        let written = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, file));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            let mut inner = self.inner();
            inner.kept = inner.kept.saturating_sub(more) + had;
            return Err(e);
        }
        Ok(true)
    }
}

/// It is done, and there is nothing more to say.
fn done() -> Reply {
    Reply::new(200, vec![VERSION], "application/octet-stream").header("Cache-Control", "no-store")
}
