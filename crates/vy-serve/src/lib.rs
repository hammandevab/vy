//! `vy-serve`: a static server for Vy packages (SPEC §17, M3).
//!
//! It serves a directory of `.vyp` packages. `GET /<path>` answers with
//! the whole package or the bare manifest depending on `Accept`
//! (SPEC-7.2.1), with the module and resources available by hash under
//! `/_vy/<sha256>` as immutable blobs (SPEC-7.3.1), `ETag` and `max-age`
//! on manifests (SPEC-7.3.2), the publisher key at `/.well-known/vy-key`
//! (SPEC-7.4.2), the DNS TXT records the operator must publish for it at
//! `/.well-known/vy-dns` (SPEC-7.4.5, plain text for people), an optional `index.json` under `/.well-known/vy-index/`,
//! and, for ordinary browsers, an HTML rendering of the manifest's
//! `fallback`, an index of every package at `/` and preview images from
//! `<dir>/previews/<name>.png` at `/_previews/<name>.png`. No trust lives
//! here: everything a client believes comes from the signature (SPEC-7.4.1).
//!
//! [`Site::reply`] is a pure function of the request, so the routing is
//! tested without sockets; [`start`] wraps it in `tiny_http`.
#![deny(missing_docs)]

mod html;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::SystemTime;
use vy_manifest::{
    dns_txt_zone_line, parse_key_file, Hash, Manifest, Package, PublicKey, MEDIA_MANIFEST,
    MEDIA_PACKAGE,
};

pub use html::{index as index_page, markdown, page as fallback_page, Entry};

/// Path of the publisher key file (SPEC-7.4.2).
pub const WELL_KNOWN_KEY_PATH: &str = "/.well-known/vy-key";
/// Path of the DNS TXT records the operator must publish for the keys
/// (SPEC-7.4.5), as plain text for the operator; no client reads it.
pub const WELL_KNOWN_DNS_PATH: &str = "/.well-known/vy-dns";
/// Path of the key transparency log (SPEC-7.6.1).
pub const WELL_KNOWN_LOG_PATH: &str = "/.well-known/vy-log";
/// The log's file in the site directory, served as is at
/// [`WELL_KNOWN_LOG_PATH`]; `vy-publish log-append` writes it.
pub const LOG_FILE_NAME: &str = "vy-log";
/// Prefix of the text index route.
pub const WELL_KNOWN_INDEX_PREFIX: &str = "/.well-known/vy-index/";
/// Prefix of content-addressed blobs.
pub const BLOB_PREFIX: &str = "/_vy/";
/// Prefix of preview images: `/_previews/<name>.png` is the file
/// `<dir>/previews/<name>.png`, rendered by `vy-cli` when the site was
/// published.
pub const PREVIEW_PREFIX: &str = "/_previews/";
/// Subdirectory of `dir` holding the preview images.
pub const PREVIEW_DIR: &str = "previews";
/// The file in `dir` that says what the site shows first ([`html::Front`]):
/// `{"flagships": [{"name", "line", "image", "browser", "address"}],
/// "pages": ["brev"]}`, where `image` is a WebP in [`PREVIEW_DIR`] by its
/// name. Without it the front page has every package.
pub const FLAGSHIPS: &str = "flagships.json";
/// `Cache-Control` of manifests, packages and HTML (SPEC-7.3.2).
pub const CACHE_CONTROL_PAGE: &str = "max-age=60";
/// `Cache-Control` of blobs: the URL names the bytes (SPEC-7.3.1).
pub const CACHE_CONTROL_BLOB: &str = "public, max-age=31536000, immutable";
/// `Cache-Control` of preview images: one hour.
pub const CACHE_CONTROL_PREVIEW: &str = "public, max-age=3600";
/// `Content-Security-Policy` of every HTML page: its own inline style and
/// the server's own previews, and nothing else; no script, nothing from
/// another site, no form, not in another site's frame.
pub const CSP_HTML: &str = "default-src 'none'; img-src 'self'; style-src 'unsafe-inline'; \
                            base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
/// `Cross-Origin-Resource-Policy` of packages, manifests, blobs, the key
/// file and the web view's files: a page of another site cannot load them
/// into itself through a browser (a Vy client is no browser and is not
/// held by it).
pub const CORP: &str = "same-origin";
/// File extension of packages.
pub const PACKAGE_EXTENSION: &str = "vyp";
/// Worker threads taking connections.
pub const WORKERS: usize = 4;
/// A body over this is sent on a thread of its own: a visitor with a slow
/// line holds none of the [`WORKERS`] while a page's files are on their way
/// (granskning 0200, fynd 1). What is shorter fits in the buffers of the
/// connection.
pub const SENT_APART_BYTES: usize = 64 * 1024;
/// So many bodies are sent like that at once, and so many bytes of them,
/// for each is a copy in memory until it is sent. One more is sent by the
/// worker that has it, as every one was before.
pub const SENDS_AT_ONCE: usize = 256;
/// See [`SENDS_AT_ONCE`].
pub const SENT_AT_ONCE_BYTES: usize = 256 << 20;

mod brev;
mod bygg;
mod connect;
mod id;
mod keep;
mod mcp;
mod registret;
mod rooms;
mod sidor;
mod smedja;
mod webb;
pub use brev::BREV_PREFIX;
pub use bygg::{
    BUILDS_PER_DAY as BYGG_BUILDS_PER_DAY, BUILDS_PER_HOUR as BYGG_BUILDS_PER_HOUR, BYGG_PREFIX,
    KEEP_MS as BYGG_KEEP_MS, QUEUE as BYGG_QUEUE,
};
pub use connect::{BROWSER_PATH, BYGG_PAGE};
pub use keep::KEEP_PREFIX;
pub use mcp::{
    b64url as mcp_b64url, client_id as mcp_client_id, form_decode as mcp_form_decode,
    form_encode as mcp_form_encode, handbook_parts as mcp_handbook_parts, hmac as mcp_hmac,
    pkce_holds as mcp_pkce_holds, Client as McpClient, Headers as McpHeaders,
    AS_PATH as MCP_AS_PATH, AUTHORIZE_PATH as MCP_AUTHORIZE_PATH,
    CALLS_PER_ACCOUNT as MCP_CALLS_PER_ACCOUNT, CODE_LEN as MCP_CODE_LEN,
    LEGACY_VERSIONS as MCP_LEGACY_VERSIONS, MAX_FORM_BODY as MCP_MAX_FORM_BODY, MCP_PATH,
    MODERN_VERSIONS as MCP_MODERN_VERSIONS, PENDING_MS as MCP_PENDING_MS, PRM_PATH as MCP_PRM_PATH,
    REGISTER_PATH as MCP_REGISTER_PATH, TOKEN_PATH as MCP_TOKEN_PATH, WAIT_S as MCP_WAIT_S,
};
pub use registret::ALLA_PAGE;
pub use rooms::{check_room, ROOM_EXTENSION, ROOM_PREFIX};
pub use sidor::{
    label_of as sidor_label, page_name_ok as sidor_page_name_ok, parse_token_text, token_text,
    DEFAULT_MAX_BYTES as SIDOR_DEFAULT_MAX_BYTES, MAX_ACCOUNT_BYTES as SIDOR_MAX_ACCOUNT_BYTES,
    MAX_ASSISTANTS as SIDOR_MAX_ASSISTANTS, MAX_PACKAGE as SIDOR_MAX_PACKAGE,
    MAX_PAGES as SIDOR_MAX_PAGES, MAX_TOKENS as SIDOR_MAX_TOKENS,
    MAX_UNPACKED as SIDOR_MAX_UNPACKED, OWN_KEY as SIDOR_OWN_KEY, RESERVED as SIDOR_RESERVED,
    SIDOR_PREFIX, TOKEN as SIDOR_TOKEN, TOKEN_TEXT_PREFIX,
    UPLOADS_PER_HOUR as SIDOR_UPLOADS_PER_HOUR, UPLOAD_HEAD as SIDOR_UPLOAD_HEAD,
    UPLOAD_PREFIX as SIDOR_UPLOAD_PREFIX, VERSION as SIDOR_VERSION,
};
pub use smedja::SmedjaKey;
pub use webb::{
    fit as webb_fit, fit_here as webb_fit_here, own_origin, Fit, CSP_WEBB, WEBB_DIR, WEBB_FILES,
    WEBB_PREFIX,
};

/// Server settings.
#[derive(Clone, Debug)]
pub struct Config {
    /// Directory of `.vyp` files.
    pub dir: PathBuf,
    /// Address to bind.
    pub bind: String,
    /// Port; 0 picks a free one.
    pub port: u16,
    /// Host name (with port when not 443) used in `vy://` links; defaults
    /// to `localhost:<port>`.
    pub host_name: Option<String>,
    /// A `vy-key` text file served at `/.well-known/vy-key`.
    pub public_key_file: Option<PathBuf>,
    /// A directory for accounts: with one, the site is an ID service
    /// (docs/identitet/README.md) under `/_vy/id/`.
    pub id_dir: Option<PathBuf>,
    /// The server is reached through a proxy that puts the asker's
    /// address in `X-Real-IP` and replaces any a caller sends (Railway's
    /// edge does). Without it the address is the connection's own.
    pub behind_proxy: bool,
    /// Brev's relay under `/_vy/brev/` (docs/brev/README.md) is on for a
    /// site that is an ID service. Off by default, and off it answers 404
    /// there whatever the site is (granskning 0109): `vy-serve` turns it
    /// on with `VY_BREV_RELAY=1` or `--brev-relay`.
    pub brev_relay: bool,
    /// The zone under which each account of the site's ID service may
    /// publish pages on a host of its own (`docs/bygg/README.md`):
    /// `<name>.<zone>`. Off without it, and on a site that is no ID
    /// service.
    pub sidor_zone: Option<String>,
    /// Show the pages users publish in a browser too, on the site itself:
    /// `https://<host>/~<name>/<page>`. Then the zone needs no DNS: without
    /// `sidor_zone` it is `sidor.` and the site's name, and nothing is said
    /// of `vy://` addresses under it.
    pub sidor_in_browser: bool,
    /// Where the users' pages, publishing keys and the zone's key are
    /// kept; `sidor` beside the ID service's directory when not given.
    pub sidor_dir: Option<PathBuf>,
    /// Account names that may not publish and whose pages are not served.
    pub sidor_blocked: Vec<String>,
    /// Account names whose pages and keys the owner removes at start.
    pub sidor_removed: Vec<String>,
    /// The accounts of the site's owner, who see the register
    /// (`docs/registret/README.md`).
    pub sidor_owners: Vec<String>,
    /// The most bytes of packages the whole zone holds.
    pub sidor_max_bytes: Option<u64>,
    /// The build service (`vy-bygg`, `http://<host>[:<port>]` on a private
    /// network): with it, and with users' pages, an account builds pages
    /// on the site under `/_vy/bygg/` (`docs/bygg/README.md`, steg 2). Off
    /// without it: 404 there.
    pub bygg_url: Option<String>,
    /// The smithy (`http://<host>[:<port>]` on a private network) and its
    /// key: with them, and with builds, an assistant forges figures and
    /// places from recipes (`docs/bygg/README.md`, smedjan). `vy-serve`
    /// takes them from `VY_SMEDJA_URL` and `VY_SMEDJA_KEY`; without both
    /// there is none, and its tools are not listed.
    pub smedja: Option<(String, SmedjaKey)>,
    /// The key of the web issuer, for a site that is an ID service: with
    /// it the site pairs browsers from VyberWeb and gives them web
    /// certificates (docs/webb/W4.md, step C; SPEC-7.2.7). `vy-serve`
    /// takes it from `VY_WEBB_ISSUER_KEY`, which the operator makes;
    /// without it there are none, and the web view runs its pages as a
    /// guest.
    pub webb_issuer_key: Option<WebbIssuerKey>,
    /// Another ID service whose accounts the site takes, in place of any of
    /// its own (docs/identitet/README.md, "Konton från en annan tjänst").
    /// `vy-serve` and `vy-dev host` take it from `VY_ID_TRUST`. `id_dir` is
    /// still where the site keeps what it keeps for them.
    pub id_trust: Option<IdTrust>,
    /// `id_dir` is gone with this start: people are known by the accounts of
    /// `id_trust`, and nothing is kept for them, for it would be lost
    /// without a word at the next.
    pub id_fleeting: bool,
}

/// The accounts of www.vyber.se, as its `/.well-known/vy-id` says it: what a
/// site made from the template takes when it says nothing else, so that who
/// has logged in once is the same person there (SPEC-7.2.12).
pub const VYBER_ID: &str =
    "www.vyber.se dac89a93feb5b5965d3e0c5d9629d3b85f88605f68eeb579fdd3ee1c7417f581";

/// An ID service a site takes accounts from: its host, and the key its
/// certificates are signed with, as its `/.well-known/vy-id` says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdTrust {
    /// Its host, as its certificates name it.
    pub host: String,
    /// Its public key.
    pub key: [u8; 32],
}

impl IdTrust {
    /// From the line of the service's `/.well-known/vy-id`, or the host and
    /// the key of it: written down once by whoever runs the site, and never
    /// asked for over the network, so that no answer on the way decides
    /// whose word is taken for who somebody is.
    pub fn parse(text: &str) -> Option<IdTrust> {
        // With the quotation marks a value is written with in a file.
        let text = text.trim().trim_matches(['"', '\'']);
        let mut words = text.split_whitespace().skip_while(|w| *w == "vy-id1");
        let (host, key) = (words.next()?, words.next()?);
        // A host as a certificate names it, and no address.
        if words.next().is_some() || host.len() > 255 || host.contains('/') {
            return None;
        }
        Some(IdTrust {
            host: host.to_ascii_lowercase(),
            key: vy_id::from_hex(&key.to_ascii_lowercase())?,
        })
    }
}

/// The web issuer's key (the 32 bytes of its seed): never written out,
/// not even by `{:?}`.
#[derive(Clone, PartialEq, Eq)]
pub struct WebbIssuerKey([u8; 32]);

impl WebbIssuerKey {
    /// The key from 64 hex digits, as `openssl rand -hex 32` writes them;
    /// none from anything else.
    pub fn from_hex(text: &str) -> Option<WebbIssuerKey> {
        vy_id::from_hex::<32>(&text.trim().to_ascii_lowercase()).map(WebbIssuerKey)
    }

    /// The key from its 32 bytes.
    pub fn from_seed(seed: [u8; 32]) -> WebbIssuerKey {
        WebbIssuerKey(seed)
    }
}

impl std::fmt::Debug for WebbIssuerKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WebbIssuerKey(..)")
    }
}

impl Config {
    /// Serve `dir` on an ephemeral loopback port.
    pub fn local(dir: impl Into<PathBuf>) -> Self {
        Config {
            dir: dir.into(),
            bind: "127.0.0.1".into(),
            port: 0,
            host_name: None,
            public_key_file: None,
            id_dir: None,
            behind_proxy: false,
            brev_relay: false,
            sidor_zone: None,
            sidor_in_browser: false,
            sidor_dir: None,
            sidor_blocked: Vec::new(),
            sidor_removed: Vec::new(),
            sidor_owners: Vec::new(),
            sidor_max_bytes: None,
            bygg_url: None,
            smedja: None,
            webb_issuer_key: None,
            id_trust: None,
            id_fleeting: false,
        }
    }
}

/// Why the server could not start.
#[derive(Debug)]
pub enum Error {
    /// The directory or key file could not be read.
    Io(String),
    /// The key file is not `vy-key` text.
    KeyFile(String),
    /// The socket could not be bound.
    Bind(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::KeyFile(e) => write!(f, "public key file: {e}"),
            Self::Bind(e) => write!(f, "cannot bind: {e}"),
        }
    }
}

impl std::error::Error for Error {}

