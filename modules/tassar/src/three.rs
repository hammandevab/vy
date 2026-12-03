//! The world in the 3D layer (SPEC appendix D): the models are built and
//! uploaded a few a frame, then each frame is a `SCENE` and a `MESH` for
//! every thing where it is now. One eye holds both dogs: it looks at the
//! middle of them and backs away as they part.

use crate::course::{Course, Drive, Kind, MobKind, Skin, Sky, Who};
use crate::math::{add, mul, shift, sin, sized, sqrt, turn_x, turn_y, turn_z, IDENTITY, M34, V3};
use crate::models::{self, joint, Part, Rgb, PARTS, WIRES};
use crate::scenery;
use crate::world::{Dog, Mood, World, BOSS_BUTTON, BOSS_TALL, SPEED, SPOT};
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use vy_sdk::m3::{self, Mesh, ModelId};
use vy_sdk::prelude::*;

/// A frame that builds goes on to the next model until it has built
/// this many corners, and no model has more than [`MODEL_MOST`]: a frame
/// builds under 4 500. A corner costs about 1 300 fuel to work out and
/// upload (SPEC-D.4.5) in the module as it is built, for size; the
/// dearest frame that builds was measured at 5.6 million of a frame's 8
/// (SPEC-5.3.3).
pub const CORNERS_A_FRAME: usize = 2_000;
/// The most corners a model has (`no_model_is_more_than_a_frame_builds`).
pub const MODEL_MOST: usize = 2_500;

/// The eye looks down by this much: 8, 15, 17 is a right triangle.
const TILT: (f32, f32) = (8.0 / 17.0, 15.0 / 17.0);
/// How far from what it looks at the eye is with the two side by side,
/// and how much farther for each unit they are apart.
const EYE_NEAR: f32 = 13.5;
const EYE_SPREAD: f32 = 0.55;
/// What it looks at: this far above and beyond the middle of the two.
const LOOK_UP: f32 = 1.0;
const LOOK_AHEAD: f32 = 1.6;
const NEAR: f32 = 0.3;
const FAR: f32 = 900.0;

struct Light {
    sun_dir: V3,
    sun: V3,
    sky: V3,
    ground: V3,
    haze: V3,
    /// Where the haze begins, where it is full, and how much it is then.
    fog: (f32, f32, f32),
}

const fn light(sky: Sky) -> Light {
    match sky {
        Sky::Day => Light {
            sun_dir: [-0.45, 1.0, -0.55],
            sun: [0.74, 0.70, 0.62],
            sky: [0.52, 0.56, 0.62],
            ground: [0.40, 0.44, 0.54],
            haze: [0.80, 0.91, 0.97],
            fog: (30.0, 150.0, 0.6),
        },
        // The sun low and to the left, warm.
        Sky::Evening => Light {
            sun_dir: [-0.85, 0.5, -0.35],
            sun: [0.90, 0.62, 0.42],
            sky: [0.52, 0.44, 0.60],
            ground: [0.46, 0.36, 0.40],
            haze: [0.98, 0.74, 0.62],
            fog: (24.0, 130.0, 0.75),
        },
        // Lamps in the ceiling: warm, and soft from every side.
        Sky::Indoor => Light {
            sun_dir: [0.3, 1.0, -0.35],
            sun: [0.54, 0.50, 0.44],
            sky: [0.54, 0.52, 0.50],
            ground: [0.40, 0.36, 0.33],
            haze: [0.20, 0.16, 0.17],
            fog: (40.0, 140.0, 0.5),
        },
        // A moon high up, and the town's own light from below.
        Sky::Night => Light {
            sun_dir: [-0.3, 1.0, 0.35],
            sun: [0.46, 0.50, 0.70],
            sky: [0.36, 0.40, 0.62],
            ground: [0.24, 0.22, 0.40],
            haze: [0.11, 0.13, 0.30],
            fog: (30.0, 110.0, 0.85),
        },
        // A white sun, and much light from the snow below.
        Sky::Snow => Light {
            sun_dir: [-0.5, 0.9, -0.45],
            sun: [0.52, 0.51, 0.48],
            sky: [0.50, 0.55, 0.64],
            ground: [0.44, 0.48, 0.58],
            haze: [0.86, 0.91, 0.97],
            fog: (30.0, 140.0, 0.8),
        },
        // The sun nearly down behind the trees: long light from the
        // right, green in the shade.
        Sky::Dusk => Light {
            sun_dir: [0.8, 0.45, -0.4],
            sun: [0.84, 0.60, 0.36],
            sky: [0.40, 0.50, 0.48],
            ground: [0.30, 0.38, 0.34],
            haze: [0.56, 0.66, 0.56],
            fog: (22.0, 90.0, 0.85),
        },
        // Lamps on the props of a mine, and dark beyond them.
        Sky::Cave => Light {
            sun_dir: [0.2, 1.0, -0.3],
            sun: [0.56, 0.46, 0.34],
            sky: [0.44, 0.40, 0.42],
            ground: [0.34, 0.28, 0.28],
            haze: [0.09, 0.07, 0.09],
            fog: (18.0, 70.0, 0.9),
        },
    }
}

