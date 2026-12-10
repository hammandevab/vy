//! The ID service over HTTP (docs/identitet/README.md): a real server on
//! loopback, asked the way a client asks.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use vy_id::client::{self, Failure, Transport};
use vy_id::VERSION;
use vy_serve::{start, Config, Handle};

const PASSWORD: &str = "en lång fras om älgar";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-serve-id-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A site with no pages that is an ID service keeping its accounts in
/// `id`, known as `host`.
fn serve(name: &str, id: Option<&PathBuf>, host: Option<&str>, behind_proxy: bool) -> Handle {
    start(
        Config {
            host_name: host.map(str::to_string),
            id_dir: id.cloned(),
            behind_proxy,
            ..Config::local(temp_dir(name))
        },
        false,
    )
    .unwrap()
}

/// One request on a connection of its own: the status and the body.
fn send(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &[u8],
) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    if !headers.iter().any(|(n, _)| n.eq_ignore_ascii_case("host")) {
        head.push_str("Host: localhost\r\n");
    }
    for (n, v) in headers {
        head.push_str(&format!("{n}: {v}\r\n"));
    }
    if method == "POST" && !headers.iter().any(|(n, _)| *n == "Transfer-Encoding") {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).unwrap();
    // A server that refuses a body without reading it may close first.
    let _ = stream.write_all(body);
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("an HTTP answer");
    let head = String::from_utf8_lossy(&answer[..split]).to_string();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    (status, answer[split + 4..].to_vec())
}

/// A client's way to the service on `port`.
struct Http {
    port: u16,
    headers: Vec<(&'static str, &'static str)>,
}

impl Transport for Http {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        Ok(send(
            self.port,
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            &self.headers,
            body,
        ))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let (status, body) = send(self.port, "GET", vy_id::WELL_KNOWN, &self.headers, b"");
        if status != 200 {
            return Err(format!("status {status}"));
        }
        String::from_utf8(body).map_err(|e| e.to_string())
    }
}

fn http(server: &Handle) -> Http {
    Http {
        port: server.port(),
        headers: Vec::new(),
    }
}

/// The whole of it over HTTP: an account is made, opened with the name
/// and the password, and the service says who an assertion is from. The
/// accounts and the key are there when the server has been restarted.
#[test]
fn an_account_is_made_opened_and_kept_over_http() {
    let id = temp_dir("kept-id");
    let server = serve("kept", Some(&id), Some("id.example"), false);
    let mut t = http(&server);
    let ada = client::register(&mut t, "id.example", "ada", PASSWORD, now()).unwrap();
    let again = client::login(&mut t, "id.example", "ada", PASSWORD, now()).unwrap();
    assert_eq!(again.who().uid, ada.who().uid);
    assert_eq!(
        client::login(&mut t, "id.example", "ada", "fel fel fel fel", now()).unwrap_err(),
        Failure::Wrong
    );
    let challenge = client::challenge(&mut t).unwrap();
    let said = client::check(
        &mut t,
        &challenge,
        &ada.assert("vy://id.example", &challenge).unwrap(),
    );
    assert_eq!(said.unwrap().2, "ada");
    // Answered: for the new account a nonce and the account; for each
    // login how the password becomes a key and a nonce, and for the right
    // one the login; then a nonce and the check. The refused login is
    // not counted.
    assert_eq!(server.stats().ids, 9);
    let key = t.key_file().unwrap();
    server.stop();

    let server = serve("kept-2", Some(&id), Some("id.example"), false);
    let mut t = http(&server);
    assert_eq!(t.key_file().unwrap(), key, "the same key signs");
    let mut there = client::login(&mut t, "id.example", "ada", PASSWORD, now()).unwrap();
    assert_eq!(there.who().uid, ada.who().uid);
    client::renew(&mut t, &mut there, now()).unwrap();
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
}

