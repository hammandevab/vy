//! The connector's authorization server (OAuth 2.1, `docs/bygg/README.md`,
//! steg 3): the metadata a client discovers it by, Dynamic Client
//! Registration, the page a person's browser is sent to, the code the
//! person approves in VyberWeb on the page `koppla`, and the token
//! endpoint.
//!
//! - **Discovery.** `/.well-known/oauth-protected-resource/_vy/mcp` (and
//!   at the root) names the site as the resource's authorization server
//!   (RFC 9728); `/.well-known/oauth-authorization-server` says what it
//!   does (RFC 8414): the code flow with PKCE (S256) alone, public clients
//!   alone, `iss` in the answer (RFC 9207).
//! - **Registration** (RFC 7591) keeps nothing: the client's id is what it
//!   registered (its redirect URIs and name) with the site's MAC over it
//!   ([`client_id`]), so that registrations cost the site no room however
//!   many there are, and survive a restart.
//! - **Authorization.** The person's browser comes to
//!   `/_vy/mcp/authorize` with the client's request, which is tried and
//!   kept under a handle of 128 random bits; the browser is sent on to
//!   `?request=<handle>`, a page without script that shows a code of eight
//!   letters and reloads itself every few seconds. The person types the
//!   code in VyberWeb on `koppla`, which shows what it approves and asks
//!   the client for an assertion (`mcp.rs`, [`Inner::approve`]). Once it
//!   is approved, the page sends the browser back to the client with an
//!   authorization code, which is good once, for two minutes.
//! - **Tokens.** The code and its PKCE verifier give an access token and a
//!   refresh token (`sidor/assistants.rs`); a refresh token gives new ones.
//!
//! No password and no key is ever typed in a browser here: who the person
//! is, is said by VyberWeb's assertion, as for a browser paired in W4 step
//! C. Nothing of a body, a code or a token is logged.

use crate::sidor::{Sidor, Who};
use crate::{html, Reply, CSP_HTML};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use vy_manifest::Hash;

/// How long a person has to approve a code.
pub const PENDING_MS: u64 = 10 * 60 * 1000;
/// How long an authorization code holds that is sent straight to a program
/// on the person's own computer.
pub const AUTH_CODE_MS: u64 = 2 * 60 * 1000;
/// And one that is behind a link the person presses: they come back from
/// VyberWeb in their own time. No code holds longer (RFC 6749, 4.1.2).
pub const AUTH_CODE_LINK_MS: u64 = 10 * 60 * 1000;
/// The most requests waiting for a person, in all and from one address.
pub const PENDING_MAX: usize = 4096;
/// See [`PENDING_MAX`].
pub const PENDING_PER_ADDRESS: usize = 8;
/// The letters of a code: those of a browser's (`vy_id`'s), none that
/// looks like another.
pub const CODE_ALPHABET: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
/// The letters in a code.
pub const CODE_LEN: usize = 8;
/// How often the page reloads itself, in seconds.
pub const RELOAD_S: u32 = 3;
/// The most redirect URIs of a client, and the longest one.
pub const MAX_REDIRECTS: usize = 4;
/// See [`MAX_REDIRECTS`].
pub const MAX_REDIRECT_LEN: usize = 512;
/// The longest name of a client.
pub const MAX_CLIENT_NAME: usize = 64;
/// The longest body of a registration or a token request.
pub const MAX_FORM_BODY: usize = 16 * 1024;
/// The one scope: build and publish the account's pages.
pub const SCOPE: &str = "vy";

/// The base64url of `bytes`, without padding (RFC 4648, section 5).
pub fn b64url(bytes: &[u8]) -> String {
    vy_bygg::wire::base64(bytes)
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_")
}

/// The bytes of base64url `text`, without padding; none for anything
/// else.
pub fn from_b64url(text: &str) -> Option<Vec<u8>> {
    if text.contains(['+', '/', '=']) {
        return None;
    }
    let mut s = text.replace('-', "+").replace('_', "/");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    vy_bygg::wire::from_base64(&s)
}

/// HMAC-SHA-256 of `message` under `key` (RFC 2104), on the SHA-256 the
/// tree has; a key is at most 64 bytes here.
pub fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut k = [0u8; 64];
    k[..key.len().min(64)].copy_from_slice(&key[..key.len().min(64)]);
    let inner: Vec<u8> = k
        .iter()
        .map(|b| b ^ 0x36)
        .chain(message.iter().copied())
        .collect();
    let inner = Hash::of(&inner).0;
    let outer: Vec<u8> = k.iter().map(|b| b ^ 0x5c).chain(inner).collect();
    Hash::of(&outer).0
}

/// Whether `a` and `b` are the same bytes, in a time that does not say
/// where they differ.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

