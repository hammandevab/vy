//! A device's keys, its certificate, and what it says to a relay.
//!
//! In a client all of this lives in the wallet (`vy_id::wallet`), in the
//! process that has the window, and never in a page (docs/brev/README.md).
//! The account's key is the Vy-ID identity key: it signs one thing here,
//! the device's certificate, under its own tag ([`tag::DEVICE`]). A Vy-ID
//! key can be fetched from the ID service with the password, so no key
//! that opens a message is made from it: a device's keys are its own and
//! leave it never. The account's key only says which devices are the
//! account's.

use crate::envelope::{self, Prekey};
use crate::keys::{random, sha256, KeyPair, Secret};
use crate::payload::{self, Opened};
use crate::ratchet::Session;
use crate::sealed::{self, Unsealed};
use crate::wire::{bound, R, W};
use crate::{tag, x3dh, Error, DEVICE_ID, MAX_ACCOUNT_CERT, MAX_ONE_TIME, VERSION};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use std::collections::VecDeque;
use zeroize::{ZeroizeOnDrop, Zeroizing};

/// How many first messages' base keys a device remembers, to refuse one
/// that comes again.
const SEEN: usize = 4096;

/// Whether `sig` is `key`'s Ed25519 signature over `message`: strict, so
/// that no key or signature of a form that reads two ways holds.
fn signed_by(key: &[u8; 32], message: &[u8], sig: &[u8; 64]) -> bool {
    let Ok(key) = VerifyingKey::from_bytes(key) else {
        return false;
    };
    key.verify_strict(message, &Signature::from_bytes(sig))
        .is_ok()
}

/// A device's certificate: the account's key vouches that the device
/// with these two keys is the account's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeviceCert {
    /// The account's key: the Vy-ID identity key (Ed25519). Whose account
    /// it is, the Vy-ID certificate says (`vy_id::verify_cert`).
    pub account: [u8; 32],
    /// The device's Ed25519 key, which signs its prekeys, what it
    /// publishes and its proofs to a relay.
    pub signing: [u8; 32],
    /// The device's X25519 identity key, X3DH's IK.
    pub identity: [u8; 32],
    /// When it was made, in seconds since 1970.
    pub created: u64,
    /// The account key's signature over [`tag::DEVICE`] and the above.
    pub sig: [u8; 64],
}

impl DeviceCert {
    /// Its length in bytes.
    pub const LEN: usize = 1 + 32 + 32 + 32 + 8 + 64;

    fn body(&self) -> Vec<u8> {
        let mut w = W::with_capacity(Self::LEN);
        w.u8(VERSION)
            .put(&self.account)
            .put(&self.signing)
            .put(&self.identity)
            .u64(self.created);
        w.0
    }

    /// Its bytes.
    pub fn to_bytes(&self) -> [u8; Self::LEN] {
        let mut out = [0u8; Self::LEN];
        let body = self.body();
        out[..body.len()].copy_from_slice(&body);
        out[body.len()..].copy_from_slice(&self.sig);
        out
    }

    /// The device's id: the first 16 bytes of SHA-256 of
    /// [`tag::DEVICE_ID`] and its two keys. A relay keeps a device's
    /// queue under it.
    pub fn id(&self) -> [u8; DEVICE_ID] {
        let hash = sha256(&[tag::DEVICE_ID, &self.signing, &self.identity]);
        let mut id = [0u8; DEVICE_ID];
        id.copy_from_slice(&hash[..DEVICE_ID]);
        id
    }

    /// The certificate in `bytes`, when it is of the form and the account
    /// key's signature holds. Whether the account key is the account it
    /// should be is the caller's to check, against the Vy-ID certificate
    /// and what it has pinned.
    pub fn verify(bytes: &[u8]) -> Result<DeviceCert, Error> {
        let mut r = R(bytes);
        let read = (|| {
            let version = r.u8()?;
            let cert = DeviceCert {
                account: r.arr()?,
                signing: r.arr()?,
                identity: r.arr()?,
                created: r.u64()?,
                sig: r.arr()?,
            };
            r.done().then_some((version, cert))
        })();
        let (version, cert) = read.ok_or(Error::Malformed)?;
        if version != VERSION {
            return Err(Error::Version);
        }
        if !signed_by(
            &cert.account,
            &[tag::DEVICE, cert.body().as_slice()].concat(),
            &cert.sig,
        ) {
            return Err(Error::Signature);
        }
        Ok(cert)
    }
}