/// Request counts by outcome.
#[derive(Debug, Default)]
pub struct Stats {
    /// Whole packages served.
    pub packages: AtomicU64,
    /// Bare manifests served.
    pub manifests: AtomicU64,
    /// Blobs served.
    pub blobs: AtomicU64,
    /// HTML pages served.
    pub html: AtomicU64,
    /// Key files served (`vy-key`, and `vy-dns` for the operator).
    pub keys: AtomicU64,
    /// Index files served.
    pub index: AtomicU64,
    /// Preview images served.
    pub previews: AtomicU64,
    /// Room requests answered (docs/multiplayer/README.md).
    pub rooms: AtomicU64,
    /// Requests to the ID service answered (docs/identitet/README.md).
    pub ids: AtomicU64,
    /// The web view's files served (docs/webb/W2.md); its pages count as HTML.
    pub webb: AtomicU64,
    /// 304 answers.
    pub not_modified: AtomicU64,
    /// 404 answers.
    pub not_found: AtomicU64,
    /// Everything else (405, 400).
    pub rejected: AtomicU64,
}

/// A copy of [`Stats`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StatsSnapshot {
    /// Whole packages served.
    pub packages: u64,
    /// Bare manifests served.
    pub manifests: u64,
    /// Blobs served.
    pub blobs: u64,
    /// HTML pages served.
    pub html: u64,
    /// Key files served (`vy-key`, and `vy-dns` for the operator).
    pub keys: u64,
    /// Index files served.
    pub index: u64,
    /// Preview images served.
    pub previews: u64,
    /// Room requests answered.
    pub rooms: u64,
    /// Requests to the ID service answered.
    pub ids: u64,
    /// The web view's files served.
    pub webb: u64,
    /// 304 answers.
    pub not_modified: u64,
    /// 404 answers.
    pub not_found: u64,
    /// Everything else.
    pub rejected: u64,
}

impl Stats {
    /// Current counts.
    pub fn snapshot(&self) -> StatsSnapshot {
        let get = |a: &AtomicU64| a.load(Ordering::Relaxed);
        StatsSnapshot {
            packages: get(&self.packages),
            manifests: get(&self.manifests),
            blobs: get(&self.blobs),
            html: get(&self.html),
            keys: get(&self.keys),
            index: get(&self.index),
            previews: get(&self.previews),
            rooms: get(&self.rooms),
            ids: get(&self.ids),
            webb: get(&self.webb),
            not_modified: get(&self.not_modified),
            not_found: get(&self.not_found),
            rejected: get(&self.rejected),
        }
    }
}

/// What a request looks like to the router.
#[derive(Clone, Debug)]
pub struct RequestInfo {
    /// `GET`, `HEAD`, …
    pub method: String,
    /// Path with query as sent.
    pub url: String,
    /// `Accept` header.
    pub accept: Option<String>,
    /// `If-None-Match` header.
    pub if_none_match: Option<String>,
    /// `X-Forwarded-Host` or `Host` header, used for the host in `vy://`
    /// links when no host name was configured (SPEC-7.1.1: the address a
    /// browser reached us on is the address a Vy client uses).
    pub host: Option<String>,
    /// The body of a request for a room or to the ID service, when it
    /// is one a server reads (see `serve_one`); empty for every other
    /// request.
    pub body: Vec<u8>,
    /// The asker's address, when it is known: what the ID service's
    /// limits count by.
    pub from: Option<std::net::IpAddr>,
}

/// What the router decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// HTTP status.
    pub status: u16,
    /// Headers in order.
    pub headers: Vec<(String, String)>,
    /// Body (empty for 304 and HEAD).
    pub body: Vec<u8>,
}

impl Reply {
    fn new(status: u16, body: Vec<u8>, content_type: &str) -> Self {
        Reply {
            status,
            headers: vec![("Content-Type".into(), content_type.into())],
            body,
        }
    }

    fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// Value of a header, if present.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The outcome counted in [`Stats`].
    fn count(&self, kind: Counted, stats: &Stats) {
        let counter = match (self.status, kind) {
            (304, _) => &stats.not_modified,
            (404, _) => &stats.not_found,
            (200, Counted::Package) => &stats.packages,
            (200, Counted::Manifest) => &stats.manifests,
            (200, Counted::Blob) => &stats.blobs,
            (200, Counted::Html) => &stats.html,
            (200, Counted::Keys) => &stats.keys,
            (200, Counted::Index) => &stats.index,
            (200, Counted::Preview) => &stats.previews,
            (200, Counted::Room) => &stats.rooms,
            (200, Counted::Id) => &stats.ids,
            (200, Counted::Webb) => &stats.webb,
            _ => &stats.rejected,
        };
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

#[derive(Clone, Copy, Debug)]
enum Counted {
    Package,
    Manifest,
    Blob,
    Html,
    Keys,
    Index,
    Preview,
    Room,
    Id,
    Webb,
    None,
}

/// A loaded package: both response forms with their ETags.
struct Loaded {
    modified: Option<SystemTime>,
    manifest: Manifest,
    identity: Hash,
    package_bytes: Arc<Vec<u8>>,
    package_etag: String,
    manifest_bytes: Arc<Vec<u8>>,
    manifest_etag: String,
    /// Whether the web view runs the page (docs/webb/W2.md).
    fit: Fit,
}

/// A blob by hash.
#[derive(Clone)]
struct Blob {
    mime: String,
    bytes: Arc<Vec<u8>>,
}

/// The directory of packages and everything derived from it.
pub struct Site {
    dir: PathBuf,
    host_name: Mutex<String>,
    host_fixed: bool,
    key_text: Option<String>,
    keys: Vec<PublicKey>,
    loaded: Mutex<HashMap<String, Arc<Loaded>>>,
    blobs: Mutex<HashMap<Hash, Blob>>,
    stats: Stats,
    rooms: rooms::Hosted,
    refused_rooms: Mutex<Vec<(String, String)>>,
    id: id::Hosted,
    kept: keep::Kept,
    relay: brev::Relay,
    /// The relay is turned on (`Config::brev_relay`).
    brev_relay: bool,
    /// The web issuer's key (`Config::webb_issuer_key`), for the ID
    /// service when the site becomes one.
    webb_issuer_key: Option<WebbIssuerKey>,
    /// Whose accounts it takes then (`Config::id_trust`).
    id_trust: Option<IdTrust>,
    /// Nothing is kept for them (`Config::id_fleeting`).
    id_fleeting: bool,
    /// The web view's files, when the site has them (`<dir>/webb/`).
    viewer: Option<webb::Viewer>,
    /// The users' pages under a zone, when the site has one.
    sidor: sidor::Sidor,
    /// Builds on the site, when it has a build service and users' pages.
    bygg: bygg::Bygg,
    /// The smithy, when the site has one.
    smedja: smedja::Smedja,
    /// The connector for assistants, when the site builds users' pages.
    mcp: mcp::Mcp,
}

fn etag_of(bytes: &[u8]) -> String {
    format!("\"{}\"", Hash::of(bytes).hex())
}

/// Decode `%XX` escapes; `None` for malformed escapes or NUL.
fn percent_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = s.get(i + 1..i + 3)?;
            let v = u8::from_str_radix(hex, 16).ok()?;
            if v == 0 {
                return None;
            }
            out.push(v);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Turn a request path into a package name relative to the directory:
/// `/` and `/a/` mean `index`; `..`, empty segments and odd characters
/// are refused.
fn package_name(path: &str) -> Option<String> {
    let decoded = percent_decode(path)?;
    let rest = decoded.strip_prefix('/')?;
    let mut segments: Vec<&str> = rest.split('/').collect();
    if segments.last() == Some(&"") {
        segments.pop();
        segments.push("index");
    }
    for s in &segments {
        if s.is_empty()
            || *s == "."
            || *s == ".."
            || s.starts_with('.')
            || s.bytes()
                .any(|b| b.is_ascii_control() || b == b'\\' || b == b':')
        {
            return None;
        }
    }
    Some(segments.join("/"))
}

impl Site {
    /// Open `dir`, read the key file if any and load every package found.
    pub fn open(config: &Config) -> Result<Site, Error> {
        let (key_text, keys) = match &config.public_key_file {
            Some(p) => {
                let text = std::fs::read_to_string(p)
                    .map_err(|e| Error::Io(format!("{}: {e}", p.display())))?;
                let keys = parse_key_file(&text).map_err(|e| Error::KeyFile(e.to_string()))?;
                if keys.is_empty() {
                    return Err(Error::KeyFile("no keys in file".into()));
                }
                (Some(text), keys)
            }
            None => (None, Vec::new()),
        };
        if !config.dir.is_dir() {
            return Err(Error::Io(format!(
                "{} is not a directory",
                config.dir.display()
            )));
        }
        let viewer = webb::Viewer::open(&config.dir).map_err(Error::Io)?;
        let site = Site {
            dir: config.dir.clone(),
            host_name: Mutex::new(config.host_name.clone().unwrap_or_default()),
            host_fixed: config.host_name.is_some(),
            key_text,
            keys,
            loaded: Mutex::new(HashMap::new()),
            blobs: Mutex::new(HashMap::new()),
            stats: Stats::default(),
            rooms: rooms::Hosted::new(),
            refused_rooms: Mutex::new(Vec::new()),
            id: id::Hosted::new(),
            kept: keep::Kept::new(),
            relay: brev::Relay::new(),
            brev_relay: config.brev_relay,
            webb_issuer_key: config.webb_issuer_key.clone(),
            id_trust: config.id_trust.clone(),
            id_fleeting: config.id_fleeting,
            viewer,
            sidor: sidor::Sidor::new(),
            bygg: bygg::Bygg::new(),
            smedja: smedja::Smedja::new(),
            mcp: mcp::Mcp::new(),
        };
        site.scan(&config.dir.clone(), "")?;
        Ok(site)
    }

    /// The most bytes a room request's body may have.
    pub fn max_body(&self) -> usize {
        self.rooms.max_body()
    }

    /// Make the site an ID service that keeps its key and accounts in
    /// `dir` and signs as the site's host name: how many accounts it
    /// has, and how many lines of its file it could not read
    /// (docs/identitet/README.md). Refused for a site without a host
    /// name: a service signs as somebody a client can ask for.
    pub fn open_id(&self, dir: &Path) -> Result<(usize, usize), Error> {
        let host = self.host_name.lock().unwrap().clone();
        let webb = self.webb_issuer_key.as_ref().map(|k| &k.0);
        let opened = self
            .id
            .open(dir, &host, webb, self.id_trust.as_ref())
            .map_err(Error::Io)?;
        // What pages keep for an account is kept beside the accounts, and
        // so are Brev's queues (docs/brev/README.md), when the relay is
        // on: off, it is never opened and answers 404.
        if !self.id_fleeting {
            self.kept.open(dir);
        }
        if let Some((host, key)) = self.id.issuer().filter(|_| self.brev_relay) {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            self.relay.open(dir, &host, key, now);
        }
        Ok(opened)
    }

    /// Let each account of the site's ID service publish under `zone`,
    /// kept in `dir` (`docs/bygg/README.md`): how many accounts have
    /// published. Refused for a site that is no ID service: who may
    /// publish is who the service says.
    pub fn open_sidor(
        &self,
        dir: &Path,
        zone: &str,
        blocked: &[String],
        removed: &[String],
        max_bytes: u64,
    ) -> Result<usize, Error> {
        if self.id.issuer().is_none() {
            return Err(Error::Io(
                "users' pages need the site to be an ID service".into(),
            ));
        }
        let opened = self
            .sidor
            .open(dir, zone, blocked, removed, max_bytes)
            .map_err(Error::Io)?;
        // A server that died between an account's removal and that of what it
        // had finishes the work now (granskning 0206, fynd 6).
        for uid in self.id.removed() {
            self.forget(uid);
        }
        Ok(opened)
    }

    /// What the site keeps for the removed account `uid`, gone.
    fn forget(&self, uid: [u8; 16]) {
        self.kept.forget(uid);
        self.relay.forget(uid);
        self.sidor.forget(uid);
    }

    /// Let the site's accounts build pages on the site with the build
    /// service at `url` (`http://<host>[:<port>]`, `docs/bygg/README.md`,
    /// steg 2). Refused for a site without users' pages: a build is
    /// published there, and its account is theirs.
    pub fn open_bygg(&self, url: &str) -> Result<(), Error> {
        if self.sidor.zone().is_none() {
            return Err(Error::Io(
                "builds need users' pages (a zone, VY_SIDOR_ZONE, and an ID service)".into(),
            ));
        }
        self.bygg.open(url).map_err(Error::Io)
    }

    /// Let assistants forge figures and places with the smithy at `url` and
    /// its `key` (`docs/bygg/README.md`, smedjan). Refused for a site
    /// without builds: what is forged is put in a draft, to build from.
    pub fn open_smedja(&self, url: &str, key: SmedjaKey) -> Result<(), Error> {
        let Some(drafts) = self.bygg.drafts() else {
            return Err(Error::Io("the smithy needs builds (VY_BYGG_URL)".into()));
        };
        self.smedja.open(url, key, drafts).map_err(Error::Io)
    }

    /// Answer `/_vy/bygg/<rest>` (`bygg.rs`): `authorization` is the
    /// request's `Authorization`, `body` its body, read already.
    pub fn bygg_reply(
        &self,
        method: &str,
        rest: &str,
        authorization: Option<&str>,
        body: &[u8],
    ) -> Reply {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let reply = self.bygg_reply_at(method, rest, authorization, body, now);
        if method == "HEAD" {
            Reply {
                body: Vec::new(),
                ..reply
            }
        } else {
            reply
        }
    }

    fn bygg_reply_at(
        &self,
        method: &str,
        rest: &str,
        authorization: Option<&str>,
        body: &[u8],
        now: u64,
    ) -> Reply {
        if !self.bygg.on() {
            return sidor_text(404, "not found");
        }
        let rest = rest.split('?').next().unwrap_or("");
        let get = matches!(method, "GET" | "HEAD");
        if rest.is_empty() {
            return if get {
                self.bygg.about()
            } else {
                sidor_text(405, "method not allowed").header("Allow", "GET, HEAD")
            };
        }
        let who = match self.sidor.who_by_bearer(authorization, now) {
            Ok(w) => w,
            Err(no) => return no,
        };
        if rest == "build" {
            if method != "POST" {
                return sidor_text(405, "method not allowed").header("Allow", "POST");
            }
            return match self.bygg.take_turn(&who, body.len(), now) {
                Ok(turn) => self.bygg_submit(&who, turn, body, now),
                Err(no) => no,
            };
        }
        let Some(job) = rest.strip_prefix("job/") else {
            return sidor_text(404, "not found");
        };
        let (id, what) = match job.split_once('/') {
            Some((id, what)) => (id, Some(what)),
            None => (job, None),
        };
        match (get, method, what) {
            (true, _, None) => self.bygg.status(&who, id, now),
            (true, _, Some(f @ ("module.wasm" | "preview.png"))) => {
                self.bygg.file(&who, id, f, now)
            }
            (_, "POST", Some("publish")) => {
                let page = serde_json::from_slice::<serde_json::Value>(body)
                    .ok()
                    .and_then(|v| v["page"].as_str().map(str::to_string));
                let Some(page) = page else {
                    return sidor_text(400, "the body is {\"page\": \"<name>\"}");
                };
                match self.bygg.built(&who, id, now) {
                    Ok((request, module)) => {
                        self.sidor
                            .publish_built(&who, &page, &request.files, module, now)
                    }
                    Err(no) => no,
                }
            }
            _ => sidor_text(404, "not found"),
        }
    }

    /// A page is built here: the register has it from then on. The draft's
    /// name becomes the page's address when it is published under no other.
    fn notes_build(&self, who: &sidor::Who, request: &vy_bygg::wire::Request, now: u64) {
        let title = request.files.draft().name;
        let at = registret::built_at(&sidor_label(&who.name), &title);
        let said = (title.as_str(), who.name.as_str());
        self.sidor
            .registret
            .saw(registret::How::Built, &at, said, true, now / 1000);
    }

    /// The site's own pages, and the ones on other servers that it shows
    /// first, are in the register too.
    fn notes_own(&self, now: u64) {
        let host = self.host_name.lock().unwrap().clone();
        let mut there = Vec::new();
        for (name, page) in self.entries() {
            let said = (page.manifest.name.as_str(), "");
            let at = format!("{host}/{name}");
            there.push(at.clone());
            self.sidor
                .registret
                .saw(registret::How::Site, &at, said, false, now / 1000);
        }
        // One that is no longer in the image is gone.
        self.sidor
            .registret
            .only(registret::How::Site, "", &there, now / 1000);
        for f in self.front().map(|f| f.flagships).unwrap_or_default() {
            if let Some(at) = registret::place_of(&f.address) {
                let said = (f.name.as_str(), "");
                self.sidor
                    .registret
                    .saw(registret::How::Elsewhere, &at, said, false, now / 1000);
            }
        }
    }

    /// Queue the build `body` with the account's `turn`, or say why not.
    fn bygg_submit(&self, who: &sidor::Who, turn: bygg::Turn, body: &[u8], now: u64) -> Reply {
        match vy_bygg::wire::Request::from_json(body) {
            Ok(r) => {
                self.notes_build(who, &r, now);
                self.bygg.submit_turn(turn, r)
            }
            Err(why) => sidor_text(400, &why),
        }
    }

    /// The zone of the users' pages and the TXT record its owner
    /// publishes for the delegation (SPEC-7.4.9), once they are on.
    pub fn sidor_dns(&self) -> Option<(String, String)> {
        Some((self.sidor.zone()?.to_string(), self.sidor.dns_line()?))
    }

    /// The key the ID service signs with, as hex, when the site is one.
    pub fn id_key(&self) -> Option<String> {
        self.id.public_key()
    }

    /// The host web certificates are issued as (`webb.<host>`), when the
    /// site is an ID service with a web issuer (SPEC-7.2.7).
    pub fn webb_issuer(&self) -> Option<String> {
        self.id.webb_host()
    }

    /// The answer to a room request whose body the server does not read
    /// (see `serve_one`), counted as the refusal it is.
    pub fn refuse_unread(&self, status: u16) -> Reply {
        let why = match status {
            400 => "a room request is no upgrade",
            411 => "length required",
            417 => "expectation failed",
            _ => "body too large",
        };
        let reply = Reply::new(
            status,
            format!("{why}\n").into_bytes(),
            "text/plain; charset=utf-8",
        )
        .header("Cache-Control", "no-store");
        reply.count(Counted::Room, &self.stats);
        reply
    }

    /// The pages that have rooms: a room module beside their package
    /// that the server took (docs/multiplayer/README.md).
    pub fn pages_with_rooms(&self) -> Vec<String> {
        // A room module beside no package is nobody's.
        self.rooms
            .pages()
            .into_iter()
            .filter(|page| self.load(page).is_some())
            .collect()
    }

    /// The origins `page` was signed to reach (its manifest's `net`), for
    /// an operator to compare with the address the server is reached at:
    /// a page with rooms finds them only if that address is among them.
    pub fn page_reaches(&self, page: &str) -> String {
        self.load(page)
            .and_then(|page| page.manifest.capabilities.net.clone())
            .map(|net| net.origins.join(" "))
            .filter(|origins| !origins.is_empty())
            .unwrap_or_else(|| "no address".into())
    }

    /// The pages whose room module was refused when the directory was
    /// read, with the reason, for the operator's log.
    pub fn refused_room_modules(&self) -> Vec<(String, String)> {
        let mut all = self.refused_rooms.lock().unwrap().clone();
        all.sort();
        all
    }

    fn scan(&self, dir: &Path, prefix: &str) -> Result<(), Error> {
        let entries =
            std::fs::read_dir(dir).map_err(|e| Error::Io(format!("{}: {e}", dir.display())))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if path.is_dir() {
                // `<dir>/webb/` holds the web view's files: its address
                // is the web view's (`WEBB_PREFIX`), so a package put
                // there would be listed and never reached.
                if !name.starts_with('.') && !(prefix.is_empty() && name == WEBB_DIR) {
                    self.scan(&path, &format!("{prefix}{name}/"))?;
                }
            } else if let Some(stem) = name.strip_suffix(&format!(".{PACKAGE_EXTENSION}")) {
                let _ = self.load(&format!("{prefix}{stem}"));
            } else if let Some(stem) = name.strip_suffix(&format!(".{ROOM_EXTENSION}")) {
                // A page's room module. One that is refused does not stop
                // the server: the page is served, without rooms, and
                // `GET /_vy/room/<name>` says why.
                let page = format!("{prefix}{stem}");
                let added = std::fs::read(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|wasm| self.rooms.add(&page, &wasm));
                if let Err(why) = added {
                    self.refused_rooms.lock().unwrap().push((page, why));
                }
            }
        }
        Ok(())
    }

    /// The web view (docs/webb/W2.md), when the site has its files: their
    /// version, and the pages it runs, in name order.
    pub fn web_view(&self) -> Option<(&str, Vec<String>)> {
        let viewer = self.viewer.as_ref()?;
        let pages = self
            .packages()
            .into_iter()
            .filter(|name| {
                self.load(name)
                    .is_some_and(|l| self.fit_of(&l) == Fit::Runs)
            })
            .collect();
        Some((viewer.version(), pages))
    }

    /// Request counters.
    pub fn stats(&self) -> &Stats {
        &self.stats
    }

    /// Names of the loaded packages.
    pub fn packages(&self) -> Vec<String> {
        let mut names: Vec<String> = self.loaded.lock().unwrap().keys().cloned().collect();
        names.sort();
        names
    }

    fn set_host_name(&self, name: String) {
        *self.host_name.lock().unwrap() = name;
    }

    /// The host written into `vy://` links for this request: the configured
    /// name when one was given, else the request's own `Host` when it is a
    /// plausible host name (letters, digits, `.`, `-`, `:`, brackets; no
    /// spaces, no empty label), else the fallback `localhost:<port>`.
    fn host_for(&self, req: &RequestInfo) -> String {
        if !self.host_fixed {
            if let Some(h) = req.host.as_deref() {
                let h = h.trim();
                let ok = !h.is_empty()
                    && h.len() <= 253
                    && h.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b':' | b'[' | b']')
                    })
                    && !h.starts_with('.')
                    && !h.starts_with('-');
                if ok {
                    return h.to_string();
                }
            }
        }
        self.host_name.lock().unwrap().clone()
    }

    /// The zone-file lines of the TXT records a client's first visit
    /// needs (SPEC-7.4.5), one per published key, for `host` (with or
    /// without a port; the DNS name has none).
    pub fn dns_zone_lines(&self, host: &str) -> Vec<String> {
        let hostname = hostname_of(host);
        self.keys
            .iter()
            .map(|k| dns_txt_zone_line(hostname, k))
            .collect()
    }

    /// The key log of the site (`<dir>/vy-log`), checked: `None` when
    /// there is none, the parse error when its chain does not hold
    /// (SPEC-7.6.1). The server serves the file as it is either way; this
    /// is for the operator's startup message.
    pub fn key_log(&self) -> Option<Result<vy_manifest::KeyLog, String>> {
        let text = std::fs::read_to_string(self.dir.join(LOG_FILE_NAME)).ok()?;
        Some(vy_manifest::KeyLog::parse(&text).map_err(|e| e.to_string()))
    }

    /// The text served at [`WELL_KNOWN_DNS_PATH`] for `host`.
    fn dns_text(&self, host: &str) -> String {
        let mut out = format!(
            "; DNS TXT records for vy://{host} (SPEC-7.4.2, SPEC-7.4.5).\n\
             ; Publish every line at the DNS provider: a client's first visit trusts\n\
             ; only keys that stand both here and in {WELL_KNOWN_KEY_PATH}; without\n\
             ; the record every page of the site runs in restricted mode (SPEC-7.4.3).\n"
        );
        if is_loopback_host(host) {
            out.push_str("; Loopback has no DNS and needs no record (SPEC-7.4.5).\n");
        }
        for line in self.dns_zone_lines(host) {
            out.push_str(&line);
            out.push('\n');
        }
        if let Some((zone, line)) = self.sidor_dns() {
            out.push_str(&format!(
                "; The users' pages under *.{zone}: a CNAME *.{zone} to this server, and the\n\
                 ; zone's delegation of their keys (SPEC-7.4.9):\n{line}\n"
            ));
        }
        out
    }

    fn package_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{name}.{PACKAGE_EXTENSION}"))
    }

    fn preview_path(&self, name: &str) -> PathBuf {
        self.dir.join(PREVIEW_DIR).join(format!("{name}.png"))
    }

    /// URL path of the preview of package `name` when the file exists.
    fn preview_url(&self, name: &str) -> Option<String> {
        self.preview_path(name)
            .is_file()
            .then(|| format!("{PREVIEW_PREFIX}{name}.png"))
    }

    /// What the site shows first, when it says so ([`FLAGSHIPS`]). One whose
    /// picture is not here, or whose addresses are not what they are to be,
    /// is left out and said on standard error: a visitor sees the others.
    fn front(&self) -> Option<html::Front> {
        let bytes = std::fs::read(self.dir.join(FLAGSHIPS)).ok()?;
        let said: serde_json::Value = match serde_json::from_slice(&bytes) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("vy-serve: {FLAGSHIPS}: {e}");
                return None;
            }
        };
        let list = |key: &str| said[key].as_array().cloned().unwrap_or_default();
        let flagship = |v: &serde_json::Value| {
            let text = |key: &str| v[key].as_str().map(str::to_string);
            let image = text("image").filter(|n| package_name(&format!("/{n}")).is_some())?;
            let file = self.dir.join(PREVIEW_DIR).join(format!("{image}.webp"));
            Some(html::Flagship {
                name: text("name")?,
                line: text("line")?,
                image: file
                    .is_file()
                    .then(|| format!("{PREVIEW_PREFIX}{image}.webp"))?,
                browser: text("browser").filter(|u| u.starts_with("https://"))?,
                address: text("address").filter(|u| u.starts_with("vy://"))?,
            })
        };
        let flagships: Vec<_> = list("flagships")
            .iter()
            .filter_map(|v| {
                let f = flagship(v);
                if f.is_none() {
                    eprintln!("vy-serve: {FLAGSHIPS}: left out: {}", v["name"]);
                }
                f
            })
            .collect();
        let pages = list("pages");
        (!flagships.is_empty()).then(|| html::Front {
            flagships,
            pages: pages
                .iter()
                .filter_map(|p| p.as_str().map(str::to_string))
                .collect(),
        })
    }

    /// Every package in name order, (re)loaded, for the index page: the
    /// directory is scanned again so a package published after start is
    /// listed, like it is served by name.
    fn entries(&self) -> Vec<(String, Arc<Loaded>)> {
        let _ = self.scan(&self.dir, "");
        self.packages()
            .into_iter()
            .filter_map(|name| self.load(&name).map(|l| (name, l)))
            .collect()
    }

    /// The package `name`, (re)loaded when its file changed.
    fn load(&self, name: &str) -> Option<Arc<Loaded>> {
        let path = self.package_path(name);
        let modified = std::fs::metadata(&path).ok()?.modified().ok();
        if let Some(l) = self.loaded.lock().unwrap().get(name) {
            if l.modified == modified {
                return Some(Arc::clone(l));
            }
        }
        let bytes = std::fs::read(&path).ok()?;
        let package = match Package::unpack(&bytes) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("vy-serve: {}: {e}", path.display());
                return None;
            }
        };
        let manifest_bytes = package.manifest.encode().ok()?;
        let identity = package.identity();
        let fit = webb::fit(
            &package.manifest,
            vy_manifest::module_imports(&package.module),
        );
        // The module and the resources are moved to where they stay, and
        // not copied: the server holds each once, beside the package.
        let Package {
            manifest,
            module,
            resources,
        } = package;
        {
            let mut blobs = self.blobs.lock().unwrap();
            blobs.insert(
                manifest.module.hash,
                Blob {
                    mime: vy_manifest::MIME_WASM.into(),
                    bytes: Arc::new(module),
                },
            );
            for (r, b) in manifest.resources.iter().zip(resources) {
                blobs.insert(
                    r.hash,
                    Blob {
                        mime: r.mime.clone(),
                        bytes: Arc::new(b),
                    },
                );
            }
        }
        let loaded = Arc::new(Loaded {
            modified,
            fit,
            identity,
            manifest,
            package_etag: etag_of(&bytes),
            package_bytes: Arc::new(bytes),
            manifest_etag: etag_of(&manifest_bytes),
            manifest_bytes: Arc::new(manifest_bytes),
        });
        self.loaded
            .lock()
            .unwrap()
            .insert(name.to_string(), Arc::clone(&loaded));
        Some(loaded)
    }

    /// Route one request.
    pub fn reply(&self, req: &RequestInfo) -> Reply {
        self.reply_encoded(req, None)
    }

    /// Route one request whose `Accept-Encoding` is `accept_encoding`:
    /// the web view's files go gzipped to a browser that takes it
    /// ([`webb::accepts_gzip`]); everything else as [`Site::reply`].
    pub fn reply_encoded(&self, req: &RequestInfo, accept_encoding: Option<&str>) -> Reply {
        let gzip = webb::accepts_gzip(accept_encoding);
        let (reply, kind) = self.route(req, gzip);
        reply.count(kind, &self.stats);
        if req.method == "HEAD" {
            Reply {
                body: Vec::new(),
                ..reply
            }
        } else {
            reply
        }
    }

    fn route(&self, req: &RequestInfo, gzip: bool) -> (Reply, Counted) {
        let path = req.url.split('?').next().unwrap_or("/");
        // A host in the users' zone is answered there and nowhere else:
        // nothing of the site's is reachable on a user's origin.
        if let Some(host) = self.sidor.zone_host(req.host.as_deref()) {
            return self.sidor.serve_host(
                host,
                "",
                &req.method,
                path,
                req.accept.as_deref().unwrap_or(""),
                req.if_none_match.as_deref(),
            );
        }
        // The mark, for the browser's tab; an icon of the site's own by that
        // name is a package's, and goes first.
        if path == html::ICON_PATH && self.load(&path[1..]).is_none() {
            let etag = etag_of(html::ICON.as_bytes());
            if req.if_none_match.as_deref() == Some(etag.as_str()) {
                return (not_modified(&etag), Counted::None);
            }
            return (
                Reply::new(200, html::ICON.as_bytes().to_vec(), "image/svg+xml")
                    .header("ETag", &etag)
                    .header("Cache-Control", CACHE_CONTROL_PAGE)
                    .header("Content-Security-Policy", CSP_HTML)
                    .header("X-Content-Type-Options", "nosniff"),
                Counted::None,
            );
        }
        if path == BROWSER_PATH {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            return (self.browser_asks(&req.method, &req.body, now), Counted::Id);
        }
        if let Some(rest) = path.strip_prefix(sidor::SIDOR_PREFIX) {
            let reply = self
                .sidor
                .reply(&req.method, rest, &req.body, req.from, &self.id);
            return (reply, Counted::Id);
        }
        if let Some(rest) = path
            .strip_prefix(sidor::IN_BROWSER)
            .filter(|_| self.sidor.is_shown())
        {
            return self.users_page(req, rest);
        }
        // Where a person logs in, and sees what is open in their name: on
        // the site that has the accounts, and nowhere else (SPEC-7.2.11).
        // A package of the site's by that name is that page.
        let account = webb::account_page(path)
            .filter(|p| *p != webb::Account::Bygg || self.sidor.is_shown())
            .filter(|p| *p != webb::Account::Alla || self.sidor.has_owner())
            .filter(|_| self.id.issuer().is_some() && self.load(&path[1..]).is_none());
        if let Some(page) = account {
            if let (Some(viewer), Some(host)) = (&self.viewer, self.id.paired_host()) {
                return (viewer.account(page, &host), Counted::Html);
            }
        }
        if let Some(rest) = path.strip_prefix(ROOM_PREFIX) {
            let has_page = |name: &str| {
                package_name(&format!("/{name}"))
                    .is_some_and(|n| n == name && self.load(&n).is_some())
            };
            // Who a player is, which the site's ID service answers.
            if let Some(page) = rest.strip_suffix("/who").filter(|_| req.method == "POST") {
                let reply = match has_page(page) {
                    true => self
                        .rooms
                        .who(page, &req.body, |said| self.id.who(said, req.from)),
                    false => sidor_text(404, "not found"),
                };
                return (reply, Counted::Room);
            }
            let mut reply = self.rooms.reply(&req.method, rest, &req.body, has_page);
            // The status page also says where the page was signed to
            // reach: unless this server's address is there, the page
            // never finds its rooms (tools/publish_site.sh).
            if reply.status == 200 && req.method != "POST" {
                let origins = self.page_reaches(rest);
                reply
                    .body
                    .extend_from_slice(format!("the page may reach: {origins}\n").as_bytes());
            }
            return (reply, Counted::Room);
        }
        if let Some(verb) = path.strip_prefix(vy_id::PREFIX) {
            // A code of `koppla` that an assistant's page shows is the
            // connector's to answer (`mcp.rs`); a browser's is the ID
            // service's.
            if req.method == "POST" {
                if let Some(reply) = self.mcp_pairing(verb, &req.body, req.from) {
                    return (reply, Counted::Id);
                }
            }
            let reply = self.id.reply(&req.method, verb, &req.body, req.from);
            // A new password: the account's sessions, publishing keys and
            // assistants go, as its paired browsers do.
            let of = |body: &[u8]| body.get(1..17)?.try_into().ok();
            let changed: Vec<[u8; 16]> = match verb {
                "password" if reply.status == 200 => of(&req.body).into_iter().collect(),
                "claim" => self.id.replaced(),
                _ => Vec::new(),
            };
            for uid in &changed {
                self.kept.end(uid);
            }
            // Every one of them, whether or not one before it could be kept.
            let left = changed.iter().filter(|u| !self.sidor.new_password(u));
            if left.count() > 0 {
                let why = "the password is changed, but a key or an assistant could not be \
                           removed for good: change it once more\n";
                let reply = Reply::new(500, why.into(), "text/plain; charset=utf-8")
                    .header("Cache-Control", "no-store");
                return (reply, Counted::Id);
            }
            // A deleted account: what pages kept for it goes too. One that
            // its passkey deleted says its number in the answer.
            if ["delete", "pk-delete"].contains(&verb) && reply.status == 200 {
                let said = if verb == "delete" {
                    &req.body
                } else {
                    &reply.body
                };
                if let Some(uid) = said.get(1..17).and_then(|u| <[u8; 16]>::try_from(u).ok()) {
                    self.forget(uid);
                }
            }
            return (reply, Counted::Id);
        }
        if let Some(verb) = path.strip_prefix(BREV_PREFIX) {
            // An answer of the relay ends its connection, but for a nonce,
            // which says nothing of who asks and comes before a proof: a
            // letter is never sent on a connection that carried a
            // device's proof, nor a proof on one that carried a letter
            // (granskning 0111, fynd 2). The client sends a letter on a
            // connection of its own as well.
            let reply = self.relay.reply(&req.method, verb, &req.body, req.from);
            let reply = if verb == "nonce" {
                reply
            } else {
                reply.header("Connection", "close")
            };
            return (reply, Counted::Id);
        }
        if let Some(rest) = path.strip_prefix(KEEP_PREFIX) {
            let has_page = |name: &str| {
                package_name(&format!("/{name}"))
                    .is_some_and(|n| n == name && self.load(&n).is_some())
            };
            let reply = self
                .kept
                .reply(&req.method, rest, &req.body, req.from, has_page, &self.id);
            return (reply, Counted::Id);
        }
        // The connector for assistants (`mcp.rs`): its metadata, the page
        // for the person, registration and tokens; a call to the endpoint
        // has headers and comes through `serve_one`.
        if mcp::Mcp::is_path(path) {
            let reply = self.mcp_reply(&req.method, &req.url, &req.body, req.from);
            return (reply, Counted::Id);
        }
        if req.method != "GET" && req.method != "HEAD" {
            return (
                Reply::new(
                    405,
                    b"method not allowed\n".to_vec(),
                    "text/plain; charset=utf-8",
                )
                .header("Allow", "GET, HEAD"),
                Counted::None,
            );
        }
        let path = req.url.split('?').next().unwrap_or("/");
        let accept = req.accept.as_deref().unwrap_or("");

        if path == WELL_KNOWN_KEY_PATH {
            return match &self.key_text {
                Some(text) => (
                    Reply::new(200, text.as_bytes().to_vec(), "text/plain; charset=utf-8")
                        .header("Cache-Control", CACHE_CONTROL_PAGE)
                        .header("Cross-Origin-Resource-Policy", CORP),
                    Counted::Keys,
                ),
                None => (self.not_found(path, accept), Counted::None),
            };
        }
        if path == vy_id::WELL_KNOWN {
            return match self.id.key_file() {
                Some(text) => (
                    Reply::new(200, text.into_bytes(), "text/plain; charset=utf-8")
                        .header("Cache-Control", CACHE_CONTROL_PAGE),
                    Counted::Keys,
                ),
                None => (self.not_found(path, accept), Counted::None),
            };
        }
        if path == WELL_KNOWN_LOG_PATH {
            // Read per request: the log grows while the server runs, and
            // a client fetches it only when it decides on a key.
            return match std::fs::read(self.dir.join(LOG_FILE_NAME)) {
                Ok(bytes) if bytes.len() <= vy_manifest::MAX_LOG_BYTES => (
                    Reply::new(200, bytes, "text/plain; charset=utf-8")
                        .header("Cache-Control", "no-cache"),
                    Counted::Keys,
                ),
                _ => (self.not_found(path, accept), Counted::None),
            };
        }
        if path == WELL_KNOWN_DNS_PATH {
            if self.keys.is_empty() {
                return (self.not_found(path, accept), Counted::None);
            }
            let text = self.dns_text(&self.host_for(req));
            return (
                Reply::new(200, text.into_bytes(), "text/plain; charset=utf-8")
                    .header("Cache-Control", CACHE_CONTROL_PAGE),
                Counted::Keys,
            );
        }
        if let Some(rest) = path.strip_prefix(WELL_KNOWN_INDEX_PREFIX) {
            let Some(name) = package_name(&format!("/{rest}")) else {
                return (bad_request(), Counted::None);
            };
            let dir = match name.rfind('/') {
                Some(i) => self.dir.join(&name[..i]),
                None => self.dir.clone(),
            };
            return match std::fs::read(dir.join("index.json")) {
                Ok(body) => (
                    Reply::new(200, body, "application/json")
                        .header("Cache-Control", CACHE_CONTROL_PAGE),
                    Counted::Index,
                ),
                Err(_) => (self.not_found(path, accept), Counted::None),
            };
        }
        if let Some(hex) = path.strip_prefix(BLOB_PREFIX) {
            let Some(hash) = vy_manifest::from_hex::<32>(hex).map(Hash) else {
                return (bad_request(), Counted::None);
            };
            let blob = self.blobs.lock().unwrap().get(&hash).cloned();
            return match blob {
                Some(b) => {
                    let etag = format!("\"{}\"", hash.hex());
                    if req.if_none_match.as_deref() == Some(etag.as_str()) {
                        return (not_modified(&etag), Counted::Blob);
                    }
                    (
                        Reply::new(200, b.bytes.as_ref().clone(), &b.mime)
                            .header("ETag", &etag)
                            .header("Cache-Control", CACHE_CONTROL_BLOB)
                            .header("Cross-Origin-Resource-Policy", CORP),
                        Counted::Blob,
                    )
                }
                None => (self.not_found(path, accept), Counted::None),
            };
        }

        if let Some(rest) = path.strip_prefix(PREVIEW_PREFIX) {
            // A package's picture, or a flagship's.
            let (stem, webp) = match (rest.strip_suffix(".png"), rest.strip_suffix(".webp")) {
                (Some(stem), _) => (stem, false),
                (_, Some(stem)) => (stem, true),
                _ => return (self.not_found(path, accept), Counted::None),
            };
            let Some(name) = package_name(&format!("/{stem}")) else {
                return (bad_request(), Counted::None);
            };
            let (file, media) = match webp {
                true => (
                    self.preview_path(&name).with_extension("webp"),
                    "image/webp",
                ),
                false => (self.preview_path(&name), "image/png"),
            };
            return match std::fs::read(file) {
                Ok(body) => {
                    let etag = etag_of(&body);
                    if req.if_none_match.as_deref() == Some(etag.as_str()) {
                        return (not_modified(&etag), Counted::Preview);
                    }
                    (
                        Reply::new(200, body, media)
                            .header("ETag", &etag)
                            .header("Cache-Control", CACHE_CONTROL_PREVIEW),
                        Counted::Preview,
                    )
                }
                Err(_) => (self.not_found(path, accept), Counted::None),
            };
        }

        if let Some(rest) = path.strip_prefix(WEBB_PREFIX) {
            return self.webb(req, path, rest, accept, gzip);
        }

        let Some(name) = package_name(path) else {
            return (bad_request(), Counted::None);
        };
        let wants_vy = accepts(accept, MEDIA_MANIFEST) || accepts(accept, MEDIA_PACKAGE);
        // A package of that name is what is there, as on `/bygg`.
        let list = path == html::EXAMPLES && self.load(&name).is_none();
        let front = (path == "/" || list) && !wants_vy;
        let front = front.then(|| self.front());
        // The list has a page of its own only where the first has flagships.
        if path == "/" && front.is_some() || matches!(front, Some(Some(_))) {
            let entries = self.entries();
            let entries: Vec<Entry<'_>> = entries
                .iter()
                .map(|(name, l)| Entry {
                    name,
                    manifest: &l.manifest,
                    preview: self.preview_url(name),
                    browser: self.in_browser(name, l),
                })
                .collect();
            let (host, builds) = (self.host_for(req), self.sidor.is_shown());
            let html = match &front {
                Some(Some(_)) if path != "/" => html::examples(&host, &entries),
                Some(Some(front)) => html::front(&host, front, &entries, builds),
                _ => html::index(&host, &entries, builds),
            };
            return (
                Reply::new(200, html.into_bytes(), "text/html; charset=utf-8")
                    .header("Cache-Control", CACHE_CONTROL_PAGE)
                    .header("Content-Security-Policy", CSP_HTML)
                    .header("Vary", "Accept"),
                Counted::Html,
            );
        }
        let Some(loaded) = self.load(&name) else {
            return (self.not_found(path, accept), Counted::None);
        };
        let (kind, etag, body, media) = if accepts(accept, MEDIA_MANIFEST) {
            (
                Counted::Manifest,
                &loaded.manifest_etag,
                &loaded.manifest_bytes,
                MEDIA_MANIFEST,
            )
        } else if accepts(accept, MEDIA_PACKAGE) {
            (
                Counted::Package,
                &loaded.package_etag,
                &loaded.package_bytes,
                MEDIA_PACKAGE,
            )
        } else {
            let html = html::page(
                &loaded.manifest,
                &self.vy_address(req, path),
                &loaded.identity,
                self.preview_url(&name).as_deref(),
                self.in_browser(&name, &loaded).as_deref(),
            );
            return (
                Reply::new(200, html.into_bytes(), "text/html; charset=utf-8")
                    .header("Cache-Control", CACHE_CONTROL_PAGE)
                    .header("Content-Security-Policy", CSP_HTML)
                    .header("Vary", "Accept"),
                Counted::Html,
            );
        };
        if req.if_none_match.as_deref() == Some(etag.as_str()) {
            return (not_modified(etag).header("Vary", "Accept"), kind);
        }
        (
            Reply::new(200, body.as_ref().clone(), media)
                .header("ETag", etag)
                .header("Cache-Control", CACHE_CONTROL_PAGE)
                .header("Cross-Origin-Resource-Policy", CORP)
                .header("Vary", "Accept"),
            kind,
        )
    }

    /// `/webb/...` (docs/webb/W2.md): the viewer's files, or the viewer's
    /// page for one of the site's own packages; 404 for everything else,
    /// and for everything on a site published without the viewer.
    fn webb(
        &self,
        req: &RequestInfo,
        path: &str,
        rest: &str,
        accept: &str,
        gzip: bool,
    ) -> (Reply, Counted) {
        let Some(viewer) = &self.viewer else {
            return (self.not_found(path, accept), Counted::None);
        };
        if rest.starts_with("assets/") {
            return match viewer.asset(rest, gzip) {
                Some(reply) => (reply, Counted::Webb),
                None => (self.not_found(path, accept), Counted::None),
            };
        }
        // A page by its name, as `/<name>` names it; not a directory's
        // index, and nothing the site does not publish.
        let page = format!("/{rest}");
        let name = package_name(&page).filter(|_| !rest.is_empty() && !rest.ends_with('/'));
        let Some((name, loaded)) = name.and_then(|n| self.load(&n).map(|l| (n, l))) else {
            return (self.not_found(path, accept), Counted::None);
        };
        let address = self.vy_address(req, &page);
        match self.fit_of(&loaded) {
            Fit::Runs => (
                viewer.page(
                    &loaded.manifest,
                    &name,
                    &address,
                    self.id.paired_host(),
                    self.id.trusted(),
                ),
                Counted::Html,
            ),
            Fit::NeedsVyberWeb(why) => {
                let html = html::needs_vyberweb(
                    &loaded.manifest,
                    &address,
                    &loaded.identity,
                    self.preview_url(&name).as_deref(),
                    why,
                );
                (
                    Reply::new(200, html.into_bytes(), "text/html; charset=utf-8")
                        .header("Cache-Control", CACHE_CONTROL_PAGE)
                        .header("Content-Security-Policy", CSP_HTML),
                    Counted::Html,
                )
            }
        }
    }

    /// `/~<label>/<page>` (docs/bygg/README.md, "I webbläsaren"): a user's
    /// page, in the web view for a browser and as on its own host for what
    /// the viewer asks: the manifest, its files and the account's key.
    /// `?om` is the page's text, with where to report it.
    ///
    /// The page's program runs in the browser's own WebAssembly sandbox and
    /// is given nothing of the site's: no network, for its name is no
    /// single segment (SPEC-7.2.6), no identity (SPEC-7.2.7), and a storage
    /// of the account's own (SPEC-7.2.8).
    fn users_page(&self, req: &RequestInfo, rest: &str) -> (Reply, Counted) {
        let accept = req.accept.as_deref().unwrap_or("");
        let Some((label, page)) = rest.split_once('/') else {
            let to = format!("{}{rest}/", sidor::IN_BROWSER);
            let ok = !rest.is_empty()
                && rest
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            return match ok {
                true => (
                    Reply::new(308, Vec::new(), "text/plain; charset=utf-8")
                        .header("Location", &to)
                        .header("Cache-Control", CACHE_CONTROL_PAGE),
                    Counted::None,
                ),
                false => (self.not_found("/", accept), Counted::None),
            };
        };
        let query = req.url.split_once('?').map_or("", |(_, q)| q);
        if req.method == "POST" && query == "anmal" {
            let form = std::str::from_utf8(&req.body)
                .ok()
                .and_then(mcp::form_params);
            let why = form
                .and_then(|mut f| f.remove("varfor"))
                .unwrap_or_default();
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64);
            let reply = self.sidor.report(label, page, &why, req.from, now);
            let reply = match reply.status {
                200 => users_html(sidor::reported()),
                _ => reply,
            };
            return (reply, Counted::None);
        }
        let wants_html = !accepts(accept, MEDIA_MANIFEST) && !accepts(accept, MEDIA_PACKAGE);
        if wants_html && matches!(req.method.as_str(), "GET" | "HEAD") {
            if let Some((loaded, name)) = self.sidor.for_view(label, page) {
                let href = format!("~{label}/{page}?om");
                let addresses = self.sidor.addresses(label, page);
                let vy = addresses.iter().find(|a| a.starts_with("vy://"));
                let host = self.host_name.lock().unwrap().clone();
                let fit = webb::fit_here(&loaded.manifest, loaded.fit, &host);
                let viewer = self.viewer.as_ref().filter(|_| query != "om");
                let why = match (viewer, fit) {
                    (Some(viewer), Fit::Runs) => {
                        let vy = vy.map(String::as_str);
                        let reply = viewer.users_page(&loaded.manifest, &href, vy, &name);
                        return (reply, Counted::Html);
                    }
                    (_, Fit::NeedsVyberWeb(why)) => Some(why),
                    (_, Fit::Runs) => None,
                };
                let page = self.sidor.text_page(label, page, &loaded, &name, why);
                return (users_html(page), Counted::Html);
            }
        }
        let host = sidor::ZoneHost::User(label.to_string());
        self.sidor.serve_host(
            host,
            &format!("{}{label}", sidor::IN_BROWSER),
            &req.method,
            &format!("/{page}"),
            accept,
            req.if_none_match.as_deref(),
        )
    }

    /// The address of the web view for package `name`, when the site has
    /// the viewer and the viewer runs the page.
    fn in_browser(&self, name: &str, loaded: &Loaded) -> Option<String> {
        (self.viewer.is_some() && self.fit_of(loaded) == Fit::Runs)
            .then(|| format!("{WEBB_PREFIX}{name}"))
    }

    /// Whether the web view runs a loaded page on this site: what
    /// [`webb::fit`] found when it was read, and its `net` held to the
    /// site's own origin, as the site is reached (W4, stage B,
    /// [`webb::fit_here`]).
    fn fit_of(&self, loaded: &Loaded) -> Fit {
        webb::fit_here(
            &loaded.manifest,
            loaded.fit,
            &self.host_name.lock().unwrap(),
        )
    }

    fn vy_address(&self, req: &RequestInfo, path: &str) -> String {
        format!("vy://{}{path}", self.host_for(req))
    }

    fn not_found(&self, path: &str, accept: &str) -> Reply {
        if accepts(accept, "text/html") {
            Reply::new(
                404,
                html::not_found(path).into_bytes(),
                "text/html; charset=utf-8",
            )
            .header("Content-Security-Policy", CSP_HTML)
        } else {
            Reply::new(404, b"not found\n".to_vec(), "text/plain; charset=utf-8")
        }
    }
}

