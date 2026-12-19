//! Brev in the wallet (docs/brev/README.md, steg 1): letters sealed and
//! opened with keys that stay in the wallet, kept between runs without a
//! letter's text, for the origin they were made for, with the accounts
//! the user has said yes to (docs/reviews/hotanalys-brev.md names these
//! tests).

use crate::brev::{
    as_text, Letter, Mailbox, Peer, Refused, ART_DATA, ART_FORWARD, ART_TEXT, CHANGED, KNOWN, NEW,
    OP_PROVE, OP_PUBLISH, TO_BUNDLE, TO_SESSION,
};
use crate::client::Identity;
use crate::{level, Cert};

const SERVICE: &str = "id.exempel.test";
const SERVICE_SEED: [u8; 32] = [2; 32];
const ORIGIN: &str = "vy://brev.exempel.test";
const CHALLENGE: &[u8] = b"a challenge from the relay";
/// 2026-12-16 in seconds since 1970.
const NOW: u64 = 1_797_379_200;

/// An identity of the test's ID service: `name`, account `uid`, key `seed`.
fn person(name: &str, uid: u8, seed: u8, service_seed: &[u8; 32]) -> Identity {
    let said = Cert {
        level: level::PASSWORD,
        uid: [uid; 16],
        key: [0; 32],
        issued: NOW - 60,
        expires: NOW + 7 * 24 * 3600,
        name: name.to_string(),
        issuer: SERVICE.to_string(),
    };
    Identity::told(said, [seed; 32], service_seed).expect("an identity")
}

/// One person's wallet part: the identity and its mailbox.
struct Side {
    id: Identity,
    mail: Mailbox,
}

impl Side {
    fn new(name: &str, uid: u8, seed: u8) -> Side {
        let id = person(name, uid, seed, &SERVICE_SEED);
        let mail = Mailbox::new(&id);
        Side { id, mail }
    }

    /// What the relay hands out for this side's device at ORIGIN.
    fn bundle(&mut self) -> Vec<u8> {
        let publication = self
            .mail
            .device(&self.id, ORIGIN, OP_PUBLISH, CHALLENGE, NOW)
            .unwrap();
        vy_brev::verify_publication(&publication, ORIGIN, CHALLENGE)
            .unwrap()
            .bundle()
    }

    fn seal(
        &mut self,
        to: u8,
        recipient: &[u8],
        text: &[u8],
        yes: bool,
    ) -> Result<Vec<u8>, Refused> {
        self.mail.seal(
            &self.id,
            ORIGIN,
            Letter {
                to,
                recipient,
                art: ART_TEXT,
                text,
                approved: yes,
            },
            NOW,
        )
    }

    fn open(&mut self, envelope: &[u8]) -> Result<Opened, Refused> {
        self.mail
            .open(&self.id, ORIGIN, envelope, NOW)
            .map(|bytes| Opened::read(&bytes))
    }
}

/// `msg_open`'s answer, read (SPEC-J.2.4).
#[derive(Debug, PartialEq, Eq)]
struct Opened {
    session: [u8; 16],
    status: u8,
    service: String,
    account: [u8; 16],
    name: String,
    device: [u8; 16],
    art: u8,
    text: Vec<u8>,
}

impl Opened {
    fn read(b: &[u8]) -> Opened {
        let mut at = 0;
        let mut take = |n: usize| {
            let part = &b[at..at + n];
            at += n;
            part.to_vec()
        };
        let session = take(16).try_into().unwrap();
        let status = take(1)[0];
        let n = take(1)[0] as usize;
        let service = String::from_utf8(take(n)).unwrap();
        let account = take(16).try_into().unwrap();
        let n = take(1)[0] as usize;
        let name = String::from_utf8(take(n)).unwrap();
        let device = take(16).try_into().unwrap();
        let art = take(1)[0];
        let n = u32::from_le_bytes(take(4).try_into().unwrap()) as usize;
        let text = take(n);
        assert_eq!(at, b.len(), "nothing after the text");
        Opened {
            session,
            status,
            service,
            account,
            name,
            device,
            art,
            text,
        }
    }
}

