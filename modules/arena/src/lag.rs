//! The two teams' figures: one body for each, forged by the smithy
//! (`lag/gor.py`) in three shapes, for near, for further off and for far
//! away, all with the same joints and the same image, and what it has on
//! over that: its own headgear, vest, pack and scarf, or the clothes of its
//! faction (`lag/dress.py`), which fit both bodies and have the team's
//! colour where they are pale.
//!
//! How a figure holds itself is the rig's (`rig.rs`), which is tried
//! against what the rules hit: here each joint of the body is placed where
//! the rig has its part, and what the rig does not have (the back's bend,
//! the shoulders, the ankles and toes, the hands round what they hold) is
//! made of it. Nothing here is of the rules.

use crate::math::{
    add, at, cos, cross, dot, joint, len, mul, scale, sin, sized, sub, turn_x, turned, unit, M34,
    V3,
};
use crate::rig::{self, Hold, Stance};
use crate::three::image;
use alloc::rc::Rc;
use alloc::vec::Vec;
use arena_rules::{faction, weapons};
use core::cell::RefCell;
use vy_sdk::asset::Asset;
use vy_sdk::figure::{Body, Things};
use vy_sdk::load::Places;
use vy_sdk::load::ALL;
use vy_sdk::m3::{Matter, Relief};
use vy_sdk::prelude::*;
use vy_sdk::store::{Store, Ware};

/// Body `team`'s file `n`: its image, its map, its shapes from near to far,
/// its scarf, the helmet one buys, what it has on its head, its pack and its
/// vest; and the red's the skirt of its coat and the seat of its trousers.
const fn file(team: usize, n: u16) -> ResourceId {
    ResourceId(image::TEAMS + 10 * team as u16 + n)
}
const SKIRT: u16 = 10;
const SEAT: u16 = 11;

/// The simpler shapes of the weapons (`ARMS`), after the teams' files.
const fn arm_file(k: usize) -> ResourceId {
    ResourceId(image::TEAMS + 22 + k as u16)
}

/// Faction `f`'s file `n`: its image, its map, its shapes from near to far
/// and its helmet. These are the last, and may come when the page has begun
/// (the manifest's `later`, `tools/arena_cases.py`).
const fn outfit(f: usize, n: u16) -> ResourceId {
    ResourceId(image::TEAMS + 25 + 6 * f as u16 + n)
}

/// What shows that one has a helmet, which is bought: the blue's goggles and
/// ear cups, and a helmet over the red's cap. Stiff, as a scarf is and a
/// weapon, about the joint it goes with, so that all of a kind are drawn at
/// once.
const HELMETS: [&str; 2] = ["blue helmet", "red helmet"];
const SCARVES: [&str; 2] = ["blue scarf", "red scarf"];
/// What they have on their heads without one.
const CAPS: [&str; 2] = ["blue cap", "red cap"];
/// What they have on over their clothes, which bends with them.
const PACKS: [&str; 2] = ["blue pack", "red pack"];
const VESTS: [&str; 2] = ["blue vest", "red vest"];
/// The skirt of the red's long coat, and the seat of its trousers, which is
/// seen only when a faction's clothes take the skirt's place.
const SKIRTED: &str = "red skirt";
const SEATED: &str = "red seat";

/// The factions' clothes, as `SHAPES` has the bodies, and their helmets.
const OUTFITS: [[&str; 3]; faction::COUNT as usize] = [
    ["infiltrators far", "infiltrators", "infiltrators near"],
    ["barbarians far", "barbarians", "barbarians near"],
    ["mages far", "mages", "mages near"],
    ["chemists far", "chemists", "chemists near"],
    ["cyborgs far", "cyborgs", "cyborgs near"],
];
const OUTFIT_HELMETS: [&str; faction::COUNT as usize] = [
    "infiltrators helmet",
    "barbarians helmet",
    "mages helmet",
    "chemists helmet",
    "cyborgs helmet",
];

/// The place (`vy_sdk::store`) where the teams are of these factions: only
/// what is worn there is loaded.
fn place_of(factions: [u8; 2]) -> u32 {
    let of = |f: u8| u32::from(f.min(faction::COUNT));
    of(factions[0]) * (u32::from(faction::COUNT) + 1) + of(factions[1])
}

/// The places where a team is of faction `f`.
fn places_with(f: u8) -> Places {
    let all = (0..=faction::COUNT).flat_map(|a| (0..=faction::COUNT).map(move |b| [a, b]));
    all.filter(|two| two.contains(&f))
        .fold(0, |set, two| set | 1 << place_of(two))
}

/// The weapons made for the hands (`crate::hands`), simpler, as they are seen
/// in another's: which, and its name here.
const ARMS: [(u8, &str); 3] = [
    (weapons::PISTOL, "pistol"),
    (weapons::AUTO_RIFLE, "rifle"),
    (weapons::KNIFE, "knife"),
];

/// Past this nobody sees more of a weapon than that it is there.
const ARMS_SEEN: f32 = 60.0;

/// The shapes, the one for far away first: it is small, and a figure is
/// drawn with what there is.
const SHAPES: [[&str; 3]; 2] = [
    ["blue far", "blue", "blue near"],
    ["red far", "red", "red near"],
];

/// How deep the images are.
const DEPTH: f32 = 0.016;

/// How much light their clothes give of themselves, those of the team's
/// colour the most: nothing that is seen in the sun, and enough that the
/// teams are told apart in the deepest shade.
const SEEN: f32 = 0.04;

/// How many of the nearest are drawn in their nearest shape: a whole team
/// close about the eye is more than a frame has room for.
const MOST_NEAR: usize = 3;

