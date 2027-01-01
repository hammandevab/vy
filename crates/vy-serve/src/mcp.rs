//! vyber.se as a connector for assistants (`docs/bygg/README.md`, steg 3):
//! an MCP server on the site, at [`MCP_PATH`], over Streamable HTTP, so
//! that a chat in claude.ai, ChatGPT or Claude Code builds a page, looks
//! at its picture and publishes it, with nothing on the person's computer
//! but VyberWeb.
//!
//! - **Who.** The site is the authorization server too (`oauth.rs`). The
//!   person approves the assistant's code in VyberWeb on the page `koppla`:
//!   the code goes to `/_vy/id/webb-code` and `/_vy/id/webb-approve` as a
//!   browser's does (W4 step C), and a code that is an assistant's is
//!   answered here ([`Site::mcp_pairing`]), with what is approved, for
//!   the account of VyberWeb's own assertion: never a browser's web
//!   certificate. The assistant then has tokens of its own
//!   (`sidor/assistants.rs`), which are taken here and nowhere else.
//! - **What.** Seven tools (`tools.rs`) for the account's own host and
//!   jobs: the handbook, a new page's files, a build with its picture,
//!   another picture of a job, publishing a job, the account's pages and
//!   removing one. A build is steg 2's (`bygg.rs`), with its queue and
//!   limits; a page is published as steg 2 publishes one, signed with the
//!   key the site keeps for the account.
//! - **The protocol.** JSON-RPC 2.0, one message a POST, answered with
//!   one JSON object (no stream, no session). Both eras of MCP are
//!   spoken: a client that begins with `initialize` (2025-03-26 to
//!   2025-11-25) and one that sends its version in each request's `_meta`
//!   with the headers mirrored (2026-07-28, with `server/discover`).
//!
//! It is all off, 404, unless the site takes users' pages and builds them
//! (`VY_SIDOR_ZONE` and `VY_BYGG_URL`). Nothing of a body or a token is
//! logged.

pub(crate) mod forged;
mod game;
pub(crate) mod oauth;
mod tools;

pub(crate) use oauth::network;
pub(crate) use oauth::params as form_params;
pub use oauth::{
    b64url, client_id, form_decode, form_encode, hmac, pkce_holds, Client, CODE_LEN, MAX_FORM_BODY,
    PENDING_MS, SCOPE,
};
pub use tools::{handbook_parts, WAIT_S};

use crate::sidor::{AssistantUnknown, Who};
use crate::{Reply, Site};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};

/// The MCP endpoint.
pub const MCP_PATH: &str = "/_vy/mcp";
/// The page a person's browser is sent to.
pub const AUTHORIZE_PATH: &str = "/_vy/mcp/authorize";
/// The token endpoint.
pub const TOKEN_PATH: &str = "/_vy/mcp/token";
/// Dynamic Client Registration.
pub const REGISTER_PATH: &str = "/_vy/mcp/register";
/// The protected resource's metadata (RFC 9728): here with the endpoint's
/// path after it, and at the root.
pub const PRM_PATH: &str = "/.well-known/oauth-protected-resource";
/// The authorization server's metadata (RFC 8414).
pub const AS_PATH: &str = "/.well-known/oauth-authorization-server";
/// The versions spoken with `initialize`, newest first.
pub const LEGACY_VERSIONS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
/// The versions spoken without it, each request saying its own.
pub const MODERN_VERSIONS: [&str; 1] = ["2026-07-28"];
/// The largest body of a call: a build's files (steg 2's 16 MiB) and
/// what JSON-RPC wraps them in.
pub const MAX_CALL_BODY: usize = vy_bygg::wire::MAX_REQUEST_BYTES + 1024 * 1024;
/// The most calls at once, in all and of one account: a call may wait for
/// a build, on a thread of its own.
pub const CALLS_AT_ONCE: usize = 16;
/// See [`CALLS_AT_ONCE`].
pub const CALLS_PER_ACCOUNT: usize = 4;
/// A call whose body is larger than this carries a build's files, and is
/// one of its own kind: [`LARGE_AT_ONCE`] in all and one of an account.
pub const LARGE_BODY: usize = 1024 * 1024;
/// See [`LARGE_BODY`].
pub const LARGE_AT_ONCE: usize = 4;
/// The most values a call's JSON may hold: a body of nothing but zeros
/// would else be forty times as large once it is read (granskning 0151,
/// fynd 3). A build's files are a few strings.
pub const MAX_VALUES: usize = 100_000;
/// The most registrations and token requests whose bodies are read at
/// once, apart from the server's workers, when they are longer than what
/// the server reads ahead.
pub const READERS_AT_ONCE: usize = 4;
/// The length of a nonce of the ID service (`vy_id::service`).
const NONCE: usize = 88;

