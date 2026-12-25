//! The capability store (SPEC-8.2.3, SPEC-9.2.1, SPEC-9.5.1): what the
//! user decided per origin and capability, kept across runs.
//!
//! A text file, one decision per line: `origin TAB capability TAB allow|deny`.
//! Only names 1.0 defines are kept (SPEC-8.2.1); a line that does not
//! parse is dropped on load, never guessed at.
//!
//! The answers about `identity` and `messaging` are kept here too, and
//! apart: a yes is for the account it was given for (SPEC-G.2.6,
//! SPEC-J.2.1), whose number is a fourth field of its line, and a yes
//! without one is no answer.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vy_manifest::Grant;

/// The user's standing decisions.
#[derive(Debug, Default)]
pub struct GrantStore {
    path: Option<PathBuf>,
    decisions: BTreeMap<(String, String), bool>,
    /// The account each yes about `identity` or `messaging` was given
    /// for, by scope and capability.
    account_for: BTreeMap<(String, String), [u8; 16]>,
    /// Origins where a sealed page has run (SPEC-K.2.1, SPEC-9.5.7): kept
    /// as `<origin>\tsealed`, and not forgotten at a logout.
    sealed: std::collections::BTreeSet<String>,
}

impl GrantStore {
    /// A store that is not persisted.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Open (or start) the store at `path`.
    pub fn open(path: &Path) -> Self {
        let mut store = Self {
            path: Some(path.to_path_buf()),
            ..Self::default()
        };
        if let Ok(text) = std::fs::read_to_string(path) {
            store.load(&text);
        }
        store
    }

    fn load(&mut self, text: &str) {
        for line in text.lines() {
            if let Some(origin) = line.strip_suffix("\tsealed").filter(|o| !o.contains('\t')) {
                self.sealed.insert(origin.to_string());
                continue;
            }
            let mut parts = line.split('\t');
            let (Some(origin), Some(cap), Some(decision)) =
                (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let account = parts.next();
            if parts.next().is_some() || vy_abi::cap::id_any(cap).is_none() {
                continue;
            }
            let allow = match decision {
                "allow" => true,
                "deny" => false,
                _ => continue,
            };
            // The account is the fourth field of a yes about identity or
            // messaging and of no other line.
            match (
                ACCOUNT_CAPS.contains(&cap) && allow,
                account.map(account_of),
            ) {
                (true, Some(Some(account))) => {
                    self.account_for
                        .insert((origin.to_string(), cap.to_string()), account);
                }
                (false, None) => {}
                _ => continue,
            }
            self.decisions
                .insert((origin.to_string(), cap.to_string()), allow);
        }
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let mut text = String::new();
        for ((origin, cap), allow) in &self.decisions {
            text.push_str(origin);
            text.push('\t');
            text.push_str(cap);
            text.push('\t');
            text.push_str(if *allow { "allow" } else { "deny" });
            if let Some(account) = self.account_for.get(&(origin.clone(), cap.clone())) {
                text.push('\t');
                for byte in account {
                    text.push_str(&format!("{byte:02x}"));
                }
            }
            text.push('\n');
        }
        for origin in &self.sealed {
            text.push_str(origin);
            text.push_str("\tsealed\n");
        }
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        // The file names the account of each yes about identity: it is
        // the user's alone where the system has such a thing for a file
        // (review 0069).
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let opened = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(path);
            if let Ok(mut file) = opened {
                let _ = file.set_permissions(std::fs::Permissions::from_mode(0o600));
                let _ = std::io::Write::write_all(&mut file, text.as_bytes());
            }
        }
        #[cfg(not(unix))]
        let _ = std::fs::write(path, text);
    }

    /// Whether a sealed page has run at `origin` (SPEC-K.2.1).
    pub fn is_sealed(&self, origin: &str) -> bool {
        self.sealed.contains(origin)
    }

    /// A sealed page runs at `origin`: kept until the user takes it away.
    pub fn seal(&mut self, origin: &str) {
        if !origin.is_empty() && self.sealed.insert(origin.to_string()) {
            self.save();
        }
    }

    /// The user's decision for `cap` at `origin`, if any.
    pub fn decision(&self, origin: &str, cap: &str) -> Option<bool> {
        self.decisions
            .get(&(origin.to_string(), cap.to_string()))
            .copied()
    }

