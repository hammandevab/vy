//! Browsers paired with an account from VyberWeb (docs/webb/W4.md, step
//! C; SPEC-7.2.7): what the service promises of web keys and web
//! certificates (docs/reviews/hotanalys-webbvisning.md names these tests).

use crate::client::{self, Identity, Transport};
use crate::service::{
    guest_uid, Answer, Limits, Service, CODES_PER_ADDRESS, CODE_ALPHABET, CODE_LEN, CODE_MS, NONCE,
    PAIRINGS, PAIRING_S, WAITS_PER_ADDRESS, WEBB_CERT_S, WEBB_FILE, WRONG_CODES_HOUR,
};
use crate::{tag, verify_assertion, verify_cert, Cert, Error, Issuer, Kdf, VERSION};
use ed25519_dalek::{Signer, SigningKey};

const HOST: &str = "id.example";
const ORIGIN: &str = "vy://id.example";
/// 2026-12-19, in milliseconds since 1970.
const NOW: u64 = 1_797_638_400_000;
const PASSWORD: &str = "en lång fras om älgar";
/// The operator's key for web certificates, in the tests.
const WEBB_SEED: [u8; 32] = [44; 32];

fn limits() -> Limits {
    Limits {
        kdf: Kdf::LEAST,
        ..Limits::default()
    }
}

/// Bytes that are the same each run and never repeat.
fn counting(start: u64) -> crate::service::Random {
    let mut n = start;
    Box::new(move |out: &mut [u8]| {
        for chunk in out.chunks_mut(8) {
            n = n
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            chunk.copy_from_slice(&n.to_le_bytes()[..chunk.len()]);
        }
    })
}

/// A service that gives web certificates.
fn service() -> Service {
    let mut s = Service::in_memory(HOST, &[7u8; 32], limits(), counting(1));
    s.set_webb_issuer(&WEBB_SEED).unwrap();
    s
}

struct Direct<'a> {
    service: &'a mut Service,
    now: u64,
}

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let Answer { status, body } = self.service.reply(verb, body, self.now, None);
        Ok((status, body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        Ok(self.service.key_file())
    }
}

fn register(s: &mut Service, name: &str) -> Identity {
    let mut t = Direct {
        service: s,
        now: NOW,
    };
    client::register(&mut t, HOST, name, PASSWORD, NOW / 1000).unwrap()
}

fn nonce(s: &mut Service, now: u64) -> [u8; NONCE] {
    let a = s.reply("nonce", &[VERSION], now, None);
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    a.body[1..1 + NONCE].try_into().unwrap()
}

/// A browser: its web key, as WebCrypto keeps it in the web view.
struct Browser {
    key: SigningKey,
}

impl Browser {
    fn new(seed: u8) -> Browser {
        Browser {
            key: SigningKey::from_bytes(&[seed; 32]),
        }
    }

