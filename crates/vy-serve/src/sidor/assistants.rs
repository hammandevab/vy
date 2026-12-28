//! The assistants an account has connected (`docs/bygg/README.md`, steg
//! 3): a chat in claude.ai, ChatGPT or Claude Code that builds and
//! publishes the account's pages through the site's connector
//! (`mcp.rs`), with tokens of its own and nothing else.
//!
//! An assistant is approved in VyberWeb on the page `koppla`
//! ([`Sidor::assistant_begin`]), gets its first tokens when the
//! assistant's client exchanges the code for them
//! ([`Sidor::assistant_tokens`]), and new ones each time it refreshes
//! them ([`Sidor::assistant_refresh`]). An access token holds
//! [`ACCESS_MS`]; a refresh token is taken once, and a new one comes with
//! each refresh. A refresh token that was replaced is taken once more
//! within [`GRACE_MS`], for an answer that was lost on its way; after
//! that it ends the assistant, as one that was stolen would (OAuth 2.1,
//! section 4.3.1). The token of the answer that was thought lost is
//! remembered as well ([`Assistant::skipped`]): should it come after all,
//! two hold tokens of the same assistant, and it ends.
//!
//! The server keeps no token, only the SHA-256 of each, in the account's
//! directory (`assistants`), so that the tokens hold across a restart. An
//! account has at most [`MAX_ASSISTANTS`]. `publicera` lists them and
//! removes one ([`Sidor::assistant_remove`]); "Börja om", a new password
//! ([`Sidor::new_password`]) and a removed account remove them all.
//! A token of an assistant is taken nowhere but at the connector: not
//! under `/_vy/bygg/`, `/_vy/sidor/`, `/_vy/keep/`, `/_vy/id/` or Brev's
//! relay, which know only their own keys.

use super::{account_dir, text, Account, Inner, Sidor, Who};
use crate::Reply;
use std::collections::VecDeque;
use std::path::Path;
use vy_manifest::Hash;

/// The most assistants of an account.
pub const MAX_ASSISTANTS: usize = 5;
/// How long an access token holds.
pub const ACCESS_MS: u64 = 3600 * 1000;
/// How long a refresh token that was just replaced is taken once more.
pub const GRACE_MS: u64 = 60 * 1000;
/// How long an approved assistant waits for its first tokens before it
/// is forgotten.
pub const UNCLAIMED_MS: u64 = 15 * 60 * 1000;
/// What an access token's text form starts with.
pub const ACCESS_PREFIX: &str = "vyat_";
/// What a refresh token's text form starts with.
pub const REFRESH_PREFIX: &str = "vyrt_";
/// What a key's text form starts with: a token that a person makes on the
/// page `bygg` and gives an assistant that takes one, such as Claude Code.
pub const KEY_PREFIX: &str = "vybk_";
/// How long a key holds: a year.
pub const KEY_MS: u64 = 365 * 24 * 3600 * 1000;
/// The most answers of one assistant that may be lost on their way: past
/// that it ends, for each has a token that is still to be known.
const MAX_SKIPPED: usize = 32;
/// The file of an account's assistants.
const FILE: &str = "assistants";
/// How seldom the time an assistant was last used is written, in seconds.
const USED_EVERY_S: u64 = 60;

/// An assistant as the server keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Assistant {
    /// What `publicera` names it by, to remove it.
    pub(crate) id: [u8; 8],
    /// The host its tokens go to, as the person approved it: `claude.ai`.
    pub(crate) client: String,
    /// The SHA-256 of the OAuth client's id: its refreshes are its own.
    client_id: [u8; 32],
    /// When it was approved and last used, in seconds since 1970.
    pub(crate) created: u64,
    pub(crate) used: u64,
    /// The SHA-256 of its refresh token, once it has one.
    refresh: Option<[u8; 32]>,
    /// The one before, and when it was replaced (milliseconds).
    previous: Option<([u8; 32], u64)>,
    /// Those of the answers taken as lost, when the one before them was
    /// sent once more: never to be seen again.
    skipped: Vec<[u8; 32]>,
    /// The SHA-256 of its access token and until when it holds
    /// (milliseconds).
    access: Option<([u8; 32], u64)>,
}

