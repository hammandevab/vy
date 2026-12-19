//! Granskning 0109 (Brev, steg 1): the relay as the review tried it.
//!
//! The two tests the author named and did not write are here and hold:
//! two wallets through one relay over a socket, in the wrong order and
//! twice (`review_0109_brev_two_clients_through_one_relay`), and the
//! server's log of the same, read back from a child process
//! (`review_0109_brev_relay_logs_no_body_and_no_key`). The tests marked
//! `fynd 3` and `fynd 7` show what `docs/reviews/0109-brev.md` says.

use crate::brev::{Limits, NONCE};
use crate::tests::{config, site_dir};
use crate::{start, Reply, RequestInfo, Site, BREV_PREFIX};
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv6Addr, TcpStream};
use std::path::{Path, PathBuf};
use vy_id::brev::{
    Letter, Mailbox, CHANGED, KNOWN, NEW, OP_PROVE, OP_PUBLISH, TO_BUNDLE, TO_SESSION,
};
use vy_id::client::{self, Identity, Transport};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";
const ORIGIN: &str = "vy://vy.example";
/// The letters' texts: none may be anywhere on the relay or in its log.
const TEXTS: [&str; 4] = [
    "ett hemligt brev om algar",
    "det andra hemliga brevet",
    "det tredje hemliga brevet",
    "svaret ar ocksa hemligt",
];

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// One HTTP/1.1 request over a socket of its own: the status and body.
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
    let split = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("a head");
    let status = String::from_utf8_lossy(&answer[..split])
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    (status, answer[split + 4..].to_vec())
}

/// A relay verb over the socket, with the version byte.
fn relay(port: u16, verb: &str, body: &[u8]) -> (u16, Vec<u8>) {
    http(
        port,
        "POST",
        &format!("{BREV_PREFIX}{verb}"),
        &[&[1u8][..], body].concat(),
    )
}

/// The ID service over the socket, as a client reaches it.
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
        let (status, body) = http(self.0, "GET", vy_id::WELL_KNOWN, &[]);
        assert_eq!(status, 200);
        String::from_utf8(body).map_err(|e| e.to_string())
    }
}

/// A person with an account at the server and a wallet's mailbox.
struct Person {
    id: Identity,
    mail: Mailbox,
}

impl Person {
    fn new(port: u16, name: &str) -> Person {
        let id = client::register(&mut Socket(port), HOST, name, PASSWORD, now_s()).unwrap();
        let mail = Mailbox::new(&id);
        Person { id, mail }
    }

    fn device(&mut self, op: u8, nonce: &[u8]) -> Vec<u8> {
        self.mail
            .device(&self.id, ORIGIN, op, nonce, now_s())
            .unwrap()
    }

    fn register(&mut self, port: u16) -> u16 {
        let nonce = nonce(port);
        let publication = self.device(OP_PUBLISH, &nonce);
        relay(port, "device", &[&nonce[..], &publication].concat()).0
    }

    fn proven(&mut self, port: u16) -> Vec<u8> {
        let nonce = nonce(port);
        let proof = self.device(OP_PROVE, &nonce);
        [&nonce[..], &proof].concat()
    }

    fn fetch_body(&mut self, port: u16, cursor: u64, wait: bool) -> Vec<u8> {
        [
            &self.proven(port)[..],
            &cursor.to_le_bytes(),
            &[u8::from(wait)],
        ]
        .concat()
    }

    fn seal(&mut self, to: u8, recipient: &[u8], text: &[u8]) -> Vec<u8> {
        let letter = Letter {
            to,
            recipient,
            art: vy_id::brev::ART_TEXT,
            text,
            approved: true,
        };
        self.mail.seal(&self.id, ORIGIN, letter, now_s()).unwrap()
    }

    /// `msg_open`: the status and the text, or none.
    fn open(&mut self, envelope: &[u8]) -> Option<(u8, Vec<u8>)> {
        let b = self.mail.open(&self.id, ORIGIN, envelope, now_s()).ok()?;
        let service = usize::from(b[17]);
        let name = usize::from(b[18 + service + 16]);
        // Since beslut 23 the letter's art comes after the device.
        let text = 18 + service + 16 + 1 + name + 16 + 1 + 4;
        Some((b[16], b[text..].to_vec()))
    }

