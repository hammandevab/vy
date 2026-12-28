//! Accounts opened with a passkey, and the pass that makes a person the
//! same on another site (docs/identitet/README.md; SPEC-7.2.11,
//! SPEC-7.2.12): what the service promises, and what it refuses whoever
//! tries (docs/reviews/hotanalys-inloggning.md names these tests).

use crate::service::{
    guest_uid, max_body, Answer, Limits, Service, CODE_LEN, FRESH_S, NAMES_PER_ADDRESS, NAME_MS,
    NONCE, PAIRINGS, PASSKEYS, PASSKEY_FILE, PASS_S,
};
use crate::{client, level, tag, verify_assertion, Cert, Issuer, Kdf, Uid, VERSION};
use ed25519_dalek::{Signer, SigningKey};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use sha2::{Digest, Sha256};
use std::net::IpAddr;

const HOST: &str = "id.example";
const SITE: &str = "spel.example";
const NOW: u64 = 1_798_460_000_000;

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

fn limits() -> Limits {
    Limits {
        kdf: Kdf::LEAST,
        ..Limits::default()
    }
}

/// An ID service that gives web certificates.
fn home() -> Service {
    let mut s = Service::in_memory(HOST, &[7; 32], limits(), counting(1));
    s.set_webb_issuer(&[44; 32]).unwrap();
    s
}

/// A site that takes the service's accounts.
fn site(name: &str, home: &Service) -> Service {
    let seed: [u8; 32] = Sha256::digest(name).into();
    let mut s = Service::in_memory(name, &seed, limits(), counting(u64::from(seed[0]) + 9));
    s.trust(HOST, home.public_key()).unwrap();
    s.set_webb_issuer(&[45; 32]).unwrap();
    s
}

fn said(a: &Answer) -> String {
    format!("{} {}", a.status, String::from_utf8_lossy(&a.body))
}

fn nonce(s: &mut Service, now: u64) -> [u8; NONCE] {
    let a = s.reply("nonce", &[VERSION], now, None);
    assert_eq!(a.status, 200, "{}", said(&a));
    a.body[1..1 + NONCE].try_into().unwrap()
}

fn b16(bytes: &[u8]) -> Vec<u8> {
    [&(bytes.len() as u16).to_le_bytes()[..], bytes].concat()
}

fn b8(bytes: &[u8]) -> Vec<u8> {
    [&[bytes.len() as u8][..], bytes].concat()
}

/// Base64 for URLs, by another way than the service's.
fn base64url(bytes: &[u8]) -> String {
    let bits: String = bytes.iter().map(|b| format!("{b:08b}")).collect();
    let letters: Vec<char> = ('A'..='Z')
        .chain('a'..='z')
        .chain('0'..='9')
        .chain(['-', '_'])
        .collect();
    bits.as_bytes()
        .chunks(6)
        .map(|c| {
            let six = format!("{:0<6}", std::str::from_utf8(c).unwrap());
            letters[usize::from_str_radix(&six, 2).unwrap()]
        })
        .collect()
}

/// What a device answers with: changed, by the tests that try to cheat.
struct Device {
    key: EcdsaKeyPair,
    id: Vec<u8>,
    site: String,
    origin: String,
    kind: &'static str,
    flags: u8,
    count: u32,
    after: &'static str,
}

impl Device {
    fn new(id: &[u8]) -> Device {
        let rng = SystemRandom::new();
        let alg = &ECDSA_P256_SHA256_ASN1_SIGNING;
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(alg, &rng).unwrap();
        Device {
            key: EcdsaKeyPair::from_pkcs8(alg, pkcs8.as_ref(), &rng).unwrap(),
            id: id.to_vec(),
            site: HOST.into(),
            origin: format!("https://{HOST}"),
            kind: "webauthn.get",
            flags: 0b101,
            count: 0,
            after: r#","crossOrigin":false}"#,
        }
    }

    /// The id, the kind and the public half, as a request has them.
    fn public(&self) -> Vec<u8> {
        [
            b16(&self.id),
            vec![1],
            b16(self.key.public_key().as_ref()),
            b16(&[]),
        ]
        .concat()
    }

    /// The id, what the device and the browser say, and the signature.
    fn answer(&self, challenge: &[u8]) -> Vec<u8> {
        let mut said = Sha256::digest(&self.site).to_vec();
        said.push(self.flags);
        said.extend(self.count.to_be_bytes());
        let asked = format!(
            r#"{{"type":"{}","challenge":"{}","origin":"{}"{}"#,
            self.kind,
            base64url(challenge),
            self.origin,
            self.after
        );
        let message = [&said[..], &Sha256::digest(&asked)[..]].concat();
        let sig = self.key.sign(&SystemRandom::new(), &message).unwrap();
        [
            b16(&self.id),
            b16(&said),
            b16(asked.as_bytes()),
            b16(sig.as_ref()),
        ]
        .concat()
    }
}

/// A browser: its web key at one site.
struct Browser {
    key: SigningKey,
    host: String,
}

impl Browser {
    fn at(host: &str, seed: u8) -> Browser {
        Browser {
            key: SigningKey::from_bytes(&[seed; 32]),
            host: host.into(),
        }
    }

    fn public(&self) -> [u8; 32] {
        self.key.verifying_key().to_bytes()
    }

    /// The version, `before`, the web key, `after`, a nonce and the web
    /// key's signature.
    fn signed(
        &self,
        s: &mut Service,
        tag: &[u8],
        before: &[u8],
        after: &[u8],
        now: u64,
    ) -> Vec<u8> {
        let n = nonce(s, now);
        let mut body = [&[VERSION][..], before, &self.public(), after, &n].concat();
        let sig = self
            .key
            .sign(&[tag, &b8(self.host.as_bytes()), &body].concat());
        body.extend(sig.to_bytes());
        body
    }

    fn name(&self, s: &mut Service, name: &str, now: u64, from: Option<IpAddr>) -> Answer {
        let body = self.signed(s, tag::PK_NAME, &b8(name.as_bytes()), &[], now);
        s.reply("pk-name", &body, now, from)
    }

    fn register(&self, s: &mut Service, name: &str, device: &Device, now: u64) -> Answer {
        let (name, device) = (b8(name.as_bytes()), device.public());
        let body = self.signed(s, tag::PK_REGISTER, &name, &device, now);
        s.reply("pk-register", &body, now, None)
    }

    fn login(&self, s: &mut Service, device: &Device, now: u64) -> Answer {
        let body = self.login_as(s, device, &[0; 16], now);
        s.reply("pk-login", &body, now, None)
    }