/// The service signs as the host the site was started as, whatever host
/// a request names: a server that took its name from a request would
/// vouch for whoever sent one.
#[test]
fn the_service_signs_as_the_site_and_not_as_a_request_s_host() {
    let id = temp_dir("host-id");
    let server = serve("host", Some(&id), Some("id.example"), false);
    let mut t = http(&server);
    let ada = client::register(&mut t, "id.example", "ada", PASSWORD, now()).unwrap();
    let mut forged = Http {
        port: server.port(),
        headers: vec![("Host", "ond.example"), ("X-Forwarded-Host", "ond.example")],
    };
    assert!(forged.key_file().unwrap().contains(" id.example "));
    // An assertion made for a page of the other host is not one for
    // this site, however the request is addressed.
    let challenge = client::challenge(&mut forged).unwrap();
    let elsewhere = ada.assert("vy://ond.example", &challenge).unwrap();
    let no = client::check(&mut forged, &challenge, &elsewhere);
    assert!(matches!(no, Err(Failure::Refused(403, _))), "{no:?}");
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
}

/// A site started without a directory for accounts is no ID service.
#[test]
fn a_site_without_a_directory_for_accounts_is_no_service() {
    let server = serve("none", None, None, false);
    let port = server.port();
    assert_eq!(send(port, "GET", vy_id::WELL_KNOWN, &[], b"").0, 404);
    assert_eq!(send(port, "POST", "/_vy/id/nonce", &[], &[VERSION]).0, 404);
    server.stop();
}

/// What a request must be to be read: a `POST` whose body is there, of
/// a stated length within the limit.
#[test]
fn a_request_that_is_not_a_small_post_is_refused_unread() {
    let id = temp_dir("small-id");
    let server = serve("small", Some(&id), None, false);
    let port = server.port();
    assert_eq!(send(port, "POST", "/_vy/id/nonce", &[], &[VERSION]).0, 200);
    assert_eq!(send(port, "GET", "/_vy/id/nonce", &[], b"").0, 405);
    assert_eq!(send(port, "POST", "/_vy/id/annat", &[], &[VERSION]).0, 404);
    let big = vec![VERSION; vy_id::MAX_BODY + 1];
    assert_eq!(send(port, "POST", "/_vy/id/register", &[], &big).0, 413);
    let chunked = [("Transfer-Encoding", "chunked")];
    assert_eq!(
        send(
            port,
            "POST",
            "/_vy/id/nonce",
            &chunked,
            b"1\r\n\x01\r\n0\r\n\r\n"
        )
        .0,
        411
    );
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
}

/// The limits count by the asker's address. Behind a proxy that is the
/// address the proxy wrote; with no proxy it is the connection's own,
/// and a header that names another changes nothing.
#[test]
fn the_limits_count_by_the_address_a_proxy_wrote_only_behind_one() {
    let id = temp_dir("proxy-id");
    let server = serve("proxy", Some(&id), None, true);
    let port = server.port();
    let ask = |address: &str| {
        send(
            port,
            "POST",
            "/_vy/id/nonce",
            &[("X-Real-IP", address)],
            &[VERSION],
        )
        .0
    };
    let refused = (0..130).filter(|_| ask("192.0.2.1") == 429).count();
    assert_eq!(refused, 10, "120 a minute from one address");
    assert_eq!(ask("192.0.2.2"), 200, "another address is not held up");
    server.stop();
    let _ = std::fs::remove_dir_all(&id);

    let id = temp_dir("direct-id");
    let server = serve("direct", Some(&id), None, false);
    let port = server.port();
    let mut refused = 0;
    for k in 0..130 {
        let named = format!("192.0.2.{k}");
        let status = send(
            port,
            "POST",
            "/_vy/id/nonce",
            &[("X-Real-IP", &named)],
            &[VERSION],
        )
        .0;
        refused += usize::from(status == 429);
    }
    assert_eq!(
        refused, 10,
        "the connection's address counts, not the header"
    );
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
}

