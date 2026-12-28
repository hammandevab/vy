//! Accounts opened in a browser with a passkey (docs/identitet/README.md,
//! "I webbläsaren"; SPEC-7.2.11).
//!
//! A passkey is a key the person's own device or its keyring holds and
//! uses only for the site it was made for (WebAuthn): the browser signs
//! with it after a face, a finger or the device's PIN. No password is
//! typed in a browser, there is nothing to give away on a page that
//! looks like this one, and the service keeps only the public half.
//!
//! What it opens is a browser and nothing more: a passkey pairs the web
//! key the browser has already (SPEC-7.2.7) with the account, as a code
//! approved in VyberWeb does. The web key itself is part of what the
//! passkey signs, so an answer overheard opens no other browser.
//!
//! An account made here has a passkey and no password: the places of the
//! password's key and the identity's hold keys nobody has the secret of.
//! An account made in VyberWeb can have passkeys added to it.
//!
//! What could lock the person out or let somebody else stay (adding or
//! removing a passkey, removing the account) asks for a browser that was
//! opened moments ago ([`FRESH_S`]).

use super::webb;
use super::{ok, refuse, within, write_secret, Account, Answer, Live, Service, NONCE, SEALED};
use crate::wire::{R, W};
use crate::{from_hex, hex, level, name_ok, tag, Uid, VERSION};
use ed25519_dalek::{SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use std::net::IpAddr;

/// Where the passkeys are kept in the service's directory.
pub const PASSKEY_FILE: &str = "passkeys";
/// The most passkeys an account has.
pub const PASSKEYS: usize = 10;
/// How long a browser counts as opened moments ago, in seconds.
pub const FRESH_S: u64 = 10 * 60;
/// The same for an account that has a passkey: the page asks for it again,
/// so nobody needs ten minutes, and whoever sits down at a computer where
/// somebody has just logged in has none (granskning 0206, fynd 24).
pub const FRESH_PASSKEY_S: u64 = 60;
/// How long a name is held for the browser that asked for it while the
/// person makes the passkey, in milliseconds.
pub const NAME_MS: u64 = 5 * 60 * 1000;
/// The most names held at once for browsers of one address.
pub const NAMES_PER_ADDRESS: usize = 8;
/// The most bytes of a credential's id, of what an authenticator says and
/// of what the browser says the person was asked (WebAuthn has the first
/// at 1 023; no passkey in use is near this).
const MOST: usize = 512;
/// The most bytes of a request with a passkey in it.
pub const MAX_PASSKEY_BODY: usize = 4096;

/// A passkey's public half, of one of the two kinds every device has at
/// least one of.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Public {
    /// ES256: a point on P-256, uncompressed.
    P256(Vec<u8>),
    /// RS256: the modulus and the exponent.
    Rsa(Vec<u8>, Vec<u8>),
}

impl Public {
    /// From a request: the kind (1 or 2) and its bytes.
    fn read(kind: u8, r: &mut R<'_>) -> Option<Public> {
        let first = r.bytes16()?.to_vec();
        let second = r.bytes16()?.to_vec();
        Public::of(kind, first, second)
    }

    fn of(kind: u8, first: Vec<u8>, second: Vec<u8>) -> Option<Public> {
        match kind {
            1 if first.len() == 65 && first[0] == 4 && second.is_empty() => {
                Some(Public::P256(first))
            }
            // 2 048 to 4 096 bits, and an exponent as they are.
            2 if (256..=512).contains(&first.len())
                && first[0] != 0
                && (1..=4).contains(&second.len()) =>
            {
                Some(Public::Rsa(first, second))
            }
            _ => None,
        }
    }

    fn line(&self) -> String {
        match self {
            Public::P256(p) => format!("1\t{}\t", hex(p)),
            Public::Rsa(n, e) => format!("2\t{}\t{}", hex(n), hex(e)),
        }
    }

    /// Whether `sig` is this key's over `message` (SHA-256).
    #[cfg(feature = "passkeys")]
    fn signed(&self, message: &[u8], sig: &[u8]) -> bool {
        use ring::signature as s;
        match self {
            Public::P256(p) => s::UnparsedPublicKey::new(&s::ECDSA_P256_SHA256_ASN1, p)
                .verify(message, sig)
                .is_ok(),
            Public::Rsa(n, e) => s::RsaPublicKeyComponents { n, e }
                .verify(&s::RSA_PKCS1_2048_8192_SHA256, message, sig)
                .is_ok(),
        }
    }

    /// Built without what checks a passkey, no passkey opens anything.
    #[cfg(not(feature = "passkeys"))]
    fn signed(&self, _message: &[u8], _sig: &[u8]) -> bool {
        false
    }
}

/// A passkey of an account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Passkey {
    /// The credential's id, which the browser names it by.
    id: Vec<u8>,
    pub(super) uid: Uid,
    key: Public,
    /// When it was added, in seconds since 1970.
    created: u64,
    /// The authenticator's count when it was last used: 0 for one that
    /// does not count, as those kept in a keyring do not.
    count: u32,
}