/// `%XX` and `+` decoded, as a form or a query has them; none for a
/// malformed escape.
pub fn form_decode(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' => {
                let hex = s.get(i + 1..i + 3)?;
                out.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

/// `text` percent-encoded for a query: what is not unreserved (RFC 3986).
pub fn form_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for b in text.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The parameters of a form or a query; none when one is malformed or
/// given twice (OAuth 2.1, section 3.1).
pub fn params(s: &str) -> Option<HashMap<String, String>> {
    let mut out = HashMap::new();
    for pair in s.split('&').filter(|p| !p.is_empty()) {
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        let (k, v) = (form_decode(k)?, form_decode(v)?);
        if out.insert(k, v).is_some() {
            return None;
        }
    }
    Some(out)
}

/// The scheme, the host and the port of `uri` (`https://claude.ai/x`,
/// `http://[::1]:80/x`); none when it has no `scheme://`, a user, or a
/// port that is not one.
fn authority(uri: &str) -> Option<(&str, &str, Option<u16>)> {
    let (scheme, rest) = uri.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let (host, port) = if authority.starts_with('[') {
        let end = authority.find(']')?;
        match &authority[end + 1..] {
            "" => (&authority[..=end], None),
            p => (&authority[..=end], Some(p.strip_prefix(':')?)),
        }
    } else {
        match authority.split_once(':') {
            Some((h, p)) => (h, Some(p)),
            None => (authority, None),
        }
    };
    let port = match port {
        None => None,
        Some(p) => Some(p.parse::<u16>().ok()?),
    };
    Some((scheme, host, port))
}

/// The host of `uri`: `claude.ai`, `localhost`, `127.0.0.1`, `[::1]`.
fn host_of(uri: &str) -> Option<&str> {
    authority(uri).map(|(_, h, _)| h)
}

fn is_loopback(host: &str) -> bool {
    matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

/// Whether `uri` may be a client's redirect URI: `https://` to a host, or
/// `http://` to loopback on any port (RFC 8252, section 7.3); no fragment,
/// no user, no space, at most [`MAX_REDIRECT_LEN`].
pub fn redirect_ok(uri: &str) -> bool {
    let Some((scheme, host, _)) = authority(uri) else {
        return false;
    };
    uri.len() <= MAX_REDIRECT_LEN
        && !uri.contains('#')
        && !uri.bytes().any(|b| b <= b' ' || b >= 0x7f)
        && !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'[' | b']' | b':'))
        && match scheme {
            "https" => true,
            "http" => is_loopback(host),
            _ => false,
        }
}

/// Whether `given` is the registered redirect URI `registered`: the same
/// string, or for loopback the same but for the port, which a native
/// client picks anew each time (RFC 8252, section 7.3; Claude Code).
pub fn redirect_matches(registered: &str, given: &str) -> bool {
    if registered == given {
        return true;
    }
    let strip_port = |uri: &str| -> Option<String> {
        let (scheme, host, _) = authority(uri)?;
        if scheme != "http" || !is_loopback(host) || !redirect_ok(uri) {
            return None;
        }
        let rest = &uri["http://".len()..];
        let path = rest.find(['/', '?']).map_or("", |i| &rest[i..]);
        Some(format!("http://{host}{path}"))
    };
    matches!((strip_port(registered), strip_port(given)), (Some(a), Some(b)) if a == b)
}

/// What a client registered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    /// What it calls itself: shown nowhere, for it is its own word.
    pub name: String,
    /// Where it may be called back.
    pub redirects: Vec<String>,
    /// When it registered, in seconds since 1970.
    pub issued: u64,
}

const CLIENT_PREFIX: &str = "vyc1.";
const CLIENT_TAG: &[u8] = b"vy-mcp-client 1\0";

/// The client's id: what it registered, as JSON in base64url, and the
/// site's MAC over it (128 bits), under `secret`.
pub fn client_id(secret: &[u8; 32], client: &Client) -> String {
    let body = serde_json::to_vec(&json!({
        "n": client.name,
        "r": client.redirects,
        "t": client.issued,
    }))
    .expect("JSON of strings");
    let mac = hmac(secret, &[CLIENT_TAG, &body].concat());
    format!("{CLIENT_PREFIX}{}.{}", b64url(&body), b64url(&mac[..16]))
}

/// The client whose id `id` is, when the site made it.
pub fn client_of(secret: &[u8; 32], id: &str) -> Option<Client> {
    let (body, mac) = id.strip_prefix(CLIENT_PREFIX)?.split_once('.')?;
    let body = from_b64url(body)?;
    let mac = from_b64url(mac)?;
    let want = hmac(secret, &[CLIENT_TAG, &body].concat());
    if !same(&mac, &want[..16]) {
        return None;
    }
    let v: Value = serde_json::from_slice(&body).ok()?;
    Some(Client {
        name: v["n"].as_str()?.to_string(),
        redirects: v["r"]
            .as_array()?
            .iter()
            .map(|r| r.as_str().map(str::to_string))
            .collect::<Option<Vec<_>>>()?,
        issued: v["t"].as_u64()?,
    })
}

/// Whether `verifier` is a PKCE code verifier (RFC 7636, section 4.1) whose
/// S256 challenge is `challenge`.
pub fn pkce_holds(verifier: &str, challenge: &str) -> bool {
    (43..=128).contains(&verifier.len())
        && verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~'))
        && same(
            b64url(&Hash::of(verifier.as_bytes()).0).as_bytes(),
            challenge.as_bytes(),
        )
}