/// A signed prekey: its id, its key, and the device key's signature over
/// [`tag::PREKEY`], the device's id, the prekey's id and its key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SignedPreKey {
    pub(crate) id: u32,
    pub(crate) public: [u8; 32],
    pub(crate) sig: [u8; 64],
}

impl SignedPreKey {
    fn message(device: &[u8; DEVICE_ID], id: u32, public: &[u8; 32]) -> Vec<u8> {
        let mut w = W::with_capacity(64);
        w.put(tag::PREKEY).put(device).u32(id).put(public);
        w.0
    }

    fn write(&self, w: &mut W) {
        w.u32(self.id).put(&self.public).put(&self.sig);
    }

    fn read(r: &mut R<'_>) -> Option<SignedPreKey> {
        Some(SignedPreKey {
            id: r.u32()?,
            public: r.arr()?,
            sig: r.arr()?,
        })
    }

    fn holds(&self, cert: &DeviceCert) -> bool {
        self.id != 0
            && signed_by(
                &cert.signing,
                &Self::message(&cert.id(), self.id, &self.public),
                &self.sig,
            )
    }
}

/// A one-time prekey a device holds: wiped when it is used.
struct OneTime {
    id: u32,
    pair: KeyPair,
}

/// A peer's bundle as a relay hands it out, verified: its Vy-ID
/// certificate (unread here), its device certificate, its signed prekey
/// and perhaps a one-time prekey.
pub(crate) struct Bundle {
    pub(crate) account_cert: Vec<u8>,
    pub(crate) cert: DeviceCert,
    pub(crate) signed: SignedPreKey,
    pub(crate) one_time: Option<(u32, [u8; 32])>,
}

impl Bundle {
    /// The bundle in `bytes`, when it is of the form and its signatures
    /// hold: the account's over the device, and the device's over the
    /// signed prekey.
    pub(crate) fn verify(bytes: &[u8]) -> Result<Bundle, Error> {
        let mut r = R(bytes);
        let read = (|| {
            let version = r.u8()?;
            let account_cert = r.bytes16()?.to_vec();
            let cert = r.take(DeviceCert::LEN)?;
            let signed = SignedPreKey::read(&mut r)?;
            let one_time = match r.u8()? {
                0 => None,
                1 => Some((r.u32()?, r.arr()?)),
                _ => return None,
            };
            (r.done() && account_cert.len() <= MAX_ACCOUNT_CERT).then_some((
                version,
                account_cert,
                cert,
                signed,
                one_time,
            ))
        })();
        let (version, account_cert, cert, signed, one_time) = read.ok_or(Error::Malformed)?;
        if version != VERSION {
            return Err(Error::Version);
        }
        if one_time.is_some_and(|(id, _)| id == 0) {
            return Err(Error::Malformed);
        }
        let cert = DeviceCert::verify(cert)?;
        if !signed.holds(&cert) {
            return Err(Error::Signature);
        }
        Ok(Bundle {
            account_cert,
            cert,
            signed,
            one_time,
        })
    }
}

/// Whose device a bundle from a relay is, when its signatures hold: its
/// device certificate and its Vy-ID certificate, unread here. The wallet
/// asks this before it decides to write to the device
/// ([`Device::initiate`] checks the same again).
pub fn bundle_peer(bundle: &[u8]) -> Result<(DeviceCert, Vec<u8>), Error> {
    let bundle = Bundle::verify(bundle)?;
    Ok((bundle.cert, bundle.account_cert))
}

/// What a relay keeps of a device after [`verify_publication`]: all of it
/// public.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Published {
    /// The account's Vy-ID certificate, as the device gave it. The relay
    /// checks it with `vy_id::verify_cert` and that its key is
    /// [`DeviceCert::account`].
    pub account_cert: Vec<u8>,
    /// The device's certificate.
    pub cert: DeviceCert,
    signed: SignedPreKey,
    /// The one-time prekeys the relay has not handed out yet.
    pub one_time: Vec<(u32, [u8; 32])>,
}

