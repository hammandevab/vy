//! Hopp's world in Vy's 3D layer (SPEC appendix D.4–D.7).
//!
//! The models are worked out by the page, as `tools/koncept3d/modeller.py`
//! worked out the facit (`models.rs`), a few at a time over frames, each
//! frame's share kept well under the frame's budget, and uploaded once
//! with `m3_model`. Each frame then draws them with a `SCENE` and a `MESH`
//! each, posed by a matrix: the platforms that move, the coins that turn,
//! the figure's parts, the foes, the clouds in the wind, the sea and the
//! sky round the eye.
//!
//! Two photo modes draw exactly the facit's frames (`docs/3d-lager/facit`):
//! Hopp's view of the first course at 592 ms, and the close view with the
//! figure turned to the eye. The conformance cases `hopp3d-*` are them.

use alloc::format;
use alloc::vec::Vec;
use libm::{cos, cosf, floorf, sin, sinf, sqrtf};
use vy_sdk::m3::{self, ModelId};
use vy_sdk::prelude::*;

use crate::course::{Course, Foe, Kind, ISLE_THICK};
use crate::foes::{self, Moves};
use crate::look::{Look, Rgb, LOOKS};
use crate::models::{self, colour_byte, Mesh, Palette};
use crate::view::{hash, wave, TILT_COS, TILT_SIN, V3};
use crate::world::World;

/// The package's images, in the manifest's order (SPEC-4.5.1): the facit's,
/// written by `tools/koncept3d/bilder.py`.
pub const GRASS: u16 = 1;
pub const ROCK: u16 = 2;
pub const BARK: u16 = 3;
pub const LEAVES: u16 = 4;
pub const ARROWS: u16 = 5;

/// The kinds of foe, in the order of `foe_moves`.
const FOES: [Foe; 3] = [Foe::Walker, Foe::Spike, Foe::Flyer];

/// The eye sees from here to there along its line of sight.
const NEAR: f32 = 0.3;
const FAR: f32 = 900.0;
/// The fog of the facit: from 14 to 66 along the line of sight, at most
/// 0.62 of the haze.
const FOG_START: f32 = 14.0;
const FOG_FULL: f32 = 66.0;
const FOG_MOST: f32 = 0.62;
/// The sun's shadow map covers ±26 round a point 20.8 ahead of the eye at
/// the islands' height, and ±80 along the sun: the facit's area when the
/// eye is at its start.
const SHADOW_AHEAD: f32 = 20.8;
const SHADOW_RADIUS: f32 = 26.0;
const SHADOW_REACH: f32 = 80.0;
/// The clouds' grid and level, as `scene.rs` in Hopp has them.
const CELL: f32 = 15.0;
const CLOUD_Y: f32 = -15.0;
const CLOUD_SHARE: f32 = 0.55;
/// What a game frame spends at most on what it draws, in fuel: 8 a
/// triangle (SPEC-D.4.5) and [`MESH_FUEL`] a mesh. The rest of the frame's
/// 8 million is the game, the bar, looking through every model for what is
/// seen (about 490 each), a new cloud and a flag's cloth (up to 1.7
/// million), measured on courses 1, 16 and 19.
pub const DRAW_FUEL: u64 = 4_900_000;
/// A mesh drawn: its 72 bytes in the list and what the page does to pose
/// it and write them, measured.
pub const MESH_FUEL: u64 = 820;

/// What drawing a model of `triangles` costs in a game frame.
pub fn draw_fuel(triangles: u32) -> u64 {
    8 * u64::from(triangles) + MESH_FUEL
}

/// A flag's cloth made anew, about, measured.
const CLOTH_FUEL: u64 = 800_000;

/// What a list may hold (SPEC-D.4.3).
fn m3_most() -> u32 {
    1_000_000
}
/// What building may take of a frame, as `cost` reckons it: about a
/// fuel each. A frame that builds draws no world.
const BUILD_BUDGET: u64 = 7_000_000;
/// What a task is planned to cost at most, about.
const TASK_BUDGET: u64 = 4_500_000;
/// New clouds a frame may build while the game runs: one, plainly made, so
/// that the frame stays within its budget.
const CLOUDS_A_FRAME: usize = 1;

/// The light of a look: towards the sun, its colour, the light from above
/// and from below. The day is the facit's; the others are the same idea
/// in their own colours.
struct Light {
    sun_dir: [f32; 3],
    sun: [f32; 3],
    sky: [f32; 3],
    ground: [f32; 3],
}

const LIGHTS: [Light; 4] = [
    Light {
        sun_dir: [-0.45, 1.0, -0.55],
        sun: [0.72, 0.69, 0.62],
        sky: [0.52, 0.56, 0.62],
        ground: [0.40, 0.44, 0.54],
    },
    // An evening: the sun low and to the left, warm.
    Light {
        sun_dir: [-0.85, 0.45, -0.35],
        sun: [0.86, 0.62, 0.42],
        sky: [0.50, 0.44, 0.62],
        ground: [0.46, 0.36, 0.40],
    },
    // A night: a pale moon high up, little light from anywhere.
    Light {
        sun_dir: [-0.3, 1.0, 0.35],
        sun: [0.34, 0.38, 0.52],
        sky: [0.26, 0.30, 0.48],
        ground: [0.14, 0.16, 0.30],
    },
    // A frost: a white sun, much light from the snow below.
    Light {
        sun_dir: [-0.45, 0.85, -0.55],
        sun: [0.70, 0.70, 0.68],
        sky: [0.60, 0.66, 0.74],
        ground: [0.56, 0.60, 0.70],
    },
];

/// A look's colours as the models want them.
pub fn palette(look: &Look) -> Palette {
    let p = |c: Rgb| models::rgb(c);
    Palette {
        sea: p(look.sea),
        sea_far: p(look.sea_far),
        haze: p(look.haze),
        cloud: p(look.cloud),
        cloud_shade: p(look.cloud_shade),
        sky_high: p(look.sky_high),
        sky_low: p(look.sky_low),
        edge: p(look.earth.edge),
        top: p(look.earth.top),
        tile: p(look.earth.tile),
        lip: p(look.earth.lip),
        wall: p(look.earth.wall),
        rock: p(look.earth.rock),
        leaf: (p(look.leaf.0), p(look.leaf.1)),
        bloom: (p(look.bloom.0), p(look.bloom.1)),
        blades: (p(look.blades[0]), p(look.blades[1])),
    }
}

/// A number of the course as the script read it: the `f32` written out
/// shortest and read back as an `f64` (`tools/koncept3d/dump.rs`).
fn d(x: f32) -> f64 {
    format!("{x}").parse().unwrap_or(f64::from(x))
}

fn d3(p: V3) -> [f64; 3] {
    p.map(d)
}

/// The facit's photos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Photo {
    /// Hopp's own view of the first course at 592 ms (`facit/hopp.png`).
    Hopp,
    /// Close to the figure, turned to the eye (`facit/nara.png`).
    Near,
}

/// How a model is posed each frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pose {
    /// Where it was built.
    Still,
    /// At a tree's foot.
    At(V3),
    /// With platform `i`, from where it was at 0 ms.
    Mover(u16),
    /// Coin `i`.
    Coin(u16),
    /// Heart `i`.
    Heart(u16),
    /// The beacon's gem.
    Gem,
    /// The figure's part `k`.
    Figure(u8),
    /// Foe `i`'s part `k`.
    Foe(u16, u8),
    /// A cloud in the wind: its place without the wind.
    Cloud(V3),
    /// The sea and the sky follow the eye; built round `at`.
    Eye(V3),
}

/// A model and how it is drawn.
#[derive(Clone, Copy, Debug)]
struct Item {
    model: ModelId,
    triangles: u32,
    /// A sphere round it in its own space.
    centre: V3,
    radius: f32,
    mesh: m3::Mesh,
    pose: Pose,
    /// The lowest level that draws it.
    from: u8,
    /// Too many triangles: the highest rank goes first; 0 never.
    rank: u8,
}

/// An island to build: a platform of the way, or one only seen.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Land {
    Slab(u16),
    Isle(u16),
}

/// A piece of a course to build: small enough for a share of a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Task {
    Sky,
    Sea(u8),
    /// Rows of a face of an island.
    Rows(Land, u8, u16, u16),
    /// The rock under an island: its rings a few at a time, then the rest.
    Rock(Land),
    /// A part of a moving platform: steel, rim, nozzle, top, flame.
    Mover(u16, u8),
    /// A part of a spring: base, coil, pad.
    Spring(u16, u8),
    /// An island's grass, a chunk at a time.
    Grass(Land),
    /// A part of a tree: the trunk, or a tier of the crown.
    Tree(u16, u8),
    /// A part of the figure.
    Part(u8),
    Coin,
    Heart,
    /// A foe's part: its kind in [`FOES`] and the part.
    Foe(u8, u8),
    Flag(u16),
    Beacon,
    /// A photo's clouds, a few at a time.
    Clouds,
    /// The flags' cloth as it is at the world's clock.
    Cloth,
}