// ---- granskning 0065 ----
//
// Review 0065 (docs/reviews/0065-vy-id-1.md). A test that is ignored is
// red on the branch and names its finding; the others hold.

/// Finding 9. Behind a proxy, an address the caller wrote itself is
/// never the one the limits count by: when a request has two `X-Real-IP`
/// the proxy's is the last, and the first is anybody's.
///
/// On the branch: the first is taken. Everything then rests on the proxy
/// taking a caller's own header away. Railway's documentation says its
/// edge sets the header; that it replaces a caller's is said in its
/// forum, not there, and no test of ours can show it. A server that takes
/// the last one (or none when there are two) is right with either kind
/// of proxy.
#[test]
fn review_0065_an_address_a_caller_wrote_before_the_proxy_s_is_not_counted_by() {
    let id = temp_dir("review-two-id");
    let server = serve("review-two", Some(&id), None, true);
    let port = server.port();
    let mut answered = 0;
    for k in 0..130 {
        let own = format!("198.51.100.{k}");
        let headers = [("X-Real-IP", own.as_str()), ("X-Real-IP", "192.0.2.7")];
        let status = send(port, "POST", "/_vy/id/nonce", &headers, &[VERSION]).0;
        answered += usize::from(status == 200);
    }
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
    assert!(
        answered <= 120,
        "{answered} of 130 answered in a minute to one asker who wrote an address of its own first"
    );
}

/// Behind a proxy, askers whose address the proxy did not write, or
/// wrote as something that is no address, share one limit between them:
/// such a request is not let past the limits, and it is not counted
/// under the proxy's own address either. One asker with an address is
/// not held up by them.
#[test]
fn review_0065_behind_a_proxy_askers_without_an_address_share_one_limit() {
    let id = temp_dir("review-none-id");
    let server = serve("review-none", Some(&id), None, true);
    let port = server.port();
    let unknown: [&[(&str, &str)]; 5] = [
        &[],
        &[("X-Real-IP", "")],
        &[("X-Real-IP", "inte en adress")],
        &[("X-Real-IP", "192.0.2.1:4000")],
        &[("X-Forwarded-For", "192.0.2.1")],
    ];
    let refused = (0..130)
        .filter(|k| send(port, "POST", "/_vy/id/nonce", unknown[k % 5], &[VERSION]).0 == 429)
        .count();
    assert_eq!(refused, 10, "120 a minute for all of them together");
    let known = [("X-Real-IP", " 2001:db8::7 ")];
    assert_eq!(
        send(port, "POST", "/_vy/id/nonce", &known, &[VERSION]).0,
        200
    );
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
}

/// What the service's routes answer to what is not a small `POST`:
/// another method is refused and no body read; a body of exactly the
/// limit is read (and here is no request), one byte more is not; a body
/// that waits for a go-ahead is not waited for; what follows a `?` is
/// not part of the verb, and a verb is the whole of the path after the
/// prefix. Nothing of this makes an account or stops the server.
#[test]
fn review_0065_what_is_not_a_small_post_to_the_service_is_answered_unread() {
    let id = temp_dir("review-small-id");
    let server = serve("review-small", Some(&id), None, false);
    let port = server.port();
    for method in ["HEAD", "PUT", "DELETE", "PATCH", "OPTIONS"] {
        let (status, body) = send(port, method, "/_vy/id/nonce", &[], b"");
        assert_eq!(status, 405, "{method}");
        assert!(body.len() < 40, "{method}: no nonce in a refusal");
    }
    let most = vec![VERSION; vy_id::MAX_BODY];
    assert_eq!(send(port, "POST", "/_vy/id/register", &[], &most).0, 400);
    let over = vec![VERSION; vy_id::MAX_BODY + 1];
    assert_eq!(send(port, "POST", "/_vy/id/register", &[], &over).0, 413);
    let waits = [("Expect", "100-continue")];
    assert_eq!(
        send(port, "POST", "/_vy/id/nonce", &waits, &[VERSION]).0,
        417
    );
    assert_eq!(
        send(port, "POST", "/_vy/id/nonce?x=1", &[], &[VERSION]).0,
        200
    );
    for (path, status) in [
        ("/_vy/id/nonce/", 404),
        ("/_vy/id/", 404),
        ("/_vy/id/%6eonce", 404),
        ("/_vy/id/NONCE", 404),
        ("/_vy/id", 405),
        ("/.well-known/vy-id", 405),
    ] {
        assert_eq!(
            send(port, "POST", path, &[], &[VERSION]).0,
            status,
            "{path}"
        );
    }
    // An empty body, and one of the wrong version.
    assert_eq!(send(port, "POST", "/_vy/id/nonce", &[], b"").0, 400);
    assert_eq!(send(port, "POST", "/_vy/id/nonce", &[], &[2]).0, 400);
    assert_eq!(send(port, "POST", "/_vy/id/nonce", &[], &[VERSION]).0, 200);
    assert_eq!(server.stats().ids, 2, "the two nonces");
    server.stop();
    let _ = std::fs::remove_dir_all(&id);
}

