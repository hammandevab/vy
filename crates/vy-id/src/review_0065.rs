//! Review 0065 (docs/reviews/0065-vy-id-1.md): what the reviewer tried
//! against Vy-ID step 1. A test that is ignored is red on the branch and
//! names its finding; it asks for the right behaviour, and turns green
//! when the finding is fixed. The others hold, and are the evidence for
//! what the review page says holds.

use crate::client::{self, Failure, Identity, Transport};
use crate::service::{Answer, Limits, Service, ACCOUNTS_FILE, KEY_FILE, NONCE, SEALED};
use crate::{
    assertion, parse_key_file, tag, verify_assertion, verify_cert, Cert, Error, Issuer, Kdf, Uid,
    VERSION,
};
use ed25519_dalek::{Signer, SigningKey};
use std::net::{IpAddr, Ipv6Addr};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const HOST: &str = "id.example";
const ORIGIN: &str = "vy://id.example";
/// A moment: 2026-12-10, in milliseconds since 1970.
const NOW: u64 = 1_796_860_800_000;
const KDF: Kdf = Kdf::LEAST;

/// The limits as they are, but for what a password costs: the least, so
/// that the tests are quick.
fn limits() -> Limits {
    Limits {
        kdf: KDF,
        ..Limits::default()
    }
}
const PASSWORD: &str = "en lång fras om älgar";
const SECOND: &str = "en helt ny lång fras";
const THIRD: &str = "en tredje lång fras";

/// Bytes that are the same each run and never repeat (as in tests.rs).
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

fn service(limits: Limits) -> Service {
    Service::in_memory(HOST, &[7u8; 32], limits, counting(1))
}

