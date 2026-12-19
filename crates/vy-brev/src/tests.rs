//! The spike's tests (docs/brev/README.md, "Steg 0"): a round trip, out
//! of order, a replay, a changed byte, the cap on skipped keys, secrets
//! wiped on drop, a wrong recipient, and a property test over random
//! envelopes and random deliveries with std alone. Since steg 1b every
//! envelope hides its sender (`sealed`): the tests at the end show what a
//! relay reads of one, and that the recipient takes a sender only on its
//! certificate and its tag.

use crate::envelope::{KIND_MESSAGE, KIND_PREKEY, KIND_SEALED, MAX_ENVELOPE};
use crate::keys::{random, wiped, KeyPair, Secret};
use crate::*;
use ed25519_dalek::SigningKey;
use zeroize::{ZeroizeOnDrop, Zeroizing};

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

/// `text`, as text, in an envelope from `from`'s device in its session
/// `s`.
fn seal(from: &Device, s: &mut Session, text: &[u8]) -> Vec<u8> {
    from.seal(s, payload::TEXT, text).unwrap()
}

/// The envelope `e`, opened by `to`'s device in its session `s`: its
/// text, which is text.
fn open(to: &Device, s: &mut Session, e: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
    let opened = s.open(&to.unseal(e)?)?;
    assert_eq!(opened.art, payload::TEXT);
    Ok(opened.text)
}

/// The first message in `e`, taken by `to`'s device: a new session, and
/// the text, which is text.
fn accept(to: &mut Device, e: &[u8]) -> Result<(Session, Zeroizing<Vec<u8>>), Error> {
    let letter = to.unseal(e)?;
    let (session, opened) = to.accept(&letter)?;
    assert_eq!(opened.art, payload::TEXT);
    Ok((session, opened.text))
}

/// The inner message of `e`, which only `to`'s device reads.
fn inner(to: &Device, e: &[u8]) -> Vec<u8> {
    to.unseal(e).unwrap().inner().to_vec()
}

/// Ada writes first to Bo: their devices, and both sessions after Bo has
/// opened Ada's first message.
fn pair() -> (Device, Device, Session, Session) {
    let ada = device("ada", 2);
    let mut bo = device("bo", 2);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"hej Bo");
    let (b, text) = accept(&mut bo, &first).unwrap();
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

    // Until Bo answers, every message Ada sends is a first message; the
    // envelope says so to Bo's device only.
    let again = seal(&ada, &mut a, b"en till");
    assert_eq!(again[1], KIND_SEALED);
    assert_eq!(inner(&bo, &again)[1], KIND_PREKEY);
    assert_eq!(&open(&bo, &mut b, &again).unwrap()[..], b"en till");

    let reply = seal(&bo, &mut b, b"hej Ada");
    assert_eq!(inner(&ada, &reply)[1], KIND_MESSAGE);
    assert_eq!(&open(&ada, &mut a, &reply).unwrap()[..], b"hej Ada");
    assert!(a.answered());

    // Turns back and forth, each a step of the DH ratchet, and runs in
    // one direction; an empty text and the longest text go too.
    for turn in 0..6 {
        for i in 0..turn {
            let text = format!("Ada {turn} {i}");
            let e = seal(&ada, &mut a, text.as_bytes());
            assert_eq!(inner(&bo, &e)[1], KIND_MESSAGE);
            assert_eq!(&open(&bo, &mut b, &e).unwrap()[..], text.as_bytes());
        }
        let e = seal(&bo, &mut b, format!("Bo {turn}").as_bytes());
        assert_eq!(
            &open(&ada, &mut a, &e).unwrap()[..],
            format!("Bo {turn}").as_bytes()
        );
    }
    let e = seal(&ada, &mut a, b"");
    assert_eq!(&open(&bo, &mut b, &e).unwrap()[..], b"");
    let long = vec![0x61; payload::MAX_TEXT];
    let e = seal(&ada, &mut a, &long);
    assert!(e.len() <= MAX_ENVELOPE);
    assert_eq!(&open(&bo, &mut b, &e).unwrap()[..], &long[..]);
    assert_eq!(
        ada.seal(&mut a, payload::TEXT, &vec![0; payload::MAX_TEXT + 1]),
        Err(Error::TooLarge)
    );
    // A session is sealed by its own device only.
    assert_eq!(
        bo.seal(&mut a, payload::TEXT, b"fel enhet"),
        Err(Error::WrongSession)
    );
}

#[test]
fn a_round_trip_without_a_one_time_prekey() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut at_relay = published(&mut bo);
    assert!(at_relay.one_time.is_empty());
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"utan engangsnyckel");
    let (mut b, text) = accept(&mut bo, &first).unwrap();
    assert_eq!(&text[..], b"utan engangsnyckel");
    let ok = seal(&bo, &mut b, b"ok");
    assert_eq!(&open(&ada, &mut a, &ok).unwrap()[..], b"ok");
}