    /// The three secrets of the device for ORIGIN, read out of the
    /// wallet's file: its signing seed, its X25519 identity key and its
    /// signed prekey. Whether they are where this reads them is checked
    /// against the device's certificate just before them.
    fn secrets(&self) -> Vec<Vec<u8>> {
        let b = self.mail.to_bytes();
        let mut at = 4 + 32 + 1;
        at += 1 + usize::from(b[at]);
        let len = u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        at += 4;
        let d = &b[at..at + len];
        let cert = self.mail.device_cert(ORIGIN).unwrap().to_bytes();
        assert_eq!(
            &d[4..4 + cert.len()],
            &cert[..],
            "the device as the file has it"
        );
        let mut p = 4 + cert.len();
        p += 2 + usize::from(u16::from_le_bytes([d[p], d[p + 1]]));
        let signing = d[p..p + 32].to_vec();
        let identity = d[p + 32..p + 64].to_vec();
        assert_eq!(d[p + 64], 1, "a signed prekey");
        let prekey = d[p + 64 + 1 + 4 + 64..p + 64 + 1 + 4 + 64 + 32].to_vec();
        vec![signing, identity, prekey]
    }
}

fn nonce(port: u16) -> Vec<u8> {
    let (status, body) = relay(port, "nonce", &[]);
    assert_eq!(status, 200);
    assert_eq!(body.len(), 1 + NONCE);
    body[1..].to_vec()
}

