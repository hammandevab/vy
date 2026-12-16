//! The Double Ratchet ("The Double Ratchet Algorithm", Signal), section
//! 3: without header encryption (section 4) and without the post-quantum
//! part revision 4 adds (section 5), with the KDFs section 7.2 recommends
//! (HKDF-SHA-256 for the root chain, HMAC-SHA-256 for the sending and
//! receiving chains) and ChaCha20-Poly1305 for ENCRYPT
//! ([`crate::keys::seal`]).
//!
//! A received message changes the session only when it opens: what it
//! would change is worked out on a copy of the chains and a list of the
//! keys it would skip, and kept only then, as the specification's
//! decryption asks (on an error "changes to the state object are
//! discarded"). A message seen before finds its key used and does not
//! open ([`Error::OldMessage`]): that is the ratchet's defence against a
//! replay. [`MAX_SKIPPED`] is the example limit of section 8.4.

use crate::device::DeviceCert;
use crate::envelope::{self, Intro, Parsed, Prekey, Ratchet};
use crate::keys::{kdf_ck, kdf_rk, open, seal, KeyPair, Secret, AEAD_TAG};
use crate::wire::{R, W};
use crate::x3dh::Shared;
use crate::{
    tag, Error, DEVICE_ID, MAX_ACCOUNT_CERT, MAX_PLAINTEXT, MAX_SKIP, MAX_SKIPPED, SESSION_ID,
};
use zeroize::{ZeroizeOnDrop, Zeroizing};

/// The ratchet's keys and counters (the state of section 3, without the
/// skipped keys).
#[derive(Clone)]
struct Chains {
    /// DHs, our ratchet key pair.
    dhs: KeyPair,
    /// DHr, the peer's ratchet key; none until the first message comes.
    dhr: Option<[u8; 32]>,
    /// RK, the root key.
    rk: Secret<32>,
    /// CKs, the sending chain's key.
    cks: Option<Secret<32>>,
    /// CKr, the receiving chain's key.
    ckr: Option<Secret<32>>,
    /// Ns, Nr and PN.
    ns: u32,
    nr: u32,
    pn: u32,
}

/// A skipped message's key, under the ratchet key and number of the
/// message it opens.
struct Skipped {
    dh: [u8; 32],
    n: u32,
    mk: Secret<32>,
}

/// Skipped message keys (MKSKIPPED): at most [`MAX_SKIPPED`], in a ring
/// of slots made once, so that no key is moved by a reallocation and a
/// used key is wiped where it lies. When the ring is full a new key takes
/// the place of the oldest.
struct Store {
    slots: Vec<Option<Skipped>>,
    next: usize,
}

impl Store {
    fn new() -> Store {
        Store {
            slots: Vec::new(),
            next: 0,
        }
    }

    fn find(&self, dh: &[u8; 32], n: u32) -> Option<usize> {
        self.slots
            .iter()
            .position(|s| s.as_ref().is_some_and(|s| s.n == n && &s.dh == dh))
    }

    /// The key in slot `i`, copied out, and the slot wiped in place.
    fn take(&mut self, i: usize) -> Option<Secret<32>> {
        let mk = Secret(self.slots[i].as_ref()?.mk.0);
        // The assignment drops the old value where it lies: its key is
        // wiped there.
        self.slots[i] = None;
        Some(mk)
    }

    /// A copy of `key` in the store.
    fn keep(&mut self, key: &Skipped) {
        let copy = Skipped {
            dh: key.dh,
            n: key.n,
            mk: Secret(key.mk.0),
        };
        if self.slots.capacity() == 0 {
            self.slots.reserve_exact(MAX_SKIPPED);
        }
        if self.slots.len() < MAX_SKIPPED {
            self.slots.push(Some(copy));
        } else {
            self.slots[self.next] = Some(copy);
            self.next = (self.next + 1) % MAX_SKIPPED;
        }
    }