impl Passkey {
    /// What the person's list names it by.
    fn short(&self) -> [u8; 8] {
        Sha256::digest(&self.id)[..8].try_into().expect("8 of 32")
    }

    /// What a browser that logs in with it was logged in with.
    fn with(&self) -> With {
        With {
            uid: self.uid,
            id: self.short(),
            added: self.created,
        }
    }

    fn line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\n",
            hex(&self.id),
            hex(&self.uid),
            self.created,
            self.count,
            self.key.line()
        )
    }

    fn parse(line: &str) -> Option<Passkey> {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 7 {
            return None;
        }
        let id = bytes(f[0])?;
        (!id.is_empty() && id.len() <= MOST).then_some(())?;
        Some(Passkey {
            id,
            uid: from_hex(f[1])?,
            created: f[2].parse().ok()?,
            count: f[3].parse().ok()?,
            key: Public::of(f[4].parse().ok()?, bytes(f[5])?, bytes(f[6])?)?,
        })
    }
}

/// Hex of any length.
fn bytes(text: &str) -> Option<Vec<u8>> {
    let t = text.as_bytes();
    if !t.len().is_multiple_of(2) {
        return None;
    }
    t.chunks(2)
        .map(|p| from_hex::<1>(std::str::from_utf8(p).ok()?).map(|b| b[0]))
        .collect()
}

/// What a browser was logged in with: the account, and the passkey's id and
/// when it was added (seconds).
#[derive(Clone)]
pub(super) struct With {
    pub(super) uid: Uid,
    id: [u8; 8],
    added: u64,
}

/// A code that gives the program VyberWeb an account a browser is logged in
/// to ([`Service::claim`]).
pub(super) struct Claim {
    code: [u8; webb::CODE_LEN],
    until: u64,
    /// The browser it was shown in.
    browser: [u8; 32],
}

impl Claim {
    pub(super) fn browser(&self) -> &[u8; 32] {
        &self.browser
    }
}

/// How long such a code holds, in milliseconds.
pub const CLAIM_MS: u64 = 10 * 60 * 1000;
/// How many wrong ones an address may try in an hour. They cost the address
/// and not the account: whoever knows a name does not end its code
/// (granskning 0207, fynd 3). A code is one of 2^40, for ten minutes.
pub const WRONG_CLAIMS_HOUR: u32 = 10;
/// How long a passkey must have been the account's before a login with it
/// can replace a password, in seconds: whoever got a browser paired, or
/// borrows one, and adds a passkey of their own has given the person this
/// long to see it and to remove it (granskning 0207, fynd 1).
pub const SETTLED_S: u64 = 24 * 3600;

/// How long a person has to make one more passkey, in milliseconds.
const ADDING_MS: u64 = 5 * 60 * 1000;

/// No account's number: a request that is for whoever is logged in.
const ANYBODY: Uid = [0; 16];

/// The span an address's accounts are counted over, and what one with too
/// many is told.
const DAY_MS: u64 = 86_400_000;
const TODAY: &str = "too many accounts from this address today";

/// A name held for a browser while the person makes the passkey.
pub(super) struct Held {
    key: [u8; 32],
    /// The number the account will have: the passkey is made for it.
    uid: Uid,
    until: u64,
    from: IpAddr,
}

impl Held {
    /// Whether the name is still held at `now`.
    pub(super) fn holds(&self, now: u64) -> bool {
        self.until > now
    }
}

/// An account that is open in a browser: its number, the browser's web key,
/// and whether it was opened moments ago.
type Open = (Uid, [u8; 32], bool);

/// Base64 for URLs, without padding: how WebAuthn writes a challenge.
fn base64url(bytes: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| (n << 8) | u32::from(*b)) << (8 * (3 - c.len()));
        for i in 0..=c.len() {
            out.push(char::from(L[(n >> (18 - 6 * i)) as usize & 63]));
        }
    }
    out
}

impl Service {
    /// The origin a browser says a passkey was asked for at: this
    /// service's own page, over HTTPS, and over HTTP on this computer,
    /// where browsers let passkeys be tried.
    fn passkey_origin(&self) -> String {
        let name = self.passkey_site();
        let local = name == "localhost" || name.ends_with(".localhost");
        format!("{}://{}", if local { "http" } else { "https" }, self.host())
    }

    /// The name passkeys are made for (WebAuthn's RP ID): the host, without
    /// its port.
    pub fn passkey_site(&self) -> &str {
        let host = self.host();
        host.split(':').next().unwrap_or(host)
    }

