//! The spike's tests (docs/brev/README.md, "Steg 0"): a round trip, out
//! of order, a replay, a changed byte, the cap on skipped keys, secrets
//! wiped on drop, a wrong recipient, and a property test over random
//! envelopes and random deliveries with std alone.

use crate::envelope::{KIND_MESSAGE, KIND_PREKEY, MAX_ENVELOPE};
use crate::keys::{random, wiped, KeyPair, Secret};
use crate::*;
use ed25519_dalek::SigningKey;
use zeroize::ZeroizeOnDrop;

const ORIGIN: &str = "vy://brev.exempel.test";
const CHALLENGE: &[u8] = b"a fresh challenge from the relay";
/// 2026-12-16 in seconds since 1970.
const NOW: u64 = 1_797_379_200;

fn account() -> SigningKey {
    SigningKey::from_bytes(&random::<32>().unwrap().0)
}

/// A device of a new account, its Vy-ID certificate stood in for by
/// `name`'s bytes.
fn device(name: &str, one_time: usize) -> Device {
    Device::new(&account(), name.as_bytes(), NOW, one_time).unwrap()
}

/// What the relay keeps of `d`, as it would after a publication.
fn published(d: &mut Device) -> Published {
    let publication = d.publication(ORIGIN, CHALLENGE).unwrap();
    verify_publication(&publication, ORIGIN, CHALLENGE).unwrap()
}

/// Ada writes first to Bo: their devices, and both sessions after Bo has
/// opened Ada's first message.
fn pair() -> (Device, Device, Session, Session) {
    let ada = device("ada", 2);
    let mut bo = device("bo", 2);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = a.seal(b"hej Bo").unwrap();
    let (b, text) = bo.accept(&first).unwrap();
    assert_eq!(&text[..], b"hej Bo");
    (ada, bo, a, b)
}

/// A small deterministic generator for the property tests: xorshift64*.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i + 1));
        }
    }
}

#[test]
fn a_round_trip_both_ways() {
    let (ada, bo, mut a, mut b) = pair();
    assert_eq!(a.id(), b.id());
    assert_eq!(a.peer(), bo.cert());
    assert_eq!(b.peer(), ada.cert());
    assert_eq!(a.peer_account_cert(), b"bo");
    assert_eq!(b.peer_account_cert(), b"ada");
    assert!(!a.answered() && b.answered());

    // Until Bo answers, every message Ada sends is a first message.
    let again = a.seal(b"en till").unwrap();
    assert_eq!(again[1], KIND_PREKEY);
    assert_eq!(&b.open(&again).unwrap()[..], b"en till");

    let reply = b.seal(b"hej Ada").unwrap();
    assert_eq!(reply[1], KIND_MESSAGE);
    assert_eq!(&a.open(&reply).unwrap()[..], b"hej Ada");
    assert!(a.answered());

    // Turns back and forth, each a step of the DH ratchet, and runs in
    // one direction; an empty text and the longest text go too.
    for turn in 0..6 {
        for i in 0..turn {
            let text = format!("Ada {turn} {i}");
            let e = a.seal(text.as_bytes()).unwrap();
            assert_eq!(e[1], KIND_MESSAGE);
            assert_eq!(&b.open(&e).unwrap()[..], text.as_bytes());
        }
        let e = b.seal(format!("Bo {turn}").as_bytes()).unwrap();
        assert_eq!(&a.open(&e).unwrap()[..], format!("Bo {turn}").as_bytes());
    }
    let e = a.seal(b"").unwrap();
    assert_eq!(&b.open(&e).unwrap()[..], b"");
    let long = vec![0x61; MAX_PLAINTEXT];
    let e = a.seal(&long).unwrap();
    assert!(e.len() <= MAX_ENVELOPE);
    assert_eq!(&b.open(&e).unwrap()[..], &long[..]);
    assert_eq!(a.seal(&vec![0; MAX_PLAINTEXT + 1]), Err(Error::TooLarge));
}

#[test]
fn a_round_trip_without_a_one_time_prekey() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut at_relay = published(&mut bo);
    assert!(at_relay.one_time.is_empty());
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let (mut b, text) = bo.accept(&a.seal(b"utan engangsnyckel").unwrap()).unwrap();
    assert_eq!(&text[..], b"utan engangsnyckel");
    assert_eq!(&a.open(&b.seal(b"ok").unwrap()).unwrap()[..], b"ok");
}