#[test]
fn padding_hides_the_length_within_a_block() {
    let (ada, bo, mut a, mut b) = pair();
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();
    let short = seal(&ada, &mut a, b"ja");
    let longer = seal(&ada, &mut a, &[b'x'; 100]);
    let block = seal(&ada, &mut a, &[b'y'; PAD_BLOCK]);
    assert_eq!(short.len(), longer.len());
    // The envelope's head: version, kind, recipient, ephemeral key and the
    // sender's tag, 66 bytes. Then whole blocks and a tag.
    assert_eq!((short.len() - 66 - 16) % PAD_BLOCK, 0);
    assert_eq!(block.len(), short.len() + PAD_BLOCK);
    assert_eq!(
        &open(&bo, &mut b, &block).unwrap()[..],
        &[b'y'; PAD_BLOCK][..]
    );
    assert_eq!(&open(&bo, &mut b, &short).unwrap()[..], b"ja");
    assert_eq!(&open(&bo, &mut b, &longer).unwrap()[..], &[b'x'; 100][..]);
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
        .map(|i| seal(&ada, &mut a, format!("a{i}").as_bytes()))
        .collect();
    let (mut b, text) = accept(&mut bo, &first[3]).unwrap();
    assert_eq!(&text[..], b"a3");
    let mut order: Vec<usize> = (0..10).filter(|i| *i != 3).collect();
    rng.shuffle(&mut order);
    for i in order {
        assert_eq!(
            &open(&bo, &mut b, &first[i]).unwrap()[..],
            format!("a{i}").as_bytes()
        );
    }
    assert_eq!(b.skipped_len(), 0);

    // Across chains: Ada's old chain arrives after Bo's answer and her new
    // chain, each run shuffled.
    let old: Vec<Vec<u8>> = (0..5)
        .map(|i| seal(&ada, &mut a, format!("old{i}").as_bytes()))
        .collect();
    let answer = seal(&bo, &mut b, b"svar");
    assert_eq!(&open(&ada, &mut a, &answer).unwrap()[..], b"svar");
    let new: Vec<Vec<u8>> = (0..5)
        .map(|i| seal(&ada, &mut a, format!("new{i}").as_bytes()))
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
        assert_eq!(&open(&bo, &mut b, e).unwrap()[..], text.as_bytes());
    }
    assert_eq!(b.skipped_len(), 0, "every skipped key was used and wiped");
}

#[test]
fn a_replay_is_rejected() {
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"forsta");
    let (mut b, _) = accept(&mut bo, &first).unwrap();

    // The first message again: the device has taken its base key, and the
    // session has used its key.
    assert_eq!(accept(&mut bo, &first).err(), Some(Error::Replay));
    assert_eq!(open(&bo, &mut b, &first).err(), Some(Error::OldMessage));

    let m1 = seal(&ada, &mut a, b"ett");
    let m2 = seal(&ada, &mut a, b"tva");
    let m3 = seal(&ada, &mut a, b"tre");
    // In order, then again.
    assert_eq!(&open(&bo, &mut b, &m1).unwrap()[..], b"ett");
    assert_eq!(open(&bo, &mut b, &m1).err(), Some(Error::OldMessage));
    // A skipped key opens its message once.
    assert_eq!(&open(&bo, &mut b, &m3).unwrap()[..], b"tre");
    assert_eq!(b.skipped_len(), 1);
    assert_eq!(&open(&bo, &mut b, &m2).unwrap()[..], b"tva");
    assert_eq!(b.skipped_len(), 0);
    assert_eq!(open(&bo, &mut b, &m2).err(), Some(Error::OldMessage));
    assert_eq!(open(&bo, &mut b, &m3).err(), Some(Error::OldMessage));

    // Nothing of that changed the session.
    let reply = seal(&bo, &mut b, b"fortfarande hel");
    assert_eq!(&open(&ada, &mut a, &reply).unwrap()[..], b"fortfarande hel");
    assert_eq!(open(&ada, &mut a, &reply).err(), Some(Error::OldMessage));
    let next = seal(&ada, &mut a, b"och vidare");
    assert_eq!(&open(&bo, &mut b, &next).unwrap()[..], b"och vidare");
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
    let first = seal(&ada, &mut a, b"orord");
    let ids = bo.one_time_ids();
    every_flip_fails(&first, |e| accept(&mut bo, e).map(|_| ()));
    assert_eq!(bo.one_time_ids(), ids);
    let (mut b, text) = accept(&mut bo, &first).unwrap();
    assert_eq!(&text[..], b"orord");
    assert!(bo.one_time_ids().is_empty());

    // A later message, in each direction.
    let reply = seal(&bo, &mut b, b"svar");
    every_flip_fails(&reply, |e| open(&ada, &mut a, e).map(|_| ()));
    assert_eq!(&open(&ada, &mut a, &reply).unwrap()[..], b"svar");
    let later = seal(&ada, &mut a, b"senare");
    every_flip_fails(&later, |e| open(&bo, &mut b, e).map(|_| ()));
    assert_eq!(&open(&bo, &mut b, &later).unwrap()[..], b"senare");

    // Cut short or made longer.
    let next = seal(&ada, &mut a, b"langd");
    for len in 0..next.len() {
        assert!(open(&bo, &mut b, &next[..len]).is_err(), "cut at {len}");
    }
    let mut longer = next.clone();
    longer.push(0);
    assert_eq!(open(&bo, &mut b, &longer).err(), Some(Error::Malformed));
    assert_eq!(&open(&bo, &mut b, &next).unwrap()[..], b"langd");
}

