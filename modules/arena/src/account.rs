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
/// Where the client's store keeps what the server last said it keeps
/// under the account, in the layout of `Menu::account_blob`.
const CONFIRMED: &str = "arena-server";

/// What the server last said it keeps, as this client heard it: what the
/// client changed since then is the client's, at a later visit too (the
/// owner: settings and keys did not stay from one visit to the next, when
/// a visit's last change never reached the server). `None` on a client
/// that never heard.
pub fn confirmed() -> Option<Vec<u8>> {
    let mut b = [0u8; 512];
    match vy_sdk::state_get(CONFIRMED, &mut b) {
        Ok(n) if n > 0 && n <= b.len() => Some(b[..n].to_vec()),
        _ => None,
    }
}

/// Keep `kept` as what the server keeps now.
fn confirm(kept: &[u8]) {
    if !kept.is_empty() {
        let _ = vy_sdk::state_put(CONFIRMED, kept);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Nothing more: the server keeps nothing, or the player said no.
    Off,
    /// The page may not reach its server yet: it begins when it may
    /// (granskning 0083, fynd 6).
    NoNet,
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

/// What is kept under the account after a session opens: what the
/// server had, but what the player changed on this client since the page
/// began (from `began` to `now`) as the player changed it, setting by
/// setting and key by key, so that one change on a new client does not
/// put its other settings and keys over the account's (granskning 0083,
/// fynd 2). Each of the three in the layout of `Menu::account_blob`; when
/// the server's is not, the page's as it is.
pub fn merge(began: &[u8], now: &[u8], server: &[u8]) -> Vec<u8> {
    let (Some((bm, bk)), Some((nm, nk)), Some((sm, sk))) =
        (parts(began), parts(now), parts(server))
    else {
        return if parts(server).is_some() {
            server.to_vec()
        } else {
            now.to_vec()
        };
    };
    let whole = |b: &[u8], n: &[u8], s: &[u8]| if n == b { s.to_vec() } else { n.to_vec() };
    // The settings: one byte each after the layout's version, then the
    // name with its length.
    const SETTINGS: usize = 11;
    let menu = if [bm, nm, sm]
        .iter()
        .all(|m| m.len() > SETTINGS && m[0] == bm[0])
    {
        let mut m = sm[..SETTINGS].to_vec();
        for i in 1..SETTINGS {
            if nm[i] != bm[i] {
                m[i] = nm[i];
            }
        }
        m.extend_from_slice(if nm[SETTINGS..] != bm[SETTINGS..] {
            &nm[SETTINGS..]
        } else {
            &sm[SETTINGS..]
        });
        m
    } else {
        whole(bm, nm, sm)
    };
    // The keys: the layout's version and the number of acts, then four
    // bytes an act.
    let keys = if bk.len() == nk.len()
        && bk.len() == sk.len()
        && bk.len() >= 2
        && bk[..2] == sk[..2]
        && bk[..2] == nk[..2]
    {
        let mut k = sk.to_vec();
        let mut at = 2;
        while at + 4 <= k.len() {
            if nk[at..at + 4] != bk[at..at + 4] {
                k[at..at + 4].copy_from_slice(&nk[at..at + 4]);
            }
            at += 4;
        }
        k
    } else {
        whole(bk, nk, sk)
    };
    let mut out = alloc::vec![1u8, menu.len() as u8];
    out.extend_from_slice(&menu);
    out.push(keys.len() as u8);
    out.extend_from_slice(&keys);
    out
}

/// The two parts of what is kept: the settings and the name, and the
/// keys; none for what is not in the layout.
fn parts(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let (&1, rest) = b.split_first()? else {
        return None;
    };
    let (&m, rest) = rest.split_first()?;
    let (menu, rest) = rest.split_at_checked(usize::from(m))?;
    let (&k, keys) = rest.split_first()?;
    (keys.len() == usize::from(k)).then_some((menu, keys))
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
    /// An open the server refused is tried once more (the nonce may have
    /// run out while the player answered the client), then no more
    /// (granskning 0083, fynd 5).
    refused: bool,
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
            refused: false,
            not_before: 0,
        }
    }

    /// Ask the server for a nonce.
    fn begin(&mut self, origin: &str, now: i64) {
        let url = alloc::format!("{origin}{NONCE_PATH}");
        self.step = match fetch_begin(Method::Post, &url, &[1]) {
            Ok(r) => Step::Nonce(r.0),
            Err(VyError::Rate) => Step::Later(now + AGAIN_MS),
            // Not yet let reach the server (SPEC-7.4.7), or never.
            Err(_) => Step::NoNet,
        };
    }

    /// The page may reach its server now: an account that waited for it
    /// begins.
    pub fn net_granted(&mut self, now: i64) {
        if self.step == Step::NoNet {
            self.step = Step::Later(now);
        }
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
                        confirm(&kept);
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
                    // The assertion does not hold here: once more, with a
                    // new nonce, and then no more.
                    (403, ..) => {
                        self.step = if self.refused {
                            Step::Off
                        } else {
                            Step::Later(now + SOON_MS)
                        };
                        self.refused = true;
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
                    200 => {
                        confirm(&self.sent);
                        Step::Open {
                            token,
                            saving: None,
                        }
                    }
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
