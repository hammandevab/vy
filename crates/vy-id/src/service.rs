//! An ID service: the accounts, and what it answers (docs/identitet/README.md).
//!
//! It keeps, for each account, a name, how the password becomes a key
//! ([`Kdf`] and a salt), the public half of the key the password gives,
//! the identity's public key, and the identity key sealed under the
//! password. It never has a password, a key that opens the seal or an
//! identity key: what it holds proves nothing to anyone but itself, and a
//! copy of it lets nobody in without first guessing a password at the
//! price [`Kdf`] sets.
//!
//! Everything it believes is signed: a new account by the identity key it
//! names, a login by the key the password gives, and what an account asks
//! for later by its identity key. Each over a nonce the service made a
//! moment before and takes once, so that nothing overheard is worth
//! anything again.
//!
//! The service is asked with [`Service::reply`], which takes the time and
//! the asker's address from its caller and reads no clock: `vy-serve`
//! routes `/_vy/id/<verb>` here, and a test asks directly.

use crate::wire::{R, W};
use crate::{
    from_hex, hex, level, name_ok, signed_by, tag, verify_assertion, Cert, Issuer, Kdf, Uid,
    MAX_BODY, VERSION,
};
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::hash::Hash;
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{IpAddr, Ipv6Addr};
use std::path::{Path, PathBuf};

/// A nonce as it travels: 16 random bytes, when it stops holding
/// (milliseconds since 1970) and the service's signature over both.
pub const NONCE: usize = 16 + 8 + 64;
/// An identity key as it is kept: the seal's nonce, the 32 sealed bytes
/// and the seal's tag.
pub const SEALED: usize = 12 + 32 + 16;

mod pass;
mod passkey;
mod webb;
pub use pass::PASS_S;
pub use passkey::{
    FRESH_PASSKEY_S, FRESH_S, MAX_PASSKEY_BODY, NAMES_PER_ADDRESS, NAME_MS, PASSKEYS, PASSKEY_FILE,
    SETTLED_S,
};
pub use webb::{
    CODES_PER_ADDRESS, CODE_ALPHABET, CODE_LEN, CODE_MS, PAIRINGS, PAIRING_S, WAITS_PER_ADDRESS,
    WEBB_CERT_S, WEBB_FILE, WRONG_CODES_HOUR,
};

/// Where the service's signing key is kept in its directory.
pub const KEY_FILE: &str = "issuer.key";
/// Where the accounts are kept.
pub const ACCOUNTS_FILE: &str = "accounts.log";
/// The file a service holds locked while it has the directory: two
/// services on one directory would each write the accounts from what it
/// has in memory, over what the other added.
pub const LOCK_FILE: &str = "lock";

/// Names nobody may take: they read as the service's own voice.
const RESERVED: &[&str] = &[
    "admin",
    "administrator",
    "anonymous",
    "bot",
    "host",
    "mod",
    "moderator",
    "null",
    "root",
    "server",
    "support",
    "system",
    "vy",
    "vyid",
    "vy_id",
    "vyber",
    "vyberweb",
    "vyber_web",
    "viberand",
];

/// What a service allows.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// The most accounts.
    pub accounts: usize,
    /// The most requests from one address in a minute: a school or a mobile
    /// network may have one between them all, and a page asks some ten times.
    pub per_address_minute: u32,
    /// The most accounts made from one address in a day.
    pub registers_per_address_day: u32,
    /// How many logins in a row may fail for a name before it must wait.
    pub login_failures: u32,
    /// The first wait in milliseconds; each failure after doubles it.
    pub lock_ms: u64,
    /// The longest wait.
    pub lock_max_ms: u64,
    /// How long a nonce holds, in milliseconds.
    pub nonce_ms: u64,
    /// How long a certificate holds, in seconds.
    pub cert_s: u64,
    /// The least time between two new passwords for one account, in
    /// milliseconds: each has the accounts written anew.
    pub password_ms: u64,
    /// The most of each thing remembered for the limits above: used
    /// nonces, addresses, and names without an account that failed.
    pub remembered: usize,
    /// The most nonces that are remembered as taken, for as long as they
    /// would hold: full, it is some 25 MB, and nobody logs in. It is all
    /// addresses' together, so it is larger than the others: filling it
    /// takes some 900 networks at [`Limits::per_address_minute`] each
    /// (granskning 0206, fynd 20).
    pub used: usize,
    /// What a password costs to turn into a key at this service: every
    /// account is made with it and every new password, so that how a
    /// name's password becomes a key says nothing of whether the name
    /// has an account.
    pub kdf: Kdf,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            accounts: 100_000,
            per_address_minute: 600,
            registers_per_address_day: 40,
            login_failures: 5,
            lock_ms: 30_000,
            lock_max_ms: 3_600_000,
            nonce_ms: 120_000,
            cert_s: 7 * 24 * 3600,
            password_ms: 60_000,
            remembered: 65_536,
            used: 1 << 20,
            kdf: Kdf::DEFAULT,
        }
    }
}

/// What the service answers: an HTTP status and a body. A body after a
/// status other than 200 is a few words in English on why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answer {
    /// 200, or why not.
    pub status: u16,
    /// The answer.
    pub body: Vec<u8>,
}

/// What a request for an account or a new password is refused with when
/// its password was not turned into a key at the service's cost.
const COST: &str = "the password's key is not made at the cost this service says";

/// What is asked of the service that has the accounts, and of no site that
/// takes them from it.
const OWN_VERBS: [&str; 17] = [
    "params",
    "register",
    "login",
    "renew",
    "password",
    "delete",
    "pk-name",
    "pk-register",
    "pk-login",
    "pk-adding",
    "pk-add",
    "pk-list",
    "pk-remove",
    "pk-delete",
    "pk-code",
    "claim",
    "pass",
];

