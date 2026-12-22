//! The fight itself, without a picture: a swordsman against a giant crab on
//! a sunken deck, and the whale he may call. Everything is in metres and
//! seconds on the floor's plane, `[x, z]`; a step takes the frame's time and
//! what the keys ask for, and the same steps give the same fight (SPEC §2,
//! principle 5).

use alloc::vec::Vec;

use crate::geo::{chance, cos, sin, sqrt, PI, TAU};

pub(crate) type V2 = [f32; 2];

/// The deck's radius: no one walks beyond it.
pub(crate) const ARENA: f32 = 8.6;
/// The crab's body: how near the swordsman comes, and what a blade reaches.
pub(crate) const BODY: f32 = 1.75;

pub(crate) const HERO_LIFE: f32 = 100.0;
pub(crate) const BOSS_LIFE: f32 = 840.0;

/// The dodge: how long, how far, and when in it nothing hurts.
pub(crate) const ROLL: f32 = 0.62;
const ROLL_WAY: f32 = 4.1;
/// What breath a dodge needs, and what it costs: one may be out of breath
/// and still get away.
const ROLL_NEEDS: f32 = 4.0;
const ROLL_COSTS: f32 = 20.0;
const ROLL_SAFE: (f32, f32) = (0.03, 0.46);
/// The two strikes of the sword: how long each is, when it bites and how
/// much.
pub(crate) const STRIKES: [(f32, f32, f32); 2] = [(0.5, 0.2, 12.0), (0.62, 0.27, 18.0)];
const RUN: f32 = 4.7;
const HURT: f32 = 0.45;
/// How early a key may be.
const EARLY: f32 = 0.22;
/// After a blow nothing hurts for this long.
const MERCY: f32 = 1.0;

/// The whale's visit: how long, and when its water strikes.
pub(crate) const WHALE: f32 = 3.4;
pub(crate) const WHALE_STRIKES: f32 = 1.7;

pub(crate) fn len(a: V2) -> f32 {
    sqrt(a[0] * a[0] + a[1] * a[1])
}

pub(crate) fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