    fn public(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    /// The version, the web key, a nonce and the key's signature over
    /// `tag`, the service's host and the rest, as the web view sends it.
    fn signed(&self, s: &mut Service, tag: &[u8], now: u64) -> Vec<u8> {
        let mut body = vec![VERSION];
        body.extend_from_slice(&self.public());
        body.extend_from_slice(&nonce(s, now));
        let mut host = vec![HOST.len() as u8];
        host.extend_from_slice(HOST.as_bytes());
        let sig = self.key.sign(&[tag, &host, &body].concat());
        body.extend_from_slice(&sig.to_bytes());
        body
    }

    fn begin(&self, s: &mut Service, now: u64) -> Answer {
        let body = self.signed(s, tag::WEBB_BEGIN, now);
        s.reply("webb-begin", &body, now, None)
    }

    fn code(&self, s: &mut Service, now: u64) -> [u8; CODE_LEN] {
        let a = self.begin(s, now);
        assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
        a.body[1..].try_into().unwrap()
    }

    fn cert(&self, s: &mut Service, now: u64) -> Answer {
        let body = self.signed(s, tag::WEBB_CERT, now);
        s.reply("webb-cert", &body, now, None)
    }

    fn end(&self, s: &mut Service, now: u64) -> Answer {
        let body = self.signed(s, tag::WEBB_END, now);
        s.reply("webb-end", &body, now, None)
    }

    /// An assertion with the web key and its certificate, as the web view
    /// makes one for a page of the site.
    fn assert(&self, cert: &[u8], origin: &str, challenge: &[u8]) -> Vec<u8> {
        crate::assertion(&self.key.to_bytes(), cert, origin, challenge).unwrap()
    }
}

/// What VyberWeb's page `koppla` sends: the identity's assertion over a
/// nonce, for this site, after `head`.
fn as_vyberweb(s: &mut Service, id: &Identity, verb: &str, head: &[u8], now: u64) -> Answer {
    let n = nonce(s, now);
    let mut body = vec![VERSION];
    body.extend_from_slice(head);
    body.extend_from_slice(&n);
    body.extend_from_slice(&id.assert(ORIGIN, &n).unwrap());
    s.reply(verb, &body, now, None)
}

/// `check` of a page of the site, with an assertion `make` gives for a
/// nonce.
fn check(s: &mut Service, now: u64, make: impl Fn(&[u8; NONCE]) -> Vec<u8>) -> Answer {
    let n = nonce(s, now);
    let mut body = vec![VERSION];
    body.extend_from_slice(&n);
    body.extend_from_slice(&make(&n));
    s.reply("check", &body, now, None)
}

/// A browser paired with `id`'s account at `now`: its web certificate.
fn paired(s: &mut Service, id: &Identity, b: &Browser, now: u64) -> Vec<u8> {
    let code = b.code(s, now);
    let a = as_vyberweb(s, id, "webb-approve", &code, now);
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    let a = b.cert(s, now);
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    assert_eq!(a.body[1], 1);
    a.body[2..].to_vec()
}

/// SPEC-7.2.7: the whole of it. A browser asks for a code with its web
/// key and waits; the person approves it from VyberWeb with the
/// identity; the browser gets a `VYC1` certificate of its web key for the
/// account, by the web issuer, for a day; and a page's assertion with it
/// is the account for this site's `check`.
#[test]
fn spec_7_2_7_a_browser_is_paired_from_vyberweb() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let code = b.code(&mut s, NOW);
    assert!(code.iter().all(|c| CODE_ALPHABET.contains(c)), "{code:?}");
    // Before the person approves: it waits.
    let a = b.cert(&mut s, NOW + 1_000);
    assert_eq!((a.status, a.body.as_slice()), (200, &[VERSION, 0][..]));
    let a = as_vyberweb(&mut s, &ada, "webb-approve", &code, NOW + 2_000);
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    let a = b.cert(&mut s, NOW + 3_000);
    assert_eq!((a.status, a.body[1]), (200, 1));
    let signed = a.body[2..].to_vec();
    let webb_key = s.webb_public_key().unwrap();
    let cert = verify_cert(&signed, &webb_key, (NOW + 3_000) / 1000).unwrap();
    assert_eq!(
        cert,
        Cert {
            level: ada.who().level,
            uid: ada.who().uid,
            key: b.public(),
            issued: (NOW + 3_000) / 1000,
            expires: (NOW + 3_000) / 1000 + WEBB_CERT_S,
            name: "ada".into(),
            issuer: "webb.id.example".into(),
        }
    );
    assert_eq!(s.webb_host(), "webb.id.example");
    // The code is taken: once.
    let again = as_vyberweb(&mut s, &ada, "webb-approve", &code, NOW + 4_000);
    assert_eq!(again.status, 404);
    // A page of the site: the browser's assertion is Ada for `check`.
    let a = check(&mut s, NOW + 5_000, |n| b.assert(&signed, ORIGIN, n));
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    let mut r = crate::wire::R(&a.body[1..]);
    assert_eq!(r.u8(), Some(ada.who().level));
    assert_eq!(r.arr::<16>(), Some(ada.who().uid));
    assert_eq!(r.str8(), Some(&b"ada"[..]));
}

/// SPEC-7.2.7: a web certificate holds nowhere but at its own service's
/// `check`. A server with a released `vy-id` that trusts the service
/// finds no issuer of the name `webb.<host>` and refuses it (fynd 8 of
/// granskning 0144), for another site and for this one; one that lists
/// the web issuer's key under the service's own name is refused too: the
/// certificate names its own issuer.
#[test]
fn spec_7_2_7_a_web_certificate_holds_nowhere_else() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let signed = paired(&mut s, &ada, &b, NOW);
    let now_s = NOW / 1000 + 10;
    let trusts_the_service = [Issuer {
        host: HOST,
        key: s.public_key(),
    }];
    for origin in ["vy://spel.example", ORIGIN] {
        let assertion = b.assert(&signed, origin, b"a question");
        assert_eq!(
            verify_assertion(
                &assertion,
                origin,
                b"a question",
                now_s,
                &trusts_the_service
            ),
            Err(Error::Issuer),
            "{origin}"
        );
    }
    let mixed = [Issuer {
        host: HOST,
        key: s.webb_public_key().unwrap(),
    }];
    let assertion = b.assert(&signed, "vy://spel.example", b"q");
    assert_eq!(
        verify_assertion(&assertion, "vy://spel.example", b"q", now_s, &mixed),
        Err(Error::Issuer)
    );
    // And at its own service, only for its own origin.
    let a = check(&mut s, NOW + 20_000, |n| {
        b.assert(&signed, "vy://spel.example", n)
    });
    assert_eq!(a.status, 403);
}

