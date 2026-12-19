//! Granskning 0113 (Brev på main, PR #68): the relay as it is once the
//! image turns it on at the public server (`docs/reviews/0113-brev-pa-main.md`).
//! The relay is driven directly, with accounts whose certificates the test
//! signs as the site's ID service would, so that fifty accounts cost no
//! password key. Two tests showed findings and were ignored until they
//! were mended (fynd 2 and 3); all four hold.

use crate::brev::{Limits, Relay, NONCE};
use std::net::{IpAddr, Ipv6Addr};
use std::path::{Path, PathBuf};
use vy_id::brev::{Mailbox, OP_PROVE, OP_PUBLISH};
use vy_id::client::Identity;

const HOST: &str = "vy.example";
pub(crate) const ORIGIN: &str = "vy://vy.example";
const SERVICE_SEED: [u8; 32] = [42; 32];
/// A block of the disk, as `Limits` counts the relay's cost.
const BLOCK: usize = 4096;

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// An account of the site's ID service: `name`, number `uid`.
pub(crate) fn person(name: &str, uid: u16) -> Identity {
    let mut number = [0u8; 16];
    number[..2].copy_from_slice(&uid.to_le_bytes());
    let said = vy_id::Cert {
        level: vy_id::level::PASSWORD,
        uid: number,
        key: [0; 32],
        issued: now_s() - 60,
        expires: now_s() + 7 * 24 * 3600,
        name: name.into(),
        issuer: HOST.into(),
    };
    let mut seed = [7u8; 32];
    seed[..2].copy_from_slice(&uid.to_le_bytes());
    Identity::told(said, seed, &SERVICE_SEED).expect("an identity")
}

