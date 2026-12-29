//! A game on several pages: the server's [`Room`], each page's [`Mirror`] of
//! it, and the [`Link`] that says when to ask. Nothing here knows of Vy, of
//! HTTP or of a game: the game is a [`Rules`], built into both the page and
//! the room's module.
//!
//! - The room has the world and steps it as time goes. A page steps the same
//!   world ahead with what its own player asks for, so that a key is seen at
//!   once. When the room answers, the page goes over to the room's world and
//!   takes its own steps that the room had not used again on top of it.
//! - Asks are numbered and said again until they are used: a question that is
//!   lost costs time and never a press.
//! - An order (something for all, asked for once) is numbered too, and is in
//!   each question until the room says that it has heard it: it is done once.
//! - What *happened* is told twice: at once in the page's own world, which is
//!   a guess, and through [`Mirror::news`], which is the room's word and comes
//!   once each. Give rewards, sounds that must not repeat and savings from the
//!   second only.
//! - Who goes out and comes in again gets back what [`Rules::leaves`] kept, so
//!   that no one gets whole, or wins again, by the door.
//!
//! The whole world is in each answer: a room's may be 64 KiB
//! (`vy_room::Limits`), and one of a few kilobytes is what a wire likes. A
//! step must come to the same bits on both sides: no `std` sine, no clock, no
//! list whose order is the machine's.

use alloc::collections::VecDeque;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::math::sqrt;
use crate::wire::{Reader, Wire};

/// The most asks a page is ahead with: a second of them. Then it stands still.
pub const ASKS: usize = 60;
/// The most bytes of a question (`vy_room::Limits::ask_bytes`).
pub const QUESTION: usize = 512;
/// The most bytes of an order: with it there is room for half a second of asks.
pub const ORDER: usize = 256;
/// The most bytes of an answer (`vy_room::Limits`): a room whose world is more
/// is closed for everyone in it.
pub const ANSWER: usize = 64 * 1024;
/// The most steps a room takes at once: a room no one has asked has not gone on.
const AT_ONCE: i64 = 30;
/// So many asks of a seat may wait before two are made one.
const WAIT: usize = 12;
/// So many orders of a page wait at most.
const ORDERS: usize = 16;
/// So many who have gone out are remembered.
const GONE: usize = 16;
/// In place of a seat's number: it is no one's any more.
const NOBODY: u8 = 255;
/// Ms without a question after which a seat is one that somebody left.
const SILENT: i64 = 1_500;

/// A game, the same code on both ends. `N` is how many may play.
pub trait Rules<const N: usize> {
    /// What both ends speak. Another number, another game: raise it with
    /// every change of what a step does or of what goes over the wire.
    const VERSION: u8;
    /// Steps a second.
    const HZ: i64 = 60;
    /// All there is of the game, exactly: read back from its bytes it takes
    /// the very same steps.
    type World: Wire;
    /// What a player asks of one step: held things and presses. Always as
    /// many bytes.
    type Ask: Wire + Copy + Default;
    /// Something asked for once: a trade, a name, the next level.
    type Order: Wire + Clone;
    /// Something that has happened.
    type News;
    /// What is remembered of who goes out.
    type Kept;

    /// The world of a new room. `seed` is all the chance it will ever have.
    fn opens(seed: u64) -> Self::World;
    /// Whether each page is told what the others ask for just now, so that it
    /// can guess how they go on: false in a game where that is a secret, and
    /// see [`Rules::put_world`].
    const TELLS_ASKS: bool = true;
    /// One step. No clock, no chance but what is in the world.
    ///
    /// What is asked is whatever somebody sent: any number an `Ask` can hold.
    /// See to it that no ask makes a number that is not finite or a list that
    /// never ends: the world is then one that no page can read, for everyone
    /// in the room. [`fits`] says so in a test.
    fn step(world: &mut Self::World, asks: &[Self::Ask; N]);
    /// Someone comes in to `seat`. `hello` is what their page says of them,
    /// a name most often, and `back` what [`Rules::leaves`] kept when they
    /// went out.
    fn joins(world: &mut Self::World, seat: usize, hello: &[u8], back: Option<Self::Kept>);
    /// The one in `seat` goes out, or has been silent for too long.
    fn leaves(world: &mut Self::World, seat: usize) -> Self::Kept;
    /// The server has seen who is in `seat` (Vy-ID). `back` is what was kept
    /// of that account, whatever its page said when it came in: give it back
    /// as [`Rules::joins`] does, or one is whole again by saying who one is.
    fn knows(world: &mut Self::World, seat: usize, account: &Account, back: Option<Self::Kept>);
    /// The room does an order. It checks whether that seat may.
    fn does(world: &mut Self::World, seat: usize, order: Self::Order);