/// Limits as they are, but for the one per address and minute: a test
/// that asks many times from one address is about something else.
fn unhurried() -> Limits {
    Limits {
        per_address_minute: u32::MAX,
        ..limits()
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-id-review-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A client's way to a service in the same process (as in tests.rs):
/// every request and every answer is kept.
struct Direct<'a> {
    service: &'a mut Service,
    now: u64,
    from: Option<IpAddr>,
    sent: Vec<(String, Vec<u8>)>,
    answered: Vec<(u16, Vec<u8>)>,
}

impl<'a> Direct<'a> {
    fn new(service: &'a mut Service) -> Direct<'a> {
        Direct::at(service, NOW)
    }

    fn at(service: &'a mut Service, now: u64) -> Direct<'a> {
        Direct {
            service,
            now,
            from: None,
            sent: Vec::new(),
            answered: Vec::new(),
        }
    }
}

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.sent.push((verb.to_string(), body.to_vec()));
        let Answer { status, body } = self.service.reply(verb, body, self.now, self.from);
        self.answered.push((status, body.clone()));
        Ok((status, body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        Ok(self.service.key_file())
    }
}

/// A way to a service that answers what a test tells it to.
struct Lying {
    key_file: String,
    answers: Vec<(u16, Vec<u8>)>,
}

impl Transport for Lying {
    fn post(&mut self, _: &str, _: &[u8]) -> Result<(u16, Vec<u8>), String> {
        if self.answers.is_empty() {
            return Err("no answer".into());
        }
        Ok(self.answers.remove(0))
    }

    fn key_file(&mut self) -> Result<String, String> {
        Ok(self.key_file.clone())
    }
}

fn register(s: &mut Service, name: &str) -> Identity {
    client::register(&mut Direct::new(s), HOST, name, PASSWORD, NOW / 1000).unwrap()
}

fn login_at(s: &mut Service, name: &str, password: &str, now: u64) -> Result<Identity, Failure> {
    client::login(&mut Direct::at(s, now), HOST, name, password, now / 1000)
}

fn issuers(s: &Service) -> [Issuer<'static>; 1] {
    [Issuer {
        host: HOST,
        key: s.public_key(),
    }]
}

/// The identity's key, out of its file: after the magic, the host with
/// its length, and the service's key.
fn seed_of(identity: &Identity) -> [u8; 32] {
    let file = identity.to_bytes();
    let start = 4 + 1 + identity.issuer().len() + 32;
    file[start..start + 32].try_into().unwrap()
}

fn nonce_from(s: &mut Service, now: u64, from: Option<IpAddr>) -> [u8; NONCE] {
    let a = s.reply("nonce", &[VERSION], now, from);
    assert_eq!(a.status, 200, "a nonce");
    // After the nonce comes what a password costs at the service.
    a.body[1..1 + NONCE].try_into().unwrap()
}

/// What `key` signs for a request to the service at [`HOST`].
fn request_signature(key: &SigningKey, tag: &[u8], body: &[u8]) -> [u8; 64] {
    let message = [tag, &[HOST.len() as u8], HOST.as_bytes(), body].concat();
    key.sign(&message).to_bytes()
}

/// A login for `name` over a fresh nonce, signed by the key of `seed`:
/// what somebody who guesses sends, without the work of a password.
fn login_signed(s: &mut Service, name: &str, seed: &[u8; 32], now: u64) -> Answer {
    let nonce = nonce_from(s, now, None);
    let mut body = vec![VERSION, name.len() as u8];
    body.extend_from_slice(name.as_bytes());
    body.extend_from_slice(&nonce);
    let sig = request_signature(&SigningKey::from_bytes(seed), tag::LOGIN, &body);
    body.extend_from_slice(&sig);
    s.reply("login", &body, now, None)
}

/// A login that fails: signed by a key that is nobody's.
fn wrong_login(s: &mut Service, name: &str, now: u64) -> Answer {
    login_signed(s, name, &[0x5a; 32], now)
}

/// A new account asked for by hand, as a client of somebody's own would:
/// the number is the asker's choice, the key the password would give and
/// the sealed key are anything at all, and no password was ever worked on.
fn register_by_hand(s: &mut Service, name: &str, seed: &[u8; 32], now: u64) -> Answer {
    register_by_hand_at(s, name, seed, KDF, now)
}

/// The same, with the password's key said to be made at the cost `kdf`.
/// (Since the review the request has no place for the account's number:
/// the service gives it, finding 4.)
fn register_by_hand_at(s: &mut Service, name: &str, seed: &[u8; 32], kdf: Kdf, now: u64) -> Answer {
    let key = SigningKey::from_bytes(seed);
    let nonce = nonce_from(s, now, None);
    let mut body = vec![VERSION, name.len() as u8];
    body.extend_from_slice(name.as_bytes());
    for n in [kdf.m_kib, kdf.t, kdf.p] {
        body.extend_from_slice(&n.to_le_bytes());
    }
    body.extend_from_slice(&[5u8; 16]);
    body.extend_from_slice(
        &SigningKey::from_bytes(&[0x33; 32])
            .verifying_key()
            .to_bytes(),
    );
    body.extend_from_slice(&key.verifying_key().to_bytes());
    body.extend_from_slice(&[0u8; SEALED]);
    body.extend_from_slice(&nonce);
    let sig = request_signature(&key, tag::REGISTER, &body);
    body.extend_from_slice(&sig);
    s.reply("register", &body, now, None)
}

fn params(s: &mut Service, name: &str) -> Answer {
    let mut body = vec![VERSION, name.len() as u8];
    body.extend_from_slice(name.as_bytes());
    s.reply("params", &body, NOW, None)
}

// ---- what is red on the branch ----

/// Finding 1. An account the service has answered for with a certificate
/// is there after a restart, whatever was left half written before it.
///
/// On the branch: a line that was torn (the server stopped in the middle
/// of it, or the disk was full) is left out when the file is read, but it
/// stays in the file with no end of line. The next account is written
/// right after it, on the same line, and that line cannot be read at the
/// next start: the account is gone, and the next to ask gets its name
/// and its number (finding 4) with a key of their own.
#[test]
fn review_0065_an_account_made_after_a_torn_line_is_there_after_a_restart() {
    let dir = temp_dir("torn");
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(21)).unwrap();
    register(&mut s, "ada");
    drop(s);
    let path = dir.join(ACCOUNTS_FILE);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("1\t00112233445566778899aabbccddeeff\tcarl\t65536\t3");
    std::fs::write(&path, text).unwrap();

    let (mut s, dropped) = Service::open(&dir, HOST, limits(), counting(22)).unwrap();
    assert_eq!((s.accounts(), dropped), (1, 1));
    let dora = register(&mut s, "dora");
    drop(s);

    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(23)).unwrap();
    let there = s.accounts();
    let opened = login_at(&mut s, "dora", PASSWORD, NOW).map(|i| i.who().uid);
    // Somebody else asks for dora's name and dora's number, with a key
    // of their own.
    let other = register_by_hand(&mut s, "dora", &[0x44; 32], NOW);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(
        (there, other.status),
        (2, 409),
        "the accounts after the restart, and the answer to somebody else who asks to be dora"
    );
    assert_eq!(opened, Ok(dora.who().uid));
}

/// Finding 2. A name whose logins fail must wait, also when the table the
/// failures are counted in is full of other names.
///
/// On the branch: when as many names as the table holds are waiting,
/// failures for one more name are not counted at all ("nobody is locked
/// out"). Whoever keeps the table full, with names nobody has, guesses
/// at any real name without ever having to wait. The table here holds 16
/// names so that the test is quick; the service's holds 65 536, and a
/// name that waits an hour is kept there with one request an hour.
#[test]
fn review_0065_a_name_must_wait_also_when_the_table_of_failures_is_full() {
    let room = 16;
    let mut s = service(Limits {
        remembered: room,
        used: room,
        ..unhurried()
    });
    register(&mut s, "ada");
    // Sixteen names nobody has, failed until each must wait an hour:
    // five times, then once after each wait.
    let mut now = NOW + 200_000;
    for round in 1..=12u32 {
        for k in 0..room {
            let a = wrong_login(&mut s, &format!("fyll_{k:02}"), now);
            assert_eq!(a.status, 403, "round {round}, name {k}");
        }
        if round < 12 {
            let wait = if round >= 5 {
                30_000u64 << (round - 5)
            } else {
                0
            };
            now += wait.max(120_000) + 1_000;
        }
    }
    // They wait until an hour after the last round. Now somebody guesses
    // at ada's password, six times in a row.
    now += 121_000;
    let statuses: Vec<u16> = (0..6)
        .map(|k| wrong_login(&mut s, "ada", now + k).status)
        .collect();
    assert_eq!(
        statuses[5], 429,
        "after five failed logins the sixth must wait: {statuses:?}"
    );
}

/// Finding 2. How many times a name has failed is not forgotten because
/// other names fail.
///
/// On the branch: when a new name fails and the table is full, every
/// name that is not waiting at that moment is forgotten, the ones with
/// one to four failures and the ones whose wait is just over alike. A
/// name gets its four free tries again, and its wait begins at half a
/// minute again, each time somebody fills the table.
#[test]
fn review_0065_a_name_s_failures_are_not_forgotten_when_other_names_fail() {
    let room = 8;
    let mut s = service(Limits {
        remembered: room,
        used: room,
        ..unhurried()
    });
    register(&mut s, "ada");
    // More than a nonce's time between the logins, so that the table of
    // taken nonces, which is as small here, is never what refuses.
    let mut now = NOW;
    let mut fail = |s: &mut Service, name: &str| {
        now += 121_000;
        (wrong_login(s, name, now).status, now)
    };
    for _ in 0..4 {
        assert_eq!(fail(&mut s, "ada").0, 403);
    }
    for k in 0..room {
        assert_eq!(fail(&mut s, &format!("annan_{k}")).0, 403);
    }
    // Ada's fifth failure, and a sixth try a second later.
    let (fifth, at) = fail(&mut s, "ada");
    let sixth = wrong_login(&mut s, "ada", at + 1_000).status;
    assert_eq!((fifth, sixth), (403, 429), "the fifth failure, then a wait");
}

/// Finding 3. What one address may ask in a minute, the addresses of one
/// IPv6 network (a /64, what one household or one rented machine has)
/// may ask together.
///
/// On the branch: each of the 2^64 addresses has a limit of its own, so
/// the limits per address (so many a minute, so many accounts a day)
/// are no limit for anyone with IPv6, and the tables behind them (65 536 addresses)
/// are theirs to fill: then every new address is refused.
#[test]
fn review_0065_the_addresses_of_one_ipv6_network_share_a_limit() {
    let mut s = service(limits());
    let most = limits().per_address_minute as usize;
    let answered = (0..most as u16 + 80)
        .filter(|k| {
            let from = IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 1, 2, 0, 0, 0, *k));
            s.reply("nonce", &[VERSION], NOW, Some(from)).status == 200
        })
        .count();
    assert!(
        answered <= most,
        "{answered} requests from one /64 answered in one minute"
    );
}

