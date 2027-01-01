//! The two teams' figures: one body for each, forged by the smithy
//! (`lag/gor.py`) in three shapes, for near, for further off and for far
//! away, all with the same joints and the same image.
//!
//! How a figure holds itself is the rig's (`rig.rs`), which is tried
//! against what the rules hit: here each joint of the body is placed where
//! the rig has its part, and what the rig does not have (the back's bend,
//! the shoulders, the ankles and toes, the hands round what they hold) is
//! made of it. Nothing here is of the rules.

use crate::math::{
    add, at, cos, cross, dot, joint, len, mul, scale, shift, sin, sub, turn_x, turn_y, turned,
    unit, M34, V3,
};
use crate::rig::{self, Hold, Stance};
use crate::three::image;
use alloc::vec::Vec;
use arena_rules::faction;
use core::cell::RefCell;
use vy_sdk::asset::Asset;
use vy_sdk::figure::Body;
use vy_sdk::load::ALL;
use vy_sdk::m3::{Matter, Relief};
use vy_sdk::prelude::*;
use vy_sdk::store::{Store, Ware};

/// Body `k`'s file `n`: its image, its map, and its shapes from near to far.
const fn file(team: usize, n: u16) -> ResourceId {
    ResourceId(image::TEAMS + 5 * team as u16 + n)
}

/// The shapes, the one for far away first: it is small, and a figure is
/// drawn with what there is.
const SHAPES: [[&str; 3]; 2] = [
    ["blue far", "blue", "blue near"],
    ["red far", "red", "red near"],
];

/// How deep the images are.
const DEPTH: f32 = 0.016;

/// From how far off, in metres, the second shape is drawn and the third.
const NEAR: f32 = 8.0;
const FAR: f32 = 26.0;

/// What a scarf is multiplied by, its cloth being a pale grey: a team
/// without a faction wears it pale, and each faction has its own.
fn scarf(of: u8) -> V3 {
    match of {
        faction::INFILTRATORS => [0.16, 0.30, 0.20],
        faction::BARBARIANS => [1.55, 0.85, 0.22],
        faction::MAGES => [0.95, 0.30, 1.75],
        faction::CHEMISTS => [1.75, 1.60, 0.16],
        faction::CYBORGS => [1.45, 1.75, 1.95],
        _ => [1.0, 1.0, 1.0],
    }
}

/// Who a figure is.
#[derive(Clone, Copy, Debug)]
pub struct Who {
    /// 0 the blue, 1 the red.
    pub team: usize,
    /// Of what faction (`arena_rules::faction`), or none.
    pub faction: u8,
    /// Its place among the world's figures, by which those of a team differ
    /// a little.
    pub place: usize,
}

/// The joints that are placed, in the order of [`Rest`].
const JOINTS: [&str; 20] = [
    "Hips",
    "Spine02",
    "Spine01",
    "Spine",
    "neck",
    "Head",
    "LeftShoulder",
    "LeftArm",
    "LeftForeArm",
    "LeftHand",
    "LeftUpLeg",
    "LeftLeg",
    "LeftFoot",
    "LeftToeBase",
    "RightShoulder",
    "RightArm",
    "RightForeArm",
    "RightHand",
    "RightUpLeg",
    "RightLeg",
];
const LAST: [&str; 2] = ["RightFoot", "RightToeBase"];
const COUNT: usize = JOINTS.len() + LAST.len();

/// Where the joints are in the body as it was made, standing with its arms
/// a little out: which node each is, and its place.
#[derive(Clone)]
struct Rest {
    node: [usize; COUNT],
    at: [V3; COUNT],
    /// Each node's nearest joint above it that is placed, and its place.
    under: Vec<(usize, V3)>,
}

const HIPS: usize = 0;
const WAIST: usize = 1;
const SPINE: usize = 3;
const NECK: usize = 4;
const HEAD: usize = 5;
/// The first of a side's: its shoulder, arm, forearm, hand, thigh, shin,
/// foot and toes.
const SIDE: [usize; 2] = [6, 14];

