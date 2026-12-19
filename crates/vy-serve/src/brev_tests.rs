//! Brev's relay (`brev.rs`, docs/brev/README.md, steg 1): through the
//! router with clients as the wallet is one (`vy_id::brev::Mailbox`), and
//! once over a socket. docs/reviews/hotanalys-brev.md names these tests.

use crate::brev::{Limits, DEVICE_GRACE_S, NONCE, QUEUE};
use crate::tests::{config, site_dir};
use crate::{start, Reply, RequestInfo, Site, BREV_PREFIX};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vy_id::brev::{Letter, Mailbox, OP_PROVE, OP_PUBLISH, TO_BUNDLE, TO_SESSION};
use vy_id::client::{self, Identity, Transport};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";
const ORIGIN: &str = "vy://vy.example";

fn post(site: &Site, verb: &str, body: &[u8]) -> Reply {
    post_from(site, verb, body, None)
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

/// An IPv4 address of the documentation's range: asker `n`.
fn addr(n: u8) -> Option<IpAddr> {
    Some(IpAddr::from([192, 0, 2, n]))
}

/// A client's way to the site's ID service, through its router.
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

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A site that is an ID service, with its directory and the service's.
fn site_with_service() -> (Site, PathBuf, PathBuf) {
    let (dir, _, _) = site_dir();
    let site = Site::open(&config(&dir)).unwrap();
    let id = dir.join("id-data");
    site.open_id(&id).unwrap();
    (site, dir, id)
}

/// A person with an account at `site` and a wallet's mailbox.
struct Person {
    id: Identity,
    mail: Mailbox,
}

impl Person {
    fn new(site: &Site, name: &str) -> Person {
        let id = client::register(&mut Direct(site), HOST, name, PASSWORD, now_s()).unwrap();
        let mail = Mailbox::new(&id);
        Person { id, mail }
    }

    fn device(&mut self, op: u8, nonce: &[u8]) -> Vec<u8> {
        self.mail
            .device(&self.id, ORIGIN, op, nonce, now_s())
            .unwrap()
    }

    /// Register the device at the relay: the answer.
    fn register(&mut self, site: &Site) -> Reply {
        let nonce = nonce(site);
        let publication = self.device(OP_PUBLISH, &nonce);
        post(site, "device", &[&nonce[..], &publication].concat())
    }

    /// A proof over a fresh challenge: challenge and proof together.
    fn proven(&mut self, site: &Site) -> Vec<u8> {
        let nonce = nonce(site);
        let proof = self.device(OP_PROVE, &nonce);
        [&nonce[..], &proof].concat()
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

    fn fetch(&mut self, site: &Site, cursor: u64) -> Vec<(u64, Vec<u8>)> {
        let body = [&self.proven(site)[..], &cursor.to_le_bytes(), &[0]].concat();
        let r = post(site, "fetch", &body);
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        envelopes(&r.body)
    }

    fn ack(&mut self, site: &Site, ids: &[u64]) -> Reply {
        let mut body = self.proven(site);
        body.push(ids.len() as u8);
        for id in ids {
            body.extend_from_slice(&id.to_le_bytes());
        }
        post(site, "ack", &body)
    }
}

fn nonce(site: &Site) -> Vec<u8> {
    let r = post(site, "nonce", &[]);
    assert_eq!(r.status, 200);
    assert_eq!(r.body.len(), 1 + NONCE);
    r.body[1..].to_vec()
}

/// `fetch`'s answer, read.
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

fn keys(site: &Site, name: &str) -> Reply {
    post(site, "keys", name.as_bytes())
}

/// An envelope of the form for `device`, numbered `n`: what the relay
/// takes without being able to open it. Since steg 1b an envelope has one
/// form: version, kind 3, the recipient, an ephemeral key, the sender's
/// tag and whole blocks with a tag.
fn envelope(device: &[u8; 16], n: u32) -> Vec<u8> {
    let mut e = vec![1u8, 3];
    e.extend_from_slice(device);
    e.extend_from_slice(&[9; 28]);
    e.extend_from_slice(&n.to_le_bytes());
    e.extend_from_slice(&[7; 16]);
    e.extend_from_slice(&[0x55; 160 + 16]);
    assert_eq!(vy_brev::peek(&e), Ok(*device));
    e
}

/// The files of `device`'s envelopes in the relay's queue directory, and
/// their bytes.
fn queue_of(id_dir: &Path, device: &[u8; 16]) -> Vec<(PathBuf, Vec<u8>)> {
    let prefix = format!("{}-", vy_id::hex(device));
    files(&id_dir.join("brev").join(QUEUE))
        .into_iter()
        .filter(|(p, _)| {
            p.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(&prefix)
        })
        .collect()
}

/// Whether the device in `device_dir` has the mark of a replaced one.
fn marked_replaced(device_dir: &Path) -> bool {
    std::fs::read_dir(device_dir)
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with("replaced-"))
}

/// Every file under `dir`, and its bytes.
fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                todo.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.push((path, bytes));
            }
        }
    }
    out
}