impl Published {
    /// What a newer publication of the same device says, taken in: its
    /// Vy-ID certificate and signed prekey replace these, and its one-time
    /// prekeys join the ones not handed out yet, at most
    /// [`MAX_ONE_TIME`], the oldest going first. False, and nothing
    /// changed, for a publication of another device.
    pub fn update(&mut self, newer: Published) -> bool {
        if newer.cert != self.cert {
            return false;
        }
        self.account_cert = newer.account_cert;
        self.signed = newer.signed;
        for key in newer.one_time {
            if !self.one_time.iter().any(|(id, _)| *id == key.0) {
                self.one_time.push(key);
            }
        }
        let over = self.one_time.len().saturating_sub(MAX_ONE_TIME);
        self.one_time.drain(..over);
        true
    }

    /// What a relay keeps of the device between runs: all of it public.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = W::with_capacity(512 + 36 * self.one_time.len());
        w.u8(VERSION)
            .bytes16(&self.account_cert)
            .put(&self.cert.to_bytes());
        self.signed.write(&mut w);
        w.u8(u8::try_from(self.one_time.len()).expect("at most MAX_ONE_TIME"));
        for (id, public) in &self.one_time {
            w.u32(*id).put(public);
        }
        w.0
    }

    /// [`Published::to_bytes`] read, with its signatures checked again.
    pub fn from_bytes(bytes: &[u8]) -> Result<Published, Error> {
        let mut r = R(bytes);
        let read = (|| {
            let version = r.u8()?;
            let account_cert = r.bytes16()?.to_vec();
            let cert = r.take(DeviceCert::LEN)?;
            let signed = SignedPreKey::read(&mut r)?;
            let count = usize::from(r.u8()?);
            let mut one_time = Vec::with_capacity(count);
            for _ in 0..count {
                one_time.push((r.u32()?, r.arr()?));
            }
            (r.done() && account_cert.len() <= MAX_ACCOUNT_CERT && count <= MAX_ONE_TIME)
                .then_some((version, account_cert, cert, signed, one_time))
        })();
        let (version, account_cert, cert, signed, one_time) = read.ok_or(Error::Malformed)?;
        if version != VERSION {
            return Err(Error::Version);
        }
        let cert = DeviceCert::verify(cert)?;
        if !signed.holds(&cert) {
            return Err(Error::Signature);
        }
        Ok(Published {
            account_cert,
            cert,
            signed,
            one_time,
        })
    }

    /// The bundle for one who writes to the device: the device's keys and
    /// one of its one-time prekeys, which is then the relay's no longer
    /// (taken at once: two who ask never get the same). With none left
    /// the bundle has none, and X3DH goes without.
    pub fn bundle(&mut self) -> Vec<u8> {
        let one_time = self.one_time.pop();
        let mut w = W::with_capacity(512);
        w.u8(VERSION)
            .bytes16(&self.account_cert)
            .put(&self.cert.to_bytes());
        self.signed.write(&mut w);
        match one_time {
            Some((id, public)) => {
                w.u8(1).u32(id).put(&public);
            }
            None => {
                w.u8(0);
            }
        }
        w.0
    }
}

