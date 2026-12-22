//! The meadow's rules, without a picture: a swordsman and his bear against
//! three thorn hearts that wither the meadow round them, and the shadows
//! that rise to guard them. Everything is in metres and seconds on the
//! ground's plane, `[x, z]`; the same steps give the same fight (SPEC §2,
//! principle 5).
//!
//! One heart at a time is the goal. Coming near wakes it: shadows rise
//! round it, a few at a time may strike, and it throws up thorns where the
//! ground went red. The bear follows him, strikes on its own what comes
//! too near, and rushes through them all when he calls.

use alloc::vec::Vec;

use vy_sdk::math::{atan2, cos, sin, sqrt};
use vy_sdk::space::{chance, turn, TAU};

pub(crate) type V2 = [f32; 2];

/// The meadow he may walk: a disc of this radius.
pub(crate) const MEADOW: f32 = 34.0;

pub(crate) const HERO_LIFE: f32 = 100.0;

/// The hearts: where they are, and how many shadows guard each.
pub(crate) const HEARTS: [(V2, u32); 3] =
    [([-3.0, 4.0], 14), ([19.0, 12.0], 18), ([-11.0, 25.0], 24)];
pub(crate) const HEART_LIFE: f32 = 16.0;
/// How thick a heart is: nobody walks through it.
pub(crate) const HEART_WIDE: f32 = 1.35;
/// How near he wakes it.
const WAKES: f32 = 13.0;
/// The most shadows at once.
pub(crate) const MOST: usize = 14;

/// The dodge: how long, how far, and when in it nothing hurts.
pub(crate) const ROLL: f32 = 0.6;
const ROLL_WAY: f32 = 4.4;
const ROLL_SAFE: f32 = 0.45;
const ROLL_NEEDS: f32 = 4.0;
const ROLL_COSTS: f32 = 18.0;
/// The two strikes of the sword: how long each is, when it bites and how
/// much. They bite everyone in their arc.
pub(crate) const STRIKES: [(f32, f32, f32); 2] = [(0.46, 0.18, 1.0), (0.58, 0.24, 2.0)];
pub(crate) const BLADE: f32 = 2.5;
const RUN: f32 = 5.6;
const HURT: f32 = 0.35;
const MERCY: f32 = 0.9;
/// How early a key may be.
const EARLY: f32 = 0.22;

/// A shadow's strike: how long it warns, how long the blow is, how far it
/// reaches and how much it hurts.
pub(crate) const WARN: f32 = 0.75;
pub(crate) const BLOW: f32 = 0.45;
pub(crate) const REACH: f32 = 2.2;
pub(crate) const HALF: f32 = 0.6;
const HARM: f32 = 10.0;
/// How long one takes to rise, to be struck and to be gone.
pub(crate) const RISE: f32 = 0.8;
pub(crate) const STAGGER: f32 = 0.42;
pub(crate) const GONE: f32 = 1.1;

/// A heart's thorns: how long the ground warns, how long they stand, how
/// wide each lot is and how much it hurts.
pub(crate) const THORN_WARN: f32 = 1.0;
pub(crate) const THORN_LONG: f32 = 0.9;
pub(crate) const THORN_WIDE: f32 = 1.5;
const THORN_HARM: f32 = 14.0;

/// The bear: its own strike, and its rush: how fast, how long and how wide.
pub(crate) const SLAP: (f32, f32) = (0.95, 0.42);
const SLAP_REACH: f32 = 2.9;
const SLAP_REST: f32 = 1.6;
pub(crate) const RUSH: f32 = 1.25;
const RUSH_PACE: f32 = 13.0;
const RUSH_WIDE: f32 = 1.9;
const RUSH_HARM: f32 = 5.0;

/// How long the meadow takes to bloom again round a beaten heart.
pub(crate) const BLOOM: f32 = 2.6;

pub(crate) fn len(a: V2) -> f32 {
    sqrt(a[0] * a[0] + a[1] * a[1])
}

pub(crate) fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

pub(crate) fn add(a: V2, b: V2, k: f32) -> V2 {
    [a[0] + b[0] * k, a[1] + b[1] * k]
}