/// Finding 11. A site that has no host name is no ID service: asked to
/// be one, it refuses, or it signs under a name a client can ask for.
///
/// On the branch: `Site::open_id` says the name "must be set" and takes
/// the empty name it has before the server is bound. The service then
/// signs certificates for the issuer "" and shows a key file no client
/// can read. `start` sets the name first, so the server itself is not
/// touched; the trap is for whoever builds on `Site` next.
#[test]
fn review_0065_a_site_without_a_name_is_no_service_or_has_one() {
    let (dir, id) = (temp_dir("review-nameless"), temp_dir("review-nameless-id"));
    let site = vy_serve::Site::open(&Config::local(&dir)).unwrap();
    let opened = site.open_id(&id);
    let shown = site.reply(&vy_serve::RequestInfo {
        method: "GET".into(),
        url: vy_id::WELL_KNOWN.into(),
        accept: None,
        if_none_match: None,
        host: None,
        body: Vec::new(),
        from: None,
    });
    let named = vy_id::parse_key_file(&String::from_utf8_lossy(&shown.body)).map(|(host, _)| host);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&id);
    assert!(
        opened.is_err() || named.is_some(),
        "a service that signs as {:?}",
        String::from_utf8_lossy(&shown.body)
    );
}

/// `vy-serve` itself, started the way the image starts it, with what it
/// writes to its log read back.
struct Started {
    child: std::process::Child,
    lines: std::sync::mpsc::Receiver<String>,
    log: Vec<String>,
}

impl Started {
    fn new(site: &PathBuf, id: &PathBuf, railway_domain: Option<&str>) -> Started {
        // Since the review: on Railway, with the volume Railway says it
        // has mounted. Without one under the accounts' directory the
        // server there is no ID service.
        let mount = railway_domain.map(|_| id.parent().unwrap().to_path_buf());
        Started::mounted(site, id, railway_domain, mount.as_deref())
    }