/// Finding 4. An account's number is the service's to give: nobody gets
/// a certificate for a number they chose themselves.
///
/// On the branch: the number is a field of the request, and the service
/// takes any that is free. It is what a page's server keeps a person's
/// things under (`who.uid` in docs/identitet/README.md), and it is public:
/// every site the person has shown an assertion knows it. So whoever
/// knows a number can become it wherever it is free: at this service when
/// an account's line was lost (finding 1) or the accounts are gone (a
/// start without the volume), and at any other service a server trusts.
#[test]
fn review_0065_the_service_gives_an_account_its_number() {
    let mut s = service(limits());
    let chosen: Uid = [0u8; 16];
    let answer = register_by_hand(&mut s, "mallory", &[0x44; 32], NOW);
    let got = (answer.status == 200)
        .then(|| verify_cert(&answer.body[1..], &s.public_key(), NOW / 1000).unwrap());
    assert!(
        got.as_ref().is_none_or(|cert| cert.uid != chosen),
        "a certificate for the number the asker chose: {got:?}"
    );
}

/// Finding 5. Asked how a name's password becomes a key, the service
/// answers the same for a name with an account as for one without, but
/// for the salt.
///
/// On the branch: an account keeps the cost its client chose (anything
/// from 19 MiB and two passes to 1 GiB and ten), and a name without an
/// account is answered with the default (64 MiB, three passes). Any
/// account not made with exactly the default is told from no account by
/// one request, and so is every account the day the default is raised.
#[test]
fn review_0065_how_a_password_becomes_a_key_does_not_say_whether_there_is_an_account() {
    let mut s = service(limits());
    // A service that keeps one cost for all, and refuses another, has
    // nothing to tell apart. (As the test was written a client chose
    // the cost; since the fix the service says it, with each nonce.)
    let other = Kdf {
        t: KDF.t + 1,
        ..KDF
    };
    assert!(other.acceptable());
    assert_eq!(
        register_by_hand_at(&mut s, "ada", &[0x44; 32], other, NOW).status,
        400
    );
    register(&mut s, "ada");
    let (known, unknown) = (params(&mut s, "ada"), params(&mut s, "ingen"));
    assert_eq!((known.status, unknown.status), (200, 200));
    assert_eq!(
        known.body[..1 + Kdf::LEN],
        unknown.body[..1 + Kdf::LEN],
        "the cost for a name with an account, and for one without"
    );
}

/// Finding 5, the time. Asking how a password becomes a key takes the
/// service as long for a name without an account as for one with.
///
/// On the branch: a name with an account is looked up; for a name
/// without one the service signs with its key to make the salt it
/// answers. Measured here: 0.1 µs for a name with an account and 13 µs
/// for one without (1 µs and 107 µs unoptimized), for every such
/// request: a difference somebody who asks a few thousand times can
/// measure. The threat analysis says time is not measured; it does not
/// say that this request has a difference built in.
#[test]
fn review_0065_a_name_without_an_account_is_answered_as_fast_as_one_with() {
    let mut s = service(unhurried());
    register(&mut s, "ada");
    let mut time = |name: &str| {
        let mut body = vec![VERSION, name.len() as u8];
        body.extend_from_slice(name.as_bytes());
        let start = Instant::now();
        let answer = s.reply("params", &body, NOW, None);
        let took = start.elapsed();
        assert_eq!(answer.status, 200);
        took
    };
    let (mut known, mut unknown) = (Vec::new(), Vec::new());
    for round in 0..600 {
        let (a, b) = (time("ada"), time("ingen"));
        // The first rounds warm the caches.
        if round >= 100 {
            known.push(a);
            unknown.push(b);
        }
    }
    known.sort();
    unknown.sort();
    let (known, unknown) = (known[known.len() / 2], unknown[unknown.len() / 2]);
    // Room for noise: three times as long and three microseconds. A
    // signature is some thirteen microseconds optimized.
    assert!(
        unknown <= known * 3 + Duration::from_micros(3),
        "a name with an account: {known:?}; one without: {unknown:?}"
    );
}

/// Finding 6. A certificate is believed when it is by any of the trusted
/// services, as `verify_assertion` says: also when two of them have the
/// same host, which is how a service's key is changed (the old key and
/// the new are both trusted for a week).
///
/// On the branch: only the first of the trusted services with the
/// certificate's host is tried, and a certificate by the second key is
/// refused.
#[test]
fn review_0065_a_certificate_by_any_trusted_key_of_its_service_holds() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let old = SigningKey::from_bytes(&[8u8; 32])
        .verifying_key()
        .to_bytes();
    let trusted = [
        Issuer {
            host: HOST,
            key: old,
        },
        Issuer {
            host: HOST,
            key: s.public_key(),
        },
    ];
    let said = verify_assertion(
        &ada.assert(ORIGIN, b"fraga").unwrap(),
        ORIGIN,
        b"fraga",
        NOW / 1000,
        &trusted,
    );
    assert_eq!(said.map(|cert| cert.name), Ok("ada".to_string()));
}