/// The way `yaw` faces, as `space::place` turns.
pub(crate) fn ahead(yaw: f32) -> V2 {
    [sin(yaw), cos(yaw)]
}

pub(crate) fn yaw_of(d: V2) -> f32 {
    atan2(d[0], d[1])
}

fn towards(a: f32, b: f32, most: f32) -> f32 {
    a + turn(a, b).clamp(-most, most)
}

/// What the player asks for in a step; `go` is the way over the ground.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Ask {
    pub(crate) go: V2,
    pub(crate) strike: bool,
    pub(crate) roll: bool,
    pub(crate) call: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Doing {
    Stand,
    Run,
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
    pub(crate) breath: f32,
    /// What the blade gathers for the bear: 0–100.
    pub(crate) call: f32,
    pub(crate) doing: Doing,
    pub(crate) t: f32,
    mercy: f32,
    winded: f32,
}

/// What a shadow does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Does {
    /// Up out of the ground.
    Rises,
    /// After him.
    Runs,
    /// In the ring round him, waiting for its turn.
    Waits,
    /// It stands still and the ground goes red.
    Warns,
    Strikes,
    /// Struck, thrown this way.
    Staggers(V2),
    /// Beaten.
    Goes,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Shade {
    pub(crate) at: V2,
    pub(crate) yaw: f32,
    pub(crate) does: Does,
    pub(crate) t: f32,
    /// Strikes it stands.
    left: f32,
    /// Its number: how large it is, its pace and where in its step it is.
    pub(crate) n: u32,
}

/// What the bear does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Bears {
    Stands,
    Runs,
    Slaps,
    /// Through them all, this way.
    Rushes(V2),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bear {
    pub(crate) at: V2,
    pub(crate) yaw: f32,
    pub(crate) does: Bears,
    pub(crate) t: f32,
    rest: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Heart {
    pub(crate) at: V2,
    pub(crate) life: f32,
    pub(crate) awake: bool,
    /// Seconds since it was beaten.
    pub(crate) gone: Option<f32>,
    /// Shadows it has yet to raise, and seconds to the next.
    guards: u32,
    next: f32,
    /// Seconds to its next thorns.
    throws: f32,
    /// Seconds since it was last struck.
    pub(crate) struck: f32,
}

/// Thorns out of the ground at `at`, warned of for `THORN_WARN` first.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Thorns {
    pub(crate) at: V2,
    pub(crate) t: f32,
    pub(crate) n: u32,
}

/// What happened, for the picture and the sound.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum What {
    Swing,
    Cut,
    Claw,
    Hurt,
    Fell,
    Roll,
    Beaten,
    /// A heart wakes, throws up its thorns, is struck and is beaten.
    Wakes,
    Thorns,
    Chop,
    Blooms,
    /// The bear strikes, and rushes.
    Slap,
    Rush,
    Won,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Happened {
    pub(crate) what: What,
    pub(crate) at: V2,
    pub(crate) when: f32,
    pub(crate) n: u32,
}

pub(crate) struct Fight {
    pub(crate) hero: Hero,
    pub(crate) bear: Bear,
    pub(crate) hearts: [Heart; 3],
    pub(crate) shades: Vec<Shade>,
    pub(crate) thorns: Vec<Thorns>,
    pub(crate) time: f32,
    pub(crate) happened: Vec<Happened>,
    count: u32,
    risen: u32,
    hold: f32,
    wants: [f32; 2],
    done: bool,
}

impl Fight {
    pub(crate) fn new() -> Self {
        Fight {
            hero: Hero {
                at: [0.0, -17.0],
                yaw: 0.0,
                life: HERO_LIFE,
                breath: 100.0,
                call: 60.0,
                doing: Doing::Stand,
                t: 0.0,
                mercy: 0.0,
                winded: 0.0,
            },
            bear: Bear {
                at: [2.9, -14.4],
                yaw: -0.1,
                does: Bears::Stands,
                t: 0.0,
                rest: 0.0,
            },
            hearts: HEARTS.map(|(at, guards)| Heart {
                at,
                life: HEART_LIFE,
                awake: false,
                gone: None,
                guards,
                next: 0.0,
                throws: 4.0,
                struck: 9.0,
            }),
            shades: Vec::with_capacity(MOST),
            thorns: Vec::new(),
            time: 0.0,
            happened: Vec::new(),
            count: 0,
            risen: 0,
            hold: 0.0,
            wants: [0.0; 2],
            done: false,
        }
    }

