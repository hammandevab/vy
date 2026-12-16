//! Brev's relay (docs/brev/README.md): a queue of sealed envelopes for
//! each device, and the public keys a device publishes. Nothing here can
//! open an envelope, and nothing of one is ever logged.
//!
//! A site has a relay when it is an ID service: a device is registered
//! with a Vy-ID certificate of this site's own service, and the relay's
//! origin is the one the service signs as (`vy://<host>`), which is the
//! origin a page fetched from this site has.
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
//! | `send` | an envelope | its id in the recipient's queue (eight bytes) |
//! | `fetch` | challenge, proof (`vy_brev::Device::prove`), a cursor (eight bytes), wait (one byte) | how many envelopes (two bytes), then for each its id (eight), its length (two) and its bytes |
//! | `ack` | challenge, proof, a count (one byte) and that many ids | – |
//! | `delete` | challenge, proof | – |
//!
//! A queue holds at most [`Limits::max_envelopes`] envelopes and
//! [`Limits::max_bytes`] bytes, each for [`Limits::ttl_ms`]; a `fetch`
//! that finds nothing waits up to [`Limits::wait_ms`] for an envelope when
//! it asks to and fewer than [`Limits::max_waiting`] already do. The queues
//! and the keys are kept in `brev/` of the ID service's directory, one
//! directory per device: `device` (what it published, all public) and
//! `q/`, a file per envelope.

use crate::Reply;
use std::collections::{HashMap, VecDeque};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use vy_brev::{Published, DEVICE_ID};

/// Where requests to the relay begin.
pub const BREV_PREFIX: &str = "/_vy/brev/";
/// The version of the bodies.
const VERSION: u8 = 1;
/// The length of a challenge.
pub const NONCE: usize = 32;
/// The length of a device's proof: its id and a signature.
const PROOF: usize = DEVICE_ID + 64;
/// How many acknowledged envelopes' hashes a queue remembers, to refuse
/// one that is sent again.
const SEEN: usize = 4096;
/// The most challenges out at once.
const NONCES: usize = 10_000;
/// The most requests for a challenge or a bundle from one address in a
/// minute.
const PER_MINUTE: u32 = 120;
/// The most envelopes and bytes one `fetch` answers with.
const FETCH_MOST: usize = 64;
const FETCH_BYTES: usize = 256 * 1024;

/// What the relay holds to.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Envelopes in one device's queue.
    pub max_envelopes: usize,
    /// Bytes of envelopes in one device's queue.
    pub max_bytes: usize,
    /// How long an envelope waits to be fetched and acknowledged.
    pub ttl_ms: u64,
    /// How long a `fetch` waits for an envelope.
    pub wait_ms: u64,
    /// How many `fetch` requests wait at once: each holds one of the
    /// server's threads (`crate::WORKERS`).
    pub max_waiting: usize,
    /// How long a challenge holds.
    pub nonce_ms: u64,
}

impl Default for Limits {
    /// Beslut 7 and 11 in docs/brev/README.md: a thousand envelopes and
    /// 32 MiB for 30 days, a wait of at most 20 s, two at a time.
    fn default() -> Limits {
        Limits {
            max_envelopes: 1000,
            max_bytes: 32 * 1024 * 1024,
            ttl_ms: 30 * 24 * 3600 * 1000,
            wait_ms: 20_000,
            max_waiting: 2,
            nonce_ms: 120_000,
        }
    }
}

/// An envelope in a queue: the bytes are in its file.
struct Queued {
    id: u64,
    expires: u64,
    len: usize,
    hash: [u8; 32],
}

/// A registered device.
struct Dev {
    uid: [u8; 16],
    name: String,
    published: Published,
    queue: Vec<Queued>,
    bytes: usize,
    /// Hashes of envelopes acknowledged lately.
    seen: VecDeque<[u8; 32]>,
}

