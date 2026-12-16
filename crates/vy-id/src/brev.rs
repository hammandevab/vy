//! Brev in the wallet (docs/brev/README.md, SPEC appendix J): the
//! devices, sessions and pinned accounts that let a page have letters
//! sealed and opened in the user's name, with keys that never leave the
//! wallet.
//!
//! A [`Mailbox`] belongs to one identity: it holds, for each origin, a
//! device of its own (`vy_brev::Device`), the sessions with other
//! people's devices, and what the wallet has pinned of each account it
//! has heard from or written to. The identity's key signs one thing here,
//! each device's certificate; no key that opens a letter is made from it.
//!
//! The wallet keeps the mailbox in a file beside the identity's
//! ([`crate::keep::Keep::brev_path`]), never a letter's text: what a page
//! is given of a letter lives in the page's memory only.
//!
//! Every answer here is the bytes a page is given in `MSG_DONE`
//! (SPEC-J.2.2 to SPEC-J.2.4), or why there are none ([`Refused`]).

use crate::client::Identity;
use crate::keep::{forget_file, write_whole};
use crate::wire::{R, W};
use crate::{verify_cert, Cert};
use std::path::Path;
use vy_brev::{bundle_peer, Device, DeviceCert, Lookup, Session};
use zeroize::Zeroizing;

/// `msg_device`'s first byte: publish the device for the relay.
pub const OP_PUBLISH: u8 = 1;
/// `msg_device`'s first byte: prove the device to the relay.
pub const OP_PROVE: u8 = 2;
/// `msg_seal`'s first byte: to the device of a bundle from the relay.
pub const TO_BUNDLE: u8 = 1;
/// `msg_seal`'s first byte: in a session the page has the id of.
pub const TO_SESSION: u8 = 2;
/// The most one-time prekeys a publication carries: `vy-serve` reads no
/// body over 1 024 bytes (vendor/tiny_http/VY.md), and a publication with
/// ten fits with room for a long Vy-ID certificate. The rest go with the
/// next publication.
pub const PUBLISH_ONE_TIME: usize = 10;
/// The most sessions an origin keeps: the one used longest ago goes.
pub const MAX_SESSIONS: usize = 256;
/// The most accounts an origin pins.
pub const MAX_PINS: usize = 1024;
/// The most origins a mailbox holds.
pub const MAX_ORIGINS: usize = 64;

/// `msg_open`'s answer: an account the wallet knows, with the same key.
pub const KNOWN: u8 = 0;
/// `msg_open`'s answer: a first letter from an account the wallet did not
/// know: a request (CNT-002).
pub const NEW: u8 = 1;
/// `msg_open`'s answer: a known account with another key than before.
pub const CHANGED: u8 = 2;

/// The first bytes of the file.
const FILE_MAGIC: &[u8; 4] = b"VYM1";

/// Who a letter is to or from, as the client shows it in its own row
/// (SPEC-J.2.3): never a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    /// The account's name.
    pub name: String,
    /// The ID service that vouches for it: its host.
    pub service: String,
    /// The account's number at the service.
    pub account: [u8; 16],
    /// The wallet knew the account with another key.
    pub changed: bool,
}

/// Why a page gets no answer bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Nobody is logged in, or the bundle is not one the wallet takes
    /// (its signatures, or an ID service it does not trust): `E_DENIED`.
    Denied,
    /// The request is not of the form, names no session there is, or the
    /// envelope does not open, for whatever reason: `E_ARG`. A page is
    /// not told which (SPEC-J.2.4).
    Arg,
    /// The user has to say yes to writing to this account first, in the
    /// client's own row (SPEC-J.2.3): the client asks, and sends the
    /// request again with the yes.
    Yes(Peer),
    /// The account's Vy-ID certificate has run out, and the wallet has not
    /// pinned its key while one was in its time: `E_NET`, as for an
    /// identity whose certificate ran out (SPEC-G.2.3). Nothing was done:
    /// an envelope stays in its queue and opens once the sender's
    /// certificate is renewed and a letter with it has come (beslut 17).
    Expired,
}

/// What the wallet has pinned of an account at an origin.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pin {
    service: String,
    account: [u8; 16],
    name: String,
    /// The account's key (the Vy-ID identity key) as last seen.
    key: [u8; 32],
    /// The user has said yes to writing to the account with this key.
    approved: bool,
    /// When the key was pinned, in seconds since 1970: always with a
    /// Vy-ID certificate in its time.
    made: u64,
}

