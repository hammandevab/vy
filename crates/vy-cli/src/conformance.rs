//! Conformance suite runner (SPEC-12.1.2, SPEC-12.2.2, SPEC-12.2.4).
//!
//! `conformance/cases.toml` lists cases; each renders a module at a size and
//! scale and compares the pixels with `conformance/golden/<name>.png`. A case
//! may also name a semantic tree under `conformance/semantic/`, grant
//! capabilities to the headless host, declare canned responses for
//! `fetch_begin`, preset what an earlier visit stored, and replay input
//! and host events before the final frame, so focus, hover, scroll,
//! paused, reflowed, persisted and delivered states are testable. Every frame a case runs is measured in fuel, and
//! the rasterization of its image in work units: a case over the 8 ms
//! budget of SPEC-5.3.3 fails unless it scripts the breach itself.

use crate::{
    CannedResponse, Letters, Persona, RenderOutput, RenderRequest, ScriptedEvent, Step, Who,
};
use anyhow::{anyhow, bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};
use vy_abi::level;
use vy_manifest::{mime_for_path, CapabilityRequests, Draft, Manifest, ResourceInput, SigningKey};
use vy_render::{diff_ratio, Resource, RgbaImage};
use vy_runtime::{Capabilities, LogEntry, LogSource, SemNode, FRAME_BUDGET_FUEL, FUEL_PER_MS};
use vy_shell::page::{LoadedPage, Source};

/// Largest accepted fraction of differing pixels (0.1 %, SPEC-12.2.2).
pub const MAX_DIFF_RATIO: f64 = 0.001;
/// Path of the case list relative to the repository root.
pub const CASES_FILE: &str = "conformance/cases.toml";

/// One conformance case.
#[derive(Clone, Debug, PartialEq)]
pub struct Case {
    /// Golden image name, `<module>-<WxH>@<scale>[-<state>]`.
    pub name: String,
    /// Module name under `target/wasm/`.
    pub module: String,
    /// Logical width.
    pub width: u32,
    /// Logical height.
    pub height: u32,
    /// DPI scale.
    pub scale: f32,
    /// Most frames to run before rasterizing (see `RenderRequest::frames`).
    pub frames: u32,
    /// Name under `conformance/semantic/` to compare the tree with, if any.
    pub semantic: Option<String>,
    /// Name under `conformance/sound/` to compare what the page asks of
    /// sound with ([`crate::sound::score`]), if any.
    pub sound: Option<String>,
    /// Capabilities the headless host grants (SPEC-8.2.1).
    pub capabilities: Capabilities,
    /// Steps replayed after the first frame.
    pub events: Vec<Step>,
    /// Responses the headless host answers `fetch_begin` with (SPEC-5.2.7).
    pub fetch: Vec<CannedResponse>,
    /// What an earlier visit stored (SPEC-5.2.9): keys and values the
    /// first instance finds in its storage. For a case that grants
    /// `storage`, and within the manifest's quota.
    pub state: Vec<(Vec<u8>, Vec<u8>)>,
    /// Package resources as paths relative to the repository root;
    /// `resources[i]` becomes resource id `i + 1` (SPEC-4.5.1). The list
    /// must name the same files, in the same order, as the module's
    /// manifest draft; a size the case states must be the one the manifest
    /// declares (SPEC-8.1.2).
    pub resources: Vec<CaseResource>,
    /// True for a case of the whole client (SPEC-9.6.1, SPEC-11.3.2): the
    /// module runs in a tab process of the headless shell, with its
    /// manifest draft, and the golden is the composited frame, chrome
    /// included; `width` × `height` is the window. Such a case has no
    /// events, no semantic tree and grants nothing itself.
    pub shell: bool,
    /// For a shell case: the `vy://` address the page is taken to have
    /// been fetched from, signed with the suite's key and verified
    /// (SPEC-7.4.2), so the default policy decides its grants
    /// (SPEC-8.2.3) and the chrome shows the badges and the question.
    /// Without it a shell case is a local file in restricted mode
    /// (SPEC-7.4.3).
    pub address: Option<String>,
    /// Who the user is, for a page whose manifest asks for `identity`
    /// (SPEC-G.2.8) or `messaging` (SPEC-J.2.10). Without it there is
    /// nobody to ask about.
    pub identity: Option<CaseIdentity>,
    /// What the user answers the questions of Brev, and the seed of the
    /// wallet's randomness (SPEC-J.2.10), for a page whose manifest asks
    /// for `messaging`. Without it every answer is no.
    pub messaging: Option<CaseMessaging>,
}

/// What a case says the user answers about Brev (SPEC-J.2.10).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseMessaging {
    /// The answer to whether the site may send and receive letters in
    /// the user's name (SPEC-J.2.1).
    pub yes: bool,
    /// The answer to whether the page may write to an account the user
    /// has not written to (SPEC-J.2.3).
    pub peer: bool,
    /// The seed of every random byte the wallet uses in the run.
    pub seed: [u8; 32],
}

/// What the page of a case may ask of Brev (SPEC-J.2.10): nothing when
/// its manifest does not ask for `messaging`, else of the case's persona
/// with the case's answers, every one a no when the case gives none.
pub fn letters<'a>(
    requested: &CapabilityRequests,
    persona: Option<&'a Persona>,
    said: Option<&CaseMessaging>,
) -> Option<Letters<'a>> {
    requested.requests("messaging").then(|| Letters {
        persona,
        yes: said.is_some_and(|s| s.yes),
        peer: said.is_some_and(|s| s.peer),
        seed: said.map_or([0; 32], |s| s.seed),
        sealed: requested.messaging.is_some_and(|m| m.sealed),
    })
}

/// Who a case says the user is (SPEC-G.2.8): the account as its service
/// certifies it, the origin the page is taken to have been fetched from,
/// and what the user answers the client's question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseIdentity {
    /// The account's name.
    pub name: String,
    /// The account's number.
    pub account: [u8; 16],
    /// The identity's key, as its seed.
    pub key: [u8; 32],
    /// The service's host.
    pub service: String,
    /// The service's key, as its seed: the case is its own service.
    pub service_key: [u8; 32],
    /// From when the certificate holds, in seconds since 1970.
    pub issued: u64,
    /// Until when.
    pub expires: u64,
    /// The certificate's level (`vy_id::level`): 1, a name and a
    /// password, when the case says none (SPEC-G.2.8).
    pub level: u8,
    /// The page's origin, `vy://host[:port]`.
    pub origin: String,
    /// The user's answer to whether the page may know who they are.
    pub yes: bool,
}

impl CaseIdentity {
    /// The identity and the answer as the headless host takes them.
    pub fn persona(&self) -> Result<Persona> {
        let said = vy_id::Cert {
            level: self.level,
            uid: self.account,
            key: [0; 32],
            issued: self.issued,
            expires: self.expires,
            name: self.name.clone(),
            issuer: self.service.clone(),
        };
        let identity = vy_id::client::Identity::told(said, self.key, &self.service_key)
            .ok_or_else(|| anyhow!("identity: the certificate's time is no time"))?;
        Ok(Persona {
            identity,
            origin: self.origin.clone(),
            yes: self.yes,
        })
    }
}

/// What the page of a case may ask of identity (SPEC-G.2.8): nothing
/// when its manifest does not ask for `identity`, else of the case's
/// persona, or of nobody.
pub fn who<'a>(requested: &CapabilityRequests, persona: Option<&'a Persona>) -> Who<'a> {
    match (requested.requests("identity"), persona) {
        (false, _) => Who::NotAsked,
        (true, None) => Who::Nobody,
        (true, Some(persona)) => Who::Is(persona),
    }
}

/// Seed of the key the suite signs a shell case's package with when the
/// case has an `address`; the headless shell trusts the page because the
/// suite verified the signature, as the client does for a fetched page
/// under a pinned key (SPEC-7.4.2). Only ever used here.
const SHELL_TRUST_SEED: [u8; 32] = *b"vy-conformance-shell-trust-key!!";

/// One entry of a case's `resources`: a bare path, or a table with the
/// declared image size.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseResource {
    /// Path relative to the repository root.
    pub path: String,
    /// `(w, h)` as the manifest declares it, when stated.
    pub pixels: Option<(u32, u32)>,
}

impl Case {
    fn golden(&self, root: &Path) -> PathBuf {
        root.join("conformance/golden")
            .join(format!("{}.png", self.name))
    }
    /// The module's manifest draft, `conformance/manifests/<module>.json`
    /// (the publisher's input, SPEC-8.1.1; `vy-publish build` reads the
    /// same file).
    fn manifest_path(&self, root: &Path) -> PathBuf {
        root.join("conformance/manifests")
            .join(format!("{}.json", self.module))
    }
    /// The file of what the page asks of sound, when the case has one.
    fn sound_path(&self, root: &Path) -> Option<PathBuf> {
        let name = self.sound.as_ref()?;
        Some(root.join(format!("conformance/sound/{name}.txt")))
    }

    fn semantic_path(&self, root: &Path) -> Option<PathBuf> {
        self.semantic
            .as_ref()
            .map(|s| root.join("conformance/semantic").join(format!("{s}.json")))
    }
}

