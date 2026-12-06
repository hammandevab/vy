//! The game seen through the 3D layer (ABI 1.1, SPEC appendix D), from
//! the player's own eye.
//!
//! The page builds its models one a frame when it begins (the map it is
//! on first, then the others) and draws every frame: the sky, the floor
//! and the solids of the map, each painted with an image of the package,
//! the other figures with their limbs placed for how they walk and aim,
//! the weapon in the player's hands, and what shots leave behind. The sun
//! casts shadows; the fog hides the far end of the world.

use crate::client::{Client, Tracer, TEAMS};
use crate::math::{cos, mul, shift, sin, sized, turn_x, turn_y, M34, V3};
use crate::models::{self, part, Lay};
use arena_rules::maps::{self, look, MAPS};
use arena_rules::wire::flag;
use arena_rules::{weapons, Phase, SLOTS};
use vy_sdk::m3::{self, Mesh, Model, ModelId, Scene};
use vy_sdk::prelude::*;

const TAU: f32 = core::f32::consts::TAU;

/// The package's images, by resource number (the manifest's order).
pub mod image {
    pub const ASPHALT: u16 = 1;
    pub const COBBLE: u16 = 2;
    pub const SAND: u16 = 3;
    pub const CONCRETE: u16 = 4;
    pub const BRICK: u16 = 5;
    pub const CRATE: u16 = 6;
    pub const CONTAINER: u16 = 7;
    pub const SANDSTONE: u16 = 8;
    pub const PLASTER: u16 = 9;
    pub const ROOF: u16 = 10;
    pub const METAL: u16 = 11;
    pub const SKY: u16 = 12;
    pub const CLOTH: u16 = 13;
}

/// How a look is painted: its image, how the image lies, its tint and
/// its gloss.
fn paint(l: u8) -> (u16, Lay, [f32; 3], f32) {
    match l {
        look::CONCRETE => (image::CONCRETE, Lay::World { tile: 3.2 }, [1.0; 3], 0.05),
        look::BRICK => (image::BRICK, Lay::World { tile: 2.0 }, [1.0; 3], 0.04),
        look::CRATE => (image::CRATE, Lay::Each, [1.0; 3], 0.08),
        look::CONTAINER_BLUE => (
            image::CONTAINER,
            Lay::World { tile: 2.6 },
            [0.42, 0.6, 0.92],
            0.35,
        ),
        look::CONTAINER_RED => (
            image::CONTAINER,
            Lay::World { tile: 2.6 },
            [0.92, 0.4, 0.3],
            0.35,
        ),
        look::SANDSTONE => (image::SANDSTONE, Lay::World { tile: 3.2 }, [1.0; 3], 0.04),
        look::PLASTER => (image::PLASTER, Lay::World { tile: 3.0 }, [1.0; 3], 0.04),
        look::ROOF => (image::ROOF, Lay::World { tile: 2.0 }, [1.0; 3], 0.3),
        _ => (image::METAL, Lay::World { tile: 1.2 }, [1.0; 3], 0.55),
    }
}

/// The light and the air of a theme.
struct Weather {
    floor: u16,
    floor_tint: V3,
    sun_dir: V3,
    sun: V3,
    sky: V3,
    ground: V3,
    fog: V3,
    fog_start: f32,
    fog_full: f32,
    fog_most: f32,
    sky_tint: V3,
}

fn weather(theme: u8) -> Weather {
    match theme {
        // The harbour: a cool, clear morning.
        0 => Weather {
            floor: image::ASPHALT,
            floor_tint: [1.0; 3],
            sun_dir: [-0.42, 0.74, 0.52],
            sun: [1.08, 1.02, 0.94],
            sky: [0.44, 0.5, 0.6],
            ground: [0.24, 0.23, 0.22],
            fog: [0.72, 0.78, 0.85],
            fog_start: 28.0,
            fog_full: 120.0,
            fog_most: 0.85,
            sky_tint: [0.95, 1.0, 1.05],
        },
        // The town: a warm afternoon, the sun lower.
        1 => Weather {
            floor: image::COBBLE,
            floor_tint: [1.0; 3],
            sun_dir: [0.52, 0.55, -0.62],
            sun: [1.18, 1.02, 0.84],
            sky: [0.46, 0.47, 0.55],
            ground: [0.3, 0.25, 0.2],
            fog: [0.86, 0.8, 0.72],
            fog_start: 30.0,
            fog_full: 130.0,
            fog_most: 0.75,
            sky_tint: [1.06, 0.98, 0.9],
        },
        // The ruins: the sun high and hard.
        _ => Weather {
            floor: image::SAND,
            floor_tint: [0.82, 0.8, 0.78],
            sun_dir: [-0.3, 0.88, -0.32],
            sun: [1.3, 1.16, 0.96],
            sky: [0.5, 0.48, 0.44],
            ground: [0.44, 0.36, 0.25],
            fog: [0.93, 0.85, 0.72],
            fog_start: 34.0,
            fog_full: 140.0,
            fog_most: 0.75,
            sky_tint: [1.1, 1.0, 0.86],
        },
    }
}

