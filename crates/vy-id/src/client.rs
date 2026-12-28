//! What a client does with an account: make one, open one from another
//! computer, and speak as it (docs/identitet/README.md).
//!
//! A password never leaves this file. Argon2id turns it, with the
//! account's salt, into 64 bytes: the first 32 are the seed of a key that
//! signs logins, whose public half the service keeps; the last 32 seal
//! the identity key (ChaCha20-Poly1305), and that seal is what the
//! service stores. So the service can tell a right password from a wrong
//! one without being told it, and what it stores opens for nobody else.
//!
//! How the service is reached is the caller's ([`Transport`]): this file
//! opens no connection.

use crate::service::{NONCE, SEALED};
use crate::wire::{R, W};
use crate::{
    assertion, name_ok, parse_key_file, tag, verify_cert, Cert, Kdf, Uid, PASSWORD_MIN, VERSION,
};
use argon2::{Algorithm, Argon2, Params, Version};
use ed25519_dalek::{Signer, SigningKey};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305};
use zeroize::Zeroize;

/// How a service is reached.
pub trait Transport {
    /// `POST` `body` to the service's `/_vy/id/<verb>`: the status and
    /// the body of the answer, or why none came.
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String>;
    /// The text of the service's `/.well-known/vy-id`.
    fn key_file(&mut self) -> Result<String, String>;
}

/// Why a client could not do what was asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The name is not one an account may have ([`name_ok`]).
    Name,
    /// The password is shorter than [`PASSWORD_MIN`] characters, or is
    /// the name.
    Password,
    /// The name is taken.
    Taken,
    /// The code after the name is none, or holds no more.
    Code,
    /// The name or the password is wrong.
    Wrong,
    /// Too many tries: wait.
    Wait,
    /// The service could not be reached: why.
    Network(String),
    /// The service refused: the status and what it said.
    Refused(u16, String),
    /// The service answered something that does not hold: what.
    Service(&'static str),
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failure::Name => f.write_str("the name is not allowed"),
            Failure::Password => f.write_str("the password is too short"),
            Failure::Taken => f.write_str("the name is taken"),
            Failure::Code => f.write_str("the code does not hold"),
            Failure::Wrong => f.write_str("the name or the password is wrong"),
            Failure::Wait => f.write_str("too many tries: wait"),
            Failure::Network(why) => write!(f, "the service could not be reached: {why}"),
            Failure::Refused(status, why) => write!(f, "the service refused ({status}): {why}"),
            Failure::Service(what) => write!(f, "the service's answer does not hold: {what}"),
        }
    }
}

impl std::error::Error for Failure {}

/// Bytes that are wiped when they are let go of.
struct Secret<const N: usize>([u8; N]);

impl<const N: usize> Drop for Secret<N> {
    fn drop(&mut self) {
        // A wipe the compiler may not take for a write nobody reads.
        self.0.zeroize();
    }
}

/// What a password gives: the seed of the key that signs logins, and the
/// key that seals the identity key.
struct Keys {
    auth: Secret<32>,
    seal: Secret<32>,
}

/// The keys of `password` for an account with `salt` and `kdf`.
fn derive(password: &str, salt: &[u8; 16], kdf: Kdf) -> Result<Keys, Failure> {
    let params = Params::new(kdf.m_kib, kdf.t, kdf.p, Some(64))
        .map_err(|_| Failure::Service("how the password becomes a key"))?;
    let mut out = Secret([0u8; 64]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut out.0)
        .map_err(|_| Failure::Service("how the password becomes a key"))?;
    let mut keys = Keys {
        auth: Secret([0u8; 32]),
        seal: Secret([0u8; 32]),
    };
    keys.auth.0.copy_from_slice(&out.0[..32]);
    keys.seal.0.copy_from_slice(&out.0[32..]);
    Ok(keys)
}

/// What the seal is bound to: the identity's public key. (Not the
/// account's number, which the service gives when the account is made,
/// after the key is sealed.)
fn seal_aad(public: &[u8; 32]) -> Vec<u8> {
    [tag::SEAL, public].concat()
}

fn sealing_key(key: &Secret<32>) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key.0).expect("a 32-byte key"))
}