/// A model the page has: the same for every course, or one course's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Under,
    PlateFrame,
    PlateCap,
    Bone,
    Mat,
    GoalMat,
    Pole,
    Pennant,
    Kennel,
    Lamp,
    Dog(u8, Part),
    /// One who walks about, by its kind; its face; the hat of a dog's
    /// own.
    Critter(u8),
    CritterFace(u8),
    Hat,
    Boss,
    BossButton,
    Block(u16),
    Mover(u16),
    Zone(u16),
    Prop(u16),
    /// What gives light in the course.
    Glow,
}

impl Key {
    /// It is one course's, and goes when another is entered.
    fn of_course(self) -> bool {
        matches!(
            self,
            Key::Block(_)
                | Key::Mover(_)
                | Key::Zone(_)
                | Key::Prop(_)
                | Key::Glow
                | Key::Critter(_)
                | Key::CritterFace(_)
                | Key::Hat
                | Key::Boss
                | Key::BossButton
        )
    }
}

const MOB_KINDS: [MobKind; 3] = [MobKind::Walker, MobKind::Chaser, MobKind::Tall];

fn tint(c: Rgb) -> V3 {
    c.map(|v| f32::from(v) / 255.0)
}

/// The eye as `SCENE` has it (SPEC-D.6.1).
pub struct Eye {
    pub at: V3,
    pub focal: f32,
    pub centre: [f32; 2],
}

impl Eye {
    /// World to eye: tilted down about x, not turned.
    fn view(&self) -> M34 {
        let (s, c) = TILT;
        let r = [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]];
        let e = self.at;
        let t: V3 = core::array::from_fn(|i| -(r[i][0] * e[0] + r[i][1] * e[1] + r[i][2] * e[2]));
        [
            r[0][0], r[0][1], r[0][2], t[0], r[1][0], r[1][1], r[1][2], t[1], r[2][0], r[2][1],
            r[2][2], t[2],
        ]
    }

    /// Where in the window the point `p` of the world is seen, if it is
    /// in front of the eye (SPEC-D.7.1).
    pub fn project(&self, p: V3) -> Option<(f32, f32)> {
        let e = crate::math::place(&self.view(), p);
        (e[2] > NEAR).then(|| {
            (
                self.centre[0] + self.focal * e[0] / e[2],
                self.centre[1] - self.focal * e[1] / e[2],
            )
        })
    }
}

pub struct Three {
    models: BTreeMap<Key, (ModelId, u32)>,
    /// What is still to build, the last first.
    queue: Vec<Key>,
    /// The course the models are of; 0 before the first.
    course: u8,
    /// What the eye looks at, how far apart it takes the two to be, and
    /// the ground each dog last stood on.
    look: V3,
    spread: f32,
    ground: [f32; 2],
    /// How far down in the window the eye has let the two sink, 0 to 1:
    /// all the way while a card is up over them.
    low: f32,
    /// Triangles in the last frame.
    pub triangles: u32,
}

