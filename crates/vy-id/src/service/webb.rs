//! Browsers paired with an account (docs/webb/W4.md, step C; SPEC-7.2.7).
//!
//! The web view of a site that is its own ID service has no identity key
//! and never sees a password. A browser makes a key of its own, a web
//! key, and asks for a code ([`Service::webb_begin`]); the person approves
//! the code in VyberWeb, on the site's page `koppla`, with an assertion of
//! the identity ([`Service::webb_approve`]); and the browser then gets
//! web certificates for its key ([`Service::webb_cert`]).
//!
//! A web certificate is a `VYC1` certificate (SPEC-G.2.4) by an issuer of
//! its own: its own key, which the operator gives the server
//! ([`Service::set_webb_issuer`]), and its own host, `webb.<host>`. No
//! other server knows that issuer, so `verify_assertion` refuses its
//! certificates everywhere but here, and here only `check` takes them, for
//! this site's origin (`Service::who`). Pairing, listing and unpairing
//! from VyberWeb take the identity's own certificate, never a web one.
//!
//! A code holds [`CODE_MS`] and is taken once; a pairing holds
//! [`PAIRING_S`] from when it was approved, and each certificate
//! [`WEBB_CERT_S`] within it; an account has at most [`PAIRINGS`].

use super::{ok, refuse, within, write_secret, Answer, Service, NONCE};
use crate::wire::{R, W};
use crate::{from_hex, hex, tag, Cert, Uid, VERSION};
use ed25519_dalek::{SigningKey, VerifyingKey};

/// Where the paired browsers are kept in the service's directory.
pub const WEBB_FILE: &str = "webb-pairings";
/// How long a code holds, in milliseconds.
pub const CODE_MS: u64 = 5 * 60 * 1000;
/// How long a web certificate holds, in seconds.
pub const WEBB_CERT_S: u64 = 24 * 3600;
/// How long a pairing holds from when it was approved, in seconds: its
/// certificates are renewed within it, and never past it.
pub const PAIRING_S: u64 = 30 * 24 * 3600;
/// The most browsers paired with one account.
pub const PAIRINGS: usize = 5;
/// The letters of a code: none that looks like another (no `I`, `O`, `0`
/// or `1`), 32 of them, so that a random byte gives one evenly.
pub const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// The letters in a code: 40 bits.
pub const CODE_LEN: usize = 8;
/// The most wrong codes an account may give in an hour.
pub const WRONG_CODES_HOUR: u32 = 10;

/// What a browser is told when the site gives no web certificates.
const NO_WEBB: &str = "this site gives no web certificates";

/// The issuer of web certificates.
pub(super) struct Issuer {
    key: SigningKey,
    pub(super) public: [u8; 32],
}

/// A browser paired with an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pairing {
    /// What VyberWeb names it by, to remove it.
    pub(super) id: [u8; 8],
    pub(super) uid: Uid,
    /// The browser's web key.
    pub(super) key: [u8; 32],
    /// When it was approved, in seconds since 1970.
    pub(super) approved: u64,
}

impl Pairing {
    fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\n",
            hex(&self.id),
            hex(&self.uid),
            hex(&self.key),
            self.approved
        )
    }

    fn parse(line: &str) -> Option<Pairing> {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 {
            return None;
        }
        Some(Pairing {
            id: from_hex(f[0])?,
            uid: from_hex(f[1])?,
            key: from_hex(f[2])?,
            approved: f[3].parse().ok()?,
        })
    }
}

/// A code given to a browser, not yet approved.
pub(super) struct Pending {
    key: [u8; 32],
    /// Until when it holds, in milliseconds since 1970.
    until: u64,
}

impl Service {
    /// Give web certificates, signed with the key of `seed` as
    /// `webb.<host>` (SPEC-7.2.7). The operator's key, never the
    /// service's own: one key for both would make every web certificate
    /// one the service's own name could stand for.
    pub fn set_webb_issuer(&mut self, seed: &[u8; 32]) -> Result<(), String> {
        let key = SigningKey::from_bytes(seed);
        let public = key.verifying_key().to_bytes();
        if public == self.public {
            return Err("the web issuer's key is the ID service's own key".into());
        }
        self.webb = Some(Issuer { key, public });
        Ok(())
    }

    /// The host web certificates name as their issuer: `webb.` and the
    /// service's host. No server has it among the services it trusts.
    pub fn webb_host(&self) -> String {
        format!("webb.{}", self.host)
    }

    /// The key web certificates are signed with, when the site gives
    /// them.
    pub fn webb_public_key(&self) -> Option<[u8; 32]> {
        self.webb.as_ref().map(|w| w.public)
    }

