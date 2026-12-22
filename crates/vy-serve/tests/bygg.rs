//! Builds on the site end to end (`docs/bygg/README.md`, steg 2;
//! `docs/reviews/hotanalys-byggserver.md`, test 6): a server on loopback
//! that is an ID service with users' pages, and a build service on loopback
//! that answers as `vy-bygg` does without building anything. The files go
//! from the account's publishing key over HTTP to the site, from the site to
//! the service, and back; a built page is published signed with the key
//! the site keeps for the account, unless the account's key is its own.
//! (`vy-bygg`'s own tests build for real, and run this chain with it.)

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vy_bygg::wire::{Built, Request};
use vy_id::client::{self, Transport};
use vy_manifest::{Package, SigningKey, MEDIA_PACKAGE};
use vy_serve::{start, token_text, Config, Handle, SIDOR_PREFIX, SIDOR_TOKEN};

const ZONE: &str = "sidor.vy.test";
const PASSWORD: &str = "en lång fras om älgar";
const MODULE_WAT: &str = r#"(module (memory (export "memory") 2)
    (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
    (func (export "vy_frame") (param i32) (result i32) i32.const 0)
    (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#;
const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\nnot really";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-serve-bygg-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A build service that answers as `vy-bygg` does: the files it was sent
/// must hold, and what it says of them is `ok`.
struct Fake {
    port: u16,
    ok: Arc<AtomicBool>,
    builds: Arc<AtomicUsize>,
    /// The module it answers with.
    module: Arc<Mutex<Vec<u8>>>,
}

fn fake() -> Fake {
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let port = server.server_addr().to_ip().unwrap().port();
    let ok = Arc::new(AtomicBool::new(true));
    let builds = Arc::new(AtomicUsize::new(0));
    let module = Arc::new(Mutex::new(wat::parse_str(MODULE_WAT).unwrap()));
    let (o, b, m) = (Arc::clone(&ok), Arc::clone(&builds), Arc::clone(&module));
    std::thread::spawn(move || {
        for mut request in server.incoming_requests() {
            let answer = match (request.method().as_str(), request.url()) {
                ("GET", "/health") => br#"{"ready": true, "sdk": "test"}"#.to_vec(),
                ("POST", "/build") => {
                    let mut body = Vec::new();
                    std::io::Read::read_to_end(request.as_reader(), &mut body).unwrap();
                    Request::from_json(&body).expect("the site sends what holds");
                    b.fetch_add(1, Ordering::SeqCst);
                    Built {
                        ok: o.load(Ordering::SeqCst),
                        sdk: "test".into(),
                        log: "   Compiling page v0.1.0 (/page)\n".into(),
                        abi: "ABI 1.0: OK".into(),
                        frames: "frames: 2 run headless".into(),
                        seconds: 0.1,
                        module: Some(m.lock().unwrap().clone()),
                        preview: Some(PICTURE.to_vec()),
                    }
                    .to_json()
                }
                _ => b"{}".to_vec(),
            };
            let _ = request.respond(tiny_http::Response::from_data(answer));
        }
    });
    Fake {
        port,
        ok,
        builds,
        module,
    }
}

/// The site, with builds by `fake` unless `bygg` is `None`.
fn site(name: &str, bygg: Option<&Fake>, blocked: &[&str]) -> (Handle, PathBuf) {
    let dir = temp_dir(name);
    (site_at(&dir, bygg, blocked), dir)
}

/// The same, in `dir`.
fn site_at(dir: &Path, bygg: Option<&Fake>, blocked: &[&str]) -> Handle {
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    start(
        Config {
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            sidor_blocked: blocked.iter().map(|b| b.to_string()).collect(),
            bygg_url: bygg.map(|f| format!("http://127.0.0.1:{}", f.port)),
            ..Config::local(&pages)
        },
        false,
    )
    .unwrap()
}

/// What a request over HTTP to the site answered, with the publishing key
/// as `Authorization` when there is one.
fn call(
    server: &Handle,
    method: &str,
    path: &str,
    token: Option<&[u8; SIDOR_TOKEN]>,
    body: &[u8],
) -> (u16, Vec<u8>) {
    let auth = token.map(|t| format!("Bearer {}", token_text(t)));
    let headers: Vec<(&str, &str)> = auth.iter().map(|a| ("Authorization", a.as_str())).collect();
    vy_bygg::wire::http(
        method,
        &format!("http://127.0.0.1:{}", server.port()),
        path,
        &headers,
        body,
        32 << 20,
        Duration::from_secs(30),
    )
    .unwrap()
}

struct Direct<'a>(&'a Handle, String);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        Ok(post_as(
            self.0,
            &self.1,
            &format!("{}{verb}", vy_id::PREFIX),
            body,
        ))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = self.0.site().reply(&vy_serve::RequestInfo {
            method: "GET".into(),
            url: vy_id::WELL_KNOWN.into(),
            accept: None,
            if_none_match: None,
            host: Some(self.1.clone()),
            body: Vec::new(),
            from: None,
        });
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

fn post_as(server: &Handle, host: &str, url: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let r = server.site().reply(&vy_serve::RequestInfo {
        method: "POST".into(),
        url: url.into(),
        accept: None,
        if_none_match: None,
        host: Some(host.into()),
        body: body.to_vec(),
        from: None,
    });
    (r.status, r.body)
}

/// An account `name` and a publishing key of it, made as the page
/// `publicera` makes them; and the session's ticket.
fn account(server: &Handle, name: &str) -> ([u8; SIDOR_TOKEN], [u8; 32], [u8; 16]) {
    let host = format!("localhost:{}", server.port());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut t = Direct(server, host.clone());
    let who = client::register(&mut t, &host, name, PASSWORD, now).unwrap();
    let nonce = client::challenge(&mut t).unwrap();
    let assertion = who.assert(&format!("vy://{host}"), &nonce).unwrap();
    let (status, opened) = post_as(
        server,
        &host,
        &format!("{SIDOR_PREFIX}open"),
        &[&[1u8][..], &nonce, &assertion].concat(),
    );
    assert_eq!(status, 200);
    let ticket: [u8; 32] = opened[1..33].try_into().unwrap();
    let (status, created) = post_as(
        server,
        &host,
        &format!("{SIDOR_PREFIX}create"),
        &[&[1u8][..], &ticket].concat(),
    );
    assert_eq!(status, 200);
    (
        created[1..1 + SIDOR_TOKEN].try_into().unwrap(),
        ticket,
        who.who().uid,
    )
}

fn json(body: &[u8]) -> serde_json::Value {
    serde_json::from_slice(body).unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(body)))
}