    pub(crate) fn won(&self) -> bool {
        self.done
    }

    pub(crate) fn lost(&self) -> bool {
        self.hero.doing == Doing::Fallen
    }

    /// The heart he is after: the first that is left.
    pub(crate) fn goal(&self) -> Option<usize> {
        self.hearts.iter().position(|h| h.gone.is_none())
    }

    pub(crate) fn left(&self) -> usize {
        self.hearts.iter().filter(|h| h.gone.is_none()).count()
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

    /// One in seven is larger and stands more.
    pub(crate) fn large(n: u32) -> bool {
        n.is_multiple_of(7)
    }

    /// Time goes on without a fight, before it: the bear breathes.
    pub(crate) fn rest(&mut self, dt: f32) {
        self.time += dt;
        self.bear.t += dt;
        self.hero.t += dt;
    }

    pub(crate) fn step(&mut self, dt: f32, ask: &Ask) {
        let dt = dt.clamp(0.0, 0.05);
        for (want, asked) in self.wants.iter_mut().zip([ask.strike, ask.roll]) {
            *want = if asked { EARLY } else { (*want - dt).max(0.0) };
        }
        if self.hold > 0.0 {
            self.hold -= dt;
            return;
        }
        self.time += dt;
        let now = self.time;
        self.happened.retain(|h| now - h.when < 1.6);
        self.hero_step(dt, ask);
        self.bear_step(dt, ask);
        self.shades_step(dt);
        self.hearts_step(dt);
        self.apart(dt);
        if !self.done && self.left() == 0 {
            self.done = true;
            let at = self.hero.at;
            self.note(What::Won, at);
        }
    }

    #[inline(never)]
    fn hero_step(&mut self, dt: f32, ask: &Ask) {
        let strike = self.wants[0] > 0.0;
        let roll = self.wants[1] > 0.0;
        let near = self.nearest();
        let h = &mut self.hero;
        let before = h.t;
        h.t += dt;
        h.mercy = (h.mercy - dt).max(0.0);
        if h.winded > 0.0 {
            h.winded -= dt;
        } else {
            h.breath = (h.breath + 42.0 * dt).min(100.0);
        }
        let mut way = ask.go;
        let l = len(way);
        if l > 1.0 {
            way = [way[0] / l, way[1] / l];
        }
        let moving = l > 0.1;
        let mut happened = None;
        let mut bite = None;
        match h.doing {
            Doing::Fallen => {}
            Doing::Hurt => {
                if h.t >= HURT {
                    (h.doing, h.t) = (Doing::Stand, 0.0);
                }
            }
            Doing::Roll(d) => {
                let u = (h.t / ROLL).min(1.0);
                h.at = add(h.at, d, ROLL_WAY / ROLL * (1.5 - u) * dt);
                h.yaw = yaw_of(d);
                if h.t >= ROLL {
                    (h.doing, h.t) = (Doing::Stand, 0.0);
                }
            }
            Doing::Strike(k, next) => {
                let (long, bites, harm) = STRIKES[k];
                let next = next || (strike && h.t > 0.1);
                h.doing = Doing::Strike(k, next);
                if h.t < bites {
                    h.at = add(h.at, ahead(h.yaw), 3.0 * dt);
                }
                if before < bites && h.t >= bites {
                    bite = Some((k, harm));
                }
                if h.t > bites + 0.06 && roll && h.breath >= ROLL_NEEDS {
                    let d = if moving { way } else { ahead(h.yaw) };
                    h.start_roll(d);
                    happened = Some(What::Roll);
                } else if h.t >= long * 0.8 && next && h.breath >= 6.0 {
                    // One after the other for as long as he has breath.
                    if moving {
                        h.yaw = yaw_of(way);
                    } else if let Some(d) = near {
                        h.yaw = yaw_of(d);
                    }
                    h.doing = Doing::Strike(1 - k, false);
                    h.t = 0.0;
                    h.breath -= 9.0;
                    h.winded = 0.4;
                    happened = Some(What::Swing);
                } else if h.t >= long {
                    (h.doing, h.t) = (Doing::Stand, 0.0);
                }
            }
            Doing::Stand | Doing::Run => {
                if roll && h.breath >= ROLL_NEEDS {
                    let d = if moving { way } else { ahead(h.yaw) };
                    h.start_roll(d);
                    happened = Some(What::Roll);
                } else if strike && h.breath >= 6.0 {
                    // Where he walks, else at the nearest of them.
                    if moving {
                        h.yaw = yaw_of(way);
                    } else if let Some(d) = near.filter(|d| len(*d) < 5.0) {
                        h.yaw = yaw_of(d);
                    }
                    (h.doing, h.t) = (Doing::Strike(0, false), 0.0);
                    h.breath -= 8.0;
                    h.winded = 0.4;
                    happened = Some(What::Swing);
                } else if moving {
                    h.at = add(h.at, way, RUN * dt);
                    h.yaw = towards(h.yaw, yaw_of(way), 15.0 * dt);
                    if h.doing != Doing::Run {
                        (h.doing, h.t) = (Doing::Run, 0.0);
                    }
                } else if h.doing == Doing::Run {
                    (h.doing, h.t) = (Doing::Stand, 0.0);
                }
            }
        }
        h.breath = h.breath.max(0.0);
        let (at, yaw) = (h.at, h.yaw);
        if let Some((k, harm)) = bite {
            // The second goes further round.
            let half = [1.15, 1.9][k];
            let hits = |d: V2| turn(yaw, yaw_of(d)).abs() < half;
            let cut = self.cut(at, hits, BLADE, harm);
            let chopped = self.chop(at, hits, BLADE, harm);
            if cut || chopped {
                self.hold = 0.035;
            }
        }
        if let Some(what) = happened {
            match what {
                What::Swing => self.wants[0] = 0.0,
                _ => self.wants = [0.0; 2],
            }
            self.note(what, at);
        }
    }

    /// From him to what he strikes at when he does not say: the nearest
    /// shadow that stands, or the heart's rim when it is nearer.
    fn nearest(&self) -> Option<V2> {
        let here = self.hero.at;
        let heart = self.goal().map(|g| {
            let d = sub(self.hearts[g].at, here);
            (d, len(d) - HEART_WIDE)
        });
        self.shades
            .iter()
            .filter(|s| !matches!(s.does, Does::Goes | Does::Rises))
            .map(|s| sub(s.at, here))
            .map(|d| (d, len(d)))
            .chain(heart)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(d, _)| d)
    }