/// Finding 7. An identity signs the origin it was asked to sign, or
/// nothing: never another.
///
/// On the branch: `Identity::assert` cuts an origin longer than 255
/// bytes and signs the first 255. An assertion asked for by a page at
/// one address then holds for a server at another: here the same host
/// on port 8 and on port 8080. No host in use is that long, but the
/// function is the one the client's window will call in step 2, with a
/// page's address.
#[test]
fn review_0065_an_assertion_is_never_made_over_a_cut_origin() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let label = "a".repeat(63);
    let host = format!("{label}.{label}.{label}.{}", "a".repeat(56));
    let there = format!("vy://{host}:8");
    let asked = format!("vy://{host}:8080");
    assert_eq!((there.len(), asked.len()), (255, 258));
    // (Since the fix an identity makes no assertion for such an origin;
    // as the test was written it always made one.)
    let made = ada.assert(&asked, b"fraga");
    let said = made.map(|made| verify_assertion(&made, &there, b"fraga", NOW / 1000, &issuers(&s)));
    assert!(
        !matches!(said, Some(Ok(_))),
        "made for {asked}, and it holds for the server at {there}"
    );
}

/// Finding 8. What one service has answered for is there after a
/// restart, also when a second service was started on the same
/// directory: the second is refused, or the two lose nothing.
///
/// On the branch: nothing keeps a second process off the directory, and
/// each writes the whole file from what it has in memory when a password
/// is changed or an account removed. What the other added since is gone,
/// and what the other removed is back.
#[test]
fn review_0065_two_services_on_one_directory_lose_no_account() {
    let dir = temp_dir("two");
    let (mut a, _) = Service::open(&dir, HOST, limits(), counting(31)).unwrap();
    let Ok((mut b, _)) = Service::open(&dir, HOST, limits(), counting(32)) else {
        std::fs::remove_dir_all(&dir).unwrap();
        return;
    };
    let ada = register(&mut a, "ada");
    register(&mut b, "bosse");
    client::change_password(&mut Direct::new(&mut a), &ada, SECOND).unwrap();
    drop((a, b));
    let (s, dropped) = Service::open(&dir, HOST, limits(), counting(33)).unwrap();
    let there = (s.accounts(), dropped);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(there, (2, 0), "ada and bosse");
}

/// Finding 8. One name is one account, also when the file says
/// otherwise: two living accounts with one name are not both taken.
///
/// On the branch: both are kept. The name leads to the later one; the
/// earlier still renews its certificate, for the same name. Two services
/// on one directory write such a file when each gives the name away.
#[test]
fn review_0065_one_name_is_one_account_also_in_a_file_that_says_otherwise() {
    let dir = temp_dir("twice");
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(41)).unwrap();
    let ada = register(&mut s, "ada");
    drop(s);
    let path = dir.join(ACCOUNTS_FILE);
    let line = std::fs::read_to_string(&path).unwrap();
    let other = line.replacen(&crate::hex(&ada.who().uid), &crate::hex(&[0xabu8; 16]), 1);
    assert_ne!(line, other);
    std::fs::write(&path, format!("{line}{other}")).unwrap();
    let opened = Service::open(&dir, HOST, limits(), counting(42));
    let taken = opened.map(|(s, dropped)| (s.accounts(), dropped));
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(
        !matches!(taken, Ok((2, 0))),
        "two accounts named ada, and nothing said: {taken:?}"
    );
}

/// Finding 10. What a service says when it refuses is shown to the
/// person without control characters: a service is not trusted
/// (hotanalys-identitet.md, 7), and `vy-cli id` writes the text to the
/// terminal.
///
/// On the branch: the first 200 characters are shown as they came, an
/// escape that clears the screen or rewrites a line among them.
#[test]
fn review_0065_what_a_service_says_is_shown_without_control_characters() {
    let mut t = Lying {
        key_file: String::new(),
        answers: vec![(500, b"\x1b[2J\x1b[1;1Hpassword: \x07".to_vec())],
    };
    let shown = client::challenge(&mut t).unwrap_err().to_string();
    assert!(!shown.chars().any(char::is_control), "{shown:?}");
}

// ---- what holds ----

/// Every request that changes or hands out something is refused a second
/// time: a new account, a login, a new password, a check and a removal,
/// each sent again as somebody who overheard it would. And an old
/// request for a new password does not bring the old password back: not
/// at once, not when its nonce's time is over, and not after a restart
/// that forgot which nonces were taken.
#[test]
fn review_0065_every_request_is_refused_a_second_time() {
    let dir = temp_dir("again");
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(51)).unwrap();
    let mut t = Direct::new(&mut s);
    let ada = client::register(&mut t, HOST, "ada", PASSWORD, NOW / 1000).unwrap();
    client::change_password(&mut t, &ada, SECOND).unwrap();
    client::login(&mut t, HOST, "ada", SECOND, NOW / 1000).unwrap();
    let bo = client::register(&mut t, HOST, "bosse", PASSWORD, NOW / 1000).unwrap();
    let challenge = client::challenge(&mut t).unwrap();
    client::check(&mut t, &challenge, &ada.assert(ORIGIN, &challenge).unwrap()).unwrap();
    client::delete(&mut t, &bo).unwrap();
    let sent: Vec<(String, Vec<u8>)> = std::mem::take(&mut t.sent)
        .into_iter()
        .filter(|(verb, _)| verb != "nonce" && verb != "params")
        .collect();
    let verbs: Vec<&str> = sent.iter().map(|(verb, _)| verb.as_str()).collect();
    assert_eq!(
        verbs,
        ["register", "password", "login", "register", "check", "delete"]
    );
    for (verb, body) in &sent {
        let again = s.reply(verb, body, NOW + 1, None);
        assert_eq!(again.status, 403, "{verb} again");
    }
    assert_eq!(s.accounts(), 1, "and nothing came of them");

    // The password is changed once more, a minute later. The first
    // request for a new password is then sent again.
    let old_change = &sent[1].1;
    client::change_password(&mut Direct::at(&mut s, NOW + 60_000), &ada, THIRD).unwrap();
    for later in [NOW + 61_000, NOW + 119_999, NOW + 120_000, NOW + 3_600_000] {
        assert_eq!(s.reply("password", old_change, later, None).status, 403);
    }
    drop(s);
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(52)).unwrap();
    assert_eq!(
        s.reply("password", old_change, NOW + 62_000, None).status,
        403,
        "after a restart, within the nonce's time"
    );
    assert_eq!(
        login_at(&mut s, "ada", SECOND, NOW + 63_000).unwrap_err(),
        Failure::Wrong
    );
    assert_eq!(
        login_at(&mut s, "ada", THIRD, NOW + 63_000)
            .unwrap()
            .who()
            .uid,
        ada.who().uid
    );
    // A removed account's name is taken, and its number is given to
    // nobody else. (Before the fix of finding 4 the asker named the
    // number, and was refused a removed account's.)
    let name = register_by_hand(&mut s, "bosse", &[0x44; 32], NOW + 64_000);
    assert_eq!(name.status, 409);
    let over = register_by_hand(&mut s, "carl", &[0x44; 32], NOW + 65_000);
    assert_eq!(over.status, 200);
    let carl = verify_cert(&over.body[1..], &s.public_key(), (NOW + 65_000) / 1000).unwrap();
    assert_ne!(carl.uid, bo.who().uid);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One account does nothing to another. With an identity of its own,