    /// A login that is to be `want`'s: the request.
    fn login_as(&self, s: &mut Service, device: &Device, want: &Uid, now: u64) -> Vec<u8> {
        let n = nonce(s, now);
        let answer = device.answer(&[&n[..], &self.public()].concat());
        self.brings(want, &answer, &n)
    }

    /// The passkey's `answer` over the nonce `n`, brought by this browser.
    fn brings(&self, want: &Uid, answer: &[u8], n: &[u8]) -> Vec<u8> {
        let mut body = [&[VERSION][..], want, &self.public(), answer, n].concat();
        let host = b8(self.host.as_bytes());
        let sig = self.key.sign(&[tag::PK_LOGIN, &host, &body].concat());
        body.extend(sig.to_bytes());
        body
    }

    /// As [`Browser::ask`], for what is the account's of whoever is
    /// logged in here.
    fn mine(&self, s: &mut Service, verb: &str, tag: &[u8], before: &[u8], now: u64) -> Answer {
        self.ask(s, verb, tag, &[before, &[0; 16]].concat(), now)
    }

    fn ask(&self, s: &mut Service, verb: &str, tag: &[u8], before: &[u8], now: u64) -> Answer {
        let body = self.signed(s, tag, before, &[], now);
        s.reply(verb, &body, now, None)
    }

    fn add(&self, s: &mut Service, device: &Device, now: u64) -> Answer {
        self.mine(s, "pk-add", tag::PK_ADD, &device.public(), now)
    }

    fn list(&self, s: &mut Service, now: u64) -> Answer {
        self.mine(s, "pk-list", tag::PK_LIST, &[], now)
    }

    fn remove(&self, s: &mut Service, what: u8, id: &[u8], now: u64) -> Answer {
        let before = [&[what], id].concat();
        self.mine(s, "pk-remove", tag::PK_REMOVE, &before, now)
    }

    fn cert(&self, s: &mut Service, now: u64) -> Option<Vec<u8>> {
        let a = self.ask(s, "webb-cert", tag::WEBB_CERT, &[], now);
        (a.status == 200 && a.body[1] == 1).then(|| a.body[2..].to_vec())
    }

    fn who(&self, s: &mut Service, now: u64) -> Option<Cert> {
        let cert = self.cert(s, now)?;
        Some(Cert::parse(&cert).unwrap().0)
    }

    fn assertion(&self, cert: &[u8], origin: &str, challenge: &[u8]) -> Vec<u8> {
        crate::assertion(&self.key.to_bytes(), cert, origin, challenge).unwrap()
    }

    fn code(&self, s: &mut Service, now: u64) -> [u8; CODE_LEN] {
        let a = self.ask(s, "webb-begin", tag::WEBB_BEGIN, &[], now);
        assert_eq!(a.status, 200, "{}", said(&a));
        a.body[1..].try_into().unwrap()
    }

    /// A pass for `site` and `code`, from the service this browser is open at.
    fn pass(&self, s: &mut Service, site: &str, code: &[u8], now: u64) -> Answer {
        let cert = self.cert(s, now).expect("open");
        let n = nonce(s, now);
        let assertion = self.assertion(&cert, &format!("vy://{}", self.host), &n);
        let body = [&[VERSION][..], &b8(site.as_bytes()), code, &n, &assertion].concat();
        s.reply("pass", &body, now, None)
    }

    fn pass_in(&self, s: &mut Service, pass: &[u8], now: u64) -> Answer {
        let body = [&[VERSION][..], &self.public(), &b16(pass)].concat();
        s.reply("pass-in", &body, now, None)
    }
}

/// An account `name` with `device`, open in `browser`.
fn made(s: &mut Service, name: &str, browser: &Browser, device: &Device) -> Uid {
    let a = browser.name(s, name, NOW, None);
    assert_eq!(a.status, 200, "{}", said(&a));
    let uid: Uid = a.body[1..].try_into().unwrap();
    let a = browser.register(s, name, device, NOW);
    assert_eq!(a.status, 200, "{}", said(&a));
    uid
}

#[test]
fn spec_7_2_11_an_account_with_a_passkey_and_no_password() {
    let s = &mut home();
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"ada-1"));
    let uid = made(s, "ada", &b, &d);
    // It is open at once, and who it says is the account the passkey was made for.
    let who = b.who(s, NOW).unwrap();
    assert_eq!((who.uid, who.name.as_str()), (uid, "ada"));
    assert_eq!(
        (who.level, who.issuer.as_str()),
        (level::PASSKEY, "webb.id.example")
    );
    // Another browser of the person's: the passkey alone opens it.
    let phone = Browser::at(HOST, 2);
    assert!(phone.who(s, NOW).is_none());
    assert_eq!(phone.login(s, &d, NOW).status, 200);
    assert_eq!(phone.who(s, NOW).unwrap().uid, uid);
    // To whoever asks, the name looks like one with a password, and no
    // password opens it.
    let ask = [&[VERSION][..], &b8(b"ada")].concat();
    assert_eq!(
        s.reply("params", &ask, NOW, None).body.len(),
        1 + Kdf::LEN + 16
    );
    struct T<'a>(&'a mut Service);
    impl client::Transport for T<'_> {
        fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
            let a = self.0.reply(verb, body, NOW, None);
            Ok((a.status, a.body))
        }
        fn key_file(&mut self) -> Result<String, String> {
            Ok(self.0.key_file())
        }
    }
    let said = client::login(&mut T(s), HOST, "ada", "en lång fras om älgar", NOW / 1000);
    assert_eq!(said.unwrap_err(), client::Failure::Wrong);
}

#[test]
fn spec_7_2_11_a_name_is_held_for_the_browser_that_asked() {
    let s = &mut home();
    let (a, b, d) = (
        Browser::at(HOST, 1),
        Browser::at(HOST, 2),
        Device::new(b"d"),
    );
    assert_eq!(a.name(s, "ada", NOW, None).status, 200);
    assert_eq!(b.name(s, "ada", NOW, None).status, 409);
    // Nobody makes the account a name is held for but the browser it is held for.
    assert_eq!(b.register(s, "ada", &d, NOW).status, 410);
    // One that asks for another name lets go of the first.
    assert_eq!(a.name(s, "eva", NOW, None).status, 200);
    assert_eq!(b.name(s, "ada", NOW, None).status, 200);
    // And none is held for ever.
    assert_eq!(b.register(s, "ada", &d, NOW + NAME_MS).status, 410);
    assert_eq!(a.name(s, "ada", NOW + NAME_MS, None).status, 200);
    for bad in ["ad", "Ada", "admin", "vy", "1ada", "a-b"] {
        assert_eq!(a.name(s, bad, NOW, None).status, 400, "{bad}");
    }
    // One address does not hold every name.
    let from = Some("192.0.2.7".parse().unwrap());
    let now = NOW + 2 * NAME_MS;
    for i in 0..NAMES_PER_ADDRESS as u8 + 1 {
        let held = Browser::at(HOST, 60 + i).name(s, &format!("namn{i}"), now, from);
        let most = usize::from(i) < NAMES_PER_ADDRESS;
        assert_eq!(held.status, if most { 200 } else { 429 }, "{i}");
    }
}