    /// What is still asked for when no new ask has come: what is held stays,
    /// what was pressed is not pressed again.
    fn held(ask: Self::Ask) -> Self::Ask;
    /// What is asked for by one who has said nothing for a quarter of a second:
    /// nobody holds a key down over a wire that is broken. A game whose ask
    /// has more than keys in it, the way one looks, keeps that.
    fn released(_held: Self::Ask) -> Self::Ask {
        Self::Ask::default()
    }
    /// Two steps' asks as one: the later's way, and what was pressed in
    /// either.
    fn both(first: Self::Ask, then: Self::Ask) -> Self::Ask;
    /// Whether `new` says the same thing anew, so that `old` need not be
    /// sent.
    fn replaces(_old: &Self::Order, _new: &Self::Order) -> bool {
        false
    }
    /// The number of the last thing that has happened, from 1; it only grows
    /// while the world is the same, and begins again with a new one.
    fn count(world: &Self::World) -> u32;
    /// Those with a number above `after` that the world still tells of.
    fn news(world: &Self::World, after: u32, out: &mut Vec<Self::News>);

    /// The world as the player in `seat` is told it: all of it, or for a game
    /// with something hidden, all but what that one may not know.
    fn put_world(world: &Self::World, _seat: usize, out: &mut Vec<u8>) {
        world.put(out);
    }
    /// What the room is, for a list of rooms, in the game's own bytes: 32 at
    /// most. Nothing from the start.
    fn info(_world: &Self::World, _out: &mut Vec<u8>) {}
}

/// A player's account, as the server has seen to it (Vy-ID).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Account {
    /// The same every time, in the client and in a browser: what to keep
    /// things under.
    pub id: [u8; 16],
    /// What to show. It may be changed, and two may have the same.
    pub name: String,
}

/// Whom something is kept for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Who {
    No,
    /// A number the page made up. It is the page's own word.
    Said(u64),
    Account([u8; 16]),
}

#[derive(Clone, Debug)]
struct Seat<A> {
    who: Who,
    /// The number its page said when it came in, whoever it is seen to be.
    said: u64,
    /// Somebody else has what was in it: it is only here until the server
    /// lets go of it.
    empty: bool,
    /// When its page last asked anything, ms.
    asked: i64,
    /// Answers it has been given: they may come in another order.
    answers: u32,
    /// Steps since an ask of its own was used.
    idle: i64,
    /// The account the server has seen, and when it did.
    known: Option<(Account, i64)>,
    /// Asks not yet used, with their numbers.
    waits: VecDeque<(u32, A)>,
    last: A,
    done: u32,
    /// The fewest that have waited in this while, and how long it is.
    fewest: usize,
    lately: i64,
    /// The number of the last order done.
    order: u8,
}

/// The server's end.
pub struct Room<R: Rules<N>, const N: usize> {
    /// The truth.
    pub world: R::World,
    seats: [Option<Seat<R::Ask>>; N],
    due: i64,
    tick: u32,
    gone: VecDeque<(Who, R::Kept)>,
}

impl<R: Rules<N>, const N: usize> Room<R, N> {
    /// A room with this world and no one in it.
    pub fn new(world: R::World) -> Self {
        Room {
            world,
            seats: core::array::from_fn(|_| None),
            due: 0,
            tick: 0,
            gone: VecDeque::new(),
        }
    }

    /// Someone comes in at `now`: their seat, or `None` when it is full.
    /// `who` is what the page says to be known again by, a number it has
    /// drawn and keeps to itself; 0 is no one. What an account owns goes by
    /// [`Room::knows`] instead.
    ///
    /// One who comes again while their old seat is still held, for the server
    /// has not seen yet that they are gone, gets what is in that one.
    pub fn joins(&mut self, now: i64, who: u64, hello: &[u8]) -> Option<usize> {
        self.advance(now);
        let seat = self.seats.iter().position(Option::is_none)?;
        let said = who;
        let who = if who == 0 { Who::No } else { Who::Said(who) };
        if said != 0 {
            let old = |s: &Seat<R::Ask>| s.said == said && !s.empty;
            if let Some(old) = self.seats.iter().position(|s| s.as_ref().is_some_and(old)) {
                self.empties(old);
            }
        }
        let back = self.kept(who);
        self.seats[seat] = Some(Seat {
            who,
            said,
            empty: false,
            asked: now,
            answers: 0,
            idle: 0,
            known: None,
            waits: VecDeque::new(),
            last: R::Ask::default(),
            done: 0,
            fewest: usize::MAX,
            lately: 0,
            order: 0,
        });
        R::joins(&mut self.world, seat, hello, back);
        Some(seat)
    }