/// `msg_seal`'s answer: the session, the recipient device and the envelope.
fn sealed(answer: &[u8]) -> ([u8; 16], [u8; 16], &[u8]) {
    (
        answer[..16].try_into().unwrap(),
        answer[16..32].try_into().unwrap(),
        &answer[32..],
    )
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-brev-wallet-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// SPEC-J.2.3, SPEC-J.2.4: Ada writes to Bo, who has never written to
/// her: the wallet asks for the user's yes first, then seals. Bo's wallet
/// opens it as a first letter from an account it did not know (a request)
/// and asks for Bo's yes before his answer; after that the letters go
/// back and forth without a question, and each side's wallet says who the
/// other is, as their ID service vouches for it.
#[test]
fn brev_wallet_seals_and_opens_a_letter_both_ways() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();

    let asked = ada.seal(TO_BUNDLE, &bundle, b"hej Bo", false);
    assert_eq!(
        asked,
        Err(Refused::Yes(Peer {
            name: "bosse".into(),
            service: SERVICE.into(),
            account: [2; 16],
            changed: false
        }))
    );
    let answer = ada.seal(TO_BUNDLE, &bundle, b"hej Bo", true).unwrap();
    let (session, to, envelope) = sealed(&answer);
    assert_eq!(to, bo.mail.device_cert(ORIGIN).unwrap().id());

    let opened = bo.open(envelope).unwrap();
    assert_eq!(
        opened,
        Opened {
            session,
            status: NEW,
            service: SERVICE.into(),
            account: [1; 16],
            name: "ada".into(),
            device: ada.mail.device_cert(ORIGIN).unwrap().id(),
            art: ART_TEXT,
            text: b"hej Bo".to_vec(),
        }
    );
    // The same envelope again does not open, and says nothing of why.
    assert_eq!(bo.open(envelope), Err(Refused::Arg));

    // Bo answers a request: a yes first.
    assert!(matches!(
        bo.seal(TO_SESSION, &session, b"hej Ada", false),
        Err(Refused::Yes(Peer { ref name, changed: false, .. })) if name == "ada"
    ));
    let answer = bo.seal(TO_SESSION, &session, b"hej Ada", true).unwrap();
    let opened = ada.open(sealed(&answer).2).unwrap();
    assert_eq!((opened.status, opened.name.as_str()), (KNOWN, "bosse"));
    assert_eq!(&opened.text[..], b"hej Ada");

    // From now on, no question either way.
    for i in 0..4u8 {
        let a = ada.seal(TO_SESSION, &session, &[b'a', i], false).unwrap();
        assert_eq!(bo.open(sealed(&a).2).unwrap().text, [b'a', i]);
        let b = bo.seal(TO_SESSION, &session, &[b'b', i], false).unwrap();
        assert_eq!(ada.open(sealed(&b).2).unwrap().status, KNOWN);
    }
    // A page that forgot the session (it keeps nothing) gives the bundle
    // again: the wallet goes on in the session it has.
    let again = ada.seal(TO_BUNDLE, &bundle, b"igen", false).unwrap();
    assert_eq!(sealed(&again).0, session);
    assert_eq!(&bo.open(sealed(&again).2).unwrap().text[..], b"igen");
    // A session there is not, and a request not of the form.
    assert_eq!(
        ada.seal(TO_SESSION, &[9; 16], b"x", true),
        Err(Refused::Arg)
    );
    assert_eq!(ada.seal(3, &session, b"x", true), Err(Refused::Arg));
    assert_eq!(
        ada.seal(
            TO_SESSION,
            &session,
            &vec![0; vy_brev::MAX_PLAINTEXT + 1],
            true
        ),
        Err(Refused::Arg)
    );
}