/// A model the page has built: not yet, built and empty (a look no solid
/// of a map has), or uploaded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Up {
    Not,
    Empty,
    Is(ModelId),
}

impl Up {
    fn id(self) -> Option<ModelId> {
        match self {
            Up::Is(id) => Some(id),
            _ => None,
        }
    }
    fn done(self) -> bool {
        self != Up::Not
    }
}

/// What the page has uploaded: for each map its floor, its ground beyond
/// the fence and a model for each look; and the shapes every map shares.
pub struct Three {
    looks: [[Up; look::LOOKS]; MAPS.len()],
    floors: [Up; MAPS.len()],
    outskirts: [Up; MAPS.len()],
    dome: Up,
    parts: [Up; part::PARTS],
    arms: [Up; weapons::WEAPONS.len()],
    hands: Up,
    cube: Up,
    flash: Up,
    /// Models built so far, out of all.
    pub built: usize,
}

/// Every model the page builds, in the order it builds them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Job {
    Floor(usize),
    Outskirts(usize),
    Look(usize, u8),
    Dome,
    Part(usize),
    Arm(u8),
    Hands,
    Cube,
    Flash,
}

/// All the jobs, the map `first` first.
fn jobs(first: usize) -> impl Iterator<Item = Job> {
    let maps = (0..MAPS.len()).map(move |k| (first + k) % MAPS.len());
    let shared = [Job::Dome, Job::Cube, Job::Flash, Job::Hands]
        .into_iter()
        .chain((0..part::PARTS).map(Job::Part))
        .chain((0..weapons::WEAPONS.len() as u8).map(Job::Arm));
    let map_jobs = maps.flat_map(|k| {
        [Job::Floor(k), Job::Outskirts(k)]
            .into_iter()
            .chain((0..look::LOOKS as u8).map(move |l| Job::Look(k, l)))
    });
    // The first map's own, then what every map needs, then the others.
    let mut first_map: alloc::vec::Vec<Job> = map_jobs.collect();
    let rest = first_map.split_off(2 + look::LOOKS);
    first_map.into_iter().chain(shared).chain(rest)
}

impl Default for Three {
    fn default() -> Self {
        Self::new()
    }
}

impl Three {
    pub fn new() -> Three {
        Three {
            looks: [[Up::Not; look::LOOKS]; MAPS.len()],
            floors: [Up::Not; MAPS.len()],
            outskirts: [Up::Not; MAPS.len()],
            dome: Up::Not,
            parts: [Up::Not; part::PARTS],
            arms: [Up::Not; weapons::WEAPONS.len()],
            hands: Up::Not,
            cube: Up::Not,
            flash: Up::Not,
            built: 0,
        }
    }

    /// How many models there are to build.
    pub fn total() -> usize {
        jobs(0).count()
    }

    fn slot(&mut self, job: Job) -> &mut Up {
        match job {
            Job::Floor(k) => &mut self.floors[k],
            Job::Outskirts(k) => &mut self.outskirts[k],
            Job::Look(k, l) => &mut self.looks[k][usize::from(l)],
            Job::Dome => &mut self.dome,
            Job::Part(p) => &mut self.parts[p],
            Job::Arm(a) => &mut self.arms[usize::from(a)],
            Job::Hands => &mut self.hands,
            Job::Cube => &mut self.cube,
            Job::Flash => &mut self.flash,
        }
    }

    fn done(&self, job: Job) -> bool {
        let up = match job {
            Job::Floor(k) => self.floors[k],
            Job::Outskirts(k) => self.outskirts[k],
            Job::Look(k, l) => self.looks[k][usize::from(l)],
            Job::Dome => self.dome,
            Job::Part(p) => self.parts[p],
            Job::Arm(a) => self.arms[usize::from(a)],
            Job::Hands => self.hands,
            Job::Cube => self.cube,
            Job::Flash => self.flash,
        };
        up.done()
    }