    /// What was kept of `who`, once.
    fn kept(&mut self, who: Who) -> Option<R::Kept> {
        let known = self
            .gone
            .iter()
            .position(|g| who != Who::No && g.0 == who)?;
        self.gone.remove(known).map(|g| g.1)
    }

    /// Keeps what is in `seat`, and leaves the seat empty.
    fn empties(&mut self, seat: usize) {
        let Some(s) = self.seats.get_mut(seat).and_then(Option::as_mut) else {
            return;
        };
        if core::mem::replace(&mut s.empty, true) {
            return;
        }
        let (who, asked) = (s.who, s.asked);
        s.waits.clear();
        let kept = R::leaves(&mut self.world, seat);
        // One who loaded the page anew so quickly that the seat they left did
        // not look left yet: what was in it is theirs, where they are now.
        let after = |s: &Option<Seat<R::Ask>>| {
            let new = s.as_ref().filter(|s| s.who == who && !s.empty)?;
            let (account, at) = new.known.as_ref()?;
            (*at >= asked).then(|| account.clone())
        };
        let found = self.seats.iter().enumerate();
        if let Some((new, account)) = found.filter_map(|(k, s)| Some((k, after(s)?))).next() {
            return R::knows(&mut self.world, new, &account, Some(kept));
        }
        if who == Who::No {
            return;
        }
        // One for each: the last.
        self.gone.retain(|g| g.0 != who);
        if self.gone.len() >= GONE {
            // What a page said is worth less than what the server has seen: it
            // costs nobody anything to say many numbers.
            let said = |g: &(Who, R::Kept)| matches!(g.0, Who::Said(_));
            let first = self.gone.iter().position(said).unwrap_or(0);
            self.gone.remove(first);
        }
        self.gone.push_back((who, kept));
    }

    /// The server has seen whose account the player in `seat` has. What is
    /// kept of them from now on is the account's, and no page can ask for it
    /// by saying a number.
    ///
    /// Another seat of the same account that has been silent for a while is
    /// the one they left behind, as when a page is loaded anew. One that plays
    /// is another device's, and stays.
    pub fn knows(&mut self, now: i64, seat: usize, account: &Account) {
        self.advance(now);
        let Some(s) = self.seats.get_mut(seat).and_then(Option::as_mut) else {
            return;
        };
        if s.empty {
            return;
        }
        let who = Who::Account(account.id);
        s.who = who;
        s.known = Some((account.clone(), now));
        let left = |(k, s): (usize, &Option<Seat<R::Ask>>)| {
            let old = s.as_ref()?;
            let silent = now - old.asked > SILENT;
            (k != seat && old.who == who && !old.empty && silent).then_some(k)
        };
        if let Some(old) = self.seats.iter().enumerate().find_map(left) {
            // It gives what it has to this one.
            return self.empties(old);
        }
        let back = self.kept(who);
        R::knows(&mut self.world, seat, account, back);
    }

    /// The one in `seat` goes out at `now`.
    pub fn leaves(&mut self, now: i64, seat: usize) {
        self.advance(now);
        self.empties(seat);
        if let Some(s) = self.seats.get_mut(seat) {
            *s = None;
        }
    }

    /// The world up to `now`, in ms since the room was opened.
    pub fn advance(&mut self, now: i64) {
        let due = now.max(0) * R::HZ / 1000;
        let steps = (due - self.due).max(0);
        self.due = self.due.max(due);
        if self.seats.iter().all(Option::is_none) {
            return;
        }
        for _ in 0..steps.min(AT_ONCE) {
            let mut asks = [R::Ask::default(); N];
            for (ask, seat) in asks.iter_mut().zip(&mut self.seats) {
                if let Some(seat) = seat.as_mut().filter(|s| !s.empty) {
                    *ask = Self::next(seat);
                }
            }
            R::step(&mut self.world, &asks);
            self.tick = self.tick.wrapping_add(1);
        }
    }