#[test]
fn spec_7_2_11_nothing_but_the_persons_own_answer_opens_the_account() {
    let s = &mut home();
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"ada-1"));
    made(s, "ada", &b, &d);
    let thief = Browser::at(HOST, 9);
    // Another device that says it is this one.
    assert_eq!(thief.login(s, &Device::new(b"ada-1"), NOW).status, 403);
    // The device's own key, for another site, another page, another
    // purpose, inside another's page, without the person or without
    // knowing who it is.
    let mut own = d;
    type Change = fn(&mut Device);
    let changes: [(&str, Change); 9] = [
        ("another site's passkey", |d| {
            d.site = "vyber.example".into()
        }),
        ("a page that looks like it", |d| {
            d.origin = "https://id-example.test".into()
        }),
        ("without TLS", |d| d.origin = format!("http://{HOST}")),
        ("another port", |d| {
            d.origin = format!("https://{HOST}:8443")
        }),
        ("a name that goes on", |d| {
            d.origin = format!("https://{HOST}.evil.test")
        }),
        ("a new passkey's answer", |d| d.kind = "webauthn.create"),
        ("in another's page", |d| d.after = r#","crossOrigin":true}"#),
        ("nobody there", |d| d.flags = 0b100),
        ("not known who", |d| d.flags = 0b001),
    ];
    for (what, change) in changes {
        let before = (
            own.site.clone(),
            own.origin.clone(),
            own.kind,
            own.flags,
            own.after,
        );
        change(&mut own);
        assert_eq!(thief.login(s, &own, NOW).status, 403, "{what}");
        (own.site, own.origin, own.kind, own.flags, own.after) = before;
    }
    assert!(thief.who(s, NOW).is_none());
    // An answer the person gave for their own browser opens no other: the
    // browser's key is in what was signed. And it is good once.
    let phone = Browser::at(HOST, 2);
    let n = nonce(s, NOW);
    let answer = own.answer(&[&n[..], &phone.public()].concat());
    let theirs = thief.brings(&[0; 16], &answer, &n);
    assert_eq!(s.reply("pk-login", &theirs, NOW, None).status, 403);
    let n = nonce(s, NOW);
    let answer = own.answer(&[&n[..], &phone.public()].concat());
    let right = phone.brings(&[0; 16], &answer, &n);
    assert_eq!(s.reply("pk-login", &right, NOW, None).status, 200);
    assert_eq!(s.reply("pk-login", &right, NOW, None).status, 403, "twice");
    // Not every byte of it can be changed, wherever.
    let n = nonce(s, NOW);
    let answer = own.answer(&[&n[..], &phone.public()].concat());
    let right = phone.brings(&[0; 16], &answer, &n);
    // Signed by the browser as it is: what is tried is the passkey's answer.
    let end = right.len() - 64;
    for at in (49..end).step_by(7) {
        let mut wrong = right[..end].to_vec();
        wrong[at] ^= 1;
        let own = [tag::PK_LOGIN, &b8(HOST.as_bytes()), &wrong].concat();
        wrong.extend(phone.key.sign(&own).to_bytes());
        let a = s.reply(
            "pk-login",
            &wrong,
            NOW,
            Some([10, 0, (at >> 8) as u8, at as u8].into()),
        );
        assert!(a.status == 403 || a.status == 400, "{at}: {}", said(&a));
    }
}

#[test]
fn spec_7_2_11_a_device_that_counts_is_held_to_it() {
    let s = &mut home();
    let (b, mut d) = (Browser::at(HOST, 1), Device::new(b"ada-1"));
    made(s, "ada", &b, &d);
    for (count, status) in [(5, 200), (5, 403), (4, 403), (0, 403), (6, 200)] {
        d.count = count;
        assert_eq!(b.login(s, &d, NOW).status, status, "{count}");
    }
}

#[test]
fn spec_7_2_11_what_could_lock_the_person_out_asks_for_the_passkey_again() {
    let s = &mut home();
    let (b, d, more) = (Browser::at(HOST, 1), Device::new(b"1"), Device::new(b"2"));
    made(s, "ada", &b, &d);
    let later = NOW + FRESH_S * 1000;
    // Hours after, whoever sits at the open browser can look, and close
    // others, and no more.
    assert_eq!(b.list(s, later).status, 200);
    assert_eq!(b.add(s, &more, later).status, 401);
    let first: [u8; 8] = Sha256::digest(b"1")[..8].try_into().unwrap();
    assert_eq!(b.remove(s, 0, &first, later).status, 401);
    let gone = b.mine(s, "pk-delete", tag::PK_DELETE, &[], later);
    assert_eq!(gone.status, 401);
    // With the passkey again it is as at first, in the same browser and
    // under the same pairing.
    assert_eq!(b.login(s, &d, later).status, 200);
    assert_eq!(s.webb_paired(), 1);
    assert_eq!(b.add(s, &more, later).status, 200);
    assert_eq!(b.add(s, &more, later).status, 409, "the same twice");
    // The first can go now, and the second is then the only way in.
    assert_eq!(b.remove(s, 0, &first, later).status, 200);
    let second: [u8; 8] = Sha256::digest(b"2")[..8].try_into().unwrap();
    assert_eq!(b.remove(s, 0, &second, later).status, 409);
    assert_eq!(b.login(s, &d, later).status, 403, "a removed passkey");
    assert_eq!(b.login(s, &more, later).status, 200);
    // No more than ten.
    for i in 1..PASSKEYS as u8 {
        assert_eq!(b.add(s, &Device::new(&[100, i]), later).status, 200);
    }
    assert_eq!(b.add(s, &Device::new(b"for much"), later).status, 409);
}