impl Three {
    pub fn new() -> Three {
        Three {
            models: BTreeMap::new(),
            queue: Vec::new(),
            course: 0,
            look: [0.0; 3],
            spread: 0.0,
            ground: [0.0; 2],
            low: 1.0,
            triangles: 0,
        }
    }

    /// Every model `course` needs, in the order they are built.
    pub fn keys(course: &Course) -> Vec<Key> {
        let mut keys = alloc::vec![
            Key::Under,
            Key::PlateFrame,
            Key::PlateCap,
            Key::Bone,
            Key::Mat,
            Key::GoalMat,
            Key::Pole,
            Key::Pennant,
            Key::Kennel,
            Key::Lamp,
        ];
        for who in 0..2 {
            for part in PARTS {
                keys.push(Key::Dog(who, part));
            }
        }
        // Who walks about here, and the boss: only where there are any,
        // so a course without them builds what it always built.
        for kind in MOB_KINDS {
            if course.mobs.iter().any(|m| m.kind == kind) {
                keys.push(Key::Critter(kind as u8));
                keys.push(Key::CritterFace(kind as u8));
            }
        }
        if course.mobs.iter().any(|m| m.only.is_some()) {
            keys.push(Key::Hat);
        }
        if course.boss.is_some() {
            keys.push(Key::Boss);
            keys.push(Key::BossButton);
        }
        keys.extend((0..course.blocks.len()).map(|i| Key::Block(i as u16)));
        keys.extend((0..course.movers.len()).map(|i| Key::Mover(i as u16)));
        keys.extend((0..course.zones.len()).map(|i| Key::Zone(i as u16)));
        keys.extend((0..course.props.len()).map(|i| Key::Prop(i as u16)));
        keys.push(Key::Glow);
        keys
    }

    /// Enters `course`: the last one's models go, and its own are lined
    /// up, with the dogs and the rest the first time.
    fn enter(&mut self, course: &Course) -> Result<(), VyError> {
        let gone: Vec<Key> = self
            .models
            .keys()
            .copied()
            .filter(|k| k.of_course())
            .collect();
        for key in gone {
            if let Some((id, _)) = self.models.remove(&key) {
                m3::drop_model(id)?;
            }
        }
        self.course = course.number;
        let mut queue = Self::keys(course);
        queue.retain(|k| !self.models.contains_key(k));
        queue.reverse();
        self.queue = queue;
        Ok(())
    }

    /// Builds what a frame may of what `course` needs. True when
    /// everything is built.
    pub fn build(&mut self, course: &Course) -> Result<bool, VyError> {
        if self.course != course.number {
            self.enter(course)?;
        }
        let mut corners = 0;
        while corners < CORNERS_A_FRAME {
            let Some(key) = self.queue.pop() else {
                break;
            };
            let model = make(key, course);
            // What a course has none of is no model: a window is light
            // only, and not every place has lamps.
            if model.vertices() == 0 {
                continue;
            }
            debug_assert!(model.vertices() <= MODEL_MOST, "{key:?}");
            corners += model.vertices();
            let id = m3::upload(&model.to_bytes())?;
            self.models.insert(key, (id, model.triangles() as u32));
        }
        Ok(self.queue.is_empty())
    }

