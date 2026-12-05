//! What the page knows of its room, and what it makes of it between the
//! room's answers.
//!
//! The room decides everything. An answer says where each thing was and
//! how it moves, so the page can draw any moment after it without asking;
//! this file keeps the last answer, the room's clock, and three small
//! things that make a game over a network feel like one at the keyboard:
//!
//! - The player's own figure moves when the key goes down, by the same
//!   walking rule the room uses, and is drawn as far ahead of the room as
//!   the player's keys take to get there. When the room's answer comes,
//!   the figure is nudged to where the room has it.
//! - Another's figure that turns out to have turned a moment ago glides
//!   to its new course instead of jumping.
//! - What the player holds down is sent as a state, not as key presses:
//!   every question says what the room does not yet have, so a question
//!   that is lost on the way costs nothing but time.
//!
//! Nothing here touches the host: the tests drive it against the rules
//! themselves, with a network that is late and loses things.

use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::{self, M, P};
use arena_rules::wire::{self, flag, FigureView, World};
use arena_rules::{hap, Input, Phase, NOBODY, SLOTS, SPEED};

/// How long another's figure takes to glide onto a new course, in ms.
const GLIDE_MS: f32 = 120.0;
/// A figure that is this far from where it was thought to be has been
/// put somewhere else, and is not glided there.
const JUMP: i64 = 3 * M as i64;
/// The way a figure faces is sent again at most this often, in ms.
const AIM_EVERY: i64 = 60;
/// How long the player's own figure takes to be set right, in ms.
const MEND_MS: i64 = 90;
/// How long a flash at a hit shows, in ms.
pub const FLASH_MS: i64 = 260;
/// How long a line in the list of what happened shows, in ms.
pub const FEED_MS: i64 = 6_000;

/// A flash where a shot hit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    pub at: P,
    /// The page's own clock when it was seen.
    pub since: i64,
    pub by: u8,
}

/// A line about something that happened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    pub since: i64,
}

/// The page's picture of its room.
pub struct Client {
    pub world: World,
    /// An answer with a world has come.
    pub live: bool,
    /// The player's place.
    pub you: u8,
    rev: u32,

    /// The room's clock less the page's own.
    offset: i64,
    synced: bool,
    /// The quickest answer of late, in ms there and back.
    pub rtt: i64,
    /// How long after a key goes down the room has it, in ms.
    pub lead: i64,

    /// The step the player asks for, and the number of the asking.
    want: (i16, i16),
    seq: u16,
    /// When each asking the room has not yet confirmed was made.
    asked: Vec<(u16, i64)>,
    /// Where the player's own figure is drawn.
    me: P,
    me_set: bool,
    /// How far it still is from where the room's last answer has it; it
    /// is moved there over the next frames.
    mend: P,

    aim: (i16, i16),
    aim_sent: i64,
    trigger: bool,
    /// The trigger was pulled since the last question, however briefly.
    pulled: bool,
    /// Bots to ask for (more than nothing) or to send away (less).
    bots: i32,
    /// What the question on its way carries that is said only once: a
    /// pull of the trigger, and bots. Said again if the question is lost.
    carried: (bool, i32),

    /// How far from its course each of the others' figures is drawn.
    slip: [(f32, f32); SLOTS],
    seen_hap: u32,
    pub flashes: Vec<Flash>,
    pub feed: Vec<Line>,
}

fn vec(a: P, b: P) -> P {
    (a.0 - b.0, a.1 - b.1)
}

