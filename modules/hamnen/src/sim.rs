//! The fight on the quay, without a picture: a swordsman against a crowd
//! of shadows that comes in waves. Everything is in metres and seconds on
//! the ground's plane, `[x, z]`; the same steps give the same fight (SPEC
//! §2, principle 5).
//!
//! A crowd must be many without being unfair: all of them close in, but
//! only a few at a time may strike ([`Fight::turns`]), the rest keep a ring
//! round him. Before a strike a shadow stops, and the ground before it
//! goes red.

use alloc::vec::Vec;

use vy_sdk::math::{atan2, cos, sin, sqrt};
use vy_sdk::space::{chance, turn};

pub(crate) type V2 = [f32; 2];

/// The quay he may stand on: from x and z to x and z.
pub(crate) const QUAY: [V2; 2] = [[-10.4, -8.5], [10.4, 12.6]];

pub(crate) const HERO_LIFE: f32 = 100.0;
/// How many shadows there are in all, and the most at once.
pub(crate) const ALL: u32 = 140;
pub(crate) const MOST: usize = 44;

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
const RUN: f32 = 5.2;
const HURT: f32 = 0.35;
const MERCY: f32 = 0.9;
/// How early a key may be.
const EARLY: f32 = 0.22;

/// The light he calls: how far it goes and how long it takes to get there.
pub(crate) const LIGHT: (f32, f32) = (8.5, 0.55);

/// A shadow's strike: how long it warns, how long the blow is, how far it
/// reaches and how much it hurts.
pub(crate) const WARN: f32 = 0.75;
pub(crate) const BLOW: f32 = 0.45;
pub(crate) const REACH: f32 = 2.2;
pub(crate) const HALF: f32 = 0.6;
const HARM: f32 = 11.0;
/// How long one takes to rise, to be struck and to be gone.
pub(crate) const RISE: f32 = 0.8;
pub(crate) const STAGGER: f32 = 0.42;
pub(crate) const GONE: f32 = 1.1;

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

/// What the player asks for in a step; `go` is right and away as he sees
/// it, which is x and z: the eye does not turn.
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
    /// What the blade gathers for the light: 0–100.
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
    /// Its blow has struck him.
    struck: bool,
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
    Light,
    Wave,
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
    pub(crate) shades: Vec<Shade>,
    pub(crate) time: f32,
    pub(crate) happened: Vec<Happened>,
    count: u32,
    /// Shadows risen so far, and beaten.
    risen: u32,
    pub(crate) beaten: u32,
    /// Seconds to the next.
    next: f32,
    hold: f32,
    wants: [f32; 2],
    /// Seconds since the light was called.
    pub(crate) light: Option<f32>,
    done: bool,
}

impl Fight {
    pub(crate) fn new() -> Self {
        let mut f = Fight {
            hero: Hero {
                at: [0.0, -3.0],
                yaw: 0.0,
                life: HERO_LIFE,
                breath: 100.0,
                call: 0.0,
                doing: Doing::Stand,
                t: 0.0,
                mercy: 0.0,
                winded: 0.0,
            },
            shades: Vec::with_capacity(MOST),
            time: 0.0,
            happened: Vec::new(),
            count: 0,
            risen: 0,
            beaten: 0,
            next: 0.0,
            hold: 0.0,
            wants: [0.0; 2],
            light: None,
            done: false,
        };
        // The first of them stand there already, across the quay.
        for i in 0..16u32 {
            let at = [-8.0 + 16.0 * chance(i, 1, 5), 3.2 + 8.0 * chance(i, 2, 5)];
            f.rise(at);
            let last = f.shades.len() - 1;
            (f.shades[last].does, f.shades[last].t) = (Does::Waits, 0.0);
        }
        f
    }

    pub(crate) fn won(&self) -> bool {
        self.done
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

    fn rise(&mut self, at: V2) {
        self.risen += 1;
        let n = self.risen;
        self.shades.push(Shade {
            at,
            yaw: yaw_of(sub(self.hero.at, at)),
            does: Does::Rises,
            t: 0.0,
            left: if Self::large(n) { 4.0 } else { 2.0 },
            n,
            struck: false,
        });
    }

    /// One in nine is larger and stands more.
    pub(crate) fn large(n: u32) -> bool {
        n.is_multiple_of(9)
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
        self.light_step(dt, ask);
        self.shades_step(dt);
        self.come(dt);
        self.apart(dt);
        if !self.done && self.beaten >= ALL {
            self.done = true;
            let at = self.hero.at;
            self.note(What::Won, at);
        }
    }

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
            if self.cut(at, |d| turn(yaw, yaw_of(d)).abs() < half, BLADE, harm) {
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

    /// From him to the nearest that stands.
    fn nearest(&self) -> Option<V2> {
        self.shades
            .iter()
            .filter(|s| !matches!(s.does, Does::Goes | Does::Rises))
            .map(|s| sub(s.at, self.hero.at))
            .min_by(|a, b| len(*a).total_cmp(&len(*b)))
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
                self.beaten += 1;
                self.hero.call = (self.hero.call + 5.0).min(100.0);
                self.note(What::Beaten, *at);
            }
        }
        !cuts.is_empty()
    }

