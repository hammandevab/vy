//! Granskning 0109 (Brev, steg 1): the wallet's part of what the review
//! tried. Two tests show findings and are ignored until they are mended
//! (`docs/reviews/0109-brev.md`, fynd 1 and 2); the third holds.

use crate::brev::{
    Letter, Mailbox, Peer, Refused, ART_TEXT, CHANGED, OP_PUBLISH, TO_BUNDLE, TO_SESSION,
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
/// `seed`. Two identities with the same three are the same account with
/// the same key: what a second computer has after a login, and what
/// whoever has the password can fetch from the service.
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

impl Side {
    fn new(name: &str, uid: u8, seed: u8) -> Side {
        let id = person(name, uid, seed);
        let mail = Mailbox::new(&id);
        Side { id, mail }
    }

    /// The device's publication as the relay keeps it.
    fn published(&mut self) -> vy_brev::Published {
        let publication = self
            .mail
            .device(&self.id, ORIGIN, OP_PUBLISH, CHALLENGE, NOW)
            .unwrap();
        vy_brev::verify_publication(&publication, ORIGIN, CHALLENGE).unwrap()
    }

    fn bundle(&mut self) -> Vec<u8> {
        self.published().bundle()
    }

    fn seal(
        &mut self,
        to: u8,
        recipient: &[u8],
        text: &[u8],
        yes: bool,
    ) -> Result<Vec<u8>, Refused> {
        let letter = Letter {
            to,
            recipient,
            art: ART_TEXT,
            text,
            approved: yes,
        };
        self.mail.seal(&self.id, ORIGIN, letter, NOW)
    }

    /// `msg_open`: the status byte and the text, or why not.
    fn open(&mut self, envelope: &[u8]) -> Result<(u8, Vec<u8>), Refused> {
        let b = self.mail.open(&self.id, ORIGIN, envelope, NOW)?;
        let service = usize::from(b[17]);
        let name = usize::from(b[18 + service + 16]);
        // Since beslut 23 the letter's art comes after the device.
        let text = 18 + service + 16 + 1 + name + 16 + 1 + 4;
        Ok((b[16], b[text..].to_vec()))
    }
}

fn session_of(answer: &[u8]) -> [u8; 16] {
    answer[..16].try_into().unwrap()
}

fn envelope_of(answer: &[u8]) -> &[u8] {
    &answer[32..]
}

/// Ada and Bo with a session both ways: its id.
fn talking(ada: &mut Side, bo: &mut Side) -> [u8; 16] {
    let bundle = bo.bundle();
    let first = ada.seal(TO_BUNDLE, &bundle, b"hej Bo", true).unwrap();
    let session = session_of(&first);
    bo.open(envelope_of(&first)).unwrap();
    let reply = bo.seal(TO_SESSION, &session, b"hej Ada", true).unwrap();
    ada.open(envelope_of(&reply)).unwrap();
    session
}

/// Fynd 1. The threat analysis (point 2), beslut 9 and the README's IAM-012
/// say that a new device of an account is seen by its contacts as a key
/// change. The wallet pins the account's Vy-ID key, not the device: a
/// device that the same key certifies, on another computer or made by
/// whoever has the password (which fetches the key from the service), is
/// written to and read from without a question and without a word.
#[test]
fn review_0109_a_new_device_of_a_known_account_is_shown() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    talking(&mut ada, &mut bo);

    // The same account and key, a device of its own.
    let mut other = Side::new("bosse", 2, 12);
    let other_bundle = other.bundle();
    assert_ne!(
        other.mail.device_cert(ORIGIN).unwrap().id(),
        bo.mail.device_cert(ORIGIN).unwrap().id()
    );
    // A letter from it.
    let ada_bundle = ada.bundle();
    let from_other = other
        .seal(TO_BUNDLE, &ada_bundle, b"det ar jag", true)
        .unwrap();
    let (status, text) = ada.open(envelope_of(&from_other)).unwrap();
    assert_eq!(&text[..], b"det ar jag");
    // The relay now hands this device out for "bosse" (a new device
    // replaces the old, beslut 9). Ada's page writes to it.
    let to_other = ada.seal(TO_BUNDLE, &other_bundle, b"till vem?", false);
    let asked = matches!(to_other, Err(Refused::Yes(Peer { changed: true, .. })));
    assert!(
        status == CHANGED && asked,
        "a letter from a new device of bosse opens with status {status} (CHANGED is {CHANGED}), \
         and a letter to it is sealed without a question: {}",
        !asked
    );
}