/// Queue the reference page for the account of `token`, and wait for it
/// to be done: the job's id and its state.
fn build(server: &Handle, token: &[u8; SIDOR_TOKEN]) -> (String, serde_json::Value) {
    let (status, body) = call(
        server,
        "POST",
        "/_vy/bygg/build",
        Some(token),
        &vy_bygg::hello().to_json(),
    );
    assert_eq!(status, 202, "{}", String::from_utf8_lossy(&body));
    let job = json(&body)["job"].as_str().unwrap().to_string();
    for _ in 0..500 {
        let (status, body) = call(
            server,
            "GET",
            &format!("/_vy/bygg/job/{job}"),
            Some(token),
            b"",
        );
        assert_eq!(status, 200);
        let v = json(&body);
        if v["state"] == "built" || v["state"] == "failed" {
            return (job, v);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("the job was never done");
}

fn user_get(server: &Handle, user: &str, path: &str, accept: &str) -> vy_serve::Reply {
    server.site().reply(&vy_serve::RequestInfo {
        method: "GET".into(),
        url: path.into(),
        accept: Some(accept.into()),
        if_none_match: None,
        host: Some(format!("{user}.{ZONE}")),
        body: Vec::new(),
        from: None,
    })
}

fn managed_key_file(dir: &Path, uid: &[u8; 16]) -> PathBuf {
    dir.join("sidor/accounts")
        .join(vy_manifest::hex(uid))
        .join("managed.key")
}

/// Builds are off without a build service, and without users' pages: 404
/// under `/_vy/bygg/`, as for any path the site does not have.
#[test]
fn builds_are_off_without_a_build_service() {
    let (server, dir) = site("off", None, &[]);
    let (token, _, _) = account(&server, "ada");
    assert_eq!(call(&server, "GET", "/_vy/bygg/", None, b"").0, 404);
    // A small body: one over 1 024 bytes is left unread by a server that
    // does not want it, and closing on it may reach a client on Windows as
    // a broken connection before the answer does (vendor/tiny_http/VY.md).
    let (status, _) = call(&server, "POST", "/_vy/bygg/build", Some(&token), b"{}");
    assert_eq!(status, 404);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);

    // A build service but no users' pages: off too.
    let f = fake();
    let dir = temp_dir("no-zone");
    let server = start(
        Config {
            bygg_url: Some(format!("http://127.0.0.1:{}", f.port)),
            ..Config::local(&dir)
        },
        false,
    )
    .unwrap();
    assert_eq!(call(&server, "GET", "/_vy/bygg/", None, b"").0, 404);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// A page is built on the site with the publishing key, and published
/// signed with a key the site makes for the account, kept readable by the
/// server alone: the account's host serves that key and the page, and a
/// page signed elsewhere is refused for the account after that.
#[test]
fn a_page_built_on_the_site_is_published_with_the_accounts_managed_key() {
    let f = fake();
    let (server, dir) = site("managed", Some(&f), &[]);
    let (token, _, uid) = account(&server, "ada");
    let (status, about) = call(&server, "GET", "/_vy/bygg/", None, b"");
    assert_eq!(status, 200);
    assert_eq!(json(&about)["on"], true);

    let (job, state) = build(&server, &token);
    assert_eq!(state["state"], "built", "{state}");
    assert_eq!(state["abi"], "ABI 1.0: OK");
    assert_eq!(state["sdk"], "test");
    assert_eq!(state["preview"], true);
    let module = wat::parse_str(MODULE_WAT).unwrap();
    assert_eq!(state["size"], module.len());
    assert_eq!(state["module"], vy_manifest::Hash::of(&module).hex());
    let (status, got) = call(
        &server,
        "GET",
        &format!("/_vy/bygg/job/{job}/module.wasm"),
        Some(&token),
        b"",
    );
    assert_eq!((status, got), (200, module.clone()));
    let (status, got) = call(
        &server,
        "GET",
        &format!("/_vy/bygg/job/{job}/preview.png"),
        Some(&token),
        b"",
    );
    assert_eq!((status, got.as_slice()), (200, PICTURE));
    assert_eq!(f.builds.load(Ordering::SeqCst), 1);

    assert!(
        !managed_key_file(&dir, &uid).exists(),
        "no key before a page is published"
    );
    let (status, address) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&token),
        br#"{"page": "hej"}"#,
    );
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&address));
    assert_eq!(
        String::from_utf8_lossy(&address).trim(),
        format!("vy://ada.{ZONE}/hej")
    );

    // The key the site keeps: 32 bytes, for the server alone, and the
    // one the account's host serves and the page is signed with.
    let file = managed_key_file(&dir, &uid);
    let seed: [u8; 32] = std::fs::read(&file).unwrap().try_into().unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let key = SigningKey::from_seed(&seed).public();
    let served = user_get(&server, "ada", "/.well-known/vy-key", "*/*");
    assert_eq!(
        vy_manifest::parse_key_file(&String::from_utf8_lossy(&served.body)).unwrap(),
        vec![key]
    );
    let package = user_get(&server, "ada", "/hej", MEDIA_PACKAGE);
    assert_eq!(package.status, 200);
    let package = Package::unpack(&package.body).unwrap();
    assert!(package.manifest.verify(&key).is_some());
    assert_eq!(package.module, module);

    // Published again from the same build: the same key.
    let (status, _) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&token),
        br#"{"page": "hej2"}"#,
    );
    assert_eq!(status, 200);
    assert_eq!(std::fs::read(&file).unwrap(), seed);

    // A page signed elsewhere is not the account's now.
    let own = SigningKey::from_seed(&[9; 32]);
    let (status, said) = upload(&server, "egen", &token, &own);
    assert_eq!(status, 403);
    assert!(String::from_utf8_lossy(&said).contains("the site signs this account's pages"));

    // What the page is called is a page's name.
    let (status, _) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&token),
        br#"{"page": "index"}"#,
    );
    assert_eq!(status, 400);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// A steg-1 upload of `page` for the account of `token`, signed by `key`.