impl Rest {
    fn of(asset: &Asset<'_>) -> Option<Rest> {
        let world = asset.world(&asset.rest());
        let place = |n: usize| [world[n][3], world[n][7], world[n][11]];
        let mut rest = Rest {
            node: [0; COUNT],
            at: [[0.0; 3]; COUNT],
            under: Vec::new(),
        };
        for (k, name) in JOINTS.iter().chain(&LAST).enumerate() {
            rest.node[k] = asset.node(name)?;
            rest.at[k] = place(rest.node[k]);
        }
        for (n, _) in world.iter().enumerate() {
            let mut up = n;
            let found = loop {
                if let Some(k) = rest.node.iter().position(|&m| m == up) {
                    break k;
                }
                match asset.nodes[up].parent {
                    Some(p) => up = p as usize,
                    None => break HIPS,
                }
            };
            rest.under.push((found, place(n)));
        }
        Some(rest)
    }

    /// How long a limb is, from joint `a` to joint `b`.
    fn long(&self, a: usize, b: usize) -> f32 {
        len(sub(self.at[b], self.at[a]))
    }
}

/// Three ways at right angles: along `y`, towards `z` as far as that goes,
/// and across.
fn ways(y: V3, z: V3) -> [V3; 3] {
    let y = unit(y, [0.0, 1.0, 0.0]);
    let z = unit(sub(z, scale(y, dot(y, z))), [0.0, 0.0, 1.0]);
    [cross(y, z), y, z]
}

/// What takes the ways `from` to the ways `to`, `long` times as far along
/// the second, and the point `about` to `place`.
fn taking(from: &[V3; 3], to: &[V3; 3], long: f32, about: V3, place: V3) -> M34 {
    let mut m = [0.0; 12];
    for r in 0..3 {
        for c in 0..3 {
            m[4 * r + c] =
                to[0][r] * from[0][c] + long * to[1][r] * from[1][c] + to[2][r] * from[2][c];
        }
        m[4 * r + 3] = place[r] - (0..3).map(|c| m[4 * r + c] * about[c]).sum::<f32>();
    }
    m
}

/// Half way, `k` of it, from `a` to `b`, which are near each other.
fn between(a: &M34, b: &M34, k: f32) -> M34 {
    let m: M34 = core::array::from_fn(|i| a[i] + k * (b[i] - a[i]));
    let col = |c: usize| [m[c], m[4 + c], m[8 + c]];
    let [x, y, z] = ways(col(1), col(2));
    let x = if dot(x, col(0)) < 0.0 {
        scale(x, -1.0)
    } else {
        x
    };
    core::array::from_fn(|i| match i % 4 {
        0 => x[i / 4],
        1 => y[i / 4],
        2 => z[i / 4],
        _ => m[i],
    })
}

/// How a hand is made: the way the back of it looks, the way from the wrist
/// to the knuckles, and the way of the thumb, the right hand's; and where in
/// it what it holds lies, along those.
const MADE: [V3; 3] = [
    [0.957, 0.291, 0.0],
    [0.275, -0.906, 0.321],
    [-0.093, 0.307, 0.947],
];
const GRASPED: V3 = [-0.033, 0.078, 0.0];
const CUPPED: V3 = [-0.039, 0.091, 0.0];

/// A hand on something: the point it holds, the way to its knuckles and the
/// way of its thumb.
#[derive(Clone, Copy)]
struct On {
    point: V3,
    ahead: V3,
    thumb: V3,
    cupped: bool,
}

/// What takes the body's hand on `side` (−1 the left) round `on`, and where
/// that has the wrist, which is at `wrist` in the body as it was made.
fn hand(on: &On, side: f32, wrist: V3) -> (M34, V3) {
    let made = MADE.map(|v| [side * v[0], v[1], v[2]]);
    let thumb = unit(on.thumb, [0.0, 1.0, 0.0]);
    let ahead = unit(
        sub(on.ahead, scale(thumb, dot(on.ahead, thumb))),
        [0.0, 0.0, 1.0],
    );
    // The back of a right hand is to the right of one that points ahead with
    // its thumb up; of a left, to the left.
    let back = scale(cross(ahead, thumb), -side);
    let to = [back, ahead, thumb];
    let g = if on.cupped { CUPPED } else { GRASPED };
    let off = (0..3).fold([0.0; 3], |p, k| add(p, scale(to[k], g[k])));
    let at = sub(on.point, off);
    (taking(&made, &to, 1.0, wrist, at), at)
}

