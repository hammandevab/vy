//! A client and a service, asked directly: what Vy-ID promises
//! (docs/reviews/hotanalys-identitet.md names these tests).

use crate::client::{self, Failure, Identity, Transport};
use crate::service::{Answer, Limits, Service, ACCOUNTS_FILE, KEY_FILE, NONCE, SEALED};
use crate::{
    key_file, level, name_ok, parse_key_file, tag, verify_assertion, verify_cert, Cert, Error,
    Issuer, Kdf, MAX_BODY, VERSION,
};
use ed25519_dalek::{Signer, SigningKey};
use std::net::{IpAddr, Ipv4Addr};

const HOST: &str = "id.example";
const ORIGIN: &str = "vy://id.example";
/// A moment: 2026-12-10, in milliseconds since 1970.
const NOW: u64 = 1_796_860_800_000;
/// The least work a password's key may take, so that the tests are quick.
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

fn service(limits: Limits) -> Service {
    Service::in_memory(HOST, &[7u8; 32], limits, counting(1))
}

/// A client's way to a service in the same process: every request is
/// kept, to be looked at and sent again.
struct Direct<'a> {
    service: &'a mut Service,
    now: u64,
    from: Option<IpAddr>,
    sent: Vec<(String, Vec<u8>)>,
}

impl<'a> Direct<'a> {
    fn new(service: &'a mut Service) -> Direct<'a> {
        Direct {
            service,
            now: NOW,
            from: None,
            sent: Vec::new(),
        }
    }
}

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.sent.push((verb.to_string(), body.to_vec()));
        let Answer { status, body } = self.service.reply(verb, body, self.now, self.from);
        Ok((status, body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        Ok(self.service.key_file())
    }
}

fn register(s: &mut Service, name: &str) -> Identity {
    client::register(&mut Direct::new(s), HOST, name, PASSWORD, NOW / 1000).unwrap()
}

fn login(s: &mut Service, name: &str, password: &str) -> Result<Identity, Failure> {
    client::login(&mut Direct::new(s), HOST, name, password, NOW / 1000)
}

fn issuers(s: &Service) -> [Issuer<'static>; 1] {
    [Issuer {
        host: HOST,
        key: s.public_key(),
    }]
}

/// A name is 3–20 of a–z, 0–9 and _, the first a letter.
#[test]
fn a_name_has_one_spelling() {
    for good in ["ada", "ada_2", "abcdefghijklmnopqrst"] {
        assert!(name_ok(good), "{good}");
    }
    for bad in [
        "",
        "ab",
        "abcdefghijklmnopqrstu",
        "Ada",
        "2ada",
        "_ada",
        "åsa",
        "ada b",
        "ada-b",
        "ada\t",
    ] {
        assert!(!name_ok(bad), "{bad:?}");
    }
}

/// The whole of it: an account made on one computer is opened on
/// another with the name and the password, and is the same identity
/// there: the same account, the same key, and an assertion from either
/// holds for a server that has only the service's public key.
#[test]
fn an_account_is_made_here_and_opened_there() {
    let mut s = service(limits());
    let here = register(&mut s, "ada");
    assert_eq!(s.accounts(), 1);
    let who = here.who();
    assert_eq!((who.name.as_str(), who.level), ("ada", level::PASSWORD));
    assert_eq!(who.issuer, HOST);
    assert_eq!(who.expires - who.issued, 7 * 24 * 3600);

    let there = login(&mut s, "ada", PASSWORD).unwrap();
    assert_eq!(there.who().uid, who.uid);
    assert_eq!(there.who().key, who.key);

    for identity in [&here, &there] {
        let assertion = identity.assert("vy://spel.example", b"en gang").unwrap();
        let said = verify_assertion(
            &assertion,
            "vy://spel.example",
            b"en gang",
            NOW / 1000,
            &issuers(&s),
        )
        .unwrap();
        assert_eq!((said.uid, said.name.as_str()), (who.uid, "ada"));
    }
}

/// What the service keeps and what it is sent lets nobody in: neither
/// the password nor the identity key is in the requests, in the answers
/// or in its files, and the sealed key in the file opens only with the
/// password's key.
#[test]
fn the_service_never_has_the_password_or_the_key() {
    let dir = std::env::temp_dir().join(format!("vy-id-test-{}-held", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut s, dropped) = Service::open(&dir, HOST, limits(), counting(3)).unwrap();
    assert_eq!(dropped, 0);
    let mut t = Direct::new(&mut s);
    let identity = client::register(&mut t, HOST, "ada", PASSWORD, NOW / 1000).unwrap();
    let _ = client::login(&mut t, HOST, "ada", PASSWORD, NOW / 1000).unwrap();
    let sent = std::mem::take(&mut t.sent);
    // The identity's own file is the one place the key is.
    let file = identity.to_bytes();
    let who = identity.who();
    let seed: [u8; 32] = {
        // After the magic, the host with its length, and the service's key.
        let start = 4 + 1 + HOST.len() + 32;
        file[start..start + 32].try_into().unwrap()
    };
    assert_eq!(
        SigningKey::from_bytes(&seed).verifying_key().to_bytes(),
        who.key
    );
    let has = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).any(|w| w == needle);
    for (verb, body) in &sent {
        assert!(!has(body, PASSWORD.as_bytes()), "{verb}: the password");
        assert!(!has(body, &seed), "{verb}: the key");
    }
    let accounts = std::fs::read(dir.join(ACCOUNTS_FILE)).unwrap();
    assert!(!has(&accounts, PASSWORD.as_bytes()));
    assert!(!has(&accounts, crate::hex(&seed).as_bytes()));
    assert!(has(&accounts, crate::hex(&who.key).as_bytes()));
    // The service's own key is in a file for its owner alone.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for name in [KEY_FILE, ACCOUNTS_FILE] {
            let mode = std::fs::metadata(dir.join(name))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o077, 0, "{name}: {mode:o}");
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A wrong password opens nothing, and a name without an account is
/// answered as one with a wrong password: the same refusal, and a salt
/// that is the same each time it is asked for.
#[test]
fn a_wrong_password_and_no_account_look_alike() {
    let mut s = service(limits());
    register(&mut s, "ada");
    assert_eq!(
        login(&mut s, "ada", "en annan lång fras").unwrap_err(),
        Failure::Wrong
    );
    assert_eq!(
        login(&mut s, "ingen", PASSWORD).unwrap_err(),
        Failure::Wrong
    );
    let params = |s: &mut Service, name: &str| {
        let mut body = vec![VERSION, name.len() as u8];
        body.extend_from_slice(name.as_bytes());
        s.reply("params", &body, NOW, None)
    };
    let (a, b) = (params(&mut s, "ingen"), params(&mut s, "ingen"));
    assert_eq!((a.status, a.body.len()), (200, 1 + Kdf::LEN + 16));
    assert_eq!(a, b, "the same salt for the same name");
    assert_ne!(a, params(&mut s, "ingen2"), "another for another");
    assert_eq!(params(&mut s, "ada").body.len(), a.body.len());
}

/// An assertion holds for the origin and the challenge it was made for
/// and for no other, and not when a byte of it is changed.
#[test]
fn an_assertion_holds_for_its_origin_and_challenge_only() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let now = NOW / 1000;
    let trusted = issuers(&s);
    let assertion = ada.assert(ORIGIN, b"fraga 1").unwrap();
    assert!(verify_assertion(&assertion, ORIGIN, b"fraga 1", now, &trusted).is_ok());
    // Shown to another site, or as the answer to another question.
    for (origin, challenge) in [
        ("vy://annan.example", &b"fraga 1"[..]),
        ("vy://id.example:8080", b"fraga 1"),
        (ORIGIN, b"fraga 2"),
    ] {
        assert_eq!(
            verify_assertion(&assertion, origin, challenge, now, &trusted),
            Err(Error::Signature),
            "{origin}"
        );
    }
    // Any byte changed.
    for i in 0..assertion.len() {
        let mut bent = assertion.clone();
        bent[i] ^= 1;
        assert!(
            verify_assertion(&bent, ORIGIN, b"fraga 1", now, &trusted).is_err(),
            "byte {i}"
        );
    }
    // Cut short, or with something after.
    assert_eq!(
        verify_assertion(
            &assertion[..assertion.len() - 1],
            ORIGIN,
            b"fraga 1",
            now,
            &trusted
        ),
        Err(Error::Malformed)
    );
    let mut longer = assertion.clone();
    longer.push(0);
    assert_eq!(
        verify_assertion(&longer, ORIGIN, b"fraga 1", now, &trusted),
        Err(Error::Malformed)
    );
    // No challenge is no question: an identity signs none, and a
    // server takes none.
    assert_eq!(ada.assert(ORIGIN, b""), None);
    assert_eq!(
        verify_assertion(&assertion, ORIGIN, b"", now, &trusted),
        Err(Error::Malformed)
    );
    // Nor one longer than a server takes, or for an address longer than
    // an address is.
    assert_eq!(ada.assert(ORIGIN, &[7u8; crate::CHALLENGE_MAX + 1]), None);
    assert!(ada.assert(ORIGIN, &[7u8; crate::CHALLENGE_MAX]).is_some());
    assert_eq!(ada.assert(&format!("vy://{}", "a".repeat(251)), b"x"), None);
}