/// SPEC-9.5.6, SPEC-J.2.8: the wallet keeps the device keys, prekeys and
/// sessions in its file between runs, and never a letter's text: the file has no byte of the
/// letters, is its owner's alone, and what is read back goes on where it
/// was. A file of another account is not this account's mailbox.
#[test]
fn brev_wallet_keeps_keys_and_sessions_never_messages() {
    let dir = scratch("keeps");
    let path = dir.join("identity.brev");
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let secret = b"ett hemligt brev om algar i skogen".to_vec();
    let answer = ada.seal(TO_BUNDLE, &bundle, &secret, true).unwrap();
    let (session, _, envelope) = sealed(&answer);
    let later = ada
        .seal(TO_SESSION, &session, b"och ett till", false)
        .unwrap();
    assert_eq!(bo.open(envelope).unwrap().text, secret);
    for side in [&ada, &bo] {
        side.mail.save(&path).unwrap();
        let kept = std::fs::read(&path).unwrap();
        assert!(!kept.windows(secret.len()).any(|w| w == secret.as_slice()));
        assert!(!kept.windows(12).any(|w| w == b"och ett till"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }
    // Bo's wallet after a restart: it goes on in the session.
    bo.mail.save(&path).unwrap();
    bo.mail = Mailbox::load(&path, &bo.id).0;
    assert_eq!(
        &bo.open(sealed(&later).2).unwrap().text[..],
        b"och ett till"
    );
    let reply = bo.seal(TO_SESSION, &session, b"svar", true).unwrap();
    assert_eq!(&ada.open(sealed(&reply).2).unwrap().text[..], b"svar");
    // Ada's file is not Bo's mailbox: he gets an empty one.
    ada.mail.save(&path).unwrap();
    let other = Mailbox::load(&path, &bo.id).0;
    assert!(other.device_cert(ORIGIN).is_none());
    // Forgotten: nothing there.
    Mailbox::forget(&path).unwrap();
    assert!(!path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-J.2.7: the wallet seals and opens for the origin it was given, and
/// its sessions and devices for one origin are never used for another.
#[test]
fn brev_wallet_seals_and_opens_only_for_the_origin_it_fetched() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let answer = ada.seal(TO_BUNDLE, &bundle, b"bara har", true).unwrap();
    let (session, _, envelope) = sealed(&answer);
    let other = "vy://annan.exempel.test";
    assert_eq!(
        bo.mail.open(&bo.id, other, envelope, NOW).err(),
        Some(Refused::Arg)
    );
    assert_eq!(
        ada.mail
            .seal(
                &ada.id,
                other,
                Letter {
                    to: TO_SESSION,
                    recipient: &session,
                    art: ART_TEXT,
                    text: b"x",
                    approved: true,
                },
                NOW,
            )
            .err(),
        Some(Refused::Arg)
    );
    assert_ne!(
        bo.mail.device_cert(ORIGIN).map(|c| c.id()),
        bo.mail.device_cert(other).map(|c| c.id())
    );
    // The proof the wallet gives holds at the relay of its origin only.
    let proof = bo
        .mail
        .device(&bo.id, ORIGIN, OP_PROVE, CHALLENGE, NOW)
        .unwrap();
    let cert = *bo.mail.device_cert(ORIGIN).unwrap();
    assert!(vy_brev::verify_proof(&cert, ORIGIN, CHALLENGE, &proof));
    assert!(!vy_brev::verify_proof(&cert, other, CHALLENGE, &proof));
    assert_eq!(bo.open(envelope).unwrap().text, b"bara har");
    // Nobody's identity: an origin of no length is no origin.
    assert_eq!(
        bo.mail.device(&bo.id, "", OP_PUBLISH, CHALLENGE, NOW).err(),
        Some(Refused::Denied)
    );
    assert_eq!(
        bo.mail.device(&bo.id, ORIGIN, 3, CHALLENGE, NOW).err(),
        Some(Refused::Arg)
    );
}

/// SPEC-J.2.3, SPEC-J.2.4: the wallet pins the account key of each person
/// it writes to or hears from. A new key for the same account (Bo on a new
/// identity key) is shown: his letter opens as `CHANGED`, and nothing is
/// sealed to the new key until the user says yes again.
#[test]
fn brev_wallet_pins_a_peers_account_key_and_reports_a_change() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let answer = ada.seal(TO_BUNDLE, &bundle, b"hej", true).unwrap();
    bo.open(sealed(&answer).2).unwrap();

    // Bo with another key for the same account.
    let mut new_bo = Side::new("bosse", 2, 13);
    let new_bundle = new_bo.bundle();
    assert_eq!(
        ada.seal(TO_BUNDLE, &new_bundle, b"vem?", false),
        Err(Refused::Yes(Peer {
            name: "bosse".into(),
            service: SERVICE.into(),
            account: [2; 16],
            changed: true
        }))
    );
    // His letter from the new key opens, and says the key changed.
    let ada_bundle = ada.bundle();
    let from_new = new_bo
        .seal(TO_BUNDLE, &ada_bundle, b"ny nyckel", true)
        .unwrap();
    let opened = ada.open(sealed(&from_new).2).unwrap();
    assert_eq!(
        (opened.status, &opened.text[..]),
        (CHANGED, &b"ny nyckel"[..])
    );
    // Still no letter to the new key without a yes; with one, it goes.
    assert!(matches!(
        ada.seal(TO_SESSION, &opened.session, b"ok?", false),
        Err(Refused::Yes(_))
    ));
    let yes = ada.seal(TO_SESSION, &opened.session, b"ok", true).unwrap();
    assert_eq!(&new_bo.open(sealed(&yes).2).unwrap().text[..], b"ok");
    let again = new_bo
        .seal(TO_SESSION, &opened.session, b"igen", false)
        .unwrap();
    assert_eq!(ada.open(sealed(&again).2).unwrap().status, KNOWN);
}

/// SPEC-9.5.6, beslut 10: the wallet trusts its own ID service only. A bundle whose
/// Vy-ID certificate another service signed is refused, and so is a letter
/// from such an account, and nothing is kept of it.
#[test]
fn brev_wallet_trusts_only_its_own_id_service() {
    let mut ada = Side::new("ada", 1, 11);
    let id = person("cyrus", 3, 14, &[9; 32]);
    let mut cy = Side {
        mail: Mailbox::new(&id),
        id,
    };
    let cy_bundle = cy.bundle();
    assert_eq!(
        ada.seal(TO_BUNDLE, &cy_bundle, b"x", true),
        Err(Refused::Denied)
    );
    let ada_bundle = ada.bundle();
    // Cy's own wallet trusts Cy's service, not Ada's.
    assert_eq!(
        cy.seal(TO_BUNDLE, &ada_bundle, b"x", true),
        Err(Refused::Denied)
    );
    // A letter from Cy, made with Cy's keys anyway: refused.
    let cy_device = vy_brev::Device::new(
        &ed25519_dalek::SigningKey::from_bytes(&[14; 32]),
        cy.id.cert(),
        NOW,
        0,
    )
    .unwrap();
    let mut session = cy_device.initiate(&ada_bundle).unwrap();
    assert_eq!(
        ada.open(&cy_device.seal(&mut session, ART_TEXT, b"fran Cy").unwrap()),
        Err(Refused::Arg)
    );
    // Bo, of Ada's service, on a bundle of its own: Cy's letter used the
    // last one's one-time prekey.
    let mut bo = Side::new("bosse", 2, 12);
    let ada_bundle = ada.bundle();
    let answer = bo.seal(TO_BUNDLE, &ada_bundle, b"fran Bo", true).unwrap();
    assert_eq!(ada.open(sealed(&answer).2).unwrap().status, NEW);
}

/// SPEC-7.2.7, SPEC-9.5.6: the wallet never pins a web certificate. A
/// browser paired with Bo's account on the site of Ada's own service has
/// a certificate of Bo's account, but by the web issuer, `webb.<host>`,
/// with a key of its own (docs/webb/W4.md, step C): a bundle that shows
/// it is refused, a letter made with the web key is refused, and the
/// web key is never pinned in Bo's place; Bo's own bundle still is.
#[test]
fn spec_7_2_7_the_wallet_never_pins_a_web_certificate() {
    let mut ada = Side::new("ada", 1, 11);
    let webb_issuer = format!("webb.{SERVICE}");
    let said = Cert {
        level: level::PASSWORD,
        uid: [2; 16],
        key: [0; 32],
        issued: NOW - 60,
        expires: NOW + 24 * 3600,
        name: "bosse".to_string(),
        issuer: webb_issuer,
    };
    let web = Identity::told(said, [15; 32], &[44; 32]).expect("a web certificate");
    let mut web_bo = Side {
        mail: Mailbox::new(&web),
        id: web,
    };
    let web_bundle = web_bo.bundle();
    assert_eq!(
        ada.seal(TO_BUNDLE, &web_bundle, b"x", true),
        Err(Refused::Denied)
    );
    let ada_bundle = ada.bundle();
    let web_device = vy_brev::Device::new(
        &ed25519_dalek::SigningKey::from_bytes(&[15; 32]),
        web_bo.id.cert(),
        NOW,
        0,
    )
    .unwrap();
    let mut session = web_device.initiate(&ada_bundle).unwrap();
    assert_eq!(
        ada.open(
            &web_device
                .seal(&mut session, ART_TEXT, b"fran webben")
                .unwrap()
        ),
        Err(Refused::Arg)
    );
    // Bo himself, of Ada's service: a new contact, not a changed key, for
    // nothing of the web key was pinned; and pinned at a yes.
    let mut bo = Side::new("bosse", 2, 12);
    let bo_bundle = bo.bundle();
    match ada.seal(TO_BUNDLE, &bo_bundle, b"till Bo", false) {
        Err(Refused::Yes(peer)) => assert!(!peer.changed && peer.name == "bosse"),
        other => panic!("{other:?}"),
    }
    let answer = ada.seal(TO_BUNDLE, &bo_bundle, b"till Bo", true).unwrap();
    assert_eq!(bo.open(sealed(&answer).2).unwrap().status, NEW);
}

/// SPEC-J.2.7: what the wallet answers a page holds no secret of the
/// device: not its keys, and not the identity's. The publication and the
/// proof are public keys and signatures; a sealed answer is an envelope.
#[test]
fn brev_wallet_device_keys_never_leave_the_thread() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let mut answers = vec![
        ada.mail
            .device(&ada.id, ORIGIN, OP_PUBLISH, CHALLENGE, NOW)
            .unwrap(),
        ada.mail
            .device(&ada.id, ORIGIN, OP_PROVE, CHALLENGE, NOW)
            .unwrap(),
    ];
    let sealed_answer = ada.seal(TO_BUNDLE, &bundle, b"hej", true).unwrap();
    let reply = {
        bo.open(sealed(&sealed_answer).2).unwrap();
        let (session, _, _) = sealed(&sealed_answer);
        bo.seal(TO_SESSION, &session, b"svar", true).unwrap()
    };
    let opened = ada
        .mail
        .open(&ada.id, ORIGIN, sealed(&reply).2, NOW)
        .unwrap();
    answers.push(sealed_answer.clone());
    answers.push(opened.to_vec());
    // The device's secrets, read where `Device::to_bytes` writes them:
    // after the magic, the certificate and the Vy-ID certificate, the
    // signing key's seed and the identity key's secret.
    let mut secrets = vec![[11u8; 32].to_vec()];
    let device = {
        let path = scratch("leave").join("identity.brev");
        ada.mail.save(&path).unwrap();
        let kept = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
        kept
    };
    // The mailbox file: magic, account, count, origin, the device's length.
    let start = 4 + 32 + 1 + 1 + ORIGIN.len() + 4;
    let cert_len = ada.id.cert().len();
    let at = start + 4 + vy_brev::DeviceCert::LEN + 2 + cert_len;
    secrets.push(device[at..at + 32].to_vec());
    secrets.push(device[at + 32..at + 64].to_vec());
    for answer in &answers {
        for secret in &secrets {
            assert!(!answer.windows(32).any(|w| w == secret.as_slice()));
        }
    }
}

/// SPEC-9.5.6, beslut 17, one side: a key the wallet has pinned, while the account's
/// certificate was in its time, still stands when that certificate has run
/// out. A week-old letter from a known contact opens, and an answer goes
/// to it, with no question.
#[test]
fn brev_wallet_opens_a_pinned_key_with_a_certificate_that_has_run_out() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let first = ada.seal(TO_BUNDLE, &bundle, b"hej", true).unwrap();
    let (session, _, envelope) = sealed(&first);
    assert_eq!(bo.open(envelope).unwrap().status, NEW);
    // A fortnight later: both certificates have run out.
    let later = NOW + 14 * 24 * 3600;
    let late = ada
        .mail
        .seal(
            &ada.id,
            ORIGIN,
            Letter {
                to: TO_SESSION,
                recipient: &session,
                art: ART_TEXT,
                text: b"tva veckor senare",
                approved: false,
            },
            later,
        )
        .unwrap();
    let opened = bo
        .mail
        .open(&bo.id, ORIGIN, sealed(&late).2, later)
        .unwrap();
    assert!(opened.ends_with(b"tva veckor senare"));
    let answer = bo
        .mail
        .seal(
            &bo.id,
            ORIGIN,
            Letter {
                to: TO_SESSION,
                recipient: &session,
                art: ART_TEXT,
                text: b"svar",
                approved: true,
            },
            later,
        )
        .unwrap();
    assert!(ada
        .mail
        .open(&ada.id, ORIGIN, sealed(&answer).2, later)
        .unwrap()
        .ends_with(b"svar"));
}

