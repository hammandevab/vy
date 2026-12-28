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
//! [`WEBB_CERT_S`] within it; an account has at most [`PAIRINGS`]. A new
//! password ends every pairing of the account, and so does removing it.
//!
//! Before the person approves a code, `webb-code` tells VyberWeb how old
//! the code is and whether it was asked for from the network the person
//! is on (granskning 0146, fynd 2), for the page to say so; and the
//! browser waits with `webb-wait`, under a limit of its own.

use super::{ok, refuse, within, write_secret, Answer, Service, NONCE};
use crate::wire::{R, W};
use crate::{from_hex, hex, name_ok, tag, Cert, Uid, VERSION};
use ed25519_dalek::{SigningKey, VerifyingKey};
use std::net::IpAddr;

/// Where the paired browsers are kept in the service's directory.
pub const WEBB_FILE: &str = "webb-pairings";
/// The web issuer's key, where the service made one of its own
/// ([`Service::own_webb_issuer`]).
pub const WEBB_KEY_FILE: &str = "webb-issuer.key";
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
/// The most codes that wait at once for browsers of one address (an IPv4
/// address, or an IPv6 network of 64 bits), so that a few addresses do
/// not take every code the service keeps.
pub const CODES_PER_ADDRESS: usize = 8;
/// The most `webb-wait`s an address may make in a minute: cheap ones, by
/// a limit of their own.
pub const WAITS_PER_ADDRESS: u32 = 600;

/// What a browser is told when the site gives no web certificates.
pub(super) const NO_WEBB: &str = "this site gives no web certificates";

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
    /// Whose account it is, when it is another service's
    /// ([`Service::trust`]).
    pub(super) guest: Option<Guest>,
}

/// An account of another service, as it was when the browser was paired:
/// there is nowhere else here to ask for its name, and the pairing holds
/// for as long as that service is the one the site takes accounts from,
/// under that key (granskning 0202, fynd 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Guest {
    pub(super) name: String,
    pub(super) level: u8,
    pub(super) host: String,
    pub(super) key: [u8; 32],
}

impl Pairing {
    fn line(&self) -> String {
        let mut line = format!(
            "{}\t{}\t{}\t{}",
            hex(&self.id),
            hex(&self.uid),
            hex(&self.key),
            self.approved
        );
        if let Some(g) = &self.guest {
            line += &format!("\t{}\t{}\t{}\t{}", g.name, g.level, g.host, hex(&g.key));
        }
        line + "\n"
    }

    fn parse(line: &str) -> Option<Pairing> {
        let f: Vec<&str> = line.split('\t').collect();
        let guest = match f.len() {
            4 => None,
            8 if name_ok(f[4]) => Some(Guest {
                name: f[4].to_string(),
                level: f[5].parse().ok()?,
                host: f[6].to_string(),
                key: from_hex(f[7])?,
            }),
            _ => return None,
        };
        Some(Pairing {
            id: from_hex(f[0])?,
            uid: from_hex(f[1])?,
            key: from_hex(f[2])?,
            approved: f[3].parse().ok()?,
            guest,
        })
    }
}

/// A code given to a browser, not yet approved.
pub(super) struct Pending {
    key: [u8; 32],
    /// Until when it holds, in milliseconds since 1970.
    until: u64,
    /// The address it was asked for from, as limits count it.
    from: IpAddr,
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

    /// Give web certificates with a key the service keeps beside its own,
    /// made the first time: for a site that takes another service's
    /// accounts ([`Service::trust`]), whose directory holds nothing that
    /// proves who anyone is elsewhere.
    pub fn own_webb_issuer(&mut self) -> Result<(), String> {
        let Some(path) = self.dir.as_ref().map(|d| d.join(WEBB_KEY_FILE)) else {
            return Err("there is no directory to keep it in".into());
        };
        let said = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let seed = match std::fs::read_to_string(&path) {
            // Made and never written to the end: as if it never was.
            Ok(text) if text.trim().is_empty() => {
                std::fs::remove_file(&path).map_err(|e| said(&e))?;
                return self.own_webb_issuer();
            }
            Ok(text) => from_hex(text.trim()).ok_or_else(|| said(&"not a key"))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let mut seed = [0u8; 32];
                (self.random)(&mut seed);
                write_secret(&path, &format!("{}\n", hex(&seed))).map_err(|e| said(&e))?;
                seed
            }
            Err(e) => return Err(said(&e)),
        };
        self.set_webb_issuer(&seed)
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

