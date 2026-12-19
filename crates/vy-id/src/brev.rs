//! Brev in the wallet (docs/brev/README.md, SPEC appendix J): the
//! devices, sessions and pinned accounts that let a page have letters
//! sealed and opened in the user's name, with keys that never leave the
//! wallet.
//!
//! A [`Mailbox`] belongs to one identity: it holds, for each origin, a
//! device of its own (`vy_brev::Device`), the sessions with other
//! people's devices, and what the wallet has pinned of each account it
//! has heard from or written to: its key and its device, so that a new
//! device of an account is shown as a new key is (granskning 0109, fynd
//! 1). The identity's key signs one thing here, each device's
//! certificate; no key that opens a letter is made from it.
//!
//! The wallet keeps the mailbox in a file beside the identity's
//! ([`crate::keep::Keep::brev_path`]), never a letter's text: what a page
//! is given of a letter lives in the page's memory only.
//!
//! Since steg 1b every envelope hides its sender from the relay (sealed
//! sender, beslut 8): the device seals it with its certificates inside,
//! and the wallet opens the outer layer (`vy_brev::Device::unseal`) before
//! it looks for a session. Who a letter is from is decided on what the
//! envelope's certificates say and its tag proves, as before on what a
//! first letter's said.
//!
//! Every answer here is the bytes a page is given in `MSG_DONE`
//! (SPEC-J.2.2 to SPEC-J.2.4), or why there are none ([`Refused`]).

use crate::client::Identity;
use crate::keep::{forget_file, write_whole};
use crate::wire::{R, W};
use crate::{verify_cert, Cert};
use std::path::Path;
use vy_brev::{bundle_peer, Device, DeviceCert, Lookup, Session, DEVICE_ID};
use zeroize::Zeroizing;

/// `msg_device`'s first byte: publish the device for the relay.
pub const OP_PUBLISH: u8 = 1;
/// `msg_device`'s first byte: prove the device to the relay.
pub const OP_PROVE: u8 = 2;
/// `msg_seal`'s first byte: to the device of a bundle from the relay.
pub const TO_BUNDLE: u8 = 1;
/// `msg_seal`'s first byte: in a session the page has the id of.
pub const TO_SESSION: u8 = 2;
/// A letter's art (beslut 23, SPEC-J.2.3): text, for the user to read.
pub const ART_TEXT: u8 = vy_brev::payload::TEXT;
/// A letter's art: the page's own data.
pub const ART_DATA: u8 = vy_brev::payload::DATA;
/// A letter's art: text the user's client sends on from another account
/// (granskning 0142, fynd 8), sealed only by a client.
pub const ART_FORWARD: u8 = vy_brev::payload::FORWARD;
/// The most one-time prekeys a publication carries: `vy-serve` reads no
/// body over 1 024 bytes (vendor/tiny_http/VY.md), and a publication with
/// ten fits with room for a long Vy-ID certificate. The rest go with the
/// next publication.
pub const PUBLISH_ONE_TIME: usize = 10;
/// The most sessions an origin keeps: the one used longest ago goes, one
/// the user has not said yes to first (granskning 0109, fynd 2).
pub const MAX_SESSIONS: usize = 256;
/// The most sessions an origin keeps with devices the user has not said
/// yes to writing to: first letters from strangers, and letters from a
/// device that is not the one pinned for its account. Past it the one of
/// them used longest ago goes; a session the user has said yes to is
/// never pushed out by one of them (granskning 0109, fynd 2).
pub const MAX_PENDING: usize = 32;
/// The most accounts an origin pins.
pub const MAX_PINS: usize = 1024;
/// The most origins a mailbox holds.
pub const MAX_ORIGINS: usize = 64;

/// `msg_open`'s answer: an account the user has written to, with the same
/// key and device as then.
pub const KNOWN: u8 = 0;
/// `msg_open`'s answer: an account the user has not written to: a request
/// (CNT-002), from its first letter of whatever art until the user writes
/// to it (granskning 0111, fynd 1).
pub const NEW: u8 = 1;
/// `msg_open`'s answer: a known account with another key than before: its
/// account key, or the device it writes from (a new device has keys of
/// its own), and so until the user has said yes to writing to it
/// (granskning 0109, fynd 1).
pub const CHANGED: u8 = 2;