/// About what building costs, in fuel: per vertex of each kind, measured
/// with `vy-cli conformance --stats` and rounded up, and per byte uploaded
/// (4, SPEC-D.4.5, and the copies on the way).
const FUEL_FACE_VERTEX: u64 = 4_800;
const FUEL_ROCK_VERTEX: u64 = 8_500;
const FUEL_SEA_VERTEX: u64 = 4_600;
const FUEL_VERTEX: u64 = 2_000;
const FUEL_BYTE: u64 = 12;
/// Rings of rock a task places at most.
const ROCK_RINGS: usize = 5;

/// The sea is built in this many bands from the eye outwards.
const SEA_BANDS: u8 = 52;
/// Blades of grass a task builds at most.
const GRASS_CHUNK: usize = 1_000;
/// A photo's clouds a task builds at most.
const CLOUD_CHUNK: usize = 1;

/// The world in 3D.
pub struct Three {
    /// The course built, its look, and for which photo.
    course: u8,
    look: usize,
    photo: Option<Photo>,
    pal: Palette,
    items: Vec<Item>,
    /// What is left to build, and how far it has come.
    tasks: Vec<(Task, u64)>,
    at: usize,
    /// The figure's parts as built: middle and half size, for posing.
    parts: Vec<(V3, V3)>,
    /// How the parts of each kind of foe move: walker, spiked, flyer.
    foe_moves: [Vec<Moves>; 3],
    /// The flags' cloth, rebuilt as it waves: its platform and item.
    cloth: Vec<(u16, Item)>,
    /// The clock the cloth was last built at, a 66 ms step of it.
    cloth_at: i32,
    /// The clouds: their cell, the detail they were built with, the item.
    clouds: Vec<((i32, i32), usize, Item)>,
    /// The grass of an island while it is built, chunk by chunk.
    grass: Option<models::Grass>,
    /// The rock under an island while it is built.
    keel: Option<models::Keel>,
    /// The trees' feet, for the shade under them, read once a course.
    feet: Vec<models::Foot>,
    /// Triangles drawn by the last frame.
    pub drawn: u32,
    /// What the last frame left out to keep under the cap.
    pub dropped: u32,
    /// What the last frame's building cost, about, in fuel.
    pub spent: u64,
}

impl Three {
    pub fn new() -> Self {
        Three {
            course: 0,
            look: 0,
            photo: None,
            pal: palette(&LOOKS[0]),
            items: Vec::new(),
            tasks: Vec::new(),
            at: 0,
            parts: Vec::new(),
            foe_moves: Default::default(),
            cloth: Vec::new(),
            cloth_at: i32::MIN,
            clouds: Vec::new(),
            grass: None,
            keel: None,
            feet: Vec::new(),
            drawn: 0,
            dropped: 0,
            spent: 0,
        }
    }

    /// The models a game frame looks at for whether they are seen.
    pub fn count(&self) -> usize {
        self.items.len() + self.clouds.len() + self.cloth.len()
    }

    /// The models the page holds: shared ones once.
    #[cfg(test)]
    pub fn living(&self) -> usize {
        let mut models: Vec<ModelId> = self.items.iter().map(|it| it.model).collect();
        models.extend(self.cloth.iter().map(|(_, it)| it.model));
        models.extend(self.clouds.iter().map(|(_, _, it)| it.model));
        models.sort_unstable();
        models.dedup();
        models.len()
    }

    /// Everything of the course is built.
    pub fn ready(&self) -> bool {
        self.course != 0 && self.at >= self.tasks.len()
    }

    /// How far the building has come, 0–1, by what it costs.
    pub fn progress(&self) -> f32 {
        let all: u64 = self.tasks.iter().map(|t| t.1).sum();
        let done: u64 = self.tasks[..self.at.min(self.tasks.len())]
            .iter()
            .map(|t| t.1)
            .sum();
        (done as f32 / all.max(1) as f32).min(1.0)
    }

    /// Lets every model go.
    fn clear(&mut self) {
        // The coins, the hearts and each foe's parts share a model: each
        // model is let go once (granskning 0036:3).
        let mut models: Vec<ModelId> = self.items.drain(..).map(|it| it.model).collect();
        models.extend(self.cloth.drain(..).map(|(_, it)| it.model));
        models.extend(self.clouds.drain(..).map(|(_, _, it)| it.model));
        models.sort_unstable();
        models.dedup();
        for model in models {
            let _ = m3::drop_model(model);
        }
        self.grass = None;
        self.keel = None;
    }

    /// Starts over for `course`, or for a photo of the first.
    fn start(&mut self, course: &Course, photo: Option<Photo>) {
        self.clear();
        self.course = course.number;
        self.photo = photo;
        self.look = usize::from(course.look) % LOOKS.len();
        self.pal = palette(&LOOKS[self.look]);
        self.tasks = plan(course, photo.is_some());
        self.at = 0;
        self.feet = course
            .trees
            .iter()
            .map(|t| (d(t.at[0]), d(t.at[1]), d(t.at[2]), d(t.size)))
            .collect();
    }

    /// Builds for `world`'s course (or the photo's) until the frame's share
    /// is spent: true when something was built. `eye` is the game's.
    pub fn build(&mut self, world: &World, eye: V3, photo: Option<Photo>) -> Result<bool, VyError> {
        let course = &*world.course;
        if self.course != course.number {
            self.start(course, photo);
        } else if self.photo != photo {
            // The same course with or without the photo: the same models,
            // but the photo's clouds are the facit's, built at once, and
            // the game's come as the eye moves.
            self.photo = photo;
            for (_, _, it) in self.clouds.drain(..) {
                let _ = m3::drop_model(it.model);
            }
            for (_, it) in self.cloth.drain(..) {
                let _ = m3::drop_model(it.model);
            }
            if photo.is_some() {
                self.tasks.push((
                    Task::Clouds,
                    (FUEL_VERTEX + 48 * FUEL_BYTE) * 1_400 * CLOUD_CHUNK as u64,
                ));
                let flags = course.slabs.iter().filter(|s| s.check).count() as u64;
                self.tasks.push((Task::Cloth, CLOTH_FUEL * flags));
            }
        }
        self.spent = 0;
        if self.ready() {
            return Ok(false);
        }
        let mut spent = 0u64;
        while self.at < self.tasks.len() {
            let (task, est) = self.tasks[self.at];
            if spent > 0 && spent + est > BUILD_BUDGET {
                break;
            }
            let (cost, done) = self.run(task, world, eye)?;
            spent += cost.max(1);
            if done {
                self.at += 1;
            }
        }
        self.spent = spent;
        Ok(true)
    }

    /// Uploads `mesh` as one model or, past 65 536 vertices, several, and
    /// keeps an item for each. What it cost, about.
    #[allow(clippy::too_many_arguments)]
    fn keep(
        &mut self,
        mesh: Mesh,
        material: m3::Mesh,
        pose: Pose,
        from: u8,
        rank: u8,
    ) -> Result<u64, VyError> {
        let mut cost = 0;
        for chunk in split(mesh) {
            let (model, triangles, centre, radius, bytes) = upload(&chunk)?;
            cost += bytes * FUEL_BYTE;
            self.items.push(Item {
                model,
                triangles,
                centre,
                radius,
                mesh: material,
                pose,
                from,
                rank,
            });
        }
        Ok(cost)
    }

    /// The island `land` of `course`.
    fn island(&self, course: &Course, land: Land) -> models::Island {
        match land {
            Land::Slab(i) => {
                let b = course.box_of(usize::from(i), 0);
                let (mn, mx) = (d3(b.min), d3(b.max));
                models::Island::new(
                    (mn[0] + mx[0]) / 2.0,
                    (mn[2] + mx[2]) / 2.0,
                    mx[0] - mn[0],
                    mx[2] - mn[2],
                    mx[1],
                    mx[1] - mn[1],
                    d(keel_of(course, usize::from(i))),
                    100 + i64::from(i),
                    true,
                )
            }
            Land::Isle(n) => {
                let isle = &course.isles[usize::from(n)];
                models::Island::new(
                    d(isle.x),
                    d(isle.z),
                    d(isle.w),
                    d(isle.d),
                    d(isle.top),
                    d(ISLE_THICK),
                    models::keel_depth(d(isle.w), d(isle.d)),
                    300 + i64::from(n),
                    usize::from(n) < course.near_isles,
                )
            }
        }
    }

    /// Does `task`: about what it cost, and whether it is done (the grass
    /// and a photo's clouds take several). The trees' feet are lent to it
    /// and come back whatever it does.
    fn run(&mut self, task: Task, world: &World, eye: V3) -> Result<(u64, bool), VyError> {
        let feet = core::mem::take(&mut self.feet);
        let done = self.work(task, world, eye, &feet);
        self.feet = feet;
        done
    }