/// The one who writes first begins with the peer's signed prekey as the
/// peer's ratchet key, and no receiving chain. A relay knows that key (it
/// is in the bundle), and since steg 1b it cannot read or change an inner
/// message; the peer can make one, though: a message under that key must
/// be refused, not taken for one in a chain that does not exist.
#[test]
fn a_message_under_the_signed_prekey_is_refused() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut at_relay = published(&mut bo);
    let bundle = at_relay.bundle();
    let mut a = ada.initiate(&bundle).unwrap();
    let first = seal(&ada, &mut a, b"hej");
    let (mut b, _) = accept(&mut bo, &first).unwrap();
    // The signed prekey's key in the bundle: after the version, the Vy-ID
    // certificate with its length, the device certificate and the id.
    let at = 1 + 2 + b"bo".len() + DeviceCert::LEN + 4;
    let signed: [u8; 32] = bundle[at..at + 32].try_into().unwrap();
    let mut forged = inner(&ada, &seal(&bo, &mut b, b"svar"));
    // A later inner message: the ratchet key follows the common part (18
    // bytes) and the session's id. Bo seals it again, as his own.
    forged[34..66].copy_from_slice(&signed);
    let forged = sealed::wrap_as(
        bo.identity_for_tests(),
        bo.cert(),
        b"bo",
        ada.cert(),
        &forged,
    );
    assert!(open(&ada, &mut a, &forged).is_err());
    // And the session is as it was.
    let reply = seal(&bo, &mut b, b"svar igen");
    assert_eq!(&open(&ada, &mut a, &reply).unwrap()[..], b"svar igen");
}