/// A certificate is believed only from a service that is trusted, by
/// its key, and only within its time.
#[test]
fn a_certificate_is_believed_from_a_trusted_service_in_its_time() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let now = NOW / 1000;
    let assertion = ada.assert(ORIGIN, b"fraga").unwrap();
    // A server that trusts nobody, another host, or the right host with
    // another key.
    assert_eq!(
        verify_assertion(&assertion, ORIGIN, b"fraga", now, &[]),
        Err(Error::Issuer)
    );
    let other = [Issuer {
        host: "annan.example",
        key: s.public_key(),
    }];
    assert_eq!(
        verify_assertion(&assertion, ORIGIN, b"fraga", now, &other),
        Err(Error::Issuer)
    );
    let wrong_key = [Issuer {
        host: HOST,
        key: SigningKey::from_bytes(&[8u8; 32])
            .verifying_key()
            .to_bytes(),
    }];
    assert_eq!(
        verify_assertion(&assertion, ORIGIN, b"fraga", now, &wrong_key),
        Err(Error::Signature)
    );
    // Its time: seven days, and a server's clock may be five minutes behind.
    let trusted = issuers(&s);
    let week = 7 * 24 * 3600;
    assert!(verify_assertion(&assertion, ORIGIN, b"fraga", now + week - 1, &trusted).is_ok());
    assert_eq!(
        verify_assertion(&assertion, ORIGIN, b"fraga", now + week, &trusted),
        Err(Error::Expired)
    );
    assert!(verify_assertion(&assertion, ORIGIN, b"fraga", now - 300, &trusted).is_ok());
    assert_eq!(
        verify_assertion(&assertion, ORIGIN, b"fraga", now - 301, &trusted),
        Err(Error::Early)
    );
    // Somebody with a key of their own writes themselves a certificate
    // in the service's name: it is theirs, not the service's.
    let forger = SigningKey::from_bytes(&[9u8; 32]);
    let forged = Cert {
        key: forger.verifying_key().to_bytes(),
        ..ada.who()
    }
    .signed(&forger);
    assert_eq!(
        verify_cert(&forged, &s.public_key(), now),
        Err(Error::Signature)
    );
}

fn nonce_of(s: &mut Service, now: u64) -> [u8; NONCE] {
    let a = s.reply("nonce", &[VERSION], now, None);
    assert_eq!(a.status, 200);
    a.body[1..1 + NONCE].try_into().unwrap()
}

/// What the service believes is over a nonce it made, and a nonce is
/// taken once and only in its time: a request sent again, as somebody
/// who overheard it would, is refused.
#[test]
fn a_request_sent_again_is_refused() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let mut t = Direct::new(&mut s);
    let mut renewed = client::login(&mut t, HOST, "ada", PASSWORD, NOW / 1000).unwrap();
    client::renew(&mut t, &mut renewed, NOW / 1000).unwrap();
    let sent = std::mem::take(&mut t.sent);
    for (verb, body) in sent.iter().filter(|(v, _)| v == "login" || v == "renew") {
        let again = s.reply(verb, body, NOW, None);
        assert_eq!(again.status, 403, "{verb} again");
    }
    // A nonce after its time, and one the service did not make.
    let nonce = nonce_of(&mut s, NOW);
    let assertion = ada.assert(ORIGIN, &nonce).unwrap();
    let late = client::check(
        &mut Direct {
            now: NOW + 120_000,
            ..Direct::new(&mut s)
        },
        &nonce,
        &assertion,
    );
    assert!(matches!(late, Err(Failure::Refused(403, _))), "{late:?}");
    let mut made_up = nonce;
    made_up[0] ^= 1;
    let assertion = ada.assert(ORIGIN, &made_up).unwrap();
    let forged = client::check(&mut Direct::new(&mut s), &made_up, &assertion);
    assert!(
        matches!(forged, Err(Failure::Refused(403, _))),
        "{forged:?}"
    );
}