/// SPEC-7.2.7: what a browser does never pairs a browser. Approving,
/// listing and removing take the identity's own assertion, and refuse a
/// web key's; and a code is approved only for this site's origin.
#[test]
fn spec_7_2_7_a_web_key_pairs_nothing() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let signed = paired(&mut s, &ada, &b, NOW);
    let other = Browser::new(4);
    let code = other.code(&mut s, NOW);
    for (verb, head) in [
        ("webb-approve", code.to_vec()),
        ("webb-list", Vec::new()),
        ("webb-remove", vec![0; 8]),
    ] {
        let n = nonce(&mut s, NOW);
        let mut body = vec![VERSION];
        body.extend_from_slice(&head);
        body.extend_from_slice(&n);
        body.extend_from_slice(&b.assert(&signed, ORIGIN, &n));
        let a = s.reply(verb, &body, NOW, None);
        assert_eq!(
            a.status,
            403,
            "{verb}: {}",
            String::from_utf8_lossy(&a.body)
        );
    }
    // The identity's own, but for another site.
    let n = nonce(&mut s, NOW);
    let mut body = vec![VERSION];
    body.extend_from_slice(&code);
    body.extend_from_slice(&n);
    body.extend_from_slice(&ada.assert("vy://spel.example", &n).unwrap());
    assert_eq!(s.reply("webb-approve", &body, NOW, None).status, 403);
    assert_eq!(s.webb_paired(), 1);
}

/// SPEC-7.2.7: the times and the limits. A code holds five minutes; a
/// web certificate a day, renewed within thirty days of the approval and
/// never past them; an account has at most five browsers; ten wrong
/// codes in an hour and the account waits.
#[test]
fn spec_7_2_7_codes_certificates_and_pairings_end() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    // A code after its five minutes.
    let b = Browser::new(3);
    let code = b.code(&mut s, NOW);
    let late = NOW + CODE_MS;
    assert_eq!(
        as_vyberweb(&mut s, &ada, "webb-approve", &code, late).status,
        404
    );
    assert_eq!(b.cert(&mut s, late).status, 410);
    // Thirty days, a day at a time, and not a second more.
    paired(&mut s, &ada, &b, NOW + CODE_MS);
    let approved = (NOW + CODE_MS) / 1000;
    let day29 = (approved + PAIRING_S - 3600) * 1000;
    let a = b.cert(&mut s, day29);
    let cert = Cert::parse(&a.body[2..]).unwrap().0;
    assert_eq!(cert.expires, approved + PAIRING_S);
    assert_eq!(b.cert(&mut s, (approved + PAIRING_S) * 1000).status, 410);
    assert_eq!(s.webb_paired(), 0);
    // Five browsers, and the sixth's code is refused until one goes.
    let five: Vec<Browser> = (10..10 + PAIRINGS as u8).map(Browser::new).collect();
    for b in &five {
        paired(&mut s, &ada, b, NOW);
    }
    let sixth = Browser::new(20);
    let code = sixth.code(&mut s, NOW);
    assert_eq!(
        as_vyberweb(&mut s, &ada, "webb-approve", &code, NOW).status,
        409
    );
    assert_eq!(five[0].end(&mut s, NOW).status, 200);
    assert_eq!(
        as_vyberweb(&mut s, &ada, "webb-approve", &code, NOW).status,
        200
    );
    // A key that is paired gets no second code.
    assert_eq!(sixth.begin(&mut s, NOW).status, 409);
    // Wrong codes: ten in an hour, and then not even a right one.
    let bo = register(&mut s, "bosse");
    let b = Browser::new(30);
    let code = b.code(&mut s, NOW);
    for i in 0..WRONG_CODES_HOUR {
        let wrong = [b'A' + (i as u8 % 20); CODE_LEN];
        assert_ne!(wrong, code);
        assert_eq!(
            as_vyberweb(&mut s, &bo, "webb-approve", &wrong, NOW).status,
            404
        );
    }
    assert_eq!(
        as_vyberweb(&mut s, &bo, "webb-approve", &code, NOW).status,
        429
    );
    let hour = NOW + 3_600_000;
    let code = b.code(&mut s, hour);
    assert_eq!(
        as_vyberweb(&mut s, &bo, "webb-approve", &code, hour).status,
        200
    );
}