    /// Whether the passkey `p` answered `challenge` here, now, with the
    /// person seen: what it says of itself and what the browser says it was
    /// asked, both signed. The count it gave.
    fn answered(
        &self,
        p: &Passkey,
        challenge: &[u8],
        said: &[u8],
        asked: &[u8],
        sig: &[u8],
    ) -> Option<u32> {
        // The browser writes this in one way (WebAuthn, 5.8.1.1), and this
        // much of it first: the purpose, the challenge and the origin.
        let head = format!(
            r#"{{"type":"webauthn.get","challenge":"{}","origin":"{}""#,
            base64url(challenge),
            self.passkey_origin()
        );
        let rest = asked.strip_prefix(head.as_bytes())?;
        if !matches!(rest.first(), Some(b',' | b'}')) {
            return None;
        }
        // Never from inside another site's page.
        let framed = br#""crossOrigin":true"#;
        if rest.windows(framed.len()).any(|w| w == framed) {
            return None;
        }
        if said.len() < 37 || said[..32] != Sha256::digest(self.passkey_site())[..] {
            return None;
        }
        // The person was there, and the device knew who: a key left in a
        // computer opens nothing by itself.
        const PRESENT: u8 = 1;
        const VERIFIED: u8 = 1 << 2;
        if said[32] & (PRESENT | VERIFIED) != PRESENT | VERIFIED {
            return None;
        }
        let count = u32::from_be_bytes(said[33..37].try_into().expect("4 bytes"));
        let message = [said, &Sha256::digest(asked)[..]].concat();
        p.key.signed(&message, sig).then_some(count)
    }