#[test]
fn spec_7_2_11_the_person_sees_and_ends_what_is_open() {
    let s = &mut home();
    let d = Device::new(b"1");
    let browsers: Vec<Browser> = (1..=PAIRINGS as u8 + 1)
        .map(|i| Browser::at(HOST, i))
        .collect();
    made(s, "ada", &browsers[0], &d);
    for (i, b) in browsers.iter().enumerate().skip(1) {
        assert_eq!(b.login(s, &d, NOW + 1000 * i as u64).status, 200);
    }
    // The sixth is let in, and the one opened first is out.
    let now = NOW + 60_000;
    assert_eq!(s.webb_paired(), PAIRINGS);
    assert!(browsers[0].who(s, now).is_none());
    let last = browsers.last().unwrap();
    let a = last.list(s, now);
    assert_eq!(a.status, 200, "{}", said(&a));
    assert_eq!(
        a.body[1..4],
        [level::PASSKEY, 1, 1],
        "fresh, with one passkey"
    );
    // Its short id, its time and its whole id (three bytes and their number).
    let of_passkey = 16 + 2 + usize::from(a.body[4 + 16]);
    let open = &a.body[4 + of_passkey..];
    assert_eq!(usize::from(open[0]), PAIRINGS);
    let rows: Vec<&[u8]> = open[1..].chunks(25).collect();
    assert_eq!(rows.iter().filter(|r| r[24] == 1).count(), 1, "this one");
    // One of them out, and then every other.
    let other = rows.iter().find(|r| r[24] == 0).unwrap();
    assert_eq!(last.remove(s, 1, &other[..8], now).status, 200);
    assert_eq!(s.webb_paired(), PAIRINGS - 1);
    assert_eq!(last.remove(s, 2, &[0; 8], now).status, 200);
    assert_eq!(s.webb_paired(), 1);
    assert!(last.who(s, now).is_some());
    // Nobody ends another account's.
    let (eva, e) = (Browser::at(HOST, 77), Device::new(b"eva"));
    made(s, "eva", &eva, &e);
    let mine = last.list(s, now).body[4 + of_passkey + 1..][..8].to_vec();
    assert_eq!(eva.remove(s, 1, &mine, now).status, 200);
    assert!(last.who(s, now).is_some());
    // The account removed: nothing opens it, and nobody else gets the name.
    let gone = last.mine(s, "pk-delete", tag::PK_DELETE, &[], now);
    assert_eq!((gone.status, gone.body.len()), (200, 17));
    assert!(last.who(s, now).is_none());
    assert_eq!(last.login(s, &d, now).status, 403);
    assert_eq!(last.name(s, "ada", now, None).status, 409);
    assert!(eva.who(s, now).is_some());
}

/// The service as a client reaches it, at a time.
struct T<'a>(&'a mut Service, u64);
impl client::Transport for T<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let a = self.0.reply(verb, body, self.1, None);
        Ok((a.status, a.body))
    }
    fn key_file(&mut self) -> Result<String, String> {
        Ok(self.0.key_file())
    }
}

/// SPEC-7.2.14: an account made in a browser is taken into the program
/// VyberWeb with a code from a browser that was opened moments ago: the same
/// account, with a password, and its passkeys as they were.
#[test]
fn spec_7_2_14_the_program_takes_an_account_with_a_code() {
    let s = &mut home();
    let word = "en lång fras om älgar";
    let take = |s: &mut Service, name: &str, now: u64| {
        client::register(&mut T(s, now), HOST, name, word, now / 1000)
    };
    let (b, d) = (Browser::at(HOST, 31), Device::new(b"31"));
    made(s, "ada", &b, &d);
    let uid = b.who(s, NOW).unwrap().uid;
    let code = |s: &mut Service, now: u64| {
        let a = b.mine(s, "pk-code", tag::PK_CODE, &[], now);
        assert_eq!(a.status, 200, "{}", said(&a));
        String::from_utf8(a.body[1..].to_vec()).unwrap()
    };
    // Not without the code, nor with another, nor for another's name.
    assert_eq!(take(s, "ada", NOW).unwrap_err(), client::Failure::Taken);
    let c = code(s, NOW);
    for bad in ["ada+AAAAAAAA", "ada+", "ada+AAAA", "eva+AAAAAAAA"] {
        assert_eq!(take(s, bad, NOW).unwrap_err(), client::Failure::Code);
    }
    assert_eq!(
        take(s, &format!("eva+{c}"), NOW).unwrap_err(),
        client::Failure::Code
    );
    // As a person writes it.
    let written = format!("ada+{} {}", c[..4].to_lowercase(), &c[4..]);
    let ada = take(s, &written, NOW).unwrap();
    assert_eq!((ada.who().uid, ada.who().name.as_str()), (uid, "ada"));
    // Once.
    assert_eq!(take(s, &written, NOW).unwrap_err(), client::Failure::Code);
    // Opened with either from now on, and still the same browser's.
    let in_program = client::login(&mut T(s, NOW), HOST, "ada", word, NOW / 1000).unwrap();
    assert_eq!(in_program.who().uid, uid);
    assert_eq!(b.login(s, &d, NOW).status, 200);
    assert_eq!(b.who(s, NOW).unwrap().uid, uid);

    // The password is forgotten, or somebody else has it or the identity's
    // file: a new code, a new password and a new identity, after a login
    // with a passkey that has been the account's for a day. Whoever had the
    // old ones is nobody, in the program and in another browser, and the
    // browser the code was shown in is where it was.
    let ask = |s: &mut Service, b: &Browser, now: u64| {
        let a = b.mine(s, "pk-code", tag::PK_CODE, &[], now);
        (a.status, String::from_utf8_lossy(&a.body[1..]).to_string())
    };
    let day = 24 * 3600 * 1000;
    // The one the account was made with is as old as the account; one that
    // came after it waits.
    assert_eq!(b.login(s, &d, NOW + 1_000).status, 200);
    assert_eq!(ask(s, &b, NOW + 1_000).0, 200);
    let second = Device::new(b"31-2");
    assert_eq!(b.add(s, &second, NOW + 1_000).status, 200);
    assert_eq!(b.login(s, &second, NOW + day).status, 200);
    assert_eq!(ask(s, &b, NOW + day).0, 425, "a new passkey");
    assert_eq!(b.login(s, &second, NOW + day + 1_000).status, 200);
    assert_eq!(ask(s, &b, NOW + day + 1_000).0, 200);
    let later = NOW + day;
    let other = Browser::at(HOST, 33);
    for browser in [&other, &b] {
        assert_eq!(browser.login(s, &d, later).status, 200);
    }
    let (status, c) = ask(s, &b, later);
    assert_eq!(status, 200, "{c}");
    let another = "en annan fras om björnar";
    let name = format!("ada+{c}");
    let new = client::register(&mut T(s, later), HOST, &name, another, later / 1000).unwrap();
    assert_eq!(new.who().uid, uid);
    let mut old = ada;
    let gone = client::renew(&mut T(s, later), &mut old, later / 1000);
    assert!(gone.is_err(), "the old identity was renewed");
    let check = |s: &mut Service, who: &client::Identity| {
        let n = client::challenge(&mut T(s, later)).unwrap();
        let a = who.assert(&format!("vy://{HOST}"), &n).unwrap();
        client::check(&mut T(s, later), &n, &a)
    };
    assert!(check(s, &old).is_err(), "the old identity is somebody");
    assert_eq!(check(s, &new).unwrap().1, uid);
    let enter = |s: &mut Service, word: &str| {
        client::login(&mut T(s, later), HOST, "ada", word, later / 1000)
    };
    assert_eq!(enter(s, word).unwrap_err(), client::Failure::Wrong);
    assert!(enter(s, another).is_ok());
    assert_eq!(b.who(s, later).unwrap().uid, uid);
    assert!(other.who(s, later).is_none(), "another browser is still in");
}