/// Tokens given to an assistant.
#[derive(Clone, Debug)]
pub(crate) struct Tokens {
    pub(crate) access: String,
    pub(crate) refresh: String,
    /// Seconds the access token holds.
    pub(crate) expires_in: u64,
}

/// Why a bearer token is not an assistant's.
#[derive(Debug)]
pub(crate) enum Unknown {
    /// None was sent.
    Missing,
    /// One was, and it is no assistant's now: unknown, over its time, or
    /// its assistant removed.
    Invalid,
    /// The assistant's account may not publish: the site's word.
    Refused(Reply),
}

fn hash(bytes: &[u8]) -> [u8; 32] {
    Hash::of(bytes).0
}

fn random<const N: usize>() -> Option<[u8; N]> {
    let mut out = [0u8; N];
    getrandom::getrandom(&mut out).ok()?;
    Some(out)
}

/// A token's 32 bytes from its text form with `prefix`.
fn parse(text: &str, prefix: &str) -> Option<[u8; 32]> {
    vy_manifest::from_hex::<32>(text.trim().strip_prefix(prefix)?)
}

fn opt_hex(v: &Option<[u8; 32]>) -> String {
    v.map_or_else(|| "-".into(), |h| vy_manifest::hex(&h))
}

impl Assistant {
    fn line(&self) -> String {
        let (prev, prev_at) = self
            .previous
            .map_or(("-".to_string(), 0), |(h, t)| (vy_manifest::hex(&h), t));
        let (access, until) = self
            .access
            .map_or(("-".to_string(), 0), |(h, t)| (vy_manifest::hex(&h), t));
        let skipped = if self.skipped.is_empty() {
            "-".to_string()
        } else {
            let all: Vec<String> = self.skipped.iter().map(|h| vy_manifest::hex(h)).collect();
            all.join(",")
        };
        format!(
            "{} {} {} {} {} {} {prev} {prev_at} {access} {until} {skipped}\n",
            vy_manifest::hex(&self.id),
            self.created,
            self.used,
            vy_manifest::hex(self.client.as_bytes()),
            vy_manifest::hex(&self.client_id),
            opt_hex(&self.refresh),
        )
    }

    fn parse(line: &str) -> Option<Assistant> {
        let f: Vec<&str> = line.split(' ').collect();
        if f.len() != 11 {
            return None;
        }
        let hash = |s: &str| -> Option<Option<[u8; 32]>> {
            if s == "-" {
                Some(None)
            } else {
                vy_manifest::from_hex::<32>(s).map(Some)
            }
        };
        let client = (0..f[3].len())
            .step_by(2)
            .map(|i| {
                f[3].get(i..i + 2)
                    .and_then(|b| u8::from_str_radix(b, 16).ok())
            })
            .collect::<Option<Vec<u8>>>()
            .and_then(|b| String::from_utf8(b).ok())?;
        Some(Assistant {
            id: vy_manifest::from_hex::<8>(f[0])?,
            created: f[1].parse().ok()?,
            used: f[2].parse().ok()?,
            client,
            client_id: vy_manifest::from_hex::<32>(f[4])?,
            refresh: hash(f[5])?,
            previous: hash(f[6])?.map(|h| (h, f[7].parse().unwrap_or(0))),
            access: hash(f[8])?.map(|h| (h, f[9].parse().unwrap_or(0))),
            skipped: match f[10] {
                "-" => Vec::new(),
                all => all
                    .split(',')
                    .map(vy_manifest::from_hex::<32>)
                    .collect::<Option<Vec<_>>>()?,
            },
        })
    }