    fn len(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// The keys from the oldest to the newest.
    fn in_order(&self) -> impl Iterator<Item = &Skipped> {
        let (newer, older) = self.slots.split_at(self.next);
        older.iter().chain(newer).flatten()
    }
}

/// What opening a message would change, kept only if it opens.
struct Step {
    /// The new chains, or none when a skipped key opened the message.
    chains: Option<Box<Chains>>,
    /// Keys skipped on the way.
    skipped: Vec<Skipped>,
    /// The slot of the skipped key that opened it.
    used: Option<usize>,
}

/// How many keys opening a message under `ratchet` skips, from `c`; an
/// error when one of the two gaps is wider than [`MAX_SKIP`].
fn gaps(c: &Chains, ratchet: &Ratchet) -> Result<usize, Error> {
    let wide = |nr: u32, until: u32| u64::from(nr) + u64::from(MAX_SKIP) < u64::from(until);
    if c.dhr == Some(ratchet.key) {
        if wide(c.nr, ratchet.n) {
            return Err(Error::TooManySkipped);
        }
        return Ok(ratchet.n.saturating_sub(c.nr) as usize);
    }
    if wide(c.nr, ratchet.pn) || wide(0, ratchet.n) {
        return Err(Error::TooManySkipped);
    }
    let old = if c.ckr.is_some() {
        ratchet.pn.saturating_sub(c.nr) as usize
    } else {
        0
    };
    Ok(old + ratchet.n as usize)
}

/// SkipMessageKeys: the receiving chain's keys up to `until`, into `out`.
fn skip(c: &mut Chains, until: u32, out: &mut Vec<Skipped>) {
    let (Some(dh), Some(ck)) = (c.dhr, c.ckr.as_mut()) else {
        return;
    };
    while c.nr < until {
        let (mk, next) = kdf_ck(ck);
        *ck = next;
        out.push(Skipped { dh, n: c.nr, mk });
        c.nr += 1;
    }
}

/// DHRatchet: a new receiving chain from the peer's new ratchet key
/// `their`, a new key pair of ours, and a new sending chain.
fn dh_ratchet(c: &mut Chains, their: &[u8; 32]) -> Result<(), Error> {
    c.pn = c.ns;
    c.ns = 0;
    c.nr = 0;
    c.dhr = Some(*their);
    let (rk, ckr) = kdf_rk(&c.rk, &c.dhs.dh(their)?);
    c.rk = rk;
    c.ckr = Some(ckr);
    c.dhs = KeyPair::generate()?;
    let (rk, cks) = kdf_rk(&c.rk, &c.dhs.dh(their)?);
    c.rk = rk;
    c.cks = Some(cks);
    Ok(())
}

/// RatchetDecrypt on a copy: what the message `p` opens to under `ad`,
/// and what opening it changes.
fn decrypt(
    chains: &Chains,
    store: &Store,
    ad: &[u8],
    p: &Parsed<'_>,
) -> Result<(Step, Zeroizing<Vec<u8>>), Error> {
    let aad = [ad, p.header].concat();
    if let Some(i) = store.find(&p.ratchet.key, p.ratchet.n) {
        let mk = store.slots[i].as_ref().map(|s| &s.mk).expect("found");
        let text = open(mk, &aad, p.sealed)?;
        let step = Step {
            chains: None,
            skipped: Vec::new(),
            used: Some(i),
        };
        return Ok((step, text));
    }
    if chains.dhr == Some(p.ratchet.key) && p.ratchet.n < chains.nr {
        return Err(Error::OldMessage);
    }
    // Room for every key it skips before the first: a vector that grew
    // would leave copies of keys behind in the memory it let go of.
    let mut skipped = Vec::with_capacity(gaps(chains, &p.ratchet)?);
    let mut c = Box::new(chains.clone());
    if c.dhr != Some(p.ratchet.key) {
        skip(&mut c, p.ratchet.pn, &mut skipped);
        dh_ratchet(&mut c, &p.ratchet.key)?;
    }
    skip(&mut c, p.ratchet.n, &mut skipped);
    // No receiving chain: the one who wrote first, before any answer, got
    // a message under the peer's signed prekey, the ratchet key it began
    // with. Nobody sends that; it does not open (and does not panic).
    let ck = c.ckr.as_mut().ok_or(Error::Decrypt)?;
    let (mk, next) = kdf_ck(ck);
    *ck = next;
    c.nr = c.nr.checked_add(1).ok_or(Error::TooManySkipped)?;
    let text = open(&mk, &aad, p.sealed)?;
    let step = Step {
        chains: Some(c),
        skipped,
        used: None,
    };
    Ok((step, text))
}

/// A session with one device of a peer: the Double Ratchet's state, and
/// what X3DH said about the peer. Every secret in it is wiped when it is
/// dropped.
pub struct Session {
    id: [u8; SESSION_ID],
    /// This device's id: what every envelope in the session is for.
    me: [u8; DEVICE_ID],
    ad: Vec<u8>,
    peer: DeviceCert,
    peer_account_cert: Vec<u8>,
    /// The one who wrote first: X3DH's part and this device's
    /// introduction, sent with every message until the peer answers.
    pending: Option<(Prekey, [u8; DeviceCert::LEN], Vec<u8>)>,
    /// The one who answered: the base key the peer's first messages carry.
    base: Option<[u8; 32]>,
    /// Boxed, so that a new state takes the old one's place by a pointer
    /// and the old one is wiped where it lay.
    chains: Box<Chains>,
    skipped: Store,
}

impl ZeroizeOnDrop for Session {}

impl Session {
    /// The session of the one who writes first, after X3DH (RatchetInitAlice).
    pub(crate) fn initiator(
        shared: Shared,
        me: [u8; DEVICE_ID],
        intro: ([u8; DeviceCert::LEN], Vec<u8>),
        peer: DeviceCert,
        peer_account_cert: Vec<u8>,
        prekey: Prekey,
        their_signed: &[u8; 32],
    ) -> Result<Session, Error> {
        let dhs = KeyPair::generate()?;
        let (rk, cks) = kdf_rk(&shared.sk, &dhs.dh(their_signed)?);
        Ok(Session {
            id: shared.id,
            me,
            ad: shared.ad,
            peer,
            peer_account_cert,
            pending: Some((prekey, intro.0, intro.1)),
            base: None,
            chains: Box::new(Chains {
                dhs,
                dhr: Some(*their_signed),
                rk,
                cks: Some(cks),
                ckr: None,
                ns: 0,
                nr: 0,
                pn: 0,
            }),
            skipped: Store::new(),
        })
    }