/// Granskning 0207, fynd 1 to 3: whoever got a browser paired with a code
/// does not get the account with it, with a passkey of their own or
/// without; a code goes with the browser it was shown in and with the old
/// password; and nobody ends one by trying.
#[test]
fn review_0207_a_paired_browser_does_not_take_the_account() {
    let s = &mut home();
    let word = "en lång fras om älgar";
    let mut ada = client::register(&mut T(s, NOW), HOST, "ada", word, NOW / 1000).unwrap();
    let uid = ada.who().uid;
    let thief = Browser::at(HOST, 71);
    let pair = |s: &mut Service, ada: &client::Identity, now: u64| {
        let code = thief.code(s, now);
        let n = nonce(s, now);
        let yes = ada.assert(&format!("vy://{HOST}"), &n).unwrap();
        let body = [&[VERSION][..], &code, &n, &yes].concat();
        assert_eq!(s.reply("webb-approve", &body, now, None).status, 200);
    };
    let ask = |s: &mut Service, b: &Browser, now: u64| {
        let a = b.mine(s, "pk-code", tag::PK_CODE, &[], now);
        (a.status, String::from_utf8_lossy(&a.body[1..]).to_string())
    };
    let soon = NOW + 5_000;
    pair(s, &ada, soon);
    assert_eq!(ask(s, &thief, soon).0, 425, "paired with a code");
    // With a passkey it adds, and logs in with.
    let theirs = Device::new(b"71");
    assert_eq!(thief.add(s, &theirs, soon).status, 200);
    assert_eq!(thief.login(s, &theirs, soon).status, 200);
    assert_eq!(ask(s, &thief, soon).0, 425, "a passkey of a moment ago");
    let gone = thief.mine(s, "pk-delete", tag::PK_DELETE, &[], soon);
    assert_eq!(gone.status, 425, "nor is the account its to remove");
    // The person sees it and changes the password: all of it is out.
    client::change_password(&mut T(s, NOW), &ada, "en annan fras om björnar").unwrap();
    assert_eq!(thief.login(s, &theirs, soon).status, 403);

    // A passkey of the person's own, two days old, and a code.
    let (b, d) = (Browser::at(HOST, 72), Device::new(b"72"));
    let begun = NOW + 200_000;
    let code = b.code(s, begun);
    let n = nonce(s, begun);
    let yes = ada.assert(&format!("vy://{HOST}"), &n).unwrap();
    let body = [&[VERSION][..], &code, &n, &yes].concat();
    assert_eq!(s.reply("webb-approve", &body, begun, None).status, 200);
    assert_eq!(b.add(s, &d, begun).status, 200);
    let now = begun + 48 * 3600 * 1000;
    client::renew(&mut T(s, now), &mut ada, now / 1000).unwrap();
    let take = |s: &mut Service, c: &str, now: u64| {
        let name = format!("ada+{c}");
        client::register(
            &mut T(s, now),
            HOST,
            &name,
            "en tredje fras om rävar",
            now / 1000,
        )
    };
    // One that is paired with a code after that login is by the code again.
    assert_eq!(thief.login(s, &d, now).status, 200);
    let a = thief.ask(s, "webb-end", tag::WEBB_END, &[], now);
    assert_eq!(a.status, 200, "{}", said(&a));
    pair(s, &ada, now);
    assert_eq!(ask(s, &thief, now).0, 401);
    // The browser is logged out; the password is changed.
    assert_eq!(b.login(s, &d, now).status, 200);
    let (status, c) = ask(s, &b, now);
    assert_eq!(status, 200, "{c}");
    let a = b.ask(s, "webb-end", tag::WEBB_END, &[], now);
    assert_eq!(a.status, 200, "{}", said(&a));
    assert_eq!(take(s, &c, now).unwrap_err(), client::Failure::Code);
    assert_eq!(b.login(s, &d, now).status, 200);
    let (_, c) = ask(s, &b, now);
    client::change_password(&mut T(s, now), &ada, "en fjärde fras om möss").unwrap();
    assert_eq!(take(s, &c, now).unwrap_err(), client::Failure::Code);

    // Wrong ones cost whoever tries, and nobody else.
    let (b, d) = (Browser::at(HOST, 73), Device::new(b"73"));
    let eva = made(s, "eva", &b, &d);
    let (_, c) = ask(s, &b, NOW);
    struct From<'a>(&'a mut Service, u8);
    impl client::Transport for From<'_> {
        fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
            let from = Some(IpAddr::from([10, 9, 0, self.1]));
            let a = self.0.reply(verb, body, NOW, from);
            Ok((a.status, a.body))
        }
        fn key_file(&mut self) -> Result<String, String> {
            Ok(self.0.key_file())
        }
    }
    let try_from = |s: &mut Service, from: u8, c: &str| {
        let name = format!("eva+{c}");
        client::register(&mut From(s, from), HOST, &name, word, NOW / 1000)
    };
    for _ in 0..10 {
        let no = try_from(s, 1, "AAAAAAAA").unwrap_err();
        assert_eq!(no, client::Failure::Code);
    }
    assert_eq!(try_from(s, 1, &c).unwrap_err(), client::Failure::Wait);
    assert_eq!(try_from(s, 2, &c).unwrap().who().uid, eva);
    assert_ne!(eva, uid);
}

/// SPEC-7.2.14: a code holds for ten minutes, for a browser opened within
/// ten, and for an account there is.
#[test]
fn spec_7_2_14_a_code_is_over_after_ten_minutes_and_with_the_account() {
    let s = &mut home();
    let word = "en lång fras om älgar";
    let take = |s: &mut Service, name: &str, now: u64| {
        client::register(&mut T(s, now), HOST, name, word, now / 1000)
    };
    let (b, d) = (Browser::at(HOST, 32), Device::new(b"32"));
    made(s, "eva", &b, &d);
    let ask = |s: &mut Service, now: u64| b.mine(s, "pk-code", tag::PK_CODE, &[], now);
    let a = ask(s, NOW);
    let c = String::from_utf8(a.body[1..].to_vec()).unwrap();
    let late = NOW + 10 * 60 * 1000;
    assert!(take(s, &format!("eva+{c}"), late).is_err(), "too late");
    assert_eq!(ask(s, late).status, 401);
    // A removed account is nobody's to take.
    assert_eq!(b.login(s, &d, late).status, 200);
    let a = ask(s, late);
    let c = String::from_utf8(a.body[1..].to_vec()).unwrap();
    let gone = b.mine(s, "pk-delete", tag::PK_DELETE, &[], late);
    assert_eq!(gone.status, 200);
    assert!(take(s, &format!("eva+{c}"), late).is_err(), "removed");
}