    fn light_step(&mut self, dt: f32, ask: &Ask) {
        if let Some(t) = self.light {
            let now = t + dt;
            let (far, long) = LIGHT;
            let (r0, r1) = (far * (t / long).min(1.0), far * (now / long).min(1.0));
            let at = self.hero.at;
            self.cut(at, |d| (r0..=r1).contains(&len(d)), far, 9.0);
            self.light = (now < 1.2).then_some(now);
        } else if ask.call && self.hero.call >= 100.0 && !self.lost() && !self.done {
            self.hero.call = 0.0;
            self.light = Some(0.0);
            let at = self.hero.at;
            self.note(What::Light, at);
        }
    }

    /// How many may strike at once: more as the fight goes on.
    fn turns(&self) -> usize {
        match self.beaten {
            0..=14 => 1,
            15..=39 => 2,
            40..=79 => 3,
            _ => 4,
        }
    }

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
                    let ring = 3.0 + 3.4 * chance(s.n, 3, 7);
                    let mine = REACH - 0.5;
                    let its_turn = free > 0
                        && !over
                        && far < 6.5
                        && s.t > 0.3
                        && chance(s.n, (time * 2.0) as u32, 11) > 0.55;
                    if its_turn && far < mine + 0.25 {
                        free -= 1;
                        (s.does, s.t) = (Does::Warns, 0.0);
                        s.struck = false;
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
                    let does = if runs { Does::Runs } else { Does::Waits };
                    if does != s.does {
                        s.does = does;
                    }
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
            self.hurt(from);
        }
    }

    fn hurt(&mut self, from: V2) {
        let h = &mut self.hero;
        let safe = matches!(h.doing, Doing::Roll(_)) && h.t < ROLL_SAFE;
        if safe || h.mercy > 0.0 || h.doing == Doing::Fallen {
            return;
        }
        h.life = (h.life - HARM).max(0.0);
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

    /// New ones rise while there are any left, quicker as it goes on.
    fn come(&mut self, dt: f32) {
        if self.lost() || self.done || self.time < 2.0 {
            return;
        }
        self.next -= dt;
        let room = (30 + self.beaten as usize / 4).min(MOST);
        let there = self.shades.iter().filter(|s| s.does != Does::Goes).count();
        if self.next > 0.0 || self.risen >= ALL || there >= room {
            return;
        }
        self.next = if there * 2 < room { 0.12 } else { 0.4 };
        // Somewhere on the quay, not on top of him.
        for k in 0..6 {
            let j = self.risen * 8 + k;
            let at = [
                QUAY[0][0] + (QUAY[1][0] - QUAY[0][0]) * chance(j, 21, 5),
                QUAY[0][1] + 3.0 + (QUAY[1][1] - QUAY[0][1] - 3.0) * chance(j, 22, 5),
            ];
            if len(sub(at, self.hero.at)) > 4.0 {
                self.rise(at);
                if self.risen.is_multiple_of(22) {
                    self.note(What::Wave, at);
                }
                return;
            }
        }
    }

    /// Keeps them on the quay and out of each other.
    fn apart(&mut self, dt: f32) {
        let n = self.shades.len();
        for i in 0..n {
            for j in i + 1..n {
                let (a, b) = (&self.shades[i], &self.shades[j]);
                if a.does == Does::Goes || b.does == Does::Goes {
                    continue;
                }
                let d = sub(b.at, a.at);
                let (dx, dz) = (d[0].abs(), d[1].abs());
                if dx > 1.1 || dz > 1.1 {
                    continue;
                }
                let l = len(d).max(0.02);
                if l < 1.1 {
                    let k = (1.1 - l) / l * (6.0 * dt).min(0.5);
                    self.shades[i].at = add(self.shades[i].at, d, -k);
                    self.shades[j].at = add(self.shades[j].at, d, k);
                }
            }
        }
        let hero = self.hero.at;
        let keep = |p: V2, by: f32| {
            [
                p[0].clamp(QUAY[0][0] - by, QUAY[1][0] + by),
                p[1].clamp(QUAY[0][1] - by, QUAY[1][1] + by),
            ]
        };
        let rolls = matches!(self.hero.doing, Doing::Roll(_));
        for s in &mut self.shades {
            let d = sub(s.at, hero);
            let l = len(d);
            if l < 0.9 && !rolls && s.does != Does::Goes {
                let out = if l > 0.01 {
                    [d[0] / l, d[1] / l]
                } else {
                    [0.0, 1.0]
                };
                s.at = add(hero, out, 0.9);
            }
            s.at = keep(s.at, 0.6);
        }
        self.hero.at = keep(hero, 0.0);
    }

    /// How hard the picture shakes now, 0–1.
    pub(crate) fn shake(&self) -> f32 {
        let mut s = 0.0f32;
        for h in &self.happened {
            let (much, long) = match h.what {
                What::Light => (0.8, 0.5),
                What::Hurt | What::Fell => (0.55, 0.3),
                What::Cut => (0.13, 0.1),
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
        self.winded = 0.5;
        self.yaw = yaw_of(d);
    }
}