/// A relay for the ID service the test signs as, in a directory of its own.
pub(crate) fn relay(tag: &str) -> (Relay, PathBuf) {
    let dir = std::env::temp_dir().join(format!("vy-review-0113-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let relay = Relay::new();
    let key = person("ada", 0).issuer_key();
    relay.open(&dir, HOST, key, now_s() * 1000);
    (relay, dir)
}

fn ask(relay: &Relay, verb: &str, body: &[u8], from: Option<IpAddr>) -> (u16, Vec<u8>) {
    let r = relay.reply_at(
        "POST",
        verb,
        &[&[1u8][..], body].concat(),
        from,
        now_s() * 1000,
    );
    (r.status, r.body)
}

fn nonce(relay: &Relay) -> Vec<u8> {
    let (status, body) = ask(relay, "nonce", &[], None);
    assert_eq!((status, body.len()), (200, 1 + NONCE));
    body[1..].to_vec()
}

/// `mail`'s device for `origin`, published to `relay` over a fresh
/// challenge: the status, and how many one-time prekeys the relay holds.
fn register(relay: &Relay, id: &Identity, mail: &mut Mailbox, origin: &str) -> (u16, u8) {
    let n = nonce(relay);
    let publication = mail.device(id, origin, OP_PUBLISH, &n, now_s()).unwrap();
    let (status, body) = ask(relay, "device", &[&n[..], &publication].concat(), None);
    (status, body.get(1).copied().unwrap_or(0))
}

/// An envelope of the form for `device`, numbered `n`: what anybody can
/// send, with nothing in it (as review_0111 has it).
pub(crate) fn junk(device: &[u8; 16], n: u32) -> Vec<u8> {
    let mut e = vec![1u8, 3];
    e.extend_from_slice(device);
    e.extend_from_slice(&[9; 28]);
    e.extend_from_slice(&n.to_le_bytes());
    e.extend_from_slice(&[7; 16]);
    e.resize(e.len() + 5 * 160 + 16, 0x55);
    assert_eq!(vy_brev::peek(&e), Ok(*device));
    e
}

/// Uppdraget, fråga 2: a page of another site, whose user is logged in at
/// this site's ID service, gets a device for its own origin from the
/// wallet. Over a challenge this relay gave, its publication is refused,
/// because it is signed for the other origin; and with no device here it
/// has no queue to fetch. What needs no device, `keys` and `send`, answers
/// any asker, as it answers anybody on the internet.
#[test]
fn review_0113_a_device_for_another_site_is_refused_here() {
    let (relay, dir) = relay("another-site");
    let ada = person("ada", 1);
    let mut mail = Mailbox::new(&ada);
    let (status, _) = register(&relay, &ada, &mut mail, "vy://annan.example");
    assert_eq!(status, 403, "a publication for another origin");
    let n = nonce(&relay);
    let proof = mail
        .device(&ada, "vy://annan.example", OP_PROVE, &n, now_s())
        .unwrap();
    let fetch = [&n[..], &proof, &0u64.to_le_bytes(), &[0]].concat();
    assert_eq!(ask(&relay, "fetch", &fetch, None).0, 403);
    // Here, for this site's origin, the same account and wallet register.
    assert_eq!(register(&relay, &ada, &mut mail, ORIGIN).0, 200);
    let device = mail.device_cert(ORIGIN).unwrap().id();
    let stranger = Some(IpAddr::from([203, 0, 113, 9]));
    assert_eq!(ask(&relay, "keys", b"ada", stranger).0, 200);
    assert_eq!(ask(&relay, "send", &junk(&device, 1), stranger).0, 200);
    let _ = std::fs::remove_dir_all(dir);
}

/// Fynd 2. `max_total` is one pool for the whole relay, and what holds a
/// sender back is counted per address, an IPv6 address by its /64. Fifty
/// /64s of one /56, or fifty IPv4 addresses, each with its share
/// (`max_from_one`), fill it with envelopes to fifty queues of the
/// sender's own accounts, which nobody acknowledges: every other letter
/// on the relay then gets 503 for the envelopes' 30 days. A delivery key
/// (beslut 21) does not help, for the queues are the sender's own. The
/// limits are the defaults divided by fifty, so the run is short; the
/// numbers of addresses and queues it takes are the defaults'. Since the
/// fix the relay keeps each queue `Limits::promised` envelopes past
/// `max_total`, and each address as many: Bo's queue takes Ada's letter.
#[test]
fn review_0113_one_sender_cannot_fill_the_whole_relay() {
    let (relay, dir) = relay("whole");
    let d = Limits::default();
    let networks = d.max_total / d.max_from_one;
    let queues = d.max_total / d.max_queue;
    assert_eq!((networks, queues), (50, 50));
    let k = 50;
    relay.set_limits(Limits {
        max_envelopes: d.max_envelopes / k,
        max_queue: d.max_queue / k,
        max_from_one: d.max_from_one / k,
        max_total: d.max_total / k,
        ..d
    });
    let mut own = Vec::new();
    for i in 0..queues {
        let id = person(&format!("x{i:02}"), 100 + i as u16);
        let mut mail = Mailbox::new(&id);
        assert_eq!(register(&relay, &id, &mut mail, ORIGIN).0, 200);
        own.push(mail.device_cert(ORIGIN).unwrap().id());
    }
    let bo = person("bosse", 2);
    let mut bo_mail = Mailbox::new(&bo);
    assert_eq!(register(&relay, &bo, &mut bo_mail, ORIGIN).0, 200);
    let bo_device = bo_mail.device_cert(ORIGIN).unwrap().id();

    let share = d.max_from_one / k;
    let mut n = 0u32;
    for net in 0..networks {
        // 2001:db8:42:1xx::/64, each in the /56 2001:db8:42:100::/56.
        let from = Some(IpAddr::V6(Ipv6Addr::new(
            0x2001,
            0xdb8,
            0x42,
            0x100 + net as u16,
            0,
            0,
            0,
            1,
        )));
        for j in 0..share {
            let to = &own[(net + j) % queues];
            assert_eq!(ask(&relay, "send", &junk(to, n), from).0, 200, "{n}");
            n += 1;
        }
    }
    let ada = Some(IpAddr::from([192, 0, 2, 10]));
    let status = ask(&relay, "send", &junk(&bo_device, u32::MAX), ada).0;
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(
        status, 200,
        "{n} envelopes from one /56 to its own {queues} queues fill the relay, and Ada's letter to Bo is refused"
    );
}

/// What the relay keeps of one account's devices: how many directories,
/// and the device file's bytes once it holds all its one-time prekeys.
fn devices_of_one_account() -> (usize, usize) {
    let (relay, dir) = relay("devices");
    let ada = person("ada", 1);
    let mut last = None;
    for _ in 0..5 {
        let mut mail = Mailbox::new(&ada);
        assert_eq!(register(&relay, &ada, &mut mail, ORIGIN).0, 200);
        last = Some(mail);
    }
    let mut mail = last.unwrap();
    let mut held = 0;
    for _ in 0..12 {
        let (status, n) = register(&relay, &ada, &mut mail, ORIGIN);
        assert_eq!(status, 200);
        held = n;
    }
    assert_eq!(usize::from(held), vy_brev::MAX_ONE_TIME);
    let brev = dir.join("brev");
    let kept = std::fs::read_dir(&brev).unwrap().flatten().count();
    let device = mail.device_cert(ORIGIN).unwrap().id();
    let file = brev.join(vy_id::hex(&device)).join("device");
    let len = std::fs::metadata(&file).unwrap().len() as usize;
    let _ = std::fs::remove_dir_all(dir);
    (kept, len)
}

/// The disk a device takes in blocks: its directory and its file.
fn blocks(len: usize) -> usize {
    BLOCK + len.div_ceil(BLOCK) * BLOCK
}

/// Uppdraget, fråga 1, what holds a device count back: an account keeps
/// at most three devices on the relay, the current and two replaced
/// (`MAX_REPLACED`), and a device file with all its one-time prekeys is
/// one block. The only cap on accounts is the ID service's.
#[test]
fn review_0113_an_account_keeps_three_devices_on_the_relay() {
    let (kept, len) = devices_of_one_account();
    assert_eq!(kept, 3, "the current device and two replaced");
    assert!(len <= BLOCK, "{len}");
    let accounts = vy_id::service::Limits::default().accounts;
    println!(
        "a device file: {len} bytes, {} on the disk; {accounts} accounts × {kept} devices: {} MB",
        blocks(len),
        accounts * kept * blocks(len) / 1_000_000
    );
}

/// How many devices a relay that holds at most `most` keeps on its disk
/// when accounts register until it refuses one, each account with as many
/// devices as it may keep: what is refused is refused as full (503).
fn devices_kept_at_a_cap(most: usize) -> usize {
    let (relay, dir) = relay("cap");
    relay.set_limits(Limits {
        max_devices: most,
        ..Limits::default()
    });
    let mut refused = 0;
    for uid in 0..most as u16 + 1 {
        let id = person(&format!("cap{uid}"), 200 + uid);
        for _ in 0..3 {
            let mut mail = Mailbox::new(&id);
            match register(&relay, &id, &mut mail, ORIGIN).0 {
                200 => {}
                503 => refused += 1,
                other => panic!("{other}"),
            }
        }
    }
    assert!(refused > 0, "the cap was never reached");
    let kept = std::fs::read_dir(dir.join("brev")).unwrap().count();
    let _ = std::fs::remove_dir_all(dir);
    kept
}

/// What the relay's devices and hashes may take of memory at most, as
/// docs/brev/README.md has it.
const MEMORY: usize = 64 * 1024 * 1024;

/// What the whole relay may take of the volume at most, as
/// docs/brev/README.md has it: about 510 MB.
const VOLUME: usize = 520_000_000;

/// What one name takes of its directory at most: a device's in `brev/`
/// and an envelope's in its queue directory. Measured on ext4 with blocks
/// of 4 KiB: a directory of 100 000 envelopes' names took 111 bytes a
/// name, and 160 after its names had all been taken out and put in anew
/// three times, for a directory never gives back the room its names took
/// (granskning 0138, fynd 1).
const NAME: usize = 160;

/// What `path` takes of the volume: its blocks where the system says them,
/// and elsewhere its length in whole blocks, a directory a block.
fn on_disk(path: &Path) -> usize {
    let meta = std::fs::metadata(path).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.blocks() as usize * 512
    }
    #[cfg(not(unix))]
    {
        if meta.is_dir() {
            BLOCK
        } else {
            (meta.len() as usize).div_ceil(BLOCK) * BLOCK
        }
    }
}

/// What a device's directory and everything in it take of the volume.
fn device_on_disk(device_dir: &Path) -> usize {
    let files: usize = std::fs::read_dir(device_dir)
        .unwrap()
        .flatten()
        .map(|e| on_disk(&e.path()))
        .sum();
    on_disk(device_dir) + files
}

/// Measured on this disk: what a current device and a replaced one take
/// of the volume, each with its file holding all its one-time prekeys and
/// a queue that has had an envelope; what an envelope's file takes; and
/// the length of a device's file.
fn measured_on_disk() -> (usize, usize, usize, usize) {
    let (relay, dir) = relay("disk");
    let ada = person("ada", 1);
    let mut devices = Vec::new();
    for _ in 0..2 {
        let mut mail = Mailbox::new(&ada);
        for _ in 0..12 {
            assert_eq!(register(&relay, &ada, &mut mail, ORIGIN).0, 200);
        }
        let id = mail.device_cert(ORIGIN).unwrap().id();
        assert_eq!(ask(&relay, "send", &junk(&id, 1), None).0, 200);
        devices.push(id);
    }
    let brev = dir.join("brev");
    let [old, new] = [0, 1].map(|i| brev.join(vy_id::hex(&devices[i])));
    let envelopes: Vec<_> = std::fs::read_dir(brev.join(crate::brev::QUEUE))
        .unwrap()
        .flatten()
        .map(|e| on_disk(&e.path()))
        .collect();
    assert_eq!(envelopes.len(), 2);
    let measured = (
        device_on_disk(&new),
        device_on_disk(&old),
        envelopes.into_iter().max().unwrap(),
        std::fs::metadata(new.join("device")).unwrap().len() as usize,
    );
    let _ = std::fs::remove_dir_all(dir);
    measured
}

/// Fynd 3. `Limits` says the relay costs about 200 MB of the volume it
/// shares with the ID service's accounts: 50 000 envelopes of a block
/// each. The devices came on top, with no cap of their own: every account
/// of the ID service (100 000 at most, ten a day from an address) could
/// keep three on the relay, each a directory and a file on the volume, and
/// in memory its bundle and the hashes of the last 4 096 envelopes it took
/// (32 bytes each). Since the fix the relay holds at most
/// `Limits::max_devices`, current and replaced together, and refuses a
/// registration that would make more (shown here with a cap of seven); and
/// it remembers at most `Limits::max_seen` hashes for all of them
/// together, each kept twice (in order and in a set). What a device and an
/// envelope take is measured on this disk, with a replaced device's mark
/// and a queue that has had an envelope (granskning 0138, fynd 1), and
/// `NAME` for each one's name in its directory: the devices take no more
/// of the volume than the envelopes' 200 MB, and with the hashes no more
/// than `MEMORY` of memory; with the envelopes that come past `max_total`
/// (fynd 2) the whole relay takes no more than `VOLUME`.
///
/// Before the fix this test counted every account's three devices; the
/// relay's own cap is what it counts now, since that is what binds.
#[test]
fn review_0113_the_relays_devices_fit_its_own_budget() {
    assert_eq!(devices_kept_at_a_cap(7), 7);
    let (current, replaced, envelope, len) = measured_on_disk();
    let limits = Limits::default();
    let accounts = vy_id::service::Limits::default().accounts;
    let devices = (accounts * 3).min(limits.max_devices);
    let disk = devices * (current.max(replaced) + NAME);
    let memory = devices * len + limits.max_seen * 2 * 32;
    let budget = limits.max_total * BLOCK;
    let envelopes = (limits.max_total + limits.max_devices * limits.promised) * (envelope + NAME);
    println!(
        "a device: {current} bytes on the disk, {replaced} replaced; an envelope {envelope}; {devices} devices {} MB, envelopes {} MB, memory {} MB",
        disk / 1_000_000,
        envelopes / 1_000_000,
        memory / 1_000_000
    );
    assert!(
        disk <= budget && memory <= MEMORY && envelopes + disk <= VOLUME,
        "{devices} devices take {} MB of the volume, beside the envelopes' {} MB (at most {} MB with those past the pool), and up to {} MB of memory",
        disk / 1_000_000,
        budget / 1_000_000,
        envelopes / 1_000_000,
        memory / 1_000_000
    );
}