#[test]
fn spec_7_2_11_a_new_password_ends_every_passkey() {
    let s = &mut home();
    let word = "en lång fras om älgar";
    let ada = client::register(&mut T(s, NOW), HOST, "ada", word, NOW / 1000).unwrap();
    // A browser approved in VyberWeb, which then gets a passkey.
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"1"));
    let code = b.code(s, NOW);
    let n = nonce(s, NOW);
    let mine = ada.assert(&format!("vy://{HOST}"), &n).unwrap();
    let body = [&[VERSION][..], &code, &n, &mine].concat();
    assert_eq!(s.reply("webb-approve", &body, NOW, None).status, 200);
    assert_eq!(b.add(s, &d, NOW).status, 200);
    assert_eq!(b.login(s, &d, NOW).status, 200);
    assert_eq!(b.who(s, NOW).unwrap().uid, ada.who().uid);
    // The last passkey of an account with a password can go.
    let one: [u8; 8] = Sha256::digest(b"1")[..8].try_into().unwrap();
    assert_eq!(b.remove(s, 0, &one, NOW).status, 200);
    assert_eq!(b.add(s, &d, NOW).status, 200);
    client::change_password(&mut T(s, NOW), &ada, "en annan fras om björnar").unwrap();
    assert!(b.who(s, NOW).is_none());
    assert_eq!(b.login(s, &d, NOW).status, 403);
}

#[test]
fn spec_7_2_12_the_same_person_on_another_site() {
    let s = &mut home();
    let g = &mut site(SITE, s);
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"1"));
    let uid = made(s, "ada", &b, &d);
    let there = Browser::at(SITE, 2);
    let code = there.code(g, NOW);
    let pass = b.pass(s, SITE, &code, NOW);
    assert_eq!(pass.status, 200, "{}", said(&pass));
    let a = there.pass_in(g, &pass.body[1..], NOW + 1000);
    assert_eq!(a.status, 200, "{}", said(&a));
    // Who it is there: the name, and the number that site has for them.
    let who = there.who(g, NOW + 1000).unwrap();
    assert_eq!((who.uid, who.name.as_str()), (guest_uid(HOST, &uid), "ada"));
    assert_eq!(who.issuer, format!("webb.{SITE}"));
    // Twice is once too many: the code went with it.
    assert_eq!(there.pass_in(g, &pass.body[1..], NOW + 1000).status, 410);
}

#[test]
fn spec_7_2_12_a_pass_is_worth_nothing_to_anybody_else() {
    let s = &mut home();
    let g = &mut site(SITE, s);
    let evil = &mut site("evil.example", s);
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"1"));
    made(s, "ada", &b, &d);
    let there = Browser::at(SITE, 2);
    let code = there.code(g, NOW);
    let pass = b.pass(s, SITE, &code, NOW).body[1..].to_vec();
    // Somebody else's browser with the pass, with a code of its own or the
    // person's: the code is the key's it was given to.
    let thief = Browser::at(SITE, 3);
    assert_eq!(thief.pass_in(g, &pass, NOW).status, 410);
    thief.code(g, NOW);
    assert_eq!(thief.pass_in(g, &pass, NOW).status, 410);
    // A site that got a pass from the person takes it to another: it has
    // begun there itself, and has the person's pass made for its own code.
    let begun = Browser::at(SITE, 4);
    let theirs = begun.code(g, NOW);
    let for_evil = b.pass(s, "evil.example", &theirs, NOW).body[1..].to_vec();
    assert_eq!(begun.pass_in(g, &for_evil, NOW).status, 403);
    // And the pass for the one site is no good at the other.
    let at_evil = Browser::at("evil.example", 5);
    at_evil.code(evil, NOW);
    assert_eq!(at_evil.pass_in(evil, &pass, NOW).status, 403);
    // Not after its time, not changed, and not by another service.
    let late = NOW + PASS_S * 1000;
    assert_eq!(there.pass_in(g, &pass, late).status, 403);
    for at in 0..pass.len() {
        let mut wrong = pass.clone();
        wrong[at] ^= 1;
        let from = Some([10, 1, (at >> 8) as u8, at as u8].into());
        let body = [&[VERSION][..], &there.public(), &b16(&wrong)].concat();
        assert_eq!(g.reply("pass-in", &body, NOW, from).status, 403, "{at}");
    }
    let mut false_home = Service::in_memory(HOST, &[8; 32], limits(), counting(3));
    false_home.set_webb_issuer(&[44; 32]).unwrap();
    made(&mut false_home, "ada", &b, &d);
    let forged = b.pass(&mut false_home, SITE, &code, NOW).body[1..].to_vec();
    assert_eq!(there.pass_in(g, &forged, NOW).status, 403);
    // The service that gives passes takes none, and gives none to itself.
    assert_eq!(b.pass_in(s, &pass, NOW).status, 404);
    for no in [HOST, "Spel.example", "spel.example/x", ""] {
        assert_eq!(b.pass(s, no, &code, NOW).status, 400, "{no}");
    }
    // After all that it still opens the browser it is for.
    assert_eq!(there.pass_in(g, &pass, NOW).status, 200);
}