#[test]
fn padding_hides_the_length_within_a_block() {
    let (_, _, mut a, mut b) = pair();
    a.open(&b.seal(b"svar").unwrap()).unwrap();
    let short = a.seal(b"ja").unwrap();
    let longer = a.seal(&[b'x'; 100]).unwrap();
    let block = a.seal(&[b'y'; PAD_BLOCK]).unwrap();
    assert_eq!(short.len(), longer.len());
    // A later message's header: version, kind, recipient, session, ratchet
    // key, PN, N and the length: 78 bytes. Then whole blocks and a tag.
    assert_eq!((short.len() - 78 - 16) % PAD_BLOCK, 0);
    assert_eq!(block.len(), short.len() + PAD_BLOCK);
    assert_eq!(&b.open(&block).unwrap()[..], &[b'y'; PAD_BLOCK][..]);
    assert_eq!(&b.open(&short).unwrap()[..], b"ja");
    assert_eq!(&b.open(&longer).unwrap()[..], &[b'x'; 100][..]);
}

#[test]
fn out_of_order_delivery() {
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let mut rng = Rng(0x5eed_0001);

    // Ten first messages, the third arriving first: it sets up the session,
    // and the other nine open in it.
    let first: Vec<Vec<u8>> = (0..10)
        .map(|i| a.seal(format!("a{i}").as_bytes()).unwrap())
        .collect();
    let (mut b, text) = bo.accept(&first[3]).unwrap();
    assert_eq!(&text[..], b"a3");
    let mut order: Vec<usize> = (0..10).filter(|i| *i != 3).collect();
    rng.shuffle(&mut order);
    for i in order {
        assert_eq!(&b.open(&first[i]).unwrap()[..], format!("a{i}").as_bytes());
    }
    assert_eq!(b.skipped_len(), 0);

    // Across chains: Ada's old chain arrives after Bo's answer and her new
    // chain, each run shuffled.
    let old: Vec<Vec<u8>> = (0..5)
        .map(|i| a.seal(format!("old{i}").as_bytes()).unwrap())
        .collect();
    let answer = b.seal(b"svar").unwrap();
    assert_eq!(&a.open(&answer).unwrap()[..], b"svar");
    let new: Vec<Vec<u8>> = (0..5)
        .map(|i| a.seal(format!("new{i}").as_bytes()).unwrap())
        .collect();
    let mut all: Vec<(usize, bool)> = (0..5)
        .map(|i| (i, false))
        .chain((0..5).map(|i| (i, true)))
        .collect();
    rng.shuffle(&mut all);
    for (i, is_new) in all {
        let (e, text) = if is_new {
            (&new[i], format!("new{i}"))
        } else {
            (&old[i], format!("old{i}"))
        };
        assert_eq!(&b.open(e).unwrap()[..], text.as_bytes());
    }
    assert_eq!(b.skipped_len(), 0, "every skipped key was used and wiped");
}

#[test]
fn a_replay_is_rejected() {
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = a.seal(b"forsta").unwrap();
    let (mut b, _) = bo.accept(&first).unwrap();

    // The first message again: the device has taken its base key, and the
    // session has used its key.
    assert_eq!(bo.accept(&first).err(), Some(Error::Replay));
    assert_eq!(b.open(&first).err(), Some(Error::OldMessage));

    let m1 = a.seal(b"ett").unwrap();
    let m2 = a.seal(b"tva").unwrap();
    let m3 = a.seal(b"tre").unwrap();
    // In order, then again.
    assert_eq!(&b.open(&m1).unwrap()[..], b"ett");
    assert_eq!(b.open(&m1).err(), Some(Error::OldMessage));
    // A skipped key opens its message once.
    assert_eq!(&b.open(&m3).unwrap()[..], b"tre");
    assert_eq!(b.skipped_len(), 1);
    assert_eq!(&b.open(&m2).unwrap()[..], b"tva");
    assert_eq!(b.skipped_len(), 0);
    assert_eq!(b.open(&m2).err(), Some(Error::OldMessage));
    assert_eq!(b.open(&m3).err(), Some(Error::OldMessage));

    // Nothing of that changed the session.
    let reply = b.seal(b"fortfarande hel").unwrap();
    assert_eq!(&a.open(&reply).unwrap()[..], b"fortfarande hel");
    assert_eq!(a.open(&reply).err(), Some(Error::OldMessage));
    let next = a.seal(b"och vidare").unwrap();
    assert_eq!(&b.open(&next).unwrap()[..], b"och vidare");
}

/// Every bit of `envelope` flipped, one at a time: `open` never takes one.
fn every_flip_fails(envelope: &[u8], mut open: impl FnMut(&[u8]) -> Result<(), Error>) {
    let mut changed = envelope.to_vec();
    for i in 0..envelope.len() {
        for bit in [0x01u8, 0x80] {
            changed[i] ^= bit;
            assert!(open(&changed).is_err(), "byte {i} bit {bit:#x} was taken");
            changed[i] ^= bit;
        }
    }
}