/// A letter from Ada to Bosse through the relay, both ways: registered,
/// bundle, send, fetch, open, acknowledge. What the relay keeps on disk
/// holds no byte of either letter's text, and an acknowledged envelope is
/// gone from the queue and the disk.
#[test]
fn brev_relay_carries_a_letter_and_never_holds_its_text() {
    let (site, dir, id_dir) = site_with_service();
    let mut ada = Person::new(&site, "ada");
    let mut bo = Person::new(&site, "bosse");
    for p in [&mut ada, &mut bo] {
        let r = p.register(&site);
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        assert_eq!(r.body, [1, 10], "ten one-time prekeys a publication");
    }
    let r = keys(&site, "bosse");
    assert_eq!(r.status, 200);
    let secret = b"ett brev om var nyckeln till cykeln ligger".to_vec();
    let answer = ada.seal(TO_BUNDLE, &r.body[1..], &secret);
    let (session, envelope) = (&answer[..16], &answer[32..]);
    let sent = post(&site, "send", envelope);
    assert_eq!(sent.status, 200);
    assert_eq!(sent.body.len(), 9);

    let got = bo.fetch(&site, 0);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].1, envelope);
    let opened = bo.mail.open(&bo.id, ORIGIN, &got[0].1, now_s()).unwrap();
    assert!(opened.ends_with(&secret));
    // A cursor past it: nothing new.
    assert!(bo.fetch(&site, got[0].0).is_empty());
    assert_eq!(bo.ack(&site, &[got[0].0]).status, 200);
    assert!(bo.fetch(&site, 0).is_empty(), "acknowledged: gone");

    let reply = bo.seal(TO_SESSION, session, b"svar om cykeln");
    assert_eq!(post(&site, "send", &reply[32..]).status, 200);
    let got = ada.fetch(&site, 0);
    let opened = ada.mail.open(&ada.id, ORIGIN, &got[0].1, now_s()).unwrap();
    assert!(opened.ends_with(b"svar om cykeln"));

    let kept = files(&id_dir.join("brev"));
    assert!(!kept.is_empty());
    for (path, bytes) in &kept {
        assert!(
            !bytes.windows(secret.len()).any(|w| w == secret.as_slice()),
            "{}",
            path.display()
        );
        assert!(!bytes.windows(14).any(|w| w == b"svar om cykeln"));
    }
    // One envelope is left, Ada's: Bosse's acknowledged one has no file.
    assert_eq!(
        kept.iter()
            .filter(|(p, _)| p.parent().unwrap().ends_with(QUEUE))
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Auth is refused without a valid signature: a publication with a changed
/// byte, for another relay, over a challenge that is not fresh or not this
/// relay's, or from an account another ID service vouches for; a fetch, an
/// acknowledgement and a deletion with another device's proof, or one over
/// a used challenge. A challenge is good once.
#[test]
fn brev_relay_refuses_what_is_not_signed() {
    let (site, dir, _) = site_with_service();
    let mut ada = Person::new(&site, "ada");
    let mut bo = Person::new(&site, "bosse");
    // A changed byte anywhere: in the version, the Vy-ID certificate, the
    // device certificate, the prekeys and the signature.
    for i in [0, 40, 200, 300, usize::MAX] {
        let n = nonce(&site);
        let mut changed = ada.device(OP_PUBLISH, &n);
        let i = i.min(changed.len() - 1);
        changed[i] ^= 1;
        assert_eq!(
            post(&site, "device", &[&n[..], &changed].concat()).status,
            403,
            "byte {i}"
        );
    }
    let n = nonce(&site);
    let publication = ada.device(OP_PUBLISH, &n);
    assert_eq!(
        post(&site, "device", &[&n[..], &publication].concat()).status,
        200
    );
    assert_eq!(
        post(&site, "device", &[&n[..], &publication].concat()).status,
        403,
        "the challenge was used"
    );
    let made_up = [3u8; NONCE];
    let elsewhere = ada
        .mail
        .device(&ada.id, "vy://annan.example", OP_PUBLISH, &made_up, now_s())
        .unwrap();
    assert_eq!(
        post(&site, "device", &[&made_up[..], &elsewhere].concat()).status,
        403
    );
    // An account of another service with the same host name.
    let said = vy_id::Cert {
        level: vy_id::level::PASSWORD,
        uid: [5; 16],
        key: [0; 32],
        issued: now_s() - 60,
        expires: now_s() + 3600,
        name: "cyrus".into(),
        issuer: HOST.into(),
    };
    let cy_id = Identity::told(said, [5; 32], &[6; 32]).unwrap();
    let mut cy = Person {
        mail: Mailbox::new(&cy_id),
        id: cy_id,
    };
    assert_eq!(cy.register(&site).status, 403);
    assert_eq!(keys(&site, "cyrus").status, 404);

    assert_eq!(bo.register(&site).status, 200);
    // Ada's proof for Bosse's queue: it names Ada's device, which has no
    // such envelope; Bosse's proof over a challenge he did not get.
    let to_bo = envelope(&bo.mail.device_cert(ORIGIN).unwrap().id(), 1);
    assert_eq!(post(&site, "send", &to_bo).status, 200);
    assert!(ada.fetch(&site, 0).is_empty());
    let n = nonce(&site);
    let proof = bo.device(OP_PROVE, &made_up);
    let wrong = [&n[..], &proof, &0u64.to_le_bytes(), &[0]].concat();
    assert_eq!(post(&site, "fetch", &wrong).status, 403);
    let proven = bo.proven(&site);
    let mut changed = proven.clone();
    changed[NONCE + 30] ^= 1;
    let body = |p: &[u8]| [p, &0u64.to_le_bytes()[..], &[0]].concat();
    assert_eq!(post(&site, "fetch", &body(&changed)).status, 403);
    assert_eq!(
        post(&site, "fetch", &body(&proven)).status,
        403,
        "its challenge went with the refusal"
    );
    let got = bo.fetch(&site, 0);
    assert_eq!(got.len(), 1);
    // Ada cannot acknowledge or delete for Bosse.
    let mut ack = ada.proven(&site);
    ack.push(1);
    ack.extend_from_slice(&got[0].0.to_le_bytes());
    assert_eq!(post(&site, "ack", &ack).status, 200, "Ada's own queue");
    assert_eq!(bo.fetch(&site, 0).len(), 1, "Bosse's is as it was");
    let mut ack = bo.proven(&site);
    ack[NONCE + 20] ^= 1;
    ack.push(0);
    assert_eq!(post(&site, "ack", &ack).status, 403);
    let _ = std::fs::remove_dir_all(dir);
}

/// One-time prekeys are consumed atomically: each bundle has its own, a
/// relay that starts again does not hand out one it handed out before, and
/// when they are gone a bundle has none.
#[test]
fn brev_relay_hands_out_each_one_time_prekey_once() {
    let (dir, _, _) = site_dir();
    let id_dir = dir.join("id-data");
    let site = Site::open(&config(&dir)).unwrap();
    site.open_id(&id_dir).unwrap();
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(bo.register(&site).status, 200);
    let mut seen = Vec::new();
    for _ in 0..4 {
        let r = keys(&site, "bosse");
        assert_eq!(r.status, 200);
        seen.push(r.body);
    }
    // The same site started again on the same directory, once the first
    // has let go of it (two ID services on one directory are refused).
    drop(site);
    let site = Site::open(&config(&dir)).unwrap();
    site.open_id(&id_dir).unwrap();
    for _ in 0..6 {
        let r = keys(&site, "bosse");
        assert_eq!(r.status, 200);
        assert!(
            !seen.contains(&r.body),
            "a one-time prekey handed out twice"
        );
        seen.push(r.body);
    }
    let last = keys(&site, "bosse");
    assert_eq!(last.body.last(), Some(&0), "none left");
    assert_eq!(keys(&site, "nobody").status, 404);
    // A new publication brings ten more.
    assert_eq!(bo.register(&site).body, [1, 10]);
    let _ = std::fs::remove_dir_all(dir);
}

/// Beslut 9: one device per account in stage 1. A new device's
/// publication replaces the old one's: the bundle is the new device's.
/// The old one is replaced, not removed (granskning 0109, fynd 1): what
/// waits in its queue stays there for it, `send` to it is 410, which
/// tells the sender's page to fetch the new bundle, and its own fetch
/// gets what is left and then 410, which tells its page that another
/// device has taken over. Registered again, it takes its place back.
#[test]
fn brev_relay_a_new_device_replaces_the_old() {
    let (site, dir, id_dir) = site_with_service();
    let mut ada = Person::new(&site, "ada");
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(ada.register(&site).status, 200);
    assert_eq!(bo.register(&site).status, 200);
    let old = *ada.mail.device_cert(ORIGIN).unwrap();
    let bundle = keys(&site, "ada").body[1..].to_vec();
    let sealed = bo.seal(TO_BUNDLE, &bundle, b"to the old device");
    assert_eq!(post(&site, "send", &sealed[32..]).status, 200);
    assert_eq!(site.relay.queued(&old.id()), 1);

    // The same account, a new device: a new wallet's mailbox.
    let mut again = Person {
        id: Identity::from_bytes(&ada.id.to_bytes()).unwrap(),
        mail: Mailbox::new(&ada.id),
    };
    assert_eq!(again.register(&site).status, 200);
    let new = *again.mail.device_cert(ORIGIN).unwrap();
    assert_ne!(new.id(), old.id());
    assert_eq!(site.relay.device_of("ada").map(|c| c.id()), Some(new.id()));
    let handed = keys(&site, "ada").body[1..].to_vec();
    assert_eq!(
        vy_brev::bundle_peer(&handed).unwrap().0.id(),
        new.id(),
        "the new device's bundle"
    );
    assert_eq!(site.relay.queued(&old.id()), 1, "the old queue is kept");
    let hex: String = old.id().iter().map(|b| format!("{b:02x}")).collect();
    assert!(marked_replaced(&id_dir.join("brev").join(&hex)));
    // Whoever writes to the old device is told it was replaced.
    let more = bo.seal(TO_SESSION, &sealed[..16], b"still the old one?");
    assert_eq!(post(&site, "send", &more[32..]).status, 410);
    // The old device gets its letter, and then 410.
    let got = ada.fetch(&site, 0);
    assert_eq!(got.len(), 1);
    let opened = ada.mail.open(&ada.id, ORIGIN, &got[0].1, now_s()).unwrap();
    assert!(opened.ends_with(b"to the old device"));
    assert_eq!(ada.ack(&site, &[got[0].0]).status, 200);
    let body = [&ada.proven(&site)[..], &0u64.to_le_bytes(), &[1]].concat();
    let t = Instant::now();
    assert_eq!(post(&site, "fetch", &body).status, 410);
    assert!(
        t.elapsed() < Duration::from_millis(1_000),
        "it does not wait"
    );
    assert!(again.fetch(&site, 0).is_empty());
    // Registered again, the old device is the account's again.
    assert_eq!(ada.register(&site).status, 200);
    assert_eq!(site.relay.device_of("ada").map(|c| c.id()), Some(old.id()));
    assert!(!marked_replaced(&id_dir.join("brev").join(&hex)));
    assert!(ada.fetch(&site, 0).is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// Fynd 7: a device registers with a Vy-ID certificate in its time, or
/// one that ran out at most a day ago (`DEVICE_GRACE_S`): the wallet
/// renews it before it publishes. Later, the same device is refused, and
/// what was registered before is read again at a start as it was.
#[test]
fn brev_relay_registers_a_certificate_at_most_a_day_past_its_time() {
    let (site, dir, id_dir) = site_with_service();
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(bo.register(&site).status, 200);
    let expires = bo.id.who().expires;
    let at = |s: u64| s * 1000;
    let register_at = |bo: &mut Person, now: u64| {
        let n = site.relay.reply_at("POST", "nonce", &[1], None, now).body[1..].to_vec();
        let publication = bo.device(OP_PUBLISH, &n);
        let body = [&[1u8][..], &n, &publication].concat();
        site.relay
            .reply_at("POST", "device", &body, None, now)
            .status
    };
    assert_eq!(register_at(&mut bo, at(expires + DEVICE_GRACE_S)), 200);
    assert_eq!(register_at(&mut bo, at(expires + DEVICE_GRACE_S + 1)), 403);
    drop(site);
    let site = Site::open(&config(&dir)).unwrap();
    site.open_id(&id_dir).unwrap();
    assert!(site.relay.device_of("bosse").is_some(), "read at a start");
    let _ = std::fs::remove_dir_all(dir);
}

/// The queue holds to its limits: a thousand envelopes and 32 MiB by
/// default; past either the relay refuses; an envelope past its time is
/// dropped, with its file; the same envelope is refused while it waits and
/// after it is acknowledged; and what is not an envelope, or is for a
/// device the relay does not have, is not taken.
#[test]
fn brev_relay_queue_has_a_cap_and_a_ttl() {
    let (site, dir, id_dir) = site_with_service();
    let defaults = Limits::default();
    assert_eq!(
        (defaults.max_queue, defaults.max_bytes, defaults.ttl_ms),
        (1000, 32 * 1024 * 1024, 30 * 24 * 3600 * 1000)
    );
    assert_eq!(
        (
            defaults.max_envelopes,
            defaults.max_from_one,
            defaults.max_total
        ),
        (50, 1000, 50_000)
    );
    assert_eq!((defaults.wait_ms, defaults.max_waiting), (20_000, 2));
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(bo.register(&site).status, 200);
    let device = bo.mail.device_cert(ORIGIN).unwrap().id();
    site.relay.set_limits(Limits {
        max_queue: 5,
        max_bytes: 4 * envelope(&device, 0).len(),
        ..defaults
    });
    for n in 0..4 {
        assert_eq!(post(&site, "send", &envelope(&device, n)).status, 200);
    }
    assert_eq!(
        post(&site, "send", &envelope(&device, 4)).status,
        429,
        "32 MiB, made small"
    );
    site.relay.set_limits(Limits {
        max_queue: 4,
        ..defaults
    });
    assert_eq!(
        post(&site, "send", &envelope(&device, 4)).status,
        429,
        "a thousand, made small"
    );
    site.relay.set_limits(defaults);
    assert_eq!(
        post(&site, "send", &envelope(&device, 3)).status,
        409,
        "sent before"
    );
    assert_eq!(post(&site, "send", &envelope(&[0; 16], 3)).status, 404);
    assert_eq!(post(&site, "send", b"not an envelope").status, 400);

    let got = bo.fetch(&site, 0);
    assert_eq!(got.len(), 4);
    assert_eq!(bo.ack(&site, &[got[3].0]).status, 200);
    assert_eq!(site.relay.queued(&device), 3);
    assert_eq!(
        post(&site, "send", &envelope(&device, 3)).status,
        409,
        "acknowledged lately"
    );

    // Thirty days later the rest are gone, files and all.
    let later = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
        + defaults.ttl_ms
        + 1;
    let r = site.relay.reply_at("POST", "nonce", &[1], None, later);
    assert_eq!(r.status, 200);
    assert_eq!(site.relay.queued(&device), 0);
    assert_eq!(queue_of(&id_dir, &device).len(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

/// A fetch that finds nothing waits for an envelope, at most the wait and
/// at most two at a time: a third answers at once, an envelope that
/// arrives ends the two waits, and a wait with nothing ends at its time.
/// One account, or one address, holds at most one of the two (granskning
/// 0109, fynd 3): its second fetch answers at once.
#[test]
fn brev_relay_waiting_fetches_are_bounded() {
    let (site, dir, _) = site_with_service();
    let site = Arc::new(site);
    let mut bo = Person::new(&site, "bosse");
    let mut ada = Person::new(&site, "ada");
    let mut cy = Person::new(&site, "cyrus");
    for p in [&mut bo, &mut ada, &mut cy] {
        assert_eq!(p.register(&site).status, 200);
    }
    let bo_device = bo.mail.device_cert(ORIGIN).unwrap().id();
    let ada_device = ada.mail.device_cert(ORIGIN).unwrap().id();
    site.relay.set_limits(Limits {
        wait_ms: 3_000,
        ..Limits::default()
    });
    let fetch_body = |p: &mut Person| [&p.proven(&site)[..], &0u64.to_le_bytes(), &[1]].concat();
    let quick = |body: &[u8], from| {
        let t = Instant::now();
        let r = post_from(&site, "fetch", body, from);
        assert!(
            t.elapsed() < Duration::from_millis(1_000),
            "it does not wait"
        );
        r
    };
    let waiting: Vec<_> = [
        (fetch_body(&mut bo), addr(1)),
        (fetch_body(&mut ada), addr(2)),
    ]
    .into_iter()
    .map(|(body, from)| {
        let site = site.clone();
        std::thread::spawn(move || {
            let t = Instant::now();
            let r = post_from(&site, "fetch", &body, from);
            (r, t.elapsed())
        })
    })
    .collect();
    std::thread::sleep(Duration::from_millis(300));
    // Bosse again, from another address; Cyrus from Bosse's.
    assert_eq!(quick(&fetch_body(&mut bo), addr(3)).body, [1, 0, 0]);
    assert_eq!(quick(&fetch_body(&mut cy), addr(1)).body, [1, 0, 0]);
    // A third account from a third address: two wait already.
    assert_eq!(quick(&fetch_body(&mut cy), addr(4)).body, [1, 0, 0]);
    assert_eq!(post(&site, "send", &envelope(&bo_device, 1)).status, 200);
    assert_eq!(post(&site, "send", &envelope(&ada_device, 1)).status, 200);
    for w in waiting {
        let (r, took) = w.join().unwrap();
        assert_eq!(envelopes(&r.body).len(), 1);
        assert!(took < Duration::from_millis(2_500), "{took:?}");
    }
    site.relay.set_limits(Limits {
        wait_ms: 400,
        ..Limits::default()
    });
    let t = Instant::now();
    let r = post(
        &site,
        "fetch",
        &[&bo.proven(&site)[..], &u64::MAX.to_le_bytes(), &[1]].concat(),
    );
    assert_eq!(r.body, [1, 0, 0]);
    assert!(t.elapsed() >= Duration::from_millis(400));
    let _ = std::fs::remove_dir_all(dir);
}

/// Fynd 3: `send` is counted per address, an IPv6 address by its /64; one
/// address has at most `max_envelopes` waiting in one queue and
/// `max_from_one` in all; and all queues together hold at most
/// `max_total`, and past it each queue `promised` more (granskning 0113,
/// fynd 2). Each limit leaves the others' letters room.
#[test]
fn brev_relay_counts_senders_queues_and_the_whole() {
    let (site, dir, _) = site_with_service();
    let mut devices = Vec::new();
    for name in ["ada", "bosse", "cyrus"] {
        let mut p = Person::new(&site, name);
        assert_eq!(p.register(&site).status, 200);
        devices.push(p.mail.device_cert(ORIGIN).unwrap().id());
    }
    let v6 = |host: u16| {
        Some(IpAddr::from(std::net::Ipv6Addr::new(
            0x2001, 0xdb8, 0, 7, 0, 0, 0, host,
        )))
    };
    // All in the middle of one minute, as the counting has it.
    let now = now_s() * 1000 / 60_000 * 60_000 + 30_000;
    let send = |to: &[u8; 16], n: u32, from| {
        let body = [&[1u8][..], &envelope(to, n)].concat();
        site.relay.reply_at("POST", "send", &body, from, now).status
    };
    // Sixty a minute from one /64, whatever the address in it.
    let taken = (0..70u32)
        .filter(|&n| send(&devices[n as usize % 3], n, v6(n as u16 + 1)) == 200)
        .count();
    assert_eq!(taken, 60);
    assert_eq!(send(&devices[0], 900, addr(9)), 200, "another address");
    site.relay.set_limits(Limits {
        max_envelopes: 3,
        max_from_one: 5,
        max_total: 70,
        promised: 1,
        ..Limits::default()
    });
    // Three from one address in one queue, five in all.
    let codes: Vec<u16> = (0..4)
        .map(|n| send(&devices[0], 1000 + n, addr(10)))
        .collect();
    assert_eq!(codes, [200, 200, 200, 429]);
    let codes: Vec<u16> = (0..3)
        .map(|n| send(&devices[1], 1100 + n, addr(10)))
        .collect();
    assert_eq!(codes, [200, 200, 429]);
    // The relay is full at seventy.
    assert_eq!(site.relay.queued_in_all(), 66);
    for n in 0..4u8 {
        assert_eq!(send(&devices[2], 1200 + u32::from(n), addr(20 + n)), 200);
    }
    assert_eq!(send(&devices[2], 1300, addr(30)), 200, "the queue's one");
    assert_eq!(send(&devices[2], 1301, addr(31)), 503);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0113, fynd 2: a full relay keeps its promise. Past
/// `max_total` each queue takes `promised` envelopes and each address may
/// have as many waiting, however many the queue had before and however
/// the relay was filled; they are kept as such over a start, room comes
/// back to the queue and to the address as they are acknowledged
/// (granskning 0138, fynd 3), and nothing that waits is dropped.
#[test]
fn brev_relay_keeps_a_promise_to_each_queue_when_it_is_full() {
    let (site, dir, id_dir) = site_with_service();
    let mut people = Vec::new();
    for name in ["ada", "bosse", "cyrus"] {
        let mut p = Person::new(&site, name);
        assert_eq!(p.register(&site).status, 200);
        people.push(p);
    }
    let [own, bo, cy] = [0, 1, 2].map(|i| people[i].mail.device_cert(ORIGIN).unwrap().id());
    let limits = Limits {
        max_total: 6,
        promised: 2,
        ..Limits::default()
    };
    assert_eq!(Limits::default().promised, 5);
    site.relay.set_limits(limits);
    let mut n = 0;
    let mut send = |site: &Site, to: &[u8; 16], from| {
        n += 1;
        post_from(site, "send", &envelope(to, n), from).status
    };
    // One sender fills the relay: three in Bo's queue, three in its own.
    for to in [&bo, &bo, &bo, &own, &own, &own] {
        assert_eq!(send(&site, to, addr(1)), 200);
    }
    // Its address has two past the pool, in its own queue, and no more.
    assert_eq!(send(&site, &own, addr(1)), 200);
    assert_eq!(send(&site, &own, addr(1)), 200);
    assert_eq!(send(&site, &cy, addr(1)), 503, "the address's two");
    assert_eq!(send(&site, &own, addr(2)), 503, "the queue's two");
    // Bo's queue had three through the pool, and still takes two.
    assert_eq!(send(&site, &bo, addr(2)), 200);
    assert_eq!(send(&site, &bo, addr(3)), 200);
    assert_eq!(send(&site, &bo, addr(4)), 503);
    assert_eq!(send(&site, &cy, addr(4)), 200);
    // The sender's own account acknowledges one of its address's two: the
    // address has room for one more again.
    let got = people[0].fetch(&site, 0);
    assert_eq!(got.len(), 5);
    assert_eq!(people[0].ack(&site, &[got[4].0]).status, 200);
    assert_eq!(
        send(&site, &own, addr(1)),
        200,
        "the address's count is down"
    );
    assert_eq!(send(&site, &own, addr(1)), 503);
    assert_eq!(
        [&own, &bo, &cy].map(|d| site.relay.queued(d)),
        [5, 5, 1],
        "nothing was dropped"
    );
    assert_eq!(site.relay.queued_in_all(), 11);

    // Started again: what came past the pool is still that.
    drop(site);
    let site = Site::open(&config(&dir)).unwrap();
    site.open_id(&id_dir).unwrap();
    site.relay.set_limits(limits);
    assert_eq!(site.relay.queued_in_all(), 11);
    assert_eq!(send(&site, &bo, addr(5)), 503);
    assert_eq!(send(&site, &cy, addr(5)), 200);
    assert_eq!(send(&site, &cy, addr(6)), 503);
    // Bo acknowledges the last that came: his queue has room for one.
    let got = people[1].fetch(&site, 0);
    assert_eq!(got.len(), 5);
    assert_eq!(people[1].ack(&site, &[got[4].0]).status, 200);
    assert_eq!(send(&site, &bo, addr(6)), 200);
    assert_eq!(send(&site, &bo, addr(7)), 503);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0113, fynd 3, and 0138, fynd 2: the relay holds at most
/// `max_devices` devices, current and replaced together. When it is full a
/// device of an account that has none there is refused with the words the
/// page Brev reads; a device it has registers again; and an account that
/// has one moves to a new computer in place of its own oldest device, a
/// replaced one first and its current one last, so that the total does
/// not grow. A device deleted makes room.
#[test]
fn brev_relay_holds_at_most_max_devices() {
    let (site, dir, id_dir) = site_with_service();
    assert_eq!(Limits::default().max_devices, 10_000);
    site.relay.set_limits(Limits {
        max_devices: 4,
        ..Limits::default()
    });
    let count = || {
        std::fs::read_dir(id_dir.join("brev"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name() != QUEUE)
            .count()
    };
    let id = |p: &Person| p.mail.device_cert(ORIGIN).unwrap().id();
    let mut n = 0;
    let mut send = |to: &[u8; 16]| {
        n += 1;
        post(&site, "send", &envelope(to, n)).status
    };
    let mut ada = Person::new(&site, "ada");
    let mut bo = Person::new(&site, "bosse");
    let mut cy = Person::new(&site, "cyrus");
    let mut dan = Person::new(&site, "dan");
    assert_eq!(ada.register(&site).status, 200);
    let ada_first = id(&ada);
    ada.mail = Mailbox::new(&ada.id);
    assert_eq!(ada.register(&site).status, 200);
    let ada_second = id(&ada);
    assert_eq!(bo.register(&site).status, 200);
    assert_eq!(cy.register(&site).status, 200);
    assert_eq!(count(), 4);

    // Full: a new account is refused, as the page reads it.
    let r = dan.register(&site);
    assert_eq!(r.status, 503);
    assert_eq!(
        String::from_utf8_lossy(&r.body).trim_end(),
        crate::brev::FULL
    );
    assert!(include_str!("../../../modules/brev/src/relay.rs")
        .contains(&format!("b\"{}\"", crate::brev::FULL)));
    assert_eq!(keys(&site, "dan").status, 404);
    assert_eq!(bo.register(&site).status, 200, "registered again");

    // Bosse has one device and moves: it goes, and the new one is his.
    let bo_first = id(&bo);
    bo.mail = Mailbox::new(&bo.id);
    assert_eq!(bo.register(&site).status, 200);
    assert_eq!(site.relay.device_of("bosse").map(|c| c.id()), Some(id(&bo)));
    assert_eq!(send(&bo_first), 404, "gone, not replaced");
    assert_eq!(count(), 4);

    // Ada has two: her replaced one goes, and the current is replaced.
    ada.mail = Mailbox::new(&ada.id);
    assert_eq!(ada.register(&site).status, 200);
    assert_eq!(send(&ada_first), 404);
    assert_eq!(send(&ada_second), 410);
    assert_eq!(count(), 4);

    // With room, Ada keeps three; full again, a fourth takes the oldest's
    // place, and Dan is still refused.
    let r = post(&site, "delete", &cy.proven(&site));
    assert_eq!(r.status, 200);
    ada.mail = Mailbox::new(&ada.id);
    assert_eq!(ada.register(&site).status, 200);
    assert_eq!(count(), 4);
    ada.mail = Mailbox::new(&ada.id);
    assert_eq!(ada.register(&site).status, 200);
    assert_eq!(send(&ada_second), 404);
    assert_eq!(count(), 4);
    assert_eq!(dan.register(&site).status, 503);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0138, fynd 1: before it each device kept its queue in its
/// own `q/`, and a replaced one its time in `replaced`. A relay started
/// on such a directory moves them where they are now, envelopes that came
/// past `max_total` still marked, drops what a write that never ended
/// left, and goes on as before: the queue is fetched, and the replaced
/// device is still replaced.
#[test]
fn brev_relay_moves_the_files_of_before() {
    let (site, dir, id_dir) = site_with_service();
    site.relay.set_limits(Limits {
        max_total: 1,
        ..Limits::default()
    });
    let mut ada = Person::new(&site, "ada");
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(ada.register(&site).status, 200);
    let ada_old = ada.mail.device_cert(ORIGIN).unwrap().id();
    ada.mail = Mailbox::new(&ada.id);
    assert_eq!(ada.register(&site).status, 200);
    assert_eq!(bo.register(&site).status, 200);
    let device = bo.mail.device_cert(ORIGIN).unwrap().id();
    assert_eq!(
        post_from(&site, "send", &envelope(&device, 1), addr(1)).status,
        200
    );
    assert_eq!(
        post_from(&site, "send", &envelope(&device, 2), addr(2)).status,
        200
    );

    // Laid out as before.
    let brev = id_dir.join("brev");
    let own = brev.join(vy_id::hex(&device)).join("q");
    std::fs::create_dir_all(&own).unwrap();
    let mut names = Vec::new();
    for (path, _) in queue_of(&id_dir, &device) {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let before = name.split_once('-').unwrap().1.to_string();
        std::fs::rename(&path, own.join(&before)).unwrap();
        names.push(name);
    }
    names.sort();
    assert!(names[1].ends_with("-p"), "{names:?}");
    std::fs::write(own.join("0000000000000001-0000000000000002.new"), b"half").unwrap();
    let old_dir = brev.join(vy_id::hex(&ada_old));
    let mark = std::fs::read_dir(&old_dir)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("replaced-"))
        .unwrap()
        .path();
    std::fs::remove_file(&mark).unwrap();
    std::fs::write(old_dir.join("replaced"), (now_s() * 1000).to_le_bytes()).unwrap();
    assert!(queue_of(&id_dir, &device).is_empty());

    drop(site);
    let site = Site::open(&config(&dir)).unwrap();
    site.open_id(&id_dir).unwrap();
    assert!(!own.exists(), "the device's own queue is gone");
    let mut moved: Vec<String> = queue_of(&id_dir, &device)
        .iter()
        .map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    moved.sort();
    assert_eq!(moved, names);
    assert!(!old_dir.join("replaced").exists());
    assert!(marked_replaced(&old_dir));
    assert_eq!(post(&site, "send", &envelope(&ada_old, 3)).status, 410);
    assert_eq!(site.relay.queued_in_all(), 2);
    assert_eq!(bo.fetch(&site, 0).len(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0138, A: a start that cannot write a replaced device's new
/// mark keeps its `replaced` of before and reads it, so the device stays
/// replaced (410) and the account has one current device. A replaced
/// device that takes its place back loses the file of before too, so that
/// the next start does not replace it again.
#[test]
fn brev_relay_keeps_a_device_replaced_when_its_mark_cannot_be_moved() {
    let (site, dir, id_dir) = site_with_service();
    let mut ada = Person::new(&site, "ada");
    assert_eq!(ada.register(&site).status, 200);
    let old = ada.mail.device_cert(ORIGIN).unwrap().id();
    let old_mail = std::mem::replace(&mut ada.mail, Mailbox::new(&ada.id));
    assert_eq!(ada.register(&site).status, 200);
    let new = ada.mail.device_cert(ORIGIN).unwrap().id();

    // As before granskning 0138, and the new mark's place taken.
    let old_dir = id_dir.join("brev").join(vy_id::hex(&old));
    let mark = std::fs::read_dir(&old_dir)
        .unwrap()
        .flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with("replaced-"))
        .unwrap();
    let name = mark.file_name().to_string_lossy().into_owned();
    let at = u64::from_str_radix(name.strip_prefix("replaced-").unwrap(), 16).unwrap();
    std::fs::remove_file(mark.path()).unwrap();
    std::fs::write(old_dir.join("replaced"), at.to_le_bytes()).unwrap();
    std::fs::create_dir(old_dir.join(format!("{name}.new"))).unwrap();

    let restart = |site: Site| {
        drop(site);
        let site = Site::open(&config(&dir)).unwrap();
        site.open_id(&id_dir).unwrap();
        site
    };
    let site = restart(site);
    assert!(
        old_dir.join("replaced").exists(),
        "kept until the mark is there"
    );
    assert!(
        !old_dir.join(&name).exists(),
        "the mark could not be written"
    );
    assert_eq!(post(&site, "send", &envelope(&old, 1)).status, 410);
    assert_eq!(site.relay.device_of("ada").map(|c| c.id()), Some(new));

    // The old device takes its place back, and keeps it over a start.
    ada.mail = old_mail;
    assert_eq!(ada.register(&site).status, 200);
    assert!(!old_dir.join("replaced").exists());
    let site = restart(site);
    assert_eq!(site.relay.device_of("ada").map(|c| c.id()), Some(old));
    assert_eq!(post(&site, "send", &envelope(&new, 2)).status, 410);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0138, B: a relay that already holds more devices than its
/// cap, as when the cap is lowered, drops none of an account's devices
/// when dropping all it has would not make room: the new one is refused,
/// and the account keeps its device and what waits for it.
#[test]
fn brev_relay_drops_nothing_when_that_would_not_make_room() {
    let (site, dir, _) = site_with_service();
    let mut ada = Person::new(&site, "ada");
    for name in ["bosse", "cyrus"] {
        assert_eq!(Person::new(&site, name).register(&site).status, 200);
    }
    assert_eq!(ada.register(&site).status, 200);
    let device = ada.mail.device_cert(ORIGIN).unwrap().id();
    assert_eq!(post(&site, "send", &envelope(&device, 1)).status, 200);
    site.relay.set_limits(Limits {
        max_devices: 1,
        ..Limits::default()
    });
    ada.mail = Mailbox::new(&ada.id);
    let r = ada.register(&site);
    assert_eq!(
        (r.status, String::from_utf8_lossy(&r.body).trim_end()),
        (503, crate::brev::FULL)
    );
    assert_eq!(site.relay.device_of("ada").map(|c| c.id()), Some(device));
    assert_eq!(site.relay.queued(&device), 1, "its letter still waits");
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0113, fynd 3: the relay remembers the hashes of at most
/// `max_seen` acknowledged envelopes, for all devices together, and
/// forgets the oldest first: one sent again after that is taken again,
/// and the wallet refuses it as seen before.
#[test]
fn brev_relay_remembers_at_most_max_seen_hashes() {
    let (site, dir, _) = site_with_service();
    assert_eq!(Limits::default().max_seen, 65_536);
    site.relay.set_limits(Limits {
        max_seen: 2,
        ..Limits::default()
    });
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(bo.register(&site).status, 200);
    let device = bo.mail.device_cert(ORIGIN).unwrap().id();
    for n in 0..3 {
        assert_eq!(post(&site, "send", &envelope(&device, n)).status, 200);
    }
    let got = bo.fetch(&site, 0);
    let ids: Vec<u64> = got.iter().map(|(id, _)| *id).collect();
    assert_eq!(bo.ack(&site, &ids).status, 200);
    assert_eq!(post(&site, "send", &envelope(&device, 2)).status, 409);
    assert_eq!(post(&site, "send", &envelope(&device, 1)).status, 409);
    assert_eq!(post(&site, "send", &envelope(&device, 0)).status, 200);
    let _ = std::fs::remove_dir_all(dir);
}

/// Brev's relay is off unless the operator turns it on
/// (`Config::brev_relay`, `VY_BREV_RELAY=1`): off, `/_vy/brev/` is 404
/// also on a site that is an ID service, and nothing is kept for it; on,
/// it answers.
#[test]
fn brev_relay_is_off_unless_it_is_turned_on() {
    for on in [false, true] {
        let (dir, _, _) = site_dir();
        let site = Site::open(&crate::Config {
            brev_relay: on,
            ..config(&dir)
        })
        .unwrap();
        let id_dir = dir.join("id-data");
        site.open_id(&id_dir).unwrap();
        assert!(site.id_key().is_some(), "an ID service");
        let r = post(&site, "nonce", &[]);
        assert_eq!(r.status, if on { 200 } else { 404 }, "on: {on}");
        let mut bo = Person::new(&site, "bosse");
        if on {
            assert_eq!(bo.register(&site).status, 200);
            assert_eq!(keys(&site, "bosse").status, 200);
        } else {
            let publication = bo.device(OP_PUBLISH, &[7; NONCE]);
            let body = [&[7; NONCE][..], &publication].concat();
            assert_eq!(post(&site, "device", &body).status, 404);
            assert_eq!(keys(&site, "bosse").status, 404);
            assert_eq!(post(&site, "send", &envelope(&[1; 16], 1)).status, 404);
        }
        assert_eq!(id_dir.join("brev").exists(), on);
        let _ = std::fs::remove_dir_all(dir);
    }
    assert!(!crate::Config::local(".").brev_relay, "off by default");
}

/// IAM-011: a device that deletes itself is gone with its queue and keys,
/// and so is every device of an account the ID service deletes.
#[test]
fn brev_relay_delete_removes_queue_and_keys() {
    let (site, dir, id_dir) = site_with_service();
    let mut bo = Person::new(&site, "bosse");
    assert_eq!(bo.register(&site).status, 200);
    let device = bo.mail.device_cert(ORIGIN).unwrap().id();
    assert_eq!(post(&site, "send", &envelope(&device, 1)).status, 200);
    let proven = bo.proven(&site);
    assert_eq!(post(&site, "delete", &proven).status, 200);
    assert_eq!(keys(&site, "bosse").status, 404);
    assert!(!id_dir.join("brev").join(vy_id::hex(&device)).exists());

    assert_eq!(bo.register(&site).status, 200);
    assert!(site.relay.device_of("bosse").is_some());
    client::delete(&mut Direct(&site), &bo.id).unwrap();
    assert!(site.relay.device_of("bosse").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// Over a socket the relay's bodies are read as the ID service's are: up
/// to a kilobyte. An envelope that does not fit is refused unread.
#[test]
fn brev_relay_reads_at_most_a_kilobyte_over_a_socket() {
    let (dir, _, _) = site_dir();
    let server = start(
        crate::Config {
            id_dir: Some(dir.join("id-data")),
            ..config(&dir)
        },
        false,
    )
    .unwrap();
    let send = |path: &str, body: &[u8]| -> u16 {
        use std::io::{Read, Write};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        let _ = stream.write_all(body);
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        String::from_utf8_lossy(&answer)
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap()
    };
    assert_eq!(send(&format!("{BREV_PREFIX}nonce"), &[1]), 200);
    assert_eq!(send(&format!("{BREV_PREFIX}send"), &vec![1; 1025]), 413);
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0111, fynd 2: over one connection, a nonce leaves it open
/// for the proof that follows, every other answer of the relay ends it
/// (`Connection: close`), and a letter sent on it anyway gets no answer:
/// the relay never sees a letter on a connection that carried a device's
/// proof. Other paths keep their connections.
#[test]
fn brev_relay_ends_a_connection_after_every_answer_but_a_nonce() {
    use std::io::{Read, Write};
    let (dir, _, _) = site_dir();
    let server = start(
        crate::Config {
            id_dir: Some(dir.join("id-data")),
            ..config(&dir)
        },
        false,
    )
    .unwrap();
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut ask = |path: &str, body: &[u8]| -> String {
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        // A connection the relay has ended may refuse the bytes, or take
        // them and answer nothing: both are no answer.
        if stream.write_all(head.as_bytes()).is_err() || stream.write_all(body).is_err() {
            return String::new();
        }
        let mut got = Vec::new();
        let mut byte = [0u8; 1];
        while !got.ends_with(b"\r\n\r\n") {
            if stream.read(&mut byte).unwrap_or(0) == 0 {
                return String::new();
            }
            got.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&got).to_lowercase();
        let len: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("content-length:"))
            .map_or(0, |v| v.trim().parse().unwrap());
        let mut body = vec![0u8; len];
        stream.read_exact(&mut body).unwrap();
        head
    };
    let path = |verb: &str| format!("{BREV_PREFIX}{verb}");
    for _ in 0..2 {
        let head = ask(&path("nonce"), &[1]);
        assert!(head.starts_with("http/1.1 200"), "{head}");
        assert!(!head.contains("connection: close"), "{head}");
    }
    // A proof that does not hold: refused, and the connection ends.
    let fetch = [&[1u8][..], &[0; NONCE], &[0; 64], &0u64.to_le_bytes(), &[0]].concat();
    let head = ask(&path("fetch"), &fetch);
    assert!(head.contains("connection: close"), "{head}");
    assert_eq!(
        ask(&path("send"), &[1, 2, 3]),
        "",
        "no answer after the end"
    );
    // A page's own files keep their connection as before.
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n")
        .unwrap();
    let mut got = [0u8; 512];
    let n = stream.read(&mut got).unwrap();
    let head = String::from_utf8_lossy(&got[..n]).to_lowercase();
    assert!(!head.contains("connection: close"), "{head}");
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// Steg 1b: what keeps `send` from being abused is counted per address,
/// as before (granskning 0109, fynd 3), and holds for sealed envelopes
/// from real wallets, though the relay no longer knows who sent them: one
/// address gets three into Bo's queue and the fourth is refused; another
/// address, with a letter from another account, still gets in.
#[test]
fn brev_relay_counts_sealed_letters_per_address() {
    let (site, dir, _) = site_with_service();
    let mut ada = Person::new(&site, "ada");
    let mut bo = Person::new(&site, "bosse");
    let mut cy = Person::new(&site, "cyrus");
    for p in [&mut ada, &mut bo, &mut cy] {
        assert_eq!(p.register(&site).status, 200);
    }
    site.relay.set_limits(Limits {
        max_envelopes: 3,
        ..Limits::default()
    });
    let answer = ada.seal(TO_BUNDLE, &keys(&site, "bosse").body[1..], b"ett");
    let session = answer[..16].to_vec();
    let mut letters = vec![answer[32..].to_vec()];
    for text in [&b"tva"[..], b"tre", b"fyra"] {
        letters.push(ada.seal(TO_SESSION, &session, text)[32..].to_vec());
    }
    let codes: Vec<u16> = letters
        .iter()
        .map(|e| post_from(&site, "send", e, addr(1)).status)
        .collect();
    assert_eq!(codes, [200, 200, 200, 429]);
    let from_cy = cy.seal(TO_BUNDLE, &keys(&site, "bosse").body[1..], b"hej");
    assert_eq!(
        post_from(&site, "send", &from_cy[32..], addr(2)).status,
        200
    );
    // The fourth from another address gets in: the count is the address's.
    assert_eq!(post_from(&site, "send", &letters[3], addr(3)).status, 200);
    // Bo opens them all, and his wallet says who each is from.
    let got = bo.fetch(&site, 0);
    let names: Vec<String> = got
        .iter()
        .map(|(_, e)| {
            let b = bo.mail.open(&bo.id, ORIGIN, e, now_s()).unwrap();
            let service = usize::from(b[17]);
            let at = 18 + service + 16;
            String::from_utf8(b[at + 1..at + 1 + usize::from(b[at])].to_vec()).unwrap()
        })
        .collect();
    assert_eq!(names, ["ada", "ada", "ada", "cyrus", "ada"]);
    let _ = std::fs::remove_dir_all(dir);
}

/// One HTTP/1.1 request to the server on `port`, over a socket of its own:
/// the status and the body.
fn http(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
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

/// A relay verb over a socket, with the version byte.
fn relay(port: u16, verb: &str, body: &[u8]) -> (u16, Vec<u8>) {
    http(
        port,
        "POST",
        &format!("{BREV_PREFIX}{verb}"),
        &[&[1u8][..], body].concat(),
    )
}

/// The ID service over a socket.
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

/// What must be nowhere on the relay of a sender: its account's number,
/// name and key, its Vy-ID certificate, its device's id, certificate and
/// identity key, and the session's id.
fn of_the_sender(p: &Person, session: &[u8]) -> Vec<(&'static str, Vec<u8>)> {
    let who = p.id.who();
    let device = p.mail.device_cert(ORIGIN).unwrap();
    vec![
        ("the account's number", who.uid.to_vec()),
        ("the account's name", who.name.into_bytes()),
        ("the account's key", who.key.to_vec()),
        ("the Vy-ID certificate", p.id.cert()[..40].to_vec()),
        ("the device's id", device.id().to_vec()),
        ("the device's certificate", device.to_bytes()[..40].to_vec()),
        ("the device's identity key", device.identity.to_vec()),
        ("the session", session.to_vec()),
    ]
}

/// The child of the next test: a server with its log on, a first letter
/// and two later ones from Ada to Bo and Bo's answer, all through the relay
/// over sockets. Bo's queue holds nothing of Ada, and Ada's nothing of Bo,
/// in what the files hold or are called; what is forbidden in the log goes,
/// as hex, to the file the parent named. A run of the suite runs it as
/// nothing.
#[test]
fn brev_relay_the_child_that_sends_sealed_letters() {
    let Some(out) = std::env::var_os("VY_BREV_1B_CHILD") else {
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
    let port = server.port();
    let person = |name: &str| {
        let id = client::register(&mut Socket(port), HOST, name, PASSWORD, now_s()).unwrap();
        let mail = Mailbox::new(&id);
        Person { id, mail }
    };
    let mut ada = person("adalovelace");
    let mut bo = person("bossebrevbarare");
    for p in [&mut ada, &mut bo] {
        let nonce = relay(port, "nonce", &[]).1[1..].to_vec();
        let publication = p.device(OP_PUBLISH, &nonce);
        assert_eq!(
            relay(port, "device", &[&nonce[..], &publication].concat()).0,
            200
        );
    }
    let bundle = relay(port, "keys", b"bossebrevbarare").1;
    let first = ada.seal(TO_BUNDLE, &bundle[1..], b"forsta brevet");
    let session = first[..16].to_vec();
    let mut to_bo = vec![first[32..].to_vec()];
    for text in [&b"andra brevet"[..], b"tredje brevet"] {
        to_bo.push(ada.seal(TO_SESSION, &session, text)[32..].to_vec());
    }
    for e in &to_bo {
        assert_eq!(relay(port, "send", e).0, 200);
    }
    // Bo opens Ada's first letter, and his wallet says who wrote, then
    // answers.
    let opened = bo.mail.open(&bo.id, ORIGIN, &to_bo[0], now_s()).unwrap();
    assert!(opened.windows(11).any(|w| w == b"adalovelace"));
    let reply = bo.seal(TO_SESSION, &session, b"svaret");
    assert_eq!(relay(port, "send", &reply[32..]).0, 200);

    let queue = |p: &Person| {
        let device = p.mail.device_cert(ORIGIN).unwrap().id();
        queue_of(&id_dir, &device)
    };
    let mut forbidden = Vec::new();
    for (sender, recipient, count) in [(&ada, &bo, 3), (&bo, &ada, 1)] {
        let kept = queue(recipient);
        assert_eq!(kept.len(), count, "the letters wait in the queue");
        for (what, needle) in of_the_sender(sender, &session) {
            for (path, bytes) in &kept {
                assert!(
                    !bytes.windows(needle.len()).any(|w| w == needle.as_slice()),
                    "{what} is in {}",
                    path.display()
                );
                assert!(!path.to_string_lossy().contains(&vy_id::hex(&needle)));
            }
            forbidden.push(vy_id::hex(&needle));
        }
    }
    let opened = ada
        .mail
        .open(&ada.id, ORIGIN, &reply[32..], now_s())
        .unwrap();
    assert!(opened.windows(15).any(|w| w == b"bossebrevbarare"));
    server.stop();
    std::fs::write(out, forbidden.join("\n")).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

/// Steg 1b (sealed sender, beslut 8): the relay's queues and its log hold
/// nothing of who sent a letter. The child above sends sealed letters both
/// ways through a server with its log on, as the image runs it, and checks
/// the files; here the log it wrote is read: no name, and no account
/// number, account key, Vy-ID certificate, device or session of a sender,
/// in hex.
#[test]
fn brev_relay_keeps_and_logs_nothing_of_who_sent_a_letter() {
    if std::env::var_os("VY_BREV_1B_CHILD").is_some() {
        return;
    }
    let out = std::env::temp_dir().join(format!("vy-brev-1b-{}", std::process::id()));
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "brev_tests::brev_relay_the_child_that_sends_sealed_letters",
            "--nocapture",
            "--test-threads",
            "1",
        ])
        .env("VY_BREV_1B_CHILD", &out)
        .output()
        .unwrap();
    assert!(
        child.status.success(),
        "{}{}",
        String::from_utf8_lossy(&child.stdout),
        String::from_utf8_lossy(&child.stderr)
    );
    let log = String::from_utf8_lossy(&child.stderr).to_lowercase();
    let forbidden = std::fs::read_to_string(&out).unwrap();
    let _ = std::fs::remove_file(&out);
    assert!(
        log.lines().filter(|l| l.contains("/_vy/brev/send")).count() >= 4,
        "the sends are logged:\n{log}"
    );
    for name in ["adalovelace", "bossebrevbarare"] {
        assert!(!log.contains(name), "{name} in the log:\n{log}");
    }
    assert!(forbidden.lines().count() >= 16);
    for needle in forbidden.lines() {
        assert!(!log.contains(needle), "{needle} in the log");
    }
}

/// A device whose Vy-ID is another ID service's account is refused with
/// words the page Brev knows (`modules/brev/src/relay.rs`), so that the
/// page can tell the user to log in with an account here.
#[test]
fn brev_relay_names_a_vy_id_from_another_service() {
    let (here, dir, _) = site_with_service();
    let (there, other, _) = site_with_service();
    let mut bo = Person::new(&there, "bosse");
    assert_eq!(bo.register(&there).status, 200);
    let r = bo.register(&here);
    assert_eq!(r.status, 403);
    assert_eq!(
        String::from_utf8_lossy(&r.body).trim_end(),
        crate::brev::NOT_THIS_SERVICE
    );
    let page = include_str!("../../../modules/brev/src/relay.rs");
    assert!(
        page.contains(&format!("b\"{}\"", crate::brev::NOT_THIS_SERVICE)),
        "the page reads the same words"
    );
    assert!(page.contains("b\"the account's certificate has run out\""));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(other);
}

/// Granskning 0146, fynd 5 (SPEC-7.2.7, SPEC-9.5.6): the relay takes no
/// device whose Vy-ID certificate is a web certificate: one of the site's
/// own web issuer, `webb.<host>`, for an account of the site's own
/// service. Brev is the identity's, never a browser's.
#[test]
fn review_0146_brev_relay_refuses_a_web_certificate() {
    let (dir, _, _) = site_dir();
    let issuer_seed = [44u8; 32];
    let site = Site::open(&crate::Config {
        webb_issuer_key: Some(crate::WebbIssuerKey::from_seed(issuer_seed)),
        ..config(&dir)
    })
    .unwrap();
    site.open_id(&dir.join("id-data")).unwrap();
    assert_eq!(site.webb_issuer().as_deref(), Some("webb.vy.example"));
    let mut ada = Person::new(&site, "ada");
    // Ada's account, by the site's web issuer, for a web key.
    let said = vy_id::Cert {
        level: vy_id::level::PASSWORD,
        uid: ada.id.who().uid,
        key: [0; 32],
        issued: now_s() - 60,
        expires: now_s() + 3600,
        name: "ada".into(),
        issuer: "webb.vy.example".into(),
    };
    let web = Identity::told(said, [9; 32], &issuer_seed).unwrap();
    let mut browser = Person {
        mail: Mailbox::new(&web),
        id: web,
    };
    assert_eq!(browser.register(&site).status, 403);
    assert_eq!(
        keys(&site, "ada").status,
        404,
        "nothing was published for Ada"
    );
    assert_eq!(ada.register(&site).status, 200, "Ada's own device is");
    let _ = std::fs::remove_dir_all(dir);
}