    /// The ask for the next step. One that has not come is what is held since
    /// the last, for a quarter of a second: after that nobody holds it. When some have waited for a second without need two become
    /// one, so that no one plays longer behind than the wire is slow.
    fn next(seat: &mut Seat<R::Ask>) -> R::Ask {
        let Some((n, mut ask)) = seat.waits.pop_front() else {
            seat.fewest = 0;
            seat.idle += 1;
            seat.last = if seat.idle > R::HZ / 4 {
                R::released(seat.last)
            } else {
                R::held(seat.last)
            };
            return seat.last;
        };
        seat.idle = 0;
        seat.done = n;
        seat.fewest = seat.fewest.min(seat.waits.len());
        seat.lately += 1;
        let idle = seat.lately >= R::HZ && seat.fewest >= 2;
        if seat.lately >= R::HZ {
            (seat.lately, seat.fewest) = (0, usize::MAX);
        }
        if idle || seat.waits.len() > WAIT {
            if let Some((n, then)) = seat.waits.pop_front() {
                ask = R::both(ask, then);
                seat.done = n;
            }
        }
        seat.last = ask;
        ask
    }

    /// What the page in `seat` sent, and the answer in `out`. A question that
    /// cannot be read changes nothing after the place it breaks at.
    pub fn sync(&mut self, now: i64, seat: usize, question: &[u8], out: &mut Vec<u8>) {
        let order = self.heard(seat, question).flatten();
        self.advance(now);
        if let Some(s) = self.seats.get_mut(seat).and_then(Option::as_mut) {
            s.asked = now;
            s.answers = s.answers.wrapping_add(1);
        }
        if let Some(order) = order {
            R::does(&mut self.world, seat, order);
        }
        out.clear();
        out.push(R::VERSION);
        if matches!(self.seats.get(seat), Some(Some(s)) if s.empty) {
            // Somebody else has what was in it: go away.
            out.push(NOBODY);
            return;
        }
        out.push(seat as u8);
        let of = |i: usize| self.seats.get(i).and_then(Option::as_ref);
        out.push(of(seat).map_or(0, |s| s.order));
        out.extend_from_slice(&of(seat).map_or(0, |s| s.answers).to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&of(seat).map_or(0, |s| s.done).to_le_bytes());
        for i in 0..N {
            let seen = |_: &&Seat<R::Ask>| R::TELLS_ASKS || i == seat;
            of(i)
                .filter(seen)
                .map_or(R::Ask::default(), |s| s.last)
                .put(out);
        }
        R::put_world(&self.world, seat, out);
    }

    fn heard(&mut self, seat: usize, question: &[u8]) -> Option<Option<R::Order>> {
        let seat = self.seats.get_mut(seat)?.as_mut()?;
        if seat.empty {
            return None;
        }
        let from = &mut Reader(question);
        if from.read::<u8>()? != R::VERSION {
            return None;
        }
        let n = from.read::<u8>()?;
        let order = match from.read::<u8>()? {
            0 => None,
            _ => Some(from.read::<R::Order>()?),
        };
        // Questions may come in another order than they were sent in: an order
        // that is older than the last is not done again.
        let new = order.is_some() && (1..=127).contains(&n.wrapping_sub(seat.order));
        if new {
            seat.order = n;
        }
        let order = order.filter(|_| new);
        let (Some(first), Some(count)) = (from.read::<u32>(), from.read::<u8>()) else {
            return Some(order);
        };
        for k in 0..u32::from(count) {
            let Some(ask) = from.read() else {
                break;
            };
            let n = first.wrapping_add(k);
            let last = seat.waits.back().map_or(seat.done, |w| w.0);
            if n > last && seat.waits.len() < ASKS {
                seat.waits.push_back((n, ask));
            }
        }
        Some(order)
    }

    /// Steps the room has taken.
    pub fn tick(&self) -> u32 {
        self.tick
    }
}

/// Whether `world` goes over the wire: how many bytes an answer with it is, or
/// why no page can have it. For a game's own tests, after its longest and
/// wildest runs.
///
/// # Errors
///
/// In words, for the test to say.
pub fn fits<R: Rules<N>, const N: usize>(world: &R::World) -> Result<usize, &'static str> {
    let mut most = 0;
    for seat in 0..N {
        let mut out = Vec::new();
        R::put_world(world, seat, &mut out);
        let bytes = out.len() + 15 + N * R::Ask::default().to_bytes().len();
        most = most.max(bytes);
        if bytes > ANSWER {
            return Err("it is larger than an answer may be: the room is closed");
        }
        if R::World::from_bytes(&out).is_none() {
            return Err(
                "it cannot be read back: a number in it is not finite, or a field is not put",
            );
        }
    }
    Ok(most)
}

/// What came of an answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// It is taken: [`Mirror::catches`] goes over to it.
    Taken,
    /// Older than what is known, or an earlier one is not caught up with yet.
    Passed,
    /// The seat has been taken over: the same player is in another one, from
    /// another page or this one loaded anew. There is nothing more to ask.
    Gone,
    /// The other end is of this version: the player has to get the new page.
    Version(u8),
    /// It cannot be read.
    Broken,
}