    /// The session of the one who answers, after X3DH (RatchetInitBob),
    /// and the first message `p` opened in it: it must introduce the
    /// device whose identity key X3DH used.
    pub(crate) fn responder(
        shared: Shared,
        me: [u8; DEVICE_ID],
        signed: KeyPair,
        p: &Parsed<'_>,
    ) -> Result<(Session, Zeroizing<Vec<u8>>), Error> {
        let prekey = p.prekey.ok_or(Error::WrongSession)?;
        let chains = Chains {
            dhs: signed,
            dhr: None,
            rk: Secret(shared.sk.0),
            cks: None,
            ckr: None,
            ns: 0,
            nr: 0,
            pn: 0,
        };
        let store = Store::new();
        let (step, padded) = decrypt(&chains, &store, &shared.ad, p)?;
        let (intro, text) = envelope::unpad(true, &padded)?;
        let intro = intro.ok_or(Error::Malformed)?;
        let peer = DeviceCert::verify(intro.cert)?;
        if peer.identity != prekey.identity {
            // The certificate is for another identity key than the one
            // X3DH used: nobody vouches for the key that wrote.
            return Err(Error::Signature);
        }
        let mut session = Session {
            id: shared.id,
            me,
            ad: shared.ad.clone(),
            peer,
            peer_account_cert: intro.account_cert.to_vec(),
            pending: None,
            base: Some(prekey.base),
            chains: Box::new(chains),
            skipped: store,
        };
        let text = Zeroizing::new(text.to_vec());
        session.keep(step);
        Ok((session, text))
    }