fn envelopes(body: &[u8]) -> Vec<(u64, Vec<u8>)> {
    assert_eq!(body[0], 1);
    let count = u16::from_le_bytes([body[1], body[2]]);
    let mut at = 3;
    let mut out = Vec::new();
    for _ in 0..count {
        let id = u64::from_le_bytes(body[at..at + 8].try_into().unwrap());
        let len = usize::from(u16::from_le_bytes([body[at + 8], body[at + 9]]));
        out.push((id, body[at + 10..at + 10 + len].to_vec()));
        at += 10 + len;
    }
    assert_eq!(at, body.len());
    out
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

fn holds(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// What an exchange left that must be nowhere on the relay: the texts,
/// the envelopes as they went (for the log), and each wallet's secrets.
struct Exchanged {
    secrets: Vec<Vec<u8>>,
    envelopes: Vec<Vec<u8>>,
}

/// Ada and Bo through the relay of the server on `port`: three letters
/// from Ada, sent, one of them twice; opened by Bo last first, one of them
/// twice; acknowledged; one sent again after that; Bo's answer wakes Ada's
/// waiting fetch.
fn exchange(port: u16) -> Exchanged {
    let mut ada = Person::new(port, "ada");
    let mut bo = Person::new(port, "bosse");
    assert_eq!(ada.register(port), 200);
    assert_eq!(bo.register(port), 200);

    let (status, bundle) = relay(port, "keys", b"bosse");
    assert_eq!(status, 200);
    let first = ada.seal(TO_BUNDLE, &bundle[1..], TEXTS[0].as_bytes());
    let session: [u8; 16] = first[..16].try_into().unwrap();
    let mut sent = vec![first[32..].to_vec()];
    for text in &TEXTS[1..3] {
        sent.push(ada.seal(TO_SESSION, &session, text.as_bytes())[32..].to_vec());
    }
    for e in &sent {
        assert_eq!(relay(port, "send", e).0, 200);
    }
    assert_eq!(
        relay(port, "send", &sent[1]).0,
        409,
        "the same envelope twice"
    );

    let body = bo.fetch_body(port, 0, false);
    let (status, answer) = relay(port, "fetch", &body);
    assert_eq!(status, 200);
    let queue = envelopes(&answer);
    assert_eq!(queue.len(), 3);
    // The last first, then the middle twice, then the first.
    let (status, text) = bo.open(&queue[2].1).unwrap();
    assert_eq!((status, &text[..]), (NEW, TEXTS[2].as_bytes()));
    assert_eq!(bo.open(&queue[1].1).unwrap().1, TEXTS[1].as_bytes());
    assert_eq!(bo.open(&queue[1].1), None, "opened once");
    assert_eq!(bo.open(&queue[0].1).unwrap().1, TEXTS[0].as_bytes());
    let mut ack = bo.proven(port);
    ack.push(3);
    for (id, _) in &queue {
        ack.extend_from_slice(&id.to_le_bytes());
    }
    assert_eq!(relay(port, "ack", &ack).0, 200);
    assert_eq!(
        relay(port, "send", &sent[0]).0,
        409,
        "acknowledged, then sent again"
    );
    let empty = bo.fetch_body(port, 0, false);
    assert_eq!(relay(port, "fetch", &empty).1, [1, 0, 0]);

    // Ada waits; Bo's answer ends the wait.
    let waiting = ada.fetch_body(port, 0, true);
    let waiter = std::thread::spawn(move || relay(port, "fetch", &waiting));
    std::thread::sleep(std::time::Duration::from_millis(300));
    let reply = bo.seal(TO_SESSION, &session, TEXTS[3].as_bytes());
    sent.push(reply[32..].to_vec());
    assert_eq!(relay(port, "send", &reply[32..]).0, 200);
    let (status, answer) = waiter.join().unwrap();
    assert_eq!(status, 200);
    let got = envelopes(&answer);
    assert_eq!(got.len(), 1);
    let (status, text) = ada.open(&got[0].1).unwrap();
    assert_eq!((status, &text[..]), (KNOWN, TEXTS[3].as_bytes()));
    assert_ne!(status, CHANGED);

    let mut secrets = ada.secrets();
    secrets.extend(bo.secrets());
    Exchanged {
        secrets,
        envelopes: sent,
    }
}

/// The relay's directory holds no text and no secret of either wallet.
fn nothing_kept(id_dir: &Path, ex: &Exchanged) {
    let kept = files(&id_dir.join("brev"));
    assert!(!kept.is_empty(), "the relay keeps its devices");
    for (path, bytes) in &kept {
        for text in TEXTS {
            assert!(!holds(bytes, text.as_bytes()), "{}: a text", path.display());
        }
        for s in &ex.secrets {
            assert!(!holds(bytes, s), "{}: a key of a wallet", path.display());
        }
    }
}

/// The test `docs/brev/README.md` names and did not write: two clients
/// through one relay in the process, over sockets, in the wrong order and
/// twice. What the relay keeps has no text and no key of either wallet.
#[test]
fn review_0109_brev_two_clients_through_one_relay() {
    let (dir, _, _) = site_dir();
    let id_dir = dir.join("id-data");
    let server = start(
        crate::Config {
            id_dir: Some(id_dir.clone()),
            ..config(&dir)
        },
        false,
    )
    .unwrap();
    let ex = exchange(server.port());
    nothing_kept(&id_dir, &ex);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// The child of the log test: the same exchange with the server's log on,
/// then what must not be in it, as hex, to the file the parent named. A
/// run of the suite runs it as nothing.
#[test]
fn review_0109_the_child_that_writes_a_log() {
    let Some(out) = std::env::var_os("VY_REVIEW_0109_CHILD") else {
        return;
    };
    let (dir, _, _) = site_dir();
    let id_dir = dir.join("id-data");
    let server = start(
        crate::Config {
            id_dir: Some(id_dir.clone()),
            ..config(&dir)
        },
        true,
    )
    .unwrap();
    let ex = exchange(server.port());
    nothing_kept(&id_dir, &ex);
    server.stop();
    let mut lines: Vec<String> = ex.secrets.iter().map(|s| hex(s)).collect();
    lines.extend(ex.envelopes.iter().map(|e| hex(&e[e.len() - 48..])));
    std::fs::write(out, lines.join("\n")).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

/// The other test the README names: the server's log, with logging on as
/// the image runs it, has for each request to the relay its method, its
/// path, its status and the length of its answer, and nothing else: no
/// text, no name, no envelope and no key, in bytes or in hex.
#[test]
fn review_0109_brev_relay_logs_no_body_and_no_key() {
    if std::env::var_os("VY_REVIEW_0109_CHILD").is_some() {
        return;
    }
    let out = std::env::temp_dir().join(format!("vy-review-0109-{}", std::process::id()));
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "review_0109::review_0109_the_child_that_writes_a_log",
            "--nocapture",
            "--test-threads",
            "1",
        ])
        .env("VY_REVIEW_0109_CHILD", &out)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}",
        String::from_utf8_lossy(&child.stdout)
    );
    let log = String::from_utf8_lossy(&child.stderr).into_owned();
    let forbidden = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    let brev: Vec<&str> = log.lines().filter(|l| l.contains(BREV_PREFIX)).collect();
    assert!(brev.len() >= 15, "the relay's requests are logged:\n{log}");
    for line in &brev {
        let parts: Vec<&str> = line.split(' ').collect();
        assert_eq!(parts.len(), 4, "{line}");
        assert_eq!(parts[0], "POST", "{line}");
        let verb = parts[1].strip_prefix(BREV_PREFIX).unwrap();
        assert!(
            ["nonce", "device", "keys", "send", "fetch", "ack"].contains(&verb),
            "{line}"
        );
        assert!(
            parts[2].parse::<u16>().is_ok() && parts[3].parse::<usize>().is_ok(),
            "{line}"
        );
    }
    let lower = log.to_lowercase();
    for word in TEXTS.iter().copied().chain(["bosse"]) {
        assert!(!lower.contains(word), "{word:?} in the log:\n{log}");
    }
    for needle in forbidden.lines() {
        assert!(!lower.contains(needle), "{needle} in the log");
    }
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

/// An envelope of the form for `device`, numbered `n`, as large as the
/// relay reads: what anybody can send, with nothing in it.
fn junk(device: &[u8; 16], n: u32) -> Vec<u8> {
    // Since steg 1b in the one form an envelope has: version, kind 3, the
    // recipient, an ephemeral key, the sender's tag, whole blocks and a
    // tag. Five blocks, as before.
    let sealed = 5 * 160 + 16;
    let mut e = vec![1u8, 3];
    e.extend_from_slice(device);
    e.extend_from_slice(&[9; 28]);
    e.extend_from_slice(&n.to_le_bytes());
    e.extend_from_slice(&[7; 16]);
    e.resize(e.len() + sealed, 0x55);
    assert!(vy_brev::peek(&e).is_ok());
    e
}

/// A site that is an ID service, with Bo registered at its relay through
/// the router: the site, its directory, the ID directory and Bo's device.
fn site_with_bo() -> (Site, PathBuf, PathBuf, [u8; 16], Person) {
    let (dir, _, _) = site_dir();
    let site = Site::open(&config(&dir)).unwrap();
    let id_dir = dir.join("id-data");
    site.open_id(&id_dir).unwrap();
    let id = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now_s()).unwrap();
    let mut bo = Person {
        mail: Mailbox::new(&id),
        id,
    };
    let n = post_from(&site, "nonce", &[], None).body[1..].to_vec();
    let publication = bo.device(OP_PUBLISH, &n);
    let r = post_from(&site, "device", &[&n[..], &publication].concat(), None);
    assert_eq!(r.status, 200);
    let device = bo.mail.device_cert(ORIGIN).unwrap().id();
    (site, dir, id_dir, device, bo)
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

/// What the quota is, in what a queue can hold and what it costs on the
/// disk: the relay reads no body over a kilobyte, so 1 000 envelopes are
/// at most a megabyte and the 32 MiB never binds; each is a file of its
/// own. Prints what a full queue takes.
#[test]
fn review_0109_what_a_full_queue_costs() {
    let defaults = Limits::default();
    let most = defaults.max_envelopes * (vy_id::MAX_BODY - 1);
    assert!(most < defaults.max_bytes / 30, "{most}");
    let (site, dir, id_dir, device, _) = site_with_bo();
    let stranger = Some(IpAddr::from([203, 0, 113, 7]));
    for n in 0..defaults.max_envelopes as u32 {
        assert_eq!(
            post_from(&site, "send", &junk(&device, n), stranger).status,
            200
        );
    }
    // The relay keeps every queue's envelopes in one directory since
    // granskning 0138 (fynd 1), each named for its device.
    let prefix = format!("{}-", vy_id::hex(&device));
    let kept: Vec<_> = files(&id_dir.join("brev").join(crate::brev::QUEUE))
        .into_iter()
        .filter(|(p, _)| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&prefix)
        })
        .collect();
    let bytes: usize = kept.iter().map(|(_, b)| b.len()).sum();
    #[cfg(unix)]
    let on_disk: u64 = {
        use std::os::unix::fs::MetadataExt;
        kept.iter()
            .map(|(p, _)| std::fs::metadata(p).unwrap().blocks() * 512)
            .sum()
    };
    #[cfg(not(unix))]
    let on_disk = bytes as u64;
    eprintln!(
        "review 0109: a full queue is {} files, {bytes} bytes, {on_disk} bytes on this disk",
        kept.len()
    );
    assert_eq!(kept.len(), defaults.max_envelopes);
    let _ = std::fs::remove_dir_all(dir);
}