fn upload(
    server: &Handle,
    page: &str,
    token: &[u8; SIDOR_TOKEN],
    key: &SigningKey,
) -> (u16, Vec<u8>) {
    let draft = vy_bygg::hello().files.draft();
    let module = wat::parse_str(MODULE_WAT).unwrap();
    let mut manifest = draft.finish(&module, &[]);
    manifest.sign(key);
    let packed = Package {
        manifest,
        module,
        resources: Vec::new(),
    }
    .pack()
    .unwrap();
    let body = [&[1u8][..], token, &key.public().to_bytes(), &packed].concat();
    call(
        server,
        "POST",
        &format!("{SIDOR_PREFIX}upload/{page}"),
        None,
        &body,
    )
}

/// An account whose first page was signed with a key of its own keeps it:
/// the site publishes no build of it, and says how it is done
/// (`vy-dev publish --remote`, signed on the user's computer).
#[test]
fn an_account_with_a_key_of_its_own_keeps_it() {
    let f = fake();
    let (server, dir) = site("own", Some(&f), &[]);
    let (token, _, uid) = account(&server, "ada");
    let own = SigningKey::from_seed(&[9; 32]);
    let (status, said) = upload(&server, "egen", &token, &own);
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&said));
    let (job, state) = build(&server, &token);
    assert_eq!(state["state"], "built");
    let (status, said) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&token),
        br#"{"page": "hej"}"#,
    );
    assert_eq!(status, 409);
    assert!(String::from_utf8_lossy(&said).contains("vy-dev publish --remote"));
    assert!(!managed_key_file(&dir, &uid).exists());
    // The module, signed with the account's own key, is published as any
    // upload.
    let (status, _) = call(
        &server,
        "GET",
        &format!("/_vy/bygg/job/{job}/module.wasm"),
        Some(&token),
        b"",
    );
    assert_eq!(status, 200);
    assert_eq!(upload(&server, "hej", &token, &own).0, 200);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 6: a job is the account's own (another
