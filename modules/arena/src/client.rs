//! What the page knows of its room, and what it makes of it between the
//! room's answers.
//!
//! The room decides everything. An answer says where each figure was and
//! how it walks, so the page can draw any moment after it without asking.
//! This file keeps the last answer and the room's clock, and makes a game
//! over a network feel like one at the keyboard:
//!
//! - The player's own figure walks the moment a key goes down: the page
//!   walks it by the room's own rule from the last course the room has
//!   for it, through every move the room has not taken yet. Each move is
//!   stamped with the room's time as the page sees it, and the room walks
//!   the figure from that moment (`arena_rules::LAG`), so the two agree.
//! - A shot is fired, seen and heard at once; it is stamped too, and the
//!   room tests it against where everyone was when the player saw them.
//! - Another's figure that turns out to have turned a moment ago glides
//!   to its new course instead of jumping.
//! - Everything the room has not taken is said again in every question,
//!   with its number, so a question lost on the way costs only time.
//!
//! Nothing here touches the host: the tests drive it against the rules
//! themselves.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::{Ground, M, P};
use arena_rules::wire::{self, flag, FigureView, World};
use arena_rules::{
    hap, maps, newer, shot, speed_of, step_of, trig, weapons, Input, Phase, NOBODY, SLOTS,
};

/// How long a line of the feed shows, in ms.
pub const FEED_MS: i64 = 6_000;
/// How long a tracer shows.
pub const TRACER_MS: i64 = 70;
/// How long a mark on a wall stays, and a puff of dust or blood.
pub const MARK_MS: i64 = 6_000;
pub const PUFF_MS: i64 = 220;
/// A change of direction while moving is sent at most this often.
const MOVE_EVERY: i64 = 30;
/// The way the player looks is sent at most this often.
const AIM_EVERY: i64 = 50;
/// How long another's figure takes to glide onto a new course.
const GLIDE_MS: f32 = 110.0;
/// How long the player's own figure takes to be set right.
const MEND_MS: f32 = 80.0;
/// The most marks kept.
const MARKS: usize = 48;

/// The teams' names.
pub const TEAMS: [&str; 2] = ["Blå", "Röd"];

/// A line a shot drew, in metres of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub since: i64,
}

/// Where a shot ended: a mark on a wall, or a puff of blood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: [f32; 3],
    pub since: i64,
    pub blood: bool,
}

/// A line of the feed: who put out whom with what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    pub by: String,
    pub by_team: u8,
    pub out: String,
    pub out_team: u8,
    pub weapon: u8,
    pub head: bool,
    pub since: i64,
}

/// The page's picture of its room.
pub struct Client {
    pub world: World,
    /// An answer with a world has come.
    pub live: bool,
    pub you: u8,

    /// The room's clock less the page's own, and whether it is known.
    offset: i64,
    synced: bool,
    /// The quickest answer of late, in ms there and back.
    pub rtt: i64,

    seq: u16,
    /// Inputs the room has not taken yet, oldest first.
    queue: Vec<Input>,

    /// What the player's keys ask for: a direction of 256 to the turn,
    /// whether to move, whether to walk.
    dir: u8,
    moving: bool,
    walking: bool,
    move_sent: i64,

    /// Where the player looks, in 65 536ths of a turn, kept finer than
    /// that; and when it was last sent.
    pub yaw: f64,
    pub pitch: f64,
    aim_sent: i64,

    /// The weapon in hand as the page has it, and the scope.
    pub hand: u8,
    pub scoped: bool,
    /// The trigger is held; it was pulled since the last shot.
    trigger: bool,
    pulled: bool,
    /// On the room's clock: the last shot, the next one allowed, the
    /// weapon ready after taking it, a reload's end.
    last_fire: i64,
    next_fire: i64,
    ready: i64,
    pub reload_until: i64,
    burst: u8,
    /// How far the last shots threw the view, in 65 536ths of a turn: it
    /// goes back by itself.
    pub punch: (f32, f32),
    /// Shots since the last answer the room has not taken: the magazine
    /// shows that many fewer.
    pub flash_until: i64,

