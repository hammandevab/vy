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
    pub(crate) fn open(&self, dir: &Path, host: &str) -> Result<(usize, usize), String> {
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
        let (service, dropped) = Service::open(dir, host, Limits::default(), random)?;
        let accounts = service.accounts();
        *self.service() = Some(service);
        Ok((accounts, dropped))
    }

    /// The text of `/.well-known/vy-id`, when the site is a service.
    pub(crate) fn key_file(&self) -> Option<String> {
        self.service().as_ref().map(Service::key_file)
    }

    /// The host the service signs as and its key, when the site is one.
    pub(crate) fn issuer(&self) -> Option<(String, [u8; 32])> {
        self.service()
            .as_ref()
            .map(|s| (s.host().to_string(), s.public_key()))
    }

    /// The key the service signs with, as hex, for the operator.
    pub(crate) fn public_key(&self) -> Option<String> {
        self.service().as_ref().map(|s| vy_id::hex(&s.public_key()))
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