#[test]
fn skipped_message_keys_are_capped() {
    let (ada, bo, mut a, mut b) = pair();
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();

    // MAX_SKIP + 2 messages: the last would skip MAX_SKIP + 1 keys.
    let sent: Vec<Vec<u8>> = (0..=MAX_SKIP + 1)
        .map(|i| seal(&ada, &mut a, &i.to_le_bytes()))
        .collect();
    assert_eq!(
        open(&bo, &mut b, sent.last().unwrap()).err(),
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
        &open(&bo, &mut b, &sent[at]).unwrap()[..],
        &(MAX_SKIP).to_le_bytes()[..]
    );
    assert_eq!(b.skipped_len(), MAX_SKIP as usize);
    assert_eq!(
        &open(&bo, &mut b, &sent[at + 1]).unwrap()[..],
        &(MAX_SKIP + 1).to_le_bytes()[..]
    );

    // A new chain that skips again: the store keeps at most MAX_SKIPPED,
    // and the oldest keys are the ones that go.
    let onwards = seal(&bo, &mut b, b"vidare");
    open(&ada, &mut a, &onwards).unwrap();
    let more: Vec<Vec<u8>> = (0..600u32)
        .map(|i| seal(&ada, &mut a, &i.to_le_bytes()))
        .collect();
    assert_eq!(
        &open(&bo, &mut b, &more[599]).unwrap()[..],
        &599u32.to_le_bytes()[..]
    );
    assert_eq!(b.skipped_len(), MAX_SKIPPED);
    assert!(
        open(&bo, &mut b, &sent[0]).is_err(),
        "the oldest skipped key is gone"
    );
    assert_eq!(
        &open(&bo, &mut b, &sent[at - 1]).unwrap()[..],
        &(MAX_SKIP - 1).to_le_bytes()[..]
    );
    assert_eq!(
        &open(&bo, &mut b, &more[0]).unwrap()[..],
        &0u32.to_le_bytes()[..]
    );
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
    let skipped: Vec<Vec<u8>> = (0..5).map(|i| seal(&ada, &mut a, &[i])).collect();
    open(&bo, &mut b, &skipped[4]).unwrap();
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
    let first = seal(&ada, &mut a, b"bara for Bo");

    // Cy is not the recipient.
    assert_eq!(accept(&mut cy, &first).err(), Some(Error::WrongRecipient));
    // Addressed to Cy instead: the envelope is sealed to Bo's identity
    // key, and Cy's gives another key.
    let mut readdressed = first.clone();
    readdressed[2..18].copy_from_slice(&cy.id());
    assert_eq!(accept(&mut cy, &readdressed).err(), Some(Error::Decrypt));
    // Sealed again by Ada to Cy's device, the inner message is still Bo's:
    // its recipient is in its own header.
    let to_cy = sealed::wrap_as(
        ada.identity_for_tests(),
        ada.cert(),
        b"ada",
        cy.cert(),
        &inner(&bo, &first),
    );
    assert_eq!(accept(&mut cy, &to_cy).err(), Some(Error::WrongRecipient));
    let (mut b, _) = accept(&mut bo, &first).unwrap();

    // A session of Cy's with Ada: Bo's envelopes are neither for its
    // device nor for its session.
    let mut cy_at_relay = published(&mut cy);
    let mut a2 = ada.initiate(&cy_at_relay.bundle()).unwrap();
    let hello = seal(&ada, &mut a2, b"hej Cy");
    let (mut c, _) = accept(&mut cy, &hello).unwrap();
    let to_bo = seal(&ada, &mut a, b"bara for Bo igen");
    assert_eq!(open(&cy, &mut c, &to_bo).err(), Some(Error::WrongRecipient));
    // Bo's answer, opened by Ada's device in her session with Cy: it is
    // sealed by Bo's device, not by Cy's.
    let reply = seal(&bo, &mut b, b"svar till Ada");
    assert_eq!(open(&ada, &mut a2, &reply).err(), Some(Error::WrongSession));
    assert_eq!(&open(&bo, &mut b, &to_bo).unwrap()[..], b"bara for Bo igen");
    assert_eq!(&open(&ada, &mut a, &reply).unwrap()[..], b"svar till Ada");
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
    let one = seal(&ada, &mut a, b"ett");
    accept(&mut bo, &one).unwrap();
    assert_eq!(bo.one_time_ids().len(), 2);
    // A relay that handed the same key out twice: the second first message
    // names a key Bo no longer holds.
    let mut c = cy.initiate(&bundles[0]).unwrap();
    let two = seal(&cy, &mut c, b"tva");
    assert_eq!(accept(&mut bo, &two).err(), Some(Error::UnknownPreKey));
    // Without a one-time prekey X3DH still goes.
    let mut c = cy.initiate(&bundles[3]).unwrap();
    let three = seal(&cy, &mut c, b"tre");
    assert!(accept(&mut bo, &three).is_ok());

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
    let on_the_way = seal(&ada, &mut a1, b"pa vag");
    let late = seal(&ada, &mut a2, b"sen");
    bo.rotate_signed_prekey().unwrap();
    assert!(accept(&mut bo, &on_the_way).is_ok());
    bo.rotate_signed_prekey().unwrap();
    assert_eq!(accept(&mut bo, &late).err(), Some(Error::UnknownPreKey));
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
            let e = seal(&ada, &mut a, b"x");
            let err = accept(&mut bo, &e).err();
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
    let (ada, bo, mut a, _) = pair();
    let e = seal(&ada, &mut a, b"form");
    assert_eq!(e[0], VERSION);
    assert_eq!(e[1], KIND_SEALED);
    assert_eq!(&e[2..18], &bo.id());
    assert_eq!(peek(&e), Ok(bo.id()));
    assert!(matches!(
        bo.unseal(&e).unwrap().lookup(),
        Lookup::BaseKey(_)
    ));
    let mut later = e.clone();
    later[0] = 2;
    assert_eq!(peek(&later).err(), Some(Error::Version));
    // An inner message is no envelope: it would show its sender.
    for kind in [0, KIND_PREKEY, KIND_MESSAGE, 4] {
        let mut other = e.clone();
        other[1] = kind;
        assert_eq!(peek(&other).err(), Some(Error::Malformed), "{kind}");
    }
    assert_eq!(peek(&inner(&bo, &e)).err(), Some(Error::Malformed));
    assert_eq!(peek(&[]).err(), Some(Error::Malformed));
    // After the head (66 bytes) come whole blocks and a tag, nothing else.
    assert_eq!((e.len() - 66 - 16) % PAD_BLOCK, 0);
    for len in [e.len() - 1, e.len() - 16, 66 + 16, 66 + PAD_BLOCK] {
        assert_eq!(peek(&e[..len]).err(), Some(Error::Malformed), "{len}");
    }
    let mut longer = e.clone();
    longer.push(0);
    assert_eq!(peek(&longer).err(), Some(Error::Malformed));
    assert_eq!(
        peek(&vec![VERSION; MAX_ENVELOPE + 1]).err(),
        Some(Error::Malformed)
    );
    // The longest envelope is what a page may hand `msg_open` (SPEC-J.2.4).
    assert_eq!(MAX_ENVELOPE, 34_322);
}

/// The length of an envelope's head: version, kind, recipient, ephemeral
/// key and the sender's tag.
const HEAD: usize = 66;