    /// The eye follows the two: `dt_ms` of a frame has passed, or the
    /// course has just been entered (`at_once`). With a card up (`card`)
    /// it lets them sink in the window, to under the card.
    pub fn follow(&mut self, world: &World, dt_ms: i32, at_once: bool, card: bool) {
        let low = if card { 1.0 } else { 0.0 };
        if at_once {
            self.low = low;
        } else {
            self.low = crate::math::approach(self.low, low, dt_ms.clamp(0, 100) as f32 / 350.0);
        }
        for (i, d) in world.dogs.iter().enumerate() {
            // The eye goes with the ground under a dog, not with its
            // jumps or its falls.
            if d.grounded() || at_once {
                self.ground[i] = d.pos[1];
            }
        }
        let (a, b) = (world.dogs[0].pos, world.dogs[1].pos);
        let to = [
            0.5 * (a[0] + b[0]),
            0.5 * (self.ground[0] + self.ground[1]),
            0.5 * (a[2] + b[2]),
        ];
        // What parts them sideways counts for more: the window is wider
        // than it is deep, but the eye sees less of the width far away.
        let spread = ((a[0] - b[0]).abs() * 0.45).max((a[2] - b[2]).abs());
        if at_once {
            self.look = to;
            self.spread = spread;
            return;
        }
        let ease = |rate: f32| 1.0 - libm::expf(-rate * dt_ms.clamp(0, 100) as f32 / 1000.0);
        for (k, to) in to.into_iter().enumerate() {
            self.look[k] += (to - self.look[k]) * ease(if k == 1 { 3.0 } else { 7.0 });
        }
        self.spread += (spread - self.spread) * ease(3.5);
    }

    /// The eye in a window of `w` x `h`.
    pub fn eye(&self, w: f32, h: f32) -> Eye {
        let away = EYE_NEAR + EYE_SPREAD * self.spread;
        Eye {
            at: [
                self.look[0],
                self.look[1] + LOOK_UP + away * TILT.0,
                self.look[2] + LOOK_AHEAD - away * TILT.1,
            ],
            focal: 1.07 * h.min(w * 0.85),
            centre: [w / 2.0, h * (0.52 + 0.27 * self.low)],
        }
    }

    fn mesh(&mut self, f: &mut Frame, key: Key, mesh: &Mesh) -> Result<(), VyError> {
        if let Some(&(id, triangles)) = self.models.get(&key) {
            f.mesh(id, mesh)?;
            self.triangles += triangles;
        }
        Ok(())
    }

