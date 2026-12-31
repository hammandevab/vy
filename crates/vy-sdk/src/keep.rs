//! What a page keeps for the one who plays: on the computer, in a form that
//! may change with the page, and a copy that goes with their Vy-ID.
//!
//! [`Saves`] writes a number before the bytes that says which form they are
//! in. A later page reads every form it knows, and one it does not know (the
//! player has been in a newer page, or the bytes are spoiled) is laid aside
//! and never written over: [`Saves::aside`] finds it again when it can be
//! read.
//!
//! [`Shelf`] keeps the same bytes under the player's account on the page's
//! own site, when that is an ID service (docs/identitet/README.md). It knows
//! which of the two has gone on since they were the same, and when both have
//! it asks the page and does nothing until it is told.
//!
//! ```ignore
//! const SAVES: Saves<Home> = Saves::new("home", 3, &[(1, from_1), (2, from_2)]);
//! // In init:
//! let (home, how) = SAVES.load();                    // a new one when there is none
//! // When something is done that is to be kept:
//! SAVES.save(&self.home)?;
//! // After a press on "Play on with Vy-ID", and in each frame:
//! self.shelf.begins(&SAVES);
//! if let Some(what) = self.shelf.frame(&SAVES, &mut self.home, dt_ms) { self.tells(what); }
//! // In event, before anything else:
//! if self.shelf.event(&event) { return true; }
//! ```
//!
//! The manifest asks for `storage`; for the shelf also for `net` to the
//! page's own site, and `identity`.

use alloc::string::String;
use alloc::vec::Vec;

use crate::wire::Wire;
use crate::{
    fetch_begin, fetch_read, id, state_delete, state_get, state_put, Event, Method, VyError,
};

/// Before the form's number: what is kept by something else is not read.
const MAGIC: [u8; 2] = *b"Vk";
/// So many that could not be read lie aside at most.
const ASIDE: usize = 4;

/// Reads a form of before, into what the page has now.
pub type Reads<T> = fn(&[u8]) -> Option<T>;

/// How `T` is kept: under which name, in which form, and how the forms of
/// before are read.
#[derive(Clone, Copy, Debug)]
pub struct Saves<T: 'static> {
    name: &'static str,
    form: u16,
    before: &'static [(u16, Reads<T>)],
}

/// Where what was loaded came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    /// It was there.
    Found,
    /// There was none: this is the first time, or nothing may be kept.
    New,
    /// There was one that this page cannot read. It lies aside under this
    /// name, and the player begins anew.
    LaidAside(String),
    /// There is one that this page cannot read, and no room to lay it aside.
    /// The player begins anew and nothing is kept: [`Saves::save`] says
    /// `Quota` rather than write over it. Tell them.
    Stays,
}

impl<T: Wire + Default> Saves<T> {
    /// `form` is the number of the form `T` is written in now: a new one each
    /// time `T`'s bytes change. `before` reads the older ones; keep a file of
    /// each in the page's tests, that has to be read for ever.
    pub const fn new(name: &'static str, form: u16, before: &'static [(u16, Reads<T>)]) -> Self {
        Saves { name, form, before }
    }