    /// Whether everything the map `k` is drawn with is uploaded.
    pub fn ready(&self, k: usize) -> bool {
        jobs(k)
            .take(2 + look::LOOKS + 4 + part::PARTS + weapons::WEAPONS.len())
            .all(|j| self.done(j))
    }

    /// Build and upload the next model the map `first` needs, or any
    /// other; false when there is nothing left.
    pub fn build(&mut self, first: usize) -> Result<bool, VyError> {
        let Some(job) = jobs(first).find(|j| !self.done(*j)) else {
            return Ok(false);
        };
        let model: Model = match job {
            Job::Floor(k) => {
                let map = &MAPS[k];
                models::floor(models::metres(map.hx), models::metres(map.hy), 4.0, 4.0)
            }
            Job::Outskirts(k) => {
                let map = &MAPS[k];
                models::outskirts(
                    models::metres(map.hx) + 2.0,
                    models::metres(map.hy) + 2.0,
                    170.0,
                    4.0,
                )
            }
            Job::Look(k, l) => models::solids(MAPS[k].solids, l, paint(l).1),
            Job::Dome => models::dome(150.0, 24, 7),
            Job::Part(p) => models::figure_part(p),
            Job::Arm(a) => models::weapon(a),
            Job::Hands => models::hands(),
            Job::Cube => models::cube(),
            Job::Flash => models::flash(),
        };
        // A look no solid of the map has is an empty model: none is
        // uploaded.
        let up = if model.triangles() == 0 {
            Up::Empty
        } else {
            Up::Is(m3::upload(&model.to_bytes())?)
        };
        *self.slot(job) = up;
        self.built += 1;
        Ok(true)
    }
}

/// The eye: where it is, which way it looks and how wide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Eye {
    pub at: V3,
    /// Radians: turned right from +z, and up.
    pub yaw: f32,
    pub pitch: f32,
    pub focal: f32,
    pub centre: [f32; 2],
}

impl Eye {
    /// Right, up and ahead, in the world.
    pub fn axes(&self) -> (V3, V3, V3) {
        let (sy, cy) = (sin(self.yaw), cos(self.yaw));
        let (sp, cp) = (sin(self.pitch), cos(self.pitch));
        let ahead = [sy * cp, sp, cy * cp];
        let right = [cy, 0.0, -sy];
        let up = [
            ahead[1] * right[2] - ahead[2] * right[1],
            ahead[2] * right[0] - ahead[0] * right[2],
            ahead[0] * right[1] - ahead[1] * right[0],
        ];
        (right, up, ahead)
    }

    /// World to eye.
    pub fn view(&self) -> M34 {
        let (r, u, a) = self.axes();
        let p = self.at;
        let dot = |v: V3| v[0] * p[0] + v[1] * p[1] + v[2] * p[2];
        [
            r[0],
            r[1],
            r[2],
            -dot(r),
            u[0],
            u[1],
            u[2],
            -dot(u),
            a[0],
            a[1],
            a[2],
            -dot(a),
        ]
    }

    /// Eye to world: what is placed in front of the eye.
    pub fn world(&self) -> M34 {
        let (r, u, a) = self.axes();
        let p = self.at;
        [
            r[0], u[0], a[0], p[0], r[1], u[1], a[1], p[1], r[2], u[2], a[2], p[2],
        ]
    }
}

/// A team's colour for clothes, 0–2 a channel.
pub fn team_tint(team: u8) -> V3 {
    if team == 0 {
        [0.36, 0.52, 0.98]
    } else {
        [0.98, 0.42, 0.32]
    }
}

/// A team's colour for the screen.
pub fn team_colour(team: u8) -> Color {
    if team == 0 {
        Color::rgb(0x6C, 0x9C, 0xFF)
    } else {
        Color::rgb(0xFF, 0x7A, 0x5C)
    }
}

/// A team's name.
pub fn team_name(team: u8) -> &'static str {
    TEAMS[usize::from(team.min(1))]
}

fn yaw_radians(yaw: u16) -> f32 {
    f32::from(yaw) / 65_536.0 * TAU
}

/// What the scene is drawn from, besides the client.
pub struct View {
    pub eye: Eye,
    /// The page's clock and the room's.
    pub now: i64,
    pub room: i64,
    /// How far the player's figure has walked, for the bob of the weapon.
    pub stride: f32,
    /// The weapon is being raised (0..1) or lowered for a reload.
    pub raise: f32,
}