    /// The same, with the volume Railway says it has mounted at `mount`,
    /// or none.
    fn mounted(
        site: &PathBuf,
        id: &PathBuf,
        railway_domain: Option<&str>,
        mount: Option<&std::path::Path>,
    ) -> Started {
        use std::io::BufRead;
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_vy-serve"));
        command
            .env_remove("VY_HOST_NAME")
            .env_remove("VY_BEHIND_PROXY")
            .env_remove("VY_PUBLIC_KEY")
            .env_remove("RAILWAY_PUBLIC_DOMAIN")
            .env("VY_DIR", site)
            .env("VY_ID_DIR", id)
            .env("VY_BIND", "127.0.0.1")
            .env("PORT", "0")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped());
        command.env_remove("RAILWAY_VOLUME_MOUNT_PATH");
        if let Some(domain) = railway_domain {
            command.env("RAILWAY_PUBLIC_DOMAIN", domain);
        }
        if let Some(mount) = mount {
            command.env("RAILWAY_VOLUME_MOUNT_PATH", mount);
        }
        let mut child = command.spawn().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, lines) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stderr)
                .lines()
                .map_while(Result::ok)
            {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Started {
            child,
            lines,
            log: Vec::new(),
        }
    }

    /// Read the log until a line has `text`: that line. `None` when the
    /// server stopped, or said nothing for twenty seconds, before one.
    fn until(&mut self, text: &str) -> Option<String> {
        loop {
            let line = self
                .lines
                .recv_timeout(std::time::Duration::from_secs(20))
                .ok()?;
            self.log.push(line.clone());
            if line.contains(text) {
                return Some(line);
            }
        }
    }

    /// Stop the server: everything it wrote to its log.
    fn stop(mut self) -> Vec<String> {
        let _ = self.child.kill();
        let _ = self.child.wait();
        while let Ok(line) = self
            .lines
            .recv_timeout(std::time::Duration::from_millis(500))
        {
            self.log.push(line);
        }
        self.log
    }
}

/// The server as the image starts it on Railway: with nothing but the
/// environment, it signs as Railway's public domain and never as a
/// request's host, counts by the address in `X-Real-IP` without being
/// told to, and writes of a request to the service its method, its
/// path, its status and a length, and nothing of its body. Started
/// again with its key gone and the accounts there, it is no ID service
/// and makes no new key. (As reviewed the whole site did not start
/// then; since the review it is served, says why it is no ID service,
/// and answers 404 where the service was.)
#[test]
fn review_0065_the_server_as_the_image_starts_it() {
    let site = temp_dir("review-image-site");
    let id = temp_dir("review-image-id");
    let domain = "vy-prov.up.railway.app";
    let mut started = Started::new(&site, &id, Some(domain));
    let line = started.until("vy-serve: ").expect("the server starts");
    let port: u16 = line
        .split(" as vy://")
        .next()
        .and_then(|l| l.rsplit(':').next())
        .and_then(|p| p.parse().ok())
        .expect("the port");
    let signs = started.until("id: this site is an ID service").unwrap();
    assert!(
        signs.contains(&format!("it signs as {domain} with the key ")),
        "{signs}"
    );

    let mut t = Http {
        port,
        headers: vec![
            ("Host", "ond.example"),
            ("X-Forwarded-Host", "ond.example"),
            ("X-Real-IP", "192.0.2.1"),
        ],
    };
    assert!(t.key_file().unwrap().contains(&format!(" {domain} ")));
    // A name no key in the log can spell: a key is written as hex.
    let zorro = client::register(&mut t, domain, "zorro", PASSWORD, now()).unwrap();
    assert_eq!(zorro.who().issuer, domain);
    client::login(&mut t, domain, "zorro", PASSWORD, now()).unwrap();
    assert_eq!(
        client::login(&mut t, domain, "zorro", "fel fel fel fel", now()).unwrap_err(),
        Failure::Wrong
    );
    // Eight requests so far from 192.0.2.1 this minute: two for the new
    // account, three for each login. It gets 120, and another address is
    // not held up: the header is what is counted by.
    let ask = |address: &str| {
        send(
            port,
            "POST",
            "/_vy/id/nonce",
            &[("X-Real-IP", address)],
            &[VERSION],
        )
        .0
    };
    let refused = (0..122).filter(|_| ask("192.0.2.1") == 429).count();
    assert_eq!(refused, 10);
    assert_eq!(ask("192.0.2.2"), 200);

    let log = started.stop();
    let to_id: Vec<&String> = log.iter().filter(|l| l.contains("/_vy/id/")).collect();
    assert!(
        to_id.len() >= 130,
        "every request to the service is written"
    );
    for line in &to_id {
        let words: Vec<&str> = line.split(' ').collect();
        let plain = words.len() == 4
            && words[0] == "POST"
            && words[1].starts_with("/_vy/id/")
            && words[2].parse::<u16>().is_ok()
            && words[3].parse::<usize>().is_ok();
        assert!(plain, "{line}");
    }
    assert!(to_id
        .iter()
        .any(|l| l.starts_with("POST /_vy/id/login 403 ")));
    let all = log.join("\n");
    for secret in ["zorro", PASSWORD, "192.0.2.1"] {
        assert!(!all.contains(secret), "{secret} in the log");
    }

    // The key is gone, the accounts are there.
    std::fs::remove_file(id.join("issuer.key")).unwrap();
    let mut started = Started::new(&site, &id, Some(domain));
    let why = started.until("is missing");
    assert!(
        why.as_ref()
            .is_some_and(|l| l.starts_with("id: NOT an ID service")),
        "{why:?}"
    );
    let line = started.until("vy-serve: ").expect("the site is served");
    let port: u16 = line
        .split(" as vy://")
        .next()
        .and_then(|l| l.rsplit(':').next())
        .and_then(|p| p.parse().ok())
        .expect("the port");
    assert_eq!(send(port, "GET", vy_id::WELL_KNOWN, &[], &[]).0, 404);
    assert_eq!(send(port, "POST", "/_vy/id/nonce", &[], &[VERSION]).0, 404);
    assert_eq!(send(port, "GET", "/", &[], &[]).0, 200);
    assert!(!id.join("issuer.key").exists(), "and no new key is made");
    let log = started.stop();
    assert!(
        !log.iter().any(|l| l.contains("this site is an ID service")),
        "{log:?}"
    );
    let _ = std::fs::remove_dir_all(&site);
    let _ = std::fs::remove_dir_all(&id);
}

