//! The ID service over HTTP (docs/identitet/README.md): a real server on
//! loopback, asked the way a client asks.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use vy_id::client::{self, Failure, Transport};
use vy_id::{Kdf, VERSION};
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
    let ada = client::register(&mut t, "id.example", "ada", PASSWORD, Kdf::LEAST, now()).unwrap();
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
        &ada.assert("vy://id.example", &challenge),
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
    let ada = client::register(&mut t, "id.example", "ada", PASSWORD, Kdf::LEAST, now()).unwrap();
    let mut forged = Http {
        port: server.port(),
        headers: vec![("Host", "ond.example"), ("X-Forwarded-Host", "ond.example")],
    };
    assert!(forged.key_file().unwrap().contains(" id.example "));
    // An assertion made for a page of the other host is not one for
    // this site, however the request is addressed.
    let challenge = client::challenge(&mut forged).unwrap();
    let elsewhere = ada.assert("vy://ond.example", &challenge);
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