#[test]
fn spec_7_2_12_a_pass_is_no_certificate_and_a_certificate_no_pass() {
    let s = &mut home();
    let g = &mut site(SITE, s);
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"1"));
    made(s, "ada", &b, &d);
    let there = Browser::at(SITE, 2);
    let code = there.code(g, NOW);
    let pass = b.pass(s, SITE, &code, NOW).body[1..].to_vec();
    let cert = b.cert(s, NOW).unwrap();
    assert_eq!(there.pass_in(g, &cert, NOW).status, 403);
    let issuers = [Issuer {
        host: HOST,
        key: s.public_key(),
    }];
    let as_cert = b.assertion(&pass, "vy://spel.example", b"q");
    let origin = "vy://spel.example";
    assert!(verify_assertion(&as_cert, origin, b"q", NOW / 1000, &issuers).is_err());
    // What the browser is open with at home is nothing at the other site:
    // its certificate is by an issuer no other server knows.
    let n = nonce(g, NOW);
    let mine = b.assertion(&cert, "vy://spel.example", &n);
    let body = [&[VERSION][..], &n, &mine].concat();
    assert_eq!(g.reply("check", &body, NOW, None).status, 403);
    // And the browser's own assertion there is nothing at home, so a site
    // cannot be the person where they came from.
    assert_eq!(there.pass_in(g, &pass, NOW).status, 200);
    let theirs = there.cert(g, NOW).unwrap();
    let n = nonce(s, NOW);
    let back = there.assertion(&theirs, &format!("vy://{HOST}"), &n);
    let body = [&[VERSION][..], &n, &back].concat();
    assert_eq!(s.reply("check", &body, NOW, None).status, 403);
    let body = [&[VERSION][..], &b8(SITE.as_bytes()), &code, &n, &back].concat();
    assert_eq!(s.reply("pass", &body, NOW, None).status, 403);
}

#[test]
fn spec_7_2_12_a_site_without_accounts_makes_none() {
    let s = &home();
    let g = &mut site(SITE, s);
    let (b, d) = (Browser::at(SITE, 1), Device::new(b"1"));
    assert_eq!(b.name(g, "ada", NOW, None).status, 403);
    assert_eq!(b.register(g, "ada", &d, NOW).status, 403);
    assert_eq!(b.login(g, &d, NOW).status, 403);
    assert_eq!(b.list(g, NOW).status, 403);
}