/// What the connector reads of a request's headers.
#[derive(Clone, Debug, Default)]
pub struct Headers {
    /// `Authorization`.
    pub authorization: Option<String>,
    /// `MCP-Protocol-Version`.
    pub protocol_version: Option<String>,
    /// `Mcp-Method`.
    pub method: Option<String>,
    /// `Mcp-Name`.
    pub name: Option<String>,
    /// `Origin`.
    pub origin: Option<String>,
}

/// The connector, when it is on.
pub(crate) struct Mcp {
    server: OnceLock<oauth::Server>,
    inner: Mutex<oauth::Inner>,
    /// Calls under way, of each account.
    calls: Mutex<HashMap<[u8; 16], Under>>,
    /// Bodies being read apart ([`READERS_AT_ONCE`]).
    readers: AtomicUsize,
}

/// An account's calls under way, and those of them that are large.
#[derive(Clone, Copy, Default)]
struct Under {
    all: usize,
    large: usize,
}

/// One of the bodies read apart ([`Mcp::reader_begins`]), given back when
/// it is dropped.
pub(crate) struct Reader<'a>(&'a Mcp);

impl Drop for Reader<'_> {
    fn drop(&mut self) {
        self.0.readers.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A call under way ([`Mcp::call_begins`]), given back when it is dropped.
pub(crate) struct Call<'a> {
    mcp: &'a Mcp,
    uid: [u8; 16],
    large: bool,
}

impl Drop for Call<'_> {
    fn drop(&mut self) {
        let mut calls = self.mcp.calls();
        if let Some(n) = calls.get_mut(&self.uid) {
            n.all = n.all.saturating_sub(1);
            n.large = n.large.saturating_sub(usize::from(self.large));
            if n.all == 0 {
                calls.remove(&self.uid);
            }
        }
    }
}

/// How many values the JSON `body` holds at most: one, and one more for
/// each comma, colon and bracket that opens outside a string. Counted
/// before it is read, for each becomes some tens of bytes.
fn values(body: &[u8]) -> usize {
    let (mut n, mut string, mut escaped) = (1, false, false);
    for &b in body {
        if string {
            match b {
                _ if escaped => escaped = false,
                b'\\' => escaped = true,
                b'"' => string = false,
                _ => {}
            }
        } else {
            match b {
                b'"' => string = true,
                b',' | b':' | b'[' | b'{' => n += 1,
                _ => {}
            }
        }
    }
    n
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

fn text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

/// `reply` readable by a page of another origin in a browser: the
/// connector takes no cookie, so its only authority is the token a
/// request carries (MCP Inspector runs in a browser).
fn cors(reply: Reply) -> Reply {
    if reply.get("Access-Control-Allow-Origin").is_some() {
        return reply;
    }
    reply
        .header("Access-Control-Allow-Origin", "*")
        .header("Access-Control-Expose-Headers", "WWW-Authenticate")
}

fn json_reply(status: u16, v: &Value) -> Reply {
    cors(
        Reply::new(
            status,
            serde_json::to_vec(v).unwrap_or_default(),
            "application/json",
        )
        .header("Cache-Control", "no-store"),
    )
}

/// A JSON-RPC error with HTTP status `status`.
fn rpc_error(status: u16, id: &Value, code: i64, message: &str, data: Option<Value>) -> Reply {
    let mut error = json!({"code": code, "message": message});
    if let Some(d) = data {
        error["data"] = d;
    }
    json_reply(status, &json!({"jsonrpc": "2.0", "id": id, "error": error}))
}

/// A header's value as the 2026-07-28 transport may send it: as it is, or
/// `=?base64?…?=` around the base64 of its UTF-8.
fn header_value(v: &str) -> Option<String> {
    match v
        .strip_prefix("=?base64?")
        .and_then(|r| r.strip_suffix("?="))
    {
        Some(b) => String::from_utf8(vy_bygg::wire::from_base64(b)?).ok(),
        None => Some(v.to_string()),
    }
}

/// Whether a request's `Origin` may call the endpoint (the transport's
/// rule against DNS rebinding): none, an `https://` origin, or `http://`
/// to loopback. Nothing here acts on a cookie, so an origin carries no
/// authority either way; one that is no such origin is refused (403).
fn origin_ok(origin: Option<&str>) -> bool {
    let Some(o) = origin else {
        return true;
    };
    let host = |rest: &str| -> Option<String> {
        if rest.contains(['/', '?', '#', '@']) || rest.is_empty() {
            return None;
        }
        Some(if rest.starts_with('[') {
            rest[..=rest.find(']')?].to_string()
        } else {
            rest.split(':').next()?.to_string()
        })
    };
    if let Some(rest) = o.strip_prefix("https://") {
        return host(rest).is_some_and(|h| {
            h.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'[' | b']' | b':'))
        });
    }
    if let Some(rest) = o.strip_prefix("http://") {
        return host(rest)
            .is_some_and(|h| matches!(h.as_str(), "localhost" | "127.0.0.1" | "[::1]"));
    }
    false
}