/// What a page asks `msg_seal` to seal (SPEC-J.2.3).
#[derive(Clone, Copy, Debug)]
pub struct Letter<'a> {
    /// [`TO_BUNDLE`] or [`TO_SESSION`].
    pub to: u8,
    /// The bundle from the relay, or the session's id.
    pub recipient: &'a [u8],
    /// The text.
    pub text: &'a [u8],
    /// The user has said yes to the account in the client's own row.
    pub approved: bool,
}

/// A device's bytes and its sessions' bytes, as the file gets them.
type Kept = (Zeroizing<Vec<u8>>, Vec<Zeroizing<Vec<u8>>>);

/// One origin's part of the mailbox.
struct Origin {
    origin: String,
    device: Device,
    pins: Vec<Pin>,
    /// The one used last is last.
    sessions: Vec<Session>,
}

/// What a Vy-ID certificate says of a peer, when the wallet trusts it.
struct Said {
    service: String,
    account: [u8; 16],
    name: String,
    key: [u8; 32],
    /// The certificate is in its time now.
    current: bool,
}

/// The account in `account_cert`, when it is the wallet's own ID
/// service's word (docs/brev/README.md, beslut 10) on the account key
/// `key` that certified the device, at any time; `current` says whether
/// it is in its time at `now` (seconds since 1970). Whether one that has
/// run out may stand is the caller's: only for a key pinned already
/// (beslut 17).
fn trusted(identity: &Identity, account_cert: &[u8], key: &[u8; 32], now: u64) -> Option<Said> {
    let (said, _, _) = Cert::parse(account_cert).ok()?;
    let held = verify_cert(account_cert, &identity.issuer_key(), said.issued).ok()?;
    let ours = held.issuer == identity.issuer() && &held.key == key;
    let current = verify_cert(account_cert, &identity.issuer_key(), now).is_ok();
    ours.then_some(Said {
        service: held.issuer,
        account: held.uid,
        name: held.name,
        key: held.key,
        current,
    })
}

/// Whether `said` may stand: a certificate in its time, or one that has
/// run out for a key that `pins` hold already for the account (pinned
/// while a certificate was in its time). A first contact, a new pin and
/// a new key need one in its time (beslut 17).
fn stands(pins: &[Pin], said: &Said) -> bool {
    said.current
        || pins
            .iter()
            .any(|p| p.service == said.service && p.account == said.account && p.key == said.key)
}

impl Origin {
    fn new(identity: &Identity, origin: &str, now: u64) -> Option<Origin> {
        let device = Device::new(
            &identity.signing_key(),
            identity.cert(),
            now,
            vy_brev::MAX_ONE_TIME,
        )
        .ok()?;
        Some(Origin {
            origin: origin.to_string(),
            device,
            pins: Vec::new(),
            sessions: Vec::new(),
        })
    }

    fn pin(&self, said: &Said) -> Option<usize> {
        self.pins
            .iter()
            .position(|p| p.service == said.service && p.account == said.account)
    }

    /// The pin for `said`, made or changed at `now`: its index, and
    /// whether its key is another than the one pinned before. The caller
    /// has made sure that `said` stands ([`stands`]): a new pin or a new
    /// key only with a certificate in its time.
    fn pinned(&mut self, said: &Said, now: u64) -> (usize, bool) {
        match self.pin(said) {
            Some(i) => {
                let changed = self.pins[i].key != said.key;
                if changed {
                    self.pins[i].key = said.key;
                    self.pins[i].approved = false;
                    self.pins[i].made = now;
                }
                self.pins[i].name = said.name.clone();
                (i, changed)
            }
            None => {
                if self.pins.len() == MAX_PINS {
                    // The oldest that the user has not said yes to goes
                    // first, or the oldest of all.
                    let i = self.pins.iter().position(|p| !p.approved).unwrap_or(0);
                    self.pins.remove(i);
                }
                self.pins.push(Pin {
                    service: said.service.clone(),
                    account: said.account,
                    name: said.name.clone(),
                    key: said.key,
                    approved: false,
                    made: now,
                });
                (self.pins.len() - 1, false)
            }
        }
    }

    /// The session at `i`, moved last: the one used last.
    fn used(&mut self, i: usize) -> &mut Session {
        let session = self.sessions.remove(i);
        self.sessions.push(session);
        self.sessions.last_mut().expect("just pushed")
    }

    fn add(&mut self, session: Session) -> &mut Session {
        if self.sessions.len() == MAX_SESSIONS {
            self.sessions.remove(0);
        }
        self.sessions.push(session);
        self.sessions.last_mut().expect("just pushed")
    }
}