    /// Strikes every shadow within `reach` of `from` that `hits` picks by
    /// where it is from there; true when there was one.
    fn cut(&mut self, from: V2, hits: impl Fn(V2) -> bool, reach: f32, harm: f32) -> bool {
        let mut cuts = Vec::new();
        for s in &mut self.shades {
            let d = sub(s.at, from);
            let l = len(d);
            if matches!(s.does, Does::Goes) || l > reach || !hits(d) {
                continue;
            }
            s.left -= harm;
            s.t = 0.0;
            let k = 1.0 / l.max(0.05);
            cuts.push((s.at, s.left <= 0.0));
            s.does = if s.left <= 0.0 {
                Does::Goes
            } else {
                Does::Staggers([d[0] * k, d[1] * k])
            };
        }
        for (at, gone) in &cuts {
            self.note(What::Cut, *at);
            if *gone {
                self.hero.call = (self.hero.call + 9.0).min(100.0);
                self.note(What::Beaten, *at);
            }
        }
        !cuts.is_empty()
    }

    /// Strikes the heart when its rim is within `reach` of `from` and
    /// `hits` picks it; true when it was struck.
    fn chop(&mut self, from: V2, hits: impl Fn(V2) -> bool, reach: f32, harm: f32) -> bool {
        let Some(g) = self.goal() else {
            return false;
        };
        let h = &mut self.hearts[g];
        let d = sub(h.at, from);
        let l = len(d);
        if l > reach + HEART_WIDE || !hits(d) {
            return false;
        }
        h.awake = true;
        h.life = (h.life - harm).max(0.0);
        h.struck = 0.0;
        let rim = add(h.at, d, -HEART_WIDE / l.max(0.05));
        let beaten = h.life <= 0.0;
        let at = h.at;
        if beaten {
            h.gone = Some(0.0);
        }
        self.note(What::Chop, rim);
        if beaten {
            // Its shadows go with it, and he gets his strength back.
            for s in &mut self.shades {
                if s.does != Does::Goes {
                    (s.does, s.t) = (Does::Goes, 0.0);
                }
            }
            self.thorns.clear();
            self.hero.life = (self.hero.life + 45.0).min(HERO_LIFE);
            self.hero.call = (self.hero.call + 25.0).min(100.0);
            self.note(What::Blooms, at);
        }
        true
    }