    /// Read [`PASSKEY_FILE`]: how many of its lines could not be read.
    pub(super) fn load_passkeys(&mut self) -> Result<usize, String> {
        let Some(dir) = &self.dir else {
            return Ok(0);
        };
        let path = dir.join(PASSKEY_FILE);
        let text = match std::fs::read(&path) {
            Ok(bytes) => String::from_utf8_lossy(&bytes).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut dropped = 0;
        for line in text.lines().filter(|l| !l.is_empty()) {
            match Passkey::parse(line) {
                Some(p) if !self.passkeys.iter().any(|q| q.id == p.id) => self.passkeys.push(p),
                _ => dropped += 1,
            }
        }
        Ok(dropped)
    }

    /// Change the passkeys, on disk with it: when the file cannot be
    /// written they are as they were.
    fn passkeys_be(&mut self, new: Vec<Passkey>) -> std::io::Result<()> {
        if let Some(dir) = &self.dir {
            let text: String = new.iter().map(Passkey::line).collect();
            let tmp = dir.join(format!("{PASSKEY_FILE}.tmp"));
            write_secret(&tmp, &text)?;
            std::fs::rename(&tmp, dir.join(PASSKEY_FILE))?;
            if let Ok(d) = std::fs::File::open(dir) {
                let _ = d.sync_all();
            }
        }
        self.passkeys = new;
        Ok(())
    }

    /// Forget the passkeys of the account `uid`.
    pub(super) fn passkeys_forget(&mut self, uid: &Uid) -> std::io::Result<()> {
        if !self.passkeys.iter().any(|p| &p.uid == uid) {
            return Ok(());
        }
        let left = self.passkeys.iter().filter(|p| &p.uid != uid);
        let left = left.cloned().collect();
        self.passkeys_be(left)
    }

    /// The name a browser signed for with its web key, and that key: what
    /// `pk-name` and the first part of `pk-register` have in common.
    fn named(&self, r: &mut R<'_>) -> Option<Result<(String, [u8; 32]), Answer>> {
        let name = std::str::from_utf8(r.str8()?).ok()?.to_string();
        let key: [u8; 32] = r.arr()?;
        if self.webb.is_none() {
            return Some(Err(refuse(503, webb::NO_WEBB)));
        }
        if VerifyingKey::from_bytes(&key).is_err() {
            return Some(Err(refuse(400, "malformed")));
        }
        if !name_ok(&name) || super::RESERVED.contains(&name.as_str()) {
            return Some(Err(refuse(400, "the name is not allowed")));
        }
        Some(Ok((name, key)))
    }

    /// `pk-name`: hold a name for this browser while the person makes the
    /// passkey, so that none is made for a name somebody has. The answer is
    /// the account's number, which the passkey is made for.
    pub(super) fn pk_name(
        &mut self,
        body: &[u8],
        mut r: R<'_>,
        now: u64,
        from: IpAddr,
    ) -> Option<Answer> {
        let named = self.named(&mut r)?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        let (name, key) = match named {
            Ok(named) => named,
            Err(no) => return Some(no),
        };
        if !self.signed(tag::PK_NAME, body, &key, &sig) {
            return Some(refuse(403, "the signature does not hold"));
        }
        if !self.take(&nonce, now) {
            return Some(refuse(403, "the nonce does not hold"));
        }
        self.held_names.retain(|_, h| h.holds(now) && h.key != key);
        if self.by_name.contains_key(&name) || self.held_names.contains_key(&name) {
            return Some(refuse(409, "the name is taken"));
        }
        if self.held_names.values().filter(|h| h.from == from).count() >= NAMES_PER_ADDRESS {
            return Some(refuse(429, "too many names wait for this address"));
        }
        // Said before the person makes a passkey for an account they would
        // not get (granskning 0206, fynd 7); `pk-register` counts it.
        let made = self.made.get(&from).filter(|w| now < w.since + DAY_MS);
        if made.is_some_and(|w| w.n >= self.limits.registers_per_address_day) {
            return Some(refuse(429, TODAY));
        }
        if self.held_names.len() >= self.limits.remembered {
            return Some(refuse(503, "too many names wait"));
        }
        let uid = self.new_uid();
        let until = now + NAME_MS;
        self.held_names.insert(
            name,
            Held {
                key,
                uid,
                until,
                from,
            },
        );
        let mut w = W::new();
        w.u8(VERSION).put(&uid);
        Some(ok(w))
    }

    /// `pk-register`: the account a name is held for, with the passkey the
    /// person made, and the browser paired with it.
    pub(super) fn pk_register(
        &mut self,
        body: &[u8],
        mut r: R<'_>,
        now: u64,
        from: IpAddr,
    ) -> Option<Answer> {
        let named = self.named(&mut r)?;
        let (id, public) = Service::credential(&mut r)?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        let (name, key) = match named {
            Ok(named) => named,
            Err(no) => return Some(no),
        };
        if !self.signed(tag::PK_REGISTER, body, &key, &sig) {
            return Some(refuse(403, "the signature does not hold"));
        }
        if !self.take(&nonce, now) {
            return Some(refuse(403, "the nonce does not hold"));
        }
        let Some(uid) = self
            .held_names
            .get(&name)
            .filter(|h| h.key == key && h.holds(now))
            .map(|h| h.uid)
        else {
            return Some(refuse(410, "the name is not held any more: begin again"));
        };
        if self.passkeys.iter().any(|p| p.id == id) {
            return Some(refuse(409, "the passkey is another account's"));
        }
        let (most, room) = (
            self.limits.registers_per_address_day,
            self.limits.remembered,
        );
        if !within(&mut self.made, from, now, DAY_MS, most, room) {
            return Some(refuse(429, TODAY));
        }
        if self.accounts.len() >= self.limits.accounts {
            return Some(refuse(507, "no room for more accounts"));
        }
        self.held_names.remove(&name);
        let account = Account {
            uid,
            name,
            live: Some(self.nobodys(now)),
        };
        // The passkey first: one of an account that is not there opens
        // nothing, and an account that nothing opens is never made.
        let mut all = self.passkeys.clone();
        all.push(Passkey {
            id,
            uid,
            key: public,
            created: now / 1000,
            count: 0,
        });
        if self.passkeys_be(all).is_err() {
            return Some(refuse(500, "the account could not be kept"));
        }
        if self.append(&account).is_err() {
            let _ = self.passkeys_forget(&uid);
            return Some(refuse(500, "the account could not be kept"));
        }
        self.keep(account);
        let answer = self.opened(uid, key, now);
        let with = self.passkeys.iter().find(|p| p.uid == uid);
        if let Some(with) = with.map(Passkey::with).filter(|_| answer.status == 200) {
            self.by_passkey.insert(key, with);
        }
        Some(answer)
    }

    /// What an account without a password has where one has its keys: two
    /// public keys whose secrets are gone when this returns, and bytes that
    /// open with nothing. To whoever asks about the name it looks like any
    /// other.
    fn nobodys(&mut self, now: u64) -> Live {
        let mut key = || {
            let mut seed = [0u8; 32];
            (self.random)(&mut seed);
            SigningKey::from_bytes(&seed).verifying_key().to_bytes()
        };
        let (auth, key) = (key(), key());
        let mut salt = [0u8; 16];
        let mut sealed = [0u8; SEALED];
        (self.random)(&mut salt);
        (self.random)(&mut sealed);
        Live {
            kdf: self.limits.kdf,
            salt,
            auth,
            key,
            sealed,
            created: now / 1000,
            level: level::PASSKEY,
        }
    }

    /// The id and the public half of a new passkey, from a request.
    fn credential(r: &mut R<'_>) -> Option<(Vec<u8>, Public)> {
        let id = r.bytes16()?.to_vec();
        let kind = r.u8()?;
        let public = Public::read(kind, r)?;
        (!id.is_empty() && id.len() <= MOST).then_some((id, public))
    }

    /// Pair the browser of web key `key` with `uid`: it is open from now.
    fn opened(&mut self, uid: Uid, key: [u8; 32], now: u64) -> Answer {
        if self.pair(uid, key, None, now).is_err() {
            return refuse(500, "the pairing could not be kept");
        }
        let mut w = W::new();
        w.u8(VERSION);
        ok(w)
    }

    /// `pk-login`: a passkey answered the nonce and this browser's web key,
    /// and the browser is the account's. The web key signs the request, so
    /// that nobody logs in a browser but itself (granskning 0206, fynd 9).
    /// `want` is the account the page is for, when it is for one: another's
    /// passkey then logs nobody in ([`Service::by_browser`]).
    pub(super) fn pk_login(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let want: Uid = r.arr()?;
        let key: [u8; 32] = r.arr()?;
        let id = r.bytes16()?;
        let said = r.bytes16()?;
        let asked = r.bytes16()?;
        let sig = r.bytes16()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let own: [u8; 64] = r.arr()?;
        if !r.done() || [id, said, asked, sig].iter().any(|b| b.len() > 2 * MOST) {
            return None;
        }
        if self.webb.is_none() {
            return Some(refuse(503, webb::NO_WEBB));
        }
        if !self.signed(tag::PK_LOGIN, body, &key, &own) {
            return Some(refuse(403, "the signature does not hold"));
        }
        if !self.take(&nonce, now) {
            return Some(refuse(403, "the nonce does not hold"));
        }
        let no = || refuse(403, "the passkey opens no account here");
        let Some(at) = self.passkeys.iter().position(|p| p.id == id) else {
            return Some(no());
        };
        let p = self.passkeys[at].clone();
        let lives = self.accounts.get(&p.uid).is_some_and(|a| a.live.is_some());
        let challenge = [&nonce[..], &key].concat();
        let count = self.answered(&p, &challenge, said, asked, sig);
        let Some(count) = count.filter(|_| lives) else {
            return Some(no());
        };
        if want != ANYBODY && want != p.uid {
            return Some(refuse(409, "the passkey is another account's"));
        }
        // One that counts and has not counted on is a copy of itself
        // (WebAuthn, 6.1.1).
        if (count, p.count) != (0, 0) {
            if count <= p.count {
                return Some(no());
            }
            let mut all = self.passkeys.clone();
            all[at].count = count;
            if self.passkeys_be(all).is_err() {
                return Some(refuse(500, "the passkey could not be kept"));
            }
        }
        let answer = self.opened(p.uid, key, now);
        if answer.status == 200 {
            self.by_passkey.insert(key, p.with());
        }
        Some(answer)
    }

    /// The account of the browser that signed `body` with its web key and
    /// `tag`, and whether it was opened moments ago.
    ///
    /// Before the key stands the number of the account the page is showing,
    /// or [`ANYBODY`]: a page that was left open while somebody else logged
    /// in here does nothing with their account (granskning 0206, fynd 2).
    fn by_browser(
        &mut self,
        tag: &[u8],
        body: &[u8],
        mut r: R<'_>,
        now: u64,
    ) -> Option<Result<Open, Answer>> {
        let want: Uid = r.arr()?;
        let key: [u8; 32] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        if !self.signed(tag, body, &key, &sig) {
            return Some(Err(refuse(403, "the signature does not hold")));
        }
        if !self.take(&nonce, now) {
            return Some(Err(refuse(403, "the nonce does not hold")));
        }
        self.prune(now);
        let paired = self.pairings.iter().find(|p| p.key == key).cloned();
        let Some(p) = paired.filter(|p| {
            let account = self.accounts.get(&p.uid);
            account.is_some_and(|a| a.live.is_some())
        }) else {
            return Some(Err(refuse(410, "this browser is not paired: begin again")));
        };
        if want != ANYBODY && want != p.uid {
            return Some(Err(refuse(412, "another account is logged in here now")));
        }
        let has = self.passkeys.iter().any(|k| k.uid == p.uid);
        let span = if has { FRESH_PASSKEY_S } else { FRESH_S };
        let fresh = now / 1000 < p.approved + span;
        Some(Ok((p.uid, key, fresh)))
    }

    /// Who asks the service's own site for something with `body`: `asked`
    /// bytes that say what, the account the page shows, the browser's web
    /// key, a nonce of this service's and the key's signature over them. The account, its name,
    /// and whether the browser was opened moments ago. For the site's
    /// server, which does what is asked.
    pub fn browser(
        &mut self,
        body: &[u8],
        asked: usize,
        now: u64,
    ) -> Result<(Uid, String, bool), Answer> {
        let malformed = || refuse(400, "malformed");
        let rest = body.get(asked..).ok_or_else(malformed)?;
        let who = self.by_browser(tag::SITE, body, R(rest), now);
        let (uid, _, fresh) = who.ok_or_else(malformed)??;
        let name = self.accounts[&uid].name.clone();
        Ok((uid, name, fresh))
    }

    /// `pk-adding`: the person is about to make one more passkey, in a
    /// browser opened moments ago. That may take longer than moments, with
    /// another telephone and its camera, so `pk-add` from this browser is
    /// good for [`ADDING_MS`] from here (granskning 0207, fynd 11).
    pub(super) fn pk_adding(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let (_, key, fresh) = match self.by_browser(tag::PK_ADDING, body, r, now)? {
            Ok(who) => who,
            Err(no) => return Some(no),
        };
        if !fresh {
            return Some(refuse(401, "log in again first"));
        }
        self.adding.retain(|_, until| now < *until);
        self.adding.insert(key, now + ADDING_MS);
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }

    /// `pk-add`: one more passkey for the account, from a browser opened
    /// moments ago.
    pub(super) fn pk_add(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let (id, public) = Service::credential(&mut r)?;
        let (uid, key, fresh) = match self.by_browser(tag::PK_ADD, body, r, now)? {
            Ok(who) => who,
            Err(no) => return Some(no),
        };
        let begun = self.adding.remove(&key).is_some_and(|until| now < until);
        if !fresh && !begun {
            return Some(refuse(401, "log in again first"));
        }
        if self.passkeys.iter().any(|p| p.id == id) {
            return Some(refuse(409, "the passkey is here already"));
        }
        if self.passkeys.iter().filter(|p| p.uid == uid).count() >= PASSKEYS {
            return Some(refuse(
                409,
                "the account has ten passkeys: remove one first",
            ));
        }
        let mut all = self.passkeys.clone();
        all.push(Passkey {
            id,
            uid,
            key: public,
            created: now / 1000,
            count: 0,
        });
        Some(if self.passkeys_be(all).is_err() {
            refuse(500, "the passkey could not be kept")
        } else {
            let mut w = W::new();
            w.u8(VERSION);
            ok(w)
        })
    }

    /// `pk-list`: what the account has, for the person's own page: how sure
    /// the service is of it, whether this browser was opened moments ago,
    /// each passkey (its name here and when it was added) and each browser
    /// (its name here, when it was opened, when it ends, and whether it is
    /// this one).
    pub(super) fn pk_list(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let (uid, key, fresh) = match self.by_browser(tag::PK_LIST, body, r, now)? {
            Ok(who) => who,
            Err(no) => return Some(no),
        };
        let level = self.accounts[&uid].live.as_ref().map_or(0, |l| l.level);
        let mut w = W::new();
        w.u8(VERSION).u8(level).u8(u8::from(fresh));
        let mine: Vec<&Passkey> = self.passkeys.iter().filter(|p| p.uid == uid).collect();
        w.u8(mine.len() as u8);
        for p in mine {
            // Its own id too, so that the browser can say no to a second one
            // in the same device, which would write over the first there.
            w.put(&p.short()).u64(p.created).bytes16(&p.id);
        }
        let open: Vec<&webb::Pairing> = self.pairings.iter().filter(|p| p.uid == uid).collect();
        w.u8(open.len() as u8);
        for p in open {
            w.put(&p.id)
                .u64(p.approved)
                .u64(p.approved + webb::PAIRING_S)
                .u8(u8::from(p.key == key));
        }
        Some(ok(w))
    }

    /// `pk-code`: a code the program VyberWeb takes the account with
    /// ([`Service::claim`]), for a browser opened moments ago. For an
    /// account that has a password already only when it was opened with a
    /// passkey the account has had for [`SETTLED_S`]: 409 for a newer one.
    pub(super) fn pk_code(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let (uid, browser, fresh) = match self.by_browser(tag::PK_CODE, body, r, now)? {
            Ok(who) => who,
            Err(no) => return Some(no),
        };
        if !fresh {
            return Some(refuse(401, "log in again first"));
        }
        // Another password in place of one is the whole account, and the
        // one who had it is out: for whoever has had a passkey here a while,
        // and never for a browser that was paired with a code.
        if !self.without_password(&uid) {
            if let Err(no) = self.stands(&uid, &browser, None, now) {
                return Some(no);
            }
        }
        self.claims.retain(|_, c| c.until > now);
        let mut raw = [0u8; webb::CODE_LEN];
        (self.random)(&mut raw);
        let code = raw.map(|b| webb::CODE_ALPHABET[usize::from(b & 31)]);
        self.claims.insert(
            uid,
            Claim {
                code,
                until: now + CLAIM_MS,
                browser,
            },
        );
        let mut w = W::new();
        w.u8(VERSION).put(&code);
        Some(ok(w))
    }

    /// Whether the browser of web key `key` was logged in with a passkey
    /// that may decide over the ways into the account `uid`: one that has
    /// been the account's for [`SETTLED_S`], that the account was made with,
    /// or that was there no later than what it decides over, added at `than`. Without this a browser
    /// that was let in once could add a passkey of its own and put the
    /// person out (granskning 0206, fynd 24; 0207, fynd 1).
    fn stands(&self, uid: &Uid, key: &[u8; 32], than: Option<u64>, now: u64) -> Result<(), Answer> {
        let new = || refuse(425, "it takes a passkey that is a day old");
        let Some(with) = self.by_passkey.get(key).filter(|w| w.uid == *uid) else {
            return Err(match self.passkeys.iter().any(|p| p.uid == *uid) {
                true => refuse(401, "log in with a passkey first"),
                false => new(),
            });
        };
        let settled = now / 1000 >= with.added + SETTLED_S;
        let live = self.accounts.get(uid).and_then(|a| a.live.as_ref());
        let first = live.is_some_and(|l| with.added <= l.created);
        match settled || first || than.is_some_and(|t| with.added <= t) {
            true => Ok(()),
            false => Err(new()),
        }
    }

    fn without_password(&self, uid: &Uid) -> bool {
        let live = self.accounts.get(uid).and_then(|a| a.live.as_ref());
        live.is_some_and(|l| l.level == level::PASSKEY)
    }

    /// `claim`: the account `name` gets a password and an identity, both
    /// made in the program that asks, for a code the person was shown in a
    /// browser logged in there. As `register`, with the code before the
    /// nonce. Its number and its passkeys are as they were.
    ///
    /// An account made in a browser had neither and is opened with either
    /// from now on. One that had a password has another now, and the
    /// identity it had is nobody's: whoever had it, by knowing the old
    /// password or by having taken its file, is out, and so is every
    /// browser but the one the code was shown in.
    pub(super) fn claim(
        &mut self,
        body: &[u8],
        mut r: R<'_>,
        now: u64,
        from: IpAddr,
    ) -> Option<Answer> {
        let name = std::str::from_utf8(r.str8()?).ok()?.to_string();
        let kdf = crate::Kdf::read(&mut r)?;
        let salt: [u8; 16] = r.arr()?;
        let auth: [u8; 32] = r.arr()?;
        let key: [u8; 32] = r.arr()?;
        let sealed: [u8; SEALED] = r.arr()?;
        let code: [u8; webb::CODE_LEN] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        if kdf != self.limits.kdf {
            return Some(refuse(400, super::COST));
        }
        if auth == key || VerifyingKey::from_bytes(&auth).is_err() {
            return Some(refuse(400, "malformed"));
        }
        if !self.signed(tag::CLAIM, body, &key, &sig) {
            return Some(refuse(403, "the signature does not hold"));
        }
        if !self.take(&nonce, now) {
            return Some(refuse(403, "the nonce does not hold"));
        }
        let hour = 3_600_000;
        let tried = self.claims_wrong.get(&from);
        if tried.is_some_and(|w| now < w.since + hour && w.n >= WRONG_CLAIMS_HOUR) {
            return Some(refuse(429, "too many wrong codes: wait"));
        }
        let uid = self.by_name.get(&name).copied();
        let live = |uid: &Uid| self.accounts.get(uid).is_some_and(|a| a.live.is_some());
        let paired = |uid: &Uid, key: &[u8; 32]| {
            let mut all = self.pairings.iter();
            all.any(|p| p.uid == *uid && p.key == *key)
        };
        let good = uid.filter(live).and_then(|uid| {
            let c = self.claims.get(&uid)?;
            let holds = c.until > now && c.code == code && paired(&uid, &c.browser);
            holds.then_some((uid, c.browser))
        });
        // The same words for a name nobody has, one that asked for no code
        // and one whose code is another.
        let Some((uid, browser)) = good else {
            let room = self.limits.remembered;
            within(&mut self.claims_wrong, from, now, hour, u32::MAX, room);
            return Some(refuse(410, "the code does not hold: get a new one"));
        };
        self.claims.remove(&uid);
        let replaces = !self.without_password(&uid);
        if replaces && self.unpair(|p| p.uid == uid && p.key != browser).is_err() {
            return Some(refuse(500, "the browsers could not be logged out"));
        }
        let before = self.accounts[&uid].clone();
        let mut account = before.clone();
        let live = Live {
            kdf,
            salt,
            auth,
            key,
            sealed,
            created: before.live.as_ref().map_or(now / 1000, |l| l.created),
            level: level::PASSWORD,
        };
        account.live = Some(live.clone());
        let cert = self.cert(&account, &live, now);
        self.keep(account);
        if self.rewrite().is_err() {
            self.keep(before);
            return Some(refuse(500, "the account could not be kept"));
        }
        self.replaced.extend(replaces.then_some(uid));
        // Wrong tries at the old password say nothing of the new one.
        self.failed.remove(&uid);
        let mut w = W::new();
        w.u8(VERSION).put(&cert);
        Some(ok(w))
    }

    /// The accounts whose password a `claim` has replaced since this was
    /// last asked: the site's server ends what the old one had opened
    /// there, as after `password`.
    pub fn replaced(&mut self) -> Vec<Uid> {
        std::mem::take(&mut self.replaced)
    }

    /// `pk-remove`: a passkey (0), a browser (1) or every browser but this
    /// one (2). A passkey only from a browser opened moments ago, and never
    /// the last way into the account.
    pub(super) fn pk_remove(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let what = r.u8().filter(|w| *w <= 2)?;
        let id: [u8; 8] = r.arr()?;
        let (uid, key, fresh) = match self.by_browser(tag::PK_REMOVE, body, r, now)? {
            Ok(who) => who,
            Err(no) => return Some(no),
        };
        let done = match what {
            0 => {
                if !fresh {
                    return Some(refuse(401, "log in again first"));
                }
                let mine = |p: &&Passkey| p.uid == uid;
                let level = self.accounts[&uid].live.as_ref().map_or(0, |l| l.level);
                if level == level::PASSKEY && self.passkeys.iter().filter(mine).count() < 2 {
                    return Some(refuse(409, "it is the only way into the account"));
                }
                let of = self.passkeys.iter().find(|p| mine(p) && p.short() == id);
                if let Some(added) = of.map(|p| p.created) {
                    if let Err(no) = self.stands(&uid, &key, Some(added), now) {
                        return Some(no);
                    }
                }
                let left = self
                    .passkeys
                    .iter()
                    .filter(|p| p.uid != uid || p.short() != id);
                let left = left.cloned().collect();
                // Whoever came in with it is out with it, but for the one
                // who removes it.
                let others: Vec<[u8; 32]> = self
                    .by_passkey
                    .iter()
                    .filter(|(k, w)| **k != key && w.uid == uid && w.id == id)
                    .map(|(k, _)| *k)
                    .collect();
                self.passkeys_be(left)
                    .and_then(|()| self.unpair(|p| others.contains(&p.key)))
            }
            1 => self.unpair(|p| p.uid == uid && p.id == id),
            _ => self.unpair(|p| p.uid == uid && p.key != key),
        };
        Some(if done.is_err() {
            refuse(500, "it could not be removed")
        } else {
            let mut w = W::new();
            w.u8(VERSION);
            ok(w)
        })
    }

    /// `pk-delete`: the account removed, from a browser opened moments ago.
    /// The answer is its number, for whoever kept things under it.
    pub(super) fn pk_delete(&mut self, body: &[u8], r: R<'_>, now: u64) -> Option<Answer> {
        let (uid, key, fresh) = match self.by_browser(tag::PK_DELETE, body, r, now)? {
            Ok(who) => who,
            Err(no) => return Some(no),
        };
        if !fresh {
            return Some(refuse(401, "log in again first"));
        }
        // An account that the program has too is not a new passkey's to
        // remove; one made in a browser is its first passkey's from the
        // beginning.
        let first = self.passkeys.iter().filter(|p| p.uid == uid);
        let first = first.map(|p| p.created).min();
        let than = first.filter(|_| self.without_password(&uid));
        if let Err(no) = self.stands(&uid, &key, than, now) {
            return Some(no);
        }
        Some(match self.removed(&uid) {
            Ok(()) => {
                let mut w = W::new();
                w.u8(VERSION).put(&uid);
                ok(w)
            }
            Err(no) => no,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_as_webauthn_writes_it() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg"),
            (b"fo", "Zm8"),
            (b"foo", "Zm9v"),
            (b"\xff\xfe\xfd\xfc", "__79_A"),
        ] {
            assert_eq!(base64url(bytes), text);
        }
    }

    /// RS256, which Windows Hello on an older computer has and nothing
    /// else: OpenSSL's signature over a few words, with a key made for it.
    #[test]
    fn an_rsa_signature_from_elsewhere_holds() {
        let n = "c025a46b4a0f67090e8e1b265eba3d02813b7aa2814bd8394d8e560f6a515b26cecfcf530a0ca077d9af99a0\
         33b04dff4d39d8922f8ef8060860aff681035dfe672336e9f06b495f4418bb73985a3e581da19a40cd9e01fe\
         22f98d4c53466e35989c9dd297d5c5e8efe08250c73eeac166b26eee99ce93b7af6236d494b1ae36b266e0eb\
         9fef22b3c4848d2e16b8a5363a89e529c8329e619ae75453e1049c607974c4b9ed35a0f83a5d7ac7efe7fbe1\
         871c88fcc7ca80b3485d85c27b26a035558fd79c40986940e55ad0296885d47d7bbfa87025f7b99a926fb4f9\
         369d61f8d44873c49e3b2ee58198bd094e48c4d807b761212df150d59c8e63c2fea321e5";
        let sig = "038882735bfe8caf1ebc831f796dafb5a9fe43a9e6b4175ef9375b25e3926bb2b6fde996186c3cc0c301c702\
         83addefb98698a3a53e53eab362a9d501c8c1a813d4db648916e78cd5110ba822238c62d37eeb9aa2380d693\
         4f6dce8e51c1c7bf46f85571e9bd09347230a016fba899a3a7b381cd8152f93d6aaee6d1846fcd08f1b61e21\
         a46feb87e5afde364986a37f41fe0714128913e2851de2a3abf0976041c4171cf7aa7825eb9ba5c95bbd0bc7\
         af82337b3e829f7a31db08d655f7de61f50a7adbc359a29864f7de7cfb947df4d853f70aec76ddaa98359391\
         944eba586e6021b628b2c248c088b7e3a79d09a115360aee8eaea92325945fc4711ae872";
        let key = Public::of(2, bytes(n).unwrap(), vec![1, 0, 1]).unwrap();
        let mut sig = bytes(sig).unwrap();
        assert!(key.signed(b"vy passkey vector", &sig));
        assert!(!key.signed(b"vy passkey vectos", &sig));
        sig[9] ^= 1;
        assert!(!key.signed(b"vy passkey vector", &sig));
    }

    #[test]
    fn a_line_is_read_back_and_a_bad_one_is_not() {
        let mut p = Passkey {
            id: vec![1, 2, 3],
            uid: [7; 16],
            key: Public::P256([&[4u8][..], &[9; 64]].concat()),
            created: 5,
            count: 6,
        };
        assert_eq!(
            Passkey::parse(p.line().trim_end_matches('\n')),
            Some(p.clone())
        );
        p.key = Public::Rsa(vec![200; 256], vec![1, 0, 1]);
        assert_eq!(
            Passkey::parse(p.line().trim_end_matches('\n')),
            Some(p.clone())
        );
        for bad in [
            Public::P256([&[2u8][..], &[9; 64]].concat()),
            Public::Rsa(vec![200; 128], vec![3]),
        ] {
            p.key = bad;
            assert_eq!(Passkey::parse(p.line().trim_end_matches('\n')), None);
        }
    }
}