#[test]
fn a_tampered_byte_is_rejected() {
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();

    // A first message: no changed byte opens, none uses up the one-time
    // prekey, and the true message opens after all of them.
    let first = a.seal(b"orord").unwrap();
    let ids = bo.one_time_ids();
    every_flip_fails(&first, |e| bo.accept(e).map(|_| ()));
    assert_eq!(bo.one_time_ids(), ids);
    let (mut b, text) = bo.accept(&first).unwrap();
    assert_eq!(&text[..], b"orord");
    assert!(bo.one_time_ids().is_empty());

    // A later message, in each direction.
    let reply = b.seal(b"svar").unwrap();
    every_flip_fails(&reply, |e| a.open(e).map(|_| ()));
    assert_eq!(&a.open(&reply).unwrap()[..], b"svar");
    let later = a.seal(b"senare").unwrap();
    every_flip_fails(&later, |e| b.open(e).map(|_| ()));
    assert_eq!(&b.open(&later).unwrap()[..], b"senare");

    // Cut short or made longer.
    let next = a.seal(b"langd").unwrap();
    for len in 0..next.len() {
        assert!(b.open(&next[..len]).is_err(), "cut at {len}");
    }
    let mut longer = next.clone();
    longer.push(0);
    assert_eq!(b.open(&longer).err(), Some(Error::Malformed));
    assert_eq!(&b.open(&next).unwrap()[..], b"langd");
}

/// The one who writes first begins with the peer's signed prekey as the
/// peer's ratchet key, and no receiving chain. A relay knows that key (it
/// is in the bundle) and the session's id: a message under it must be
/// refused, not taken for one in a chain that does not exist.
#[test]
fn a_message_under_the_signed_prekey_is_refused() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut at_relay = published(&mut bo);
    let bundle = at_relay.bundle();
    let mut a = ada.initiate(&bundle).unwrap();
    let (mut b, _) = bo.accept(&a.seal(b"hej").unwrap()).unwrap();
    // The signed prekey's key in the bundle: after the version, the Vy-ID
    // certificate with its length, the device certificate and the id.
    let at = 1 + 2 + b"bo".len() + DeviceCert::LEN + 4;
    let signed: [u8; 32] = bundle[at..at + 32].try_into().unwrap();
    let mut forged = b.seal(b"svar").unwrap();
    // A later message: the ratchet key follows the common part (18 bytes)
    // and the session's id.
    forged[34..66].copy_from_slice(&signed);
    assert!(a.open(&forged).is_err());
    // And the session is as it was.
    let reply = b.seal(b"svar igen").unwrap();
    assert_eq!(&a.open(&reply).unwrap()[..], b"svar igen");
}

#[test]
fn skipped_message_keys_are_capped() {
    let (_, _, mut a, mut b) = pair();
    let reply = b.seal(b"svar").unwrap();
    a.open(&reply).unwrap();

    // MAX_SKIP + 2 messages: the last would skip MAX_SKIP + 1 keys.
    let sent: Vec<Vec<u8>> = (0..=MAX_SKIP + 1)
        .map(|i| a.seal(&i.to_le_bytes()).unwrap())
        .collect();
    assert_eq!(
        b.open(sent.last().unwrap()).err(),
        Some(Error::TooManySkipped)
    );
    assert_eq!(
        b.skipped_len(),
        0,
        "a message that does not open changes nothing"
    );

    // The one before skips exactly MAX_SKIP and opens.
    let at = MAX_SKIP as usize;
    assert_eq!(
        &b.open(&sent[at]).unwrap()[..],
        &(MAX_SKIP).to_le_bytes()[..]
    );
    assert_eq!(b.skipped_len(), MAX_SKIP as usize);
    assert_eq!(
        &b.open(&sent[at + 1]).unwrap()[..],
        &(MAX_SKIP + 1).to_le_bytes()[..]
    );

    // A new chain that skips again: the store keeps at most MAX_SKIPPED,
    // and the oldest keys are the ones that go.
    a.open(&b.seal(b"vidare").unwrap()).unwrap();
    let more: Vec<Vec<u8>> = (0..600u32)
        .map(|i| a.seal(&i.to_le_bytes()).unwrap())
        .collect();
    assert_eq!(&b.open(&more[599]).unwrap()[..], &599u32.to_le_bytes()[..]);
    assert_eq!(b.skipped_len(), MAX_SKIPPED);
    assert!(b.open(&sent[0]).is_err(), "the oldest skipped key is gone");
    assert_eq!(
        &b.open(&sent[at - 1]).unwrap()[..],
        &(MAX_SKIP - 1).to_le_bytes()[..]
    );
    assert_eq!(&b.open(&more[0]).unwrap()[..], &0u32.to_le_bytes()[..]);
    assert_eq!(b.skipped_len(), MAX_SKIPPED - 2);
}