    #[inline(never)]
    fn bear_step(&mut self, dt: f32, ask: &Ask) {
        let hero = self.hero;
        let goal = self.goal().map(|g| self.hearts[g].at);
        let nearest = |at: V2, shades: &[Shade]| {
            shades
                .iter()
                .filter(|s| !matches!(s.does, Does::Goes | Does::Rises))
                .map(|s| sub(s.at, at))
                .min_by(|a, b| len(*a).total_cmp(&len(*b)))
        };
        let near = nearest(self.bear.at, &self.shades);
        let b = &mut self.bear;
        let before = b.t;
        b.t += dt;
        b.rest = (b.rest - dt).max(0.0);
        let calls = ask.call && hero.call >= 100.0 && !matches!(b.does, Bears::Rushes(_));
        if calls && hero.doing != Doing::Fallen && !self.done {
            // At the heart when it is near, else at the shadows, else the
            // way he looks.
            let to = goal
                .map(|g| sub(g, b.at))
                .filter(|d| len(*d) < 17.0)
                .or(near)
                .unwrap_or(ahead(hero.yaw));
            let k = 1.0 / len(to).max(0.05);
            (b.does, b.t) = (Bears::Rushes([to[0] * k, to[1] * k]), 0.0);
            b.yaw = yaw_of(to);
            let at = b.at;
            self.hero.call = 0.0;
            self.note(What::Rush, at);
            return;
        }
        match b.does {
            Bears::Rushes(way) => {
                let pace = RUSH_PACE * (6.0 * b.t).min(1.0) * ((RUSH - b.t) * 5.0).clamp(0.0, 1.0);
                b.at = add(b.at, way, pace * dt);
                if b.t >= RUSH {
                    (b.does, b.t, b.rest) = (Bears::Stands, 0.0, 0.6);
                    return;
                }
                let at = b.at;
                self.cut(at, |_| true, RUSH_WIDE, 3.0);
                if self.chop(at, |_| true, 0.9, RUSH_HARM) {
                    // It is thrown back from the heart and is done.
                    self.bear.at = add(self.bear.at, way, -0.9);
                    (self.bear.does, self.bear.t) = (Bears::Stands, 0.0);
                    self.bear.rest = 0.8;
                }
            }
            Bears::Slaps => {
                let (long, bites) = SLAP;
                if before < bites && b.t >= bites {
                    let (at, yaw) = (b.at, b.yaw);
                    b.rest = SLAP_REST;
                    self.cut(at, |d| turn(yaw, yaw_of(d)).abs() < 1.2, SLAP_REACH, 2.0);
                } else if b.t >= long {
                    (b.does, b.t) = (Bears::Stands, 0.0);
                }
            }
            Bears::Stands | Bears::Runs => {
                if let Some(d) = near.filter(|d| len(*d) < SLAP_REACH - 0.3 && b.rest <= 0.0) {
                    b.yaw = yaw_of(d);
                    (b.does, b.t) = (Bears::Slaps, 0.0);
                    let at = b.at;
                    self.note(What::Slap, at);
                    return;
                }
                // Beside him, to the right of the way to the goal.
                let to = goal.map_or(ahead(hero.yaw), |g| sub(g, hero.at));
                let k = 1.0 / len(to).max(0.05);
                let (fx, fz) = (to[0] * k, to[1] * k);
                let place = add(add(hero.at, [fz, -fx], 3.0), [fx, fz], 2.4);
                let d = sub(place, b.at);
                let l = len(d);
                let runs = l > if b.does == Bears::Runs { 0.35 } else { 1.3 };
                if runs {
                    let pace = (2.0 * l).clamp(1.2, RUN + 1.2);
                    b.at = add(b.at, d, pace / l * dt);
                    b.yaw = towards(b.yaw, yaw_of(d), 8.0 * dt);
                } else {
                    let look = near.filter(|d| len(*d) < 9.0).unwrap_or(to);
                    b.yaw = towards(b.yaw, yaw_of(look), 3.0 * dt);
                }
                let does = if runs { Bears::Runs } else { Bears::Stands };
                if does != b.does {
                    (b.does, b.t) = (does, 0.0);
                }
            }
        }
    }