/// A page's end. The world itself is the page's, as when it plays alone.
pub struct Mirror<R: Rules<N>, const N: usize> {
    /// Which seat is this page's.
    pub me: usize,
    /// What the room has not used yet, with its numbers.
    mine: VecDeque<(u32, R::Ask)>,
    next: u32,
    /// What the others were last heard to ask for.
    others: [R::Ask; N],
    /// The number of the last answer that was taken.
    answer: u32,
    orders: VecDeque<(u8, R::Order)>,
    heard: u8,
    /// The room's last word, and how many of `mine` are done on top of it.
    comes: Option<(R::World, usize)>,
    news: Vec<R::News>,
    last: u32,
}

struct Told<R: Rules<N>, const N: usize> {
    me: usize,
    heard: u8,
    answer: u32,
    done: u32,
    others: [R::Ask; N],
    world: R::World,
}

fn told<R: Rules<N>, const N: usize>(answer: &[u8]) -> Result<Told<R, N>, Heard> {
    let from = &mut Reader(answer);
    let version = from.read::<u8>().ok_or(Heard::Broken)?;
    if version != R::VERSION {
        return Err(Heard::Version(version));
    }
    if from.0.first() == Some(&NOBODY) {
        return Err(Heard::Gone);
    }
    let mut read = || {
        let me = usize::from(from.read::<u8>()?);
        let (heard, answer) = from.read()?;
        let (_tick, done) = from.read::<(u32, u32)>()?;
        let others = from.read()?;
        let world = from.read()?;
        (me < N).then_some(Told {
            me,
            heard,
            answer,
            done,
            others,
            world,
        })
    };
    read().ok_or(Heard::Broken)
}

impl<R: Rules<N>, const N: usize> Mirror<R, N> {
    /// The question to a room that has not answered yet.
    pub fn first() -> Vec<u8> {
        vec![R::VERSION, 0, 0, 1, 0, 0, 0, 0]
    }

    /// From the room's first answer, and the world in it.
    pub fn new(answer: &[u8]) -> Result<(Self, R::World), Heard> {
        let t = told::<R, N>(answer)?;
        let mirror = Mirror {
            me: t.me,
            mine: VecDeque::new(),
            next: t.done + 1,
            others: t.others.map(R::held),
            answer: t.answer,
            orders: VecDeque::new(),
            heard: t.heard,
            comes: None,
            news: Vec::new(),
            // What had happened before one came is no news.
            last: R::count(&t.world),
        };
        Ok((mirror, t.world))
    }

    /// One step on, at once. False when the room has been silent for so long
    /// that there is no use in going on.
    pub fn step(&mut self, world: &mut R::World, ask: R::Ask) -> bool {
        if self.mine.len() >= ASKS {
            return false;
        }
        // As it is when it has gone over the wire, or the ends drift apart.
        let ask = R::Ask::from_bytes(&ask.to_bytes()).unwrap_or_default();
        self.mine.push_back((self.next, ask));
        self.next += 1;
        self.on(world, ask);
        true
    }

    fn on(&self, world: &mut R::World, ask: R::Ask) {
        let mut asks = self.others;
        asks[self.me] = ask;
        R::step(world, &asks);
    }

    /// Asks for something once. False when it was not taken: too many wait, or
    /// it is one that the room could not read, with a number that is not
    /// finite or a text longer than a question holds.
    pub fn order(&mut self, order: R::Order) -> bool {
        let bytes = order.to_bytes();
        if bytes.len() > ORDER || R::Order::from_bytes(&bytes).is_none() {
            return false;
        }
        // The first may be on its way; one after it has not been sent.
        if let Some(waits) = self.orders.iter_mut().skip(1).last() {
            if R::replaces(&waits.1, &order) {
                waits.1 = order;
                return true;
            }
        }
        if self.orders.len() >= ORDERS {
            return false;
        }
        let n = self.orders.back().map_or(self.heard, |o| o.0);
        self.orders.push_back((n.wrapping_add(1), order));
        true
    }

    /// The orders the room has not said that it has heard, when the seat is
    /// lost: whether they were done nobody knows.
    pub fn undone(&mut self) -> Vec<R::Order> {
        self.orders.drain(..).map(|o| o.1).collect()
    }