/// What the device publication in `bytes` says, when its form holds,
/// every signature in it holds, and the device signed it for this relay's
/// `origin` and its `challenge` (fresh, and taken once by the relay).
pub fn verify_publication(
    bytes: &[u8],
    origin: &str,
    challenge: &[u8],
) -> Result<Published, Error> {
    if bytes.len() < 64 {
        return Err(Error::Malformed);
    }
    let (body, sig) = bytes.split_at(bytes.len() - 64);
    let sig: [u8; 64] = sig.try_into().expect("64 bytes");
    let mut r = R(body);
    let read =
        (|| {
            let version = r.u8()?;
            let account_cert = r.bytes16()?.to_vec();
            let cert = r.take(DeviceCert::LEN)?;
            let signed = SignedPreKey::read(&mut r)?;
            let count = usize::from(r.u8()?);
            let mut one_time = Vec::with_capacity(count);
            for _ in 0..count {
                one_time.push((r.u32()?, r.arr()?));
            }
            (r.done() && account_cert.len() <= MAX_ACCOUNT_CERT && count <= MAX_ONE_TIME)
                .then_some((version, account_cert, cert, signed, one_time))
        })();
    let (version, account_cert, cert, signed, one_time) = read.ok_or(Error::Malformed)?;
    if version != VERSION {
        return Err(Error::Version);
    }
    if one_time.iter().any(|(id, _)| *id == 0) {
        return Err(Error::Malformed);
    }
    let cert = DeviceCert::verify(cert)?;
    let message = bound(tag::PUBLISH, origin, challenge, body).ok_or(Error::TooLarge)?;
    if !signed_by(&cert.signing, &message, &sig) || !signed.holds(&cert) {
        return Err(Error::Signature);
    }
    Ok(Published {
        account_cert,
        cert,
        signed,
        one_time,
    })
}

/// Whether `proof` is the device of `cert` answering this relay's
/// `origin` and `challenge` ([`Device::prove`]).
pub fn verify_proof(cert: &DeviceCert, origin: &str, challenge: &[u8], proof: &[u8]) -> bool {
    let mut r = R(proof);
    let (Some(id), Some(sig)) = (r.arr::<DEVICE_ID>(), r.arr::<64>()) else {
        return false;
    };
    r.done()
        && id == cert.id()
        && bound(tag::RELAY, origin, challenge, &id)
            .is_some_and(|m| signed_by(&cert.signing, &m, &sig))
}

/// `message` signed with the device key whose seed is `seed`. The
/// signing key is made for this and dropped after: ed25519-dalek wipes it
/// then (its `zeroize`).
fn sign(seed: &Secret<32>, message: &[u8]) -> [u8; 64] {
    SigningKey::from_bytes(&seed.0).sign(message).to_bytes()
}

/// A new signed prekey with `id` for the device `device` whose key has
/// the seed `seed`.
fn new_signed(
    seed: &Secret<32>,
    device: &[u8; DEVICE_ID],
    id: u32,
) -> Result<(SignedPreKey, KeyPair), Error> {
    let pair = KeyPair::generate()?;
    let public = pair.public();
    let sig = sign(seed, &SignedPreKey::message(device, id, &public));
    Ok((SignedPreKey { id, public, sig }, pair))
}

/// One device's keys, as the wallet holds them. Every secret in it is
/// wiped when it is dropped.
pub struct Device {
    cert: DeviceCert,
    account_cert: Vec<u8>,
    /// The bytes the Vy-ID certificate takes in an envelope's content, at
    /// least its own: the rest is padding, so that a certificate's length
    /// does not say whose it is (granskning 0111, fynd 6). Not kept in the
    /// file: the wallet gives it with the certificate before it seals.
    account_room: usize,
    signing: Secret<32>,
    identity: KeyPair,
    signed: (SignedPreKey, KeyPair),
    previous: Option<(SignedPreKey, KeyPair)>,
    /// Slots that are filled once and emptied in place when a key is
    /// used: the vector never grows past [`MAX_ONE_TIME`], so no copy of a
    /// key is left behind by a reallocation.
    one_time: Vec<Option<OneTime>>,
    next_one_time: u32,
    /// One-time prekeys with an id above this one have not been published.
    published: u32,
    seen: VecDeque<[u8; 32]>,
}

impl ZeroizeOnDrop for Device {}