    /// How many may strike at once: more with every heart beaten.
    fn turns(&self) -> usize {
        1 + (HEARTS.len() - self.left()).min(2)
    }

    #[inline(never)]
    fn shades_step(&mut self, dt: f32) {
        let hero = self.hero.at;
        let over = self.lost() || self.done;
        let mut free = self.turns().saturating_sub(
            self.shades
                .iter()
                .filter(|s| matches!(s.does, Does::Warns | Does::Strikes))
                .count(),
        );
        let time = self.time;
        let mut blow = None;
        let mut claws = Vec::new();
        for s in &mut self.shades {
            let before = s.t;
            s.t += dt;
            let d = sub(hero, s.at);
            let far = len(d);
            let k = 1.0 / far.max(0.01);
            match s.does {
                Does::Rises => {
                    if s.t >= RISE {
                        (s.does, s.t) = (Does::Runs, 0.0);
                    }
                }
                Does::Runs | Does::Waits => {
                    s.yaw = towards(s.yaw, yaw_of(d), 6.0 * dt);
                    // Each its own place in the ring, wandering round.
                    let ring = 3.0 + 3.0 * chance(s.n, 3, 7);
                    let mine = REACH - 0.5;
                    let its_turn = free > 0
                        && !over
                        && far < 6.5
                        && s.t > 0.3
                        && chance(s.n, (time * 2.0) as u32, 11) > 0.55;
                    if its_turn && far < mine + 0.25 {
                        free -= 1;
                        (s.does, s.t) = (Does::Warns, 0.0);
                        continue;
                    }
                    let goal = if its_turn { mine } else { ring };
                    let pace = 2.9 + 1.5 * chance(s.n, 4, 7);
                    let runs = far > goal + 0.5;
                    if runs {
                        s.at = add(s.at, d, k * pace * dt);
                    } else {
                        // Sideways, half of them each way, and back when he
                        // comes too near.
                        let way = if s.n % 2 == 0 { 0.8 } else { -0.8 };
                        s.at = add(s.at, [d[1] * k, -d[0] * k], way * dt);
                        if far < goal - 0.6 {
                            s.at = add(s.at, d, -k * 1.5 * dt);
                        }
                    }
                    s.does = if runs { Does::Runs } else { Does::Waits };
                }
                Does::Warns => {
                    if s.t < 0.6 * WARN {
                        s.yaw = towards(s.yaw, yaw_of(d), 3.0 * dt);
                    }
                    if s.t >= WARN {
                        (s.does, s.t) = (Does::Strikes, 0.0);
                        claws.push(s.at);
                    }
                }
                Does::Strikes => {
                    if s.t < 0.18 {
                        s.at = add(s.at, ahead(s.yaw), 3.5 * dt);
                    }
                    let bites = before < 0.12 && s.t >= 0.12;
                    if bites && far < REACH && turn(s.yaw, yaw_of(d)).abs() < HALF + 0.3 {
                        blow = Some(s.at);
                    }
                    if s.t >= BLOW {
                        (s.does, s.t) = (Does::Waits, 0.0);
                    }
                }
                Does::Staggers(way) => {
                    s.at = add(s.at, way, 5.0 * (1.0 - s.t / STAGGER).max(0.0) * dt);
                    if s.t >= STAGGER {
                        (s.does, s.t) = (Does::Runs, 0.0);
                    }
                }
                Does::Goes => {}
            }
        }
        self.shades.retain(|s| s.does != Does::Goes || s.t < GONE);
        for at in claws {
            self.note(What::Claw, at);
        }
        if let Some(from) = blow {
            self.hurt(from, HARM);
        }
    }

