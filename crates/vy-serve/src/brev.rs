//! Brev's relay (docs/brev/README.md): a queue of sealed envelopes for
//! each device, and the public keys a device publishes. Nothing here can
//! open an envelope, and nothing of one is ever logged. Since steg 1b an
//! envelope says nothing of who sent it (sealed sender, beslut 8): the
//! relay reads the recipient's device and the length, and keeps who sent
//! it only as the address the request came from, in memory, for the
//! counts below.
//!
//! A site has a relay when it is an ID service and the relay is turned on
//! (`Config::brev_relay`, `VY_BREV_RELAY=1`; off by default): a device is
//! registered with a Vy-ID certificate of this site's own service, and the
//! relay's origin is the one the service signs as (`vy://<host>`), which
//! is the origin a page fetched from this site has. Without it everything
//! under [`BREV_PREFIX`] is 404.
//!
//! Every request is a `POST` to `/_vy/brev/<verb>` with a body of at most
//! [`vy_id::MAX_BODY`] bytes that begins with the version 1; every
//! answer to one that holds begins with it too. The formats of what is
//! published, handed out, sent and proven are `vy_brev`'s.
//!
//! | Verb | Body after the version | Answer after the version |
//! | --- | --- | --- |
//! | `nonce` | – | a challenge, [`NONCE`] bytes, good for one request within two minutes |
//! | `device` | challenge, publication (`vy_brev::Device::publication`) | how many one-time prekeys the relay holds for the device (one byte) |
//! | `keys` | an account's name | its device's bundle (`vy_brev::Published::bundle`), with a one-time prekey that is then gone |
//! | `send` | an envelope (`vy_brev::peek` reads its recipient) | its id in the recipient's queue (eight bytes) |
//! | `fetch` | challenge, proof (`vy_brev::Device::prove`), a cursor (eight bytes), what it asks for (one byte: [`WAIT`], [`NEXT`]) | how many envelopes (two bytes), then for each its id (eight), its length (two) and its bytes; then the next challenge when it asked for one |
//! | `ack` | challenge, proof, a count (one byte) and that many ids, then [`NEXT`] when it asks for the next challenge | the next challenge when it asked for one |
//! | `delete` | challenge, proof | – |
//!
//! What it holds to (granskning 0109, fynd 3): `nonce` and `keys` are
//! counted per address, and so is `send`, an IPv6 address by its /64 as
//! the ID service counts. One address may have at most
//! [`Limits::max_envelopes`] envelopes waiting in one queue and
//! [`Limits::max_from_one`] in all; a queue holds at most
//! [`Limits::max_queue`] envelopes and [`Limits::max_bytes`] bytes, and
//! all queues together at most [`Limits::max_total`] envelopes, each for
//! [`Limits::ttl_ms`]. A `fetch` that finds nothing waits up to
//! [`Limits::wait_ms`] for an envelope when it asks to, fewer than
//! [`Limits::max_waiting`] already do, and no other `fetch` of the same
//! account or from the same address waits.
//!
//! A round is one request (granskning 0119, fynd 1): a `fetch` or an
//! `ack` that asks for it ends its answer with the next challenge. That
//! challenge is not counted per address, which many pages may share (an
//! office, a school's wifi, a mobile operator's CGNAT, a VPN), but per
//! device, [`NEXTS_PER_MINUTE`] a minute; past it an answer has none, and
//! the page asks `nonce` as a page of before does for every round. It is
//! the device's own, good only for its `fetch` and `ack`, and a device
//! holds at most [`GIVEN_PER_DEVICE`] (granskning 0139, fynd 1): the
//! challenges of `nonce` are as many as before, per address and in all,
//! and an address holds two more for each device that goes round there.
//! A page of before asks for none, and gets the answers it always got.
//! The relay looks for envelopes past their time at most
//! once a second ([`EXPIRE_EVERY_MS`], granskning 0119, fynd 2), not at
//! every request.
//!
//! Since granskning 0113 (fynd 2 and 3) a relay that is full is not full
//! for everybody: past [`Limits::max_total`] each device's queue still
//! takes [`Limits::promised`] envelopes, and each address may have that
//! many waiting in all queues, so a sender who fills the relay with
//! envelopes to queues of its own fills no one else's. Nothing that waits
//! is ever dropped to make room. The relay holds at most
//! [`Limits::max_devices`] devices, current and replaced together, and
//! remembers at most [`Limits::max_seen`] hashes of acknowledged envelopes
//! for all of them. When it holds as many devices as it may, an account
//! that has one there still gets a new one, in place of its own oldest;
//! a new account is told [`FULL`] (granskning 0138, fynd 2).
//!
//! A new device of an account takes the place of the one it had (beslut
//! 9), and the old one is replaced, not removed (fynd 1): its bundle is
//! handed out no more and `send` to it is 410, which tells the sender's
//! page to fetch the new bundle; its own `fetch` still gets what waits in
//! its queue, and then 410, which tells its page that another device has
//! taken over. A replaced device is forgotten after [`Limits::ttl_ms`].
//!
//! The queues and the keys are kept in `brev/` of the ID service's
//! directory: a directory per device with `device` (what it published,
//! all public) and, for a replaced one, an empty file whose name says when
//! (`replaced-<ms in hex>`); and one directory, [`QUEUE`], with a file per
//! envelope of every queue, named for its device, its id and its time,
//! and ending in [`PROMISED`] when it came past [`Limits::max_total`].
//! A directory never gives back the room its names took, so one for all
//! envelopes takes what the most there have been at once took, which the
//! limits bound, where one per queue would take what each queue ever held
//! (granskning 0138, fynd 1). A start moves a device's `q/` and its
//! `replaced` of before into place. The address an envelope came from is
//! kept in memory only; who sent it the relay never knows.

use crate::Reply;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::net::{IpAddr, Ipv6Addr};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use vy_brev::{Published, DEVICE_ID};

/// Where requests to the relay begin.
pub const BREV_PREFIX: &str = "/_vy/brev/";