impl Mcp {
    pub(crate) fn new() -> Mcp {
        Mcp {
            server: OnceLock::new(),
            inner: Mutex::new(oauth::Inner::default()),
            calls: Mutex::new(HashMap::new()),
            readers: AtomicUsize::new(0),
        }
    }

    /// The authorization server, when the connector is on.
    pub(crate) fn server(&self) -> Option<&oauth::Server> {
        self.server.get()
    }

    /// One of the [`READERS_AT_ONCE`] bodies read apart.
    pub(crate) fn reader_begins(&self) -> Option<Reader<'_>> {
        let r = Reader(self);
        (self.readers.fetch_add(1, Ordering::SeqCst) < READERS_AT_ONCE).then_some(r)
    }

    pub(crate) fn inner(&self) -> MutexGuard<'_, oauth::Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn calls(&self) -> MutexGuard<'_, HashMap<[u8; 16], Under>> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether the connector is on.
    pub(crate) fn on(&self) -> bool {
        self.server.get().is_some()
    }

    /// One of the calls of `uid` that may be under way at once, with a body
    /// of `length` bytes: 429 when the account has [`CALLS_PER_ACCOUNT`],
    /// or one that is large ([`LARGE_BODY`]) and this is another, 503 when
    /// there are [`CALLS_AT_ONCE`] or [`LARGE_AT_ONCE`].
    pub(crate) fn call_begins(&self, uid: [u8; 16], length: usize) -> Result<Call<'_>, Reply> {
        let large = length > LARGE_BODY;
        let mut calls = self.calls();
        let under = calls.values().fold(Under::default(), |a, b| Under {
            all: a.all + b.all,
            large: a.large + b.large,
        });
        if under.all >= CALLS_AT_ONCE || large && under.large >= LARGE_AT_ONCE {
            return Err(text(503, "the connector is busy: try again shortly"));
        }
        let mine = calls.get(&uid).copied().unwrap_or_default();
        if mine.all >= CALLS_PER_ACCOUNT || large && mine.large >= 1 {
            return Err(text(
                429,
                "the account has as many calls under way as it may: wait for one",
            ));
        }
        let mine = calls.entry(uid).or_default();
        mine.all += 1;
        mine.large += usize::from(large);
        Ok(Call {
            mcp: self,
            uid,
            large,
        })
    }

    /// Whether `path` is one of the connector's.
    pub(crate) fn is_path(path: &str) -> bool {
        path == MCP_PATH
            || path.starts_with("/_vy/mcp/")
            || path == AS_PATH
            || path == PRM_PATH
            || path
                .strip_prefix(PRM_PATH)
                .is_some_and(|r| r.starts_with('/'))
    }

    /// The `WWW-Authenticate` that sends a client to the metadata, with
    /// `error` when a token was sent and does not hold.
    fn challenge(&self, error: Option<&str>) -> String {
        let metadata = self
            .server
            .get()
            .map(oauth::Server::resource_metadata)
            .unwrap_or_default();
        match error {
            Some(e) => {
                format!("Bearer error=\"{e}\", resource_metadata=\"{metadata}\", scope=\"{SCOPE}\"")
            }
            None => format!("Bearer resource_metadata=\"{metadata}\", scope=\"{SCOPE}\""),
        }
    }
}