    #[inline(never)]
    fn hearts_step(&mut self, dt: f32) {
        for h in &mut self.hearts {
            h.struck += dt;
            if let Some(t) = &mut h.gone {
                *t += dt;
            }
        }
        // Thorns out of the ground.
        let hero = self.hero.at;
        let mut bitten = None;
        let mut up = None;
        for th in &mut self.thorns {
            let before = th.t;
            th.t += dt;
            if before < THORN_WARN && th.t >= THORN_WARN {
                up = Some(th.at);
                if len(sub(hero, th.at)) < THORN_WIDE {
                    bitten = Some(th.at);
                }
            }
        }
        self.thorns.retain(|th| th.t < THORN_WARN + THORN_LONG);
        if let Some(at) = up {
            self.note(What::Thorns, at);
        }
        if let Some(from) = bitten {
            self.hurt(from, THORN_HARM);
        }
        let over = self.lost() || self.done;
        let Some(g) = self.goal().filter(|_| !over) else {
            return;
        };
        let there = self.shades.iter().filter(|s| s.does != Does::Goes).count();
        let (at, far) = (self.hearts[g].at, len(sub(hero, self.hearts[g].at)));
        let h = &mut self.hearts[g];
        if !h.awake {
            if far < WAKES {
                h.awake = true;
                h.throws = 5.0;
                self.note(What::Wakes, at);
            }
            return;
        }
        h.next -= dt;
        let room = (7 + 3 * g).min(MOST);
        if h.guards > 0 && h.next <= 0.0 && there < room {
            h.guards -= 1;
            h.next = if there * 2 < room { 0.25 } else { 1.1 };
            self.risen += 1;
            let n = self.risen;
            let a = TAU * chance(n, 21, 5);
            let r = 2.6 + 4.6 * chance(n, 22, 5);
            let at = add(at, [cos(a), sin(a)], r);
            self.shades.push(Shade {
                at,
                yaw: yaw_of(sub(hero, at)),
                does: Does::Rises,
                t: 0.0,
                left: if Self::large(n) { 4.0 } else { 2.0 },
                n,
            });
        }
        let h = &mut self.hearts[g];
        h.throws -= dt;
        if h.throws <= 0.0 && far < WAKES {
            // One where he stands and the others round the heart, more
            // from the second and the third.
            h.throws = 4.6 - 0.6 * g as f32;
            for k in 0..3 + 2 * g as u32 {
                self.count += 1;
                let n = self.count;
                let at = if k == 0 {
                    hero
                } else {
                    let a = TAU * (k as f32 / (2.0 + 2.0 * g as f32) + 0.13 * chance(n, 3, 9));
                    add(at, [cos(a), sin(a)], 3.4 + 1.8 * chance(n, 4, 9))
                };
                self.thorns.push(Thorns {
                    at,
                    t: -0.12 * k as f32,
                    n,
                });
            }
        }
    }

    fn hurt(&mut self, from: V2, harm: f32) {
        let h = &mut self.hero;
        let safe = matches!(h.doing, Doing::Roll(_)) && h.t < ROLL_SAFE;
        if safe || h.mercy > 0.0 || h.doing == Doing::Fallen {
            return;
        }
        h.life = (h.life - harm).max(0.0);
        h.mercy = MERCY;
        h.t = 0.0;
        let away = sub(h.at, from);
        h.at = add(h.at, away, 0.4 / len(away).max(0.01));
        let at = h.at;
        if h.life <= 0.0 {
            h.doing = Doing::Fallen;
            self.note(What::Fell, at);
        } else {
            h.doing = Doing::Hurt;
            self.note(What::Hurt, at);
        }
    }