/// The answer to a device whose Vy-ID is not an account of this ID
/// service. The page Brev reads it word for word (its `relay.rs`).
pub const NOT_THIS_SERVICE: &str = "not an account of this ID service";
/// The answer (503) when the relay has no room: for a device of an
/// account that has none there, and for an envelope past what it
/// promises. The page Brev reads it word for word (its `relay.rs`).
pub const FULL: &str = "the relay is full";
/// The version of the bodies.
const VERSION: u8 = 1;
/// The length of a challenge.
pub const NONCE: usize = 32;
/// The length of a device's proof: its id and a signature.
const PROOF: usize = DEVICE_ID + 64;
/// How the name of an envelope's file ends when it came past
/// [`Limits::max_total`], so that a start counts it as before.
const PROMISED: &str = "-p";
/// The directory in `brev/` with every queue's envelopes.
pub(crate) const QUEUE: &str = "queue";
/// What a device's own queue was called before granskning 0138.
const QUEUE_BEFORE: &str = "q";
/// A replaced device's mark: before granskning 0138 a file with the time
/// in it, now an empty file with the time after a dash in its name, which
/// takes no block of the volume.
const REPLACED: &str = "replaced";
/// The most challenges out at once.
const NONCES: usize = 10_000;
/// The most requests for a challenge or a bundle from one address in a
/// minute.
const PER_MINUTE: u32 = 120;
/// The last byte of a `fetch`: it may wait for an envelope.
pub const WAIT: u8 = 1;
/// The last byte of a `fetch`, and the byte after an `ack`'s ids: its
/// answer ends with the next challenge (granskning 0119, fynd 1).
pub const NEXT: u8 = 2;
/// The most challenges given in answers that one device holds at once:
/// one for each of two windows of the same account (granskning 0139,
/// fynd 1).
const GIVEN_PER_DEVICE: usize = 2;
/// The most challenges one device gets in answers in a minute. A page the
/// relay cannot let wait goes round every four seconds, 15 a minute, and
/// one that acknowledges a queue of a thousand envelopes, sixteen at a
/// time, about 126; past it the page asks `nonce`, counted per address.
const NEXTS_PER_MINUTE: u32 = 120;
/// How often at most the relay looks through every queue for envelopes
/// past their time (granskning 0119, fynd 2): one a second may wait that
/// much longer, of its 30 days.
pub(crate) const EXPIRE_EVERY_MS: u64 = 1_000;
/// The most envelopes one address sends in a minute.
const SENDS_PER_MINUTE: u32 = 60;
/// The most addresses (or devices) counted in a minute: past it, one not
/// counted yet is refused until the minute is over, and those counted
/// keep their count.
const ADDRESSES: usize = 100_000;
/// How long after its certificate ran out a device may still register:
/// the wallet renews the certificate when it has less than a day left,
/// before it publishes (SPEC-9.5.6), so one that ran out longer ago is an
/// account nobody renews, as a deleted one is not (fynd 7). A device
/// registered before is read again at a start whatever its certificate
/// says.
pub const DEVICE_GRACE_S: u64 = 24 * 3600;
/// The most replaced devices an account has on the relay: past it the
/// one replaced longest ago goes, with its queue.
const MAX_REPLACED: usize = 2;
/// The most envelopes and bytes one `fetch` answers with.
const FETCH_MOST: usize = 64;
const FETCH_BYTES: usize = 256 * 1024;

/// What the relay holds to.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Envelopes one sender's address (an IPv6 address by its /64) may
    /// have waiting in one device's queue: one address cannot fill a
    /// queue (fynd 3).
    pub max_envelopes: usize,
    /// Envelopes in one device's queue, from everyone (beslut 7).
    pub max_queue: usize,
    /// Bytes of envelopes in one device's queue.
    pub max_bytes: usize,
    /// Envelopes one sender's address may have waiting in all queues.
    pub max_from_one: usize,
    /// Envelopes in all queues together, besides those that came past
    /// it ([`Limits::promised`]): each is a file on the volume that the ID
    /// service's accounts are on (fynd 3).
    pub max_total: usize,
    /// Envelopes past `max_total`: once the others fill it, a device's
    /// queue still takes this many, and one address may have this many
    /// waiting in all queues (granskning 0113, fynd 2). A sender who fills
    /// the relay through queues of its own fills no one else's, and nothing
    /// that waits is dropped to make room. They add at most
    /// `max_devices × promised` envelopes.
    pub promised: usize,
    /// Devices on the relay, current and replaced together (granskning
    /// 0113, fynd 3). Past it a new device of an account that has one
    /// takes the place of the account's oldest, and one of an account that
    /// has none is refused (granskning 0138, fynd 2). Each is a directory
    /// and a file of a block on the volume, and its bundle in memory,
    /// about 4 KiB with all its one-time keys.
    pub max_devices: usize,
    /// Hashes of acknowledged envelopes, for all devices together, that
    /// the relay remembers to refuse one sent again: past it the oldest
    /// goes (granskning 0113, fynd 3).
    pub max_seen: usize,
    /// How long an envelope waits to be fetched and acknowledged, and how
    /// long a replaced device is kept.
    pub ttl_ms: u64,
    /// How long a `fetch` waits for an envelope.
    pub wait_ms: u64,
    /// How many `fetch` requests wait at once: each holds one of the
    /// server's threads (`crate::WORKERS`). One account or address holds
    /// at most one of them.
    pub max_waiting: usize,
    /// How long a challenge holds.
    pub nonce_ms: u64,
}

impl Default for Limits {
    /// Beslut 7 and 11 in docs/brev/README.md: a thousand envelopes and
    /// 32 MiB a queue for 30 days, a wait of at most 20 s, two at a time;
    /// since granskning 0109, fifty from one address in a queue and a
    /// thousand in all, and 50 000 on the relay: about 200 MB on a disk
    /// with blocks of 4 KiB; and since granskning 0113, five more for
    /// each queue and each address once those are full, 10 000 devices
    /// and 65 536 hashes. At the most that is 100 000 envelopes, a block
    /// each and their names, about 426 MB, and the devices two blocks each
    /// and their names, about 84 MB: about 510 MB of the volume, measured
    /// in `review_0113_the_relays_devices_fit_its_own_budget`; and about
    /// 45 MB of memory (docs/brev/README.md).
    fn default() -> Limits {
        Limits {
            max_envelopes: 50,
            max_queue: 1000,
            max_bytes: 32 * 1024 * 1024,
            max_from_one: 1000,
            max_total: 50_000,
            promised: 5,
            max_devices: 10_000,
            max_seen: 65_536,
            ttl_ms: 30 * 24 * 3600 * 1000,
            wait_ms: 20_000,
            max_waiting: 2,
            nonce_ms: 120_000,
        }
    }
}

