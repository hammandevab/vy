//! A game at a table: alone, or with others in a room on the page's own
//! server, with the same rules and the same few calls.
//!
//! The rules are a [`Rules`], built into the page and into the room's module
//! (docs/multiplayer/README.md). A [`Table`] has the world, steps it sixty
//! times a second and, when there are others, does all that goes over the
//! wire: comes in, asks, goes over to the room's word, comes back when the
//! seat was lost, and says who the player is when the client may.
//!
//! ```ignore
//! // In init:
//! let table = Table::<Game, 4>::new("my-game");         // one plays alone from here on
//! // When the player wants others: any room, or the one with this code.
//! self.table.joins("", b"Bo")?;
//! // In each frame:
//! let mut pressed = core::mem::take(&mut self.pressed);
//! self.table.frame(dt, false, |_| Ask { go: self.go, leap: core::mem::take(&mut pressed) });
//! for what in self.table.news() { self.rewards(what); } // each thing that happened, once
//! self.draw(f, self.table.world(), self.table.me())?;
//! // In event, before anything else:
//! if self.table.event(&event) { return true; }
//! ```
//!
//! The manifest asks for `net` to the page's own site ([`crate::site`]), and
//! for `identity` when [`Table::says_who`] is to be used.

use alloc::string::String;
use alloc::vec::Vec;

use crate::room::{Heard, Link, Mirror, Now, Rules};
use crate::{fetch_begin, fetch_read, id, Event, Method, VyError};

/// So much of a stop in the page's frames is caught up with. After a longer
/// one the world goes on from where it was.
const CATCHES_UP: f32 = 0.1;
/// Seconds before one says who one is again, when nothing answered.
const SAYS_AGAIN: f32 = 3.0;
/// One who comes back to a full room asks again so many times, so many seconds
/// apart: the old seat is let go of within ten.
const RETURNS: u8 = 8;
const RETURN_AFTER: f32 = 1.5;
/// So many answers in a row that are no world, and one is out: a second of
/// them.
const BROKEN: u32 = 30;
/// Bytes of a room's ticket.
const TICKET: usize = 16;
/// Letters and digits of a room's code, at most.
const CODE: usize = 8;
/// Bytes of a nonce from the ID service.
const NONCE: usize = 88;

/// How it is at the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// One plays alone, and nothing goes over a wire.
    Alone,
    /// One is on the way in to a room. The world stands still.
    Joins,
    /// One is in a room.
    Plays,
    /// The room has not answered for a second: the world stands still until
    /// it does.
    Waits,
    /// It did not go, and one is at no table: [`Table::joins`] or
    /// [`Table::alone`] is next.
    Lost(Why),
}

/// Why one is not in a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The page may not reach its server: `net` was not granted.
    Denied,
    /// Nothing answers.
    Silent,
    /// The server has no room for more, or this one is full.
    Full,
    /// The site has no rooms for this page.
    NoRooms,
    /// The room speaks another version of the game: the page is to be loaded
    /// anew when this is the older.
    Version(u8),
    /// The seat was lost twice in a short while.
    Dropped,
    /// The same player has come to the room from another page, or another
    /// device, and has the seat's things there.
    Elsewhere,
    /// The room answers with what is no world: a number in it is not finite,
    /// or a field is not written ([`fits`](crate::room::fits) finds it in a
    /// test).
    Broken,
    /// The server answered something else, with this status.
    Status(i32),
}

enum State<R: Rules<N>, const N: usize> {
    Alone,
    /// The request to come in, if it is on its way.
    Joins(Option<i32>),
    /// In, with a ticket, but the room's world has not come.
    First,
    Plays(Mirror<R, N>),
    Lost(Why),
}

/// What has been done to say who the player is.
enum Says {
    Nothing,
    /// Wants to, as soon as one is in and so many seconds have gone.
    Wants(f32),
    Nonce(i32),
    Signs(i32, Vec<u8>),
    Tells(i32),
    /// The room knows.
    Said,
}