    /// `what` as it is kept.
    pub fn bytes(&self, what: &T) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&self.form.to_le_bytes());
        what.put(&mut out);
        out
    }

    /// Reads what [`Saves::bytes`] wrote, now or in a form of before.
    pub fn read(&self, bytes: &[u8]) -> Option<T> {
        let rest = bytes.strip_prefix(&MAGIC)?;
        let (form, rest) = rest.split_first_chunk::<2>()?;
        let form = u16::from_le_bytes(*form);
        if form == self.form {
            return T::from_bytes(rest);
        }
        let (_, reads) = self.before.iter().find(|(f, _)| *f == form)?;
        reads(rest)
    }

    /// What is kept, or a new one. One that cannot be read is laid aside
    /// first, so that nothing is lost by playing on.
    pub fn load(&self) -> (T, Loaded) {
        let Some(bytes) = get(self.name) else {
            // It may lie aside since a page that could not read it.
            return match self.aside().pop() {
                Some((name, what)) => {
                    if self.save(&what).is_ok() {
                        let _ = state_delete(&name);
                    }
                    (what, Loaded::Found)
                }
                None => (T::default(), Loaded::New),
            };
        };
        match self.read(&bytes) {
            Some(what) => {
                // The mark the shelf knows it by is of its bytes: with a new
                // form it is the same one still.
                let now = self.bytes(&what);
                if now != bytes && self.last() == mark(&bytes) {
                    self.knows(mark(&now));
                }
                (what, Loaded::Found)
            }
            None => (T::default(), self.lays_aside(&bytes)),
        }
    }

    /// Keeps it. What this page cannot read is never written over: it is laid
    /// aside first.
    ///
    /// # Errors
    ///
    /// What `state_put` says: `Denied` without the capability, `Quota` when
    /// there is no room for it, and also when there is none to lay aside what
    /// cannot be read. Then nothing is kept, and what was there is there.
    pub fn save(&self, what: &T) -> Result<(), VyError> {
        if let Some(there) = get(self.name) {
            if self.read(&there).is_none() && self.lays_aside(&there) == Loaded::Stays {
                return Err(VyError::Quota);
            }
        }
        state_put(self.name, &self.bytes(what))
    }

    /// The mark of what both this computer and the account had when they were
    /// last the same, 0 for never; see [`Shelf`].
    fn last(&self) -> u64 {
        get(&self.last_name())
            .and_then(|b| Some(u64::from_le_bytes(b.try_into().ok()?)))
            .unwrap_or(0)
    }

    fn knows(&self, mark: u64) {
        let _ = state_put(&self.last_name(), &mark.to_le_bytes());
    }

    fn last_name(&self) -> String {
        alloc::format!("{}.last", self.name)
    }

    /// Those that lie aside and that this page can read, with their names:
    /// to offer the player. [`state_delete`] takes one away.
    pub fn aside(&self) -> Vec<(String, T)> {
        (0..ASIDE)
            .map(|k| self.aside_name(k))
            .filter_map(|name| {
                let what = self.read(&get(&name)?)?;
                Some((name, what))
            })
            .collect()
    }

    /// One that was laid aside by an older page, when this one can read it and
    /// more has been done in it than in `now`: it is kept and goes on, and
    /// `now` lies aside instead. Call it after [`Saves::load`].
    ///
    /// The player was in a newer page, then in an older one that could not
    /// read what it had kept and began anew, and is in a newer one again.
    pub fn takes_up(&self, now: &T, more: impl Fn(&T, &T) -> bool) -> Option<T> {
        let better = self.aside().into_iter().filter(|(_, a)| more(a, now));
        let (name, on) = better.reduce(|best, a| if more(&a.1, &best.1) { a } else { best })?;
        let now = self.bytes(now);
        // One in which nothing has been done is nothing to keep: they would
        // fill all the places there are.
        let new = now == self.bytes(&T::default());
        let mut places = (0..ASIDE).map(|k| self.aside_name(k));
        let free = places.find(|p| get(p).is_none()).filter(|_| !new);
        if let Some(free) = &free {
            state_put(free, &now).ok()?;
        }
        self.save(&on).ok()?;
        if new || free.is_some() {
            let _ = state_delete(&name);
        } else {
            // No place is free: the two change places.
            let _ = state_put(&name, &now);
        }
        Some(on)
    }

    fn aside_name(&self, k: usize) -> String {
        alloc::format!("{}.aside{k}", self.name)
    }

    /// Lays `bytes` where nothing lies, if it does not lie aside already.
    fn lays_aside(&self, bytes: &[u8]) -> Loaded {
        for k in 0..ASIDE {
            let name = self.aside_name(k);
            match get(&name) {
                Some(there) if there == bytes => return Loaded::LaidAside(name),
                Some(_) => {}
                None => {
                    if state_put(&name, bytes).is_ok() {
                        return Loaded::LaidAside(name);
                    }
                    break;
                }
            }
        }
        Loaded::Stays
    }
}

/// All that is kept under `name`.
fn get(name: &str) -> Option<Vec<u8>> {
    let long = state_get(name, &mut []).ok()?;
    let mut out = alloc::vec![0; long];
    let got = state_get(name, &mut out).ok()?;
    (got == long).then_some(out)
}

/// What bytes are known again by: never 0, which is none.
fn mark(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    h.max(1)
}

/// Which of two to go on with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// They are the same.
    Same,
    /// The one here has gone on.
    Here,
    /// The one there has.
    There,
    /// Both have: only the player knows.
    Asks,
}