/// A value in the restricted TOML of `cases.toml`.
#[derive(Clone, Debug, PartialEq)]
enum Scalar {
    Str(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl Scalar {
    fn parse(v: &str, line: usize) -> Result<Self> {
        let v = v.trim();
        if let Some(inner) = v.strip_prefix('"') {
            let inner = inner
                .strip_suffix('"')
                .ok_or_else(|| anyhow!("line {line}: unterminated string"))?;
            if inner.contains('"') || inner.contains('\\') {
                bail!("line {line}: escapes are not supported");
            }
            return Ok(Self::Str(inner.to_string()));
        }
        // A TOML literal string: no escapes, so it can hold `"` and `\`
        // (a canned JSON body), but not `'`.
        if let Some(inner) = v.strip_prefix('\'') {
            let inner = inner
                .strip_suffix('\'')
                .ok_or_else(|| anyhow!("line {line}: unterminated literal string"))?;
            if inner.contains('\'') {
                bail!("line {line}: a literal string cannot hold '");
            }
            return Ok(Self::Str(inner.to_string()));
        }
        match v {
            "true" => return Ok(Self::Bool(true)),
            "false" => return Ok(Self::Bool(false)),
            _ => {}
        }
        if let Ok(i) = v.parse::<i64>() {
            return Ok(Self::Int(i));
        }
        if let Ok(f) = v.parse::<f64>() {
            return Ok(Self::Float(f));
        }
        bail!("line {line}: cannot parse value {v:?}")
    }

    fn str(&self, key: &str, line: usize) -> Result<&str> {
        match self {
            Self::Str(s) => Ok(s),
            _ => bail!("line {line}: {key} must be a quoted string"),
        }
    }

    fn num(&self, key: &str, line: usize) -> Result<f64> {
        match self {
            Self::Int(i) => Ok(*i as f64),
            Self::Float(f) => Ok(*f),
            _ => bail!("line {line}: {key} must be a number"),
        }
    }

    fn int(&self, key: &str, line: usize) -> Result<i64> {
        match self {
            Self::Int(i) => Ok(*i),
            _ => bail!("line {line}: {key} must be an integer"),
        }
    }

    fn bool(&self, key: &str, line: usize) -> Result<bool> {
        match self {
            Self::Bool(b) => Ok(*b),
            _ => bail!("line {line}: {key} must be true or false"),
        }
    }
}

/// The characters of `s` with whether each is inside a string: `"…"` or a
/// literal `'…'`, the quote characters themselves counted as inside. A
/// `'` in a `"…"` string and a `"` in a `'…'` string are text.
fn scan(s: &str) -> impl Iterator<Item = (usize, char, bool)> + '_ {
    let mut open: Option<char> = None;
    s.char_indices().map(move |(i, c)| match open {
        Some(q) if c == q => {
            open = None;
            (i, c, true)
        }
        Some(_) => (i, c, true),
        None if c == '"' || c == '\'' => {
            open = Some(c);
            (i, c, true)
        }
        None => (i, c, false),
    })
}

/// Split `s` on `sep` at bracket depth 0 and outside quotes.
fn split_top(s: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let (mut depth, mut start) = (0i32, 0usize);
    for (i, c, quoted) in scan(s) {
        match c {
            _ if quoted => {}
            '[' | '{' => depth += 1,
            ']' | '}' => depth -= 1,
            c if c == sep && depth == 0 => {
                parts.push(&s[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

/// `s` without a trailing `#` comment; a `#` inside quotes is text.
fn strip_comment(s: &str) -> &str {
    for (i, c, quoted) in scan(s) {
        if c == '#' && !quoted {
            return &s[..i];
        }
    }
    s
}

/// Net bracket depth of `s` outside quotes.
fn depth(s: &str) -> i32 {
    scan(s).fold(0, |d, (_, c, quoted)| match c {
        _ if quoted => d,
        '[' | '{' => d + 1,
        ']' | '}' => d - 1,
        _ => d,
    })
}

/// Parse `[ a, b, ... ]` into its top-level elements.
fn parse_array(v: &str, line: usize) -> Result<Vec<&str>> {
    let inner = v
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| anyhow!("line {line}: expected an array [...]"))?;
    Ok(split_top(inner, ',')
        .into_iter()
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .collect())
}

/// Parse `{ key = value, ... }` into pairs.
fn parse_table(v: &str, line: usize) -> Result<Vec<(String, Scalar)>> {
    let inner = v
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .ok_or_else(|| anyhow!("line {line}: expected an inline table {{...}}"))?;
    split_top(inner, ',')
        .into_iter()
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(|pair| {
            let (k, v) = pair
                .split_once('=')
                .ok_or_else(|| anyhow!("line {line}: expected key = value in table"))?;
            Ok((k.trim().to_string(), Scalar::parse(v, line)?))
        })
        .collect()
}

/// One resource from a bare string or a `{path, w, h}` table.
fn parse_resource(entry: &str, line: usize) -> Result<CaseResource> {
    if entry.trim_start().starts_with('{') {
        let pairs = parse_table(entry, line)?;
        let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        for (k, _) in &pairs {
            if !["path", "w", "h"].contains(&k.as_str()) {
                bail!("line {line}: resource has no key {k:?}");
            }
        }
        let path = get("path")
            .ok_or_else(|| anyhow!("line {line}: resource needs path"))?
            .str("path", line)?
            .to_string();
        let side = |key: &str| -> Result<u32> {
            let v = get(key)
                .ok_or_else(|| anyhow!("line {line}: resource needs {key}"))?
                .int(key, line)?;
            u32::try_from(v)
                .ok()
                .filter(|v| *v > 0)
                .ok_or_else(|| anyhow!("line {line}: {key} must be a positive integer"))
        };
        let pixels = match (get("w"), get("h")) {
            (None, None) => None,
            _ => Some((side("w")?, side("h")?)),
        };
        return Ok(CaseResource { path, pixels });
    }
    Ok(CaseResource {
        path: Scalar::parse(entry, line)?
            .str("resources", line)?
            .to_string(),
        pixels: None,
    })
}

/// Bytes from pairs of hexadecimal digits.
fn parse_hex(hex: &str, line: usize) -> Result<Vec<u8>> {
    let digit = |c: u8| (c as char).to_digit(16).map(|d| d as u8);
    let byte = |pair: &[u8]| Some(digit(pair[0])? << 4 | digit(*pair.get(1)?)?);
    hex.as_bytes()
        .chunks(2)
        .map(byte)
        .collect::<Option<Vec<u8>>>()
        .ok_or_else(|| anyhow!("line {line}: hex is pairs of hexadecimal digits"))
}

/// One canned response from `{url, status, body}`, the body as text, or
/// `{url, status, hex}`, the body as bytes in hexadecimal.
fn parse_fetch(table: &str, line: usize) -> Result<CannedResponse> {
    let pairs = parse_table(table, line)?;
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    for (k, _) in &pairs {
        if !["url", "status", "body", "hex"].contains(&k.as_str()) {
            bail!("line {line}: fetch has no key {k:?}");
        }
    }
    let url = get("url")
        .ok_or_else(|| anyhow!("line {line}: fetch needs url"))?
        .str("url", line)?
        .to_string();
    let status = get("status").map_or(Ok(200), |v| v.int("status", line))?;
    let status =
        i32::try_from(status).with_context(|| format!("line {line}: status out of range"))?;
    let body = match (get("body"), get("hex")) {
        (Some(text), None) => text.str("body", line)?.as_bytes().to_vec(),
        (None, Some(hex)) => parse_hex(hex.str("hex", line)?, line)?,
        (None, None) => Vec::new(),
        _ => bail!("line {line}: fetch has body or hex, not both"),
    };
    Ok(CannedResponse { url, status, body })
}

/// One stored value from `{key, value}`, the value as text, or
/// `{key, hex}`, the value as bytes in hexadecimal.
fn parse_state(table: &str, line: usize) -> Result<(Vec<u8>, Vec<u8>)> {
    let pairs = parse_table(table, line)?;
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    for (k, _) in &pairs {
        if !["key", "value", "hex"].contains(&k.as_str()) {
            bail!("line {line}: state has no key {k:?}");
        }
    }
    let key = get("key")
        .ok_or_else(|| anyhow!("line {line}: state needs key"))?
        .str("key", line)?;
    if key.is_empty() || key.len() > vy_abi::limits::MAX_STATE_KEY_BYTES as usize {
        bail!("line {line}: a state key is 1 to 256 bytes (SPEC-9.3.2)");
    }
    let value = match (get("value"), get("hex")) {
        (Some(text), None) => text.str("value", line)?.as_bytes().to_vec(),
        (None, Some(hex)) => parse_hex(hex.str("hex", line)?, line)?,
        _ => bail!("line {line}: state needs value or hex, one of them"),
    };
    Ok((key.as_bytes().to_vec(), value))
}

/// What the user answers about Brev, from `{answer, peer, seed}`
/// (SPEC-J.2.10): the two answers "yes" or "no", and 32 bytes in
/// hexadecimal.
fn parse_messaging(table: &str, line: usize) -> Result<CaseMessaging> {
    let pairs = parse_table(table, line)?;
    for (k, _) in &pairs {
        if !["answer", "peer", "seed"].contains(&k.as_str()) {
            bail!("line {line}: messaging has no key {k:?}");
        }
    }
    let text = |key: &str| -> Result<&str> {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .ok_or_else(|| anyhow!("line {line}: messaging needs {key}"))?
            .1
            .str(key, line)
    };
    let yes_no = |key: &str| -> Result<bool> {
        match text(key)? {
            "yes" => Ok(true),
            "no" => Ok(false),
            other => bail!("line {line}: messaging.{key} is \"yes\" or \"no\", not {other:?}"),
        }
    };
    Ok(CaseMessaging {
        yes: yes_no("answer")?,
        peer: yes_no("peer")?,
        seed: parse_hex(text("seed")?, line)?
            .try_into()
            .map_err(|_| anyhow!("line {line}: messaging.seed is 32 bytes in hexadecimal"))?,
    })
}

/// Who the user is, from `{name, account, key, service, service_key,
/// issued, expires, origin, answer}` (SPEC-G.2.8): `account` is 16 bytes
/// and the two keys 32, in hexadecimal; the times are seconds since
/// 1970; `answer` is "yes" or "no".
fn parse_identity(table: &str, line: usize) -> Result<CaseIdentity> {
    const KEYS: [&str; 10] = [
        "name",
        "account",
        "key",
        "service",
        "service_key",
        "issued",
        "expires",
        "level",
        "origin",
        "answer",
    ];
    let pairs = parse_table(table, line)?;
    for (k, _) in &pairs {
        if !KEYS.contains(&k.as_str()) {
            bail!("line {line}: identity has no key {k:?}");
        }
    }
    let text = |key: &str| -> Result<&str> {
        pairs
            .iter()
            .find(|(k, _)| k == key)
            .ok_or_else(|| anyhow!("line {line}: identity needs {key}"))?
            .1
            .str(key, line)
    };
    fn bytes<const N: usize>(hex: &str, key: &str, line: usize) -> Result<[u8; N]> {
        parse_hex(hex, line)?
            .try_into()
            .map_err(|_| anyhow!("line {line}: identity.{key} is {N} bytes in hexadecimal"))
    }
    let time = |key: &str| -> Result<u64> {
        let v = pairs
            .iter()
            .find(|(k, _)| k == key)
            .ok_or_else(|| anyhow!("line {line}: identity needs {key}"))?
            .1
            .int(key, line)?;
        u64::try_from(v).with_context(|| format!("line {line}: identity.{key} is a time"))
    };
    let name = text("name")?;
    if !vy_id::name_ok(name) {
        bail!("line {line}: identity.name is not a name an account can have");
    }
    // The origin as a client writes the one it fetched a page from
    // (SPEC-G.2.4): what `Address` makes of it is the text itself.
    let origin = text("origin")?;
    let written = vy_proto::Address::parse(origin).map(|a| a.origin());
    if written.as_deref() != Ok(origin) || origin.len() > 255 {
        bail!(
            "line {line}: identity.origin is vy://host[:port] as a client writes it: \
             the host in lower case, no port 443, nothing after it"
        );
    }
    let service = text("service")?;
    if service.is_empty() || service.len() > 255 {
        bail!("line {line}: identity.service is a host");
    }
    let (issued, expires) = (time("issued")?, time("expires")?);
    if issued >= expires {
        bail!("line {line}: identity expires after it is issued");
    }
    let yes = match text("answer")? {
        "yes" => true,
        "no" => false,
        other => bail!("line {line}: identity.answer is \"yes\" or \"no\", not {other:?}"),
    };
    // The certificate's level, 1 when the case says none (SPEC-G.2.8).
    let level = match pairs.iter().find(|(k, _)| k == "level") {
        None => vy_id::level::PASSWORD,
        Some((_, v)) => u8::try_from(v.int("level", line)?)
            .ok()
            .filter(|l| *l >= 1)
            .ok_or_else(|| anyhow!("line {line}: identity.level is 1 to 255"))?,
    };
    Ok(CaseIdentity {
        name: name.to_string(),
        account: bytes(text("account")?, "account", line)?,
        key: bytes(text("key")?, "key", line)?,
        service: service.to_string(),
        service_key: bytes(text("service_key")?, "service_key", line)?,
        issued,
        expires,
        level,
        origin: origin.to_string(),
        yes,
    })
}

/// One step from its inline table: `kind` plus the arguments of that kind,
/// and `after_frames` for any kind.
fn parse_event(table: &str, line: usize) -> Result<Step> {
    let pairs = parse_table(table, line)?;
    let get = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v);
    let num = |key: &str, default: f64| -> Result<f32> {
        Ok(get(key).map_or(Ok(default), |v| v.num(key, line))? as f32)
    };
    let int = |key: &str, default: i64| -> Result<i32> {
        let v = get(key).map_or(Ok(default), |v| v.int(key, line))?;
        i32::try_from(v).with_context(|| format!("line {line}: {key} out of range"))
    };
    let flag = |key: &str| -> Result<bool> { get(key).map_or(Ok(false), |v| v.bool(key, line)) };
    let need = |key: &str| -> Result<&Scalar> {
        get(key).ok_or_else(|| anyhow!("line {line}: event needs {key}"))
    };
    let kind = need("kind")?.str("kind", line)?;
    let known: &[&str] = match kind {
        "pointer_move" => &["x", "y", "buttons", "modifiers"],
        "pointer_down" | "pointer_up" => &["x", "y", "button", "modifiers"],
        "pointer_leave" | "budget" | "suspend" | "reinit" | "fetch_done" => &[],
        "pointer_delta" => &["dx", "dy", "buttons", "modifiers"],
        "pad" => &["buttons", "lx", "ly", "rx", "ry", "lt", "rt"],
        "scroll" => &["dx", "dy", "lines", "modifiers"],
        "key_down" => &["code", "modifiers", "repeat"],
        "key_up" => &["code", "modifiers"],
        "text_input" => &["text"],
        "focus" => &["node", "gained", "keyboard"],
        "visibility" => &["visible"],
        "resize" => &["width", "height", "scale"],
        other => bail!("line {line}: unknown event kind {other:?}"),
    };
    for (k, _) in &pairs {
        if !(k == "kind" || k == "after_frames" || known.contains(&k.as_str())) {
            bail!("line {line}: event {kind} has no key {k:?}");
        }
    }
    let after_frames = match get("after_frames") {
        None => None,
        Some(v) => Some(
            u32::try_from(v.int("after_frames", line)?).with_context(|| {
                format!("line {line}: after_frames must be a non-negative integer")
            })?,
        ),
    };
    let side = |key: &str| -> Result<u32> {
        let v = need(key)?.int(key, line)?;
        u32::try_from(v)
            .ok()
            .filter(|v| *v > 0)
            .ok_or_else(|| anyhow!("line {line}: {key} must be a positive integer"))
    };
    let event = match kind {
        "pointer_move" => ScriptedEvent::PointerMove {
            x: need("x")?.num("x", line)? as f32,
            y: need("y")?.num("y", line)? as f32,
            buttons: int("buttons", 0)?,
            modifiers: int("modifiers", 0)?,
        },
        "pointer_down" => ScriptedEvent::PointerDown {
            x: need("x")?.num("x", line)? as f32,
            y: need("y")?.num("y", line)? as f32,
            button: int("button", i64::from(vy_abi::button::PRIMARY))?,
            modifiers: int("modifiers", 0)?,
        },
        "pointer_up" => ScriptedEvent::PointerUp {
            x: need("x")?.num("x", line)? as f32,
            y: need("y")?.num("y", line)? as f32,
            button: int("button", i64::from(vy_abi::button::PRIMARY))?,
            modifiers: int("modifiers", 0)?,
        },
        "pointer_leave" => ScriptedEvent::PointerLeave,
        "pointer_delta" => ScriptedEvent::PointerDelta {
            dx: num("dx", 0.0)?,
            dy: num("dy", 0.0)?,
            buttons: int("buttons", 0)?,
            modifiers: int("modifiers", 0)?,
        },
        "pad" => ScriptedEvent::Pad {
            buttons: int("buttons", 0)?,
            left: (num("lx", 0.0)?, num("ly", 0.0)?),
            right: (num("rx", 0.0)?, num("ry", 0.0)?),
            triggers: (num("lt", 0.0)?, num("rt", 0.0)?),
        },
        "scroll" => ScriptedEvent::Scroll {
            dx: num("dx", 0.0)?,
            dy: need("dy")?.num("dy", line)? as f32,
            lines: flag("lines")?,
            modifiers: int("modifiers", 0)?,
        },
        "key_down" => ScriptedEvent::KeyDown {
            code: need("code")?.int("code", line)? as i32,
            modifiers: int("modifiers", 0)?,
            repeat: flag("repeat")?,
        },
        "key_up" => ScriptedEvent::KeyUp {
            code: need("code")?.int("code", line)? as i32,
            modifiers: int("modifiers", 0)?,
        },
        "text_input" => ScriptedEvent::TextInput(need("text")?.str("text", line)?.to_string()),
        "focus" => ScriptedEvent::Focus {
            node: need("node")?.int("node", line)? as i32,
            gained: get("gained").map_or(Ok(true), |v| v.bool("gained", line))?,
            keyboard: get("keyboard").map_or(Ok(true), |v| v.bool("keyboard", line))?,
        },
        "visibility" => ScriptedEvent::Visibility {
            visible: need("visible")?.bool("visible", line)?,
        },
        "budget" => ScriptedEvent::Budget,
        "resize" => ScriptedEvent::Resize {
            width: side("width")?,
            height: side("height")?,
            scale: num("scale", 1.0)?,
        },
        "suspend" => ScriptedEvent::Suspend,
        "reinit" => ScriptedEvent::Reinit,
        _ => ScriptedEvent::FetchDone,
    };
    Ok(Step {
        event,
        after_frames,
    })
}

/// Parse the restricted TOML used by `cases.toml`: `[[case]]` tables holding
/// `key = value` lines with quoted strings, numbers, booleans, arrays of
/// strings (`capabilities`), arrays of strings or `{path, w, h}` tables
/// (`resources`) and arrays of inline tables (`events`, `fetch` and
/// `state`, which may span lines); `#` comments.
///
/// This is deliberately not a TOML parser (CLAUDE.md: no dependency for what
/// fits in 200 lines); anything outside the subset is an error.
pub fn parse_cases(text: &str) -> Result<Vec<Case>> {
    #[derive(Default)]
    struct Draft {
        name: Option<String>,
        module: Option<String>,
        width: Option<u32>,
        height: Option<u32>,
        scale: Option<f32>,
        frames: Option<u32>,
        semantic: Option<String>,
        sound: Option<String>,
        capabilities: Capabilities,
        events: Vec<Step>,
        resources: Vec<CaseResource>,
        fetch: Vec<CannedResponse>,
        state: Vec<(Vec<u8>, Vec<u8>)>,
        shell: bool,
        address: Option<String>,
        identity: Option<CaseIdentity>,
        messaging: Option<CaseMessaging>,
    }
    fn finish(d: Draft, line: usize) -> Result<Case> {
        let name = d
            .name
            .ok_or_else(|| anyhow!("case before line {line}: missing name"))?;
        if d.shell
            && (!d.events.is_empty()
                || d.semantic.is_some()
                || d.sound.is_some()
                || !d.fetch.is_empty()
                || !d.state.is_empty()
                || d.identity.is_some()
                || d.messaging.is_some()
                || d.capabilities != Capabilities::default())
        {
            bail!("case {name}: a shell case has no events, fetch, state, semantic tree, sound, identity or capabilities (the policy grants, SPEC-8.2.3)");
        }
        // Without the capability the page cannot read what is stored, so
        // a preset would say nothing.
        if !d.state.is_empty() && !d.capabilities.has(vy_abi::cap::STORAGE) {
            bail!("case {name}: state is for a case that grants `storage` (SPEC-5.2.9)");
        }
        for (i, (key, _)) in d.state.iter().enumerate() {
            if d.state[i + 1..].iter().any(|(other, _)| other == key) {
                bail!("case {name}: state has a key twice");
            }
        }
        if d.address.is_some() && !d.shell {
            bail!("case {name}: address is for shell cases");
        }
        Ok(Case {
            module: d
                .module
                .ok_or_else(|| anyhow!("case {name}: missing module"))?,
            width: d
                .width
                .ok_or_else(|| anyhow!("case {name}: missing width"))?,
            height: d
                .height
                .ok_or_else(|| anyhow!("case {name}: missing height"))?,
            scale: d.scale.unwrap_or(1.0),
            // One frame after init, then one per event that asks for it.
            frames: d.frames.unwrap_or(1 + d.events.len() as u32),
            semantic: d.semantic,
            sound: d.sound,
            capabilities: d.capabilities,
            events: d.events,
            resources: d.resources,
            fetch: d.fetch,
            state: d.state,
            shell: d.shell,
            address: d.address,
            identity: d.identity,
            messaging: d.messaging,
            name,
        })
    }

    let mut cases = Vec::new();
    let mut current: Option<Draft> = None;
    let mut lines = text.lines().enumerate().peekable();
    while let Some((i, raw)) = lines.next() {
        let line = i + 1;
        let content = strip_comment(raw).trim();
        if content.is_empty() {
            continue;
        }
        if content == "[[case]]" {
            if let Some(d) = current.take() {
                cases.push(finish(d, line)?);
            }
            current = Some(Draft::default());
            continue;
        }
        let Some(d) = current.as_mut() else {
            bail!("line {line}: key outside a [[case]] table");
        };
        let (key, value) = content
            .split_once('=')
            .ok_or_else(|| anyhow!("line {line}: expected key = value"))?;
        let key = key.trim();
        // An array may continue on following lines until its brackets balance.
        let mut value = value.trim().to_string();
        while depth(&value) > 0 {
            let Some((_, more)) = lines.next() else {
                bail!("line {line}: unterminated array");
            };
            value.push(' ');
            value.push_str(strip_comment(more).trim());
        }
        let value = value.as_str();
        match key {
            "name" => d.name = Some(Scalar::parse(value, line)?.str(key, line)?.to_string()),
            "module" => d.module = Some(Scalar::parse(value, line)?.str(key, line)?.to_string()),
            "semantic" => {
                d.semantic = Some(Scalar::parse(value, line)?.str(key, line)?.to_string())
            }
            "sound" => d.sound = Some(Scalar::parse(value, line)?.str(key, line)?.to_string()),
            "width" | "height" | "frames" => {
                let n = Scalar::parse(value, line)?.int(key, line)?;
                let n = u32::try_from(n).with_context(|| {
                    format!("line {line}: {key} must be a non-negative integer")
                })?;
                match key {
                    "width" => d.width = Some(n),
                    "height" => d.height = Some(n),
                    _ => d.frames = Some(n),
                }
            }
            "scale" => d.scale = Some(Scalar::parse(value, line)?.num(key, line)? as f32),
            "shell" => d.shell = Scalar::parse(value, line)?.bool(key, line)?,
            "address" => {
                let address = Scalar::parse(value, line)?.str(key, line)?.to_string();
                if !address.starts_with("vy://") {
                    bail!("line {line}: address must be a vy:// address");
                }
                d.address = Some(address);
            }
            "capabilities" => {
                let mut caps = Capabilities::default();
                for e in parse_array(value, line)? {
                    let name = Scalar::parse(e, line)?;
                    let name = name.str(key, line)?;
                    if !caps.grant(name) {
                        bail!("line {line}: unknown capability {name:?} (SPEC-8.2.1)");
                    }
                }
                d.capabilities = caps;
            }
            "events" => {
                d.events = parse_array(value, line)?
                    .into_iter()
                    .map(|e| parse_event(e, line))
                    .collect::<Result<_>>()?;
            }
            "resources" => {
                d.resources = parse_array(value, line)?
                    .into_iter()
                    .map(|e| parse_resource(e, line))
                    .collect::<Result<_>>()?;
            }
            "fetch" => {
                d.fetch = parse_array(value, line)?
                    .into_iter()
                    .map(|e| parse_fetch(e, line))
                    .collect::<Result<_>>()?;
            }
            "state" => {
                d.state = parse_array(value, line)?
                    .into_iter()
                    .map(|e| parse_state(e, line))
                    .collect::<Result<_>>()?;
            }
            "identity" => d.identity = Some(parse_identity(value, line)?),
            "messaging" => d.messaging = Some(parse_messaging(value, line)?),
            other => bail!("line {line}: unknown key {other:?}"),
        }
    }
    if let Some(d) = current.take() {
        cases.push(finish(d, text.lines().count() + 1)?);
    }
    for (i, a) in cases.iter().enumerate() {
        if cases[i + 1..].iter().any(|b| b.name == a.name) {
            bail!("duplicate case name {:?}", a.name);
        }
    }
    Ok(cases)
}

/// Load `conformance/cases.toml` under `root`.
pub fn load_cases(root: &Path) -> Result<Vec<Case>> {
    let path = root.join(CASES_FILE);
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    parse_cases(&text)
}

/// SPEC-10.4.2: a page with input fields (`textbox` nodes) whose manifest
/// does not request `ime` is rejected. Returns the problem, if any.
///
/// A `textbox` bound only to the client's compose or search box needs no
/// `ime`: what is written there is the client's (SPEC-10.4.3).
pub fn ime_requirement(
    semantic: &[SemNode],
    sealed: &[i32],
    requested: &CapabilityRequests,
) -> Option<String> {
    let textboxes = semantic
        .iter()
        .filter(|n| n.role == vy_abi::role::TEXTBOX && !sealed.contains(&n.id))
        .count();
    if textboxes > 0 && !requested.requests("ime") {
        return Some(format!(
            "{textboxes} textbox node(s) but the manifest does not request `ime` (SPEC-10.4.2)"
        ));
    }
    None
}

/// SPEC-8.2.2: a case may grant only what the manifest requests. Returns
/// the first capability granted without being requested.
pub fn grants_within_manifest(
    caps: Capabilities,
    requested: &CapabilityRequests,
) -> Option<&'static str> {
    vy_abi::cap::NAMES
        .into_iter()
        .find(|name| caps.has(vy_abi::cap::id(name).unwrap_or(0)) && !requested.requests(name))
}

/// What a case runs: the module, the manifest finished from the module's
/// draft with the case's resources, and the resources as the host holds
/// them, each with the size the manifest declares (SPEC-8.1.2).
#[derive(Clone, Debug, PartialEq)]
pub struct CasePackage {
    /// The module bytes.
    pub wasm: Vec<u8>,
    /// The finished, unsigned manifest.
    pub manifest: Manifest,
    /// `resources[i]` is resource id `i + 1` (SPEC-4.5.1).
    pub resources: Vec<Resource>,
}

/// Read the module and the draft, finish the draft with the case's
/// resources and check that the result describes the package
/// (SPEC-4.1.1): the case names the draft's files in the draft's order,
/// a size the case states is the one the manifest declares, and
/// `Manifest::validate` finds nothing wrong (hashes, image headers,
/// `memory_max` against the module's initial memory, SPEC-8.1.3, and
/// every limit of §4 and §8).
pub fn load_case_package(root: &Path, case: &Case) -> Result<CasePackage> {
    let module_path = root
        .join("target/wasm")
        .join(format!("{}.wasm", case.module));
    let wasm = fs::read(&module_path).with_context(|| {
        format!(
            "reading {} (run tools/build_modules.sh)",
            module_path.display()
        )
    })?;
    let manifest_path = case.manifest_path(root);
    let manifest_text = fs::read_to_string(&manifest_path)
        .with_context(|| format!("reading {} (SPEC-4.1.1)", manifest_path.display()))?;
    let draft =
        Draft::from_json(&manifest_text).with_context(|| format!("{}", manifest_path.display()))?;
    let manifest_dir = manifest_path.parent().unwrap_or(root);
    if draft.resources.len() != case.resources.len() {
        bail!(
            "case lists {} resources but {} declares {} (SPEC-4.1.1)",
            case.resources.len(),
            manifest_path.display(),
            draft.resources.len()
        );
    }
    let mut inputs = Vec::with_capacity(case.resources.len());
    for (i, (declared, given)) in draft.resources.iter().zip(&case.resources).enumerate() {
        let id = i + 1;
        let case_path = root.join(&given.path);
        let draft_path = manifest_dir.join(&declared.path);
        let same_file = match (fs::canonicalize(&case_path), fs::canonicalize(&draft_path)) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        };
        if !same_file {
            bail!(
                "resource {id}: the case names {} but the manifest names {} (SPEC-4.5.1)",
                case_path.display(),
                draft_path.display()
            );
        }
        if let (Some(stated), Some(w), Some(h)) = (given.pixels, declared.w, declared.h) {
            if stated != (w, h) {
                bail!(
                    "resource {id}: the case states {}x{} but the manifest declares {w}x{h} (SPEC-8.1.2)",
                    stated.0,
                    stated.1
                );
            }
        }
        let bytes = fs::read(&case_path)
            .with_context(|| format!("reading resource {}", case_path.display()))?;
        inputs.push(ResourceInput {
            mime: declared
                .mime
                .clone()
                .unwrap_or_else(|| mime_for_path(&declared.path).to_string()),
            bytes,
            size_hint: declared.w.zip(declared.h),
        });
    }
    let manifest = draft.finish(&wasm, &inputs);
    let problems = manifest.validate(&wasm, &inputs.iter().map(|r| &r.bytes).collect::<Vec<_>>());
    if !problems.is_empty() {
        let lines: Vec<String> = problems.iter().map(|p| p.to_string()).collect();
        bail!(
            "{} does not describe the package:\n  {}",
            manifest_path.display(),
            lines.join("\n  ")
        );
    }
    let resources = inputs
        .into_iter()
        .zip(&manifest.resources)
        .map(|(input, r)| Resource {
            bytes: input.bytes,
            pixels: Resource::declared(&r.mime, r.w, r.h),
        })
        .collect();
    Ok(CasePackage {
        wasm,
        manifest,
        resources,
    })
}

/// What one frame of a case cost and left behind it: a line of
/// `vy-cli conformance --frames`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EachFrame {
    /// Its fuel, the host's work in imports included.
    pub fuel: u64,
    /// The host's share of it.
    pub host_fuel: u64,
    /// Living models after it.
    pub models: u32,
    /// Their bytes, as SPEC-D.4.4 counts them.
    pub model_bytes: u64,
    /// Linear memory after it, in wasm pages.
    pub memory_pages: u64,
    /// What each part of it cost that the page marked with
    /// `vy_sdk::span!`, or nothing when it marked none. All of them
    /// together are `fuel`.
    pub parts: Vec<(String, u64)>,
}

impl EachFrame {
    /// What the frame `rt` has just run cost.
    pub(crate) fn of(rt: &vy_runtime::Runtime) -> Self {
        let frame = rt.last_frame();
        let (models, model_bytes) = rt.models();
        Self {
            fuel: frame.fuel,
            host_fuel: frame.host_fuel,
            models,
            model_bytes,
            memory_pages: rt.memory_pages(),
            parts: rt.parts(),
        }
    }

    /// The line: an object of JSON with its keys in a fixed order, so that
    /// two runs are compared line by line.
    pub fn line(&self, case: &str, number: usize) -> String {
        let name = |s: &str| serde_json::Value::from(s).to_string();
        let mut line = format!(
            "{{\"case\":{},\"frame\":{number},\"fuel\":{},\"host_fuel\":{},\"models\":{},\"model_bytes\":{},\"memory_pages\":{}",
            name(case), self.fuel, self.host_fuel, self.models, self.model_bytes, self.memory_pages
        );
        if !self.parts.is_empty() {
            let parts: Vec<String> = self
                .parts
                .iter()
                .map(|(part, fuel)| format!("{}:{fuel}", name(part)))
                .collect();
            line.push_str(&format!(",\"parts\":{{{}}}", parts.join(",")));
        }
        line.push('}');
        line
    }
}

/// What the frames of a module case cost (SPEC-12.2.4): what
/// `vy-cli conformance --stats` prints.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaseStats {
    /// Frames run.
    pub frames: u32,
    /// The costliest frame: its number, from 1, and its fuel, the host's
    /// work in imports included (SPEC-5.3.3).
    pub worst: (u32, u64),
    /// Fuel of the last frame, the one in the image.
    pub last: u64,
    /// Work units charged for rasterizing the image.
    pub raster_units: u64,
    /// The rasterizer's budget for the image, in the same units.
    pub raster_budget: u64,
    /// True when the rasterization stopped at its budget, the rest of the
    /// display list undrawn.
    pub raster_truncated: bool,
    /// Linear memory after the last step, in wasm pages.
    pub memory_pages: u64,
    /// True when the case scripts a `budget` event: the breach is what it
    /// is about, so its frames are measured but not held to the budget.
    pub scripts_breach: bool,
    /// Every frame, for `--frames`.
    pub each: Vec<EachFrame>,
}

impl CaseStats {
    /// The stats of a case's run.
    pub fn of(case: &Case, out: &RenderOutput, each: Vec<EachFrame>) -> Self {
        let worst = out
            .frame_stats
            .iter()
            .enumerate()
            // The first of equally costly frames.
            .max_by_key(|(i, f)| (f.fuel, std::cmp::Reverse(*i)))
            .map_or((0, 0), |(i, f)| (i as u32 + 1, f.fuel));
        Self {
            frames: out.frames_run,
            worst,
            last: out.frame_stats.last().map_or(0, |f| f.fuel),
            raster_units: out.raster.units,
            raster_budget: out.raster.budget,
            raster_truncated: out.raster.truncated,
            memory_pages: out.memory_pages,
            scripts_breach: case.events.iter().any(|s| s.event == ScriptedEvent::Budget),
            each,
        }
    }