    /// How far from its course each figure is drawn, in metres, and the
    /// player's own.
    slip: [[f32; 2]; SLOTS],
    mend: [f32; 2],
    seen_hap: u32,
    pub tracers: Vec<Tracer>,
    pub marks: Vec<Mark>,
    pub feed: Vec<Feed>,
    /// When the player last hit someone, and whether in the head.
    pub hit_at: i64,
    pub hit_head: bool,
    /// When the player was last hit, and from which way (a yaw).
    pub hurt_at: i64,
    pub hurt_from: u16,
    /// A line in the middle of the screen, and since when.
    pub message: Option<(String, i64)>,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

/// Units as metres.
pub fn m(v: i64) -> f32 {
    v as f32 / M as f32
}

impl Client {
    pub fn new() -> Client {
        Client {
            world: World::new(),
            live: false,
            you: NOBODY,
            offset: 0,
            synced: false,
            rtt: 0,
            seq: 0,
            queue: Vec::new(),
            dir: 0,
            moving: false,
            walking: false,
            move_sent: i64::MIN / 2,
            yaw: 0.0,
            pitch: 0.0,
            aim_sent: i64::MIN / 2,
            hand: 1,
            scoped: false,
            trigger: false,
            pulled: false,
            last_fire: i64::MIN / 2,
            next_fire: 0,
            ready: 0,
            reload_until: 0,
            burst: 0,
            punch: (0.0, 0.0),
            flash_until: 0,
            slip: [[0.0; 2]; SLOTS],
            mend: [0.0; 2],
            seen_hap: 0,
            tracers: Vec::new(),
            marks: Vec::new(),
            feed: Vec::new(),
            hit_at: i64::MIN / 2,
            hit_head: false,
            hurt_at: i64::MIN / 2,
            hurt_from: 0,
            message: None,
        }
    }

    /// Start over, for another room.
    pub fn forget(&mut self) {
        let (yaw, pitch) = (self.yaw, self.pitch);
        *self = Client::new();
        self.yaw = yaw;
        self.pitch = pitch;
    }

    /// The room's clock at the page's `now`.
    pub fn room_now(&self, now: i64) -> i64 {
        if self.synced {
            (now + self.offset).max(self.world.now)
        } else {
            self.world.now
        }
    }

    /// The map played.
    pub fn map(&self) -> &'static maps::Map {
        maps::get(self.world.map)
    }