/// How a sole lies while its leg is `p` through its stride (a whole one a
/// turn, its foot furthest ahead at 0 and on the ground for the first
/// half): the heel down first, and up last; radians, the toes down.
fn sole(p: f32, run: f32) -> f32 {
    use core::f32::consts::{PI, TAU};
    let u = libm::remainderf(p, TAU);
    let u = if u < 0.0 { u + TAU } else { u };
    let ease = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let strike = -0.34 * (1.0 - ease(u / 0.55)) - 0.34 * ease((u - TAU + 1.3) / 1.3);
    let off = 0.75 * ease((u - 0.58 * PI) / (0.42 * PI)) * (1.0 - ease((u - PI) / (0.55 * PI)));
    (strike * (0.4 + 0.6 * run) + off * (0.55 + 0.45 * run)).clamp(-0.4, 0.8)
}

/// Where every node of a body made as `rest` says is, for the rig's `pose`
/// of a figure that does what `s` says.
fn placed(rest: &Rest, pose: &rig::Pose, s: &Stance) -> Vec<M34> {
    let part = |k: usize| &pose.parts[k].1;
    let origin = |m: &M34| [m[3], m[7], m[11]];
    let front = |m: &M34| [m[2], m[6], m[10]];
    // What takes the body as it was made to where it is, joint by joint.
    let mut go = [vy_sdk::asset::IDENTITY; COUNT];
    // The rig's hips, waist and neck as it stands.
    let hips = mul(part(0), &shift([0.0, -0.95, 0.0]));
    let chest = mul(part(1), &shift([0.0, -1.09, 0.0]));
    let head = mul(part(2), &shift([0.0, -1.55, 0.0]));
    go[HIPS] = hips;
    go[WAIST] = between(&hips, &chest, 0.45);
    go[WAIST + 1] = between(&hips, &chest, 0.85);
    go[SPINE] = chest;
    go[NECK] = between(&chest, &head, 0.5);
    go[HEAD] = head;
    let riding = matches!(s.hold, Hold::Bike | Hold::Skis);
    let run = (s.speed / 4.6).clamp(0.0, 1.0);
    let moving = (s.speed / 0.25).clamp(0.0, 1.0);
    let steps = if riding || s.out >= 0.0 {
        0.0
    } else {
        moving * (1.0 - s.air) * (1.0 - s.slide.clamp(0.0, 1.0)) * (1.0 - 0.6 * s.low)
    };
    for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let j = SIDE[k];
        let (thigh, shin, foot, toes) = (j + 4, j + 5, j + 6, j + 7);
        let (rig_thigh, rig_foot) = (part(3 + 3 * k), part(5 + 3 * k));
        // The foot: where the rig has it, rolling from heel to toe.
        let boot = rig::sided(*rig_foot, side);
        let phase = s.stride
            + if side > 0.0 {
                0.0
            } else {
                core::f32::consts::PI
            };
        let roll = sole(phase, run) * steps * cos(s.heading).abs().max(0.35);
        // (The rig tips the whole boot about the ankle as it goes: that much
        // is taken back where the sole rolls.)
        let tipped = 0.5 * sin(phase).max(0.0) * run * (1.0 - s.air);
        let boot = if steps > 0.0 {
            mul(&boot, &turn_x(-tipped * steps))
        } else {
            boot
        };
        // Up on the toes the ankle is higher, by the length of the sole.
        let sole_long = 0.12;
        let up = sole_long * sin(roll.max(0.0)) + 0.05 * sin((-roll).max(0.0));
        let mut ankle = origin(&boot);
        ankle[1] += up + rest.at[foot][1] - rig::ANKLE;
        let mut rolled = mul(&boot, &turn_x(roll));
        (rolled[3], rolled[7], rolled[11]) = (ankle[0], ankle[1], ankle[2]);
        go[foot] = mul(&rolled, &shift(scale(rest.at[foot], -1.0)));
        // The toes stay on the ground while the heel rises.
        let bend = mul(
            &shift(rest.at[toes]),
            &mul(
                &turn_x(-0.85 * roll.max(0.0)),
                &shift(scale(rest.at[toes], -1.0)),
            ),
        );
        go[toes] = mul(&go[foot], &bend);
        // The leg between, as long as it is.
        let hip = at(&hips, rest.at[thigh]);
        let (a, b) = (rest.long(thigh, shin), rest.long(shin, foot));
        let far = len(sub(ankle, hip));
        let more = (far / (0.997 * (a + b))).max(1.0);
        let fore = front(rig_thigh);
        let knee = joint(hip, ankle, a * more, b * more, fore);
        let made = [0.0, 0.0, 1.0];
        let was = ways(sub(rest.at[shin], rest.at[thigh]), made);
        let is = ways(sub(knee, hip), fore);
        go[thigh] = taking(&was, &is, more, rest.at[thigh], hip);
        let was = ways(sub(rest.at[foot], rest.at[shin]), made);
        let is = ways(sub(ankle, knee), fore);
        go[shin] = taking(&was, &is, more, rest.at[shin], knee);

        // The hand: round what it holds, or as the rig lets it hang.
        let (shoulder, arm, elbow, wrist) = (j, j + 1, j + 2, j + 3);
        let rig_fore = part(10 + 3 * k);
        let held = holds(pose, s, side);
        let (there, end) = match &held {
            Some(on) => hand(on, side, rest.at[wrist]),
            None => {
                let end = at(rig_fore, [0.0, -rig::FORE, 0.0]);
                let down = turned(rig_fore, [0.0, -1.0, 0.0]);
                let on = On {
                    point: end,
                    ahead: down,
                    thumb: front(part(1)),
                    cupped: false,
                };
                let (m, _) = hand(&on, side, rest.at[wrist]);
                let p = at(&m, rest.at[wrist]);
                (mul(&shift(sub(end, p)), &m), end)
            }
        };
        // The shoulder goes a little after the hand.
        let base = at(&chest, rest.at[arm]);
        let after = sub(end, base);
        let give = scale(
            unit(after, [0.0, -1.0, 0.0]),
            0.055 * (len(after) / 0.5).min(1.0),
        );
        let down = turned(&chest, [0.0, 1.0, 0.0]);
        // (Not down: an arm that hangs does not pull its shoulder with it.)
        let give = sub(give, scale(down, dot(give, down).min(0.0)));
        let root = add(base, give);
        go[shoulder] = mul(&shift(scale(give, 0.5)), &chest);
        let (a, b) = (rest.long(arm, elbow), rest.long(elbow, wrist));
        let far = len(sub(end, root));
        let more = (far / (0.995 * (a + b))).max(1.0);
        let pole = turned(&chest, [side * 0.75, -1.0, -0.35]);
        let bent = joint(root, end, a * more, b * more, pole);
        // An arm turns with the plane its elbow bends in.
        let out = |p: V3, q: V3, r: V3| cross(sub(q, p), sub(r, q));
        let was = out(rest.at[arm], rest.at[elbow], rest.at[wrist]);
        let is = out(root, bent, end);
        go[arm] = taking(
            &ways(sub(rest.at[elbow], rest.at[arm]), was),
            &ways(sub(bent, root), is),
            more,
            rest.at[arm],
            root,
        );
        go[elbow] = taking(
            &ways(sub(rest.at[wrist], rest.at[elbow]), was),
            &ways(sub(end, bent), is),
            more,
            rest.at[elbow],
            bent,
        );
        go[wrist] = there;
    }
    rest.under
        .iter()
        .map(|&(k, p)| mul(&go[k], &shift(p)))
        .collect()
}