/// SPEC-9.5.6, beslut 17, the other side: a first contact needs a
/// certificate in its time. A letter from an account whose certificate
/// has run out is refused with `Expired` (`E_NET` for the page) and
/// nothing is kept of it, neither a pin nor a session nor the one-time prekey it used; once
/// the sender's certificate is renewed and a letter with it has come, the
/// account is pinned, and the first letter, still in its queue, opens.
/// Nor does the wallet write to a new account on one that has run out.
#[test]
fn brev_wallet_refuses_a_new_contact_with_a_certificate_that_has_run_out() {
    let mut ada = Side::new("ada", 1, 11);
    // Cy's certificate ran out three days ago.
    let old = Cert {
        level: level::PASSWORD,
        uid: [3; 16],
        key: [0; 32],
        issued: NOW - 10 * 24 * 3600,
        expires: NOW - 3 * 24 * 3600,
        name: "cyrus".into(),
        issuer: SERVICE.into(),
    };
    let cy_id = Identity::told(old.clone(), [14; 32], &SERVICE_SEED).unwrap();
    let mut cy = Side {
        mail: Mailbox::new(&cy_id),
        id: cy_id,
    };
    let cy_bundle = cy.bundle();
    assert_eq!(
        ada.seal(TO_BUNDLE, &cy_bundle, b"hej", true),
        Err(Refused::Expired)
    );

    let ada_bundle = ada.bundle();
    let first = cy.seal(TO_BUNDLE, &ada_bundle, b"forsta", true).unwrap();
    let (session, _, first) = sealed(&first);
    assert_eq!(ada.open(first), Err(Refused::Expired));
    assert_eq!(
        ada.open(first),
        Err(Refused::Expired),
        "nothing was used up"
    );
    assert!(matches!(
        ada.seal(TO_SESSION, &session, b"x", true),
        Err(Refused::Arg)
    ));
    // Cy renews: the same key, a certificate in its time.
    let renewed = Cert {
        issued: NOW - 60,
        expires: NOW + 7 * 24 * 3600,
        ..old
    };
    cy.id = Identity::told(renewed, [14; 32], &SERVICE_SEED).unwrap();
    let second = cy.seal(TO_SESSION, &session, b"andra", false).unwrap();
    let opened = ada.open(sealed(&second).2).unwrap();
    assert_eq!((opened.status, &opened.text[..]), (NEW, &b"andra"[..]));
    // Ada has not written to Cy: every letter is a request until she does
    // (granskning 0111, fynd 1).
    let opened = ada.open(first).unwrap();
    assert_eq!((opened.status, &opened.text[..]), (NEW, &b"forsta"[..]));
}