/// SPEC-7.2.7: a pairing is ended from either side. The browser ends its
/// own with its web key; VyberWeb lists the account's browsers and
/// removes any of them; a removed account's browsers are nobody's. After
/// each, the browser gets no certificate, and an assertion with the
/// certificate it had is nobody's for `check`.
#[test]
fn spec_7_2_7_a_pairing_is_ended_from_either_side() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let (one, two) = (Browser::new(3), Browser::new(4));
    let first = paired(&mut s, &ada, &one, NOW);
    let second = paired(&mut s, &ada, &two, NOW + 60_000);
    // From the browser.
    assert_eq!(one.end(&mut s, NOW + 70_000).status, 200);
    assert_eq!(one.cert(&mut s, NOW + 71_000).status, 410);
    let a = check(&mut s, NOW + 72_000, |n| one.assert(&first, ORIGIN, n));
    assert_eq!(a.status, 403);
    // From VyberWeb: the list, and one removed by its id.
    let a = as_vyberweb(&mut s, &ada, "webb-list", &[], NOW + 80_000);
    assert_eq!(a.status, 200);
    assert_eq!(a.body[1], 1);
    let id: [u8; 8] = a.body[2..10].try_into().unwrap();
    let approved = u64::from_le_bytes(a.body[10..18].try_into().unwrap());
    let ends = u64::from_le_bytes(a.body[18..26].try_into().unwrap());
    assert_eq!(
        (approved, ends),
        ((NOW + 60_000) / 1000, (NOW + 60_000) / 1000 + PAIRING_S)
    );
    let bo = register(&mut s, "bosse");
    // Nobody removes another account's browser.
    assert_eq!(
        as_vyberweb(&mut s, &bo, "webb-remove", &id, NOW + 81_000).status,
        404
    );
    assert_eq!(
        as_vyberweb(&mut s, &ada, "webb-remove", &id, NOW + 82_000).status,
        200
    );
    assert_eq!(two.cert(&mut s, NOW + 83_000).status, 410);
    let a = check(&mut s, NOW + 84_000, |n| two.assert(&second, ORIGIN, n));
    assert_eq!(a.status, 403);
    // A removed account.
    let b = Browser::new(5);
    let third = paired(&mut s, &ada, &b, NOW + 90_000);
    let mut t = Direct {
        service: &mut s,
        now: NOW + 91_000,
    };
    client::delete(&mut t, &ada).unwrap();
    assert_eq!(s.webb_paired(), 0);
    let a = check(&mut s, NOW + 92_000, |n| b.assert(&third, ORIGIN, n));
    assert_eq!(a.status, 403);
}

/// SPEC-7.2.7: without the operator's key for web certificates the
/// service pairs no browser and gives none, and a web certificate it
/// gave before is nobody's at `check`. The web issuer's key is never the
/// service's own.
#[test]
fn spec_7_2_7_no_web_issuer_no_web_certificates() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let signed = paired(&mut s, &ada, &b, NOW);
    let mut plain = Service::in_memory(HOST, &[7u8; 32], limits(), counting(9));
    let ada_there = register(&mut plain, "ada");
    assert!(plain.webb_public_key().is_none());
    assert_eq!(b.begin(&mut plain, NOW).status, 503);
    assert_eq!(b.cert(&mut plain, NOW).status, 503);
    let code = [b'A'; CODE_LEN];
    assert_eq!(
        as_vyberweb(&mut plain, &ada_there, "webb-approve", &code, NOW).status,
        503
    );
    let a = check(&mut plain, NOW, |n| b.assert(&signed, ORIGIN, n));
    assert_eq!(a.status, 403);
    let mut s = Service::in_memory(HOST, &[7u8; 32], limits(), counting(9));
    assert!(s.set_webb_issuer(&[7u8; 32]).is_err());
}

/// SPEC-7.2.7: the pairings are kept in the service's directory, for its
/// owner alone, and hold after a restart; a new code does not.
#[test]
fn spec_7_2_7_pairings_are_kept_codes_are_not() {
    let dir = std::env::temp_dir().join(format!("vy-id-webb-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |dir: &std::path::Path| {
        let (mut s, dropped) = Service::open(dir, HOST, limits(), counting(1)).unwrap();
        assert_eq!(dropped, 0);
        s.set_webb_issuer(&WEBB_SEED).unwrap();
        s
    };
    let (b, waiting) = (Browser::new(3), Browser::new(4));
    let ada = {
        let mut s = open(&dir);
        let ada = register(&mut s, "ada");
        paired(&mut s, &ada, &b, NOW);
        waiting.code(&mut s, NOW);
        ada
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(dir.join(WEBB_FILE))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o077, 0, "{mode:o}");
    }
    let mut s = open(&dir);
    assert_eq!(s.webb_paired(), 1);
    assert_eq!(b.cert(&mut s, NOW + 200_000).status, 200);
    assert_eq!(waiting.cert(&mut s, NOW + 200_000).status, 410);
    let a = as_vyberweb(&mut s, &ada, "webb-list", &[], NOW + 200_000);
    assert_eq!(a.body[1], 1);
    drop(s);
    std::fs::remove_dir_all(&dir).unwrap();
}

// ---- a site that takes another service's accounts ----

/// Where the accounts are, for the sites that take them from there.
const HOME: &str = "konton.example";

/// The service that has the accounts, and Ada who has one there.
fn home() -> (Service, Identity) {
    let mut home = Service::in_memory(HOME, &[8u8; 32], limits(), counting(2));
    let ada = {
        let mut t = Direct {
            service: &mut home,
            now: NOW,
        };
        client::register(&mut t, HOME, "ada", PASSWORD, NOW / 1000).unwrap()
    };
    (home, ada)
}

/// A site that takes the accounts of `home`.
fn guesthouse(home: &Service) -> Service {
    let mut s = service();
    s.trust(HOME, home.public_key()).unwrap();
    s
}