    /// SPEC-12.2.4: what is wrong with the case's cost, if anything. A
    /// frame over the 8 ms budget in fuel, or an image whose rasterization
    /// the budget cut short, fails the case unless it scripts a `budget`
    /// event.
    pub fn over_budget(&self) -> Option<String> {
        if self.scripts_breach {
            return None;
        }
        let (frame, fuel) = self.worst;
        if fuel > FRAME_BUDGET_FUEL {
            return Some(format!(
                "frame {frame} used {fuel} fuel ({:.1} ms of logical time), over the budget of {FRAME_BUDGET_FUEL} ({} ms, SPEC-5.3.3, SPEC-12.2.4)",
                fuel as f64 / FUEL_PER_MS as f64,
                FRAME_BUDGET_FUEL / FUEL_PER_MS
            ));
        }
        if self.raster_truncated {
            return Some(format!(
                "rasterizing the image stopped at its budget of {} work units (SPEC-5.3.3, SPEC-12.2.4)",
                self.raster_budget
            ));
        }
        None
    }
}

impl std::fmt::Display for CaseStats {
    /// One line: frames, the costliest and the last frame in fuel, the
    /// rasterization as a share of its budget, the memory.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let raster = if self.raster_budget == 0 {
            0.0
        } else {
            self.raster_units as f64 * 100.0 / self.raster_budget as f64
        };
        write!(
            f,
            "frames {:>3}  costliest {:>8} fuel (frame {}, {:.0} % of the budget)  last {:>8}  raster {:.0} %{}  memory {} pages",
            self.frames,
            self.worst.1,
            self.worst.0,
            self.worst.1 as f64 * 100.0 / FRAME_BUDGET_FUEL as f64,
            self.last,
            raster,
            if self.raster_truncated { " (cut short)" } else { "" },
            self.memory_pages,
        )
    }
}