/// What the ID service's `check` says of an assertion over its nonce: the
/// account, or why not. `rest` is the nonce and the assertion.
fn checked(site: &Site, rest: &[u8], from: Option<IpAddr>) -> Result<Who, Reply> {
    let answer = site
        .id
        .reply("POST", "check", &[&[1u8][..], rest].concat(), from);
    if answer.status != 200 {
        return Err(answer);
    }
    // The version, the level, the account's number and its name.
    let b = &answer.body;
    let uid = b
        .get(2..18)
        .and_then(|u| <[u8; 16]>::try_from(u).ok())
        .ok_or_else(|| text(500, "the ID service said nothing of use"))?;
    let len = usize::from(*b.get(18).unwrap_or(&0));
    let name = b
        .get(19..19 + len)
        .and_then(|n| std::str::from_utf8(n).ok())
        .ok_or_else(|| text(500, "the ID service said nothing of use"))?;
    Ok(Who {
        uid,
        name: name.to_string(),
    })
}

/// Whether `assertion`'s certificate is the ID service's own, issued as
/// `host`: not a browser's web certificate (SPEC-7.2.7), which never
/// approves an assistant. `check` then says whether it holds.
fn by_the_service(assertion: &[u8], host: &str) -> bool {
    let cert = assertion.strip_prefix(b"VYA1").and_then(|rest| {
        let (len, rest) = rest.split_first_chunk::<2>()?;
        rest.get(..usize::from(u16::from_le_bytes(*len)))
    });
    cert.and_then(|c| vy_id::Cert::parse(c).ok())
        .is_some_and(|(cert, _, _)| cert.issuer == host)
}

/// A string with its length in one byte first, at most 255 bytes of it,
/// cut at a character.
fn str8(out: &mut Vec<u8>, s: &str) {
    let mut end = s.len().min(255);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    out.push(end as u8);
    out.extend_from_slice(&s.as_bytes()[..end]);
}

impl Site {
    /// Turn the connector on, for a site with users' pages and builds:
    /// the issuer is the site's own host (`https://`, or `http://` on
    /// loopback), and the key its clients' ids are signed with is kept
    /// beside the users' pages.
    pub(crate) fn open_mcp(&self) -> Result<(), String> {
        if self.sidor.zone().is_none() || !self.bygg.on() {
            return Err("the connector needs users' pages and builds".into());
        }
        let host = self.host_name.lock().unwrap().clone();
        let scheme = if crate::is_loopback_host(&host) {
            "http"
        } else {
            "https"
        };
        let secret = self.sidor.connector_secret()?;
        self.mcp
            .server
            .set(oauth::Server {
                issuer: format!("{scheme}://{host}"),
                host,
                secret,
                in_browser: self.viewer.is_some() && self.id.paired_host().is_some(),
            })
            .map_err(|_| "the connector is on already".to_string())
    }

    /// Whether the connector is on.
    pub fn mcp_on(&self) -> bool {
        self.mcp.on()
    }

    /// The connector's issuer, the origin of its endpoints, once it is on.
    pub fn mcp_issuer(&self) -> Option<String> {
        self.mcp.server.get().map(|s| s.issuer.clone())
    }

    /// Answer a request on one of the connector's paths but a call to the
    /// MCP endpoint ([`Site::mcp_call`]): the metadata, the page for the
    /// person, registration and tokens, and a browser's preflight.
    /// `body` is a registration's or a token request's, read already.
    pub fn mcp_reply(&self, method: &str, url: &str, body: &[u8], from: Option<IpAddr>) -> Reply {
        let reply = self.mcp_reply_at(method, url, body, from, now_ms());
        if method == "HEAD" {
            Reply {
                body: Vec::new(),
                ..reply
            }
        } else {
            reply
        }
    }