/// Whether `challenge` may be an S256 challenge: 43 characters of
/// base64url.
fn challenge_ok(challenge: &str) -> bool {
    challenge.len() == 43
        && challenge
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The network an address counts as, as the ID service counts it: an IPv4
/// address, or the first 64 bits of an IPv6 one.
pub fn network(from: IpAddr) -> IpAddr {
    match from {
        IpAddr::V4(_) => from,
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(std::net::Ipv6Addr::from(
                u128::from(a) & !u128::from(u64::MAX),
            )),
        },
    }
}

/// A request of a client, waiting for the person to approve its code.
pub(crate) struct Pending {
    pub(crate) client_id: String,
    pub(crate) redirect: String,
    /// The host the tokens go to, as the person is shown it.
    pub(crate) recipient: String,
    state: Option<String>,
    challenge: String,
    /// When it came, in milliseconds.
    pub(crate) created: u64,
    pub(crate) from: Option<IpAddr>,
    pub(crate) code: [u8; CODE_LEN],
    /// The account that approved it, and its assistant.
    pub(crate) approved: Option<(Who, [u8; 8])>,
}

/// An authorization code given out, by its SHA-256.
struct Issued {
    who: Who,
    assistant: [u8; 8],
    client_id: String,
    redirect: String,
    challenge: String,
    until: u64,
    spent: bool,
}

/// What the authorization server holds: in memory, for minutes.
#[derive(Default)]
pub(crate) struct Inner {
    pending: HashMap<[u8; 16], Pending>,
    codes: HashMap<[u8; 32], Issued>,
}

fn json_reply(status: u16, v: &Value) -> Reply {
    Reply::new(
        status,
        serde_json::to_vec(v).unwrap_or_default(),
        "application/json",
    )
    .header("Cache-Control", "no-store")
    .header("Access-Control-Allow-Origin", "*")
}

/// An OAuth error (RFC 6749, section 5.2).
fn oauth_error(status: u16, error: &str, description: &str) -> Reply {
    json_reply(
        status,
        &json!({"error": error, "error_description": description}),
    )
}

/// An HTML page of the authorization server: no script, no form, in no
/// frame, kept by no cache, and no referrer for where it sends the
/// browser.
fn page(status: u16, title: &str, body: &str, reload: bool) -> Reply {
    let refresh = if reload {
        format!("<meta http-equiv=\"refresh\" content=\"{RELOAD_S}\">\n")
    } else {
        String::new()
    };
    let html = format!(
        "<!DOCTYPE html>\n<html lang=\"sv\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n{refresh}\
         <title>{title}</title>\n\
         <style>body{{font:17px/1.5 system-ui,sans-serif;max-width:36rem;margin:3rem auto;padding:0 1rem;color:#1a1a2e;background:#f2f3f5}}\
         main{{background:#fff;border-radius:12px;padding:1.5rem 2rem}}\
         .code{{font:600 2.4rem/1.2 ui-monospace,monospace;letter-spacing:.2em;margin:1rem 0;text-align:center}}\
         .small{{color:#5f5e5a;font-size:.9rem}}</style>\n\
         </head>\n<body>\n<main>\n<h1>{title}</h1>\n{body}</main>\n</body>\n</html>\n",
        title = html::escape(title),
    );
    Reply::new(status, html.into_bytes(), "text/html; charset=utf-8")
        .header("Content-Security-Policy", CSP_HTML)
        .header("X-Frame-Options", "DENY")
        .header("Cache-Control", "no-store")
        .header("Referrer-Policy", "no-referrer")
}

/// The code as the page shows it: two groups of four.
pub fn shown(code: &[u8; CODE_LEN]) -> String {
    let s = String::from_utf8_lossy(code);
    format!("{} {}", &s[..4], &s[4..])
}

/// Where the authorization server is, and what it signs client ids with.
pub(crate) struct Server {
    /// `https://www.vyber.se`: the issuer, and the origin of every
    /// endpoint.
    pub(crate) issuer: String,
    /// The site's host, which VyberWeb's `koppla` is on.
    pub(crate) host: String,
    pub(crate) secret: [u8; 32],
    /// Whether people log in to the site in a browser (SPEC-7.2.11): then
    /// they approve an assistant there (`connect.rs`).
    pub(crate) in_browser: bool,
}

impl Server {
    /// The MCP endpoint: the resource tokens are for.
    pub(crate) fn resource(&self) -> String {
        format!("{}{}", self.issuer, super::MCP_PATH)
    }

    /// Where the resource's metadata is.
    pub(crate) fn resource_metadata(&self) -> String {
        format!("{}{}{}", self.issuer, super::PRM_PATH, super::MCP_PATH)
    }

    /// The protected resource's metadata (RFC 9728).
    pub(crate) fn resource_document(&self) -> Reply {
        json_reply(
            200,
            &json!({
                "resource": self.resource(),
                "authorization_servers": [self.issuer],
                "scopes_supported": [SCOPE],
                "bearer_methods_supported": ["header"],
                "resource_name": "vyber.se",
            }),
        )
    }

