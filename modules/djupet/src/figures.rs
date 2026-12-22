//! The three in the fight, as pictures: the swordsman, who has clips, and
//! the crab and the whale, whose skeletons are turned here by what the
//! fight says they do. Drawn figures as glTF 2.0 (`res/FIGURER.md`),
//! brought in by `vy-dev import`, bent by the client (`BEND`, ABI 1.9, SPEC
//! bilaga L).
//!
//! A figure keeps the pose it had, and each frame goes most of the way to
//! the one it should have: from a run into a strike without a jump.

use alloc::vec::Vec;
use vy_sdk::asset::{Asset, Pose};
use vy_sdk::m3::{Mesh, ModelId, TrailPoint};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::sim::{self, beats, Act, Doing, Fight};
use crate::{KAMPE_BILD, KRABBA_BILD, VAL_BILD};

static KAMPE: &[u8] = include_bytes!("../res/svardsman.vyt");
static KRABBA: &[u8] = include_bytes!("../res/krabba.vyt");
static VAL: &[u8] = include_bytes!("../res/val.vyt");

/// Where the sword's blade starts and ends in the sword's own space.
const HILT: V3 = [0.0, -0.05, 0.1];
const TIP: V3 = [0.0, -0.05, 0.86];

/// One figure: its asset, its parts uploaded so far, its image, the pose it
/// has and where every node is with it.
pub(crate) struct Figure {
    asset: Asset<'static>,
    ids: Vec<ModelId>,
    image: ResourceId,
    pose: Option<Pose>,
    world: Vec<M34>,
    at: M34,
}

impl Figure {
    fn new(bytes: &'static [u8], image: ResourceId) -> Result<Self, VyError> {
        Ok(Figure {
            asset: Asset::parse(bytes).map_err(|_| VyError::Arg)?,
            ids: Vec::new(),
            image,
            pose: None,
            world: Vec::new(),
            at: IDENTITY,
        })
    }

    fn ready(&self) -> bool {
        self.ids.len() == self.asset.parts.len()
    }

    /// Goes `w` (0–1) of the way to `pose` and stands at `at`.
    fn go(&mut self, pose: Pose, w: f32, at: M34) {
        let now = match self.pose.take() {
            Some(mut was) => {
                was.blend(&pose, w);
                was
            }
            None => pose,
        };
        self.world = self.asset.world(&now);
        self.pose = Some(now);
        self.at = at;
    }

    /// `p` in node `name`'s space, in the world as it stands.
    fn point(&self, name: &str, p: V3) -> V3 {
        match self.asset.node(name).and_then(|n| self.world.get(n)) {
            Some(m) => apply(&self.at, apply(m, p)),
            None => apply(&self.at, p),
        }
    }

    fn material(&self, part: &vy_sdk::asset::Part<'_>, m: M34, glow: f32) -> Mesh {
        let mut mesh = Mesh::new(m);
        mesh.tint = part.tint.map(|v| v * glow);
        mesh.gloss = 0.0;
        mesh.unlit = part.unlit;
        if part.image.is_some() {
            mesh.image = Some(self.image);
        }
        mesh
    }

    /// The rigid parts, the sword in his hand: laid with the meshes.
    fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        self.asset
            .meshes(f, &self.ids, &self.at, &self.world, |_, part, m| {
                self.material(part, m, 1.0)
            })
    }

    /// The skin, `glow` times as bright: more for a moment when it is hit.
    fn bends(&self, f: &mut Frame, glow: f32) -> Result<(), VyError> {
        self.asset
            .bends(f, &self.ids, &self.at, &self.world, |_, part, m| {
                self.material(part, m, glow)
            })
    }
}

