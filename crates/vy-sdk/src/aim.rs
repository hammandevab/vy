//! Whom one means, for one who has no mouse to aim with, and for one who
//! locks the eye on somebody.
//!
//! With a gamepad or a telephone the eye finds its foe by itself, and a blow
//! goes to the one the left stick points at and not to the one the eye happens
//! to be on. A flick of the right stick, or a finger drawn aside, takes it on
//! to the next on that side, and where there is no one there the eye is one's
//! own for a while. With a key one can lock it on somebody and be free again.
//!
//! ```ignore
//! // In each frame: those one can strike now, and who the player is.
//! let marks: Vec<Mark> = foes.iter().filter(|f| f.awake).map(|f| Mark::man(f.id, f.at)).collect();
//! self.aim.frame(dt, self.acts.by_pad(), at, self.cam.yaw, &marks);
//! let by = self.aim.looks(self.acts.looks(dt), at, &marks);    // what is left for the eye
//! self.cam.turn(by);
//! self.aim.turns(dt, &mut self.cam, at, &marks);                // to the one it is on
//! // When a blow is pressed, while the stick points along `go` in the world:
//! self.aim.strikes(at, go, &marks);
//! ```

use crate::follow::Follow;
use crate::math::{atan2, exp, sqrt};
use crate::space::turn;

/// A place on the ground: along x and z.
type V2 = [f32; 2];

/// Someone a blow can go to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    /// Who it is: never 0.
    pub id: u32,
    /// Where it stands.
    pub at: V2,
    /// How far from its middle its side is.
    pub body: f32,
    /// How high over the ground it is, for one that flies.
    pub up: f32,
    /// It is about to strike the one who plays: the eye goes to it.
    pub busy: bool,
}

impl Mark {
    /// One as wide as a man, on the ground, who does nothing just now.
    pub fn man(id: u32, at: V2) -> Self {
        Mark {
            id,
            at,
            body: 0.4,
            up: 0.0,
            busy: false,
        }
    }
}

/// How far off the eye finds somebody, metres.
const FINDS: f32 = 18.0;
/// How far the stick is pushed when it points at someone.
const POINTS: f32 = 0.5;
/// So little beside where it points one stands who is meant, radians, and so
/// far beside it the one the eye is on, when it is not that one.
const MEANT: f32 = 0.6;
const LEFT: f32 = 0.8;
/// How far off one is meant, metres from its side.
const NEAR: f32 = 5.5;
/// How long the eye stays on the one that was meant, whoever else is about to
/// strike, seconds.
const STAYS: f32 = 1.2;
/// How long after a blow that bit one still is at the one it bit, and how near
/// it one has to be.
const AT_IT: f32 = 1.1;
const BY_IT: f32 = 4.0;
/// How far aside the eye is drawn, in a moment, for the next on that side:
/// radians of a free eye. And how long it is one's own where there is none.
const ASIDE: f32 = 0.28;
const FREE: f32 = 1.1;
/// How long the corners round the one it is on take to close.
const CLOSES: f32 = 0.18;