impl Device {
    /// A new device for the account whose Vy-ID key is `account`, with
    /// `one_time` one-time prekeys (at most [`MAX_ONE_TIME`]). The
    /// account's Vy-ID certificate `account_cert` is carried as it is, for
    /// a relay and for peers to check.
    pub fn new(
        account: &SigningKey,
        account_cert: &[u8],
        now: u64,
        one_time: usize,
    ) -> Result<Device, Error> {
        if account_cert.len() > MAX_ACCOUNT_CERT {
            return Err(Error::TooLarge);
        }
        let signing = random::<32>()?;
        let identity = KeyPair::generate()?;
        let mut cert = DeviceCert {
            account: account.verifying_key().to_bytes(),
            signing: SigningKey::from_bytes(&signing.0)
                .verifying_key()
                .to_bytes(),
            identity: identity.public(),
            created: now,
            sig: [0u8; 64],
        };
        cert.sig = account
            .sign(&[tag::DEVICE, cert.body().as_slice()].concat())
            .to_bytes();
        let signed = new_signed(&signing, &cert.id(), 1)?;
        let mut device = Device {
            cert,
            account_cert: account_cert.to_vec(),
            account_room: account_cert.len(),
            signing,
            identity,
            signed,
            previous: None,
            one_time: Vec::with_capacity(MAX_ONE_TIME),
            next_one_time: 1,
            published: 0,
            seen: VecDeque::new(),
        };
        device.refill(one_time)?;
        Ok(device)
    }

    /// The device's id.
    pub fn id(&self) -> [u8; DEVICE_ID] {
        self.cert.id()
    }

    /// The device's certificate.
    pub fn cert(&self) -> &DeviceCert {
        &self.cert
    }

    fn sign(&self, message: &[u8]) -> [u8; 64] {
        sign(&self.signing, message)
    }

    /// A new signed prekey. The one before is kept, for first messages
    /// already on their way; the one before that is wiped.
    pub fn rotate_signed_prekey(&mut self) -> Result<(), Error> {
        let id = self.signed.0.id.checked_add(1).ok_or(Error::NotReady)?;
        let next = new_signed(&self.signing, &self.id(), id)?;
        self.previous = Some(std::mem::replace(&mut self.signed, next));
        Ok(())
    }

    /// Up to `n` new one-time prekeys, as many as there is room for
    /// below [`MAX_ONE_TIME`]. They are published with the next
    /// [`Device::publication`].
    pub fn refill(&mut self, n: usize) -> Result<(), Error> {
        for _ in 0..n {
            let slot = match self.one_time.iter().position(Option::is_none) {
                Some(i) => i,
                None if self.one_time.len() < MAX_ONE_TIME => {
                    self.one_time.push(None);
                    self.one_time.len() - 1
                }
                None => break,
            };
            let id = self.next_one_time;
            self.next_one_time = id.checked_add(1).ok_or(Error::NotReady)?;
            self.one_time[slot] = Some(OneTime {
                id,
                pair: KeyPair::generate()?,
            });
        }
        Ok(())
    }

    /// What the device publishes to the relay at `origin`, which gave it
    /// `challenge`: the account's Vy-ID certificate, the device's
    /// certificate, its signed prekey and the one-time prekeys it has not
    /// published before, signed by the device for that origin and
    /// challenge. The relay reads it with [`verify_publication`].
    pub fn publication(&mut self, origin: &str, challenge: &[u8]) -> Result<Vec<u8>, Error> {
        self.publication_of(origin, challenge, MAX_ONE_TIME)
    }

    /// [`Device::publication`] with at most `most` one-time prekeys, the
    /// lowest ids not published before; the rest go with a later one. A
    /// relay that takes small bodies takes a few at a time.
    pub fn publication_of(
        &mut self,
        origin: &str,
        challenge: &[u8],
        most: usize,
    ) -> Result<Vec<u8>, Error> {
        let mut fresh: Vec<(u32, [u8; 32])> = self
            .one_time
            .iter()
            .flatten()
            .filter(|k| k.id > self.published)
            .map(|k| (k.id, k.pair.public()))
            .collect();
        fresh.sort_by_key(|(id, _)| *id);
        fresh.truncate(most.min(MAX_ONE_TIME));
        let mut w = W::with_capacity(512 + 36 * fresh.len());
        w.u8(VERSION)
            .bytes16(&self.account_cert)
            .put(&self.cert.to_bytes());
        self.signed.0.write(&mut w);
        w.u8(u8::try_from(fresh.len()).expect("at most MAX_ONE_TIME"));
        for (id, public) in &fresh {
            w.u32(*id).put(public);
        }
        let message = bound(tag::PUBLISH, origin, challenge, &w.0).ok_or(Error::TooLarge)?;
        let sig = self.sign(&message);
        w.put(&sig);
        if let Some((id, _)) = fresh.last() {
            self.published = *id;
        }
        Ok(w.0)
    }