/// Brev's devices, sessions and pins of one identity.
pub struct Mailbox {
    /// The identity's public key: the mailbox is this account's only.
    account: [u8; 32],
    origins: Vec<Origin>,
}

impl Mailbox {
    /// An empty mailbox for `identity`.
    pub fn new(identity: &Identity) -> Mailbox {
        Mailbox {
            account: identity.who().key,
            origins: Vec::new(),
        }
    }

    /// The mailbox kept at `path` for `identity`, or an empty one when none
    /// is, or the one kept is another account's or cannot be read (it is
    /// then written over at the first change).
    pub fn load(path: &Path, identity: &Identity) -> Mailbox {
        std::fs::read(path)
            .ok()
            .map(Zeroizing::new)
            .and_then(|bytes| Mailbox::from_bytes(&bytes, identity))
            .unwrap_or_else(|| Mailbox::new(identity))
    }

    /// Keep the mailbox at `path`, readable by its owner alone.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        write_whole(path, &self.to_bytes())
    }

    /// Keep nothing at `path`: written over and removed.
    pub fn forget(path: &Path) -> std::io::Result<()> {
        forget_file(path)
    }

    fn origin(&mut self, identity: &Identity, origin: &str, now: u64) -> Option<&mut Origin> {
        if self.account != identity.who().key || origin.is_empty() || origin.len() > 255 {
            return None;
        }
        let i = match self.origins.iter().position(|o| o.origin == origin) {
            Some(i) => i,
            None => {
                if self.origins.len() == MAX_ORIGINS {
                    self.origins.remove(0);
                }
                self.origins.push(Origin::new(identity, origin, now)?);
                self.origins.len() - 1
            }
        };
        Some(&mut self.origins[i])
    }

    /// `msg_device` (SPEC-J.2.2): with [`OP_PUBLISH`] the device's
    /// publication for the relay at `origin` that gave `challenge`, with
    /// one-time prekeys refilled; with [`OP_PROVE`] its proof. The device
    /// is made the first time it is needed.
    pub fn device(
        &mut self,
        identity: &Identity,
        origin: &str,
        op: u8,
        challenge: &[u8],
        now: u64,
    ) -> Result<Vec<u8>, Refused> {
        let at = self.origin(identity, origin, now).ok_or(Refused::Denied)?;
        match op {
            OP_PUBLISH => {
                at.device.set_account_cert(identity.cert());
                let room = vy_brev::MAX_ONE_TIME - at.device.one_time_left();
                at.device.refill(room).map_err(|_| Refused::Denied)?;
                at.device
                    .publication_of(origin, challenge, PUBLISH_ONE_TIME)
                    .map_err(|_| Refused::Arg)
            }
            OP_PROVE => at.device.prove(origin, challenge).map_err(|_| Refused::Arg),
            _ => Err(Refused::Arg),
        }
    }

    /// `msg_seal` (SPEC-J.2.3): `text` sealed for the device of a bundle
    /// ([`TO_BUNDLE`]) or in a session ([`TO_SESSION`]). The answer is the
    /// session's id, the recipient device's id and the envelope. To an
    /// account the user has not said yes to for the origin, or one whose
    /// key has changed since, nothing is sealed without `approved`, and
    /// the answer is [`Refused::Yes`].
    pub fn seal(
        &mut self,
        identity: &Identity,
        origin: &str,
        letter: Letter<'_>,
        now: u64,
    ) -> Result<Vec<u8>, Refused> {
        let Letter {
            to,
            recipient,
            text,
            approved,
        } = letter;
        if text.len() > vy_brev::MAX_PLAINTEXT {
            return Err(Refused::Arg);
        }
        let at = self.origin(identity, origin, now).ok_or(Refused::Denied)?;
        let (session, said) = match to {
            TO_BUNDLE => {
                let (cert, account_cert) = bundle_peer(recipient).map_err(|_| Refused::Denied)?;
                let said =
                    trusted(identity, &account_cert, &cert.account, now).ok_or(Refused::Denied)?;
                // A session with the device already: it goes on, and the
                // bundle's one-time prekey is not used.
                let found = at
                    .sessions
                    .iter()
                    .position(|s| s.peer_device() == cert.id());
                (found.ok_or(recipient), said)
            }
            TO_SESSION => {
                let id: [u8; 16] = recipient.try_into().map_err(|_| Refused::Arg)?;
                let i = at
                    .sessions
                    .iter()
                    .position(|s| s.id() == id)
                    .ok_or(Refused::Arg)?;
                let s = &at.sessions[i];
                let said = trusted(identity, s.peer_account_cert(), &s.peer().account, now)
                    .ok_or(Refused::Denied)?;
                (Ok(i), said)
            }
            _ => return Err(Refused::Arg),
        };
        if !stands(&at.pins, &said) {
            return Err(Refused::Expired);
        }
        // The user's yes for this account and key, or none.
        let known = at.pin(&said);
        let yes = known.is_some_and(|i| at.pins[i].approved && at.pins[i].key == said.key);
        if !yes && !approved {
            return Err(Refused::Yes(Peer {
                name: said.name,
                service: said.service,
                account: said.account,
                changed: known.is_some_and(|i| at.pins[i].key != said.key),
            }));
        }
        // The identity's newest certificate goes with what this device
        // still introduces itself with.
        at.device.set_account_cert(identity.cert());
        let session = match session {
            Ok(i) => at.used(i),
            Err(bundle) => {
                let made = at.device.initiate(bundle).map_err(|_| Refused::Denied)?;
                at.add(made)
            }
        };
        session.set_intro_account_cert(identity.cert());
        let envelope = session.seal(text).map_err(|_| Refused::Arg)?;
        let mut out = Vec::with_capacity(32 + envelope.len());
        out.extend_from_slice(&session.id());
        out.extend_from_slice(&session.peer_device());
        out.extend_from_slice(&envelope);
        let (i, _) = at.pinned(&said, now);
        at.pins[i].approved = true;
        Ok(out)
    }

    /// `msg_open` (SPEC-J.2.4): what `envelope` says, and who it is from,
    /// as the page is given it: the session's id, whether the account is
    /// known ([`KNOWN`], [`NEW`], [`CHANGED`]), the ID service's host, the
    /// account's number and name, the sender's device and the text. An
    /// envelope that does not open is [`Refused::Arg`], whatever the
    /// reason.
    pub fn open(
        &mut self,
        identity: &Identity,
        origin: &str,
        envelope: &[u8],
        now: u64,
    ) -> Result<Zeroizing<Vec<u8>>, Refused> {
        let at = self.origin(identity, origin, now).ok_or(Refused::Denied)?;
        let route = vy_brev::peek(envelope).map_err(|_| Refused::Arg)?;
        if route.recipient != at.device.id() {
            return Err(Refused::Arg);
        }
        let found = at.sessions.iter().position(|s| match route.lookup {
            Lookup::Session(id) => s.id() == id,
            Lookup::BaseKey(base) => s.base_key() == Some(base),
        });
        // Who it is from is decided after it opens and before anything is
        // kept: an account the wallet cannot vouch for, or one whose
        // certificate has run out before the wallet pinned its key, leaves
        // the device and the session as they were.
        enum No {
            Untrusted,
            Expired,
        }
        let pins = &at.pins;
        let mut who = None;
        let check = |cert: &DeviceCert, account_cert: &[u8]| -> Result<(), No> {
            let said = trusted(identity, account_cert, &cert.account, now).ok_or(No::Untrusted)?;
            if !stands(pins, &said) {
                return Err(No::Expired);
            }
            who = Some(said);
            Ok(())
        };
        let refused = |no: No| match no {
            No::Untrusted => Refused::Arg,
            No::Expired => Refused::Expired,
        };
        let (i, text) = match found {
            Some(i) => {
                let text = at.sessions[i]
                    .open_checked(envelope, check)
                    .map_err(|_| Refused::Arg)?
                    .map_err(refused)?;
                (i, text)
            }
            None => {
                let (session, text) = at
                    .device
                    .accept_checked(envelope, check)
                    .map_err(|_| Refused::Arg)?
                    .map_err(refused)?;
                at.add(session);
                (at.sessions.len() - 1, text)
            }
        };
        let said = who.expect("the check said yes");
        let s = &at.sessions[i];
        let (id, device) = (s.id(), s.peer_device());
        at.used(i);
        let status = match at.pin(&said) {
            None => NEW,
            Some(p) if at.pins[p].key != said.key => CHANGED,
            Some(_) => KNOWN,
        };
        at.pinned(&said, now);
        let mut out = Zeroizing::new(Vec::with_capacity(
            16 + 1 + 1 + said.service.len() + 16 + 1 + said.name.len() + 16 + 4 + text.len(),
        ));
        out.extend_from_slice(&id);
        out.push(status);
        out.push(u8::try_from(said.service.len()).map_err(|_| Refused::Arg)?);
        out.extend_from_slice(said.service.as_bytes());
        out.extend_from_slice(&said.account);
        out.push(u8::try_from(said.name.len()).map_err(|_| Refused::Arg)?);
        out.extend_from_slice(said.name.as_bytes());
        out.extend_from_slice(&device);
        out.extend_from_slice(
            &u32::try_from(text.len())
                .expect("at most MAX_PLAINTEXT")
                .to_le_bytes(),
        );
        out.extend_from_slice(&text);
        Ok(out)
    }

    /// The mailbox as the wallet keeps it. **The bytes hold every key of
    /// every device and session in it.** They are wiped when dropped.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let mut parts: Vec<Kept> = Vec::new();
        let mut len = 4 + 32 + 1;
        for o in &self.origins {
            let device = o.device.to_bytes();
            let sessions: Vec<_> = o.sessions.iter().map(Session::to_bytes).collect();
            len += 1 + o.origin.len() + 4 + device.len() + 2 + 2;
            len += o
                .pins
                .iter()
                .map(|p| 1 + p.service.len() + 16 + 1 + p.name.len() + 41)
                .sum::<usize>();
            len += sessions.iter().map(|s| 4 + s.len()).sum::<usize>();
            parts.push((device, sessions));
        }
        // Room for all of it first: a vector that grew would leave copies
        // of keys behind in the memory it let go of.
        let mut w = W(Vec::with_capacity(len));
        w.put(FILE_MAGIC)
            .put(&self.account)
            .u8(self.origins.len() as u8);
        for (o, (device, sessions)) in self.origins.iter().zip(&parts) {
            w.str8(o.origin.as_bytes())
                .u32(device.len() as u32)
                .put(device)
                .put(&(o.pins.len() as u16).to_le_bytes());
            for p in &o.pins {
                w.str8(p.service.as_bytes())
                    .put(&p.account)
                    .str8(p.name.as_bytes())
                    .put(&p.key)
                    .u8(u8::from(p.approved))
                    .u64(p.made);
            }
            w.put(&(sessions.len() as u16).to_le_bytes());
            for s in sessions {
                w.u32(s.len() as u32).put(s);
            }
        }
        Zeroizing::new(w.0)
    }

    /// [`Mailbox::to_bytes`] read, for `identity`: none when the bytes are
    /// not a mailbox or are another account's.
    pub fn from_bytes(bytes: &[u8], identity: &Identity) -> Option<Mailbox> {
        let mut r = R(bytes);
        if r.take(4)? != FILE_MAGIC {
            return None;
        }
        let account: [u8; 32] = r.arr()?;
        if account != identity.who().key {
            return None;
        }
        let count = usize::from(r.u8()?);
        if count > MAX_ORIGINS {
            return None;
        }
        let mut origins = Vec::with_capacity(count);
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).ok();
        for _ in 0..count {
            let origin = text(r.str8()?)?;
            let len = usize::try_from(r.u32()?).ok()?;
            let device = Device::from_bytes(r.take(len)?).ok()?;
            if device.cert().account != account {
                return None;
            }
            let pins_count = usize::from(r.u16()?);
            let mut pins = Vec::with_capacity(pins_count.min(MAX_PINS));
            for _ in 0..pins_count {
                pins.push(Pin {
                    service: text(r.str8()?)?,
                    account: r.arr()?,
                    name: text(r.str8()?)?,
                    key: r.arr()?,
                    approved: match r.u8()? {
                        0 => false,
                        1 => true,
                        _ => return None,
                    },
                    made: r.u64()?,
                });
            }
            let sessions_count = usize::from(r.u16()?);
            if pins_count > MAX_PINS || sessions_count > MAX_SESSIONS {
                return None;
            }
            let mut sessions = Vec::with_capacity(sessions_count);
            for _ in 0..sessions_count {
                let len = usize::try_from(r.u32()?).ok()?;
                sessions.push(Session::from_bytes(r.take(len)?).ok()?);
            }
            origins.push(Origin {
                origin,
                device,
                pins,
                sessions,
            });
        }
        r.done().then_some(Mailbox { account, origins })
    }

    /// The device for `origin`, when there is one: its certificate.
    pub fn device_cert(&self, origin: &str) -> Option<&DeviceCert> {
        self.origins
            .iter()
            .find(|o| o.origin == origin)
            .map(|o| o.device.cert())
    }
}