/// Random bytes, and random changes to true envelopes: nothing panics,
/// nothing changed opens, and the sessions open the true envelopes after.
#[test]
fn property_random_and_mangled_envelopes_never_open() {
    let mut rng = Rng(0x0b1e_55ed);
    let ada = device("ada", 1);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"start");

    for _ in 0..300 {
        let len = rng.below(1200);
        let mut junk: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        if len > 18 && rng.below(2) == 0 {
            // Often of the form's first bytes, to get past them: to Bo's
            // device, and as long as an envelope may be.
            junk[0] = VERSION;
            junk[1] = KIND_SEALED;
            junk[2..18].copy_from_slice(&bo.id());
            if len > HEAD + 16 + PAD_BLOCK {
                junk.truncate(HEAD + 16 + (len - HEAD - 16) / PAD_BLOCK * PAD_BLOCK);
            }
        }
        let _ = peek(&junk);
        assert!(accept(&mut bo, &junk).is_err());
        let _ = verify_publication(&junk, ORIGIN, CHALLENGE);
    }
    let (mut b, _) = accept(&mut bo, &first).unwrap();
    // Ten first messages, then Bo answers, then ten later messages.
    let mut truth: Vec<Vec<u8>> = (0..10).map(|i| seal(&ada, &mut a, &[i; 7])).collect();
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();
    truth.extend((10..20).map(|i| seal(&ada, &mut a, &[i; 7])));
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
                // The head and the tag of one, the sealed content of
                // another.
                let other = &truth[rng.below(truth.len())];
                let cut = if rng.below(2) == 0 { HEAD - 16 } else { HEAD };
                e.truncate(cut);
                e.extend_from_slice(&other[cut..]);
            }
        }
        if truth.contains(&e) {
            continue;
        }
        let to = peek(&e);
        assert!(open(&bo, &mut b, &e).is_err(), "{to:?}");
    }
    let mut order: Vec<usize> = (0..truth.len()).collect();
    rng.shuffle(&mut order);
    for i in order {
        assert_eq!(
            &open(&bo, &mut b, &truth[i]).unwrap()[..],
            &[i as u8; 7][..]
        );
    }
}