/// The most bytes of a request `verb`'s body: more for those that carry a
/// passkey than for the rest ([`MAX_BODY`]).
pub fn max_body(verb: &str) -> usize {
    if verb.starts_with("pk-") {
        MAX_PASSKEY_BODY
    } else {
        MAX_BODY
    }
}

fn refuse(status: u16, why: &str) -> Answer {
    Answer {
        status,
        body: why.as_bytes().to_vec(),
    }
}

fn ok(body: W) -> Answer {
    Answer {
        status: 200,
        body: body.0,
    }
}

/// One account.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Account {
    uid: Uid,
    name: String,
    /// `None` when the account is removed: the name stays taken, and
    /// nothing else of it is kept.
    live: Option<Live>,
}

/// What a living account has.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Live {
    kdf: Kdf,
    salt: [u8; 16],
    /// The public half of the key the password gives.
    auth: [u8; 32],
    /// The identity's public key.
    key: [u8; 32],
    sealed: [u8; SEALED],
    created: u64,
    level: u8,
}

impl Account {
    /// One line of [`ACCOUNTS_FILE`].
    fn line(&self) -> String {
        match &self.live {
            None => format!("0\t{}\t{}\n", hex(&self.uid), self.name),
            Some(l) => format!(
                "1\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                hex(&self.uid),
                self.name,
                l.kdf.m_kib,
                l.kdf.t,
                l.kdf.p,
                hex(&l.salt),
                hex(&l.auth),
                hex(&l.key),
                hex(&l.sealed),
                l.created,
                l.level
            ),
        }
    }

    fn parse(line: &str) -> Option<Account> {
        let f: Vec<&str> = line.split('\t').collect();
        let uid = from_hex(f.get(1)?)?;
        let name = f.get(2)?.to_string();
        if !name_ok(&name) {
            return None;
        }
        let live = match (f[0], f.len()) {
            ("0", 3) => None,
            ("1", 12) => Some(Live {
                kdf: Kdf {
                    m_kib: f[3].parse().ok()?,
                    t: f[4].parse().ok()?,
                    p: f[5].parse().ok()?,
                },
                salt: from_hex(f[6])?,
                auth: from_hex(f[7])?,
                key: from_hex(f[8])?,
                sealed: from_hex(f[9])?,
                created: f[10].parse().ok()?,
                level: f[11].parse().ok()?,
            }),
            _ => return None,
        };
        Some(Account { uid, name, live })
    }

    /// What a line that is not whole still says, when its beginning can
    /// be read: that the number and the name are somebody's. They stay
    /// taken, as a removed account's do.
    fn taken(line: &str) -> Option<Account> {
        let mut f = line.split('\t');
        let _kind = f.next()?;
        let uid = from_hex(f.next()?)?;
        let name = f.next()?.to_string();
        name_ok(&name).then_some(Account {
            uid,
            name,
            live: None,
        })
    }
}

/// So many of something since a moment.
#[derive(Clone, Copy, Default)]
struct Window {
    since: u64,
    n: u32,
}

/// A name's failed logins.
#[derive(Clone, Copy, Default)]
struct Failed {
    n: u32,
    /// No login for the name before this.
    until: u64,
}

/// Where a service's randomness comes from: the operating system's, or
/// a test's.
pub type Random = Box<dyn FnMut(&mut [u8]) + Send>;

/// An ID service.
pub struct Service {
    host: String,
    key: SigningKey,
    public: [u8; 32],
    limits: Limits,
    random: Random,
    dir: Option<PathBuf>,
    accounts: HashMap<Uid, Account>,
    by_name: HashMap<String, Uid>,
    /// Nonces taken, until they would have stopped holding anyway.
    used: HashMap<[u8; 16], u64>,
    /// When this service was first asked. Which nonces were taken before
    /// a restart is forgotten with it, so a nonce from before is not
    /// taken at all.
    born: Option<u64>,
    /// The lines of accounts that could not be read, as they stood: such an
    /// account opens for nobody, and is not a removed one.
    unread: HashMap<Uid, String>,
    /// When each account last got a new password, since the start.
    changed: HashMap<Uid, u64>,
    asked: HashMap<IpAddr, Window>,
    made: HashMap<IpAddr, Window>,
    /// Failed logins for the names that are somebody's, by account:
    /// there are no more of those than accounts, and no other name's
    /// failures can take their place.
    failed: HashMap<Uid, Failed>,
    /// And for the names that are nobody's, which wait like the others
    /// so that they are not told from them: as many as are remembered.
    failed_unknown: HashMap<String, Failed>,
    /// The issuer of web certificates, when the operator has given it a
    /// key of its own (docs/webb/W4.md, step C; SPEC-7.2.7): without one
    /// no browser is paired and no web certificate is made.
    webb: Option<webb::Issuer>,
    /// The browsers paired with an account, kept in [`WEBB_FILE`].
    pairings: Vec<webb::Pairing>,
    /// The codes given to browsers and not yet approved, by code.
    codes: HashMap<[u8; CODE_LEN], webb::Pending>,
    /// The wrong codes each account has given lately.
    wrong: HashMap<Uid, Window>,
    /// The passkeys of the accounts, kept in [`PASSKEY_FILE`].
    passkeys: Vec<passkey::Passkey>,
    /// The names held while the person makes a passkey, by name.
    held_names: HashMap<String, passkey::Held>,
    /// The codes that give the program an account made in a browser.
    claims: HashMap<Uid, passkey::Claim>,
    /// Wrong ones of them, by the address that tried.
    claims_wrong: HashMap<IpAddr, Window>,
    /// The browsers whose person is making one more passkey, by web key,
    /// and until when they may bring it ([`Service::pk_adding`]).
    adding: HashMap<[u8; 32], u64>,
    /// What each browser was logged in with, by its web key, when that was
    /// a passkey. Not after a restart: the person logs in again.
    by_passkey: HashMap<[u8; 32], passkey::With>,
    /// Whose password a `claim` has replaced ([`Service::replaced`]).
    replaced: Vec<Uid>,
    /// Each address's `webb-wait`s this minute: a limit of their own, so
    /// that a browser waiting for its code takes nothing from what the
    /// address may ask of the service else.
    waited: HashMap<IpAddr, Window>,
    /// The service whose accounts this site takes in place of any of its
    /// own ([`Service::trust`]).
    trusted: Option<Trusted>,
    /// The lock on the directory, held as long as the service is.
    _lock: Option<std::fs::File>,
}