fn sub(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

fn len(a: V2) -> f32 {
    sqrt(a[0] * a[0] + a[1] * a[1])
}

fn yaw_of(d: V2) -> f32 {
    atan2(d[0], d[1])
}

/// How far beside `way` the nearest side of `m` is, seen from `at`, and how
/// far off that is.
fn beside(m: &Mark, at: V2, way: f32) -> (f32, f32) {
    let d = sub(m.at, at);
    let long = len(d);
    let wide = atan2(m.body, long.max(m.body));
    let off = (turn(way, yaw_of(d)).abs() - wide).max(0.0);
    (off, long - m.body)
}

/// Who is meant with a blow by one at `at` whose stick points along `go`,
/// while the eye is on `now`: `None` when that is the one.
pub fn meant(marks: &[Mark], at: V2, go: V2, now: u32) -> Option<u32> {
    let way = yaw_of(go);
    if let Some(m) = marks.iter().find(|m| m.id == now) {
        let (off, far) = beside(m, at, way);
        if off < LEFT && far < NEAR {
            return None;
        }
    }
    marks
        .iter()
        .filter(|m| m.id != now)
        .map(|m| (beside(m, at, way), m.id))
        .filter(|((off, far), _)| *off < MEANT && *far < NEAR)
        .min_by(|(a, _), (b, _)| (a.1 + 4.0 * a.0).total_cmp(&(b.1 + 4.0 * b.0)))
        .map(|(_, id)| id)
}

/// The next one on the side `aside` says, below 0 or above, of `now`, seen
/// from `at`.
pub fn next(marks: &[Mark], at: V2, now: u32, aside: f32) -> Option<u32> {
    let from = yaw_of(sub(marks.iter().find(|m| m.id == now)?.at, at));
    let side = if aside < 0.0 { -1.0 } else { 1.0 };
    marks
        .iter()
        .filter(|m| m.id != now)
        .map(|m| {
            let d = sub(m.at, at);
            (side * turn(from, yaw_of(d)), len(d), m.id)
        })
        .filter(|(off, far, _)| (0.06..2.0).contains(off) && *far < 14.0)
        .min_by(|a, b| (a.0 + 0.05 * a.1).total_cmp(&(b.0 + 0.05 * b.1)))
        .map(|(_, _, id)| id)
}

/// The one an eye that looks the way `yaw` finds by itself: near, before it,
/// and first of all one who is about to strike.
pub fn pick(marks: &[Mark], at: V2, yaw: f32) -> Option<u32> {
    marks
        .iter()
        .map(|m| {
            let d = sub(m.at, at);
            let far = len(d);
            let off = turn(yaw, yaw_of(d)).abs();
            let first = if m.busy { 3.0 } else { 0.0 };
            (far, far + 3.0 * off - first, m.id)
        })
        .filter(|(far, _, _)| *far <= FINDS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(_, _, id)| id)
}

/// Whom the eye is on, from frame to frame. See the [module](self).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aim {
    on: u32,
    /// The player has locked it.
    locked: bool,
    /// Seconds that are left for the one who was meant, and for the one a
    /// blow has bitten.
    stays: f32,
    bit: f32,
    /// How the stick pointed when one was meant: held so still, it means no
    /// one new.
    held: Option<V2>,
    /// How far aside the eye has been drawn, and it is forgotten in a moment;
    /// and that it has gone on to someone since it last was still.
    drawn: f32,
    flicked: bool,
    /// Seconds the eye is one's own yet.
    free: f32,
    /// Seconds since it came to the one it is on.
    since: f32,
}

impl Aim {
    /// On nobody.
    pub const fn new() -> Self {
        Aim {
            on: 0,
            locked: false,
            stays: 0.0,
            bit: 0.0,
            held: None,
            drawn: 0.0,
            flicked: false,
            free: 0.0,
            since: 0.0,
        }
    }

    /// The one it is on, or 0.
    pub fn on(&self) -> u32 {
        self.on
    }

    /// Whether the player has locked it on somebody.
    pub fn is_locked(&self) -> bool {
        self.locked
    }

    /// How much further out than they will be the corners round that one are,
    /// for the picture: they close round each new one.
    pub fn closes(&self) -> f32 {
        let left = 1.0 - (self.since / CLOSES).min(1.0);
        1.0 + 0.8 * left * left
    }

    fn goes_to(&mut self, id: u32) {
        if id != self.on {
            (self.on, self.since) = (id, 0.0);
        }
    }

    /// The player locks it on the one before them, or lets go. Whether it is
    /// locked now.
    pub fn locks(&mut self, at: V2, yaw: f32, marks: &[Mark]) -> bool {
        let found = if self.locked {
            None
        } else {
            pick(marks, at, yaw)
        };
        self.locked = found.is_some();
        self.goes_to(found.unwrap_or(0));
        self.locked
    }

    /// A blow of one's own has bitten: the eye stays with that one.
    pub fn bites(&mut self) {
        self.bit = AT_IT;
    }

    /// A frame, `dt` seconds on. `itself`: it finds somebody by itself, as it
    /// does for one with a gamepad or a telephone. `at` is where the player
    /// stands, `yaw` the way the eye looks, and `marks` those there are.
    pub fn frame(&mut self, dt: f32, itself: bool, at: V2, yaw: f32, marks: &[Mark]) {
        let dt = dt.max(0.0);
        let less = |v: f32| (v - dt).max(0.0);
        (self.stays, self.bit, self.free) = (less(self.stays), less(self.bit), less(self.free));
        self.since += dt;
        self.drawn *= exp(-5.0 * dt);
        let there = marks.iter().find(|m| m.id == self.on);
        let to = if self.locked {
            // When it is beaten, on to the next.
            let to = there.map(|m| m.id).or_else(|| pick(marks, at, yaw));
            self.locked = to.is_some();
            to
        } else if !itself || self.free > 0.0 {
            None
        } else {
            let by = |m: &Mark| len(sub(m.at, at)) - m.body < BY_IT;
            let holds = there.is_some_and(|m| self.stays > 0.0 || self.bit > 0.0 && by(m));
            let calls = !holds && marks.iter().any(|m| m.busy);
            match there {
                Some(m) if !calls => Some(m.id),
                _ => pick(marks, at, yaw),
            }
        };
        self.goes_to(to.unwrap_or(0));
    }