/// An asker's address as the relay counts it: an IPv4 address (also one
/// written as IPv6) whole, an IPv6 address by its /64, as the ID service
/// counts (`vy_id::service`): one machine has a whole /64 to take
/// addresses from.
fn counted(from: Option<IpAddr>) -> Option<IpAddr> {
    from.map(|a| match a {
        IpAddr::V4(_) => a,
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => IpAddr::V4(v4),
            None => IpAddr::V6(Ipv6Addr::from(u128::from(v6) & !u128::from(u64::MAX))),
        },
    })
}

/// Requests from each address (or device) in the current minute.
struct PerMinute<K> {
    minute: u64,
    counts: HashMap<K, u32>,
}

impl<K> Default for PerMinute<K> {
    fn default() -> PerMinute<K> {
        PerMinute {
            minute: 0,
            counts: HashMap::new(),
        }
    }
}

impl<K: Hash + Eq> PerMinute<K> {
    /// One more from `from` (an address counted, or a device) at `now`:
    /// whether it is within `most`.
    fn hit(&mut self, from: K, now: u64, most: u32) -> bool {
        let minute = now / 60_000;
        if self.minute != minute {
            self.minute = minute;
            self.counts.clear();
        }
        if !self.counts.contains_key(&from) && self.counts.len() >= ADDRESSES {
            return false;
        }
        let n = self.counts.entry(from).or_insert(0);
        *n = n.saturating_add(1);
        *n <= most
    }
}

/// An envelope in a queue: the bytes are in its file.
struct Queued {
    id: u64,
    expires: u64,
    len: usize,
    hash: [u8; 32],
    /// Who sent it, counted: `None` for one read from the disk at a start.
    from: Option<Option<IpAddr>>,
    /// Whether it came past [`Limits::max_total`].
    promised: bool,
}

/// A registered device.
struct Dev {
    uid: [u8; 16],
    name: String,
    published: Published,
    queue: Vec<Queued>,
    bytes: usize,
    /// When another device of the account took its place, in ms.
    replaced: Option<u64>,
}

struct State {
    /// `brev/` of the ID service's directory, once the site is one.
    dir: Option<PathBuf>,
    /// The ID service's host and key.
    issuer: Option<(String, [u8; 32])>,
    devices: HashMap<[u8; DEVICE_ID], Dev>,
    /// Challenges from `nonce`, and until when each holds.
    nonces: HashMap<[u8; NONCE], u64>,
    /// Challenges given in answers, each device's own, oldest first, and
    /// until when each holds: at most [`GIVEN_PER_DEVICE`] a device.
    given: HashMap<[u8; DEVICE_ID], Vec<([u8; NONCE], u64)>>,
    /// The account and the address of each `fetch` that waits.
    waiting: Vec<([u8; 16], Option<IpAddr>)>,
    next_id: u64,
    /// `nonce` and `keys` from each address in the current minute.
    asks: PerMinute<Option<IpAddr>>,
    /// `send` from each address in the current minute.
    sends: PerMinute<Option<IpAddr>>,
    /// Challenges given in answers to each device in the current minute.
    nexts: PerMinute<[u8; DEVICE_ID]>,
    /// When the relay last looked for envelopes past their time.
    expired_at: Option<u64>,
    /// Envelopes in all queues.
    queued: usize,
    /// Envelopes in all queues from each address.
    held_by: HashMap<Option<IpAddr>, usize>,
    /// Envelopes in all queues that came past `max_total`.
    promised: usize,
    /// Those from each address.
    promised_by: HashMap<Option<IpAddr>, usize>,
    /// Hashes of envelopes acknowledged lately, of all devices, and the
    /// order they came in: an envelope names its recipient, so its hash
    /// is one device's.
    seen: HashSet<[u8; 32]>,
    seen_order: VecDeque<[u8; 32]>,
    limits: Limits,
}

/// A site's relay.
pub(crate) struct Relay {
    state: Mutex<State>,
    /// Woken when an envelope arrives.
    arrived: Condvar,
}

fn text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

fn ok(body: Vec<u8>) -> Reply {
    Reply::new(
        200,
        [&[VERSION][..], &body].concat(),
        "application/octet-stream",
    )
    .header("Cache-Control", "no-store")
}

/// The answer to `fetch` after the version: the envelopes `found` (as
/// `State::after` gives them, none when empty), and `next` after them.
fn fetched(found: Vec<u8>, next: Option<[u8; NONCE]>) -> Vec<u8> {
    let mut out = if found.is_empty() { vec![0, 0] } else { found };
    if let Some(next) = next {
        out.extend_from_slice(&next);
    }
    out
}

/// What a replaced device and whoever writes to it are told.
fn gone() -> Reply {
    text(410, "replaced by a new device")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha256(bytes: &[u8]) -> [u8; 32] {
    vy_manifest::Hash::of(bytes).0
}

/// Write `bytes` beside `path` and move them over it: a reader finds the
/// old or the new, whole.
fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut beside = path.as_os_str().to_os_string();
    beside.push(".new");
    std::fs::write(&beside, bytes)?;
    std::fs::rename(&beside, path)
}

/// The account of a Vy-ID certificate that `issuer` signed for `key`: its
/// number, its name and until when it holds, in seconds since 1970. Its
/// time is not asked about here: a start reads every device registered
/// before (beslut 17), and `device` asks itself (fynd 7).
fn account(
    issuer: &(String, [u8; 32]),
    cert: &[u8],
    key: &[u8; 32],
) -> Option<([u8; 16], String, u64)> {
    let (said, _, _) = vy_id::Cert::parse(cert).ok()?;
    let held = vy_id::verify_cert(cert, &issuer.1, said.issued).ok()?;
    (held.issuer == issuer.0 && &held.key == key).then_some((held.uid, held.name, held.expires))
}

impl State {
    fn origin(&self) -> Option<String> {
        self.issuer.as_ref().map(|(host, _)| format!("vy://{host}"))
    }