    pub(crate) fn mcp_reply_at(
        &self,
        method: &str,
        url: &str,
        body: &[u8],
        from: Option<IpAddr>,
        now: u64,
    ) -> Reply {
        let Some(server) = self.mcp.server.get() else {
            return text(404, "not found");
        };
        let (path, query) = url.split_once('?').unwrap_or((url, ""));
        if method == "OPTIONS" {
            return Reply::new(204, Vec::new(), "text/plain; charset=utf-8")
                .header("Access-Control-Allow-Origin", "*")
                .header("Access-Control-Allow-Methods", "GET, POST, OPTIONS")
                .header(
                    "Access-Control-Allow-Headers",
                    "Authorization, Content-Type, Accept, MCP-Protocol-Version, Mcp-Method, Mcp-Name, Mcp-Session-Id, Last-Event-ID",
                )
                .header("Access-Control-Expose-Headers", "WWW-Authenticate")
                .header("Access-Control-Max-Age", "600");
        }
        let get = matches!(method, "GET" | "HEAD");
        let only = |allow: &str| text(405, "method not allowed").header("Allow", allow);
        match path {
            p if p == PRM_PATH || p == format!("{PRM_PATH}{MCP_PATH}") => {
                if get {
                    server.resource_document()
                } else {
                    only("GET, HEAD")
                }
            }
            AS_PATH => {
                if get {
                    server.server_document()
                } else {
                    only("GET, HEAD")
                }
            }
            AUTHORIZE_PATH => {
                if get {
                    server.authorize(&mut self.mcp.inner(), query, from, now)
                } else {
                    only("GET, HEAD")
                }
            }
            REGISTER_PATH => {
                if method == "POST" {
                    server.register(body, now)
                } else {
                    only("POST")
                }
            }
            TOKEN_PATH => {
                if method == "POST" {
                    server.token(&mut self.mcp.inner(), &self.sidor, body, now)
                } else {
                    only("POST")
                }
            }
            MCP_PATH => {
                // A call has a token; this is one without, or no POST.
                if get || method == "DELETE" {
                    cors(only("POST"))
                } else {
                    self.unauthorized(None)
                }
            }
            _ => text(404, "not found"),
        }
    }

    fn unauthorized(&self, error: Option<&str>) -> Reply {
        cors(
            text(
                401,
                "an assistant's token is needed: connect the assistant to the site and approve it there, or give it a key made on the site's page bygg",
            )
            .header("WWW-Authenticate", &self.mcp.challenge(error)),
        )
    }

    /// Who a call to the MCP endpoint is for: its `Origin` tried, then its
    /// token, which must be an assistant's that holds now.
    pub(crate) fn mcp_who(&self, headers: &Headers, now: u64) -> Result<Who, Reply> {
        if !self.mcp.on() {
            return Err(text(404, "not found"));
        }
        if !origin_ok(headers.origin.as_deref()) {
            return Err(rpc_error(
                403,
                &Value::Null,
                -32600,
                "the request's Origin may not call the connector",
                None,
            ));
        }
        match self
            .sidor
            .who_by_assistant(headers.authorization.as_deref(), now)
        {
            Ok(who) => Ok(who),
            Err(AssistantUnknown::Missing) => Err(self.unauthorized(None)),
            Err(AssistantUnknown::Invalid) => Err(self.unauthorized(Some("invalid_token"))),
            Err(AssistantUnknown::Refused(no)) => Err(cors(no)),
        }
    }