pub(crate) fn add(a: V2, b: V2, k: f32) -> V2 {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

/// The way `yaw` faces: 0 is +z, a quarter turn +x, as `geo::place` turns.
pub(crate) fn ahead(yaw: f32) -> V2 {
    [sin(yaw), cos(yaw)]
}

pub(crate) fn yaw_of(d: V2) -> f32 {
    libm::atan2f(d[0], d[1])
}

/// The shortest turn from `a` to `b`, −π to π.
pub(crate) fn turn(a: f32, b: f32) -> f32 {
    let mut d = (b - a) % TAU;
    if d > PI {
        d -= TAU;
    }
    if d < -PI {
        d += TAU;
    }
    d
}

/// `a` turned towards `b` by at most `most`.
fn towards(a: f32, b: f32, most: f32) -> f32 {
    a + turn(a, b).clamp(-most, most)
}

/// What the player asks for in a step.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Ask {
    /// Where to, as the eye sees it: right and away.
    pub(crate) go: V2,
    pub(crate) strike: bool,
    pub(crate) roll: bool,
    pub(crate) call: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Doing {
    Stand,
    Run,
    /// Rolling along a way, invulnerable in the middle.
    Roll(V2),
    /// Strike 0 or 1, and whether the next is asked for.
    Strike(usize, bool),
    Hurt,
    Fallen,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hero {
    pub(crate) at: V2,
    pub(crate) yaw: f32,
    pub(crate) life: f32,
    /// What a dodge and a strike cost, back by itself: 0–100.
    pub(crate) breath: f32,
    /// What the blade gathers for the whale: 0–100.
    pub(crate) call: f32,
    pub(crate) doing: Doing,
    /// Seconds in what it does.
    pub(crate) t: f32,
    /// Seconds nothing hurts.
    mercy: f32,
    /// Seconds before the breath comes back.
    winded: f32,
}

/// The crab's acts, each with what it aimed at when it began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Act {
    /// Waiting and walking, until the time is out.
    Prowl(f32),
    /// A claw brought down where the swordsman stood: the left or the right.
    Slam {
        left: bool,
        at: V2,
    },
    /// Both claws swept over all before it.
    Sweep,
    /// A run along `way`, from where it stood.
    Rush {
        way: V2,
    },
    /// A leap and a wave over the whole deck, to be rolled through.
    Stomp,
    /// Half its life gone: it roars, and is quicker after.
    Roar,
    /// Helpless.
    Stunned(f32),
    Dead,
}

/// The lengths of an act: how long it warns, how long it strikes and how
/// long it is open after.
pub(crate) fn beats(act: Act, angry: bool) -> (f32, f32, f32) {
    let k = if angry { 0.78 } else { 1.0 };
    match act {
        Act::Slam { .. } => (0.95 * k, 0.12, 0.95),
        Act::Sweep => (0.85 * k, 0.3, 0.9),
        Act::Rush { .. } => (0.95 * k, 0.75, 1.25),
        Act::Stomp => (1.05 * k, 1.15, 0.7),
        Act::Roar => (0.5, 1.1, 0.2),
        Act::Prowl(t) | Act::Stunned(t) => (t, 0.0, 0.0),
        Act::Dead => (f32::MAX, 0.0, 0.0),
    }
}

/// How far a slam and a sweep reach.
pub(crate) const SLAM: f32 = 1.75;
/// How far before the crab its claw comes down, and how long before it does
/// the crab lunges.
const REACH: f32 = 3.0;
const LUNGE: f32 = 0.2;
pub(crate) const SWEEP: f32 = 4.9;
const SWEEP_HALF: f32 = 1.25;
/// The rush: its speed, and how wide it is.
pub(crate) const RUSH: f32 = 12.5;
pub(crate) const RUSH_HALF: f32 = 1.7;
/// The wave: where it starts, how fast it goes and how wide it is.
pub(crate) const WAVE: (f32, f32, f32) = (0.7, 8.0, 0.55);

#[derive(Clone, Copy, Debug)]
pub(crate) struct Boss {
    pub(crate) at: V2,
    pub(crate) yaw: f32,
    pub(crate) life: f32,
    pub(crate) act: Act,
    pub(crate) t: f32,
    /// Acts so far, for the choice of the next, and the last blow.
    pub(crate) acts: u32,
    last: Act,
    /// How fast it walks now, for its legs.
    pub(crate) pace: f32,
    /// How far its legs have walked, for their swing.
    pub(crate) walked: f32,
    /// This act has struck the swordsman.
    struck: bool,
    pub(crate) angry: bool,
}

/// What happened, for the picture and the sound: a kind, a place and when.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    Cut,
    Slam,
    Sweep,
    Rush,
    Wave,
    Roar,
    Hurt,
    Water,
    Bubble,
    /// The whale is called.
    Call,
    Roll,
    Swing,
    Won,
    Fell,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Happened {
    pub(crate) what: What,
    pub(crate) at: V2,
    /// The fight's time then.
    pub(crate) when: f32,
    /// Its number, for its sparks.
    pub(crate) n: u32,
}

/// A healing bubble: where it stands, or gone.
pub(crate) const BUBBLES: [(V2, f32); 2] = [([-6.2, -3.4], 0.62), ([5.6, 4.4], 0.3)];
const HEALS: f32 = 38.0;

pub(crate) struct Fight {
    pub(crate) hero: Hero,
    pub(crate) boss: Boss,
    /// The fight's time in seconds.
    pub(crate) time: f32,
    /// Seconds the whale has been here, if it is.
    pub(crate) whale: Option<f32>,
    /// Where he and the crab were when it was called.
    pub(crate) whale_over: [V2; 2],
    /// Seconds a strike and a dodge asked for are still wanted: a key a
    /// little early counts.
    wants: [f32; 2],
    /// The bubbles taken.
    pub(crate) taken: [bool; 2],
    pub(crate) happened: Vec<Happened>,
    count: u32,
    /// Seconds the fight holds still after a cut that bites.
    hold: f32,
    /// The eye's turn: it looks this way over the deck.
    pub(crate) eye: f32,
}

impl Fight {
    pub(crate) fn new() -> Self {
        Fight {
            hero: Hero {
                at: [0.0, -5.4],
                yaw: 0.0,
                life: HERO_LIFE,
                breath: 100.0,
                call: 0.0,
                doing: Doing::Stand,
                t: 0.0,
                mercy: 0.0,
                winded: 0.0,
            },
            boss: Boss {
                at: [0.0, 3.2],
                yaw: PI,
                life: BOSS_LIFE,
                act: Act::Prowl(1.6),
                t: 0.0,
                acts: 0,
                last: Act::Roar,
                pace: 0.0,
                walked: 0.0,
                struck: false,
                angry: false,
            },
            time: 0.0,
            whale: None,
            whale_over: [[0.0, -5.4], [0.0, 3.2]],
            wants: [0.0; 2],
            taken: [false; 2],
            happened: Vec::new(),
            count: 0,
            hold: 0.0,
            eye: 0.0,
        }
    }

    pub(crate) fn won(&self) -> bool {
        self.boss.act == Act::Dead
    }

    pub(crate) fn lost(&self) -> bool {
        self.hero.doing == Doing::Fallen
    }

    fn note(&mut self, what: What, at: V2) {
        self.count += 1;
        self.happened.push(Happened {
            what,
            at,
            when: self.time,
            n: self.count,
        });
    }

    /// A step of `dt` seconds with what the player asks for.
    pub(crate) fn step(&mut self, dt: f32, ask: &Ask) {
        let dt = dt.clamp(0.0, 0.05);
        for (want, asked) in self.wants.iter_mut().zip([ask.strike, ask.roll]) {
            *want = if asked { EARLY } else { (*want - dt).max(0.0) };
        }
        // The fight holds its breath a moment when the blade bites; what is
        // asked for is kept.
        if self.hold > 0.0 {
            self.hold -= dt;
            return;
        }
        self.time += dt;
        let now = self.time;
        self.happened.retain(|h| now - h.when < 2.5);
        self.hero_step(dt, ask);
        self.boss_step(dt);
        self.whale_step(dt, ask);
        self.apart();
        self.bubbles();
        self.eye_step(dt);
    }

    fn hero_step(&mut self, dt: f32, ask: &Ask) {
        let won = self.won();
        let strike = self.wants[0] > 0.0;
        let roll = self.wants[1] > 0.0;
        let h = &mut self.hero;
        let before = h.t;
        h.t += dt;
        h.mercy = (h.mercy - dt).max(0.0);
        if h.winded > 0.0 {
            h.winded -= dt;
        } else {
            h.breath = (h.breath + 38.0 * dt).min(100.0);
        }
        // The way asked for, turned as the eye is.
        let (s, c) = (sin(self.eye), cos(self.eye));
        let g = ask.go;
        let mut way = [g[0] * c + g[1] * s, -g[0] * s + g[1] * c];
        let l = len(way);
        if l > 1.0 {
            way = [way[0] / l, way[1] / l];
        }
        let moving = l > 0.1;
        let mut happened = None;
        match h.doing {
            Doing::Fallen => {}
            Doing::Hurt => {
                if h.t >= HURT {
                    h.doing = Doing::Stand;
                    h.t = 0.0;
                }
            }
            Doing::Roll(d) => {
                // Quick at first, slow at the end.
                let u = (h.t / ROLL).min(1.0);
                let speed = ROLL_WAY / ROLL * (1.5 - u);
                h.at = add(h.at, d, speed * dt);
                h.yaw = yaw_of(d);
                if h.t >= ROLL {
                    h.doing = Doing::Stand;
                    h.t = 0.0;
                }
            }
            Doing::Strike(k, next) => {
                let (long, bite, harm) = STRIKES[k];
                let next = next || (strike && h.t > 0.1);
                h.doing = Doing::Strike(k, next);
                // A step into the blow.
                if h.t < bite {
                    h.at = add(h.at, ahead(h.yaw), 2.2 * dt);
                }
                if before < bite && h.t >= bite {
                    let d = sub(self.boss.at, h.at);
                    let far = len(d);
                    let off = turn(h.yaw, yaw_of(d)).abs();
                    if far < BODY + 1.75 && off < 1.15 && !won {
                        let open = matches!(self.boss.act, Act::Stunned(_));
                        let harm = harm * if open { 1.8 } else { 1.0 };
                        self.boss.life -= harm;
                        h.call = (h.call + 0.55 * harm).min(100.0);
                        self.hold = 0.05;
                        let k = 1.25 / far.max(0.01);
                        happened = Some((What::Cut, add(h.at, d, k)));
                    }
                }
                // Rolled out of once it has bitten; the next one follows.
                if h.t > bite + 0.08 && roll && h.breath >= ROLL_NEEDS {
                    let d = if moving { way } else { ahead(h.yaw) };
                    h.start_roll(d);
                    happened = Some((What::Roll, h.at));
                } else if h.t >= long * 0.82 && next && k == 0 && h.breath >= 8.0 {
                    h.doing = Doing::Strike(1, false);
                    h.t = 0.0;
                    h.breath -= 12.0;
                    h.winded = 0.5;
                    happened = Some((What::Swing, h.at));
                } else if h.t >= long {
                    h.doing = Doing::Stand;
                    h.t = 0.0;
                }
            }
            Doing::Stand | Doing::Run => {
                if roll && h.breath >= ROLL_NEEDS {
                    let d = if moving { way } else { ahead(h.yaw + PI) };
                    h.start_roll(d);
                    happened = Some((What::Roll, h.at));
                } else if strike && h.breath >= 8.0 {
                    // Towards the crab when it is near, else where he looks.
                    let d = sub(self.boss.at, h.at);
                    if len(d) < 6.0 && !won {
                        h.yaw = yaw_of(d);
                    } else if moving {
                        h.yaw = yaw_of(way);
                    }
                    h.doing = Doing::Strike(0, false);
                    h.t = 0.0;
                    h.breath -= 10.0;
                    h.winded = 0.5;
                    happened = Some((What::Swing, h.at));
                } else if moving {
                    h.at = add(h.at, way, RUN * dt);
                    h.yaw = towards(h.yaw, yaw_of(way), 14.0 * dt);
                    if h.doing != Doing::Run {
                        h.doing = Doing::Run;
                        h.t = 0.0;
                    }
                } else if h.doing == Doing::Run {
                    h.doing = Doing::Stand;
                    h.t = 0.0;
                }
            }
        }
        h.breath = h.breath.max(0.0);
        if let Some((what, at)) = happened {
            match what {
                What::Swing => self.wants[0] = 0.0,
                What::Roll => self.wants = [0.0; 2],
                _ => {}
            }
            self.note(what, at);
        }
    }

    /// The swordsman takes `harm`, unless he rolls or has just been hurt.
    fn hurt(&mut self, harm: f32, from: V2) -> bool {
        let h = &mut self.hero;
        let safe = matches!(h.doing, Doing::Roll(_)) && (ROLL_SAFE.0..ROLL_SAFE.1).contains(&h.t);
        if safe || h.mercy > 0.0 || h.doing == Doing::Fallen {
            return false;
        }
        h.life = (h.life - harm).max(0.0);
        h.mercy = MERCY;
        h.t = 0.0;
        let away = sub(h.at, from);
        let l = len(away).max(0.01);
        h.at = add(h.at, away, 0.5 / l);
        let at = h.at;
        if h.life <= 0.0 {
            h.doing = Doing::Fallen;
            self.note(What::Fell, at);
        } else {
            h.doing = Doing::Hurt;
            self.note(What::Hurt, at);
        }
        true
    }

    fn boss_step(&mut self, dt: f32) {
        if self.boss.act == Act::Dead {
            self.boss.t += dt;
            return;
        }
        if self.boss.life <= 0.0 {
            self.boss.life = 0.0;
            self.boss.act = Act::Dead;
            self.boss.t = 0.0;
            self.boss.pace = 0.0;
            let at = self.boss.at;
            self.note(What::Won, at);
            return;
        }
        let to = sub(self.hero.at, self.boss.at);
        let far = len(to);
        let b = &mut self.boss;
        let before = b.t;
        b.t += dt;
        b.pace = 0.0;
        let (warn, blow, open) = beats(b.act, b.angry);
        let struck_now = before < warn && b.t >= warn;
        let mut happened = None;
        let mut harm = None;
        match b.act {
            Act::Dead | Act::Stunned(_) => {}
            Act::Prowl(_) => {
                b.yaw = towards(b.yaw, yaw_of(to), 1.9 * dt);
                if far > 3.4 {
                    let speed = if b.angry { 2.6 } else { 1.9 };
                    let k = if far > 0.0 { 1.0 / far } else { 0.0 };
                    b.at = add(b.at, to, k * speed * dt);
                    b.pace = speed;
                }
            }
            Act::Slam { at, .. } => {
                if b.t < 0.7 * warn {
                    b.yaw = towards(b.yaw, yaw_of(to), 1.2 * dt);
                }
                // It throws itself forward so that the claw reaches.
                let d = sub(at, b.at);
                let short = len(d) - REACH;
                if (warn - LUNGE..warn).contains(&b.t) && short > 0.0 {
                    b.at = add(
                        b.at,
                        d,
                        (short / len(d)) * (dt / (warn - b.t + dt)).min(1.0),
                    );
                }
                if struck_now {
                    happened = Some((What::Slam, at));
                    if len(sub(self.hero.at, at)) < SLAM {
                        harm = Some((26.0, at));
                    }
                }
            }
            Act::Sweep => {
                if b.t < 0.6 * warn {
                    b.yaw = towards(b.yaw, yaw_of(to), 2.4 * dt);
                }
                if struck_now {
                    happened = Some((What::Sweep, b.at));
                }
                if (warn..warn + blow).contains(&b.t)
                    && !b.struck
                    && far < SWEEP
                    && turn(b.yaw, yaw_of(to)).abs() < SWEEP_HALF
                {
                    harm = Some((22.0, b.at));
                }
            }
            Act::Rush { way } => {
                if struck_now {
                    happened = Some((What::Rush, b.at));
                }
                if (warn..warn + blow).contains(&b.t) {
                    b.at = add(b.at, way, RUSH * dt);
                    b.pace = RUSH;
                    if !b.struck && far < RUSH_HALF + 0.45 {
                        harm = Some((28.0, b.at));
                    }
                }
            }
            Act::Stomp => {
                if struck_now {
                    happened = Some((What::Wave, b.at));
                }
                let r = WAVE.0 + WAVE.1 * (b.t - warn);
                if b.t >= warn && !b.struck && (far - r).abs() < WAVE.2 {
                    harm = Some((18.0, b.at));
                }
            }
            Act::Roar => {
                if struck_now {
                    happened = Some((What::Roar, b.at));
                }
            }
        }
        b.walked += b.pace * dt;
        let over = b.t >= warn + blow + open;
        if let Some((what, at)) = happened {
            self.note(what, at);
        }
        if let Some((much, from)) = harm {
            if self.hurt(much, from) {
                self.boss.struck = true;
            }
        }
        if over {
            self.choose();
        }
    }

    /// The crab's next act: by how far away he is, never the same strike
    /// three times, with a pause between.
    fn choose(&mut self) {
        let to = sub(self.hero.at, self.boss.at);
        let far = len(to);
        let hero = self.hero.at;
        let lost = self.lost();
        let b = &mut self.boss;
        b.t = 0.0;
        b.struck = false;
        if !b.angry && b.life < 0.5 * BOSS_LIFE {
            b.angry = true;
            b.act = Act::Roar;
            return;
        }
        b.acts += 1;
        if lost {
            b.act = Act::Prowl(4.0);
            return;
        }
        if !matches!(b.act, Act::Prowl(_)) {
            b.act = Act::Prowl(if b.angry { 0.55 } else { 0.9 });
            return;
        }
        let k = 1.0 / far.max(0.01);
        let rush = Act::Rush {
            way: [to[0] * k, to[1] * k],
        };
        let slam = Act::Slam {
            // The claw on his side.
            left: turn(b.yaw, yaw_of(to)) > 0.0,
            at: hero,
        };
        // What it may do from here, the likelier more often; not what it
        // did last, so that no two blows in a row are the same.
        let far_off: &[Act] = &[rush, rush, Act::Stomp];
        let near: &[Act] = if b.angry {
            &[slam, Act::Sweep, Act::Stomp, slam, rush]
        } else {
            &[slam, Act::Sweep, slam, Act::Sweep, rush]
        };
        let may = if far > 5.2 { far_off } else { near };
        let same = |a: &Act| core::mem::discriminant(a) == core::mem::discriminant(&b.last);
        let mut i = (chance(b.acts, 17, 3) * may.len() as f32) as usize % may.len();
        for _ in 0..may.len() {
            if !same(&may[i]) {
                break;
            }
            i = (i + 1) % may.len();
        }
        b.act = may[i];
        b.last = b.act;
        if let Act::Rush { way } = b.act {
            b.yaw = yaw_of(way);
        }
    }

    fn whale_step(&mut self, dt: f32, ask: &Ask) {
        if let Some(t) = self.whale {
            let now = t + dt;
            if t < WHALE_STRIKES && now >= WHALE_STRIKES && !self.won() {
                self.boss.life -= 95.0;
                self.boss.act = Act::Stunned(3.0);
                self.boss.t = 0.0;
                self.boss.pace = 0.0;
                let at = self.boss.at;
                self.note(What::Water, at);
            }
            self.whale = (now < WHALE).then_some(now);
        } else if ask.call && self.hero.call >= 100.0 && !self.lost() && !self.won() {
            self.hero.call = 0.0;
            self.whale = Some(0.0);
            self.whale_over = [self.hero.at, self.boss.at];
            let at = self.hero.at;
            self.note(What::Call, at);
        }
    }

    /// Keeps both on the deck and him out of the crab.
    fn apart(&mut self) {
        let edge = |p: V2, r: f32| {
            let l = len(p);
            if l > r {
                [p[0] * r / l, p[1] * r / l]
            } else {
                p
            }
        };
        self.boss.at = edge(self.boss.at, ARENA - 2.0);
        self.hero.at = edge(self.hero.at, ARENA - 0.4);
        let d = sub(self.hero.at, self.boss.at);
        let l = len(d);
        let rolls = matches!(self.hero.doing, Doing::Roll(_));
        // He rolls under it, between its legs.
        if l < BODY && !rolls && !self.won() {
            let out = if l > 0.01 {
                [d[0] / l, d[1] / l]
            } else {
                [0.0, -1.0]
            };
            self.hero.at = add(self.boss.at, out, BODY);
            self.hero.at = edge(self.hero.at, ARENA - 0.4);
        }
    }

    fn bubbles(&mut self) {
        for (k, (at, from)) in BUBBLES.into_iter().enumerate() {
            let there = self.boss.life < from * BOSS_LIFE && !self.taken[k];
            if there && !self.lost() && len(sub(self.hero.at, at)) < 0.9 {
                self.taken[k] = true;
                self.hero.life = (self.hero.life + HEALS).min(HERO_LIFE);
                self.note(What::Bubble, at);
            }
        }
    }

    /// Bubble `k` is on the deck to be taken.
    pub(crate) fn bubble(&self, k: usize) -> bool {
        self.boss.life < BUBBLES[k].1 * BOSS_LIFE && !self.taken[k]
    }

    /// The eye turns so that the crab is ahead of him: slowly when they are
    /// near, so that it does not spin, but quickly when the crab has come
    /// round behind, so that it never stands between him and the eye.
    fn eye_step(&mut self, dt: f32) {
        let d = sub(self.boss.at, self.hero.at);
        let near = 2.4 * ((len(d) - 1.6) / 3.5).clamp(0.0, 1.0);
        let off = turn(self.eye, yaw_of(d));
        let behind = 5.2 * ((off.abs() - 0.5) / 0.9).clamp(0.0, 1.0);
        let most = near.max(behind);
        self.eye += (off * 3.6 * dt).clamp(-most * dt, most * dt);
    }

    /// How hard the picture shakes now, 0–1: from the blows of the last
    /// moments.
    pub(crate) fn shake(&self) -> f32 {
        let mut s = 0.0f32;
        for h in &self.happened {
            let (much, long) = match h.what {
                What::Slam | What::Wave => (1.0, 0.45),
                What::Water | What::Won => (0.9, 0.7),
                What::Hurt | What::Fell => (0.6, 0.3),
                What::Roar => (0.5, 0.9),
                What::Cut => (0.16, 0.12),
                _ => continue,
            };
            let u = (self.time - h.when) / long;
            if u < 1.0 {
                s = s.max(much * (1.0 - u));
            }
        }
        s
    }
}

impl Hero {
    fn start_roll(&mut self, d: V2) {
        self.doing = Doing::Roll(d);
        self.t = 0.0;
        self.breath = (self.breath - ROLL_COSTS).max(0.0);
        self.winded = 0.6;
        self.yaw = yaw_of(d);
    }
}