/// The first bytes of the file: `VYM2` pinned the device too, and `VYM3`
/// keeps sessions without a first letter's introduction (steg 1b): a file
/// of before is not read, and the wallet makes a new device.
const FILE_MAGIC: &[u8; 4] = b"VYM3";

/// The bytes the identity's Vy-ID certificate takes in an envelope: as
/// if its name were the longest a name may be, so that the length of an
/// envelope does not say which of the ID service's accounts sealed it
/// (granskning 0111, fynd 6). The service's host is the same for all of
/// them, and the rest of a certificate has one length.
fn account_room(identity: &Identity) -> usize {
    identity.cert().len() + crate::NAME_MAX.saturating_sub(identity.who().name.len())
}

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
    /// The wallet knew the account with another key or another device,
    /// and the user has not said yes to the new one.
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
    /// The account's device as last seen: in stage 1 an account has one
    /// (beslut 9), and another one is a change, as a new key is
    /// (granskning 0109, fynd 1).
    device: [u8; DEVICE_ID],
    /// The user has said yes to writing to the account with this key and
    /// this device.
    approved: bool,
    /// The key or the device changed after the account was pinned, and
    /// the user has not said yes since: a letter from it opens as
    /// [`CHANGED`], and one to it needs a yes with `changed`.
    changed: bool,
    /// When the key or the device was pinned, in seconds since 1970:
    /// always with a Vy-ID certificate in its time.
    made: u64,
}

/// What a page asks `msg_seal` to seal (SPEC-J.2.3).
#[derive(Clone, Copy, Debug)]
pub struct Letter<'a> {
    /// [`TO_BUNDLE`] or [`TO_SESSION`].
    pub to: u8,
    /// The bundle from the relay, or the session's id.
    pub recipient: &'a [u8],
    /// The letter's art: [`ART_TEXT`] or [`ART_DATA`]. It is sealed with
    /// the text, and the recipient's client reads it as it was given.
    pub art: u8,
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

/// What `msg_open` gives a page that reads the letters (bilaga J) of what
/// [`Mailbox::open`] gave: a forward (granskning 0142, fynd 8) as text, art 0, with
/// the line "Vidarebefordrat från {name}@{service}" first, the account it
/// was first from; anything else as it is. A sealed page's client keeps
/// the art and draws the line itself (`vy_sealed`).
pub fn as_text(opened: Zeroizing<Vec<u8>>) -> Zeroizing<Vec<u8>> {
    let at = (|| {
        let host = usize::from(*opened.get(17)?);
        let name = usize::from(*opened.get(18 + host + 16)?);
        Some(18 + host + 16 + 1 + name + 16)
    })();
    let Some(at) = at.filter(|&at| opened.len() >= at + 5 && opened[at] == ART_FORWARD) else {
        return opened;
    };
    let body = &opened[at + 5..];
    let parts = (|| {
        let (&n, rest) = body.split_first()?;
        let (name, rest) = rest.split_at_checked(usize::from(n))?;
        let (&s, rest) = rest.split_first()?;
        let (service, text) = rest.split_at_checked(usize::from(s))?;
        Some([
            b"Vidarebefordrat fr\xc3\xa5n ",
            name,
            b"@",
            service,
            b"\n",
            text,
        ])
    })();
    let text = Zeroizing::new(parts.map_or_else(|| body.to_vec(), |p| p.concat()));
    let mut out = Zeroizing::new(Vec::with_capacity(at + 5 + text.len()));
    out.extend_from_slice(&opened[..at]);
    out.push(ART_TEXT);
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(&text);
    out
}

/// Whom `msg_seal` and `msg_talk` would seal to at `at` (SPEC-J.2.3,
/// SPEC-K.2.7): the session there is with the device, or the bundle to
/// begin one with, the account as its certificate says, and the device.
/// The user's yes is needed for an account or a device the user has not
/// said yes to, and nothing changes here.
#[allow(clippy::type_complexity)]
fn recipient_of<'r>(
    at: &Origin,
    identity: &Identity,
    to: u8,
    recipient: &'r [u8],
    approved: bool,
    now: u64,
) -> Result<(Result<usize, &'r [u8]>, Said, [u8; DEVICE_ID]), Refused> {
    let (session, said, device) = match to {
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
            (found.ok_or(recipient), said, cert.id())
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
            (Ok(i), said, s.peer_device())
        }
        _ => return Err(Refused::Arg),
    };
    if !stands(&at.pins, &said, &device) {
        return Err(Refused::Expired);
    }
    // The user's yes for this account, key and device, or none: a
    // device other than the pinned one is asked about as a new key
    // is (granskning 0109, fynd 1).
    let yes = at.pin(&said).is_some_and(|i| {
        let p = &at.pins[i];
        p.approved && p.key == said.key && p.device == device
    });
    if !yes && !approved {
        let changed = at.change(&said, &device) == Some(true);
        return Err(Refused::Yes(Peer {
            name: said.name,
            service: said.service,
            account: said.account,
            changed,
        }));
    }
    Ok((session, said, device))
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