    /// Record a decision.
    pub fn set(&mut self, origin: &str, cap: &str, allow: bool) {
        if vy_abi::cap::id(cap).is_none() {
            return;
        }
        self.decisions
            .insert((origin.to_string(), cap.to_string()), allow);
        self.save();
    }

    /// The user's answer to whether pages of `scope` may know who they
    /// are (SPEC-G.2.1), if they have given one that holds for whoever
    /// is logged in now, `account`. A no is anybody's: it can be given
    /// with nobody logged in, and holds whoever is. A yes is for the
    /// account it was given for and for no other (SPEC-G.2.6). Kept with
    /// the other decisions and apart from them: it is the answer to a
    /// question, never something [`GrantStore::resolve`] gives a page at
    /// its load.
    pub fn identity(&self, scope: &str, account: Option<&[u8; 16]>) -> Option<bool> {
        self.account_answer(scope, IDENTITY, account)
    }

    /// Keep the user's answer about identity for `scope`: a yes for the
    /// account logged in, or a no.
    pub fn set_identity(&mut self, scope: &str, yes_for: Option<[u8; 16]>) {
        self.set_account_answer(scope, IDENTITY, yes_for);
    }

    /// Forget the answer about identity for `scope`: its pages are
    /// asked about as the first time (SPEC-G.2.6).
    pub fn forget_identity(&mut self, scope: &str) {
        self.forget_account_answer(scope, IDENTITY);
    }

    /// The user's answer to whether pages of `scope` may send and
    /// receive letters in their name (SPEC-J.2.1), held as the answer
    /// about identity is: a no is anybody's, a yes is the account's.
    pub fn messaging(&self, scope: &str, account: Option<&[u8; 16]>) -> Option<bool> {
        self.account_answer(scope, MESSAGING, account)
    }

    /// Keep the user's answer about messaging for `scope`.
    pub fn set_messaging(&mut self, scope: &str, yes_for: Option<[u8; 16]>) {
        self.set_account_answer(scope, MESSAGING, yes_for);
    }

    /// Forget the answer about messaging for `scope` (SPEC-J.2.1).
    pub fn forget_messaging(&mut self, scope: &str) {
        self.forget_account_answer(scope, MESSAGING);
    }

    fn account_answer(&self, scope: &str, cap: &str, account: Option<&[u8; 16]>) -> Option<bool> {
        match self.decision(scope, cap)? {
            false => Some(false),
            true => (account.is_some()
                && self.account_for.get(&(scope.to_string(), cap.to_string())) == account)
                .then_some(true),
        }
    }

    fn set_account_answer(&mut self, scope: &str, cap: &str, yes_for: Option<[u8; 16]>) {
        let key = (scope.to_string(), cap.to_string());
        self.decisions.insert(key.clone(), yes_for.is_some());
        match yes_for {
            Some(account) => self.account_for.insert(key, account),
            None => self.account_for.remove(&key),
        };
        self.save();
    }

    fn forget_account_answer(&mut self, scope: &str, cap: &str) {
        let key = (scope.to_string(), cap.to_string());
        self.decisions.remove(&key);
        self.account_for.remove(&key);
        self.save();
    }

    /// Forget every yes about identity and messaging, as when the user
    /// logs out of the client (SPEC-G.2.6, SPEC-J.2.1). A no stays: it
    /// was never about who.
    pub fn forget_identity_yeses(&mut self) {
        if self.account_for.is_empty() {
            return;
        }
        self.decisions
            .retain(|(_, cap), allow| !(ACCOUNT_CAPS.contains(&cap.as_str()) && *allow));
        self.account_for.clear();
        self.save();
    }

    /// Forget a decision, so the default policy applies again.
    pub fn clear(&mut self, origin: &str, cap: &str) {
        self.decisions
            .remove(&(origin.to_string(), cap.to_string()));
        self.save();
    }