    fn work(
        &mut self,
        task: Task,
        world: &World,
        eye: V3,
        feet: &[models::Foot],
    ) -> Result<(u64, bool), VyError> {
        let course = &*world.course;
        let pal = self.pal;
        // The eye the sea and the sky are built round: where it starts.
        let eye0 = start_eye(course);
        let e0 = d3(eye0);
        let level = |land: Land| match land {
            Land::Slab(_) => (1, 0),
            Land::Isle(n) if usize::from(n) < course.near_isles => (2, 2),
            Land::Isle(_) => (3, 3),
        };
        let mut cost = 0;
        let mut done = true;
        match task {
            Task::Sky => {
                let sky = models::sky_dome(&pal, e0, f64::from(FOG_MOST));
                cost += FUEL_VERTEX * sky.vertices() as u64;
                let mut m = material(None, 0.0);
                m.unlit = true;
                m.casts = false;
                cost += self.keep(sky, m, Pose::Eye(eye0), 1, 0)?;
            }
            Task::Sea(k) => {
                let band = models::sea_band(&pal, e0, k, SEA_BANDS);
                if band.vertices() == 0 {
                    return Ok((0, true));
                }
                cost += FUEL_SEA_VERTEX * band.vertices() as u64;
                let mut m = material(None, 0.55);
                m.casts = false;
                m.receives = false;
                cost += self.keep(band, m, Pose::Eye(eye0), 1, 0)?;
            }
            Task::Rows(land, f, u0, u1) => {
                let isle = self.island(course, land);
                let mesh = isle.rows(&pal, feet, usize::from(f), usize::from(u0), usize::from(u1));
                cost += FUEL_FACE_VERTEX * mesh.vertices() as u64;
                let m = if f == 2 {
                    material(Some(GRASS), 0.04)
                } else {
                    material(Some(ROCK), 0.08)
                };
                let (from, rank) = level(land);
                cost += self.keep(mesh, m, Pose::Still, from, rank)?;
            }
            Task::Rock(land) => {
                let keel = match self.keel.take() {
                    Some(k) => Some(k),
                    None => self.island(course, land).keel(),
                };
                if let Some(mut keel) = keel {
                    if keel.rings_done() {
                        let rock = keel.finish(&pal);
                        cost += FUEL_ROCK_VERTEX * rock.vertices() as u64 / 3;
                        let (from, rank) = level(land);
                        cost +=
                            self.keep(rock, material(Some(ROCK), 0.1), Pose::Still, from, rank)?;
                    } else {
                        keel.rings(ROCK_RINGS);
                        cost += FUEL_ROCK_VERTEX * 2 / 3 * (ROCK_RINGS * 65) as u64;
                        self.keel = Some(keel);
                        done = false;
                    }
                }
            }
            Task::Mover(i, part) => {
                let b = course.box_of(usize::from(i), 0);
                let mesh = models::mover_part(d3(b.min), d3(b.max), usize::from(part));
                cost += FUEL_VERTEX * mesh.vertices() as u64;
                let m = match part {
                    3 => material(Some(ARROWS), 0.2),
                    4 => {
                        let mut m = material(None, 0.0);
                        m.unlit = true;
                        m.casts = false;
                        m
                    }
                    _ => material(None, 0.35),
                };
                cost += self.keep(mesh, m, Pose::Mover(i), 1, 0)?;
            }
            Task::Spring(i, part) => {
                let b = course.box_of(usize::from(i), 0);
                let mesh = models::spring_part(d3(b.min), d3(b.max), usize::from(part));
                cost += FUEL_VERTEX * mesh.vertices() as u64;
                cost += self.keep(mesh, material(None, 0.4), Pose::Still, 1, 0)?;
            }
            Task::Grass(land) => {
                let g = match self.grass.take() {
                    Some(g) => g,
                    None => match land {
                        Land::Slab(i) => {
                            let b = course.box_of(usize::from(i), 0);
                            let (mn, mx) = (d3(b.min), d3(b.max));
                            let density = if i == 0 { 500.0 } else { 160.0 };
                            models::Grass::new(
                                &pal,
                                (mn[0] + mx[0]) / 2.0,
                                (mn[2] + mx[2]) / 2.0,
                                mx[0] - mn[0],
                                mx[2] - mn[2],
                                mx[1],
                                density,
                                200 + i64::from(i),
                            )
                        }
                        Land::Isle(n) => {
                            let isle = &course.isles[usize::from(n)];
                            models::Grass::new(
                                &pal,
                                d(isle.x),
                                d(isle.z),
                                d(isle.w),
                                d(isle.d),
                                d(isle.top),
                                45.0,
                                400 + i64::from(n),
                            )
                        }
                    },
                };
                let mut g = g;
                let (mesh, work, finished) = g.step(GRASS_CHUNK);
                cost += work;
                if mesh.vertices() > 0 {
                    cost += self.keep(mesh, material(None, 0.0), Pose::Still, 5, 5)?;
                }
                if !finished {
                    self.grass = Some(g);
                    done = false;
                }
            }
            Task::Tree(n, part) => {
                let t = &course.trees[usize::from(n)];
                let mesh = models::tree_part(
                    &pal,
                    d(t.size),
                    t.bloom,
                    500 + i64::from(n),
                    usize::from(part),
                );
                cost += FUEL_VERTEX * mesh.vertices() as u64;
                let on_way = usize::from(n) < course.way_trees;
                let (from, rank) = (t.from.max(1), if on_way { 1 } else { 3 });
                let m = if part == 0 {
                    material(Some(BARK), 0.05)
                } else {
                    material(Some(LEAVES), 0.12)
                };
                cost += self.keep(mesh, m, Pose::At(t.at), from, rank)?;
            }
            Task::Part(k) => {
                let k = usize::from(k);
                let name = models::ROBOT_PARTS[k];
                let mesh = models::robot_part(k);
                let gloss = match name {
                    "head" => 0.45,
                    "visor" => 0.9,
                    "body" | "arm_l" | "arm_r" => 0.5,
                    "belt" | "foot_l" | "foot_r" => 0.3,
                    "pack" | "antenna" => 0.4,
                    _ => 0.3,
                };
                let mut mat = material(None, gloss);
                if k >= 10 {
                    mat = material(None, 0.0);
                    mat.unlit = true;
                    mat.casts = false;
                }
                if k == 0 {
                    self.parts.clear();
                }
                self.parts.push(robot_part(name));
                cost += FUEL_VERTEX * mesh.vertices() as u64;
                cost += self.keep(mesh, mat, Pose::Figure(k as u8), 1, 0)?;
            }
            Task::Coin => {
                let coin = models::coin([0.0; 3], 0.0);
                cost += FUEL_VERTEX * coin.vertices() as u64;
                let mut mat = material(None, 0.85);
                mat.tint = [1.25; 3];
                if !course.coins.is_empty() {
                    cost += self.keep(coin, mat, Pose::Coin(0), 1, 0)?;
                    let first = self.items[self.items.len() - 1];
                    for i in 1..course.coins.len() {
                        self.items.push(Item {
                            pose: Pose::Coin(i as u16),
                            ..first
                        });
                    }
                }
            }
            Task::Heart => {
                if !course.hearts.is_empty() {
                    let heart = foes::heart();
                    cost += FUEL_VERTEX * heart.vertices() as u64;
                    cost += self.keep(heart, material(None, 0.6), Pose::Heart(0), 1, 0)?;
                    let first = self.items[self.items.len() - 1];
                    for i in 1..course.hearts.len() {
                        self.items.push(Item {
                            pose: Pose::Heart(i as u16),
                            ..first
                        });
                    }
                }
            }
            Task::Foe(kind_at, k) => {
                // Each kind's parts once, a part a task; each foe draws
                // them where it is.
                let kind = FOES[usize::from(kind_at)];
                let mobs: Vec<usize> = (0..course.mobs.len())
                    .filter(|&i| course.mobs[i].kind == kind)
                    .collect();
                let parts = foes::parts(kind);
                if k == 0 {
                    self.foe_moves[usize::from(kind_at)] = parts.iter().map(|p| p.moves).collect();
                }
                if let (Some(&first), Some(part)) = (mobs.first(), parts.get(usize::from(k))) {
                    let mesh = part.mesh();
                    cost += FUEL_VERTEX * mesh.vertices() as u64;
                    let mat = material(None, part.gloss);
                    cost += self.keep(mesh, mat, Pose::Foe(first as u16, k), 1, 0)?;
                    let built = self.items[self.items.len() - 1];
                    for &i in &mobs[1..] {
                        self.items.push(Item {
                            pose: Pose::Foe(i as u16, k),
                            ..built
                        });
                    }
                }
            }
            Task::Flag(i) => {
                let foot = flag_foot(course, usize::from(i));
                let pole = models::flag_pole(d3(foot));
                cost += FUEL_VERTEX * pole.vertices() as u64;
                cost += self.keep(pole, material(None, 0.3), Pose::Still, 1, 0)?;
            }
            Task::Beacon => {
                let b = course.box_of(course.goal, 0);
                let (steps, _) = models::beacon(d3(b.min), d3(b.max), 0.0);
                let gem = models::gem();
                cost += FUEL_VERTEX * (steps.vertices() + gem.vertices()) as u64;
                cost += self.keep(steps, material(None, 0.2), Pose::Still, 1, 0)?;
                cost += self.keep(gem, material(None, 0.9), Pose::Gem, 1, 0)?;
            }
            Task::Clouds => {
                let (c, left) = self.clouds_for(world, eye, CLOUD_CHUNK)?;
                cost += c;
                done = left == 0;
            }
            Task::Cloth => {
                let made = self.wave_flags(world, course, 0)?;
                cost += CLOTH_FUEL * made as u64;
            }
        }
        Ok((cost, done))
    }