/// account's key finds none), a key is needed and must be one the site
/// knows and has not taken back, a blocked account builds nothing, a
/// build that did not hold is not published, and starting over on
/// `publicera` forgets the key the site kept.
#[test]
fn who_may_build_and_publish() {
    let f = fake();
    // A key made before the site blocked the account.
    let (server, dir) = site("who", Some(&f), &[]);
    let (eve, _, _) = account(&server, "eve");
    server.stop();
    let server = site_at(&dir, Some(&f), &["eve"]);
    let (ada, ticket, uid) = account(&server, "ada");
    let (bob, _, _) = account(&server, "bob");
    let (job, _) = build(&server, &ada);
    for path in [
        format!("/_vy/bygg/job/{job}"),
        format!("/_vy/bygg/job/{job}/module.wasm"),
    ] {
        assert_eq!(
            call(&server, "GET", &path, Some(&bob), b"").0,
            404,
            "{path}"
        );
    }
    let (status, _) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&bob),
        br#"{"page": "x"}"#,
    );
    assert_eq!(status, 404);

    // No key, not a key, and a key the site does not know. The bodies are
    // small ones, as above: the server leaves a larger one unread.
    let (status, said) = call(&server, "POST", "/_vy/bygg/build", None, b"{}");
    assert_eq!(status, 401);
    assert!(String::from_utf8_lossy(&said).contains("Authorization: Bearer vypk_"));
    assert_eq!(
        call(&server, "GET", &format!("/_vy/bygg/job/{job}"), None, b"").0,
        401
    );
    let (status, _) = call(
        &server,
        "GET",
        &format!("/_vy/bygg/job/{job}"),
        Some(&[7; SIDOR_TOKEN]),
        b"",
    );
    assert_eq!(status, 403);

    // A blocked account (VY_SIDOR_BLOCKED) builds nothing.
    let (status, _) = call(&server, "POST", "/_vy/bygg/build", Some(&eve), b"{}");
    assert_eq!(status, 403);

    // Files that are not a page's, refused before anything is built.
    let (status, said) = call(
        &server,
        "POST",
        "/_vy/bygg/build",
        Some(&bob),
        br#"{"version": 1, "files": {"build.rs": "fn main() {}"}}"#,
    );
    assert_eq!(status, 400);
    assert!(String::from_utf8_lossy(&said).contains("no build script"));

    // A build that did not hold is not published.
    f.ok.store(false, Ordering::SeqCst);
    let (failed, state) = build(&server, &bob);
    assert_eq!(state["state"], "failed");
    let (status, said) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{failed}/publish"),
        Some(&bob),
        br#"{"page": "x"}"#,
    );
    assert_eq!(status, 409);
    assert!(String::from_utf8_lossy(&said).contains("did not hold"));
    f.ok.store(true, Ordering::SeqCst);

    // Published, then "Börja om": the key the site kept is gone, and so is
    // every publishing key.
    let (status, _) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&ada),
        br#"{"page": "hej"}"#,
    );
    assert_eq!(status, 200);
    assert!(managed_key_file(&dir, &uid).exists());
    let host = format!("localhost:{}", server.port());
    let (status, _) = post_as(
        &server,
        &host,
        &format!("{SIDOR_PREFIX}restart"),
        &[&[1u8][..], &ticket].concat(),
    );
    assert_eq!(status, 200);
    assert!(!managed_key_file(&dir, &uid).exists());
    assert_eq!(
        call(
            &server,
            "GET",
            &format!("/_vy/bygg/job/{job}"),
            Some(&ada),
            b""
        )
        .0,
        403
    );
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// A build's files are tried for their length before a byte is read: too
/// many, and of no stated length, are refused unread.
#[test]
fn a_builds_length_is_tried_first() {
    let f = fake();
    let (server, dir) = site("length", Some(&f), &[]);
    let (token, _, _) = account(&server, "ada");
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    use std::io::{Read, Write};
    let auth = format!("Bearer {}", token_text(&token));
    write!(
        stream,
        "POST /_vy/bygg/build HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nContent-Length: {}\r\n\r\n",
        vy_bygg::wire::MAX_REQUEST_BYTES + 1
    )
    .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 413"), "{answer}");
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    write!(
        stream,
        "POST /_vy/bygg/build HTTP/1.1\r\nHost: x\r\nAuthorization: {auth}\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n"
    )
    .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    assert!(answer.starts_with("HTTP/1.1 411"), "{answer}");
    assert_eq!(f.builds.load(Ordering::SeqCst), 0);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 6: nothing of a publishing key or of a
/// page's files is in the server's log. The server is the binary, with
/// its log as Railway keeps it; an account, a key, a build and a page
/// published over HTTP.
#[test]
fn nothing_of_a_key_or_a_body_is_logged() {
    use std::io::BufRead;
    let f = fake();
    let dir = temp_dir("log");
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_vy-serve"));
    command.env_clear();
    // Windows sockets need SystemRoot; without it the server cannot bind.
    if let Some(root) = std::env::var_os("SystemRoot") {
        command.env("SystemRoot", root);
    }
    let mut child = command
        .env("VY_DIR", &pages)
        .env("VY_ID_DIR", dir.join("id"))
        .env("VY_SIDOR_ZONE", ZONE)
        .env("VY_BYGG_URL", format!("http://127.0.0.1:{}", f.port))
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
        log.iter()
            .any(|l| l.contains("bygg: pages are built on the site by the build service")),
        "{log:?}"
    );
    let base = format!("http://127.0.0.1:{port}");
    let host = format!("localhost:{port}");
    let http = |method: &str, path: &str, auth: Option<&str>, body: &[u8]| {
        let headers: Vec<(&str, &str)> = auth.iter().map(|a| ("Authorization", *a)).collect();
        vy_bygg::wire::http(
            method,
            &base,
            path,
            &headers,
            body,
            32 << 20,
            Duration::from_secs(30),
        )
        .unwrap()
    };
    type Call<'a> = &'a dyn Fn(&str, &str, Option<&str>, &[u8]) -> (u16, Vec<u8>);
    struct Over<'a>(Call<'a>);
    impl Transport for Over<'_> {
        fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
            Ok((self.0)(
                "POST",
                &format!("{}{verb}", vy_id::PREFIX),
                None,
                body,
            ))
        }
        fn key_file(&mut self) -> Result<String, String> {
            Ok(
                String::from_utf8_lossy(&(self.0)("GET", vy_id::WELL_KNOWN, None, b"").1)
                    .into_owned(),
            )
        }
    }
    let mut t = Over(&http);
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let ada = client::register(&mut t, &host, "ada", PASSWORD, now).unwrap();
    let nonce = client::challenge(&mut t).unwrap();
    let assertion = ada.assert(&format!("vy://{host}"), &nonce).unwrap();
    let (status, opened) = http(
        "POST",
        &format!("{SIDOR_PREFIX}open"),
        None,
        &[&[1u8][..], &nonce, &assertion].concat(),
    );
    assert_eq!(status, 200);
    let (status, created) = http(
        "POST",
        &format!("{SIDOR_PREFIX}create"),
        None,
        &[&[1u8][..], &opened[1..33]].concat(),
    );
    assert_eq!(status, 200);
    let token: [u8; SIDOR_TOKEN] = created[1..1 + SIDOR_TOKEN].try_into().unwrap();
    let auth = format!("Bearer {}", token_text(&token));
    let (status, body) = http(
        "POST",
        "/_vy/bygg/build",
        Some(&auth),
        &vy_bygg::hello().to_json(),
    );
    assert_eq!(status, 202);
    let job = json(&body)["job"].as_str().unwrap().to_string();
    let mut done = false;
    for _ in 0..500 {
        let (_, body) = http("GET", &format!("/_vy/bygg/job/{job}?x=1"), Some(&auth), b"");
        if json(&body)["state"] == "built" {
            done = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(done);
    let (status, _) = http(
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&auth),
        br#"{"page": "hej"}"#,
    );
    assert_eq!(status, 200);
    let _ = child.kill();
    let _ = child.wait();
    while let Ok(line) = lines.recv_timeout(Duration::from_millis(500)) {
        log.push(line);
    }
    let all = log.join("\n");
    assert!(
        all.contains(&format!("POST /_vy/bygg/job/{job}/publish 200")),
        "{all}"
    );
    assert!(
        all.contains(&format!("GET /_vy/bygg/job/{job} 200")),
        "{all}"
    );
    let hex = vy_manifest::hex(&token);
    for secret in [
        hex.as_str(),
        &hex[..16],
        "Bearer",
        "Hej från Vy",
        "vy_sdk",
        "?x=1",
    ] {
        assert!(!all.contains(secret), "{secret} is in the log:\n{all}");
    }
    let seed = std::fs::read(managed_key_file(&dir, &ada.who().uid)).unwrap();
    assert!(!all.contains(&vy_manifest::hex(&seed)));
    let _ = std::fs::remove_dir_all(dir);
}