    fn ground(&self) -> Ground<'static> {
        self.map().ground()
    }

    /// The player's own figure.
    pub fn me(&self) -> Option<&FigureView> {
        self.world.me()
    }

    pub fn alive(&self) -> bool {
        self.me().is_some_and(|f| f.alive())
    }

    /// The weapon in the player's hand.
    pub fn weapon(&self) -> u8 {
        let Some(f) = self.me() else {
            return weapons::KNIFE;
        };
        match self.hand {
            0 => f.primary,
            1 => f.secondary,
            _ => weapons::KNIFE,
        }
    }

    fn push(&mut self, make: impl FnOnce(u16) -> Input) {
        self.seq = self.seq.wrapping_add(1);
        let input = make(self.seq);
        self.queue.push(input);
    }

    // ---- the answer --------------------------------------------------------

    /// An answer came to a question sent at the page's `sent`; it came at
    /// `now`. False when it cannot be read.
    pub fn answer(&mut self, body: &[u8], sent: i64, now: i64) -> bool {
        let Some(world) = wire::read_view(body) else {
            return false;
        };
        let rtt = (now - sent).max(0);
        // The clock from the quickest answers: the room's time then was
        // half the way there.
        let offset = world.now + rtt / 2 - now;
        if !self.synced || rtt <= self.rtt + 8 {
            self.offset = if self.synced {
                (self.offset * 3 + offset) / 4
            } else {
                offset
            };
            self.synced = true;
        }
        self.rtt = if self.rtt == 0 {
            rtt
        } else {
            (self.rtt * 7 + rtt) / 8
        };
        let room = self.room_now(now);
        // Where things were drawn a moment ago, to glide from.
        let before: [Option<P>; SLOTS] = core::array::from_fn(|i| {
            (self.live && i != usize::from(self.you)).then(|| self.course_pos(i, room))
        });
        let me_before = self.live.then(|| self.my_pos(room));
        let first = !self.live || world.you != self.you || world.matches != self.world.matches;
        // What the room has taken is not said again.
        let ack = world.ack;
        self.queue.retain(|input| {
            let seq = match *input {
                Input::Move { seq, .. }
                | Input::Shot { seq, .. }
                | Input::Reload { seq }
                | Input::Hand { seq, .. }
                | Input::Scope { seq, .. }
                | Input::Buy { seq, .. } => seq,
                Input::Aim { .. } => return false,
            };
            newer(seq, ack)
        });
        let round_before = self.world.round;
        self.world = world;
        self.you = self.world.you;
        self.live = true;
        if first {
            self.seen_hap = self.world.hap_seq;
            if let Some(f) = self.world.me() {
                self.yaw = f64::from(f.yaw);
                self.pitch = 0.0;
                self.hand = f.hand;
                self.dir = f.dir;
                self.moving = false;
            }
        }
        // Without inputs of its own on the way the room's word on the
        // weapon is the page's.
        let taken = !self.queue.iter().any(|i| {
            matches!(
                i,
                Input::Shot { .. } | Input::Hand { .. } | Input::Reload { .. }
            )
        });
        if let Some(f) = self.world.me().copied() {
            if taken {
                self.hand = f.hand;
                self.scoped = f.has(flag::SCOPED);
                let mine = self.world.mine;
                self.next_fire = mine.next_shot;
                self.ready = mine.ready;
                self.reload_until = if mine.reload_end == i64::MAX {
                    0
                } else {
                    mine.reload_end
                };
            }
            if !f.alive() {
                self.trigger = false;
                self.scoped = false;
            }
        }
        // A new round: the figure stands where the room put it and faces
        // the way it faces.
        if self.world.round != round_before && !first {
            if let Some(f) = self.world.me() {
                self.yaw = f64::from(f.yaw);
                self.pitch = 0.0;
            }
            self.punch = (0.0, 0.0);
            self.marks.clear();
        }
        let room = self.room_now(now);
        for (i, was) in before.iter().enumerate() {
            let Some(was) = was else {
                continue;
            };
            let at = self.course_pos(i, room);
            let d = [m(i64::from(was.0 - at.0)), m(i64::from(was.1 - at.1))];
            let near = d[0] * d[0] + d[1] * d[1] < 9.0;
            self.slip[i] = if near && !first {
                [self.slip[i][0] + d[0], self.slip[i][1] + d[1]]
            } else {
                [0.0; 2]
            };
        }
        if let Some(was) = me_before {
            let at = self.my_pos(room);
            let d = [m(i64::from(was.0 - at.0)), m(i64::from(was.1 - at.1))];
            self.mend = if d[0] * d[0] + d[1] * d[1] < 4.0 && !first {
                [self.mend[0] + d[0], self.mend[1] + d[1]]
            } else {
                [0.0; 2]
            };
        }
        self.happenings(now);
        true
    }

    /// What happened since the last answer: tracers and marks of others'
    /// shots, hits, the feed and the lines in the middle.
    fn happenings(&mut self, now: i64) {
        let w = self.world.clone();
        let n = w.n_haps as u32;
        let first = w.hap_seq.wrapping_sub(n);
        let mut haps = Vec::new();
        for k in 0..n {
            let seq = first.wrapping_add(k);
            if seq.wrapping_sub(self.seen_hap) < 0x8000_0000 {
                haps.push(w.haps[k as usize]);
            }
        }
        self.seen_hap = w.hap_seq;
        let room = self.room_now(now);
        for h in haps {
            let at = [
                m(i64::from(h.at.0)),
                m(i64::from(h.at.2)),
                m(i64::from(h.at.1)),
            ];
            match h.kind {
                hap::SHOT => {
                    if h.a != self.you {
                        let from = self.muzzle_of(usize::from(h.a), room);
                        self.tracers.push(Tracer {
                            from,
                            to: at,
                            since: now,
                        });
                    }
                    self.mark(at, h.b != NOBODY, now);
                }
                hap::HIT => {
                    if h.a == self.you {
                        self.hit_at = now;
                        self.hit_head = h.at.2 == 1;
                    }
                    if h.b == self.you {
                        self.hurt_at = now;
                        let me = self.my_pos(room);
                        let them = self.course_pos(usize::from(h.a), room);
                        self.hurt_from =
                            trig::yaw_of(i64::from(them.0 - me.0), i64::from(them.1 - me.1));
                    }
                }
                hap::OUT => {
                    let name = |i: u8| {
                        w.fig
                            .get(usize::from(i))
                            .map(|f| String::from(f.name()))
                            .unwrap_or_default()
                    };
                    let team = |i: u8| w.fig.get(usize::from(i)).map_or(0, |f| f.team());
                    self.feed.push(Feed {
                        by: name(h.a),
                        by_team: team(h.a),
                        out: name(h.b),
                        out_team: team(h.b),
                        weapon: h.c,
                        head: h.at.2 == 1,
                        since: now,
                    });
                    if h.b == self.you {
                        let by = name(h.a);
                        self.message = Some((format!("{by} slog ut dig"), now));
                    }
                }
                hap::ROUND => {
                    let text = match h.a {
                        0 | 1 => format!("{} vann rundan", TEAMS[usize::from(h.a)]),
                        _ => String::from("Ingen vann rundan"),
                    };
                    self.message = Some((text, now));
                }
                hap::MATCH => {
                    let text = match h.a {
                        0 | 1 => format!("{} vann matchen", TEAMS[usize::from(h.a)]),
                        _ => String::from("Matchen är slut"),
                    };
                    self.message = Some((text, now));
                }
                _ => {}
            }
        }
        if self.feed.len() > 6 {
            let extra = self.feed.len() - 6;
            self.feed.drain(..extra);
        }
    }

    fn mark(&mut self, at: [f32; 3], blood: bool, now: i64) {
        self.marks.push(Mark {
            at,
            since: now,
            blood,
        });
        if self.marks.len() > MARKS {
            self.marks.remove(0);
        }
    }

    /// Let go of what has shown long enough.
    pub fn age(&mut self, now: i64, dt: f32) {
        self.tracers.retain(|t| now - t.since < TRACER_MS);
        self.marks
            .retain(|k| now - k.since < if k.blood { PUFF_MS } else { MARK_MS });
        self.feed.retain(|f| now - f.since < FEED_MS);
        if self
            .message
            .as_ref()
            .is_some_and(|(_, at)| now - at > 3_500)
        {
            self.message = None;
        }
        let k = libm::expf(-dt / GLIDE_MS);
        for s in self.slip.iter_mut() {
            *s = [s[0] * k, s[1] * k];
        }
        let k = libm::expf(-dt / MEND_MS);
        self.mend = [self.mend[0] * k, self.mend[1] * k];
        // The view comes back after a shot.
        let k = libm::expf(-dt / 140.0);
        self.punch = (self.punch.0 * k, self.punch.1 * k);
    }

    // ---- where things are --------------------------------------------------

    /// Where figure `i` is at the room's `at` by its course.
    fn course_pos(&self, i: usize, at: i64) -> P {
        let f = &self.world.fig[i];
        let c = f.course;
        self.ground().walk(c.p, c.d, (at - c.t).max(0))
    }

    /// Where figure `i` is drawn at the room's `at`, in metres: x and the
    /// rules' y, glided.
    pub fn drawn(&self, i: usize, at: i64) -> [f32; 2] {
        if i == usize::from(self.you) {
            return self.my_drawn(at);
        }
        let p = self.course_pos(i, at);
        [
            m(i64::from(p.0)) + self.slip[i][0],
            m(i64::from(p.1)) + self.slip[i][1],
        ]
    }

    /// The player's own figure, drawn.
    pub fn my_drawn(&self, at: i64) -> [f32; 2] {
        let p = self.my_pos(at);
        [
            m(i64::from(p.0)) + self.mend[0],
            m(i64::from(p.1)) + self.mend[1],
        ]
    }

    /// The muzzle of figure `i`, roughly: in front of its eye.
    fn muzzle_of(&self, i: usize, at: i64) -> [f32; 3] {
        let p = self.drawn(i, at);
        let f = &self.world.fig[i];
        let (x, z) = trig::flat(f.yaw);
        let k = 0.5 / trig::ONE as f32;
        [p[0] + x as f32 * k, 1.42, p[1] + z as f32 * k]
    }

    /// Where the player's own figure is at the room's `at`: the room's
    /// last course for it, walked through every move the room has not
    /// taken yet, as the room will walk it.
    pub fn my_pos(&self, at: i64) -> P {
        let w = &self.world;
        let Some(f) = w.me() else {
            return (0, 0);
        };
        let ground = self.ground();
        let speed = speed_of(self.weapon(), self.walking, self.scoped);
        let alive = f.alive();
        // From when it may walk: after the freeze, and never outside a
        // round.
        let from = match w.phase {
            Phase::Freeze => w.phase_end,
            Phase::Play | Phase::RoundEnd => i64::MIN,
            _ => i64::MAX,
        };
        let c = f.course;
        // The step it wants from each moment on: the room's course first.
        let first = if w.phase == Phase::Freeze {
            if f.has(flag::MOVING) {
                step_of(f.dir, speed)
            } else {
                (0, 0)
            }
        } else {
            c.d
        };
        let mut wants: Vec<(i64, P)> = Vec::with_capacity(8);
        wants.push((c.t, first));
        let mut last = c.t.max(w.mine.settled);
        for input in &self.queue {
            if let Input::Move { t, dir, moving, .. } = *input {
                let t = t.max(last).max(w.now - arena_rules::LAG).min(at.max(c.t));
                last = t;
                let d = if moving && alive {
                    step_of(dir, speed)
                } else {
                    (0, 0)
                };
                wants.push((t, d));
            }
        }
        walk_wanting(&ground, c.p, &wants, from, at)
    }

    // ---- what the player does ------------------------------------------------

    /// Turn the view by `(dx, dy)` 65 536ths of a turn: right and down.
    pub fn turn(&mut self, dx: f64, dy: f64) {
        self.yaw = wrap(self.yaw + dx);
        let most = f64::from(trig::PITCH_MAX);
        self.pitch = (self.pitch - dy).clamp(-most, most);
    }

    /// The way the player looks, as the room has it.
    pub fn aim(&self) -> (u16, i16) {
        (self.yaw as u16, self.pitch as i16)
    }

    /// The keys ask to go `forward` (−1, 0, 1) and `right`, walking or
    /// running. A change is a move, stamped with the room's time.
    pub fn keys(&mut self, now: i64, forward: i32, right: i32, walking: bool) {
        let moving = (forward != 0 || right != 0) && self.alive();
        // The direction of the keys, turned by the way the player faces.
        let rel = match (forward, right) {
            (1, 0) => 0.0,
            (1, 1) => 8_192.0,
            (0, 1) => 16_384.0,
            (-1, 1) => 24_576.0,
            (-1, 0) => 32_768.0,
            (-1, -1) => 40_960.0,
            (0, -1) => 49_152.0,
            (1, -1) => 57_344.0,
            _ => 0.0,
        };
        let a = wrap(self.yaw + rel);
        let dir = (((a + 128.0) as i64 >> 8) & 255) as u8;
        let dir = if moving { dir } else { self.dir };
        let changed_dir = moving && dir != self.dir;
        let big = moving != self.moving || walking != self.walking;
        if big || (changed_dir && now - self.move_sent >= MOVE_EVERY) {
            self.dir = dir;
            self.moving = moving;
            self.walking = walking;
            self.move_sent = now;
            let t = self.room_now(now);
            self.push(|seq| Input::Move {
                seq,
                t,
                dir,
                moving,
                walking,
            });
        }
    }

    /// The trigger is pulled or let go.
    pub fn trigger(&mut self, down: bool) {
        if down && !self.trigger {
            self.pulled = true;
        }
        self.trigger = down;
    }

    /// Rounds in the magazine of the weapon in hand, as the page has it:
    /// the room's count less the shots it has not taken yet.
    pub fn rounds(&self) -> (u8, u8) {
        let slot = usize::from(self.hand.min(1));
        let mine = &self.world.mine;
        let fired = self
            .queue
            .iter()
            .filter(|i| matches!(i, Input::Shot { .. }))
            .count();
        (
            mine.mag[slot].saturating_sub(fired.min(255) as u8),
            mine.spare[slot],
        )
    }

    /// Fire if the trigger asks for it and the weapon allows: at most one
    /// shot a call. What the shot hit is the room's to say; the page draws
    /// the shot at once, to where the line of the aim meets a solid.
    pub fn fire(&mut self, now: i64) -> bool {
        let room = self.room_now(now);
        if !self.alive() || self.world.phase != Phase::Play {
            self.pulled = false;
            return false;
        }
        let wid = self.weapon();
        let w = *weapons::get(wid);
        if !(self.pulled || (self.trigger && w.automatic)) {
            return false;
        }
        if room < self.next_fire || room < self.ready || room < self.reload_until {
            return false;
        }
        let (mag, spare) = self.rounds();
        if w.magazine > 0 && mag == 0 {
            self.pulled = false;
            if spare > 0 {
                self.reload(now);
            }
            return false;
        }
        self.pulled = false;
        if room - self.last_fire > i64::from(w.interval) + weapons::SETTLE_MS {
            self.burst = 0;
        } else {
            self.burst = (self.burst + 1).min(29);
        }
        self.last_fire = room;
        self.next_fire = room + i64::from(w.interval);
        let (yaw, pitch) = self.aim();
        self.push(|seq| Input::Shot {
            seq,
            t: room,
            yaw,
            pitch,
        });
        // The shot as the page sees it, and the kick.
        let kick = weapons::kick(&w, self.burst);
        let y = (i32::from(yaw) + kick.0) as u16;
        let p = (i32::from(pitch) + kick.1).clamp(-15_000, 15_000) as i16;
        let d = trig::dir(y, p);
        let me = self.my_pos(room);
        let eye = (i64::from(me.0), i64::from(me.1), shot::EYE);
        let end = shot::ray_ground(&self.ground(), eye, d, i64::from(w.reach))
            .unwrap_or(shot::Frac::ZERO)
            .at(eye, d);
        let to = [m(end.0), m(end.2), m(end.1)];
        let from = self.muzzle(room);
        if w.magazine > 0 {
            self.tracers.push(Tracer {
                from,
                to,
                since: now,
            });
        }
        let throw = 1.0 + f32::from(w.kick) / 16.0;
        self.punch = (
            self.punch.0 + kick.0 as f32 * 0.08 * throw,
            self.punch.1 + 18.0 * throw + (kick.1 as f32 * 0.06),
        );
        self.flash_until = now + 45;
        if w.magazine > 0 && mag == 1 && spare > 0 {
            self.reload_until = room + i64::from(w.reload);
        }
        true
    }

    /// The muzzle of the player's own weapon, in front of the eye, right
    /// and down a little.
    pub fn muzzle(&self, room: i64) -> [f32; 3] {
        let p = self.my_drawn(room);
        let yaw = self.yaw as f32 / 65_536.0 * core::f32::consts::TAU;
        let pitch = self.pitch as f32 / 65_536.0 * core::f32::consts::TAU;
        let (sy, cy) = (libm::sinf(yaw), libm::cosf(yaw));
        let (sp, cp) = (libm::sinf(pitch), libm::cosf(pitch));
        let ahead = 0.6;
        [
            p[0] + sy * cp * ahead + cy * 0.12,
            1.6 + sp * ahead - 0.12,
            p[1] + cy * cp * ahead - sy * 0.12,
        ]
    }

    pub fn reload(&mut self, now: i64) {
        let w = weapons::get(self.weapon());
        let (mag, spare) = self.rounds();
        let room = self.room_now(now);
        if !self.alive() || w.magazine == 0 || mag >= w.magazine || spare == 0 {
            return;
        }
        if room < self.reload_until {
            return;
        }
        self.reload_until = room + i64::from(w.reload);
        self.scoped = false;
        self.push(|seq| Input::Reload { seq });
    }

    /// Take the weapon of `slot` in hand.
    pub fn take(&mut self, now: i64, slot: u8) {
        let Some(f) = self.me().copied() else {
            return;
        };
        let has = match slot {
            0 => f.primary != weapons::NONE,
            1 => f.secondary != weapons::NONE,
            _ => true,
        };
        if !has || slot == self.hand || !f.alive() {
            return;
        }
        self.hand = slot;
        self.scoped = false;
        self.burst = 0;
        let room = self.room_now(now);
        self.ready = room + i64::from(weapons::get(self.weapon()).draw);
        self.reload_until = 0;
        self.push(|seq| Input::Hand { seq, slot });
        // The speed changes with the weapon: the moves say so.
        self.moving_again(now);
    }

    /// Raise or lower the scope, on the weapon that has one.
    pub fn scope(&mut self, now: i64) {
        if self.weapon() != weapons::SNIPER || !self.alive() {
            return;
        }
        let room = self.room_now(now);
        if room < self.reload_until {
            return;
        }
        self.scoped = !self.scoped;
        let on = self.scoped;
        self.push(|seq| Input::Scope { seq, on });
        self.moving_again(now);
    }

    fn moving_again(&mut self, now: i64) {
        if self.moving {
            let (dir, moving, walking) = (self.dir, self.moving, self.walking);
            let t = self.room_now(now);
            self.push(|seq| Input::Move {
                seq,
                t,
                dir,
                moving,
                walking,
            });
        }
    }

    pub fn buy(&mut self, item: u8) {
        self.push(|seq| Input::Buy { seq, item });
    }

    /// Whether the player may buy now, as the room last said.
    pub fn may_buy(&self) -> bool {
        self.world.mine.may_buy
    }

    /// Whether there is anything to say that cannot wait for the next
    /// regular question.
    pub fn pressing(&self, now: i64) -> bool {
        !self.queue.is_empty() || now - self.aim_sent > AIM_EVERY
    }

    /// The question: where the player looks and what the room has not
    /// taken yet.
    pub fn ask(&mut self, now: i64, out: &mut [u8]) -> usize {
        self.aim_sent = now;
        wire::write_ask(self.aim(), &self.queue, out)
    }

    /// How far a shot of the player's would stray now, in 65 536ths of a
    /// turn: the crosshair opens with it.
    pub fn spread(&self, room: i64) -> f32 {
        let wid = self.weapon();
        let w = weapons::get(wid);
        let mut s = f32::from(w.spread);
        if wid == weapons::SNIPER && self.scoped {
            s = f32::from(weapons::SCOPED_SPREAD);
        }
        let moving = if self.moving && self.alive() {
            speed_of(wid, self.walking, self.scoped) as f32 / w.speed.max(1) as f32
        } else {
            0.0
        };
        s += f32::from(w.running) * moving;
        if room - self.last_fire <= i64::from(w.interval) + weapons::SETTLE_MS {
            s += f32::from(w.burst) * f32::from(self.burst.min(10));
        }
        s
    }
}

/// An angle in 65 536ths of a turn, brought into one turn.
fn wrap(a: f64) -> f64 {
    a - 65_536.0 * libm::floor(a / 65_536.0)
}

/// Walk from `p` along a list of wanted steps, each from its moment on
/// (the first at the start), until `at`; no step is taken before `from`.
pub fn walk_wanting(ground: &Ground<'_>, mut p: P, wants: &[(i64, P)], from: i64, at: i64) -> P {
    for (k, &(t, d)) in wants.iter().enumerate() {
        let end = wants.get(k + 1).map_or(at, |&(t, _)| t).min(at);
        let start = t.max(from);
        if end > start {
            p = ground.walk(p, d, end - start);
        }
        if end >= at {
            break;
        }
    }
    p
}