    /// What to send the room now: at most [`QUESTION`] bytes.
    pub fn question(&self) -> Vec<u8> {
        let mut out = vec![R::VERSION];
        match self.orders.front() {
            Some((n, order)) => {
                out.extend_from_slice(&[*n, 1]);
                order.put(&mut out);
            }
            None => out.extend_from_slice(&[self.heard, 0]),
        }
        let first = self.mine.front().map_or(self.next, |m| m.0);
        out.extend_from_slice(&first.to_le_bytes());
        // The oldest first, as many as a question holds.
        let each = R::Ask::default().to_bytes().len().max(1);
        let room = QUESTION.saturating_sub(out.len() + 1) / each;
        let n = self.mine.len().min(room);
        out.push(n as u8);
        for (_, ask) in self.mine.iter().take(n) {
            ask.put(&mut out);
        }
        out
    }

    /// The room's answer. The page's world is as it was until
    /// [`Mirror::catches`] has come up to now: that is steps of the world, and
    /// all at once may be more than a frame has.
    pub fn hears(&mut self, answer: &[u8]) -> Heard {
        let t = match told::<R, N>(answer) {
            Ok(t) => t,
            Err(why) => return why,
        };
        // Until it has come to now another is not heard, or it never would.
        // One that was given before the last one taken says less than that:
        // two may be on their way at once, and come in any order.
        let older = t.answer.wrapping_sub(self.answer) as i32 <= 0;
        if self.comes.is_some() || older {
            return Heard::Passed;
        }
        (self.me, self.answer, self.heard) = (t.me, t.answer, t.heard);
        while (self.orders.front()).is_some_and(|o| t.heard.wrapping_sub(o.0) < 128) {
            self.orders.pop_front();
        }
        self.others = t.others.map(R::held);
        while self.mine.front().is_some_and(|m| m.0 <= t.done) {
            self.mine.pop_front();
        }
        let count = R::count(&t.world);
        if count < self.last {
            // Another world, or the same from the start.
            self.last = 0;
        }
        R::news(&t.world, self.last, &mut self.news);
        self.last = count;
        self.comes = Some((t.world, 0));
        Heard::Taken
    }

    /// Takes at most `most` more of the page's own steps on top of the room's
    /// word. The world the page had, when it has come to now: for what fades
    /// from where things were seen ([`Slide`]).
    pub fn catches(&mut self, world: &mut R::World, most: usize) -> Option<R::World> {
        let (mut new, from) = self.comes.take()?;
        for (_, ask) in self.mine.iter().skip(from).take(most) {
            self.on(&mut new, *ask);
        }
        let to = from.saturating_add(most);
        if to < self.mine.len() {
            self.comes = Some((new, to));
            return None;
        }
        Some(core::mem::replace(world, new))
    }

    /// Whether a word of the room's is not caught up with yet.
    pub fn behind(&self) -> bool {
        self.comes.is_some()
    }

    /// How many steps to catch up with in a frame, to be there in some six.
    pub fn some(&self) -> usize {
        1 + self.mine.len().div_ceil(6)
    }

    /// What has happened by the room's own word since this was last asked,
    /// each once.
    pub fn news(&mut self) -> Vec<R::News> {
        core::mem::take(&mut self.news)
    }

    /// Steps this page is ahead of the room's last word.
    pub fn ahead(&self) -> usize {
        self.mine.len()
    }

    /// Orders the room has not said that it has heard.
    pub fn waits(&self) -> usize {
        self.orders.len()
    }
}

/// How far from where it is something is drawn: it was seen there when the page
/// had guessed wrong, and goes to its place instead of leaping there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slide(pub [f32; 3]);

impl Slide {
    /// It was at `was` and is at `is`. Farther off than `most` it has been put
    /// there, and does not slide.
    pub fn moved(&mut self, was: [f32; 3], is: [f32; 3], most: f32) {
        let off = core::array::from_fn(|k| self.0[k] + was[k] - is[k]);
        self.0 = if long(off) > most { [0.0; 3] } else { off };
    }

    /// A step on: an eighth nearer, and no more than `quick`.
    pub fn fades(&mut self, quick: f32) {
        let far = long(self.0);
        let k = 1.0 - (0.12 * far).min(quick) / far.max(1e-6);
        self.0 = if far < 0.01 {
            [0.0; 3]
        } else {
            self.0.map(|v| k * v)
        };
    }
}

fn long(v: [f32; 3]) -> f32 {
    sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
}

/// So many questions may be on their way at once. A browser has six to a
/// server, and the page may want one for something else.
const FLYING: usize = 5;
/// Seconds from one question to the next, and while a place is read in.
const BETWEEN: f32 = 0.032;
const STILL: f32 = 0.5;
/// Seconds without an answer until the seat is given up. `vy-room` lets go of
/// one who has been silent as long.
const LOST: f32 = 10.0;
/// One goes back by oneself, but not again within so many seconds.
const AGAIN: f32 = 25.0;

