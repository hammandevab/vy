//! The player's settings and keys kept on the page's server under the
//! player's Vy-ID account, so that they follow the player from client to
//! client (docs/identitet/README.md, "Det en sida sparar"). The client's
//! own store (`state_put`) keeps them per origin, and a client is a new
//! place each time.
//!
//! The way there: the page asks its server's ID service for a nonce,
//! asks the client to sign it (`id::sign`, SPEC-G.2.2), and sends the
//! assertion to `/_vy/keep/arena/open`, which answers with a session's
//! token and what was kept. The first time on a site the client asks the
//! player in its own row whether the page may know who it is, and only
//! right after a press in the page: the nonce waits for one. Once the
//! player has said yes, the client signs without asking, at the next
//! visit too. A player who says no, or has no Vy-ID, is never asked by
//! the page again: the client keeps the no, and the page stops.
//!
//! What is kept is what the page keeps in the client's store, both parts
//! of it (`Menu::account_blob`); found on the server when a session
//! opens it takes the place of what the client had, and the page saves
//! there what changes after that.

use alloc::vec::Vec;
use vy_sdk::{fetch_begin, id, Method, VyError};

/// The length of a nonce of the ID service, and of a session's token.
const NONCE: usize = 88;
const TOKEN: usize = 32;
/// A nonce holds for two minutes at the service: one older than this is
/// fetched again before it is signed.
pub const FRESH_MS: i64 = 90_000;
/// How long to wait after what may pass: a service out of reach, a save
/// refused as too soon.
pub const AGAIN_MS: i64 = 30_000;
const SOON_MS: i64 = 600;
/// The ID service's verbs and the page's keeping, under its origin.
const NONCE_PATH: &str = "/_vy/id/nonce";
const KEEP_PATH: &str = "/_vy/keep/arena/";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing more: the server keeps nothing, the page may not reach it,
    /// or the player said no.
    Off,
    /// Asking the server for a nonce.
    Nonce(i32),
    /// A nonce to sign, from `at`, waiting for a press: the client must
    /// ask the player.
    Ready { nonce: [u8; NONCE], at: i64 },
    /// The client signs the nonce: request `id`.
    Signing { id: i32, nonce: [u8; NONCE] },
    /// The server opens a session.
    Opening(i32),
    /// A session: what changes is saved with its token; a save on its
    /// way.
    Open {
        token: [u8; TOKEN],
        saving: Option<i32>,
    },
    /// Begin again at `at`.
    Later(i64),
}

/// What came of an answer, for the page.
#[derive(Debug, PartialEq, Eq)]
pub enum Came {
    /// The answer was to another of the page's requests.
    NotOurs,
    /// Taken.
    Taken,
    /// A session opened, and this was kept on the server: the page takes
    /// it up (none when nothing was).
    Kept(Vec<u8>),
}

pub struct Account {
    pub step: Step,
    /// What the server has, as far as the page knows.
    sent: Vec<u8>,
    /// A session that was refused once opens again, once: the server
    /// started anew and forgot it.
    reopened: bool,
    /// No save before this: the server said the last came too soon.
    not_before: i64,
}

impl Default for Account {
    fn default() -> Self {
        Self::new()
    }
}

impl Account {
    pub const fn new() -> Account {
        Account {
            step: Step::Later(0),
            sent: Vec::new(),
            reopened: false,
            not_before: 0,
        }
    }

    /// Ask the server for a nonce.
    fn begin(&mut self, origin: &str, now: i64) {
        let url = alloc::format!("{origin}{NONCE_PATH}");
        self.step = match fetch_begin(Method::Post, &url, &[1]) {
            Ok(r) => Step::Nonce(r.0),
            // Not in a client that may reach the server, or not now.
            Err(VyError::Rate) => Step::Later(now + AGAIN_MS),
            Err(_) => Step::Off,
        };
    }

    /// Sign `nonce`, now if the client need not ask the player or the
    /// player just pressed, else at the next press.
    fn sign(&mut self, nonce: [u8; NONCE], at: i64, now: i64) {
        self.step = match id::sign(&nonce) {
            Ok(id) => Step::Signing { id, nonce },
            Err(VyError::Gesture) => Step::Ready { nonce, at },
            Err(VyError::Rate) => Step::Later(now + AGAIN_MS),
            Err(_) => Step::Off,
        };
    }