    /// What a page gets now, given the default policy's verdicts for its
    /// requests ([`vy_manifest::CapabilityRequests::default_grants`]) and
    /// the user's standing decisions: `(name, granted, ask)` per request.
    /// `Auto` is granted unless the user denied it; `Ask` is granted only
    /// if the user allowed it, and `ask` is true while they have not
    /// answered; `Denied` is granted only by an explicit allow (the
    /// policy's "nekas som standard" means the user turns it on).
    ///
    /// `identity` is not something a page has from its load: the user is
    /// asked when the page first asks for an assertion (SPEC-G.2.1), so
    /// it is neither granted nor asked about here, whatever the verdict.
    pub fn resolve(&self, origin: &str, verdicts: &[(&'static str, Grant)]) -> Vec<Resolved> {
        verdicts
            .iter()
            .map(|(name, grant)| {
                if vy_abi::cap::id(name).is_none() {
                    return Resolved {
                        name,
                        granted: false,
                        ask: false,
                    };
                }
                let user = self.decision(origin, name);
                let (granted, ask) = match (grant, user) {
                    (_, Some(allow)) => (allow, false),
                    (Grant::Auto, None) => (true, false),
                    (Grant::Ask, None) => (false, true),
                    (Grant::Denied, None) => (false, false),
                };
                Resolved { name, granted, ask }
            })
            .collect()
    }
}

/// The capability a page asks for to be told who the user is
/// (SPEC-8.2.5).
pub const IDENTITY: &str = "identity";

/// The capability a page asks for to have letters sealed and opened in
/// the user's name (SPEC-8.2.6).
pub const MESSAGING: &str = "messaging";

/// The capabilities whose yes is for an account.
const ACCOUNT_CAPS: [&str; 2] = [IDENTITY, MESSAGING];

/// An account's number from the 32 hexadecimal digits of a line.
fn account_of(text: &str) -> Option<[u8; 16]> {
    let digits = text.as_bytes();
    if digits.len() != 32 || !digits.iter().all(u8::is_ascii_hexdigit) {
        return None;
    }
    let mut account = [0u8; 16];
    for (byte, pair) in account.iter_mut().zip(text.as_bytes().chunks(2)) {
        *byte = u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok()?;
    }
    Some(account)
}

/// Where the answers about a page SPEC-7.4.7 covers are kept: its origin
/// and the key its origin serves, which DNS does not confirm. Another
/// key at the same origin is asked about again, and nothing decided for
/// the origin itself applies here or the other way round: `#` cannot be
/// part of an origin (SPEC-7.1.2), and the key is the whole key as 64 hex
/// digits (`Fetched::unconfirmed_key`), not a string the page chose.
pub fn unconfirmed_scope(origin: &str, key: &str) -> String {
    format!("{origin}#{key}")
}

/// One requested capability as the shell will treat it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Resolved {
    /// Canonical name.
    pub name: &'static str,
    /// Granted at load.
    pub granted: bool,
    /// The user must be asked (a dialog), after which `granted` may change.
    pub ask: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-G.2.1: `identity` is never granted when a page loads and
    /// never asked about then: the question belongs to the page's first
    /// request for an assertion. A decision is not kept for it among
    /// those of the capabilities a page has from its load.
    #[test]
    fn spec_g_2_1_identity_is_not_granted_or_asked_at_load() {
        let dir = std::env::temp_dir().join(format!("vy-grants-id-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("grants.txt");
        let verdicts = [("clipboard", Grant::Ask), ("identity", Grant::Ask)];
        let mut store = GrantStore::open(&path);
        let at_load = |store: &GrantStore| -> Vec<(&str, bool, bool)> {
            store
                .resolve("vy://a.example", &verdicts)
                .iter()
                .map(|x| (x.name, x.granted, x.ask))
                .collect()
        };
        assert_eq!(
            at_load(&store),
            [("clipboard", false, true), ("identity", false, false)]
        );
        store.set("vy://a.example", "identity", true);
        store.set("vy://a.example", "clipboard", true);
        assert_eq!(
            at_load(&store),
            [("clipboard", true, false), ("identity", false, false)]
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("identity"), "{text}");
        let (ada, bo) = ([0xAD; 16], [0xB0; 16]);
        assert_eq!(
            store.identity("vy://a.example", Some(&ada)),
            None,
            "nobody was asked"
        );

        // The answer to the question is kept, for the origin it was
        // given for, and is still nothing at a load. A yes is for the
        // account it was given for (SPEC-G.2.6): another account in the
        // client, or nobody, has no yes. A no is anybody's.
        store.set_identity("vy://a.example", Some(ada));
        store.set_identity("vy://b.example", None);
        let mut again = GrantStore::open(&path);
        assert_eq!(again.identity("vy://a.example", Some(&ada)), Some(true));
        assert_eq!(again.identity("vy://a.example", Some(&bo)), None);
        assert_eq!(again.identity("vy://a.example", None), None);
        for who in [Some(&ada), Some(&bo), None] {
            assert_eq!(again.identity("vy://b.example", who), Some(false));
            assert_eq!(again.identity("vy://c.example", who), None);
        }
        assert_eq!(
            at_load(&again),
            [("clipboard", true, false), ("identity", false, false)]
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "the file names an account");
        }
        // A yes whose line names no account, as somebody might write
        // one by hand, is no answer.
        let text = std::fs::read_to_string(&path).unwrap();
        let hand = format!("{text}vy://d.example\tidentity\tallow\n");
        std::fs::write(&path, hand).unwrap();
        assert_eq!(
            GrantStore::open(&path).identity("vy://d.example", Some(&ada)),
            None
        );
        // Logging out forgets every yes and no no; taking an answer
        // back forgets that one.
        again.set_identity("vy://e.example", Some(ada));
        again.forget_identity_yeses();
        again.forget_identity("vy://c.example");
        let third = GrantStore::open(&path);
        assert_eq!(third.identity("vy://a.example", Some(&ada)), None);
        assert_eq!(third.identity("vy://e.example", Some(&ada)), None);
        assert_eq!(third.identity("vy://b.example", Some(&ada)), Some(false));
        let mut third = third;
        third.forget_identity("vy://b.example");
        assert_eq!(
            GrantStore::open(&path).identity("vy://b.example", None),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-8.2.3, SPEC-9.2.1, SPEC-9.5.1: the default policy applies
    /// until the user decides; decisions are per origin and capability,
    /// survive a reopen, and revoking one makes the policy apply again;
    /// names outside 1.0 are never stored.
    #[test]
    fn spec_9_2_1_grants_persist_per_origin() {
        let dir = std::env::temp_dir().join(format!("vy-grants-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("grants.txt");
        let verdicts = [
            ("net", Grant::Auto),
            ("clipboard", Grant::Ask),
            ("hires_time", Grant::Denied),
        ];
        let mut store = GrantStore::open(&path);
        let r = store.resolve("vy://a.example", &verdicts);
        assert_eq!(
            r,
            vec![
                Resolved {
                    name: "net",
                    granted: true,
                    ask: false
                },
                Resolved {
                    name: "clipboard",
                    granted: false,
                    ask: true
                },
                Resolved {
                    name: "hires_time",
                    granted: false,
                    ask: false
                },
            ]
        );
        store.set("vy://a.example", "clipboard", true);
        store.set("vy://a.example", "net", false);
        store.set("vy://b.example", "hires_time", true);
        store.set("vy://a.example", "teleport", true);
        let r = store.resolve("vy://a.example", &verdicts);
        assert_eq!(
            r.iter()
                .map(|x| (x.name, x.granted, x.ask))
                .collect::<Vec<_>>(),
            vec![
                ("net", false, false),
                ("clipboard", true, false),
                ("hires_time", false, false)
            ]
        );
        let r = store.resolve("vy://b.example", &verdicts);
        assert_eq!(
            r.iter()
                .map(|x| (x.name, x.granted, x.ask))
                .collect::<Vec<_>>(),
            vec![
                ("net", true, false),
                ("clipboard", false, true),
                ("hires_time", true, false)
            ],
            "another origin has its own decisions"
        );
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("teleport"));
        assert_eq!(text.lines().count(), 3);

        let mut again = GrantStore::open(&path);
        assert_eq!(again.decision("vy://a.example", "clipboard"), Some(true));
        assert_eq!(again.decision("vy://a.example", "net"), Some(false));
        again.clear("vy://a.example", "net");
        assert_eq!(again.decision("vy://a.example", "net"), None);
        assert!(again.resolve("vy://a.example", &verdicts)[0].granted);
        let third = GrantStore::open(&path);
        assert_eq!(
            third.decision("vy://a.example", "net"),
            None,
            "cleared on disk too"
        );
        let _ = std::fs::remove_dir_all(&dir);

        let mut mem = GrantStore::in_memory();
        mem.set("vy://x", "ime", false);
        assert_eq!(mem.decision("vy://x", "ime"), Some(false));
        // A corrupt line is skipped, the rest kept.
        let mut loaded = GrantStore::in_memory();
        loaded.load(
            "vy://x\tnet\tallow\ngarbage\nvy://x\tnet\tmaybe\nvy://y\tstorage\tdeny\textra\n",
        );
        assert_eq!(loaded.decisions.len(), 1);
    }
}