    /// The frame's 3D layer: the scene, and everything where it is.
    pub fn draw(&mut self, f: &mut Frame, world: &World, w: f32, h: f32) -> Result<(), VyError> {
        let course = world.course.clone();
        let eye = self.eye(w, h);
        let light = light(course.sky);
        let away = EYE_NEAR + EYE_SPREAD * self.spread;
        self.triangles = 0;
        f.scene(&m3::Scene {
            view: eye.view(),
            focal: eye.focal,
            centre: eye.centre,
            near: NEAR,
            far: FAR,
            sun_dir: light.sun_dir,
            sun: light.sun,
            sky: light.sky,
            ground: light.ground,
            fog: light.haze,
            fog_start: light.fog.0,
            fog_full: light.fog.1,
            fog_most: light.fog.2,
            shadow_centre: [self.look[0], self.look[1], self.look[2] + 3.0],
            shadow_radius: 13.0 + 0.9 * away,
            shadow_reach: 70.0,
            clear: light.haze,
        })?;
        let clock = world.clock_ms as f32;
        let solid = |m: M34| Mesh::new(m);
        let glow = |m: M34, c: V3| Mesh {
            tint: c,
            unlit: true,
            casts: false,
            receives: false,
            ..Mesh::new(m)
        };

        // What lies under it all: the pond, the sea, the street.
        let under = Mesh {
            tint: tint(course.under.colour),
            gloss: course.under.gloss,
            casts: false,
            ..Mesh::new(mul(
                &shift([eye.at[0], course.under.y, eye.at[2] + 300.0]),
                &sized([700.0, 1.0, 700.0]),
            ))
        };
        self.mesh(f, Key::Under, &under)?;

        // What stands still. At night a floor of light is its own
        // light.
        for i in 0..course.blocks.len() {
            let mut mesh = solid(IDENTITY);
            // The floor and the walls of a room cast no shadow: the
            // light there comes from the ceiling. Nor does the hedge
            // round a garden or what goes far down, a house in a town
            // or a mountainside: their long walls would cost the shadow
            // map more than all the rest (SPEC-D.4.1), for shadows
            // nobody sees.
            let block = &course.blocks[i];
            if matches!(
                block.skin,
                Skin::Parquet | Skin::Plaster | Skin::Hedge | Skin::Rock
            ) || block.at.max[1] - block.at.min[1] > 8.0
            {
                mesh.casts = false;
            }
            if block.skin == Skin::Ice {
                mesh.gloss = 0.5;
            }
            if matches!(course.blocks[i].skin, Skin::Only(_)) {
                mesh.gloss = 0.35;
                if course.sky == Sky::Night {
                    mesh.unlit = true;
                    mesh.casts = false;
                }
            }
            self.mesh(f, Key::Block(i as u16), &mesh)?;
        }
        for (i, zone) in course.zones.iter().enumerate() {
            let mut mesh = solid(IDENTITY);
            match zone.harm {
                crate::course::Harm::Water => {
                    mesh.gloss = course.under.gloss.max(0.5);
                    mesh.casts = false;
                }
                // A stove that is on is its own light.
                crate::course::Harm::Heat | crate::course::Harm::Lava => {
                    mesh.unlit = true;
                    mesh.casts = false;
                }
                crate::course::Harm::Thorns => {}
            }
            self.mesh(f, Key::Zone(i as u16), &mesh)?;
        }
        for i in 0..course.props.len() {
            self.mesh(f, Key::Prop(i as u16), &solid(IDENTITY))?;
        }
        self.mesh(f, Key::Glow, &glow(IDENTITY, [1.0; 3]))?;

        // What moves, and the lamps of the robots: red while they run.
        for (i, (m, s)) in course.movers.iter().zip(&world.movers).enumerate() {
            self.mesh(f, Key::Mover(i as u16), &solid(shift(s.pos)))?;
            if m.kind == Kind::Robot {
                let at = add(s.pos, [0.5 * m.size[0], 0.5, 0.5 * m.size[2]]);
                let c = if s.live {
                    let blink = 0.75 + 0.25 * sin(clock * 0.012);
                    [1.0 * blink, 0.16, 0.14]
                } else {
                    [0.3, 0.95, 0.4]
                };
                self.mesh(f, Key::Lamp, &glow(shift(at), c))?;
            }
        }

        // A lamp at each end of a belt: red while it runs.
        for belt in &course.belts {
            let at = &course.blocks[usize::from(belt.block)].at;
            let c = if world.belt(belt.block).is_some() {
                let blink = 0.75 + 0.25 * sin(clock * 0.012);
                [1.0 * blink, 0.16, 0.14]
            } else {
                [0.3, 0.95, 0.4]
            };
            for (x, z) in [(at.min[0], at.min[2]), (at.max[0], at.max[2])] {
                self.mesh(f, Key::Lamp, &glow(shift([x, at.max[1] + 0.1, z]), c))?;
            }
        }

        // Those who walk about: they waddle, and one that is squashed
        // is flat for a moment.
        for (k, (m, c)) in course.mobs.iter().zip(&world.mobs).enumerate() {
            if m.wakes > world.hits() || (!c.alive && c.gone_ms > 260) {
                continue;
            }
            let phase = clock * 0.011 + k as f32 * 2.1;
            let (rock, flat) = if !c.alive {
                (0.0, 0.16)
            } else if m.speed > 0.0 {
                (0.09 * sin(phase), 1.0 + 0.04 * sin(phase * 2.0))
            } else {
                // Asleep: it breathes.
                (0.0, 1.0 + 0.05 * sin(clock * 0.0025 + k as f32))
            };
            let wide = if c.alive { 1.0 } else { 1.35 };
            let at = mul(
                &shift(c.pos),
                &mul(
                    &turn_y(c.face),
                    &mul(&turn_z(rock), &sized([wide, flat, wide])),
                ),
            );
            let body = Mesh {
                tint: tint(course.critter[m.kind as usize % 3]),
                ..Mesh::new(at)
            };
            self.mesh(f, Key::Critter(m.kind as u8), &body)?;
            self.mesh(f, Key::CritterFace(m.kind as u8), &Mesh::new(at))?;
            if let Some(who) = m.only {
                let top = crate::world::mob_size(m.kind).1 - 0.04;
                let hat = Mesh {
                    tint: tint(models::colour(who)),
                    ..Mesh::new(mul(&at, &shift([0.0, top, -0.02])))
                };
                self.mesh(f, Key::Hat, &hat)?;
            }
        }

        // The boss: its lamps say what it is doing, and its button whose
        // it is.
        if let Some(b) = world.boss {
            let wobble = match b.mood {
                Mood::Aim => 0.03 * sin(clock * 0.09),
                Mood::Stunned => 0.07 * sin(clock * 0.012),
                Mood::Hit => 0.16 * sin(clock * 0.05),
                Mood::Done => 0.14,
                _ => 0.0,
            };
            let at = mul(&shift(b.pos), &mul(&turn_y(b.face), &turn_z(wobble)));
            let dim = if b.mood == Mood::Done { 0.5 } else { 1.0 };
            let body = Mesh {
                tint: [dim; 3],
                ..Mesh::new(at)
            };
            self.mesh(f, Key::Boss, &body)?;
            let blink = |rate: f32| 0.6 + 0.4 * sin(clock * rate);
            let lamp = match b.mood {
                Mood::Wait | Mood::Return => [0.85, 0.16, 0.14],
                Mood::Aim => {
                    let v = blink(0.03);
                    [1.0 * v, 0.85 * v, 0.2]
                }
                Mood::Charge => [1.0, 0.1, 0.08],
                Mood::Dazed => [1.0, 0.55, 0.15],
                Mood::Stunned => [0.3, 0.95, 0.4],
                Mood::Hit => [1.0, 1.0, 1.0],
                Mood::Done => [0.12, 0.12, 0.14],
            };
            for side in [-0.42f32, 0.42] {
                let eye = mul(
                    &at,
                    &mul(&shift([side, 1.84, 1.02]), &sized([2.2, 2.2, 1.6])),
                );
                self.mesh(f, Key::Lamp, &glow(eye, lamp))?;
            }
            // The button on its top: white is anyone's.
            let whose = BOSS_BUTTON[usize::from(b.hits).min(2)];
            let mut c = whose.map_or([1.0; 3], |who| tint(models::colour(who)));
            if b.mood == Mood::Stunned && sin(clock * 0.02) > 0.3 {
                c = c.map(|v| (v * 1.25).min(1.0));
            } else if b.mood != Mood::Stunned {
                c = c.map(|v| v * 0.55);
            }
            let button = mul(&at, &shift([0.0, BOSS_TALL - 0.12, 0.0]));
            self.mesh(f, Key::BossButton, &glow(button, c))?;
        }

        // The buttons: down under a dog, and blinking while their wire
        // runs out.
        for (p, plate) in course.plates.iter().enumerate() {
            self.mesh(f, Key::PlateFrame, &solid(shift(plate.at)))?;
            let channel = usize::from(plate.channel);
            let mut c = tint(WIRES[channel % WIRES.len()]);
            let running_out = world.lingering(channel);
            if running_out > 0.0 && sin(clock * (0.012 + 0.03 * (1.0 - running_out))) > 0.0 {
                c = c.map(|v| v * 0.45);
            }
            let down = if world.pressed[p] { -0.09 } else { 0.0 };
            // A button is its own light: its colour is its wire's in
            // any light, at sunset and at night too.
            let cap = Mesh {
                tint: c,
                unlit: true,
                casts: false,
                ..Mesh::new(shift(add(plate.at, [0.0, down, 0.0])))
            };
            self.mesh(f, Key::PlateCap, &cap)?;
        }

        // The bones that are left turn and bob.
        for (k, bone) in course.bones.iter().enumerate() {
            if world.bones[k] {
                continue;
            }
            let phase = clock * 0.003 + k as f32 * 1.7;
            let at = add(*bone, [0.0, 0.12 * sin(phase), 0.0]);
            let m = mul(&shift(at), &mul(&turn_y(phase * 0.8), &turn_z(0.5)));
            let mesh = Mesh {
                gloss: 0.4,
                ..Mesh::new(m)
            };
            self.mesh(f, Key::Bone, &mesh)?;
        }

        // The meeting places, the pennant up on the one that counts.
        for (k, spot) in course.spots.iter().enumerate().skip(1) {
            self.mesh(f, Key::Mat, &solid(shift(*spot)))?;
            let pole = add(*spot, [-SPOT * 0.8, 0.0, SPOT * 0.55]);
            self.mesh(f, Key::Pole, &solid(shift(pole)))?;
            let up = if k == world.spot {
                ((world.clock_ms - world.spot_ms) as f32 / 500.0).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let wave = 0.25 * sin(clock * 0.006 + k as f32);
            let m = mul(
                &shift(add(pole, [0.0, 0.5 + 1.3 * up, 0.0])),
                &turn_y(wave * up),
            );
            let c = if k == world.spot {
                [0.35, 0.9, 0.45]
            } else {
                [0.75, 0.76, 0.82]
            };
            let flag = Mesh {
                tint: c,
                casts: false,
                ..Mesh::new(m)
            };
            self.mesh(f, Key::Pennant, &flag)?;
        }
        self.mesh(f, Key::GoalMat, &solid(shift(course.goal)))?;
        self.mesh(
            f,
            Key::Kennel,
            &solid(shift(add(course.goal, [0.0, 0.0, 3.3]))),
        )?;

        for who in Who::BOTH {
            self.dog(f, world, who)?;
        }
        Ok(())
    }

    /// A dog in its parts: the legs and arms swing as it runs, it leans
    /// into the run, throws its arms up in a jump and wags its tail.
    fn dog(&mut self, f: &mut Frame, world: &World, who: Who) -> Result<(), VyError> {
        let d: &Dog = &world.dogs[who.index()];
        let friend = &world.dogs[1 - who.index()];
        let clock = world.clock_ms as f32 + 400.0 * who.index() as f32;
        let run = (d.speed / SPEED).min(1.0);
        let air = !d.grounded();
        let swing = sin(d.stride) * 0.95 * run;
        // A landing squashes it for a moment.
        let squash = if d.land_ms < 150 {
            1.0 - 0.16 * (1.0 - d.land_ms as f32 / 150.0)
        } else {
            1.0 + 0.012 * sin(clock * 0.004)
        };
        let wide = 1.0 / sqrt(squash);
        let bob = if air {
            0.0
        } else {
            0.05 * run * sin(d.stride * 2.0).abs()
        };
        let lean = if air {
            (-d.vel[1] * 0.012).clamp(-0.2, 0.25)
        } else {
            0.2 * run
        };
        let base = mul(
            &shift(add(d.pos, [0.0, bob, 0.0])),
            &mul(
                &turn_y(d.face),
                &mul(&turn_x(lean), &sized([wide, squash, wide])),
            ),
        );
        let key = |part| Key::Dog(who.index() as u8, part);
        self.mesh(f, key(Part::Torso), &Mesh::new(base))?;

        // The head stays level, and at rest looks at the other one.
        let mut look = 0.0;
        if run < 0.15 && !air {
            let to = crate::math::heading(friend.pos[0] - d.pos[0], friend.pos[2] - d.pos[2]);
            let mut turn = to - d.face;
            while turn > core::f32::consts::PI {
                turn -= core::f32::consts::TAU;
            }
            while turn < -core::f32::consts::PI {
                turn += core::f32::consts::TAU;
            }
            look = turn.clamp(-1.0, 1.0);
        }
        let head = mul(
            &base,
            &mul(
                &shift(joint(Part::Head)),
                &mul(
                    &turn_y(look),
                    &turn_x(-0.7 * lean + 0.04 * sin(clock * 0.004)),
                ),
            ),
        );
        self.mesh(f, key(Part::Head), &Mesh::new(head))?;

        for side in [-1.0f32, 1.0] {
            let at = |part: Part| {
                let j = joint(part);
                shift([side * j[0], j[1], j[2]])
            };
            // The legs: a stride on the ground, tucked on the way up,
            // running on air on the way down.
            let leg = if air {
                if d.vel[1] > 0.0 {
                    0.45 + side * 0.25
                } else {
                    side * 0.6 * sin(clock * 0.02)
                }
            } else {
                -side * swing
            };
            self.mesh(
                f,
                key(Part::Leg),
                &Mesh::new(mul(&base, &mul(&at(Part::Leg), &turn_x(leg)))),
            )?;
            // The arms: against the legs on the ground, up in the air.
            let (swing_arm, out) = if air {
                if d.vel[1] > 0.0 {
                    (0.0, 2.55)
                } else {
                    (0.0, 1.9 + 0.35 * sin(clock * 0.03 + side))
                }
            } else {
                (side * swing * 0.9, 0.14)
            };
            self.mesh(
                f,
                key(Part::Arm),
                &Mesh::new(mul(
                    &base,
                    &mul(
                        &at(Part::Arm),
                        &mul(&turn_x(swing_arm), &turn_z(side * out)),
                    ),
                )),
            )?;
        }
        // The tail wags, faster with the other one near.
        let (dx, dz) = (friend.pos[0] - d.pos[0], friend.pos[2] - d.pos[2]);
        let near = dx * dx + dz * dz < 9.0;
        let wag = sin(clock * if near { 0.022 } else { 0.009 }) * if near { 0.7 } else { 0.4 };
        let tail = mul(&base, &mul(&shift(joint(Part::Tail)), &turn_y(wag)));
        self.mesh(f, key(Part::Tail), &Mesh::new(tail))
    }
}

/// The model of `key` in `course`.
pub fn make(key: Key, course: &Course) -> m3::Model {
    let seed = u32::from(course.number) * 7_919;
    match key {
        Key::Under => models::under(),
        Key::PlateFrame => models::plate_frame(),
        Key::PlateCap => models::plate_cap(),
        Key::Bone => models::bone(),
        Key::Mat => models::mat(SPOT - 0.15, [0xF6, 0xEE, 0xDE]),
        Key::GoalMat => models::mat(crate::world::GOAL - 0.1, [0xF8, 0xCC, 0x4E]),
        Key::Pole => models::pole(),
        Key::Pennant => models::pennant(),
        Key::Kennel => models::kennel(),
        Key::Lamp => models::lamp(),
        Key::Dog(who, part) => models::dog(Who::BOTH[usize::from(who) % 2], part),
        Key::Critter(kind) => models::critter(MOB_KINDS[usize::from(kind) % 3]),
        Key::CritterFace(kind) => models::critter_face(MOB_KINDS[usize::from(kind) % 3]),
        Key::Hat => models::hat(),
        Key::Boss => models::boss(),
        Key::BossButton => models::boss_button(),
        Key::Block(i) => {
            let belt = course.belts.iter().find(|b| b.block == i).map(|b| b.vel);
            scenery::block(&course.blocks[usize::from(i)], belt)
        }
        Key::Mover(i) => {
            let m = &course.movers[usize::from(i)];
            let trim = match m.drive {
                Drive::Hold(c) | Drive::Latch(c) | Drive::Unless(c) => {
                    WIRES[usize::from(c) % WIRES.len()]
                }
                Drive::Loop { .. } => [0xF4, 0xEE, 0xE0],
            };
            models::mover(m, trim)
        }
        Key::Zone(i) => {
            // Water in a sink is water-coloured, whatever lies under
            // the house.
            let water = if course.under.gloss > 0.3 {
                course.under.colour
            } else {
                [0x4A, 0xA8, 0xE0]
            };
            scenery::zone(
                &course.zones[usize::from(i)],
                water,
                seed + u32::from(i) * 17,
            )
        }
        Key::Prop(i) => scenery::prop(&course.props[usize::from(i)], seed + u32::from(i) * 19),
        Key::Glow => scenery::glow(course),
    }
}

#[cfg(test)]
impl Three {
    /// Every model `course` needs is built (tests).
    pub fn ready(&self, course: &Course) -> bool {
        self.course == course.number && self.queue.is_empty()
    }

    /// How many models the page has (tests).
    pub fn count(&self) -> usize {
        self.models.len()
    }
}