    /// Once a frame: begin when it is time, and save what changed (`now`
    /// the page's clock, `kept` what the page keeps now).
    pub fn tick(&mut self, origin: &str, now: i64, kept: &[u8]) {
        match &mut self.step {
            Step::Later(at) if now >= *at => self.begin(origin, now),
            Step::Open { token, saving }
                if saving.is_none() && kept != self.sent && now >= self.not_before =>
            {
                let url = alloc::format!("{origin}{KEEP_PATH}save");
                let body = [&[1u8][..], &token[..], kept].concat();
                match fetch_begin(Method::Post, &url, &body) {
                    Ok(r) => {
                        *saving = Some(r.0);
                        self.sent = kept.to_vec();
                    }
                    Err(VyError::Rate) => {}
                    Err(_) => self.step = Step::Off,
                }
            }
            _ => {}
        }
    }

    /// A press in the page: the nonce waiting for one is signed, or one
    /// too old for it fetched again (the next press signs it).
    pub fn pressed(&mut self, origin: &str, now: i64) {
        if let Step::Ready { nonce, at } = self.step {
            if now - at < FRESH_MS {
                self.sign(nonce, at, now);
            } else {
                self.begin(origin, now);
            }
        }
    }

    /// The client's answer to the signing.
    pub fn signed(
        &mut self,
        request: i32,
        assertion: Result<&[u8], VyError>,
        origin: &str,
        now: i64,
    ) {
        let Step::Signing { id, nonce } = self.step else {
            return;
        };
        if id != request {
            return;
        }
        self.step = match assertion {
            Ok(a) => {
                let url = alloc::format!("{origin}{KEEP_PATH}open");
                let body = [&[1u8][..], &nonce[..], a].concat();
                match fetch_begin(Method::Post, &url, &body) {
                    Ok(r) => Step::Opening(r.0),
                    Err(_) => Step::Off,
                }
            }
            // The identity's service was out of reach.
            Err(VyError::Net) => Step::Later(now + AGAIN_MS),
            // No, no identity, or no room for it.
            Err(_) => Step::Off,
        };
    }

    /// An answer to request `request`: `status` and `body`, read whole.
    pub fn answered(&mut self, request: i32, status: i32, body: &[u8], now: i64) -> Came {
        match self.step.clone() {
            Step::Nonce(r) if r == request => {
                // The version, the nonce, and what a password costs.
                match (status, body.get(1..1 + NONCE)) {
                    (200, Some(n)) if body[0] == 1 => {
                        let mut nonce = [0u8; NONCE];
                        nonce.copy_from_slice(n);
                        self.sign(nonce, now, now);
                    }
                    // A site that is no ID service: nothing to keep there.
                    (404, _) => self.step = Step::Off,
                    _ => self.step = Step::Later(now + AGAIN_MS),
                }
                Came::Taken
            }
            Step::Opening(r) if r == request => {
                let token = body.get(1..1 + TOKEN);
                let len = body
                    .get(1 + TOKEN..3 + TOKEN)
                    .map(|l| usize::from(u16::from_le_bytes([l[0], l[1]])));
                match (status, token, len) {
                    (200, Some(t), Some(n)) if body[0] == 1 && body.len() == 3 + TOKEN + n => {
                        let mut token = [0u8; TOKEN];
                        token.copy_from_slice(t);
                        self.step = Step::Open {
                            token,
                            saving: None,
                        };
                        let kept = body[3 + TOKEN..].to_vec();
                        // What the server has: the page takes it up, and
                        // saves only what changes after; with nothing
                        // there, what the client has goes there.
                        self.sent = kept.clone();
                        Came::Kept(kept)
                    }
                    // No keeping on this server, or not for this page.
                    (404, ..) => {
                        self.step = Step::Off;
                        Came::Taken
                    }
                    _ => {
                        self.step = Step::Later(now + AGAIN_MS);
                        Came::Taken
                    }
                }
            }
            Step::Open {
                token,
                saving: Some(r),
            } if r == request => {
                self.step = match status {
                    200 => Step::Open {
                        token,
                        saving: None,
                    },
                    // Too soon: saved again a little later.
                    429 => {
                        self.sent.clear();
                        self.not_before = now + SOON_MS;
                        Step::Open {
                            token,
                            saving: None,
                        }
                    }
                    // The session is gone (the server started anew):
                    // open another, once, without asking the player.
                    403 if !self.reopened => {
                        self.reopened = true;
                        self.sent.clear();
                        Step::Later(now + SOON_MS)
                    }
                    _ => Step::Off,
                };
                Came::Taken
            }
            _ => Came::NotOurs,
        }
    }
}