/// What the hand on `side` holds in the rig's `pose`, if it holds anything.
fn holds(pose: &rig::Pose, s: &Stance, side: f32) -> Option<On> {
    let on = |m: &M34, point: V3, ahead: V3, thumb: V3, cupped: bool| {
        Some(On {
            point: at(m, point),
            ahead: turned(m, ahead),
            thumb: turned(m, thumb),
            cupped,
        })
    };
    if !pose.armed {
        return None;
    }
    let w = &pose.weapon;
    let chest = &pose.parts[1].1;
    let fore = &pose.parts[if side < 0.0 { 10 } else { 13 }].1;
    let end = at(fore, [0.0, -rig::FORE, 0.0]);
    match (s.hold, side > 0.0) {
        // Round a bike's bar, and a pole.
        (Hold::Bike, _) => Some(On {
            point: add(end, turned(chest, [0.0, -0.02, 0.05])),
            ahead: turned(chest, [0.0, -0.35, 1.0]),
            thumb: turned(chest, [-side, 0.0, 0.0]),
            cupped: false,
        }),
        (Hold::Skis, _) => Some(On {
            point: add(end, turned(chest, [0.0, 0.0, 0.05])),
            ahead: turned(chest, [-0.2 * side, -0.2, 1.0]),
            thumb: [0.0, 1.0, 0.0],
            cupped: false,
        }),
        (Hold::Blade, true) => {
            // The thumb towards the blade, the arm as it comes.
            let way = turned(fore, [0.0, -1.0, 0.0]);
            Some(On {
                point: at(w, [0.0, 0.0, -0.01]),
                ahead: way,
                thumb: turned(w, [0.0, 0.35, 1.0]),
                cupped: false,
            })
        }
        (Hold::Blade, false) => Some(On {
            point: at(chest, [-0.15, 0.06, 0.30]),
            ahead: turned(chest, [0.55, 0.35, 0.75]),
            thumb: turned(chest, [0.1, 1.0, -0.2]),
            cupped: true,
        }),
        (_, true) => on(
            w,
            [0.0, -0.052, -0.022],
            [0.0, 0.0, 1.0],
            [0.0, 1.0, 0.28],
            false,
        ),
        (how, false) if s.reloading => {
            // To the belt for a new magazine and up with it, again and again
            // while it loads.
            let t = 0.5 - 0.5 * cos(s.t * 5.0);
            let t = t * t * (3.0 - 2.0 * t);
            let mag = if how == Hold::Long {
                [0.0, -0.13, 0.10]
            } else {
                [0.0, -0.15, -0.02]
            };
            let a = at(w, mag);
            let b = at(&pose.parts[0].1, [-0.17, 0.10, 0.15]);
            Some(On {
                point: add(scale(a, 1.0 - t), scale(b, t)),
                ahead: turned(w, [0.8, 0.45, 0.35]),
                thumb: turned(w, [-0.45, 0.3, 0.85]),
                cupped: true,
            })
        }
        (Hold::Long, false) => on(
            w,
            [0.0, -0.012, 0.29],
            [0.92, 0.22, 0.30],
            [-0.3, 0.0, 0.95],
            true,
        ),
        (Hold::Short, false) => on(
            w,
            [-0.012, -0.062, 0.012],
            [0.55, -0.1, 0.85],
            [0.0, 1.0, 0.2],
            true,
        ),
    }
}