    /// The session's id, which every later envelope in it carries.
    pub fn id(&self) -> [u8; SESSION_ID] {
        self.id
    }

    /// The peer's device: its certificate, signed by its account's key.
    /// Whether that key is the account it should be is the caller's to
    /// check, against the Vy-ID certificate and what it has pinned.
    pub fn peer(&self) -> &DeviceCert {
        &self.peer
    }

    /// The peer's Vy-ID certificate, as its bundle or its first message
    /// carried it: unread here (`vy_id::verify_cert` reads it).
    pub fn peer_account_cert(&self) -> &[u8] {
        &self.peer_account_cert
    }

    /// The peer has answered: no message sent from now on carries X3DH's
    /// part. True from the start for the one who answers.
    pub fn answered(&self) -> bool {
        self.pending.is_none()
    }

    /// RatchetEncrypt: `text` sealed in an envelope for the peer's device.
    pub fn seal(&mut self, text: &[u8]) -> Result<Vec<u8>, Error> {
        if text.len() > MAX_PLAINTEXT {
            return Err(Error::TooLarge);
        }
        let c = &mut *self.chains;
        let ns = c.ns.checked_add(1).ok_or(Error::NotReady)?;
        let (mk, next) = kdf_ck(c.cks.as_ref().ok_or(Error::NotReady)?);
        let intro = self
            .pending
            .as_ref()
            .map(|(_, cert, account_cert)| Intro { cert, account_cert });
        let mut body = envelope::pad(intro.as_ref(), text);
        let ratchet = Ratchet {
            key: c.dhs.public(),
            pn: c.pn,
            n: c.ns,
        };
        let mut out = envelope::header(
            &self.peer.id(),
            self.pending.as_ref().map(|(p, _, _)| p),
            &self.id,
            &ratchet,
            body.len() + AEAD_TAG,
        );
        seal(&mk, &[self.ad.as_slice(), &out[..]].concat(), &mut body);
        c.cks = Some(next);
        c.ns = ns;
        out.extend_from_slice(&body);
        Ok(out)
    }

    /// RatchetDecrypt: the text of an envelope from the peer. It must be
    /// for this device and this session: a later message with the
    /// session's id, or one of the peer's first messages with the base key
    /// and the introduction this session began with.
    pub fn open(&mut self, envelope: &[u8]) -> Result<Zeroizing<Vec<u8>>, Error> {
        self.open_checked(envelope, |_, _| Ok::<(), Error>(()))?
    }

    /// [`Session::open`], with one more test before anything changes:
    /// `check` is shown the peer's device certificate and the Vy-ID
    /// certificate the message stands on, once it has opened: a first
    /// message's own, or the one the session has. When it says no the
    /// session is as it was. A first message whose Vy-ID certificate is
    /// newer than the session's (the peer's was renewed) leaves the newer
    /// one in the session. The outer error is the envelope's; the inner one
    /// is `check`'s.
    pub fn open_checked<E>(
        &mut self,
        envelope: &[u8],
        check: impl FnOnce(&DeviceCert, &[u8]) -> Result<(), E>,
    ) -> Result<Result<Zeroizing<Vec<u8>>, E>, Error> {
        let p = envelope::parse(envelope)?;
        if p.recipient != self.me {
            return Err(Error::WrongRecipient);
        }
        match (p.prekey, p.session) {
            (Some(prekey), _) => {
                if self.base != Some(prekey.base) || prekey.identity != self.peer.identity {
                    return Err(Error::WrongSession);
                }
            }
            (None, Some(session)) if session == self.id => {}
            _ => return Err(Error::WrongSession),
        }
        let (step, padded) = decrypt(&self.chains, &self.skipped, &self.ad, &p)?;
        let (intro, text) = envelope::unpad(p.prekey.is_some(), &padded)?;
        let account_cert = match &intro {
            Some(intro) => {
                if intro.cert != self.peer.to_bytes()
                    || intro.account_cert.len() > crate::MAX_ACCOUNT_CERT
                {
                    return Err(Error::Malformed);
                }
                intro.account_cert
            }
            None => &self.peer_account_cert,
        };
        if let Err(no) = check(&self.peer, account_cert) {
            return Ok(Err(no));
        }
        if let Some(intro) = intro {
            self.peer_account_cert = intro.account_cert.to_vec();
        }
        let text = Zeroizing::new(text.to_vec());
        self.keep(step);
        // A message from the peer: it has the session.
        self.pending = None;
        Ok(Ok(text))
    }