/// Another ID service, that a site takes accounts from.
struct Trusted {
    host: String,
    key: [u8; 32],
}

/// The number the account `uid` of the ID service `host` has on a site that
/// takes accounts from it: a number is unique at the service that gave it
/// alone, so what a site keeps goes by the two together.
pub fn guest_uid(host: &str, uid: &Uid) -> Uid {
    let digest = Sha256::new()
        .chain_update(b"vy-id guest\0")
        .chain_update((host.len() as u32).to_le_bytes())
        .chain_update(host)
        .chain_update(uid)
        .finalize();
    digest[..16].try_into().expect("16 of 32 bytes")
}

/// The address a limit is counted for: an IPv4 address as it is, and an
/// IPv6 address by its network (the first 64 bits), which is what one
/// household or one rented machine has all of.
fn counted(from: IpAddr) -> IpAddr {
    match from {
        IpAddr::V4(_) => from,
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(Ipv6Addr::from(u128::from(a) & !u128::from(u64::MAX))),
        },
    }
}

/// Count one more for `who` in a window of `span` milliseconds; whether
/// that is within `most`. Remembers at most `room` askers: when that
/// many are remembered, those whose window is over are forgotten, and
/// if that makes no room the asker is refused.
fn within<K: Eq + Hash>(
    map: &mut HashMap<K, Window>,
    who: K,
    now: u64,
    span: u64,
    most: u32,
    room: usize,
) -> bool {
    if !map.contains_key(&who) && map.len() >= room {
        map.retain(|_, w| now.saturating_sub(w.since) < span);
        if map.len() >= room {
            return false;
        }
    }
    let w = map.entry(who).or_default();
    if now.saturating_sub(w.since) >= span {
        *w = Window { since: now, n: 0 };
    }
    w.n = w.n.saturating_add(1);
    w.n <= most
}

impl Service {
    /// A service that keeps nothing on disk, signing with the key of
    /// `seed`, for the host `host` (with its port when not 443).
    pub fn in_memory(host: &str, seed: &[u8; 32], limits: Limits, random: Random) -> Service {
        let key = SigningKey::from_bytes(seed);
        Service {
            host: host.to_string(),
            public: key.verifying_key().to_bytes(),
            key,
            limits,
            random,
            dir: None,
            accounts: HashMap::new(),
            by_name: HashMap::new(),
            used: HashMap::new(),
            born: None,
            unread: HashMap::new(),
            changed: HashMap::new(),
            asked: HashMap::new(),
            made: HashMap::new(),
            failed: HashMap::new(),
            failed_unknown: HashMap::new(),
            webb: None,
            pairings: Vec::new(),
            codes: HashMap::new(),
            wrong: HashMap::new(),
            passkeys: Vec::new(),
            held_names: HashMap::new(),
            claims: HashMap::new(),
            claims_wrong: HashMap::new(),
            adding: HashMap::new(),
            by_passkey: HashMap::new(),
            replaced: Vec::new(),
            waited: HashMap::new(),
            trusted: None,
            _lock: None,
        }
    }

