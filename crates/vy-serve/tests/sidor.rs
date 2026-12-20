//! The users' pages end to end (`docs/bygg/README.md`, SPEC-7.4.9): a real
//! server on loopback known as `www.vyber.test`, with users' pages under
//! `sidor.vyber.test`; an account made, a publishing key made on the
//! page `publicera`'s interface, a page uploaded, all over HTTP; and the page
//! fetched by the client's own `vy-proto`, whose names resolve to a
//! public address while every connection goes to the server, with DNS as
//! a test says.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vy_id::client::{self, Transport};
use vy_manifest::{Draft, Grant, Package, SigningKey};
use vy_proto::{Address, DnsError, Options, Restriction, TxtResolver};
use vy_serve::{start, Config, Handle};

const PASSWORD: &str = "en lång fras om älgar";
const SITE: &str = "www.vyber.test";
const ZONE: &str = "sidor.vyber.test";
/// A public address (TEST-NET-3) every name resolves to (SPEC-9.5.3).
const PUBLIC: &str = "203.0.113.10";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-serve-sidor-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// One request on a connection of its own to `host`: the status and the
/// body.
fn send(port: u16, host: &str, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    // A test fails rather than hangs when no answer comes.
    let limit = Some(std::time::Duration::from_secs(30));
    stream.set_read_timeout(limit).unwrap();
    stream.set_write_timeout(limit).unwrap();
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    if method == "POST" {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).unwrap();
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

struct Http(u16);

impl Transport for Http {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        Ok(send(
            self.0,
            SITE,
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            body,
        ))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let (_, body) = send(self.0, SITE, "GET", vy_id::WELL_KNOWN, b"");
        String::from_utf8(body).map_err(|e| e.to_string())
    }
}

/// DNS as a test says: an answer per name, nothing for the rest.
#[derive(Clone, Default)]
struct Dns(Arc<Mutex<HashMap<String, Vec<String>>>>);

impl TxtResolver for Dns {
    fn txt(&self, name: &str) -> Result<Vec<String>, DnsError> {
        Ok(self
            .0
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or_default())
    }
}