/// SPEC-7.2.7: a site that takes another service's accounts knows who has
/// one there, by a number that is this site's and that service's together;
/// it gives no accounts, and says where they are. An assertion for another
/// site, one by a service it does not take accounts from, and one by the
/// other service's own web certificates are nobody's.
#[test]
fn spec_7_2_7_a_site_takes_another_services_accounts() {
    let (mut home, ada) = home();
    let mut s = guesthouse(&home);
    assert_eq!(s.trusted(), Some(HOME));
    let a = check(&mut s, NOW, |n| ada.assert(ORIGIN, n).unwrap());
    assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
    let uid = guest_uid(HOME, &ada.who().uid);
    assert_eq!(a.body[2..18], uid);
    assert_eq!(&a.body[19..], b"ada");
    assert_ne!(uid, ada.who().uid);
    assert_ne!(uid, guest_uid("andra.example", &ada.who().uid));
    for verb in ["params", "register", "login", "renew", "password", "delete"] {
        let a = s.reply(verb, &[VERSION, 1, 2, 3], NOW, None);
        assert_eq!(a.status, 403, "{verb}");
        assert!(String::from_utf8_lossy(&a.body).contains(HOME), "{verb}");
    }
    assert_eq!(s.accounts(), 0);
    // For the service itself, and not for this site.
    let a = check(&mut s, NOW, |n| {
        ada.assert("vy://konton.example", n).unwrap()
    });
    assert_eq!(a.status, 403);
    // Someone with an account at a service nobody here has heard of, that
    // calls itself by the same name.
    let mut false_home = Service::in_memory(HOME, &[9u8; 32], limits(), counting(3));
    let eve = {
        let mut t = Direct {
            service: &mut false_home,
            now: NOW,
        };
        client::register(&mut t, HOME, "ada", PASSWORD, NOW / 1000).unwrap()
    };
    let a = check(&mut s, NOW, |n| eve.assert(ORIGIN, n).unwrap());
    assert_eq!(a.status, 403);
    // A browser paired at the service is paired there alone.
    home.set_webb_issuer(&[45; 32]).unwrap();
    let cert = Cert {
        level: 1,
        uid: ada.who().uid,
        key: Browser::new(3).public(),
        issued: NOW / 1000,
        expires: NOW / 1000 + 600,
        name: "ada".into(),
        issuer: "webb.konton.example".into(),
    }
    .signed(&SigningKey::from_bytes(&[45; 32]));
    let a = check(&mut s, NOW, |n| Browser::new(3).assert(&cert, ORIGIN, n));
    assert_eq!(a.status, 403);
    // And its certificate holds for its own days, as everywhere.
    let late = NOW + 8 * 24 * 3600 * 1000;
    let a = check(&mut s, late, |n| ada.assert(ORIGIN, n).unwrap());
    assert_eq!(a.status, 403);
}