    /// The service that keeps its key and its accounts in `dir`, which is
    /// made if it is not there, and which no other service may have at
    /// the same time. A first start makes the key. A line of the
    /// accounts that cannot be read is left out and counted in the
    /// second of what is returned: a half-written last line after a
    /// crash is one, and a second account with a name that is taken is
    /// another. When the beginning of such a line can be read, its
    /// number and its name stay taken.
    pub fn open(
        dir: &Path,
        host: &str,
        limits: Limits,
        mut random: Random,
    ) -> Result<(Service, usize), String> {
        // The host is in every certificate and under every signature:
        // a service signs as somebody a client can ask for.
        if host.is_empty()
            || host.len() > 255
            || host.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(format!(
                "{host:?} is not a host name an ID service can sign as"
            ));
        }
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let lock_path = dir.join(LOCK_FILE);
        let lock = secret_options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|e| format!("{}: {e}", lock_path.display()))?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(format!(
                    "{} is another ID service's: two on one directory would lose each other's accounts",
                    dir.display()
                ));
            }
            // A file system without locks: as before there were any.
            Err(std::fs::TryLockError::Error(_)) => {}
        }
        let key_path = dir.join(KEY_FILE);
        let seed: [u8; 32] = match std::fs::read_to_string(&key_path) {
            Ok(text) => {
                from_hex(text.trim()).ok_or_else(|| format!("{}: not a key", key_path.display()))?
            }
            // Accounts without the key that signed for them: a new key
            // would leave every client holding certificates this service
            // no longer stands by, and nobody told. Not started.
            Err(e)
                if e.kind() == std::io::ErrorKind::NotFound
                    && std::fs::metadata(dir.join(ACCOUNTS_FILE)).is_ok_and(|m| m.len() > 0) =>
            {
                return Err(format!(
                    "{} is missing, and {} has accounts: put the key back, or move the accounts away to start anew",
                    key_path.display(),
                    ACCOUNTS_FILE
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                let mut seed = [0u8; 32];
                random(&mut seed);
                write_secret(&key_path, &format!("{}\n", hex(&seed)))
                    .map_err(|e| format!("{}: {e}", key_path.display()))?;
                seed
            }
            Err(e) => return Err(format!("{}: {e}", key_path.display())),
        };
        let mut service = Service::in_memory(host, &seed, limits, random);
        service.dir = Some(dir.to_path_buf());
        service._lock = Some(lock);
        let path = dir.join(ACCOUNTS_FILE);
        let mut dropped = 0;
        match std::fs::read(&path) {
            Ok(bytes) => {
                for line in String::from_utf8_lossy(&bytes)
                    .lines()
                    .filter(|l| !l.is_empty())
                {
                    let whole = Account::parse(line);
                    let Some(a) = whole.clone().or_else(|| Account::taken(line)) else {
                        dropped += 1;
                        continue;
                    };
                    // One name is one account and one number is one
                    // name, whatever the file says: the first has it.
                    let named = service.by_name.get(&a.name).copied();
                    let numbered = service.accounts.get(&a.uid).map(|b| b.name.clone());
                    let same = named == Some(a.uid) && numbered.as_deref() == Some(a.name.as_str());
                    if whole.is_some() && (same || (named.is_none() && numbered.is_none())) {
                        // A later line of an account is what it became.
                        service.unread.remove(&a.uid);
                        service.keep(a);
                    } else {
                        dropped += 1;
                        if named.is_none() && numbered.is_none() {
                            if whole.is_none() {
                                service.unread.insert(a.uid, line.to_string());
                            }
                            service.keep(a);
                        }
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
        dropped += service.load_pairings()?;
        dropped += service.load_passkeys()?;
        Ok((service, dropped))
    }

    fn keep(&mut self, a: Account) {
        self.by_name.insert(a.name.clone(), a.uid);
        self.accounts.insert(a.uid, a);
    }

    /// Take the accounts of the ID service `host`, whose certificates are
    /// signed with `key`, in place of any of this site's own
    /// (docs/identitet/README.md, "Konton från en annan tjänst"): who has
    /// an account there is known here too, by a number of this site's
    /// ([`guest_uid`]), and browsers are paired with it here, for this
    /// site alone. The site makes, opens and renews no accounts. Refused
    /// when it has any: one that did both would have two kinds.
    pub fn trust(&mut self, host: &str, key: [u8; 32]) -> Result<(), String> {
        if host.is_empty() || host == self.host || host == self.webb_host() {
            return Err(format!("{host:?} is not another ID service"));
        }
        if key == self.public || VerifyingKey::from_bytes(&key).is_err() {
            return Err(format!("that is not the key of {host}"));
        }
        if !self.accounts.is_empty() {
            return Err(format!(
                "this site has accounts of its own ({}), and takes none from {host}",
                self.accounts.len()
            ));
        }
        // The browsers paired under another service, or under a key of this
        // one's that is no longer its own, are nobody's now.
        self.unpair(|p| {
            p.guest
                .as_ref()
                .is_none_or(|g| g.host != host || g.key != key)
        })
        .map_err(|e| format!("the paired browsers: {e}"))?;
        self.trusted = Some(Trusted {
            host: host.to_string(),
            key,
        });
        Ok(())
    }

    /// Its accounts moved away, as whoever runs it may do.
    #[cfg(test)]
    pub(crate) fn accounts_away(&mut self) {
        self.accounts.clear();
        self.by_name.clear();
    }

    /// The service whose accounts this site takes, when it is another's.
    pub fn trusted(&self) -> Option<&str> {
        self.trusted.as_ref().map(|t| t.host.as_str())
    }

    /// The host the service signs as.
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The key its certificates are checked with.
    pub fn public_key(&self) -> [u8; 32] {
        self.public
    }

    /// The text of `/.well-known/vy-id`.
    pub fn key_file(&self) -> String {
        crate::key_file(&self.host, &self.public)
    }

    /// Whether the name is somebody's, or was: one that is removed is not
    /// given to another.
    pub fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    /// How many accounts there are, the removed ones not counted.
    pub fn accounts(&self) -> usize {
        self.accounts.values().filter(|a| a.live.is_some()).count()
    }

    /// Add `a`'s line to the accounts on disk.
    fn append(&self, a: &Account) -> std::io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let mut file = secret_options()
            .read(true)
            .append(true)
            .create(true)
            .open(dir.join(ACCOUNTS_FILE))?;
        let before = file.metadata()?.len();
        // After a line that was cut short (the server stopped in the
        // middle of it, or the disk was full) a new line begins: the
        // account is not written onto the end of that one, where the
        // next start could not read it.
        let mut text = String::new();
        if before > 0 {
            let mut last = [0u8; 1];
            file.seek(SeekFrom::End(-1))?;
            file.read_exact(&mut last)?;
            if last[0] != b'\n' {
                text.push('\n');
            }
        }
        text.push_str(&a.line());
        let written = file
            .write_all(text.as_bytes())
            .and_then(|()| file.sync_data());
        if written.is_err() {
            // What got there of it is taken away again: the account was
            // not made, and half a line of it is not left behind.
            let _ = file.set_len(before);
        }
        written
    }

    /// Write the accounts on disk anew, each as it is now: what a line
    /// said before of an account that has changed or is removed is gone.
    fn rewrite(&self) -> std::io::Result<()> {
        let Some(dir) = &self.dir else {
            return Ok(());
        };
        let mut all: Vec<&Account> = self.accounts.values().collect();
        all.sort_by(|a, b| a.name.cmp(&b.name));
        // A line that could not be read is written back as it was, for
        // whoever can read it: a later version, or a person.
        let line = |a: &&Account| match self.unread.get(&a.uid) {
            Some(line) => format!("{line}\n"),
            None => a.line(),
        };
        let text: String = all.iter().map(line).collect();
        let tmp = dir.join(format!("{ACCOUNTS_FILE}.tmp"));
        write_secret(&tmp, &text)?;
        std::fs::rename(&tmp, dir.join(ACCOUNTS_FILE))?;
        // The new name on disk too, where a directory can be asked for
        // that: after a power cut the accounts are the new ones.
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
        Ok(())
    }

    /// A nonce that holds from now.
    fn nonce(&mut self, now: u64) -> [u8; NONCE] {
        let mut out = [0u8; NONCE];
        (self.random)(&mut out[..16]);
        let expires = now + self.limits.nonce_ms;
        out[16..24].copy_from_slice(&expires.to_le_bytes());
        let sig = self.key.sign(&[tag::NONCE, &out[..24]].concat());
        out[24..].copy_from_slice(&sig.to_bytes());
        out
    }

    /// Take a nonce: whether it is one of the service's own, still holds
    /// and was not taken before.
    fn take(&mut self, nonce: &[u8; NONCE], now: u64) -> bool {
        let sig: [u8; 64] = nonce[24..].try_into().expect("64 bytes");
        if !signed_by(&self.public, &[tag::NONCE, &nonce[..24]], &sig) {
            return false;
        }
        let id: [u8; 16] = nonce[..16].try_into().expect("16 bytes");
        let expires = u64::from_le_bytes(nonce[16..24].try_into().expect("8 bytes"));
        if now >= expires || self.used.contains_key(&id) {
            return false;
        }
        // Made before this service started: whether it was taken then is
        // not known any more.
        if expires < self.born.unwrap_or(now) + self.limits.nonce_ms {
            return false;
        }
        if self.used.len() >= self.limits.used {
            self.used.retain(|_, e| *e > now);
            if self.used.len() >= self.limits.used {
                return false;
            }
        }
        self.used.insert(id, expires);
        true
    }

    /// What a name that has no account is answered with where an account
    /// would give its salt: bytes that are the same each time, differ
    /// from name to name, and that nobody without the service's key can
    /// tell from a salt.
    fn decoy_salt(&self, name: &str) -> [u8; 16] {
        let sig = self.key.sign(&[tag::DECOY, name.as_bytes()].concat());
        sig.to_bytes()[..16].try_into().expect("16 bytes")
    }

    fn cert(&self, a: &Account, l: &Live, now: u64) -> Vec<u8> {
        Cert {
            level: l.level,
            uid: a.uid,
            key: l.key,
            issued: now / 1000,
            expires: now / 1000 + self.limits.cert_s,
            name: a.name.clone(),
            issuer: self.host.clone(),
        }
        .signed(&self.key)
    }

    /// Answer the request `verb` with the body `body`, at `now`
    /// (milliseconds since 1970) from the address `from` (none when the
    /// caller does not know it: all such askers share one limit).
    pub fn reply(&mut self, verb: &str, body: &[u8], now: u64, from: Option<IpAddr>) -> Answer {
        if body.len() > max_body(verb) {
            return refuse(413, "body too large");
        }
        self.born.get_or_insert(now);
        let from = counted(from.unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)));
        let room = self.limits.remembered;
        // A browser that waits for its code asks often and cheaply: under a
        // limit of its own (granskning 0146, fynd 6).
        let (asked, most) = if verb == "webb-wait" {
            (&mut self.waited, WAITS_PER_ADDRESS)
        } else {
            (&mut self.asked, self.limits.per_address_minute)
        };
        if !within(asked, from, now, 60_000, most, room) {
            return refuse(429, "too many requests");
        }
        let mut r = R(body);
        if r.u8() != Some(VERSION) {
            return refuse(400, "malformed");
        }
        if let Some(t) = self.trusted.as_ref().filter(|_| OWN_VERBS.contains(&verb)) {
            let why = format!(
                "this site has no accounts of its own: they are at {}",
                t.host
            );
            return refuse(403, &why);
        }
        let answer = match verb {
            // A nonce, and what a password costs here: who makes an
            // account or a new password asks for a nonce first.
            "nonce" => r.done().then(|| {
                let mut w = W::new();
                w.u8(VERSION).put(&self.nonce(now));
                self.limits.kdf.write(&mut w);
                ok(w)
            }),
            "params" => self.params(r),
            "register" => self.register(body, r, now, from),
            "login" => self.login(body, r, now),
            "renew" => self.renew(body, r, now),
            "password" => self.password(body, r, now),
            "delete" => self.delete(body, r, now),
            "check" => self.check(r, now),
            "webb-begin" => self.webb_begin(body, r, now, from),
            "webb-wait" => self.webb_wait(r, now),
            "webb-code" => self.webb_code(r, now, from),
            "webb-cert" => self.webb_cert(body, r, now),
            "webb-end" => self.webb_end(body, r, now),
            "webb-approve" => self.webb_approve(r, now),
            "webb-list" => self.webb_list(r, now),
            "webb-remove" => self.webb_remove(r, now),
            "webb-passkeys" => self.webb_passkeys(r, now),
            "pk-adding" => self.pk_adding(body, r, now),
            "pk-name" => self.pk_name(body, r, now, from),
            "pk-register" => self.pk_register(body, r, now, from),
            "pk-login" => self.pk_login(body, r, now),
            "pk-add" => self.pk_add(body, r, now),
            "pk-list" => self.pk_list(body, r, now),
            "pk-remove" => self.pk_remove(body, r, now),
            "pk-delete" => self.pk_delete(body, r, now),
            "pk-code" => self.pk_code(body, r, now),
            "claim" => self.claim(body, r, now, from),
            "pass" => self.pass(r, now),
            "pass-in" => self.pass_in(r, now),
            _ => return refuse(404, "not found"),
        };
        answer.unwrap_or_else(|| refuse(400, "malformed"))
    }

    /// How the password of a name becomes a key.
    fn params(&mut self, mut r: R<'_>) -> Option<Answer> {
        let name = std::str::from_utf8(r.str8()?).ok()?;
        if !r.done() || !name_ok(name) {
            return None;
        }
        let live = self
            .by_name
            .get(name)
            .and_then(|uid| self.accounts.get(uid))
            .and_then(|a| a.live.as_ref());
        // The salt of a name without an account is worked out for every
        // name, so that the answer takes as long for one as for another.
        let decoy = self.decoy_salt(name);
        let (kdf, salt) = match live {
            Some(l) => (l.kdf, l.salt),
            None => (self.limits.kdf, decoy),
        };
        let mut w = W::new();
        w.u8(VERSION);
        kdf.write(&mut w);
        w.put(&salt);
        Some(ok(w))
    }

    /// A new account.
    fn register(&mut self, body: &[u8], mut r: R<'_>, now: u64, from: IpAddr) -> Option<Answer> {
        let name = std::str::from_utf8(r.str8()?).ok()?.to_string();
        let kdf = Kdf::read(&mut r)?;
        let salt: [u8; 16] = r.arr()?;
        let auth: [u8; 32] = r.arr()?;
        let key: [u8; 32] = r.arr()?;
        let sealed: [u8; SEALED] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        if !name_ok(&name) || RESERVED.contains(&name.as_str()) {
            return Some(refuse(400, "the name is not allowed"));
        }
        if kdf != self.limits.kdf {
            return Some(refuse(400, COST));
        }
        // Two keys, both points, and the one that speaks for the account
        // signed the whole of it: nobody makes an account for a key they
        // do not hold.
        if auth == key || VerifyingKey::from_bytes(&auth).is_err() {
            return Some(refuse(400, "malformed"));
        }
        if !self.signed(tag::REGISTER, body, &key, &sig) {
            return Some(refuse(403, "the signature does not hold"));
        }
        if !self.take(&nonce, now) {
            return Some(refuse(403, "the nonce does not hold"));
        }
        let (most, room) = (
            self.limits.registers_per_address_day,
            self.limits.remembered,
        );
        if !within(&mut self.made, from, now, 86_400_000, most, room) {
            return Some(refuse(429, "too many accounts from this address today"));
        }
        // Somebody's, or one a browser is making a passkey for just now.
        self.held_names.retain(|_, h| h.holds(now));
        if self.by_name.contains_key(&name) || self.held_names.contains_key(&name) {
            return Some(refuse(409, "the name is taken"));
        }
        if self.accounts.len() >= self.limits.accounts {
            return Some(refuse(507, "no room for more accounts"));
        }
        // The account's number is the service's to give: it is what a
        // page's server keeps a person's things under, and nobody gets
        // one they chose.
        let uid = self.new_uid();
        let live = Live {
            kdf,
            salt,
            auth,
            key,
            sealed,
            created: now / 1000,
            level: level::PASSWORD,
        };
        let account = Account {
            uid,
            name,
            live: Some(live.clone()),
        };
        if self.append(&account).is_err() {
            return Some(refuse(500, "the account could not be kept"));
        }
        let cert = self.cert(&account, &live, now);
        self.keep(account);
        let mut w = W::new();
        w.u8(VERSION).put(&cert);
        Some(ok(w))
    }

    /// A number no account has.
    fn new_uid(&mut self) -> Uid {
        loop {
            let mut uid: Uid = [0u8; 16];
            (self.random)(&mut uid);
            if !self.accounts.contains_key(&uid) {
                return uid;
            }
        }
    }

    /// Whether `sig` is `key`'s over `tag`, this service's host and the
    /// request up to its signature.
    fn signed(&self, tag: &[u8], body: &[u8], key: &[u8; 32], sig: &[u8; 64]) -> bool {
        let mut host = W::new();
        host.str8(self.host.as_bytes());
        signed_by(key, &[tag, &host.0, &body[..body.len() - 64]], sig)
    }

    /// A login: the sealed key and a certificate, for the key the
    /// password gives.
    fn login(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let name = std::str::from_utf8(r.str8()?).ok()?.to_string();
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() || !name_ok(&name) {
            return None;
        }
        if self.failures(&name).is_some_and(|f| now < f.until) {
            return Some(refuse(429, "too many failed logins: wait"));
        }
        if !self.take(&nonce, now) {
            return Some(refuse(403, "the nonce does not hold"));
        }
        let account = self
            .by_name
            .get(&name)
            .and_then(|uid| self.accounts.get(uid))
            .and_then(|a| a.live.as_ref().map(|l| (a.clone(), l.clone())));
        // A name without an account is checked against a key nobody
        // holds the secret of, so that it costs what a real one does.
        let auth = account.as_ref().map_or(self.public, |(_, l)| l.auth);
        let holds = self.signed(tag::LOGIN, body, &auth, &sig);
        let Some((a, l)) = account.filter(|_| holds) else {
            self.fail(&name, now);
            return Some(refuse(403, "the name or the password is wrong"));
        };
        self.failed.remove(&a.uid);
        let mut w = W::new();
        w.u8(VERSION).put(&l.sealed).put(&self.cert(&a, &l, now));
        Some(ok(w))
    }

    /// The failed logins counted for `name`.
    fn failures(&self, name: &str) -> Option<&Failed> {
        match self.by_name.get(name) {
            Some(uid) => self.failed.get(uid),
            None => self.failed_unknown.get(name),
        }
    }

    /// One more failed login for a name.
    fn fail(&mut self, name: &str, now: u64) {
        let limits = self.limits;
        let f = match self.by_name.get(name) {
            Some(uid) => self.failed.entry(*uid).or_default(),
            None => {
                let table = &mut self.failed_unknown;
                if !table.contains_key(name) && table.len() >= limits.remembered {
                    // No room: the name whose wait is over first, or
                    // that had none, gives up its place. It is nobody's
                    // name, and somebody's is never counted here.
                    let first = table
                        .iter()
                        .min_by_key(|(_, f)| f.until)
                        .map(|(n, _)| n.clone());
                    if let Some(first) = first {
                        table.remove(&first);
                    }
                }
                table.entry(name.to_string()).or_default()
            }
        };
        f.n = f.n.saturating_add(1);
        if f.n >= limits.login_failures {
            let doubled = (f.n - limits.login_failures).min(20);
            f.until = now + (limits.lock_ms << doubled).min(limits.lock_max_ms);
        }
    }

    /// The living account `uid`, when `sig` is its identity key's over
    /// `tag` and the request, and the request's nonce holds.
    fn speaks(
        &mut self,
        tag: &[u8],
        body: &[u8],
        uid: &Uid,
        nonce: &[u8; NONCE],
        sig: &[u8; 64],
        now: u64,
    ) -> Result<(Account, Live), Answer> {
        let found = self
            .accounts
            .get(uid)
            .and_then(|a| a.live.as_ref().map(|l| (a.clone(), l.clone())));
        let key = found.as_ref().map_or(self.public, |(_, l)| l.key);
        let holds = self.signed(tag, body, &key, sig);
        match found {
            Some(found) if holds => {
                if self.take(nonce, now) {
                    Ok(found)
                } else {
                    Err(refuse(403, "the nonce does not hold"))
                }
            }
            _ => Err(refuse(403, "the signature does not hold")),
        }
    }

    /// A certificate again, for the identity key.
    fn renew(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let uid: Uid = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        Some(
            match self.speaks(tag::RENEW, body, &uid, &nonce, &sig, now) {
                Ok((a, l)) => {
                    let mut w = W::new();
                    w.u8(VERSION).put(&self.cert(&a, &l, now));
                    ok(w)
                }
                Err(no) => no,
            },
        )
    }

    /// A new password: how it becomes a key, the key it gives, and the
    /// identity key sealed under it.
    fn password(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let uid: Uid = r.arr()?;
        let kdf = Kdf::read(&mut r)?;
        let salt: [u8; 16] = r.arr()?;
        let auth: [u8; 32] = r.arr()?;
        let sealed: [u8; SEALED] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        if kdf != self.limits.kdf {
            return Some(refuse(400, COST));
        }
        if VerifyingKey::from_bytes(&auth).is_err() {
            return Some(refuse(400, "malformed"));
        }
        let (a, mut l) = match self.speaks(tag::PASSWORD, body, &uid, &nonce, &sig, now) {
            Ok(found) => found,
            Err(no) => return Some(no),
        };
        if auth == l.key {
            return Some(refuse(400, "malformed"));
        }
        let wait = self.limits.password_ms;
        if self
            .changed
            .get(&uid)
            .is_some_and(|at| now.saturating_sub(*at) < wait)
        {
            return Some(refuse(429, "the password was changed a moment ago: wait"));
        }
        if self.changed.len() >= self.limits.remembered {
            self.changed.retain(|_, at| now.saturating_sub(*at) < wait);
        }
        // A new password ends every browser paired with the account
        // (granskning 0146, fynd 2): it is what a person does first who
        // thinks somebody else is them. Before the password, so that a
        // pairing that could not be removed leaves the password as it was.
        // And so does every passkey: whoever added one is out with it.
        if self.unpair(|p| p.uid == uid).is_err() || self.passkeys_forget(&uid).is_err() {
            return Some(refuse(
                500,
                "the browsers paired with the account could not be removed",
            ));
        }
        self.changed.insert(uid, now);
        let before = self.accounts.get(&uid).cloned();
        (l.kdf, l.salt, l.auth, l.sealed) = (kdf, salt, auth, sealed);
        self.keep(Account {
            live: Some(l),
            ..a.clone()
        });
        if self.rewrite().is_err() {
            if let Some(before) = before {
                self.keep(before);
            }
            return Some(refuse(500, "the account could not be kept"));
        }
        self.failed.remove(&uid);
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }

    /// The account removed: its name stays taken, so that nobody else
    /// becomes it, and nothing else of it is kept.
    fn delete(&mut self, body: &[u8], mut r: R<'_>, now: u64) -> Option<Answer> {
        let uid: Uid = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        let sig: [u8; 64] = r.arr()?;
        if !r.done() {
            return None;
        }
        if let Err(no) = self.speaks(tag::DELETE, body, &uid, &nonce, &sig, now) {
            return Some(no);
        }
        if let Err(no) = self.removed(&uid) {
            return Some(no);
        }
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }

    /// Remove the living account `uid`: its browsers and its passkeys with
    /// it, and its name stays taken.
    fn removed(&mut self, uid: &Uid) -> Result<(), Answer> {
        let no = || refuse(500, "the account could not be removed");
        let Some(a) = self.accounts.get(uid).cloned() else {
            return Err(no());
        };
        // Its browsers are nobody's either (docs/webb/W4.md, step C): first,
        // so that an account is never removed with its pairings left.
        if self.unpair(|p| &p.uid == uid).is_err() || self.passkeys_forget(uid).is_err() {
            return Err(no());
        }
        self.keep(Account {
            live: None,
            ..a.clone()
        });
        if self.rewrite().is_err() {
            self.keep(a);
            return Err(no());
        }
        Ok(())
    }

    /// Who an assertion is from, for a page of this site that has no
    /// server of its own to ask: the challenge is a nonce of this
    /// service's, and the origin is this site's. A web certificate holds
    /// here too, for a browser paired with the account (SPEC-7.2.7): this
    /// is the one place it is taken, and only for this site's origin.
    fn check(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let nonce: [u8; NONCE] = r.arr()?;
        let cert = match self.who(&nonce, r.0, now, true) {
            Ok(cert) => cert,
            Err(no) => return Some(no),
        };
        let mut w = W::new();
        w.u8(VERSION)
            .u8(cert.level)
            .put(&cert.uid)
            .str8(cert.name.as_bytes());
        Some(ok(w))
    }

    /// The certificate of `assertion` over this service's `nonce`, for
    /// this site's origin, when its account lives and the nonce holds; it
    /// takes the nonce. By the service's own certificate only, or also by
    /// a web certificate of a browser still paired with the account when
    /// `web` says so: what a browser does is never what pairs a browser.
    fn who(
        &mut self,
        nonce: &[u8; NONCE],
        assertion: &[u8],
        now: u64,
        web: bool,
    ) -> Result<Cert, Answer> {
        let webb_host = self.webb_host();
        // The accounts are this service's own, or all another's.
        let mut issuers = vec![match &self.trusted {
            Some(t) => Issuer {
                host: &t.host,
                key: t.key,
            },
            None => Issuer {
                host: &self.host,
                key: self.public,
            },
        }];
        if let Some(issuer) = self.webb.as_ref().filter(|_| web) {
            issuers.push(Issuer {
                host: &webb_host,
                key: issuer.public,
            });
        }
        let origin = format!("vy://{}", self.host);
        let Ok(mut cert) = verify_assertion(assertion, &origin, nonce, now / 1000, &issuers) else {
            return Err(refuse(403, "the assertion does not hold"));
        };
        // An account that is removed is nobody, whatever its last
        // certificate says for a few days more; and a browser that is no
        // longer paired is nobody's, whatever its last web certificate
        // says for the rest of its day.
        let live = self.accounts.get(&cert.uid).and_then(|a| a.live.as_ref());
        let lives = if cert.issuer == webb_host {
            (live.is_some() || self.trusted.is_some()) && self.paired(&cert.uid, &cert.key, now)
        } else if self.trusted.is_some() {
            // Whether it lives is what its service said when it gave the
            // certificate, for the days that holds.
            cert.uid = guest_uid(&cert.issuer, &cert.uid);
            true
        } else {
            live.is_some_and(|l| l.key == cert.key)
        };
        if !lives {
            return Err(refuse(403, "the assertion does not hold"));
        }
        if !self.take(nonce, now) {
            return Err(refuse(403, "the nonce does not hold"));
        }
        Ok(cert)
    }

    /// The accounts that are removed, whose numbers and names are kept so
    /// that nobody gets them again: those the file says so of, and none
    /// that it could not be read for (granskning 0206, fynd 18).
    pub fn removed_accounts(&self) -> Vec<Uid> {
        self.accounts
            .values()
            .filter(|a| a.live.is_none() && !self.unread.contains_key(&a.uid))
            .map(|a| a.uid)
            .collect()
    }

    /// Whether `assertion` says it is a browser's: its certificate names
    /// this service's web host ([`Service::webb_host`]) and not the service.
    /// Whether it holds is [`Service::reply`]'s to say.
    pub fn is_a_browsers(&self, assertion: &[u8]) -> bool {
        let cert = assertion.strip_prefix(b"VYA1").and_then(|rest| {
            let (len, rest) = rest.split_first_chunk::<2>()?;
            rest.get(..usize::from(u16::from_le_bytes(*len)))
        });
        cert.and_then(|c| Cert::parse(c).ok())
            .is_some_and(|(cert, _, _)| cert.issuer == self.webb_host())
    }
}

/// How a file that holds a secret is opened: for its owner alone, where
/// the system has such a thing.
#[cfg(unix)]
fn secret_options() -> std::fs::OpenOptions {
    use std::os::unix::fs::OpenOptionsExt;
    let mut options = std::fs::OpenOptions::new();
    options.mode(0o600);
    options
}

/// Where a file has no mode, what keeps it the owner's is the directory
/// it lies in.
#[cfg(not(unix))]
fn secret_options() -> std::fs::OpenOptions {
    std::fs::OpenOptions::new()
}

/// Write `text` as the whole of the file `path`, for its owner alone,
/// and have it on disk before returning.
pub(crate) fn write_secret(path: &Path, text: &str) -> std::io::Result<()> {
    let mut file = secret_options()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_data()
}
