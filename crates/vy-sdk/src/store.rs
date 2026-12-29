//! A page's bodies, read, uploaded and let go of as its places need them.
//!
//! A page names each figure and thing it has once, with the places that need
//! it. A [`Store`] then does in each frame as much of the loading as the
//! frame has room for, and lets go of what only other places need when the
//! client could not hold more (64 MiB of models, SPEC-D.4.4). Nothing is
//! weighed by hand: what a body costs follows from its bytes.
//!
//! ```ignore
//! const TOWN: u32 = 0;
//! const CAVE: u32 = 1;
//! static WARES: [Ware; 3] = [
//!     Ware::file("hero", HERO_VYT, HERO_PNG, ALL),
//!     Ware::file("house", HOUSE_VYT, HOUSE_PNG, 1 << TOWN),
//!     Ware::file("rock", ROCK_VYT, ROCK_PNG, 1 << CAVE),
//! ];
//! // In init: store = Store::new(&WARES);
//! // Going somewhere: store.goes(CAVE);
//! // In each frame:
//! let spent = self.store.frame(0)?;
//! if !self.store.is_there() {
//!     vy_sdk::request_frame();
//!     return self.curtain(f, self.store.share());
//! }
//! // Once, then: Figure::of(self.store.body("hero").unwrap())
//! ```
//!
//! A [`Figure`](crate::figure::Figure), a [`Crowd`](crate::figure::Crowd)
//! or [`Things`](crate::figure::Things) made of a body stays good for as
//! long as the page lives: while its models are let go of it draws nothing,
//! and when its place is there again it draws as before. The page's own
//! memory keeps every file it has read, so a place one comes back to is
//! uploaded and not read again.

use alloc::vec::Vec;

use crate::error::VyError;
use crate::figure::Body;
use crate::load::{Places, A_FRAME, BUDGET};
use crate::m3;
use crate::prelude::ResourceId;
use crate::res::{self, File};

/// What the store lets the client hold: 60 of its 64 MiB, so that the page
/// has room for what it builds itself.
pub const MOST: usize = 60 << 20;

/// Fuel for a byte read. Vy's client takes 1 (SPEC-L.32.3).
const READ: u64 = 1;
/// What a step costs beside its bytes.
const EACH: u64 = 20_000;
/// Fuel for reading a body through before it is drawn: its corners' joints
/// and its clips are looked at number by number, and a thing has neither.
/// Measured over the bodies of the example pages, where the dearest took
/// 3.9 a byte (`docs/notes/laddaren.md`).
fn parsing(bytes: &[u8]) -> u64 {
    // After the four of its name: images, nodes, skins, parts, clips.
    let count = |k: usize| bytes.get(4 + 2 * k..6 + 2 * k).is_some_and(|b| b != [0, 0]);
    let len = bytes.len() as u64;
    EACH + if count(2) || count(4) {
        4 * len
    } else {
        len / 10
    }
}

/// Fuel for handing the client a part of `bytes` bytes: 4 a byte are Vy's
/// client's (SPEC-9.3.4), and a skin's are put together first.
fn uploading(bytes: usize, skin: bool) -> u64 {
    let bytes = bytes as u64;
    EACH + if skin {
        11 * bytes / 2
    } else {
        41 * bytes / 10
    }
}

/// So much of a file is read in a frame that has no room, for it to be read at
/// all.
const SLICE: u64 = 300_000;
/// A part of a file smaller than this is not worth a read of its own.
const LEAST: u64 = 200_000;