/// `here` and `there` are marks of what is kept, 0 for nothing, and `last`
/// the mark both had when they were last the same, 0 for never.
pub fn which(here: u64, there: u64, last: u64) -> Which {
    if here == there {
        Which::Same
    } else if there == 0 || there == last && last != 0 {
        Which::Here
    } else if here == 0 || here == last && last != 0 {
        Which::There
    } else {
        Which::Asks
    }
}

/// What the shelf wants the page to know.
#[derive(Clone, Debug, PartialEq)]
pub enum Tells<T> {
    /// The one there had gone on: `home` is it now. Draw anew.
    Took,
    /// Both have gone on. Show the player the two and say which with
    /// [`Shelf::chooses`]: nothing is written anywhere until then.
    Two {
        /// What lies under the account.
        there: T,
    },
    /// It does not go now, and this is why. The page plays on; what is done
    /// is kept on this computer.
    Not(Why),
}

/// Why nothing is kept under the account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// The player said no, or the client has no Vy-ID.
    NoId,
    /// The site keeps nothing, or `net` was not granted.
    NoShelf,
    /// What lies there is in a form this page cannot read: it is an older
    /// page than one the player has been in. Nothing is written over it.
    Newer,
    /// It is more than the service takes, 32 KiB.
    TooLarge,
}

/// Bytes of a nonce from the ID service, of a ticket, and of a part.
const NONCE: usize = 88;
const TICKET: usize = 32;
const PART: usize = 989;
const WHOLE: usize = 32 * 1024;
const VERSION: u8 = 1;
/// Between two times it is sent, and before it tries again when nothing
/// answers.
const EVERY_MS: u32 = 5_000;
const AGAIN_MS: u32 = 30_000;

#[derive(Clone, Debug, PartialEq)]
enum State {
    /// Nobody has asked, or it does not go.
    Off,
    Nonce(i32),
    Signs(i32, Vec<u8>),
    Opens(i32),
    /// It is open, and all that is to be is sent.
    Rests,
    /// Waits for the player to say which.
    Asks,
    /// Sends part `part` of `bytes`.
    Sends {
        request: i32,
        part: usize,
        bytes: Vec<u8>,
    },
}

/// The copy under the player's account. See the [module](self).
#[derive(Clone, Debug)]
pub struct Shelf {
    page: String,
    /// The site's address, asked for when the shelf opens and nowhere else: a
    /// page that never opens one need not ask for `net`.
    site: String,
    state: State,
    ticket: [u8; TICKET],
    /// The mark both had when they were the same, as the bytes are in this
    /// page's form.
    last: u64,
    /// What came from there and waits for the next frame or the player.
    came: Option<Vec<u8>>,
    there: Vec<u8>,
    /// Said by the player: the one here (true) or there.
    chosen: Option<bool>,
    tells: Option<Why>,
    waits: u32,
    /// It is to open again when it has waited: the ticket ran out, or
    /// somebody else has saved.
    anew: bool,
}

impl Shelf {
    /// A shelf that is not open. `page` is the page's name in its address on
    /// the site.
    pub fn new(page: &str) -> Self {
        Shelf {
            page: page.into(),
            site: String::new(),
            state: State::Off,
            ticket: [0; TICKET],
            last: 0,
            came: None,
            there: Vec::new(),
            chosen: None,
            tells: None,
            waits: 0,
            anew: false,
        }
    }

    /// Opens it. The client may ask the player who they are, so call it
    /// straight after a press that says so, and again at the next visit only
    /// if they said yes before ([`Shelf::has_been`]).
    pub fn begins<T: Wire + Default>(&mut self, saves: &Saves<T>) {
        if self.state != State::Off {
            return;
        }
        self.last = saves.last();
        self.site = crate::site::origin();
        self.asks_who();
    }

    /// Whether this computer has kept something there before: then the
    /// client does not ask again.
    pub fn has_been<T: Wire + Default>(&self, saves: &Saves<T>) -> bool {
        saves.last() != 0
    }