    /// Builds the clouds the eye at `eye` sees and lets go of those it
    /// does not, at most `most` new ones: what it cost, about.
    fn clouds_for(&mut self, world: &World, eye: V3, most: usize) -> Result<(u64, usize), VyError> {
        let want = cloud_cells(world.clock_ms, eye, self.photo.is_some());
        let mut cost = 0;
        // Let go of those no longer seen, and of those built too plainly
        // for how near they now are.
        let mut k = 0;
        while k < self.clouds.len() {
            let (cell, sub, it) = self.clouds[k];
            let keep = want.iter().any(|c| c.cell == cell && c.sub == sub);
            if keep {
                k += 1;
            } else {
                let _ = m3::drop_model(it.model);
                self.clouds.swap_remove(k);
            }
        }
        let mut built = 0;
        let mut left = 0;
        for c in &want {
            if self.clouds.iter().any(|(cell, _, _)| *cell == c.cell) {
                continue;
            }
            if built >= most {
                left += 1;
                continue;
            }
            let mesh = models::cloud(&self.pal, [0.0; 3], d(c.size), u64::from(c.seed), c.sub);
            cost += FUEL_VERTEX * mesh.vertices() as u64;
            let (model, triangles, centre, radius, bytes) = upload(&mesh)?;
            cost += bytes * FUEL_BYTE;
            let mut mat = material(None, 0.0);
            mat.receives = false;
            self.clouds.push((
                c.cell,
                c.sub,
                Item {
                    model,
                    triangles,
                    centre,
                    radius,
                    mesh: mat,
                    pose: Pose::Cloud(c.at),
                    from: 4,
                    rank: 4,
                },
            ));
            built += 1;
        }
        Ok((cost, left))
    }

    /// Draws the world as `world` has it, seen from `eye`, in a window of
    /// `w` x `h` logical pixels, at level `q`: the 3D layer, first in the
    /// list. Nothing when it is not built yet.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        f: &mut Frame,
        world: &World,
        eye: &Eye,
        w: f32,
        h: f32,
        q: u8,
    ) -> Result<usize, VyError> {
        if !self.ready() {
            return Ok(0);
        }
        let photo = self.photo;
        // A photo is the facit: everything, at the highest level.
        let q = if photo.is_some() { 5 } else { q };
        let course = &*world.course;
        if photo.is_none() {
            // The flags as they wave, and the clouds the eye now sees: a
            // new cloth fifteen times a second is enough to look waving,
            // and a frame that makes one makes no cloud.
            let step = world.clock_ms.div_euclid(66);
            let mut waved = false;
            if step != self.cloth_at || self.cloth.is_empty() {
                self.cloth_at = step;
                waved = self.wave_flags(world, course, step)? > 0;
            }
            if q >= 4 {
                let most = if waved { 0 } else { CLOUDS_A_FRAME };
                self.clouds_for(world, eye.at, most)?;
            } else if !self.clouds.is_empty() {
                for (_, _, it) in self.clouds.drain(..) {
                    let _ = m3::drop_model(it.model);
                }
            }
        }
        let light = &LIGHTS[self.look];
        let haze = self.pal.haze;
        let view = view_matrix(eye);
        let (focal, centre) = (eye.focal, eye.centre);
        let shadows = q >= 3;
        let game: V3 = core::array::from_fn(|a| eye.at[a] - eye.offset[a]);
        let shadow_centre = [game[0], 0.0, game[2] + SHADOW_AHEAD];
        f.scene(&m3::Scene {
            view,
            focal,
            centre,
            near: NEAR,
            far: FAR,
            sun_dir: light.sun_dir,
            sun: light.sun,
            sky: light.sky,
            ground: light.ground,
            fog: haze,
            fog_start: FOG_START,
            fog_full: FOG_FULL,
            fog_most: FOG_MOST,
            shadow_centre,
            shadow_radius: SHADOW_RADIUS,
            shadow_reach: SHADOW_REACH,
            clear: haze,
        })?;
        // What is seen, posed, at this level. A model that only moves (most
        // of them) is tried by its sphere moved, without a matrix; one that
        // turns or is sized gets its matrix first.
        let frustum = Frustum::new(&view, focal, centre, w, h);
        let sun_box = SunBox::new(light.sun_dir, shadow_centre);
        let figure = Figure::of(world, photo);
        let cull = photo.is_none();
        let wind = world.clock_ms as f32 * 0.0007;
        let mut seen: Vec<(&Item, ModelId, u32, [f32; 12])> =
            Vec::with_capacity(self.items.len() + 80);
        let all = self
            .items
            .iter()
            .map(|it| (it, it.model, it.triangles))
            .chain(self.clouds.iter().map(|c| (&c.2, c.2.model, c.2.triangles)))
            .chain(self.cloth.iter().map(|c| (&c.1, c.1.model, c.1.triangles)));
        for (it, model, triangles) in all {
            if it.from > q {
                continue;
            }
            let moved = match it.pose {
                Pose::Still => Some([0.0; 3]),
                Pose::At(p) => Some(p),
                Pose::Cloud(at) => Some([at[0] + wind, at[1], at[2]]),
                Pose::Eye(built) => Some([game[0] - built[0], 0.0, game[2] - built[2]]),
                _ => None,
            };
            let m = match moved {
                Some(t) => {
                    if cull {
                        let c = [
                            it.centre[0] + t[0],
                            it.centre[1] + t[1],
                            it.centre[2] + t[2],
                        ];
                        let casts = shadows && it.mesh.casts && !it.mesh.unlit;
                        if !frustum.sees_at(c, it.radius)
                            && !(casts && sun_box.holds_at(c, it.radius))
                        {
                            continue;
                        }
                    }
                    [
                        1.0, 0.0, 0.0, t[0], 0.0, 1.0, 0.0, t[1], 0.0, 0.0, 1.0, t[2],
                    ]
                }
                None => {
                    let Some(m) = self.matrix(it, world, game, &figure, photo) else {
                        continue;
                    };
                    let casts = shadows && it.mesh.casts && !it.mesh.unlit;
                    if cull
                        && !frustum.sees(&m, it.centre, it.radius)
                        && !(casts && sun_box.holds(&m, it.centre, it.radius))
                    {
                        continue;
                    }
                    m
                }
            };
            seen.push((it, model, triangles, m));
        }
        // Too much to draw: the highest ranks go first. A photo draws all
        // of the facit's 755 415 triangles, which with nothing else in the
        // frame fit; the game keeps room for itself.
        let mut total: u32 = seen.iter().map(|e| e.2).sum();
        let mut fuel: u64 = seen.iter().map(|e| draw_fuel(e.2)).sum();
        self.dropped = 0;
        let fits = |total: u32, fuel: u64| match photo {
            Some(_) => total <= m3_most(),
            None => fuel <= DRAW_FUEL,
        };
        let mut rank = 5;
        let mut gone: Vec<(u32, u16)> = Vec::new();
        while !fits(total, fuel) && rank > 0 {
            // Of a rank, the farthest from the eye go first: grass near the
            // figure stays when the far grass is left out.
            gone.clear();
            gone.extend(
                seen.iter()
                    .enumerate()
                    .filter(|e| e.1 .0.rank == rank)
                    .map(|(i, e)| {
                        let m = &e.3;
                        let c = e.0.centre;
                        let d = [
                            m[0] * c[0] + m[1] * c[1] + m[2] * c[2] + m[3] - eye.at[0],
                            m[4] * c[0] + m[5] * c[1] + m[6] * c[2] + m[7] - eye.at[1],
                            m[8] * c[0] + m[9] * c[1] + m[10] * c[2] + m[11] - eye.at[2],
                        ];
                        // A distance's square of two non-negative floats orders as
                        // its bits do.
                        (
                            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).to_bits(),
                            i as u16,
                        )
                    }),
            );
            gone.sort_unstable_by(|a, b| b.cmp(a));
            let mut cut = 0;
            for &(_, i) in &gone {
                if fits(total, fuel) {
                    break;
                }
                let e = &seen[usize::from(i)];
                total -= e.2;
                fuel -= draw_fuel(e.2);
                self.dropped += e.2;
                cut += 1;
            }
            let mut out = gone[..cut]
                .iter()
                .map(|&(_, i)| usize::from(i))
                .collect::<Vec<_>>();
            out.sort_unstable();
            let mut k = 0;
            let mut n = 0;
            seen.retain(|_| {
                let keep = out.get(k) != Some(&n);
                if !keep {
                    k += 1;
                }
                n += 1;
                keep
            });
            rank -= 1;
        }
        self.drawn = total;
        for &(it, model, _, m) in &seen {
            let mut mesh = it.mesh;
            mesh.matrix = m;
            if !shadows {
                mesh.casts = false;
            }
            if let Pose::Figure(k) = it.pose {
                if usize::from(k) == LAMP && photo.is_none() {
                    // The lamp on the back beats between orange and gold.
                    let t = wave(world.clock_ms, 700);
                    mesh.tint = core::array::from_fn(|c| LAMP_LOW[c] + (1.0 - LAMP_LOW[c]) * t);
                }
            }
            f.mesh(model, &mesh)?;
        }
        Ok(seen.len())
    }

    /// The matrix of `it` this frame, or `None` when it is not drawn.
    fn matrix(
        &self,
        it: &Item,
        world: &World,
        eye: V3,
        figure: &Figure,
        photo: Option<Photo>,
    ) -> Option<[f32; 12]> {
        let course = &*world.course;
        let clock = world.clock_ms;
        let t = |p: V3| {
            [
                1.0, 0.0, 0.0, p[0], 0.0, 1.0, 0.0, p[1], 0.0, 0.0, 1.0, p[2],
            ]
        };
        Some(match it.pose {
            Pose::Still => m3::Mesh::IDENTITY,
            Pose::At(p) => t(p),
            Pose::Mover(i) => {
                let (a, b) = (
                    course.box_of(usize::from(i), 0),
                    course.box_of(usize::from(i), clock),
                );
                t([
                    b.min[0] - a.min[0],
                    b.min[1] - a.min[1],
                    b.min[2] - a.min[2],
                ])
            }
            Pose::Coin(i) => {
                if world.taken >> i & 1 == 1 {
                    return None;
                }
                let at = course.coins[usize::from(i)];
                if photo.is_some() {
                    let a = 0.45 * sin(f64::from(i) * 1.7);
                    yaw_at(a, at)
                } else {
                    let spin = clock.wrapping_add(i32::from(i) * 137);
                    let bob = (wave(spin, 1600) - 0.5) * 0.16;
                    let a = core::f64::consts::TAU * f64::from(spin.rem_euclid(2200)) / 2200.0;
                    yaw_at(a, [at[0], at[1] + bob, at[2]])
                }
            }
            Pose::Heart(i) => {
                if world.picked >> i & 1 == 1 {
                    return None;
                }
                let at = course.hearts[usize::from(i)];
                let beat = clock.wrapping_add(i32::from(i) * 311);
                let bob = (wave(beat, 1400) - 0.5) * 0.14;
                let a = core::f64::consts::TAU * f64::from(beat.rem_euclid(3000)) / 3000.0;
                let tt = beat.rem_euclid(1100);
                let swell = if tt < 240 {
                    1.0 + 0.1 * wave(tt, 120)
                } else {
                    1.0
                };
                let mut m = yaw_at(a, [at[0], at[1] + bob, at[2]]);
                for r in 0..3 {
                    for c in 0..3 {
                        m[4 * r + c] *= swell;
                    }
                }
                m
            }
            Pose::Gem => {
                let b = course.box_of(course.goal, clock);
                let (cx, cz) = ((b.min[0] + b.max[0]) / 2.0, (b.min[2] + b.max[2]) / 2.0);
                if photo.is_some() {
                    yaw_at(f64::from(clock) * 0.002, [cx, b.max[1] + 1.4, cz])
                } else {
                    let bob = (wave(clock, 2200) - 0.5) * 0.24;
                    let a = core::f64::consts::TAU * f64::from(clock.rem_euclid(2600)) / 2600.0;
                    yaw_at(a, [cx, b.max[1] + 1.45 + bob, cz])
                }
            }
            Pose::Figure(k) => figure.matrix(usize::from(k), &self.parts)?,
            Pose::Foe(i, k) => {
                if world.slain >> i & 1 == 1 {
                    return None;
                }
                let mob = &course.mobs[usize::from(i)];
                let kind_at = match mob.kind {
                    Foe::Walker => 0,
                    Foe::Spike => 1,
                    Foe::Flyer => 2,
                };
                foes::pose(
                    mob,
                    &self.foe_moves[kind_at],
                    usize::from(i),
                    usize::from(k),
                    clock,
                )
            }
            Pose::Cloud(at) => {
                let wind = clock as f32 * 0.0007;
                t([at[0] + wind, at[1], at[2]])
            }
            Pose::Eye(built) => t([eye[0] - built[0], 0.0, eye[2] - built[2]]),
        })
    }

    /// The cloth of every flag the course has, as it waves at the world's
    /// clock: uploaded again each frame in the game, once in a photo.
    fn wave_flags(&mut self, world: &World, course: &Course, step: i32) -> Result<usize, VyError> {
        // In the game only a flag near the figure waves anew, and one at a
        // time, by turns when two are near; those far off keep their
        // cloth, and nobody sees the difference.
        let near = |i: usize| {
            let f = flag_foot(course, i);
            let (dx, dz) = (f[0] - world.pos[0], f[2] - world.pos[2]);
            dx * dx + dz * dz < 30.0 * 30.0
        };
        let flags: Vec<usize> = (0..course.slabs.len())
            .filter(|&i| course.slabs[i].check)
            .collect();
        let near_ones: Vec<usize> = flags.iter().copied().filter(|&i| near(i)).collect();
        let turn = (!near_ones.is_empty())
            .then(|| near_ones[step.rem_euclid(near_ones.len() as i32) as usize]);
        let mut made = 0;
        for i in flags {
            let at = self.cloth.iter().position(|c| usize::from(c.0) == i);
            if at.is_some() && self.photo.is_none() && turn != Some(i) {
                continue;
            }
            made += 1;
            if let Some(k) = at {
                let (_, it) = self.cloth.swap_remove(k);
                let _ = m3::drop_model(it.model);
            }
            let foot = flag_foot(course, i);
            let on = if self.photo.is_some() {
                i == 0
            } else {
                i == usize::from(world.check)
            };
            let cloth = models::flag_cloth(d3(foot), on, f64::from(world.clock_ms));
            let (model, triangles, centre, radius, _) = upload(&cloth)?;
            self.cloth.push((
                i as u16,
                Item {
                    model,
                    triangles,
                    centre,
                    radius,
                    mesh: material(None, 0.1),
                    pose: Pose::Still,
                    from: 1,
                    rank: 0,
                },
            ));
        }
        Ok(made)
    }
}