    /// The device's answer to the relay at `origin` that gave it
    /// `challenge`, to fetch or empty its queue: its id and its signature.
    pub fn prove(&self, origin: &str, challenge: &[u8]) -> Result<Vec<u8>, Error> {
        let id = self.id();
        let message = bound(tag::RELAY, origin, challenge, &id).ok_or(Error::TooLarge)?;
        Ok([&id[..], &self.sign(&message)[..]].concat())
    }

    /// A session with the device whose bundle a relay handed out: X3DH as
    /// the one who writes first. The bundle's signatures are checked; who
    /// its account key is, is the caller's to check
    /// ([`Session::peer`], [`Session::peer_account_cert`]).
    pub fn initiate(&self, bundle: &[u8]) -> Result<Session, Error> {
        let bundle = Bundle::verify(bundle)?;
        let base = KeyPair::generate()?;
        let one_time = bundle.one_time.map(|(_, key)| key);
        let shared = x3dh::initiator(
            &self.identity,
            &base,
            &bundle.cert.identity,
            &bundle.signed.public,
            one_time.as_ref(),
        )?;
        let prekey = Prekey {
            identity: self.identity.public(),
            base: base.public(),
            signed: bundle.signed.id,
            one_time: bundle.one_time.map_or(0, |(id, _)| id),
        };
        Session::initiator(
            shared,
            self.id(),
            bundle.cert,
            bundle.account_cert,
            prekey,
            &bundle.signed.public,
        )
    }

    /// `text` of `art` ([`crate::payload`], beslut 23) in an envelope for
    /// the peer of `session`, one of this device's: the session's next
    /// inner message, sealed with this device's certificates inside so
    /// that only the peer's device reads who sent it (sealed sender,
    /// [`crate::sealed`]).
    pub fn seal(&self, session: &mut Session, art: u8, text: &[u8]) -> Result<Vec<u8>, Error> {
        if session.me() != self.id() {
            return Err(Error::WrongSession);
        }
        let payload = payload::write(art, text)?;
        // The keys first: a failure leaves the session's chain as it was.
        let keys = sealed::prepare(&self.identity, session.peer())?;
        let inner = session.seal_inner(&payload)?;
        Ok(sealed::wrap(
            keys,
            &self.cert,
            (&self.account_cert, self.account_room),
            session.peer(),
            &inner,
        ))
    }

    /// The outer layer of `envelope` opened: who sent it, proven, and the
    /// inner message for a session ([`Session::open`]) or, for a first
    /// message that has none yet, for [`Device::accept`]. Nothing changes
    /// here.
    pub fn unseal(&self, envelope: &[u8]) -> Result<Unsealed, Error> {
        sealed::unwrap(&self.identity, &self.id(), envelope)
    }

    /// A session from a first message, and its text: X3DH as the one who
    /// answers, and the Double Ratchet's first step. The message must be
    /// for this device, name a prekey it holds, carry a base key it has
    /// not taken before, and open, and its envelope's sender must be the
    /// identity key it used. Only then is its one-time prekey wiped and its
    /// base key remembered: an envelope that fails changes nothing.
    pub fn accept(&mut self, letter: &Unsealed) -> Result<(Session, Opened), Error> {
        self.accept_checked(letter, |_, _| Ok::<(), Error>(()))?
    }