    fn device_dir(&self, id: &[u8; DEVICE_ID]) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(hex(id)))
    }

    fn queue_dir(&self) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(QUEUE))
    }

    /// A challenge given out, taken: true when it was given and is fresh.
    fn take_nonce(&mut self, nonce: &[u8], now: u64) -> bool {
        let Ok(nonce) = <[u8; NONCE]>::try_from(nonce) else {
            return false;
        };
        self.nonces.remove(&nonce).is_some_and(|until| now < until)
    }

    /// A challenge the relay gave device `id` in an answer, taken: true
    /// when it was given and is fresh.
    fn take_given(&mut self, id: &[u8; DEVICE_ID], nonce: &[u8], now: u64) -> bool {
        let Some(list) = self.given.get_mut(id) else {
            return false;
        };
        let Some(i) = list.iter().position(|(n, _)| n[..] == *nonce) else {
            return false;
        };
        let (_, until) = list.remove(i);
        if list.is_empty() {
            self.given.remove(id);
        }
        now < until
    }

    /// A new challenge, good until `until`; none when the relay has no
    /// randomness.
    fn new_nonce(&mut self, until: u64) -> Option<[u8; NONCE]> {
        let mut nonce = [0u8; NONCE];
        getrandom::getrandom(&mut nonce).ok()?;
        self.nonces.insert(nonce, until);
        Some(nonce)
    }

    /// The next challenge for device `id`, whose request asked for one
    /// (`asked`) and was proven: none past [`NEXTS_PER_MINUTE`] for the
    /// device (granskning 0119, fynd 1). It is the device's alone, for its
    /// own `fetch` and `ack`, and the device has at most
    /// [`GIVEN_PER_DEVICE`]: a new one takes the place of its oldest
    /// (granskning 0139, fynd 1). None of them is among the challenges of
    /// `nonce`, which are as many as before, per address and in all.
    fn next_for(&mut self, id: &[u8; DEVICE_ID], asked: bool, now: u64) -> Option<[u8; NONCE]> {
        if !asked || !self.nexts.hit(*id, now, NEXTS_PER_MINUTE) {
            return None;
        }
        let mut nonce = [0u8; NONCE];
        getrandom::getrandom(&mut nonce).ok()?;
        let list = self.given.entry(*id).or_default();
        list.retain(|(_, until)| now < *until);
        if list.len() >= GIVEN_PER_DEVICE {
            list.remove(0);
        }
        list.push((nonce, now + self.limits.nonce_ms));
        Some(nonce)
    }

    /// Envelopes past their time are dropped from every queue, and their
    /// files with them; so are devices replaced longer ago than that. It
    /// goes through every queue, so it is done at most once in
    /// [`EXPIRE_EVERY_MS`] (granskning 0119, fynd 2), and again at once
    /// when the clock has gone back.
    fn expire(&mut self, now: u64) {
        if self
            .expired_at
            .is_some_and(|at| now >= at && now - at < EXPIRE_EVERY_MS)
        {
            return;
        }
        self.expired_at = Some(now);
        let ttl = self.limits.ttl_ms;
        let gone: Vec<([u8; DEVICE_ID], u64)> = self
            .devices
            .iter()
            .flat_map(|(id, dev)| {
                dev.queue
                    .iter()
                    .filter(|q| q.expires <= now)
                    .map(|q| (*id, q.id))
            })
            .collect();
        for (id, q) in gone {
            self.take_out(&id, q);
        }
        let old: Vec<[u8; DEVICE_ID]> = self
            .devices
            .iter()
            .filter(|(_, d)| d.replaced.is_some_and(|at| at.saturating_add(ttl) <= now))
            .map(|(id, _)| *id)
            .collect();
        for id in old {
            self.drop_device(&id);
        }
    }

    /// The device a proof over `nonce` is from, when it holds. The
    /// challenge is one from `nonce`, or for a `fetch` or an `ack` (`own`)
    /// one the relay gave the device the proof names in an answer; it is
    /// taken whether the proof holds or not.
    fn proven(
        &mut self,
        nonce: &[u8],
        proof: &[u8],
        own: bool,
        now: u64,
    ) -> Option<[u8; DEVICE_ID]> {
        let id: [u8; DEVICE_ID] = proof.get(..DEVICE_ID)?.try_into().ok()?;
        if !self.take_nonce(nonce, now) && !(own && self.take_given(&id, nonce, now)) {
            return None;
        }
        let origin = self.origin()?;
        let dev = self.devices.get(&id)?;
        vy_brev::verify_proof(&dev.published.cert, &origin, nonce, proof).then_some(id)
    }

    /// The envelopes after `cursor` in the queue of `id`, as `fetch`
    /// answers them; none when there are none.
    fn after(&self, id: &[u8; DEVICE_ID], cursor: u64) -> Vec<u8> {
        let (Some(dev), Some(dir)) = (self.devices.get(id), self.queue_dir()) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut count = 0u16;
        for q in dev.queue.iter().filter(|q| q.id > cursor) {
            if usize::from(count) == FETCH_MOST || out.len() + q.len > FETCH_BYTES {
                break;
            }
            let Ok(bytes) = std::fs::read(queue_file(&dir, id, q)) else {
                continue;
            };
            out.extend_from_slice(&q.id.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
            count += 1;
        }
        if count == 0 {
            return Vec::new();
        }
        [&count.to_le_bytes()[..], &out].concat()
    }

    /// Envelope `qid` taken out of the queue of `device`, its file removed
    /// and its hash remembered.
    fn take_out(&mut self, device: &[u8; DEVICE_ID], qid: u64) -> bool {
        let dir = self.queue_dir();
        let Some(dev) = self.devices.get_mut(device) else {
            return false;
        };
        let Some(i) = dev.queue.iter().position(|q| q.id == qid) else {
            return false;
        };
        let q = dev.queue.remove(i);
        dev.bytes -= q.len;
        if let Some(dir) = dir {
            let _ = std::fs::remove_file(queue_file(&dir, device, &q));
        }
        self.queued -= 1;
        self.unhold(&q);
        self.remember(q.hash);
        true
    }

    /// Envelope `q` counted out: of the relay's envelopes past
    /// `max_total`, and of its address's.
    fn unhold(&mut self, q: &Queued) {
        if q.promised {
            self.promised -= 1;
        }
        let Some(from) = q.from else {
            return;
        };
        lower(&mut self.held_by, from);
        if q.promised {
            lower(&mut self.promised_by, from);
        }
    }

    /// The hash of an envelope taken out, remembered: past
    /// [`Limits::max_seen`] the oldest is forgotten.
    fn remember(&mut self, hash: [u8; 32]) {
        if self.limits.max_seen == 0 || !self.seen.insert(hash) {
            return;
        }
        self.seen_order.push_back(hash);
        while self.seen_order.len() > self.limits.max_seen {
            if let Some(old) = self.seen_order.pop_front() {
                self.seen.remove(&old);
            }
        }
    }

    /// Device `id` forgotten: its keys, its queue, its directory and the
    /// challenges it was given.
    fn drop_device(&mut self, id: &[u8; DEVICE_ID]) {
        self.given.remove(id);
        let Some(dev) = self.devices.remove(id) else {
            return;
        };
        self.queued -= dev.queue.len();
        let queue_dir = self.queue_dir();
        for q in &dev.queue {
            self.unhold(q);
            if let Some(dir) = &queue_dir {
                let _ = std::fs::remove_file(queue_file(dir, id, q));
            }
        }
        if let Some(dir) = self.device_dir(id) {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// One less from `from` in `counts`.
fn lower(counts: &mut HashMap<Option<IpAddr>, usize>, from: Option<IpAddr>) {
    if let Some(n) = counts.get_mut(&from) {
        *n = n.saturating_sub(1);
        if *n == 0 {
            counts.remove(&from);
        }
    }
}

/// The file of envelope `q` to `device` in [`QUEUE`].
fn queue_file(queue_dir: &Path, device: &[u8; DEVICE_ID], q: &Queued) -> PathBuf {
    queue_path(queue_dir, device, (q.id, q.expires, q.promised))
}

/// The file in [`QUEUE`] of the envelope to `device` with id, time and
/// mark `(id, expires, promised)`.
fn queue_path(queue_dir: &Path, device: &[u8; DEVICE_ID], q: (u64, u64, bool)) -> PathBuf {
    let (id, expires, promised) = q;
    let promised = if promised { PROMISED } else { "" };
    queue_dir.join(format!(
        "{}-{id:016x}-{expires:016x}{promised}",
        hex(device)
    ))
}

/// What the name of an envelope's file says: its device, its id, until
/// when it waits, and whether it came past `max_total`.
fn queue_name(name: &str) -> Option<([u8; DEVICE_ID], u64, u64, bool)> {
    let (device, rest) = name.split_once('-')?;
    if device.len() != 2 * DEVICE_ID || !device.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let device = u128::from_str_radix(device, 16).ok()?.to_be_bytes();
    let (id, expires, promised) = queue_name_before(rest)?;
    Some((device, id, expires, promised))
}

/// The same without the device, as a device's own `q/` named them.
fn queue_name_before(name: &str) -> Option<(u64, u64, bool)> {
    let (name, promised) = match name.strip_suffix(PROMISED) {
        Some(name) => (name, true),
        None => (name, false),
    };
    let (id, expires) = name.split_once('-')?;
    Some((
        u64::from_str_radix(id, 16).ok()?,
        u64::from_str_radix(expires, 16).ok()?,
        promised,
    ))
}

/// The name of the empty file that says a device was replaced at `at`.
fn replaced_name(at: u64) -> String {
    format!("{REPLACED}-{at:016x}")
}

/// When the device in `device_dir` was replaced, if it was: by its mark,
/// or by its `replaced` of before when the mark could not be written in
/// its place (granskning 0138, A).
fn replaced_at(device_dir: &Path) -> Option<u64> {
    let marked = std::fs::read_dir(device_dir).ok()?.flatten().find_map(|e| {
        let name = e.file_name();
        let at = name.to_str()?.strip_prefix(REPLACED)?.strip_prefix('-')?;
        u64::from_str_radix(at, 16).ok()
    });
    marked.or_else(|| replaced_before(device_dir))
}

/// The time in a device's `replaced` of before granskning 0138.
fn replaced_before(device_dir: &Path) -> Option<u64> {
    std::fs::read(device_dir.join(REPLACED))
        .ok()
        .and_then(|b| <[u8; 8]>::try_from(b.as_slice()).ok())
        .map(u64::from_le_bytes)
}

/// Device `id`'s files as they were before granskning 0138, put where
/// they are now: the envelopes of its own `q/` into [`QUEUE`], and the
/// time in its `replaced` into the name of an empty file. What cannot be
/// moved stays where it was.
fn move_from_before(device_dir: &Path, id: &[u8; DEVICE_ID], queue_dir: &Path) {
    let own = device_dir.join(QUEUE_BEFORE);
    if let Ok(files) = std::fs::read_dir(&own) {
        let _ = std::fs::create_dir_all(queue_dir);
        for file in files.flatten() {
            let name = file.file_name();
            match name.to_str().and_then(queue_name_before) {
                Some(q) => {
                    let _ = std::fs::rename(file.path(), queue_path(queue_dir, id, q));
                }
                // What a write that never ended left.
                None => {
                    let _ = std::fs::remove_file(file.path());
                }
            }
        }
        let _ = std::fs::remove_dir(&own);
    }
    // The file of before goes only once the mark is there in its place.
    if let Some(at) = replaced_before(device_dir) {
        let mark = device_dir.join(replaced_name(at));
        if write_whole(&mark, &[]).is_ok() && mark.exists() {
            let _ = std::fs::remove_file(device_dir.join(REPLACED));
        }
    }
}

impl Relay {
    pub(crate) fn new() -> Relay {
        Relay {
            state: Mutex::new(State {
                dir: None,
                issuer: None,
                devices: HashMap::new(),
                nonces: HashMap::new(),
                given: HashMap::new(),
                waiting: Vec::new(),
                next_id: 1,
                asks: PerMinute::default(),
                sends: PerMinute::default(),
                nexts: PerMinute::default(),
                expired_at: None,
                queued: 0,
                held_by: HashMap::new(),
                promised: 0,
                promised_by: HashMap::new(),
                seen: HashSet::new(),
                seen_order: VecDeque::new(),
                limits: Limits::default(),
            }),
            arrived: Condvar::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The relay's limits, for the tests.
    #[cfg(test)]
    pub(crate) fn set_limits(&self, limits: Limits) {
        self.state().limits = limits;
    }

    /// Relay for the ID service that signs as `host` with `key`, keeping
    /// its queues and keys in `brev/` of `id_dir`: what is there from
    /// before is read, and envelopes past their time are dropped. How many
    /// devices it holds.
    pub(crate) fn open(&self, id_dir: &Path, host: &str, key: [u8; 32], now: u64) -> usize {
        let dir = id_dir.join("brev");
        let queue_dir = dir.join(QUEUE);
        let issuer = (host.to_string(), key);
        let mut devices = HashMap::new();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(dev) = std::fs::read(path.join("device"))
                    .ok()
                    .and_then(|b| Published::from_bytes(&b).ok())
                else {
                    continue;
                };
                let id = dev.cert.id();
                if path.file_name().and_then(|n| n.to_str()) != Some(hex(&id).as_str()) {
                    continue;
                }
                let Some((uid, name, _)) = account(&issuer, &dev.account_cert, &dev.cert.account)
                else {
                    continue;
                };
                move_from_before(&path, &id, &queue_dir);
                devices.insert(
                    id,
                    Dev {
                        uid,
                        name,
                        published: dev,
                        queue: Vec::new(),
                        bytes: 0,
                        replaced: replaced_at(&path),
                    },
                );
            }
        }
        let mut next_id = 1;
        let mut queued = 0;
        let mut promised = 0;
        if let Ok(files) = std::fs::read_dir(&queue_dir) {
            for file in files.flatten() {
                let fname = file.file_name();
                let Some(name) = fname.to_str() else {
                    continue;
                };
                // What a write that never ended left.
                if name.ends_with(".new") {
                    let _ = std::fs::remove_file(file.path());
                    continue;
                }
                // A device this start does not read keeps its envelopes,
                // as it keeps its directory.
                let Some((device, qid, expires, past)) = queue_name(name) else {
                    continue;
                };
                let Some(dev) = devices.get_mut(&device) else {
                    continue;
                };
                if expires <= now {
                    let _ = std::fs::remove_file(file.path());
                    continue;
                }
                let Ok(envelope) = std::fs::read(file.path()) else {
                    continue;
                };
                next_id = next_id.max(qid + 1);
                dev.bytes += envelope.len();
                promised += usize::from(past);
                queued += 1;
                dev.queue.push(Queued {
                    id: qid,
                    expires,
                    len: envelope.len(),
                    hash: sha256(&envelope),
                    from: None,
                    promised: past,
                });
            }
        }
        for dev in devices.values_mut() {
            dev.queue.sort_by_key(|q| q.id);
        }
        let mut state = self.state();
        state.dir = Some(dir);
        state.issuer = Some(issuer);
        state.next_id = next_id;
        state.devices = devices;
        state.queued = queued;
        state.held_by.clear();
        state.promised = promised;
        state.promised_by.clear();
        state.seen.clear();
        state.seen_order.clear();
        state.expired_at = None;
        state.expire(now);
        state.devices.len()
    }

    /// Forget account `uid`: its devices, their keys and their queues, as
    /// the ID service has deleted it.
    pub(crate) fn forget(&self, uid: [u8; 16]) {
        let mut state = self.state();
        let gone: Vec<[u8; DEVICE_ID]> = state
            .devices
            .iter()
            .filter(|(_, d)| d.uid == uid)
            .map(|(id, _)| *id)
            .collect();
        for id in gone {
            state.drop_device(&id);
        }
    }

    /// Answer a request under [`BREV_PREFIX`]: `verb` is the path after
    /// it, `from` the asker's address when it is known.
    pub(crate) fn reply(
        &self,
        method: &str,
        verb: &str,
        body: &[u8],
        from: Option<IpAddr>,
    ) -> Reply {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        self.reply_at(method, verb, body, from, now)
    }

    pub(crate) fn reply_at(
        &self,
        method: &str,
        verb: &str,
        body: &[u8],
        from: Option<IpAddr>,
        now: u64,
    ) -> Reply {
        let mut state = self.state();
        if state.dir.is_none() || state.issuer.is_none() {
            return text(404, "not found");
        }
        if method != "POST" {
            return text(405, "method not allowed").header("Allow", "POST");
        }
        if body.first() != Some(&VERSION) {
            return text(400, "malformed");
        }
        let body = &body[1..];
        let from = counted(from);
        state.expire(now);
        match verb {
            "nonce" => {
                if !state.asks.hit(from, now, PER_MINUTE) {
                    return text(429, "too many requests");
                }
                state.nonces.retain(|_, until| now < *until);
                if state.nonces.len() >= NONCES {
                    return text(503, "busy");
                }
                let until = now + state.limits.nonce_ms;
                match state.new_nonce(until) {
                    Some(nonce) => ok(nonce.to_vec()),
                    None => text(503, "no randomness"),
                }
            }
            "device" => self.register(&mut state, body, now),
            "keys" => {
                if !state.asks.hit(from, now, PER_MINUTE) {
                    return text(429, "too many requests");
                }
                let Ok(name) = std::str::from_utf8(body) else {
                    return text(400, "malformed");
                };
                // The account's device: a replaced one is handed out no
                // more.
                let Some((&id, _)) = state
                    .devices
                    .iter()
                    .find(|(_, d)| d.name == name && d.replaced.is_none())
                else {
                    return text(404, "no such account");
                };
                let dir = state.device_dir(&id);
                let dev = state.devices.get_mut(&id).expect("found");
                let bundle = dev.published.bundle();
                // Taken for good before it is handed out: a relay that
                // stops now never hands the same key out again.
                if let Some(dir) = dir {
                    if write_whole(&dir.join("device"), &dev.published.to_bytes()).is_err() {
                        return text(503, "the keys could not be kept");
                    }
                }
                ok(bundle)
            }
            "send" => self.send(&mut state, body, from, now),
            "fetch" => self.fetch(state, body, from, now),
            "ack" => {
                if body.len() < NONCE + PROOF + 1 {
                    return text(400, "malformed");
                }
                let (nonce, rest) = body.split_at(NONCE);
                let (proof, rest) = rest.split_at(PROOF);
                let listed = 1 + 8 * usize::from(rest[0]);
                // A page of before ends with the ids; one that asks for the
                // next challenge says so after them (granskning 0119).
                let asked = match rest.len().checked_sub(listed) {
                    Some(0) => false,
                    Some(1) if rest[listed] == NEXT => true,
                    _ => return text(400, "malformed"),
                };
                let Some(id) = state.proven(nonce, proof, true, now) else {
                    return text(403, "refused");
                };
                for chunk in rest[1..listed].chunks(8) {
                    let qid = u64::from_le_bytes(chunk.try_into().expect("8 bytes"));
                    state.take_out(&id, qid);
                }
                let next = state.next_for(&id, asked, now);
                ok(next.map_or_else(Vec::new, |n| n.to_vec()))
            }
            "delete" => {
                if body.len() != NONCE + PROOF {
                    return text(400, "malformed");
                }
                let (nonce, proof) = body.split_at(NONCE);
                let Some(id) = state.proven(nonce, proof, false, now) else {
                    return text(403, "refused");
                };
                state.drop_device(&id);
                ok(Vec::new())
            }
            _ => text(404, "not found"),
        }
    }

    /// `device`: a publication over a fresh challenge, by a device that an
    /// account of this site's ID service vouches for with a certificate in
    /// its time, or one that ran out at most [`DEVICE_GRACE_S`] ago (fynd
    /// 7). A new device of an account takes the place of the one it had
    /// (beslut 9): that one is replaced, with its queue kept for it
    /// (fynd 1). A replaced device that registers again takes its place
    /// back.
    fn register(&self, state: &mut State, body: &[u8], now: u64) -> Reply {
        if body.len() <= NONCE {
            return text(400, "malformed");
        }
        let (nonce, publication) = body.split_at(NONCE);
        if !state.take_nonce(nonce, now) {
            return text(403, "refused");
        }
        let (Some(origin), Some(issuer)) = (state.origin(), state.issuer.clone()) else {
            return text(404, "not found");
        };
        let Ok(published) = vy_brev::verify_publication(publication, &origin, nonce) else {
            return text(403, "refused");
        };
        let Some((uid, name, expires)) =
            account(&issuer, &published.account_cert, &published.cert.account)
        else {
            // Said as such, so that the page can tell the user to log in
            // with an account here (modules/brev, relay::NOT_THIS_SERVICE).
            return text(403, NOT_THIS_SERVICE);
        };
        if (now / 1000).saturating_sub(DEVICE_GRACE_S) > expires {
            return text(403, "the account's certificate has run out");
        }
        let id = published.cert.id();
        // At most `max_devices` on the relay (granskning 0113, fynd 3),
        // counted as they will be once the account keeps at most
        // `MAX_REPLACED` replaced ones (below). Past it a device new to the
        // relay takes the place of its account's oldest, replaced ones
        // first and the current one last, so that an account that has a
        // device here can always move to a new computer; one of an account
        // that has none is refused (granskning 0138, fynd 2).
        if !state.devices.contains_key(&id) {
            let mut own: Vec<(u64, [u8; DEVICE_ID])> = state
                .devices
                .iter()
                .filter(|(_, d)| d.uid == uid)
                .map(|(other, d)| (d.replaced.unwrap_or(u64::MAX), *other))
                .collect();
            own.sort();
            let most = state.limits.max_devices;
            let after = |devices: usize, own: usize| devices + 1 - own.saturating_sub(MAX_REPLACED);
            // Nothing goes unless what the account has is enough to make
            // room, as when the relay holds more than the cap (granskning
            // 0138, B).
            if after(state.devices.len() - own.len(), 0) > most {
                return text(503, FULL);
            }
            while after(state.devices.len(), own.len()) > most {
                let (_, oldest) = own.remove(0);
                state.drop_device(&oldest);
            }
        }
        // The account's device until now is replaced, not removed.
        let current: Vec<[u8; DEVICE_ID]> = state
            .devices
            .iter()
            .filter(|(other, d)| d.uid == uid && **other != id && d.replaced.is_none())
            .map(|(other, _)| *other)
            .collect();
        for other in current {
            if let Some(dir) = state.device_dir(&other) {
                if write_whole(&dir.join(replaced_name(now)), &[]).is_err() {
                    return text(503, "the keys could not be kept");
                }
            }
            if let Some(d) = state.devices.get_mut(&other) {
                d.replaced = Some(now);
            }
        }
        let mut replaced: Vec<(u64, [u8; DEVICE_ID])> = state
            .devices
            .iter()
            .filter(|(other, d)| d.uid == uid && **other != id)
            .filter_map(|(other, d)| d.replaced.map(|at| (at, *other)))
            .collect();
        replaced.sort();
        while replaced.len() > MAX_REPLACED {
            let (_, oldest) = replaced.remove(0);
            state.drop_device(&oldest);
        }
        let dir = state.device_dir(&id);
        if let Some(dev) = state.devices.get_mut(&id) {
            dev.published.update(published);
            // Its one-time keys take what they are, not what the vector
            // grew to while they came (granskning 0138, fynd 1).
            dev.published.one_time.shrink_to_fit();
            dev.name = name;
            if let Some(at) = dev.replaced.take() {
                if let Some(dir) = &dir {
                    let _ = std::fs::remove_file(dir.join(replaced_name(at)));
                    // And the file of before, if it was never moved.
                    let _ = std::fs::remove_file(dir.join(REPLACED));
                }
            }
        } else {
            state.devices.insert(
                id,
                Dev {
                    uid,
                    name,
                    published,
                    queue: Vec::new(),
                    bytes: 0,
                    replaced: None,
                },
            );
        }
        let dev = &state.devices[&id];
        if let Some(dir) = dir {
            if write_whole(&dir.join("device"), &dev.published.to_bytes()).is_err() {
                return text(503, "the keys could not be kept");
            }
        }
        ok(vec![dev.published.one_time.len() as u8])
    }

    /// `send`: an envelope of the form, to a device the relay has, into
    /// its queue: refused past the limits per address, per queue and for
    /// the relay, when the same envelope is there or was taken lately,
    /// and with 410 when the device has been replaced. Past `max_total`
    /// it goes in as one of the queue's and the address's
    /// [`Limits::promised`], or not at all.
    fn send(&self, state: &mut State, envelope: &[u8], from: Option<IpAddr>, now: u64) -> Reply {
        if !state.sends.hit(from, now, SENDS_PER_MINUTE) {
            return text(429, "too many requests");
        }
        let Ok(recipient) = vy_brev::peek(envelope) else {
            return text(400, "malformed");
        };
        let limits = state.limits;
        let id = state.next_id.max(now << 10);
        let Some(dir) = state.queue_dir() else {
            return text(404, "not found");
        };
        let held = state.held_by.get(&from).copied().unwrap_or(0);
        let promised_by = state.promised_by.get(&from).copied().unwrap_or(0);
        let full = state.queued.saturating_sub(state.promised) >= limits.max_total;
        let hash = sha256(envelope);
        let seen = state.seen.contains(&hash);
        let Some(dev) = state.devices.get_mut(&recipient) else {
            return text(404, "no such device");
        };
        if dev.replaced.is_some() {
            return gone();
        }
        if seen || dev.queue.iter().any(|q| q.hash == hash) {
            return text(409, "sent before");
        }
        if dev.queue.len() >= limits.max_queue || dev.bytes + envelope.len() > limits.max_bytes {
            return text(429, "the queue is full");
        }
        let mine = dev.queue.iter().filter(|q| q.from == Some(from)).count();
        if mine >= limits.max_envelopes || held >= limits.max_from_one {
            return text(429, "too many envelopes from this address");
        }
        // Full, the relay keeps its promise to the queue and to the
        // address, and only that (granskning 0113, fynd 2).
        if full {
            let queue_promised = dev.queue.iter().filter(|q| q.promised).count();
            if queue_promised >= limits.promised || promised_by >= limits.promised {
                return text(503, FULL);
            }
        }
        let q = Queued {
            id,
            expires: now + limits.ttl_ms,
            len: envelope.len(),
            hash,
            from: Some(from),
            promised: full,
        };
        if write_whole(&queue_file(&dir, &recipient, &q), envelope).is_err() {
            return text(503, "the envelope could not be kept");
        }
        dev.bytes += q.len;
        dev.queue.push(q);
        state.queued += 1;
        *state.held_by.entry(from).or_insert(0) += 1;
        if full {
            state.promised += 1;
            *state.promised_by.entry(from).or_insert(0) += 1;
        }
        state.next_id = id + 1;
        self.arrived.notify_all();
        ok(id.to_le_bytes().to_vec())
    }

    /// `fetch`: the envelopes after the cursor in the proven device's
    /// queue; with nothing there and a wish to wait, a wait of at most
    /// [`Limits::wait_ms`] for one, when fewer than
    /// [`Limits::max_waiting`] already wait and none of them is the same
    /// account's or from the same address. A replaced device never waits:
    /// it gets what is left in its queue, and then 410. Asked for, an
    /// answer of 200 ends with the next challenge, made before a wait and
    /// good from the answer on.
    fn fetch(
        &self,
        mut state: MutexGuard<'_, State>,
        body: &[u8],
        from: Option<IpAddr>,
        now: u64,
    ) -> Reply {
        if body.len() != NONCE + PROOF + 9 {
            return text(400, "malformed");
        }
        let (nonce, rest) = body.split_at(NONCE);
        let (proof, rest) = rest.split_at(PROOF);
        let cursor = u64::from_le_bytes(rest[..8].try_into().expect("8 bytes"));
        // A page of before says 1 or 0: it may wait, or not.
        let asks = rest[8];
        if asks & !(WAIT | NEXT) != 0 {
            return text(400, "malformed");
        }
        let (wait, asked) = (asks & WAIT != 0, asks & NEXT != 0);
        let Some(id) = state.proven(nonce, proof, true, now) else {
            return text(403, "refused");
        };
        let found = state.after(&id, cursor);
        let dev = &state.devices[&id];
        if dev.replaced.is_some() {
            if found.is_empty() {
                return gone();
            }
            let next = state.next_for(&id, asked, now);
            return ok(fetched(found, next));
        }
        let me = (dev.uid, from);
        let busy = state.waiting.len() >= state.limits.max_waiting
            || state
                .waiting
                .iter()
                .any(|(uid, addr)| *uid == me.0 || *addr == me.1);
        let next = state.next_for(&id, asked, now);
        if !found.is_empty() || !wait || busy {
            return ok(fetched(found, next));
        }
        state.waiting.push(me);
        let began = Instant::now();
        let deadline = began + Duration::from_millis(state.limits.wait_ms);
        let mut found = Vec::new();
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            state = self
                .arrived
                .wait_timeout(state, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
            found = state.after(&id, cursor);
            if !found.is_empty() {
                break;
            }
        }
        if let Some(i) = state.waiting.iter().position(|w| *w == me) {
            state.waiting.remove(i);
        }
        // Its two minutes count from the answer, not from before the wait.
        let until = now + began.elapsed().as_millis() as u64 + state.limits.nonce_ms;
        // And it is given only if it is still the device's: two others
        // may have taken its place while it waited.
        let next = next.filter(|n| {
            state
                .given
                .get_mut(&id)
                .and_then(|list| list.iter_mut().find(|(g, _)| g == n))
                .map(|(_, held)| *held = until)
                .is_some()
        });
        ok(fetched(found, next))
    }

    /// The current device of `name`, when one is registered: its
    /// certificate.
    #[cfg(test)]
    pub(crate) fn device_of(&self, name: &str) -> Option<vy_brev::DeviceCert> {
        self.state()
            .devices
            .values()
            .find(|d| d.name == name && d.replaced.is_none())
            .map(|d| d.published.cert)
    }

    /// How many envelopes wait for device `id`.
    #[cfg(test)]
    pub(crate) fn queued(&self, id: &[u8; DEVICE_ID]) -> usize {
        self.state().devices.get(id).map_or(0, |d| d.queue.len())
    }

    /// How many envelopes wait in all queues.
    #[cfg(test)]
    pub(crate) fn queued_in_all(&self) -> usize {
        self.state().queued
    }

    /// When the relay last looked for envelopes past their time.
    #[cfg(test)]
    pub(crate) fn expired_at(&self) -> Option<u64> {
        self.state().expired_at
    }
}