    /// What the player turned the eye by: given back when the eye is theirs
    /// to turn. When it is on somebody, drawn far enough aside it goes on to
    /// the next on that side, once for each time.
    pub fn looks(&mut self, by: [f32; 2], at: V2, marks: &[Mark]) -> [f32; 2] {
        if self.free > 0.0 {
            if by != [0.0; 2] {
                self.free = FREE;
            }
            return by;
        }
        if self.on == 0 {
            return by;
        }
        if by[0].abs() < 1e-4 {
            self.flicked = false;
        }
        self.drawn += by[0];
        if self.flicked || self.drawn.abs() < ASIDE {
            return [0.0; 2];
        }
        if let Some(id) = next(marks, at, self.on, self.drawn) {
            self.goes_to(id);
            (self.stays, self.flicked) = (STAYS, true);
        } else if !self.locked {
            // No one there: one looks about.
            self.free = FREE;
            self.goes_to(0);
        }
        self.drawn = 0.0;
        [0.0; 2]
    }

    /// A blow is asked for while the stick points along `go` in the world:
    /// the eye goes to the one that is meant. Not while it is locked.
    pub fn strikes(&mut self, at: V2, go: V2, marks: &[Mark]) {
        let long = len(go);
        if self.locked || self.on == 0 || long < POINTS {
            self.held = None;
            return;
        }
        let go = go.map(|v| v / long);
        // Held as it was when the last one was meant, it means that one.
        if let Some(held) = self.held {
            if self.stays > 0.0 || held[0] * go[0] + held[1] * go[1] > 0.8 {
                return;
            }
        }
        if let Some(id) = meant(marks, at, go, self.on) {
            self.goes_to(id);
            (self.stays, self.held) = (STAYS, Some(go));
        }
    }