    /// The Vy-ID certificate this device introduces itself with in the
    /// first messages it still sends: the identity's newest, so that a
    /// peer that refused one that had run out takes the next. False, and
    /// nothing changed, for one longer than this crate carries; nothing
    /// to change once the peer has answered.
    pub fn set_intro_account_cert(&mut self, account_cert: &[u8]) -> bool {
        if account_cert.len() > crate::MAX_ACCOUNT_CERT {
            return false;
        }
        if let Some((_, _, cert)) = self.pending.as_mut() {
            *cert = account_cert.to_vec();
        }
        true
    }

    /// The base key of the peer's first messages, for the one who
    /// answered: what [`crate::Lookup::BaseKey`] finds the session by.
    pub fn base_key(&self) -> Option<[u8; 32]> {
        self.base
    }

    /// The peer's device: the id of the device certificate it began with.
    pub fn peer_device(&self) -> [u8; DEVICE_ID] {
        self.peer.id()
    }

    /// The session as the wallet keeps it in its file. **The bytes hold
    /// the session's keys**: whoever reads them can read what comes in it
    /// from now on. They are wiped when they are dropped.
    pub fn to_bytes(&self) -> Zeroizing<Vec<u8>> {
        let c = &self.chains;
        let pending = self
            .pending
            .as_ref()
            .map_or(0, |(_, _, a)| 72 + DeviceCert::LEN + 2 + a.len());
        let mut w = W::with_capacity(
            4 + 2 * 16
                + 2
                + self.ad.len()
                + DeviceCert::LEN
                + 2
                + self.peer_account_cert.len()
                + 1
                + pending
                + 33
                + 32
                + 33
                + 32
                + 33
                + 33
                + 12
                + 2
                + self.skipped.len() * 68,
        );
        w.put(tag::SESSION_FILE)
            .put(&self.id)
            .put(&self.me)
            .bytes16(&self.ad)
            .put(&self.peer.to_bytes())
            .bytes16(&self.peer_account_cert);
        match &self.pending {
            Some((p, cert, account_cert)) => {
                w.u8(1)
                    .put(&p.identity)
                    .put(&p.base)
                    .u32(p.signed)
                    .u32(p.one_time)
                    .put(cert)
                    .bytes16(account_cert);
            }
            None => {
                w.u8(0);
            }
        }
        let maybe = |w: &mut W, v: Option<&[u8; 32]>| match v {
            Some(v) => {
                w.u8(1).put(v);
            }
            None => {
                w.u8(0);
            }
        };
        maybe(&mut w, self.base.as_ref());
        w.put(&c.dhs.secret().0);
        maybe(&mut w, c.dhr.as_ref());
        w.put(&c.rk.0);
        maybe(&mut w, c.cks.as_ref().map(|k| &k.0));
        maybe(&mut w, c.ckr.as_ref().map(|k| &k.0));
        w.u32(c.ns).u32(c.nr).u32(c.pn);
        w.u16(u16::try_from(self.skipped.len()).expect("at most MAX_SKIPPED"));
        for key in self.skipped.in_order() {
            w.put(&key.dh).u32(key.n).put(&key.mk.0);
        }
        Zeroizing::new(w.0)
    }

