//! Being the same person on another site (docs/identitet/README.md, "En
//! inloggning, alla sajter"; SPEC-7.2.12).
//!
//! A site that takes another service's accounts ([`Service::trust`]) pairs
//! browsers of its own. A browser there makes its web key and gets a code,
//! as for `koppla`; it takes the code to the page of the ID service, where
//! the person is logged in already; and the service gives it a *pass* for
//! that code and that site ([`Service::pass`]), which the browser takes
//! back ([`Service::pass_in`]). Nobody types anything, and the person says
//! yes the first time a site asks.
//!
//! A pass is worth nothing but for what it was made for. It names the one
//! site it is for, so a site cannot use one it was given at another; it
//! names the code, which only the browser that began has the web key of,
//! so one that is overheard or sent to somebody opens no browser; it holds
//! for [`PASS_S`]; and the code is taken with it, so it works once.

use super::{ok, refuse, webb, Answer, Service, NONCE};
use crate::wire::{R, W};
use crate::{name_ok, signed_by, tag, Uid, SKEW_S, VERSION};
use ed25519_dalek::Signer;

/// How long a pass holds, in seconds.
pub const PASS_S: u64 = 120;
/// The first bytes of a pass.
const PASS_MAGIC: &[u8; 4] = b"VYP1";

/// A pass: the service's word to one site on who has one browser.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pass {
    /// The service that gave it.
    issuer: String,
    /// The one site it is for: its host, with the port when it is not 443.
    site: String,
    /// The code of the browser it is for, at that site.
    code: [u8; webb::CODE_LEN],
    level: u8,
    uid: Uid,
    name: String,
    issued: u64,
    expires: u64,
}

impl Pass {
    fn body(&self) -> Vec<u8> {
        let mut w = W::new();
        w.put(PASS_MAGIC)
            .str8(self.issuer.as_bytes())
            .str8(self.site.as_bytes())
            .put(&self.code)
            .u8(self.level)
            .put(&self.uid)
            .str8(self.name.as_bytes())
            .u64(self.issued)
            .u64(self.expires);
        w.0
    }

    /// The pass in `signed`, when `key` signed it.
    fn read(signed: &[u8], key: &[u8; 32]) -> Option<Pass> {
        let body = &signed[..signed.len().checked_sub(64)?];
        let sig: [u8; 64] = signed[body.len()..].try_into().ok()?;
        if !signed_by(key, &[tag::PASS, body], &sig) {
            return None;
        }
        let mut r = R(body);
        if r.take(4)? != PASS_MAGIC {
            return None;
        }
        let text = |b: &[u8]| String::from_utf8(b.to_vec()).ok();
        let pass = Pass {
            issuer: text(r.str8()?)?,
            site: text(r.str8()?)?,
            code: r.arr()?,
            level: r.u8()?,
            uid: r.arr()?,
            name: text(r.str8()?)?,
            issued: r.u64()?,
            expires: r.u64()?,
        };
        (r.done() && name_ok(&pass.name)).then_some(pass)
    }
}

/// Whether `site` is a host as a site's own server knows itself: a name of
/// lower-case letters, digits, `-` and `.`, and perhaps a port.
fn site_ok(site: &str) -> bool {
    let (name, port) = match site.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (site, None),
    };
    let label = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
    };
    site.len() <= 200
        && name.split('.').all(label)
        && port.is_none_or(|p| !p.starts_with('0') && p.parse::<u16>().is_ok())
}

impl Service {
    /// `pass`: this service's word for a browser at the site `site` that has
    /// the code `code` there, asked for by a browser of the account that is
    /// open here.
    pub(super) fn pass(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let site = std::str::from_utf8(r.str8()?).ok()?.to_string();
        let code: [u8; webb::CODE_LEN] = r.arr()?;
        let nonce: [u8; NONCE] = r.arr()?;
        if !site_ok(&site) || site == self.host() {
            return Some(refuse(400, "that is no other site"));
        }
        let cert = match self.who(&nonce, r.0, now, true) {
            Ok(cert) => cert,
            Err(no) => return Some(no),
        };
        let issued = now / 1000;
        let pass = Pass {
            issuer: self.host().to_string(),
            site,
            code,
            level: cert.level,
            uid: cert.uid,
            name: cert.name,
            issued,
            expires: issued + PASS_S,
        };
        let body = pass.body();
        let sig = self.key.sign(&[tag::PASS, &body].concat()).to_bytes();
        let mut w = W::new();
        w.u8(VERSION).put(&body).put(&sig);
        Some(ok(w))
    }

    /// `pass-in`: the browser of web key `key` brings a pass for the code it
    /// was given here, and is paired with who the pass says.
    pub(super) fn pass_in(&mut self, mut r: R<'_>, now: u64) -> Option<Answer> {
        let key: [u8; 32] = r.arr()?;
        let signed = r.bytes16()?;
        if !r.done() {
            return None;
        }
        let Some((host, issuer)) = self.trusted.as_ref().map(|t| (t.host.clone(), t.key)) else {
            return Some(refuse(404, "this site takes no passes"));
        };
        if self.webb.is_none() {
            return Some(refuse(503, webb::NO_WEBB));
        }
        let s = now / 1000;
        let holds = |p: &Pass| {
            p.issuer == host
                && p.site == self.host()
                && s < p.expires
                && p.expires <= p.issued + PASS_S
                && s + SKEW_S >= p.issued
        };
        let Some(pass) = Pass::read(signed, &issuer).filter(holds) else {
            return Some(refuse(403, "the pass does not hold"));
        };
        if !self.take_code(&pass.code, &key, now) {
            return Some(refuse(410, "no such code: begin again"));
        }
        let guest = webb::Guest {
            name: pass.name,
            level: pass.level,
            host: host.clone(),
            key: issuer,
        };
        let uid = super::guest_uid(&host, &pass.uid);
        if self.pair(uid, key, Some(guest), now).is_err() {
            return Some(refuse(500, "the pairing could not be kept"));
        }
        let mut w = W::new();
        w.u8(VERSION);
        Some(ok(w))
    }
}

#[cfg(test)]
mod tests {
    use super::site_ok;

    #[test]
    fn a_site_is_a_host_and_nothing_else() {
        for site in ["spel.example", "a-b.up.railway.app", "localhost:8080", "x"] {
            assert!(site_ok(site), "{site}");
        }
        for site in [
            "",
            "Spel.example",
            "spel.example.",
            ".example",
            "a..b",
            "-a.b",
            "a-.b",
            "a b",
            "a/b",
            "a@b",
            "a:0",
            "a:080",
            "a:70000",
            "a:",
            "a:1:2",
            "å.se",
            "[::1]:80",
            "a%2fb",
        ] {
            assert!(!site_ok(site), "{site}");
        }
    }
}