/// What is to be done now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Now {
    /// Nothing at all.
    Nothing,
    /// Send [`Mirror::question`], and tell [`Link::sent`].
    Ask,
    /// The seat is gone: join again with the same code and the same `who`.
    Return,
    /// It is gone, and one was just back: say so to the player.
    Lost,
}

/// When a page asks its room, and what it does when the room is silent.
#[derive(Default)]
pub struct Link {
    now: f32,
    heard: f32,
    back: Option<f32>,
    asked: Option<f32>,
    flying: Vec<i32>,
    /// Questions of a seat that is gone: their answers are no one's, but
    /// they come, and the host holds them until they are read.
    old: Vec<i32>,
}

impl Link {
    /// Once a frame. `reads`: a place is read in and nothing is played, but the
    /// room must not let go of the seat meanwhile.
    pub fn frame(&mut self, dt: f32, reads: bool) -> Now {
        self.now += dt;
        if self.now - self.heard > LOST && !reads {
            return self.gone();
        }
        let every = if reads { STILL } else { BETWEEN };
        let due = self.asked.is_none_or(|a| self.now - a >= every);
        if due && self.flying.len() < FLYING {
            Now::Ask
        } else {
            Now::Nothing
        }
    }

    /// The question went out, as the host's request `request`.
    pub fn sent(&mut self, request: i32) {
        self.asked = Some(self.now);
        self.flying.push(request);
    }

    /// `FETCH_DONE`: `Some` when the request was a question of this link's.
    /// 410 is a seat that is gone; anything else but 200 is passed over.
    pub fn answered(&mut self, request: i32, status: i32) -> Option<Now> {
        let k = self.flying.iter().position(|f| *f == request)?;
        self.flying.swap_remove(k);
        Some(match status {
            200 => {
                self.heard = self.now;
                Now::Nothing
            }
            410 => self.gone(),
            _ => Now::Nothing,
        })
    }

    /// Whether `request` was asked for a seat one no longer has, or passed
    /// over with [`Link::passes`]: read its answer and throw it away.
    pub fn was(&mut self, request: i32) -> bool {
        let old = self.old.iter().position(|o| *o == request);
        old.map(|k| self.old.swap_remove(k)).is_some()
    }

    /// The answer to `request` is of no use when it comes.
    pub fn passes(&mut self, request: i32) {
        self.old.push(request);
    }

    /// Another room, or none: all is as when nothing had been asked, but for
    /// what is still on its way.
    pub fn begins(&mut self) {
        let mut old = core::mem::take(&mut self.old);
        old.append(&mut self.flying);
        *self = Link {
            old,
            ..Link::default()
        };
    }

    fn gone(&mut self) -> Now {
        let again = self.back.is_none_or(|b| self.now - b > AGAIN);
        self.old.append(&mut self.flying);
        (self.heard, self.asked) = (self.now, None);
        if again {
            self.back = Some(self.now);
            Now::Return
        } else {
            Now::Lost
        }
    }
}

/// A room behind the functions a room server calls
/// (docs/multiplayer/README.md): what [`room!`](crate::room!) is made of.
///
/// A page's `join` is eight bytes, the number it wants to be known again by
/// ([`Room::joins`]), and then its hello.
pub struct Served<R: Rules<N>, const N: usize> {
    room: Option<Room<R, N>>,
    ask: [u8; QUESTION],
    out: Vec<u8>,
}

impl<R: Rules<N>, const N: usize> Served<R, N> {
    /// Before it is opened.
    pub const fn new() -> Self {
        Served {
            room: None,
            ask: [0; QUESTION],
            out: Vec::new(),
        }
    }

    /// Where a question of `len` bytes is written: `None` when that is more
    /// than one may be.
    pub fn alloc(&mut self, len: i32) -> Option<&mut [u8]> {
        self.ask.get_mut(..usize::try_from(len).ok()?)
    }

    /// `room_open`.
    pub fn open(&mut self, seed: u64) {
        self.room = Some(Room::new(R::opens(seed)));
    }

    /// `room_join`, with the first `len` bytes of what was written: the
    /// seat, or -1.
    pub fn join(&mut self, now: i64, len: usize) -> i32 {
        let said = &self.ask[..len.min(QUESTION)];
        let (who, hello) = match said.split_first_chunk::<8>() {
            Some((who, hello)) => (u64::from_le_bytes(*who), hello),
            None => (0, &[][..]),
        };
        let seat = self.room.as_mut().and_then(|r| r.joins(now, who, hello));
        seat.map_or(-1, |s| s as i32)
    }