    /// [`Session::to_bytes`] read. The peer's certificate is checked.
    pub fn from_bytes(bytes: &[u8]) -> Result<Session, Error> {
        let mut r = R(bytes);
        let read = (|| {
            if r.take(4)? != tag::SESSION_FILE {
                return None;
            }
            let id = r.arr()?;
            let me = r.arr()?;
            let ad = r.bytes16()?.to_vec();
            let peer = r.take(DeviceCert::LEN)?;
            let peer_account_cert = r.bytes16()?.to_vec();
            let pending = match r.u8()? {
                0 => None,
                1 => {
                    let prekey = Prekey {
                        identity: r.arr()?,
                        base: r.arr()?,
                        signed: r.u32()?,
                        one_time: r.u32()?,
                    };
                    let cert: [u8; DeviceCert::LEN] = r.arr()?;
                    let account_cert = r.bytes16()?.to_vec();
                    Some((prekey, cert, account_cert))
                }
                _ => return None,
            };
            let maybe = |r: &mut R<'_>| -> Option<Option<[u8; 32]>> {
                match r.u8()? {
                    0 => Some(None),
                    1 => Some(Some(r.arr()?)),
                    _ => None,
                }
            };
            let base = maybe(&mut r)?;
            let dhs = KeyPair::from_secret(Secret(r.arr::<32>()?));
            let dhr = maybe(&mut r)?;
            let rk = Secret(r.arr::<32>()?);
            let cks = maybe(&mut r)?.map(Secret);
            let ckr = maybe(&mut r)?.map(Secret);
            let (ns, nr, pn) = (r.u32()?, r.u32()?, r.u32()?);
            let count = usize::from(r.u16()?);
            if count > MAX_SKIPPED {
                return None;
            }
            let mut skipped = Store::new();
            for _ in 0..count {
                let key = Skipped {
                    dh: r.arr()?,
                    n: r.u32()?,
                    mk: Secret(r.arr::<32>()?),
                };
                skipped.keep(&key);
            }
            let chains = Box::new(Chains {
                dhs,
                dhr,
                rk,
                cks,
                ckr,
                ns,
                nr,
                pn,
            });
            r.done().then_some((
                id,
                me,
                ad,
                peer,
                peer_account_cert,
                pending,
                base,
                chains,
                skipped,
            ))
        })();
        let (id, me, ad, peer, peer_account_cert, pending, base, chains, skipped) =
            read.ok_or(Error::Malformed)?;
        let peer = DeviceCert::verify(peer)?;
        if peer_account_cert.len() > MAX_ACCOUNT_CERT
            || pending
                .as_ref()
                .is_some_and(|(_, _, a)| a.len() > MAX_ACCOUNT_CERT)
        {
            return Err(Error::Malformed);
        }
        Ok(Session {
            id,
            me,
            ad,
            peer,
            peer_account_cert,
            pending,
            base,
            chains,
            skipped,
        })
    }

    /// What a message that opened changes.
    fn keep(&mut self, step: Step) {
        if let Some(i) = step.used {
            drop(self.skipped.take(i));
        }
        if let Some(chains) = step.chains {
            // The old state is dropped, and wiped, where it lay.
            self.chains = chains;
        }
        for key in &step.skipped {
            self.skipped.keep(key);
        }
        // `step` is dropped here: the keys it skipped are wiped in its
        // vector, of which the store kept copies.
    }

    /// The skipped keys it keeps.
    pub fn skipped_len(&self) -> usize {
        self.skipped.len()
    }

    /// The secret bytes it holds, for the tests that count wiped bytes.
    #[cfg(test)]
    pub(crate) fn secret_len(&self) -> usize {
        let c = &self.chains;
        KeyPair::SECRET_LEN
            + 32
            + 32 * usize::from(c.cks.is_some())
            + 32 * usize::from(c.ckr.is_some())
            + 32 * self.skipped.len()
    }
}