/// The service says who an assertion is from, for a page of its own
/// site, once for each challenge.
#[test]
fn the_service_says_who_an_assertion_is_from() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let mut t = Direct::new(&mut s);
    let challenge = client::challenge(&mut t).unwrap();
    let assertion = ada.assert(ORIGIN, &challenge).unwrap();
    let (level, uid, name) = client::check(&mut t, &challenge, &assertion).unwrap();
    assert_eq!((level, uid, name.as_str()), (1, ada.who().uid, "ada"));
    let again = client::check(&mut t, &challenge, &assertion);
    assert!(matches!(again, Err(Failure::Refused(403, _))), "{again:?}");
    // Made for another site's page, it is not for this one.
    let challenge = client::challenge(&mut t).unwrap();
    let elsewhere = ada.assert("vy://annan.example", &challenge).unwrap();
    let no = client::check(&mut t, &challenge, &elsewhere);
    assert!(matches!(no, Err(Failure::Refused(403, _))), "{no:?}");
}

/// A signature made for one purpose is not one for another: a request
/// to renew, sent as one to remove the account, removes nothing.
#[test]
fn a_signature_for_one_purpose_is_not_one_for_another() {
    let mut s = service(limits());
    let mut ada = register(&mut s, "ada");
    let mut t = Direct::new(&mut s);
    // A renewal whose nonce the service never takes: it gets there with
    // its signature whole.
    let who = ada.who();
    let nonce = client::challenge(&mut t).unwrap();
    let mut body = vec![VERSION];
    body.extend_from_slice(&who.uid);
    body.extend_from_slice(&nonce);
    let seed: [u8; 32] = {
        let file = ada.to_bytes();
        let start = 4 + 1 + HOST.len() + 32;
        file[start..start + 32].try_into().unwrap()
    };
    let mut message = tag::RENEW.to_vec();
    message.push(HOST.len() as u8);
    message.extend_from_slice(HOST.as_bytes());
    message.extend_from_slice(&body);
    body.extend_from_slice(&SigningKey::from_bytes(&seed).sign(&message).to_bytes());
    assert_eq!(s.reply("delete", &body, NOW, None).status, 403);
    assert_eq!(s.accounts(), 1);
    assert_eq!(s.reply("renew", &body, NOW, None).status, 200);
    // And a signature for another service's host is not one for this.
    let mut elsewhere = Service::in_memory("annan.example", &[7u8; 32], limits(), counting(1));
    let nonce = nonce_of(&mut elsewhere, NOW);
    let mut body = vec![VERSION];
    body.extend_from_slice(&who.uid);
    body.extend_from_slice(&nonce);
    let mut message = tag::RENEW.to_vec();
    message.push(HOST.len() as u8);
    message.extend_from_slice(HOST.as_bytes());
    message.extend_from_slice(&body);
    body.extend_from_slice(&SigningKey::from_bytes(&seed).sign(&message).to_bytes());
    assert_eq!(elsewhere.reply("renew", &body, NOW, None).status, 403);
    client::renew(&mut Direct::new(&mut s), &mut ada, NOW / 1000).unwrap();
}

/// A name whose logins fail must wait, longer each time, and a right
/// password does not get in while it waits; the one who is logged in
/// already is not kept out, for a certificate is renewed with the key.
#[test]
fn a_name_that_fails_must_wait() {
    let limits = Limits {
        per_address_minute: 10_000,
        ..limits()
    };
    let mut s = service(limits);
    let mut ada = register(&mut s, "ada");
    let at = |s: &mut Service, now: u64, password: &str| {
        client::login(
            &mut Direct {
                now,
                ..Direct::new(s)
            },
            HOST,
            "ada",
            password,
            now / 1000,
        )
    };
    // Four may fail freely; the fifth locks for half a minute.
    for _ in 0..4 {
        assert_eq!(
            at(&mut s, NOW, "fel fel fel fel").unwrap_err(),
            Failure::Wrong
        );
    }
    assert!(at(&mut s, NOW, PASSWORD).is_ok(), "a success forgets them");
    for _ in 0..5 {
        assert_eq!(
            at(&mut s, NOW, "fel fel fel fel").unwrap_err(),
            Failure::Wrong
        );
    }
    assert_eq!(
        at(&mut s, NOW + 29_999, PASSWORD).unwrap_err(),
        Failure::Wait
    );
    client::renew(
        &mut Direct {
            now: NOW + 1000,
            ..Direct::new(&mut s)
        },
        &mut ada,
        NOW / 1000,
    )
    .unwrap();
    // After the wait one try; failing it doubles the wait.
    assert_eq!(
        at(&mut s, NOW + 30_000, "fel fel fel fel").unwrap_err(),
        Failure::Wrong
    );
    assert_eq!(
        at(&mut s, NOW + 89_999, PASSWORD).unwrap_err(),
        Failure::Wait
    );
    assert!(at(&mut s, NOW + 90_000, PASSWORD).is_ok());
    // The wait never grows past an hour.
    for k in 0..40u64 {
        let _ = at(&mut s, NOW + 100_000 + k * 3_600_000, "fel fel fel fel");
    }
    let last = NOW + 100_000 + 39 * 3_600_000;
    assert_eq!(
        at(&mut s, last + 3_599_999, PASSWORD).unwrap_err(),
        Failure::Wait
    );
    assert!(at(&mut s, last + 3_600_000, PASSWORD).is_ok());
}

/// A new password seals the same key: the old one opens nothing, the
/// new one opens the same identity.
#[test]
fn a_new_password_seals_the_same_key() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let new = "en helt ny lång fras";
    client::change_password(&mut Direct::new(&mut s), &ada, new).unwrap();
    assert_eq!(login(&mut s, "ada", PASSWORD).unwrap_err(), Failure::Wrong);
    let again = login(&mut s, "ada", new).unwrap();
    assert_eq!(again.who().uid, ada.who().uid);
    assert_eq!(again.who().key, ada.who().key);
    // One new password a minute for an account: each has the accounts
    // written anew.
    let soon = client::change_password(&mut Direct::new(&mut s), &ada, "en tredje lång fras");
    assert_eq!(soon.unwrap_err(), Failure::Wait);
    let later = client::change_password(
        &mut Direct {
            now: NOW + 60_000,
            ..Direct::new(&mut s)
        },
        &ada,
        new,
    );
    assert!(later.is_ok(), "{later:?}");
    // Too short, or the name itself, is no password.
    for weak in ["kort", "ada"] {
        assert_eq!(
            client::change_password(&mut Direct::new(&mut s), &ada, weak).unwrap_err(),
            Failure::Password
        );
    }
    assert_eq!(
        client::register(&mut Direct::new(&mut s), HOST, "bo", "kort", NOW / 1000).unwrap_err(),
        Failure::Name
    );
    assert_eq!(
        client::register(&mut Direct::new(&mut s), HOST, "bosse", "kort", NOW / 1000).unwrap_err(),
        Failure::Password
    );
}