// ---- efter granskning 0065 ----

/// On Railway a directory that is on no volume is new at every deploy:
/// an ID service there would lose its key and every account each time,
/// and every name would be anybody's again. The server as the image
/// starts it is therefore an ID service only when Railway says it has
/// mounted a volume that holds the accounts' directory; without one the
/// site is served, says why it is no ID service, and makes no key.
#[test]
fn on_railway_without_a_volume_the_site_is_no_id_service() {
    let site = temp_dir("volume-site");
    let id = temp_dir("volume-id");
    let domain = "vy-prov.up.railway.app";
    // The volume somewhere else, and none at all.
    for mount in [Some(std::path::Path::new("/var/annan")), None] {
        let mut started = Started::mounted(&site, &id, Some(domain), mount);
        let line = started.until("vy-serve: ").expect("the site is served");
        let port: u16 = line
            .split(" as vy://")
            .next()
            .and_then(|l| l.rsplit(':').next())
            .and_then(|p| p.parse().ok())
            .expect("the port");
        let answers = (
            send(port, "GET", "/", &[], &[]).0,
            send(port, "GET", vy_id::WELL_KNOWN, &[], &[]).0,
            send(port, "POST", "/_vy/id/nonce", &[], &[VERSION]).0,
        );
        let log = started.stop();
        assert_eq!(answers, (200, 404, 404), "volume at {mount:?}");
        assert!(
            log.iter()
                .any(|l| l.starts_with("id: NOT an ID service") && l.contains("volume")),
            "{log:?}"
        );
        assert!(!log.iter().any(|l| l.contains("this site is an ID service")));
        assert!(!id.join("issuer.key").exists(), "no key is made");
    }
    // With the volume where the accounts are, it is one.
    let mut started = Started::mounted(&site, &id, Some(domain), Some(&id));
    assert!(started.until("id: this site is an ID service").is_some());
    started.stop();
    assert!(id.join("issuer.key").exists());
    let _ = std::fs::remove_dir_all(&site);
    let _ = std::fs::remove_dir_all(&id);
}
