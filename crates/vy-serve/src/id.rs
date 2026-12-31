//! An ID service over HTTP (docs/identitet/README.md).
//!
//! A site started with a directory for accounts (`--id-dir`) is an ID
//! service: `POST /_vy/id/<verb>` with a small binary body and a binary
//! answer, and its key at `/.well-known/vy-id`. What the bodies mean is
//! `vy_id::service`'s business; this file reads the request, asks, and
//! writes the answer. The service signs as the host the site is known by
//! (`--host-name`, or `localhost:<port>`), never as a name a request
//! brought: a server that took its name from a `Host` header would vouch
//! for whoever sent one.
//!
//! Nothing of a request's body is ever logged.

use crate::Reply;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use vy_id::service::{Limits, Service};

/// A site's ID service, when it has one.
pub(crate) struct Hosted {
    service: Mutex<Option<Service>>,
}

fn text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

impl Hosted {
    /// No service yet.
    pub(crate) fn new() -> Hosted {
        Hosted {
            service: Mutex::new(None),
        }
    }

    fn service(&self) -> std::sync::MutexGuard<'_, Option<Service>> {
        // As with rooms: a request that panicked with the lock held must
        // not take every later one with it.
        self.service.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Start the service that keeps its key and accounts in `dir` and
    /// signs as `host`: how many accounts it has, and how many lines of
    /// its file it could not read.
    pub(crate) fn open(
        &self,
        dir: &Path,
        host: &str,
        webb: Option<&[u8; 32]>,
        trust: Option<&crate::IdTrust>,
    ) -> Result<(usize, usize), String> {
        let mut probe = [0u8; 8];
        getrandom::getrandom(&mut probe).map_err(|e| format!("no randomness: {e}"))?;
        let random = Box::new(|out: &mut [u8]| {
            if getrandom::getrandom(out).is_err() {
                // A key or a nonce that can be guessed is worse than no
                // server.
                eprintln!("vy-serve: the operating system gives no randomness");
                std::process::abort();
            }
        });
        let (mut service, dropped) = Service::open(dir, host, Limits::default(), random)?;
        // One that cannot take the accounts it was told to is no service:
        // it would give accounts of its own instead.
        if let Some(t) = trust {
            service.trust(&t.host, t.key)?;
        }
        // Its web issuer's key (SPEC-7.2.7) is the operator's, or one the
        // service makes and keeps beside its own: nobody has to make one
        // for people to log in in a browser.
        if webb.is_none() {
            if let Err(e) = service.own_webb_issuer() {
                eprintln!("id: no web certificates: {e}");
            }
        }
        // One of the operator's that is the service's own is no web issuer: said, without
        // the key, and the site pairs no browser.
        if let Some(seed) = webb {
            if let Err(e) = service.set_webb_issuer(seed) {
                eprintln!("id: no web certificates: {e}");
            }
        }
        let accounts = service.accounts();
        *self.service() = Some(service);
        Ok((accounts, dropped))
    }