/// From how far off, in metres, the second shape is drawn and the third.
const NEAR: f32 = 8.0;
const FAR: f32 = 26.0;

/// The colours of the two teams' sleeves, as light: the player sees their own.
pub const SLEEVES: [[f32; 3]; 2] = [[0.050, 0.076, 0.108], [0.150, 0.029, 0.019]];

/// What a faction's clothes are multiplied by where they have the team's
/// colour, their cloth being a pale grey.
const COLOURS: [V3; 2] = [[0.036, 0.108, 0.255], [0.335, 0.062, 0.042]];

/// What the body is multiplied by under a faction's clothes: the
/// Infiltrators' is half as light.
fn under(of: u8) -> V3 {
    match of {
        faction::INFILTRATORS => [0.50, 0.51, 0.58],
        _ => [1.0; 3],
    }
}

/// How thick the thighs and the shins under a faction's clothes are drawn:
/// those of a long robe stay under it in a duck too, when it is drawn tight
/// over the knees.
fn slender(of: u8) -> [f32; 2] {
    match of {
        faction::MAGES => [0.66, 0.70],
        faction::CHEMISTS => [0.84, 1.0],
        _ => [1.0; 2],
    }
}

/// How much light a faction's clothes give of themselves: what shines on
/// them does, and the rest as `SEEN` says, which their maps have.
const SHINES: f32 = 0.6;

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
    /// Whether it has a helmet.
    pub helmet: bool,
    /// What it has in hand, and whether that is to be drawn as it is made
    /// for the hands (`ARMS`).
    pub weapon: u8,
    pub made: bool,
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
/// a little out.
#[derive(Clone)]
struct Rest {
    at: [V3; COUNT],
}

/// Each node of a file made for that body: the joint it goes with, its own
/// or the nearest above it that is placed, and its place. (A file has no
/// more of the skeleton than it needs.)
type Fit = Rc<[(usize, V3)]>;

fn fit(asset: &Asset<'_>) -> Fit {
    let world = asset.world(&asset.rest());
    let joint = |n: usize| {
        let name = asset.nodes[n].name;
        JOINTS.iter().chain(&LAST).position(|j| *j == name)
    };
    let under = world.iter().enumerate().map(|(n, m)| {
        let mut up = Some(n);
        while let Some(at) = up {
            if let Some(k) = joint(at) {
                return (k, [m[3], m[7], m[11]]);
            }
            up = asset.nodes[at].parent.map(usize::from);
        }
        (HIPS, [m[3], m[7], m[11]])
    });
    under.collect()
}

/// What makes the leg bone from `a` to `b`, in the body as it was made, `k`
/// times as thick.
fn thinned(a: V3, b: V3, k: f32) -> M34 {
    let mid = scale(add(a, b), 0.5);
    let keep = 1.0 - k;
    let mut m = sized([k, 1.0, k]);
    // (It leans a little: about its own line, not about what stands upright.)
    let down = b[1] - a[1];
    for r in [0, 2] {
        let lean = (b[r] - a[r]) / down;
        m[4 * r + 1] = keep * lean;
        m[4 * r + 3] = keep * (mid[r] - lean * mid[1]);
    }
    m
}