/// A game's world, and who is at it. See the [module](self).
pub struct Table<R: Rules<N>, const N: usize> {
    /// Under which name the site has the page, and the site's address: asked
    /// for when one joins and nowhere else, so that a page that never does has
    /// no address in it and need not ask for `net`.
    page: String,
    site: String,
    world: R::World,
    me: usize,
    state: State<R, N>,
    link: Link,
    /// Requests to come in that nobody waits for any more: what they give is
    /// given back.
    quits: Vec<i32>,
    /// Signatures of a seat one no longer has.
    signs: Vec<i32>,
    /// Answers in a row that are no world.
    broken: u32,
    /// Seconds before one asks to come in again, and how many times yet: one
    /// who comes back may find the room full of their own old seat.
    waits: f32,
    tries: u8,
    /// Orders that were given when the seat was lost.
    undone: Vec<R::Order>,
    ticket: [u8; TICKET],
    code: String,
    hello: Vec<u8>,
    /// What the room knows this page again by.
    who: u64,
    says: Says,
    /// Steps not yet taken, less than one.
    part: f32,
    news: Vec<R::News>,
    /// What had happened when one played alone and last asked.
    last: u32,
}

impl<R: Rules<N>, const N: usize> Table<R, N> {
    /// A table one sits at alone. `page` is the page's name in its address
    /// on the site: `my-game` for `vy://games.example/my-game`.
    pub fn new(page: &str) -> Self {
        let mut table = Table {
            page: page.into(),
            site: String::new(),
            world: R::opens(0),
            me: 0,
            state: State::Alone,
            link: Link::default(),
            quits: Vec::new(),
            signs: Vec::new(),
            broken: 0,
            waits: 0.0,
            tries: 0,
            undone: Vec::new(),
            ticket: [0; TICKET],
            code: String::new(),
            hello: Vec::new(),
            who: 0,
            says: Says::Nothing,
            part: 0.0,
            news: Vec::new(),
            last: 0,
        };
        table.alone(0, &[]);
        table
    }

    /// Begins anew, alone, with this chance and this hello. Whoever was in a
    /// room leaves it.
    pub fn alone(&mut self, seed: u64, hello: &[u8]) {
        self.leaves();
        self.world = R::opens(seed);
        self.me = 0;
        R::joins(&mut self.world, 0, hello, None);
        self.last = R::count(&self.world);
        self.news.clear();
        self.part = 0.0;
        self.state = State::Alone;
    }