    /// Turns the eye to the one it is on, softly, and up for one that flies.
    pub fn turns(&self, dt: f32, cam: &mut Follow, at: V2, marks: &[Mark]) {
        let Some(m) = marks.iter().find(|m| m.id == self.on) else {
            return;
        };
        let dt = dt.max(0.0);
        let near = |rate: f32| 1.0 - exp(-rate * dt);
        let d = sub(m.at, at);
        let far = len(d);
        // Right before one's feet every step is a turn: it holds still.
        if far > 0.8 {
            let most = 5.5 * dt * (far / 4.0).min(1.0);
            let by = turn(cam.yaw, yaw_of(d)) * near(7.0);
            cam.yaw = turn(0.0, cam.yaw + by.clamp(-most, most));
        }
        let down = if m.up > 0.6 {
            (0.2 - 0.95 * atan2(m.up + 1.4, far + 5.0)).max(-0.18)
        } else {
            0.24
        };
        cam.pitch += (down - cam.pitch) * near(2.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ME: V2 = [0.0; 2];

    fn stand(all: &[V2]) -> alloc::vec::Vec<Mark> {
        (1..).zip(all).map(|(id, at)| Mark::man(id, *at)).collect()
    }

    #[test]
    fn a_blow_goes_to_the_one_the_stick_points_at() {
        let m = stand(&[[0.0, 3.0], [3.0, 0.5], [-12.0, 0.0]]);
        // At the one the eye is on, or a little beside it: that one.
        assert_eq!(meant(&m, ME, [0.0, 1.0], 1), None);
        assert_eq!(meant(&m, ME, [0.4, 0.9], 1), None);
        // At the other: the other. Where there is no one near: it stays.
        assert_eq!(meant(&m, ME, [1.0, 0.1], 1), Some(2));
        assert_eq!(meant(&m, ME, [-1.0, 0.0], 1), None);
        // From one that is far off to the near one it points at.
        assert_eq!(meant(&m, ME, [0.0, 1.0], 3), Some(1));
    }

    #[test]
    fn round_a_large_one_the_blows_go_to_him() {
        let mut m = stand(&[[0.0, 3.0], [3.4, -1.2]]);
        m[0].body = 1.4;
        // One walks round him and strikes: there is another a little aside.
        assert_eq!(meant(&m, ME, [0.8, 0.6], 1), None);
        assert_eq!(meant(&m, ME, [1.0, -0.3], 1), Some(2));
    }

    #[test]
    fn a_flick_goes_on_to_the_next_once() {
        let m = stand(&[[0.0, 5.0], [3.0, 5.0], [6.0, 3.0]]);
        assert_eq!(next(&m, ME, 1, 1.0), Some(2));
        assert_eq!(next(&m, ME, 2, 1.0), Some(3));
        assert_eq!(next(&m, ME, 1, -1.0), None);
        let mut a = Aim::new();
        a.frame(0.016, true, ME, 0.0, &m);
        assert_eq!(a.on(), 1);
        // The stick is held aside for a second: it is one flick.
        for _ in 0..60 {
            assert_eq!(a.looks([0.05, 0.0], ME, &m), [0.0; 2]);
            a.frame(0.016, true, ME, 0.0, &m);
        }
        assert_eq!(a.on(), 2);
        a.looks([0.0; 2], ME, &m);
        for _ in 0..10 {
            a.looks([0.05, 0.0], ME, &m);
        }
        assert_eq!(a.on(), 3);
        // And where there is none the eye is one's own.
        a.looks([0.0; 2], ME, &m);
        while a.on() != 0 {
            a.looks([0.05, 0.0], ME, &m);
        }
        assert_eq!(a.looks([0.05, 0.0], ME, &m), [0.05, 0.0]);
        for _ in 0..90 {
            a.frame(0.016, true, ME, 0.0, &m);
        }
        assert_eq!(a.on(), 1);
    }

    #[test]
    fn the_one_who_is_about_to_strike_is_seen_unless_one_is_at_another() {
        let mut m = stand(&[[0.0, 3.0], [4.0, 1.0]]);
        let mut a = Aim::new();
        a.frame(0.016, true, ME, 0.0, &m);
        assert_eq!(a.on(), 1);
        m[1].busy = true;
        a.bites();
        a.frame(0.016, true, ME, 0.0, &m);
        assert_eq!(a.on(), 1);
        for _ in 0..80 {
            a.frame(0.016, true, ME, 0.0, &m);
        }
        // The nearer still counts when the other is far to the side.
        let far = stand(&[[0.0, 16.0], [2.0, 3.0]]);
        let far = [
            far[0],
            Mark {
                busy: true,
                ..far[1]
            },
        ];
        a.frame(0.016, true, ME, 0.0, &far);
        assert_eq!(a.on(), 2);
    }

    #[test]
    fn a_locked_eye_stays_and_goes_on_when_that_one_is_beaten() {
        let m = stand(&[[0.0, 5.0], [3.0, 5.0]]);
        let mut a = Aim::new();
        assert!(a.locks(ME, 0.0, &m));
        // It is the player's: no stick that points elsewhere takes it.
        a.strikes(ME, [1.0, 0.0], &m);
        a.frame(0.016, false, ME, 0.0, &m);
        assert_eq!(a.on(), 1);
        a.frame(0.016, false, ME, 0.0, &m[1..]);
        assert_eq!(a.on(), 2);
        a.frame(0.016, false, ME, 0.0, &[]);
        assert!(a.on() == 0 && !a.is_locked());
        assert!(!a.locks(ME, 0.0, &[]));
        // With a mouse and nothing locked it is on nobody.
        a.frame(0.016, false, ME, 0.0, &m);
        assert_eq!(a.on(), 0);
    }

    #[test]
    fn the_eye_comes_round_to_it_and_does_not_spin() {
        let m = stand(&[[-4.0, -4.0]]);
        let mut a = Aim::new();
        a.frame(0.016, true, ME, 0.0, &m);
        let mut cam = Follow::new(0.0);
        let mut last = cam.yaw;
        for _ in 0..120 {
            a.turns(0.016, &mut cam, ME, &m);
            assert!(turn(last, cam.yaw).abs() < 0.1);
            last = cam.yaw;
        }
        assert!(turn(cam.yaw, yaw_of([-4.0, -4.0])).abs() < 0.05);
        // A clock that went back, or was none, turns nothing.
        let was = cam;
        for dt in [0.0, -1.0, f32::NAN] {
            a.frame(dt, true, ME, 0.0, &m);
            a.turns(dt, &mut cam, ME, &m);
        }
        assert_eq!((cam, a.on()), (was, 1));
        // One who stands on one's toes turns nothing.
        let m = stand(&[[0.3, 0.2]]);
        a.frame(0.016, true, ME, 0.0, &m);
        let was = cam.yaw;
        a.turns(0.016, &mut cam, ME, &m);
        assert_eq!(cam.yaw, was);
    }
}