impl Default for Three {
    fn default() -> Self {
        Self::new()
    }
}

/// The tasks that build `course`, in order, each with about what it
/// costs: the sky and the sea, the platforms and their grass, the islands
/// only seen, the trees, the figure, the coins, the hearts, the foes, the
/// flags, the beacon, and in a photo the clouds.
fn plan(course: &Course, photo: bool) -> Vec<(Task, u64)> {
    let mut out = Vec::new();
    let bytes = |vertices: u64| vertices * 48 * FUEL_BYTE;
    out.push((Task::Sky, (FUEL_VERTEX + 48 * FUEL_BYTE) * 642));
    // Each band is `step` rows of quads; the last bands of SEA_BANDS may
    // have none.
    let step = 130u64.div_ceil(u64::from(SEA_BANDS));
    let band = (step + 1) * 257;
    for k in 0..130u64.div_ceil(step) as u8 {
        out.push((Task::Sea(k), FUEL_SEA_VERTEX * band + bytes(band)));
    }
    // A chunk of grass: its blades, or the chances drawn before them, or
    // a share of the flowers; the task comes back until the grass is done.
    let grass =
        |w: f32, d: f32, density: f32| ((w * d * density) as u64).min(GRASS_CHUNK as u64) * 3_500;
    let island = |out: &mut Vec<(Task, u64)>, land: Land, isle: models::Island| {
        for f in models::ISLAND_FACES {
            let (nu, nv) = isle.grid(f);
            let per_row = (FUEL_FACE_VERTEX + 48 * FUEL_BYTE) * nv as u64;
            let rows = (TASK_BUDGET / per_row).max(2) as usize;
            let mut u0 = 0;
            while u0 + 1 < nu {
                let u1 = (u0 + rows - 1).min(nu - 1);
                out.push((
                    Task::Rows(land, f as u8, u0 as u16, u1 as u16),
                    per_row * (u1 - u0 + 1) as u64,
                ));
                u0 = u1;
            }
        }
        // The rock's last step, normals and colours, is its dearest.
        out.push((
            Task::Rock(land),
            FUEL_ROCK_VERTEX * 19 * 65 / 3 + 19 * 65 * 48 * FUEL_BYTE,
        ));
    };
    let three = Three::new();
    for (i, s) in course.slabs.iter().enumerate() {
        let i16 = i as u16;
        match s.kind {
            Kind::Ground | Kind::Goal => island(
                &mut out,
                Land::Slab(i16),
                three.island(course, Land::Slab(i16)),
            ),
            Kind::Mover => {
                for k in 0..5 {
                    out.push((Task::Mover(i16, k), (FUEL_VERTEX + 48 * FUEL_BYTE) * 900));
                }
            }
            Kind::Spring => {
                for k in 0..3 {
                    out.push((Task::Spring(i16, k), (FUEL_VERTEX + 48 * FUEL_BYTE) * 900));
                }
            }
        }
    }
    for (i, s) in course.slabs.iter().enumerate() {
        if matches!(s.kind, Kind::Ground | Kind::Goal) {
            let density = if i == 0 { 500.0 } else { 160.0 };
            out.push((Task::Grass(Land::Slab(i as u16)), grass(s.w, s.d, density)));
        }
    }
    for (n, isle) in course.isles.iter().enumerate() {
        island(
            &mut out,
            Land::Isle(n as u16),
            three.island(course, Land::Isle(n as u16)),
        );
        if n < course.near_isles {
            out.push((
                Task::Grass(Land::Isle(n as u16)),
                grass(isle.w, isle.d, 45.0),
            ));
        }
    }
    for n in 0..course.trees.len() {
        for k in 0..4 {
            out.push((
                Task::Tree(n as u16, k),
                (FUEL_VERTEX + 48 * FUEL_BYTE) * 1_200,
            ));
        }
    }
    for k in 0..14u8 {
        out.push((Task::Part(k), (FUEL_VERTEX + 48 * FUEL_BYTE) * 900));
    }
    out.push((Task::Coin, (FUEL_VERTEX + 48 * FUEL_BYTE) * 400));
    out.push((Task::Heart, (FUEL_VERTEX + 48 * FUEL_BYTE) * 100));
    // A foe's part is a rounded block of some hundred vertices.
    for (kind_at, &kind) in FOES.iter().enumerate() {
        if course.mobs.iter().any(|m| m.kind == kind) {
            for k in 0..foes::parts(kind).len() {
                out.push((
                    Task::Foe(kind_at as u8, k as u8),
                    (FUEL_VERTEX + 48 * FUEL_BYTE) * 600,
                ));
            }
        }
    }
    for (i, s) in course.slabs.iter().enumerate() {
        if s.check {
            out.push((Task::Flag(i as u16), (FUEL_VERTEX + 48 * FUEL_BYTE) * 300));
        }
    }
    out.push((Task::Beacon, (FUEL_VERTEX + 48 * FUEL_BYTE) * 1_000));
    // The clouds the eye sees at the start (in a photo the facit's), and
    // the flags' cloth: built before the first frame is drawn, so that it
    // has only the game to do.
    let _ = photo;
    out.push((
        Task::Clouds,
        (FUEL_VERTEX + 48 * FUEL_BYTE) * 1_400 * CLOUD_CHUNK as u64,
    ));
    let flags = course.slabs.iter().filter(|s| s.check).count() as u64;
    out.push((Task::Cloth, CLOTH_FUEL * flags));
    out
}