    /// The authorization server's metadata (RFC 8414).
    pub(crate) fn server_document(&self) -> Reply {
        let at = |path: &str| format!("{}{path}", self.issuer);
        json_reply(
            200,
            &json!({
                "issuer": self.issuer,
                "authorization_endpoint": at(super::AUTHORIZE_PATH),
                "token_endpoint": at(super::TOKEN_PATH),
                "registration_endpoint": at(super::REGISTER_PATH),
                "response_types_supported": ["code"],
                "response_modes_supported": ["query"],
                "grant_types_supported": ["authorization_code", "refresh_token"],
                "code_challenge_methods_supported": ["S256"],
                "token_endpoint_auth_methods_supported": ["none"],
                "scopes_supported": [SCOPE, "offline_access"],
                "authorization_response_iss_parameter_supported": true,
                "client_id_metadata_document_supported": false,
                "service_documentation": at("/"),
            }),
        )
    }

    /// `POST /_vy/mcp/register` (RFC 7591): the client's id, which is what
    /// it registered under the site's MAC; nothing is kept.
    pub(crate) fn register(&self, body: &[u8], now: u64) -> Reply {
        let bad = |why: &str| oauth_error(400, "invalid_client_metadata", why);
        let Ok(v) = serde_json::from_slice::<Value>(body) else {
            return bad("the body is a JSON object");
        };
        let Some(o) = v.as_object() else {
            return bad("the body is a JSON object");
        };
        let Some(uris) = o.get("redirect_uris").and_then(Value::as_array) else {
            return oauth_error(400, "invalid_redirect_uri", "redirect_uris is a list");
        };
        let uris: Option<Vec<String>> = uris
            .iter()
            .map(|u| u.as_str().filter(|u| redirect_ok(u)).map(str::to_string))
            .collect();
        let Some(redirects) = uris.filter(|u| !u.is_empty() && u.len() <= MAX_REDIRECTS) else {
            return oauth_error(
                400,
                "invalid_redirect_uri",
                "1 to 4 redirect URIs, each https:// or http:// to loopback, without a fragment, at most 512 characters",
            );
        };
        for (key, allowed) in [
            ("grant_types", &["authorization_code", "refresh_token"][..]),
            ("response_types", &["code"][..]),
        ] {
            if let Some(list) = o.get(key) {
                let ok = list.as_array().is_some_and(|a| {
                    a.iter()
                        .all(|t| t.as_str().is_some_and(|t| allowed.contains(&t)))
                });
                if !ok {
                    return bad(&format!("{key} may be {}", allowed.join(", ")));
                }
            }
        }
        let name: String = o
            .get("client_name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_CLIENT_NAME)
            .collect();
        let client = Client {
            name,
            redirects,
            issued: now / 1000,
        };
        let id = client_id(&self.secret, &client);
        let mut answer = json!({
            "client_id": id,
            "client_id_issued_at": client.issued,
            "client_name": client.name,
            "redirect_uris": client.redirects,
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
        });
        if let Some(t) = o.get("application_type").and_then(Value::as_str) {
            if matches!(t, "web" | "native") {
                answer["application_type"] = t.into();
            }
        }
        json_reply(201, &answer)
    }

    /// The page for an error before a redirect URI is known to be the
    /// client's: said to the person, never sent anywhere.
    fn refused_here(why: &str) -> Reply {
        page(
            400,
            "Assistenten kan inte kopplas",
            &format!(
                "<p>Assistentens begäran går inte att godta: {}.</p>\n\
                 <p>Börja om i assistenten. Händer det igen är det assistentens fel, inte ditt.</p>\n",
                html::escape(why)
            ),
            false,
        )
    }

    /// An error for the client at `redirect`, before anyone has approved
    /// anything. A program on the person's own computer is told of it; a
    /// site is not sent to by itself: anyone registers a client here with
    /// an address of their own, and a link to this site that ends up there
    /// would be a way to lend its name (granskning 0151, fynd 4). The
    /// person sees where they would go, and goes there by a link.
    fn astray(&self, redirect: &str, state: Option<&str>, error: &str, what: &str) -> Reply {
        let fields = [("error", error), ("error_description", what)];
        let host = host_of(redirect).unwrap_or("");
        if is_loopback(host) {
            return self.back(redirect, state, &fields);
        }
        let (status, why) = match error {
            "temporarily_unavailable" => (
                503,
                "just nu väntar för många på att bli godkända. Försök igen om en stund",
            ),
            "server_error" => (503, "sajten kunde inte göra en kod just nu. Försök igen"),
            _ => (
                400,
                "begäran går inte att godta. Händer det igen är det assistentens fel, inte ditt",
            ),
        };
        let mut reply = page(
            status,
            "Assistenten kan inte kopplas",
            &format!(
                "<p>En assistent ({host}) vill kopplas till vyber.se, men {why}.</p>\n\
                 <p><a rel=\"noreferrer\" href=\"{url}\">Tillbaka till {host}</a></p>\n\
                 <p class=\"small\">{error}: {what}</p>\n",
                host = html::escape(host),
                url = html::escape(&self.way_back(redirect, state, &fields)),
                error = html::escape(error),
                what = html::escape(what),
            ),
            false,
        );
        if status == 503 {
            reply = reply.header("Retry-After", "60");
        }
        reply
    }

    /// The client's address with `fields`, the issuer and its state.
    fn way_back(&self, redirect: &str, state: Option<&str>, fields: &[(&str, &str)]) -> String {
        let mut url = String::from(redirect);
        url.push(if redirect.contains('?') { '&' } else { '?' });
        let mut all: Vec<(&str, &str)> = fields.to_vec();
        if let Some(s) = state {
            all.push(("state", s));
        }
        all.push(("iss", &self.issuer));
        let query: Vec<String> = all
            .iter()
            .map(|(k, v)| format!("{k}={}", form_encode(v)))
            .collect();
        url.push_str(&query.join("&"));
        url
    }

    /// Send the browser back to the client at `redirect` with `fields`, the
    /// issuer and the client's state.
    fn back(&self, redirect: &str, state: Option<&str>, fields: &[(&str, &str)]) -> Reply {
        let url = self.way_back(redirect, state, fields);
        Reply::new(302, Vec::new(), "text/plain; charset=utf-8")
            .header("Location", &url)
            .header("Cache-Control", "no-store")
            .header("Referrer-Policy", "no-referrer")
    }

    /// The request `handle` allowed in the browser it stands in, by `who`
    /// as its assistant `assistant`: where that browser goes with its code.
    pub(crate) fn allow(
        &self,
        inner: &mut Inner,
        handle: &[u8; 16],
        who: Who,
        assistant: [u8; 8],
        now: u64,
    ) -> Option<String> {
        inner.client_of(handle, now)?;
        let p = inner.pending.remove(handle)?;
        let text = inner.issue(&p, who, assistant, now + AUTH_CODE_MS)?;
        Some(self.way_back(&p.redirect, p.state.as_deref(), &[("code", &text)]))
    }

    /// The request `handle` answered with no: where the browser goes.
    pub(crate) fn deny(&self, inner: &mut Inner, handle: &[u8; 16]) -> Option<String> {
        let p = inner.pending.remove(handle)?;
        let fields = [
            ("error", "access_denied"),
            ("error_description", "the person said no"),
        ];
        Some(self.way_back(&p.redirect, p.state.as_deref(), &fields))
    }

    /// `GET /_vy/mcp/authorize?…`: the client's request tried and kept,
    /// and the browser sent on to the page for it; or `?request=<handle>`:
    /// the page, and once the code is approved the way back to the client
    /// with an authorization code: sent there when the client is a program
    /// on the person's own computer, and a link to it when it is a site.
    pub(crate) fn authorize(
        &self,
        inner: &mut Inner,
        query: &str,
        from: Option<IpAddr>,
        now: u64,
    ) -> Reply {
        inner.prune(now);
        let Some(q) = params(query) else {
            return Self::refused_here("en parameter är felskriven eller står två gånger");
        };
        if let Some(handle) = q.get("request") {
            return self.waiting(inner, handle, now);
        }
        let Some(client_id) = q.get("client_id") else {
            return Self::refused_here("den säger inte vilken assistent den är (client_id)");
        };
        let Some(client) = client_of(&self.secret, client_id) else {
            return Self::refused_here("sajten känner inte assistenten (client_id)");
        };
        let redirect = match q.get("redirect_uri") {
            Some(r) => client
                .redirects
                .iter()
                .any(|reg| redirect_matches(reg, r))
                .then(|| r.clone()),
            // One registered: that one (OAuth 2.1, section 2.3.2), unless
            // it is loopback, whose port is the client's to say.
            None if client.redirects.len() == 1 => {
                let only = &client.redirects[0];
                host_of(only)
                    .filter(|h| !is_loopback(h))
                    .map(|_| only.clone())
            }
            None => None,
        };
        let Some(redirect) = redirect else {
            return Self::refused_here(
                "adressen den vill bli skickad tillbaka till är inte en den har registrerat",
            );
        };
        let state = q.get("state").map(String::as_str);
        let error = |e: &str, d: &str| self.astray(&redirect, state, e, d);
        if q.get("response_type").map(String::as_str) != Some("code") {
            return error("unsupported_response_type", "response_type is code");
        }
        let Some(challenge) = q.get("code_challenge").filter(|c| challenge_ok(c)) else {
            return error("invalid_request", "code_challenge (PKCE, S256) is needed");
        };
        if q.get("code_challenge_method").map(String::as_str) != Some("S256") {
            return error("invalid_request", "code_challenge_method is S256");
        }
        if let Some(resource) = q.get("resource") {
            if resource.trim_end_matches('/') != self.resource() {
                return error("invalid_target", "the resource is this site's /_vy/mcp");
            }
        }
        if inner.pending.len() >= PENDING_MAX {
            return error(
                "temporarily_unavailable",
                "too many wait for a person: try again shortly",
            );
        }
        let net = from.map(network);
        if inner
            .pending
            .values()
            .filter(|p| p.from.map(network) == net)
            .count()
            >= PENDING_PER_ADDRESS
        {
            return error(
                "temporarily_unavailable",
                "too many wait from this address: try again shortly",
            );
        }
        let mut handle = [0u8; 16];
        if getrandom::getrandom(&mut handle).is_err() {
            return error("server_error", "no randomness");
        }
        let code = loop {
            let mut code = [0u8; CODE_LEN];
            if getrandom::getrandom(&mut code).is_err() {
                return error("server_error", "no randomness");
            }
            for c in &mut code {
                *c = CODE_ALPHABET[usize::from(*c & 31)];
            }
            if !inner.pending.values().any(|p| p.code == code) {
                break code;
            }
        };
        let recipient = host_of(&redirect).unwrap_or("").to_string();
        inner.pending.insert(
            handle,
            Pending {
                client_id: client_id.clone(),
                redirect,
                recipient,
                state: state.map(str::to_string),
                challenge: challenge.clone(),
                created: now,
                from,
                code,
                approved: None,
            },
        );
        let handle = vy_manifest::hex(&handle);
        let to = if self.in_browser {
            format!("{}/logga-in?assistent={handle}", self.issuer)
        } else {
            format!("{}{}?request={handle}", self.issuer, super::AUTHORIZE_PATH)
        };
        Reply::new(303, Vec::new(), "text/plain; charset=utf-8")
            .header("Location", &to)
            .header("Cache-Control", "no-store")
    }

    /// The page for the request `handle`.
    fn waiting(&self, inner: &mut Inner, handle: &str, now: u64) -> Reply {
        let gone = || {
            page(
                410,
                "Koden gäller inte längre",
                "<p>Den godkändes inte i tid, eller så har assistenten redan fått svar. Börja om i assistenten.</p>\n",
                false,
            )
        };
        let Some(key) = vy_manifest::from_hex::<16>(handle) else {
            return gone();
        };
        let Some(p) = inner.pending.get(&key) else {
            return gone();
        };
        let Some((who, assistant)) = p.approved.clone() else {
            let koppla = format!("vy://{}/koppla", self.host);
            let body = format!(
                "<p>En assistent ({recipient}) vill bygga och publicera sidor åt dig på vyber.se.</p>\n\
                 <p>Godkänn den i VyberWeb: öppna <a href=\"{k}\">{k}</a>, skriv koden och tryck på Granska koden och sedan Godkänn. Där ser du vad du godkänner.</p>\n\
                 <p class=\"code\">{code}</p>\n\
                 <p class=\"small\">Koden gäller i tio minuter. Den här sidan säger till när koden är godkänd. \
                 Ingen från vyber.se ber dig om koden, och här skriver du aldrig något lösenord. \
                 Har du inte själv bett en assistent koppla sig, stäng sidan.</p>\n",
                recipient = html::escape(&p.recipient),
                k = html::escape(&koppla),
                code = shown(&p.code),
            );
            return page(200, "Koppla en assistent till vyber.se", &body, true);
        };
        // Approved: the way back, with a code, this once.
        let Some(p) = inner.pending.remove(&key) else {
            return gone();
        };
        let home = is_loopback(&p.recipient);
        let holds = if home {
            AUTH_CODE_MS
        } else {
            AUTH_CODE_LINK_MS
        };
        let Some(text) = inner.issue(&p, who, assistant, now + holds) else {
            return page(
                503,
                "Försök igen",
                "<p>Sajten kunde inte göra en kod just nu.</p>\n",
                true,
            );
        };
        let fields = [("code", text.as_str())];
        if home {
            return self.back(&p.redirect, p.state.as_deref(), &fields);
        }
        // To a site by a link, as in `astray`: whoever has an account may
        // approve a request of their own and hand its page to another, who
        // would be sent on from here to wherever that one likes (granskning
        // 0188, fynd 1).
        page(
            200,
            "Assistenten är godkänd",
            &format!(
                "<p>Gå tillbaka till {host}, så är assistenten kopplad.</p>\n\
                 <p><a rel=\"noreferrer\" href=\"{url}\">Tillbaka till {host}</a></p>\n\
                 <p class=\"small\">Länken gäller en gång, i tio minuter. Kom du hit genom en länk från någon annan, \
                 och inte från din egen assistent, stäng sidan.</p>\n",
                host = html::escape(&p.recipient),
                url = html::escape(&self.way_back(&p.redirect, p.state.as_deref(), &fields)),
            ),
            false,
        )
    }

    /// `POST /_vy/mcp/token` with a form (RFC 6749, section 4.1.3 and 6).
    pub(crate) fn token(&self, inner: &mut Inner, sidor: &Sidor, body: &[u8], now: u64) -> Reply {
        inner.prune(now);
        let Some(form) = std::str::from_utf8(body).ok().and_then(params) else {
            return oauth_error(
                400,
                "invalid_request",
                "the body is a form, each parameter once",
            );
        };
        let get = |k: &str| form.get(k).map(String::as_str);
        if let Some(resource) = get("resource") {
            if resource.trim_end_matches('/') != self.resource() {
                return oauth_error(
                    400,
                    "invalid_target",
                    "the resource is this site's /_vy/mcp",
                );
            }
        }
        let issued = match get("grant_type") {
            Some("authorization_code") => {
                let (Some(code), Some(verifier)) = (get("code"), get("code_verifier")) else {
                    return oauth_error(
                        400,
                        "invalid_request",
                        "code and code_verifier are needed",
                    );
                };
                let h = Hash::of(code.as_bytes()).0;
                let Some(i) = inner.codes.get_mut(&h) else {
                    return oauth_error(
                        400,
                        "invalid_grant",
                        "the code is not known, or it is over",
                    );
                };
                if i.spent {
                    // A code used twice: whatever its first use gave is
                    // taken back (OAuth 2.1, section 4.1.3).
                    let (uid, id) = (i.who.uid, i.assistant);
                    inner.codes.remove(&h);
                    sidor.assistant_remove(&uid, &id);
                    return oauth_error(
                        400,
                        "invalid_grant",
                        "the code was used already: the assistant is removed",
                    );
                }
                if now >= i.until {
                    return oauth_error(400, "invalid_grant", "the code is over");
                }
                if get("client_id").is_some_and(|c| c != i.client_id) {
                    return oauth_error(400, "invalid_grant", "the code is another client's");
                }
                if get("redirect_uri").is_some_and(|r| r != i.redirect) {
                    return oauth_error(400, "invalid_grant", "the redirect URI is not the code's");
                }
                if !pkce_holds(verifier, &i.challenge) {
                    return oauth_error(400, "invalid_grant", "the code_verifier does not hold");
                }
                i.spent = true;
                let (uid, id, client) = (i.who.uid, i.assistant, i.client_id.clone());
                sidor
                    .assistant_tokens(&uid, &id, &client, now)
                    .ok_or("the assistant is gone: it was removed, or the account may not publish")
            }
            Some("refresh_token") => {
                let Some(refresh) = get("refresh_token") else {
                    return oauth_error(400, "invalid_request", "refresh_token is needed");
                };
                sidor.assistant_refresh(refresh, get("client_id"), now)
            }
            Some(_) => {
                return oauth_error(
                    400,
                    "unsupported_grant_type",
                    "authorization_code or refresh_token",
                )
            }
            None => return oauth_error(400, "invalid_request", "grant_type is needed"),
        };
        match issued {
            Ok(t) => json_reply(
                200,
                &json!({
                    "access_token": t.access,
                    "token_type": "Bearer",
                    "expires_in": t.expires_in,
                    "refresh_token": t.refresh,
                    "scope": SCOPE,
                }),
            )
            .header("Pragma", "no-cache"),
            Err(why) => oauth_error(400, "invalid_grant", why),
        }
    }
}

impl Inner {
    /// Forget what is over.
    pub(crate) fn prune(&mut self, now: u64) {
        self.pending.retain(|_, p| p.created + PENDING_MS > now);
        self.codes.retain(|_, c| c.until > now);
    }