struct State {
    /// `brev/` of the ID service's directory, once the site is one.
    dir: Option<PathBuf>,
    /// The ID service's host and key.
    issuer: Option<(String, [u8; 32])>,
    devices: HashMap<[u8; DEVICE_ID], Dev>,
    nonces: HashMap<[u8; NONCE], u64>,
    waiting: usize,
    next_id: u64,
    /// Requests from each address in the current minute.
    per_ip: (u64, HashMap<Option<IpAddr>, u32>),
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
/// number and name. Its time is not asked about (beslut 17).
fn account(issuer: &(String, [u8; 32]), cert: &[u8], key: &[u8; 32]) -> Option<([u8; 16], String)> {
    let (said, _, _) = vy_id::Cert::parse(cert).ok()?;
    let held = vy_id::verify_cert(cert, &issuer.1, said.issued).ok()?;
    (held.issuer == issuer.0 && &held.key == key).then_some((held.uid, held.name))
}

impl State {
    fn origin(&self) -> Option<String> {
        self.issuer.as_ref().map(|(host, _)| format!("vy://{host}"))
    }

    fn device_dir(&self, id: &[u8; DEVICE_ID]) -> Option<PathBuf> {
        self.dir.as_ref().map(|d| d.join(hex(id)))
    }

    /// A challenge given out, taken: true when it was given and is fresh.
    fn take_nonce(&mut self, nonce: &[u8], now: u64) -> bool {
        let Ok(nonce) = <[u8; NONCE]>::try_from(nonce) else {
            return false;
        };
        self.nonces.remove(&nonce).is_some_and(|until| now < until)
    }

    /// One more request from `from` in this minute: false past the limit.
    fn count(&mut self, from: Option<IpAddr>, now: u64) -> bool {
        let minute = now / 60_000;
        if self.per_ip.0 != minute || self.per_ip.1.len() > 100_000 {
            self.per_ip = (minute, HashMap::new());
        }
        let n = self.per_ip.1.entry(from).or_insert(0);
        *n += 1;
        *n <= PER_MINUTE
    }

    /// Envelopes past their time are dropped from every queue, and their
    /// files with them.
    fn expire(&mut self, now: u64) {
        let dir = self.dir.clone();
        for (id, dev) in &mut self.devices {
            let gone: Vec<u64> = dev
                .queue
                .iter()
                .filter(|q| q.expires <= now)
                .map(|q| q.id)
                .collect();
            for g in gone {
                remove(dev, dir.as_deref(), id, g);
            }
        }
    }

    /// The device a proof over `nonce` is from, when it holds.
    fn proven(&mut self, nonce: &[u8], proof: &[u8], now: u64) -> Option<[u8; DEVICE_ID]> {
        if !self.take_nonce(nonce, now) {
            return None;
        }
        let origin = self.origin()?;
        let id: [u8; DEVICE_ID] = proof.get(..DEVICE_ID)?.try_into().ok()?;
        let dev = self.devices.get(&id)?;
        vy_brev::verify_proof(&dev.published.cert, &origin, nonce, proof).then_some(id)
    }

