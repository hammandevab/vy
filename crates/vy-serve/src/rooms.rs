//! Rooms over HTTP (docs/multiplayer/README.md).
//!
//! A page that has a room module beside its package, `<name>.room.wasm`
//! next to `<name>.vyp`, has rooms under `/_vy/room/<name>/`: `join`,
//! `sync` and `leave`, each a `POST` with a small binary body and a
//! binary answer. What the bodies mean is `vy_room`'s business and the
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
use std::sync::Mutex;
use std::time::Instant;
use vy_room::{Limits, Refusal, Rooms};

/// Where rooms are served.
pub const ROOM_PREFIX: &str = "/_vy/room/";
/// What a room module's file name ends with, after the page's name and a dot.
pub const ROOM_EXTENSION: &str = "room.wasm";

/// The most bytes of a request body that are read: a ticket and what a
/// page may say to its module.
pub fn max_body(limits: &Limits) -> usize {
    vy_room::TICKET + 1 + vy_room::MAX_CODE + limits.ask_bytes
}

/// A site's rooms.
pub(crate) struct Hosted {
    rooms: Mutex<Rooms>,
    /// Pages whose room module was refused, and why.
    refused: Mutex<HashMap<String, String>>,
    started: Instant,
    max_body: usize,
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
    /// No rooms yet. Tickets and seeds come from the operating system.
    pub(crate) fn new() -> Result<Hosted, String> {
        let mut probe = [0u8; 8];
        getrandom::getrandom(&mut probe).map_err(|e| format!("no randomness: {e}"))?;
        let random = Box::new(|out: &mut [u8]| {
            if getrandom::getrandom(out).is_err() {
                // A ticket that can be guessed is worse than no server.
                eprintln!("vy-serve: the operating system gives no randomness");
                std::process::abort();
            }
        });
        let limits = Limits::default();
        let rooms = Rooms::new(limits, random).map_err(|e| e.to_string())?;
        Ok(Hosted {
            rooms: Mutex::new(rooms),
            refused: Mutex::new(HashMap::new()),
            started: Instant::now(),
            max_body: max_body(&limits),
        })
    }

    fn rooms(&self) -> std::sync::MutexGuard<'_, Rooms> {
        // A request that panicked with the lock held must not take every
        // later one with it: the rooms are as that request left them.
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Let `page` have rooms run by `wasm`. A module that is refused is
    /// remembered with the reason.
    pub(crate) fn add(&self, page: &str, wasm: &[u8]) -> Result<(), String> {
        match self.rooms().add_module(page, wasm) {
            Ok(()) => Ok(()),
            Err(why) => {
                self.refused
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(page.to_string(), why.0.clone());
                Err(why.0)
            }
        }
    }

    /// The pages that have rooms, in order.
    pub(crate) fn pages(&self) -> Vec<String> {
        self.rooms().pages()
    }

    /// The most bytes of a body worth reading.
    pub(crate) fn max_body(&self) -> usize {
        self.max_body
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
            if !rooms.has(rest) {
                return text(404, "the page has no rooms");
            }
            rooms.sweep(now);
            let census = rooms.census();
            return text(
                200,
                &format!(
                    "rooms on this server: {} of {}\nplayers on this server: {}\nrooms that failed: {}",
                    census.rooms,
                    rooms.limits().rooms,
                    census.players,
                    census.broken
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
        if body.len() > self.max_body {
            return text(413, "body too large");
        }
        let mut rooms = self.rooms();
        let answer = match verb {
            "join" => rooms.join(now, page, body),
            "sync" => rooms.sync(now, page, body),
            "leave" => rooms.leave(now, page, body).map(|()| Vec::new()),
            _ => return text(404, "not found"),
        };
        match answer {
            Ok(bytes) => Reply::new(200, bytes, "application/octet-stream")
                .header("Cache-Control", "no-store"),
            Err(refusal) => {
                if let Refusal::Broken(why) = &refusal {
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