    /// Who the request `handle` is from, waiting and not yet approved: the
    /// host its tokens go to, as a person is shown it.
    pub(crate) fn asks(&mut self, handle: &[u8; 16], now: u64) -> Option<String> {
        Some(self.client_of(handle, now)?.0)
    }

    /// Where on that host its answer goes: what tells the assistant itself
    /// from another page of its host's (granskning 0206, fynd 12).
    pub(crate) fn callback(&self, handle: &[u8; 16]) -> Option<String> {
        let uri = &self.pending.get(handle)?.redirect;
        let (_, rest) = uri.split_once("://")?;
        Some(
            rest.find('/')
                .map_or(String::new(), |at| rest[at..].to_string()),
        )
    }

    /// That, and the client's id.
    pub(crate) fn client_of(&mut self, handle: &[u8; 16], now: u64) -> Option<(String, String)> {
        self.prune(now);
        self.pending
            .get(handle)
            .filter(|p| p.approved.is_none())
            .map(|p| (p.recipient.clone(), p.client_id.clone()))
    }

    /// An authorization code for the request `p`, approved by `who` as its
    /// assistant `assistant`, that holds until `until`.
    fn issue(&mut self, p: &Pending, who: Who, assistant: [u8; 8], until: u64) -> Option<String> {
        let mut code = [0u8; 32];
        getrandom::getrandom(&mut code).ok()?;
        let text = format!("vyac_{}", vy_manifest::hex(&code));
        self.codes.insert(
            Hash::of(text.as_bytes()).0,
            Issued {
                who,
                assistant,
                client_id: p.client_id.clone(),
                redirect: p.redirect.clone(),
                challenge: p.challenge.clone(),
                until,
                spent: false,
            },
        );
        Some(text)
    }