/// The identity `seed` sealed under `key`, with a nonce of 12 fresh
/// random bytes.
fn seal(key: &Secret<32>, nonce: [u8; 12], aad: &[u8], seed: &[u8; 32]) -> [u8; SEALED] {
    let mut text = seed.to_vec();
    sealing_key(key)
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad),
            &mut text,
        )
        .expect("32 bytes are sealed");
    let mut out = [0u8; SEALED];
    out[..12].copy_from_slice(&nonce);
    out[12..].copy_from_slice(&text);
    text.zeroize();
    out
}

/// The identity seed in `sealed`, when `key` opens it.
fn open(key: &Secret<32>, aad: &[u8], sealed: &[u8; SEALED]) -> Option<Secret<32>> {
    let nonce: [u8; 12] = sealed[..12].try_into().expect("12 bytes");
    let mut text = sealed[12..].to_vec();
    let plain = sealing_key(key)
        .open_in_place(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(aad),
            &mut text,
        )
        .ok()?;
    let mut seed = Secret([0u8; 32]);
    seed.0.copy_from_slice(plain);
    text.zeroize();
    Some(seed)
}

fn random<const N: usize>() -> Result<[u8; N], Failure> {
    let mut out = [0u8; N];
    getrandom::getrandom(&mut out)
        .map_err(|_| Failure::Service("the operating system gives no randomness"))?;
    Ok(out)
}

/// An identity as a client holds it: the key, the service's certificate
/// for it, and the service's own key, kept from when the account was
/// made or opened here.
pub struct Identity {
    issuer: String,
    issuer_key: [u8; 32],
    seed: Secret<32>,
    cert: Vec<u8>,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the key.
        write!(f, "Identity({} at {})", self.who().name, self.issuer)
    }
}

/// The first bytes of an identity in a file.
const FILE_MAGIC: &[u8; 4] = b"VYI1";

impl Identity {
    /// The service the account is at: its host.
    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    /// The service's key, as the client has kept it since the account
    /// was made or opened here.
    pub fn issuer_key(&self) -> [u8; 32] {
        self.issuer_key
    }

    /// What the certificate says: the account, its name, until when.
    pub fn who(&self) -> Cert {
        Cert::parse(&self.cert)
            .expect("checked when it was taken")
            .0
    }

    /// The identity's key, for the one thing Brev has it sign: a device's
    /// certificate (`crate::brev`). Made for the call and wiped when it is
    /// dropped.
    pub(crate) fn signing_key(&self) -> SigningKey {
        SigningKey::from_bytes(&self.seed.0)
    }

    /// The certificate as it travels.
    pub fn cert(&self) -> &[u8] {
        &self.cert
    }

    /// An assertion for the page at `origin` (`vy://host[:port]`) and
    /// its server's `challenge` ([`crate::verify_assertion`]). None for
    /// an origin or a challenge longer than a server takes: the identity
    /// signs what it was asked to sign or nothing, never a part of it.
    pub fn assert(&self, origin: &str, challenge: &[u8]) -> Option<Vec<u8>> {
        assertion(&self.seed.0, &self.cert, origin, challenge)
    }

    /// An identity from its parts: the service (its host and its public
    /// key), the identity's own key, and the service's certificate for
    /// it. None when the certificate is not that service's word on this
    /// key. For a client that has no user and is told who it is, as
    /// headless rendering and the conformance suite are (SPEC-G.2.8); a
    /// client with a user gets its identity from [`register`] or
    /// [`login`].
    pub fn from_parts(
        issuer: &str,
        issuer_key: [u8; 32],
        seed: [u8; 32],
        cert: Vec<u8>,
    ) -> Option<Identity> {
        let identity = Identity {
            issuer: issuer.to_string(),
            issuer_key,
            seed: Secret(seed),
            cert,
        };
        identity.holds(&identity.cert).then_some(identity)
    }

    /// The identity a host without a user is told to be (SPEC-G.2.8):
    /// the key `seed`, with a certificate that says of it what `said`
    /// says, signed here with `service_seed`, the key of the service the
    /// teller names. None when the certificate's time is no time. This
    /// is not how a client with a user gets one: there the service
    /// signs, with a key no client ever has.
    pub fn told(mut said: Cert, seed: [u8; 32], service_seed: &[u8; 32]) -> Option<Identity> {
        let service = SigningKey::from_bytes(service_seed);
        said.key = SigningKey::from_bytes(&seed).verifying_key().to_bytes();
        let cert = said.signed(&service);
        Identity::from_parts(&said.issuer, service.verifying_key().to_bytes(), seed, cert)
    }

