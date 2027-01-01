//! The connector for assistants end to end (`docs/bygg/README.md`, steg 3;
//! `docs/reviews/hotanalys-mcp-koppling.md`): a site on loopback that is an
//! ID service with users' pages and builds (by a service that answers as
//! `vy-bygg` does without building anything), and a client that does what
//! claude.ai does, over HTTP: it is refused and told where the metadata is,
//! reads it, registers (DCR), sends the person's browser to the page with
//! the code, and while that page waits, the person approves the code as
//! `koppla` does in VyberWeb (an assertion over a nonce, to
//! `/_vy/id/webb-code` and `/_vy/id/webb-approve`). The client then trades
//! the code and its PKCE verifier for tokens, refreshes them, and calls the
//! tools in both eras of MCP.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use vy_bygg::wire::{Built, Request};
use vy_id::client::{self, Identity, Transport};
use vy_manifest::{Hash, Package, MEDIA_PACKAGE};
use vy_serve::{
    mcp_b64url, start, token_text, Config, Handle, WebbIssuerKey, MCP_AS_PATH, MCP_AUTHORIZE_PATH,
    MCP_PATH, MCP_PRM_PATH, MCP_REGISTER_PATH, MCP_TOKEN_PATH, SIDOR_MAX_ASSISTANTS, SIDOR_PREFIX,
    SIDOR_TOKEN,
};

const ZONE: &str = "sidor.vy.test";
const PASSWORD: &str = "en lång fras om älgar";
const CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";
const MODULE_WAT: &str = r#"(module (memory (export "memory") 2)
    (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
    (func (export "vy_frame") (param i32) (result i32) i32.const 0)
    (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#;
const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\nnot really";
const WEBB_SEED: [u8; 32] = [9; 32];

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-serve-mcp-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A build service that answers as `vy-bygg` does, and counts its builds.
fn fake() -> (u16, Arc<AtomicUsize>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let builds = Arc::new(AtomicUsize::new(0));
    let b = Arc::clone(&builds);
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let answer = match (request.method().as_str(), request.url()) {
                ("GET", "/health") => br#"{"ready": true, "sdk": "test"}"#.to_vec(),
                ("POST", "/build") => {
                    let mut body = Vec::new();
                    request.as_reader().read_to_end(&mut body).unwrap();
                    Request::from_json(&body).expect("the site sends what holds");
                    b.fetch_add(1, Ordering::SeqCst);
                    Built {
                        ok: true,
                        sdk: "test".into(),
                        log: "   Compiling page v0.1.0 (/page)\n".into(),
                        abi: "ABI 1.0: OK".into(),
                        frames: "frames: 2 run headless".into(),
                        seconds: 0.1,
                        module: Some(wat::parse_str(MODULE_WAT).unwrap()),
                        preview: Some(PICTURE.to_vec()),
                    }
                    .to_json()
                }
                _ => b"{}".to_vec(),
            };
            let _ = request.respond(tiny_http::Response::from_data(answer));
        }
    });
    (port, builds)
}

/// The site, with builds unless `bygg` is `None`.
fn site(name: &str, bygg: Option<u16>, blocked: &[&str]) -> (Handle, PathBuf) {
    let dir = temp_dir(name);
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    let server = start(
        Config {
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            sidor_blocked: blocked.iter().map(|b| b.to_string()).collect(),
            bygg_url: bygg.map(|p| format!("http://127.0.0.1:{p}")),
            webb_issuer_key: Some(WebbIssuerKey::from_seed(WEBB_SEED)),
            ..Config::local(&pages)
        },
        false,
    )
    .unwrap();
    (server, dir)
}

/// A server on loopback: one in this process, or the binary.
trait Port {
    fn port(&self) -> u16;
}

impl Port for Handle {
    fn port(&self) -> u16 {
        Handle::port(self)
    }
}

/// The binary, on its port.
struct Bin(u16);

impl Port for Bin {
    fn port(&self) -> u16 {
        self.0
    }
}

/// What the site answered over HTTP.
#[derive(Debug)]
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Answer {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    fn json(&self) -> serde_json::Value {
        serde_json::from_slice(&self.body)
            .unwrap_or_else(|_| panic!("{} {}", self.status, String::from_utf8_lossy(&self.body)))
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// One request over a connection of its own, as a client sends it: no
/// redirect followed, every header of the answer kept.
fn http(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Answer {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    head.push_str("\r\n");
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut all = Vec::new();
    let _ = s.read_to_end(&mut all);
    let split = all
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("an answer has a head");
    let head = String::from_utf8_lossy(&all[..split]).into_owned();
    let mut lines = head.split("\r\n");
    let status = lines
        .next()
        .and_then(|l| l.split(' ').nth(1))
        .and_then(|s| s.parse().ok())
        .unwrap();
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    let mut body = all[split + 4..].to_vec();
    if headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("Transfer-Encoding") && v.contains("chunked"))
    {
        let mut out = Vec::new();
        let mut rest = &body[..];
        loop {
            let line_end = rest.windows(2).position(|w| w == b"\r\n").unwrap();
            let n =
                usize::from_str_radix(std::str::from_utf8(&rest[..line_end]).unwrap().trim(), 16)
                    .unwrap();
            if n == 0 {
                break;
            }
            out.extend_from_slice(&rest[line_end + 2..line_end + 2 + n]);
            rest = &rest[line_end + 2 + n + 2..];
        }
        body = out;
    }
    Answer {
        status,
        headers,
        body,
    }
}

/// The ID service, reached as a client reaches it (`vy_id::client`).
struct Direct<'a>(&'a dyn Port);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let a = http(
            self.0.port(),
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            &[],
            body,
        );
        Ok((a.status, a.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        Ok(http(self.0.port(), "GET", vy_id::WELL_KNOWN, &[], b"").text())
    }
}

fn host(server: &dyn Port) -> String {
    format!("localhost:{}", server.port())
}

fn issuer(server: &dyn Port) -> String {
    format!("http://{}", host(server))
}

/// An account `name`, as a client makes one: the identity VyberWeb holds.
fn account(server: &dyn Port, name: &str) -> Identity {
    client::register(&mut Direct(server), &host(server), name, PASSWORD, now_s()).unwrap()
}

/// A nonce of the site's ID service, and `who`'s assertion over it for the
/// site's origin: what `koppla` sends after the version and the code.
fn asserted(server: &dyn Port, who: &Identity) -> Vec<u8> {
    let nonce = client::challenge(&mut Direct(server)).unwrap();
    let assertion = who
        .assert(&format!("vy://{}", host(server)), &nonce)
        .unwrap();
    [&nonce[..], &assertion].concat()
}

/// What claude.ai does first: register, and send the browser to the page.
struct Begun {
    client_id: String,
    verifier: String,
    page: String,
    code: String,
}

fn register(server: &dyn Port, redirect: &str) -> String {
    let a = http(
        server.port(),
        "POST",
        MCP_REGISTER_PATH,
        &[("Content-Type", "application/json")],
        serde_json::json!({
            "client_name": "Claude",
            "redirect_uris": [redirect],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": "none",
        })
        .to_string()
        .as_bytes(),
    );
    assert_eq!(a.status, 201, "{}", a.text());
    let v = a.json();
    assert_eq!(v["token_endpoint_auth_method"], "none");
    assert_eq!(v["redirect_uris"][0], redirect);
    v["client_id"].as_str().unwrap().to_string()
}

fn begin(server: &dyn Port, redirect: &str) -> Begun {
    let client_id = register(server, redirect);
    begin_with(server, client_id, redirect)
}

/// The client `client_id` sends the browser to the page, to be called back
/// at `redirect`.
fn begin_with(server: &dyn Port, client_id: String, redirect: &str) -> Begun {
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).unwrap();
    let verifier = mcp_b64url(&seed);
    let challenge = mcp_b64url(&Hash::of(verifier.as_bytes()).0);
    let q = |s: &str| vy_serve_form(s);
    let url = format!(
        "{MCP_AUTHORIZE_PATH}?response_type=code&client_id={}&redirect_uri={}&state=s%C3%A5+x&code_challenge={challenge}&code_challenge_method=S256&scope=vy&resource={}",
        q(&client_id),
        q(redirect),
        q(&format!("{}{MCP_PATH}", issuer(server)))
    );
    let a = http(server.port(), "GET", &url, &[], b"");
    assert_eq!(a.status, 303, "{}", a.text());
    let page = a
        .header("Location")
        .unwrap()
        .strip_prefix(&issuer(server))
        .unwrap()
        .to_string();
    assert!(
        page.starts_with(&format!("{MCP_AUTHORIZE_PATH}?request=")),
        "{page}"
    );
    let shown = http(server.port(), "GET", &page, &[], b"");
    assert_eq!(shown.status, 200);
    let html = shown.text();
    let code = html
        .split("<p class=\"code\">")
        .nth(1)
        .and_then(|r| r.split("</p>").next())
        .unwrap()
        .replace(' ', "");
    assert_eq!(code.len(), 8, "{code}");
    Begun {
        client_id,
        verifier,
        page,
        code,
    }
}