    /// The request whose code is `code`, waiting and not yet approved.
    pub(crate) fn waiting_for(&mut self, code: &[u8], now: u64) -> Option<&mut Pending> {
        self.prune(now);
        self.pending
            .values_mut()
            .find(|p| p.approved.is_none() && same(&p.code, code))
    }

    /// The request with code `code`, approved by `who` as its assistant
    /// `assistant`: its page sends the browser back with a code.
    pub(crate) fn approve(&mut self, code: &[u8], who: Who, assistant: [u8; 8], now: u64) -> bool {
        match self.waiting_for(code, now) {
            Some(p) => {
                p.approved = Some((who, assistant));
                true
            }
            None => false,
        }
    }

    /// How many requests wait, for the tests.
    #[cfg(test)]
    pub(crate) fn pending(&self) -> usize {
        self.pending.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 4231, test case 2, and a key of 32 bytes (case 1's 20 bytes of
    /// 0x0b, padded as HMAC pads them).
    #[test]
    fn hmac_is_hmac_sha256() {
        assert_eq!(
            vy_manifest::hex(&hmac(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        assert_eq!(
            vy_manifest::hex(&hmac(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    /// RFC 7636, appendix B.
    #[test]
    fn pkce_s256() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let challenge = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert!(pkce_holds(verifier, challenge));
        assert!(!pkce_holds(
            verifier,
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cN"
        ));
        assert!(!pkce_holds("short", challenge));
        assert!(challenge_ok(challenge));
        assert!(!challenge_ok("E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-c="));
    }

    #[test]
    fn base64url_both_ways() {
        for bytes in [&b""[..], b"f", b"fo", b"foo", &[0xfb, 0xff, 0xfe]] {
            assert_eq!(from_b64url(&b64url(bytes)).unwrap(), bytes);
        }
        assert_eq!(b64url(&[0xfb, 0xff]), "-_8");
        assert!(from_b64url("+/8=").is_none());
    }

    /// A client's id holds what it registered, and only the site makes
    /// one: another secret, or a byte changed, and it is no client's.
    #[test]
    fn a_client_id_is_the_sites_word() {
        let client = Client {
            name: "Claude".into(),
            redirects: vec!["https://claude.ai/api/mcp/auth_callback".into()],
            issued: 1_800_000_000,
        };
        let id = client_id(&[7; 32], &client);
        assert!(id.len() < 300, "{id}");
        assert_eq!(client_of(&[7; 32], &id), Some(client.clone()));
        assert_eq!(client_of(&[8; 32], &id), None);
        let mut changed = id.clone().into_bytes();
        let at = CLIENT_PREFIX.len() + 3;
        changed[at] = if changed[at] == b'A' { b'B' } else { b'A' };
        assert_eq!(
            client_of(&[7; 32], &String::from_utf8(changed).unwrap()),
            None
        );
        assert_eq!(client_of(&[7; 32], "vyc1.e30.AAAA"), None);
    }

    #[test]
    fn redirect_uris() {
        for ok in [
            "https://claude.ai/api/mcp/auth_callback",
            "https://chatgpt.com/connector_platform_oauth_redirect",
            "http://localhost:3118/callback",
            "http://127.0.0.1/callback",
            "http://[::1]:8080/cb?x=1",
        ] {
            assert!(redirect_ok(ok), "{ok}");
        }
        for bad in [
            "http://claude.ai/cb",
            "https://claude.ai/cb#frag",
            "https://user@claude.ai/cb",
            "javascript:alert(1)",
            "cursor://callback",
            "https://claude.ai/a b",
            "https:///cb",
            "",
        ] {
            assert!(!redirect_ok(bad), "{bad}");
        }
        assert!(redirect_matches(
            "http://localhost/callback",
            "http://localhost:3118/callback"
        ));
        assert!(redirect_matches(
            "http://127.0.0.1:1/callback",
            "http://127.0.0.1:3118/callback"
        ));
        assert!(!redirect_matches(
            "http://localhost/callback",
            "http://localhost:3118/other"
        ));
        assert!(!redirect_matches(
            "http://localhost/callback",
            "http://127.0.0.1:3118/callback"
        ));
        assert!(!redirect_matches(
            "https://claude.ai/api/mcp/auth_callback",
            "https://claude.ai:444/api/mcp/auth_callback"
        ));
        assert_eq!(host_of("https://claude.ai/x"), Some("claude.ai"));
        assert_eq!(host_of("http://[::1]:80/x"), Some("[::1]"));
    }

    #[test]
    fn forms_and_queries() {
        let p = params("a=1&b=x%20y+z&c=").unwrap();
        assert_eq!(p["b"], "x y z");
        assert_eq!(p["c"], "");
        assert!(params("a=1&a=2").is_none());
        assert!(params("a=%zz").is_none());
        assert_eq!(form_encode("a b&c=é"), "a%20b%26c%3D%C3%A9");
    }

    #[test]
    fn networks_are_counted_as_the_id_service_counts_them() {
        let a: IpAddr = "2001:db8:1:2:3:4:5:6".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:ffff::1".parse().unwrap();
        assert_eq!(network(a), network(b));
        let v4: IpAddr = "::ffff:10.0.0.1".parse().unwrap();
        assert_eq!(network(v4), "10.0.0.1".parse::<IpAddr>().unwrap());
    }
}