    /// The identity as a client keeps it in a file of its own. **The
    /// bytes hold the key**: whoever reads them is the account.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = W::new();
        w.put(FILE_MAGIC)
            .str8(self.issuer.as_bytes())
            .put(&self.issuer_key)
            .put(&self.seed.0)
            .bytes16(&self.cert);
        w.0
    }

    /// [`Identity::to_bytes`] read. The certificate must be the
    /// service's and for this key; its time may be over
    /// ([`renew`] gets a new one).
    pub fn from_bytes(bytes: &[u8]) -> Option<Identity> {
        let mut r = R(bytes);
        if r.take(4)? != FILE_MAGIC {
            return None;
        }
        let issuer = String::from_utf8(r.str8()?.to_vec()).ok()?;
        let issuer_key: [u8; 32] = r.arr()?;
        let seed = Secret(r.arr::<32>()?);
        let cert = r.bytes16()?.to_vec();
        if !r.done() {
            return None;
        }
        let identity = Identity {
            issuer,
            issuer_key,
            seed,
            cert,
        };
        identity.holds(&identity.cert).then_some(identity)
    }

    /// Whether `cert` is the service's word on this key, whatever its
    /// time.
    fn holds(&self, cert: &[u8]) -> bool {
        let Ok((said, _, _)) = Cert::parse(cert) else {
            return false;
        };
        // Within its own time it is checked whole; outside it, the same
        // check at a moment inside.
        verify_cert(cert, &self.issuer_key, said.issued).is_ok()
            && said.issuer == self.issuer
            && said.key
                == SigningKey::from_bytes(&self.seed.0)
                    .verifying_key()
                    .to_bytes()
    }

    fn sign(&self, tag: &[u8], request: &[u8]) -> [u8; 64] {
        signed(
            &SigningKey::from_bytes(&self.seed.0),
            tag,
            &self.issuer,
            request,
        )
    }
}

/// `key`'s signature over `tag`, the service's host and a request up to
/// where its signature goes.
fn signed(key: &SigningKey, tag: &[u8], host: &str, request: &[u8]) -> [u8; 64] {
    let mut h = W::new();
    h.str8(host.as_bytes());
    key.sign(&[tag, &h.0, request].concat()).to_bytes()
}

/// Ask the service and take its answer's body, after the version byte.
fn ask(t: &mut dyn Transport, verb: &str, body: &[u8]) -> Result<Vec<u8>, Failure> {
    let (status, answer) = t.post(verb, body).map_err(Failure::Network)?;
    match status {
        200 if answer.first() == Some(&VERSION) => Ok(answer[1..].to_vec()),
        200 => Err(Failure::Service("its version")),
        409 => Err(Failure::Taken),
        429 => Err(Failure::Wait),
        // What a service says is shown to a person, and a service is
        // not trusted: its first 200 characters, and none that moves a
        // terminal's cursor or clears its screen.
        _ => Err(Failure::Refused(
            status,
            String::from_utf8_lossy(&answer)
                .chars()
                .filter(|c| !c.is_control())
                .take(200)
                .collect(),
        )),
    }
}

/// A nonce of the service's, and what a password costs to turn into a
/// key there.
fn nonce(t: &mut dyn Transport) -> Result<([u8; NONCE], Kdf), Failure> {
    let answer = ask(t, "nonce", &[VERSION])?;
    let mut r = R(&answer);
    match (r.arr::<NONCE>(), Kdf::read(&mut r), r.done()) {
        (Some(nonce), Some(kdf), true) => Ok((nonce, kdf)),
        _ => Err(Failure::Service("a nonce")),
    }
}

/// A nonce, and the service's cost when a client works with it: a
/// service that asks for less work than the least would be asking for
/// the password cheaply; one that asks for more than the most, for the
/// client's time.
fn nonce_and_cost(t: &mut dyn Transport) -> Result<([u8; NONCE], Kdf), Failure> {
    let (nonce, kdf) = nonce(t)?;
    if !kdf.acceptable() {
        return Err(Failure::Service("how the password becomes a key"));
    }
    Ok((nonce, kdf))
}

/// The service's host and key, from its key file. The host must be the
/// one the client set out to reach.
fn service_key(t: &mut dyn Transport, host: &str) -> Result<[u8; 32], Failure> {
    let text = t.key_file().map_err(Failure::Network)?;
    match parse_key_file(&text) {
        Some((named, key)) if named == host => Ok(key),
        Some(_) => Err(Failure::Service("its key file is for another host")),
        None => Err(Failure::Service("its key file")),
    }
}