/// A page that asks for its own server and for storage, signed by `key`.
fn package(key: &SigningKey, host: &str) -> Vec<u8> {
    let mut draft =
        Draft::from_json(include_str!("../../../conformance/manifests/hello.json")).unwrap();
    draft.capabilities.net = Some(vy_manifest::NetRequest {
        origins: vec![format!("https://{host}")],
    });
    draft.capabilities.storage = Some(vy_manifest::StorageRequest { quota_kb: 64 });
    let wasm = wat::parse_str(
        r#"(module (memory (export "memory") 2)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    manifest.sign(key);
    Package {
        manifest,
        module: wasm,
        resources: Vec::new(),
    }
    .pack()
    .unwrap()
}

/// The server, and a publishing key of the account `ada` on it.
fn published(name: &str, user: &SigningKey) -> (Handle, PathBuf) {
    let dir = temp_dir(name);
    let site = dir.join("site");
    std::fs::create_dir_all(&site).unwrap();
    let server = start(
        Config {
            host_name: Some(SITE.into()),
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            ..Config::local(&site)
        },
        false,
    )
    .unwrap();
    let port = server.port();
    let ada = client::register(&mut Http(port), SITE, "ada", PASSWORD, now()).unwrap();
    let nonce = client::challenge(&mut Http(port)).unwrap();
    let assertion = ada.assert(&format!("vy://{SITE}"), &nonce).unwrap();
    let (status, opened) = send(
        port,
        SITE,
        "POST",
        "/_vy/sidor/open",
        &[&[1u8][..], &nonce, &assertion].concat(),
    );
    assert_eq!(status, 200, "{}", String::from_utf8_lossy(&opened));
    let ticket = &opened[1..33];
    let (status, created) = send(
        port,
        SITE,
        "POST",
        "/_vy/sidor/create",
        &[&[1u8][..], ticket].concat(),
    );
    assert_eq!(status, 200);
    let token = &created[1..33];
    let host = format!("ada.{ZONE}");
    let body = [
        &[1u8][..],
        token,
        &user.public().to_bytes(),
        &package(user, &host),
    ]
    .concat();
    let (status, answer) = send(port, SITE, "POST", "/_vy/sidor/upload/spel", &body);
    assert_eq!(
        (status, String::from_utf8_lossy(&answer).into_owned()),
        (200, format!("vy://{host}/spel\n"))
    );
    (server, dir)
}

/// The zone's TXT record as the server says it: the text between quotes.
fn zone_record(server: &Handle) -> String {
    let (_, line) = server.site().sidor_dns().unwrap();
    line.split('"').nth(1).unwrap().to_string()
}

/// A page published on vyber.se under the user's own host is fetched by
/// a client that has never seen the host, trusted because the zone
/// vouches for its key (SPEC-7.4.9), its key pinned, and granted its own
/// server and storage by the default policy; the site's own key is not
/// the page's, and the page's origin is not the site's.
#[test]
fn a_published_page_is_trusted_through_the_zone() {
    let user = SigningKey::from_seed(&[42; 32]);
    let (server, dir) = published("trusted", &user);
    let dns = Dns::default();
    dns.0
        .lock()
        .unwrap()
        .insert(vy_manifest::dns_txt_name(ZONE), vec![zone_record(&server)]);
    let host = format!("ada.{ZONE}");
    let fetcher = vy_proto::test_net::fetcher(
        Options::new(dir.join("cache")),
        Box::new(dns.clone()),
        server.port(),
        &[(&host, &[PUBLIC]), (SITE, &[PUBLIC])],
    )
    .unwrap();
    let a = Address::parse(&format!("vy://{host}/spel")).unwrap();
    let page = fetcher.fetch(&a).unwrap();
    assert!(page.trusted(), "{:?}", page.restriction());
    assert_eq!(page.origin(), format!("vy://{host}"));
    assert_ne!(page.origin(), format!("vy://{SITE}"));
    assert_eq!(
        page.grants(),
        [("net", Grant::Auto), ("storage", Grant::Auto)]
    );
    assert_eq!(
        fetcher
            .keys()
            .pinned(&page.origin(), &user.public().key_id()),
        Some(user.public())
    );
    assert!(!fetcher.keys().has_pins(&format!("vy://{SITE}")));
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Without the zone's record the page is one DNS says nothing about
/// (SPEC-7.4.7), as a client before SPEC-7.4.9 sees every user's page;
/// with a record of another key, restricted without a question.
#[test]
fn without_the_zones_record_the_page_is_unconfirmed() {
    let user = SigningKey::from_seed(&[42; 32]);
    let (server, dir) = published("unconfirmed", &user);
    let host = format!("ada.{ZONE}");
    let a = Address::parse(&format!("vy://{host}/spel")).unwrap();
    let fetch = |dns: Dns, cache: &str| {
        let fetcher = vy_proto::test_net::fetcher(
            Options::new(dir.join(cache)),
            Box::new(dns),
            server.port(),
            &[(&host, &[PUBLIC])],
        )
        .unwrap();
        let page = fetcher.fetch(&a).unwrap();
        assert!(!fetcher.keys().has_pins(&page.origin()));
        page
    };
    let page = fetch(Dns::default(), "cache-none");
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsNoRecord {
            name: vy_manifest::dns_txt_name(&host)
        })
    );
    assert_eq!(page.grants()[0], ("net", Grant::Ask));

    let other = Dns::default();
    other.0.lock().unwrap().insert(
        vy_manifest::dns_txt_name(ZONE),
        vec![vy_manifest::dns_txt_delegation_record(
            &SigningKey::from_seed(&[7; 32]).public(),
        )],
    );
    let page = fetch(other, "cache-other");
    assert!(matches!(
        page.restriction(),
        Some(Restriction::DelegationFailed { .. })
    ));
    assert!(page.grants().iter().all(|(_, g)| *g == Grant::Denied));
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}
