//! Rooms over HTTP (docs/multiplayer/README.md).
//!
//! A page that has a room module beside its package, `<name>.room.wasm`
//! next to `<name>.vyp`, has rooms under `/_vy/room/<name>/`: `join`,
//! `sync`, `leave`, `count`, `list` and `who`, each a `POST` with a small
//! binary body and a binary answer. What the bodies mean is `vy_room`'s business and the
//! module's; this file reads the request, asks, and writes the answer.
//!
//! `GET /_vy/room/<name>` answers in plain text how many rooms and
//! players the page has, or why its room module was refused when the
//! server started, so that an operator can see either with a browser.
//!
//! The server keeps no thread and no timer for rooms. A room is computed
//! when a request for it arrives, with the time of the request.

use crate::Reply;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Instant;
use vy_room::{Limits, Refusal, Rooms};

/// Where rooms are served.
pub const ROOM_PREFIX: &str = "/_vy/room/";
/// What a room module's file name ends with, after the page's name and a dot.
pub const ROOM_EXTENSION: &str = "room.wasm";

/// The most bytes a room request's body may have: a ticket and what a
/// page may say to its module.
pub fn max_body(limits: &Limits) -> usize {
    vy_room::TICKET + 1 + vy_room::MAX_CODE + limits.ask_bytes
}

/// The most bytes of the body of `who`: a ticket, a nonce of the site's ID
/// service and an assertion over it (SPEC-G.2.4), whose service has a host
/// of at most 255 characters.
pub const WHO_BODY: usize = vy_room::TICKET + vy_id::service::NONCE + 512;

/// A site's rooms.
pub(crate) struct Hosted {
    /// Nothing until the first room module is added: a site without
    /// rooms builds no engine and asks for no randomness.
    rooms: Mutex<Option<Rooms>>,
    /// Pages whose room module was refused, and why.
    refused: Mutex<HashMap<String, String>>,
    started: Instant,
    limits: Limits,
    /// Requests to come in, to ask and to leave that were answered.
    answered: AtomicU64,
}

