//! Secrets and the primitives over them, each a call into ring or
//! curve25519-dalek: X25519, HKDF-SHA-256, HMAC-SHA-256 and
//! ChaCha20-Poly1305. Nothing cryptographic is made here.

use crate::{tag, Error};
use curve25519_dalek::montgomery::MontgomeryPoint;
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use ring::{hkdf, hmac};
use subtle::ConstantTimeEq;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// The length of a ChaCha20-Poly1305 tag.
pub(crate) const AEAD_TAG: usize = 16;

/// Bytes that are wiped where they lie when they are let go of.
#[derive(Clone)]
pub(crate) struct Secret<const N: usize>(pub(crate) [u8; N]);

impl<const N: usize> Drop for Secret<N> {
    fn drop(&mut self) {
        self.0.zeroize();
        #[cfg(test)]
        wiped::count(&self.0);
    }
}

impl<const N: usize> ZeroizeOnDrop for Secret<N> {}

impl<const N: usize> std::fmt::Debug for Secret<N> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the bytes.
        write!(f, "Secret<{N}>")
    }
}

/// A count, for the tests, of the secret bytes wiped in this thread: a
/// test drops a session and sees that every byte of it was wiped.
#[cfg(test)]
pub(crate) mod wiped {
    use std::cell::Cell;

    thread_local!(static BYTES: Cell<usize> = const { Cell::new(0) });

    /// `bytes` were just wiped: they are zero, and they are counted.
    pub(crate) fn count(bytes: &[u8]) {
        assert!(bytes.iter().all(|b| *b == 0), "a secret was not wiped");
        BYTES.with(|c| c.set(c.get() + bytes.len()));
    }

    /// The secret bytes wiped in this thread so far.
    pub(crate) fn total() -> usize {
        BYTES.with(Cell::get)
    }
}

/// `N` bytes from the operating system's randomness, or, inside
/// [`seeded`], from that run's seed.
pub(crate) fn random<const N: usize>() -> Result<Secret<N>, Error> {
    let mut out = Secret([0u8; N]);
    let seeded = SEEDED.with(|s| s.borrow_mut().as_mut().map(|drbg| drbg.fill(&mut out.0)));
    if seeded.is_none() {
        getrandom::getrandom(&mut out.0).map_err(|_| Error::Random)?;
    }
    Ok(out)
}

/// A deterministic generator for a host without a user: HMAC-SHA-256
/// keyed by the seed, over a counter. Only [`seeded`] makes one.
struct Drbg {
    key: hmac::Key,
    counter: u64,
}

impl Drbg {
    fn fill(&mut self, out: &mut [u8]) {
        for chunk in out.chunks_mut(32) {
            let block = hmac::sign(&self.key, &self.counter.to_le_bytes());
            chunk.copy_from_slice(&block.as_ref()[..chunk.len()]);
            self.counter += 1;
        }
    }
}

thread_local!(static SEEDED: std::cell::RefCell<Option<Drbg>> = const { std::cell::RefCell::new(None) });

/// `f`, with every key and nonce this crate makes on this thread taken
/// from `seed` instead of the operating system: the same seed and the
/// same calls give the same keys and the same envelopes, byte for byte.
///
/// **Never for a real user.** This is for a host without one, the
/// conformance suite and headless rendering (SPEC-J.2.10), whose keys
/// are in the case and protect nothing. A client with a user never calls
/// it. The generator is dropped when `f` returns, also by a panic.
pub fn seeded<R>(seed: &[u8; 32], f: impl FnOnce() -> R) -> R {
    struct Unset;
    impl Drop for Unset {
        fn drop(&mut self) {
            SEEDED.with(|s| *s.borrow_mut() = None);
        }
    }
    SEEDED.with(|s| {
        *s.borrow_mut() = Some(Drbg {
            key: hmac::Key::new(hmac::HMAC_SHA256, &[tag::SEEDED, &seed[..]].concat()),
            counter: 0,
        })
    });
    let _unset = Unset;
    f()
}

/// An X25519 key pair (RFC 7748). The secret is kept as 32 random bytes
/// and clamped where it is used.
#[derive(Clone)]
pub(crate) struct KeyPair {
    secret: Secret<32>,
    public: [u8; 32],
}

impl ZeroizeOnDrop for KeyPair {}

impl KeyPair {
    /// A new key pair from the operating system's randomness.
    pub(crate) fn generate() -> Result<KeyPair, Error> {
        Ok(KeyPair::from_secret(random::<32>()?))
    }

    /// The key pair of `secret`.
    pub(crate) fn from_secret(secret: Secret<32>) -> KeyPair {
        let public = MontgomeryPoint::mul_base_clamped(secret.0).to_bytes();
        KeyPair { secret, public }
    }

    /// The public key.
    pub(crate) fn public(&self) -> [u8; 32] {
        self.public
    }