    /// Whether somebody has the account `name` here.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.service().as_ref().is_some_and(|s| s.has(name))
    }

    /// The text of `/.well-known/vy-id`, when the site is a service with
    /// accounts of its own.
    pub(crate) fn key_file(&self) -> Option<String> {
        self.service()
            .as_ref()
            .filter(|s| s.trusted().is_none())
            .map(Service::key_file)
    }

    /// The service whose accounts the site takes, when it has none of its
    /// own (`Config::id_trust`).
    pub(crate) fn trusted(&self) -> Option<String> {
        let service = self.service();
        service.as_ref()?.trusted().map(str::to_string)
    }

    /// The host the service signs as and its key, when the site is one that
    /// gives accounts: what publishes pages, builds them and carries letters
    /// goes by those alone.
    pub(crate) fn issuer(&self) -> Option<(String, [u8; 32])> {
        self.service()
            .as_ref()
            .filter(|s| s.trusted().is_none())
            .map(|s| (s.host().to_string(), s.public_key()))
    }

    /// The host web certificates are issued as, when the service gives
    /// them (SPEC-7.2.7).
    pub(crate) fn webb_host(&self) -> Option<String> {
        self.service()
            .as_ref()
            .filter(|s| s.webb_public_key().is_some())
            .map(Service::webb_host)
    }

    /// The service's own host, when it pairs browsers: what the web view
    /// is told in its page (SPEC-7.2.7).
    pub(crate) fn paired_host(&self) -> Option<String> {
        self.service()
            .as_ref()
            .filter(|s| s.webb_public_key().is_some())
            .map(|s| s.host().to_string())
    }

    /// Whether the browser of web key `key` is still paired with the
    /// living account `uid` at `now` (milliseconds since 1970).
    pub(crate) fn webb_holds(&self, uid: &[u8; 16], key: &[u8; 32], now: u64) -> bool {
        self.service()
            .as_ref()
            .is_some_and(|s| s.webb_holds(uid, key, now))
    }

    /// What the service answers `verb` at `now`, for the tests of times.
    #[cfg(test)]
    pub(crate) fn at(&self, verb: &str, body: &[u8], now: u64) -> Vec<u8> {
        let mut service = self.service();
        let service = service.as_mut().expect("a service");
        service.reply(verb, body, now, None).body
    }

    /// Who asks this site for something with `body` ([`Service::browser`]):
    /// on a site that gives accounts, and nowhere else.
    pub(crate) fn browser(
        &self,
        body: &[u8],
        asked: usize,
        now: u64,
    ) -> Result<([u8; 16], String, bool), Reply> {
        let mut service = self.service();
        let Some(service) = service.as_mut().filter(|s| s.trusted().is_none()) else {
            return Err(text(404, "not found"));
        };
        service.browser(body, asked, now).map_err(|a| {
            Reply::new(a.status, a.body, "text/plain; charset=utf-8")
                .header("Cache-Control", "no-store")
        })
    }

    /// Whether `assertion` is a browser's and not the identity's own
    /// ([`Service::is_a_browsers`]).
    pub(crate) fn is_a_browsers(&self, assertion: &[u8]) -> bool {
        self.service()
            .as_ref()
            .is_some_and(|s| s.is_a_browsers(assertion))
    }

    /// Whose password a `claim` has just replaced ([`Service::replaced`]).
    pub(crate) fn replaced(&self) -> Vec<[u8; 16]> {
        let mut service = self.service();
        service.as_mut().map_or(Vec::new(), Service::replaced)
    }

    /// The accounts here that are removed ([`Service::removed_accounts`]);
    /// none on a site that takes another service's.
    pub(crate) fn removed(&self) -> Vec<[u8; 16]> {
        let service = self.service();
        let own = service.as_ref().filter(|s| s.trusted().is_none());
        own.map_or(Vec::new(), Service::removed_accounts)
    }

    /// The key the service signs with, as hex, for the operator: of one
    /// with accounts of its own.
    pub(crate) fn public_key(&self) -> Option<String> {
        self.issuer().map(|(_, key)| vy_id::hex(&key))
    }

    /// Who a nonce of this service's and an assertion over it are from:
    /// the account's number and its name. It takes the nonce, once
    /// (`check`).
    pub(crate) fn who(
        &self,
        body: &[u8],
        from: Option<IpAddr>,
    ) -> Result<([u8; 16], String), Reply> {
        let say = |status, what: &str| {
            Reply::new(
                status,
                format!("{what}\n").into_bytes(),
                "text/plain; charset=utf-8",
            )
            .header("Cache-Control", "no-store")
        };
        if body.len() <= vy_id::service::NONCE {
            return Err(say(400, "malformed"));
        }
        let checked = self.reply(
            "POST",
            "check",
            &[&[vy_id::VERSION][..], body].concat(),
            from,
        );
        if checked.status != 200 {
            return Err(checked);
        }
        // The version, the level, the account's number and its name.
        let parsed = checked.body.get(2..18).and_then(|u| {
            let uid = <[u8; 16]>::try_from(u).ok()?;
            let len = usize::from(*checked.body.get(18)?);
            let name = std::str::from_utf8(checked.body.get(19..19 + len)?).ok()?;
            Some((uid, name.to_string()))
        });
        parsed.ok_or_else(|| say(500, "the service said nothing of use"))
    }

    /// Answer a request under [`vy_id::PREFIX`]: `verb` is the path
    /// after the prefix, `from` the asker's address when it is known.
    pub(crate) fn reply(
        &self,
        method: &str,
        verb: &str,
        body: &[u8],
        from: Option<IpAddr>,
    ) -> Reply {
        let mut service = self.service();
        let Some(service) = service.as_mut() else {
            return text(404, "not found");
        };
        if method != "POST" {
            return text(405, "method not allowed").header("Allow", "POST");
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as u64);
        let answer = service.reply(verb, body, now, from);
        if answer.status == 200 {
            Reply::new(200, answer.body, "application/octet-stream")
                .header("Cache-Control", "no-store")
        } else {
            text(answer.status, &String::from_utf8_lossy(&answer.body))
        }
    }
}