impl Three {
    /// Draw the scene: the 3D part of the frame. It comes first in the
    /// list (SPEC-D.4.2).
    pub fn draw(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let k = usize::from(c.world.map) % MAPS.len();
        let map = &MAPS[k];
        let w = weather(map.theme);
        let eye = &v.eye;
        let ahead = eye.axes().2;
        let clear = [w.fog[0].min(1.0), w.fog[1].min(1.0), w.fog[2].min(1.0)];
        let len = libm::sqrtf(
            w.sun_dir[0] * w.sun_dir[0] + w.sun_dir[1] * w.sun_dir[1] + w.sun_dir[2] * w.sun_dir[2],
        );
        f.scene(&Scene {
            view: eye.view(),
            focal: eye.focal,
            centre: eye.centre,
            near: 0.03,
            far: 170.0,
            sun_dir: [w.sun_dir[0] / len, w.sun_dir[1] / len, w.sun_dir[2] / len],
            sun: w.sun,
            sky: w.sky,
            ground: w.ground,
            fog: w.fog,
            fog_start: w.fog_start,
            fog_full: w.fog_full,
            fog_most: w.fog_most,
            shadow_centre: [
                eye.at[0] + ahead[0] * 12.0,
                0.0,
                eye.at[2] + ahead[2] * 12.0,
            ],
            shadow_radius: 30.0,
            shadow_reach: 60.0,
            clear,
        })?;
        let mesh = |f: &mut Frame, up: Up, m: Mesh| -> Result<(), VyError> {
            match up.id() {
                Some(id) => f.mesh(id, &m),
                None => Ok(()),
            }
        };

        // The sky around the eye, unlit, then the ground.
        let mut sky = Mesh::new(shift([eye.at[0], 0.0, eye.at[2]]));
        sky.image = Some(ResourceId(image::SKY));
        sky.tint = w.sky_tint;
        sky.unlit = true;
        sky.casts = false;
        sky.receives = false;
        mesh(f, self.dome, sky)?;
        let mut out = Mesh::new(Mesh::IDENTITY);
        out.image = Some(ResourceId(w.floor));
        out.tint = [0.82, 0.82, 0.82];
        out.casts = false;
        mesh(f, self.outskirts[k], out)?;
        let mut floor = Mesh::new(Mesh::IDENTITY);
        floor.image = Some(ResourceId(w.floor));
        floor.tint = w.floor_tint;
        floor.casts = false;
        floor.gloss = 0.04;
        mesh(f, self.floors[k], floor)?;
        for l in 0..look::LOOKS as u8 {
            let (img, _, tint, gloss) = paint(l);
            let mut m = Mesh::new(Mesh::IDENTITY);
            m.image = Some(ResourceId(img));
            m.tint = tint;
            m.gloss = gloss;
            mesh(f, self.looks[k][usize::from(l)], m)?;
        }

        // The other figures.
        for i in 0..SLOTS {
            let fig = &c.world.fig[i];
            if !fig.present || i == usize::from(c.you) {
                continue;
            }
            // Those put out this round lie where they fell; before a round
            // nobody lies.
            if !fig.alive() && c.world.phase == Phase::Freeze {
                continue;
            }
            self.figure(f, c, i, v)?;
        }

        // What shots leave: marks, puffs, tracers, flashes.
        for k in &c.marks {
            let age = (v.now - k.since) as f32;
            let (size, tint) = if k.blood {
                (0.08 + age / 220.0 * 0.25, [0.7, 0.05, 0.04])
            } else {
                (0.07, [0.07, 0.07, 0.07])
            };
            let mut m = Mesh::new(mul(&shift(k.at), &sized([size, size, size])));
            m.tint = tint;
            m.unlit = true;
            m.casts = false;
            m.receives = false;
            mesh(f, self.cube, m)?;
        }
        for t in &c.tracers {
            if let Some(mat) = tracer(t) {
                let mut m = Mesh::new(mat);
                m.tint = [2.0, 1.75, 1.1];
                m.unlit = true;
                m.casts = false;
                m.receives = false;
                mesh(f, self.cube, m)?;
            }
        }

        // The player's own weapon, last: in front of everything near.
        if c.alive() {
            self.held(f, c, v)?;
        }
        Ok(())
    }