#[test]
fn keys_are_wiped_on_drop() {
    fn wiped_on_drop<T: ZeroizeOnDrop>() {}
    wiped_on_drop::<Secret<32>>();
    wiped_on_drop::<KeyPair>();
    wiped_on_drop::<Session>();
    wiped_on_drop::<Device>();
    wiped_on_drop::<SigningKey>();

    // A session with skipped keys: dropping it wipes every secret byte it
    // holds, each where it lies (`wiped::count` asserts they are zero).
    let (ada, bo, mut a, mut b) = pair();
    let skipped: Vec<Vec<u8>> = (0..5).map(|i| a.seal(&[i]).unwrap()).collect();
    b.open(&skipped[4]).unwrap();
    assert_eq!(b.skipped_len(), 4);
    let held = b.secret_len();
    assert_eq!(held, 32 * (4 + 4));
    let before = wiped::total();
    drop(b);
    assert_eq!(wiped::total() - before, held);

    let held = a.secret_len();
    let before = wiped::total();
    drop(a);
    assert_eq!(wiped::total() - before, held);

    // A device: its signing key, identity key, signed prekey and every
    // one-time prekey it holds.
    for d in [ada, bo] {
        let held = d.secret_len();
        assert!(held >= 32 * 3);
        let before = wiped::total();
        drop(d);
        assert_eq!(wiped::total() - before, held);
    }
}

#[test]
fn a_wrong_recipient_cannot_open() {
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut cy = device("cy", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = a.seal(b"bara for Bo").unwrap();

    // Cy is not the recipient.
    assert_eq!(cy.accept(&first).err(), Some(Error::WrongRecipient));
    // Addressed to Cy instead: Cy holds prekeys with the same ids, and
    // X3DH with Cy's keys gives another secret.
    let mut readdressed = first.clone();
    readdressed[2..18].copy_from_slice(&cy.id());
    assert_eq!(cy.accept(&readdressed).err(), Some(Error::Decrypt));
    let (mut b, _) = bo.accept(&first).unwrap();

    // A session of Cy's with Ada: Bo's envelopes are neither for its
    // device nor for its session.
    let mut cy_at_relay = published(&mut cy);
    let mut a2 = ada.initiate(&cy_at_relay.bundle()).unwrap();
    let (mut c, _) = cy.accept(&a2.seal(b"hej Cy").unwrap()).unwrap();
    let to_bo = a.seal(b"bara for Bo igen").unwrap();
    assert_eq!(c.open(&to_bo).err(), Some(Error::WrongRecipient));
    let mut to_cy_device = to_bo.clone();
    to_cy_device[2..18].copy_from_slice(&cy.id());
    assert_eq!(c.open(&to_cy_device).err(), Some(Error::WrongSession));
    let reply = b.seal(b"svar till Ada").unwrap();
    assert_eq!(a2.open(&reply).err(), Some(Error::WrongSession));
    assert_eq!(&b.open(&to_bo).unwrap()[..], b"bara for Bo igen");
    assert_eq!(&a.open(&reply).unwrap()[..], b"svar till Ada");
}

#[test]
fn a_one_time_prekey_is_used_once() {
    let ada = device("ada", 0);
    let cy = device("cy", 0);
    let mut bo = device("bo", 3);
    let mut at_relay = published(&mut bo);
    assert_eq!(at_relay.one_time.len(), 3);
    // The relay hands each one-time prekey out once, then none.
    let bundles: Vec<Vec<u8>> = (0..4).map(|_| at_relay.bundle()).collect();
    assert!(at_relay.one_time.is_empty());
    assert_ne!(bundles[0], bundles[1]);
    assert_eq!(bundles[3].last(), Some(&0), "no one-time prekey left");

    let mut a = ada.initiate(&bundles[0]).unwrap();
    bo.accept(&a.seal(b"ett").unwrap()).unwrap();
    assert_eq!(bo.one_time_ids().len(), 2);
    // A relay that handed the same key out twice: the second first message
    // names a key Bo no longer holds.
    let mut c = cy.initiate(&bundles[0]).unwrap();
    assert_eq!(
        bo.accept(&c.seal(b"tva").unwrap()).err(),
        Some(Error::UnknownPreKey)
    );
    // Without a one-time prekey X3DH still goes.
    let mut c = cy.initiate(&bundles[3]).unwrap();
    assert!(bo.accept(&c.seal(b"tre").unwrap()).is_ok());

    // Refilled keys are published once: the next publication has only the
    // new ones.
    bo.refill(2).unwrap();
    let again = published(&mut bo);
    let ids: Vec<u32> = again.one_time.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, vec![4, 5]);
}