    /// The hashes it is found by.
    fn hashes(&self) -> impl Iterator<Item = [u8; 32]> + '_ {
        self.refresh
            .into_iter()
            .chain(self.previous.map(|(h, _)| h))
            .chain(self.access.map(|(h, _)| h))
            .chain(self.skipped.iter().copied())
    }

    /// Approved and never given tokens, for longer than [`UNCLAIMED_MS`];
    /// or a key whose time is over.
    fn unclaimed(&self, now: u64) -> bool {
        match (self.refresh, self.access) {
            (None, None) => self.created * 1000 + UNCLAIMED_MS <= now,
            (None, Some((_, until))) => until <= now,
            _ => false,
        }
    }

    /// Whether it is a key ([`Sidor::assistant_key`]), which is never
    /// renewed, and not one that was approved.
    pub(crate) fn is_key(&self) -> bool {
        self.refresh.is_none() && self.access.is_some()
    }

    /// New tokens: the access token and the refresh token, with the
    /// refresh token it had kept as the one before.
    fn rotate(&mut self, now: u64) -> Option<Tokens> {
        let access: [u8; 32] = random()?;
        let refresh: [u8; 32] = random()?;
        self.previous = self.refresh.map(|h| (h, now));
        self.refresh = Some(hash(&refresh));
        self.access = Some((hash(&access), now + ACCESS_MS));
        self.used = now / 1000;
        Some(Tokens {
            access: format!("{ACCESS_PREFIX}{}", vy_manifest::hex(&access)),
            refresh: format!("{REFRESH_PREFIX}{}", vy_manifest::hex(&refresh)),
            expires_in: ACCESS_MS / 1000,
        })
    }
}

/// An account's assistants, as its directory has them.
pub(super) fn read(dir: &Path) -> Vec<Assistant> {
    std::fs::read_to_string(dir.join(FILE))
        .unwrap_or_default()
        .lines()
        .filter_map(Assistant::parse)
        .collect()
}