/// Outcome of one case.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseResult {
    /// Case name.
    pub name: String,
    /// Fraction of differing pixels, or `None` when no golden exists.
    pub diff: Option<f64>,
    /// Semantic tree matched, or `None` when the case has none.
    pub semantic_ok: Option<bool>,
    /// What the page asked of sound matched, or `None` when the case does
    /// not say.
    pub sound_ok: Option<bool>,
    /// What the case's frames cost; `None` for a shell case (the module
    /// runs in a tab process the runner does not see into) and for a case
    /// that did not run to its image.
    pub stats: Option<CaseStats>,
    /// What the page logged as errors: how many lines, and the first with
    /// what the host refused just before it. A frame that ends in an error
    /// draws only what came first, and looks like a picture all the same.
    pub errors: Option<(usize, String)>,
    /// What went wrong, if anything.
    pub problem: Option<String>,
}

impl CaseResult {
    /// True when the case passed the gate.
    pub fn ok(&self) -> bool {
        self.problem.is_none()
    }
}

/// Run every case, or with `only` the cases whose name starts with one of
/// its prefixes. With `update`, goldens and semantic trees are rewritten
/// instead of compared (a golden change is its own `golden:` commit).
pub fn run(root: &Path, update: bool, only: &[String]) -> Result<Vec<CaseResult>> {
    let cases = load_cases(root)?;
    if cases.is_empty() {
        bail!("{CASES_FILE} lists no cases");
    }
    let wanted =
        |case: &&Case| only.is_empty() || only.iter().any(|p| case.name.starts_with(p.as_str()));
    let results: Vec<CaseResult> = crate::kept_code::during(|| {
        cases
            .iter()
            .filter(wanted)
            .map(|case| run_case(root, case, update))
            .collect()
    });
    if results.is_empty() {
        bail!("no case in {CASES_FILE} starts with {}", only.join(" or "));
    }
    Ok(results)
}

/// What is heard of module case `name` (`vy-cli sound`).
pub fn hear_case(
    root: &Path,
    name: &str,
    listening: vy_shell::audio::Listening,
) -> Result<crate::sound::Heard> {
    let cases = load_cases(root)?;
    let case = cases
        .iter()
        .find(|c| c.name == name && !c.shell)
        .ok_or_else(|| anyhow!("no module case in {CASES_FILE} is named {name}"))?;
    with_request(root, case, |req, _| crate::sound::hear(req, listening))
}

/// See [`CaseResult::errors`].
fn page_errors(logs: &[LogEntry]) -> Option<(usize, String)> {
    let is_error = |l: &LogEntry| l.source == LogSource::Module && l.level == level::ERROR;
    let first = logs.iter().position(is_error)?;
    let refused = first
        .checked_sub(1)
        .map(|i| &logs[i])
        .filter(|l| l.source == LogSource::Host && l.level == level::WARN)
        .filter(|l| l.message.contains(&logs[first].message));
    let text = match refused {
        Some(l) => format!("{} ({})", logs[first].message, l.message),
        None => logs[first].message.clone(),
    };
    Some((logs.iter().filter(|l| is_error(l)).count(), text))
}

fn run_case(root: &Path, case: &Case, update: bool) -> CaseResult {
    let mut result = CaseResult {
        name: case.name.clone(),
        diff: None,
        semantic_ok: None,
        sound_ok: None,
        stats: None,
        errors: None,
        problem: None,
    };
    match run_case_inner(root, case, update, &mut result) {
        Ok(()) => {}
        Err(e) => result.problem = Some(format!("{e:#}")),
    }
    result
}