fn password_ok(name: &str, password: &str) -> bool {
    password.chars().count() >= PASSWORD_MIN && password != name
}

/// The identity of `seed`, with the certificate `cert` the service gave,
/// when the certificate is the service's, in its time, and for this key
/// and name.
fn taken(
    host: &str,
    issuer_key: [u8; 32],
    seed: Secret<32>,
    cert: Vec<u8>,
    name: &str,
    now: u64,
) -> Result<Identity, Failure> {
    let said =
        verify_cert(&cert, &issuer_key, now).map_err(|_| Failure::Service("its certificate"))?;
    let identity = Identity {
        issuer: host.to_string(),
        issuer_key,
        seed,
        cert,
    };
    if said.name != name || !identity.holds(&identity.cert) {
        return Err(Failure::Service("its certificate is for another"));
    }
    Ok(identity)
}

/// A code as a person writes it: in any case, with a space or `-` in it.
fn code_of(text: &str) -> Option<[u8; 8]> {
    let code: Vec<u8> = text
        .bytes()
        .filter(|b| !b" -".contains(b))
        .map(|b| b.to_ascii_uppercase())
        .collect();
    let code: [u8; 8] = code.try_into().ok()?;
    code.iter()
        .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        .then_some(code)
}

/// Make an account `name` with `password` at the service `host`, reached
/// through `t`, at `now` (seconds since 1970): a new identity key, made
/// here, that the service gets only sealed. The password becomes a key
/// at the cost the service says, when that is one a client works with;
/// the account's number is the service's to give, and comes back in the
/// certificate.
///
/// A `name` with `+` and a code after it is an account that was made in a
/// browser (SPEC-7.2.11), and the code one its page there shows: the account
/// gets the password and an identity made here, and is the same account.
pub fn register(
    t: &mut dyn Transport,
    host: &str,
    name: &str,
    password: &str,
    now: u64,
) -> Result<Identity, Failure> {
    let (name, code) = match name.split_once('+') {
        Some((name, code)) => (name.trim(), Some(code_of(code).ok_or(Failure::Code)?)),
        None => (name, None),
    };
    if !name_ok(name) {
        return Err(Failure::Name);
    }
    if !password_ok(name, password) {
        return Err(Failure::Password);
    }
    let issuer_key = service_key(t, host)?;
    let (nonce, kdf) = nonce_and_cost(t)?;
    let salt: [u8; 16] = random()?;
    let seed = Secret(random::<32>()?);
    let identity_key = SigningKey::from_bytes(&seed.0);
    let public = identity_key.verifying_key().to_bytes();
    let keys = derive(password, &salt, kdf)?;
    let auth = SigningKey::from_bytes(&keys.auth.0)
        .verifying_key()
        .to_bytes();
    let sealed = seal(&keys.seal, random()?, &seal_aad(&public), &seed.0);
    let mut w = W::new();
    w.u8(VERSION).str8(name.as_bytes());
    kdf.write(&mut w);
    w.put(&salt)
        .put(&auth)
        .put(&public)
        .put(&sealed)
        .put(code.as_ref().map_or(&[][..], |c| &c[..]))
        .put(&nonce);
    let (tag, verb) = match code {
        Some(_) => (tag::CLAIM, "claim"),
        None => (tag::REGISTER, "register"),
    };
    let sig = signed(&identity_key, tag, host, &w.0);
    w.put(&sig);
    let cert = ask(t, verb, &w.0).map_err(|e| match e {
        Failure::Refused(410, _) => Failure::Code,
        other => other,
    })?;
    taken(host, issuer_key, seed, cert, name, now)
}