/// Fynd 2. A wallet keeps at most 256 sessions for an origin, and the one
/// used longest ago goes (`MAX_SESSIONS`). One account can mint as many
/// devices as it likes, and a relay takes a first letter from anyone:
/// 256 first letters from one stranger's devices, which the page opens
/// without asking anyone, push out Ada's session with Bo. His next letter
/// does not open, and Ada cannot write in the session any more.
#[test]
fn review_0109_one_account_cannot_push_out_every_session() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let session = talking(&mut ada, &mut bo);

    let mallory = person("mallory", 3, 13);
    let mut ada_published = ada.published();
    for i in 0..crate::brev::MAX_SESSIONS {
        let device = vy_brev::Device::new(&mallory.signing_key(), mallory.cert(), NOW, 0).unwrap();
        let mut s = device.initiate(&ada_published.bundle()).unwrap();
        let envelope = device.seal(&mut s, crate::brev::ART_TEXT, b"hej").unwrap();
        assert!(ada.open(&envelope).is_ok(), "first letter {i}");
    }
    let later = bo.seal(TO_SESSION, &session, b"syns jag?", false).unwrap();
    assert_eq!(
        ada.open(envelope_of(&later)).map(|(_, t)| t),
        Ok(b"syns jag?".to_vec()),
        "Bo's next letter in the session"
    );
    assert!(ada.seal(TO_SESSION, &session, b"och du?", false).is_ok());
}

/// What the threat analysis says of point 5 and 8, through the wallet as a
/// page reaches it: a letter seen before, a changed byte, a letter for
/// another device (also with its recipient changed to that device) and a
/// gap of more than 1 000 keys are refused with `E_ARG` and change
/// nothing; the letters that should open still do.
#[test]
fn review_0109_the_wallet_refuses_a_replay_a_change_a_wrong_recipient_and_a_long_gap() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let mut cyrus = Side::new("cyrus", 4, 14);
    cyrus.bundle();
    let cyrus_device = cyrus.mail.device_cert(ORIGIN).unwrap().id();

    let bundle = bo.bundle();
    let first = ada.seal(TO_BUNDLE, &bundle, b"ett", true).unwrap();
    let session = session_of(&first);
    // To another device: not opened there, nor with its recipient changed.
    assert_eq!(cyrus.open(envelope_of(&first)), Err(Refused::Arg));
    let mut readdressed = envelope_of(&first).to_vec();
    readdressed[2..18].copy_from_slice(&cyrus_device);
    assert_eq!(cyrus.open(&readdressed), Err(Refused::Arg));
    // A changed byte, anywhere: not opened, and the real one still is.
    let whole = envelope_of(&first).to_vec();
    for at in [1, 20, 60, 100, 150, whole.len() / 2, whole.len() - 1] {
        let mut changed = whole.clone();
        changed[at] ^= 0x01;
        assert_eq!(bo.open(&changed), Err(Refused::Arg), "byte {at}");
    }
    assert_eq!(bo.open(&whole).unwrap().1, b"ett");
    // Seen before.
    assert_eq!(bo.open(&whole), Err(Refused::Arg));

    // A gap: letters 1 to 1 002 of Ada's chain, the last first.
    let letters: Vec<Vec<u8>> = (0..1002u32)
        .map(|n| {
            let a = ada
                .seal(TO_SESSION, &session, &n.to_le_bytes(), false)
                .unwrap();
            envelope_of(&a).to_vec()
        })
        .collect();
    assert_eq!(
        bo.open(&letters[1001]),
        Err(Refused::Arg),
        "1 001 keys to skip"
    );
    assert_eq!(bo.open(&letters[0]).unwrap().1, 0u32.to_le_bytes());
    assert_eq!(
        bo.open(&letters[1001]).unwrap().1,
        1001u32.to_le_bytes(),
        "1 000 to skip from there"
    );
    assert_eq!(bo.open(&letters[500]).unwrap().1, 500u32.to_le_bytes());
    assert_eq!(
        bo.open(&letters[500]),
        Err(Refused::Arg),
        "a skipped key, once"
    );
    // The session goes on both ways.
    let reply = bo.seal(TO_SESSION, &session, b"svar", true).unwrap();
    assert_eq!(ada.open(envelope_of(&reply)).unwrap().1, b"svar");
}