/// True for the loopback names a client exempts from TLS (SPEC-7.1.3)
/// and DNS (SPEC-7.4.5), with or without a port: `localhost`,
/// `127.0.0.1`, `[::1]`.
pub fn is_loopback_host(host: &str) -> bool {
    matches!(
        hostname_of(host).to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "[::1]"
    )
}

/// The host name without its port: `exempel.se:8443` is `exempel.se`,
/// `[::1]:8080` is `[::1]`.
fn hostname_of(host: &str) -> &str {
    if host.starts_with('[') {
        host.find(']').map_or(host, |i| &host[..=i])
    } else {
        host.split(':').next().unwrap_or(host)
    }
}

fn bad_request() -> Reply {
    Reply::new(400, b"bad request\n".to_vec(), "text/plain; charset=utf-8")
}

/// An HTML page about a user's page: as every page without a script, and it
/// may send its one form to this site.
fn users_html(body: String) -> Reply {
    let csp = CSP_HTML.replace("form-action 'none'", "form-action 'self'");
    Reply::new(200, body.into_bytes(), "text/html; charset=utf-8")
        .header("Cache-Control", CACHE_CONTROL_PAGE)
        .header("Content-Security-Policy", &csp)
        .header("Referrer-Policy", "no-referrer")
        .header("Vary", "Accept")
}