/// well signed and over a fresh nonce, bosse asks for a certificate for
/// ada's account, a new password for it and its removal, and for a new
/// account under ada's name, under ada's number and with ada's key: each
/// is refused, and ada's account is as it was.
#[test]
fn review_0065_one_account_does_nothing_to_another() {
    let mut s = service(unhurried());
    let ada = register(&mut s, "ada");
    let bo = register(&mut s, "bosse");
    let bosse = SigningKey::from_bytes(&seed_of(&bo));
    let ada_uid = ada.who().uid;
    // A new password asked for by hand, for the account `uid`.
    let new_password = |s: &mut Service, uid: Uid| {
        let mut body = vec![VERSION];
        body.extend_from_slice(&uid);
        for n in [KDF.m_kib, KDF.t, KDF.p] {
            body.extend_from_slice(&n.to_le_bytes());
        }
        body.extend_from_slice(&[5u8; 16]);
        body.extend_from_slice(
            &SigningKey::from_bytes(&[0x33; 32])
                .verifying_key()
                .to_bytes(),
        );
        body.extend_from_slice(&[0u8; SEALED]);
        body.extend_from_slice(&nonce_from(s, NOW, None));
        let sig = request_signature(&bosse, tag::PASSWORD, &body);
        body.extend_from_slice(&sig);
        s.reply("password", &body, NOW, None).status
    };

    for (verb, tag) in [("renew", tag::RENEW), ("delete", tag::DELETE)] {
        let mut body = vec![VERSION];
        body.extend_from_slice(&ada_uid);
        body.extend_from_slice(&nonce_from(&mut s, NOW, None));
        let sig = request_signature(&bosse, tag, &body);
        body.extend_from_slice(&sig);
        assert_eq!(s.reply(verb, &body, NOW, None).status, 403, "{verb}");
        // And bosse's own request with ada's number put in its place.
        let mut own = vec![VERSION];
        own.extend_from_slice(&bo.who().uid);
        own.extend_from_slice(&nonce_from(&mut s, NOW, None));
        let sig = request_signature(&bosse, tag, &own);
        own.extend_from_slice(&sig);
        own[1..17].copy_from_slice(&ada_uid);
        assert_eq!(
            s.reply(verb, &own, NOW, None).status,
            403,
            "{verb}, swapped"
        );
    }
    // A new password for ada, with a key and a sealed key of bosse's
    // choosing. Asked the same way for his own account, it is taken, and
    // so is a certificate: the requests are well made.
    assert_eq!(new_password(&mut s, ada_uid), 403);
    assert_eq!(new_password(&mut s, bo.who().uid), 200);
    let mut own = vec![VERSION];
    own.extend_from_slice(&bo.who().uid);
    own.extend_from_slice(&nonce_from(&mut s, NOW, None));
    let sig = request_signature(&bosse, tag::RENEW, &own);
    own.extend_from_slice(&sig);
    assert_eq!(s.reply("renew", &own, NOW, None).status, 200);

    // A new account: ada's name, ada's number, and ada's key (which
    // bosse cannot sign with: the request is signed with his own).
    let seed = seed_of(&bo);
    assert_eq!(register_by_hand(&mut s, "ada", &seed, NOW).status, 409);
    // (Before the fix of finding 4 he could ask for her number, and was
    // refused it. Now there is no asking: another name is another
    // account with a number of the service's choosing.)
    let second = register_by_hand(&mut s, "bosse2", &seed, NOW);
    assert_eq!(second.status, 200);
    let second = verify_cert(&second.body[1..], &s.public_key(), NOW / 1000).unwrap();
    assert_ne!(second.uid, ada_uid);
    let mut body = vec![VERSION, 4];
    body.extend_from_slice(b"adas");
    for n in [KDF.m_kib, KDF.t, KDF.p] {
        body.extend_from_slice(&n.to_le_bytes());
    }
    body.extend_from_slice(&[5u8; 16]);
    body.extend_from_slice(&bosse.verifying_key().to_bytes());
    body.extend_from_slice(&ada.who().key);
    body.extend_from_slice(&[0u8; SEALED]);
    body.extend_from_slice(&nonce_from(&mut s, NOW, None));
    let sig = request_signature(&bosse, tag::REGISTER, &body);
    body.extend_from_slice(&sig);
    assert_eq!(s.reply("register", &body, NOW, None).status, 403);
    // A login as ada with the key bosse's identity is: not hers.
    assert_eq!(login_signed(&mut s, "ada", &seed, NOW).status, 403);

    // Ada, bosse, and the account bosse made under another name.
    assert_eq!(s.accounts(), 3);
    let still = login_at(&mut s, "ada", PASSWORD, NOW).unwrap();
    assert_eq!((still.who().uid, still.who().key), (ada_uid, ada.who().key));
}