/// A turn about x, then z, then y, as a quaternion.
fn turned(x: f32, y: f32, z: f32) -> [f32; 4] {
    let (sx, cx) = (sin(0.5 * x), cos(0.5 * x));
    let (sy, cy) = (sin(0.5 * y), cos(0.5 * y));
    let (sz, cz) = (sin(0.5 * z), cos(0.5 * z));
    let times = |a: [f32; 4], b: [f32; 4]| {
        [
            a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
            a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
            a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
            a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
        ]
    };
    times(
        times([0.0, sy, 0.0, cy], [0.0, 0.0, sz, cz]),
        [sx, 0.0, 0.0, cx],
    )
}

/// 0 to 1 over 0–1, slow at both ends.
fn ease(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

/// An arm of the crab, in turns from how it was drawn, claws high: forward
/// and down, in towards the middle, out and up, and the same for the
/// forearm and the claw.
#[derive(Clone, Copy, Default, Debug)]
struct Arm {
    down: f32,
    inward: f32,
    up: f32,
    fore: f32,
    claw: f32,
}

impl Arm {
    fn mix(self, o: Arm, u: f32) -> Arm {
        Arm {
            down: mix(self.down, o.down, u),
            inward: mix(self.inward, o.inward, u),
            up: mix(self.up, o.up, u),
            fore: mix(self.fore, o.fore, u),
            claw: mix(self.claw, o.claw, u),
        }
    }
}

/// The whole crab: how high its body is lifted and turned, its two arms
/// (+x's first) and how far it squats on its legs.
#[derive(Clone, Copy, Default, Debug)]
struct Stance {
    lift: f32,
    nod: f32,
    yaw: f32,
    roll: f32,
    arms: [Arm; 2],
    squat: f32,
    /// How far its legs curl in, on its back.
    curl: f32,
}

impl Stance {
    fn mix(self, o: Stance, u: f32) -> Stance {
        Stance {
            lift: mix(self.lift, o.lift, u),
            nod: mix(self.nod, o.nod, u),
            yaw: mix(self.yaw, o.yaw, u),
            roll: mix(self.roll, o.roll, u),
            arms: [
                self.arms[0].mix(o.arms[0], u),
                self.arms[1].mix(o.arms[1], u),
            ],
            squat: mix(self.squat, o.squat, u),
            curl: mix(self.curl, o.curl, u),
        }
    }
}

fn arm(down: f32, inward: f32, up: f32, fore: f32, claw: f32) -> Arm {
    Arm {
        down,
        inward,
        up,
        fore,
        claw,
    }
}

/// How the crab holds itself when it only waits, at time `t`.
fn waiting(t: f32, angry: bool) -> Stance {
    let k = if angry { 1.7 } else { 1.0 };
    let sway = sin(2.1 * k * t);
    let snap = sin(5.3 * k * t).max(0.0);
    Stance {
        lift: 0.04 * sin(4.2 * k * t),
        nod: 0.03 * sway,
        yaw: 0.0,
        roll: 0.03 * sin(1.3 * k * t),
        arms: [
            arm(0.3 + 0.08 * sway, 0.05, -0.1, 0.2, 0.22 * snap),
            arm(0.3 - 0.08 * sway, 0.05, -0.1, 0.2, 0.12 * (1.0 - snap)),
        ],
        squat: 0.12,
        curl: 0.0,
    }
}

/// How the crab holds itself for what the fight says it does.
fn stance(fight: &Fight) -> Stance {
    let b = &fight.boss;
    let (warn, blow, open) = beats(b.act, b.angry);
    let still = waiting(fight.time, b.angry);
    // Through the warning, the blow and back, each 0–1.
    let w = (b.t / warn).clamp(0.0, 1.0);
    let hit = if blow > 0.0 {
        ((b.t - warn) / blow).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let back = if open > 0.0 {
        ease(((b.t - warn - blow) / open - 0.45) / 0.55)
    } else {
        0.0
    };
    let shiver = |much: f32| much * sin(61.0 * b.t);
    match b.act {
        Act::Prowl(_) => still,
        Act::Slam { left, .. } => {
            let (it, other) = if left { (0, 1) } else { (1, 0) };
            let side = if left { 1.0 } else { -1.0 };
            let mut high = still;
            high.nod = -0.2;
            high.roll = 0.16 * side;
            high.arms[it] = arm(-0.45, -0.1, 0.25, -0.25, 0.35);
            high.arms[other] = arm(0.7, 0.2, -0.3, 0.3, 0.0);
            let mut low = still;
            low.nod = 0.3;
            low.lift = -0.25;
            low.roll = -0.14 * side;
            low.arms[it] = arm(1.72, 0.35, -0.1, 0.35, 0.0);
            low.arms[other] = arm(0.2, -0.2, -0.2, 0.2, 0.0);
            low.squat = 0.6;
            still
                .mix(high, ease(w / 0.6))
                .mix(low, hit)
                .mix(still, back)
        }
        Act::Sweep => {
            let mut wide = still;
            wide.nod = -0.12;
            wide.lift = 0.1;
            wide.arms = [arm(1.05, -0.95, -0.45, 0.1, 0.3); 2];
            wide.squat = 0.0;
            let mut shut = still;
            shut.nod = 0.22;
            shut.lift = -0.15;
            shut.arms = [arm(1.5, 0.75, -0.3, 0.45, 0.0); 2];
            shut.squat = 0.5;
            still
                .mix(wide, ease(w / 0.7))
                .mix(shut, ease(hit))
                .mix(still, back)
        }
        Act::Rush { .. } => {
            let mut low = still;
            low.nod = -0.14;
            low.lift = -0.1 + shiver(0.03);
            low.squat = 1.0;
            low.arms = [arm(0.5, 0.25, -0.5, 0.6, 0.0); 2];
            let mut on = still;
            on.nod = 0.2;
            on.lift = 0.12;
            on.squat = 0.2;
            on.arms = [arm(1.45, 0.05, -0.35, 0.0, 0.4); 2];
            let mut spent = still;
            spent.nod = 0.16;
            spent.squat = 0.9 + 0.1 * sin(9.0 * b.t);
            spent.arms = [arm(1.3, -0.3, -0.7, 0.3, 0.0); 2];
            let s = still.mix(low, ease(w / 0.5));
            let s = if b.t > warn {
                s.mix(on, ease(hit / 0.2))
            } else {
                s
            };
            s.mix(spent, ease((b.t - warn - blow) / 0.2))
                .mix(still, back)
        }
        Act::Stomp => {
            let mut low = still;
            low.squat = 1.0;
            low.lift = -0.3;
            low.arms = [arm(0.9, -0.2, -0.6, 0.3, 0.0); 2];
            let mut up = still;
            up.squat = -0.6;
            up.nod = -0.16;
            up.arms = [arm(-0.3, -0.2, 0.35, -0.2, 0.4); 2];
            let mut down = low;
            down.lift = -0.45;
            down.nod = 0.1;
            let s = still.mix(low, ease(w / 0.5));
            // The leap is the last of the warning; the wave starts where it
            // lands.
            let v = ((w - 0.55) / 0.45).clamp(0.0, 1.0);
            let mut s = if v > 0.0 { s.mix(up, ease(v / 0.3)) } else { s };
            s.lift += 6.4 * v * (1.0 - v);
            let landed = (b.t - warn).max(0.0);
            if b.t >= warn {
                s = s.mix(down, 1.0).mix(still, ease(landed / 0.7 - 0.3));
            }
            s
        }
        Act::Roar => {
            let mut s = still;
            s.nod = -0.38 + shiver(0.03);
            s.lift = 0.25;
            s.roll = shiver(0.02);
            s.squat = -0.4;
            s.arms = [arm(-0.5, -0.5, 0.3, -0.3, 0.45); 2];
            still.mix(s, ease(w)).mix(still, ease((b.t - 1.4) / 0.4))
        }
        Act::Stunned(long) => {
            let mut s = still;
            s.nod = 0.2 + 0.05 * sin(3.0 * b.t);
            s.lift = -0.35;
            s.roll = 0.1 * sin(2.4 * b.t);
            s.squat = 1.0;
            s.arms = [arm(1.55, -0.35, -0.9, 0.2, 0.1); 2];
            s.mix(still, ease((b.t - long + 0.5) / 0.5))
        }
        Act::Dead => {
            // It rears up and falls on its back, its legs curled over it.
            let mut rear = still;
            rear.nod = -0.6;
            rear.lift = 0.6;
            rear.squat = -0.5;
            rear.arms = [arm(-0.6, -0.6, 0.2, -0.4, 0.4); 2];
            let mut over = still;
            over.nod = -PI + 0.12;
            over.lift = -0.85;
            over.squat = 0.0;
            over.curl = 1.0 + 0.12 * sin(8.0 * b.t) * (1.0 - b.t / 6.0).max(0.0);
            over.arms = [arm(-0.2, 0.5, -0.4, 0.5, 0.1); 2];
            let u = (b.t - 0.75) / 0.75;
            let mut s = still.mix(rear, ease(b.t / 0.6)).mix(over, ease(u));
            let v = u.clamp(0.0, 1.0);
            s.lift += 3.2 * v * (1.0 - v);
            s
        }
    }
}

/// The three figures.
pub(crate) struct Figures {
    hero: Figure,
    crab: Figure,
    whale: Figure,
    /// Where the blade was, its hilt and its tip, the latest last.
    blade: Vec<(f32, V3, V3)>,
}

/// The crab's joints' names: the arms', and the legs' from the front back.
const ARMS: [[&str; 3]; 2] = [["ArmP", "ForeP", "KloP"], ["ArmN", "ForeN", "KloN"]];
const LEGS: [[[&str; 2]; 4]; 2] = [
    [
        ["BenP1a", "BenP1b"],
        ["BenP2a", "BenP2b"],
        ["BenP3a", "BenP3b"],
        ["BenP4a", "BenP4b"],
    ],
    [
        ["BenN1a", "BenN1b"],
        ["BenN2a", "BenN2b"],
        ["BenN3a", "BenN3b"],
        ["BenN4a", "BenN4b"],
    ],
];

impl Figures {
    /// Reads figure `k`; true when all three are read. Each in a frame of
    /// its own (SPEC-5.3.3).
    pub(crate) fn read(k: u32) -> Result<Figure, VyError> {
        match k {
            0 => Figure::new(KAMPE, KAMPE_BILD),
            1 => Figure::new(KRABBA, KRABBA_BILD),
            _ => Figure::new(VAL, VAL_BILD),
        }
    }

    pub(crate) fn new(mut all: Vec<Figure>) -> Result<Self, VyError> {
        let (Some(whale), Some(crab), Some(hero)) = (all.pop(), all.pop(), all.pop()) else {
            return Err(VyError::Arg);
        };
        Ok(Figures {
            hero,
            crab,
            whale,
            blade: Vec::new(),
        })
    }

    /// Uploads the next part of a figure; false when all are whole.
    pub(crate) fn upload_step(&mut self) -> Result<bool, VyError> {
        for fig in [&mut self.hero, &mut self.crab, &mut self.whale] {
            if !fig.ready() {
                fig.asset.upload_next(&mut fig.ids)?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// A new fight: no figure keeps the pose it had.
    pub(crate) fn afresh(&mut self) {
        self.hero.pose = None;
        self.crab.pose = None;
        self.whale.pose = None;
        self.blade.clear();
    }

    /// Poses all three as the fight has them, `dt` seconds after the last.
    pub(crate) fn pose(&mut self, fight: &Fight, dt: f32) -> Result<(), VyError> {
        let toward = |rate: f32| 1.0 - libm::expf(-rate * dt.max(0.001));
        self.pose_hero(fight, toward(24.0))?;
        // Its blows land hard; the rest is heavy.
        let (warn, blow, _) = beats(fight.boss.act, fight.boss.angry);
        let hard = blow > 0.0 && (warn - 0.05..warn + blow + 0.1).contains(&fight.boss.t);
        self.pose_crab(fight, toward(if hard { 45.0 } else { 13.0 }));
        if fight.whale.is_some() {
            self.pose_whale(fight);
        }
        Ok(())
    }

    fn pose_hero(&mut self, fight: &Fight, w: f32) -> Result<(), VyError> {
        let h = &fight.hero;
        // Each act's clip, the moment in it, and the moment it stands on
        // its mark.
        let through = |t: f32, bite: f32, long: f32, c: [f32; 3]| {
            if t < bite {
                mix(c[0], c[1], t / bite)
            } else {
                mix(c[1], c[2], ((t - bite) / (long - bite)).min(1.0))
            }
        };
        let (clip, t, mark) = match h.doing {
            Doing::Stand => ("Vakt", fight.time % 1.7, 0.0),
            Doing::Run => ("Spring", h.t % 0.733, 0.0),
            Doing::Roll(_) => {
                let u = (h.t / sim::ROLL).min(1.0);
                ("Rulla", mix(0.5, 1.72, u), 0.0)
            }
            Doing::Strike(0, _) => {
                let (long, bite, _) = sim::STRIKES[0];
                ("Hugg", through(h.t, bite, long, [0.24, 0.56, 1.1]), 0.0)
            }
            Doing::Strike(_, _) => {
                let (long, bite, _) = sim::STRIKES[1];
                ("Hugg2", through(h.t, bite, long, [0.5, 0.87, 1.4]), 0.0)
            }
            Doing::Hurt => ("Traff", 0.15 + 1.2 * h.t, 0.0),
            Doing::Fallen => ("Faller", h.t.min(2.95), 0.0),
        };
        let fig = &mut self.hero;
        let clip = fig.asset.clip(clip).ok_or(VyError::Arg)?;
        let mut pose = fig.asset.rest();
        fig.asset.sample(clip, t, &mut pose);
        // Where he is is the fight's to say: his hips' way over the floor
        // in the clip is counted from its mark.
        let hips = fig.asset.node("Hips").ok_or(VyError::Arg)?;
        let mut first = fig.asset.rest();
        fig.asset.sample(clip, mark, &mut first);
        for k in [0, 2] {
            pose.local[hips].t[k] -= first.local[hips].t[k];
        }
        fig.go(pose, w, place([h.at[0], 0.0, h.at[1]], h.yaw));
        // The blade's way, for its arc.
        let blade = (
            fight.time,
            fig.point("svärd", HILT),
            fig.point("svärd", TIP),
        );
        if self.blade.last().is_none_or(|b| b.0 < blade.0) {
            self.blade.push(blade);
        }
        self.blade.retain(|b| fight.time - b.0 < 0.2);
        Ok(())
    }

    fn pose_crab(&mut self, fight: &Fight, w: f32) {
        let b = &fight.boss;
        let s = stance(fight);
        let fig = &mut self.crab;
        let mut pose = fig.asset.rest();
        let mut set = |name: &str, r: [f32; 4], up: f32| {
            if let Some(n) = fig.asset.node(name) {
                pose.local[n].r = r;
                pose.local[n].t[1] += up;
            }
        };
        set(
            "Kropp",
            turned(s.nod, s.yaw, s.roll),
            s.lift - 0.32 * s.squat,
        );
        for (k, side) in [(0usize, 1.0f32), (1, -1.0)] {
            let a = s.arms[k];
            let names = ARMS[k];
            set(names[0], turned(a.down, -side * a.inward, side * a.up), 0.0);
            set(names[1], turned(a.fore, 0.0, 0.0), 0.0);
            set(names[2], turned(0.4 * a.claw, 0.0, side * a.claw), 0.0);
            for (i, leg) in LEGS[k].iter().enumerate() {
                // Four of the eight feet down at a time.
                let phase = 3.1 * b.walked + PI * ((i + k) % 2) as f32;
                let walks = if b.pace > 0.0 { 1.0 } else { 0.0 };
                let swing = 0.32 * cos(phase) * walks;
                let raise = 0.35 * sin(phase).max(0.0) * walks;
                let up = raise + 0.3 * s.squat + 0.9 * s.curl;
                let knee = -0.3 * s.squat - 0.4 * raise - 1.1 * s.curl;
                set(leg[0], turned(0.0, -side * swing, side * up), 0.0);
                set(leg[1], turned(0.0, 0.0, side * knee), 0.0);
            }
        }
        let shake = if matches!(b.act, Act::Stunned(_)) {
            0.0
        } else {
            0.02 * sin(47.0 * fight.time) * hit_lately(fight)
        };
        fig.go(pose, w, place([b.at[0] + shake, 0.0, b.at[1]], b.yaw));
    }

    fn pose_whale(&mut self, fight: &Fight) {
        let Some(t) = fight.whale else {
            return;
        };
        let (at, way) = whale_way(fight, t);
        let fig = &mut self.whale;
        let mut pose = fig.asset.rest();
        let a = 4.6 * t;
        for (name, x, z) in [
            ("Rygg1", 0.12 * sin(a), 0.0),
            ("Rygg2", 0.2 * sin(a - 0.7), 0.0),
            ("Stjart", 0.3 * sin(a - 1.4), 0.0),
            ("Fena", 0.36 * sin(a - 2.0), 0.0),
            ("FenaV", 0.0, 0.4 * sin(0.7 * a)),
            ("FenaH", 0.0, -0.4 * sin(0.7 * a)),
        ] {
            if let Some(n) = fig.asset.node(name) {
                pose.local[n].r = turned(x, 0.0, z);
            }
        }
        let side = unit(cross([0.0, 1.0, 0.0], way));
        fig.go(pose, 1.0, columns(side, cross(way, side), way, at));
    }

    pub(crate) fn meshes(&self, f: &mut Frame) -> Result<(), VyError> {
        self.hero.meshes(f)
    }

    /// The bent figures: laid after the look and before the glass
    /// (SPEC-L.2.3).
    pub(crate) fn bends(&self, f: &mut Frame, fight: &Fight) -> Result<(), VyError> {
        self.hero.bends(f, 1.0)?;
        // It flares for a moment when it is cut.
        self.crab.bends(f, 1.0 + 0.9 * hit_lately(fight))?;
        if fight.whale.is_some() {
            self.whale.bends(f, 1.35)?;
        }
        Ok(())
    }

    /// The whale's mouth, where its water comes from.
    pub(crate) fn mouth(&self) -> V3 {
        apply(&self.whale.at, [0.0, 0.0, 3.1])
    }

    /// The top of the crab's hat.
    pub(crate) fn crown(&self) -> V3 {
        self.crab.point("Kropp", [0.0, 1.65, 0.0])
    }

    /// The blade's arc while he strikes: bands side by side along the
    /// blade, from its middle to its tip, through where it was at each of
    /// the last frames, smoothed between them.
    pub(crate) fn arcs(&self, fight: &Fight) -> Vec<Vec<TrailPoint>> {
        let mut out = Vec::new();
        if !matches!(fight.hero.doing, Doing::Strike(..)) {
            return out;
        }
        let since = fight.time - fight.hero.t;
        let was: Vec<_> = self.blade.iter().filter(|b| b.0 >= since).collect();
        if was.len() < 3 {
            return out;
        }
        for (along, width, much) in [
            (1.02f32, 0.05f32, 255.0f32),
            (0.92, 0.2, 130.0),
            (0.76, 0.22, 74.0),
            (0.6, 0.22, 42.0),
            (0.44, 0.22, 20.0),
        ] {
            let at = |i: usize| lerp(was[i].1, was[i].2, along);
            let mut band = Vec::with_capacity(4 * was.len());
            for i in 0..was.len() - 1 {
                // Through each place, with the way there from its
                // neighbours'.
                let (p0, p1) = (at(i.saturating_sub(1)), at(i));
                let (p2, p3) = (at(i + 1), at((i + 2).min(was.len() - 1)));
                for j in 0..4 {
                    let u = j as f32 / 4.0;
                    let (u2, u3) = (u * u, u * u * u);
                    let p = core::array::from_fn(|k| {
                        0.5 * (2.0 * p1[k]
                            + (p2[k] - p0[k]) * u
                            + (2.0 * p0[k] - 5.0 * p1[k] + 4.0 * p2[k] - p3[k]) * u2
                            + (3.0 * p1[k] - p0[k] - 3.0 * p2[k] + p3[k]) * u3)
                    });
                    let when = mix(was[i].0, was[i + 1].0, u);
                    let new = (1.0 - (fight.time - when) / 0.17).clamp(0.0, 1.0);
                    band.push(TrailPoint {
                        at: p,
                        width,
                        rgba: [225, 245, 255, (much * new * new) as u8],
                    });
                }
            }
            out.push(band);
        }
        out
    }
}

/// 1 when the crab has just been cut, down to 0 in an eighth of a second.
fn hit_lately(fight: &Fight) -> f32 {
    fight
        .happened
        .iter()
        .filter(|h| matches!(h.what, sim::What::Cut | sim::What::Water))
        .map(|h| 1.0 - (fight.time - h.when) / 0.13)
        .fold(0.0, f32::max)
}

/// Where the whale is and which way it swims, `t` seconds into its visit:
/// in from behind him over his shoulder, still for a breath while its water
/// strikes, and away over the crab.
pub(crate) fn whale_way(fight: &Fight, t: f32) -> (V3, V3) {
    let [from, to] = fight.whale_over;
    let d = sim::sub(to, from);
    let k = 1.0 / sim::len(d).max(0.01);
    let (a, r) = ([d[0] * k, d[1] * k], [d[1] * k, -d[0] * k]);
    let p = |ahead: f32, right: f32, y: f32| -> V3 {
        [
            from[0] + ahead * a[0] + right * r[0],
            y,
            from[1] + ahead * a[1] + right * r[1],
        ]
    };
    let way: [(f32, V3); 5] = [
        (0.0, p(-15.0, 8.5, 8.5)),
        (0.9, p(-4.5, 4.6, 4.6)),
        (1.6, p(-0.6, 3.5, 3.5)),
        (2.4, p(0.6, 3.1, 3.7)),
        (sim::WHALE, p(17.0, -3.0, 12.5)),
    ];
    // Through the points, with the way at each from its neighbours'.
    let at = |t: f32| -> V3 {
        let i = way
            .windows(2)
            .position(|w| t < w[1].0)
            .unwrap_or(way.len() - 2);
        let slope = |i: usize| -> V3 {
            let (lo, hi) = (i.saturating_sub(1), (i + 1).min(way.len() - 1));
            scale(sub(way[hi].1, way[lo].1), 1.0 / (way[hi].0 - way[lo].0))
        };
        let long = way[i + 1].0 - way[i].0;
        let u = ((t - way[i].0) / long).clamp(0.0, 1.0);
        let (u2, u3) = (u * u, u * u * u);
        let mut out = [0.0; 3];
        let (m0, m1) = (slope(i), slope(i + 1));
        for (j, o) in out.iter_mut().enumerate() {
            *o = (2.0 * u3 - 3.0 * u2 + 1.0) * way[i].1[j]
                + (u3 - 2.0 * u2 + u) * long * m0[j]
                + (3.0 * u2 - 2.0 * u3) * way[i + 1].1[j]
                + (u3 - u2) * long * m1[j];
        }
        out
    };
    let here = at(t);
    let swims = unit(sub(at(t + 0.05), at(t - 0.05)));
    // It looks at the crab while it strikes.
    let look = unit(sub([to[0], 1.6, to[1]], here));
    let k = ease((t - 0.7) / 0.6) * (1.0 - ease((t - 2.3) / 0.5));
    (here, unit(lerp(swims, look, k)))
}