/// The figure's parts as `models::robot` builds them, in its order: the
/// part's middle and half size there.
fn robot_part(name: &str) -> (V3, V3) {
    let body_y = 0.14 + 0.19;
    let head_y = 0.14 + 0.38 + 0.18;
    match name {
        "foot_l" => ([-0.13, 0.07, 0.0], [0.085, 0.07, 0.13]),
        "foot_r" => ([0.13, 0.07, 0.0], [0.085, 0.07, 0.13]),
        "body" => ([0.0, body_y, 0.0], [0.24, 0.19, 0.2]),
        "belt" => ([0.0, body_y - 0.02, 0.0], [0.247, 0.03, 0.207]),
        "pack" => ([0.0, 0.36, -0.26], [0.15, 0.13, 0.06]),
        "arm_l" => ([-0.295, body_y + 0.02, 0.0], [0.05, 0.12, 0.06]),
        "arm_r" => ([0.295, body_y + 0.02, 0.0], [0.05, 0.12, 0.06]),
        "head" => ([0.0, head_y, 0.0], [0.21, 0.18, 0.2]),
        "visor" => ([0.0, head_y + 0.02, 0.17], [0.16, 0.09, 0.04]),
        "eye_l" => ([-0.08, head_y + 0.025, 0.21], [0.032, 0.05, 0.01]),
        "eye_r" => ([0.08, head_y + 0.025, 0.21], [0.032, 0.05, 0.01]),
        "lamp" => ([0.0, 0.39, -0.325], [0.045, 0.045, 0.008]),
        // The antenna and the knob move with the head.
        _ => ([0.0, head_y, 0.0], [1.0, 1.0, 1.0]),
    }
}

/// The figure's parts, in `models::robot`'s order.
const LAMP: usize = 12;
/// The lamp's tint at the low of its beat: Hopp's orange over gold.
const LAMP_LOW: [f32; 3] = [
    0xF2 as f32 / 255.0,
    0x6B as f32 / 0xE9 as f32,
    0x3A as f32 / 0x9C as f32,
];

/// How the figure stands this frame: Hopp's `actors::figure` as matrices.
struct Figure {
    pos: V3,
    /// The way it faces: x across, z away.
    face: (f32, f32),
    hidden: bool,
    tall: f32,
    wide: f32,
    swing: f32,
    lift: f32,
    grounded: bool,
    open: f32,
}

impl Figure {
    fn of(world: &World, photo: Option<Photo>) -> Self {
        let grounded = world.ground.is_some();
        let (swing, lift) = if grounded {
            let speed2 = world.vel[0] * world.vel[0] + world.vel[2] * world.vel[2];
            let stride = if speed2 > 0.25 {
                (wave((world.stride * 1000.0) as i32, 1000) - 0.5) * 0.36
            } else {
                0.0
            };
            (stride, 0.0)
        } else {
            (-0.06, 0.07)
        };
        let face = match photo {
            // Turned half round, to the eye, as the facit's close view.
            Some(Photo::Near) => {
                let a = core::f64::consts::PI;
                (sin(a) as f32, cos(a) as f32)
            }
            _ => world.face,
        };
        let open = if photo.is_none() && world.clock_ms.rem_euclid(3400) < 130 {
            0.012
        } else {
            0.05
        };
        Figure {
            pos: world.pos,
            face,
            hidden: world.hurt_ms > 0 && world.hurt_ms / 90 % 2 == 0,
            tall: world.squash,
            wide: 1.0 + (1.0 - world.squash) * 0.5,
            swing,
            lift,
            grounded,
            open,
        }
    }

    /// Part `k`'s matrix: placed in the body's space as Hopp places it,
    /// turned the way the figure faces and put where it stands.
    fn matrix(&self, k: usize, parts: &[(V3, V3)]) -> Option<[f32; 12]> {
        if self.hidden {
            return None;
        }
        let (c0, _) = *parts.get(k)?;
        let (tall, wide, swing, lift) = (self.tall, self.wide, self.swing, self.lift);
        let body_y = 0.14 + 0.19 * tall;
        let head_y = 0.14 + 0.38 * tall + 0.18;
        let arm_x = 0.24 * wide + 0.055;
        let arm_y = body_y + 0.02 + if self.grounded { 0.0 } else { 0.1 };
        let dz = 0.2 * (wide - 1.0);
        // Where the part's middle goes and how it is sized, against how it
        // was built.
        let (c, s): (V3, V3) = match k {
            0 => ([-0.13 * wide, 0.07 + lift, swing], [wide, 1.0, 1.0]),
            1 => ([0.13 * wide, 0.07 + lift, -swing], [wide, 1.0, 1.0]),
            2 => ([0.0, body_y, 0.0], [wide, tall, wide]),
            3 => ([0.0, body_y - 0.02 * tall, 0.0], [wide, tall, wide]),
            4 => (
                [0.0, 0.14 + 0.22 * tall, -0.2 * wide - 0.06],
                [wide, tall, 1.0],
            ),
            5 => ([-arm_x, arm_y, -swing * 0.8], [1.0, tall, 1.0]),
            6 => ([arm_x, arm_y, swing * 0.8], [1.0, tall, 1.0]),
            7 => ([0.0, head_y, 0.0], [wide, 1.0, wide]),
            8 => ([0.0, head_y + 0.02, 0.17 + dz], [wide, 1.0, 1.0]),
            10 | 11 => {
                let side = if k == 10 { -1.0 } else { 1.0 };
                (
                    [side * 0.08 * wide, head_y + 0.025, 0.21 + dz],
                    [1.0, self.open / 0.05, 1.0],
                )
            }
            12 => (
                [0.0, 0.39 + 0.22 * (tall - 1.0), -0.325 - dz],
                [1.0, 1.0, 1.0],
            ),
            // 9 the antenna, 13 the knob: with the head.
            _ => ([c0[0], head_y, c0[2]], [1.0, 1.0, 1.0]),
        };
        // A = T(c) · S · T(-c0); then R(face), then T(pos).
        let a_t = [
            c[0] - s[0] * c0[0],
            c[1] - s[1] * c0[1],
            c[2] - s[2] * c0[2],
        ];
        let (fx, fz) = self.face;
        let r = [[fz, 0.0, fx], [0.0, 1.0, 0.0], [-fx, 0.0, fz]];
        let mut m = [0.0f32; 12];
        for row in 0..3 {
            for col in 0..3 {
                m[4 * row + col] = r[row][col] * s[col];
            }
            m[4 * row + 3] =
                r[row][0] * a_t[0] + r[row][1] * a_t[1] + r[row][2] * a_t[2] + self.pos[row];
        }
        Some(m)
    }
}