/// A wrong password, a name without an account and a removed account are
/// answered with the same bytes, failure after failure, and all three
/// must wait after the fifth. (What differs is in finding 5.)
#[test]
fn review_0065_no_account_a_removed_one_and_a_wrong_password_answer_alike() {
    let mut s = service(unhurried());
    let ada = register(&mut s, "ada");
    let bo = register(&mut s, "bosse");
    let salt_before = params(&mut s, "bosse");
    client::delete(&mut Direct::new(&mut s), &bo).unwrap();
    for round in 0..6 {
        let answers: Vec<Answer> = ["ada", "bosse", "ingen"]
            .iter()
            .map(|name| wrong_login(&mut s, name, NOW + 1))
            .collect();
        assert_eq!(answers[0], answers[1], "round {round}");
        assert_eq!(answers[0], answers[2], "round {round}");
        assert_eq!(answers[0].status, if round < 5 { 403 } else { 429 });
    }
    // The removed account's salt is gone with it: what is answered is
    // what a name nobody ever had gets.
    let salt_after = params(&mut s, "bosse");
    assert_ne!(salt_before, salt_after);
    assert_eq!(salt_after.body.len(), params(&mut s, "ingen").body.len());
    // The one who is logged in is not held up by any of it.
    let mut ada = ada;
    client::renew(&mut Direct::new(&mut s), &mut ada, NOW / 1000).unwrap();
}

/// What the accounts' file holds lets nobody log in: none of its fields
/// is a key that signs a login. The file beside it is another matter:
/// whoever has `issuer.key` writes a certificate for any name with a key
/// of their own, and a page's server believes it. The service's own
/// `check` does not, for it knows the account's key.
#[test]
fn review_0065_the_accounts_file_lets_nobody_in_and_the_key_file_makes_anyone() {
    let dir = temp_dir("files");
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(61)).unwrap();
    let ada = register(&mut s, "ada");
    let text = std::fs::read_to_string(dir.join(ACCOUNTS_FILE)).unwrap();
    let fields: Vec<&str> = text.trim_end().split('\t').collect();
    assert_eq!(fields.len(), 12);
    let auth: [u8; 32] = crate::from_hex(fields[7]).unwrap();
    let key: [u8; 32] = crate::from_hex(fields[8]).unwrap();
    let sealed: [u8; SEALED] = crate::from_hex(fields[9]).unwrap();
    let inside: [u8; 32] = sealed[12..44].try_into().unwrap();
    assert_eq!(key, ada.who().key);
    assert_ne!(inside, seed_of(&ada), "the key is not kept as it is");
    for seed in [auth, key, inside] {
        assert_eq!(login_signed(&mut s, "ada", &seed, NOW).status, 403);
    }
    // The same login signed with the key the account does name is taken:
    // an account made by hand, whose key for logins is known here.
    assert_eq!(
        register_by_hand(&mut s, "carl", &[0x44; 32], NOW).status,
        200
    );
    assert_eq!(login_signed(&mut s, "carl", &[0x33; 32], NOW).status, 200);

    let stolen: [u8; 32] =
        crate::from_hex(std::fs::read_to_string(dir.join(KEY_FILE)).unwrap().trim()).unwrap();
    let mine = [0x66u8; 32];
    let forged = Cert {
        key: SigningKey::from_bytes(&mine).verifying_key().to_bytes(),
        ..ada.who()
    }
    .signed(&SigningKey::from_bytes(&stolen));
    let said = verify_assertion(
        &assertion(&mine, &forged, "vy://spel.example", b"fraga").unwrap(),
        "vy://spel.example",
        b"fraga",
        NOW / 1000,
        &issuers(&s),
    );
    assert_eq!(said.map(|cert| cert.name), Ok("ada".to_string()));
    let mut t = Direct::new(&mut s);
    let challenge = client::challenge(&mut t).unwrap();
    let no = client::check(
        &mut t,
        &challenge,
        &assertion(&mine, &forged, ORIGIN, &challenge).unwrap(),
    );
    assert!(matches!(no, Err(Failure::Refused(403, _))), "{no:?}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What a new account is refused with, in its order: past the day's
/// accounts for the address the answer is the same for a name that is
/// taken as for one that is free, so a name's being taken is told ten
/// times a day to an address and no more; and a service that is full
/// still says so only of a name that is free. A removed account's place
/// is not given to another: it counts among the accounts for good.
#[test]
fn review_0065_what_a_new_account_is_refused_with() {
    let mut s = service(Limits {
        accounts: 3,
        registers_per_address_day: 4,
        ..limits()
    });
    let bo = register(&mut s, "bosse");
    let ask = |s: &mut Service, name: &str, n: u8| {
        register_by_hand(s, name, &[n; 32], NOW + u64::from(n)).status
    };
    assert_eq!(ask(&mut s, "ada", 1), 200);
    assert_eq!(ask(&mut s, "ada", 2), 409, "taken");
    assert_eq!(ask(&mut s, "carl", 3), 200);
    // The fifth of the day from this address, and the service is full.
    assert_eq!(ask(&mut s, "ada", 4), 429);
    assert_eq!(ask(&mut s, "dora", 5), 429);
    let later = NOW + 86_400_000;
    let ask = |s: &mut Service, name: &str, n: u8| {
        register_by_hand(s, name, &[n; 32], later + u64::from(n)).status
    };
    assert_eq!(ask(&mut s, "ada", 6), 409);
    assert_eq!(ask(&mut s, "dora", 7), 507);
    client::delete(&mut Direct::at(&mut s, later), &bo).unwrap();
    assert_eq!(s.accounts(), 2);
    assert_eq!(ask(&mut s, "dora", 8), 507, "bosse's place is not free");
    assert_eq!(ask(&mut s, "bosse", 9), 409);
}

/// The tables the limits count in are bounded, and two of them refuse
/// rather than forget: with as many nonces taken as the service
/// remembers, one more is not taken until the time of the taken ones is
/// over; with as many addresses asking in a minute as it remembers, one
/// more address is refused until the minute is over. (The third table,
/// of names that failed, forgets instead: finding 2.)
#[test]
fn review_0065_full_tables_refuse_and_do_not_forget() {
    let mut s = service(Limits {
        remembered: 4,
        used: 4,
        ..unhurried()
    });
    let nonce_refused = Answer {
        status: 403,
        body: b"the nonce does not hold".to_vec(),
    };
    for k in 0..4 {
        let a = wrong_login(&mut s, &format!("namn_{k}"), NOW);
        assert_ne!(a, nonce_refused, "{k}");
    }
    assert_eq!(wrong_login(&mut s, "namn_4", NOW), nonce_refused);
    assert_eq!(wrong_login(&mut s, "namn_4", NOW + 119_999), nonce_refused);
    assert_ne!(wrong_login(&mut s, "namn_4", NOW + 120_000), nonce_refused);

    let mut s = service(Limits {
        remembered: 4,
        ..limits()
    });
    let from = |n: u16| Some(IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, n, 0, 0, 0, 0, 1)));
    for n in 0..4 {
        assert_eq!(s.reply("nonce", &[VERSION], NOW, from(n)).status, 200);
    }
    assert_eq!(s.reply("nonce", &[VERSION], NOW, from(4)).status, 429);
    assert_eq!(s.reply("nonce", &[VERSION], NOW + 1, from(0)).status, 200);
    assert_eq!(
        s.reply("nonce", &[VERSION], NOW + 60_000, from(4)).status,
        200
    );
}