#[test]
fn a_rotated_signed_prekey_still_takes_messages_on_their_way() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut at_relay = published(&mut bo);
    let bundle = at_relay.bundle();
    let mut a1 = ada.initiate(&bundle).unwrap();
    let mut a2 = ada.initiate(&bundle).unwrap();
    let on_the_way = a1.seal(b"pa vag").unwrap();
    let late = a2.seal(b"sen").unwrap();
    bo.rotate_signed_prekey().unwrap();
    assert!(bo.accept(&on_the_way).is_ok());
    bo.rotate_signed_prekey().unwrap();
    assert_eq!(bo.accept(&late).err(), Some(Error::UnknownPreKey));
}

#[test]
fn a_publication_holds_only_for_its_relay_and_challenge() {
    let mut bo = device("bo", 2);
    let publication = bo.publication(ORIGIN, CHALLENGE).unwrap();
    let at_relay = verify_publication(&publication, ORIGIN, CHALLENGE).unwrap();
    assert_eq!(at_relay.cert, *bo.cert());
    assert_eq!(at_relay.account_cert, b"bo");
    assert_eq!(
        verify_publication(&publication, "vy://annan.test", CHALLENGE).err(),
        Some(Error::Signature)
    );
    assert_eq!(
        verify_publication(&publication, ORIGIN, b"an old challenge").err(),
        Some(Error::Signature)
    );
    every_flip_fails(&publication, |p| {
        verify_publication(p, ORIGIN, CHALLENGE).map(|_| ())
    });
    assert_eq!(
        verify_publication(&publication, "", CHALLENGE).err(),
        Some(Error::TooLarge)
    );
    assert_eq!(
        verify_publication(&publication, ORIGIN, &[0; MAX_CHALLENGE + 1]).err(),
        Some(Error::TooLarge)
    );
    // A bundle with a changed byte in what is signed does not start a
    // session. X3DH does not sign a one-time prekey (section 3.2): a relay
    // that changes one makes a session whose first message the device
    // refuses, without using up its key.
    let mut at_relay = at_relay;
    let bundle = at_relay.bundle();
    let ada = device("ada", 0);
    // The Vy-ID certificate (after the version and its length) is not
    // signed by the device: it carries the ID service's own signature,
    // which the wallet checks with `vy_id::verify_cert`, with its key
    // against the device certificate's account key. Everything else up to
    // the one-time prekey is signed here.
    let vy_id_cert = 3..3 + b"bo".len();
    let signed = bundle.len() - (1 + 4 + 32);
    let mut changed = bundle.clone();
    for i in (0..signed).filter(|i| !vy_id_cert.contains(i)) {
        for bit in [0x01u8, 0x80] {
            changed[i] ^= bit;
            assert!(
                ada.initiate(&changed).is_err(),
                "byte {i} bit {bit:#x} was taken"
            );
            changed[i] ^= bit;
        }
    }
    for i in signed + 1..bundle.len() {
        let mut changed = bundle.clone();
        changed[i] ^= 1;
        let ids = bo.one_time_ids();
        if let Ok(mut a) = ada.initiate(&changed) {
            let err = bo.accept(&a.seal(b"x").unwrap()).err();
            assert!(
                matches!(err, Some(Error::Decrypt | Error::UnknownPreKey)),
                "byte {i}: {err:?}"
            );
        }
        assert_eq!(bo.one_time_ids(), ids);
    }
}

#[test]
fn a_proof_holds_only_for_its_device_relay_and_challenge() {
    let bo = device("bo", 0);
    let cy = device("cy", 0);
    let proof = bo.prove(ORIGIN, CHALLENGE).unwrap();
    assert_eq!(proof.len(), DEVICE_ID + 64);
    assert!(verify_proof(bo.cert(), ORIGIN, CHALLENGE, &proof));
    assert!(!verify_proof(cy.cert(), ORIGIN, CHALLENGE, &proof));
    assert!(!verify_proof(
        bo.cert(),
        "vy://annan.test",
        CHALLENGE,
        &proof
    ));
    assert!(!verify_proof(bo.cert(), ORIGIN, b"another", &proof));
    let mut changed = proof.clone();
    for i in 0..proof.len() {
        changed[i] ^= 1;
        assert!(
            !verify_proof(bo.cert(), ORIGIN, CHALLENGE, &changed),
            "byte {i}"
        );
        changed[i] ^= 1;
    }
    assert!(!verify_proof(bo.cert(), ORIGIN, CHALLENGE, &proof[..79]));
}