/// A yaw by `a` about y, then a move to `at`: `models::yaw_matrix`'s.
fn yaw_at(a: f64, at: V3) -> [f32; 12] {
    let (c, s) = (cos(a) as f32, sin(a) as f32);
    [c, 0.0, s, at[0], 0.0, 1.0, 0.0, at[1], -s, 0.0, c, at[2]]
}

/// A material as the models' `Material` of the facit has it.
fn material(image: Option<u16>, gloss: f32) -> m3::Mesh {
    let mut m = m3::Mesh::new(m3::Mesh::IDENTITY);
    m.image = image.map(ResourceId);
    m.gloss = gloss;
    m
}

/// `mesh` in models of at most 65 536 vertices, part by part (rule 1).
fn split(mesh: Mesh) -> Vec<Mesh> {
    let mut out = Vec::new();
    let mut chunk = Mesh::default();
    let mut n = 0;
    for part in mesh.parts {
        if n > 0 && n + part.p.len() > 65_536 {
            out.push(core::mem::take(&mut chunk));
            n = 0;
        }
        n += part.p.len();
        chunk.parts.push(part);
    }
    if n > 0 {
        out.push(chunk);
    }
    out
}

/// Uploads `mesh` (SPEC-D.5.1), its bytes written straight into one
/// buffer: its id, triangles, the sphere round it, and its bytes.
fn upload(mesh: &Mesh) -> Result<(ModelId, u32, V3, f32, u64), VyError> {
    let n: usize = mesh.parts.iter().map(|p| p.p.len()).sum();
    let k: usize = mesh.parts.iter().map(|p| 3 * p.i.len()).sum();
    let mut bytes = alloc::vec![0u8; 8 + 36 * n + 2 * k];
    let (head, rest) = bytes.split_at_mut(8);
    head[..4].copy_from_slice(&(n as u32).to_le_bytes());
    head[4..].copy_from_slice(&(k as u32).to_le_bytes());
    let (vertices, indices) = rest.split_at_mut(36 * n);
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    let mut out = vertices.chunks_exact_mut(36);
    let mut idx = indices.chunks_exact_mut(2);
    let mut base = 0u32;
    for part in &mesh.parts {
        for v in 0..part.p.len() {
            let (p, nn, uv, c) = (part.p[v], part.n[v], part.uv[v], part.c[v]);
            for a in 0..3 {
                if p[a] < lo[a] {
                    lo[a] = p[a];
                }
                if p[a] > hi[a] {
                    hi[a] = p[a];
                }
            }
            // A vertex's 36 bytes made on the stack and copied in one go:
            // a page counts its fuel, and four bytes at a time cost several
            // times as much.
            let w = |x: f32| x.to_le_bytes();
            let (a, b, cc, d, e, f, g, h) = (
                w(p[0]),
                w(p[1]),
                w(p[2]),
                w(nn[0]),
                w(nn[1]),
                w(nn[2]),
                w(uv[0]),
                w(uv[1]),
            );
            let bytes: [u8; 36] = [
                a[0],
                a[1],
                a[2],
                a[3],
                b[0],
                b[1],
                b[2],
                b[3],
                cc[0],
                cc[1],
                cc[2],
                cc[3],
                d[0],
                d[1],
                d[2],
                d[3],
                e[0],
                e[1],
                e[2],
                e[3],
                f[0],
                f[1],
                f[2],
                f[3],
                g[0],
                g[1],
                g[2],
                g[3],
                h[0],
                h[1],
                h[2],
                h[3],
                colour_byte(c[0]),
                colour_byte(c[1]),
                colour_byte(c[2]),
                0,
            ];
            if let Some(dst) = out.next() {
                dst.copy_from_slice(&bytes);
            }
        }
        for t in &part.i {
            for &i in t {
                if let Some(d) = idx.next() {
                    d.copy_from_slice(&((base + i) as u16).to_le_bytes());
                }
            }
        }
        base += part.p.len() as u32;
    }
    let centre: V3 = core::array::from_fn(|a| (lo[a] + hi[a]) / 2.0);
    // The farthest corner of the box: a sphere round all of it.
    let e: V3 = core::array::from_fn(|a| (hi[a] - lo[a]) / 2.0);
    let radius = sqrtf(e[0] * e[0] + e[1] * e[1] + e[2] * e[2]);
    let id = m3::upload(&bytes)?;
    Ok((id, (k / 3) as u32, centre, radius, bytes.len() as u64))
}

/// The eye, and how it sees: as `SCENE` has it (SPEC-D.6.1).
pub struct Eye {
    pub at: V3,
    /// Sine and cosine of how far it looks down.
    pub tilt: (f32, f32),
    /// How far it is turned about y.
    pub yaw: f32,
    pub focal: f32,
    pub centre: [f32; 2],
    /// The game's eye, when this is a photo's: the sea, the sky and the
    /// shadow area stay where the game's would be.
    pub offset: V3,
}

impl Eye {
    /// Hopp's eye over `cam` in a window of `w` x `h`.
    pub fn hopp(cam: V3, w: f32, h: f32) -> Self {
        Eye {
            at: [
                cam[0],
                cam[1] + crate::LOOK_UP + crate::EYE_UP,
                cam[2] + crate::LOOK_AHEAD - crate::EYE_BACK,
            ],
            tilt: (TILT_SIN, TILT_COS),
            yaw: 0.0,
            focal: 1.07 * h.min(w * 0.85),
            centre: [w / 2.0, h * 0.52],
            offset: [0.0; 3],
        }
    }

    /// The facit's close view (`tools/koncept3d/modeller.py`), with the
    /// game's eye `game` for the sea, the sky and the shadows.
    pub fn near(game: &Eye) -> Self {
        let at = [0.8, 1.15, -3.7];
        Eye {
            at,
            tilt: (0.208, 0.978),
            yaw: -0.288,
            focal: game.focal,
            centre: game.centre,
            offset: [at[0] - game.at[0], at[1] - game.at[1], at[2] - game.at[2]],
        }
    }
}

/// The view matrix of `eye`: `R = Rx(tilt) · Ry(yaw)`, `t = -R · eye`, as
/// `tools/koncept3d/rendera.py` has it.
fn view_matrix(eye: &Eye) -> [f32; 12] {
    let (s, c) = eye.tilt;
    let (cy, sy) = (cosf(eye.yaw), sinf(eye.yaw));
    let ry = [[cy, 0.0, -sy], [0.0, 1.0, 0.0], [sy, 0.0, cy]];
    let rx = [[1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c]];
    let mut r = [[0.0f32; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            r[i][j] = rx[i][0] * ry[0][j] + rx[i][1] * ry[1][j] + rx[i][2] * ry[2][j];
        }
    }
    let e = eye.at;
    let t: V3 = core::array::from_fn(|i| -(r[i][0] * e[0] + r[i][1] * e[1] + r[i][2] * e[2]));
    [
        r[0][0], r[0][1], r[0][2], t[0], r[1][0], r[1][1], r[1][2], t[1], r[2][0], r[2][1],
        r[2][2], t[2],
    ]
}

/// The eye's four sides and its near and far ends, in the eye.
struct Frustum {
    view: [f32; 12],
    /// Per side: the plane's normal in the eye (x, y, z), unit length.
    sides: [[f32; 3]; 4],
}

impl Frustum {
    fn new(view: &[f32; 12], focal: f32, centre: [f32; 2], w: f32, h: f32) -> Self {
        let unit = |v: [f32; 3]| {
            let l = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
            [v[0] / l, v[1] / l, v[2] / l]
        };
        // x = cx + focal·ex/ez lies in [0, w]: -focal·ex - cx·ez ≤ 0 and
        // focal·ex - (w - cx)·ez ≤ 0; y = cy - focal·ey/ez in [0, h].
        let (cx, cy) = (centre[0], centre[1]);
        Frustum {
            view: *view,
            sides: [
                unit([-focal, 0.0, -cx]),
                unit([focal, 0.0, -(w - cx)]),
                unit([0.0, focal, -cy]),
                unit([0.0, -focal, -(h - cy)]),
            ],
        }
    }

    /// The sphere round `c` in the world, `radius`, may be seen.
    fn sees_at(&self, c: V3, radius: f32) -> bool {
        let v = &self.view;
        let e: V3 = core::array::from_fn(|r| {
            v[4 * r] * c[0] + v[4 * r + 1] * c[1] + v[4 * r + 2] * c[2] + v[4 * r + 3]
        });
        let r = radius + 0.01;
        if e[2] + r < NEAR || e[2] - r > FAR {
            return false;
        }
        self.sides
            .iter()
            .all(|n| n[0] * e[0] + n[1] * e[1] + n[2] * e[2] <= r)
    }