/// The order of the Ed25519 group, little-endian.
const GROUP_ORDER: [u8; 32] = [
    0xed, 0xd3, 0xf5, 0x5c, 0x1a, 0x63, 0x12, 0x58, 0xd6, 0x9c, 0xf7, 0xa2, 0xde, 0xf9, 0xde, 0x14,
    0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x10,
];

/// A signature is read one way. The same signature written with the
/// group's order added to its scalar is not taken, so a certificate has
/// one spelling; neither is anything after a certificate, a name in it
/// that no account may have, or a key anyone can sign for (a point of
/// small order, here the neutral one, with the signature that an
/// unstrict check takes for every message).
#[test]
fn review_0065_a_signature_is_read_one_way() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let (key, now) = (s.public_key(), NOW / 1000);
    let cert = ada.cert().to_vec();
    assert!(verify_cert(&cert, &key, now).is_ok());

    let mut other = cert.clone();
    let at = other.len() - 32;
    let mut carry = 0u16;
    for (byte, order) in other[at..].iter_mut().zip(GROUP_ORDER) {
        let sum = u16::from(*byte) + u16::from(order) + carry;
        *byte = sum as u8;
        carry = sum >> 8;
    }
    assert_eq!(carry, 0);
    assert_eq!(verify_cert(&other, &key, now), Err(Error::Signature));

    let mut longer = cert.clone();
    longer.push(0);
    assert_eq!(verify_cert(&longer, &key, now), Err(Error::Malformed));
    let issuer = SigningKey::from_bytes(&[7u8; 32]);
    for name in ["Ada", "ad", "ada\n", "admin\u{0}"] {
        let named = Cert {
            name: name.to_string(),
            ..ada.who()
        }
        .signed(&issuer);
        assert_eq!(
            verify_cert(&named, &key, now),
            Err(Error::Malformed),
            "{name:?}"
        );
    }

    // The neutral point as an identity key, and as its signature: R the
    // neutral point and S zero.
    let mut neutral = [0u8; 32];
    neutral[0] = 1;
    let nonce = nonce_from(&mut s, NOW, None);
    let mut body = vec![VERSION, 4];
    body.extend_from_slice(b"weak");
    for n in [KDF.m_kib, KDF.t, KDF.p] {
        body.extend_from_slice(&n.to_le_bytes());
    }
    body.extend_from_slice(&[5u8; 16]);
    body.extend_from_slice(&key);
    body.extend_from_slice(&neutral);
    body.extend_from_slice(&[0u8; SEALED]);
    body.extend_from_slice(&nonce);
    body.extend_from_slice(&neutral);
    body.extend_from_slice(&[0u8; 32]);
    assert_eq!(s.reply("register", &body, NOW, None).status, 403);
    assert_eq!(s.accounts(), 1);
}