/// The executable started as a tab process for shell cases: this one
/// (`vy-cli --tab`); from a test binary under `deps/`, the `vy-cli` next
/// to it, which cargo builds for the integration tests.
pub fn tab_executable() -> Result<PathBuf> {
    // The path only locates the test profile's `vy-cli`; this process's
    // own image is started through `self_exe` below.
    let exe = std::env::current_exe()?;
    if let Some(deps) = exe.parent().filter(|p| p.ends_with("deps")) {
        if let Some(profile) = deps.parent() {
            let candidate = profile.join(format!("vy-cli{}", std::env::consts::EXE_SUFFIX));
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    // The running image, even if the file has been replaced meanwhile.
    Ok(vy_shell::process::self_exe()?)
}

/// A shell case: the module and its draft through the headless shell,
/// this executable serving as the tab process (`vy-cli --tab`). With an
/// `address`, the page is handed to the shell as fetched and trusted
/// (see [`load_shell_page`]); without one it is a local file.
fn run_shell_case(root: &Path, case: &Case) -> Result<RgbaImage> {
    let options = vy_shell::headless::Options {
        width: case.width as f32,
        height: case.height as f32,
        scale: case.scale,
        max_ticks: case.frames.max(1),
        exe: Some(tab_executable()?),
        timeout: std::time::Duration::from_secs(120),
    };
    if let Some(address) = &case.address {
        let page = load_shell_page(root, case, address)?;
        return vy_shell::headless::screenshot_loaded(page, &options)
            .map_err(|e| anyhow!("shell: {e}"));
    }
    let module_path = root
        .join("target/wasm")
        .join(format!("{}.wasm", case.module));
    if !module_path.is_file() {
        bail!(
            "reading {} (run tools/build_modules.sh)",
            module_path.display()
        );
    }
    let source = vy_shell::page::Source::File {
        path: module_path,
        draft: Some(case.manifest_path(root)),
    };
    vy_shell::headless::screenshot(source, &options).map_err(|e| anyhow!("shell: {e}"))
}

/// The page of a shell case with an `address`: the case's package, signed
/// with the suite's key and verified, as if fetched from the address
/// under a pinned key (SPEC-7.4.2). The default policy then decides the
/// grants (SPEC-8.2.3) with the address's authority as the page's own
/// origin (SPEC-9.5.1): `net` to another origin, `clipboard` and
/// `persist_frame` are questions, which the chrome shows over the page.
fn load_shell_page(root: &Path, case: &Case, address: &str) -> Result<LoadedPage> {
    let CasePackage {
        wasm,
        mut manifest,
        resources,
    } = load_case_package(root, case)?;
    let Source::Address(address) =
        Source::parse(address).map_err(|e| anyhow!("case {}: {e}", case.name))?
    else {
        bail!("case {}: address must be a vy:// address", case.name);
    };
    let key = SigningKey::from_seed(&SHELL_TRUST_SEED);
    manifest.sign(&key);
    let trust = manifest
        .verify(&key.public())
        .ok_or_else(|| anyhow!("case {}: the package did not verify", case.name))?;
    let origin = address.origin();
    let authority = origin.trim_start_matches("vy://");
    let own = [origin.clone(), format!("https://{authority}")];
    let verdicts = manifest
        .capabilities
        .default_grants(Some(&trust), |n| n.origins.iter().all(|o| own.contains(o)));
    Ok(LoadedPage {
        display: address.to_string(),
        origin: Some(origin),
        sha256: manifest.module.hash.0,
        manifest: Some(manifest),
        wasm,
        resources: resources.into_iter().map(|r| (r.bytes, r.pixels)).collect(),
        trusted: true,
        restriction: None,
        unconfirmed: None,
        verdicts,
        is_localhost: address.is_localhost(),
        // Nothing is looked up for a case: loopback for a loopback name,
        // else public, as for a lookup that fails (SPEC-9.5.3).
        net_class: if address.is_localhost() {
            vy_proto::NetClass::Loopback
        } else {
            vy_proto::NetClass::Public
        },
    })
}

fn run_case_inner(root: &Path, case: &Case, update: bool, result: &mut CaseResult) -> Result<()> {
    if case.shell {
        let image = run_shell_case(root, case)?;
        return compare_golden(root, case, update, result, &image, None);
    }
    let mut each = Vec::new();
    let (out, score, manifest) = with_request(root, case, |req, manifest| {
        let score = case.sound.is_some().then(|| crate::sound::score(req));
        let out = crate::render_watching(req, &mut |rt| each.push(EachFrame::of(rt)))?;
        Ok((out, score.transpose()?, manifest.clone()))
    })?;
    result.errors = page_errors(&out.logs);
    let stats = CaseStats::of(case, &out, each);
    let over = stats.over_budget();
    result.stats = Some(stats);
    if let Some(problem) = ime_requirement(&out.semantic, &out.sealed_nodes, &manifest.capabilities)
    {
        bail!("{problem}");
    }
    // A page that logs an error would pass by its picture alone: what it
    // was refused may be a button nobody looks at (granskning 0174).
    let logged = result
        .errors
        .as_ref()
        .map(|(n, first)| format!("the page logged {n} error(s), the first: {first}"));
    // A case over the budget has no golden to write, nor has one whose
    // page logs errors: the page is what needs to change (SPEC-12.2.4).
    if let (true, Some(problem)) = (update, over.as_ref().or(logged.as_ref())) {
        bail!("{problem}");
    }
    let compared = compare_golden(
        root,
        case,
        update,
        result,
        &out.image,
        Some(&out.semantic_json),
    );
    let heard = compare_sound(root, case, update, result, score);
    let found: Vec<String> = [over, logged]
        .into_iter()
        .flatten()
        .chain(
            [compared, heard]
                .into_iter()
                .filter_map(|r| r.err().map(|e| format!("{e:#}"))),
        )
        .collect();
    if !found.is_empty() {
        bail!("{}", found.join("; "));
    }
    Ok(())
}

/// What a page of a module case is given: the package, the host as its
/// manifest shapes it, and the case's own events and answers.
fn with_request<R>(
    root: &Path,
    case: &Case,
    then: impl FnOnce(&RenderRequest<'_>, &Manifest) -> Result<R>,
) -> Result<R> {
    let CasePackage {
        wasm,
        manifest,
        resources,
    } = load_case_package(root, case)?;
    if let Some(name) = grants_within_manifest(case.capabilities, &manifest.capabilities) {
        bail!("case grants `{name}` but the manifest does not request it (SPEC-8.2.2)");
    }
    let asks_who =
        manifest.capabilities.requests("identity") || manifest.capabilities.requests("messaging");
    if case.identity.is_some() && !asks_who {
        bail!("case has an identity but the manifest requests neither `identity` nor `messaging` (SPEC-8.2.2)");
    }
    if case.messaging.is_some() && !manifest.capabilities.requests("messaging") {
        bail!("case has answers about Brev but the manifest does not request `messaging` (SPEC-8.2.6)");
    }
    let persona = case
        .identity
        .as_ref()
        .map(CaseIdentity::persona)
        .transpose()?;
    // What the manifest requests shapes the host (SPEC-5.2.8, SPEC-9.3.1).
    let net_origins = manifest
        .capabilities
        .net
        .as_ref()
        .map(|n| n.origins.clone())
        .unwrap_or_default();
    let storage_quota_bytes = manifest
        .capabilities
        .storage
        .as_ref()
        .map(|s| u64::from(s.quota_kb) * 1024)
        .unwrap_or(vy_runtime::DEFAULT_STORAGE_QUOTA_BYTES);
    // What the case presets is what the page could have stored itself.
    let stored: u64 = case
        .state
        .iter()
        .map(|(key, value)| (key.len() + value.len()) as u64)
        .sum();
    if stored > storage_quota_bytes {
        bail!("case presets {stored} bytes of state but the manifest's quota is {storage_quota_bytes} (SPEC-9.3.1)");
    }
    let req = RenderRequest {
        wasm: &wasm,
        width: case.width,
        height: case.height,
        scale: case.scale,
        frames: case.frames,
        abi_minor: manifest.abi.minor,
        memory_max_pages: manifest.memory_max,
        capabilities: case.capabilities,
        resources: &resources,
        events: &case.events,
        fetch: &case.fetch,
        state: &case.state,
        net_origins: &net_origins,
        storage_quota_bytes,
        // An empty in-memory clipboard (conformance/README.md): a copy
        // gesture's or a granted `clipboard_write` lands in it.
        clipboard: Some(&[]),
        identity: who(&manifest.capabilities, persona.as_ref()),
        messaging: letters(
            &manifest.capabilities,
            persona.as_ref(),
            case.messaging.as_ref(),
        ),
    };
    then(&req, &manifest)
}

/// Compare (or, with `update`, write) what the page asked of sound, when
/// the case says so.
fn compare_sound(
    root: &Path,
    case: &Case,
    update: bool,
    result: &mut CaseResult,
    score: Option<String>,
) -> Result<()> {
    let (Some(path), Some(score)) = (case.sound_path(root), score) else {
        return Ok(());
    };
    if update {
        fs::create_dir_all(path.parent().unwrap())?;
        fs::write(&path, score).with_context(|| format!("writing {}", path.display()))?;
        result.sound_ok = Some(true);
        return Ok(());
    }
    let expected = fs::read_to_string(&path)
        .with_context(|| format!("no sound {} (run conformance --update)", path.display()))?;
    result.sound_ok = Some(expected == score);
    if expected == score {
        return Ok(());
    }
    let new_path = path.with_extension("txt.new");
    fs::write(&new_path, &score)?;
    let line = 1 + expected
        .lines()
        .zip(score.lines())
        .take_while(|(a, b)| a == b)
        .count();
    bail!(
        "sound differs from {} at line {line}; actual written to {}",
        path.display(),
        new_path.display()
    );
}

/// Compare (or, with `update`, write) the golden image and, when the case
/// has one, the semantic tree.
fn compare_golden(
    root: &Path,
    case: &Case,
    update: bool,
    result: &mut CaseResult,
    image: &RgbaImage,
    semantic_json: Option<&str>,
) -> Result<()> {
    let golden_path = case.golden(root);

    if update {
        fs::create_dir_all(golden_path.parent().unwrap())?;
        fs::write(&golden_path, image.encode_png()?)
            .with_context(|| format!("writing {}", golden_path.display()))?;
        result.diff = Some(0.0);
        if let (Some(path), Some(json)) = (case.semantic_path(root), semantic_json) {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(&path, json).with_context(|| format!("writing {}", path.display()))?;
            result.semantic_ok = Some(true);
        }
        return Ok(());
    }

    let golden_bytes = fs::read(&golden_path).with_context(|| {
        format!(
            "no golden {} (run conformance --update)",
            golden_path.display()
        )
    })?;
    let golden = RgbaImage::decode_png(&golden_bytes)?;
    let diff = diff_ratio(&golden, image);
    result.diff = Some(diff);
    let mut problems = Vec::new();
    if diff > MAX_DIFF_RATIO {
        let new_path = golden_path.with_extension("png.new");
        fs::write(&new_path, image.encode_png()?)?;
        problems.push(format!(
            "{:.3} % of pixels differ (limit {:.1} %); actual written to {}",
            diff * 100.0,
            MAX_DIFF_RATIO * 100.0,
            new_path.display()
        ));
    }
    if let (Some(path), Some(json)) = (case.semantic_path(root), semantic_json) {
        let expected = fs::read_to_string(&path)
            .with_context(|| format!("no semantic tree {}", path.display()))?;
        let same = expected == json;
        result.semantic_ok = Some(same);
        if !same {
            let new_path = path.with_extension("json.new");
            fs::write(&new_path, json)?;
            problems.push(format!(
                "semantic tree differs from {}; actual written to {}",
                path.display(),
                new_path.display()
            ));
        }
    }
    if !problems.is_empty() {
        bail!("{}", problems.join("; "));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    /// The whole suite, run once for the tests that judge all of it.
    fn suite() -> &'static [CaseResult] {
        static SUITE: std::sync::OnceLock<Vec<CaseResult>> = std::sync::OnceLock::new();
        SUITE.get_or_init(|| run(&root(), false, &[]).unwrap())
    }

    /// A canned body can be a TOML literal string, `'…'`, which holds the
    /// `"`, `{`, `,` and `#` of a JSON answer; a `'` inside `"…"` is text.
    #[test]
    fn literal_strings_hold_json_bodies() {
        let text = r#"
[[case]]
name = "x-10x10@1"
module = "x"
width = 10
height = 10
fetch = [
  {url = "http://localhost:8081/a?b=1", body = '{"next": 3, "entries": [{"text": "a, b # c"}]}'},
  {url = "https://x.example/it's", status = 404},
]
events = [{kind = "text_input", text = "it's"}]   # a comment with ' and "
"#;
        let cases = parse_cases(text).unwrap();
        assert_eq!(cases[0].fetch.len(), 2);
        assert_eq!(
            cases[0].fetch[0].body,
            br#"{"next": 3, "entries": [{"text": "a, b # c"}]}"#
        );
        assert_eq!(cases[0].fetch[1].url, "https://x.example/it's");
        assert_eq!(cases[0].fetch[1].status, 404);
        assert!(parse_cases(&text.replace("a, b # c", "it's")).is_err());
    }

    /// SPEC-12.2.2: every case renders within 0.1 % of its golden image.
    #[test]
    fn spec_12_2_2_pixel_diff_gate() {
        let results = suite();
        assert!(results.len() >= 4, "{results:?}");
        for r in results {
            assert!(
                r.ok(),
                "{}: {}",
                r.name,
                r.problem.clone().unwrap_or_default()
            );
            assert!(r.diff.unwrap() <= MAX_DIFF_RATIO);
        }
        // The gate itself: 0.1 % passes, more fails.
        let a = RgbaImage::new(100, 10);
        let mut b = a.clone();
        b.data[0] = 1;
        assert!(diff_ratio(&a, &b) <= MAX_DIFF_RATIO);
        b.data[4] = 1;
        assert!(diff_ratio(&a, &b) > MAX_DIFF_RATIO);
    }

    /// A module whose frame spins `a × 100 000` times round a loop after a
    /// `KEY_DOWN` with code `a`: a frame as costly as the case asks for.
    fn spinning_module() -> Vec<u8> {
        wat::parse_str(format!(
            r#"(module
                (import "vy" "dl_begin" (func $dl_begin (result i32)))
                (import "vy" "dl_end" (func $dl_end (result i32)))
                (memory (export "memory") 1)
                (global $spin (mut i32) (i32.const 0))
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32)
                    (local $i i32)
                    (drop (call $dl_begin))
                    (block (loop
                        (br_if 1 (i32.ge_u (local.get $i) (global.get $spin)))
                        (local.set $i (i32.add (local.get $i) (i32.const 1)))
                        (br 0)))
                    (drop (call $dl_end))
                    i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (if (i32.eq (local.get 0) (i32.const {key_down}))
                        (then (global.set $spin (i32.mul (local.get 1) (i32.const 100000)))))
                    i32.const 1)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
            key_down = vy_abi::event::KEY_DOWN
        ))
        .unwrap()
    }

    /// A frame's line is JSON whatever a part is called, with the parts in
    /// the order they came.
    #[test]
    fn a_frame_is_a_line_of_json() {
        let frame = EachFrame {
            fuel: 30,
            host_fuel: 4,
            models: 1,
            model_bytes: 96,
            memory_pages: 18,
            parts: vec![("".into(), 10), ("det \"höga\" gräset".into(), 20)],
        };
        let line = frame.line("a", 2);
        assert!(!line.contains('\n'));
        let read: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(read["frame"], 2);
        assert_eq!(read["parts"]["det \"höga\" gräset"], 20);
        assert!(line.starts_with(r#"{"case":"a","frame":2,"fuel":30,"#));
        let bare = EachFrame {
            parts: vec![],
            ..frame
        };
        assert!(!bare.line("a", 1).contains("parts"));
    }

    /// SPEC-12.2.4: the suite measures every frame of every module case
    /// against the 8 ms budget of SPEC-5.3.3; a case with a frame over it,
    /// in fuel or in rasterization, fails unless the case itself scripts
    /// the breach with a `budget` event. `vy-publish build` and
    /// `vy-dev build` run a page without input (SPEC-13.4.1), so the suite
    /// is where a frame after events is measured.
    #[test]
    fn spec_12_2_4_every_frame_is_held_to_the_budget() {
        // The suite itself: every module case is measured and none is
        // over; the one case about a breach scripts it; shell cases run
        // the module in a tab process and are not measured.
        let cases = load_cases(&root()).unwrap();
        let mut breaches = 0;
        for (case, r) in cases.iter().zip(suite()) {
            assert_eq!(case.name, r.name);
            assert!(r.ok(), "{}: {:?}", r.name, r.problem);
            let Some(stats) = &r.stats else {
                assert!(case.shell, "{} was not measured", r.name);
                continue;
            };
            assert!(!case.shell);
            assert!(stats.frames >= 1 && stats.worst.0 >= 1 && stats.worst.0 <= stats.frames);
            assert!(stats.last <= stats.worst.1 && stats.last > 0);
            assert!(stats.raster_budget > 0 && stats.memory_pages > 0);
            if stats.scripts_breach {
                breaches += 1;
                continue;
            }
            assert!(
                stats.worst.1 <= FRAME_BUDGET_FUEL && !stats.raster_truncated,
                "{}: {stats}",
                r.name
            );
            assert_eq!(stats.over_budget(), None);
        }
        assert_eq!(
            breaches, 4,
            "game-800x600@1-budget, hopp-800x600@1-budget, hoppsprite-800x600@1-budget and dockor-800x600@1-budget script their breaches"
        );

        // A scratch suite with a module that spins as long as its case
        // asks: within the budget, over it, and over it by its own script.
        let scratch = std::env::temp_dir().join(format!("vy-cli-budget-{}", std::process::id()));
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(scratch.join("conformance/manifests")).unwrap();
        fs::create_dir_all(scratch.join("target/wasm")).unwrap();
        fs::write(scratch.join("target/wasm/spin.wasm"), spinning_module()).unwrap();
        fs::copy(
            root().join("conformance/manifests/hello.json"),
            scratch.join("conformance/manifests/spin.json"),
        )
        .unwrap();
        let key = |code: i32| {
            Step::from(ScriptedEvent::KeyDown {
                code,
                modifiers: 0,
                repeat: false,
            })
        };
        let case = |name: &str, events: Vec<Step>| Case {
            name: name.into(),
            module: "spin".into(),
            width: 64,
            height: 64,
            scale: 1.0,
            frames: 1 + events.len() as u32,
            semantic: None,
            sound: None,
            capabilities: Capabilities::default(),
            events,
            fetch: Vec::new(),
            state: Vec::new(),
            resources: Vec::new(),
            shell: false,
            address: None,
            identity: None,
            messaging: None,
        };
        let golden = |name: &str| scratch.join(format!("conformance/golden/{name}.png"));

        let calm = case("spin-calm", vec![key(2)]);
        let r = run_case(&scratch, &calm, true);
        assert!(r.ok(), "{:?}", r.problem);
        let stats = r.stats.unwrap();
        assert_eq!((stats.frames, stats.worst.0), (2, 2), "{stats}");
        // Every frame has its line, and the costliest is among them.
        assert_eq!(stats.each.len(), 2);
        assert_eq!(stats.each[1].fuel, stats.worst.1);
        assert_eq!(stats.each[1].memory_pages, stats.memory_pages);
        assert!(stats.each.iter().all(|f| f.parts.is_empty()));
        assert!(
            stats.worst.1 > 200_000 && stats.worst.1 < FRAME_BUDGET_FUEL,
            "{stats}"
        );
        assert!(run_case(&scratch, &calm, false).ok());

        // Over the budget: the case fails, in comparison and in update,
        // and update writes no golden for it.
        let heavy = case("spin-heavy", vec![key(20)]);
        for update in [false, true] {
            let r = run_case(&scratch, &heavy, update);
            let problem = r.problem.clone().unwrap_or_default();
            assert!(
                problem.contains("frame 2 used") && problem.contains("SPEC-12.2.4"),
                "update {update}: {r:?}"
            );
            let stats = r.stats.unwrap();
            assert_eq!(stats.worst.0, 2);
            assert!(stats.worst.1 > FRAME_BUDGET_FUEL, "{stats}");
            assert!(!golden("spin-heavy").exists());
        }
        // With its golden in place it still fails, on the budget alone.
        fs::copy(golden("spin-calm"), golden("spin-heavy")).unwrap();
        let r = run_case(&scratch, &heavy, false);
        assert_eq!(r.diff, Some(0.0));
        assert!(r.problem.unwrap().starts_with("frame 2 used"));

        // The same frame in a case that scripts a breach: measured, and
        // passed.
        let scripted = case(
            "spin-scripted",
            vec![key(20), Step::from(ScriptedEvent::Budget)],
        );
        let r = run_case(&scratch, &scripted, true);
        assert!(r.ok(), "{:?}", r.problem);
        let stats = r.stats.unwrap();
        assert!(stats.scripts_breach && stats.worst.1 > FRAME_BUDGET_FUEL);

        // Past the hard limit the frame is aborted and the case has no
        // image at all.
        let stuck = case("spin-stuck", vec![key(200)]);
        let r = run_case(&scratch, &stuck, false);
        assert!(r.problem.as_deref().unwrap().contains("frame 2"), "{r:?}");
        assert_eq!(r.stats, None);

        // An image the rasterizer could not finish fails the same way.
        let cut = CaseStats {
            raster_truncated: true,
            ..stats.clone()
        };
        assert_eq!(cut.over_budget(), None, "scripted");
        let cut = CaseStats {
            scripts_breach: false,
            worst: (1, 1000),
            ..cut
        };
        assert!(cut.over_budget().unwrap().contains("rasterizing"));
        assert!(format!("{cut}").contains("(cut short)"));

        // `run` takes name prefixes: only those cases run.
        fs::write(
            scratch.join(CASES_FILE),
            "[[case]]\nname = \"spin-calm\"\nmodule = \"spin\"\nwidth = 64\nheight = 64\nevents = [{kind = \"key_down\", code = 2}]\n\n[[case]]\nname = \"spin-heavy\"\nmodule = \"spin\"\nwidth = 64\nheight = 64\nevents = [{kind = \"key_down\", code = 20}]\n",
        )
        .unwrap();
        let all = run(&scratch, false, &[]).unwrap();
        assert_eq!(
            all.iter().map(CaseResult::ok).collect::<Vec<_>>(),
            [true, false]
        );
        let only = run(&scratch, false, &["spin-c".into()]).unwrap();
        assert_eq!(only.len(), 1);
        assert_eq!(only[0].name, "spin-calm");
        let line = format!("{}", only[0].stats.as_ref().unwrap());
        assert!(
            line.starts_with("frames   2  costliest ") && line.contains("fuel (frame 2, "),
            "{line}"
        );
        assert!(run(&scratch, false, &["nothing".into()]).is_err());
        let _ = fs::remove_dir_all(&scratch);
    }

    /// SPEC-12.1.2, SPEC-12.1.1: the suite is what defines a client, so it
    /// must cover what exists: every reference module under `modules/` has
    /// at least two cases (sizes or states) and a semantic tree, every
    /// case has its golden on disk, and no golden or tree is an orphan.
    #[test]
    fn a_page_that_logs_errors_is_told_of() {
        let line = |source, level, message: &str| LogEntry {
            source,
            level,
            message: message.into(),
        };
        let refused = line(LogSource::Host, level::WARN, "dl_mesh: E_ARG");
        let other = line(LogSource::Host, level::WARN, "snd_play: E_GESTURE");
        let error = line(LogSource::Module, level::ERROR, "E_ARG");
        let chatter = line(LogSource::Module, level::INFO, "ready");
        assert_eq!(page_errors(&[chatter.clone(), refused.clone()]), None);
        assert_eq!(
            page_errors(&[chatter, refused, error.clone(), error.clone()]),
            Some((2, "E_ARG (dl_mesh: E_ARG)".into()))
        );
        // What the SDK refused itself has no line from the host.
        assert_eq!(page_errors(&[other, error]), Some((1, "E_ARG".into())));
    }

    #[test]
    fn spec_12_1_2_conformance_defines_client() {
        let root = root();
        let cases = load_cases(&root).unwrap();
        let modules: Vec<String> = fs::read_dir(root.join("modules"))
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().join("Cargo.toml").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert!(modules.len() >= 3, "{modules:?}");
        for m in &modules {
            let mine: Vec<_> = cases.iter().filter(|c| &c.module == m).collect();
            assert!(mine.len() >= 2, "module {m} has {} case(s)", mine.len());
            assert!(
                mine.iter().any(|c| c.semantic.is_some()),
                "module {m} has no semantic tree"
            );
        }
        for c in &cases {
            assert!(
                modules.contains(&c.module),
                "case {} names no module",
                c.name
            );
            assert!(c.golden(&root).is_file(), "case {} has no golden", c.name);
            if let Some(p) = c.semantic_path(&root) {
                assert!(p.is_file(), "case {} has no semantic tree file", c.name);
            }
            if let Some(p) = c.sound_path(&root) {
                assert!(p.is_file(), "case {} has no sound file", c.name);
            }
        }
        let listed = |dir: &str, ext: &str| -> Vec<String> {
            fs::read_dir(root.join(dir))
                .unwrap()
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(ext))
                .collect()
        };
        for g in listed("conformance/golden", ".png") {
            let name = g.trim_end_matches(".png");
            assert!(cases.iter().any(|c| c.name == name), "orphan golden {g}");
        }
        for s in listed("conformance/sound", ".txt") {
            let name = s.trim_end_matches(".txt");
            assert!(
                cases.iter().any(|c| c.sound.as_deref() == Some(name)),
                "orphan sound {s}"
            );
        }
        for t in listed("conformance/semantic", ".json") {
            let name = t.trim_end_matches(".json");
            assert!(
                cases.iter().any(|c| c.semantic.as_deref() == Some(name)),
                "orphan semantic tree {t}"
            );
        }
    }

    /// SPEC-10.1.1 (granskning 0010:4): a text field has a name in the
    /// tree. A `textbox` node's text is the field's value and a
    /// placeholder is only drawn, so in every tree of the suite each
    /// `textbox` node comes right after a `text` node that names it, also
    /// while the field is empty. `ui::TextBox::draw` registers that node
    /// from its `Label`; the pages with fields of their own do the same.
    #[test]
    fn spec_10_1_1_every_text_field_has_a_name() {
        let dir = root().join("conformance/semantic");
        let (mut trees, mut fields) = (0, 0);
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "json") {
                continue;
            }
            let tree: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let nodes = tree["nodes"].as_array().unwrap();
            trees += 1;
            for (i, node) in nodes.iter().enumerate() {
                if node["role"] != vy_abi::role::TEXTBOX {
                    continue;
                }
                fields += 1;
                let name = i.checked_sub(1).map(|i| &nodes[i]);
                assert!(
                    name.is_some_and(|n| n["role"] == vy_abi::role::TEXT
                        && n["text"].as_str().is_some_and(|t| !t.is_empty())
                        && n["parent_id"] == node["parent_id"]),
                    "{}: the textbox {} has no name: the node before it is {:?}",
                    path.display(),
                    node["id"],
                    name
                );
            }
        }
        assert!(
            trees >= 40 && fields >= 30,
            "{trees} trees, {fields} fields"
        );
    }

    /// SPEC-12.2.2: the case list parses and names the four hello cases.
    #[test]
    fn spec_12_2_2_cases_parse() {
        let cases = load_cases(&root()).unwrap();
        let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
        for expected in [
            "hello-800x600@1",
            "hello-1280x800@1",
            "hello-400x700@1",
            "hello-800x600@2",
        ] {
            assert!(names.contains(&expected), "{names:?}");
        }
        let c = cases.iter().find(|c| c.name == "hello-800x600@2").unwrap();
        assert_eq!((c.width, c.height, c.scale), (800, 600, 2.0));
        assert_eq!(c.module, "hello");
        assert_eq!(c.capabilities, Capabilities::default());
        assert!(c.events.is_empty());

        let parsed = parse_cases(
            "# comment\n[[case]]\nname = \"a\"\nmodule = \"m\"\nwidth = 1\nheight = 2\n\n[[case]]\nname = \"b\" # x\nmodule = \"m\"\nwidth = 3\nheight = 4\nscale = 1.5\nframes = 2\nsemantic = \"m\"\n",
        )
        .unwrap();
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].scale, 1.5);
        assert_eq!(parsed[1].frames, 2);
        assert_eq!(parsed[1].semantic.as_deref(), Some("m"));
        assert!(parse_cases("name = \"x\"").is_err(), "key outside table");
        assert!(parse_cases(
            "[[case]]\nname = \"x\"\nmodule = \"m\"\nwidth = 1\nheight = 1\ncolour = 3"
        )
        .is_err());
        assert!(parse_cases("[[case]]\nname = \"x\"\nmodule = \"m\"\nwidth = 1\nheight = 1\n[[case]]\nname = \"x\"\nmodule = \"m\"\nwidth = 1\nheight = 1").is_err());
    }

    /// SPEC-G.2.8: a case may say who the user is: the account, the key,
    /// the service and its key, the certificate's times and level (1 when
    /// it says none; granskning 0076, fynd 2), the origin the page is
    /// taken to come from, and the user's answer. What it says is
    /// held to its form, a shell case has none, and the suite's own cases
    /// name identities whose assertions a server takes for the case's
    /// origin.
    #[test]
    fn spec_g_2_8_a_case_names_an_identity() {
        let table = |fields: &str| {
            format!(
                "[[case]]\nname = \"x\"\nmodule = \"intyg\"\nwidth = 8\nheight = 8\nidentity = {{{fields}}}\n"
            )
        };
        let whole = concat!(
            "name = \"ada\", account = \"000102030405060708090a0b0c0d0e0f\", ",
            "key = \"1111111111111111111111111111111111111111111111111111111111111111\", ",
            "service = \"id.exempel.test\", ",
            "service_key = \"2222222222222222222222222222222222222222222222222222222222222222\", ",
            "issued = 1800000000, expires = 1800086400, origin = \"vy://exempel.test:8443\", ",
            "answer = \"yes\""
        );
        let cases = parse_cases(&table(whole)).unwrap();
        let who = cases[0].identity.clone().unwrap();
        assert_eq!(
            who,
            CaseIdentity {
                name: "ada".into(),
                account: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
                key: [0x11; 32],
                service: "id.exempel.test".into(),
                service_key: [0x22; 32],
                issued: 1_800_000_000,
                expires: 1_800_086_400,
                level: 1,
                origin: "vy://exempel.test:8443".into(),
                yes: true,
            }
        );
        // The identity holds: its service's word on its key, and an
        // assertion from it is taken for the case's origin.
        let persona = who.persona().unwrap();
        assert!(persona.yes);
        let assertion = persona.identity.assert(&persona.origin, b"q").unwrap();
        let service = Persona::service_of(&persona);
        let said =
            vy_id::verify_assertion(&assertion, &who.origin, b"q", who.issued, &[service]).unwrap();
        assert_eq!((said.name.as_str(), said.uid), ("ada", who.account));
        assert_eq!(said.issuer, "id.exempel.test");
        assert_eq!(
            said.level, 1,
            "a name and a password when the case says none"
        );
        // A level the case names is the certificate's.
        let higher = whole.replace("answer = \"yes\"", "answer = \"yes\", level = 2");
        let who2 = parse_cases(&table(&higher)).unwrap()[0]
            .identity
            .clone()
            .unwrap();
        assert_eq!(who2.level, 2);
        let persona2 = who2.persona().unwrap();
        let assertion2 = persona2.identity.assert(&persona2.origin, b"q").unwrap();
        let said2 = vy_id::verify_assertion(
            &assertion2,
            &who2.origin,
            b"q",
            who2.issued,
            &[Persona::service_of(&persona2)],
        )
        .unwrap();
        assert_eq!(said2.level, 2);

        let no = whole.replace("answer = \"yes\"", "answer = \"no\"");
        assert!(
            !parse_cases(&table(&no)).unwrap()[0]
                .identity
                .clone()
                .unwrap()
                .yes
        );
        for (from, to, part) in [
            (
                "answer = \"yes\"",
                "answer = \"maybe\"",
                "\"yes\" or \"no\"",
            ),
            (
                "answer = \"yes\"",
                "answer = true",
                "must be a quoted string",
            ),
            (", answer = \"yes\"", "", "identity needs answer"),
            ("name = \"ada\"", "name = \"Ada Lovelace\"", "not a name"),
            ("0e0f\"", "0e\"", "identity.account is 16 bytes"),
            ("key = \"11", "key = \"zz", "hex is pairs"),
            (
                "service_key = \"22",
                "service_key = \"2222",
                "identity.service_key is 32 bytes",
            ),
            (
                "expires = 1800086400",
                "expires = 1800000000",
                "expires after it is issued",
            ),
            ("issued = 1800000000", "issued = -1", "is a time"),
            (
                "vy://exempel.test:8443",
                "https://exempel.test",
                "vy://host[:port]",
            ),
            (
                "vy://exempel.test:8443",
                "vy://exempel.test/sida",
                "vy://host[:port]",
            ),
            (
                "answer = \"yes\"",
                "answer = \"yes\", level = 0",
                "identity.level is 1 to 255",
            ),
            (
                "answer = \"yes\"",
                "answer = \"yes\", grade = 2",
                "identity has no key \"grade\"",
            ),
        ] {
            assert!(whole.contains(from), "{from}");
            let err = parse_cases(&table(&whole.replace(from, to))).unwrap_err();
            assert!(err.to_string().contains(part), "{to}: {err}");
        }
        let shell = table(whole) + "shell = true\n";
        let err = parse_cases(&shell).unwrap_err().to_string();
        assert!(err.contains("a shell case has no"), "{err}");

        // The suite's own: every case with an identity is of a page whose
        // manifest asks for `identity` (ABI 1.4), or for `messaging` (ABI
        // 1.7, SPEC-J.2.10; 1.8 with `sealed`, SPEC-K.2.15), and its
        // persona can be made.
        let root = root();
        let cases = load_cases(&root).unwrap();
        let named: Vec<&Case> = cases.iter().filter(|c| c.identity.is_some()).collect();
        assert!(named.len() >= 3, "yes, no and a narrow window");
        assert!(named.iter().any(|c| !c.identity.as_ref().unwrap().yes));
        for case in named {
            let package = load_case_package(&root, case).unwrap();
            let asks = &package.manifest.capabilities;
            let minor = match (asks.requests("identity"), asks.requests("messaging")) {
                (true, false) => 4,
                (false, true) if asks.messaging.is_some_and(|m| m.sealed) => 8,
                (false, true) => 7,
                other => panic!("{}: {other:?}", case.name),
            };
            assert_eq!(package.manifest.abi.minor, minor, "{}", case.name);
            case.identity.as_ref().unwrap().persona().unwrap();
        }
        // And a page that asks is run without one too: nobody to ask about.
        assert!(cases
            .iter()
            .any(|c| c.module == "intyg" && c.identity.is_none() && !c.events.is_empty()));
    }

    /// SPEC-5.1.3, SPEC-A.2.1, SPEC-8.2.1: a case may grant capabilities by
    /// name and script events of the supported kinds, across lines, with
    /// `#` and `,` inside strings left alone; `frames` defaults to one plus
    /// one per event; unknown kinds, keys and capabilities are errors.
    #[test]
    fn spec_5_1_3_cases_with_events_and_capabilities() {
        let text = r#"
[[case]]
name = "form-800x600@1-filled"
module = "form"
width = 800
height = 600
capabilities = ["ime", "storage"]
events = [                                      # comment after the bracket
  {kind = "pointer_down", x = 100, y = 200.5},   # click
  {kind = "pointer_up", x = 100, y = 200.5, button = 1, modifiers = 2},
  {kind = "text_input", text = "Anna, #1"},
  {kind = "key_down", code = 43, repeat = true}, {kind = "key_up", code = 43},
  {kind = "pointer_move", x = 1, y = 2, buttons = 1},
  {kind = "pointer_leave"},
  {kind = "scroll", dy = -120, lines = false},
  {kind = "focus", node = 12, gained = false, keyboard = false},
  {kind = "focus", node = 13},
  {kind = "visibility", visible = false, after_frames = 20},
  {kind = "visibility", visible = true},
  {kind = "budget", after_frames = 0},
  {kind = "resize", width = 400, height = 700, scale = 1.5},
  {kind = "suspend"}, {kind = "reinit"}, {kind = "fetch_done"},
]
resources = ["modules/shop/assets/01.png", {path = "modules/shop/assets/02.png", w = 240, h = 240}]
fetch = [{url = "https://chat.example/api/messages", status = 201, body = "ok"}, {url = "https://chat.example/x"}, {url = "https://chat.example/b", hex = "00ff7f"}]
"#;
        let cases = parse_cases(text).unwrap();
        assert_eq!(cases.len(), 1);
        let c = &cases[0];
        assert!(c.capabilities.ime && c.capabilities.storage && !c.capabilities.net);
        assert_eq!(c.frames, 18, "1 + 17 events");
        assert_eq!(
            c.fetch,
            vec![
                CannedResponse {
                    url: "https://chat.example/api/messages".into(),
                    status: 201,
                    body: b"ok".to_vec()
                },
                CannedResponse {
                    url: "https://chat.example/x".into(),
                    status: 200,
                    body: Vec::new()
                },
                CannedResponse {
                    url: "https://chat.example/b".into(),
                    status: 200,
                    body: vec![0x00, 0xFF, 0x7F]
                }
            ]
        );
        assert_eq!(
            c.resources,
            vec![
                CaseResource {
                    path: "modules/shop/assets/01.png".into(),
                    pixels: None
                },
                CaseResource {
                    path: "modules/shop/assets/02.png".into(),
                    pixels: Some((240, 240))
                }
            ]
        );
        let after: Vec<Option<u32>> = c.events.iter().map(|s| s.after_frames).collect();
        assert_eq!(after[..10], [None; 10]);
        assert_eq!(
            after[10..],
            [Some(20), None, Some(0), None, None, None, None]
        );
        let events: Vec<ScriptedEvent> = c.events.iter().map(|s| s.event.clone()).collect();
        assert_eq!(
            events,
            vec![
                ScriptedEvent::PointerDown {
                    x: 100.0,
                    y: 200.5,
                    button: 1,
                    modifiers: 0
                },
                ScriptedEvent::PointerUp {
                    x: 100.0,
                    y: 200.5,
                    button: 1,
                    modifiers: 2
                },
                ScriptedEvent::TextInput("Anna, #1".into()),
                ScriptedEvent::KeyDown {
                    code: 43,
                    modifiers: 0,
                    repeat: true
                },
                ScriptedEvent::KeyUp {
                    code: 43,
                    modifiers: 0
                },
                ScriptedEvent::PointerMove {
                    x: 1.0,
                    y: 2.0,
                    buttons: 1,
                    modifiers: 0
                },
                ScriptedEvent::PointerLeave,
                ScriptedEvent::Scroll {
                    dx: 0.0,
                    dy: -120.0,
                    lines: false,
                    modifiers: 0
                },
                ScriptedEvent::Focus {
                    node: 12,
                    gained: false,
                    keyboard: false
                },
                ScriptedEvent::Focus {
                    node: 13,
                    gained: true,
                    keyboard: true
                },
                ScriptedEvent::Visibility { visible: false },
                ScriptedEvent::Visibility { visible: true },
                ScriptedEvent::Budget,
                ScriptedEvent::Resize {
                    width: 400,
                    height: 700,
                    scale: 1.5
                },
                ScriptedEvent::Suspend,
                ScriptedEvent::Reinit,
                ScriptedEvent::FetchDone,
            ]
        );
        let base = "[[case]]\nname = \"x\"\nmodule = \"m\"\nwidth = 1\nheight = 1\n";
        for bad in [
            "events = [{kind = \"visibility\"}]",
            "events = [{kind = \"visibility\", visible = 1}]",
            "events = [{kind = \"budget\", x = 1}]",
            "events = [{kind = \"resize\", width = 0, height = 1}]",
            "events = [{kind = \"resize\", width = 1}]",
            "events = [{kind = \"suspend\", after_frames = -1}]",
            "events = [{kind = \"reinit\", after_frames = \"x\"}]",
            "fetch = [{status = 200}]",
            "fetch = [{url = \"x\", foo = 1}]",
            "fetch = [{url = \"x\", status = \"ok\"}]",
            "fetch = [{url = \"x\", body = \"a\", hex = \"00\"}]",
            "fetch = [{url = \"x\", hex = \"0\"}]",
            "fetch = [{url = \"x\", hex = \"zz\"}]",
            "fetch = \"x\"",
            "capabilities = [\"file\"]",
            "capabilities = \"ime\"",
            "events = [{kind = \"tap\", x = 1, y = 1}]",
            "events = [{kind = \"pointer_down\", x = 1}]",
            "events = [{kind = \"pointer_down\", x = 1, y = 1, z = 1}]",
            "events = [{kind = \"pointer_leave\", x = 1}]",
            "events = [{kind = \"text_input\"}]",
            "events = [{kind = \"key_down\", code = \"a\"}]",
            "events = [{kind = \"scroll\", dy = 1, lines = 1}]",
            "events = [{kind = \"scroll\", dy = 1}",
            "events = [{kind = \"focus\"}]",
            "events = [{kind = \"focus\", node = 1, gained = 1}]",
            "resources = \"a.png\"",
            "resources = [1]",
            "resources = [{path = \"a.png\", w = 1}]",
            "resources = [{path = \"a.png\", w = 0, h = 1}]",
            "resources = [{w = 1, h = 1}]",
            "resources = [{path = \"a.png\", w = 1, h = 1, hash = \"x\"}]",
        ] {
            assert!(parse_cases(&format!("{base}{bad}\n")).is_err(), "{bad}");
        }
        let explicit = parse_cases(&format!(
            "{base}frames = 1\nevents = [{{kind = \"key_down\", code = 1}}]\n"
        ))
        .unwrap();
        assert_eq!(explicit[0].frames, 1, "explicit frames wins");
        assert_eq!(explicit[0].events[0].after_frames, None);
        // A shell case takes an address and nothing the headless host
        // would do itself; the address is for shell cases only.
        let shell = parse_cases(&format!(
            "{base}shell = true\naddress = \"vy://pages.example/x\"\n"
        ))
        .unwrap();
        assert!(shell[0].shell);
        assert_eq!(shell[0].address.as_deref(), Some("vy://pages.example/x"));
        assert_eq!(
            parse_cases(&format!("{base}shell = true\n")).unwrap()[0].address,
            None
        );
        for bad in [
            "address = \"vy://pages.example/x\"",
            "shell = true\naddress = \"https://pages.example/x\"",
            "shell = true\naddress = 1",
            "shell = true\ncapabilities = [\"ime\"]",
            "shell = true\nsemantic = \"m\"",
            "shell = true\nevents = [{kind = \"pointer_leave\"}]",
            "shell = true\nfetch = [{url = \"x\"}]",
        ] {
            assert!(parse_cases(&format!("{base}{bad}\n")).is_err(), "{bad}");
        }
    }

    /// SPEC-5.2.9 (granskning 0013:4): a case may preset what an earlier
    /// visit stored, as text or as bytes in hexadecimal, and the page
    /// starts on it; only a case that grants `storage` may, and only
    /// what the manifest's quota holds (SPEC-9.3.1). Every example page
    /// that stores something has a case that starts on a stored value
    /// and a case without `storage`, where its status says "sparas inte".
    #[test]
    fn spec_5_2_9_a_case_presets_stored_state() {
        let base = "[[case]]\nname = \"x\"\nmodule = \"block\"\nwidth = 640\nheight = 480\n";
        let granted = format!("{base}capabilities = [\"storage\"]\n");
        let parsed = parse_cases(&format!(
            "{granted}state = [\n  {{key = \"block\", hex = \"39300000\"}}, # 12 345\n  {{key = \"note\", value = \"å, #1\"}},\n]\n"
        ))
        .unwrap();
        assert_eq!(
            parsed[0].state,
            [
                (b"block".to_vec(), vec![0x39, 0x30, 0, 0]),
                (b"note".to_vec(), "å, #1".as_bytes().to_vec()),
            ]
        );
        assert_eq!(
            parse_cases(&format!("{granted}state = [{{key = \"k\", hex = \"\"}}]\n")).unwrap()[0]
                .state,
            [(b"k".to_vec(), Vec::new())],
            "an empty value"
        );
        assert!(parse_cases(&granted).unwrap()[0].state.is_empty());
        let long = "k".repeat(257);
        for bad in [
            "state = [{key = \"k\"}]".to_string(),
            "state = [{value = \"v\"}]".into(),
            "state = [{key = \"k\", value = \"v\", hex = \"00\"}]".into(),
            "state = [{key = \"k\", hex = \"0\"}]".into(),
            "state = [{key = \"k\", hex = \"0g\"}]".into(),
            "state = [{key = \"k\", hex = 10}]".into(),
            "state = [{key = \"k\", value = 1}]".into(),
            "state = [{key = \"\", value = \"v\"}]".into(),
            format!("state = [{{key = \"{long}\", value = \"v\"}}]"),
            "state = [{key = \"k\", value = \"v\", quota = 1}]".into(),
            "state = [{key = \"k\", value = \"a\"}, {key = \"k\", value = \"b\"}]".into(),
            "state = {key = \"k\", value = \"v\"}".into(),
        ] {
            assert!(parse_cases(&format!("{granted}{bad}\n")).is_err(), "{bad}");
        }
        let preset = "state = [{key = \"k\", value = \"v\"}]\n";
        let e = parse_cases(&format!("{base}{preset}")).unwrap_err();
        assert!(e.to_string().contains("grants `storage`"), "{e}");
        assert!(parse_cases(&format!("{base}shell = true\n{preset}")).is_err());

        // The page starts on the value: `block` shows the stored best
        // score, and without the capability it does not see it.
        let wasm = fs::read(root().join("target/wasm/block.wasm")).unwrap();
        let state = parsed[0].state.clone();
        let texts = |capabilities: Capabilities| -> Vec<String> {
            let req = RenderRequest {
                capabilities,
                state: &state,
                ..RenderRequest::new(&wasm, 640, 480)
            };
            let out = render(&req).unwrap();
            out.semantic.into_iter().map(|n| n.text).collect()
        };
        let with = texts(parsed[0].capabilities);
        assert!(with.iter().any(|t| t.contains("12345")), "{with:?}");
        assert!(!with.iter().any(|t| t.contains("sparas inte")));
        let without = texts(Capabilities::default());
        assert!(!without.iter().any(|t| t.contains("12345")));
        assert!(without.iter().any(|t| t.contains("sparas inte")));

        // More than the quota is not something the page stored: block's
        // is 512 KB.
        let mut over = parsed[0].clone();
        over.state = vec![(b"block".to_vec(), vec![0; 512 * 1024])];
        let r = run_case(&root(), &over, false);
        let problem = r.problem.unwrap_or_default();
        assert!(
            problem.contains("quota is 524288 (SPEC-9.3.1)"),
            "{problem}"
        );

        // In the suite: a stored value and a missing `storage` for each
        // page that stores.
        let cases = load_cases(&root()).unwrap();
        for module in ["kanban", "kalkyl", "rita", "skriv", "block"] {
            let of = |pick: &dyn Fn(&Case) -> bool| {
                cases
                    .iter()
                    .filter(|c| c.module == module && pick(c))
                    .count()
            };
            assert!(
                of(&|c| !c.state.is_empty()) >= 1,
                "{module}: a stored value"
            );
            let storage = vy_abi::cap::STORAGE;
            assert!(
                of(&|c| !c.shell && !c.capabilities.has(storage)) >= 1,
                "{module}: a case without storage"
            );
        }
        for r in suite().iter().filter(|r| r.name.ends_with("-unsaved")) {
            assert!(r.ok(), "{}: {:?}", r.name, r.problem);
        }
    }

    /// SPEC-10.4.2, SPEC-8.2.2: a page with input fields whose manifest does
    /// not request `ime` fails conformance; with `ime` requested, or without
    /// input fields, it passes. A case may grant only what the manifest
    /// requests, and every module in the suite has a manifest that
    /// describes its module and resources: `memory_max` leaves the module
    /// room to grow (SPEC-8.1.3) and the images are the size it declares
    /// (SPEC-8.1.2).
    /// SPEC-10.4.3: a `textbox` bound only to the client's compose or
    /// search box needs no `ime`, since what is written there is the
    /// client's; another `textbox` beside it still does.
    #[test]
    fn spec_10_4_3_a_compose_textbox_needs_no_ime() {
        let node = |id: i32| SemNode {
            id,
            parent_id: 0,
            role: vy_abi::role::TEXTBOX,
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            text: String::new(),
        };
        let draft = Draft::from_json(
            &fs::read_to_string(root().join("conformance/manifests/hello.json")).unwrap(),
        )
        .unwrap();
        let requests = draft.capabilities;
        assert_eq!(ime_requirement(&[node(4)], &[4], &requests), None);
        assert!(ime_requirement(&[node(4), node(5)], &[4], &requests).is_some());
        assert!(ime_requirement(&[node(4)], &[], &requests).is_some());
    }

    #[test]
    fn spec_10_4_2_ime_required_for_input() {
        let node = |role: i32| SemNode {
            id: 1,
            parent_id: 0,
            role,
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            text: String::new(),
        };
        let textbox = [node(vy_abi::role::TEXTBOX)];
        let button = [node(vy_abi::role::BUTTON)];
        let read = |name: &str| {
            Draft::from_json(
                &fs::read_to_string(root().join(format!("conformance/manifests/{name}.json")))
                    .unwrap(),
            )
            .unwrap()
            .capabilities
        };
        let (form_requests, hello_requests) = (read("form"), read("hello"));
        assert!(form_requests.requests("ime") && !hello_requests.requests("ime"));
        assert!(ime_requirement(&textbox, &[], &hello_requests)
            .unwrap()
            .contains("SPEC-10.4.2"));
        assert_eq!(ime_requirement(&textbox, &[], &form_requests), None);
        assert_eq!(ime_requirement(&button, &[], &hello_requests), None);
        assert_eq!(ime_requirement(&[], &[], &hello_requests), None);
        let ime = Capabilities::from_names(["ime"]).unwrap();
        assert_eq!(grants_within_manifest(ime, &hello_requests), Some("ime"));
        assert_eq!(grants_within_manifest(ime, &form_requests), None);

        // The real suite: every form case grants ime (its manifest requests
        // it), a case granting what the manifest does not request is
        // refused, and every module's manifest fits its module.
        let cases = load_cases(&root()).unwrap();
        let form: Vec<_> = cases
            .iter()
            .filter(|c| c.module == "form" && !c.shell)
            .collect();
        assert!(!form.is_empty(), "the form page is in the suite");
        assert!(form.iter().all(|c| c.capabilities.ime));
        let filled = form
            .iter()
            .find(|c| c.name == "form-800x600@1-filled")
            .unwrap();
        let mut too_much = (*filled).clone();
        too_much.name = "form-net".into();
        too_much.capabilities = Capabilities::from_names(["ime", "net"]).unwrap();
        let r = run_case(&root(), &too_much, false);
        assert!(
            r.problem.as_deref().unwrap_or("").contains("SPEC-8.2.2"),
            "{r:?}"
        );
        let mut modules: Vec<String> = cases.iter().map(|c| c.module.clone()).collect();
        modules.sort();
        modules.dedup();
        // Every module under modules/ (Studio among them), by its Cargo.toml.
        let mut module_dirs: Vec<String> = std::fs::read_dir(root().join("modules"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().join("Cargo.toml").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        module_dirs.sort();
        assert_eq!(modules, module_dirs, "every module has a case");
        for m in &modules {
            // A shell case lists no resources: it takes the manifest's.
            let first = cases.iter().find(|c| &c.module == m && !c.shell).unwrap();
            let package =
                load_case_package(&root(), first).unwrap_or_else(|e| panic!("{m}: {e:#}"));
            assert_eq!(package.manifest.resources.len(), first.resources.len());
            assert!(package
                .resources
                .iter()
                .zip(&first.resources)
                .all(|(held, stated)| stated.pixels.is_none() || held.pixels == stated.pixels));
            for c in cases.iter().filter(|c| &c.module == m) {
                assert_eq!(
                    grants_within_manifest(c.capabilities, &package.manifest.capabilities),
                    None,
                    "{}",
                    c.name
                );
            }
        }
        // A case must name the draft's files, in order, with its sizes;
        // the manifest must fit the module (SPEC-8.1.3).
        let gallery = cases
            .iter()
            .find(|c| c.name == "gallery-800x600@1")
            .unwrap();
        let mut swapped = gallery.clone();
        swapped.resources.swap(0, 1);
        let e = load_case_package(&root(), &swapped).unwrap_err();
        assert!(format!("{e:#}").contains("SPEC-4.5.1"), "{e:#}");
        let mut fewer = gallery.clone();
        fewer.resources.pop();
        let e = load_case_package(&root(), &fewer).unwrap_err();
        assert!(format!("{e:#}").contains("SPEC-4.1.1"), "{e:#}");
        let mut wrong_size = gallery.clone();
        wrong_size.resources[0].pixels = Some((200, 320));
        let e = load_case_package(&root(), &wrong_size).unwrap_err();
        assert!(format!("{e:#}").contains("SPEC-8.1.2"), "{e:#}");
        // A draft whose memory_max cannot hold the module, in a scratch
        // repository root with the real hello module.
        let scratch = std::env::temp_dir().join(format!("vy-cli-cramped-{}", std::process::id()));
        fs::create_dir_all(scratch.join("conformance/manifests")).unwrap();
        fs::create_dir_all(scratch.join("target/wasm")).unwrap();
        fs::copy(
            root().join("target/wasm/hello.wasm"),
            scratch.join("target/wasm/hello.wasm"),
        )
        .unwrap();
        let draft = fs::read_to_string(root().join("conformance/manifests/hello.json")).unwrap();
        assert!(draft.contains("\"memory_max\": 32"));
        fs::write(
            scratch.join("conformance/manifests/hello.json"),
            draft.replace("\"memory_max\": 32", "\"memory_max\": 1"),
        )
        .unwrap();
        let hello = cases.iter().find(|c| c.module == "hello").unwrap();
        let e = load_case_package(&scratch, hello).unwrap_err();
        assert!(format!("{e:#}").contains("SPEC-8.1.3"), "{e:#}");
        let _ = fs::remove_dir_all(&scratch);

        // Without ime granted the host denies `ime_begin` on focus and logs
        // it (SPEC-5.3.1); the page runs on regardless.
        let mut no_ime = (*filled).clone();
        no_ime.capabilities = Capabilities::default();
        let wasm = fs::read(root().join("target/wasm/form.wasm")).unwrap();
        let logs = |caps: Capabilities| {
            let req = RenderRequest {
                capabilities: caps,
                frames: no_ime.frames,
                events: &no_ime.events,
                ..RenderRequest::new(&wasm, 800, 600)
            };
            let out = render(&req).unwrap();
            let name = out.semantic.iter().find(|n| n.id == -10).unwrap();
            assert_eq!(name.text, "Anna Lind", "the page still ran");
            out.logs
                .into_iter()
                .filter(|l| l.message.contains("E_DENIED"))
                .map(|l| l.message)
                .collect::<Vec<_>>()
        };
        assert!(logs(filled.capabilities).is_empty());
        let denied = logs(Capabilities::default());
        assert!(
            denied.iter().any(|m| m.starts_with("ime_begin: E_DENIED")),
            "{denied:?}"
        );
        assert!(denied.iter().any(|m| m.starts_with("ime_end: E_DENIED")));
    }

    /// SPEC-8.2.4, SPEC-5.2.12: the runner's host has an empty in-memory
    /// clipboard, and a scripted `key_down` Ctrl+C or Ctrl+X is a copy
    /// gesture: the widgets page's `clipboard_write` of the selection
    /// succeeds even without the `clipboard` capability, which a plain C,
    /// Ctrl+Alt+C (AltGr) or a write outside the gesture does not get.
    #[test]
    fn spec_8_2_4_scripted_copy_gesture() {
        use crate::is_copy_gesture;
        use vy_abi::modifier::{ALT, CTRL, META, SHIFT};
        let (c, x, v) = (0x06, 0x1B, 0x19);
        assert!(is_copy_gesture(c, CTRL) && is_copy_gesture(x, CTRL));
        assert!(is_copy_gesture(c, META) && is_copy_gesture(c, CTRL | SHIFT));
        assert!(!is_copy_gesture(c, 0) && !is_copy_gesture(c, CTRL | ALT));
        assert!(!is_copy_gesture(v, CTRL) && !is_copy_gesture(c, SHIFT));

        let cases = load_cases(&root()).unwrap();
        let typed = cases
            .iter()
            .find(|c| c.name == "widgets-800x600@1-typed")
            .expect("the widgets typed case");
        let wasm = fs::read(root().join("target/wasm/widgets.wasm")).unwrap();
        let status = |out: &crate::RenderOutput| {
            out.semantic
                .iter()
                .find(|n| n.text.starts_with("Ctrl+C"))
                .map(|n| n.text.clone())
                .unwrap_or_default()
        };
        let run = |caps: Capabilities, events: &[Step], clipboard: Option<&[u8]>| {
            let req = RenderRequest {
                capabilities: Capabilities { ime: true, ..caps },
                frames: typed.frames,
                events,
                clipboard,
                scale: typed.scale,
                ..RenderRequest::new(&wasm, typed.width, typed.height)
            };
            render(&req).unwrap()
        };
        // As the case runs it: granted, and the selection "Lind" copied.
        let out = run(typed.capabilities, &typed.events, Some(&[]));
        assert_eq!(out.clipboard.as_deref(), Some(&b"Lind"[..]));
        assert_eq!(status(&out), "Ctrl+C: markeringen är kopierad.");
        // Without the capability the gesture alone lets the write through.
        let out = run(Capabilities::default(), &typed.events, Some(&[]));
        assert_eq!(out.clipboard.as_deref(), Some(&b"Lind"[..]));
        // Ctrl+Alt+C is not a gesture: denied, the clipboard untouched.
        let mut altgr = typed.events.clone();
        let Some(Step {
            event: ScriptedEvent::KeyDown { modifiers, .. },
            ..
        }) = altgr.last_mut()
        else {
            panic!("the case ends with Ctrl+C");
        };
        *modifiers |= ALT;
        let out = run(Capabilities::default(), &altgr, Some(&[]));
        assert_eq!(out.clipboard.as_deref(), Some(&b""[..]));
        // No clipboard at all (`vy-cli render`): the host denies the write.
        let out = run(typed.capabilities, &typed.events, None);
        assert_eq!(out.clipboard, None);
        assert_eq!(status(&out), "Ctrl+C: urklippet nekades (E_DENIED).");
    }

    /// SPEC-J.2.4, SPEC-J.2.9: the most a page may hand `msg_open` is the
    /// longest envelope the wallet reads, sealed sender and all: no more,
    /// and no less.
    #[test]
    fn spec_j_2_4_the_abi_takes_the_envelopes_the_wallet_reads() {
        assert_eq!(
            vy_abi::msg::MAX_ENVELOPE as usize,
            vy_brev::envelope::MAX_ENVELOPE
        );
    }

    /// SPEC-J.2.10, SPEC-J.2.9, SPEC-K.2.15: the envelope in
    /// `brev2-800x600@1-samtal` and `brev2-800x600@1-skriv` is what the
    /// cases make. Ada's device is the one the headless
    /// wallet makes at its first draw from the case's seed; the relay's
    /// bundle of it is the one Bosse seals his first letter to, with his
    /// own keys, which are only here. Made again, byte for byte, it is the
    /// queue the case's relay answers with. And a first letter of the
    /// longest text the page takes fits in a body the relay reads
    /// (beslut 18, `modules/brev`'s `MAX_INPUT`).
    #[test]
    fn spec_j_2_10_the_brev_cases_hold_what_their_seed_makes() {
        use vy_id::brev::{Letter, Mailbox, TO_BUNDLE};
        const TEXT: &str = "Hej Ada! Det här är mitt första brev genom reläet.";
        let cases = load_cases(&root()).unwrap();
        let case = cases
            .iter()
            .find(|c| c.name == "brev2-800x600@1-samtal")
            .unwrap();
        let skriv = cases
            .iter()
            .find(|c| c.name == "brev2-800x600@1-skriv")
            .unwrap();
        assert_eq!(
            (&skriv.fetch, &skriv.identity, &skriv.messaging),
            (&case.fetch, &case.identity, &case.messaging),
            "the same relay, persona and seed"
        );
        let who = case.identity.as_ref().unwrap();
        let ada = who.persona().unwrap();
        let seed = case.messaging.as_ref().unwrap().seed;
        let canned = |verb: &str| {
            case.fetch
                .iter()
                .find(|f| f.url == format!("https://brev.exempel.test/_vy/brev/{verb}"))
                .unwrap()
                .body
                .clone()
        };
        let challenge = &canned("nonce")[1..];
        let now = who.issued;
        let mut mail = Mailbox::new(&ada.identity);
        let mut first = seed.to_vec();
        first.extend_from_slice(&0u64.to_le_bytes());
        let publication = vy_brev::seeded(&vy_runtime::sha256(&first), || {
            mail.device(
                &ada.identity,
                &ada.origin,
                vy_abi::msg::OP_PUBLISH,
                challenge,
                now,
            )
        })
        .unwrap();
        let mut published =
            vy_brev::verify_publication(&publication, &ada.origin, challenge).unwrap();
        let said = vy_id::Cert {
            level: vy_id::level::PASSWORD,
            uid: [0xB0; 16],
            key: [0; 32],
            issued: who.issued,
            expires: who.expires,
            name: "bosse".into(),
            issuer: who.service.clone(),
        };
        let bosse = vy_id::client::Identity::told(said, [0xB1; 32], &who.service_key).unwrap();
        let mut theirs = Mailbox::new(&bosse);
        let bundle = published.bundle();
        let letter = Letter {
            to: TO_BUNDLE,
            recipient: &bundle,
            art: vy_id::brev::ART_TEXT,
            text: TEXT.as_bytes(),
            approved: true,
        };
        let sealed = vy_brev::seeded(&[0xB2; 32], || {
            theirs.seal(&bosse, &ada.origin, letter, now)
        })
        .unwrap();
        let envelope = &sealed[32..];
        let mut queue = vec![1, 1, 0];
        queue.extend_from_slice(&1u64.to_le_bytes());
        queue.extend_from_slice(&(envelope.len() as u16).to_le_bytes());
        queue.extend_from_slice(envelope);
        let hex: String = queue.iter().map(|b| format!("{b:02x}")).collect();
        assert!(
            canned("fetch") == queue,
            "the case's queue is not what its seed makes; its fetch answer is\n  hex = \"{hex}\""
        );
        // With the version byte before it, the body is at most 1 024 bytes.
        assert!(envelope.len() < 1024, "{}", envelope.len());

        // The longest first letter the page takes, to a fresh bundle.
        let page = std::fs::read_to_string(root().join("modules/brev/src/lib.rs")).unwrap();
        let most: usize = page
            .lines()
            .find_map(|l| l.strip_prefix("pub const MAX_INPUT: usize = "))
            .and_then(|n| n.trim_end_matches(';').parse().ok())
            .expect("MAX_INPUT in modules/brev");
        let longest = "å".repeat(most / 2);
        let bundle = published.bundle();
        let letter = Letter {
            to: TO_BUNDLE,
            recipient: &bundle,
            art: vy_id::brev::ART_TEXT,
            text: longest.as_bytes(),
            approved: true,
        };
        let mut fresh = Mailbox::new(&bosse);
        let sealed = fresh.seal(&bosse, &ada.origin, letter, now).unwrap();
        assert!(
            sealed.len() - 32 < 1024,
            "a first letter of {most} bytes is {} bytes",
            sealed.len() - 32
        );
    }
}