/// Where a body's bytes are.
#[derive(Clone, Copy, Debug)]
pub enum Source {
    /// In the module, with `include_bytes!`: for the few a page begins with.
    Here(&'static [u8]),
    /// A file of the package, which may come `later` (SPEC-M.4.1).
    File(ResourceId),
}

/// A body the page has, and where it is needed.
#[derive(Clone, Copy, Debug)]
pub struct Ware {
    /// Its own name, for [`Store::body`].
    pub name: &'static str,
    /// Where its bytes are.
    pub source: Source,
    /// Its painted image.
    pub image: ResourceId,
    /// The places that need it: bit `n` for place `n`, or
    /// [`ALL`](crate::load::ALL).
    pub places: Places,
}

impl Ware {
    /// One whose bytes are the package's file `file`.
    pub const fn file(
        name: &'static str,
        file: ResourceId,
        image: ResourceId,
        places: Places,
    ) -> Self {
        Ware {
            name,
            source: Source::File(file),
            image,
            places,
        }
    }

    /// One whose bytes are in the module.
    pub const fn here(
        name: &'static str,
        bytes: &'static [u8],
        image: ResourceId,
        places: Places,
    ) -> Self {
        Ware {
            name,
            source: Source::Here(bytes),
            image,
            places,
        }
    }
}

enum State {
    /// Not begun, or its file has not come.
    Waits,
    Reads(File),
    Whole(&'static [u8]),
    Body(Body<'static>),
}

struct Kept {
    ware: Ware,
    state: State,
    /// The turn a place that needs it was last gone to.
    used: u32,
    /// Fuel: the dearest step of it so far.
    dearest: u64,
}

impl Kept {
    fn is_there(&self) -> bool {
        matches!(&self.state, State::Body(b) if b.ready())
    }

    /// How much of it is there, 0 to 1. Reading is a fifth of the way: a
    /// byte is read for one and uploaded for four.
    fn share(&self) -> f32 {
        match &self.state {
            State::Waits => 0.0,
            State::Reads(f) => 0.2 * f.done() as f32 / f.size().max(1) as f32,
            State::Whole(_) => 0.2,
            State::Body(b) => 0.2 + 0.8 * b.share(),
        }
    }

    /// How large it is, for how much of a place it is.
    fn size(&self) -> f32 {
        let bytes = match (&self.state, self.ware.source) {
            (State::Body(b), _) => b.bytes(),
            (State::Reads(f), _) => f.size(),
            (_, Source::Here(bytes)) => bytes.len(),
            // Not known before it is opened: as much as most.
            (_, Source::File(_)) => 400_000,
        };
        bytes.max(1) as f32
    }
}

/// The bodies of a page, and how far each has come.
pub struct Store {
    kept: Vec<Kept>,
    /// The place one is at.
    here: u32,
    turn: u32,
    room: u32,
    most: usize,
    /// The frame before took on more than a frame has.
    over: bool,
    /// The most of this place that has been there: a size that becomes
    /// known on the way is no step back for whoever watches.
    shown: f32,
}

fn bit(place: u32) -> Places {
    1u64.checked_shl(place).unwrap_or(0)
}

/// Fuel, never more than a number holds.
fn fuel(v: u64) -> u32 {
    v.min(u64::from(u32::MAX)) as u32
}

impl Store {
    /// A store of `wares`, in the order they are wanted, at place 0.
    /// Nothing is read before the first [`Store::frame`].
    pub fn new(wares: &[Ware]) -> Self {
        let kept = wares.iter().map(|&ware| Kept {
            ware,
            state: State::Waits,
            used: 0,
            dearest: 0,
        });
        let mut store = Store {
            kept: kept.collect(),
            here: 0,
            turn: 0,
            room: A_FRAME,
            most: MOST,
            over: false,
            shown: 0.0,
        };
        store.goes(0);
        store
    }

    /// The most bytes of models the client is to hold, the page's own
    /// counted too ([`m3::held`]): [`MOST`] from the start.
    pub fn at_most(mut self, bytes: usize) -> Self {
        self.most = bytes;
        self
    }

    /// One is at `place` from now on: [`Store::frame`] loads what it needs.
    /// What the last one needed is let go of when there is no room for
    /// both, the longest left first.
    pub fn goes(&mut self, place: u32) {
        self.here = place;
        self.shown = 0.0;
        self.turn += 1;
        for k in &mut self.kept {
            if k.ware.places & bit(place) != 0 {
                k.used = self.turn;
            }
        }
    }

    /// The place one is at.
    pub fn place(&self) -> u32 {
        self.here
    }

    fn needs(&self, place: u32) -> impl Iterator<Item = &Kept> {
        let bit = bit(place);
        self.kept.iter().filter(move |k| k.ware.places & bit != 0)
    }

    /// All that the place one is at needs is there.
    pub fn is_there(&self) -> bool {
        self.has(self.here)
    }

    /// All that `place` needs is there.
    pub fn has(&self, place: u32) -> bool {
        self.needs(place).all(Kept::is_there)
    }

    /// How much of the place one is at is there, 0 to 1: for what is shown
    /// while one waits. It never goes back while one is there.
    pub fn share(&self) -> f32 {
        self.shown.max(self.counted())
    }

    fn counted(&self) -> f32 {
        let (mut done, mut all) = (0.0, 0.0);
        for k in self.needs(self.here) {
            all += k.size();
            done += k.size() * k.share();
        }
        if all > 0.0 {
            done / all
        } else {
            1.0
        }
    }

    /// The body called `name`, once it has been read: `None` before that,
    /// and for a name the store does not have. It may still be on its way to
    /// the client, and then what is made of it draws a part of itself.
    pub fn body(&self, name: &str) -> Option<Body<'static>> {
        match &self.kept.iter().find(|k| k.ware.name == name)?.state {
            State::Body(b) => Some(b.clone()),
            _ => None,
        }
    }

    /// The bytes of models `place` needs, of what has been read: a test that
    /// goes to every place says with it that each has room.
    pub fn bytes(&self, place: u32) -> usize {
        let of = |k: &Kept| match &k.state {
            State::Body(b) => b.bytes(),
            _ => 0,
        };
        self.needs(place).map(of).sum()
    }

    /// Those with a step that no frame has room for, of what has been read: a
    /// figure of several megabytes. Each costs the page a frame that takes too
    /// long, so make two of it or let `vy-dev import` make it coarser. A test
    /// that goes to every place holds this to be empty.
    pub fn too_heavy(&self) -> impl Iterator<Item = &'static str> + '_ {
        let all = self.kept.iter();
        all.filter(|k| k.dearest > u64::from(BUDGET))
            .map(|k| k.ware.name)
    }

    /// The client said that a frame went past its budget
    /// ([`Event::Budget`](crate::Event::Budget)): every frame from here on
    /// loads a quarter less, down to a quarter of what it did.
    pub fn too_much(&mut self) {
        self.room = (self.room / 4 * 3).max(A_FRAME / 4);
    }

    /// Loads for the place one is at as much as there is room for in a frame
    /// that has taken on `spent` fuel already, and says what it has taken on
    /// after that. A frame always comes a step on the way, unless all is there
    /// or what is left has not come from the site: a step heavier than the
    /// rest of the frame is done alone, and when that takes it past what a
    /// frame has, never in two frames in a row. `Quota` when the place needs
    /// more than the client can hold.
    pub fn frame(&mut self, spent: u32) -> Result<u32, VyError> {
        let spent = self.loads(self.here, spent, true)?;
        self.over = spent > BUDGET;
        self.shown = self.share();
        Ok(spent)
    }

    /// The same for a place one may go to next, while something else is
    /// played: only what there is room for, in the frame and with the
    /// client. Nothing is let go of for it, and what is heavier than the
    /// rest of the frame waits until one goes there.
    pub fn ahead(&mut self, place: u32, spent: u32) -> Result<u32, VyError> {
        self.loads(place, spent, false)
    }

    fn loads(&mut self, place: u32, mut spent: u32, must: bool) -> Result<u32, VyError> {
        let before = spent;
        for k in 0..self.kept.len() {
            if self.kept[k].ware.places & bit(place) == 0 {
                continue;
            }
            while !self.kept[k].is_there() {
                // A step too heavy for any frame has one of its own.
                let alone = (must && spent == before).then_some(spent);
                let room = self.room.saturating_sub(spent);
                match self.step(k, place, room, alone)? {
                    Some(took) => spent = spent.saturating_add(took),
                    None => break,
                }
            }
            // Full, unless this frame has not come a step on the way yet.
            if self.room.saturating_sub(spent) < EACH as u32 && !(must && spent == before) {
                break;
            }
        }
        Ok(spent)
    }

    /// The next step of ware `k`, if it is lighter than `room` or may be
    /// done alone in a frame that has taken on so much: what it took. `None` when it has to wait.
    fn step(
        &mut self,
        k: usize,
        place: u32,
        room: u32,
        alone: Option<u32>,
    ) -> Result<Option<u32>, VyError> {
        let over = self.over;
        let may = |weighs: u64| {
            alone.is_some_and(|spent| !over || u64::from(spent) + weighs <= u64::from(BUDGET))
        };
        let fits = |weighs: u64| weighs <= u64::from(room) || may(weighs);
        let ware = self.kept[k].ware;
        let Kept { state, dearest, .. } = &mut self.kept[k];
        let next = match state {
            State::Waits => match ware.source {
                Source::Here(bytes) => State::Whole(bytes),
                Source::File(id) => {
                    if !res::ready(id)? {
                        return Ok(None);
                    }
                    State::Reads(File::open(id)?)
                }
            },
            State::Reads(file) => {
                let left = (file.size() - file.done()) as u64;
                let take = left.min(u64::from(room).saturating_sub(EACH) / READ);
                let slice = left.min(SLICE);
                let alone = may(EACH + READ * slice);
                if take < left.min(LEAST) && !alone {
                    return Ok(None);
                }
                // Alone in its frame it takes a slice, however full it is.
                let take = if alone { take.max(slice) } else { take };
                let whole = file.read_next(take as usize)?;
                let took = fuel(EACH + READ * take);
                if whole {
                    let State::Reads(file) =
                        core::mem::replace(&mut self.kept[k].state, State::Waits)
                    else {
                        unreachable!("it was read");
                    };
                    self.kept[k].state = State::Whole(file.keep());
                }
                return Ok(Some(took));
            }
            State::Whole(bytes) => {
                let weighs = parsing(bytes);
                *dearest = (*dearest).max(weighs);
                if !fits(weighs) {
                    return Ok(None);
                }
                let body = Body::new(bytes, ware.image)?;
                self.kept[k].state = State::Body(body);
                return Ok(Some(fuel(weighs)));
            }
            State::Body(body) => {
                let (bytes, skin) = body.next_bytes();
                let weighs = uploading(bytes, skin);
                *dearest = (*dearest).max(weighs);
                if !fits(weighs) {
                    return Ok(None);
                }
                let body = body.clone();
                if !self.makes_room(bytes, place)? {
                    return Ok(None);
                }
                body.upload_next()?;
                return Ok(Some(fuel(weighs)));
            }
        };
        self.kept[k].state = next;
        Ok(Some(0))
    }

    /// Lets go of what neither `place` nor the place one is at needs until
    /// the client can hold `bytes` more. For a place one is only on the way
    /// to nothing is let go of: false, and it waits.
    fn makes_room(&mut self, bytes: usize, place: u32) -> Result<bool, VyError> {
        while m3::held() + bytes > self.most {
            if place != self.here {
                return Ok(false);
            }
            let longest = self
                .kept
                .iter()
                .filter(|k| k.ware.places & bit(place) == 0)
                .filter(|k| matches!(&k.state, State::Body(b) if b.held() > 0))
                .min_by_key(|k| k.used);
            match longest.map(|k| &k.state) {
                Some(State::Body(body)) => body.drop_models()?,
                _ => return Err(VyError::Quota),
            }
        }
        Ok(true)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