    /// Whether it is open.
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Rests | State::Asks | State::Sends { .. })
    }

    /// The player has said which: the one `here` or the one there.
    pub fn chooses(&mut self, here: bool) {
        if self.state == State::Asks {
            self.chosen = Some(here);
        }
    }

    /// A frame, `dt_ms` on. `home` is what the page has now: it is sent when
    /// it is another than what lies there, once in five seconds at most, and
    /// put in place of when the one there has gone on.
    pub fn frame<T: Wire + Default>(
        &mut self,
        saves: &Saves<T>,
        home: &mut T,
        dt_ms: u32,
    ) -> Option<Tells<T>> {
        self.waits = self.waits.saturating_sub(dt_ms);
        if let Some(why) = self.tells.take() {
            return Some(Tells::Not(why));
        }
        if self.anew && self.waits == 0 && self.state == State::Off {
            self.anew = false;
            self.asks_who();
            return None;
        }
        if let Some(there) = self.came.take() {
            return self.sees(saves, home, there);
        }
        if let Some(here) = self.chosen.take() {
            let there = core::mem::take(&mut self.there);
            self.state = State::Rests;
            if here {
                // It is to be sent, whatever lies there.
                self.last = 0;
                self.waits = 0;
                return None;
            }
            return self.takes(saves, home, &there);
        }
        if self.state == State::Rests && self.waits == 0 {
            let bytes = saves.bytes(home);
            let now = mark(&bytes);
            // One who has done nothing yet leaves nothing there.
            let new = self.last == 0 && now == mark(&saves.bytes(&T::default()));
            if now != self.last && !new {
                // What lies there is to lie here as well, or the next visit
                // takes what is older here for what has gone on.
                let _ = saves.save(home);
                self.sends(bytes, 0);
            }
        }
        None
    }

    /// What lies there has come.
    fn sees<T: Wire + Default>(
        &mut self,
        saves: &Saves<T>,
        home: &mut T,
        there: Vec<u8>,
    ) -> Option<Tells<T>> {
        // Marks are of the bytes in this page's form: that the page writes
        // another form now is nothing the player has done.
        let read = saves.read(&there);
        if read.is_none() && !there.is_empty() {
            self.state = State::Off;
            return Some(Tells::Not(Why::Newer));
        }
        let theirs = read.as_ref().map_or(0, |t| mark(&saves.bytes(t)));
        if self.last == mark(&there) {
            // As it was when both were the same, in the form of then.
            self.last = theirs;
        }
        let new = mark(&saves.bytes(&T::default()));
        let mine = match mark(&saves.bytes(home)) {
            // Nothing has been done here.
            m if m == new => 0,
            m => m,
        };
        match which(mine, theirs, self.last) {
            Which::Same | Which::Here => {
                if theirs == mine && mine != 0 {
                    self.remembers(saves, theirs);
                }
                None
            }
            Which::There => self.takes(saves, home, &there),
            Which::Asks => {
                self.state = State::Asks;
                self.there = there;
                read.map(|there| Tells::Two { there })
            }
        }
    }

    /// The one there is the one.
    fn takes<T: Wire + Default>(
        &mut self,
        saves: &Saves<T>,
        home: &mut T,
        there: &[u8],
    ) -> Option<Tells<T>> {
        *home = saves.read(there)?;
        let _ = saves.save(home);
        self.remembers(saves, mark(&saves.bytes(home)));
        Some(Tells::Took)
    }

    /// Both are the same now: `same` is the mark of them. It is kept only when
    /// this computer has it too. One whose storage is full or that may keep
    /// nothing has something older, and is to find that out the next time.
    fn remembers<T: Wire + Default>(&mut self, saves: &Saves<T>, same: u64) {
        self.last = same;
        if get(saves.name).is_some_and(|b| mark(&b) == same) {
            saves.knows(same);
        }
    }

    fn url(&self, what: &str) -> String {
        alloc::format!("{}/_vy/keep/{}/{what}", self.site, self.page)
    }

    fn asks_who(&mut self) {
        let url = alloc::format!("{}/_vy/id/nonce", self.site);
        self.state = match fetch_begin(Method::Post, &url, &[VERSION]) {
            Ok(request) => State::Nonce(request.0),
            Err(_) => self.not(Why::NoShelf),
        };
    }

    fn not(&mut self, why: Why) -> State {
        self.tells = Some(why);
        State::Off
    }

    /// Nothing answered: again in a while, without a word to the player.
    fn later(&mut self) -> State {
        (self.waits, self.anew) = (AGAIN_MS, true);
        State::Off
    }

    /// Sends part `part` of `bytes`, and after the last one it rests.
    fn sends(&mut self, bytes: Vec<u8>, part: usize) {
        if bytes.len() > WHOLE {
            self.state = self.not(Why::TooLarge);
            return;
        }
        let parts = bytes.len().div_ceil(PART).max(1);
        let from = part * PART;
        let mut body = Vec::with_capacity(3 + TICKET + PART);
        body.push(VERSION);
        body.extend_from_slice(&self.ticket);
        body.extend_from_slice(&[part as u8, parts as u8]);
        body.extend_from_slice(&bytes[from..bytes.len().min(from + PART)]);
        self.waits = EVERY_MS;
        self.state = match fetch_begin(Method::Post, &self.url("part"), &body) {
            Ok(request) => State::Sends {
                request: request.0,
                part,
                bytes,
            },
            Err(_) => State::Rests,
        };
    }

    /// Give it every event: `true` when it was its own.
    pub fn event<T: Wire + Default>(&mut self, saves: &Saves<T>, event: &Event<'_>) -> bool {
        match event {
            Event::FetchDone {
                request, status, ..
            } => self.answered(saves, *request, *status),
            Event::IdSigned { request, assertion } => self.signed(*request, *assertion),
            _ => false,
        }
    }

    fn answered<T: Wire + Default>(&mut self, saves: &Saves<T>, request: i32, status: i32) -> bool {
        let state = core::mem::replace(&mut self.state, State::Off);
        self.state = match state {
            State::Nonce(r) if r == request => {
                let said = body_of(request);
                match said.get(1..1 + NONCE).filter(|_| status == 200) {
                    Some(nonce) => match id::sign(nonce) {
                        Ok(r) => State::Signs(r, nonce.into()),
                        // One at a time: a table may be asking just now.
                        Err(VyError::Rate) => {
                            (self.waits, self.anew) = (1_000, true);
                            State::Off
                        }
                        Err(_) => self.not(Why::NoId),
                    },
                    None if status == 404 => self.not(Why::NoShelf),
                    None => self.later(),
                }
            }
            State::Opens(r) if r == request => {
                let said = body_of(request);
                let open = || {
                    let rest = said.strip_prefix(&[VERSION])?;
                    let (ticket, rest) = rest.split_first_chunk::<TICKET>()?;
                    let (long, rest) = rest.split_first_chunk::<2>()?;
                    let long = usize::from(u16::from_le_bytes(*long));
                    Some((*ticket, rest.get(..long)?.to_vec()))
                };
                match open().filter(|_| status == 200) {
                    Some((ticket, there)) => {
                        (self.ticket, self.came) = (ticket, Some(there));
                        State::Rests
                    }
                    None if matches!(status, 401 | 403) => self.not(Why::NoId),
                    None if status == 404 => self.not(Why::NoShelf),
                    None => self.later(),
                }
            }
            State::Sends {
                request: r,
                part,
                bytes,
            } if r == request => {
                body_of(request);
                match status {
                    200 if (part + 1) * PART < bytes.len() => {
                        self.sends(bytes, part + 1);
                        return true;
                    }
                    200 => {
                        self.remembers(saves, mark(&bytes));
                        State::Rests
                    }
                    413 => self.not(Why::TooLarge),
                    // Somebody else has saved, or the ticket has run out: see
                    // what lies there first.
                    403 | 412 => {
                        self.anew = true;
                        State::Off
                    }
                    // It is sent again from the beginning.
                    _ => {
                        self.waits = EVERY_MS;
                        State::Rests
                    }
                }
            }
            other => {
                self.state = other;
                return false;
            }
        };
        true
    }

    fn signed(&mut self, request: i32, assertion: Result<&[u8], VyError>) -> bool {
        let State::Signs(r, nonce) = &self.state else {
            return false;
        };
        if *r != request {
            return false;
        }
        let mut body = Vec::with_capacity(1 + NONCE + 512);
        body.push(VERSION);
        body.extend_from_slice(nonce);
        self.state = match assertion {
            Ok(assertion) => {
                body.extend_from_slice(assertion);
                match fetch_begin(Method::Post, &self.url("open"), &body) {
                    Ok(request) => State::Opens(request.0),
                    Err(_) => self.later(),
                }
            }
            Err(_) => self.not(Why::NoId),
        };
        true
    }
}

/// All of a request's answer; the host then lets go of it.
fn body_of(request: i32) -> Vec<u8> {
    let mut all = Vec::new();
    let mut some = [0u8; 1024];
    while let Ok(n @ 1..) = fetch_read(crate::api::Request(request), &mut some) {
        all.extend_from_slice(&some[..n]);
    }
    all
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
