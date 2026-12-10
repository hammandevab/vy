//! Review 0068 (docs/reviews/0068-vy-id-2.md): what the reviewer tried
//! against the assertion a page is given (SPEC-G.2.4). The tests here
//! hold, and are the evidence for what the review page says holds.

use crate::client::Identity;
use crate::{assert_message, level, signed_by, tag, verify_assertion, Cert, Error, Issuer};

/// The first bytes of everything that is signed or sealed, by name.
const TAGS: [(&str, &[u8]); 10] = [
    ("CERT", tag::CERT),
    ("ASSERT", tag::ASSERT),
    ("NONCE", tag::NONCE),
    ("REGISTER", tag::REGISTER),
    ("LOGIN", tag::LOGIN),
    ("RENEW", tag::RENEW),
    ("PASSWORD", tag::PASSWORD),
    ("DELETE", tag::DELETE),
    ("DECOY", tag::DECOY),
    ("SEAL", tag::SEAL),
];

fn ada() -> Identity {
    let said = Cert {
        level: level::PASSWORD,
        uid: [7; 16],
        key: [0; 32],
        issued: 1_800_000_000,
        expires: 1_800_086_400,
        name: "ada".into(),
        issuer: "id.example".into(),
    };
    Identity::told(said, [5; 32], &[3; 32]).unwrap()
}

/// The threat analysis, point 4: no question can be chosen so that the
/// signature a page gets holds as something else. The author's test
/// (`spec_g_2_4_a_page_cannot_have_a_request_signed`) tries one body
/// against three of the service's verbs. This is why it holds for every
/// question: what the identity key signs for a page always begins with
/// the assertion's own first bytes, every purpose has first bytes that
/// end in the one zero byte they have, and so none begins another. A
/// message for one purpose and a message for another differ before the
/// page's question has begun.
#[test]
fn review_0068_what_a_page_has_signed_is_an_assertion_whatever_it_asks() {
    for (i, (name, first)) in TAGS.iter().enumerate() {
        assert_eq!(first.last(), Some(&0), "{name} ends with a zero byte");
        assert_eq!(first.iter().filter(|b| **b == 0).count(), 1, "{name}");
        for (j, (other, begins)) in TAGS.iter().enumerate() {
            assert!(
                i == j || !first.starts_with(begins),
                "{name} begins as {other} does"
            );
        }
    }
    let ada = ada();
    let key = ada.who().key;
    let cert = ada.cert().to_vec();
    for (name, purpose) in TAGS {
        if purpose == tag::ASSERT {
            continue;
        }
        // A question that is another purpose's message from its first
        // byte: the tag, the service's host as the service writes it,
        // and a body.
        let mut question = purpose.to_vec();
        question.push(10);
        question.extend_from_slice(b"id.example");
        question.extend_from_slice(&[1; 41]);
        for origin in ["vy://spel.example", "vy://id.example", "vy://a"] {
            let message = assert_message(origin, &question, &cert);
            assert!(message.starts_with(tag::ASSERT), "{name}");
            let assertion = ada.assert(origin, &question).unwrap();
            let sig: [u8; 64] = assertion[assertion.len() - 64..].try_into().unwrap();
            assert!(
                signed_by(&key, &[message.as_slice()], &sig),
                "the assertion's own"
            );
            assert!(
                !signed_by(&key, &[question.as_slice()], &sig),
                "{name}: the question as it is, for a page at {origin}"
            );
            assert!(
                !signed_by(&key, &[purpose, &question[purpose.len()..]], &sig),
                "{name}: the question in parts"
            );
        }
    }
}

/// SPEC-G.2.4: an assertion holds for the origin as the client wrote it,
/// byte for byte. A server that names its own origin in any other way
/// (the port 443 written out, a capital, a slash after it) takes no
/// assertion at all; it does not take one meant for somebody else.
#[test]
fn review_0068_an_origin_has_one_spelling() {
    let ada = ada();
    let trusted = [Issuer {
        host: "id.example",
        key: ada.issuer_key(),
    }];
    let assertion = ada.assert("vy://spel.example", b"question").unwrap();
    let at =
        |origin: &str| verify_assertion(&assertion, origin, b"question", 1_800_000_100, &trusted);
    assert_eq!(at("vy://spel.example").map(|c| c.name), Ok("ada".into()));
    for other in [
        "vy://spel.example:443",
        "vy://Spel.example",
        "vy://spel.example/",
        "vy://spel.example.",
        "https://spel.example",
        "spel.example",
    ] {
        assert_eq!(at(other).map(|c| c.name), Err(Error::Signature), "{other}");
    }
}