    /// The sphere `centre`, `radius` of a model posed by `m` may be seen.
    fn sees(&self, m: &[f32; 12], centre: V3, radius: f32) -> bool {
        let apply = |m: &[f32; 12], p: V3| -> V3 {
            core::array::from_fn(|r| {
                m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
            })
        };
        let scale = (0..3)
            .map(|c| sqrtf(m[c] * m[c] + m[4 + c] * m[4 + c] + m[8 + c] * m[8 + c]))
            .fold(0.0f32, f32::max);
        let r = radius * scale.max(1.0) + 0.01;
        let e = apply(&self.view, apply(m, centre));
        if e[2] + r < NEAR || e[2] - r > FAR {
            return false;
        }
        self.sides
            .iter()
            .all(|n| n[0] * e[0] + n[1] * e[1] + n[2] * e[2] <= r)
    }
}

/// The space the sun's shadow map covers (SPEC-D.7.5): ±26 across and
/// ±80 along the sun round the shadow area's middle.
struct SunBox {
    axes: [[f32; 3]; 3],
    centre: V3,
}

impl SunBox {
    fn new(sun_dir: [f32; 3], centre: V3) -> Self {
        let unit = |v: [f32; 3]| {
            let l = sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
            if l > 0.0 {
                [v[0] / l, v[1] / l, v[2] / l]
            } else {
                [1.0, 0.0, 0.0]
            }
        };
        let fwd = unit(sun_dir.map(|v| -v));
        let right = unit([-fwd[2], 0.0, fwd[0]]);
        let up = [
            right[1] * fwd[2] - right[2] * fwd[1],
            right[2] * fwd[0] - right[0] * fwd[2],
            right[0] * fwd[1] - right[1] * fwd[0],
        ];
        SunBox {
            axes: [right, up, fwd],
            centre,
        }
    }

    /// The sphere round `c` in the world, `radius`, reaches into the box.
    fn holds_at(&self, c: V3, radius: f32) -> bool {
        let r = radius + 0.01;
        let d = [
            c[0] - self.centre[0],
            c[1] - self.centre[1],
            c[2] - self.centre[2],
        ];
        let reach = [SHADOW_RADIUS, SHADOW_RADIUS, SHADOW_REACH];
        (0..3).all(|k| {
            let a = self.axes[k];
            (a[0] * d[0] + a[1] * d[1] + a[2] * d[2]).abs() <= reach[k] + r
        })
    }

    /// The sphere `centre`, `radius` of a model posed by `m` reaches into
    /// the box.
    fn holds(&self, m: &[f32; 12], centre: V3, radius: f32) -> bool {
        let c: V3 = core::array::from_fn(|r| {
            m[4 * r] * centre[0]
                + m[4 * r + 1] * centre[1]
                + m[4 * r + 2] * centre[2]
                + m[4 * r + 3]
        });
        let scale = (0..3)
            .map(|k| sqrtf(m[k] * m[k] + m[4 + k] * m[4 + k] + m[8 + k] * m[8 + k]))
            .fold(0.0f32, f32::max);
        let r = radius * scale.max(1.0) + 0.01;
        let d = [
            c[0] - self.centre[0],
            c[1] - self.centre[1],
            c[2] - self.centre[2],
        ];
        let reach = [SHADOW_RADIUS, SHADOW_RADIUS, SHADOW_REACH];
        (0..3).all(|k| {
            let a = self.axes[k];
            (a[0] * d[0] + a[1] * d[1] + a[2] * d[2]).abs() <= reach[k] + r
        })
    }
}

/// A cloud the eye sees: its cell, where it is without the wind, its size,
/// its seed and its detail.
struct CloudAt {
    cell: (i32, i32),
    at: V3,
    size: f32,
    seed: u32,
    sub: usize,
}

/// The clouds `scene::clouds` in Hopp places in view of `eye` at
/// `clock_ms`, as `tools/koncept3d/dump.rs` wrote them for the facit: the
/// near ones finer.
fn cloud_cells(clock_ms: i32, eye: V3, fine: bool) -> Vec<CloudAt> {
    let (w, h) = (1280.0f32, 800.0f32);
    let focal = 1.07 * h.min(w * 0.85);
    let centre_y = h * 0.52;
    let wind = clock_ms as f32 * 0.0007;
    let high = eye[1] - CLOUD_Y;
    let s = (centre_y - h) / focal;
    let near = high * (TILT_COS + s * TILT_SIN) / (TILT_SIN - s * TILT_COS);
    let first = floorf((eye[2] + near - CELL) / CELL) as i32;
    let last = floorf((eye[2] + 170.0) / CELL) as i32;
    let mut out = Vec::new();
    for j in (first..=last).rev() {
        let dz = (j as f32 + 0.5) * CELL - eye[2];
        let ez = (dz * TILT_COS + high * TILT_SIN).max(1.0);
        let halfw = w * 0.5 * ez / focal + 12.0;
        let mid = eye[0] - wind;
        let from = floorf((mid - halfw) / CELL) as i32;
        let to = floorf((mid + halfw) / CELL) as i32;
        for i in from..=to {
            let n = grid(i, j, 0xC1);
            if part(n, 0) >= CLOUD_SHARE {
                continue;
            }
            // Where it is without the wind: the facit's place is this plus
            // the wind, in `f32`, as dump.rs added it.
            let x = (i as f32 + 0.2 + 0.6 * part(n, 8)) * CELL;
            let at = [
                x,
                CLOUD_Y + (part(n, 16) - 0.5) * 4.0,
                (j as f32 + 0.2 + 0.6 * part(n, 24)) * CELL,
            ];
            let size = 5.0 + 5.0 * part(n, 12);
            // How near, as the script read it (only a photo asks).
            let sub = if fine && d(at[2]) - d(eye[2]) < 45.0 {
                2
            } else {
                1
            };
            out.push(CloudAt {
                cell: (i, j),
                at,
                size,
                seed: n,
                sub,
            });
        }
    }
    out
}

/// The facit's clouds seen from `eye` at `clock_ms`: where each is with
/// the wind, its size and its seed (`tools/koncept3d/dump.rs`).
#[cfg(test)]
pub fn facit_clouds(clock_ms: i32, eye: V3) -> Vec<(V3, f32, u32)> {
    let wind = clock_ms as f32 * 0.0007;
    cloud_cells(clock_ms, eye, true)
        .into_iter()
        .map(|c| ([c.at[0] + wind, c.at[1], c.at[2]], c.size, c.seed))
        .collect()
}

/// A number of the square (`i`, `j`) of a grid that looks drawn by
/// chance; `salt` tells the grids apart (Hopp's `scene::grid`).
fn grid(i: i32, j: i32, salt: u32) -> u32 {
    hash((i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA6B) ^ salt)
}

/// Eight bits of `n` as a number from 0 up to 1.
fn part(n: u32, shift: u32) -> f32 {
    (n >> shift & 0xFF) as f32 / 256.0
}

/// Where the flag of platform `i` stands (Hopp's `scene::flag_foot`).
fn flag_foot(c: &Course, i: usize) -> V3 {
    let s = &c.slabs[i];
    [s.x - s.w / 2.0 + 0.5, s.top, s.z + s.d / 2.0 - 0.5]
}

/// How deep the rock under platform `i` goes, as Hopp has it.
fn keel_of(c: &Course, i: usize) -> f32 {
    let s = &c.slabs[i];
    let b = c.box_of(i, 0);
    let under = match s.kind {
        Kind::Ground | Kind::Goal => 0.55 + 0.7 * s.w.min(s.d),
        Kind::Mover => 1.25,
        Kind::Spring => 0.0,
    };
    let full_min = b.min[1] - under;
    b.min[1] - full_min
}

/// Where the eye is at the start of `course`: over the figure's first
/// place.
fn start_eye(_course: &Course) -> V3 {
    let cam = [0.0f32, 0.0, -1.0];
    [
        cam[0],
        cam[1] + crate::LOOK_UP + crate::EYE_UP,
        cam[2] + crate::LOOK_AHEAD - crate::EYE_BACK,
    ]
}

#[cfg(test)]
impl Three {
    /// Triangles of what is built, by kind of pose and level: for tests.
    pub fn census(&self) -> std::vec::Vec<(std::string::String, u32, usize)> {
        let mut out: std::vec::Vec<(std::string::String, u32, usize)> = std::vec::Vec::new();
        for it in self.items.iter().chain(self.clouds.iter().map(|c| &c.2)) {
            let key = {
                let p = format!("{:?}", it.pose);
                let k = p.split('(').next().unwrap_or("").to_string();
                format!("{k} from {} rank {}", it.from, it.rank)
            };
            match out.iter_mut().find(|e| e.0 == key) {
                Some(e) => {
                    e.1 += it.triangles;
                    e.2 += 1;
                }
                None => out.push((key, it.triangles, 1)),
            }
        }
        out.push((
            "cloth".into(),
            self.cloth.iter().map(|c| c.1.triangles).sum(),
            self.cloth.len(),
        ));
        out
    }
}