fn not_modified(etag: &str) -> Reply {
    Reply {
        status: 304,
        headers: vec![("ETag".into(), etag.into())],
        body: Vec::new(),
    }
}

/// True when the `Accept` media range list names `media` exactly, with a
/// quality above zero: `type;q=0` means "not acceptable" (RFC 9110 §12.4.2),
/// so a client that lists a type only to refuse it is not served it.
pub fn accepts(accept: &str, media: &str) -> bool {
    accept.split(',').any(|range| {
        let mut parts = range.split(';');
        let named = parts
            .next()
            .unwrap_or("")
            .trim()
            .eq_ignore_ascii_case(media);
        let refused = parts.any(|p| {
            let p = p.trim();
            p.len() > 2
                && p[..2].eq_ignore_ascii_case("q=")
                && p[2..]
                    .trim()
                    .parse::<f32>()
                    .map(|q| q <= 0.0)
                    .unwrap_or(false)
        });
        named && !refused
    })
}

/// A running server.
pub struct Handle {
    server: Arc<tiny_http::Server>,
    site: Arc<Site>,
    port: u16,
    workers: Vec<JoinHandle<()>>,
}

impl Handle {
    /// The bound port.
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The site, for its statistics.
    pub fn site(&self) -> &Site {
        &self.site
    }

    /// Request counts so far.
    pub fn stats(&self) -> StatsSnapshot {
        self.site.stats.snapshot()
    }

    /// Stop taking connections and join the workers.
    pub fn stop(mut self) {
        self.shutdown();
    }