/// A random conversation over a relay that delays, reorders, duplicates
/// and drops: every envelope that arrives opens once, with its own text,
/// and every copy after that is refused.
#[test]
fn property_random_conversations_open_each_message_once() {
    for seed in 1..=4u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let (ada, bo, mut a, mut b) = pair();
        // In flight: (to Bo?, envelope, text).
        let mut flight: Vec<(bool, Vec<u8>, Vec<u8>)> = Vec::new();
        let mut opened = std::collections::HashSet::new();
        for step in 0..300 {
            match rng.below(6) {
                0 | 1 => {
                    let text = format!("a{seed}-{step}").into_bytes();
                    flight.push((true, seal(&ada, &mut a, &text), text));
                }
                2 => {
                    let text = format!("b{seed}-{step}").into_bytes();
                    flight.push((false, seal(&bo, &mut b, &text), text));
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
                    let got = if to_bo {
                        open(&bo, &mut b, &e)
                    } else {
                        open(&ada, &mut a, &e)
                    };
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
    let first = seal(&ada, &mut a, b"forsta");
    let late = seal(&ada, &mut a, b"sen");
    let (b, _) = accept(&mut bo, &first).unwrap();

    // Bo's device after a restart: it still refuses the first message
    // again, still holds the unused one-time prekeys, and its publication
    // still holds at the relay.
    let mut bo = Device::from_bytes(&bo.to_bytes()).unwrap();
    assert_eq!(accept(&mut bo, &first).err(), Some(Error::Replay));
    assert_eq!(bo.one_time_left(), 2);
    assert!(verify_publication(
        &bo.publication(ORIGIN, CHALLENGE).unwrap(),
        ORIGIN,
        CHALLENGE
    )
    .is_ok());

    // Sessions on both sides after a restart, with a skipped key on Bo's.
    let skip = seal(&ada, &mut a, b"overhoppad");
    let after = seal(&ada, &mut a, b"efter");
    let mut b = Session::from_bytes(&b.to_bytes()).unwrap();
    assert_eq!(&open(&bo, &mut b, &after).unwrap()[..], b"efter");
    assert_eq!(b.skipped_len(), 2);
    let mut b = Session::from_bytes(&b.to_bytes()).unwrap();
    assert_eq!(b.skipped_len(), 2);
    assert_eq!(&open(&bo, &mut b, &skip).unwrap()[..], b"overhoppad");
    assert_eq!(&open(&bo, &mut b, &late).unwrap()[..], b"sen");
    let mut a = Session::from_bytes(&a.to_bytes()).unwrap();
    assert!(!a.answered());
    let reply = seal(&bo, &mut b, b"svar");
    assert_eq!(&open(&ada, &mut a, &reply).unwrap()[..], b"svar");
    let mut a = Session::from_bytes(&a.to_bytes()).unwrap();
    assert!(a.answered());
    assert_eq!(a.peer_device(), bo.id());
    let onwards = seal(&ada, &mut a, b"vidare");
    assert_eq!(&open(&bo, &mut b, &onwards).unwrap()[..], b"vidare");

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
            (bo.to_bytes().to_vec(), seal(&ada, &mut a, b"samma"))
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
/// Every envelope carries its sender's newest Vy-ID certificate, and one
/// that is taken leaves it in the session.
#[test]
fn a_check_that_says_no_changes_nothing() {
    let mut ada = device("ada", 0);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"forsta");
    let ids = bo.one_time_ids();
    let letter = bo.unseal(&first).unwrap();
    let said = bo
        .accept_checked(&letter, |cert, account| {
            assert_eq!(cert, ada.cert());
            assert_eq!(account, b"ada");
            Err("not now")
        })
        .unwrap();
    assert_eq!(said.err(), Some("not now"));
    assert_eq!(bo.one_time_ids(), ids, "the one-time prekey is kept");
    // Ada's identity was renewed: her next envelope says so.
    assert!(ada.set_account_cert(b"ada, renewed", 0));
    let second = seal(&ada, &mut a, b"andra");
    let (mut b, text) = accept(&mut bo, &first).unwrap();
    assert_eq!(&text[..], b"forsta");
    assert_eq!(b.peer_account_cert(), b"ada");
    let letter = bo.unseal(&second).unwrap();
    let no = b.open_checked(&letter, |_, account| {
        assert_eq!(account, b"ada, renewed");
        Err(())
    });
    assert_eq!(no.unwrap(), Err(()));
    assert_eq!(b.peer_account_cert(), b"ada", "as it was");
    assert_eq!(&open(&bo, &mut b, &second).unwrap()[..], b"andra");
    assert_eq!(b.peer_account_cert(), b"ada, renewed");
    // A later message carries it too.
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();
    let third = seal(&ada, &mut a, b"tredje");
    let letter = bo.unseal(&third).unwrap();
    let seen = b
        .open_checked(&letter, |_, account| {
            assert_eq!(account, b"ada, renewed");
            Ok::<(), ()>(())
        })
        .unwrap();
    assert_eq!(&seen.unwrap().text[..], b"tredje");
}

/// Every window of `len` bytes of `needle`, looked for in `hay`: whether
/// any is there.
fn holds_any(hay: &[u8], needle: &[u8], len: usize) -> bool {
    needle
        .windows(len)
        .any(|w| hay.windows(len).any(|h| h == w))
}

/// Steg 1b (sealed sender, beslut 8; SPEC-J.2.9): what a relay reads of an
/// envelope is its version, its kind and its recipient's device, and then
/// bytes that say nothing of who sent it. No byte of the sender's device
/// id, keys, certificates, the session's id or the inner header is in a
/// first or a later envelope, either way; two envelopes from the same
/// sender to the same device share nothing after the recipient.
#[test]
fn spec_j_2_9_an_envelope_shows_its_recipient_and_not_its_sender() {
    const ADA_ID: &[u8] = b"ada: a Vy-ID certificate that no relay may see";
    const BO_ID: &[u8] = b"bo: a Vy-ID certificate that no relay may see";
    let ada = Device::new(&account(), ADA_ID, NOW, 1).unwrap();
    let mut bo = Device::new(&account(), BO_ID, NOW, 1).unwrap();
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"forsta");
    let again = seal(&ada, &mut a, b"forsta igen");
    let (mut b, _) = accept(&mut bo, &first).unwrap();
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();
    let later = seal(&ada, &mut a, b"senare");
    let base = match bo.unseal(&again).unwrap().lookup() {
        Lookup::BaseKey(base) => base,
        Lookup::Session(_) => unreachable!("a first message"),
    };

    for (e, from, to, account_cert) in [
        (&first, &ada, &bo, ADA_ID),
        (&again, &ada, &bo, ADA_ID),
        (&later, &ada, &bo, ADA_ID),
        (&reply, &bo, &ada, BO_ID),
    ] {
        assert_eq!(e[..2], [VERSION, KIND_SEALED]);
        assert_eq!(peek(e), Ok(to.id()), "the recipient, and that is all");
        let cert = from.cert();
        let secret = [
            &from.id()[..],
            &cert.to_bytes()[..],
            &cert.identity[..],
            &cert.signing[..],
            &cert.account[..],
            account_cert,
            &a.id()[..],
            &base[..],
        ];
        for (i, s) in secret.iter().enumerate() {
            assert!(
                !holds_any(e, s, 8),
                "item {i} of the sender is in the envelope"
            );
        }
        // The inner message after its recipient (its keys, numbers, the
        // session's id and the sealed text) is not either.
        assert!(!holds_any(e, &inner(to, e)[18..], 8));
    }
    // Nothing links two envelopes but their recipient.
    assert!(!holds_any(&first[18..], &again[18..], 8));
    assert!(!holds_any(&again[18..], &later[18..], 8));
}

/// Steg 1b: a relay cannot tell a first message (a new conversation) from
/// a later one by its length: for the same text and sender they are as
/// long, and both grow by whole blocks.
#[test]
fn a_first_and_a_later_letter_are_as_long() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let lengths: Vec<usize> = (0..=400).step_by(7).collect();
    let firsts: Vec<usize> = lengths
        .iter()
        .map(|n| seal(&ada, &mut a, &vec![b'f'; *n]).len())
        .collect();
    let hello = seal(&ada, &mut a, b"hej");
    let (mut b, _) = accept(&mut bo, &hello).unwrap();
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();
    assert!(a.answered());
    let laters: Vec<usize> = lengths
        .iter()
        .map(|n| seal(&ada, &mut a, &vec![b'l'; *n]).len())
        .collect();
    assert_eq!(firsts, laters);
    for len in firsts {
        assert_eq!((len - HEAD - 16) % PAD_BLOCK, 0, "{len}");
    }
}

/// Steg 1b: the recipient takes an envelope as from a sender only when the
/// sender's device certificate holds and its identity key made the tag,
/// and a session takes it only from its peer. A device that puts another's
/// certificate in, a certificate with a changed byte, an inner message of
/// another device's sealed again by a device of its own, and an ephemeral
/// key of low order are all refused, and nothing changes.
#[test]
fn the_sender_is_proven_by_its_certificate_and_its_tag() {
    let ada = device("ada", 1);
    let cy = device("cy", 1);
    let mut bo = device("bo", 2);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();
    let mut c = cy.initiate(&at_relay.bundle()).unwrap();
    let first = seal(&ada, &mut a, b"fran Ada");
    let ada_inner = inner(&bo, &first);
    let ids = bo.one_time_ids();

    // Cy claims to be Ada: her certificate, Cy's key for the tag.
    let claimed = sealed::wrap_as(
        cy.identity_for_tests(),
        ada.cert(),
        b"ada",
        bo.cert(),
        &ada_inner,
    );
    assert_eq!(bo.unseal(&claimed).err(), Some(Error::Signature));
    // Ada's certificate with a changed byte, under her own key.
    let mut changed = *ada.cert();
    changed.created += 1;
    let forged = sealed::wrap_as(
        ada.identity_for_tests(),
        &changed,
        b"ada",
        bo.cert(),
        &ada_inner,
    );
    assert_eq!(bo.unseal(&forged).err(), Some(Error::Signature));
    // Ada's first message, sealed again by Cy as Cy: X3DH would run with
    // another identity key than the one that sealed it.
    let rewrapped = sealed::wrap_as(
        cy.identity_for_tests(),
        cy.cert(),
        b"cy",
        bo.cert(),
        &ada_inner,
    );
    assert_eq!(bo.unseal(&rewrapped).err(), Some(Error::Signature));
    // An ephemeral key of low order.
    let mut low = first.clone();
    low[18..50].fill(0);
    assert_eq!(bo.unseal(&low).err(), Some(Error::BadKey));
    assert_eq!(bo.one_time_ids(), ids, "nothing was taken");

    // Sessions with both: a later message of Ada's, sealed again by Cy as
    // Cy, names Ada's session, and her session refuses it.
    let (mut b, _) = accept(&mut bo, &first).unwrap();
    let hello = seal(&cy, &mut c, b"fran Cy");
    let (_, _) = accept(&mut bo, &hello).unwrap();
    let reply = seal(&bo, &mut b, b"svar");
    open(&ada, &mut a, &reply).unwrap();
    let later = seal(&ada, &mut a, b"senare");
    let stolen = sealed::wrap_as(
        cy.identity_for_tests(),
        cy.cert(),
        b"cy",
        bo.cert(),
        &inner(&bo, &later),
    );
    let letter = bo.unseal(&stolen).unwrap();
    assert_eq!(letter.sender(), cy.cert());
    assert!(matches!(letter.lookup(), Lookup::Session(id) if id == b.id()));
    assert_eq!(b.open(&letter).err(), Some(Error::WrongSession));
    // Ada's own envelope still opens.
    assert_eq!(&open(&bo, &mut b, &later).unwrap()[..], b"senare");
}

/// Beslut 23 (SPEC-J.2.9, SPEC-K.2.16): a letter's art is sealed with its
/// text and comes out as it went in, text or the page's data, both ways and
/// in a first message and a later one. A letter whose payload has another
/// art, or a forward whose first account has not the form a certificate
/// gives one, which only a client that is not this one could make, does
/// not open and changes nothing: the first message leaves the one-time
/// prekey, and the later one leaves the session where it was.
#[test]
fn the_art_of_a_letter_goes_through_and_a_strange_one_opens_nowhere() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 1);
    let mut at_relay = published(&mut bo);
    let mut a = ada.initiate(&at_relay.bundle()).unwrap();

    // A first message of another art, sealed as Ada's device would seal
    // anything: refused, and Bo's one-time prekey is still there.
    let strange = sealed::wrap_as(
        ada.identity_for_tests(),
        ada.cert(),
        b"ada",
        bo.cert(),
        &a.seal_inner(&[3, b'x']).unwrap(),
    );
    let ids = bo.one_time_ids();
    let letter = bo.unseal(&strange).unwrap();
    assert_eq!(bo.accept(&letter).err(), Some(Error::Malformed));
    assert_eq!(bo.one_time_ids(), ids);

    let first = ada.seal(&mut a, payload::DATA, b"sidans data").unwrap();
    let (mut b, opened) = bo.accept(&bo.unseal(&first).unwrap()).unwrap();
    assert_eq!(
        (opened.art, &opened.text[..]),
        (payload::DATA, &b"sidans data"[..])
    );
    let reply = bo.seal(&mut b, payload::TEXT, b"en text").unwrap();
    let opened = a.open(&ada.unseal(&reply).unwrap()).unwrap();
    assert_eq!(
        (opened.art, &opened.text[..]),
        (payload::TEXT, &b"en text"[..])
    );
    let data = bo.seal(&mut b, payload::DATA, b"mer data").unwrap();
    assert_eq!(
        a.open(&ada.unseal(&data).unwrap()).unwrap().art,
        payload::DATA
    );

    // A later message of another art: refused, and the session goes on.
    let strange = sealed::wrap_as(
        ada.identity_for_tests(),
        ada.cert(),
        b"ada",
        bo.cert(),
        &a.seal_inner(&[0x80]).unwrap(),
    );
    let letter = bo.unseal(&strange).unwrap();
    // The first strange letter's key is skipped from before, unused.
    let skipped = b.skipped_len();
    assert_eq!(b.open(&letter).err(), Some(Error::Malformed));
    assert_eq!(b.skipped_len(), skipped, "nothing was kept");
    // A forward whose first account is the sender's own text, not a name
    // at a host, does not open either (granskning 0142, fynd B).
    let claim = [&[2u8, 4][..], b"Anna", &[2], b"id", b"hej"].concat();
    let strange = sealed::wrap_as(
        ada.identity_for_tests(),
        ada.cert(),
        b"ada",
        bo.cert(),
        &a.seal_inner(&claim).unwrap(),
    );
    let letter = bo.unseal(&strange).unwrap();
    let skipped = b.skipped_len();
    assert_eq!(b.open(&letter).err(), Some(Error::Malformed));
    assert_eq!(b.skipped_len(), skipped, "nothing was kept");
    let next = seal(&ada, &mut a, b"och vidare");
    assert_eq!(&open(&bo, &mut b, &next).unwrap()[..], b"och vidare");
    assert_eq!(ada.seal(&mut a, 3, b"x").err(), Some(Error::Malformed));
}