    /// [`Device::accept`], with one more test before anything changes:
    /// `check` is shown the sender's device certificate and its Vy-ID
    /// certificate, once the message has opened, and when it says no the
    /// device is as it was (its one-time prekey kept, its base key not
    /// taken), so that the same envelope can be accepted later. The outer
    /// error is the envelope's; the inner one is `check`'s.
    #[allow(clippy::type_complexity)]
    pub fn accept_checked<E>(
        &mut self,
        letter: &Unsealed,
        check: impl FnOnce(&DeviceCert, &[u8]) -> Result<(), E>,
    ) -> Result<Result<(Session, Opened), E>, Error> {
        let parsed = envelope::parse(letter.inner())?;
        let prekey = parsed.prekey.ok_or(Error::WrongSession)?;
        if parsed.recipient != self.id() {
            return Err(Error::WrongRecipient);
        }
        if self.seen.contains(&prekey.base) {
            return Err(Error::Replay);
        }
        let signed = [Some(&self.signed), self.previous.as_ref()]
            .into_iter()
            .flatten()
            .find(|(s, _)| s.id == prekey.signed)
            .map(|(_, pair)| pair)
            .ok_or(Error::UnknownPreKey)?;
        let slot = match prekey.one_time {
            0 => None,
            id => Some(
                self.one_time
                    .iter()
                    .position(|k| k.as_ref().is_some_and(|k| k.id == id))
                    .ok_or(Error::UnknownPreKey)?,
            ),
        };
        let one_time = slot
            .and_then(|i| self.one_time[i].as_ref())
            .map(|k| &k.pair);
        let shared = x3dh::responder(
            &self.identity,
            signed,
            one_time,
            &prekey.identity,
            &prekey.base,
        )?;
        let (session, text) = Session::responder(
            shared,
            self.id(),
            signed.clone(),
            &parsed,
            *letter.sender(),
            letter.account_cert(),
        )?;
        if let Err(no) = check(session.peer(), session.peer_account_cert()) {
            return Ok(Err(no));
        }
        if let Some(i) = slot {
            // Dropped where it lies: its secret is wiped in the slot.
            self.one_time[i] = None;
        }
        if self.seen.len() == SEEN {
            self.seen.pop_front();
        }
        self.seen.push_back(prekey.base);
        Ok(Ok((session, text)))
    }

    /// The Vy-ID certificate the device carries, in place of the one it
    /// had: the identity's newest, for the same account key. It goes in
    /// every envelope the device seals from now on, and in what it
    /// publishes. False, and nothing changed, for a certificate this crate
    /// does not carry.
    ///
    /// `room` is the bytes it takes in an envelope's content, padded with
    /// zeros: the length of the longest certificate like it, so that the
    /// length of an envelope does not say whose certificate is in it (a
    /// name is part of one). Less than its own length is its own length.
    pub fn set_account_cert(&mut self, account_cert: &[u8], room: usize) -> bool {
        if account_cert.len() > MAX_ACCOUNT_CERT || room > MAX_ACCOUNT_CERT {
            return false;
        }
        self.account_cert = account_cert.to_vec();
        self.account_room = room.max(account_cert.len());
        true
    }

    /// How many one-time prekeys it holds unused.
    pub fn one_time_left(&self) -> usize {
        self.one_time.iter().flatten().count()
    }