/// Granskning 0109, fynd 1, kept: a letter from a new device of a known
/// account opens as `CHANGED`, and so does every letter from it until the
/// user has said yes to writing to it, also after a restart (the wallet's
/// file keeps the pinned device and the change). After the yes it is
/// known, and the old device is the change now.
#[test]
fn brev_wallet_keeps_a_new_device_unconfirmed_until_a_yes() {
    let dir = scratch("device");
    let path = dir.join("identity.brev");
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let first = ada.seal(TO_BUNDLE, &bundle, b"hej", true).unwrap();
    let (old_session, _, envelope) = sealed(&first);
    bo.open(envelope).unwrap();
    let from_old = bo.seal(TO_SESSION, &old_session, b"gamla", true).unwrap();

    // The same account on another computer.
    let mut other = Side::new("bosse", 2, 12);
    let ada_bundle = ada.bundle();
    let one = other.seal(TO_BUNDLE, &ada_bundle, b"ett", true).unwrap();
    let new_session = sealed(&one).0;
    let two = other.seal(TO_SESSION, &new_session, b"tva", true).unwrap();
    assert_eq!(ada.open(sealed(&one).2).unwrap().status, CHANGED);
    ada.mail.save(&path).unwrap();
    ada.mail = Mailbox::load(&path, &ada.id).0;
    assert_eq!(ada.open(sealed(&two).2).unwrap().status, CHANGED);
    assert!(matches!(
        ada.seal(TO_SESSION, &new_session, b"vem?", false),
        Err(Refused::Yes(Peer { changed: true, .. }))
    ));
    let yes = ada.seal(TO_SESSION, &new_session, b"ok", true).unwrap();
    assert_eq!(&other.open(sealed(&yes).2).unwrap().text[..], b"ok");
    let three = other.seal(TO_SESSION, &new_session, b"tre", false).unwrap();
    assert_eq!(ada.open(sealed(&three).2).unwrap().status, KNOWN);
    // The old device writes again: now it is the one that changed.
    assert_eq!(ada.open(sealed(&from_old).2).unwrap().status, CHANGED);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Steg 1b (sealed sender, beslut 8): the envelope `msg_seal` hands the
/// page, which is what goes to the relay, holds nothing of who wrote it: no
/// byte of the sender's account number, name, account key, Vy-ID
/// certificate or device, first letter or later, either way. The
/// recipient's wallet still says who it is from, out of the certificates
/// sealed inside, and the envelope opens only for its recipient's device.
#[test]
fn brev_wallet_an_envelope_names_its_sender_inside_only() {
    let mut ada = Side::new("adalovelace", 1, 11);
    let mut bo = Side::new("bossebrevbarare", 2, 12);
    let mut cy = Side::new("cyrus", 4, 14);
    cy.bundle();
    let bundle = bo.bundle();
    let first = ada.seal(TO_BUNDLE, &bundle, b"hej", true).unwrap();
    let (session, bo_device, first_envelope) = sealed(&first);
    let ada_device = ada.mail.device_cert(ORIGIN).unwrap().id();
    assert_eq!(vy_brev::peek(first_envelope), Ok(bo_device));
    // Only Bo's device opens it, and its wallet names Ada.
    assert_eq!(cy.open(first_envelope), Err(Refused::Arg));
    let opened = bo.open(first_envelope).unwrap();
    assert_eq!((opened.status, &opened.name[..]), (NEW, "adalovelace"));
    assert_eq!((opened.account, opened.device), ([1; 16], ada_device));
    let reply = bo.seal(TO_SESSION, &session, b"svar", true).unwrap();
    let later = ada.seal(TO_SESSION, &session, b"senare", false).unwrap();
    assert_eq!(bo.open(sealed(&later).2).unwrap().name, "adalovelace");
    assert_eq!(ada.open(sealed(&reply).2).unwrap().name, "bossebrevbarare");

    let holds = |hay: &[u8], needle: &[u8]| hay.windows(needle.len()).any(|w| w == needle);
    for (answer, from) in [(&first, &ada), (&later, &ada), (&reply, &bo)] {
        let envelope = sealed(answer).2;
        let device = from.mail.device_cert(ORIGIN).unwrap();
        let who = from.id.who();
        for (what, needle) in [
            ("the account's number", &who.uid[..]),
            ("the account's name", who.name.as_bytes()),
            ("the account's key", &who.key[..]),
            ("the Vy-ID certificate", &from.id.cert()[..40]),
            ("the device's id", &device.id()[..]),
            ("the device's certificate", &device.to_bytes()[..40]),
            ("the device's identity key", &device.identity[..]),
            ("the session", &session[..]),
        ] {
            assert!(!holds(envelope, needle), "{what} is in the envelope");
        }
    }
}

/// Steg 1b and beslut 18: the relay reads no body over 1 024 bytes, and
/// an envelope now carries its sender's certificates. A first letter of
/// 280 bytes, the most the page takes, fits with the version byte before
/// it while the account's name and the ID service's host are at most 59
/// bytes together (the letter's art, beslut 23, is one byte of the
/// rest); with one byte more it is a block longer, and the relay
/// refuses it unread (413). docs/brev/README.md, steg 1b, says so.
#[test]
fn brev_wallet_a_long_letter_fits_the_relay_while_name_and_host_are_short() {
    let longest = |host_len: usize| {
        let host: String = "h".repeat(host_len - ".test".len()) + ".test";
        let side = |name: &str, uid: u8, seed: u8| {
            let said = Cert {
                level: level::PASSWORD,
                uid: [uid; 16],
                key: [0; 32],
                issued: NOW - 60,
                expires: NOW + 7 * 24 * 3600,
                name: name.to_string(),
                issuer: host.clone(),
            };
            let id = Identity::told(said, [seed; 32], &SERVICE_SEED).unwrap();
            let mail = Mailbox::new(&id);
            Side { id, mail }
        };
        let mut writer = side("abcdefghijklmnopqrst", 1, 11);
        let mut reader = side("bo_med_ett_langt_nm", 2, 12);
        let bundle = reader.bundle();
        let first = writer.seal(TO_BUNDLE, &bundle, &[b'x'; 280], true).unwrap();
        1 + sealed(&first).2.len()
    };
    // The letter's art (beslut 23) is one of the bytes.
    assert_eq!(longest(39), 1 + 882, "name 20 and host 39 bytes");
    assert!(longest(39) <= 1024);
    assert_eq!(longest(40), 1 + 1042, "one byte more: a block more");
}

/// Beslut 23 (SPEC-J.2.3, SPEC-J.2.4, SPEC-J.2.9), in steg 1: the art a
/// page gives `msg_seal` is the art the other side's page is told by
/// `msg_open`, text or the page's data, in a first letter and an answer,
/// both ways. An art that is neither is refused before anything is
/// sealed. With sealed text (bilaga K) the art is what lets a client keep
/// text from its page and never draw the page's data as a letter; in steg
/// 1 both go to the page, and this is what can be shown of it.
#[test]
fn brev_wallet_the_art_of_a_letter_holds_both_ways() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let seal = |side: &mut Side, to: u8, recipient: &[u8], art: u8, text: &[u8]| {
        side.mail.seal(
            &side.id,
            ORIGIN,
            Letter {
                to,
                recipient,
                art,
                text,
                approved: true,
            },
            NOW,
        )
    };
    let first = seal(&mut ada, TO_BUNDLE, &bundle, ART_DATA, b"{\"kvitto\": 1}").unwrap();
    let (session, _, envelope) = sealed(&first);
    let opened = bo.open(envelope).unwrap();
    assert_eq!(
        (opened.art, &opened.text[..]),
        (ART_DATA, &b"{\"kvitto\": 1}"[..])
    );
    for (art, text) in [(ART_TEXT, &b"ett brev"[..]), (ART_DATA, b"data")] {
        let answer = seal(&mut bo, TO_SESSION, &session, art, text).unwrap();
        let opened = ada.open(sealed(&answer).2).unwrap();
        assert_eq!((opened.art, &opened.text[..]), (art, text));
        let back = seal(&mut ada, TO_SESSION, &session, art, text).unwrap();
        assert_eq!(bo.open(sealed(&back).2).unwrap().art, art);
    }
    for art in [3, 0xFF] {
        assert_eq!(
            seal(&mut ada, TO_SESSION, &session, art, b"x"),
            Err(Refused::Arg)
        );
    }
    // Nothing was sealed for those: the next letter opens with no gap.
    let next = seal(&mut ada, TO_SESSION, &session, ART_TEXT, b"vidare").unwrap();
    assert_eq!(bo.open(sealed(&next).2).unwrap().text, b"vidare");
    // SPEC-K.2.16: a forward, which only the client seals, opens as it was
    // sealed; a page that reads the letters gets it as text, with the line
    // that says whom it was first from.
    let forward = b"\x05cilla\x0bid.exempel1hej".as_slice();
    let sent = seal(&mut ada, TO_SESSION, &session, ART_FORWARD, forward).unwrap();
    let opened = bo.mail.open(&bo.id, ORIGIN, sealed(&sent).2, NOW).unwrap();
    assert_eq!(Opened::read(&opened).art, ART_FORWARD);
    let read = Opened::read(&as_text(opened));
    assert_eq!(read.art, ART_TEXT);
    assert_eq!(
        read.text,
        "Vidarebefordrat från cilla@id.exempel1\nhej".as_bytes()
    );
    let plain = seal(&mut ada, TO_SESSION, &session, ART_TEXT, b"hej").unwrap();
    let opened = bo.mail.open(&bo.id, ORIGIN, sealed(&plain).2, NOW).unwrap();
    assert_eq!(as_text(opened.clone()), opened, "anything else as it is");
}

