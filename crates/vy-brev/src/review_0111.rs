//! Granskning 0111 (Brev, steg 1b och beslut 23): what the review tried
//! of the sealed sender in the crate itself (`docs/reviews/0111-brev-1b.md`).
//! Both tests hold.

use crate::keys::random;
use crate::payload::TEXT;
use crate::*;
use ed25519_dalek::SigningKey;

const ORIGIN: &str = "vy://brev.exempel.test";
const CHALLENGE: &[u8] = b"a challenge from the review";
/// 2026-12-16 in seconds since 1970.
const NOW: u64 = 1_797_379_200;

/// A device of a new account, its Vy-ID certificate stood in for by
/// `name`'s bytes.
fn device(name: &str, one_time: usize) -> Device {
    let account = SigningKey::from_bytes(&random::<32>().unwrap().0);
    Device::new(&account, name.as_bytes(), NOW, one_time).unwrap()
}

fn bundle(d: &mut Device) -> Vec<u8> {
    let publication = d.publication(ORIGIN, CHALLENGE).unwrap();
    verify_publication(&publication, ORIGIN, CHALLENGE)
        .unwrap()
        .bundle()
}

/// The inner message of `e`, as only its recipient `to` reads it.
fn inner(to: &Device, e: &[u8]) -> Vec<u8> {
    to.unseal(e).unwrap().inner().to_vec()
}

/// Uppdraget, fråga 1: kan någon skicka om ett kuvert till en annan
/// mottagare? Ada writes to Bo, a first letter and a later one. Bo, who
/// opens the outer layer of both, tries to pass each on to Cy: as Ada
/// (her certificate, his key for the tag), and as himself. The relay tries
/// by writing Cy's device into the envelope. None of it opens at Cy, Cy
/// takes no session, and Ada's letters still open at Bo.
#[test]
fn review_0111_a_letter_cannot_be_passed_on_to_another_recipient() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 1);
    let mut cy = device("cy", 1);
    let mut a = ada.initiate(&bundle(&mut bo)).unwrap();
    let first = ada.seal(&mut a, TEXT, b"till Bo och ingen annan").unwrap();
    let (mut b, _) = bo.accept(&bo.unseal(&first).unwrap()).unwrap();
    let reply = bo.seal(&mut b, TEXT, b"svar").unwrap();
    a.open(&ada.unseal(&reply).unwrap()).unwrap();
    let later = ada.seal(&mut a, TEXT, b"ocksa bara till Bo").unwrap();
    // Cy has a bundle out, so a first letter to Cy has prekeys to name.
    let _ = bundle(&mut cy);
    let ids = cy.one_time_ids();

    for e in [&first, &later] {
        let taken = inner(&bo, e);
        // Bo as Ada: her certificate inside, his own identity key for the
        // tag, which must be hers.
        let as_ada = sealed::wrap_as(
            bo.identity_for_tests(),
            ada.cert(),
            b"ada",
            cy.cert(),
            &taken,
        );
        assert_eq!(cy.unseal(&as_ada).err(), Some(Error::Signature));
        // Bo as Bo: the tag holds, but the inner message is Bo's.
        let as_bo = sealed::wrap_as(bo.identity_for_tests(), bo.cert(), b"bo", cy.cert(), &taken);
        assert_eq!(cy.unseal(&as_bo).err(), Some(Error::WrongRecipient));
        // The relay writes Cy's device into the envelope: the content is
        // sealed to Bo's identity key under the head it had.
        let mut moved = e.clone();
        moved[2..18].copy_from_slice(&cy.id());
        assert_eq!(peek(&moved), Ok(cy.id()));
        assert_eq!(cy.unseal(&moved).err(), Some(Error::Decrypt));
    }
    assert_eq!(cy.one_time_ids(), ids, "nothing of Cy's was taken");
    // What Bo did with copies changed nothing for him.
    assert_eq!(
        &b.open(&bo.unseal(&later).unwrap()).unwrap().text[..],
        b"ocksa bara till Bo"
    );
}

/// Uppdraget, fråga 3: kan en sida välja art så att något oväntat händer?
/// Not on the way: the art is sealed with the text, so a letter of the
/// page's data and a letter of text are as long, first letters and later
/// ones, for every length a page may write. The relay cannot tell them
/// apart, and a page cannot use the art to make a letter longer or
/// shorter than its text makes it.
#[test]
fn review_0111_the_art_does_not_show_in_the_length() {
    let ada = device("ada", 0);
    let mut bo = device("bo", 0);
    let mut a = ada.initiate(&bundle(&mut bo)).unwrap();
    let lengths: Vec<usize> = (0..=600).step_by(13).collect();
    let as_first: Vec<(usize, usize)> = lengths
        .iter()
        .map(|n| {
            let text = vec![b't'; *n];
            let t = ada.seal(&mut a, TEXT, &text).unwrap().len();
            let d = ada.seal(&mut a, payload::DATA, &text).unwrap().len();
            (t, d)
        })
        .collect();
    let hello = ada.seal(&mut a, TEXT, b"hej").unwrap();
    let (mut b, _) = bo.accept(&bo.unseal(&hello).unwrap()).unwrap();
    let reply = bo.seal(&mut b, TEXT, b"svar").unwrap();
    a.open(&ada.unseal(&reply).unwrap()).unwrap();
    assert!(a.answered());
    for (n, (t, d)) in lengths.iter().zip(&as_first) {
        assert_eq!(t, d, "a first letter of {n} bytes");
        let text = vec![b'l'; *n];
        let later_t = ada.seal(&mut a, TEXT, &text).unwrap().len();
        let later_d = ada.seal(&mut a, payload::DATA, &text).unwrap().len();
        assert_eq!((later_t, later_d), (*t, *t), "a later letter of {n} bytes");
    }
}