    /// One of the calls of `who` that may be under way at once, with a body
    /// of `length` bytes.
    pub(crate) fn mcp_call_begins(&self, who: &Who, length: usize) -> Result<Call<'_>, Reply> {
        self.mcp.call_begins(who.uid, length).map_err(cors)
    }

    /// `POST /_vy/mcp` with `body`, one JSON-RPC message: its answer.
    pub fn mcp_call(&self, headers: &Headers, body: &[u8]) -> Reply {
        let now = now_ms();
        let who = match self.mcp_who(headers, now) {
            Ok(w) => w,
            Err(no) => return no,
        };
        let _call = match self.mcp_call_begins(&who, body.len()) {
            Ok(c) => c,
            Err(no) => return no,
        };
        self.rpc(&who, headers, body, now)
    }

    /// The JSON-RPC message `body` of `who`, answered in the era it is of.
    pub(crate) fn rpc(&self, who: &Who, h: &Headers, body: &[u8], now: u64) -> Reply {
        let null = Value::Null;
        if values(body) > MAX_VALUES {
            return rpc_error(
                400,
                &null,
                -32600,
                "the message holds too many values: files are sent as strings",
                None,
            );
        }
        let Ok(mut v) = serde_json::from_slice::<Value>(body) else {
            return rpc_error(
                400,
                &null,
                -32700,
                "parse error: the body is one JSON object",
                None,
            );
        };
        if v.is_array() {
            return rpc_error(
                400,
                &null,
                -32600,
                "one JSON-RPC message a request, no batch",
                None,
            );
        }
        // Taken out and not copied: a build's files are in it.
        let params = v.get_mut("params").map_or_else(|| json!({}), Value::take);
        let Some(o) = v.as_object() else {
            return rpc_error(400, &null, -32600, "a JSON-RPC message is an object", None);
        };
        let Some(method) = o.get("method").and_then(Value::as_str) else {
            // A response to the server, which asks nothing: taken.
            return if o.contains_key("result") || o.contains_key("error") {
                cors(Reply::new(202, Vec::new(), "application/json"))
            } else {
                rpc_error(400, &null, -32600, "a request has a method", None)
            };
        };
        let Some(id) = o.get("id").cloned() else {
            // A notification (`notifications/initialized`, a cancellation):
            // taken, and nothing comes of it.
            return cors(Reply::new(202, Vec::new(), "application/json"));
        };
        let meta_version = params["_meta"]["io.modelcontextprotocol/protocolVersion"]
            .as_str()
            .map(str::to_string);
        let modern = match (method, &meta_version) {
            ("initialize", _) => false,
            (_, Some(v)) => {
                if !MODERN_VERSIONS.contains(&v.as_str()) {
                    let supported: Vec<&str> = MODERN_VERSIONS
                        .iter()
                        .chain(&LEGACY_VERSIONS)
                        .copied()
                        .collect();
                    return rpc_error(
                        400,
                        &id,
                        -32022,
                        "Unsupported protocol version",
                        Some(json!({"supported": supported, "requested": v})),
                    );
                }
                if let Some(no) = header_mismatch(h, method, v, &params) {
                    return rpc_error(400, &id, -32020, &no, None);
                }
                true
            }
            (_, None) => {
                match h.protocol_version.as_deref() {
                    Some(v) if MODERN_VERSIONS.contains(&v) => {
                        return rpc_error(
                            400,
                            &id,
                            -32020,
                            "Header mismatch: MCP-Protocol-Version names a version whose requests carry it in _meta",
                            None,
                        )
                    }
                    Some(v) if !LEGACY_VERSIONS.contains(&v) => {
                        let supported: Vec<&str> =
                            MODERN_VERSIONS.iter().chain(&LEGACY_VERSIONS).copied().collect();
                        return rpc_error(
                            400,
                            &id,
                            -32600,
                            &format!("unsupported MCP-Protocol-Version {v:?}: supported are {}", supported.join(", ")),
                            None,
                        );
                    }
                    _ => {}
                }
                false
            }
        };
        let result = match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or("");
                let version = if LEGACY_VERSIONS.contains(&asked) {
                    asked
                } else {
                    LEGACY_VERSIONS[0]
                };
                json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": server_info(),
                    "instructions": tools::instructions(self.smedja.on()),
                })
            }
            "ping" if !modern => json!({}),
            "server/discover" if modern => json!({
                "supportedVersions": MODERN_VERSIONS.iter().chain(&LEGACY_VERSIONS).collect::<Vec<_>>(),
                "capabilities": {"tools": {"listChanged": false}},
                "instructions": tools::instructions(self.smedja.on()),
                "ttlMs": 3_600_000,
                "cacheScope": "private",
            }),
            "tools/list" => {
                let mut r = json!({"tools": tools::list(self.smedja.on())});
                if modern {
                    r["ttlMs"] = 3_600_000.into();
                    r["cacheScope"] = "private".into();
                }
                r
            }
            "tools/call" => {
                let Some(name) = params["name"].as_str() else {
                    return rpc_error(200, &id, -32602, "tools/call names a tool", None);
                };
                let empty = json!({});
                let args = params.get("arguments").unwrap_or(&empty);
                match self.tool(who, name, args, now) {
                    Some(r) => r,
                    None => {
                        return rpc_error(200, &id, -32602, &format!("Unknown tool: {name}"), None)
                    }
                }
            }
            _ => {
                return rpc_error(
                    if modern { 404 } else { 200 },
                    &id,
                    -32601,
                    &format!("Method not found: {method}"),
                    None,
                )
            }
        };
        let mut result = result;
        if modern {
            result["resultType"] = "complete".into();
            result["_meta"] = json!({"io.modelcontextprotocol/serverInfo": server_info()});
        }
        json_reply(200, &json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// A code of `koppla` that is an assistant's, approved in VyberWeb
    /// (`/_vy/id/webb-code` and `/_vy/id/webb-approve`, the body of W4 step
    /// C: the version, the code, a nonce of the ID service and an
    /// assertion over it): answered here, for the account of the
    /// assertion. `None` for every other request, and for a code that is
    /// no assistant's, which the ID service answers as a browser's.
    ///
    /// `webb-code` answers as for a browser, how many seconds ago the code
    /// was made and whether from the network VyberWeb is on now, and after
    /// that a byte 1, the host the tokens go to and the host the account
    /// publishes on: what `koppla` shows before the person approves.
    /// `webb-approve` approves it (`[1, 1]`): the assistant is the
    /// account's, and the page the client's browser waits on sends it back
    /// with a code.
    pub(crate) fn mcp_pairing(
        &self,
        verb: &str,
        body: &[u8],
        from: Option<IpAddr>,
    ) -> Option<Reply> {
        let server = self.mcp.server.get()?;
        if !matches!(verb, "webb-code" | "webb-approve")
            || body.first() != Some(&1)
            || body.len() <= 1 + CODE_LEN + NONCE
        {
            return None;
        }
        let code = &body[1..1 + CODE_LEN];
        let rest = &body[1 + CODE_LEN..];
        let now = now_ms();
        let (recipient, client, age, same) = {
            let mut inner = self.mcp.inner();
            let p = inner.waiting_for(code, now)?;
            let net = |a: Option<IpAddr>| {
                network(a.unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED)))
            };
            (
                p.recipient.clone(),
                p.client_id.clone(),
                now.saturating_sub(p.created) / 1000,
                net(p.from) == net(from),
            )
        };
        if !by_the_service(&rest[NONCE..], &server.host) {
            return Some(text(
                403,
                "an assistant is approved in VyberWeb, with the identity itself",
            ));
        }
        let who = match checked(self, rest, from) {
            Ok(w) => w,
            Err(no) => return Some(no),
        };
        if let Some(no) = self.sidor.refusal(&who.name) {
            return Some(no);
        }
        let host = self.sidor.host_for(&who.name).unwrap_or_default();
        if verb == "webb-code" {
            let mut out = vec![1u8];
            out.extend_from_slice(&(age.min(u64::from(u32::MAX)) as u32).to_le_bytes());
            out.push(u8::from(same));
            out.push(1);
            str8(&mut out, &recipient);
            str8(&mut out, &host);
            return Some(
                Reply::new(200, out, "application/octet-stream")
                    .header("Cache-Control", "no-store"),
            );
        }
        let id = match self.sidor.assistant_begin(&who, &recipient, &client, now) {
            Ok(id) => id,
            Err(no) => return Some(no),
        };
        if !self.mcp.inner().approve(code, who.clone(), id, now) {
            // Over its time while it was approved.
            self.sidor.assistant_remove(&who.uid, &id);
            return Some(text(404, "no such code: it is wrong, or its time is over"));
        }
        Some(
            Reply::new(200, vec![1, 1], "application/octet-stream")
                .header("Cache-Control", "no-store"),
        )
    }

    /// How many requests wait for a person, for the tests.
    #[cfg(test)]
    pub(crate) fn mcp_pending(&self) -> usize {
        self.mcp.inner().pending()
    }
}