/// Where a file's nodes are when the joints are taken as `go` says.
fn bent(fit: &Fit, go: &[M34; COUNT]) -> Vec<M34> {
    fit.iter().map(|&(k, p)| from(&go[k], p)).collect()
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
        let mut rest = Rest {
            at: [[0.0; 3]; COUNT],
        };
        for (at, name) in rest.at.iter_mut().zip(JOINTS.iter().chain(&LAST)) {
            let m = world[asset.node(name)?];
            *at = [m[3], m[7], m[11]];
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

/// `m` with its origin moved to `p`, as it has it: what goes on from there.
fn from(m: &M34, p: V3) -> M34 {
    let mut out = *m;
    [out[3], out[7], out[11]] = at(m, p);
    out
}

/// `m` moved by `d`.
fn moved(m: &M34, d: V3) -> M34 {
    let mut out = *m;
    for k in 0..3 {
        out[4 * k + 3] += d[k];
    }
    out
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

/// The most the hips go down for a foot that bears and is further off than
/// the leg is long.
const SINKS: f32 = 0.06;

/// What takes each joint of a body made as `rest` says to where it is, for
/// the rig's `pose` of a figure that does what `s` says with `weapon` in
/// hand.
fn placed(rest: &Rest, pose: &rig::Pose, s: &Stance, weapon: u8) -> [M34; COUNT] {
    let part = |k: usize| &pose.parts[k].1;
    let origin = |m: &M34| [m[3], m[7], m[11]];
    let front = |m: &M34| [m[2], m[6], m[10]];
    // What takes the body as it was made to where it is, joint by joint.
    let mut go = [vy_sdk::asset::IDENTITY; COUNT];
    // The rig's hips, waist and neck as it stands.
    let hips = from(part(0), [0.0, -0.95, 0.0]);
    let chest = from(part(1), [0.0, -1.09, 0.0]);
    let head = from(part(2), [0.0, -1.55, 0.0]);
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
    // The feet first, and how far below where the rig has them the hips have
    // to be for each.
    let mut sinks = [[0.0; 2]; 2];
    for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let j = SIDE[k];
        let (thigh, shin, foot, toes) = (j + 4, j + 5, j + 6, j + 7);
        let rig_foot = part(5 + 3 * k);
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
        go[foot] = from(&rolled, scale(rest.at[foot], -1.0));
        // The toes stay on the ground while the heel rises.
        let bend = turn_x(-0.85 * roll.max(0.0));
        let toe = from(&go[foot], rest.at[toes]);
        go[toes] = from(&mul(&toe, &bend), scale(rest.at[toes], -1.0));
        let hip = at(&hips, rest.at[thigh]);
        let reach = 0.997 * (rest.long(thigh, shin) + rest.long(shin, foot));
        let [x, y, z] = sub(hip, ankle);
        sinks[k] = [
            ankle[1],
            y - libm::sqrtf((reach * reach - x * x - z * z).max(0.0)),
        ];
    }
    // They go as far down as the foot that bears needs, the lower one, and
    // the waist between them and the chest gives.
    let low = sinks[0][0].min(sinks[1][0]);
    let sink = sinks.iter().fold(0.0f32, |most, [ankle, need]| {
        most.max(need * (1.0 - (ankle - low) / 0.10).clamp(0.0, 1.0))
    });
    let sink = if s.out < 0.0 { sink.min(SINKS) } else { 0.0 };
    let hips = moved(&hips, [0.0, -sink, 0.0]);
    go[HIPS] = hips;
    go[WAIST] = between(&hips, &chest, 0.45);
    go[WAIST + 1] = between(&hips, &chest, 0.85);
    for (k, side) in [(0usize, -1.0f32), (1, 1.0)] {
        let j = SIDE[k];
        let (thigh, shin, foot, toes) = (j + 4, j + 5, j + 6, j + 7);
        let rig_thigh = part(3 + 3 * k);
        // The leg between, as long as it is: a foot it does not reach comes
        // after it.
        let hip = at(&hips, rest.at[thigh]);
        let (a, b) = (rest.long(thigh, shin), rest.long(shin, foot));
        let mut ankle = at(&go[foot], rest.at[foot]);
        let gap = sub(hip, ankle);
        let over = len(gap) - 0.997 * (a + b);
        if over > 0.0 {
            let after = scale(gap, over / len(gap));
            go[foot] = moved(&go[foot], after);
            go[toes] = moved(&go[toes], after);
            ankle = add(ankle, after);
        }
        // (In a duck the rig's knees are far apart: here they are more ahead,
        // over the feet.)
        let ahead = turned(part(0), [side * 0.45, 0.1, 1.0]);
        let tucked = if riding { 0.0 } else { s.low * 0.8 };
        let fore = add(scale(front(rig_thigh), 1.0 - tucked), scale(ahead, tucked));
        let knee = joint(hip, ankle, a, b, fore);
        let made = [0.0, 0.0, 1.0];
        let was = ways(sub(rest.at[shin], rest.at[thigh]), made);
        let is = ways(sub(knee, hip), fore);
        go[thigh] = taking(&was, &is, 1.0, rest.at[thigh], hip);
        let was = ways(sub(rest.at[foot], rest.at[shin]), made);
        let is = ways(sub(ankle, knee), fore);
        go[shin] = taking(&was, &is, 1.0, rest.at[shin], knee);

        // The hand: round what it holds, or as the rig lets it hang.
        let (shoulder, arm, elbow, wrist) = (j, j + 1, j + 2, j + 3);
        let rig_fore = part(10 + 3 * k);
        let held = holds(pose, s, weapon, side);
        // A hand that cannot reach the fore-end goes back along the barrel,
        // as far as it has to.
        let long = rest.long(arm, elbow) + rest.long(elbow, wrist);
        let held = held.map(|on| {
            let reached = |on: &On| {
                let (_, end) = hand(on, side, rest.at[wrist]);
                len(sub(end, at(&chest, rest.at[arm]))) < 1.1 * long
            };
            if side > 0.0 || s.hold != Hold::Long || s.reloading || reached(&on) {
                return on;
            }
            let back = turned(&pose.weapon, [0.0, 0.0, -1.0]);
            let slid = |k: u32| On {
                point: add(on.point, scale(back, 0.02 * k as f32)),
                ..on
            };
            (1..12).map(slid).find(reached).unwrap_or(slid(12))
        });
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
                (moved(&m, sub(end, p)), end)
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
        go[shoulder] = moved(&chest, scale(give, 0.5));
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
    go
}

/// What the hand on `side` holds in the rig's `pose`, if it holds anything.
fn holds(pose: &rig::Pose, s: &Stance, weapon: u8, side: f32) -> Option<On> {
    let on = |m: &M34, point: V3, ahead: V3, thumb: V3, cupped: bool| {
        Some(On {
            point: at(m, point),
            ahead: turned(m, ahead),
            thumb: turned(m, thumb),
            cupped,
        })
    };
    // (One who rides holds no weapon, but the bar or the poles.)
    let rides = matches!(s.hold, Hold::Bike | Hold::Skis) && s.out < 0.0;
    if !pose.armed && !rides {
        return None;
    }
    let w = &pose.weapon;
    let chest = &pose.parts[1].1;
    let fore = &pose.parts[if side < 0.0 { 10 } else { 13 }].1;
    match (s.hold, side > 0.0) {
        // Round a bike's bar, and a pole, where the rig has them.
        (Hold::Bike, _) => Some(On {
            point: [
                side * rig::bike::GRIP[0],
                rig::bike::GRIP[1],
                rig::bike::GRIP[2],
            ],
            ahead: [0.0, -0.35, 1.0],
            thumb: [-side, 0.0, 0.0],
            cupped: false,
        }),
        (Hold::Skis, _) => {
            let grip = rig::ski_hand(s.stride, side, s.speed);
            Some(On {
                point: grip,
                ahead: [-0.2 * side, -0.2, 1.0],
                thumb: sub(grip, rig::pole_tip(s.stride, side, s.speed)),
                cupped: false,
            })
        }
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
        (_, true) => {
            // Round the grip, which is raked back on some.
            let (grip, rake) = crate::arms::grip(weapon);
            let up = turned(&turn_x(rake), [0.0, 1.0, 0.0]);
            on(w, grip, [0.0, 0.0, 1.0], up, false)
        }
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
        (Hold::Long, false) => {
            let fore = add(crate::arms::fore(weapon), [0.0, -0.012, 0.0]);
            on(w, fore, [0.92, 0.22, 0.30], [-0.3, 0.0, 0.95], true)
        }
        (Hold::Short, false) => on(
            w,
            [-0.012, -0.062, 0.012],
            [0.55, -0.1, 0.85],
            [0.0, 1.0, 0.2],
            true,
        ),
    }
}

/// Those of a team differ a little, as washed cloth does.
fn worn(who: &Who) -> f32 {
    0.92 + 0.045 * (who.place / 2 % 5) as f32
}

/// A figure drawn this frame.
struct Stands {
    at: M34,
    who: Who,
    /// How far off it is seen, and the shape that is drawn of it.
    off: f32,
    shape: usize,
    joints: [M34; COUNT],
    /// Which of `ARMS` it holds, and where.
    weapon: Option<(usize, M34)>,
}

impl Stands {
    fn team(&self) -> usize {
        self.who.team.min(1)
    }

    /// Where what goes stiff with `joint` is, in the world.
    fn about(&self, joint: usize, rest: &Rest) -> M34 {
        mul(&self.at, &from(&self.joints[joint], rest.at[joint]))
    }
}

/// Something a figure has on that bends with it, and what its parts are
/// multiplied by: the first, and the rest.
type Bends = (&'static str, [V3; 2]);

/// The teams' bodies, and who stands where.
pub struct Teams {
    store: RefCell<Store>,
    rest: RefCell<Option<Rest>>,
    fits: RefCell<Vec<(&'static str, Fit)>>,
    drawn: RefCell<Vec<Stands>>,
}

impl Teams {
    pub fn new() -> Self {
        let mut wares = Vec::new();
        let mut put = |name, file, image, places| wares.push(Ware::file(name, file, image, places));
        // What a round can be played with, first: the middle shapes and what
        // is over them.
        for team in 0..2 {
            let image = file(team, 0);
            put(SHAPES[team][1], file(team, 3), image, ALL);
            for (names, n) in [
                (CAPS, 7),
                (PACKS, 8),
                (VESTS, 9),
                (SCARVES, 5),
                (HELMETS, 6),
            ] {
                put(names[team], file(team, n), image, ALL);
            }
        }
        put(SKIRTED, file(1, SKIRT), file(1, 0), ALL);
        put(SEATED, file(1, SEAT), file(1, 0), ALL);
        for (k, (wid, name)) in ARMS.into_iter().enumerate() {
            let painted = crate::hands::painted(wid).map_or(arm_file(k), |i| i[0]);
            put(name, arm_file(k), painted, ALL);
        }
        // The factions' where they are, and then the nearest shapes, which
        // are large, and those for far away.
        for (f, names) in OUTFITS.into_iter().enumerate() {
            let there = places_with(f as u8);
            put(names[1], outfit(f, 3), outfit(f, 0), there);
            put(OUTFIT_HELMETS[f], outfit(f, 5), outfit(f, 0), there);
        }
        for (k, n) in [(0, 4), (2, 2)] {
            for (team, names) in SHAPES.iter().enumerate() {
                put(names[k], file(team, n), file(team, 0), ALL);
            }
            for (f, names) in OUTFITS.into_iter().enumerate() {
                put(names[k], outfit(f, n), outfit(f, 0), places_with(f as u8));
            }
        }
        let mut store = Store::new(&wares);
        store.goes(place_of([faction::NONE; 2]));
        Teams {
            store: RefCell::new(store),
            rest: RefCell::new(None),
            fits: RefCell::default(),
            drawn: RefCell::default(),
        }
    }

    /// The teams are of these factions from now on, or of none.
    pub fn are(&mut self, factions: [u8; 2]) {
        let (place, store) = (place_of(factions), self.store.get_mut());
        if store.place() != place {
            store.goes(place);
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

    /// Whether there is a body of each team, in its clothes, to draw.
    pub fn ready(&self) -> bool {
        let both = SHAPES.iter().map(|s| s[1]);
        let over = [CAPS, PACKS, VESTS].into_iter().flatten().chain([SKIRTED]);
        both.chain(over).all(|name| self.body(name).is_some())
    }

    /// Whether all of them are there: for a test.
    #[cfg(test)]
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
        let mut rest = self.rest.borrow_mut();
        if rest.is_none() {
            let any = self.body(SHAPES[who.team.min(1)][1]);
            *rest = any.and_then(|b| Rest::of(b.asset()));
        }
        let Some(rest) = &*rest else {
            return false;
        };
        let weapon = ARMS
            .iter()
            .position(|(wid, _)| who.made && who.weapon == *wid)
            .filter(|&k| pose.armed && off < ARMS_SEEN && self.body(ARMS[k].1).is_some())
            .map(|k| (k, mul(at, &pose.weapon)));
        self.drawn.borrow_mut().push(Stands {
            at: *at,
            who,
            off,
            shape: 0,
            joints: placed(rest, pose, s, who.weapon),
            weapon,
        });
        true
    }

    /// Everyone stands: which shape each is drawn in, the nearest in the
    /// nearest, of those that are there.
    pub fn settle(&self) {
        let there = SHAPES.map(|names| names.map(|n| self.body(n).is_some()));
        let mut drawn = self.drawn.borrow_mut();
        let mut near: Vec<f32> = drawn.iter().map(|s| s.off).collect();
        near.sort_by(f32::total_cmp);
        let last = near.get(MOST_NEAR).copied().unwrap_or(f32::MAX);
        for s in drawn.iter_mut() {
            let want = match s.off {
                o if o < NEAR && o < last => 2,
                o if o < FAR => 1,
                _ => 0,
            };
            s.shape = best(there[s.team()], want).unwrap_or(0);
        }
    }

    /// Whether weapon `wid` is drawn by the one who was last said to stand.
    pub fn arms(&self) -> bool {
        self.drawn
            .borrow()
            .last()
            .is_some_and(|s| s.weapon.is_some())
    }

    /// The images of the weapons in their hands.
    fn armed(&self) -> Vec<[ResourceId; 2]> {
        let drawn = self.drawn.borrow();
        let held = |k: usize| drawn.iter().any(|s| s.weapon.is_some_and(|w| w.0 == k));
        let image = |k: usize| crate::hands::painted(ARMS[k].0);
        (0..ARMS.len())
            .filter(|&k| held(k))
            .filter_map(image)
            .collect()
    }

    /// Which teams are in this frame.
    fn seen(&self) -> impl Iterator<Item = usize> {
        let drawn = self.drawn.borrow();
        let there = [0, 1].map(|t| drawn.iter().any(|s| s.team() == t));
        (0..2).filter(move |&t| there[t])
    }

    /// The faction whose clothes `who` has on: its own, when they are there.
    fn dressed(&self, who: &Who) -> Option<usize> {
        let f = usize::from(who.faction);
        let painted = |n| vy_sdk::res::ready(outfit(f, n)) == Ok(true);
        let there = |names: &[&str; 3]| names.iter().any(|n| self.body(n).is_some());
        (OUTFITS.get(f).is_some_and(there) && painted(0) && painted(1)).then_some(f)
    }

    /// Which factions' clothes are in this frame.
    fn outfits(&self) -> Vec<usize> {
        let drawn = self.drawn.borrow();
        let mut all: Vec<usize> = drawn.iter().filter_map(|s| self.dressed(&s.who)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// How deep their images are, but those of `done`: before the first
    /// matter.
    pub fn reliefs(&self, f: &mut Frame, done: &[[ResourceId; 2]]) -> Result<(), VyError> {
        let mut deep = |image, depth| f.relief(&Relief { image, depth });
        for [image, map] in self.armed() {
            if !done.contains(&[image, map]) {
                deep(image, 0.006)?;
            }
        }
        self.seen().try_for_each(|t| deep(file(t, 0), DEPTH))?;
        let all = self.outfits();
        all.into_iter().try_for_each(|k| deep(outfit(k, 0), DEPTH))
    }

    /// What they are made of, but those of `done`.
    pub fn matters(&self, done: &[[ResourceId; 2]]) -> Vec<Matter> {
        let of = |[image, map]: [ResourceId; 2], glow| Matter { image, map, glow };
        let arms = self.armed().into_iter().filter(|i| !done.contains(i));
        let arms: Vec<Matter> = arms.map(|i| of(i, 1.0)).collect();
        let worn = self.outfits().into_iter();
        self.seen()
            .map(|t| of([file(t, 0), file(t, 1)], SEEN))
            .chain(worn.map(|k| of([outfit(k, 0), outfit(k, 1)], SHINES)))
            .chain(arms)
            .collect()
    }

    /// What bends about those who stand: the body, and what each has on.
    fn bent(&self, drawn: &[Stands]) -> Vec<(Bends, usize)> {
        let mut out = Vec::new();
        for (i, s) in drawn.iter().enumerate() {
            let (team, worn) = (s.team(), [worn(&s.who); 3]);
            let mut put = |name, tints| out.push(((name, tints), i));
            let Some(f) = self.dressed(&s.who) else {
                let red = [SKIRTED].into_iter().filter(|_| team == 1);
                let over = [SHAPES[team][s.shape], PACKS[team], VESTS[team]];
                over.into_iter()
                    .chain(red)
                    .for_each(|name| put(name, [worn; 2]));
                continue;
            };
            let dark = under(s.who.faction);
            let body = core::array::from_fn(|k| worn[k] * dark[k]);
            put(SHAPES[team][s.shape], [body; 2]);
            if team == 1 {
                put(SEATED, [body; 2]);
            }
            let names = OUTFITS[f];
            if let Some(k) = best(names.map(|n| self.body(n).is_some()), s.shape) {
                put(names[k], [scale(COLOURS[team], worn[0]), worn]);
            }
        }
        // (All of a kind after each other.)
        out.sort_by_key(|((name, _), _)| *name);
        out
    }

    /// The figures, bent, and then what is stiff about them: every scarf of a
    /// team at once, every helmet, and every weapon of a kind.
    pub fn bends(&self, f: &mut Frame) -> Result<(), VyError> {
        let drawn = self.drawn.borrow();
        let rest = self.rest.borrow();
        let Some(rest) = &*rest else {
            return Ok(());
        };
        let mut fits = self.fits.borrow_mut();
        for ((name, tints), i) in self.bent(&drawn) {
            let Some(body) = self.body(name) else {
                continue;
            };
            let fit = match fits.iter().find(|(n, _)| *n == name) {
                Some((_, fit)) => fit.clone(),
                None => {
                    let made = fit(body.asset());
                    fits.push((name, made.clone()));
                    made
                }
            };
            let s = &drawn[i];
            let under = SHAPES[s.team()].contains(&name) || name == SEATED;
            let [thigh, shin] = match self.dressed(&s.who) {
                Some(_) if under => slender(s.who.faction),
                _ => [1.0; 2],
            };
            let mut joints = s.joints;
            if thigh < 1.0 {
                for j in SIDE {
                    for (bone, k) in [(j + 4, thigh), (j + 5, shin)] {
                        let thin = thinned(rest.at[bone], rest.at[bone + 1], k);
                        joints[bone] = mul(&joints[bone], &thin);
                    }
                }
            }
            let world = bent(&fit, &joints);
            body.bends_at(f, &drawn[i].at, &world, |k, m| {
                m.tint = tints[k.min(1)];
                m.gloss = 0.1;
            })?;
        }
        for (name, all) in self.stiff(&drawn) {
            if let Some(body) = self.body(name) {
                Things::of(body, all).draw(f)?;
            }
        }
        Ok(())
    }

    /// What is stiff about those who stand: each kind's name, and where each
    /// of it is with its tint.
    fn stiff(&self, drawn: &[Stands]) -> Vec<(&'static str, Vec<(M34, V3)>)> {
        let mut out: Vec<(&'static str, Vec<(M34, V3)>)> = Vec::new();
        let rest = self.rest.borrow();
        let Some(rest) = &*rest else {
            return out;
        };
        let mut put = |name, m: M34, tint| match out.iter_mut().find(|(n, _)| *n == name) {
            Some((_, all)) => all.push((m, tint)),
            None => out.push((name, [(m, tint)].into())),
        };
        for s in drawn {
            let (team, worn) = (s.team(), worn(&s.who));
            let head = s.about(HEAD, rest);
            if let Some(f) = self.dressed(&s.who) {
                if s.who.helmet {
                    put(OUTFIT_HELMETS[f], head, scale(COLOURS[team], worn));
                }
            } else {
                put(SCARVES[team], s.about(NECK, rest), [1.0; 3]);
                put(CAPS[team], head, [worn; 3]);
                if s.who.helmet {
                    // (The red's goes on over the cap.)
                    let wide = if team == 0 { 1.0 } else { 1.08 };
                    put(HELMETS[team], mul(&head, &sized([wide; 3])), [worn; 3]);
                }
            }
            if let Some((k, at)) = &s.weapon {
                put(ARMS[*k].1, *at, [1.0; 3]);
            }
        }
        out
    }

    /// About what they cost to draw this frame.
    pub fn fuel(&self) -> f32 {
        let drawn = self.drawn.borrow();
        let cost = |name: &str| self.body(name).map_or(0.0, |b| b.fuel());
        let bent: f32 = self.bent(&drawn).iter().map(|((n, _), _)| cost(n)).sum();
        let stiff = self.stiff(&drawn);
        let stiff = stiff.iter().map(|(n, all)| cost(n) * all.len() as f32);
        bent + stiff.sum::<f32>()
    }
}

/// Of the shapes that are `there`, from far to near, the one to draw where
/// `want` is wanted: it, or the simpler first.
fn best(there: [bool; 3], want: usize) -> Option<usize> {
    (0..=want).rev().chain(want + 1..3).find(|&k| there[k])
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::math::len;
    use std::format;
    use std::string::String;

    /// The shapes as they are in the repository, `team`'s from near to far.
    fn bytes(team: usize) -> [&'static [u8]; 3] {
        [
            [
                &include_bytes!("../res/lag/kustjagare.vyt")[..],
                include_bytes!("../res/lag/kustjagare-mellan.vyt"),
                include_bytes!("../res/lag/kustjagare-langt.vyt"),
            ],
            [
                &include_bytes!("../res/lag/skogskarl.vyt")[..],
                include_bytes!("../res/lag/skogskarl-mellan.vyt"),
                include_bytes!("../res/lag/skogskarl-langt.vyt"),
            ],
        ][team]
    }

    /// The factions' files, in the order of the rules' numbers.
    const FACTIONS: [&str; faction::COUNT as usize] = [
        "infiltratorer",
        "barbarer",
        "magiker",
        "kemister",
        "cyborger",
    ];

    fn stance() -> Stance {
        Stance {
            speed: 0.0,
            heading: 0.0,
            stride: 0.0,
            low: 0.0,
            air: 0.0,
            rise: 0.0,
            landed: 10_000.0,
            pitch: 0.0,
            hold: Hold::Long,
            fired: 10_000.0,
            hurt: 10_000.0,
            reloading: false,
            out: -1.0,
            t: 0.3,
            sprint: 0.0,
            slide: 0.0,
        }
    }

    /// A weapon held as `s` holds one.
    fn arm(s: &Stance) -> u8 {
        match s.hold {
            Hold::Long => weapons::AUTO_RIFLE,
            Hold::Short => weapons::PISTOL,
            _ => weapons::KNIFE,
        }
    }

    /// What a figure does in a round, one moment of each, and its name.
    pub(crate) fn moments() -> Vec<(String, Stance)> {
        let s = stance();
        let mut all: Vec<(String, Stance)> = Vec::new();
        for (name, hold) in [
            ("long", Hold::Long),
            ("short", Hold::Short),
            ("blade", Hold::Blade),
        ] {
            let s = Stance { hold, ..s };
            all.push((format!("stand {name}"), s));
            all.push((format!("duck {name}"), Stance { low: 1.0, ..s }));
            all.push((format!("up {name}"), Stance { pitch: 1.0, ..s }));
            all.push((format!("down {name}"), Stance { pitch: -1.0, ..s }));
            all.push((
                format!("load {name}"),
                Stance {
                    reloading: hold != Hold::Blade,
                    ..s
                },
            ));
        }
        for k in 0..8 {
            let stride = k as f32 * core::f32::consts::TAU / 8.0;
            all.push((
                format!("walk {k}"),
                Stance {
                    speed: 2.0,
                    stride,
                    ..s
                },
            ));
            all.push((
                format!("run {k}"),
                Stance {
                    speed: 4.6,
                    stride,
                    ..s
                },
            ));
        }
        for k in 0..4 {
            let stride = k as f32 * core::f32::consts::TAU / 4.0;
            let run = Stance {
                speed: 4.6,
                stride,
                ..s
            };
            all.push((
                format!("side {k}"),
                Stance {
                    heading: core::f32::consts::FRAC_PI_2,
                    ..run
                },
            ));
            all.push((
                format!("back {k}"),
                Stance {
                    heading: core::f32::consts::PI,
                    ..run
                },
            ));
            let crept = Stance {
                speed: 1.6,
                low: 1.0,
                ..run
            };
            all.push((format!("creep {k}"), crept));
            let fast = Stance {
                speed: 6.2,
                sprint: 1.0,
                ..run
            };
            all.push((format!("sprint {k}"), fast));
        }
        all.push((
            "rise".into(),
            Stance {
                air: 1.0,
                rise: 4.0,
                speed: 3.0,
                ..s
            },
        ));
        all.push((
            "drop".into(),
            Stance {
                air: 1.0,
                rise: -4.0,
                speed: 3.0,
                ..s
            },
        ));
        all.push(("land".into(), Stance { landed: 20.0, ..s }));
        all.push((
            "slide".into(),
            Stance {
                slide: 1.0,
                speed: 5.0,
                ..s
            },
        ));
        all.push(("shot".into(), Stance { fired: 10.0, ..s }));
        all.push(("hurt".into(), Stance { hurt: 10.0, ..s }));
        for out in [100.0, 250.0, 420.0, 1_000.0] {
            all.push((format!("out {out}"), Stance { out, ..s }));
        }
        all.push((
            "bike".into(),
            Stance {
                hold: Hold::Bike,
                speed: 6.0,
                ..s
            },
        ));
        all.push((
            "skis".into(),
            Stance {
                hold: Hold::Skis,
                speed: 6.0,
                ..s
            },
        ));
        all
    }

    /// Whatever a figure does its body holds together: its skull is where the
    /// rules hit it, no foot goes through the ground, its hands are on its
    /// weapon, and no limb is drawn out far over its length.
    #[test]
    fn a_body_holds_together_in_every_moment() {
        for team in 0..2 {
            let asset = Asset::parse(bytes(team)[0]).unwrap();
            let rest = Rest::of(&asset).unwrap();
            let node = |name: &str| asset.node(name).unwrap();
            let fit = fit(&asset);
            for (name, s) in moments() {
                let pose = rig::pose(&s);
                let world = bent(&fit, &placed(&rest, &pose, &s, arm(&s)));
                assert!(world.iter().flatten().all(|v| v.is_finite()), "{name}");
                let place = |n: &str| at(&world[node(n)], [0.0; 3]);
                // The middle of the skull, over the joint of the head.
                let skull = at(&world[node("Head")], [0.0, 0.115, -0.012]);
                let rules = if s.low > 0.5 { 1.12 } else { 1.62 };
                // (As the rig's own test has it: how high. Where it goes in
                // leaning back to aim is the rig's.)
                let off = (skull[1] - rules).abs();
                if s.out < 0.0 && s.slide < 0.5 && !matches!(s.hold, Hold::Bike | Hold::Skis) {
                    assert!(off < 0.14, "{name}: the skull {off:.3} m off");
                    let sole = |n: &str| at(&world[node(n)], [0.0, 0.0, 0.08]);
                    for foot in ["LeftToeBase", "RightToeBase"] {
                        let low = sole(foot)[1];
                        assert!(low > -0.02, "{name}: {foot} at {low:.3} m");
                    }
                }
                for side in ["Left", "Right"] {
                    for (a, b) in [("UpLeg", "Leg"), ("Leg", "Foot"), ("Arm", "ForeArm")] {
                        let (a, b) = (format!("{side}{a}"), format!("{side}{b}"));
                        let long = len(sub(place(&b), place(&a)));
                        let was = |n: &str| fit[node(n)].1;
                        let made = len(sub(was(&b), was(&a)));
                        let most = if a.ends_with("Arm") { 1.13 } else { 1.005 };
                        assert!(long < most * made, "{name}: {a} {long:.3} of {made:.3}");
                    }
                }
                if pose.armed && matches!(s.hold, Hold::Long | Hold::Short) {
                    let hand = at(&world[node("RightHand")], [0.0; 3]);
                    let grip = at(&pose.weapon, crate::arms::grip(arm(&s)).0);
                    let off = len(sub(hand, grip));
                    assert!((0.05..0.11).contains(&off), "{name}: {off:.3} m");
                }
            }
        }
    }

    /// The three shapes of a body have the same joints at the same places, and
    /// each is a good deal simpler than the one before it.
    #[test]
    fn a_body_far_away_is_the_same_body_and_simpler() {
        for team in 0..2 {
            let all = bytes(team).map(|b| Asset::parse(b).unwrap());
            let turns = |a: &Asset<'_>| -> u32 {
                let of = |m: &[u8]| u32::from_le_bytes(m[4..8].try_into().unwrap()) / 3;
                a.parts.iter().map(|p| of(p.model)).sum()
            };
            let n = all.each_ref().map(turns);
            assert!(
                n[0] < 7_500 && 10 * n[1] < 7 * n[0] && 3 * n[2] < 2 * n[1],
                "{n:?}"
            );
            let near = Rest::of(&all[0]).unwrap();
            for a in &all[1..] {
                let rest = Rest::of(a).unwrap();
                for (p, q) in rest.at.iter().zip(&near.at) {
                    assert!(len(sub(*p, *q)) < 1e-3);
                }
            }
        }
    }

    /// The files lie in the page's list where the code says: the list is made
    /// by `tools/arena_cases.py`.
    #[test]
    fn the_files_are_where_the_code_says() {
        let list = include_str!("../../../conformance/manifests/arena.json");
        let paths: Vec<&str> = list
            .split("\"path\": \"")
            .skip(1)
            .map(|s| s.split('"').next().unwrap())
            .collect();
        let named = |id: ResourceId, end: &str| {
            let path = paths[usize::from(id.0) - 1];
            assert!(path.ends_with(end), "{} is {path}, not {end}", id.0);
        };
        for (team, name) in ["kustjagare", "skogskarl"].iter().enumerate() {
            for (n, end) in [
                ".webp",
                "-yta.webp",
                ".vyt",
                "-mellan.vyt",
                "-langt.vyt",
                "-halsduk.vyt",
                "-hjalm.vyt",
                "-huvud.vyt",
                "-rygg.vyt",
                "-vast.vyt",
            ]
            .iter()
            .enumerate()
            {
                named(file(team, n as u16), &format!("lag/{name}{end}"));
            }
        }
        named(file(1, SKIRT), "lag/skogskarl-skort.vyt");
        named(file(1, SEAT), "lag/skogskarl-topp.vyt");
        for (k, name) in ["pistol", "karbin", "kniv"].iter().enumerate() {
            named(arm_file(k), &format!("hand/{name}-mellan.vyt"));
        }
        for (f, name) in FACTIONS.iter().enumerate() {
            for (n, end) in [
                ".webp",
                "-yta.webp",
                ".vyt",
                "-mellan.vyt",
                "-langt.vyt",
                "-hjalm.vyt",
            ]
            .iter()
            .enumerate()
            {
                named(outfit(f, n as u16), &format!("lag/{name}{end}"));
            }
        }
        // What comes when the page has begun is theirs, and Fjället's after it.
        assert!(list.contains(&format!("\"later\": {}", outfit(0, 0).0)));
        let last = outfit(usize::from(faction::COUNT) - 1, 5);
        assert_eq!(crate::three::image::FJALL, last.0 + 1);
        assert!(paths.len() > usize::from(last.0));
    }

    /// The goggles and the helmet that are put on a head leave its eyes free
    /// (granskning 0062, fynd 3): nothing of them before the face comes lower
    /// than the top of the whites of the eyes.
    #[test]
    fn a_helmet_leaves_the_eyes_free() {
        for (team, bytes) in [
            &include_bytes!("../res/lag/kustjagare-hjalm.vyt")[..],
            include_bytes!("../res/lag/skogskarl-hjalm.vyt"),
        ]
        .into_iter()
        .enumerate()
        {
            // (Its corners are about the joint of the head.)
            let asset = Asset::parse(bytes).unwrap();
            let eyes = 0.116;
            for part in &asset.parts {
                let n = u32::from_le_bytes(part.model[..4].try_into().unwrap()) as usize;
                let f = |at: usize| f32::from_le_bytes(part.model[at..at + 4].try_into().unwrap());
                for i in 0..n {
                    let p: V3 = core::array::from_fn(|k| f(8 + 36 * i + 4 * k));
                    // Between the outer corners of the eyes, over the mouth:
                    // the strap under the chin is no rim.
                    let before = p[2] > 0.085 && p[0].abs() < 0.05 && p[1] > 0.06;
                    assert!(
                        !before || p[1] > eyes,
                        "team {team}: {p:?}, the eyes at {eyes}"
                    );
                }
            }
        }
    }

    /// All the page can build and load is within three quarters of what a
    /// page may hold in models (SPEC-D.4.4).
    #[test]
    fn everything_is_within_the_room_for_models() {
        vy_sdk::mock::reset();
        crate::skar_tests::hand_over();
        let mut t = crate::three::Three::new();
        while t.build(0, true).unwrap() {}
        for _ in 0..2_000 {
            t.hands.loads(0).unwrap();
            t.teams.loads(0).unwrap();
        }
        assert!(t.hands.ready() && t.teams.whole());
        let held: u64 = vy_sdk::mock::with(|h| h.models.values().map(|m| m.0).sum());
        std::println!("{:.1} MiB of 64", held as f64 / 1_048_576.0);
        assert!(held < 48 * 1_048_576, "{held}");
    }

    /// Writes every moment's body as it is drawn, for a look at them and a
    /// measure of their outlines: `LAG_OUT` names the folder.
    #[test]
    #[ignore = "writes files, for the eye"]
    fn write_the_moments() {
        let Ok(out) = std::env::var("LAG_OUT") else {
            return;
        };
        for team in 0..2 {
            let asset = Asset::parse(bytes(team)[0]).unwrap();
            let (rest, fit) = (Rest::of(&asset).unwrap(), fit(&asset));
            let mut b: Vec<u8> = Vec::new();
            let all = moments();
            b.extend((all.len() as u32).to_le_bytes());
            for (name, s) in &all {
                let pose = rig::pose(s);
                let world = bent(&fit, &placed(&rest, &pose, s, arm(s)));
                b.extend((name.len() as u32).to_le_bytes());
                b.extend(name.as_bytes());
                b.extend((world.len() as u32).to_le_bytes());
                for m in world.iter().chain([&pose.weapon]) {
                    m.iter().for_each(|v| b.extend(v.to_le_bytes()));
                }
            }
            std::fs::write(format!("{out}/lage-{team}.bin"), b).unwrap();
        }
        assert!(len([0.0, 1.0, 0.0]) > 0.0);
    }
}