fn vy_serve_form(s: &str) -> String {
    vy_serve::mcp_form_encode(s)
}

/// What `koppla` does with a code: granskar it, then approves it, each with
/// an assertion of its own. The answers.
fn approve(server: &dyn Port, who: &Identity, code: &str) -> (Answer, Answer) {
    let inspect = http(
        server.port(),
        "POST",
        &format!("{}webb-code", vy_id::PREFIX),
        &[],
        &[&[1u8][..], code.as_bytes(), &asserted(server, who)].concat(),
    );
    let approve = http(
        server.port(),
        "POST",
        &format!("{}webb-approve", vy_id::PREFIX),
        &[],
        &[&[1u8][..], code.as_bytes(), &asserted(server, who)].concat(),
    );
    (inspect, approve)
}

/// Where the browser goes with the code once `redirect`'s request is
/// approved: by itself to a program on the person's own computer, and to a
/// site only by the link on the page (granskning 0188, fynd 1).
fn way_back(a: &Answer, redirect: &str) -> String {
    let home = ["http://localhost", "http://127.0.0.1", "http://[::1]"];
    if home.iter().any(|h| redirect.starts_with(h)) {
        assert_eq!(a.status, 302, "{}", a.text());
        return a.header("Location").unwrap().to_string();
    }
    let said = a.text();
    assert_eq!((a.status, a.header("Location")), (200, None), "{said}");
    let from = said.split("<a rel=\"noreferrer\" href=\"").nth(1).unwrap();
    from.split('"').next().unwrap().replace("&amp;", "&")
}

/// The tokens of an assistant: access, refresh.
fn trade(server: &dyn Port, b: &Begun, redirect: &str) -> (String, String) {
    let back = http(server.port(), "GET", &b.page, &[], b"");
    let location = way_back(&back, redirect);
    let query = location.strip_prefix(&format!("{redirect}?")).unwrap();
    let q: HashMap<String, String> = query
        .split('&')
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap();
            (k.to_string(), vy_serve::mcp_form_decode(v).unwrap())
        })
        .collect();
    assert_eq!(q["state"], "så x");
    assert_eq!(q["iss"], issuer(server));
    let form = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}&resource={}",
        q["code"],
        vy_serve_form(redirect),
        vy_serve_form(&b.client_id),
        b.verifier,
        vy_serve_form(&format!("{}{MCP_PATH}", issuer(server)))
    );
    let t = token(server, &form);
    assert_eq!(t.status, 200, "{}", t.text());
    let v = t.json();
    assert_eq!(v["token_type"], "Bearer");
    assert_eq!(v["expires_in"], 3600);
    assert!(t.header("Cache-Control").unwrap().contains("no-store"));
    (
        v["access_token"].as_str().unwrap().to_string(),
        v["refresh_token"].as_str().unwrap().to_string(),
    )
}

fn token(server: &dyn Port, form: &str) -> Answer {
    http(
        server.port(),
        "POST",
        MCP_TOKEN_PATH,
        &[("Content-Type", "application/x-www-form-urlencoded")],
        form.as_bytes(),
    )
}

/// An assistant connected for `who`, start to end: its tokens.
fn connect(server: &dyn Port, who: &Identity) -> (String, String) {
    let b = begin(server, CALLBACK);
    let (inspect, ok) = approve(server, who, &b.code);
    assert_eq!(inspect.status, 200, "{}", inspect.text());
    assert_eq!(ok.status, 200, "{}", ok.text());
    trade(server, &b, CALLBACK)
}

/// A call to the MCP endpoint, in the legacy era (no `_meta`).
fn call(server: &dyn Port, access: &str, message: serde_json::Value) -> Answer {
    let auth = format!("Bearer {access}");
    http(
        server.port(),
        "POST",
        MCP_PATH,
        &[
            ("Authorization", &auth),
            ("Content-Type", "application/json"),
            ("Accept", "application/json, text/event-stream"),
            ("MCP-Protocol-Version", "2025-11-25"),
        ],
        message.to_string().as_bytes(),
    )
}

fn tool(server: &dyn Port, access: &str, name: &str, args: serde_json::Value) -> serde_json::Value {
    let a = call(
        server,
        access,
        serde_json::json!({"jsonrpc": "2.0", "id": 7, "method": "tools/call", "params": {"name": name, "arguments": args}}),
    );
    assert_eq!(a.status, 200, "{}", a.text());
    let v = a.json();
    assert_eq!(v["id"], 7);
    v["result"].clone()
}

fn first_text(result: &serde_json::Value) -> String {
    result["content"][0]["text"].as_str().unwrap().to_string()
}

fn hello_files() -> serde_json::Value {
    let v: serde_json::Value = serde_json::from_slice(&vy_bygg::hello().to_json()).unwrap();
    v["files"].clone()
}

/// The publicera page's session for `who`: its ticket, and the state.
fn publicera(server: &dyn Port, who: &Identity) -> ([u8; 32], Vec<u8>) {
    let a = http(
        server.port(),
        "POST",
        &format!("{SIDOR_PREFIX}open"),
        &[],
        &[&[1u8][..], &asserted(server, who)].concat(),
    );
    assert_eq!(a.status, 200, "{}", a.text());
    (a.body[1..33].try_into().unwrap(), a.body[33..].to_vec())
}

/// The assistants at the end of a state: (id, the host its tokens go to).
fn assistants_in(state: &[u8]) -> Vec<([u8; 8], String)> {
    // The host's label and the zone, the flags, the key, the keys, the
    // pages, and then the assistants.
    let mut at = 0;
    at += 1 + usize::from(state[at]);
    at += 1 + usize::from(state[at]);
    at += 1;
    at += if state[at] == 1 { 33 } else { 1 };
    at += 1 + usize::from(state[at]) * 24;
    let pages = usize::from(state[at]);
    at += 1;
    for _ in 0..pages {
        at += 1 + usize::from(state[at]) + 12;
    }
    let n = usize::from(state[at]);
    at += 1;
    let mut out = Vec::new();
    for _ in 0..n {
        let id: [u8; 8] = state[at..at + 8].try_into().unwrap();
        at += 24;
        let len = usize::from(state[at]);
        out.push((
            id,
            String::from_utf8(state[at + 1..at + 1 + len].to_vec()).unwrap(),
        ));
        at += 1 + len;
    }
    assert_eq!(at, state.len());
    out
}