    /// The envelopes after `cursor` in the queue of `id`, as `fetch`
    /// answers them; none when there are none.
    fn after(&self, id: &[u8; DEVICE_ID], cursor: u64) -> Vec<u8> {
        let (Some(dev), Some(dir)) = (self.devices.get(id), self.device_dir(id)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut count = 0u16;
        for q in dev.queue.iter().filter(|q| q.id > cursor) {
            if usize::from(count) == FETCH_MOST || out.len() + q.len > FETCH_BYTES {
                break;
            }
            let Ok(bytes) = std::fs::read(queue_file(&dir, q)) else {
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
}

fn queue_file(device_dir: &Path, q: &Queued) -> PathBuf {
    device_dir
        .join("q")
        .join(format!("{:016x}-{:016x}", q.id, q.expires))
}

/// Envelope `id` taken out of `dev`'s queue, and its file removed.
fn remove(dev: &mut Dev, dir: Option<&Path>, device: &[u8; DEVICE_ID], id: u64) -> bool {
    let Some(i) = dev.queue.iter().position(|q| q.id == id) else {
        return false;
    };
    let q = dev.queue.remove(i);
    dev.bytes -= q.len;
    if let Some(dir) = dir {
        let _ = std::fs::remove_file(queue_file(&dir.join(hex(device)), &q));
    }
    if dev.seen.len() == SEEN {
        dev.seen.pop_front();
    }
    dev.seen.push_back(q.hash);
    true
}

impl Relay {
    pub(crate) fn new() -> Relay {
        Relay {
            state: Mutex::new(State {
                dir: None,
                issuer: None,
                devices: HashMap::new(),
                nonces: HashMap::new(),
                waiting: 0,
                next_id: 1,
                per_ip: (0, HashMap::new()),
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
        let issuer = (host.to_string(), key);
        let mut devices = HashMap::new();
        let mut next_id = 1;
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
                let Some((uid, name)) = account(&issuer, &dev.account_cert, &dev.cert.account)
                else {
                    continue;
                };
                let mut queue = Vec::new();
                let mut bytes = 0;
                if let Ok(files) = std::fs::read_dir(path.join("q")) {
                    for file in files.flatten() {
                        let fname = file.file_name();
                        let Some((qid, expires)) = fname.to_str().and_then(|n| {
                            let (a, b) = n.split_once('-')?;
                            Some((
                                u64::from_str_radix(a, 16).ok()?,
                                u64::from_str_radix(b, 16).ok()?,
                            ))
                        }) else {
                            continue;
                        };
                        let Ok(envelope) = std::fs::read(file.path()) else {
                            continue;
                        };
                        if expires <= now {
                            let _ = std::fs::remove_file(file.path());
                            continue;
                        }
                        next_id = next_id.max(qid + 1);
                        bytes += envelope.len();
                        queue.push(Queued {
                            id: qid,
                            expires,
                            len: envelope.len(),
                            hash: sha256(&envelope),
                        });
                    }
                }
                queue.sort_by_key(|q| q.id);
                devices.insert(
                    id,
                    Dev {
                        uid,
                        name,
                        published: dev,
                        queue,
                        bytes,
                        seen: VecDeque::new(),
                    },
                );
            }
        }
        let mut state = self.state();
        state.dir = Some(dir);
        state.issuer = Some(issuer);
        state.next_id = next_id;
        state.devices = devices;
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
            state.devices.remove(&id);
            if let Some(dir) = state.device_dir(&id) {
                let _ = std::fs::remove_dir_all(dir);
            }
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
        state.expire(now);
        match verb {
            "nonce" => {
                if !state.count(from, now) {
                    return text(429, "too many requests");
                }
                state.nonces.retain(|_, until| now < *until);
                if state.nonces.len() >= NONCES {
                    return text(503, "busy");
                }
                let mut nonce = [0u8; NONCE];
                if getrandom::getrandom(&mut nonce).is_err() {
                    return text(503, "no randomness");
                }
                let until = now + state.limits.nonce_ms;
                state.nonces.insert(nonce, until);
                ok(nonce.to_vec())
            }
            "device" => self.register(&mut state, body, now),
            "keys" => {
                if !state.count(from, now) {
                    return text(429, "too many requests");
                }
                let Ok(name) = std::str::from_utf8(body) else {
                    return text(400, "malformed");
                };
                let Some((&id, _)) = state.devices.iter().find(|(_, d)| d.name == name) else {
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
            "send" => self.send(&mut state, body, now),
            "fetch" => self.fetch(state, body, now),
            "ack" => {
                if body.len() < NONCE + PROOF + 1 {
                    return text(400, "malformed");
                }
                let (nonce, rest) = body.split_at(NONCE);
                let (proof, rest) = rest.split_at(PROOF);
                let count = usize::from(rest[0]);
                if rest.len() != 1 + 8 * count {
                    return text(400, "malformed");
                }
                let Some(id) = state.proven(nonce, proof, now) else {
                    return text(403, "refused");
                };
                let dir = state.dir.clone();
                let dev = state.devices.get_mut(&id).expect("proven");
                for chunk in rest[1..].chunks(8) {
                    let qid = u64::from_le_bytes(chunk.try_into().expect("8 bytes"));
                    remove(dev, dir.as_deref(), &id, qid);
                }
                ok(Vec::new())
            }
            "delete" => {
                if body.len() != NONCE + PROOF {
                    return text(400, "malformed");
                }
                let (nonce, proof) = body.split_at(NONCE);
                let Some(id) = state.proven(nonce, proof, now) else {
                    return text(403, "refused");
                };
                state.devices.remove(&id);
                if let Some(dir) = state.device_dir(&id) {
                    let _ = std::fs::remove_dir_all(dir);
                }
                ok(Vec::new())
            }
            _ => text(404, "not found"),
        }
    }

    /// `device`: a publication over a fresh challenge, by a device that an
    /// account of this site's ID service vouches for. A new device of an
    /// account takes the place of the one it had (beslut 9), and its queue
    /// goes with it.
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
        let Some((uid, name)) = account(&issuer, &published.account_cert, &published.cert.account)
        else {
            return text(403, "refused");
        };
        let id = published.cert.id();
        let replaced: Vec<[u8; DEVICE_ID]> = state
            .devices
            .iter()
            .filter(|(other, d)| d.uid == uid && **other != id)
            .map(|(other, _)| *other)
            .collect();
        for other in replaced {
            state.devices.remove(&other);
            if let Some(dir) = state.device_dir(&other) {
                let _ = std::fs::remove_dir_all(dir);
            }
        }
        let dir = state.device_dir(&id);
        if let Some(dev) = state.devices.get_mut(&id) {
            dev.published.update(published);
            dev.name = name;
        } else {
            state.devices.insert(
                id,
                Dev {
                    uid,
                    name,
                    published,
                    queue: Vec::new(),
                    bytes: 0,
                    seen: VecDeque::new(),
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
    /// its queue: refused when the queue is full or the same envelope is
    /// there or was taken lately.
    fn send(&self, state: &mut State, envelope: &[u8], now: u64) -> Reply {
        let Ok(route) = vy_brev::peek(envelope) else {
            return text(400, "malformed");
        };
        let limits = state.limits;
        let id = state.next_id.max(now << 10);
        let Some(dir) = state.device_dir(&route.recipient) else {
            return text(404, "not found");
        };
        let Some(dev) = state.devices.get_mut(&route.recipient) else {
            return text(404, "no such device");
        };
        let hash = sha256(envelope);
        if dev.queue.iter().any(|q| q.hash == hash) || dev.seen.contains(&hash) {
            return text(409, "sent before");
        }
        if dev.queue.len() >= limits.max_envelopes || dev.bytes + envelope.len() > limits.max_bytes
        {
            return text(429, "the queue is full");
        }
        let q = Queued {
            id,
            expires: now + limits.ttl_ms,
            len: envelope.len(),
            hash,
        };
        if write_whole(&queue_file(&dir, &q), envelope).is_err() {
            return text(503, "the envelope could not be kept");
        }
        dev.bytes += q.len;
        dev.queue.push(q);
        state.next_id = id + 1;
        self.arrived.notify_all();
        ok(id.to_le_bytes().to_vec())
    }

    /// `fetch`: the envelopes after the cursor in the proven device's
    /// queue; with nothing there and a wish to wait, a wait of at most
    /// [`Limits::wait_ms`] for one, when fewer than
    /// [`Limits::max_waiting`] already wait.
    fn fetch(&self, mut state: MutexGuard<'_, State>, body: &[u8], now: u64) -> Reply {
        if body.len() != NONCE + PROOF + 9 {
            return text(400, "malformed");
        }
        let (nonce, rest) = body.split_at(NONCE);
        let (proof, rest) = rest.split_at(PROOF);
        let cursor = u64::from_le_bytes(rest[..8].try_into().expect("8 bytes"));
        let wait = rest[8] == 1;
        let Some(id) = state.proven(nonce, proof, now) else {
            return text(403, "refused");
        };
        let found = state.after(&id, cursor);
        if !found.is_empty() || !wait || state.waiting >= state.limits.max_waiting {
            return ok(if found.is_empty() { vec![0, 0] } else { found });
        }
        state.waiting += 1;
        let deadline = Instant::now() + Duration::from_millis(state.limits.wait_ms);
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
        state.waiting -= 1;
        ok(if found.is_empty() { vec![0, 0] } else { found })
    }

    /// The device of `name`, when one is registered: its certificate.
    #[cfg(test)]
    pub(crate) fn device_of(&self, name: &str) -> Option<vy_brev::DeviceCert> {
        self.state()
            .devices
            .values()
            .find(|d| d.name == name)
            .map(|d| d.published.cert)
    }

    /// How many envelopes wait for device `id`.
    #[cfg(test)]
    pub(crate) fn queued(&self, id: &[u8; DEVICE_ID]) -> usize {
        self.state().devices.get(id).map_or(0, |d| d.queue.len())
    }
}