/// Granskning 0111, fynd 6: a Vy-ID certificate is as long as its name,
/// and a relay knows every account's name. With the room the wallet gives
/// (the longest certificate like it), two senders with a short and a long
/// name seal envelopes of one length for every length of text; without
/// it, some lengths differ by a block. The padding is zeros the reader
/// checks, and the certificate opens as it was. More room than a
/// certificate may have is refused, and nothing changes.
#[test]
fn the_room_of_an_account_cert_hides_its_length() {
    let mut bo = device("bo", 4);
    let mut lengths = |room: usize| {
        let mut short = device("ada", 0);
        let mut long = device("abcdefghijklmnopqrst", 0);
        assert!(short.set_account_cert(b"ada", room));
        assert!(long.set_account_cert(b"abcdefghijklmnopqrst", room));
        let mut sessions = Vec::new();
        for d in [&short, &long] {
            let mut s = d.initiate(&published(&mut bo).bundle()).unwrap();
            let first = seal(d, &mut s, b"hej");
            let (_, text) = accept(&mut bo, &first).unwrap();
            assert_eq!(&text[..], b"hej");
            sessions.push(s);
        }
        let mut differ = 0;
        for n in 0..=280 {
            let text = vec![b'x'; n];
            let a = seal(&short, &mut sessions[0], &text);
            let b = seal(&long, &mut sessions[1], &text);
            differ += usize::from(a.len() != b.len());
            if n == 280 {
                assert_eq!(bo.unseal(&a).unwrap().account_cert(), b"ada");
            }
        }
        differ
    };
    assert!(lengths(0) > 0, "without room, the name shows");
    assert_eq!(
        lengths(20),
        0,
        "with room for the longest name, it does not"
    );
    let mut d = device("ada", 0);
    assert!(!d.set_account_cert(b"ada, renewed", MAX_ACCOUNT_CERT + 1));
    assert!(d.set_account_cert(b"ada", MAX_ACCOUNT_CERT));
}