/// Whatever bytes they are given, the readers a page's server and a
/// client call answer and do not fall over: a certificate, an assertion
/// and an identity's file, each cut at every length, with bytes changed
/// all along it and as noise after its first four bytes, each also read
/// as a key file; and an accounts file of lines that are not accounts.
#[test]
fn review_0065_the_readers_take_any_bytes() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let trusted = issuers(&s);
    let now = NOW / 1000;
    let cert = ada.cert().to_vec();
    let made = ada.assert(ORIGIN, b"fraga").unwrap();
    let file = ada.to_bytes();
    let mut random = counting(77);
    for whole in [&cert, &made, &file] {
        let mut tries: Vec<Vec<u8>> = (0..whole.len()).map(|n| whole[..n].to_vec()).collect();
        // Every third byte (every byte of an assertion is changed in
        // tests.rs already), with its top bit turned, and among the
        // first bytes, where the lengths are, as a length of 255.
        for i in (0..whole.len()).step_by(3) {
            let mut bent = whole.clone();
            bent[i] ^= 0x80;
            tries.push(bent);
            // (Not where the byte is 0xff already: a byte of the key that
            // happens to be 0xff left the file as it was, and an identity,
            // one run in forty or so.)
            if i < 60 && whole[i] != 0xff {
                let mut long = whole.clone();
                long[i] = 0xff;
                tries.push(long);
            }
        }
        for _ in 0..30 {
            let mut noise = vec![0u8; whole.len()];
            random(&mut noise);
            noise[..4].copy_from_slice(&whole[..4]);
            tries.push(noise);
        }
        for bytes in &tries {
            let _ = Cert::parse(bytes);
            let _ = verify_cert(bytes, &trusted[0].key, now);
            let _ = verify_assertion(bytes, ORIGIN, b"fraga", now, &trusted);
            // Every byte of an identity's file is held by something: none
            // of these is an identity.
            assert!(Identity::from_bytes(bytes).is_none());
            let _ = parse_key_file(&String::from_utf8_lossy(bytes));
        }
    }
    assert_eq!(parse_key_file("vy-id1  id.example 00"), None);
    assert_eq!(parse_key_file("vy-id1 id.example"), None);

    let dir = temp_dir("lines");
    std::fs::create_dir_all(&dir).unwrap();
    let lines = [
        "",
        "\t",
        "1",
        "0\t\t",
        "0\tzz\tada",
        "0\t00112233445566778899aabbccddeeff\tAda",
        "1\t00112233445566778899aabbccddeeff\tada\t1\t2\t3\t4\t5\t6\t7\t8\t9",
        "1\t00112233445566778899aabbccddeeff\tada\t-1\t2\t3\t\t\t\t\t\t",
        "2\t00112233445566778899aabbccddeeff\tada",
        "0\t00112233445566778899aabbccddeeff\tada\t",
        "\u{0}\u{0}\u{0}",
    ];
    std::fs::write(dir.join(ACCOUNTS_FILE), lines.join("\n")).unwrap();
    // No key beside accounts that cannot be read is still no start.
    assert!(Service::open(&dir, HOST, limits(), counting(78)).is_err());
    std::fs::write(dir.join(KEY_FILE), crate::hex(&[7u8; 32])).unwrap();
    let (s, dropped) = Service::open(&dir, HOST, limits(), counting(78)).unwrap();
    assert_eq!((s.accounts(), dropped), (0, lines.len() - 1));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The host a service is started as is part of everything it signs and
/// of everything signed for it. Started under another name, with the
/// same key and the same accounts, it takes nothing an identity from
/// before signs, and the identity's certificate names a service no
/// server will find; the account itself is there, and the name and the
/// password open it under the new name, with the number it had.
#[test]
fn review_0065_another_host_name_voids_the_identities_and_keeps_the_accounts() {
    let dir = temp_dir("moved");
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(81)).unwrap();
    let mut ada = register(&mut s, "ada");
    drop(s);
    let new = "ny.example";
    let (mut s, _) = Service::open(&dir, new, limits(), counting(82)).unwrap();
    let renewed = client::renew(&mut Direct::new(&mut s), &mut ada, NOW / 1000);
    assert!(
        matches!(renewed, Err(Failure::Refused(403, _))),
        "{renewed:?}"
    );
    let asked_as_before = client::login(&mut Direct::new(&mut s), HOST, "ada", PASSWORD, NOW);
    assert_eq!(
        asked_as_before.unwrap_err(),
        Failure::Service("its key file is for another host")
    );
    let again = client::login(&mut Direct::new(&mut s), new, "ada", PASSWORD, NOW / 1000).unwrap();
    assert_eq!(again.who().uid, ada.who().uid);
    assert_eq!((again.who().issuer.as_str(), again.issuer()), (new, new));
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A client takes from a service only what is its own: a certificate
/// for another account in answer to a renewal is refused and the
/// identity keeps the one it had; another account's sealed key and
/// certificate in answer to a login open nothing; and a service that
/// asks for more work than the most gets none.
#[test]
fn review_0065_a_client_takes_only_what_is_its_own() {
    let mut s = service(limits());
    let mut ada = register(&mut s, "ada");
    let bo = register(&mut s, "bosse");
    let key_file = s.key_file();
    // A nonce, and after it what a password costs at the service.
    let cost: Vec<u8> = [KDF.m_kib, KDF.t, KDF.p]
        .iter()
        .flat_map(|n| n.to_le_bytes())
        .collect();
    let nonce = (200, [vec![VERSION], vec![0u8; NONCE], cost].concat());

    let before = ada.cert().to_vec();
    let mut t = Lying {
        key_file: key_file.clone(),
        answers: vec![nonce.clone(), (200, [&[VERSION], bo.cert()].concat())],
    };
    assert_eq!(
        client::renew(&mut t, &mut ada, NOW / 1000).unwrap_err(),
        Failure::Service("its certificate is for another")
    );
    assert_eq!(ada.cert(), before);

    // What the service answered bosse's login with, given to ada's.
    let mut real = Direct::new(&mut s);
    client::login(&mut real, HOST, "bosse", PASSWORD, NOW / 1000).unwrap();
    let bosses = real.answered.last().unwrap().clone();
    assert_eq!(bosses.0, 200);
    let adas_params = params(&mut s, "ada");
    let mut t = Lying {
        key_file: key_file.clone(),
        answers: vec![(200, adas_params.body), nonce, bosses],
    };
    assert_eq!(
        client::login(&mut t, HOST, "ada", PASSWORD, NOW / 1000).unwrap_err(),
        Failure::Service("the sealed key does not open")
    );

    // Two gigabytes, eleven passes, five lanes: each alone is too much.
    for heavy in [
        [2 * 1024 * 1024, 3, 1],
        [64 * 1024, 11, 1],
        [64 * 1024, 3, 5],
        [u32::MAX, u32::MAX, u32::MAX],
    ] {
        let mut answer = vec![VERSION];
        for n in heavy {
            answer.extend_from_slice(&n.to_le_bytes());
        }
        answer.extend_from_slice(&[0u8; 16]);
        let mut t = Lying {
            key_file: key_file.clone(),
            answers: vec![(200, answer)],
        };
        let started = Instant::now();
        let refused = client::login(&mut t, HOST, "ada", PASSWORD, NOW / 1000);
        assert_eq!(
            refused.unwrap_err(),
            Failure::Service("how the password becomes a key"),
            "{heavy:?}"
        );
        assert!(started.elapsed() < Duration::from_millis(200), "{heavy:?}");
    }
}
