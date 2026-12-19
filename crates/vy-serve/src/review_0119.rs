//! Granskning 0119 (Brev: ett brev inom sekunder också när reläet inte kan
//! vänta, `docs/reviews/0119-brev-snabbare.md`), fynd 1 and 2 as the relay
//! mends them. A round is one request: a `fetch` or an `ack` that asks
//! for it ends its answer with the next challenge, which the relay counts
//! per device and not per address, so ten pages behind one address go
//! round past the 120 challenges a minute that `nonce` holds the address
//! to; a page of before gets the answers it always got. And the relay
//! looks for envelopes past their time at most once a second, not at
//! every request. The page's half is in `modules/brev/src/tests.rs`.
//! Since granskning 0139 (`docs/reviews/0139-brev-runda.md`, fynd 1) a
//! challenge from an answer is its device's own, two at most.

use crate::brev::{Limits, Relay, EXPIRE_EVERY_MS, NEXT, NONCE, WAIT};
use crate::review_0113::{junk, person, relay, ORIGIN};
use std::net::{IpAddr, Ipv4Addr};
use vy_id::brev::{Mailbox, OP_PROVE, OP_PUBLISH};
use vy_id::client::Identity;

/// The address the pages share: an office's, a school's wifi's.
const OFFICE: Option<IpAddr> = Some(IpAddr::V4(Ipv4Addr::new(198, 51, 100, 7)));
/// What the relay lets one address ask `nonce` for in a minute
/// (`PER_MINUTE` in brev.rs).
const PER_MINUTE: usize = 120;

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// A second into a minute of the clock, so that a test's requests at it
/// are counted in one minute, as the relay counts.
fn a_minute_from_now() -> u64 {
    (now_ms() / 60_000 + 1) * 60_000 + 1_000
}

/// A request from the office to `relay` at `now`: the status and the
/// answer.
fn ask(relay: &Relay, verb: &str, body: &[u8], now: u64) -> (u16, Vec<u8>) {
    let r = relay.reply_at("POST", verb, &[&[1u8][..], body].concat(), OFFICE, now);
    (r.status, r.body)
}

/// A challenge from `nonce`, asked from the office at `now`.
fn challenge(relay: &Relay, now: u64) -> Option<[u8; NONCE]> {
    match ask(relay, "nonce", &[], now) {
        (200, body) => Some(body[1..].try_into().unwrap()),
        (429, _) => None,
        (status, _) => panic!("nonce answered {status}"),
    }
}

/// The envelopes' ids in an answer to `fetch`, and the next challenge
/// after them when it has one.
fn split(answer: &[u8]) -> (Vec<u64>, Option<[u8; NONCE]>) {
    assert_eq!(answer[0], 1);
    let count = u16::from_le_bytes([answer[1], answer[2]]);
    let mut at = 3;
    let mut ids = Vec::new();
    for _ in 0..count {
        ids.push(u64::from_le_bytes(answer[at..at + 8].try_into().unwrap()));
        at += 10 + usize::from(u16::from_le_bytes([answer[at + 8], answer[at + 9]]));
    }
    let next = match answer.len() - at {
        0 => None,
        NONCE => Some(answer[at..].try_into().unwrap()),
        n => panic!("{n} bytes after the envelopes"),
    };
    (ids, next)
}

/// A page in a browser at the office: an account's device on the relay.
struct Page {
    id: Identity,
    mail: Mailbox,
}

impl Page {
    /// Account `name`, number `uid`, with its device registered from the
    /// office at `now`.
    fn new(relay: &Relay, name: &str, uid: u16, now: u64) -> Page {
        let id = person(name, uid);
        let mut mail = Mailbox::new(&id);
        let n = challenge(relay, now).unwrap();
        let publication = mail
            .device(&id, ORIGIN, OP_PUBLISH, &n, now / 1000)
            .unwrap();
        let (status, _) = ask(relay, "device", &[&n[..], &publication].concat(), now);
        assert_eq!(status, 200);
        Page { id, mail }
    }

    fn device(&self) -> [u8; 16] {
        self.mail.device_cert(ORIGIN).unwrap().id()
    }

