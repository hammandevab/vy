//! The sky over the place: pictures `smide/himmel.py` of the vy2 repository
//! counted, on a bowl that lies outside the sea, and the sun's own face.
//! The light on the ground is counted from the same sky (`light.rs`).

use alloc::vec::Vec;
use vy_sdk::m3::{self, Glass, Mesh, Model, ModelId};
use vy_sdk::math::{cos, sin};
use vy_sdk::prelude::*;
use vy_sdk::shapes::grid;
use vy_sdk::space::{place, unit, TAU, V3};

use crate::light;

/// How far off the sky is: outside the sea's end.
const FAR: f32 = 640.0;
/// The pictures round it, each `SIZE` points wide of which `LAP` at either
/// side show what the next one does; and the one for what is above them.
pub(crate) const SIDES: usize = 6;
const SIZE: f32 = 1024.0;
const LAP: f32 = 6.0;
/// The pictures' lower and upper edge, radians over the horizon, and how
/// they are closer at the horizon: as `upp` in `himmel.py` has it.
const LOW: f32 = -0.027_925;
const HIGH: f32 = 1.012_291;
const DENSE: f32 = 0.42;
/// How far down from straight up the last picture goes.
const TOP: f32 = 0.593_412;

fn towards(round: f32, up: f32) -> V3 {
    [cos(up) * sin(round), sin(up), cos(up) * cos(round)]
}

/// One side of the bowl, or with `SIDES` its top.
fn piece(k: usize) -> Model {
    let mut m = Model::new();
    let mut bowl = |across: u16, rows: u16, at: &dyn Fn(f32, f32) -> (f32, f32, [f32; 2])| {
        grid(&mut m, across, rows, |u, v| {
            let (round, up, uv) = at(u, v);
            let d = towards(round, up);
            (d.map(|v| v * FAR), d.map(|v| -v), uv, [255; 3])
        });
    };
    if k == SIDES {
        bowl(48, 8, &|u, v| {
            let (round, r) = (TAU * u, v);
            let at = [0.5 + 0.496 * r * sin(round), 0.5 - 0.496 * r * cos(round)];
            (round, 0.25 * TAU - TOP * 0.992 * r, at)
        });
    } else {
        bowl(12, 28, &|u, v| {
            let v = 0.003 + 0.994 * v;
            let up = LOW + (HIGH - LOW) * (DENSE * v + (1.0 - DENSE) * v * v);
            let at = [(LAP + u * (SIZE - 2.0 * LAP)) / SIZE, 1.0 - v];
            (TAU * (k as f32 + u) / SIDES as f32, up, at)
        });
    }
    m
}

/// A square that faces the middle from where the sun is, as wide as told.
fn face() -> Model {
    let mut m = Model::new();
    let d = unit(light::SUN_AT);
    let side = unit([d[2], 0.0, -d[0]]);
    let up = [
        d[1] * side[2] - d[2] * side[1],
        d[2] * side[0] - d[0] * side[2],
        d[0] * side[1] - d[1] * side[0],
    ];
    for wide in [11.0, 90.0] {
        grid(&mut m, 1, 1, |u, v| {
            let (x, y) = (wide * (2.0 * u - 1.0), wide * (2.0 * v - 1.0));
            let p = [0, 1, 2].map(|k| (FAR - 30.0) * d[k] + x * side[k] + y * up[k]);
            let much = if wide < 20.0 { 255 } else { 26 };
            (p, d.map(|v| -v), [u, v], [much; 3])
        });
    }
    m
}

#[derive(Default)]
pub(crate) struct Sky {
    bowl: Vec<ModelId>,
    sun: Option<ModelId>,
}

/// In how many goes it is built.
pub(crate) const STEPS: usize = SIDES + 2;

impl Sky {
    /// The next piece of it.
    pub(crate) fn builds(&mut self) -> Result<(), VyError> {
        let k = self.bowl.len();
        if k <= SIDES {
            self.bowl.push(m3::upload(&piece(k).to_bytes())?);
        } else {
            self.sun = Some(m3::upload(&face().to_bytes())?);
        }
        Ok(())
    }

    /// `images` are its pictures: the sides in turn, and then the top.
    pub(crate) fn meshes(&self, f: &mut Frame, images: &[ResourceId]) -> Result<(), VyError> {
        for (id, image) in self.bowl.iter().zip(images) {
            let mut mesh = Mesh::new(place([0.0; 3], 0.0));
            (mesh.casts, mesh.receives, mesh.unlit) = (false, false, true);
            // The pictures hold half of the light, to have room for the sun's.
            (mesh.image, mesh.tint) = (Some(*image), [light::BOWL; 3]);
            f.mesh(*id, &mesh)?;
        }
        Ok(())
    }

    /// The sun, with `image` for how it fades: after the water.
    pub(crate) fn sun(&self, f: &mut Frame, image: ResourceId) -> Result<(), VyError> {
        let Some(id) = self.sun else { return Ok(()) };
        let mut glass = Glass::new(place([0.0; 3], 0.0), 1.0);
        (glass.additive, glass.image) = (true, Some(image));
        let most = light::SUN.iter().fold(0.0f32, |a, b| a.max(*b));
        glass.tint = light::SUN.map(|c| 26.0 * (0.35 + 0.65 * c / most));
        f.glass(id, &glass)
    }
}