/// Whether `said`, for a letter from or to `device`, may stand: a
/// certificate in its time, or one that has run out for a key and a
/// device that `pins` hold already for the account (pinned while a
/// certificate was in its time). A first contact, a new pin, a new key
/// and a new device need one in its time (beslut 17).
fn stands(pins: &[Pin], said: &Said, device: &[u8; DEVICE_ID]) -> bool {
    said.current
        || pins.iter().any(|p| {
            p.service == said.service
                && p.account == said.account
                && p.key == said.key
                && &p.device == device
        })
}

/// Whether the user has said yes to writing to the account of `key` on
/// `device`, as `pins` hold it.
fn approved(pins: &[Pin], key: &[u8; 32], device: &[u8; DEVICE_ID]) -> bool {
    pins.iter()
        .any(|p| p.approved && &p.key == key && &p.device == device)
}

/// Whether `session` is one the user has said yes to: with the device
/// pinned for its account, approved. Every other is a stranger's, or a
/// device's the user has not confirmed, and has its own, smaller room
/// ([`MAX_PENDING`]).
fn established(pins: &[Pin], session: &Session) -> bool {
    approved(pins, &session.peer().account, &session.peer_device())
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

    /// How the account of `said` stands with the wallet for a letter from
    /// or to `device`: not pinned (`None`), or pinned and whether that is
    /// a change the user has not said yes to: another key, another
    /// device, or a change before that is still not confirmed.
    fn change(&self, said: &Said, device: &[u8; DEVICE_ID]) -> Option<bool> {
        self.pin(said).map(|i| {
            let p = &self.pins[i];
            p.changed || p.key != said.key || &p.device != device
        })
    }

    /// The pin for `said` and `device`, made or changed at `now`: its
    /// index. Another key or another device than the one pinned before is
    /// a change: the user's yes goes with it, until they say yes again.
    /// The caller has made sure that `said` stands ([`stands`]): a new
    /// pin, a new key or a new device only with a certificate in its time.
    fn pinned(&mut self, said: &Said, device: &[u8; DEVICE_ID], now: u64) -> usize {
        match self.pin(said) {
            Some(i) => {
                let p = &mut self.pins[i];
                if p.key != said.key || &p.device != device {
                    p.key = said.key;
                    p.device = *device;
                    p.approved = false;
                    p.changed = true;
                    p.made = now;
                }
                p.name = said.name.clone();
                i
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
                    device: *device,
                    approved: false,
                    changed: false,
                    made: now,
                });
                self.pins.len() - 1
            }
        }
    }

    /// The session at `i`, moved last: the one used last.
    fn used(&mut self, i: usize) -> &mut Session {
        let session = self.sessions.remove(i);
        self.sessions.push(session);
        self.sessions.last_mut().expect("just pushed")
    }

    /// The session used longest ago that the user has not said yes to.
    fn oldest_pending(&self) -> Option<usize> {
        self.sessions
            .iter()
            .position(|s| !established(&self.pins, s))
    }

    /// Whether a session the user has not said yes to has room: one of
    /// its kind can go for it, or there is room for all. Asked before a
    /// first letter changes anything: when every session is one the user
    /// has said yes to, a stranger's first letter is not taken.
    fn room_for_pending(&self) -> bool {
        self.sessions.len() < MAX_SESSIONS || self.oldest_pending().is_some()
    }

    /// Keep `session`, the newest used. One the user has not said yes to
    /// (`yes` false) pushes out at most another such one: the oldest of
    /// them when there are [`MAX_PENDING`], or when the origin has
    /// [`MAX_SESSIONS`]. One the user has said yes to pushes out the
    /// oldest of those first, and only then the oldest of all.
    fn add(&mut self, session: Session, yes: bool) -> &mut Session {
        let pending = self
            .sessions
            .iter()
            .filter(|s| !established(&self.pins, s))
            .count();
        if !yes && pending >= MAX_PENDING {
            if let Some(i) = self.oldest_pending() {
                self.sessions.remove(i);
            }
        }
        if self.sessions.len() >= MAX_SESSIONS {
            match self.oldest_pending() {
                Some(i) => {
                    self.sessions.remove(i);
                }
                None if yes => {
                    self.sessions.remove(0);
                }
                // Not reached: the caller asked `room_for_pending` first.
                None => {}
            }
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
    /// then written over at the first change). With it, whether a file was
    /// there and not read: steg 1's (`VYM2`), another account's, or one a
    /// disk gave back wrong. Its devices are gone then, and so are the
    /// letters a relay holds for them; the client says so to the user
    /// (granskning 0111, fynd 8).
    pub fn load(path: &Path, identity: &Identity) -> (Mailbox, bool) {
        let kept = match std::fs::read(path) {
            Ok(bytes) => Some(Zeroizing::new(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return (Mailbox::new(identity), true),
        };
        match kept.map(|bytes| Mailbox::from_bytes(&bytes, identity)) {
            None => (Mailbox::new(identity), false),
            Some(Some(mailbox)) => (mailbox, false),
            Some(None) => (Mailbox::new(identity), true),
        }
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
                at.device
                    .set_account_cert(identity.cert(), account_room(identity));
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
    /// key or device has changed since, nothing is sealed without
    /// `approved`, and the answer is [`Refused::Yes`].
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
            art,
            text,
            approved,
        } = letter;
        if text.len() > vy_brev::payload::MAX_TEXT
            || ![ART_TEXT, ART_DATA, ART_FORWARD].contains(&art)
        {
            return Err(Refused::Arg);
        }
        let at = self.origin(identity, origin, now).ok_or(Refused::Denied)?;
        let (session, said, device) = recipient_of(at, identity, to, recipient, approved, now)?;
        // The identity's newest certificate goes in every envelope the
        // device seals.
        at.device
            .set_account_cert(identity.cert(), account_room(identity));
        match session {
            Ok(i) => {
                at.used(i);
            }
            Err(bundle) => {
                let made = at.device.initiate(bundle).map_err(|_| Refused::Denied)?;
                at.add(made, true);
            }
        }
        let Origin {
            device: mine,
            sessions,
            ..
        } = &mut *at;
        let session = sessions.last_mut().expect("used or added last");
        let envelope = mine.seal(session, art, text).map_err(|_| Refused::Arg)?;
        let mut out = Vec::with_capacity(32 + envelope.len());
        out.extend_from_slice(&session.id());
        out.extend_from_slice(&session.peer_device());
        out.extend_from_slice(&envelope);
        let i = at.pinned(&said, &device, now);
        at.pins[i].approved = true;
        at.pins[i].changed = false;
        Ok(out)
    }

    /// `msg_talk` (SPEC-K.2.7): whether the wallet would seal to
    /// `recipient` for the origin, as [`Mailbox::seal`] tries it, the
    /// recipient's device, and the account's name and ID service, which the
    /// client names when it asks before a forward (SPEC-K.2.10). Nothing is
    /// sealed and nothing changes: the talk's first letter is sealed with
    /// the yes given here.
    pub fn talk(
        &mut self,
        identity: &Identity,
        origin: &str,
        to: u8,
        recipient: &[u8],
        approved: bool,
        now: u64,
    ) -> Result<([u8; DEVICE_ID], String, String), Refused> {
        let at = self.origin(identity, origin, now).ok_or(Refused::Denied)?;
        recipient_of(at, identity, to, recipient, approved, now)
            .map(|(_, said, device)| (device, said.name, said.service))
    }

    /// `msg_open` (SPEC-J.2.4): what `envelope` says, and who it is from,
    /// as the page is given it: the session's id, whether the account is
    /// known ([`KNOWN`], [`NEW`], [`CHANGED`]), the ID service's host, the
    /// account's number and name, the sender's device, the letter's art
    /// and the text. An
    /// envelope that does not open is [`Refused::Arg`], whatever the
    /// reason; so is a first letter from a device the user has not said
    /// yes to, when every session of the origin is one the user has.
    pub fn open(
        &mut self,
        identity: &Identity,
        origin: &str,
        envelope: &[u8],
        now: u64,
    ) -> Result<Zeroizing<Vec<u8>>, Refused> {
        let at = self.origin(identity, origin, now).ok_or(Refused::Denied)?;
        // The outer layer first: for this device, sealed by the device its
        // certificate names. Nothing is changed by it.
        let letter = at.device.unseal(envelope).map_err(|_| Refused::Arg)?;
        let found = at.sessions.iter().position(|s| match letter.lookup() {
            Lookup::Session(id) => s.id() == id,
            Lookup::BaseKey(base) => s.base_key() == Some(base),
        });
        // Who it is from is decided after it opens and before anything is
        // kept: an account the wallet cannot vouch for, or one whose
        // certificate has run out before the wallet pinned its key and
        // device, leaves the device and the session as they were. So does
        // a first letter from a device the user has not said yes to when
        // every session is one the user has said yes to (fynd 2).
        enum No {
            Untrusted,
            Expired,
            Full,
        }
        let first = found.is_none();
        let room = at.room_for_pending();
        let pins = &at.pins;
        let mut who = None;
        let check = |cert: &DeviceCert, account_cert: &[u8]| -> Result<(), No> {
            let said = trusted(identity, account_cert, &cert.account, now).ok_or(No::Untrusted)?;
            let device = cert.id();
            if !stands(pins, &said, &device) {
                return Err(No::Expired);
            }
            if first && !room && !approved(pins, &said.key, &device) {
                return Err(No::Full);
            }
            who = Some((said, device));
            Ok(())
        };
        let refused = |no: No| match no {
            No::Untrusted | No::Full => Refused::Arg,
            No::Expired => Refused::Expired,
        };
        let (i, opened) = match found {
            Some(i) => {
                let text = at.sessions[i]
                    .open_checked(&letter, check)
                    .map_err(|_| Refused::Arg)?
                    .map_err(refused)?;
                (i, text)
            }
            None => {
                let (session, text) = at
                    .device
                    .accept_checked(&letter, check)
                    .map_err(|_| Refused::Arg)?
                    .map_err(refused)?;
                let yes = established(&at.pins, &session);
                at.add(session, yes);
                (at.sessions.len() - 1, text)
            }
        };
        let (said, device) = who.expect("the check said yes");
        let id = at.sessions[i].id();
        at.used(i);
        // A device other than the one pinned for the account is shown as
        // a new key is, until the user has said yes to it (granskning 0109,
        // fynd 1). An account the user has not written to is a request
        // from its first letter, of whatever art, until they do: a letter
        // of page data first does not make the next one known (granskning
        // 0111, fynd 1).
        let status = match at.change(&said, &device) {
            None => NEW,
            Some(true) => CHANGED,
            Some(false) if at.pin(&said).is_some_and(|i| at.pins[i].approved) => KNOWN,
            Some(false) => NEW,
        };
        at.pinned(&said, &device, now);
        let text = &opened.text;
        let mut out = Zeroizing::new(Vec::with_capacity(
            16 + 1 + 1 + said.service.len() + 16 + 1 + said.name.len() + 16 + 1 + 4 + text.len(),
        ));
        out.extend_from_slice(&id);
        out.push(status);
        out.push(u8::try_from(said.service.len()).map_err(|_| Refused::Arg)?);
        out.extend_from_slice(said.service.as_bytes());
        out.extend_from_slice(&said.account);
        out.push(u8::try_from(said.name.len()).map_err(|_| Refused::Arg)?);
        out.extend_from_slice(said.name.as_bytes());
        out.extend_from_slice(&device);
        // The art as the sender's client sealed it (beslut 23).
        out.push(opened.art);
        out.extend_from_slice(
            &u32::try_from(text.len())
                .expect("at most MAX_PLAINTEXT")
                .to_le_bytes(),
        );
        out.extend_from_slice(text);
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
                .map(|p| 1 + p.service.len() + 16 + 1 + p.name.len() + 32 + 16 + 1 + 1 + 8)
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
                    .put(&p.device)
                    .u8(u8::from(p.approved))
                    .u8(u8::from(p.changed))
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
            let flag = |b: u8| match b {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            };
            for _ in 0..pins_count {
                pins.push(Pin {
                    service: text(r.str8()?)?,
                    account: r.arr()?,
                    name: text(r.str8()?)?,
                    key: r.arr()?,
                    device: r.arr()?,
                    approved: flag(r.u8()?)?,
                    changed: flag(r.u8()?)?,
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