#[test]
fn a_device_certificate_holds_only_for_its_account() {
    let bo = device("bo", 0);
    let bytes = bo.cert().to_bytes();
    assert_eq!(DeviceCert::verify(&bytes), Ok(*bo.cert()));
    let mut other = bytes;
    other[1..33].copy_from_slice(&account().verifying_key().to_bytes());
    assert_eq!(DeviceCert::verify(&other).err(), Some(Error::Signature));
    let mut swapped = bytes;
    swapped[65..97].copy_from_slice(&KeyPair::generate().unwrap().public());
    assert_eq!(DeviceCert::verify(&swapped).err(), Some(Error::Signature));
    let mut later = bytes;
    later[0] = 2;
    assert_eq!(DeviceCert::verify(&later).err(), Some(Error::Version));
    assert_eq!(
        DeviceCert::verify(&bytes[..100]).err(),
        Some(Error::Malformed)
    );
}

#[test]
fn a_key_of_low_order_is_refused() {
    let pair = KeyPair::generate().unwrap();
    // Zero and one are of low order: X25519 with them gives zeros.
    let mut one = [0u8; 32];
    one[0] = 1;
    assert_eq!(pair.dh(&[0u8; 32]).err(), Some(Error::BadKey));
    assert_eq!(pair.dh(&one).err(), Some(Error::BadKey));
}

#[test]
fn the_envelope_is_versioned_and_length_checked() {
    let (_, bo, mut a, _) = pair();
    let e = a.seal(b"form").unwrap();
    assert_eq!(e[0], VERSION);
    assert_eq!(e[1], KIND_PREKEY);
    assert_eq!(&e[2..18], &bo.id());
    let route = peek(&e).unwrap();
    assert_eq!(route.recipient, bo.id());
    assert!(matches!(route.lookup, Lookup::BaseKey(_)));
    let mut later = e.clone();
    later[0] = 2;
    assert_eq!(peek(&later).err(), Some(Error::Version));
    let mut kind = e.clone();
    kind[1] = 3;
    assert_eq!(peek(&kind).err(), Some(Error::Malformed));
    assert_eq!(peek(&[]).err(), Some(Error::Malformed));
    // The length field must be the rest, whole blocks and a tag. In a
    // first message it follows the common part (18 bytes), X3DH's (72),
    // the ratchet key (32), PN and N.
    let at = 18 + 72 + 32 + 4 + 4;
    assert_eq!(
        u32::from_le_bytes(e[at..at + 4].try_into().unwrap()) as usize,
        e.len() - at - 4
    );
    let mut length = e.clone();
    length[at] ^= 1;
    assert_eq!(peek(&length).err(), Some(Error::Malformed));
    assert_eq!(
        peek(&vec![VERSION; MAX_ENVELOPE + 1]).err(),
        Some(Error::Malformed)
    );
}

/// The length of an envelope's header: a first message's or a later one's.
fn header_len(e: &[u8]) -> usize {
    if e[1] == KIND_PREKEY {
        18 + 72 + 32 + 12
    } else {
        18 + 16 + 32 + 12
    }
}