/// The site signs nothing on the build service's word (granskning 0149,
/// fynd 2): a service that says "built" of a module that does not hold
/// the ABI gets nothing signed and nothing published, and no key is made
/// for the account.
#[test]
fn the_site_signs_nothing_on_the_build_services_word() {
    let f = fake();
    let (server, dir) = site("word", Some(&f), &[]);
    let (token, _, uid) = account(&server, "ada");
    for (wat, said) in [
        (
            MODULE_WAT.replace(
                "(memory (export \"memory\") 2)",
                "(import \"vy\" \"evil\" (func)) (memory (export \"memory\") 2)",
            ),
            "vy::evil",
        ),
        (
            MODULE_WAT.replace(
                "(func (export \"vy_frame\") (param i32) (result i32) i32.const 0)",
                "",
            ),
            "vy_frame",
        ),
    ] {
        *f.module.lock().unwrap() = wat::parse_str(&wat).unwrap();
        let (job, state) = build(&server, &token);
        assert_eq!(state["state"], "built", "the service says so");
        let (status, answer) = call(
            &server,
            "POST",
            &format!("/_vy/bygg/job/{job}/publish"),
            Some(&token),
            br#"{"page": "hej"}"#,
        );
        let answer = String::from_utf8_lossy(&answer);
        assert_eq!(status, 422, "{answer}");
        assert!(answer.contains("does not hold the ABI"), "{answer}");
        assert!(answer.contains(said), "{answer}");
        assert!(!managed_key_file(&dir, &uid).exists());
        assert_eq!(user_get(&server, "ada", "/hej", MEDIA_PACKAGE).status, 404);
        assert_eq!(
            user_get(&server, "ada", "/.well-known/vy-key", "*/*").status,
            404
        );
    }
    // A module that holds is signed as before.
    *f.module.lock().unwrap() = wat::parse_str(MODULE_WAT).unwrap();
    let (job, _) = build(&server, &token);
    let (status, _) = call(
        &server,
        "POST",
        &format!("/_vy/bygg/job/{job}/publish"),
        Some(&token),
        br#"{"page": "hej"}"#,
    );
    assert_eq!(status, 200);
    assert!(managed_key_file(&dir, &uid).exists());
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}
