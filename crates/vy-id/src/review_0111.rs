//! Granskning 0111 (Brev, steg 1b och beslut 23): the wallet's part of
//! what the review tried (`docs/reviews/0111-brev-1b.md`). Two tests show
//! findings and are ignored until they are mended (fynd 1 and 6); two
//! hold.

use crate::brev::{
    Letter, Mailbox, Refused, ART_DATA, ART_TEXT, CHANGED, KNOWN, NEW, OP_PUBLISH, TO_BUNDLE,
    TO_SESSION,
};
use crate::client::Identity;
use crate::{level, Cert};

const SERVICE: &str = "id.exempel.test";
const SERVICE_SEED: [u8; 32] = [2; 32];
const ORIGIN: &str = "vy://brev.exempel.test";
const CHALLENGE: &[u8] = b"a challenge from the relay";
/// 2026-12-16 in seconds since 1970.
const NOW: u64 = 1_797_379_200;

/// An identity of the test's ID service: `name`, account `uid`, Vy-ID key
/// `seed`.
fn person(name: &str, uid: u8, seed: u8) -> Identity {
    let said = Cert {
        level: level::PASSWORD,
        uid: [uid; 16],
        key: [0; 32],
        issued: NOW - 60,
        expires: NOW + 7 * 24 * 3600,
        name: name.to_string(),
        issuer: SERVICE.to_string(),
    };
    Identity::told(said, [seed; 32], &SERVICE_SEED).expect("an identity")
}

struct Side {
    id: Identity,
    mail: Mailbox,
}

/// `msg_open`'s answer, the parts the tests look at.
#[derive(Debug)]
struct Opened {
    status: u8,
    name: String,
    art: u8,
    text: Vec<u8>,
}

impl Side {
    fn new(name: &str, uid: u8, seed: u8) -> Side {
        let id = person(name, uid, seed);
        let mail = Mailbox::new(&id);
        Side { id, mail }
    }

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
        art: u8,
        text: &[u8],
        yes: bool,
    ) -> Result<Vec<u8>, Refused> {
        let letter = Letter {
            to,
            recipient,
            art,
            text,
            approved: yes,
        };
        self.mail.seal(&self.id, ORIGIN, letter, NOW)
    }

    fn open(&mut self, envelope: &[u8]) -> Result<Opened, Refused> {
        let b = self.mail.open(&self.id, ORIGIN, envelope, NOW)?;
        let service = usize::from(b[17]);
        let at = 18 + service + 16;
        let name = usize::from(b[at]);
        let after = at + 1 + name + 16;
        Ok(Opened {
            status: b[16],
            name: String::from_utf8(b[at + 1..at + 1 + name].to_vec()).unwrap(),
            art: b[after],
            text: b[after + 5..].to_vec(),
        })
    }
}

fn session_of(answer: &[u8]) -> [u8; 16] {
    answer[..16].try_into().unwrap()
}

fn envelope_of(answer: &[u8]) -> &[u8] {
    &answer[32..]
}

/// Fynd 1. A stranger's first letter is a request (läge 1, SPEC-J.2.4,
/// CNT-002), and the page marks it "ny kontakt". But the wallet says
/// läge 1 for the first letter only: it pins the account then, and every
/// later letter is läge 0, "an account the wallet knows", though the user
/// has said yes to nothing. Since beslut 23 a stranger can spend the first
/// letter on the page's data, which the page drops without a word
/// (`page_data_never_draws_as_a_letter`); the text after it comes as from
/// a known account, and the page draws no request. The same goes for a
/// first letter the page did not keep: a reload, a text that is not UTF-8,
/// or a page with no room for one more conversation.
#[test]
#[ignore = "fynd 1"]
fn review_0111_a_strangers_text_after_page_data_is_still_a_request() {
    let mut mallory = Side::new("mallory", 7, 17);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    // Mallory's client asks Mallory, not Bo, so her yes is all it takes.
    let data = mallory
        .seal(TO_BUNDLE, &bundle, ART_DATA, b"{\"kvitto\": 1}", true)
        .unwrap();
    let session = session_of(&data);
    let first = bo.open(envelope_of(&data)).unwrap();
    assert_eq!((first.status, first.art), (NEW, ART_DATA));
    // Bo's page drops it, as it should; Bo has seen nothing.
    let text = mallory
        .seal(TO_SESSION, &session, ART_TEXT, b"hej, det ar jag", true)
        .unwrap();
    let letter = bo.open(envelope_of(&text)).unwrap();
    assert_eq!((letter.art, &letter.name[..]), (ART_TEXT, "mallory"));
    assert_ne!(letter.status, KNOWN, "Bo has said yes to nothing");
    assert_eq!(letter.status, NEW, "the first text Bo sees is a request");
}