/// Whether a server takes `wasm` as the room module of `page`: the check it
/// makes when it starts, for a tool that builds one. `Err` says why not.
pub fn check_room(page: &str, wasm: &[u8]) -> Result<(), String> {
    Hosted::new().add(page, wasm)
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
    /// No rooms yet.
    pub(crate) fn new() -> Hosted {
        Hosted {
            rooms: Mutex::new(None),
            refused: Mutex::new(HashMap::new()),
            started: Instant::now(),
            limits: Limits::default(),
            answered: AtomicU64::new(0),
        }
    }

    fn rooms(&self) -> std::sync::MutexGuard<'_, Option<Rooms>> {
        // A request that panicked with the lock held must not take every
        // later one with it: the rooms are as that request left them.
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The rooms of a site that has some. Tickets and seeds come from the
    /// operating system.
    fn open(limits: Limits) -> Result<Rooms, String> {
        let mut probe = [0u8; 8];
        getrandom::getrandom(&mut probe).map_err(|e| format!("no randomness: {e}"))?;
        let random = Box::new(|out: &mut [u8]| {
            if getrandom::getrandom(out).is_err() {
                // A ticket that can be guessed is worse than no server.
                eprintln!("vy-serve: the operating system gives no randomness");
                std::process::abort();
            }
        });
        Rooms::new(limits, random).map_err(|e| e.to_string())
    }

    /// Let `page` have rooms run by `wasm`. A module that is refused is
    /// remembered with the reason.
    pub(crate) fn add(&self, page: &str, wasm: &[u8]) -> Result<(), String> {
        let mut rooms = self.rooms();
        let added = match rooms.as_mut() {
            Some(rooms) => rooms.add_module(page, wasm).map_err(|why| why.0),
            None => Self::open(self.limits).and_then(|mut new| {
                new.add_module(page, wasm).map_err(|why| why.0)?;
                *rooms = Some(new);
                Ok(())
            }),
        };
        if let Err(why) = &added {
            self.refused
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(page.to_string(), why.clone());
        }
        added
    }

    /// The pages that have rooms, in order.
    pub(crate) fn pages(&self) -> Vec<String> {
        self.rooms().as_ref().map(Rooms::pages).unwrap_or_default()
    }

    /// The most bytes a room request's body may have.
    pub(crate) fn max_body(&self) -> usize {
        max_body(&self.limits)
    }

    /// Write why rooms have failed since this was last done, wherever
    /// they did: in this request, on the way to another room, or when
    /// the quiet ones were swept. How many.
    fn log_failures(rooms: &mut Rooms) -> usize {
        let failures = rooms.take_failures();
        for (page, why) in &failures {
            eprintln!("room of {page} failed: {why}");
        }
        failures.len()
    }

    /// `who`: the player whose ticket is first in `body` is who the rest,
    /// a nonce and an assertion over it, says. `check` asks the site's ID
    /// service, which takes the nonce; the room's module is told the answer.
    /// What needs no signature checked is tried first.
    pub(crate) fn who(
        &self,
        page: &str,
        body: &[u8],
        check: impl FnOnce(&[u8]) -> Result<([u8; vy_room::UID], String), Reply>,
    ) -> Reply {
        if body.len() > WHO_BODY {
            return text(413, "body too large");
        }
        let Some((ticket, said)) = body.split_at_checked(vy_room::TICKET) else {
            return text(400, "malformed request");
        };
        let no = |r: Refusal| {
            let shown = match &r {
                Refusal::Broken(_) => "the room failed".to_string(),
                other => other.to_string(),
            };
            text(r.status(), &shown)
        };
        let now = || self.started.elapsed().as_millis() as u64;
        let ask = |ask: &mut dyn FnMut(&mut Rooms) -> Result<(), Refusal>| {
            let mut rooms = self.rooms();
            let answer = rooms.as_mut().map_or(Err(Refusal::NoRooms), |rooms| {
                let answer = ask(rooms);
                Self::log_failures(rooms);
                answer
            });
            answer.map_err(no)
        };
        // The lock is let go of while the signatures are checked: a room
        // that is played in does not wait for them.
        if let Err(no) = ask(&mut |rooms| rooms.may_name(now(), page, ticket)) {
            return no;
        }
        let (uid, name) = match check(said) {
            Ok(who) => who,
            Err(no) => return no,
        };
        if let Err(no) = ask(&mut |rooms| rooms.who(now(), page, ticket, &uid, &name)) {
            return no;
        }
        self.answered.fetch_add(1, Ordering::Relaxed);
        Reply::new(200, Vec::new(), "application/octet-stream").header("Cache-Control", "no-store")
    }

    /// Answer a request under [`ROOM_PREFIX`]: `rest` is the path after
    /// the prefix. `has_page` says whether the site has a package of
    /// that name.
    pub(crate) fn reply(
        &self,
        method: &str,
        rest: &str,
        body: &[u8],
        has_page: impl Fn(&str) -> bool,
    ) -> Reply {
        let now = self.started.elapsed().as_millis() as u64;
        if method == "GET" || method == "HEAD" {
            if !has_page(rest) {
                return text(404, "not found");
            }
            if let Some(why) = self
                .refused
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(rest)
            {
                return text(500, &format!("room module refused: {why}"));
            }
            let mut rooms = self.rooms();
            let Some(rooms) = rooms.as_mut().filter(|rooms| rooms.has(rest)) else {
                return text(404, "the page has no rooms");
            };
            rooms.sweep(now);
            Self::log_failures(rooms);
            let census = rooms.census();
            return text(
                200,
                &format!(
                    "rooms on this server: {} of {}\nplayers on this server: {}\nrooms that failed: {}\nrequests answered: {}",
                    census.rooms,
                    rooms.limits().rooms,
                    census.players,
                    census.broken,
                    self.answered.load(Ordering::Relaxed)
                ),
            );
        }
        if method != "POST" {
            return text(405, "method not allowed").header("Allow", "GET, HEAD, POST");
        }
        let Some((page, verb)) = rest.rsplit_once('/') else {
            return text(404, "not found");
        };
        if !has_page(page) {
            return text(404, "not found");
        }
        if body.len() > self.max_body() {
            return text(413, "body too large");
        }
        let mut rooms = self.rooms();
        let Some(rooms) = rooms.as_mut() else {
            return text(404, "the page has no rooms");
        };
        let answer = match verb {
            "join" => rooms.join(now, page, body),
            "sync" => rooms.sync(now, page, body),
            "leave" => rooms.leave(now, page, body).map(|()| Vec::new()),
            "count" => rooms.count(now, page, body),
            "list" => rooms.list(now, page, body),
            _ => return text(404, "not found"),
        };
        let logged = Self::log_failures(rooms);
        match answer {
            Ok(bytes) => {
                self.answered.fetch_add(1, Ordering::Relaxed);
                Reply::new(200, bytes, "application/octet-stream")
                    .header("Cache-Control", "no-store")
            }
            Err(refusal) => {
                // A room that could not be opened at all closed none.
                if let (Refusal::Broken(why), 0) = (&refusal, logged) {
                    eprintln!("room of {page} failed: {why}");
                }
                // Why a room failed is the operator's to read, in the log.
                let shown = match &refusal {
                    Refusal::Broken(_) => "the room failed".to_string(),
                    other => other.to_string(),
                };
                text(refusal.status(), &shown)
            }
        }
    }
}