/// SPEC-J.2.4 (granskning 0111, fynd 1): an account the user has not
/// written to is a request from its first letter, of whatever art, and
/// stays one letter after letter until the user writes to it; the next
/// letter from it after that is known. A first letter of the page's data,
/// which the page keeps from the user, does not make the text after it
/// known.
#[test]
fn spec_j_2_4_an_account_is_a_request_until_the_user_writes_to_it() {
    let mut cy = Side::new("cyrus", 3, 13);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let first = cy
        .mail
        .seal(
            &cy.id,
            ORIGIN,
            Letter {
                to: TO_BUNDLE,
                recipient: &bundle,
                art: ART_DATA,
                text: b"{}",
                approved: true,
            },
            NOW,
        )
        .unwrap();
    let (session, _, envelope) = sealed(&first);
    assert_eq!(bo.open(envelope).unwrap().status, NEW);
    for text in [&b"hej"[..], b"hallo?", b"svara nu"] {
        let letter = cy.seal(TO_SESSION, &session, text, true).unwrap();
        let opened = bo.open(sealed(&letter).2).unwrap();
        assert_eq!((opened.art, opened.status), (ART_TEXT, NEW), "{text:?}");
    }
    // Bo answers: the client asks him first, and after his yes Cy is
    // someone he has written to.
    assert!(matches!(
        bo.seal(TO_SESSION, &session, b"hej Cy", false),
        Err(Refused::Yes(Peer { changed: false, .. }))
    ));
    bo.seal(TO_SESSION, &session, b"hej Cy", true).unwrap();
    let letter = cy.seal(TO_SESSION, &session, b"tack", true).unwrap();
    assert_eq!(bo.open(sealed(&letter).2).unwrap().status, KNOWN);
}