    /// Keeps everyone in the meadow, out of the hearts and out of each
    /// other.
    fn apart(&mut self, dt: f32) {
        let n = self.shades.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.shades[i], &self.shades[j]);
                if a.does == Does::Goes || b.does == Does::Goes {
                    continue;
                }
                let d = sub(b.at, a.at);
                let l = len(d).max(0.02);
                if l < 1.1 {
                    let k = (1.1 - l) / l * (6.0 * dt).min(0.5);
                    self.shades[i].at = add(self.shades[i].at, d, -k);
                    self.shades[j].at = add(self.shades[j].at, d, k);
                }
            }
        }
        // `p` moved out of the disc of `wide` round `c`.
        let out_of = |p: V2, c: V2, wide: f32| {
            let d = sub(p, c);
            let l = len(d);
            if l >= wide {
                p
            } else if l > 0.01 {
                add(c, d, wide / l)
            } else {
                [c[0], c[1] - wide]
            }
        };
        let hearts = self.hearts;
        let keep = |p: V2, own: f32| {
            let mut p = p;
            for h in hearts.iter().filter(|h| h.gone.is_none()) {
                p = out_of(p, h.at, HEART_WIDE + own);
            }
            let l = len(p);
            if l > MEADOW {
                p = [p[0] * MEADOW / l, p[1] * MEADOW / l];
            }
            p
        };
        self.hero.at = keep(self.hero.at, 0.35);
        let hero = self.hero.at;
        let rolls = matches!(self.hero.doing, Doing::Roll(_));
        for s in &mut self.shades {
            if s.does == Does::Goes {
                continue;
            }
            if !rolls {
                s.at = out_of(s.at, hero, 0.9);
            }
            s.at = out_of(s.at, self.bear.at, 1.2);
            s.at = keep(s.at, 0.3);
        }
        if !matches!(self.bear.does, Bears::Rushes(_)) {
            self.bear.at = keep(out_of(self.bear.at, hero, 1.5), 0.9);
        } else {
            self.bear.at = keep(self.bear.at, 0.5);
        }
    }

    /// How hard the picture shakes now, 0–1.
    pub(crate) fn shake(&self) -> f32 {
        let mut s = 0.0f32;
        for h in &self.happened {
            let (much, long) = match h.what {
                What::Blooms => (0.9, 0.7),
                What::Thorns => (0.45, 0.3),
                What::Rush | What::Wakes => (0.35, 0.5),
                What::Hurt | What::Fell => (0.55, 0.3),
                What::Cut | What::Chop => (0.13, 0.1),
                _ => continue,
            };
            let u = (self.time - h.when) / long;
            if u < 1.0 {
                s = s.max(much * (1.0 - u));
            }
        }
        s
    }

    /// How withered the meadow is at `p`, 0–1: round each heart that is
    /// left, and shrinking back from one that is beaten; and how far the
    /// bloom's front has just gone by, 0–1.
    pub(crate) fn withered(&self, p: V2) -> (f32, f32) {
        let (mut dry, mut fresh) = (0.0f32, 0.0f32);
        for h in &self.hearts {
            let far = len(sub(p, h.at));
            if far > 14.0 {
                continue;
            }
            let mut k = ((12.5 - far) / 6.0).clamp(0.0, 1.0);
            if let Some(t) = h.gone {
                let front = 15.0 * (t / BLOOM);
                let past = front - far;
                if past > 0.0 {
                    k = 0.0;
                    fresh = fresh.max((1.0 - past / 5.0).max(0.0));
                }
            }
            dry = dry.max(k);
        }
        (dry, fresh)
    }
}

impl Hero {
    fn start_roll(&mut self, d: V2) {
        self.doing = Doing::Roll(d);
        self.t = 0.0;
        self.breath = (self.breath - ROLL_COSTS).max(0.0);
        self.winded = 0.5;
        self.yaw = yaw_of(d);
    }
}