/// Random bytes, and random changes to true envelopes: nothing panics,
/// nothing changed opens, and the sessions open the true envelopes after.
#[test]
fn property_random_and_mangled_envelopes_never_open() {
    let mut rng = Rng(0x0b1e_55ed);
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = a.seal(b"start").unwrap();

    for _ in 0..300 {
        let len = rng.below(600);
        let mut junk: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        if len > 2 && rng.below(2) == 0 {
            // Often of the form's first bytes, to get past them.
            junk[0] = VERSION;
            junk[1] = [KIND_PREKEY, KIND_MESSAGE][rng.below(2)];
        }
        let _ = peek(&junk);
        assert!(bo.accept(&junk).is_err());
        let _ = verify_publication(&junk, ORIGIN, CHALLENGE);
    }
    let (mut b, _) = bo.accept(&first).unwrap();
    // Ten first messages, then Bo answers, then ten later messages.
    let mut truth: Vec<Vec<u8>> = (0..10).map(|i| a.seal(&[i; 7]).unwrap()).collect();
    a.open(&b.seal(b"svar").unwrap()).unwrap();
    truth.extend((10..20).map(|i| a.seal(&[i; 7]).unwrap()));
    for _ in 0..600 {
        let mut e = truth[rng.below(truth.len())].clone();
        match rng.below(4) {
            0 => {
                let i = rng.below(e.len());
                e[i] ^= 1 << rng.below(8);
            }
            1 => e.truncate(rng.below(e.len())),
            2 => e.extend((0..1 + rng.below(40)).map(|_| rng.next() as u8)),
            _ => {
                // The header of one, the sealed text of another.
                let other = &truth[rng.below(truth.len())];
                let (h, o) = (header_len(&e), header_len(other));
                e.truncate(h);
                e.extend_from_slice(&other[o..]);
            }
        }
        if truth.contains(&e) {
            continue;
        }
        let route = peek(&e);
        assert!(b.open(&e).is_err(), "{route:?}");
    }
    let mut order: Vec<usize> = (0..truth.len()).collect();
    rng.shuffle(&mut order);
    for i in order {
        assert_eq!(&b.open(&truth[i]).unwrap()[..], &[i as u8; 7][..]);
    }
}

/// A random conversation over a relay that delays, reorders, duplicates
/// and drops: every envelope that arrives opens once, with its own text,
/// and every copy after that is refused.
#[test]
fn property_random_conversations_open_each_message_once() {
    for seed in 1..=4u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let (_, _, mut a, mut b) = pair();
        // In flight: (to Bo?, envelope, text).
        let mut flight: Vec<(bool, Vec<u8>, Vec<u8>)> = Vec::new();
        let mut opened = std::collections::HashSet::new();
        for step in 0..300 {
            match rng.below(6) {
                0 | 1 => {
                    let text = format!("a{seed}-{step}").into_bytes();
                    flight.push((true, a.seal(&text).unwrap(), text));
                }
                2 => {
                    let text = format!("b{seed}-{step}").into_bytes();
                    flight.push((false, b.seal(&text).unwrap(), text));
                }
                _ if !flight.is_empty() => {
                    let i = rng.below(flight.len());
                    let (to_bo, e, text) = flight.swap_remove(i);
                    // Sometimes a copy stays in flight, sometimes it is lost.
                    match rng.below(8) {
                        0 => flight.push((to_bo, e.clone(), text.clone())),
                        1 => continue,
                        _ => {}
                    }
                    let got = if to_bo { b.open(&e) } else { a.open(&e) };
                    if opened.insert(e.clone()) {
                        assert_eq!(&got.unwrap()[..], &text[..], "seed {seed} step {step}");
                    } else {
                        // A copy from the chain that is open finds its key
                        // used; one from an older chain finds none and does
                        // not open either.
                        assert!(got.is_err(), "seed {seed} step {step}");
                    }
                }
                _ => {}
            }
        }
        assert!(opened.len() > 100, "seed {seed}: {} opened", opened.len());
    }
}

/// The wallet keeps devices and sessions in its file between runs: what
/// it reads back is the same device and the same session, mid-way through
/// a conversation with skipped keys, and goes on where it was.
#[test]
fn a_device_and_a_session_survive_the_file() {
    let ada = device("ada", 1);
    let mut bo = device("bo", 3);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = a.seal(b"forsta").unwrap();
    let late = a.seal(b"sen").unwrap();
    let (b, _) = bo.accept(&first).unwrap();

    // Bo's device after a restart: it still refuses the first message
    // again, still holds the unused one-time prekeys, and its publication
    // still holds at the relay.
    let mut bo = Device::from_bytes(&bo.to_bytes()).unwrap();
    assert_eq!(bo.accept(&first).err(), Some(Error::Replay));
    assert_eq!(bo.one_time_left(), 2);
    assert!(verify_publication(
        &bo.publication(ORIGIN, CHALLENGE).unwrap(),
        ORIGIN,
        CHALLENGE
    )
    .is_ok());

    // Sessions on both sides after a restart, with a skipped key on Bo's.
    let skip = a.seal(b"overhoppad").unwrap();
    let after = a.seal(b"efter").unwrap();
    let mut b = Session::from_bytes(&b.to_bytes()).unwrap();
    assert_eq!(&b.open(&after).unwrap()[..], b"efter");
    assert_eq!(b.skipped_len(), 2);
    let mut b = Session::from_bytes(&b.to_bytes()).unwrap();
    assert_eq!(b.skipped_len(), 2);
    assert_eq!(&b.open(&skip).unwrap()[..], b"overhoppad");
    assert_eq!(&b.open(&late).unwrap()[..], b"sen");
    let mut a = Session::from_bytes(&a.to_bytes()).unwrap();
    assert!(!a.answered());
    assert_eq!(&a.open(&b.seal(b"svar").unwrap()).unwrap()[..], b"svar");
    let mut a = Session::from_bytes(&a.to_bytes()).unwrap();
    assert!(a.answered());
    assert_eq!(a.peer_device(), bo.id());
    assert_eq!(&b.open(&a.seal(b"vidare").unwrap()).unwrap()[..], b"vidare");

    // A file that is cut, longer or not one is refused.
    let bytes = b.to_bytes();
    for len in [0, 3, 4, bytes.len() - 1] {
        assert!(Session::from_bytes(&bytes[..len]).is_err(), "cut at {len}");
    }
    assert!(Session::from_bytes(&[&bytes[..], &[0]].concat()).is_err());
    let device = bo.to_bytes();
    assert!(Device::from_bytes(&device[..device.len() - 1]).is_err());
    let mut other = device.to_vec();
    other[0] = b'X';
    assert_eq!(Device::from_bytes(&other).err(), Some(Error::Malformed));
    // A device whose identity key is not the one its certificate names.
    let mut swapped = device.to_vec();
    // (Not its first byte: X25519 clears that byte's low bits anyway.)
    let at = 4 + DeviceCert::LEN + 2 + b"bo".len() + 32 + 5;
    swapped[at] ^= 1;
    assert_eq!(Device::from_bytes(&swapped).err(), Some(Error::Signature));
}