/// What the server calls itself.
fn server_info() -> Value {
    json!({
        "name": "vyber.se",
        "title": "Vy på vyber.se",
        "version": env!("CARGO_PKG_VERSION"),
    })
}

/// Why the headers of a 2026-07-28 request are not its body's, when they
/// are not: `MCP-Protocol-Version`, `Mcp-Method` and, for a call, `Mcp-Name`
/// must be there and say what the body says.
fn header_mismatch(h: &Headers, method: &str, version: &str, params: &Value) -> Option<String> {
    if h.protocol_version.as_deref() != Some(version) {
        return Some(format!(
            "Header mismatch: MCP-Protocol-Version is {:?}, the body's _meta says {version:?}",
            h.protocol_version.as_deref().unwrap_or("missing")
        ));
    }
    if h.method.as_deref() != Some(method) {
        return Some(format!(
            "Header mismatch: Mcp-Method is {:?}, the body's method is {method:?}",
            h.method.as_deref().unwrap_or("missing")
        ));
    }
    let named = match method {
        "tools/call" | "prompts/get" => params["name"].as_str(),
        "resources/read" => params["uri"].as_str(),
        _ => return None,
    };
    let header = h.name.as_deref().and_then(header_value);
    if header.as_deref() != named {
        return Some(format!(
            "Header mismatch: Mcp-Name is {:?}, the body names {:?}",
            header.as_deref().unwrap_or("missing"),
            named.unwrap_or("nothing")
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        for ok in [
            None,
            Some("https://claude.ai"),
            Some("https://www.vyber.se:443"),
            Some("http://localhost:6274"),
            Some("http://127.0.0.1"),
        ] {
            assert!(origin_ok(ok), "{ok:?}");
        }
        for bad in [
            "null",
            "http://evil.example",
            "file://",
            "https://a/b",
            "https://",
            "https://us@er",
        ] {
            assert!(!origin_ok(Some(bad)), "{bad}");
        }
    }

    #[test]
    fn mirrored_headers() {
        let h = Headers {
            protocol_version: Some("2026-07-28".into()),
            method: Some("tools/call".into()),
            name: Some("vy_pages".into()),
            ..Headers::default()
        };
        let params = json!({"name": "vy_pages"});
        assert_eq!(
            header_mismatch(&h, "tools/call", "2026-07-28", &params),
            None
        );
        let encoded = Headers {
            name: Some(format!("=?base64?{}?=", vy_bygg::wire::base64(b"vy_pages"))),
            ..h.clone()
        };
        assert_eq!(
            header_mismatch(&encoded, "tools/call", "2026-07-28", &params),
            None
        );
        let other = Headers {
            name: Some("vy_build".into()),
            ..h.clone()
        };
        assert!(header_mismatch(&other, "tools/call", "2026-07-28", &params).is_some());
        let none = Headers {
            method: None,
            ..h.clone()
        };
        assert!(header_mismatch(&none, "tools/call", "2026-07-28", &params).is_some());
        assert!(header_mismatch(&h, "tools/list", "2026-07-28", &json!({})).is_some());
    }

    #[test]
    fn paths() {
        for p in [
            MCP_PATH,
            AUTHORIZE_PATH,
            TOKEN_PATH,
            REGISTER_PATH,
            PRM_PATH,
            "/.well-known/oauth-protected-resource/_vy/mcp",
            AS_PATH,
        ] {
            assert!(Mcp::is_path(p), "{p}");
        }
        for p in [
            "/_vy/mcpx",
            "/_vy/bygg/",
            "/.well-known/oauth-protected-resourcex",
        ] {
            assert!(!Mcp::is_path(p), "{p}");
        }
    }

    #[test]
    fn short_strings() {
        let mut out = Vec::new();
        str8(&mut out, &"å".repeat(200));
        assert_eq!(usize::from(out[0]), 254);
        assert!(std::str::from_utf8(&out[1..]).is_ok());
    }
}