/// A removed account is nobody: it does not log in, renews nothing, and
/// an assertion with the certificate it still has says nothing to the
/// service; its name stays taken, and nothing else of it is on disk.
#[test]
fn a_removed_account_is_nobody() {
    let dir = std::env::temp_dir().join(format!("vy-id-test-{}-gone", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(5)).unwrap();
    let mut ada = register(&mut s, "ada");
    let bo = register(&mut s, "bosse");
    let sealed_key = crate::hex(&ada.who().key);
    client::delete(&mut Direct::new(&mut s), &ada).unwrap();
    assert_eq!(s.accounts(), 1);
    assert_eq!(login(&mut s, "ada", PASSWORD).unwrap_err(), Failure::Wrong);
    let renewed = client::renew(&mut Direct::new(&mut s), &mut ada, NOW / 1000);
    assert!(
        matches!(renewed, Err(Failure::Refused(403, _))),
        "{renewed:?}"
    );
    let mut t = Direct::new(&mut s);
    let challenge = client::challenge(&mut t).unwrap();
    let no = client::check(&mut t, &challenge, &ada.assert(ORIGIN, &challenge).unwrap());
    assert!(matches!(no, Err(Failure::Refused(403, _))), "{no:?}");
    assert_eq!(
        client::register(&mut t, HOST, "ada", PASSWORD, NOW / 1000).unwrap_err(),
        Failure::Taken
    );
    let text = std::fs::read_to_string(dir.join(ACCOUNTS_FILE)).unwrap();
    assert!(!text.contains(&sealed_key), "nothing of the removed one");
    assert!(text.contains("\tada\n") && text.contains(&crate::hex(&bo.who().key)));
    // And so it is after a restart.
    drop(s);
    let (mut s, dropped) = Service::open(&dir, HOST, limits(), counting(6)).unwrap();
    assert_eq!((s.accounts(), dropped), (1, 0));
    assert_eq!(
        client::register(&mut Direct::new(&mut s), HOST, "ada", PASSWORD, NOW / 1000).unwrap_err(),
        Failure::Taken
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The accounts and the service's key are there after a restart, a new
/// password too, and a line that was half written when the server
/// stopped is left out and counted.
#[test]
fn the_accounts_are_there_after_a_restart() {
    let dir = std::env::temp_dir().join(format!("vy-id-test-{}-kept", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(7)).unwrap();
    let key = s.public_key();
    let mut ada = register(&mut s, "ada");
    let bo = register(&mut s, "bosse");
    let new = "en helt ny lång fras";
    client::change_password(&mut Direct::new(&mut s), &bo, new).unwrap();
    drop(s);
    // A crash in the middle of a line.
    let path = dir.join(ACCOUNTS_FILE);
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("1\t00112233445566778899aabbccddeeff\tcarl\t65536\t3");
    std::fs::write(&path, text).unwrap();

    let (mut s, dropped) = Service::open(&dir, HOST, limits(), counting(8)).unwrap();
    assert_eq!((s.accounts(), dropped), (2, 1));
    assert_eq!(s.public_key(), key, "the same key signs");
    assert_eq!(
        login(&mut s, "ada", PASSWORD).unwrap().who().uid,
        ada.who().uid
    );
    assert_eq!(login(&mut s, "bosse", new).unwrap().who().uid, bo.who().uid);
    assert_eq!(
        login(&mut s, "bosse", PASSWORD).unwrap_err(),
        Failure::Wrong
    );
    client::renew(&mut Direct::new(&mut s), &mut ada, NOW / 1000).unwrap();
    // A nonce from before a restart is not taken after it: which were
    // taken then is forgotten.
    let before = nonce_of(&mut s, NOW + 1000);
    drop(s);
    let (mut s, _) = Service::open(&dir, HOST, limits(), counting(10)).unwrap();
    let assertion = ada.assert(ORIGIN, &before).unwrap();
    let late = client::check(
        &mut Direct {
            now: NOW + 2000,
            ..Direct::new(&mut s)
        },
        &before,
        &assertion,
    );
    assert!(matches!(late, Err(Failure::Refused(403, _))), "{late:?}");
    // A key file that is not a key stops the service rather than have
    // it sign with another, and so does a key that is gone while the
    // accounts are there.
    drop(s);
    let key_text = std::fs::read_to_string(dir.join(KEY_FILE)).unwrap();
    std::fs::write(dir.join(KEY_FILE), "inte en nyckel\n").unwrap();
    assert!(Service::open(&dir, HOST, limits(), counting(9)).is_err());
    std::fs::remove_file(dir.join(KEY_FILE)).unwrap();
    let gone = Service::open(&dir, HOST, limits(), counting(9));
    assert!(gone.is_err_and(|why| why.contains("is missing")));
    assert!(!dir.join(KEY_FILE).exists(), "and no new key is made");
    std::fs::write(dir.join(KEY_FILE), key_text).unwrap();
    assert!(Service::open(&dir, HOST, limits(), counting(9)).is_ok());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// What one address may ask and make, and how many accounts there may
/// be: past each limit the service refuses and keeps nothing.
#[test]
fn the_service_has_limits() {
    let limits = Limits {
        accounts: 3,
        per_address_minute: 40,
        registers_per_address_day: 2,
        ..limits()
    };
    let mut s = service(limits);
    let from = |n: u8| Some(IpAddr::V4(Ipv4Addr::new(192, 0, 2, n)));
    let make = |s: &mut Service, name: &str, n: u8, now: u64| {
        client::register(
            &mut Direct {
                from: from(n),
                now,
                ..Direct::new(s)
            },
            HOST,
            name,
            PASSWORD,
            now / 1000,
        )
    };
    // Two accounts a day from one address; another address is another.
    make(&mut s, "ada", 1, NOW).unwrap();
    make(&mut s, "bosse", 1, NOW).unwrap();
    assert_eq!(make(&mut s, "carl", 1, NOW).unwrap_err(), Failure::Wait);
    make(&mut s, "carl", 2, NOW).unwrap();
    // No room for a fourth, from anywhere.
    let full = make(&mut s, "dora", 3, NOW);
    assert!(matches!(full, Err(Failure::Refused(507, _))), "{full:?}");
    assert_eq!(s.accounts(), 3);
    // Forty requests a minute from one address, and then none until the
    // minute is over; another address is not held up.
    let mut refused = 0;
    for _ in 0..60 {
        refused += u32::from(s.reply("nonce", &[VERSION], NOW + 1, from(9)).status == 429);
    }
    assert_eq!(refused, 20);
    assert_eq!(s.reply("nonce", &[VERSION], NOW + 1, from(10)).status, 200);
    assert_eq!(
        s.reply("nonce", &[VERSION], NOW + 60_001, from(9)).status,
        200
    );
    // A body over the limit is not read.
    let big = vec![VERSION; MAX_BODY + 1];
    assert_eq!(s.reply("register", &big, NOW, from(11)).status, 413);
    // Names that read as the service's own voice are nobody's.
    let reserved = make(&mut s, "admin", 12, NOW + 86_400_000);
    assert!(
        matches!(reserved, Err(Failure::Refused(400, _))),
        "{reserved:?}"
    );
}

/// Whatever bytes it is sent, the service answers and does not fall
/// over, and keeps no account of them.
#[test]
fn bytes_of_any_kind_are_answered() {
    let limits = Limits {
        per_address_minute: u32::MAX,
        ..limits()
    };
    let mut s = service(limits);
    let ada = register(&mut s, "ada");
    let mut random = counting(99);
    let verbs = [
        "nonce", "params", "register", "login", "renew", "password", "delete", "check", "annat", "",
    ];
    let mut statuses = std::collections::BTreeSet::new();
    for round in 0..4000usize {
        let mut len = [0u8; 2];
        random(&mut len);
        let n = usize::from(u16::from_le_bytes(len)) % 600;
        let mut body = vec![0u8; n];
        random(&mut body);
        // Mostly the right version, so that more is read; sometimes a
        // true uid or name inside.
        if round % 4 != 0 && n > 0 {
            body[0] = VERSION;
        }
        if round % 5 == 0 && n >= 17 {
            body[1..17].copy_from_slice(&ada.who().uid);
        }
        if round % 7 == 0 && n >= 5 {
            body[1..5].copy_from_slice(&[3, b'a', b'd', b'a']);
        }
        let answer = s.reply(verbs[round % verbs.len()], &body, NOW, None);
        statuses.insert(answer.status);
    }
    assert_eq!(s.accounts(), 1);
    assert!(
        statuses
            .iter()
            .all(|s| [200, 400, 403, 404, 429].contains(s)),
        "{statuses:?}"
    );
    assert_eq!(
        login(&mut s, "ada", PASSWORD).unwrap().who().uid,
        ada.who().uid
    );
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

/// A client does not take a service at its word: one that asks for a
/// password's key made cheaply gets none, and neither does one whose
/// key file is for another host or whose certificate is for another
/// name or another key.
#[test]
fn a_client_does_not_take_a_service_at_its_word() {
    let issuer = SigningKey::from_bytes(&[7u8; 32]);
    let public = issuer.verifying_key().to_bytes();
    let good_file = key_file(HOST, &public);
    assert_eq!(parse_key_file(&good_file), Some((HOST.to_string(), public)));
    for bad in [
        "",
        "vy-id1 id.example",
        "vy-id2 id.example 00",
        "vy-id1 id.example zz",
    ] {
        assert_eq!(parse_key_file(bad), None, "{bad:?}");
    }
    // A cheap key: 8 KiB and one pass.
    let mut weak = vec![VERSION];
    for n in [8u32, 1, 1] {
        weak.extend_from_slice(&n.to_le_bytes());
    }
    weak.extend_from_slice(&[0u8; 16]);
    let mut t = Lying {
        key_file: good_file.clone(),
        answers: vec![(200, weak)],
    };
    let refused = client::login(&mut t, HOST, "ada", PASSWORD, NOW / 1000);
    assert!(matches!(refused, Err(Failure::Service(_))), "{refused:?}");
    assert_eq!(t.answers.len(), 0, "and it asked for nothing more");
    // A key file for another host.
    let mut t = Lying {
        key_file: key_file("annan.example", &public),
        answers: vec![],
    };
    let refused = client::login(&mut t, HOST, "ada", PASSWORD, NOW / 1000);
    assert_eq!(
        refused.unwrap_err(),
        Failure::Service("its key file is for another host")
    );
    // A certificate for another name, and one for a key that is not the
    // client's, in answer to a new account.
    let cert = |name: &str, key: [u8; 32]| {
        let mut body = vec![VERSION];
        body.extend_from_slice(
            &Cert {
                level: 1,
                uid: [1; 16],
                key,
                issued: NOW / 1000,
                expires: NOW / 1000 + 100,
                name: name.to_string(),
                issuer: HOST.to_string(),
            }
            .signed(&issuer),
        );
        body
    };
    let cost = |kdf: Kdf| -> Vec<u8> {
        [kdf.m_kib, kdf.t, kdf.p]
            .iter()
            .flat_map(|n| n.to_le_bytes())
            .collect()
    };
    let nonce = |kdf: Kdf| (200, [vec![VERSION], vec![0u8; NONCE], cost(kdf)].concat());
    for answer in [cert("ada", [2; 32]), cert("eva", public)] {
        let mut t = Lying {
            key_file: good_file.clone(),
            answers: vec![nonce(KDF), (200, answer)],
        };
        let refused = client::register(&mut t, HOST, "ada", PASSWORD, NOW / 1000);
        assert_eq!(
            refused.unwrap_err(),
            Failure::Service("its certificate is for another")
        );
    }
    // A service that says a new password costs less than the least, or
    // more than the most, gets no password worked on at all: not for a
    // new account and not for a new password.
    let mut real = service(limits());
    let ada = register(&mut real, "ada");
    for kdf in [
        Kdf {
            m_kib: 8,
            t: 1,
            p: 1,
        },
        Kdf {
            m_kib: 4 * 1024 * 1024,
            ..KDF
        },
        Kdf { t: 1_000, ..KDF },
    ] {
        let mut t = Lying {
            key_file: good_file.clone(),
            answers: vec![nonce(kdf)],
        };
        let refused = client::register(&mut t, HOST, "bosse", PASSWORD, NOW / 1000);
        assert_eq!(
            refused.unwrap_err(),
            Failure::Service("how the password becomes a key"),
            "{kdf:?}"
        );
        let mut t = Lying {
            key_file: good_file.clone(),
            answers: vec![nonce(kdf)],
        };
        let refused = client::change_password(&mut t, &ada, "en helt ny lång fras");
        assert_eq!(
            refused.unwrap_err(),
            Failure::Service("how the password becomes a key"),
            "{kdf:?}"
        );
    }
    // A nonce without the cost, as before the review, is no nonce.
    let mut t = Lying {
        key_file: good_file.clone(),
        answers: vec![(200, [vec![VERSION], vec![0u8; NONCE]].concat())],
    };
    assert_eq!(
        client::register(&mut t, HOST, "bosse", PASSWORD, NOW / 1000).unwrap_err(),
        Failure::Service("a nonce")
    );
}

/// An identity's file gives the identity back, and one that has been
/// changed gives nothing.
#[test]
fn an_identity_file_is_whole_or_nothing() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let file = ada.to_bytes();
    let back = Identity::from_bytes(&file).unwrap();
    assert_eq!(back.who(), ada.who());
    assert_eq!(back.issuer(), HOST);
    assert_eq!(
        back.assert(ORIGIN, b"x").unwrap(),
        ada.assert(ORIGIN, b"x").unwrap()
    );
    assert!(format!("{back:?}").contains("ada"));
    // The key bytes changed: the certificate is no longer for it.
    let seed_at = 4 + 1 + HOST.len() + 32;
    let mut bent = file.clone();
    bent[seed_at] ^= 1;
    assert!(Identity::from_bytes(&bent).is_none());
    assert!(Identity::from_bytes(&file[..file.len() - 1]).is_none());
    assert!(Identity::from_bytes(b"VYI1").is_none());
    assert_eq!(SEALED, 60);
}

// ---- efter granskning 0065 ----

/// Names that are nobody's must wait like the others, in a table of
/// their own that never has a place for a name that is somebody's: when
/// it is full, the name whose wait ends first gives up its place, and a
/// new one is counted all the same.
#[test]
fn a_name_that_is_nobodys_is_counted_also_when_the_table_is_full() {
    let mut s = service(Limits {
        remembered: 3,
        per_address_minute: u32::MAX,
        ..limits()
    });
    let ada = register(&mut s, "ada");
    let mut now = NOW;
    // More than a nonce's time apart: the table of taken nonces is as
    // small here, and is not what this is about.
    fn fail(s: &mut Service, name: &str, now: &mut u64) -> Failure {
        *now += 121_000;
        let t = &mut Direct {
            now: *now,
            ..Direct::new(s)
        };
        client::login(t, HOST, name, "fel fel fel fel", *now / 1000).unwrap_err()
    }
    // Ada fails four times; then names nobody has fill the table and go
    // around it twice.
    for _ in 0..4 {
        assert_eq!(fail(&mut s, "ada", &mut now), Failure::Wrong);
    }
    for round in 0..2 {
        for name in ["ingen_a", "ingen_b", "ingen_c", "ingen_d", "ingen_e"] {
            assert_eq!(
                fail(&mut s, name, &mut now),
                Failure::Wrong,
                "{name}, round {round}"
            );
        }
    }
    // A sixth name fails five times in a row and must wait: it is
    // counted, though the table was full when it came.
    for _ in 0..5 {
        assert_eq!(fail(&mut s, "ingen_f", &mut now), Failure::Wrong);
    }
    // A second after `at`, with the right password or any.
    let soon = |s: &mut Service, name: &str, at: u64| {
        let t = &mut Direct {
            now: at + 1_000,
            ..Direct::new(s)
        };
        client::login(t, HOST, name, PASSWORD, at / 1000).unwrap_err()
    };
    assert_eq!(soon(&mut s, "ingen_f", now), Failure::Wait);
    // And ada's four are not forgotten: the fifth, and then a wait.
    assert_eq!(fail(&mut s, "ada", &mut now), Failure::Wrong);
    assert_eq!(soon(&mut s, "ada", now), Failure::Wait);
    // When the wait is over the right password opens it, and nothing is
    // counted against it any more.
    let t = &mut Direct {
        now: now + 40_000,
        ..Direct::new(&mut s)
    };
    let again = client::login(t, HOST, "ada", PASSWORD, now / 1000).unwrap();
    assert_eq!(again.who().uid, ada.who().uid);
}

/// One directory is one service's: a second is refused it while the
/// first has it, and gets it when the first is gone. And a service
/// signs as a host a client can ask for, or is none.
#[test]
fn a_directory_is_one_services_and_a_service_has_a_name() {
    let dir = std::env::temp_dir().join(format!("vy-id-test-{}-lock", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (first, _) = Service::open(&dir, HOST, limits(), counting(61)).unwrap();
    let second = Service::open(&dir, HOST, limits(), counting(62));
    assert!(
        second
            .as_ref()
            .is_err_and(|e| e.contains("another ID service")),
        "{:?}",
        second.err()
    );
    drop(first);
    assert!(Service::open(&dir, HOST, limits(), counting(63)).is_ok());
    for host in ["", "två ord", "rad\nbrott", &"a".repeat(256)] {
        assert!(
            Service::open(&dir, host, limits(), counting(64)).is_err(),
            "{host:?}"
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// An IPv4 address is counted as itself however it is written, and the
/// addresses of one IPv6 network as one; another network is another.
#[test]
fn an_asker_is_counted_by_its_network() {
    use std::net::Ipv6Addr;
    let mut s = service(Limits {
        per_address_minute: 3,
        ..limits()
    });
    let mut ask = |from: IpAddr| s.reply("nonce", &[VERSION], NOW, Some(from)).status;
    let v4 = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));
    let mapped = IpAddr::V6(Ipv4Addr::new(192, 0, 2, 1).to_ipv6_mapped());
    assert_eq!(
        [ask(v4), ask(mapped), ask(v4), ask(mapped)],
        [200, 200, 200, 429]
    );
    let net = |n: u16, host: u16| IpAddr::V6(Ipv6Addr::new(0x2001, 0xdb8, 0, n, 0, 0, 0, host));
    assert_eq!(
        [
            ask(net(1, 1)),
            ask(net(1, 2)),
            ask(net(1, 3)),
            ask(net(1, 4))
        ],
        [200, 200, 200, 429]
    );
    assert_eq!(ask(net(2, 1)), 200);
}

/// The account's number comes from the service: two accounts made with
/// the same request but for the name get different ones, and what is
/// sealed opens with the number the service gave.
#[test]
fn the_service_gives_each_account_its_number() {
    let mut s = service(limits());
    let (ada, bo) = (register(&mut s, "ada"), register(&mut s, "bosse"));
    assert_ne!(ada.who().uid, bo.who().uid);
    assert_ne!(ada.who().uid, [0u8; 16]);
    let again = login(&mut s, "ada", PASSWORD).unwrap();
    assert_eq!(again.who().uid, ada.who().uid);
    assert_eq!(again.who().key, ada.who().key);
}

/// SPEC-G.2.4: the assertion a 1.4 client gives a page, byte for byte as
/// the sentence says it, put together here by hand: `VYA1`, the
/// certificate with its length, and the identity key's signature over the
/// tag, the origin, the question and the certificate's digest; the
/// certificate is `VYC1`, level, account, key, times, name and service,
/// and the service's signature. Numbers are little-endian. It holds for
/// that origin and that question and nothing else, and the same parts
/// give the same bytes.
#[test]
fn spec_g_2_4_an_assertion_is_these_bytes() {
    use sha2::{Digest, Sha256};
    let service_key = SigningKey::from_bytes(&[3; 32]);
    let service_public = service_key.verifying_key().to_bytes();
    let seed = [5u8; 32];
    let key = SigningKey::from_bytes(&seed);
    let (issued, expires) = (1_800_000_000u64, 1_800_086_400u64);

    let mut cert = b"VYC1".to_vec();
    cert.push(1);
    cert.extend([9u8; 16]);
    cert.extend(key.verifying_key().to_bytes());
    cert.extend(issued.to_le_bytes());
    cert.extend(expires.to_le_bytes());
    cert.push(3);
    cert.extend(b"ada");
    cert.push(10);
    cert.extend(b"id.example");
    let by_service = service_key.sign(&[b"vy-id cert 1\0".as_slice(), &cert].concat());
    cert.extend(by_service.to_bytes());
    let said = Cert {
        level: level::PASSWORD,
        uid: [9; 16],
        key: key.verifying_key().to_bytes(),
        issued,
        expires,
        name: "ada".into(),
        issuer: HOST.into(),
    };
    assert_eq!(said.signed(&service_key), cert, "the certificate");

    let identity = Identity::from_parts(HOST, service_public, seed, cert.clone()).unwrap();
    assert_eq!(identity.who(), said);
    // A host that is told who it is makes the same identity of the parts.
    let told = Identity::told(said.clone(), seed, &[3; 32]).unwrap();
    assert_eq!(told.to_bytes(), identity.to_bytes());
    let never = Cert {
        expires: issued,
        ..said.clone()
    };
    assert!(Identity::told(never, seed, &[3; 32]).is_none());
    let origin = "vy://spel.example:8443";
    let question = b"question-from-the-server";
    let mut message = b"vy-id assert 1\0".to_vec();
    message.push(origin.len() as u8);
    message.extend(origin.as_bytes());
    message.extend((question.len() as u16).to_le_bytes());
    message.extend(question);
    message.extend(Sha256::digest(&cert));
    let mut want = b"VYA1".to_vec();
    want.extend((cert.len() as u16).to_le_bytes());
    want.extend(&cert);
    want.extend(key.sign(&message).to_bytes());
    let got = identity.assert(origin, question).unwrap();
    assert_eq!(got, want, "the assertion");
    assert_eq!(identity.assert(origin, question).unwrap(), want, "twice");

    // The page's server takes it, for its own origin and its question.
    let trusted = [Issuer {
        host: HOST,
        key: service_public,
    }];
    let who = verify_assertion(&got, origin, question, issued + 10, &trusted).unwrap();
    assert_eq!(who, said);
    for (other, asked) in [
        ("vy://spel.example", &question[..]),
        ("vy://annan.example:8443", question),
        (origin, b"another question"),
    ] {
        assert_eq!(
            verify_assertion(&got, other, asked, issued + 10, &trusted),
            Err(Error::Signature),
            "{other}"
        );
    }
    assert_eq!(
        verify_assertion(&got, origin, question, expires, &trusted),
        Err(Error::Expired)
    );

    // An identity is its service's word on its own key, or it is none.
    assert!(Identity::from_parts(HOST, service_public, [6; 32], cert.clone()).is_none());
    assert!(Identity::from_parts(HOST, [8; 32], seed, cert.clone()).is_none());
    assert!(Identity::from_parts("annan.example", service_public, seed, cert.clone()).is_none());
    let mut bent = cert.clone();
    bent[5] ^= 1;
    assert!(Identity::from_parts(HOST, service_public, seed, bent).is_none());
}

/// SPEC-G.2.4: what a page has the identity key sign is an assertion and
/// nothing else. A page that picks its "question" to be the body of a
/// request to the ID service, and hands the signature it gets to the
/// service as that request's, is refused: for removing the account, for
/// a new certificate and for a new password alike. The same body signed
/// for its real purpose is taken, so it is the purpose that is told
/// apart, not the body.
#[test]
fn spec_g_2_4_a_page_cannot_have_a_request_signed() {
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let who = ada.who();
    let nonce = nonce_of(&mut s, NOW);
    // The body of a renewal, and of a removal: version, account, nonce.
    let mut body = vec![VERSION];
    body.extend_from_slice(&who.uid);
    body.extend_from_slice(&nonce);
    // As a page's question, to a client that signs for any origin the
    // page could be at, the service's own among them.
    for origin in [ORIGIN, "vy://annan.example", "vy://id.example:8443"] {
        let assertion = ada.assert(origin, &body).unwrap();
        let by_identity = &assertion[assertion.len() - 64..];
        let mut request = body.clone();
        request.extend_from_slice(by_identity);
        for verb in ["delete", "renew", "password"] {
            assert_ne!(
                s.reply(verb, &request, NOW, None).status,
                200,
                "{verb} with a signature made for a page at {origin}"
            );
        }
    }
    assert_eq!(s.accounts(), 1, "nothing was removed");
    // The question with the service's own framing before it changes
    // nothing: the assertion's tag still comes first.
    let mut framed = tag::DELETE.to_vec();
    framed.push(HOST.len() as u8);
    framed.extend_from_slice(HOST.as_bytes());
    framed.extend_from_slice(&body);
    let assertion = ada.assert(ORIGIN, &framed).unwrap();
    let mut request = body.clone();
    request.extend_from_slice(&assertion[assertion.len() - 64..]);
    assert_eq!(s.reply("delete", &request, NOW, None).status, 403);
    assert_eq!(s.accounts(), 1);
    // Signed for its purpose, the same body is a renewal.
    let seed: [u8; 32] = {
        let file = ada.to_bytes();
        let start = 4 + 1 + HOST.len() + 32;
        file[start..start + 32].try_into().unwrap()
    };
    let mut message = tag::RENEW.to_vec();
    message.push(HOST.len() as u8);
    message.extend_from_slice(HOST.as_bytes());
    message.extend_from_slice(&body);
    let mut request = body.clone();
    request.extend_from_slice(&SigningKey::from_bytes(&seed).sign(&message).to_bytes());
    assert_eq!(s.reply("renew", &request, NOW, None).status, 200);
}

/// A service nobody reaches.
struct Silent {
    asked: usize,
}

impl Transport for Silent {
    fn post(&mut self, _: &str, _: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.asked += 1;
        Err("no route".into())
    }

    fn key_file(&mut self) -> Result<String, String> {
        self.asked += 1;
        Err("no route".into())
    }
}

/// SPEC-9.5.5: the file a client keeps its identity in holds one identity
/// whole and is its owner's alone: also when a file others could read was there
/// before, and when a run that died left its half-written one. What is
/// there and is no identity is an error and not nobody, and forgetting
/// leaves nothing under either name.
#[test]
fn an_identity_is_kept_whole_and_its_owners_alone() {
    use crate::keep::Keep;
    let dir = std::env::temp_dir().join(format!("vy-id-keep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut s = service(limits());
    let ada = register(&mut s, "ada");
    let bea = register(&mut s, "bea");
    // The directory is made with the first identity.
    let keep = Keep::at(dir.join("deep").join("identity"));
    assert!(keep.load().unwrap().is_none(), "nothing kept yet");
    keep.save(&ada).unwrap();
    assert_eq!(keep.load().unwrap().unwrap().to_bytes(), ada.to_bytes());
    let names = |keep: &Keep| -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(keep.path().parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    assert_eq!(names(&keep), ["identity"], "nothing is left beside it");
    #[cfg(unix)]
    let mode = |path: &std::path::Path| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    };
    #[cfg(unix)]
    assert_eq!(mode(keep.path()), 0o600);

    // Over a file that everybody could read, and with a half-written
    // one in the way.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(keep.path(), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    let beside = keep.path().with_file_name("identity.new");
    std::fs::write(&beside, b"half of somebody").unwrap();
    keep.save(&bea).unwrap();
    assert_eq!(keep.load().unwrap().unwrap().who().name, "bea");
    assert_eq!(names(&keep), ["identity"]);
    #[cfg(unix)]
    assert_eq!(
        mode(keep.path()),
        0o600,
        "the new file, not the old one's mode"
    );

    // Not an identity: an error, and the file is left as it is.
    let other = Keep::at(dir.join("other"));
    std::fs::write(other.path(), b"VYI1 and then nothing that holds").unwrap();
    let err = other.load().unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidData);
    assert!(other.path().exists());
    let mut cut = ada.to_bytes();
    cut.pop();
    std::fs::write(other.path(), &cut).unwrap();
    assert!(other.load().is_err(), "an identity cut short is none");

    // Forgotten: gone, and forgetting nothing is no error.
    std::fs::write(&beside, b"left by a run that died").unwrap();
    keep.forget().unwrap();
    assert!(names(&keep).is_empty());
    assert!(keep.load().unwrap().is_none());
    keep.forget().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.3, SPEC-G.2.4: the assertion a client gives a page has a
/// certificate in its time. One with days left is used as it is and the
/// service is not asked; in its last day a new one is asked for, and the
/// old one still does when the service is silent; one that has run out
/// is renewed with the identity key alone, and when the service is
/// silent then, no assertion is made at all: that is the page's `E_NET`.
#[test]
fn an_assertion_is_made_with_a_certificate_in_its_time() {
    use crate::keep::{assertion_now, RENEW_AHEAD_S};
    let mut s = service(limits());
    let mut ada = register(&mut s, "ada");
    let trusted = issuers(&s);
    let made = NOW / 1000;
    let week = Limits::default().cert_s;
    assert_eq!(ada.who().expires, made + week);
    let holds = |assertion: &[u8], at: u64| {
        verify_assertion(assertion, ORIGIN, b"q", at, &trusted).map(|c| c.expires)
    };

    // Days left: nobody is asked.
    let mut silent = Silent { asked: 0 };
    let at = made + week - RENEW_AHEAD_S - 1;
    let got = assertion_now(&mut silent, &mut ada, ORIGIN, b"q", at, true)
        .unwrap()
        .unwrap();
    assert!(!got.renewed);
    assert_eq!(silent.asked, 0);
    assert_eq!(holds(&got.assertion, at), Ok(made + week));

    // The last day, and the service is silent: the old one still holds.
    let at = made + week - RENEW_AHEAD_S;
    let got = assertion_now(&mut silent, &mut ada, ORIGIN, b"q", at, true)
        .unwrap()
        .unwrap();
    assert!(!got.renewed && silent.asked > 0);
    assert_eq!(holds(&got.assertion, at), Ok(made + week));
    // The last day, and the service answers: a new certificate.
    let mut t = Direct::new(&mut s);
    t.now = at * 1000;
    let got = assertion_now(&mut t, &mut ada, ORIGIN, b"q", at, true)
        .unwrap()
        .unwrap();
    assert!(got.renewed);
    assert_eq!(t.sent.last().unwrap().0, "renew");
    assert_eq!(holds(&got.assertion, at), Ok(at + week));
    assert_eq!(ada.who().expires, at + week);

    // Run out, and the service is silent: no assertion, and the identity
    // is as it was.
    let gone = at + week;
    let before = ada.to_bytes();
    let mut silent = Silent { asked: 0 };
    let why = assertion_now(&mut silent, &mut ada, ORIGIN, b"q", gone, true).unwrap_err();
    assert!(matches!(why, Failure::Network(_)), "{why:?}");
    assert_eq!(ada.to_bytes(), before);
    assert_eq!(
        holds(&ada.assert(ORIGIN, b"q").unwrap(), gone),
        Err(Error::Expired),
        "what it would have shown the page's server"
    );
    // Run out, and the service answers: renewed without a password.
    let mut t = Direct::new(&mut s);
    t.now = gone * 1000;
    let got = assertion_now(&mut t, &mut ada, ORIGIN, b"q", gone, true)
        .unwrap()
        .unwrap();
    assert!(got.renewed);
    assert_eq!(holds(&got.assertion, gone), Ok(gone + week));
    assert!(t.sent.iter().all(|(verb, _)| verb != "login"));

    // What no identity signs is nothing, and not a failure of the service.
    let mut silent = Silent { asked: 0 };
    assert_eq!(
        assertion_now(&mut silent, &mut ada, ORIGIN, b"", gone, true),
        Ok(None)
    );
    // An account that is gone gets no new certificate: the service's no.
    let far = gone + week;
    let mut t = Direct::new(&mut s);
    t.now = far * 1000;
    client::delete(&mut t, &ada).unwrap();
    let why = assertion_now(&mut t, &mut ada, ORIGIN, b"q", far, true).unwrap_err();
    assert!(!matches!(why, Failure::Network(_)), "{why:?}");
}