/// The whole way, as claude.ai and a person in VyberWeb go it: refused
/// and told where to look, the metadata, registration, the page with the
/// code, the code approved with what it approves shown first, the code
/// traded for tokens with PKCE, and the tools called, three of them only
/// reading.
#[test]
fn an_assistant_is_connected_with_a_code_and_calls_the_tools() {
    let (bygg, builds) = fake();
    let (server, dir) = site("flow", Some(bygg), &[]);
    let port = server.port();
    let who = account(&server, "ada_l");

    // Refused, and told where the metadata is.
    let a = http(
        port,
        "POST",
        MCP_PATH,
        &[],
        br#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#,
    );
    assert_eq!(a.status, 401);
    let challenge = a.header("WWW-Authenticate").unwrap();
    let prm_url = format!("{}{MCP_PRM_PATH}{MCP_PATH}", issuer(&server));
    assert!(
        challenge.starts_with(&format!("Bearer resource_metadata=\"{prm_url}\"")),
        "{challenge}"
    );
    // The resource's metadata, at the endpoint's path and at the root.
    for path in [
        format!("{MCP_PRM_PATH}{MCP_PATH}"),
        MCP_PRM_PATH.to_string(),
    ] {
        let v = http(port, "GET", &path, &[], b"").json();
        assert_eq!(v["resource"], format!("{}{MCP_PATH}", issuer(&server)));
        assert_eq!(v["authorization_servers"][0], issuer(&server));
    }
    let v = http(port, "GET", MCP_AS_PATH, &[], b"").json();
    assert_eq!(v["issuer"], issuer(&server));
    assert_eq!(v["code_challenge_methods_supported"][0], "S256");
    assert_eq!(
        v["registration_endpoint"],
        format!("{}{MCP_REGISTER_PATH}", issuer(&server))
    );
    assert_eq!(v["token_endpoint_auth_methods_supported"][0], "none");
    assert_eq!(v["authorization_response_iss_parameter_supported"], true);

    // The page for the person: no script, in no frame, reloads itself.
    let b = begin(&server, CALLBACK);
    let shown = http(port, "GET", &b.page, &[], b"");
    let csp = shown.header("Content-Security-Policy").unwrap();
    assert!(csp.contains("frame-ancestors 'none'") && csp.contains("default-src 'none'"));
    assert_eq!(shown.header("X-Frame-Options"), Some("DENY"));
    let html = shown.text();
    assert!(html.contains("<meta http-equiv=\"refresh\""));
    assert!(!html.contains("<script") && !html.contains("<form") && !html.contains("<input"));
    assert!(html.contains("claude.ai") && html.contains("/koppla"));

    // Granskad in VyberWeb: who gets it, and where it may publish.
    let (inspect, ok) = approve(&server, &who, &b.code);
    assert_eq!(inspect.status, 200, "{}", inspect.text());
    let i = &inspect.body;
    assert_eq!(i[0], 1);
    assert_eq!(i[5], 1, "from the same network");
    assert_eq!(i[6], 1, "an assistant's code");
    let client_len = usize::from(i[7]);
    assert_eq!(&i[8..8 + client_len], b"claude.ai");
    let host_len = usize::from(i[8 + client_len]);
    assert_eq!(
        &i[9 + client_len..9 + client_len + host_len],
        format!("ada-l.{ZONE}").as_bytes()
    );
    assert_eq!(ok.status, 200, "{}", ok.text());
    assert_eq!(ok.body, [1, 1]);
    // Approved once: the code is no assistant's any more.
    let (again, _) = approve(&server, &who, &b.code);
    assert_ne!(again.status, 200);

    let (access, refresh) = trade(&server, &b, CALLBACK);
    assert!(access.starts_with("vyat_") && refresh.starts_with("vyrt_"));

    // The legacy era: initialize, a notification, the tools.
    let init = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "test", "version": "1"}}}),
    );
    assert_eq!(init.status, 200, "{}", init.text());
    let v = init.json();
    assert_eq!(v["result"]["protocolVersion"], "2025-11-25");
    assert!(v["result"]["capabilities"]["tools"].is_object());
    assert!(v["result"]["instructions"]
        .as_str()
        .unwrap()
        .contains("vy_build"));
    assert_eq!(init.header("Mcp-Session-Id"), None);
    let note = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
    );
    assert_eq!(note.status, 202);
    assert!(note.body.is_empty());
    let list = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
    )
    .json();
    assert_eq!(list["result"]["tools"].as_array().unwrap().len(), 7);

    // The handbook, a part at a time.
    let index = first_text(&tool(
        &server,
        &access,
        "vy_handbook",
        serde_json::json!({}),
    ));
    assert!(index.contains("Delarna") && index.contains("vy_handbook, part 1 to 18"));
    let two = tool(
        &server,
        &access,
        "vy_handbook",
        serde_json::json!({"part": 2}),
    );
    assert!(first_text(&two).starts_with("# Del 2:"));
    assert_eq!(
        tool(
            &server,
            &access,
            "vy_handbook",
            serde_json::json!({"part": 99})
        )["isError"],
        true
    );

    // A new page's files are the template's, and build as they are.
    let new = tool(
        &server,
        &access,
        "vy_new_page",
        serde_json::json!({"name": "min-sida"}),
    );
    let files: serde_json::Value = serde_json::from_str(&first_text(&new)).unwrap();
    assert!(files["files"]["src/lib.rs"]
        .as_str()
        .unwrap()
        .starts_with("//! min-sida"));
    assert!(files["files"]["manifest.json"]
        .as_str()
        .unwrap()
        .contains("Min sida"));
    let pages: serde_json::Value = serde_json::from_str(&first_text(&tool(
        &server,
        &access,
        "vy_pages",
        serde_json::json!({}),
    )))
    .unwrap();
    assert_eq!(pages["host"], format!("ada-l.{ZONE}"));
    assert_eq!(pages["pages"].as_array().unwrap().len(), 0);

    // Built: the checks, and the picture as an image.
    let built = tool(
        &server,
        &access,
        "vy_build",
        serde_json::json!({"files": files["files"]}),
    );
    assert_eq!(built["isError"], false, "{built}");
    let text = first_text(&built);
    assert!(
        text.contains("ABI 1.0: OK") && text.contains("Compiling page"),
        "{text}"
    );
    let job = text
        .lines()
        .next()
        .unwrap()
        .strip_prefix("job: ")
        .unwrap()
        .to_string();
    assert_eq!(built["content"][1]["type"], "image");
    assert_eq!(built["content"][1]["mimeType"], "image/png");
    assert_eq!(
        vy_bygg::wire::from_base64(built["content"][1]["data"].as_str().unwrap()).unwrap(),
        PICTURE
    );
    assert_eq!(builds.load(Ordering::SeqCst), 1);

    // The same job again, waited for; drawn another way, a new build.
    let again = tool(
        &server,
        &access,
        "vy_preview",
        serde_json::json!({"job": job}),
    );
    assert!(first_text(&again).starts_with(&format!("job: {job}")));
    assert_eq!(builds.load(Ordering::SeqCst), 1);
    let bigger = tool(
        &server,
        &access,
        "vy_preview",
        serde_json::json!({"job": job, "size": "400x300"}),
    );
    assert!(
        first_text(&bigger).contains("400x300"),
        "{}",
        first_text(&bigger)
    );
    assert_eq!(builds.load(Ordering::SeqCst), 2);

    // Published with the key the site keeps for the account.
    let published = tool(
        &server,
        &access,
        "vy_publish",
        serde_json::json!({"job": job, "page": "hej"}),
    );
    assert_eq!(published["isError"], false, "{published}");
    assert!(first_text(&published).starts_with(&format!("published: vy://ada-l.{ZONE}/hej")));
    let served = server.site().reply(&vy_serve::RequestInfo {
        method: "GET".into(),
        url: "/hej".into(),
        accept: Some(MEDIA_PACKAGE.into()),
        if_none_match: None,
        host: Some(format!("ada-l.{ZONE}")),
        body: Vec::new(),
        from: None,
    });
    assert_eq!(served.status, 200);
    let package = Package::unpack(&served.body).unwrap();
    assert_eq!(package.manifest.name, "Min sida");
    let pages: serde_json::Value = serde_json::from_str(&first_text(&tool(
        &server,
        &access,
        "vy_pages",
        serde_json::json!({}),
    )))
    .unwrap();
    assert_eq!(pages["pages"][0]["page"], "hej");
    assert_eq!(
        pages["pages"][0]["address"],
        format!("vy://ada-l.{ZONE}/hej")
    );
    assert!(pages["signing"]
        .as_str()
        .unwrap()
        .starts_with("the site's key"));

    // And removed.
    let gone = tool(
        &server,
        &access,
        "vy_unpublish",
        serde_json::json!({"page": "hej"}),
    );
    assert_eq!(gone["isError"], false, "{gone}");
    let none = tool(
        &server,
        &access,
        "vy_unpublish",
        serde_json::json!({"page": "hej"}),
    );
    assert_eq!(none["isError"], true);

    // The modern era: each request says its version, and the headers
    // mirror the body.
    let modern = |headers: &[(&str, &str)], body: serde_json::Value| {
        let auth = format!("Bearer {access}");
        let mut h: Vec<(&str, &str)> = vec![("Authorization", &auth)];
        h.extend_from_slice(headers);
        http(port, "POST", MCP_PATH, &h, body.to_string().as_bytes())
    };
    let meta = serde_json::json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {}});
    let d = modern(
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "server/discover"),
        ],
        serde_json::json!({"jsonrpc": "2.0", "id": "d", "method": "server/discover", "params": {"_meta": meta}}),
    );
    assert_eq!(d.status, 200, "{}", d.text());
    let r = &d.json()["result"];
    assert_eq!(r["resultType"], "complete");
    assert!(r["supportedVersions"]
        .as_array()
        .unwrap()
        .contains(&"2026-07-28".into()));
    assert!(r["ttlMs"].is_number() && r["cacheScope"].is_string());
    let pages = modern(
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "vy_pages"),
        ],
        serde_json::json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "vy_pages", "arguments": {}, "_meta": meta}}),
    );
    assert_eq!(pages.status, 200, "{}", pages.text());
    assert_eq!(pages.json()["result"]["resultType"], "complete");
    let mismatch = modern(
        &[
            ("MCP-Protocol-Version", "2026-07-28"),
            ("Mcp-Method", "tools/call"),
            ("Mcp-Name", "vy_build"),
        ],
        serde_json::json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "vy_pages", "arguments": {}, "_meta": meta}}),
    );
    assert_eq!(mismatch.status, 400);
    assert_eq!(mismatch.json()["error"]["code"], -32020);
    let unknown = modern(
        &[
            ("MCP-Protocol-Version", "2099-01-01"),
            ("Mcp-Method", "tools/list"),
        ],
        serde_json::json!({"jsonrpc": "2.0", "id": 5, "method": "tools/list", "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2099-01-01"}}}),
    );
    assert_eq!(unknown.status, 400);
    assert_eq!(unknown.json()["error"]["code"], -32022);
    assert!(unknown.json()["error"]["data"]["supported"]
        .as_array()
        .unwrap()
        .contains(&"2025-11-25".into()));
    // No session and no stream to open.
    let auth = format!("Bearer {access}");
    assert_eq!(
        http(port, "GET", MCP_PATH, &[("Authorization", &auth)], b"").status,
        405
    );

    // Refreshed: the old access token is gone, the new one holds.
    let t = token(
        &server,
        &format!("grant_type=refresh_token&refresh_token={refresh}"),
    );
    assert_eq!(t.status, 200, "{}", t.text());
    let v = t.json();
    let (access2, refresh2) = (
        v["access_token"].as_str().unwrap().to_string(),
        v["refresh_token"].as_str().unwrap().to_string(),
    );
    assert_ne!(refresh2, refresh);
    let old = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(old.status, 401);
    assert!(old
        .header("WWW-Authenticate")
        .unwrap()
        .contains("invalid_token"));
    let new = call(
        &server,
        &access2,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(new.status, 200, "{}", new.text());

    // Its answer lost: the replaced refresh token once more, within its
    // minute, and never again; a third time ends the assistant.
    let t = token(
        &server,
        &format!("grant_type=refresh_token&refresh_token={refresh}"),
    );
    assert_eq!(t.status, 200, "{}", t.text());
    let access3 = t.json()["access_token"].as_str().unwrap().to_string();
    let t = token(
        &server,
        &format!("grant_type=refresh_token&refresh_token={refresh}"),
    );
    assert_eq!(t.status, 400);
    assert_eq!(t.json()["error"], "invalid_grant");
    let dead = call(
        &server,
        &access3,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(dead.status, 401);
    let (_, state) = publicera(&server, &who);
    assert!(assistants_in(&state).is_empty());

    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// A whole game is begun, changed and published from a chat that never sees
/// its figures: what is not sent comes from the template or from the job
/// before, and a job is its own account's.
#[test]
fn a_game_is_begun_and_changed_with_only_what_is_changed() {
    let (bygg, builds) = fake();
    let (server, dir) = site("game", Some(bygg), &[]);
    let (ada, bo) = (account(&server, "ada"), account(&server, "bodil"));
    let ((ada, _), (bo, _)) = (connect(&server, &ada), connect(&server, &bo));
    let ask = |who: &str, name: &str, args: serde_json::Value| tool(&server, who, name, args);
    let file = |v: &serde_json::Value| -> serde_json::Value {
        serde_json::from_str(&first_text(v)).unwrap()
    };

    let new = file(&ask(
        &ada,
        "vy_new_page",
        serde_json::json!({"name": "natten", "game": true}),
    ));
    let listed = new["files"].as_object().unwrap();
    assert!(listed.len() > 15 && listed.contains_key("res/hjalte.vyt"));
    assert!(new.to_string().len() < 8_000, "{}", new.to_string().len());
    let read = file(&ask(
        &ada,
        "vy_new_page",
        serde_json::json!({"name": "natten", "game": true, "read": ["src/words.rs", "manifest.json"]}),
    ));
    let words = read["files"]["src/words.rs"].as_str().unwrap();
    assert!(words.contains("TITLE: &str = \"Natten\""));
    for wrong in [
        serde_json::json!(["res/hjalte.vyt"]),
        serde_json::json!(["../x"]),
        serde_json::json!("src/rules.rs"),
        serde_json::json!([]),
        serde_json::json!([7]),
    ] {
        let args = serde_json::json!({"name": "natten", "game": true, "read": wrong});
        assert_eq!(ask(&ada, "vy_new_page", args)["isError"], true);
    }
    // The ones the answer says to read are read in one go.
    let first = [
        "rules.rs",
        "rules/hill.rs",
        "rules/guards.rs",
        "world.rs",
        "people.rs",
        "words.rs",
    ];
    let first = first.map(|f| format!("src/{f}"));
    let args = serde_json::json!({"name": "natten", "game": true, "read": first});
    let r = ask(&ada, "vy_new_page", args);
    assert_eq!(r["isError"], false, "{}", first_text(&r));
    for wrong in [
        serde_json::json!({"name": "natten", "game": "true"}),
        serde_json::json!({"name": "natten", "read": ["src/lib.rs"]}),
        serde_json::json!({"name": "", "game": true}),
    ] {
        assert_eq!(ask(&ada, "vy_new_page", wrong)["isError"], true);
    }

    let words = words.replace("Fyren brinner", "Det är ljust igen");
    let built = ask(
        &ada,
        "vy_build",
        serde_json::json!({"from": "game:natten", "files": {"src/words.rs": words}}),
    );
    assert_eq!(built["isError"], false, "{built}");
    let job = |v: &serde_json::Value| first_text(v).lines().next().unwrap()[5..].to_string();
    let first = job(&built);
    // And on from that one: a file more, and one that is left out again.
    let built = ask(
        &ada,
        "vy_build",
        serde_json::json!({"from": first, "files": {"src/mer.rs": "// mer\n"}}),
    );
    let second = job(&built);
    let built = ask(
        &ada,
        "vy_build",
        serde_json::json!({"from": second, "files": {"src/mer.rs": null}}),
    );
    assert_eq!(built["isError"], false, "{built}");
    let last = job(&built);
    assert_eq!(builds.load(Ordering::SeqCst), 3);

    for (who, from, files) in [
        // Another's job is no job, nor is one there never was.
        (&bo, last.clone(), serde_json::json!({})),
        (&ada, "0".repeat(32), serde_json::json!({})),
        (&ada, "game:../x".into(), serde_json::json!({})),
        (&ada, "game:".into(), serde_json::json!({})),
        (&ada, last.clone(), serde_json::json!({"src/mer.rs": null})),
        (
            &ada,
            last.clone(),
            serde_json::json!({"res/vakt.vyt": null}),
        ),
        (
            &ada,
            last.clone(),
            serde_json::json!({"Cargo.toml": "[package]"}),
        ),
        (&ada, last.clone(), serde_json::json!("src/lib.rs")),
    ] {
        let args = serde_json::json!({"from": from, "files": files});
        let r = ask(who, "vy_build", args);
        assert_eq!(r["isError"], true, "{from}: {r}");
    }
    let r = ask(
        &ada,
        "vy_build",
        serde_json::json!({"from": 7, "files": {}}),
    );
    assert_eq!(r["isError"], true);
    assert_eq!(builds.load(Ordering::SeqCst), 3);

    // What was changed is there to read again for as long as the job is.
    let args = serde_json::json!({"job": last, "read": ["src/words.rs"]});
    let r = file(&ask(&ada, "vy_preview", args.clone()));
    let words = r["files"]["src/words.rs"].as_str().unwrap();
    assert!(words.contains("Det är ljust igen"));
    assert_eq!(ask(&bo, "vy_preview", args)["isError"], true);

    let out = ask(
        &ada,
        "vy_publish",
        serde_json::json!({"job": last, "page": "natten"}),
    );
    assert_eq!(out["isError"], false, "{out}");
    let served = server.site().reply(&vy_serve::RequestInfo {
        method: "GET".into(),
        url: "/natten".into(),
        accept: Some(MEDIA_PACKAGE.into()),
        if_none_match: None,
        host: Some(format!("ada.{ZONE}")),
        body: Vec::new(),
        from: None,
    });
    let package = Package::unpack(&served.body).unwrap();
    assert_eq!(package.manifest.name, "Natten");
    assert_eq!(package.manifest.resources.len(), 5);
    drop(server);
    let _ = std::fs::remove_dir_all(dir);
}

/// What an assistant's token reaches, and what it does not: its own
/// account's jobs and pages at the connector, and nothing under the site's
/// other paths; and the code, which is good once.
#[test]
fn an_assistants_token_is_for_its_own_account_at_the_connector_alone() {
    let (bygg, _) = fake();
    let (server, dir) = site("own", Some(bygg), &[]);
    let port = server.port();
    let ada = account(&server, "ada");
    let bo = account(&server, "bodil");
    let (ada_access, _) = connect(&server, &ada);
    let (bo_access, _) = connect(&server, &bo);

    let built = tool(
        &server,
        &ada_access,
        "vy_build",
        serde_json::json!({"files": hello_files()}),
    );
    let job = first_text(&built).lines().next().unwrap()[5..].to_string();
    // Bo's assistant knows no such job.
    for (name, args) in [
        ("vy_preview", serde_json::json!({"job": job})),
        (
            "vy_publish",
            serde_json::json!({"job": job, "page": "stulen"}),
        ),
    ] {
        let r = tool(&server, &bo_access, name, args);
        assert_eq!(r["isError"], true, "{name}");
        assert!(first_text(&r).contains("no such job"), "{}", first_text(&r));
    }
    // Not a publishing key, not anywhere else on the site.
    let auth = format!("Bearer {ada_access}");
    let a = http(
        port,
        "POST",
        "/_vy/bygg/build",
        &[("Authorization", &auth)],
        &vy_bygg::hello().to_json(),
    );
    assert_eq!(a.status, 401, "{}", a.text());
    let a = http(
        port,
        "GET",
        &format!("/_vy/bygg/job/{job}"),
        &[("Authorization", &auth)],
        b"",
    );
    assert_eq!(a.status, 401);
    // And a publishing key is no assistant's token.
    let a = http(
        port,
        "POST",
        MCP_PATH,
        &[(
            "Authorization",
            &format!("Bearer {}", token_text(&[5; SIDOR_TOKEN])),
        )],
        br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
    );
    assert_eq!(a.status, 401);
    // An Origin that is no origin a page has is refused.
    let a = http(
        port,
        "POST",
        MCP_PATH,
        &[("Authorization", &auth), ("Origin", "http://evil.example")],
        br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
    );
    assert_eq!(a.status, 403);

    // A code is good once: a second use takes back what the first gave.
    let b = begin(&server, CALLBACK);
    let (_, ok) = approve(&server, &ada, &b.code);
    assert_eq!(ok.status, 200);
    let back = http(port, "GET", &b.page, &[], b"");
    let location = way_back(&back, CALLBACK);
    let code = location
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string();
    let form = format!(
        "grant_type=authorization_code&code={code}&redirect_uri={}&client_id={}&code_verifier={}",
        vy_serve_form(CALLBACK),
        vy_serve_form(&b.client_id),
        b.verifier
    );
    // A wrong verifier first: PKCE.
    let wrong = form.replace(&b.verifier, &"x".repeat(43));
    let t = token(&server, &wrong);
    assert_eq!(
        (t.status, t.json()["error"].as_str()),
        (400, Some("invalid_grant"))
    );
    let t = token(&server, &form);
    assert_eq!(t.status, 200, "{}", t.text());
    let access = t.json()["access_token"].as_str().unwrap().to_string();
    let t = token(&server, &form);
    assert_eq!(t.status, 400);
    let r = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(r.status, 401, "the code's second use took back its tokens");

    // The page sends nobody anywhere for a client the site did not
    // register, or a redirect URI the client did not.
    let bad = http(
        port,
        "GET",
        &format!(
            "{MCP_AUTHORIZE_PATH}?response_type=code&client_id={}&redirect_uri={}&code_challenge={}&code_challenge_method=S256",
            vy_serve_form(&b.client_id),
            vy_serve_form("https://evil.example/cb"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        ),
        &[],
        b"",
    );
    assert_eq!(bad.status, 400);
    assert_eq!(bad.header("Location"), None);
    let forged = vy_serve::mcp_client_id(
        &[0; 32],
        &vy_serve::McpClient {
            name: "x".into(),
            redirects: vec!["https://evil.example/cb".into()],
            issued: 0,
        },
    );
    let bad = http(
        port,
        "GET",
        &format!(
            "{MCP_AUTHORIZE_PATH}?response_type=code&client_id={}&redirect_uri={}&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256",
            vy_serve_form(&forged),
            vy_serve_form("https://evil.example/cb"),
        ),
        &[],
        b"",
    );
    assert_eq!(bad.status, 400);
    assert_eq!(bad.header("Location"), None);
    // Without PKCE: said here, with a link back to the client. Anyone may
    // register a client, so this site's own address never leads anywhere
    // else by itself (granskning 0151, fynd 4).
    let plain = http(
        port,
        "GET",
        &format!(
            "{MCP_AUTHORIZE_PATH}?response_type=code&client_id={}&redirect_uri={}",
            vy_serve_form(&b.client_id),
            vy_serve_form(CALLBACK),
        ),
        &[],
        b"",
    );
    assert_eq!((plain.status, plain.header("Location")), (400, None));
    let said = String::from_utf8_lossy(&plain.body);
    assert!(said.contains("error=invalid_request"), "{said}");
    assert!(
        said.contains(&format!("href=\"{CALLBACK}?error=")),
        "{said}"
    );

    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Who may approve an assistant, and how many: VyberWeb's own identity
/// and never a browser's web certificate; an account the site lets
/// publish; five at most. And where they go: removed on `publicera`, by a
/// new password and by "Börja om".
#[test]
fn who_approves_how_many_and_how_they_go() {
    let (bygg, _) = fake();
    let (server, dir) = site("who", Some(bygg), &["sparrad"]);
    let ada = account(&server, "ada");

    // A web certificate, as a paired browser has one: refused before the
    // ID service is asked.
    let b = begin(&server, CALLBACK);
    let web = Identity::told(
        vy_id::Cert {
            level: 1,
            uid: ada.who().uid,
            key: [0; 32],
            issued: now_s() - 10,
            expires: now_s() + 3600,
            name: "ada".into(),
            issuer: format!("webb.{}", host(&server)),
        },
        [3; 32],
        &WEBB_SEED,
    )
    .unwrap();
    let (inspect, ok) = approve(&server, &web, &b.code);
    assert_eq!(inspect.status, 403);
    assert!(inspect.text().contains("with the identity itself"));
    assert_eq!(ok.status, 403);

    // A blocked account approves nothing.
    let blocked = account(&server, "sparrad");
    let b = begin(&server, CALLBACK);
    let (inspect, ok) = approve(&server, &blocked, &b.code);
    assert_eq!((inspect.status, ok.status), (403, 403));
    assert!(inspect.text().contains("does not let this account publish"));

    // Five, and a sixth is refused until one is removed on publicera.
    let mut tokens = Vec::new();
    for _ in 0..SIDOR_MAX_ASSISTANTS {
        tokens.push(connect(&server, &ada));
    }
    let b = begin(&server, CALLBACK);
    let (_, sixth) = approve(&server, &ada, &b.code);
    assert_eq!(sixth.status, 409, "{}", sixth.text());
    let (ticket, state) = publicera(&server, &ada);
    let listed = assistants_in(&state);
    assert_eq!(listed.len(), SIDOR_MAX_ASSISTANTS);
    assert!(listed.iter().all(|(_, c)| c == "claude.ai"));
    let removed = http(
        server.port(),
        "POST",
        &format!("{SIDOR_PREFIX}disconnect"),
        &[],
        &[&[1u8][..], &ticket, &listed[0].0].concat(),
    );
    assert_eq!(removed.status, 200, "{}", removed.text());
    assert_eq!(
        assistants_in(&removed.body[1..]).len(),
        SIDOR_MAX_ASSISTANTS - 1
    );
    let gone = call(
        &server,
        &tokens[0].0,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(gone.status, 401);
    let (_, sixth) = approve(&server, &ada, &b.code);
    assert_eq!(sixth.status, 200, "{}", sixth.text());

    // A new password: every assistant goes.
    let held = call(
        &server,
        &tokens[1].0,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(held.status, 200);
    client::change_password(&mut Direct(&server), &ada, "en annan lång fras om älgar").unwrap();
    for (access, refresh) in &tokens[1..] {
        let r = call(
            &server,
            access,
            serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
        );
        assert_eq!(r.status, 401);
        let t = token(
            &server,
            &format!("grant_type=refresh_token&refresh_token={refresh}"),
        );
        assert_eq!(t.status, 400);
    }
    let (_, state) = publicera(&server, &ada);
    assert!(assistants_in(&state).is_empty());

    // Börja om: so do they.
    let (access, _) = connect(&server, &ada);
    let (ticket, _) = publicera(&server, &ada);
    let restarted = http(
        server.port(),
        "POST",
        &format!("{SIDOR_PREFIX}restart"),
        &[],
        &[&[1u8][..], &ticket].concat(),
    );
    assert_eq!(restarted.status, 200);
    let r = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(r.status, 401);

    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// The tokens are kept hashed, and hold across a restart of the server.
#[test]
fn tokens_are_kept_hashed_and_hold_across_a_restart() {
    let (bygg, _) = fake();
    let (server, dir) = site("restart", Some(bygg), &[]);
    let ada = account(&server, "ada");
    let (access, refresh) = connect(&server, &ada);
    let uid = vy_manifest::hex(&ada.who().uid);
    let file = dir.join("sidor/accounts").join(uid).join("assistants");
    let kept = std::fs::read_to_string(&file).unwrap();
    for t in [&access, &refresh] {
        assert!(!kept.contains(&t[5..]), "a token is on disk");
        assert!(kept.contains(
            &vy_manifest::Hash::of(&vy_manifest::from_hex::<32>(&t[5..]).unwrap()).hex()
        ));
    }
    server.stop();
    let pages = dir.join("site");
    let server = start(
        Config {
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            bygg_url: Some(format!("http://127.0.0.1:{bygg}")),
            ..Config::local(&pages)
        },
        false,
    )
    .unwrap();
    let r = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(r.status, 200, "{}", r.text());
    let t = token(
        &server,
        &format!("grant_type=refresh_token&refresh_token={refresh}"),
    );
    assert_eq!(t.status, 200, "{}", t.text());
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Off without builds, and without users' pages: 404 on every path of the
/// connector, and a browser's code is the ID service's as before.
#[test]
fn the_connector_is_off_without_builds() {
    let (server, dir) = site("off", None, &[]);
    let port = server.port();
    for (method, path) in [
        ("POST", MCP_PATH),
        ("GET", MCP_PRM_PATH),
        ("GET", MCP_AS_PATH),
        ("GET", MCP_AUTHORIZE_PATH),
        ("POST", MCP_REGISTER_PATH),
        ("POST", MCP_TOKEN_PATH),
    ] {
        assert_eq!(
            http(port, method, path, &[], b"{}").status,
            404,
            "{method} {path}"
        );
    }
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// A client on the person's computer (Claude Code): a loopback redirect
/// registered without a port, and called back on any port.
#[test]
fn a_loopback_client_is_called_back_on_any_port() {
    let (bygg, _) = fake();
    let (server, dir) = site("loopback", Some(bygg), &[]);
    let ada = account(&server, "ada");
    let client_id = register(&server, "http://localhost/callback");
    let back = "http://localhost:54321/callback";
    let b = begin_with(&server, client_id, back);
    let html = http(server.port(), "GET", &b.page, &[], b"").text();
    assert!(html.contains("(localhost)"), "{html}");
    let (inspect, ok) = approve(&server, &ada, &b.code);
    assert_eq!(inspect.status, 200);
    assert_eq!(ok.status, 200);
    let (access, _) = trade(&server, &b, back);
    let r = call(
        &server,
        &access,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "ping"}),
    );
    assert_eq!(r.status, 200);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Nothing of a token, a code, a verifier, a client's id or state, the
/// code the person types, or a query is in the server's log. The server is
/// the binary, with its log as Railway keeps it: an assistant connected,
/// refreshed, a page built and published, a recipe forged.
#[test]
fn nothing_of_a_token_or_a_code_is_logged() {
    use std::io::BufRead;
    let (bygg, _) = fake();
    let (smithy, _) = fake_smithy();
    let dir = temp_dir("log");
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_vy-serve"))
        .env_clear()
        // Windows sockets need SystemRoot; without it the server cannot
        // bind (as in tests/bygg.rs).
        .envs(std::env::var_os("SystemRoot").map(|root| ("SystemRoot", root)))
        .env("VY_DIR", &pages)
        .env("VY_ID_DIR", dir.join("id"))
        .env("VY_SIDOR_ZONE", ZONE)
        .env("VY_BYGG_URL", format!("http://127.0.0.1:{bygg}"))
        .env("VY_SMEDJA_URL", format!("http://127.0.0.1:{smithy}"))
        .env("VY_SMEDJA_KEY", SMITHY_KEY)
        .env("VY_BIND", "127.0.0.1")
        .env("PORT", "0")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let (tx, lines) = std::sync::mpsc::channel();
    let stderr = child.stderr.take().unwrap();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(stderr)
            .lines()
            .map_while(Result::ok)
        {
            let _ = tx.send(line);
        }
    });
    let mut log = Vec::new();
    let port: u16 = loop {
        let line = lines.recv_timeout(Duration::from_secs(20)).unwrap();
        log.push(line.clone());
        if let Some(rest) = line.strip_prefix("vy-serve: ") {
            let at = rest.split(" on 127.0.0.1:").nth(1).unwrap();
            break at.split(' ').next().unwrap().parse().unwrap();
        }
    };
    assert!(
        log.iter().any(|l| l.contains(&format!(
            "mcp: assistants connect at http://localhost:{port}/_vy/mcp"
        ))),
        "{log:?}"
    );
    let server = Bin(port);
    let ada = account(&server, "ada");
    let b = begin(&server, CALLBACK);
    let (inspect, ok) = approve(&server, &ada, &b.code);
    assert_eq!((inspect.status, ok.status), (200, 200));
    let (access, refresh) = trade(&server, &b, CALLBACK);
    let t = token(
        &server,
        &format!("grant_type=refresh_token&refresh_token={refresh}"),
    );
    assert_eq!(t.status, 200);
    let access2 = t.json()["access_token"].as_str().unwrap().to_string();
    let refresh2 = t.json()["refresh_token"].as_str().unwrap().to_string();
    let built = tool(
        &server,
        &access2,
        "vy_build",
        serde_json::json!({"files": hello_files()}),
    );
    let job = first_text(&built).lines().next().unwrap()[5..].to_string();
    let published = tool(
        &server,
        &access2,
        "vy_publish",
        serde_json::json!({"job": job, "page": "hej"}),
    );
    assert_eq!(published["isError"], false);
    let recipe = serde_json::json!({"recipe": "ett hemligt recept"});
    let forged = tool(&server, &access2, "vy_smith", recipe);
    assert_eq!(forged["isError"], false);
    let _ = child.kill();
    let _ = child.wait();
    while let Ok(line) = lines.recv_timeout(Duration::from_millis(500)) {
        log.push(line);
    }
    let all = log.join("\n");
    assert!(all.contains(&format!("POST {MCP_PATH} 200")), "{all}");
    assert!(
        all.contains(&format!("GET {MCP_AUTHORIZE_PATH} 303")),
        "{all}"
    );
    let key = std::fs::read(dir.join("sidor").join("mcp.key")).unwrap();
    for secret in [
        &access[5..],
        &refresh[5..],
        &access2[5..],
        &refresh2[5..],
        "vyac_",
        &b.verifier,
        &b.client_id,
        &b.code,
        "request=",
        "state=",
        "Bearer",
        &vy_manifest::hex(&key),
        SMITHY_KEY,
        &format!("127.0.0.1:{smithy}"),
        "hemligt",
    ] {
        assert!(!all.contains(secret), "{secret} is in the log:\n{all}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A client whose id is long (four redirect URIs of hundreds of
/// characters): its token request is longer than what the server reads
/// ahead, and is read apart, as a registration of that size is.
#[test]
fn a_long_token_request_is_read_apart() {
    let (bygg, _) = fake();
    let (server, dir) = site("long", Some(bygg), &[]);
    let ada = account(&server, "ada");
    let long: Vec<String> = (0..4)
        .map(|k| format!("{CALLBACK}?k={k}&x={}", "y".repeat(400)))
        .collect();
    let a = http(
        server.port(),
        "POST",
        MCP_REGISTER_PATH,
        &[("Content-Type", "application/json")],
        serde_json::json!({"redirect_uris": long})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(a.status, 201, "{}", a.text());
    let client_id = a.json()["client_id"].as_str().unwrap().to_string();
    assert!(client_id.len() > 1024, "{}", client_id.len());
    let b = begin_with(&server, client_id, &long[3]);
    let (_, ok) = approve(&server, &ada, &b.code);
    assert_eq!(ok.status, 200);
    let back = http(server.port(), "GET", &b.page, &[], b"");
    let location = way_back(&back, &long[3]);
    assert!(
        location.starts_with(&format!("{}&code=vyac_", long[3])),
        "{location}"
    );
    let code = location
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_string();
    let form = format!(
        "grant_type=authorization_code&code={code}&redirect_uri={}&client_id={}&code_verifier={}",
        vy_serve_form(&long[3]),
        vy_serve_form(&b.client_id),
        b.verifier
    );
    assert!(form.len() > 1024);
    let t = token(&server, &form);
    assert_eq!(t.status, 200, "{}", t.text());
    // Too long a body is refused before it is read.
    let a = http(
        server.port(),
        "POST",
        MCP_TOKEN_PATH,
        &[],
        &vec![b'a'; vy_serve::MCP_MAX_FORM_BODY + 1],
    );
    assert_eq!(a.status, 413);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Bodies that were declared and never sent hold none of the server's
/// workers: a token request's, a registration's and a call's, of every
/// kind a body can be held back by, all left open; the server answers
/// the next requests at once.
#[test]
fn a_body_that_never_comes_holds_no_worker() {
    let (bygg, _) = fake();
    let (server, dir) = site("held", Some(bygg), &[]);
    let port = server.port();
    let mut held = Vec::new();
    for path in [MCP_TOKEN_PATH, MCP_REGISTER_PATH, MCP_PATH] {
        for head in [
            "Content-Length: 4000\r\n",
            "Content-Length: 300\r\n",
            "Content-Length: 300\r\nExpect: 100-continue\r\n",
            "Transfer-Encoding: chunked\r\n",
            "Connection: upgrade\r\nContent-Length: 300\r\n",
        ] {
            for _ in 0..6 {
                let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
                write!(s, "POST {path} HTTP/1.1\r\nHost: x\r\n{head}\r\n").unwrap();
                held.push(s);
            }
        }
    }
    let begun = std::time::Instant::now();
    for _ in 0..8 {
        assert_eq!(http(port, "GET", MCP_AS_PATH, &[], b"").status, 200);
        let a = http(
            port,
            "POST",
            MCP_REGISTER_PATH,
            &[],
            serde_json::json!({"redirect_uris": [CALLBACK]})
                .to_string()
                .as_bytes(),
        );
        assert_eq!(a.status, 201, "{}", a.text());
    }
    assert!(begun.elapsed().as_secs() < 5, "{:?}", begun.elapsed());
    drop(held);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// The key the made-up smithy takes.
const SMITHY_KEY: &str = "prov-prov-prov-prov-prov-prov-prov";

/// A smithy that answers as the real one does, and counts its forgings: a
/// recipe with `fel` in it does not hold, one with `plats` is a place, and
/// any other a figure.
fn fake_smithy() -> (u16, Arc<AtomicUsize>) {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let forged = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&forged);
    let base64 = vy_bygg::wire::base64;
    let file = move |path: String, role: &str| {
        let mut v = serde_json::json!({
            "path": path, "roll": role, "mime": "application/octet-stream",
            "base64": base64(path.as_bytes()),
        });
        if path.ends_with(".webp") {
            (v["mime"], v["w"], v["h"]) = ("image/webp".into(), 8.into(), 8.into());
        }
        v
    };
    let answer = move |v: &serde_json::Value| {
        let recipe = v["recept"].as_str().unwrap();
        if recipe.contains("fel") {
            return serde_json::json!({"version": 1, "ok": false, "fel": [
                {"rad": 2, "fel": "ordet \"hat\" finns inte", "i stället": "Det finns: hatt"},
            ]});
        }
        let place = recipe.contains("plats");
        let sketch = v["prov"] == true;
        let roles = ["bild", "yta", "bild2", "yta2", "form"];
        let files: Vec<_> = match (sketch, place) {
            (true, _) => Vec::new(),
            (_, true) => (0..32)
                .map(|k| file(format!("res/p{k}.bin"), "plats"))
                .collect(),
            _ => roles
                .iter()
                .enumerate()
                .map(|(k, role)| {
                    let end = if k == 4 { "vyt" } else { "webp" };
                    file(format!("res/ada{k}.{end}"), role)
                })
                .collect(),
        };
        serde_json::json!({
            "version": 1, "ok": true, "slag": if place { "plats" } else { "figur" },
            "namn": "ada", "prov": sketch, "sekunder": 2.0, "filer": files,
            "bild": base64(PICTURE), "obs": ["tomma händer"],
            "rorelser": if place || sketch { serde_json::json!([]) }
                else { serde_json::json!([["Star", 4.0, 0.0], ["Ga", 1.2, 1.1]]) },
        })
    };
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let key = request.headers().iter().any(|h| {
                h.field.equiv("Authorization") && h.value.as_str() == format!("Bearer {SMITHY_KEY}")
            });
            let mut body = Vec::new();
            request.as_reader().read_to_end(&mut body).unwrap();
            let (status, v) = match (key, request.url()) {
                (false, _) => (
                    401,
                    serde_json::json!({"ok": false, "fel": [{"fel": "nyckeln"}]}),
                ),
                (_, "/guide") => (
                    200,
                    serde_json::json!({
                        "version": 1,
                        "delar": [{"titel": "Början", "text": "# Början"}, {"titel": "Figurer", "text": "# Alla ord"}],
                        "recept": [{"namn": "ada", "slag": "figur", "om": "en vandrare", "text": "namn = \"ada\""}],
                    }),
                ),
                _ => {
                    count.fetch_add(1, Ordering::SeqCst);
                    (200, answer(&serde_json::from_slice(&body).unwrap()))
                }
            };
            let out = tiny_http::Response::from_data(v.to_string()).with_status_code(status);
            let _ = request.respond(out);
        }
    });
    (port, forged)
}

/// The site with builds and a smithy, whose key is `key`.
fn site_with_smithy(name: &str, key: &str) -> (Handle, PathBuf, Arc<AtomicUsize>) {
    let dir = temp_dir(name);
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    let (bygg, _) = fake();
    let (smithy, forged) = fake_smithy();
    let server = start(
        Config {
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            bygg_url: Some(format!("http://127.0.0.1:{bygg}")),
            smedja: Some((
                format!("http://127.0.0.1:{smithy}"),
                vy_serve::SmedjaKey::new(key).unwrap(),
            )),
            webb_issuer_key: Some(WebbIssuerKey::from_seed(WEBB_SEED)),
            ..Config::local(&pages)
        },
        false,
    )
    .unwrap();
    (server, dir, forged)
}

fn named(text: &str, what: &str) -> String {
    let line = text.lines().find(|l| l.starts_with(what));
    line.unwrap_or_else(|| panic!("no {what} in {text}"))[what.len()..].to_string()
}

/// A recipe goes from a chat to a page: the guide, a sketch, what is wrong
/// with a recipe, a place and a figure in the same draft, and a build of it,
/// which is published. The threat analysis, test 3: another account has none
/// of it.
#[test]
fn a_recipe_becomes_a_page() {
    let (server, dir, forged) = site_with_smithy("smedja", SMITHY_KEY);
    let (ada, _) = connect(&server, &account(&server, "ada"));
    let (bo, _) = connect(&server, &account(&server, "bosse"));
    let list = call(
        &server,
        &ada,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
    );
    assert!(list.text().contains("vy_smith") && list.text().contains("vy_recipe_guide"));
    let ask = |who: &str, name: &str, args: serde_json::Value| {
        let r = tool(&server, who, name, args);
        (
            r["isError"] == true,
            first_text(&r),
            r["content"][1]["data"].as_str().map(str::to_string),
        )
    };
    // The guide: its beginning, a part, a recipe, and the page's own part last.
    let (no, text, _) = ask(&ada, "vy_recipe_guide", serde_json::json!({}));
    assert!(
        !no && text.contains("part 1 to 2") && text.contains("- ada (figur): en vandrare"),
        "{text}"
    );
    let (_, text, _) = ask(&ada, "vy_recipe_guide", serde_json::json!({"part": 1}));
    assert_eq!(text, "# Alla ord");
    let (_, text, _) = ask(&ada, "vy_recipe_guide", serde_json::json!({"part": 2}));
    assert!(text.contains("src/forged.rs"), "{text}");
    let (_, text, _) = ask(
        &ada,
        "vy_recipe_guide",
        serde_json::json!({"recipe": "ada"}),
    );
    assert_eq!(text, "namn = \"ada\"");
    for bad in [
        serde_json::json!({"part": 3}),
        serde_json::json!({"recipe": "../ada"}),
    ] {
        assert!(ask(&ada, "vy_recipe_guide", bad).0);
    }
    // What is wrong, with its line; and a sketch, which makes no draft.
    let (no, text, _) = ask(
        &ada,
        "vy_smith",
        serde_json::json!({"recipe": "fel", "sketch": true}),
    );
    assert!(
        no && text.contains("line 2: ordet \"hat\" finns inte\n  instead: Det finns: hatt"),
        "{text}"
    );
    let (no, text, picture) = ask(
        &ada,
        "vy_smith",
        serde_json::json!({"recipe": "x", "sketch": true}),
    );
    assert!(
        !no && !text.contains("draft:") && picture.is_some(),
        "{text}"
    );
    for bad in [
        serde_json::json!({}),
        serde_json::json!({"recipe": 4}),
        serde_json::json!({"recipe": "x", "sketch": "ja"}),
        serde_json::json!({"recipe": "x", "page": "../x"}),
        serde_json::json!({"recipe": "x", "from": "0".repeat(32)}),
        serde_json::json!({"recipe": "x", "from": "game:x", "page": "y"}),
        serde_json::json!({"recipe": "x", "forging": "0".repeat(32)}),
        serde_json::json!({"forging": "0".repeat(32)}),
        serde_json::json!({"recipe": "#".repeat(40_000)}),
    ] {
        assert!(ask(&ada, "vy_smith", bad.clone()).0, "{bad}");
    }
    assert_eq!(forged.load(Ordering::SeqCst), 2);
    // A place, and a figure in the same page.
    let (no, text, picture) = ask(
        &ada,
        "vy_smith",
        serde_json::json!({"recipe": "plats", "page": "en-plats"}),
    );
    assert!(!no && picture.is_some(), "{text}");
    let first = named(&text, "draft: ");
    let (no, text, _) = ask(
        &ada,
        "vy_smith",
        serde_json::json!({"recipe": "x", "from": first}),
    );
    assert!(
        !no && text.contains("Ga 1.20 s 1.10 m") && text.contains("Note: tomma händer"),
        "{text}"
    );
    let draft = named(&text, "draft: ");
    let read =
        serde_json::json!({"job": draft, "read": ["src/lib.rs", "src/forged.rs", "manifest.json"]});
    let (_, text, _) = ask(&ada, "vy_preview", read.clone());
    assert!(
        text.contains("pub static ADA")
            && text.contains("ResourceId(37)")
            && text.contains("En plats"),
        "{text}"
    );
    // It is no one else's, and nobody publishes it before it is built.
    assert!(ask(&bo, "vy_preview", read).0);
    for (name, args) in [
        (
            "vy_smith",
            serde_json::json!({"recipe": "x", "from": draft}),
        ),
        ("vy_build", serde_json::json!({"from": draft, "files": {}})),
        ("vy_publish", serde_json::json!({"job": draft, "page": "x"})),
    ] {
        assert!(ask(&bo, name, args).0, "{name}");
    }
    let (no, text, _) = ask(
        &ada,
        "vy_publish",
        serde_json::json!({"job": draft, "page": "x"}),
    );
    assert!(no && text.contains("a draft"), "{text}");
    let (_, text, _) = ask(&ada, "vy_preview", serde_json::json!({"job": draft}));
    assert!(text.contains("state: draft"), "{text}");
    let (no, text, _) = ask(
        &ada,
        "vy_build",
        serde_json::json!({"from": draft, "files": {}}),
    );
    assert!(!no, "{text}");
    // A figure put in the game's page: its own sources stay.
    let (no, text, _) = ask(
        &ada,
        "vy_smith",
        serde_json::json!({"recipe": "x", "from": "game:spel"}),
    );
    assert!(!no, "{text}");
    let game = serde_json::json!({"job": named(&text, "draft: "), "read": ["src/rules.rs", "src/forged.rs"]});
    assert!(!ask(&ada, "vy_preview", game).0);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 1: with a key the smithy does not take nothing is
/// forged, and the assistant is told nothing of the address or the key;
/// without a smithy there are no such tools.
#[test]
fn a_smithy_that_does_not_know_the_site_forges_nothing() {
    let wrong = "fel-fel-fel-fel-fel-fel-fel-fel-fel";
    let (server, dir, forged) = site_with_smithy("smedja-fel", wrong);
    let (ada, _) = connect(&server, &account(&server, "ada"));
    for (name, args) in [
        ("vy_recipe_guide", serde_json::json!({})),
        ("vy_smith", serde_json::json!({"recipe": "x"})),
    ] {
        let r = tool(&server, &ada, name, args);
        let text = first_text(&r);
        assert!(r["isError"] == true && text.contains("401"), "{text}");
        assert!(
            !text.contains(wrong) && !text.contains("127.0.0.1"),
            "{text}"
        );
    }
    assert_eq!(forged.load(Ordering::SeqCst), 0);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);

    let (bygg, _) = fake();
    let (server, dir) = site("smedja-utan", Some(bygg), &[]);
    let (ada, _) = connect(&server, &account(&server, "ada"));
    let list = serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"});
    assert!(!call(&server, &ada, list).text().contains("vy_smith"));
    let a = call(
        &server,
        &ada,
        serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "vy_smith", "arguments": {"recipe": "x"}}}),
    );
    assert!(a.text().contains("Unknown tool"), "{}", a.text());
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}
