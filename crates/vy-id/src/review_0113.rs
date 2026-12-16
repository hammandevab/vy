//! Granskning 0113 (Brev på main, PR #68): the wallet's part of question 2
//! in `docs/reviews/0113-brev-pa-main.md`, whether another site can use
//! the relay. One test, which holds.

use crate::brev::{Letter, Mailbox, CHANGED, KNOWN, NEW, OP_PUBLISH, TO_BUNDLE, TO_SESSION};
use crate::client::Identity;
use crate::{level, Cert};

const SERVICE: &str = "vy-production.exempel.test";
const SERVICE_SEED: [u8; 32] = [2; 32];
/// The site the relay is on.
const HERE: &str = "vy://vy-production.exempel.test";
/// Another site, whose page names this site's relay under `net`.
const ELSEWHERE: &str = "vy://annan.exempel.test";
const CHALLENGE: &[u8] = b"a challenge from the relay";
/// 2026-12-16 in seconds since 1970.
const NOW: u64 = 1_797_379_200;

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

    fn bundle(&mut self, origin: &str) -> Vec<u8> {
        let publication = self
            .mail
            .device(&self.id, origin, OP_PUBLISH, CHALLENGE, NOW)
            .unwrap();
        vy_brev::verify_publication(&publication, origin, CHALLENGE)
            .unwrap()
            .bundle()
    }

    /// Sealed at `origin` with the user's yes: the session and the envelope.
    fn seal(&mut self, origin: &str, to: u8, recipient: &[u8], text: &[u8]) -> ([u8; 16], Vec<u8>) {
        let letter = Letter {
            to,
            recipient,
            art: crate::brev::ART_TEXT,
            text,
            approved: true,
        };
        let a = self.mail.seal(&self.id, origin, letter, NOW).unwrap();
        (a[..16].try_into().unwrap(), a[32..].to_vec())
    }

    /// Opened at `origin`: the session and the läge.
    fn open(&mut self, origin: &str, envelope: &[u8]) -> ([u8; 16], u8) {
        let b = self.mail.open(&self.id, origin, envelope, NOW).unwrap();
        (b[..16].try_into().unwrap(), b[16])
    }
}

/// Uppdraget, fråga 2. A page of another site can name this site's relay
/// under `net`, fetch Bo's bundle with `keys` and hand its envelopes to
/// `send`, as anybody can. When Ada says yes to Brev there too, her wallet
/// seals from the device it made for that origin (SPEC-J.2.7), not from
/// the one Bo knows: Bo's wallet opens the letter as from a new device of
/// Ada's (läge 2, "ny enhet, bekräfta"), and a stranger's letter from
/// there is a request (läge 1). A letter made elsewhere never comes in as
/// one of the conversation Bo knows, nor as known.
#[test]
fn review_0113_a_letter_from_another_site_is_a_new_device_here() {
    let mut ada = Side::new("ada", 1, 11);
    let mut bo = Side::new("bosse", 2, 12);
    let mut cy = Side::new("cyrus", 3, 13);
    // Ada and Bo write to each other here: Bo has said yes to Ada. Each
    // bundle has a one-time prekey of its own, as `keys` hands them out.
    let (_, first) = ada.seal(HERE, TO_BUNDLE, &bo.bundle(HERE), b"hej Bo");
    let (session, lage) = bo.open(HERE, &first);
    assert_eq!(lage, NEW);
    let (_, answer) = bo.seal(HERE, TO_SESSION, &session, b"hej Ada");
    ada.open(HERE, &answer);
    let (_, again) = ada.seal(HERE, TO_SESSION, &session, b"hur mar du");
    assert_eq!(bo.open(HERE, &again).1, KNOWN);

    // From the other site, to the same relay's bundle of Bo's.
    let (_, elsewhere) = ada.seal(ELSEWHERE, TO_BUNDLE, &bo.bundle(HERE), b"det ar jag, Ada");
    let (other, lage) = bo.open(HERE, &elsewhere);
    assert_eq!(lage, CHANGED, "a new device of Ada's");
    assert_ne!(other, session, "not the conversation Bo knows");
    let (_, stranger) = cy.seal(ELSEWHERE, TO_BUNDLE, &bo.bundle(HERE), b"hej");
    assert_eq!(bo.open(HERE, &stranger).1, NEW);
    // The conversation Bo knows goes on, but Ada's account is one whose
    // device has changed until Bo writes to it again (SPEC-J.2.4): her
    // letters from here are läge 2 too. Ada, by using Brev on another
    // site, makes Bo see "ny enhet" for her; nobody else can.
    let (_, later) = ada.seal(HERE, TO_SESSION, &session, b"samma som forut");
    assert_eq!(bo.open(HERE, &later), (session, CHANGED));
}