/// SPEC-J.2.3: a client may answer `E_DENIED` instead of sealing text
/// from an origin where the user has said that text is sealed only in the
/// client's own box; a 1.7 client has no such origin (bilaga K is steg 2),
/// so it never answers so today. The wallet keeps no such mark: at every
/// origin, text is sealed wherever the page's data is, and what refuses a
/// letter is never its art. A page cannot ask for a sealed origin either
/// (vy-manifest, `spec_j_2_3_no_page_can_ask_for_a_sealed_origin_in_1_7`).
#[test]
fn spec_j_2_3_a_1_7_wallet_seals_text_wherever_it_seals_data() {
    for origin in [ORIGIN, "vy://annan.exempel.test", "vy://localhost:8443"] {
        for (first, then) in [(ART_TEXT, ART_DATA), (ART_DATA, ART_TEXT)] {
            let mut ada = Side::new("ada", 1, 11);
            let mut bo = Side::new("bosse", 2, 12);
            let publication = bo
                .mail
                .device(&bo.id, origin, OP_PUBLISH, CHALLENGE, NOW)
                .unwrap();
            let bundle = vy_brev::verify_publication(&publication, origin, CHALLENGE)
                .unwrap()
                .bundle();
            let mut seal = |to: u8, recipient: &[u8], art: u8, approved: bool| {
                ada.mail.seal(
                    &ada.id,
                    origin,
                    Letter {
                        to,
                        recipient,
                        art,
                        text: b"x",
                        approved,
                    },
                    NOW,
                )
            };
            for art in [ART_TEXT, ART_DATA] {
                assert!(
                    matches!(seal(TO_BUNDLE, &bundle, art, false), Err(Refused::Yes(_))),
                    "{origin}: art {art} asks the user, as the other art does"
                );
            }
            let answer = seal(TO_BUNDLE, &bundle, first, true).unwrap();
            let session = sealed(&answer).0;
            for art in [then, first] {
                assert!(
                    seal(TO_SESSION, &session, art, false).is_ok(),
                    "{origin}: art {art} is sealed where the other art is"
                );
            }
        }
    }
}