    /// Figure `i`: its limbs placed for how it walks, aims and stands.
    fn figure(&self, f: &mut Frame, c: &Client, i: usize, v: &View) -> Result<(), VyError> {
        let fig = &c.world.fig[i];
        let at = c.drawn(i, v.room);
        let yaw = yaw_radians(fig.yaw);
        let pitch = f32::from(fig.pitch) / 65_536.0 * TAU;
        let tint = team_tint(fig.team());
        let alive = fig.alive();
        // How far through a stride: from the room's clock and its speed.
        let d = fig.course.d;
        let moving = d != (0, 0) && alive;
        let (dx, dz) = (d.0 as f32, d.1 as f32);
        let speed = libm::sqrtf(dx * dx + dz * dz) / 64.0;
        let phase = if moving {
            (v.room as f32 * speed / 1000.0) * 1.4
        } else {
            0.0
        };
        let swing = if moving { sin(phase) * 0.55 } else { 0.0 };
        let base = if alive {
            mul(&shift([at[0], 0.0, at[1]]), &turn_y(yaw))
        } else {
            // On its back: turned about its own forward axis, low.
            mul(
                &mul(&shift([at[0], 0.18, at[1]]), &turn_y(yaw)),
                &mul(&turn_x(-TAU / 4.0), &shift([0.0, -0.9, 0.0])),
            )
        };
        let draw = |f: &mut Frame, p: usize, m: M34, cloth: bool| -> Result<(), VyError> {
            let Some(id) = self.parts[p].id() else {
                return Ok(());
            };
            let mut mesh = Mesh::new(mul(&base, &m));
            if cloth {
                mesh.image = Some(ResourceId(image::CLOTH));
                mesh.tint = tint;
            }
            mesh.gloss = 0.08;
            f.mesh(id, &mesh)
        };
        let hips = [0.0, 0.93, 0.0];
        draw(f, part::HIPS, shift(hips), true)?;
        // Legs from the hips: thighs swing, shins bend behind.
        for (side, s) in [(-1.0f32, 1.0f32), (1.0, -1.0)] {
            let a = swing * s;
            let knee = (sin(phase + if s > 0.0 { 0.0 } else { TAU / 2.0 }).max(0.0)) * 0.7;
            let hip = mul(&shift([0.11 * side, 0.9, 0.0]), &turn_x(-a));
            draw(f, part::THIGH, hip, true)?;
            let shin = mul(&mul(&hip, &shift([0.0, -0.43, 0.0])), &turn_x(knee));
            draw(f, part::SHIN, shin, true)?;
        }
        // The upper body leans with the aim.
        let chest = mul(&shift([0.0, 0.94, 0.0]), &turn_x(-pitch * 0.25));
        draw(f, part::TORSO, chest, true)?;
        let head = mul(&mul(&chest, &shift([0.0, 0.6, 0.0])), &turn_x(-pitch * 0.6));
        draw(f, part::HEAD, head, false)?;
        // Arms hold the weapon forward, along the aim.
        let aim = mul(&chest, &turn_x(-pitch * 0.75));
        let right = mul(&mul(&aim, &shift([0.24, 0.5, 0.0])), &turn_x(-1.25));
        let left = mul(
            &mul(&aim, &shift([-0.24, 0.5, 0.0])),
            &mul(&turn_y(0.5), &turn_x(-1.35)),
        );
        for arm in [right, left] {
            draw(f, part::UPPER_ARM, arm, true)?;
            let fore = mul(&mul(&arm, &shift([0.0, -0.3, 0.0])), &turn_x(-0.55));
            draw(f, part::FOREARM, fore, true)?;
        }
        // The weapon in its hands.
        let wid = fig.weapon();
        if let Some(id) = self.arms[usize::from(wid).min(weapons::WEAPONS.len() - 1)].id() {
            let gun = mul(&aim, &shift([0.12, 0.36, 0.36]));
            let mut m = Mesh::new(mul(&base, &gun));
            m.image = Some(ResourceId(image::METAL));
            m.gloss = 0.5;
            f.mesh(id, &m)?;
            // A flash at its muzzle when it has just fired.
            if alive && fired_lately(c, i as u8, v.now) {
                if let Some(fl) = self.flash.id() {
                    let at = mul(&mul(&base, &gun), &shift([0.0, 0.03, 0.6]));
                    let mut m = Mesh::new(at);
                    m.tint = [2.0, 1.6, 0.8];
                    m.unlit = true;
                    m.casts = false;
                    m.receives = false;
                    f.mesh(fl, &m)?;
                }
            }
        }
        Ok(())
    }