    /// Whether the browser of web key `key` is still paired with the
    /// living account `uid` at `now` (milliseconds since 1970): what a
    /// server asks before it does more for a session that a web
    /// certificate opened (granskning 0146, fynd 1).
    pub fn webb_holds(&self, uid: &Uid, key: &[u8; 32], now: u64) -> bool {
        let live = self.accounts.get(uid).is_some_and(|a| a.live.is_some());
        (live || self.trusted.is_some()) && self.paired(uid, key, now)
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

    /// Forget the pairings `gone` picks, on disk first: when the file
    /// cannot be written they are kept, in memory as on disk, and the
    /// error is the caller's to answer (granskning 0146, fynd 5). A
    /// pairing that was said to be gone never comes back after a restart.
    pub(super) fn unpair(&mut self, gone: impl Fn(&Pairing) -> bool) -> std::io::Result<()> {
        let before = self.pairings.clone();
        self.pairings.retain(|p| !gone(p));
        if self.pairings.len() == before.len() {
            return Ok(());
        }
        if let Err(e) = self.save_pairings() {
            self.pairings = before;
            return Err(e);
        }
        // A code for the program goes with the browser it was shown in, and
        // so does what the browser was logged in with.
        let pairings = &self.pairings;
        let still = |uid: &Uid, key: &[u8; 32]| {
            let mut all = pairings.iter();
            all.any(|p| p.uid == *uid && p.key == *key)
        };
        self.claims.retain(|uid, c| still(uid, c.browser()));
        self.by_passkey.retain(|key, with| still(&with.uid, key));
        Ok(())
    }

    /// Forget the pairings whose time is over, and the codes. A pairing
    /// over its time that could not be written away stays in the file,
    /// and counts for nothing: every use of a pairing asks its time.
    pub(super) fn prune(&mut self, now: u64) {
        let s = now / 1000;
        let _ = self.unpair(|p| s >= p.approved + PAIRING_S);
        self.codes.retain(|_, c| c.until > now);
    }

    /// The pairings of `uid` that hold at `now`.
    fn held(&self, uid: &Uid, now: u64) -> usize {
        self.pairings
            .iter()
            .filter(|p| &p.uid == uid && now / 1000 < p.approved + PAIRING_S)
            .count()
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

    /// Take the code `code`, when it waits for the browser of web key `key`.
    pub(super) fn take_code(&mut self, code: &[u8; CODE_LEN], key: &[u8; 32], now: u64) -> bool {
        self.prune(now);
        let waits = self.codes.get(code).is_some_and(|c| &c.key == key);
        waits && self.codes.remove(code).is_some()
    }

    /// Pair the browser of web key `key` with `uid` from now, in place of
    /// any pairing it has: of one that has [`PAIRINGS`] the oldest goes,
    /// for somebody who has logged in again has nowhere else to remove it.
    pub(super) fn pair(
        &mut self,
        uid: Uid,
        key: [u8; 32],
        guest: Option<Guest>,
        now: u64,
    ) -> std::io::Result<()> {
        self.prune(now);
        // However it was logged in before, it is by what pairs it now.
        self.by_passkey.remove(&key);
        self.adding.remove(&key);
        let before = self.pairings.clone();
        self.pairings.retain(|p| p.key != key);
        while self.held(&uid, now) >= PAIRINGS {
            let oldest = self
                .pairings
                .iter()
                .enumerate()
                .filter(|(_, p)| p.uid == uid)
                .min_by_key(|(_, p)| p.approved)
                .map(|(i, _)| i);
            let Some(oldest) = oldest else { break };
            self.pairings.remove(oldest);
        }
        let id = self.pairing_id();
        self.pairings.push(Pairing {
            id,
            uid,
            key,
            approved: now / 1000,
            guest,
        });
        self.codes.retain(|_, c| c.key != key);
        self.save_pairings().inspect_err(|_| self.pairings = before)
    }

    /// A name for a pairing that no other has.
    fn pairing_id(&mut self) -> [u8; 8] {
        loop {
            let mut id = [0u8; 8];
            (self.random)(&mut id);
            if !self.pairings.iter().any(|p| p.id == id) {
                return id;
            }
        }
    }

    /// `webb-begin`: a code for a browser's web key, which the person
    /// approves in VyberWeb. One code for a key at a time; a key that is
    /// paired already gets none.
    pub(super) fn webb_begin(
        &mut self,
        body: &[u8],
        r: R<'_>,
        now: u64,
        from: IpAddr,
    ) -> Option<Answer> {
        let key = match self.by_web_key(tag::WEBB_BEGIN, body, r, now)? {
            Ok(key) => key,
            Err(no) => return Some(no),
        };
        self.prune(now);
        let s = now / 1000;
        if self
            .pairings
            .iter()
            .any(|p| p.key == key && s < p.approved + PAIRING_S)
        {
            return Some(refuse(409, "this browser is paired already"));
        }
        self.codes.retain(|_, c| c.key != key);
        // A few addresses do not take every code (granskning 0146, fynd 6).
        if self.codes.values().filter(|c| c.from == from).count() >= CODES_PER_ADDRESS {
            return Some(refuse(429, "too many codes wait for this address"));
        }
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
                from,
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
        let own = self.accounts.get(&p.uid);
        let own = own.and_then(|a| a.live.as_ref().map(|l| (a.name.clone(), l.level)));
        let guest = p.guest.filter(|_| self.trusted.is_some());
        let Some((name, level)) = own.or(guest.map(|g| (g.name, g.level))) else {
            let _ = self.unpair(|q| q.uid == p.uid);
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
        if self.unpair(|p| p.key == key).is_err() {
            return Some(refuse(500, "the pairing could not be removed"));
        }
        self.codes.retain(|_, c| c.key != key);
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }

    /// `webb-wait`: whether the code `code` of the browser of web key `key`
    /// was approved: `0` while it waits, `1` when the browser is paired and
    /// may ask for its certificate (`webb-cert`). Neither a nonce nor a
    /// signature: the two together are the browser's alone, and the answer
    /// gives nothing but that. Under a limit of its own (granskning 0146,
    /// fynd 6).
    pub(super) fn webb_wait(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let key: [u8; 32] = r.arr()?;
        let code: [u8; CODE_LEN] = r.arr()?;
        if !r.done() {
            return None;
        }
        if self.webb.is_none() {
            return Some(refuse(503, NO_WEBB));
        }
        let waiting = self
            .codes
            .get(&code)
            .is_some_and(|c| c.key == key && c.until > now);
        let s = now / 1000;
        let paired = self
            .pairings
            .iter()
            .any(|p| p.key == key && s < p.approved + PAIRING_S);
        let mut w = W::new();
        Some(if waiting {
            w.u8(VERSION).u8(0);
            ok(w)
        } else if paired {
            w.u8(VERSION).u8(1);
            ok(w)
        } else {
            refuse(410, "no such code: begin again")
        })
    }

    /// `webb-code`: what VyberWeb shows before the person approves a code
    /// (granskning 0146, fynd 2): how many seconds ago it was made, and
    /// whether it was asked for from the address this is asked from (the
    /// same network, as limits count an address). With an assertion of the
    /// identity, as `webb-approve`, and a wrong code counted as there.
    pub(super) fn webb_code(&mut self, mut r: R<'_>, now: u64, from: IpAddr) -> Option<Answer> {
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
        if self.too_many_wrong(&cert.uid, now) {
            return Some(refuse(429, "too many wrong codes: wait"));
        }
        let Some(c) = self.codes.get(&code) else {
            let room = self.limits.remembered;
            within(&mut self.wrong, cert.uid, now, 3_600_000, u32::MAX, room);
            return Some(refuse(
                404,
                "no such code: it is wrong, or its five minutes are over",
            ));
        };
        let age = (now + CODE_MS).saturating_sub(c.until) / 1000;
        let mut w = W::new();
        w.u8(VERSION)
            .u32(age.min(u64::from(u32::MAX)) as u32)
            .u8(u8::from(c.from == from));
        Some(ok(w))
    }

    /// Whether the account `uid` has given too many wrong codes this hour.
    fn too_many_wrong(&self, uid: &Uid, now: u64) -> bool {
        self.wrong
            .get(uid)
            .is_some_and(|w| now.saturating_sub(w.since) < 3_600_000 && w.n >= WRONG_CODES_HOUR)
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
        if self.too_many_wrong(&cert.uid, now) {
            return Some(refuse(429, "too many wrong codes: wait"));
        }
        let Some(key) = self.codes.get(&code).map(|c| c.key) else {
            within(&mut self.wrong, cert.uid, now, 3_600_000, u32::MAX, room);
            return Some(refuse(
                404,
                "no such code: it is wrong, or its five minutes are over",
            ));
        };
        if self.held(&cert.uid, now) >= PAIRINGS {
            return Some(refuse(
                409,
                "five browsers are paired with the account: remove one first",
            ));
        }
        let id = self.pairing_id();
        self.codes.remove(&code);
        self.pairings.push(Pairing {
            id,
            uid: cert.uid,
            key,
            approved: now / 1000,
            guest: self.trusted.as_ref().map(|t| Guest {
                name: cert.name,
                level: cert.level,
                host: t.host.clone(),
                key: t.key,
            }),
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
        // And how many passkeys, which log a browser in without a code.
        w.u8(self.passkeys.iter().filter(|p| p.uid == cert.uid).count() as u8);
        Some(ok(w))
    }

    /// `webb-passkeys`: VyberWeb removes every passkey of the account and
    /// ends every pairing: what the identity can always do, whoever has
    /// been let in in a browser and however long ago (granskning 0207,
    /// fynd 10).
    pub(super) fn webb_passkeys(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let nonce: [u8; NONCE] = r.arr()?;
        let cert = match self.who(&nonce, r.0, now, false) {
            Ok(cert) => cert,
            Err(no) => return Some(no),
        };
        let uid = cert.uid;
        if self.passkeys_forget(&uid).is_err() || self.unpair(|p| p.uid == uid).is_err() {
            return Some(refuse(500, "the passkeys could not be removed"));
        }
        let mut w = W::new();
        w.u8(VERSION);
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
        if self.unpair(|p| p.id == id && p.uid == cert.uid).is_err() {
            return Some(refuse(500, "the pairing could not be removed"));
        }
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }
}
