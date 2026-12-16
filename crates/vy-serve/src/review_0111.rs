//! Granskning 0111 (Brev, steg 1b och beslut 23): the relay as the review
//! tried it (`docs/reviews/0111-brev-1b.md`). The tests marked `fynd 2`
//! and `fynd 5` show what the page says and are ignored until they are
//! mended; the third holds.

use crate::brev::{Limits, NONCE};
use crate::tests::{config, site_dir};
use crate::{start, Reply, RequestInfo, Site, BREV_PREFIX};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv6Addr, TcpStream};
use std::path::{Path, PathBuf};
use vy_id::brev::{Mailbox, OP_PROVE, OP_PUBLISH};
use vy_id::client::{self, Identity, Transport};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";
const ORIGIN: &str = "vy://vy.example";

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// One request on `stream`, which stays open unless the server closes it:
/// the status, the head in lower case and the body.
fn ask_on(stream: &mut TcpStream, path: &str, body: &[u8]) -> (u16, String, Vec<u8>) {
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {HOST}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut got = Vec::new();
    let mut byte = [0u8; 1];
    while !got.ends_with(b"\r\n\r\n") {
        assert_eq!(stream.read(&mut byte).unwrap(), 1, "an answer");
        got.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&got).to_lowercase();
    let status = head.split(' ').nth(1).unwrap().parse().unwrap();
    let len: usize = head
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .map_or(0, |v| v.trim().parse().unwrap());
    let mut body = vec![0u8; len];
    stream.read_exact(&mut body).unwrap();
    (status, head, body)
}

/// One request over a socket of its own.
fn http(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {HOST}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).unwrap();
    let split = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = String::from_utf8_lossy(&answer[..split])
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, answer[split + 4..].to_vec())
}

fn relay(port: u16, verb: &str, body: &[u8]) -> (u16, Vec<u8>) {
    http(
        port,
        "POST",
        &format!("{BREV_PREFIX}{verb}"),
        &[&[1u8][..], body].concat(),
    )
}

struct Socket(u16);

impl Transport for Socket {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        Ok(http(
            self.0,
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            body,
        ))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let (_, body) = http(self.0, "GET", vy_id::WELL_KNOWN, &[]);
        String::from_utf8(body).map_err(|e| e.to_string())
    }
}

/// An envelope of the form for `device`, numbered `n`: what anybody can
/// send, with nothing in it.
fn junk(device: &[u8; 16], n: u32) -> Vec<u8> {
    let mut e = vec![1u8, 3];
    e.extend_from_slice(device);
    e.extend_from_slice(&[9; 28]);
    e.extend_from_slice(&n.to_le_bytes());
    e.extend_from_slice(&[7; 16]);
    e.resize(e.len() + 5 * 160 + 16, 0x55);
    assert_eq!(vy_brev::peek(&e), Ok(*device));
    e
}

fn post_from(site: &Site, verb: &str, body: &[u8], from: Option<IpAddr>) -> Reply {
    site.reply(&RequestInfo {
        method: "POST".into(),
        url: format!("{BREV_PREFIX}{verb}"),
        accept: None,
        if_none_match: None,
        host: None,
        body: [&[1u8][..], body].concat(),
        from,
    })
}

struct Direct<'a>(&'a Site);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = self.0.reply(&RequestInfo {
            method: "POST".into(),
            url: format!("{}{verb}", vy_id::PREFIX),
            accept: None,
            if_none_match: None,
            host: None,
            body: body.to_vec(),
            from: None,
        });
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = crate::tests::get(self.0, vy_id::WELL_KNOWN, "*/*");
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

/// A site that is an ID service, with Bo's device registered at its
/// relay: the site, its directory, the ID directory and Bo's device.
fn site_with_bo() -> (Site, PathBuf, PathBuf, [u8; 16]) {
    let (dir, _, _) = site_dir();
    let site = Site::open(&config(&dir)).unwrap();
    let id_dir = dir.join("id-data");
    site.open_id(&id_dir).unwrap();
    let id = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now_s()).unwrap();
    let mut mail = Mailbox::new(&id);
    let n = post_from(&site, "nonce", &[], None).body[1..].to_vec();
    let publication = mail.device(&id, ORIGIN, OP_PUBLISH, &n, now_s()).unwrap();
    let r = post_from(&site, "device", &[&n[..], &publication].concat(), None);
    assert_eq!(r.status, 200);
    let device = mail.device_cert(ORIGIN).unwrap().id();
    (site, dir, id_dir, device)
}

fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                todo.push(p);
            } else {
                out.push((p.clone(), std::fs::read(&p).unwrap()));
            }
        }
    }
    out
}