    fn shutdown(&mut self) {
        // `unblock` wakes one blocked `recv`; once per worker.
        for _ in 0..self.workers.len() {
            self.server.unblock();
        }
        for w in self.workers.drain(..) {
            let _ = w.join();
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Start serving `config` on [`WORKERS`] threads. Each request is logged
/// to stderr as one line when `log` is true.
pub fn start(config: Config, log: bool) -> Result<Handle, Error> {
    let site = Arc::new(Site::open(&config)?);
    let server = tiny_http::Server::http(format!("{}:{}", config.bind, config.port))
        .map_err(|e| Error::Bind(e.to_string()))?;
    let port = server
        .server_addr()
        .to_ip()
        .map(|a| a.port())
        .unwrap_or(config.port);
    site.set_host_name(
        config
            .host_name
            .clone()
            .unwrap_or_else(|| format!("localhost:{port}")),
    );
    if let Some(dir) = &config.id_dir {
        // A directory that cannot be an ID service's (its key gone and
        // the accounts there, another service's, not to be written) does
        // not take the pages and the rooms down with it: the site is
        // served, says why it is no ID service, and answers 404 there.
        match site.open_id(dir) {
            Ok(_) if site.id.trusted().is_some() => {
                let host = site.id.trusted().unwrap_or_default();
                if log {
                    if config.id_fleeting {
                        eprintln!("id: the site takes the accounts of {host}; its pages keep nothing for them here (on Railway: with a volume they do)");
                    } else {
                        eprintln!(
                            "id: the site takes the accounts of {host}, and keeps what its pages keep for them in {}",
                            dir.display()
                        );
                    }
                }
            }
            Ok((accounts, dropped)) if log => eprintln!(
                "id: {accounts} account(s) in {}{}",
                dir.display(),
                if dropped == 0 {
                    String::new()
                } else {
                    format!("; {dropped} line(s) that could not be read were left out")
                }
            ),
            Ok(_) => {}
            Err(e) => eprintln!("id: NOT an ID service: {e}"),
        }
    } else if let Some(t) = &config.id_trust {
        eprintln!(
            "id: the accounts of {} are NOT taken: there is no directory to keep anything for them in (on Railway: a volume)",
            t.host
        );
    }
    // Users' pages in a browser need the viewer, and the site's own accounts.
    let shown = config.sidor_in_browser && site.viewer.is_some() && site.id.issuer().is_some();
    let zone = config.sidor_zone.clone().or_else(|| {
        let host = site.host_name.lock().unwrap().clone();
        let name = host.split(':').next().unwrap_or(&host);
        shown.then(|| format!("sidor.{}", name.strip_prefix("www.").unwrap_or(name)))
    });
    if let Some(zone) = &zone {
        // Beside the ID service's directory when not given: on Railway
        // /data/sidor, on the volume.
        let dir = config.sidor_dir.clone().or_else(|| {
            config
                .id_dir
                .as_ref()
                .and_then(|d| d.parent())
                .map(|p| p.join("sidor"))
        });
        let max = config.sidor_max_bytes.unwrap_or(sidor::DEFAULT_MAX_BYTES);
        let opened = dir.map(|d| {
            let o = site.open_sidor(&d, zone, &config.sidor_blocked, &config.sidor_removed, max);
            (o, d)
        });
        if shown && matches!(opened, Some((Ok(_), _))) {
            let host = site.host_name.lock().unwrap().clone();
            let scheme = if is_loopback_host(&host) {
                "http"
            } else {
                "https"
            };
            let names_only = config.sidor_zone.is_none();
            site.sidor.show_at(format!("{scheme}://{host}"), names_only);
        }
        if matches!(opened, Some((Ok(_), _))) {
            site.sidor.set_owners(&config.sidor_owners);
            // Whoever makes the account sees the register then.
            for name in &config.sidor_owners {
                if !site.id.has(name) {
                    eprintln!("VY_SIDOR_OWNERS: there is no account {name:?} here, and whoever makes one of that name sees /alla: take it away, or make it now");
                }
            }
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
            site.notes_own(now.map_or(0, |d| d.as_millis() as u64));
        }
        match opened {
            Some((Ok(accounts), dir)) if log => {
                let place = match (&config.sidor_zone, shown) {
                    (Some(zone), false) => format!("under *.{zone}"),
                    (Some(zone), true) => format!("under *.{zone} and at /~<name>/"),
                    (None, _) => "at /~<name>/, in a browser".to_string(),
                };
                eprintln!(
                    "sidor: users' pages {place}, kept in {}: {accounts} account(s)",
                    dir.display()
                );
                if let (Some((_, line)), true) = (site.sidor_dns(), config.sidor_zone.is_some()) {
                    eprintln!("sidor: the zone's TXT record (SPEC-7.4.9): {line}");
                }
            }
            Some((Ok(_), _)) => {}
            Some((Err(e), _)) => eprintln!("sidor: NO users' pages: {e}"),
            None => eprintln!("sidor: NO users' pages: no directory to keep them in"),
        }
    }
    if let Some(url) = &config.bygg_url {
        match site.open_bygg(url) {
            Ok(()) if log => {
                eprintln!("bygg: pages are built on the site by the build service at {url}")
            }
            Ok(()) => {}
            Err(e) => eprintln!("bygg: NO builds on the site: {e}"),
        }
        // Neither the address nor the key is said.
        if let Some((url, key)) = &config.smedja {
            match site.open_smedja(url, key.clone()) {
                Ok(()) if log => {
                    eprintln!("smedja: assistants forge figures and places from recipes")
                }
                Ok(()) => {}
                Err(e) => eprintln!("smedja: NO smithy: {e}"),
            }
        }
        // The connector for assistants is on with builds (steg 3).
        if site.bygg.on() {
            match site.open_mcp() {
                Ok(()) if log => eprintln!(
                    "mcp: assistants connect at {}{}",
                    site.mcp_issuer().unwrap_or_default(),
                    mcp::MCP_PATH
                ),
                Ok(()) => {}
                Err(e) => eprintln!("mcp: NO connector for assistants: {e}"),
            }
        }
    }
    let behind_proxy = config.behind_proxy;
    let server = Arc::new(server);
    let workers = (0..WORKERS)
        .map(|_| {
            let server = Arc::clone(&server);
            let site = Arc::clone(&site);
            std::thread::spawn(move || {
                while let Ok(request) = server.recv() {
                    serve_one(&site, request, log, behind_proxy);
                }
            })
        })
        .collect();
    Ok(Handle {
        server,
        site,
        port,
        workers,
    })
}

/// The longest body `tiny_http` has read whole, on the connection's own
/// thread, before it hands a request to a worker.
const READ_AHEAD: usize = 1024;

fn serve_one(site: &Arc<Site>, mut request: tiny_http::Request, log: bool, behind_proxy: bool) {
    // The connector for assistants (`mcp.rs`) reads headers, and a call's
    // body is megabytes and may wait for a build: answered apart, and on a
    // user's host it is nothing.
    if mcp::Mcp::is_path(request.url().split('?').next().unwrap_or(""))
        && site
            .sidor
            .zone_host(asked_host(&request, behind_proxy).as_deref())
            .is_none()
    {
        mcp_request(site, request, log, behind_proxy);
        return;
    }
    // A build on the site (`bygg.rs`) takes `Authorization`, and its files
    // are megabytes, read apart; on a user's host it is nothing.
    if request.url().starts_with(bygg::BYGG_PREFIX)
        && site
            .sidor
            .zone_host(asked_host(&request, behind_proxy).as_deref())
            .is_none()
    {
        bygg_request(site, request, log);
        return;
    }
    // An upload of a user's page (`sidor.rs`) has a body of megabytes: it
    // is read apart, on a thread of its own, after its key is tried.
    if request.method() == &tiny_http::Method::Post
        && request.url().starts_with(sidor::UPLOAD_PREFIX)
    {
        upload(site, request, log, behind_proxy);
        return;
    }
    // Only a request for a room or to the ID service has a body anyone
    // reads, and a worker never waits for one: it takes a body that is
    // already in memory and refuses every other without reading it. Such
    // a request is the last on its connection (vendor/tiny_http/VY.md),
    // so what is left unread is taken for nothing.
    // `a_room_body_is_one_that_was_read_ahead` holds the limit under what
    // is read ahead.
    // (What a page keeps for an account is asked for as the ID service
    // is, with as small a body.)
    // So is everything to Brev's relay (docs/brev/README.md): an envelope
    // that does not fit is refused unread, and the page says so.
    let to_id = request.method() == &tiny_http::Method::Post
        && (request.url().starts_with(vy_id::PREFIX)
            || request.url().starts_with(KEEP_PREFIX)
            || request.url().starts_with(BREV_PREFIX)
            || request.url().starts_with(sidor::IN_BROWSER)
            || request.url().starts_with(sidor::SIDOR_PREFIX));
    let most = if to_id {
        // A passkey's answer is larger than what else the service is asked.
        let verb = request.url().strip_prefix(vy_id::PREFIX).unwrap_or("");
        vy_id::service::max_body(verb)
    } else if request.url().ends_with("/who") {
        rooms::WHO_BODY
    } else {
        site.max_body()
    };
    let room = to_id
        || request.method() == &tiny_http::Method::Post
            && request.url().starts_with(rooms::ROOM_PREFIX);
    let upgrade = request.headers().iter().any(|h| {
        h.field.equiv("Connection") && h.value.as_str().to_ascii_lowercase().contains("upgrade")
    });
    let mut unread = None;
    if room && request.last_on_connection() {
        unread = Some(match request.body_length() {
            // The whole connection, handed over: a room has none to give.
            _ if upgrade => 400,
            // Chunked: of no stated length.
            None => 411,
            Some(n) if n > most.min(READ_AHEAD) => 413,
            // Sent only after a go-ahead (`Expect: 100-continue`).
            Some(_) => 417,
        });
    }
    let mut body = Vec::new();
    if room && unread.is_none() {
        use std::io::Read;
        // In memory already. The cap is for the day that is not so:
        // nothing is ever read from a connection without one.
        let _ = request
            .as_reader()
            .take(READ_AHEAD as u64 + 1)
            .read_to_end(&mut body);
    }
    let header = |name: &'static str| -> Option<String> {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.to_string())
    };
    // The proxy's word on who asks is the one `X-Real-IP` there is. A
    // request with two has one that somebody else wrote, before the
    // proxy's or after it: neither is believed, and the asker shares the
    // limit of those without an address (`asker`).
    let from = asker(&request, behind_proxy);
    let info = RequestInfo {
        method: request.method().as_str().to_string(),
        url: request.url().to_string(),
        accept: header("Accept"),
        if_none_match: header("If-None-Match"),
        host: asked_host(&request, behind_proxy),
        body,
        // Behind a proxy the connection is the proxy's: the asker's
        // address is the one the proxy wrote (`Config::behind_proxy`).
        from,
    };
    let reply = match unread {
        Some(status) => site.refuse_unread(status),
        None => site.reply_encoded(&info, header("Accept-Encoding").as_deref()),
    };
    // A player asks many times a second: an answered question is counted
    // (the room's status page shows how many), not written.
    if log && !(room && !to_id && reply.status == 200) {
        eprintln!(
            "{} {} {} {}",
            info.method,
            // Without the query: which site somebody logs in to, a code, an
            // assistant's request (granskning 0206, fynd 13).
            info.url.split('?').next().unwrap_or_default(),
            reply.status,
            reply.body.len()
        );
    }
    respond(request, reply);
}

/// Send `reply` as the answer to `request`.
fn respond(mut request: tiny_http::Request, reply: Reply) {
    // A reply that ends its connection (Brev's relay): tiny_http takes
    // no `Connection` header from a handler, and is told instead.
    if reply
        .get("Connection")
        .is_some_and(|v| v.eq_ignore_ascii_case("close"))
    {
        request.end_connection();
    }
    let long = reply.body.len();
    let mut response = tiny_http::Response::from_data(reply.body)
        .with_status_code(tiny_http::StatusCode(reply.status));
    for (name, value) in &reply.headers {
        if let Ok(h) = tiny_http::Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            response = response.with_header(h);
        }
    }
    let send = move || drop(request.respond(response));
    if long <= SENT_APART_BYTES {
        return send();
    }
    let Some(place) = Place::take(long) else {
        return send();
    };
    // With no thread to be had the visitor gets no answer; the worker, and
    // all the others, go on.
    let sent = std::thread::Builder::new().spawn(move || {
        let _place = place;
        send();
    });
    if let Err(e) = sent {
        eprintln!("vy-serve: no thread to send {long} bytes on: {e}");
    }
}

/// A body on its way on a thread of its own: how many there are and how
/// many bytes, given back when the thread ends, however it does.
struct Place(usize);

static SENDS: Mutex<(usize, usize)> = Mutex::new((0, 0));

impl Place {
    fn take(bytes: usize) -> Option<Self> {
        let mut sends = SENDS.lock().unwrap_or_else(|e| e.into_inner());
        let (many, all) = (sends.0 + 1, sends.1 + bytes);
        if many > SENDS_AT_ONCE || all > SENT_AT_ONCE_BYTES {
            return None;
        }
        *sends = (many, all);
        Some(Place(bytes))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let mut sends = SENDS.lock().unwrap_or_else(|e| e.into_inner());
        *sends = (sends.0 - 1, sends.1 - self.0);
    }
}

/// `POST /_vy/sidor/upload/<page>`: refused unread when it cannot be one
/// (on a user's host, no stated length, too long, a connection handed
/// over, too many heads on their way, from its address or in all); else
/// read and answered on a thread of its own, so that a slow upload never
/// holds one of the [`WORKERS`]. The head of the body (the version and the
/// two keys) must come within [`sidor::HEAD_TIMEOUT_MS`] and is tried
/// before one of the [`sidor::UPLOADS_AT_ONCE`] is taken and the package
/// is read: a connection without a key holds no upload's place
/// (granskning 0147, fynd 4).
fn upload(site: &Arc<Site>, request: tiny_http::Request, log: bool, behind_proxy: bool) {
    let header = |name: &'static str| -> Option<String> {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.to_string())
    };
    let host = asked_host(&request, behind_proxy);
    let from = asker(&request, behind_proxy);
    let upgrade = header("Connection").is_some_and(|v| v.to_ascii_lowercase().contains("upgrade"));
    // Nowhere on a user's host, and not at all without users' pages.
    let refused = if site.sidor.zone().is_none() || site.sidor.zone_host(host.as_deref()).is_some()
    {
        Some(sidor_text(404, "not found"))
    } else if upgrade {
        Some(sidor_text(400, "an upload is no upgrade"))
    } else {
        match request.body_length() {
            None => Some(sidor_text(411, "an upload states its length")),
            Some(n) if n > sidor::MAX_UPLOAD_BODY => Some(sidor_text(
                413,
                &format!("a package is at most {} MiB", sidor::MAX_PACKAGE >> 20),
            )),
            Some(n) if n < sidor::UPLOAD_HEAD => Some(sidor_text(400, "malformed")),
            Some(_) => None,
        }
    };
    let url = request.url().to_string();
    let finish = move |mut request: tiny_http::Request, reply: Reply| {
        if log {
            eprintln!("POST {url} {} {}", reply.status, reply.body.len());
        }
        // What is left unread is never read: the connection ends here.
        request.end_connection();
        respond(request, reply);
    };
    if let Some(reply) = refused {
        finish(request, reply);
        return;
    }
    let busy = || sidor_text(503, "too many uploads at once: try again shortly");
    // Tried here, so that a full server spawns nothing, and taken on the
    // thread that reads, which holds it until the head has come.
    if site.sidor.head_begins(from).is_none() {
        finish(request, busy());
        return;
    }
    let site = Arc::clone(site);
    std::thread::spawn(move || {
        let mut request = request;
        let page = request
            .url()
            .split('?')
            .next()
            .unwrap_or("")
            .strip_prefix(sidor::UPLOAD_PREFIX)
            .unwrap_or("")
            .to_string();
        let length = request.body_length().unwrap_or(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let head = {
            let Some(_head) = site.sidor.head_begins(from) else {
                finish(request, busy());
                return;
            };
            match read_head(&mut request, site.sidor.head_timeout()) {
                Some(head) => head,
                None => {
                    finish(
                        request,
                        sidor_text(408, "the head of the upload did not come in time"),
                    );
                    return;
                }
            }
        };
        let begun = match site.sidor.upload_begin(&page, length, &head, now) {
            Ok(b) => b,
            Err(no) => {
                finish(request, no);
                return;
            }
        };
        let Some(_slot) = site.sidor.upload_begins() else {
            drop(begun);
            finish(request, busy());
            return;
        };
        let _ = request.set_read_timeout(Some(std::time::Duration::from_millis(
            sidor::BODY_READ_TIMEOUT_MS,
        )));
        let reply = site.sidor.upload_finish(begun, request.as_reader(), now);
        finish(request, reply);
    });
}

/// `/_vy/bygg/…` (`bygg.rs`). A build's files are read on a thread of its
/// own, once the publishing key and the account's turn are tried, so that
/// a slow sender never holds one of the [`WORKERS`]; every other request
/// has a body only when the library read it ahead. Nothing of
/// `Authorization` or a body is logged.
fn bygg_request(site: &Arc<Site>, mut request: tiny_http::Request, log: bool) {
    use std::io::Read;
    let header = |request: &tiny_http::Request, name: &'static str| -> Option<String> {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.to_string())
    };
    let method = request.method().as_str().to_string();
    let path = request.url().split('?').next().unwrap_or("").to_string();
    let rest = path
        .strip_prefix(bygg::BYGG_PREFIX)
        .unwrap_or("")
        .to_string();
    let authorization = header(&request, "Authorization");
    let upgrade =
        header(&request, "Connection").is_some_and(|v| v.to_ascii_lowercase().contains("upgrade"));
    let finish = {
        let (method, path) = (method.clone(), path.clone());
        move |mut request: tiny_http::Request, reply: Reply| {
            if log {
                eprintln!("{method} {path} {} {}", reply.status, reply.body.len());
            }
            if request.last_on_connection() {
                request.end_connection();
            }
            respond(request, reply);
        }
    };
    if !site.bygg.on() {
        return finish(request, sidor_text(404, "not found"));
    }
    if method == "POST" && rest == "build" {
        let length = match request.body_length() {
            _ if upgrade => return finish(request, sidor_text(400, "a build is no upgrade")),
            None => return finish(request, sidor_text(411, "a build states its length")),
            Some(n) if n > vy_bygg::wire::MAX_REQUEST_BYTES => {
                return finish(
                    request,
                    sidor_text(
                        413,
                        &format!(
                            "a build's files are at most {} MiB",
                            vy_bygg::wire::MAX_REQUEST_BYTES >> 20
                        ),
                    ),
                )
            }
            Some(n) => n,
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        // The key and the account's turn, before a byte of the files.
        let who = match site.sidor.who_by_bearer(authorization.as_deref(), now) {
            Ok(w) => w,
            Err(no) => return finish(request, no),
        };
        // The account's one turn, held until its build is queued or refused.
        let turn = match site.bygg.take_turn(&who, length, now) {
            Ok(t) => t,
            Err(no) => return finish(request, no),
        };
        let busy = || {
            sidor_text(
                503,
                "too many builds are being sent at once: try again shortly",
            )
        };
        if site.bygg.reader_begins().is_none() {
            return finish(request, busy());
        }
        let site = Arc::clone(site);
        std::thread::spawn(move || {
            let Some(_reader) = site.bygg.reader_begins() else {
                return finish(request, busy());
            };
            let started = std::time::Instant::now();
            let _ = request.set_read_timeout(Some(std::time::Duration::from_millis(
                bygg::BODY_READ_TIMEOUT_MS,
            )));
            let mut body = Vec::with_capacity(length.min(1 << 20));
            let mut chunk = vec![0u8; 64 * 1024];
            while body.len() < length {
                if started.elapsed().as_millis() as u64 > bygg::BODY_DEADLINE_MS {
                    return finish(
                        request,
                        sidor_text(408, "the files took too long to arrive"),
                    );
                }
                let want = (length - body.len()).min(chunk.len());
                match request.as_reader().read(&mut chunk[..want]) {
                    Ok(0) | Err(_) => {
                        return finish(request, sidor_text(400, "the body was cut short"))
                    }
                    Ok(n) => body.extend_from_slice(&chunk[..n]),
                }
            }
            let reply = site.bygg_submit(&who, turn, &body, now);
            finish(request, reply);
        });
        return;
    }
    // Every other body is small, and was read ahead or is refused unread.
    let mut body = Vec::new();
    if method == "POST" {
        if request.last_on_connection() {
            let status = match request.body_length() {
                _ if upgrade => 400,
                None => 411,
                Some(n) if n > READ_AHEAD => 413,
                Some(_) => 417,
            };
            return finish(request, site.refuse_unread(status));
        }
        let _ = request
            .as_reader()
            .take(READ_AHEAD as u64 + 1)
            .read_to_end(&mut body);
    }
    let reply = site.bygg_reply(&method, &rest, authorization.as_deref(), &body);
    finish(request, reply);
}

/// The connector's paths (`mcp.rs`). A call to the endpoint is tried on
/// its `Origin` and its token before a byte of its body is read, and is
/// read and answered on a thread of its own, for it may wait minutes for a
/// build; one of the account's [`mcp::CALLS_PER_ACCOUNT`] calls. Every
/// other body is a registration's or a token request's, at most
/// [`mcp::MAX_FORM_BODY`]: read ahead, or read apart, one of
/// [`mcp::READERS_AT_ONCE`]. Nothing of a header, a query or a body is
/// logged.
fn mcp_request(site: &Arc<Site>, request: tiny_http::Request, log: bool, behind_proxy: bool) {
    use std::io::Read;
    let header = |request: &tiny_http::Request, name: &'static str| -> Option<String> {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.to_string())
    };
    let method = request.method().as_str().to_string();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    let from = asker(&request, behind_proxy);
    let upgrade =
        header(&request, "Connection").is_some_and(|v| v.to_ascii_lowercase().contains("upgrade"));
    // `unread`: a body was sent and not read, and never will be; the
    // connection ends with the answer.
    let finish = {
        let (method, path) = (method.clone(), path.clone());
        move |mut request: tiny_http::Request, reply: Reply, unread: bool| {
            if log {
                eprintln!("{method} {path} {} {}", reply.status, reply.body.len());
            }
            if unread || request.last_on_connection() {
                request.end_connection();
            }
            respond(request, reply);
        }
    };
    let posted = method == "POST";
    if !site.mcp_on() {
        return finish(request, sidor_text(404, "not found"), posted);
    }
    let length = request.body_length();
    let most = if path == mcp::MCP_PATH && method == "POST" {
        mcp::MAX_CALL_BODY
    } else {
        mcp::MAX_FORM_BODY
    };
    let length = if method == "POST" {
        match length {
            _ if upgrade => return finish(request, sidor_text(400, "no upgrade here"), true),
            None => return finish(request, sidor_text(411, "a body states its length"), true),
            Some(n) if n > most => {
                return finish(
                    request,
                    sidor_text(413, &format!("a body here is at most {most} bytes")),
                    true,
                )
            }
            Some(n) => n,
        }
    } else {
        0
    };
    let read = |request: &mut tiny_http::Request, length: usize| -> Result<Vec<u8>, Reply> {
        let started = std::time::Instant::now();
        let _ = request.set_read_timeout(Some(std::time::Duration::from_millis(
            bygg::BODY_READ_TIMEOUT_MS,
        )));
        let mut body = Vec::with_capacity(length.min(1 << 20));
        let mut chunk = vec![0u8; 64 * 1024];
        while body.len() < length {
            if started.elapsed().as_millis() as u64 > bygg::BODY_DEADLINE_MS {
                return Err(sidor_text(408, "the body took too long to arrive"));
            }
            let want = (length - body.len()).min(chunk.len());
            match request.as_reader().read(&mut chunk[..want]) {
                Ok(0) | Err(_) => return Err(sidor_text(400, "the body was cut short")),
                Ok(n) => body.extend_from_slice(&chunk[..n]),
            }
        }
        Ok(body)
    };
    if path != mcp::MCP_PATH || method != "POST" {
        // In memory already, which a body the library did not read whole
        // is not (it is then the last on its connection): no worker waits
        // for it.
        if length == 0 || (length <= READ_AHEAD && !request.last_on_connection()) {
            let mut request = request;
            let mut body = Vec::new();
            let _ = request
                .as_reader()
                .take(READ_AHEAD as u64 + 1)
                .read_to_end(&mut body);
            let reply = site.mcp_reply(&method, &url, &body, from);
            return finish(request, reply, false);
        }
        let busy = || {
            sidor_text(
                503,
                "too many bodies are being sent at once: try again shortly",
            )
        };
        if site.mcp.reader_begins().is_none() {
            return finish(request, busy(), true);
        }
        let site = Arc::clone(site);
        std::thread::spawn(move || {
            let Some(_reader) = site.mcp.reader_begins() else {
                return finish(request, busy(), true);
            };
            let mut request = request;
            let (reply, unread) = match read(&mut request, length) {
                Ok(body) => (site.mcp_reply(&method, &url, &body, from), false),
                Err(no) => (no, true),
            };
            finish(request, reply, unread);
        });
        return;
    }
    let headers = mcp::Headers {
        authorization: header(&request, "Authorization"),
        protocol_version: header(&request, "MCP-Protocol-Version"),
        method: header(&request, "Mcp-Method"),
        name: header(&request, "Mcp-Name"),
        origin: header(&request, "Origin"),
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64);
    // Who, and the account's turn, before a byte of the body.
    let who = match site.mcp_who(&headers, now) {
        Ok(w) => w,
        Err(no) => return finish(request, no, true),
    };
    if let Err(no) = site.mcp_call_begins(&who, length) {
        return finish(request, no, true);
    }
    let site = Arc::clone(site);
    std::thread::spawn(move || {
        let _call = match site.mcp_call_begins(&who, length) {
            Ok(c) => c,
            Err(no) => return finish(request, no, true),
        };
        let mut request = request;
        let (reply, unread) = match read(&mut request, length) {
            Ok(body) => {
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64);
                (site.rpc(&who, &headers, &body, now), false)
            }
            Err(no) => (no, true),
        };
        finish(request, reply, unread);
    });
}