/// Fynd 3. `send` asks for nothing and is not counted per address: one
/// stranger from one address fills Bo's queue in a moment with envelopes
/// of the form, and Ada's real letter is then refused, for as long as the
/// stranger goes on. (Bo's page acknowledges what does not open, at most
/// sixteen at a time: fynd 4.)
#[test]
fn review_0109_a_stranger_cannot_fill_a_queue_from_one_address() {
    let (site, dir, _, device, _) = site_with_bo();
    let stranger = Some(IpAddr::from([203, 0, 113, 7]));
    let mut taken = 0;
    for n in 0..1000u32 {
        if post_from(&site, "send", &junk(&device, n), stranger).status == 200 {
            taken += 1;
        }
    }
    let ada = Some(IpAddr::from([198, 51, 100, 2]));
    let letter = post_from(&site, "send", &junk(&device, 5000), ada);
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        taken < 1000 && letter.status == 200,
        "one address put {taken} envelopes in the queue in a moment, and the next letter got {}",
        letter.status
    );
}

/// Fynd 3, the counting: the ID service counts an IPv6 address by its /64
/// (`vy_id::service::counted`), the relay by the whole address, so one
/// machine with a /64 is never stopped at `nonce` or `keys`.
#[test]
fn review_0109_the_relay_counts_a_v6_network_as_one() {
    let (site, dir, _, _, _) = site_with_bo();
    let mut refused = 0;
    for i in 0..200u16 {
        let from = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, 1, 0, 0, 0, i + 1));
        if post_from(&site, "nonce", &[], Some(from)).status == 429 {
            refused += 1;
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    assert!(
        refused > 0,
        "200 challenges from one /64 in a minute, none refused"
    );
}

/// Fynd 7. The wallet renews its certificate before it publishes
/// (SPEC-9.5.6), but the relay takes a device whose Vy-ID certificate ran
/// out long ago: beslut 17 is for a contact the wallet has pinned, not for
/// who may register.
#[test]
fn review_0109_the_relay_registers_only_a_certificate_in_its_time() {
    let (site, dir, _, _, mut bo) = site_with_bo();
    let later = (now_s() + 30 * 24 * 3600) * 1000;
    let r = site.relay.reply_at("POST", "nonce", &[1], None, later);
    let n = r.body[1..].to_vec();
    let publication = bo.device(OP_PUBLISH, &n);
    let r = site.relay.reply_at(
        "POST",
        "device",
        &[&[1u8][..], &n, &publication].concat(),
        None,
        later,
    );
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(
        r.status, 403,
        "a certificate 23 days past its time registers a device"
    );
}