    /// The secret, for a file the wallet keeps ([`crate::Device::to_bytes`]).
    pub(crate) fn secret(&self) -> &Secret<32> {
        &self.secret
    }

    /// X25519 of this secret and `their` public key. A result of zeros,
    /// which a point of low order gives whatever the secret, is refused
    /// (RFC 7748, section 6.1), compared in constant time.
    pub(crate) fn dh(&self, their: &[u8; 32]) -> Result<Secret<32>, Error> {
        let shared = Secret(
            MontgomeryPoint(*their)
                .mul_clamped(self.secret.0)
                .to_bytes(),
        );
        if bool::from(shared.0.ct_eq(&[0u8; 32])) {
            return Err(Error::BadKey);
        }
        Ok(shared)
    }

    /// The secret bytes it holds, for the tests that count wiped bytes.
    #[cfg(test)]
    pub(crate) const SECRET_LEN: usize = 32;
}

/// HKDF's output length as ring asks for it.
struct Len(usize);

impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

/// HKDF-SHA-256 (RFC 5869): `N` bytes from `ikm` with `salt` and `info`.
pub(crate) fn hkdf<const N: usize>(salt: &[u8], ikm: &[u8], info: &[u8]) -> Secret<N> {
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(ikm);
    let mut out = Secret([0u8; N]);
    prk.expand(&[info], Len(N))
        .and_then(|okm| okm.fill(&mut out.0))
        .expect("HKDF-SHA-256 gives up to 8160 bytes");
    out
}

/// KDF_RK of the Double Ratchet, as its section 7.2 recommends: HKDF with the root key
/// as the salt and the DH output as the input, 64 bytes, the first 32 the
/// new root key and the last 32 a chain key.
pub(crate) fn kdf_rk(rk: &Secret<32>, dh_out: &Secret<32>) -> (Secret<32>, Secret<32>) {
    let both: Secret<64> = hkdf(&rk.0, &dh_out.0, tag::RATCHET);
    let mut root = Secret([0u8; 32]);
    let mut chain = Secret([0u8; 32]);
    root.0.copy_from_slice(&both.0[..32]);
    chain.0.copy_from_slice(&both.0[32..]);
    (root, chain)
}

/// KDF_CK of the Double Ratchet, as its section 7.2 recommends: HMAC-SHA-256 keyed by
/// the chain key, of the byte 0x01 for the message key and of 0x02 for the
/// next chain key.
pub(crate) fn kdf_ck(ck: &Secret<32>) -> (Secret<32>, Secret<32>) {
    let key = hmac::Key::new(hmac::HMAC_SHA256, &ck.0);
    let mut mk = Secret([0u8; 32]);
    let mut next = Secret([0u8; 32]);
    mk.0.copy_from_slice(hmac::sign(&key, &[0x01]).as_ref());
    next.0.copy_from_slice(hmac::sign(&key, &[0x02]).as_ref());
    (mk, next)
}

/// The cipher of a message key: a ChaCha20-Poly1305 key and nonce, 44
/// bytes of HKDF from the message key. A message key is used for one
/// message only, so a nonce derived with the key is never used twice
/// with it: the Double Ratchet's section 3.1 allows a nonce "derived from
/// mk alongside an independent AEAD encryption key".
fn cipher(mk: &Secret<32>) -> (LessSafeKey, Nonce) {
    let okm: Secret<44> = hkdf(&[0u8; 32], &mk.0, tag::MESSAGE);
    let key =
        LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &okm.0[..32]).expect("a 32-byte key"));
    let mut nonce = [0u8; 12];
    nonce.copy_from_slice(&okm.0[32..]);
    (key, Nonce::assume_unique_for_key(nonce))
}

/// `text` sealed in place with the message key `mk`, `aad` authenticated
/// with it; the tag is appended.
pub(crate) fn seal(mk: &Secret<32>, aad: &[u8], text: &mut Vec<u8>) {
    let (key, nonce) = cipher(mk);
    key.seal_in_place_append_tag(nonce, Aad::from(aad), text)
        .expect("a message under 4 GiB is sealed");
}

/// What `sealed` (a text and its tag) opens to under `mk` with `aad`.
pub(crate) fn open(
    mk: &Secret<32>,
    aad: &[u8],
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, Error> {
    let (key, nonce) = cipher(mk);
    let mut text = Zeroizing::new(sealed.to_vec());
    let len = key
        .open_in_place(nonce, Aad::from(aad), &mut text)
        .map_err(|_| Error::Decrypt)?
        .len();
    text.truncate(len);
    Ok(text)
}

/// SHA-256 of the parts in a row.
pub(crate) fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut ctx = ring::digest::Context::new(&ring::digest::SHA256);
    for part in parts {
        ctx.update(part);
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(ctx.finish().as_ref());
    out
}