/// Fynd 2. Signal sends a sealed letter over a connection that never
/// carried who the sender is. A Vy page fetches its queue with its
/// device's proof and sends its letters through the same client, whose
/// HTTP agent keeps connections open for the next request (ureq: three
/// a host, 15 s), and `vy-serve` keeps them open. So one connection
/// carries Bo's proof and then a sealed letter, and the relay, or whoever
/// runs it, knows which device sent the letter even when a whole network
/// shares one address. Here, over one socket: a fetch with Bo's proof is
/// answered, and the connection stays open for the send that follows.
/// When the relay ends a connection after a proof (`Connection: close`),
/// a client has to send on another.
#[test]
#[ignore = "fynd 2"]
fn review_0111_a_proof_and_a_letter_share_no_connection() {
    let (dir, _, _) = site_dir();
    let id_dir = dir.join("id-data");
    let server = start(
        crate::Config {
            id_dir: Some(id_dir),
            ..config(&dir)
        },
        false,
    )
    .unwrap();
    let port = server.port();
    let bo: Identity =
        client::register(&mut Socket(port), HOST, "bosse", PASSWORD, now_s()).unwrap();
    let mut mail = Mailbox::new(&bo);
    let nonce = relay(port, "nonce", &[]).1[1..].to_vec();
    let publication = mail
        .device(&bo, ORIGIN, OP_PUBLISH, &nonce, now_s())
        .unwrap();
    assert_eq!(
        relay(port, "device", &[&nonce[..], &publication].concat()).0,
        200
    );
    let device = mail.device_cert(ORIGIN).unwrap().id();

    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let path = |verb: &str| format!("{BREV_PREFIX}{verb}");
    let (status, _, body) = ask_on(&mut stream, &path("nonce"), &[1]);
    assert_eq!((status, body.len()), (200, 1 + NONCE));
    let nonce = body[1..].to_vec();
    let proof = mail.device(&bo, ORIGIN, OP_PROVE, &nonce, now_s()).unwrap();
    let fetch = [&[1u8][..], &nonce, &proof, &0u64.to_le_bytes(), &[0]].concat();
    let (status, head, _) = ask_on(&mut stream, &path("fetch"), &fetch);
    assert_eq!(status, 200, "Bo's queue, by his proof");
    let closed = head.contains("connection: close");
    let then = if closed {
        None
    } else {
        Some(
            ask_on(
                &mut stream,
                &path("send"),
                &[&[1u8][..], &junk(&device, 1)].concat(),
            )
            .0,
        )
    };
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        closed,
        "the relay answered a send ({then:?}) on the connection that just carried Bo's proof"
    );
}

/// Fynd 5. What holds a stranger back is counted per address, an IPv6
/// address by its /64: 50 envelopes in one queue, 1 000 in a queue. One
/// home network is commonly a /56 (256 /64s) or a /48: twenty of its /64s
/// fill anybody's queue, for 30 days or until the page has opened and
/// acknowledged every one, at most 600 a minute. The letter of a real
/// contact from another address then gets 429.
#[test]
#[ignore = "fynd 5"]
fn review_0111_one_home_network_cannot_fill_a_queue() {
    let (site, dir, _, device) = site_with_bo();
    let limits = Limits::default();
    let networks = limits.max_queue / limits.max_envelopes;
    let mut n = 0u32;
    for net in 0..networks as u16 {
        // 2001:db8:42:1xx::/64, each in the /56 2001:db8:42:100::/56.
        let from = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0x42, 0x100 + net, 0, 0, 0, 1));
        for _ in 0..limits.max_envelopes {
            assert_eq!(
                post_from(&site, "send", &junk(&device, n), Some(from)).status,
                200
            );
            n += 1;
        }
    }
    let ada = Some(IpAddr::from([192, 0, 2, 10]));
    let status = post_from(&site, "send", &junk(&device, u32::MAX), ada).status;
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(
        status, 200,
        "{n} envelopes from one /56 fill Bo's queue, and a contact's letter is refused"
    );
}

/// Uppdraget, fråga 1 och 2: the address a letter came from is kept in
/// memory only, for the counts, and never on the disk. The relay's files
/// hold no byte of it, in what they hold or in their names, and a relay
/// started again on the same directory counts the address afresh: what it
/// had in the queue before is no longer the address's.
#[test]
fn review_0111_the_address_of_a_letter_is_never_on_the_disk() {
    let (site, dir, id_dir, device) = site_with_bo();
    let limits = Limits::default();
    let from = IpAddr::from([198, 51, 100, 77]);
    for n in 0..limits.max_envelopes as u32 {
        assert_eq!(
            post_from(&site, "send", &junk(&device, n), Some(from)).status,
            200
        );
    }
    assert_eq!(
        post_from(&site, "send", &junk(&device, 999), Some(from)).status,
        429,
        "the address's share of the queue, counted in memory"
    );
    let kept = files(&id_dir.join("brev"));
    assert!(
        kept.len() > limits.max_envelopes,
        "the queue is on the disk"
    );
    for needle in [&[198u8, 51, 100, 77][..], b"198.51.100.77", b"c633644d"] {
        for (path, bytes) in &kept {
            assert!(!bytes.windows(needle.len()).any(|w| w == needle));
            assert!(!path
                .to_string_lossy()
                .as_bytes()
                .windows(needle.len())
                .any(|w| w == needle));
        }
    }
    // Started again: the queue is there, the address's count is not.
    drop(site);
    let site = Site::open(&config(&dir)).unwrap();
    site.open_id(&id_dir).unwrap();
    assert_eq!(
        post_from(&site, "send", &junk(&device, 999), Some(from)).status,
        200
    );
    let _ = std::fs::remove_dir_all(dir);
}