/// The head of an upload's body, all of it within `limit` from now: before
/// each read the connection may wait only what is left of it, so that a
/// client that sends a byte now and then is cut off on time too
/// (granskning 0147, fynd 4). `None` when it does not come whole in time,
/// or when the limit cannot be set (HTTPS in the library, which vy-serve
/// does not use).
fn read_head(
    request: &mut tiny_http::Request,
    limit: std::time::Duration,
) -> Option<[u8; sidor::UPLOAD_HEAD]> {
    let deadline = std::time::Instant::now() + limit;
    let mut head = [0u8; sidor::UPLOAD_HEAD];
    let mut filled = 0;
    while filled < head.len() {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return None;
        }
        // A limit that cannot be set is no limit: refused, not waited for.
        request.set_read_timeout(Some(left)).ok()?;
        match request.as_reader().read(&mut head[filled..]) {
            Ok(0) | Err(_) => return None,
            Ok(n) => filled += n,
        }
    }
    Some(head)
}

/// The host a request asked for: `Host`, or behind a proxy that writes it
/// the proxy's `X-Forwarded-Host` (granskning 0147, fynd 11).
fn asked_host(request: &tiny_http::Request, behind_proxy: bool) -> Option<String> {
    let header = |name: &'static str| -> Option<String> {
        request
            .headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.to_string())
    };
    if behind_proxy {
        header("X-Forwarded-Host").or_else(|| header("Host"))
    } else {
        header("Host")
    }
}

/// The asker's address: behind a proxy the one `X-Real-IP` the proxy
/// wrote (two of them, and neither is believed), else the connection's.
fn asker(request: &tiny_http::Request, behind_proxy: bool) -> Option<std::net::IpAddr> {
    if !behind_proxy {
        return request.remote_addr().map(|a| a.ip());
    }
    let mut said = request
        .headers()
        .iter()
        .filter(|h| h.field.equiv("X-Real-IP"));
    match (said.next(), said.next()) {
        (Some(one), None) => one.value.as_str().trim().parse().ok(),
        _ => None,
    }
}

fn sidor_text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