    /// The device as the wallet keeps it in its file. **The bytes hold
    /// every key of the device**: whoever reads them is the device. They
    /// are wiped when they are dropped.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let ones = self.one_time_left();
        let mut w = W::with_capacity(
            4 + DeviceCert::LEN
                + 2
                + self.account_cert.len()
                + 32
                + 32
                + 2 * (1 + 4 + 64 + 32)
                + 8
                + 1
                + ones * 36
                + 2
                + self.seen.len() * 32,
        );
        w.put(tag::DEVICE_FILE)
            .put(&self.cert.to_bytes())
            .bytes16(&self.account_cert)
            .put(&self.signing.0)
            .put(&self.identity.secret().0);
        for signed in [Some(&self.signed), self.previous.as_ref()] {
            match signed {
                Some((spk, pair)) => {
                    w.u8(1).u32(spk.id).put(&spk.sig).put(&pair.secret().0);
                }
                None => {
                    w.u8(0);
                }
            }
        }
        w.u32(self.next_one_time).u32(self.published);
        w.u8(u8::try_from(ones).expect("at most MAX_ONE_TIME"));
        for key in self.one_time.iter().flatten() {
            w.u32(key.id).put(&key.pair.secret().0);
        }
        w.u16(u16::try_from(self.seen.len()).expect("at most SEEN"));
        for base in &self.seen {
            w.put(base);
        }
        Zeroizing::new(w.0)
    }

    /// [`Device::to_bytes`] read. The certificate's signature, the signed
    /// prekeys' signatures and every key's public half are checked against
    /// what the file says.
    pub fn from_bytes(bytes: &[u8]) -> Result<Device, Error> {
        let mut r = R(bytes);
        let read = (|| {
            if r.take(4)? != tag::DEVICE_FILE {
                return None;
            }
            let cert = r.take(DeviceCert::LEN)?;
            let account_cert = r.bytes16()?.to_vec();
            let signing = Secret(r.arr::<32>()?);
            let identity = KeyPair::from_secret(Secret(r.arr::<32>()?));
            let mut signed = Vec::with_capacity(2);
            for _ in 0..2 {
                signed.push(match r.u8()? {
                    0 => None,
                    1 => {
                        let id = r.u32()?;
                        let sig = r.arr()?;
                        let pair = KeyPair::from_secret(Secret(r.arr::<32>()?));
                        let spk = SignedPreKey {
                            id,
                            public: pair.public(),
                            sig,
                        };
                        Some((spk, pair))
                    }
                    _ => return None,
                });
            }
            let next_one_time = r.u32()?;
            let published = r.u32()?;
            let count = usize::from(r.u8()?);
            if count > MAX_ONE_TIME {
                return None;
            }
            let mut one_time = Vec::with_capacity(MAX_ONE_TIME);
            for _ in 0..count {
                let id = r.u32()?;
                let pair = KeyPair::from_secret(Secret(r.arr::<32>()?));
                one_time.push(Some(OneTime { id, pair }));
            }
            let seen_count = usize::from(r.u16()?);
            if seen_count > SEEN {
                return None;
            }
            let mut seen = VecDeque::with_capacity(seen_count);
            for _ in 0..seen_count {
                seen.push_back(r.arr::<32>()?);
            }
            let previous = signed.pop()?;
            let current = signed.pop()??;
            r.done().then_some((
                cert,
                account_cert,
                signing,
                identity,
                current,
                previous,
                next_one_time,
                published,
                one_time,
                seen,
            ))
        })();
        let (
            cert,
            account_cert,
            signing,
            identity,
            signed,
            previous,
            next,
            published,
            one_time,
            seen,
        ) = read.ok_or(Error::Malformed)?;
        let cert = DeviceCert::verify(cert)?;
        let signing_public = SigningKey::from_bytes(&signing.0)
            .verifying_key()
            .to_bytes();
        if cert.signing != signing_public || cert.identity != identity.public() {
            return Err(Error::Signature);
        }
        for (spk, _) in [Some(&signed), previous.as_ref()].into_iter().flatten() {
            if !spk.holds(&cert) {
                return Err(Error::Signature);
            }
        }
        if account_cert.len() > MAX_ACCOUNT_CERT
            || one_time.iter().flatten().any(|k| k.id == 0 || k.id >= next)
        {
            return Err(Error::Malformed);
        }
        Ok(Device {
            cert,
            account_room: account_cert.len(),
            account_cert,
            signing,
            identity,
            signed,
            previous,
            one_time,
            next_one_time: next,
            published,
            seen,
        })
    }

    /// The secret bytes it holds, for the tests that count wiped bytes.
    #[cfg(test)]
    pub(crate) fn secret_len(&self) -> usize {
        let pairs =
            2 + usize::from(self.previous.is_some()) + self.one_time.iter().flatten().count();
        32 + pairs * KeyPair::SECRET_LEN
    }

    /// Its identity key, for the tests that seal an envelope as nobody
    /// should.
    #[cfg(test)]
    pub(crate) fn identity_for_tests(&self) -> &KeyPair {
        &self.identity
    }

    /// The ids of the one-time prekeys it holds.
    #[cfg(test)]
    pub(crate) fn one_time_ids(&self) -> Vec<u32> {
        self.one_time.iter().flatten().map(|k| k.id).collect()
    }
}