fn far(v: P) -> bool {
    geo::dist2(v, (0, 0)) > JUMP * JUMP
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

impl Client {
    pub fn new() -> Client {
        Client {
            world: World::new(),
            live: false,
            you: NOBODY,
            rev: 0,
            offset: 0,
            synced: false,
            rtt: 0,
            lead: 30,
            want: (0, 0),
            seq: 0,
            asked: Vec::new(),
            me: (0, 0),
            me_set: false,
            mend: (0, 0),
            aim: (0, 1),
            aim_sent: 0,
            trigger: false,
            pulled: false,
            bots: 0,
            carried: (false, 0),
            slip: [(0.0, 0.0); SLOTS],
            seen_hap: 0,
            flashes: Vec::new(),
            feed: Vec::new(),
        }
    }

    /// The room's clock at the page's `local`.
    pub fn room_now(&self, local: i64) -> i64 {
        local + self.offset
    }

    /// The player's own figure, when it has one.
    pub fn mine(&self) -> Option<&FigureView> {
        self.world.figure(self.you)
    }

    /// Whether the player's figure may move now.
    pub fn mobile(&self) -> bool {
        self.world.phase != Phase::Countdown && self.mine().is_some_and(|f| f.is(flag::ALIVE))
    }

    /// The player's keys ask for the step `d`.
    pub fn set_move(&mut self, d: (i16, i16), local: i64) {
        if d != self.want {
            self.want = d;
            self.seq = self.seq.wrapping_add(1);
            self.asked.push((self.seq, local));
            if self.asked.len() > 16 {
                self.asked.remove(0);
            }
        }
    }

    /// The player faces `aim`.
    pub fn set_aim(&mut self, aim: (i16, i16)) {
        if aim != (0, 0) {
            self.aim = aim;
        }
    }

    /// The way the player faces.
    pub fn aim(&self) -> (i16, i16) {
        self.aim
    }

    pub fn set_trigger(&mut self, on: bool) {
        self.pulled |= on && !self.trigger;
        self.trigger = on;
    }

    /// Ask for one more bot (`more` above nothing) or one fewer.
    pub fn bots(&mut self, more: i32) {
        self.bots += more.signum();
    }

    /// Whether the player has asked for something the room has not yet
    /// been told: a question should go at once.
    pub fn pressing(&self) -> bool {
        let held = self.mine().is_some_and(|f| f.is(flag::TRIGGER));
        !self.asked.is_empty() || self.pulled || self.trigger != held || self.bots != 0
    }

    /// Write the next question: the revision the page has and whatever
    /// the room does not yet have of what the player wants. The count of
    /// bytes; `out` holds [`wire::MAX_ASK`].
    pub fn ask(&mut self, local: i64, out: &mut [u8]) -> usize {
        let mut inputs: Vec<Input> = Vec::new();
        let mine = self.mine().copied();
        // The step: asked for until the room says it has this asking.
        if !self.asked.is_empty() {
            inputs.push(Input::Move {
                seq: self.seq,
                d: self.want,
            });
        }
        // The trigger: a state the room is told when its own differs. A
        // pull that was let go before any question could carry it is
        // still a pull: it is sent as held, and as let go in the next.
        let held = mine.is_some_and(|f| f.is(flag::TRIGGER));
        let now_on = self.trigger || self.pulled;
        if now_on != held || (now_on && self.pulled) {
            inputs.push(Input::Trigger {
                on: now_on,
                aim: self.aim,
            });
            self.aim_sent = local;
        } else if mine.is_some_and(|f| f.aim != self.aim) && local - self.aim_sent >= AIM_EVERY {
            inputs.push(Input::Aim(self.aim.0, self.aim.1));
            self.aim_sent = local;
        }
        self.carried = (self.pulled, self.bots);
        self.pulled = false;
        while self.bots != 0 {
            inputs.push(if self.bots > 0 {
                Input::AddBot
            } else {
                Input::RemoveBot
            });
            self.bots -= self.bots.signum();
        }
        let have = if self.live { self.rev } else { 0 };
        wire::write_ask(have, &inputs, out)
    }

    /// The page is being hidden and asks no more until it is shown
    /// again: the last thing its room is told is that the figure stands
    /// still and that the trigger is let go. Written beside the question
    /// that may be on its way; nothing in it is said only once.
    pub fn parting(&mut self, local: i64, out: &mut [u8]) -> usize {
        self.set_move((0, 0), local);
        // The answer that confirms this comes when the page is shown
        // again: the time in between says nothing of the network.
        if let Some(last) = self.asked.last_mut() {
            last.1 = 0;
        }
        self.trigger = false;
        // A click the room has not heard of is not made behind the
        // player's back: neither one that waits for a question nor one
        // that went with a question that may yet be lost.
        self.pulled = false;
        self.carried.0 = false;
        let inputs = [
            Input::Move {
                seq: self.seq,
                d: (0, 0),
            },
            Input::Trigger {
                on: false,
                aim: self.aim,
            },
        ];
        let have = if self.live { self.rev } else { 0 };
        wire::write_ask(have, &inputs, out)
    }

    /// The room took the question on its way, though what it answered
    /// cannot be read: what the question carried has been said.
    pub fn said(&mut self) {
        self.carried = (false, 0);
    }

    /// The question on its way got no answer from the room: what it
    /// carried that is said only once is to be said again.
    pub fn unanswered(&mut self) {
        let (pulled, bots) = core::mem::take(&mut self.carried);
        self.pulled |= pulled;
        self.bots += bots;
    }

    /// The room has been lost: what is known of it is forgotten.
    pub fn forget(&mut self) {
        let (aim, want) = (self.aim, self.want);
        *self = Client::new();
        self.aim = aim;
        // What the keys ask for is asked again of the next room.
        self.want = want;
        if want != (0, 0) {
            self.seq = 1;
            self.asked.push((1, 0));
        }
    }

    /// Where a figure is on its course at the room's `at`.
    fn on_course(f: &FigureView, at: i64) -> P {
        f.pos(at)
    }

    /// An answer came: it was asked for at the page's `sent` and arrived
    /// at `got`. False when the bytes are not an answer.
    pub fn answer(&mut self, bytes: &[u8], sent: i64, got: i64) -> bool {
        // Where everyone is drawn now, before the news.
        let before_now = self.room_now(got);
        let mut before = [None; SLOTS];
        if self.live {
            for f in &self.world.fig[..self.world.n_fig] {
                let s = self.slip[f.slot as usize % SLOTS];
                let p = Self::on_course(f, before_now);
                before[f.slot as usize % SLOTS] = Some((p.0 as f32 + s.0, p.1 as f32 + s.1));
            }
        }
        let Some(head) = wire::read_view(bytes, &mut self.world) else {
            return false;
        };
        self.carried = (false, 0);
        self.you = head.you;
        self.rev = head.rev;
        self.live |= head.fresh;

        // The clock: the room answered somewhere between asking and
        // getting; the quicker the answer, the better it is known when.
        let rtt = (got - sent).max(0);
        let offset = head.now - (sent + got) / 2;
        // An answer says when the room answered to within half the time
        // it took. Two that differ by more than both can be wrong mean a
        // clock that has moved; a slow answer alone does not.
        let apart = (offset - self.offset).abs() > 250 + (rtt + self.rtt) / 2;
        if !self.synced || rtt <= self.rtt || apart {
            self.offset = offset;
            self.rtt = rtt;
            self.synced = true;
        } else {
            // A slow answer says little; let the best one age.
            self.rtt += 1;
            self.offset += (offset - self.offset) / 16;
        }

        // How long the player's keys take to reach the room: the answer
        // that first confirms an asking was the one that carried it.
        if let Some(i) = self.asked.iter().position(|(seq, _)| *seq == head.ack) {
            let (_, when) = self.asked[i];
            if when != 0 {
                let took = (head.now - self.room_now(when)).clamp(0, 400);
                self.lead += (took - self.lead) / 4;
            }
            self.asked.drain(..=i);
        }
        // The others glide from where they were drawn to their courses.
        let now = self.room_now(got);
        if head.fresh {
            for f in &self.world.fig[..self.world.n_fig] {
                let k = f.slot as usize % SLOTS;
                let p = Self::on_course(f, now);
                self.slip[k] = match before[k] {
                    Some(b) => {
                        let s = (b.0 - p.0 as f32, b.1 - p.1 as f32);
                        if far((s.0 as i32, s.1 as i32)) {
                            (0.0, 0.0)
                        } else {
                            s
                        }
                    }
                    None => (0.0, 0.0),
                };
            }
        }

        // The player's own figure: where the room will have it once it
        // has heard everything the keys have asked for.
        if let Some(f) = self.mine().copied().filter(|_| self.live) {
            let ahead = (now + self.lead - head.now).max(0);
            if !self.mobile() || !self.me_set {
                self.me = f.pos(now);
                self.me_set = true;
                self.mend = (0, 0);
            } else if self.asked.is_empty() {
                let step =
                    geo::step_towards((i32::from(self.want.0), i32::from(self.want.1)), SPEED);
                let there = geo::walk(f.pos(head.now), step, ahead);
                let off = vec(there, self.me);
                if far(off) {
                    self.me = there;
                    self.mend = (0, 0);
                } else {
                    self.mend = off;
                }
            }
        } else {
            self.me_set = false;
        }
        if !head.fresh {
            return true;
        }

        // What has happened since the last answer.
        let world = &self.world;
        for h in &world.haps[..world.n_haps] {
            if h.seq < self.seen_hap {
                continue;
            }
            self.seen_hap = h.seq + 1;
            // How long ago it was, on the page's clock: a page that has
            // just come in is told of things long past, and shows only
            // what is still news.
            let since = got - (head.now - h.t).max(0);
            if got - since >= FEED_MS {
                continue;
            }
            let name = |slot: u8| -> &str { world.figure(slot).map_or("Någon", |f| f.name()) };
            let line = match h.kind {
                hap::HIT => {
                    if got - since < FLASH_MS {
                        self.flashes.push(Flash {
                            at: h.at,
                            since,
                            by: h.a,
                        });
                    }
                    None
                }
                hap::OUT if h.b == NOBODY => Some([name(h.a), " togs av ringen"].concat()),
                hap::OUT => Some([name(h.b), " slog ut ", name(h.a)].concat()),
                hap::ROUND if h.a == NOBODY => Some("Ingen vann rundan".into()),
                hap::ROUND => Some([name(h.a), " vann rundan"].concat()),
                hap::MATCH if h.a == NOBODY => Some("Matchen slutade oavgjort".into()),
                hap::MATCH => Some([name(h.a), " vann matchen"].concat()),
                _ => None,
            };
            if let Some(text) = line {
                self.feed.push(Line { text, since });
            }
        }
        true
    }

    /// `dt` ms have passed on the page's clock, which now shows `local`.
    pub fn step(&mut self, dt: i32, local: i64) {
        let dt = i64::from(dt.clamp(0, 250));
        if self.live && self.me_set && self.mobile() {
            let step = geo::step_towards((i32::from(self.want.0), i32::from(self.want.1)), SPEED);
            self.me = geo::walk(self.me, step, dt);
            // And a part of the way to where the room has it.
            let part = |v: i32| -> i32 {
                if v.abs() <= 8 || dt >= MEND_MS {
                    v
                } else {
                    (i64::from(v) * dt / MEND_MS) as i32
                }
            };
            let by = (part(self.mend.0), part(self.mend.1));
            self.me = (self.me.0 + by.0, self.me.1 + by.1);
            self.mend = (self.mend.0 - by.0, self.mend.1 - by.1);
        }
        let keep = (1.0 - dt as f32 / GLIDE_MS).max(0.0);
        for s in self.slip.iter_mut() {
            *s = (s.0 * keep, s.1 * keep);
        }
        self.flashes.retain(|f| local - f.since < FLASH_MS);
        self.feed.retain(|l| local - l.since < FEED_MS);
        if self.feed.len() > 5 {
            let extra = self.feed.len() - 5;
            self.feed.drain(..extra);
        }
    }

    /// Where the figure at `slot` is drawn at the page's `local`, in units.
    pub fn shown(&self, f: &FigureView, local: i64) -> (f32, f32) {
        if f.slot == self.you && self.me_set {
            return (self.me.0 as f32, self.me.1 as f32);
        }
        let p = Self::on_course(f, self.room_now(local));
        let s = self.slip[f.slot as usize % SLOTS];
        (p.0 as f32 + s.0, p.1 as f32 + s.1)
    }

    /// The step the figure at `slot` is seen to take, in units a ms.
    pub fn stride(&self, f: &FigureView) -> P {
        if f.slot == self.you && self.mobile() {
            let step = geo::step_towards((i32::from(self.want.0), i32::from(self.want.1)), SPEED);
            return geo::choose(self.me, step).step(step);
        }
        f.step
    }
}