    /// Goes to a room: the one with this code, which is made when there is
    /// none, or with no code the fullest open one that has a seat. `hello` is
    /// what the rules are told of the player, a name most often. What has
    /// been done alone is left behind.
    ///
    /// `Arg` for a code that is not eight letters and digits at most.
    pub fn joins(&mut self, code: &str, hello: &[u8]) -> Result<(), VyError> {
        if code.len() > CODE || !code.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(VyError::Arg);
        }
        self.leaves();
        self.hello = hello.into();
        self.code = code.into();
        self.site = crate::site::origin();
        if self.who == 0 {
            // Its own, for as long as the page lives: the room gives back
            // what was left behind to the page that says it.
            let mut drawn = [0; 8];
            crate::random(&mut drawn)?;
            self.who = u64::from_le_bytes(drawn).max(1);
        }
        self.link.begins();
        (self.waits, self.tries) = (0.0, 0);
        self.enters();
        Ok(())
    }

    fn url(&self, what: &str) -> String {
        alloc::format!("{}/_vy/room/{}/{what}", self.site, self.page)
    }

    /// Comes in when nothing is in the way: one who asked twice waits for the
    /// first answer, for the two may get there in any order.
    fn enters(&mut self) {
        if self.quits.is_empty() && self.waits <= 0.0 {
            self.comes_in();
        } else {
            self.state = State::Joins(None);
        }
    }

    fn comes_in(&mut self) {
        let mut body = Vec::with_capacity(17 + self.hello.len());
        body.push(self.code.len() as u8);
        body.extend_from_slice(self.code.as_bytes());
        body.extend_from_slice(&self.who.to_le_bytes());
        body.extend_from_slice(&self.hello);
        self.state = match fetch_begin(Method::Post, &self.url("join"), &body) {
            Ok(request) => State::Joins(Some(request.0)),
            Err(VyError::Denied) => State::Lost(Why::Denied),
            // Too many requests at once: again in the next frame.
            Err(VyError::Rate) => State::Joins(None),
            Err(_) => State::Lost(Why::NoRooms),
        };
    }

    /// Goes out of the room, if one is in one: the others see it at once. The
    /// world is as it was seen last, and no longer steps.
    pub fn leaves(&mut self) {
        match self.state {
            State::First | State::Plays(_) => {
                self.gives_back(self.ticket);
                self.state = State::Lost(Why::Dropped);
            }
            State::Joins(Some(request)) => {
                // It may be on its way in: then it goes out again at once.
                self.quits.push(request);
                self.state = State::Lost(Why::Dropped);
            }
            _ => {}
        }
        self.link.begins();
        self.unsaid();
    }

    /// Lets go of the seat of `ticket`. If it does not get there the room does
    /// by itself, in a while.
    fn gives_back(&mut self, ticket: [u8; TICKET]) {
        if let Ok(request) = fetch_begin(Method::Post, &self.url("leave"), &ticket) {
            self.link.passes(request.0);
        }
    }

    /// Another seat is another place to say who one is.
    fn unsaid(&mut self) {
        match &self.says {
            Says::Nothing => return,
            Says::Nonce(request) | Says::Tells(request) => self.link.passes(*request),
            Says::Signs(request, _) => self.signs.push(*request),
            _ => {}
        }
        self.says = Says::Wants(0.0);
    }

    /// It did not go this time, for nothing the player has done: again.
    fn says_again(&mut self) {
        self.says = Says::Wants(SAYS_AGAIN);
    }

    /// Lets the room know whose account the player has (Vy-ID): the server
    /// sees to it, and the rules are told ([`Rules::knows`]). The client asks
    /// the player the first time, so call it in the press on a button that
    /// says so. Without `identity` nothing comes of it.
    pub fn says_who(&mut self) {
        if matches!(self.says, Says::Nothing) {
            self.says = Says::Wants(0.0);
        }
    }

    /// Whether the room knows whose account it is.
    pub fn is_known(&self) -> bool {
        matches!(self.says, Says::Said)
    }

    /// The world, as it is to be shown: in a room the page's own guess, a
    /// little ahead of the room.
    pub fn world(&self) -> &R::World {
        &self.world
    }

    /// Makes the world as `f` leaves it, for a picture, a test or one who
    /// tries the game out: life back, the next place, a guard beaten. Only
    /// alone; false in a room, whose world is the room's.
    pub fn alters(&mut self, f: impl FnOnce(&mut R::World)) -> bool {
        let alone = matches!(self.state, State::Alone);
        if alone {
            f(&mut self.world);
        }
        alone
    }

    /// The seat that is this player's.
    pub fn me(&self) -> usize {
        self.me
    }

    /// How it is at the table.
    pub fn seat(&self) -> Seat {
        match &self.state {
            State::Alone => Seat::Alone,
            State::Joins(_) | State::First => Seat::Joins,
            State::Plays(m) if m.ahead() >= crate::room::ASKS => Seat::Waits,
            State::Plays(_) => Seat::Plays,
            State::Lost(why) => Seat::Lost(*why),
        }
    }

    /// The room's code, for a friend to come to the same: empty when one is
    /// in none.
    pub fn code(&self) -> &str {
        match self.state {
            State::First | State::Plays(_) => &self.code,
            _ => "",
        }
    }

    /// How far it is to the next step, 0 to 1: what moves fast is drawn so
    /// much further on than the world has it.
    pub fn part(&self) -> f32 {
        self.part
    }

    /// Asks for something once ([`Rules::does`]). False when it was not
    /// taken: too many wait, or one is at no table.
    pub fn order(&mut self, order: R::Order) -> bool {
        match &mut self.state {
            State::Alone => {
                R::does(&mut self.world, self.me, order);
                true
            }
            State::Plays(mirror) => mirror.order(order),
            _ => false,
        }
    }

    /// The orders that were on their way when the seat was lost, since this was
    /// last asked. Whether the room did them nobody knows, so they are not
    /// given again by themselves: look at the world, or ask the player.
    pub fn undone(&mut self) -> Vec<R::Order> {
        core::mem::take(&mut self.undone)
    }

    /// What has happened since this was last asked, each thing once: give
    /// rewards and save from this, and not from what the world tells of,
    /// which in a room is a guess that may change.
    pub fn news(&mut self) -> Vec<R::News> {
        core::mem::take(&mut self.news)
    }

    /// One frame, `dt` seconds after the last: the world's steps, each with
    /// what `ask` gives for it, and all that goes over the wire. Give what
    /// was pressed in one ask alone, and keep it until it has been asked for:
    /// a screen with more than sixty pictures a second has frames without a
    /// step, in which `ask` is not called. `loads` while a place is read in and
    /// nothing is played: the world stands still, and the seat is kept.
    ///
    /// When the room has put the page's guess right, the world as it was and
    /// as it is are handed back, for what is to slide to its place instead of
    /// leaping there ([`Slide`](crate::room::Slide)).
    pub fn frame(
        &mut self,
        dt: f32,
        loads: bool,
        mut ask: impl FnMut(&R::World) -> R::Ask,
    ) -> Option<R::World> {
        let dt = dt.clamp(0.0, 1.0);
        let was = self.wire(dt, loads);
        if loads {
            return was;
        }
        self.part += dt.min(CATCHES_UP) * R::HZ as f32;
        while self.part >= 1.0 {
            self.part -= 1.0;
            match &mut self.state {
                State::Alone => {
                    let mut asks = [R::Ask::default(); N];
                    asks[self.me] = ask(&self.world);
                    R::step(&mut self.world, &asks);
                    let count = R::count(&self.world);
                    if count < self.last {
                        self.last = 0;
                    }
                    R::news(&self.world, self.last, &mut self.news);
                    self.last = count;
                }
                State::Plays(mirror) => {
                    let ask = ask(&self.world);
                    if !mirror.step(&mut self.world, ask) {
                        // Silent for a second: no use in going on.
                        self.part = 0.0;
                    }
                }
                _ => self.part = 0.0,
            }
        }
        was
    }

    /// What goes over the wire in a frame.
    fn wire(&mut self, dt: f32, loads: bool) -> Option<R::World> {
        match &mut self.state {
            State::Joins(None) => {
                self.waits -= dt;
                self.enters();
                return None;
            }
            State::First | State::Plays(_) => {}
            _ => return None,
        }
        match self.link.frame(dt, loads) {
            Now::Nothing => {}
            Now::Ask => self.asks(),
            back => self.comes_back(back),
        }
        if let Says::Wants(wait) = &mut self.says {
            *wait -= dt;
            if *wait <= 0.0 {
                // A nonce is a request like any other.
                let url = alloc::format!("{}/_vy/id/nonce", self.site);
                self.says = match fetch_begin(Method::Post, &url, &[1]) {
                    Ok(request) => Says::Nonce(request.0),
                    Err(VyError::Rate) => Says::Wants(0.0),
                    Err(_) => Says::Nothing,
                };
            }
        }
        let State::Plays(mirror) = &mut self.state else {
            return None;
        };
        let some = mirror.some();
        mirror.catches(&mut self.world, some)
    }

    fn asks(&mut self) {
        let question = match &self.state {
            State::Plays(mirror) => mirror.question(),
            _ => Mirror::<R, N>::first(),
        };
        let mut body = Vec::with_capacity(TICKET + question.len());
        body.extend_from_slice(&self.ticket);
        body.extend_from_slice(&question);
        if let Ok(request) = fetch_begin(Method::Post, &self.url("sync"), &body) {
            self.link.sent(request.0);
        }
    }

    /// The seat is gone. The page goes back by itself, but not again and
    /// again.
    fn comes_back(&mut self, now: Now) {
        self.unsaid();
        if let State::Plays(mirror) = &mut self.state {
            self.undone.append(&mut mirror.undone());
        }
        match now {
            Now::Return => {
                // The server may not have seen that the old one is left.
                self.gives_back(self.ticket);
                (self.waits, self.tries) = (0.0, RETURNS);
                self.enters();
            }
            _ => self.state = State::Lost(Why::Dropped),
        }
    }

    /// Whether `event` was the table's: the answer to something it asked.
    /// Hand it every event first.
    pub fn event(&mut self, event: &Event<'_>) -> bool {
        match event {
            Event::FetchDone {
                request, status, ..
            } => self.answered(*request, *status),
            Event::IdSigned { request, assertion } => self.signed(*request, *assertion),
            _ => false,
        }
    }

    fn answered(&mut self, request: i32, status: i32) -> bool {
        if self.link.was(request) {
            body_of(request);
            return true;
        }
        if let Some(k) = self.quits.iter().position(|q| *q == request) {
            self.quits.swap_remove(k);
            let said = body_of(request);
            if let Some((ticket, _)) = said.split_first_chunk::<TICKET>().filter(|_| status == 200)
            {
                self.gives_back(*ticket);
            }
            return true;
        }
        if matches!(self.state, State::Joins(Some(r)) if r == request) {
            self.came_in(status, &body_of(request));
            return true;
        }
        match self.says {
            Says::Nonce(r) if r == request => {
                self.nonce(status, &body_of(request));
                return true;
            }
            Says::Tells(r) if r == request => {
                body_of(request);
                match status {
                    200 => self.says = Says::Said,
                    s if passing(s) => self.says_again(),
                    // A refusal is no use to repeat: one plays on as a guest.
                    _ => self.says = Says::Nothing,
                }
                return true;
            }
            _ => {}
        }
        let Some(now) = self.link.answered(request, status) else {
            return false;
        };
        let word = body_of(request);
        match now {
            Now::Nothing if status == 200 => self.hears(&word),
            Now::Nothing => {}
            back => self.comes_back(back),
        }
        true
    }

    fn came_in(&mut self, status: i32, said: &[u8]) {
        let seat = (|| {
            let (ticket, rest) = said.split_first_chunk::<TICKET>()?;
            let (_seat, rest) = rest.split_first()?;
            let (n, code) = rest.split_first()?;
            let code = core::str::from_utf8(code.get(..usize::from(*n))?).ok()?;
            Some((*ticket, String::from(code)))
        })();
        self.state = match (status, seat) {
            (200, Some((ticket, code))) => {
                (self.ticket, self.code) = (ticket, code);
                State::First
            }
            (404, _) => State::Lost(Why::NoRooms),
            (503, _) if self.tries > 0 => {
                self.tries -= 1;
                self.waits = RETURN_AFTER;
                State::Joins(None)
            }
            (503, _) => State::Lost(Why::Full),
            (s, _) if s < 0 => State::Lost(Why::Silent),
            (s, _) => State::Lost(Why::Status(s)),
        };
    }

    fn hears(&mut self, word: &[u8]) {
        let refused = match &mut self.state {
            State::First => match Mirror::new(word) {
                Ok((mirror, world)) => {
                    self.broken = 0;
                    self.me = mirror.me;
                    self.world = world;
                    self.part = 0.0;
                    self.state = State::Plays(mirror);
                    return;
                }
                Err(why) => why,
            },
            State::Plays(mirror) => {
                let heard = mirror.hears(word);
                self.news.append(&mut mirror.news());
                heard
            }
            _ => return,
        };
        self.broken = match refused {
            Heard::Broken => self.broken + 1,
            _ => 0,
        };
        let why = match refused {
            Heard::Version(v) => Why::Version(v),
            Heard::Gone => Why::Elsewhere,
            Heard::Broken if self.broken >= BROKEN => Why::Broken,
            _ => return,
        };
        self.broken = 0;
        self.leaves();
        self.state = State::Lost(why);
    }

    fn nonce(&mut self, status: i32, said: &[u8]) {
        // A byte for its version, and the nonce.
        let Some(nonce) = said.get(1..1 + NONCE).filter(|_| status == 200) else {
            if passing(status) {
                self.says_again();
            } else {
                self.says = Says::Nothing;
            }
            return;
        };
        match id::sign(nonce) {
            Ok(request) => self.says = Says::Signs(request, nonce.into()),
            // One at a time: something else of the page's is being signed.
            Err(VyError::Rate) => self.says_again(),
            Err(_) => self.says = Says::Nothing,
        }
    }

    fn signed(&mut self, request: i32, assertion: Result<&[u8], VyError>) -> bool {
        if let Some(k) = self.signs.iter().position(|s| *s == request) {
            self.signs.swap_remove(k);
            return true;
        }
        let Says::Signs(r, nonce) = &self.says else {
            return false;
        };
        if *r != request {
            return false;
        }
        let mut body = Vec::with_capacity(TICKET + NONCE + 512);
        body.extend_from_slice(&self.ticket);
        body.extend_from_slice(nonce);
        match assertion {
            Ok(assertion) => {
                body.extend_from_slice(assertion);
                match fetch_begin(Method::Post, &self.url("who"), &body) {
                    Ok(request) => self.says = Says::Tells(request.0),
                    Err(_) => self.says_again(),
                }
            }
            // The identity's own service did not answer.
            Err(VyError::Net) => self.says_again(),
            Err(_) => self.says = Says::Nothing,
        }
        true
    }
}

/// Whether a request that was answered so is worth making again: nothing
/// answered, or the server had too much to do.
fn passing(status: i32) -> bool {
    status < 0 || matches!(status, 429 | 500..=599)
}

/// All of a request's answer; the host then lets go of it.
fn body_of(request: i32) -> Vec<u8> {
    let mut all = Vec::new();
    let mut some = [0u8; 1024];
    // `Err` is a request without a body to read, closed already.
    while let Ok(n @ 1..) = fetch_read(crate::api::Request(request), &mut some) {
        all.extend_from_slice(&some[..n]);
    }
    all
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