    /// How many browsers are paired, with every account.
    pub fn webb_paired(&self) -> usize {
        self.pairings.len()
    }

    /// Whether the browser of web key `key` is paired with `uid` at `now`
    /// (milliseconds since 1970).
    pub(super) fn paired(&self, uid: &Uid, key: &[u8; 32], now: u64) -> bool {
        self.pairings
            .iter()
            .any(|p| &p.uid == uid && &p.key == key && now / 1000 < p.approved + PAIRING_S)
    }

    /// Read [`WEBB_FILE`]: how many of its lines could not be read.
    pub(super) fn load_pairings(&mut self) -> Result<usize, String> {
        let Some(dir) = &self.dir else {
            return Ok(0);
        };
        let path = dir.join(WEBB_FILE);
        let text = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut dropped = 0;
        for line in text.lines().filter(|l| !l.is_empty()) {
            match Pairing::parse(line) {
                Some(p) if !self.pairings.iter().any(|q| q.key == p.key || q.id == p.id) => {
                    self.pairings.push(p)
                }
                _ => dropped += 1,
            }
        }
        Ok(dropped)
    }

    /// Write [`WEBB_FILE`] anew, as the pairings are now.
    fn save_pairings(&self) -> std::io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let text: String = self.pairings.iter().map(Pairing::line).collect();
        let tmp = dir.join(format!("{WEBB_FILE}.tmp"));
        write_secret(&tmp, &text)?;
        std::fs::rename(&tmp, dir.join(WEBB_FILE))?;
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    }

    /// Forget the pairings `gone` picks, on disk too. What could not be
    /// written is forgotten all the same: a pairing that is gone in
    /// memory gives no certificate, and the file is written again at the
    /// next change.
    pub(super) fn unpair(&mut self, gone: impl Fn(&Pairing) -> bool) {
        let before = self.pairings.len();
        self.pairings.retain(|p| !gone(p));
        if self.pairings.len() != before {
            let _ = self.save_pairings();
        }
    }

    /// Forget the pairings whose time is over.
    fn prune(&mut self, now: u64) {
        let s = now / 1000;
        self.unpair(|p| s >= p.approved + PAIRING_S);
        self.codes.retain(|_, c| c.until > now);
    }

    /// A browser's web key, a nonce and the key's signature over them
    /// with `tag`: the key, when the signature holds and the nonce is
    /// taken.
    fn by_web_key(
        &mut self,
        tag: &[u8],
        body: &[u8],
        mut r: R<'_>,
        now: u64,
    ) -> Option<Result<[u8; 32], Answer>> {
        let key: [u8; 32] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        if self.webb.is_none() {
            return Some(Err(refuse(503, NO_WEBB)));
        }
        if VerifyingKey::from_bytes(&key).is_err() {
            return Some(Err(refuse(400, "malformed")));
        }
        if !self.signed(tag, body, &key, &sig) {
            return Some(Err(refuse(403, "the signature does not hold")));
        }
        if !self.take(&nonce, now) {
            return Some(Err(refuse(403, "the nonce does not hold")));
        }
        Some(Ok(key))
    }

    /// `webb-begin`: a code for a browser's web key, which the person
    /// approves in VyberWeb. One code for a key at a time; a key that is
    /// paired already gets none.
    pub(super) fn webb_begin(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let key = match self.by_web_key(tag::WEBB_BEGIN, body, r, now)? {
            Ok(key) => key,
            Err(no) => return Some(no),
        };
        self.prune(now);
        if self.pairings.iter().any(|p| p.key == key) {
            return Some(refuse(409, "this browser is paired already"));
        }
        self.codes.retain(|_, c| c.key != key);
        if self.codes.len() >= self.limits.remembered {
            return Some(refuse(503, "too many codes wait"));
        }
        let code = loop {
            let mut code = [0u8; CODE_LEN];
            (self.random)(&mut code);
            for c in &mut code {
                *c = CODE_ALPHABET[usize::from(*c & 31)];
            }
            if !self.codes.contains_key(&code) {
                break code;
            }
        };
        self.codes.insert(
            code,
            Pending {
                key,
                until: now + CODE_MS,
            },
        );
        let mut w = W::new();
        w.u8(VERSION).put(&code);
        Some(ok(w))
    }

    /// `webb-cert`: the browser's web certificate, while its pairing
    /// holds; `0` while its code waits for the person.
    pub(super) fn webb_cert(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let key = match self.by_web_key(tag::WEBB_CERT, body, r, now)? {
            Ok(key) => key,
            Err(no) => return Some(no),
        };
        self.prune(now);
        let Some(p) = self.pairings.iter().find(|p| p.key == key).cloned() else {
            let mut w = W::new();
            return Some(if self.codes.values().any(|c| c.key == key) {
                w.u8(VERSION).u8(0);
                ok(w)
            } else {
                refuse(410, "this browser is not paired: begin again")
            });
        };
        let account = self.accounts.get(&p.uid).cloned();
        let Some((name, level)) = account.and_then(|a| a.live.map(|l| (a.name, l.level))) else {
            self.unpair(|q| q.uid == p.uid);
            return Some(refuse(410, "this browser is not paired: begin again"));
        };
        let issuer = self.webb.as_ref().expect("checked in by_web_key");
        let s = now / 1000;
        let cert = Cert {
            level,
            uid: p.uid,
            key: p.key,
            issued: s,
            expires: (s + WEBB_CERT_S).min(p.approved + PAIRING_S),
            name,
            issuer: self.webb_host(),
        }
        .signed(&issuer.key);
        let mut w = W::new();
        w.u8(VERSION).u8(1).put(&cert);
        Some(ok(w))
    }

    /// `webb-end`: the browser ends its own pairing, or its code.
    pub(super) fn webb_end(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let key = match self.by_web_key(tag::WEBB_END, body, r, now)? {
            Ok(key) => key,
            Err(no) => return Some(no),
        };
        self.codes.retain(|_, c| c.key != key);
        self.unpair(|p| p.key == key);
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }

    /// `webb-approve`: the person pairs the browser of a code with the
    /// account, from VyberWeb, with an assertion of the identity over a
    /// nonce of this service, for this site.
    pub(super) fn webb_approve(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let code: [u8; CODE_LEN] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        if self.webb.is_none() {
            return Some(refuse(503, NO_WEBB));
        }
        let cert = match self.who(&nonce, r.0, now, false) {
            Ok(cert) => cert,
            Err(no) => return Some(no),
        };
        self.prune(now);
        let room = self.limits.remembered;
        let known = self
            .wrong
            .get(&cert.uid)
            .is_some_and(|w| now.saturating_sub(w.since) < 3_600_000 && w.n >= WRONG_CODES_HOUR);
        if known {
            return Some(refuse(429, "too many wrong codes: wait"));
        }
        let Some(key) = self.codes.get(&code).map(|c| c.key) else {
            within(&mut self.wrong, cert.uid, now, 3_600_000, u32::MAX, room);
            return Some(refuse(
                404,
                "no such code: it is wrong, or its five minutes are over",
            ));
        };
        if self.pairings.iter().filter(|p| p.uid == cert.uid).count() >= PAIRINGS {
            return Some(refuse(
                409,
                "five browsers are paired with the account: remove one first",
            ));
        }
        let id = loop {
            let mut id = [0u8; 8];
            (self.random)(&mut id);
            if !self.pairings.iter().any(|p| p.id == id) {
                break id;
            }
        };
        self.codes.remove(&code);
        self.pairings.push(Pairing {
            id,
            uid: cert.uid,
            key,
            approved: now / 1000,
        });
        if self.save_pairings().is_err() {
            self.pairings.pop();
            return Some(refuse(500, "the pairing could not be kept"));
        }
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }

    /// `webb-list`: the browsers paired with the account, for VyberWeb:
    /// how many, and for each its id, when it was approved and when its
    /// pairing ends (seconds since 1970).
    pub(super) fn webb_list(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let nonce: [u8; NONCE] = r.arr()?;
        let cert = match self.who(&nonce, r.0, now, false) {
            Ok(cert) => cert,
            Err(no) => return Some(no),
        };
        self.prune(now);
        let mine: Vec<&Pairing> = self.pairings.iter().filter(|p| p.uid == cert.uid).collect();
        let mut w = W::new();
        w.u8(VERSION).u8(mine.len() as u8);
        for p in mine {
            w.put(&p.id).u64(p.approved).u64(p.approved + PAIRING_S);
        }
        Some(ok(w))
    }

    /// `webb-remove`: VyberWeb ends a pairing of the account.
    pub(super) fn webb_remove(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let id: [u8; 8] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let cert = match self.who(&nonce, r.0, now, false) {
            Ok(cert) => cert,
            Err(no) => return Some(no),
        };
        if !self
            .pairings
            .iter()
            .any(|p| p.id == id && p.uid == cert.uid)
        {
            return Some(refuse(404, "no such browser"));
        }
        self.unpair(|p| p.id == id && p.uid == cert.uid);
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }
}