/// Open the account `name` at the service `host` with `password`: the
/// identity key, fetched sealed and opened here.
pub fn login(
    t: &mut dyn Transport,
    host: &str,
    name: &str,
    password: &str,
    now: u64,
) -> Result<Identity, Failure> {
    if !name_ok(name) {
        return Err(Failure::Name);
    }
    let issuer_key = service_key(t, host)?;
    let mut w = W::new();
    w.u8(VERSION).str8(name.as_bytes());
    let params = ask(t, "params", &w.0)?;
    let mut r = R(&params);
    let (Some(kdf), Some(salt), true) = (Kdf::read(&mut r), r.arr::<16>(), r.done()) else {
        return Err(Failure::Service("how the password becomes a key"));
    };
    // A service that asks for less work than the least would be asking
    // for the password cheaply; one that asks for more than the most,
    // for the client's time.
    if !kdf.acceptable() {
        return Err(Failure::Service("how the password becomes a key"));
    }
    let keys = derive(password, &salt, kdf)?;
    w.put(&nonce(t)?.0);
    let sig = signed(
        &SigningKey::from_bytes(&keys.auth.0),
        tag::LOGIN,
        host,
        &w.0,
    );
    w.put(&sig);
    let answer = match ask(t, "login", &w.0) {
        Err(Failure::Refused(403, _)) => return Err(Failure::Wrong),
        other => other?,
    };
    if answer.len() <= SEALED {
        return Err(Failure::Service("its answer to a login"));
    }
    let sealed: [u8; SEALED] = answer[..SEALED].try_into().expect("SEALED bytes");
    let cert = answer[SEALED..].to_vec();
    let (said, _, _) = Cert::parse(&cert).map_err(|_| Failure::Service("its certificate"))?;
    let seed = open(&keys.seal, &seal_aad(&said.key), &sealed)
        .ok_or(Failure::Service("the sealed key does not open"))?;
    taken(host, issuer_key, seed, cert, name, now)
}

/// A new certificate for `identity`, whose own is running out: asked
/// for with the identity key, and no password.
pub fn renew(t: &mut dyn Transport, identity: &mut Identity, now: u64) -> Result<(), Failure> {
    let mut w = W::new();
    w.u8(VERSION).put(&identity.who().uid).put(&nonce(t)?.0);
    let sig = identity.sign(tag::RENEW, &w.0);
    w.put(&sig);
    let cert = ask(t, "renew", &w.0)?;
    let said = verify_cert(&cert, &identity.issuer_key, now)
        .map_err(|_| Failure::Service("its certificate"))?;
    if said.uid != identity.who().uid || !identity.holds(&cert) {
        return Err(Failure::Service("its certificate is for another"));
    }
    identity.cert = cert;
    Ok(())
}

/// Give the account of `identity` the password `password`: the same
/// identity key, sealed anew, at the cost the service says.
pub fn change_password(
    t: &mut dyn Transport,
    identity: &Identity,
    password: &str,
) -> Result<(), Failure> {
    let who = identity.who();
    if !password_ok(&who.name, password) {
        return Err(Failure::Password);
    }
    let (nonce, kdf) = nonce_and_cost(t)?;
    let salt: [u8; 16] = random()?;
    let keys = derive(password, &salt, kdf)?;
    let auth = SigningKey::from_bytes(&keys.auth.0)
        .verifying_key()
        .to_bytes();
    let sealed = seal(&keys.seal, random()?, &seal_aad(&who.key), &identity.seed.0);
    let mut w = W::new();
    w.u8(VERSION).put(&who.uid);
    kdf.write(&mut w);
    w.put(&salt).put(&auth).put(&sealed).put(&nonce);
    let sig = identity.sign(tag::PASSWORD, &w.0);
    w.put(&sig);
    ask(t, "password", &w.0).map(|_| ())
}

/// Remove the account of `identity` at its service. The name stays
/// taken; the identity is good for nothing after.
pub fn delete(t: &mut dyn Transport, identity: &Identity) -> Result<(), Failure> {
    let mut w = W::new();
    w.u8(VERSION).put(&identity.who().uid).put(&nonce(t)?.0);
    let sig = identity.sign(tag::DELETE, &w.0);
    w.put(&sig);
    ask(t, "delete", &w.0).map(|_| ())
}

/// Who the service says `assertion` is from, for a page of the
/// service's own site: its `check` ([`crate::service`]). The challenge
/// in the assertion is a nonce of the service's.
pub fn check(
    t: &mut dyn Transport,
    challenge: &[u8; NONCE],
    assertion: &[u8],
) -> Result<(u8, Uid, String), Failure> {
    let mut w = W::new();
    w.u8(VERSION).put(challenge).put(assertion);
    let answer = ask(t, "check", &w.0)?;
    let mut r = R(&answer);
    let read = (|| {
        let level = r.u8()?;
        let uid: Uid = r.arr()?;
        let name = String::from_utf8(r.str8()?.to_vec()).ok()?;
        r.done().then_some((level, uid, name))
    })();
    read.ok_or(Failure::Service("its answer to a check"))
}

/// A challenge from the service, for a page of its own site.
pub fn challenge(t: &mut dyn Transport) -> Result<[u8; NONCE], Failure> {
    nonce(t).map(|(nonce, _)| nonce)
}