    /// `room_leave`.
    pub fn leave(&mut self, now: i64, slot: i32) {
        if let (Some(room), Ok(seat)) = (&mut self.room, usize::try_from(slot)) {
            room.leaves(now, seat);
        }
    }

    /// `room_who`: an account's number, 16 bytes, and its name.
    pub fn who(&mut self, now: i64, slot: i32, len: usize) {
        let said = &self.ask[..len.min(QUESTION)];
        let Some((id, name)) = said.split_first_chunk::<16>() else {
            return;
        };
        let account = Account {
            id: *id,
            name: String::from_utf8_lossy(name).into_owned(),
        };
        if let (Some(room), Ok(seat)) = (&mut self.room, usize::try_from(slot)) {
            room.knows(now, seat, &account);
        }
    }

    /// `room_sync`: the answer to what was written.
    pub fn sync(&mut self, now: i64, slot: i32, len: usize) -> &[u8] {
        let seat = usize::try_from(slot).unwrap_or(usize::MAX);
        self.out.clear();
        if let Some(room) = &mut self.room {
            room.sync(now, seat, &self.ask[..len.min(QUESTION)], &mut self.out);
        }
        &self.out
    }

    /// `room_info`, as the room was when it was last asked.
    pub fn info(&mut self) -> &[u8] {
        self.out.clear();
        if let Some(room) = &self.room {
            R::info(&room.world, &mut self.out);
        }
        // More than a list takes is nothing in it (`vy_room::MAX_INFO`).
        self.out.truncate(32);
        &self.out
    }
}

impl<R: Rules<N>, const N: usize> Default for Served<R, N> {
    fn default() -> Self {
        Self::new()
    }
}

/// The one room of a module.
#[doc(hidden)]
pub struct Only<T>(core::cell::UnsafeCell<T>);

// SAFETY: a WebAssembly instance without threads runs one call at a time,
// and no export hands out a reference that outlives its call.
unsafe impl<T> Sync for Only<T> {}

impl<T> Only<T> {
    /// Around `it`.
    pub const fn new(it: T) -> Self {
        Only(core::cell::UnsafeCell::new(it))
    }

    /// The room, for one call.
    ///
    /// # Safety
    ///
    /// Taken once in each export, and let go of before it returns.
    #[allow(clippy::mut_from_ref)]
    pub unsafe fn get(&self) -> &mut T {
        &mut *self.0.get()
    }
}

/// The module a server runs for the game `$rules` with `$seats` seats: the
/// eight functions of docs/multiplayer/README.md, and nothing else. All of a
/// room's crate, which is a `cdylib` built for `wasm32-unknown-unknown`:
///
/// ```ignore
/// vy_rules::room!(rules::Game, 4);
/// ```
#[macro_export]
macro_rules! room {
    ($rules:ty, $seats:expr) => {
        static ROOM: $crate::room::Only<$crate::room::Served<$rules, { $seats }>> =
            $crate::room::Only::new($crate::room::Served::new());

        fn served() -> &'static mut $crate::room::Served<$rules, { $seats }> {
            // SAFETY: each export below takes it once and lets go of it.
            unsafe { ROOM.get() }
        }

        /// So many bytes of the question, when they are where it is written.
        fn asked(ptr: i32, len: i32) -> usize {
            let there = served().alloc(len).map(|b| b.as_ptr() as usize as i32);
            if there == Some(ptr) {
                len as usize
            } else {
                0
            }
        }

        fn told(bytes: &[u8]) -> i64 {
            ((bytes.as_ptr() as usize as i64) << 32) | bytes.len() as i64
        }

        #[unsafe(no_mangle)]
        extern "C" fn room_abi() -> i32 {
            1
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_alloc(len: i32) -> i32 {
            served()
                .alloc(len)
                .map_or(0, |b| b.as_ptr() as usize as i32)
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_open(seed: i64) {
            served().open(seed as u64);
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_join(now: i64, ptr: i32, len: i32) -> i32 {
            let n = asked(ptr, len);
            served().join(now, n)
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_leave(now: i64, slot: i32) {
            served().leave(now, slot);
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_who(now: i64, slot: i32, ptr: i32, len: i32) {
            let n = asked(ptr, len);
            served().who(now, slot, n);
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_sync(now: i64, slot: i32, ptr: i32, len: i32) -> i64 {
            let n = asked(ptr, len);
            told(served().sync(now, slot, n))
        }
        #[unsafe(no_mangle)]
        extern "C" fn room_info(_now: i64) -> i64 {
            told(served().info())
        }
    };
}

#[cfg(test)]
mod tests;