#[cfg(test)]
mod brev_tests;
#[cfg(test)]
mod connect_tests;
#[cfg(test)]
mod keep_tests;
#[cfg(test)]
mod mcp_tests;
#[cfg(test)]
mod review_0083;
#[cfg(test)]
mod review_0109;
#[cfg(test)]
mod review_0111;
#[cfg(test)]
mod review_0113;
#[cfg(test)]
mod review_0118;
#[cfg(test)]
mod review_0119;
#[cfg(test)]
mod room_tests;
#[cfg(test)]
mod sidor_tests;
#[cfg(test)]
mod webb_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use vy_manifest::{Draft, ResourceInput, SigningKey};

    const SEED: [u8; 32] = [
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c,
        0xc4, 0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae,
        0x7f, 0x60,
    ];

    fn module() -> Vec<u8> {
        wat::parse_str(
            r#"(module (memory (export "memory") 2)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        )
        .unwrap()
    }

    fn png() -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        b.extend_from_slice(&13u32.to_be_bytes());
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&8u32.to_be_bytes());
        b.extend_from_slice(&4u32.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
        b
    }

    /// A directory with `hello.vyp`, `docs/intro.vyp`, `docs/index.json`,
    /// a preview for `hello` only, and a key file.
    pub(crate) fn site_dir() -> (PathBuf, Package, SigningKey) {
        // The clock alone is not enough: on Windows two tests that start
        // together can read the same time, share a directory and read each
        // other's half-written key file ("no keys in file"). The counter
        // makes every directory of this process its own.
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "vy-serve-test-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("docs")).unwrap();
        let key = SigningKey::from_seed(&SEED);
        let draft =
            Draft::from_json(include_str!("../../../conformance/manifests/hello.json")).unwrap();
        let res = vec![ResourceInput {
            mime: "image/png".into(),
            bytes: png(),
            size_hint: None,
        }];
        let package = vy_publish::build(&draft, module(), res, &key).unwrap();
        std::fs::write(dir.join("hello.vyp"), package.pack().unwrap()).unwrap();
        std::fs::write(dir.join("docs/intro.vyp"), package.pack().unwrap()).unwrap();
        std::fs::write(dir.join("docs/index.json"), b"{\"pages\":[\"intro\"]}").unwrap();
        std::fs::write(dir.join("docs/notes.txt"), b"not a package").unwrap();
        std::fs::create_dir_all(dir.join(PREVIEW_DIR)).unwrap();
        std::fs::write(dir.join(PREVIEW_DIR).join("hello.png"), png()).unwrap();
        std::fs::write(
            dir.join("dev.key.pub"),
            vy_manifest::key_file(&[key.public()]),
        )
        .unwrap();
        (dir, package, key)
    }

    pub(crate) fn get(site: &Site, url: &str, accept: &str) -> Reply {
        site.reply(&RequestInfo {
            method: "GET".into(),
            url: url.into(),
            accept: Some(accept.into()),
            if_none_match: None,
            host: None,
            body: Vec::new(),
            from: None,
        })
    }

    /// The tests' site: with a key file and a host name, and with Brev's
    /// relay on, as a site that is an ID service has it once it is turned
    /// on (`brev_tests::brev_relay_is_off_unless_it_is_turned_on`).
    pub(crate) fn config(dir: &Path) -> Config {
        Config {
            public_key_file: Some(dir.join("dev.key.pub")),
            host_name: Some("vy.example".into()),
            brev_relay: true,
            ..Config::local(dir)
        }
    }

    /// SPEC-7.2.1: Accept chooses between the bare manifest and the whole
    /// package; both carry ETag and max-age (SPEC-7.3.2).
    #[test]
    fn negotiates_manifest_or_package() {
        let (dir, package, _) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        assert_eq!(site.packages(), ["docs/intro", "hello"]);
        let both = "application/vy-package+zstd, application/vy-manifest+cbor";
        let r = get(&site, "/hello", both);
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some(MEDIA_MANIFEST));
        assert_eq!(r.get("cache-control"), Some(CACHE_CONTROL_PAGE));
        assert_eq!(r.body, package.manifest.encode().unwrap());
        let etag = r.get("etag").unwrap().to_string();
        assert_eq!(etag, etag_of(&r.body));

        let p = get(&site, "/hello?x=1", MEDIA_PACKAGE);
        assert_eq!(p.get("content-type"), Some(MEDIA_PACKAGE));
        assert_eq!(Package::unpack(&p.body).unwrap(), package);
        assert_ne!(p.get("etag"), Some(etag.as_str()));
        // A quality of zero refuses the type (RFC 9110 §12.4.2): the
        // manifest is listed but not wanted, so the package is served.
        let q0 = format!("{MEDIA_MANIFEST};q=0, {MEDIA_PACKAGE};q=1");
        assert_eq!(
            get(&site, "/hello", &q0).get("content-type"),
            Some(MEDIA_PACKAGE)
        );
        assert!(accepts(" Text/HTML ; q=0.8 ,*/*", "text/html"));
        assert!(!accepts("text/html;q=0", "text/html"));
        assert!(!accepts("text/html; Q=0.0", "text/html"));
        assert!(
            accepts("text/html;q=x", "text/html"),
            "unparsable q is ignored"
        );
        assert!(
            !accepts("*/*", "text/html"),
            "no wildcards: the fallback is the default"
        );

        let same = site.reply(&RequestInfo {
            method: "GET".into(),
            url: "/hello".into(),
            accept: Some(both.into()),
            if_none_match: Some(etag),
            host: None,
            body: Vec::new(),
            from: None,
        });
        assert_eq!(same.status, 304);
        assert!(same.body.is_empty());

        let head = site.reply(&RequestInfo {
            method: "HEAD".into(),
            url: "/hello".into(),
            accept: Some(both.into()),
            if_none_match: None,
            host: None,
            body: Vec::new(),
            from: None,
        });
        assert_eq!(head.status, 200);
        assert!(head.body.is_empty());
        let s = site.stats().snapshot();
        assert_eq!((s.manifests, s.packages, s.not_modified), (2, 2, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-7.3.3: a visitor with a slow line, who has asked for eight of a
    /// page's files and reads none of them, holds none of the workers: the
    /// others are answered as before (granskning 0200, fynd 1).
    #[test]
    fn a_slow_visitor_holds_no_worker() {
        use std::io::{Read, Write};
        let (dir, package, _) = site_dir();
        // More than a connection's buffers hold.
        let large: Vec<u8> = (0..24u32 << 20)
            .map(|i| (i.wrapping_mul(i) >> 7) as u8)
            .collect();
        let Package {
            mut manifest,
            module,
            mut resources,
        } = package;
        manifest.resources.push(vy_manifest::Resource {
            hash: Hash::of(&large),
            size: large.len() as u64,
            mime: "application/octet-stream".into(),
            url: None,
            w: None,
            h: None,
        });
        resources.push(large);
        manifest.sign(&SigningKey::from_seed(&SEED));
        let url = format!(
            "{BLOB_PREFIX}{}",
            manifest.resources.last().unwrap().hash.hex()
        );
        let package = Package {
            manifest,
            module,
            resources,
        };
        std::fs::write(dir.join("large.vyp"), package.pack().unwrap()).unwrap();
        let mut handle = start(config(&dir), false).unwrap();
        assert_eq!(get(handle.site(), "/large", "*/*").status, 200);
        let asks = |path: &str| {
            let mut s = std::net::TcpStream::connect(("127.0.0.1", handle.port())).unwrap();
            s.set_read_timeout(Some(std::time::Duration::from_secs(20)))
                .unwrap();
            write!(
                s,
                "GET {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            s
        };
        let mut slow: Vec<_> = (0..2 * WORKERS).map(|_| asks(&url)).collect();
        // Each has begun to come, and then nobody reads.
        for s in &mut slow {
            s.read_exact(&mut [0; 16]).unwrap();
        }
        let mut said = String::new();
        asks("/_vy/00").read_to_string(&mut said).unwrap();
        assert!(said.starts_with("HTTP/1.1 400"), "{said}");
        // And the slow one gets all of it in the end.
        let mut all = Vec::new();
        slow.remove(0).read_to_end(&mut all).unwrap();
        assert!(all.len() > 24 << 20, "{}", all.len());
        drop(slow);
        handle.shutdown();
    }

    /// SPEC-7.3.1: blobs are served by hash as immutable.
    #[test]
    fn serves_blobs_by_hash() {
        let (dir, package, _) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        let module_url = format!("{BLOB_PREFIX}{}", package.manifest.module.hash.hex());
        let r = get(&site, &module_url, "*/*");
        assert_eq!(r.status, 200);
        assert_eq!(r.body, package.module);
        assert_eq!(r.get("content-type"), Some("application/wasm"));
        assert_eq!(r.get("cache-control"), Some(CACHE_CONTROL_BLOB));
        let res_url = format!("{BLOB_PREFIX}{}", package.manifest.resources[0].hash.hex());
        let r = get(&site, &res_url, "*/*");
        assert_eq!(r.get("content-type"), Some("image/png"));
        assert_eq!(r.body, package.resources[0]);
        assert_eq!(get(&site, "/_vy/00", "*/*").status, 400);
        assert_eq!(
            get(&site, &format!("{BLOB_PREFIX}{}", "0".repeat(64)), "*/*").status,
            404
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ordinary browsers get the fallback as HTML with the vy:// link, the
    /// package identity and the preview image when one exists; nothing
    /// else is ever HTML (SPEC-1.1.1 is the client's rule, the server only
    /// helps browsers find the client).
    #[test]
    fn html_fallback_for_browsers() {
        let (dir, package, _) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        let r = get(&site, "/hello", "text/html,application/xhtml+xml,*/*;q=0.8");
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some("text/html; charset=utf-8"));
        assert_eq!(r.get("content-security-policy"), Some(CSP_HTML));
        let html = String::from_utf8(r.body).unwrap();
        assert!(html.contains("href=\"vy://vy.example/hello\""));
        assert!(html.contains("<h1>Hej från Vy</h1>"));
        assert!(html.contains(&package.identity().to_string()));
        assert!(html.contains("<img src=\"/_previews/hello.png\""));
        assert!(!html.contains("<script"));
        let r = get(&site, "/docs/", "*/*");
        assert_eq!(r.status, 404, "docs/index.vyp does not exist");
        let r = get(&site, "/docs/intro", "*/*");
        assert_eq!(r.status, 200);
        assert!(r.get("content-type").unwrap().starts_with("text/html"));
        let html = html::unmarked(&String::from_utf8(r.body).unwrap());
        assert!(!html.contains("<img"), "docs/intro has no preview");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `/` lists every package for browsers, with manifest text escaped,
    /// and stays the `index` package for Vy clients.
    /// SPEC-7.1.1: without a configured host name the `vy://` links use the
    /// address the browser reached the server on (`X-Forwarded-Host`, then
    /// `Host`); a configured name wins; a hostile header is ignored.
    #[test]
    fn host_in_links_follows_the_request_unless_configured() {
        let (dir, _package, _key) = site_dir();
        let with = |site: &Site, host: Option<&str>| {
            let r = site.reply(&RequestInfo {
                method: "GET".into(),
                url: "/hello".into(),
                accept: Some("text/html".into()),
                if_none_match: None,
                host: host.map(str::to_string),
                body: Vec::new(),
                from: None,
            });
            String::from_utf8(r.body).unwrap()
        };
        let open = Site::open(&Config {
            public_key_file: Some(dir.join("dev.key.pub")),
            host_name: None,
            ..Config::local(&dir)
        })
        .unwrap();
        open.set_host_name("localhost:8080".into());
        assert!(with(&open, None).contains("vy://localhost:8080/hello"));
        assert!(with(&open, Some("vy-production.up.railway.app"))
            .contains("vy://vy-production.up.railway.app/hello"));
        assert!(with(&open, Some("exempel.se:8443")).contains("vy://exempel.se:8443/hello"));
        for hostile in ["<script>", "a b", "", ".x", "-x", "x/y", "x\"y"] {
            let html = with(&open, Some(hostile));
            assert!(html.contains("vy://localhost:8080/hello"), "{hostile:?}");
        }
        let fixed = Site::open(&config(&dir)).unwrap();
        assert!(with(&fixed, Some("evil.example")).contains("vy://vy.example/hello"));
    }

    #[test]
    fn index_lists_packages() {
        let (dir, package, key) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        let r = get(&site, "/", "text/html,*/*;q=0.8");
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some("text/html; charset=utf-8"));
        assert_eq!(r.get("cache-control"), Some(CACHE_CONTROL_PAGE));
        assert_eq!(r.get("content-security-policy"), Some(CSP_HTML));
        let html = html::unmarked(&String::from_utf8(r.body).unwrap());
        assert!(html.contains("<title>VyberWeb – sidor på vy.example</title>"));
        assert!(html.contains("2 sidor"));
        assert!(html.contains("<h3><a href=\"/hello\">Hej från Vy</a></h3>"));
        assert!(html.contains("<h3><a href=\"/docs/intro\">Hej från Vy</a></h3>"));
        assert!(html.contains(&format!("<p>{}</p>", package.manifest.summary)));
        assert!(html.contains(
            "Öppna i VyberWeb: <a href=\"vy://vy.example/hello\">vy://vy.example/hello</a>"
        ));
        assert!(html.contains("href=\"vy://vy.example/docs/intro\""));
        assert!(html.contains("<a href=\"/hello\"><img src=\"/_previews/hello.png\""));
        assert_eq!(html.matches("<img").count(), 1, "docs/intro has no preview");
        assert!(html.contains("href=\"/.well-known/vy-key\""));
        assert!(!html.contains("<script"));
        // The query is ignored; HEAD has no body; `/` without an index.vyp
        // is still 404 for a Vy client (SPEC-7.2.1 names no index).
        assert_eq!(
            get(&site, "/?x=<b>", "text/html").body,
            get(&site, "/", "text/html").body
        );
        let head = site.reply(&RequestInfo {
            method: "HEAD".into(),
            url: "/".into(),
            accept: Some("text/html".into()),
            if_none_match: None,
            host: None,
            body: Vec::new(),
            from: None,
        });
        assert_eq!((head.status, head.body.len()), (200, 0));
        let both = "application/vy-package+zstd, application/vy-manifest+cbor";
        assert_eq!(get(&site, "/", both).status, 404);
        assert_eq!(get(&site, "/", MEDIA_PACKAGE).status, 404);

        // Manifest text is escaped, and a package published after start is
        // listed (the directory is scanned again).
        let mut hostile = package.clone();
        hostile.manifest.name = "<b>Namn</b> & \"citat\"".into();
        hostile.manifest.summary = "<script>alert(1)</script>".into();
        hostile.manifest.sign(&key);
        std::fs::write(dir.join("sen.vyp"), hostile.pack().unwrap()).unwrap();
        let html = String::from_utf8(get(&site, "/", "text/html").body).unwrap();
        assert!(html.contains("3 sidor"));
        assert!(html.contains(
            "<h3><a href=\"/sen\">&lt;b&gt;Namn&lt;/b&gt; &amp; &quot;citat&quot;</a></h3>"
        ));
        assert!(html.contains("<p>&lt;script&gt;alert(1)&lt;/script&gt;</p>"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<b>"));
        assert_eq!(site.stats().snapshot().html, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A site that says what it shows first has that on its front page, the
    /// pictures from its own previews, and the list of every package on
    /// `/exempel`; one that does not is as it was. What is not whole is left
    /// out: an address that is not `https`, a picture that is not there.
    #[test]
    fn a_site_says_what_it_shows_first() {
        let (dir, _, _) = site_dir();
        let mut c = config(&dir);
        c.host_name = Some("www.vyber.se".into());
        let site = Site::open(&c).unwrap();
        let page = |url: &str| {
            let r = get(&site, url, "text/html");
            (r.status, String::from_utf8(r.body).unwrap())
        };
        assert!(page("/").1.contains("id=\"sidor\">Alla sidor"));
        assert_eq!(page("/exempel").0, 404);

        std::fs::write(dir.join(PREVIEW_DIR).join("stad.webp"), b"RIFF").unwrap();
        let flagship = |name: &str, image: &str, browser: &str| {
            format!(
                "{{\"name\":\"{name}\",\"line\":\"x\",\"image\":\"{image}\",\"browser\":\"{browser}\",\
                 \"address\":\"vy://spel.example/stad\"}}"
            )
        };
        let good = "https://spel.example/webb/stad";
        let said = [
            flagship("Staden", "stad", good),
            flagship("Script", "stad", "javascript:alert(1)"),
            flagship("Borta", "borta", good),
            flagship("Utanför", "../dev.key", good),
        ]
        .join(",");
        let file = dir.join(FLAGSHIPS);
        std::fs::write(
            &file,
            format!("{{\"flagships\":[{said}],\"pages\":[\"hello\"]}}"),
        )
        .unwrap();
        let (_, html) = page("/");
        assert!(html.contains(">Staden</a></h2>") && html.contains("vy://www.vyber.se/hello"));
        for never in ["javascript", "Borta", "Utanför", "Alla sidor"] {
            assert!(!html.contains(never), "{never}");
        }
        let (status, list) = page("/exempel");
        assert!(status == 200 && list.contains("Alla sidor") && list.contains("/hello"));
        let r = get(&site, "/_previews/stad.webp", "image/webp");
        assert_eq!((r.status, &r.body[..]), (200, &b"RIFF"[..]));
        assert_eq!(r.get("Content-Type"), Some("image/webp"));

        // Not JSON, or nothing whole in it: the front page of any site.
        assert_eq!(get(&site, "/_previews/../stad.webp", "*/*").status, 400);
        for broken in ["{", "{}", "{\"flagships\":[7]}"] {
            std::fs::write(&file, broken).unwrap();
            assert!(page("/").1.contains("Alla sidor"), "{broken}");
            assert_eq!(page("/exempel").0, 404);
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// The public site's own file: every flagship of it is whole, and the
    /// packages it names have a line. A slip there gives no error but the
    /// old front page.
    #[test]
    fn the_public_sites_flagships_are_whole() {
        let (dir, _, _) = site_dir();
        let sajt = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../sajt");
        for entry in std::fs::read_dir(&sajt).unwrap() {
            let from = entry.unwrap().path();
            let to = match from.extension().unwrap().to_str().unwrap() {
                "json" => dir.clone(),
                _ => dir.join(PREVIEW_DIR),
            };
            std::fs::copy(&from, to.join(from.file_name().unwrap())).unwrap();
        }
        let said = std::fs::read(sajt.join(FLAGSHIPS)).unwrap();
        let said: serde_json::Value = serde_json::from_slice(&said).unwrap();
        let front = Site::open(&config(&dir)).unwrap().front().unwrap();
        assert_eq!(
            front.flagships.len(),
            said["flagships"].as_array().unwrap().len()
        );
        for page in &front.pages {
            assert!(html::FEATURED.iter().any(|(n, _)| n == page), "{page}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Previews are PNG files served under `/_previews/` with a one-hour
    /// cache and an ETag; a missing one is a clean 404 and the path is
    /// checked like a package name, so nothing outside `previews/` is
    /// reachable.
    #[test]
    fn preview_images() {
        let (dir, _, _) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        let r = get(&site, "/_previews/hello.png", "image/png,*/*");
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some("image/png"));
        assert_eq!(r.get("cache-control"), Some(CACHE_CONTROL_PREVIEW));
        assert_eq!(r.body, png());
        let etag = r.get("etag").unwrap().to_string();
        assert_eq!(etag, etag_of(&png()));
        let same = site.reply(&RequestInfo {
            method: "GET".into(),
            url: "/_previews/hello.png?v=2".into(),
            accept: None,
            if_none_match: Some(etag),
            host: None,
            body: Vec::new(),
            from: None,
        });
        assert_eq!((same.status, same.body.len()), (304, 0));

        assert_eq!(get(&site, "/_previews/docs/intro.png", "*/*").status, 404);
        assert_eq!(get(&site, "/_previews/hello.txt", "*/*").status, 404);
        assert_eq!(get(&site, "/_previews/hello", "*/*").status, 404);
        assert_eq!(get(&site, "/_previews/", "*/*").status, 404);
        assert_eq!(
            get(&site, "/_previews/.png", "*/*").status,
            404,
            "`/` is the index package, so its preview is previews/index.png"
        );
        let r = get(&site, "/_previews/nope.png", "text/html");
        assert_eq!(r.status, 404);
        assert!(r.get("content-type").unwrap().starts_with("text/html"));
        assert!(String::from_utf8(r.body)
            .unwrap()
            .contains("/_previews/nope.png"));
        // Traversal and odd names are refused before any file is touched:
        // `dev.key.pub` sits next to `previews/`.
        for bad in [
            "/_previews/../dev.key.pub.png",
            "/_previews/..%2Fdev.key.pub.png",
            "/_previews/%2e%2e/hello.png",
            "/_previews/.hidden.png",
            "/_previews/a\\b.png",
            "/_previews/%00.png",
            "/_previews/docs//intro.png",
        ] {
            assert_eq!(get(&site, bad, "*/*").status, 400, "{bad}");
        }
        let s = site.stats().snapshot();
        assert_eq!(
            (s.previews, s.not_modified, s.not_found, s.rejected),
            (1, 1, 6, 7)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-7.4.2: the key file; the index; refused paths.
    #[test]
    fn well_known_and_paths() {
        let (dir, _, key) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        let r = get(&site, WELL_KNOWN_KEY_PATH, "text/plain");
        assert_eq!(r.status, 200);
        assert_eq!(
            parse_key_file(std::str::from_utf8(&r.body).unwrap()).unwrap(),
            vec![key.public()]
        );
        let r = get(&site, "/.well-known/vy-index/docs/intro", "*/*");
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some("application/json"));
        assert_eq!(r.body, b"{\"pages\":[\"intro\"]}");
        assert_eq!(get(&site, "/.well-known/vy-index/hello", "*/*").status, 404);
        for bad in [
            "/../etc/passwd",
            "/docs//intro",
            "/.hidden",
            "/a\\b",
            "/%00",
        ] {
            assert_eq!(get(&site, bad, "*/*").status, 400, "{bad}");
        }
        assert_eq!(get(&site, "/docs/notes", "*/*").status, 404);
        assert_eq!(get(&site, "/docs/intro.vyp", "*/*").status, 404);
        assert_eq!(get(&site, "/hello%2F..%2Fx", "*/*").status, 400);
        let post = site.reply(&RequestInfo {
            method: "POST".into(),
            url: "/hello".into(),
            accept: None,
            if_none_match: None,
            host: None,
            body: Vec::new(),
            from: None,
        });
        assert_eq!(post.status, 405);
        // Without a key file the route is 404.
        let no_key = Site::open(&Config::local(&dir)).unwrap();
        assert_eq!(get(&no_key, WELL_KNOWN_KEY_PATH, "*/*").status, 404);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-7.4.5: the TXT records the operator must publish are served
    /// as plain text at `/.well-known/vy-dns`, one zone line per key at
    /// `_vy.<host>` without the port, for the configured host name or the
    /// request's; without a key file the route is 404.
    #[test]
    fn spec_7_4_5_dns_records_for_the_operator() {
        let (dir, _, key) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        let r = get(&site, WELL_KNOWN_DNS_PATH, "text/plain");
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some("text/plain; charset=utf-8"));
        let text = String::from_utf8(r.body).unwrap();
        let line = format!("_vy.vy.example. IN TXT \"v=vy1; k={}\"", key.public());
        assert!(text.contains(&line), "{text}");
        assert!(text.contains("SPEC-7.4.5"));
        assert_eq!(
            text.lines().filter(|l| !l.starts_with(';')).count(),
            1,
            "one record per key"
        );
        assert_eq!(
            site.dns_zone_lines("vy.example:8443"),
            std::slice::from_ref(&line)
        );
        assert_eq!(site.dns_zone_lines("vy.example"), [line]);
        assert_eq!(
            site.dns_zone_lines("[::1]:8080"),
            [format!("_vy.[::1]. IN TXT \"v=vy1; k={}\"", key.public())]
        );
        assert_eq!(
            vy_manifest::parse_dns_txt(&vy_manifest::dns_txt_record(&key.public())),
            Some(key.public())
        );
        // Without a configured name the request's host is used.
        let open = Site::open(&Config {
            public_key_file: Some(dir.join("dev.key.pub")),
            host_name: None,
            ..Config::local(&dir)
        })
        .unwrap();
        let r = open.reply(&RequestInfo {
            method: "GET".into(),
            url: WELL_KNOWN_DNS_PATH.into(),
            accept: None,
            if_none_match: None,
            host: Some("sajt.example:8443".into()),
            body: Vec::new(),
            from: None,
        });
        assert!(String::from_utf8(r.body)
            .unwrap()
            .contains("_vy.sajt.example. IN TXT"));
        let no_key = Site::open(&Config::local(&dir)).unwrap();
        assert_eq!(get(&no_key, WELL_KNOWN_DNS_PATH, "*/*").status, 404);
        for (host, loopback) in [
            ("localhost:8080", true),
            ("LOCALHOST", true),
            ("127.0.0.1:1", true),
            ("[::1]:8080", true),
            ("vy.example", false),
            ("localhost.example", false),
        ] {
            assert_eq!(is_loopback_host(host), loopback, "{host}");
        }
        assert_eq!(site.stats().snapshot().keys, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-7.6.1: the site's key log is served as plain text at
    /// `/.well-known/vy-log`, as the file is, read per request so an
    /// appended entry is visible at once; no log is 404; a log over the
    /// size cap is not served.
    #[test]
    fn spec_7_6_1_log_served() {
        let (dir, _, key) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        assert_eq!(get(&site, WELL_KNOWN_LOG_PATH, "*/*").status, 404);
        assert!(site.key_log().is_none());
        let mut log = vy_manifest::KeyLog::default();
        log.append("vy.example", key.public(), "2026-11-05");
        std::fs::write(dir.join(LOG_FILE_NAME), log.text()).unwrap();
        let r = get(&site, WELL_KNOWN_LOG_PATH, "text/plain");
        assert_eq!(r.status, 200);
        assert_eq!(r.get("content-type"), Some("text/plain; charset=utf-8"));
        assert_eq!(r.get("cache-control"), Some("no-cache"));
        assert_eq!(
            vy_manifest::KeyLog::parse(&String::from_utf8(r.body).unwrap()).unwrap(),
            log
        );
        assert_eq!(site.key_log(), Some(Ok(log.clone())));
        log.append(
            "vy.example",
            SigningKey::from_seed(&[7; 32]).public(),
            "2026-12-01",
        );
        std::fs::write(dir.join(LOG_FILE_NAME), log.text()).unwrap();
        let grown = get(&site, WELL_KNOWN_LOG_PATH, "text/plain");
        assert_eq!(
            vy_manifest::KeyLog::parse(&String::from_utf8(grown.body).unwrap()).unwrap(),
            log
        );
        std::fs::write(dir.join(LOG_FILE_NAME), "zz\n").unwrap();
        assert!(matches!(site.key_log(), Some(Err(_))));
        assert_eq!(
            get(&site, WELL_KNOWN_LOG_PATH, "*/*").status,
            200,
            "served as is"
        );
        std::fs::write(
            dir.join(LOG_FILE_NAME),
            vec![b'#'; vy_manifest::MAX_LOG_BYTES + 1],
        )
        .unwrap();
        assert_eq!(get(&site, WELL_KNOWN_LOG_PATH, "*/*").status, 404);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A changed package file is picked up on the next request.
    #[test]
    fn reloads_changed_packages() {
        let (dir, package, key) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        assert_eq!(
            get(&site, "/hello", MEDIA_PACKAGE).body,
            package.pack().unwrap()
        );
        let mut changed = package.clone();
        changed.manifest.name = "Ändrad".into();
        changed.manifest.sign(&key);
        std::thread::sleep(std::time::Duration::from_millis(20));
        let path = dir.join("hello.vyp");
        std::fs::write(&path, changed.pack().unwrap()).unwrap();
        // Force a different mtime even on coarse file systems.
        let f = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        f.set_modified(SystemTime::now() + std::time::Duration::from_secs(5))
            .unwrap();
        let r = get(&site, "/hello", MEDIA_MANIFEST);
        assert_eq!(Manifest::decode(&r.body).unwrap().name, "Ändrad");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The real server answers over TCP on an ephemeral port.
    #[test]
    fn serves_over_tcp() {
        use std::io::{Read, Write};
        let (dir, package, _) = site_dir();
        let handle = start(config(&dir), false).unwrap();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", handle.port())).unwrap();
        write!(
            stream,
            "GET /hello HTTP/1.1\r\nHost: x\r\nAccept: {MEDIA_PACKAGE}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let text = String::from_utf8_lossy(&response);
        assert!(text.starts_with("HTTP/1.1 200"), "{text}");
        assert!(text
            .to_ascii_lowercase()
            .contains("content-type: application/vy-package+zstd"));
        let body_at = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        assert_eq!(Package::unpack(&response[body_at..]).unwrap(), package);
        assert_eq!(handle.stats().packages, 1);
        handle.stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