    /// The weapon in the player's hands, in front of the eye, with the
    /// bob of walking, the kick of a shot and the dip of a reload.
    fn held(&self, f: &mut Frame, c: &Client, v: &View) -> Result<(), VyError> {
        let wid = c.weapon();
        if c.scoped && wid == weapons::SNIPER {
            return Ok(());
        }
        let bob = [sin(v.stride * 0.5) * 0.01, (cos(v.stride) - 1.0) * 0.007];
        let kick = (c.punch.1 / 900.0).min(0.06);
        let dip = (1.0 - v.raise) * 0.22;
        // Where the grip is held: a pistol further out, a long weapon
        // nearer the shoulder.
        let (right, down, ahead) = match wid {
            weapons::KNIFE => (0.16, -0.17, 0.34),
            weapons::PISTOL | weapons::HEAVY_PISTOL => (0.13, -0.15, 0.36),
            _ => (0.13, -0.15, 0.3),
        };
        let local = mul(
            &shift([right + bob[0], down + bob[1] - dip, ahead - kick]),
            &mul(&turn_x(-kick * 1.6 - dip * 1.4), &turn_y(-0.04)),
        );
        let place = mul(&v.eye.world(), &local);
        if let Some(id) = self.hands.id() {
            let mut m = Mesh::new(place);
            m.casts = false;
            m.gloss = 0.1;
            f.mesh(id, &m)?;
            // The other hand: under the barrel of a long weapon, beside
            // the grip of a pistol.
            let support = match wid {
                weapons::KNIFE => None,
                weapons::PISTOL | weapons::HEAVY_PISTOL => Some([-0.035, -0.015, 0.01]),
                _ => Some([-0.02, -0.01, 0.22]),
            };
            if let Some(at) = support {
                let mut m = Mesh::new(mul(&place, &mul(&shift(at), &turn_y(0.5))));
                m.casts = false;
                m.gloss = 0.1;
                f.mesh(id, &m)?;
            }
        }
        if let Some(id) = self.arms[usize::from(wid).min(weapons::WEAPONS.len() - 1)].id() {
            let mut m = Mesh::new(place);
            m.image = Some(ResourceId(image::METAL));
            m.gloss = 0.55;
            m.casts = false;
            f.mesh(id, &m)?;
        }
        if v.now < c.flash_until && weapons::get(wid).magazine > 0 {
            if let Some(fl) = self.flash.id() {
                let reach = match wid {
                    weapons::PISTOL | weapons::HEAVY_PISTOL => 0.28,
                    weapons::SMG => 0.4,
                    _ => 0.74,
                };
                let mut m = Mesh::new(mul(&place, &shift([0.0, 0.03, reach])));
                m.tint = [2.0, 1.7, 0.9];
                m.unlit = true;
                m.casts = false;
                m.receives = false;
                f.mesh(fl, &m)?;
            }
        }
        Ok(())
    }
}

/// Whether figure `i` fired within the last few ms the page knows of.
fn fired_lately(c: &Client, i: u8, now: i64) -> bool {
    c.tracers
        .iter()
        .any(|t| now - t.since < 50 && near_muzzle(c, i, t))
}

fn near_muzzle(c: &Client, i: u8, t: &Tracer) -> bool {
    let at = c.drawn(usize::from(i), c.world.now);
    let dx = t.from[0] - at[0];
    let dz = t.from[2] - at[1];
    dx * dx + dz * dz < 1.0
}

/// A tracer as a thin cube from its start to its end.
fn tracer(t: &Tracer) -> Option<M34> {
    let d = [
        t.to[0] - t.from[0],
        t.to[1] - t.from[1],
        t.to[2] - t.from[2],
    ];
    let len = libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    if len < 0.3 {
        return None;
    }
    // Only the front of a long line shows, as a streak flying.
    let shown = len.min(6.0);
    let yaw = libm::atan2f(d[0], d[2]);
    let pitch = libm::asinf((d[1] / len).clamp(-1.0, 1.0));
    let mid = [
        t.to[0] - d[0] / len * shown / 2.0,
        t.to[1] - d[1] / len * shown / 2.0,
        t.to[2] - d[2] / len * shown / 2.0,
    ];
    Some(mul(
        &mul(&shift(mid), &mul(&turn_y(yaw), &turn_x(-pitch))),
        &sized([0.012, 0.012, shown]),
    ))
}

/// The map being played, by name.
pub fn map_name(c: &Client) -> &'static str {
    maps::get(c.world.map).name
}

/// The weapon's name.
pub fn weapon_name(id: u8) -> &'static str {
    weapons::get(id).name
}

/// Whether figure `i` is a bot, for the score table.
pub fn is_bot(c: &Client, i: usize) -> bool {
    c.world.fig[i].has(flag::BOT)
}