/// SPEC-7.2.7: such a site pairs browsers itself, for itself alone: the
/// certificate is by its own web issuer and names the site's own number,
/// and the service that has the account does not take it. The pairing is
/// kept with the name, and ends as every pairing does.
#[test]
fn spec_7_2_7_a_browser_is_paired_with_another_services_account() {
    let dir = std::env::temp_dir().join(format!("vy-id-trust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut home, ada) = home();
    let open = |random| {
        let (mut s, dropped) = Service::open(&dir, HOST, limits(), counting(random)).unwrap();
        assert_eq!(dropped, 0);
        s.trust(HOME, home.public_key()).unwrap();
        s.own_webb_issuer().unwrap();
        s
    };
    let b = Browser::new(3);
    let uid = guest_uid(HOME, &ada.who().uid);
    let (signed, key) = {
        let mut s = open(1);
        (paired(&mut s, &ada, &b, NOW), s.webb_public_key().unwrap())
    };
    // After a restart, with the key it made for itself.
    let mut s = open(4);
    assert_eq!(s.webb_public_key(), Some(key));
    assert_ne!(key, s.public_key());
    let cert = verify_cert(&signed, &key, NOW / 1000).unwrap();
    assert_eq!((cert.uid, cert.name.as_str()), (uid, "ada"));
    assert_eq!(cert.issuer, "webb.id.example");
    let a = check(&mut s, NOW + 200_000, |n| b.assert(&signed, ORIGIN, n));
    assert_eq!((a.status, &a.body[2..18]), (200, &uid[..]));
    assert!(s.webb_holds(&uid, &b.public(), NOW + 200_000));
    let a = b.cert(&mut s, NOW + 200_000);
    assert_eq!((a.status, a.body[1]), (200, 1));
    let a = check(&mut home, NOW + 200_000, |n| {
        b.assert(&signed, "vy://konton.example", n)
    });
    assert_eq!(a.status, 403);
    // A web certificate pairs nothing, here either.
    let other = Browser::new(4);
    let code = other.code(&mut s, NOW + 200_000);
    let n = nonce(&mut s, NOW + 200_000);
    let body = [&[VERSION][..], &code, &n, &b.assert(&signed, ORIGIN, &n)].concat();
    let a = s.reply("webb-approve", &body, NOW + 200_000, None);
    assert_eq!(a.status, 403);
    assert_eq!(b.end(&mut s, NOW + 200_000).status, 200);
    assert!(!s.webb_holds(&uid, &b.public(), NOW + 200_000));
    let a = check(&mut s, NOW + 200_000, |n| b.assert(&signed, ORIGIN, n));
    assert_eq!(a.status, 403);
    drop(s);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A browser is paired under the service the site takes accounts from, and
/// under its key: with another service, or a new key for the same one, whose
/// old one somebody may have, nobody's pairing is left (granskning 0202,
/// fynd 1). One of the site's own accounts' is nobody's there either.
#[test]
fn review_0202_finding_1_a_pairing_holds_under_the_service_it_was_made_with() {
    let dir = std::env::temp_dir().join(format!("vy-id-byte-{}", std::process::id()));
    let (home, ada) = home();
    let b = Browser::new(3);
    let uid = guest_uid(HOME, &ada.who().uid);
    let new = SigningKey::from_bytes(&[77; 32]).verifying_key().to_bytes();
    for (host, key, left) in [
        (HOME, home.public_key(), 1),
        (HOME, new, 0),
        ("andra.example", home.public_key(), 0),
    ] {
        let _ = std::fs::remove_dir_all(&dir);
        let open = |host: &str, key: [u8; 32], random| {
            let (mut s, dropped) = Service::open(&dir, HOST, limits(), counting(random)).unwrap();
            assert_eq!(dropped, 0);
            s.trust(host, key).unwrap();
            s.own_webb_issuer().unwrap();
            s
        };
        let mut s = open(HOME, home.public_key(), 1);
        let signed = paired(&mut s, &ada, &b, NOW);
        drop(s);
        let mut s = open(host, key, 4);
        assert_eq!(s.webb_paired(), left, "{host}");
        let now = NOW + 200_000;
        assert_eq!(s.webb_holds(&uid, &b.public(), now), left == 1);
        let a = check(&mut s, now, |n| b.assert(&signed, ORIGIN, n));
        assert_eq!(a.status, if left == 1 { 200 } else { 403 }, "{host}");
        let status = if left == 1 { 200 } else { 410 };
        assert_eq!(b.cert(&mut s, now).status, status, "{host}");
        // Nor when the first is taken again.
        drop(s);
        let s = open(HOME, home.public_key(), 5);
        assert_eq!(s.webb_paired(), left, "{host}");
    }
    let mut s = service();
    let bosse = register(&mut s, "bosse");
    paired(&mut s, &bosse, &b, NOW);
    s.accounts_away();
    s.trust(HOME, home.public_key()).unwrap();
    assert_eq!(s.webb_paired(), 0);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A site has accounts of its own or takes another's, never both; and it
/// takes none from itself, from its own web issuer or by no key at all.
#[test]
fn a_site_has_one_kind_of_accounts() {
    let (home, _) = home();
    let mut s = service();
    register(&mut s, "bosse");
    assert!(s.trust(HOME, home.public_key()).is_err());
    assert_eq!(s.trusted(), None);
    let mut s = service();
    assert!(s.trust(HOST, home.public_key()).is_err());
    assert!(s.trust("webb.id.example", home.public_key()).is_err());
    assert!(s.trust("", home.public_key()).is_err());
    let own = s.public_key();
    assert!(s.trust(HOME, own).is_err());
    assert!(s.trust(HOME, [2; 32]).is_err(), "no point of the curve");
    assert_eq!(s.trusted(), None);
}

// ---- granskning 0146 (docs/reviews/0146-webb-vy-id.md) ----

fn addr(n: u8) -> Option<std::net::IpAddr> {
    Some(std::net::IpAddr::V4(std::net::Ipv4Addr::new(10, 0, 0, n)))
}

impl Browser {
    /// `webb-begin` from the address `from`.
    fn begin_from(&self, s: &mut Service, now: u64, from: Option<std::net::IpAddr>) -> Answer {
        let body = self.signed(s, tag::WEBB_BEGIN, now);
        s.reply("webb-begin", &body, now, from)
    }

    /// `webb-wait` for `code`, from `from`.
    fn wait(
        &self,
        s: &mut Service,
        code: &[u8],
        now: u64,
        from: Option<std::net::IpAddr>,
    ) -> Answer {
        let mut body = vec![VERSION];
        body.extend_from_slice(&self.public());
        body.extend_from_slice(code);
        s.reply("webb-wait", &body, now, from)
    }
}

/// What VyberWeb's page asks with an assertion, from `from`.
fn as_vyberweb_from(
    s: &mut Service,
    id: &Identity,
    verb: &str,
    head: &[u8],
    now: u64,
    from: Option<std::net::IpAddr>,
) -> Answer {
    let a = s.reply("nonce", &[VERSION], now, from);
    let n: [u8; NONCE] = a.body[1..1 + NONCE].try_into().unwrap();
    let mut body = vec![VERSION];
    body.extend_from_slice(head);
    body.extend_from_slice(&n);
    body.extend_from_slice(&id.assert(ORIGIN, &n).unwrap());
    s.reply(verb, &body, now, from)
}

/// Fynd 2 (the owner's decision through the reviewer): a new password
/// ends every browser paired with the account. The browser gets no
/// certificate, and the one it had is nobody's at `check`.
#[test]
fn review_0146_finding_2_a_new_password_unpairs_every_browser() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let (one, two) = (Browser::new(3), Browser::new(4));
    let first = paired(&mut s, &ada, &one, NOW);
    paired(&mut s, &ada, &two, NOW);
    let bo = register(&mut s, "bosse");
    let third = Browser::new(5);
    paired(&mut s, &bo, &third, NOW);
    let mut t = Direct {
        service: &mut s,
        now: NOW + 1_000,
    };
    client::change_password(&mut t, &ada, "en annan lång fras om älgar").unwrap();
    assert_eq!(one.cert(&mut s, NOW + 2_000).status, 410);
    assert_eq!(two.cert(&mut s, NOW + 2_000).status, 410);
    let a = check(&mut s, NOW + 3_000, |n| one.assert(&first, ORIGIN, n));
    assert_eq!(a.status, 403);
    // Bosse's browser is Bosse's still.
    assert_eq!(third.cert(&mut s, NOW + 2_000).status, 200);
    assert_eq!(s.webb_paired(), 1);
}

/// Fynd 2: before the person approves a code, `webb-code` says how many
/// seconds ago it was made and whether it was asked for from the network
/// the person is on now; a wrong code is counted as for an approval, and
/// a web certificate asks nothing.
#[test]
fn review_0146_finding_2_the_code_says_its_age_and_network() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let a = b.begin_from(&mut s, NOW, addr(1));
    let code = a.body[1..].to_vec();
    for (from, same) in [(addr(1), 1), (addr(2), 0)] {
        let a = as_vyberweb_from(&mut s, &ada, "webb-code", &code, NOW + 12_000, from);
        assert_eq!(a.status, 200, "{}", String::from_utf8_lossy(&a.body));
        assert_eq!(a.body[..1], [VERSION]);
        assert_eq!(u32::from_le_bytes(a.body[1..5].try_into().unwrap()), 12);
        assert_eq!(a.body[5], same, "{from:?}");
    }
    // Asking changes nothing: the code is there to approve.
    let a = as_vyberweb_from(&mut s, &ada, "webb-approve", &code, NOW + 13_000, addr(1));
    assert_eq!(a.status, 200);
    // A wrong code: 404, and counted.
    let other = register(&mut s, "bosse");
    for _ in 0..WRONG_CODES_HOUR {
        let a = as_vyberweb_from(&mut s, &other, "webb-code", b"AAAAAAAA", NOW, addr(3));
        assert_eq!(a.status, 404);
    }
    let a = as_vyberweb_from(&mut s, &other, "webb-code", b"AAAAAAAA", NOW, addr(3));
    assert_eq!(a.status, 429);
}

/// Fynd 6: a browser waits for its code with `webb-wait`, which answers 0
/// until the code is approved and 1 after, and is counted apart: a minute
/// of waiting takes nothing from what the address may ask the service,
/// and the address's other requests take nothing from the waiting.
#[test]
fn review_0146_finding_6_waiting_has_a_limit_of_its_own() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let code = b.begin_from(&mut s, NOW, addr(1)).body[1..].to_vec();
    assert_eq!(b.wait(&mut s, &code, NOW, addr(1)).body, [VERSION, 0]);
    // A minute of waits from the address, as three browsers there would
    // wait for five minutes at three seconds each, and more.
    for i in 0..300 {
        assert_eq!(
            b.wait(&mut s, &code, NOW + i, addr(1)).status,
            200,
            "wait {i}"
        );
    }
    let limits = Limits::default();
    for i in 0..limits.per_address_minute - 1 {
        let a = s.reply("nonce", &[VERSION], NOW + 400, addr(1));
        assert_eq!(a.status, 200, "request {i}");
    }
    assert_eq!(s.reply("nonce", &[VERSION], NOW + 400, addr(1)).status, 429);
    assert_eq!(b.wait(&mut s, &code, NOW + 401, addr(1)).status, 200);
    // Approved: 1, and the certificate is the browser's to ask for.
    let a = as_vyberweb_from(&mut s, &ada, "webb-approve", &code, NOW + 70_000, addr(2));
    assert_eq!(a.status, 200);
    assert_eq!(
        b.wait(&mut s, &code, NOW + 70_001, addr(1)).body,
        [VERSION, 1]
    );
    // Another key with the code, or a code that is gone: nothing.
    assert_eq!(
        Browser::new(9)
            .wait(&mut s, &code, NOW + 70_002, addr(1))
            .status,
        410
    );
    assert_eq!(
        Browser::new(9)
            .wait(&mut s, b"AAAAAAAA", NOW + 70_002, addr(1))
            .status,
        410
    );
    // Waits have their own ceiling.
    let w = Browser::new(10);
    let code = w.begin_from(&mut s, NOW + 200_000, addr(4)).body[1..].to_vec();
    let mut refused = 0;
    for i in 0..WAITS_PER_ADDRESS + 1 {
        if w.wait(&mut s, &code, NOW + 200_000 + u64::from(i), addr(4))
            .status
            == 429
        {
            refused += 1;
        }
    }
    assert_eq!(refused, 1);
}

/// Fynd 6, after the review of the fixes: `webb-wait` answers for the web
/// key the code was made for and no other. Another key with the same code
/// learns nothing, neither while the code waits nor after it is approved,
/// and its asking changes nothing for the browser whose code it is.
#[test]
fn review_0146_webb_wait_is_held_to_the_web_key() {
    let mut s = service();
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let other = Browser::new(4);
    let code = b.begin_from(&mut s, NOW, addr(1)).body[1..].to_vec();
    let a = other.wait(&mut s, &code, NOW + 1, addr(1));
    assert_eq!(a.status, 410, "another key is told the code waits");
    assert_ne!(a.body, [VERSION, 0]);
    assert_eq!(b.wait(&mut s, &code, NOW + 2, addr(1)).body, [VERSION, 0]);
    let a = as_vyberweb_from(&mut s, &ada, "webb-approve", &code, NOW + 3, addr(2));
    assert_eq!(a.status, 200);
    let a = other.wait(&mut s, &code, NOW + 4, addr(1));
    assert_eq!(a.status, 410, "another key is told the code is approved");
    assert_eq!(b.wait(&mut s, &code, NOW + 5, addr(1)).body, [VERSION, 1]);
    // The other key is paired with nothing: it gets no certificate.
    assert_eq!(other.cert(&mut s, NOW + 6).status, 410);
    assert_eq!(b.cert(&mut s, NOW + 7).status, 200);
}

/// Fynd 6: one address has at most CODES_PER_ADDRESS codes waiting, so a
/// few addresses cannot take every code the service keeps; another
/// address still gets one.
#[test]
fn review_0146_finding_6_codes_per_address() {
    let mut s = service();
    for i in 0..CODES_PER_ADDRESS as u8 {
        assert_eq!(
            Browser::new(20 + i).begin_from(&mut s, NOW, addr(1)).status,
            200
        );
    }
    let a = Browser::new(40).begin_from(&mut s, NOW, addr(1));
    assert_eq!(a.status, 429, "{}", String::from_utf8_lossy(&a.body));
    assert_eq!(
        Browser::new(41).begin_from(&mut s, NOW, addr(2)).status,
        200
    );
    // A code that runs out makes room again.
    assert_eq!(
        Browser::new(40)
            .begin_from(&mut s, NOW + CODE_MS, addr(1))
            .status,
        200
    );
}

/// Fynd 5: a pairing whose removal cannot be written stays, in memory as
/// on disk: the request fails, the browser is paired still, and after a
/// restart nothing that was said to be gone comes back. Then the removal
/// goes through.
#[test]
fn review_0146_finding_5_an_unwritten_removal_fails_and_changes_nothing() {
    let dir = std::env::temp_dir().join(format!("vy-id-webb-0146-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |dir: &std::path::Path| {
        let (mut s, _) = Service::open(dir, HOST, limits(), counting(1)).unwrap();
        s.set_webb_issuer(&WEBB_SEED).unwrap();
        s
    };
    let mut s = open(&dir);
    let ada = register(&mut s, "ada");
    let b = Browser::new(3);
    let signed = paired(&mut s, &ada, &b, NOW);
    // The file cannot be written: what it is written through is a directory.
    let tmp = dir.join(format!("{WEBB_FILE}.tmp"));
    std::fs::create_dir(&tmp).unwrap();
    assert_eq!(b.end(&mut s, NOW + 1_000).status, 500);
    let a = as_vyberweb(&mut s, &ada, "webb-list", &[], NOW + 2_000);
    let id = a.body[2..10].to_vec();
    assert_eq!(
        as_vyberweb(&mut s, &ada, "webb-remove", &id, NOW + 3_000).status,
        500
    );
    let mut t = Direct {
        service: &mut s,
        now: NOW + 4_000,
    };
    assert!(client::change_password(&mut t, &ada, "en annan lång fras om älgar").is_err());
    assert!(client::delete(&mut t, &ada).is_err());
    assert_eq!(s.webb_paired(), 1);
    assert_eq!(b.cert(&mut s, NOW + 5_000).status, 200);
    let a = check(&mut s, NOW + 6_000, |n| b.assert(&signed, ORIGIN, n));
    assert_eq!(
        a.status, 200,
        "the account and the browser are as they were"
    );
    drop(s);
    let mut s = open(&dir);
    assert_eq!(s.webb_paired(), 1);
    // Writable again: removed, and gone after a restart too.
    std::fs::remove_dir(&tmp).unwrap();
    assert_eq!(b.end(&mut s, NOW + 7_000).status, 200);
    drop(s);
    let s = open(&dir);
    assert_eq!(s.webb_paired(), 0);
    drop(s);
    std::fs::remove_dir_all(&dir).unwrap();
}