/// A host without a user (SPEC-J.2.10): the same seed and the same calls
/// give the same device and the same envelopes, byte for byte, and
/// another seed others. Outside `seeded` the keys are the system's.
#[test]
fn a_seeded_run_is_the_same_every_time() {
    let run = |seed: u8| {
        seeded(&[seed; 32], || {
            let account = SigningKey::from_bytes(&random::<32>().unwrap().0);
            let ada = Device::new(&account, b"ada", NOW, 1).unwrap();
            let mut bo = Device::new(&account, b"bo", NOW, 1).unwrap();
            let bundle = published(&mut bo).bundle();
            let mut a = ada.initiate(&bundle).unwrap();
            (bo.to_bytes().to_vec(), a.seal(b"samma").unwrap())
        })
    };
    assert_eq!(run(7), run(7));
    assert_ne!(run(7), run(8));
    assert_ne!(random::<32>().unwrap().0, random::<32>().unwrap().0);
    let outside = device("ada", 0);
    let again = device("ada", 0);
    assert_ne!(outside.id(), again.id());
}

/// The wallet decides who it believes after a letter opens and before it
/// changes anything (`accept_checked`, `open_checked`): a no leaves the
/// device and the session as they were, so the same envelope opens later.
/// A first message that brings a renewed Vy-ID certificate leaves it in
/// the session; the sender's first messages carry its newest.
#[test]
fn a_check_that_says_no_changes_nothing() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = a.seal(b"forsta").unwrap();
    let ids = bo.one_time_ids();
    let said = bo
        .accept_checked(&first, |cert, account| {
            assert_eq!(cert, ada.cert());
            assert_eq!(account, b"ada");
            Err("not now")
        })
        .unwrap();
    assert_eq!(said.err(), Some("not now"));
    assert_eq!(bo.one_time_ids(), ids, "the one-time prekey is kept");
    // Ada's identity was renewed: her next first message says so.
    assert!(a.set_intro_account_cert(b"ada, renewed"));
    let second = a.seal(b"andra").unwrap();
    let (mut b, text) = bo.accept(&first).unwrap();
    assert_eq!(&text[..], b"forsta");
    assert_eq!(b.peer_account_cert(), b"ada");
    let no = b.open_checked(&second, |_, account| {
        assert_eq!(account, b"ada, renewed");
        Err(())
    });
    assert_eq!(no.unwrap(), Err(()));
    assert_eq!(b.peer_account_cert(), b"ada", "as it was");
    assert_eq!(&b.open(&second).unwrap()[..], b"andra");
    assert_eq!(b.peer_account_cert(), b"ada, renewed");
    // A later message stands on the session's certificate.
    a.open(&b.seal(b"svar").unwrap()).unwrap();
    let third = a.seal(b"tredje").unwrap();
    let seen = b
        .open_checked(&third, |_, account| {
            assert_eq!(account, b"ada, renewed");
            Ok::<(), ()>(())
        })
        .unwrap();
    assert_eq!(&seen.unwrap()[..], b"tredje");
}