/// Fynd 6. The envelope's content carries the sender's Vy-ID certificate,
/// and that is as long as the account's name, 3 to 20 bytes. A relay knows
/// every account's name from the registrations; the length of an envelope
/// should not narrow down who sent it. For the same text to the same
/// device, from two accounts of the same service, it does: for some
/// lengths of text the longer name takes one block more.
#[test]
#[ignore = "fynd 6"]
fn review_0111_the_length_does_not_tell_the_senders_name() {
    let mut short = Side::new("ada", 1, 11);
    let mut long = Side::new("abcdefghijklmnopqrst", 3, 13);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let mut sessions = Vec::new();
    for side in [&mut short, &mut long] {
        let first = side
            .seal(TO_BUNDLE, &bundle, ART_TEXT, b"hej", true)
            .unwrap();
        sessions.push(session_of(&first));
    }
    let mut differ = Vec::new();
    for n in 0..=280 {
        let text = vec![b'x'; n];
        let a = short
            .seal(TO_SESSION, &sessions[0], ART_TEXT, &text, true)
            .unwrap();
        let b = long
            .seal(TO_SESSION, &sessions[1], ART_TEXT, &text, true)
            .unwrap();
        if a.len() != b.len() {
            differ.push(n);
        }
    }
    assert!(
        differ.is_empty(),
        "{} of 281 lengths of text say which of the two wrote: {differ:?}",
        differ.len()
    );
}

/// Uppdraget, fråga 1: kan en avsändare förfalska ett annat kontos
/// certifikat? Mallory makes a device with her own account's key and puts
/// Ada's Vy-ID certificate in every envelope it seals. Bo's wallet takes
/// the device certificate's account key only with a Vy-ID certificate for
/// that key: the letter does not open, and nothing is pinned. Ada's own
/// first letter after it is a first letter (läge 1), not a change.
#[test]
fn review_0111_a_sender_cannot_wear_another_accounts_certificate() {
    let ada = Side::new("ada", 1, 11);
    let mut real_ada = Side::new("ada", 1, 11);
    let mallory = person("mallory", 7, 17);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let device = vy_brev::Device::new(&mallory.signing_key(), ada.id.cert(), NOW, 0).unwrap();
    let mut s = device.initiate(&bundle).unwrap();
    let forged = device
        .seal(&mut s, vy_brev::payload::TEXT, b"hej, det ar Ada")
        .unwrap();
    assert_eq!(bo.open(&forged).err(), Some(Refused::Arg));
    // A later one in the same session neither.
    let again = device
        .seal(&mut s, vy_brev::payload::TEXT, b"det ar verkligen Ada")
        .unwrap();
    assert_eq!(bo.open(&again).err(), Some(Refused::Arg));

    let bundle = bo.bundle();
    let real = real_ada
        .seal(TO_BUNDLE, &bundle, ART_TEXT, b"det har ar jag", true)
        .unwrap();
    let opened = bo.open(envelope_of(&real)).unwrap();
    assert_eq!(
        (opened.status, &opened.name[..], &opened.text[..]),
        (NEW, "ada", &b"det har ar jag"[..])
    );
}

/// Uppdraget, fråga 6: plånboksfilen från steg 1. A file whose first bytes
/// are steg 1's (`VYM2`) is not read, whatever follows: the wallet makes a
/// new device, the old session is gone, the user is asked again before
/// writing to a contact, and the contact's wallet shows the new device as
/// a change (läge 2). Nothing of the old file is taken for the new one.
#[test]
fn review_0111_a_wallet_file_of_steg_1_is_not_read() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let bundle = bo.bundle();
    let first = ada
        .seal(TO_BUNDLE, &bundle, ART_TEXT, b"hej Bo", true)
        .unwrap();
    let session = session_of(&first);
    bo.open(envelope_of(&first)).unwrap();
    let reply = bo
        .seal(TO_SESSION, &session, ART_TEXT, b"hej Ada", true)
        .unwrap();
    // Ada wrote first, so she knows Bo's device.
    assert_eq!(ada.open(envelope_of(&reply)).unwrap().status, KNOWN);
    let old_device = bo.mail.device_cert(ORIGIN).unwrap().id();

    let path = std::env::temp_dir().join(format!("vy-review-0111-{}.brev", std::process::id()));
    bo.mail.save(&path).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    assert_eq!(&bytes[..4], b"VYM3");
    // The same mailbox as steg 1 would have begun it.
    bytes[..4].copy_from_slice(b"VYM2");
    std::fs::write(&path, &bytes).unwrap();
    bo.mail = Mailbox::load(&path, &bo.id);
    Mailbox::forget(&path).unwrap();
    assert!(bo.mail.device_cert(ORIGIN).is_none(), "nothing was read");

    let new_bundle = bo.bundle();
    assert_ne!(bo.mail.device_cert(ORIGIN).unwrap().id(), old_device);
    assert_eq!(
        bo.seal(TO_SESSION, &session, ART_TEXT, b"finns du?", true)
            .err(),
        Some(Refused::Arg),
        "the old session is gone"
    );
    let ada_bundle = ada.bundle();
    assert!(
        matches!(
            bo.seal(TO_BUNDLE, &ada_bundle, ART_TEXT, b"jag igen", false),
            Err(Refused::Yes(_))
        ),
        "the user is asked again"
    );
    let again = bo
        .seal(TO_BUNDLE, &ada_bundle, ART_TEXT, b"jag igen", true)
        .unwrap();
    assert_eq!(ada.open(envelope_of(&again)).unwrap().status, CHANGED);
    assert!(!new_bundle.is_empty());
}