/// Write the assistants of account `uid` anew, whole in place of what was.
fn write(dir: &Path, uid: &[u8; 16], all: &[Assistant]) -> std::io::Result<()> {
    let dir = account_dir(dir, uid);
    std::fs::create_dir_all(&dir)?;
    let text: String = all.iter().map(Assistant::line).collect();
    let tmp = dir.join(format!("{FILE}.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, dir.join(FILE))
}

impl Inner {
    /// Index the assistants of `uid` by their hashes.
    pub(super) fn index_assistants(&mut self, uid: [u8; 16]) {
        let Some(a) = self.accounts.get(&uid) else {
            return;
        };
        let found: Vec<([u8; 32], [u8; 8])> = a
            .assistants
            .iter()
            .flat_map(|s| s.hashes().map(move |h| (h, s.id)))
            .collect();
        for (h, id) in found {
            self.by_assistant.insert(h, (uid, id));
        }
    }

    /// Forget the hashes of the assistants of `uid` from the index.
    pub(super) fn unindex_assistants(&mut self, uid: &[u8; 16]) {
        self.by_assistant.retain(|_, (u, _)| u != uid);
    }

    /// Write the assistants of `uid` and index them anew: when they cannot
    /// be written, they are what the file still has.
    pub(super) fn keep_assistants(&mut self, uid: [u8; 16]) -> bool {
        let dir = self.dir.clone();
        let written = match self.accounts.get(&uid) {
            Some(a) => write(&dir, &uid, &a.assistants).is_ok(),
            None => return false,
        };
        if !written {
            let on_disk = read(&account_dir(&dir, &uid));
            if let Some(a) = self.accounts.get_mut(&uid) {
                a.assistants = on_disk;
            }
        }
        self.unindex_assistants(&uid);
        self.index_assistants(uid);
        written
    }
}

impl Sidor {
    /// Approve an assistant whose tokens go to `client` (a host) for the
    /// account `who`, for the OAuth client `client_id`: its id. Refused
    /// for an account that may not publish (403) and for one with
    /// [`MAX_ASSISTANTS`] (409).
    pub(crate) fn assistant_begin(
        &self,
        who: &Who,
        client: &str,
        client_id: &str,
        now: u64,
    ) -> Result<[u8; 8], Reply> {
        self.assistant_new(who, client, hash(client_id.as_bytes()), None, now)
    }

    /// A key called `label` for an assistant of the account `who` that is
    /// given one instead of asking: its text, which is said this once. It
    /// opens what an approved assistant's token does and nothing else,
    /// holds [`KEY_MS`], and is listed and removed as an assistant.
    pub(crate) fn assistant_key(&self, who: &Who, label: &str, now: u64) -> Result<String, Reply> {
        let no = || text(503, "no randomness");
        let key: [u8; 32] = random().ok_or_else(no)?;
        // Of no OAuth client: no code and no refresh token is ever its.
        let nobody: [u8; 32] = random().ok_or_else(no)?;
        let access = Some((hash(&key), now + KEY_MS));
        self.assistant_new(who, label, nobody, access, now)?;
        Ok(format!("{KEY_PREFIX}{}", vy_manifest::hex(&key)))
    }

    fn assistant_new(
        &self,
        who: &Who,
        client: &str,
        client_id: [u8; 32],
        access: Option<([u8; 32], u64)>,
        now: u64,
    ) -> Result<[u8; 8], Reply> {
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return Err(text(404, "not found"));
        };
        if let Some(no) = Self::refused(inner, &who.name) {
            return Err(no);
        }
        let dir = inner.dir.clone();
        let fresh = !inner.accounts.contains_key(&who.uid);
        let account = inner.accounts.entry(who.uid).or_insert_with(|| Account {
            name: who.name.clone(),
            key: None,
            tokens: Vec::new(),
            assistants: Vec::new(),
            bytes: 0,
            uploads: VecDeque::new(),
            uploading: false,
            deleted: false,
        });
        account.assistants.retain(|a| !a.unclaimed(now));
        if account.assistants.len() >= MAX_ASSISTANTS {
            return Err(text(
                409,
                "the account has as many assistants as it may: remove one on publicera first",
            ));
        }
        let Some(id) = random::<8>() else {
            return Err(text(503, "no randomness"));
        };
        account.assistants.push(Assistant {
            id,
            client: client.to_string(),
            client_id,
            created: now / 1000,
            used: 0,
            refresh: None,
            previous: None,
            skipped: Vec::new(),
            access,
        });
        // An account that had published nothing yet is one from now on:
        // its first page is built and published through the assistant.
        if fresh && super::write_account(&dir, &who.uid, account).is_err() {
            inner.accounts.remove(&who.uid);
            return Err(text(500, "could not keep the account"));
        }
        inner.by_label.insert(super::label_of(&who.name), who.uid);
        if !inner.keep_assistants(who.uid) {
            return Err(text(500, "could not keep the assistant"));
        }
        Ok(id)
    }

    /// The first tokens of the assistant `id` of `uid`, for the OAuth
    /// client `client_id`: none when it is gone, has had its first, or is
    /// another client's.
    pub(crate) fn assistant_tokens(
        &self,
        uid: &[u8; 16],
        id: &[u8; 8],
        client_id: &str,
        now: u64,
    ) -> Option<Tokens> {
        let mut guard = self.inner();
        let inner = guard.as_mut()?;
        if inner
            .accounts
            .get(uid)
            .is_some_and(|a| Self::refused(inner, &a.name).is_some())
        {
            return None;
        }
        let a = inner
            .accounts
            .get_mut(uid)?
            .assistants
            .iter_mut()
            .find(|a| &a.id == id)?;
        if a.refresh.is_some() || a.is_key() || a.client_id != hash(client_id.as_bytes()) {
            return None;
        }
        let tokens = a.rotate(now)?;
        inner.keep_assistants(*uid).then_some(tokens)
    }

    /// New tokens for the refresh token `refresh`, sent by the OAuth
    /// client `client_id` when it said which it is. The one that was just
    /// replaced is taken once more within [`GRACE_MS`]; later it ends the
    /// assistant. `Err` is what the token endpoint says (`invalid_grant`).
    pub(crate) fn assistant_refresh(
        &self,
        refresh: &str,
        client_id: Option<&str>,
        now: u64,
    ) -> Result<Tokens, &'static str> {
        let given = parse(refresh, REFRESH_PREFIX).ok_or("the refresh token is not one")?;
        let h = hash(&given);
        let mut guard = self.inner();
        let inner = guard.as_mut().ok_or("not on")?;
        let (uid, id) = *inner
            .by_assistant
            .get(&h)
            .ok_or("the refresh token is not known here")?;
        let name = inner.accounts.get(&uid).map(|a| a.name.clone());
        if name.is_none_or(|n| Self::refused(inner, &n).is_some()) {
            return Err("the account may not publish");
        }
        let Some(a) = inner
            .accounts
            .get_mut(&uid)
            .and_then(|acc| acc.assistants.iter_mut().find(|a| a.id == id))
        else {
            return Err("the refresh token is not known here");
        };
        if client_id.is_some_and(|c| hash(c.as_bytes()) != a.client_id) {
            return Err("the refresh token is another client's");
        }
        let current = a.refresh == Some(h);
        let again = a
            .previous
            .is_some_and(|(p, at)| p == h && now < at + GRACE_MS);
        if !current && (!again || a.skipped.len() >= MAX_SKIPPED) {
            // A replaced token, after its grace, or one of an answer that
            // was taken as lost: stolen, or a client that kept the wrong
            // one. The assistant ends either way.
            if let Some(acc) = inner.accounts.get_mut(&uid) {
                acc.assistants.retain(|a| a.id != id);
            }
            inner.keep_assistants(uid);
            return Err("the refresh token was replaced already: the assistant is removed");
        }
        let tokens = if again {
            // The answer to the one before was lost: the newer pair is
            // replaced, and the one before is spent: its next use ends
            // the assistant. So does the newer one, should it come: then
            // the answer was not lost, and another holds the one before.
            let newer = a.refresh;
            let t = a.rotate(now).ok_or("no randomness")?;
            a.previous = Some((h, 0));
            a.skipped.extend(newer);
            t
        } else {
            a.rotate(now).ok_or("no randomness")?
        };
        if inner.keep_assistants(uid) {
            Ok(tokens)
        } else {
            Err("the tokens could not be kept")
        }
    }

    /// The account the access token in `authorization` (`Bearer vyat_…`),
    /// or the key (`Bearer vybk_…`), is an assistant's of, at `now`.
    pub(crate) fn who_by_assistant(
        &self,
        authorization: Option<&str>,
        now: u64,
    ) -> Result<Who, Unknown> {
        let given = authorization
            .map(str::trim)
            .and_then(|a| {
                a.strip_prefix("Bearer ")
                    .or_else(|| a.strip_prefix("bearer "))
            })
            .ok_or(Unknown::Missing)?;
        let token = parse(given, ACCESS_PREFIX)
            .or_else(|| parse(given, KEY_PREFIX))
            .ok_or(Unknown::Invalid)?;
        let h = hash(&token);
        let mut guard = self.inner();
        let inner = guard.as_mut().ok_or(Unknown::Invalid)?;
        let (uid, id) = *inner.by_assistant.get(&h).ok_or(Unknown::Invalid)?;
        let Some(account) = inner.accounts.get(&uid) else {
            return Err(Unknown::Invalid);
        };
        let name = account.name.clone();
        let holds = account
            .assistants
            .iter()
            .any(|a| a.id == id && a.access.is_some_and(|(x, until)| x == h && now < until));
        if !holds {
            return Err(Unknown::Invalid);
        }
        if let Some(no) = Self::refused(inner, &name) {
            return Err(Unknown::Refused(no));
        }
        let s = now / 1000;
        let stale = inner
            .accounts
            .get_mut(&uid)
            .and_then(|acc| acc.assistants.iter_mut().find(|a| a.id == id))
            .is_some_and(|a| {
                let stale = s >= a.used + USED_EVERY_S;
                if stale {
                    a.used = s;
                }
                stale
            });
        if stale {
            inner.keep_assistants(uid);
        }
        Ok(Who { uid, name })
    }

    /// The assistants of `uid` at `now`, in the order they were approved.
    pub(crate) fn assistants_of(&self, uid: &[u8; 16], now: u64) -> Vec<Assistant> {
        let guard = self.inner();
        guard
            .as_ref()
            .and_then(|i| i.accounts.get(uid))
            .map(|a| {
                a.assistants
                    .iter()
                    .filter(|a| !a.unclaimed(now))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Remove the assistant `id` of `uid`: whether there was one.
    pub(crate) fn assistant_remove(&self, uid: &[u8; 16], id: &[u8; 8]) -> bool {
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return false;
        };
        let Some(account) = inner.accounts.get_mut(uid) else {
            return false;
        };
        let before = account.assistants.len();
        account.assistants.retain(|a| &a.id != id);
        if account.assistants.len() == before {
            return false;
        }
        inner.keep_assistants(*uid);
        true
    }

    /// `uid` has a new password, which is what a person does who thinks
    /// somebody else is them: every session, every publishing key and every
    /// assistant of the account is out, whatever the disk says. `false`
    /// when that could not be written down, so that they would be back
    /// after a restart (granskning 0206, fynd 1 and 6).
    pub(crate) fn new_password(&self, uid: &[u8; 16]) -> bool {
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return true;
        };
        inner.tickets.retain(|_, t| t.uid != *uid);
        let dir = inner.dir.clone();
        let Some(account) = inner.accounts.get_mut(uid) else {
            return true;
        };
        let tokens: Vec<[u8; 32]> = account.tokens.drain(..).map(|t| t.hash).collect();
        account.assistants.clear();
        // Written whether or not there is anything here: what could not be
        // written the last time is still in the files (granskning 0206,
        // fynd 19).
        let mut kept = super::write_account(&dir, uid, account).is_ok();
        let file = account_dir(&dir, uid).join("assistants");
        if file.exists() {
            kept &= write(&dir, uid, &[]).is_ok() || std::fs::remove_file(&file).is_ok();
        }
        for hash in tokens {
            inner.by_token.remove(&hash);
        }
        inner.unindex_assistants(uid);
        kept
    }

    /// Every time of the assistants of `uid` `by_ms` earlier, for the
    /// tests: their access tokens and their replaced refresh tokens.
    #[cfg(test)]
    pub(crate) fn assistants_age(&self, uid: &[u8; 16], by_ms: u64) {
        if let Some(a) = self.inner().as_mut().and_then(|i| i.accounts.get_mut(uid)) {
            for s in &mut a.assistants {
                s.previous = s.previous.map(|(h, t)| (h, t.saturating_sub(by_ms)));
                s.access = s.access.map(|(h, t)| (h, t.saturating_sub(by_ms)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_assistant_is_written_and_read_back() {
        let a = Assistant {
            id: [7; 8],
            client: "claude.ai".into(),
            client_id: [1; 32],
            created: 1_800_000_000,
            used: 1_800_000_100,
            refresh: Some([2; 32]),
            previous: Some(([3; 32], 1_800_000_050_000)),
            skipped: vec![[7; 32], [8; 32]],
            access: Some(([4; 32], 1_800_003_600_000)),
        };
        assert_eq!(Assistant::parse(a.line().trim_end()), Some(a.clone()));
        let b = Assistant {
            refresh: None,
            previous: None,
            skipped: Vec::new(),
            access: None,
            ..a
        };
        assert_eq!(Assistant::parse(b.line().trim_end()), Some(b));
        assert_eq!(Assistant::parse("x y"), None);
    }
}