    /// The challenge and the device's proof over it.
    fn proven(&mut self, nonce: &[u8; NONCE]) -> Vec<u8> {
        let proof = self
            .mail
            .device(&self.id, ORIGIN, OP_PROVE, nonce, now_ms() / 1000)
            .unwrap();
        [&nonce[..], &proof].concat()
    }

    /// A `fetch` over `nonce` from the start of the queue, asking `asks`.
    fn fetch(&mut self, relay: &Relay, nonce: &[u8; NONCE], asks: u8, now: u64) -> (u16, Vec<u8>) {
        let body = [&self.proven(nonce)[..], &0u64.to_le_bytes(), &[asks]].concat();
        ask(relay, "fetch", &body, now)
    }

    /// An `ack` of `ids` over `nonce`, with `after` after the ids.
    fn ack(
        &mut self,
        relay: &Relay,
        nonce: &[u8; NONCE],
        ids: &[u64],
        after: &[u8],
        now: u64,
    ) -> (u16, Vec<u8>) {
        let mut body = self.proven(nonce);
        body.push(ids.len() as u8);
        for id in ids {
            body.extend_from_slice(&id.to_le_bytes());
        }
        body.extend_from_slice(after);
        ask(relay, "ack", &body, now)
    }
}

/// Fynd 1: ten pages behind the office's address, none of which the relay
/// can let wait (two others wait already), go round every four seconds:
/// 15 rounds a minute each, 150 together, past the 120 challenges a minute
/// the address may ask `nonce` for. Each round's challenge comes in the
/// answer to the one before: every round is answered, with the next, and
/// the address has as many `nonce` left as the ten took to begin, not
/// fewer. Once the address has asked `nonce` past its limit, the pages
/// still go round.
#[test]
fn review_0119_ten_pages_behind_one_address_go_round_past_the_limit() {
    let (relay, dir) = relay("0119-ten");
    relay.set_limits(Limits {
        max_waiting: 0,
        ..Limits::default()
    });
    let now = a_minute_from_now();
    // Each page registers with a challenge, and begins with one.
    let mut pages: Vec<Page> = (0..10)
        .map(|i| Page::new(&relay, &format!("sida{i}"), 100 + i, now))
        .collect();
    let mut held: Vec<[u8; NONCE]> = pages
        .iter()
        .map(|_| challenge(&relay, now).unwrap())
        .collect();
    let begun = 2 * pages.len();
    for round in 0..15 {
        for (page, nonce) in pages.iter_mut().zip(held.iter_mut()) {
            let (status, answer) = page.fetch(&relay, nonce, WAIT | NEXT, now + round * 4_000);
            assert_eq!(status, 200, "round {round}");
            let (ids, next) = split(&answer);
            assert!(ids.is_empty());
            *nonce = next.expect("the next challenge");
        }
    }
    let left = (0..PER_MINUTE)
        .take_while(|_| challenge(&relay, now + 58_000).is_some())
        .count();
    assert_eq!(left, PER_MINUTE - begun, "150 rounds took none of them");
    for (page, nonce) in pages.iter_mut().zip(held.iter()) {
        assert_eq!(page.fetch(&relay, nonce, WAIT | NEXT, now + 58_000).0, 200);
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// A page of before, cached in a client, asks for no next challenge: its
/// `fetch` (1 or 0 last) and its `ack` (the ids last) get the answers they
/// always got, and it goes on asking `nonce`. A page of now gets the
/// next challenge after the envelopes of a `fetch`, and as the answer to
/// an `ack`, good for one request of either kind. Anything else in those
/// places is malformed.
#[test]
fn review_0119_a_page_of_before_gets_the_answers_it_always_got() {
    let (relay, dir) = relay("0119-before");
    // Nothing waits: an empty queue is answered at once.
    relay.set_limits(Limits {
        max_waiting: 0,
        ..Limits::default()
    });
    let now = a_minute_from_now();
    let mut bo = Page::new(&relay, "bosse", 1, now);
    for asks in [0, WAIT] {
        let n = challenge(&relay, now).unwrap();
        assert_eq!(bo.fetch(&relay, &n, asks, now), (200, vec![1, 0, 0]));
    }
    assert_eq!(ask(&relay, "send", &junk(&bo.device(), 1), now).0, 200);
    let n = challenge(&relay, now).unwrap();
    let (status, before) = bo.fetch(&relay, &n, 0, now);
    assert_eq!(status, 200);
    let (ids, next) = split(&before);
    assert_eq!((ids.len(), next), (1, None));
    // The same, with the next challenge after the envelope.
    let n = challenge(&relay, now).unwrap();
    let (status, now_) = bo.fetch(&relay, &n, NEXT, now);
    assert_eq!(status, 200);
    assert_eq!(now_[..before.len()], before[..]);
    let given = split(&now_).1.unwrap();
    // Good once, for an `ack` that asks for the next one.
    let (status, answer) = bo.ack(&relay, &given, &ids, &[NEXT], now);
    assert_eq!((status, answer.len()), (200, 1 + NONCE));
    assert_eq!(bo.ack(&relay, &given, &[], &[NEXT], now).0, 403);
    let after: [u8; NONCE] = answer[1..].try_into().unwrap();
    // An `ack` of before: the answer is the version.
    let n = challenge(&relay, now).unwrap();
    assert_eq!(bo.ack(&relay, &n, &[], &[], now), (200, vec![1]));
    // Malformed: another byte after the ids, two, or other bits in a fetch.
    for wrong in [&[WAIT][..], &[NEXT, NEXT], &[0]] {
        let n = challenge(&relay, now).unwrap();
        assert_eq!(bo.ack(&relay, &n, &[], wrong, now).0, 400, "{wrong:?}");
    }
    for asks in [4, 0x80, 0xFF] {
        let n = challenge(&relay, now).unwrap();
        assert_eq!(bo.fetch(&relay, &n, asks, now).0, 400, "{asks}");
    }
    // The challenge from the `ack` holds for a fetch.
    let (status, answer) = bo.fetch(&relay, &after, WAIT | NEXT, now);
    assert_eq!(status, 200);
    assert!(split(&answer).1.is_some());
    let _ = std::fs::remove_dir_all(dir);
}

/// What a device gets is counted per device: 120 next challenges in a
/// minute. Past them an answer has none, and the page asks `nonce` as a
/// page of before does, counted per address; the next minute it has them
/// again. One device cannot go round as fast as it likes.
#[test]
fn review_0119_a_device_gets_at_most_120_next_challenges_a_minute() {
    let (relay, dir) = relay("0119-device");
    relay.set_limits(Limits {
        max_waiting: 0,
        ..Limits::default()
    });
    let now = a_minute_from_now();
    let mut bo = Page::new(&relay, "bosse", 1, now);
    let mut n = challenge(&relay, now).unwrap();
    let mut given = 0;
    // At most twice the limit (granskning 0139, fynd 3): without one the
    // loop ends there, and the count below says so.
    for _ in 0..2 * 120 {
        let (status, answer) = bo.fetch(&relay, &n, WAIT | NEXT, now);
        assert_eq!(status, 200);
        match split(&answer).1 {
            Some(next) => {
                n = next;
                given += 1;
            }
            None => break,
        }
    }
    assert_eq!(given, 120);
    let n = challenge(&relay, now).unwrap();
    let (status, answer) = bo.fetch(&relay, &n, WAIT | NEXT, now);
    assert_eq!((status, split(&answer).1), (200, None));
    let n = challenge(&relay, now + 60_000).unwrap();
    let (status, answer) = bo.fetch(&relay, &n, WAIT | NEXT, now + 60_000);
    assert_eq!(status, 200);
    assert!(split(&answer).1.is_some(), "a new minute");
    let _ = std::fs::remove_dir_all(dir);
}

/// A fetch that waited ends with a challenge good for its two minutes
/// from the answer, not from when the fetch came: made small here, a
/// challenge that held only from the start of the wait would have run out
/// before the answer.
#[test]
fn review_0119_a_waiting_fetchs_challenge_holds_from_its_answer() {
    let (relay, dir) = relay("0119-wait");
    let mut bo = Page::new(&relay, "bosse", 1, now_ms());
    relay.set_limits(Limits {
        wait_ms: 400,
        nonce_ms: 300,
        ..Limits::default()
    });
    let n = challenge(&relay, now_ms()).unwrap();
    let began = std::time::Instant::now();
    let (status, answer) = bo.fetch(&relay, &n, WAIT | NEXT, now_ms());
    assert!(began.elapsed() >= std::time::Duration::from_millis(400));
    assert_eq!(status, 200);
    let (ids, next) = split(&answer);
    assert!(ids.is_empty());
    let (status, _) = bo.fetch(&relay, &next.unwrap(), NEXT, now_ms());
    assert_eq!(status, 200);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0139, fynd 1: a challenge from an answer was one like any
/// other, and each round renewed its two minutes, so an address held as
/// many as its accounts went round for, on top of those `nonce` gave it:
/// the reviewer held 480 with two accounts. Now one is its device's own,
/// good only for that device's `fetch` and `ack`, and a device holds at
/// most two. Two accounts at one address turn 100 challenges from `nonce`
/// into challenges from answers: four of them are good, the newest two of
/// each. Neither is good for the other account, nor for `delete` or
/// `device`, and trying does not take it.
#[test]
fn review_0139_a_challenge_from_an_answer_is_its_devices_and_two_at_most() {
    let (relay, dir) = relay("0139-bound");
    relay.set_limits(Limits {
        max_waiting: 0,
        ..Limits::default()
    });
    let now = a_minute_from_now();
    let mut pages = [
        Page::new(&relay, "ada", 1, now),
        Page::new(&relay, "bosse", 2, now),
    ];
    let mut held: [Vec<[u8; NONCE]>; 2] = Default::default();
    for _ in 0..50 {
        for (page, held) in pages.iter_mut().zip(held.iter_mut()) {
            let n = challenge(&relay, now).unwrap();
            let (status, answer) = page.fetch(&relay, &n, NEXT, now);
            assert_eq!(status, 200);
            held.push(split(&answer).1.expect("the next challenge"));
        }
    }
    let [ada, _] = &mut pages;
    let bos = *held[1].last().unwrap();
    assert_eq!(ada.fetch(&relay, &bos, 0, now).0, 403, "Bo's, by Ada");
    let adas = *held[0].last().unwrap();
    let delete = ada.proven(&adas);
    assert_eq!(ask(&relay, "delete", &delete, now).0, 403);
    let publication = ada
        .mail
        .device(&ada.id, ORIGIN, OP_PUBLISH, &adas, now / 1000)
        .unwrap();
    let device = [&adas[..], &publication].concat();
    assert_eq!(ask(&relay, "device", &device, now).0, 403);
    let good: Vec<usize> = pages
        .iter_mut()
        .zip(&held)
        .map(|(page, held)| {
            held.iter()
                .filter(|n| page.fetch(&relay, n, 0, now).0 == 200)
                .count()
        })
        .collect();
    assert_eq!(good, [2, 2], "of 50 each");
    let _ = std::fs::remove_dir_all(dir);
}

/// Fynd 2: every request ran `expire`, which goes through every queue on
/// the relay, up to 50 000 envelopes. Now it does so at most once a
/// second: an envelope past its time may wait for its fetch a second
/// longer, of its 30 days, and is then gone; and a clock that goes back
/// does not stop the looking.
#[test]
fn review_0119_the_relay_looks_for_old_envelopes_at_most_once_a_second() {
    let (relay, dir) = relay("0119-expire");
    let t = a_minute_from_now();
    let bo = Page::new(&relay, "bosse", 1, t);
    assert_eq!(relay.expired_at(), Some(t));
    relay.set_limits(Limits {
        ttl_ms: 500,
        ..Limits::default()
    });
    assert_eq!(ask(&relay, "send", &junk(&bo.device(), 1), t + 100).0, 200);
    challenge(&relay, t + 700).unwrap();
    assert_eq!(relay.expired_at(), Some(t));
    assert_eq!(relay.queued_in_all(), 1, "past its time, not looked for");
    challenge(&relay, t + EXPIRE_EVERY_MS).unwrap();
    assert_eq!(relay.expired_at(), Some(t + EXPIRE_EVERY_MS));
    assert_eq!(relay.queued_in_all(), 0);
    // A clock that has gone back: looked at once, and then a second on.
    challenge(&relay, t - 60_000).unwrap();
    assert_eq!(relay.expired_at(), Some(t - 60_000));
    challenge(&relay, t - 60_000 + 999).unwrap();
    assert_eq!(relay.expired_at(), Some(t - 60_000));
    let _ = std::fs::remove_dir_all(dir);
}