/// A figure drawn this frame.
struct Stands {
    at: M34,
    who: Who,
    shape: usize,
    world: Vec<M34>,
}

/// The teams' bodies, and who stands where.
pub struct Teams {
    store: RefCell<Store>,
    rest: RefCell<Option<Rest>>,
    drawn: RefCell<Vec<Stands>>,
}

impl Teams {
    pub fn new() -> Self {
        let mut wares = Vec::new();
        // The far shapes of both first: with them a round can be played.
        for (k, n) in [(0, 4), (1, 3), (2, 2)] {
            for (team, names) in SHAPES.iter().enumerate() {
                wares.push(Ware::file(names[k], file(team, n), file(team, 0), ALL));
            }
        }
        Teams {
            store: RefCell::new(Store::new(&wares)),
            rest: RefCell::new(None),
            drawn: RefCell::new(Vec::new()),
        }
    }

    /// Some more of them in a frame that draws for about `spent` fuel;
    /// whether this took on anything.
    pub fn loads(&mut self, spent: u32) -> Result<bool, VyError> {
        let store = self.store.get_mut();
        Ok(!store.is_there() && store.frame(spent)? > spent)
    }

    fn body(&self, name: &str) -> Option<Body<'static>> {
        self.store.borrow().body(name).filter(Body::ready)
    }

    /// Whether there is a shape of each team to draw.
    pub fn ready(&self) -> bool {
        SHAPES.iter().all(|s| self.body(s[0]).is_some())
    }

    /// Whether all of them are there.
    pub fn whole(&self) -> bool {
        self.store.borrow().is_there()
    }

    /// A frame begins with nobody in it.
    pub fn clear(&self) {
        self.drawn.borrow_mut().clear();
    }

    /// Someone stands at `at` in the rig's `pose`, doing what `s` says, and
    /// is seen as from `off` metres; whether there is a body to draw.
    pub fn stand(&self, at: &M34, pose: &rig::Pose, s: &Stance, who: Who, off: f32) -> bool {
        let want = if off < NEAR {
            2
        } else if off < FAR {
            1
        } else {
            0
        };
        let names = &SHAPES[who.team.min(1)];
        // What there is, the simpler first.
        let Some(shape) = (0..=want)
            .rev()
            .chain(want + 1..3)
            .find(|&k| self.body(names[k]).is_some())
        else {
            return false;
        };
        let mut rest = self.rest.borrow_mut();
        if rest.is_none() {
            *rest = self.body(names[shape]).and_then(|b| Rest::of(b.asset()));
        }
        let Some(rest) = &*rest else {
            return false;
        };
        let world = placed(rest, pose, s);
        self.drawn.borrow_mut().push(Stands {
            at: *at,
            who,
            shape,
            world,
        });
        true
    }

    /// Which teams are in this frame.
    fn seen(&self) -> impl Iterator<Item = usize> {
        let drawn = self.drawn.borrow();
        let there = [0, 1].map(|t| drawn.iter().any(|s| s.who.team.min(1) == t));
        (0..2).filter(move |&t| there[t])
    }

    /// How deep their images are: before the first matter.
    pub fn reliefs(&self, f: &mut Frame) -> Result<(), VyError> {
        self.seen().try_for_each(|t| {
            f.relief(&Relief {
                image: file(t, 0),
                depth: DEPTH,
            })
        })
    }

    /// What they are made of.
    pub fn matters(&self) -> Vec<Matter> {
        let one = |t: usize| Matter {
            image: file(t, 0),
            map: file(t, 1),
            glow: 0.0,
        };
        self.seen().map(one).collect()
    }

    /// The figures, bent.
    pub fn bends(&self, f: &mut Frame) -> Result<(), VyError> {
        for s in self.drawn.borrow().iter() {
            let team = s.who.team.min(1);
            let Some(body) = self.body(SHAPES[team][s.shape]) else {
                continue;
            };
            let body = body.painted(&[file(team, 0), file(team, 0)]);
            // Those of a team differ a little, as washed cloth does.
            let worn = 0.92 + 0.045 * (s.who.place / 2 % 5) as f32;
            let scarf = scarf(s.who.faction);
            body.bends_at(f, &s.at, &s.world, |part, m| {
                m.tint = if part == 1 { scarf } else { [worn; 3] };
                m.gloss = 0.1;
            })?;
        }
        Ok(())
    }

    /// About what they cost to draw this frame.
    pub fn fuel(&self) -> f32 {
        let drawn = self.drawn.borrow();
        let one = |s: &Stands| self.body(SHAPES[s.who.team.min(1)][s.shape]);
        drawn.iter().filter_map(one).map(|b| b.fuel()).sum()
    }
}

/// The weapon's and the figure's frame for a picture of one alone.
#[allow(dead_code)]
pub fn turned_to(yaw: f32, at: V3) -> M34 {
    mul(&shift(at), &turn_y(yaw))
}