/// SPEC-K.2.7: `msg_talk` tries the recipient as `msg_seal` does, a new
/// account needs the user's yes, and nothing is sealed or kept: the device
/// it names is the one the talk's first letter goes to.
#[test]
fn brev_wallet_a_talk_tries_the_recipient_and_seals_nothing() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let talk = |side: &mut Side, approved| {
        side.mail
            .talk(&side.id, ORIGIN, TO_BUNDLE, &bundle, approved, NOW)
    };
    assert!(matches!(talk(&mut ada, false), Err(Refused::Yes(p)) if p.name == "bosse"));
    let before = ada.mail.to_bytes();
    let (device, name, service) = talk(&mut ada, true).unwrap();
    assert_eq!(name, "bosse", "for the question before a forward");
    assert_eq!(service, bo.id.who().issuer);
    assert_eq!(*ada.mail.to_bytes(), *before, "nothing kept");
    let first = ada
        .mail
        .seal(
            &ada.id,
            ORIGIN,
            Letter {
                to: TO_BUNDLE,
                recipient: &bundle,
                art: ART_TEXT,
                text: b"hej",
                approved: true,
            },
            NOW,
        )
        .unwrap();
    let (session, to, envelope) = sealed(&first);
    assert_eq!(to, device);
    assert_eq!(bo.open(envelope).unwrap().text, b"hej");
    let again = ada
        .mail
        .talk(&ada.id, ORIGIN, TO_SESSION, &session, false, NOW);
    assert_eq!(
        again,
        Ok((device, name, service)),
        "a yes given, a session made"
    );
    let unknown = ada
        .mail
        .talk(&ada.id, ORIGIN, TO_SESSION, &[9; 16], true, NOW);
    assert_eq!(unknown, Err(Refused::Arg));
}

/// Granskning 0142, fynd B, SPEC-K.2.16: the first account of a forward
/// has the form a certificate gives an account, or the letter does not
/// open: the name is one `name_ok` takes, the service a host.
#[test]
fn a_forwards_first_account_is_a_name_as_a_certificate_has() {
    let long = "a".repeat(21);
    for name in [
        "ada",
        "cilla_2",
        "bo",
        "Anna",
        "1abc",
        "anna hos id",
        &long,
        "abc\u{202e}",
    ] {
        let text = [
            &[name.len() as u8][..],
            name.as_bytes(),
            b"\x0aid.exempel",
            b"hej",
        ]
        .concat();
        let first = vy_brev::payload::first_account(&text);
        assert_eq!(first.is_some(), crate::name_ok(name), "{name:?}");
    }
}