#[test]
fn passkeys_are_kept_and_an_older_directory_opens() {
    let dir = std::env::temp_dir().join(format!("vy-id-passkey-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let open = |start| {
        let mut s = Service::open(&dir, HOST, limits(), counting(start)).unwrap();
        s.0.set_webb_issuer(&[44; 32]).unwrap();
        s
    };
    let (b, d) = (Browser::at(HOST, 1), Device::new(b"1"));
    let (mut s, bad) = open(1);
    assert_eq!(bad, 0);
    let uid = made(&mut s, "ada", &b, &d);
    drop(s);
    let kept = std::fs::read_to_string(dir.join(PASSKEY_FILE)).unwrap();
    std::fs::write(dir.join(PASSKEY_FILE), format!("{kept}not a passkey\n")).unwrap();
    let (mut s, bad) = open(99);
    assert_eq!(bad, 1, "the line that is none");
    let now = NOW + 600_000;
    s.reply("nonce", &[VERSION], now, None);
    assert_eq!(b.who(&mut s, now).unwrap().uid, uid);
    assert_eq!(Browser::at(HOST, 2).login(&mut s, &d, now).status, 200);
    drop(s);
    std::fs::remove_file(dir.join(PASSKEY_FILE)).unwrap();
    let (mut s, bad) = open(5);
    assert_eq!(bad, 0);
    s.reply("nonce", &[VERSION], now, None);
    assert_eq!(b.login(&mut s, &d, now).status, 403);
    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bodies_are_held_to_their_size() {
    let s = &mut home();
    for verb in ["pk-login", "pk-register", "pass", "pass-in", "nonce"] {
        let body = vec![VERSION; max_body(verb) + 1];
        assert_eq!(s.reply(verb, &body, NOW, None).status, 413, "{verb}");
    }
    for verb in [
        "pk-name",
        "pk-register",
        "pk-login",
        "pk-add",
        "pk-list",
        "pk-remove",
        "pk-delete",
        "pass",
        "pass-in",
    ] {
        for n in [1usize, 2, 40, 200] {
            let mut body = vec![0xff; n];
            body[0] = VERSION;
            let from = Some([10, 2, 0, n as u8].into());
            let a = s.reply(verb, &body, NOW, from);
            assert!((400..500).contains(&a.status), "{verb} {n}: {}", said(&a));
        }
    }
}

/// Granskning 0206, fynd 2 and 9: a login that is to be one account's is
/// not another's passkey's, a request for one account does nothing with
/// another's, and nobody logs in a browser but itself.
#[test]
fn review_0206_a_page_of_one_account_is_not_another_s() {
    let s = &mut home();
    let (b, d) = (Browser::at(HOST, 61), Device::new(b"61"));
    let (bo, bos) = (Browser::at(HOST, 62), Device::new(b"62"));
    let ada = made(s, "ada", &b, &d);
    let bo_ek = made(s, "bo_ek", &bo, &bos);
    // Ada's page asks for her passkey again and is answered with Bo's.
    let body = b.login_as(s, &bos, &ada, NOW);
    let a = s.reply("pk-login", &body, NOW, None);
    assert_eq!(a.status, 409, "{}", said(&a));
    assert_eq!(b.who(s, NOW).unwrap().uid, ada, "still Ada's");
    let body = b.login_as(s, &d, &ada, NOW);
    assert_eq!(s.reply("pk-login", &body, NOW, None).status, 200);
    // Somebody logged in there in another tab.
    assert_eq!(b.login(s, &bos, NOW).status, 200);
    for (verb, tag, before) in [
        ("pk-delete", tag::PK_DELETE, vec![]),
        ("pk-list", tag::PK_LIST, vec![]),
        ("pk-remove", tag::PK_REMOVE, vec![0; 9]),
        ("pk-add", tag::PK_ADD, Device::new(b"63").public()),
    ] {
        let a = b.ask(s, verb, tag, &[&before[..], &ada].concat(), NOW);
        assert_eq!(a.status, 412, "{verb}: {}", said(&a));
    }
    let a = b.ask(s, "pk-delete", tag::PK_DELETE, &bo_ek, NOW);
    assert_eq!((a.status, &a.body[1..17]), (200, &bo_ek[..]));

    // A login another key has signed, and one with no signature.
    let mut body = b.login_as(s, &d, &ada, NOW);
    let end = body.len() - 64;
    let forged = bo
        .key
        .sign(&[tag::PK_LOGIN, &b8(HOST.as_bytes()), &body[..end]].concat());
    body[end..].copy_from_slice(&forged.to_bytes());
    assert_eq!(s.reply("pk-login", &body, NOW, None).status, 403);
    assert_eq!(s.reply("pk-login", &body[..end], NOW, None).status, 400);
}

/// Granskning 0206, fynd 7: an address that has made its accounts for the
/// day is told so before anybody makes a passkey for one more.
#[test]
fn review_0206_an_address_with_its_accounts_is_told_before_the_passkey() {
    let s = &mut home();
    let from = Some(IpAddr::from([10, 1, 2, 3]));
    let most = limits().registers_per_address_day;
    for n in 0..most as u8 {
        let (b, d) = (Browser::at(HOST, 100 + n), Device::new(&[n, 1]));
        let name = format!("namn_{n}");
        assert_eq!(b.name(s, &name, NOW, from).status, 200);
        let (named, device) = (b8(name.as_bytes()), d.public());
        let body = b.signed(s, tag::PK_REGISTER, &named, &device, NOW);
        assert_eq!(s.reply("pk-register", &body, NOW, from).status, 200);
    }
    let b = Browser::at(HOST, 90);
    assert_eq!(b.name(s, "en_till", NOW, from).status, 429);
    let other = Some(IpAddr::from([10, 1, 9, 3]));
    assert_eq!(b.name(s, "en_till", NOW, other).status, 200);
    assert_eq!(b.name(s, "en_till", NOW + 86_400_000, from).status, 200);
}

/// Granskning 0206, fynd 24, and 0207, fynd 9: whoever sits down where the
/// person has just logged in has a minute, and a new passkey puts out no
/// older one; one that is removed takes the browsers it opened with it.
#[test]
fn review_0206_a_new_passkey_puts_out_no_older_one() {
    let s = &mut home();
    let (b, d) = (Browser::at(HOST, 81), Device::new(b"81"));
    let (thief, theirs) = (Browser::at(HOST, 82), Device::new(b"82"));
    made(s, "ada", &b, &d);
    let of = |id: &[u8]| -> [u8; 8] { Sha256::digest(id)[..8].try_into().unwrap() };
    // Two days later the person logs in and leaves the computer.
    let now = NOW + 48 * 3600 * 1000;
    assert_eq!(b.login(s, &d, now).status, 200);
    let after = now + crate::service::FRESH_PASSKEY_S * 1000;
    assert_eq!(b.add(s, &theirs, after).status, 401);
    // Within the minute one is added, and logged in with elsewhere.
    assert_eq!(b.add(s, &theirs, after - 1_000).status, 200);
    let then = after + 1_000;
    assert_eq!(thief.login(s, &theirs, then).status, 200);
    assert_eq!(thief.remove(s, 0, &of(b"81"), then).status, 425);
    let gone = thief.mine(s, "pk-delete", tag::PK_DELETE, &[], then);
    assert_eq!(gone.status, 425);
    // The person removes it, and it is out everywhere.
    assert_eq!(b.login(s, &d, then).status, 200);
    assert!(thief.who(s, then).is_some());
    assert_eq!(b.remove(s, 0, &of(b"82"), then).status, 200);
    assert!(thief.who(s, then).is_none(), "in with a removed passkey");
    assert_eq!(b.who(s, then).unwrap().name, "ada");
    // A new one goes as it came, by itself too.
    assert_eq!(b.add(s, &Device::new(b"83"), then).status, 200);
    let (c, new) = (Browser::at(HOST, 83), Device::new(b"84"));
    assert_eq!(b.add(s, &new, then + 1_000).status, 200);
    assert_eq!(c.login(s, &new, then + 1_000).status, 200);
    assert_eq!(c.remove(s, 0, &of(b"83"), then + 1_000).status, 425);
    assert_eq!(c.remove(s, 0, &of(b"84"), then + 1_000).status, 200);
}

/// Granskning 0207, fynd 10: whoever has the account in VyberWeb puts out
/// every passkey and every browser from there, whatever came first and
/// however old it is; nobody else does.
#[test]
fn review_0207_the_program_puts_out_every_passkey() {
    let s = &mut home();
    let word = "en lång fras om älgar";
    let ada = client::register(&mut T(s, NOW), HOST, "ada", word, NOW / 1000).unwrap();
    let (thief, theirs) = (Browser::at(HOST, 91), Device::new(b"91"));
    let speaks = |s: &mut Service, verb: &str, head: &[u8], now: u64| {
        let n = nonce(s, now);
        let yes = ada.assert(&format!("vy://{HOST}"), &n).unwrap();
        s.reply(verb, &[&[VERSION][..], head, &n, &yes].concat(), now, None)
    };
    let begun = NOW + 5_000;
    let code = thief.code(s, begun);
    assert_eq!(speaks(s, "webb-approve", &code, begun).status, 200);
    assert_eq!(thief.add(s, &theirs, begun).status, 200);
    // Another account's is not touched.
    let (b, d) = (Browser::at(HOST, 92), Device::new(b"92"));
    let eva = made(s, "eva", &b, &d);
    let hour = begun + 3_600_000;
    assert_eq!(thief.login(s, &theirs, hour).status, 200);
    let listed = speaks(s, "webb-list", &[], hour);
    assert_eq!((listed.body[1], *listed.body.last().unwrap()), (1, 1));
    // Not with a browser's certificate, though it is the account's.
    let cert = thief.cert(s, hour).unwrap();
    let n = nonce(s, hour);
    let web = thief.assertion(&cert, &format!("vy://{HOST}"), &n);
    let no = s.reply(
        "webb-passkeys",
        &[&[VERSION][..], &n, &web].concat(),
        hour,
        None,
    );
    assert_eq!(no.status, 403, "{}", said(&no));
    assert_eq!(speaks(s, "webb-passkeys", &[], hour).status, 200);
    assert!(thief.who(s, hour).is_none());
    assert_eq!(thief.login(s, &theirs, hour).status, 403);
    let listed = speaks(s, "webb-list", &[], hour);
    assert_eq!((listed.body[1], *listed.body.last().unwrap()), (0, 0));
    assert_eq!(b.who(s, hour).unwrap().uid, eva);
}

/// Granskning 0207, fynd 11: the time it takes to make a passkey is not
/// the time since the login: whoever may add one when they begin may bring
/// it for five minutes, once, from that browser.
#[test]
fn review_0207_a_passkey_may_take_minutes_to_make() {
    let s = &mut home();
    let (b, d) = (Browser::at(HOST, 93), Device::new(b"93"));
    made(s, "ada", &b, &d);
    let adding = |s: &mut Service, now: u64| {
        let a = b.mine(s, "pk-adding", tag::PK_ADDING, &[], now);
        a.status
    };
    let minute = 60_000;
    assert_eq!(adding(s, NOW + minute), 401, "a minute after the login");
    assert_eq!(adding(s, NOW + minute - 1_000), 200);
    let more = |n: u8| Device::new(&[93, n]);
    assert_eq!(b.add(s, &more(1), NOW + 5 * minute).status, 200);
    assert_eq!(b.add(s, &more(2), NOW + 5 * minute).status, 401, "once");
    let late = NOW + 10 * minute;
    assert_eq!(b.login(s, &d, late).status, 200);
    assert_eq!(adding(s, late), 200);
    assert_eq!(b.add(s, &more(3), late + 5 * minute).status, 401);
}
