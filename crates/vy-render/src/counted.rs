//! What a layer costs, as a window asks it in each frame (SPEC-9.3.3).
//!
//! Whether a layer fits in the budget is often told without a look at its
//! triangles ([`charge_at_most`]). A forest about the eye is not: how much of
//! the window its trees may cover says little of how much they do, and to go
//! through every triangle in every frame took Vinterbyn longer than all else
//! together. But what a mesh costs is about the same in the next frame. So
//! here the layer is counted out once, and from then on a part of it in each
//! frame, the meshes that were counted longest ago: when what they cost the
//! last time fits, so does the layer. A layer that grows past the budget is
//! found out when its meshes' turn has come, in a second or two, and is then
//! counted out in every frame and cut where SPEC-D.4.1 cuts it.

use std::collections::{BinaryHeap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};

use crate::raster::OP_UNITS;
use crate::scene3d::{
    charge_at_most, count_each, most_of_each, sum, Charge, Counting, Drawn, Largest, Layer,
};

/// So many triangles are counted again in a frame, and so many times more
/// when the layer is near the budget; but always a mesh.
const AGAIN: usize = 2048;
const NEAR: usize = 4;
/// How many frames go by before a layer that could not be told to fit without
/// a look at its triangles is asked about in that way again.
const PATIENCE: u32 = 120;
/// Meshes not seen for so many frames are forgotten, when there are so many.
const FORGETS: (u32, usize) = (1200, 8192);

/// What the meshes of a page cost when they were last counted.
#[derive(Default)]
pub(crate) struct Counted {
    /// The page, and its window's size and scale.
    of: Option<(u64, u32, u32, u32)>,
    frame: u32,
    /// The frame from which on the quick way is tried.
    quick: u32,
    /// By the mesh, its units and the frame they were counted in.
    meshes: HashMap<u64, (u64, u32)>,
    /// By the model, about the most one of it was: for a mesh that was not
    /// there before, or has moved.
    models: HashMap<u32, u64>,
}

/// The same mesh in the same place has the same name.
fn name(d: &Drawn) -> u64 {
    let mut h = DefaultHasher::new();
    (d.mesh.model, d.mesh.image, d.mesh.flags, d.blend.is_some()).hash(&mut h);
    d.mesh.matrix.map(f32::to_bits).hash(&mut h);
    h.finish()
}

impl Counted {
    /// What `layer` of `page` is charged, with `spare` units over for what lies
    /// on top; and whether that is about what it costs, and not just that.
    pub(crate) fn charge(
        &mut self,
        layer: &Layer,
        (page, models): (u64, &crate::Models),
        (w, h, scale): (u32, u32, f32),
        (budget, spare): (u64, u64),
    ) -> (Charge, bool) {
        let of = Some((page, w, h, scale.to_bits()));
        if self.of != of {
            *self = Counted {
                of,
                ..Counted::default()
            };
        }
        self.frame += 1;
        let fits = budget.saturating_sub(spare) as f64;
        let counting = Counting::new(layer, scale, w as usize, h as usize);
        if let Some(charge) = self.as_before(layer, models, &counting, fits) {
            return (charge, true);
        }
        // Near the budget, or past it.
        if self.frame >= self.quick {
            let quick = charge_at_most(layer, models, w, h, scale, budget, spare);
            if let Some(charge) = quick {
                return (charge, true);
            }
            self.quick = self.frame + PATIENCE;
        }
        let units = count_each(layer, w, h, scale);
        for (d, &u) in layer.meshes.iter().zip(&units) {
            self.keep(d, u);
        }
        (sum(layer, &units, w, h, budget), false)
    }

    fn keep(&mut self, d: &Drawn, units: u64) {
        self.meshes.insert(name(d), (units, self.frame));
        let most = self.models.entry(d.mesh.model).or_default();
        *most = units.max(*most - *most / 64);
    }

    /// The charge when what its meshes cost the last time says that it fits.
    fn as_before(
        &mut self,
        layer: &Layer,
        models: &crate::Models,
        counting: &Counting,
        fits: f64,
    ) -> Option<Charge> {
        let share = counting.share as f64;
        let (mut used, parts) = most_of_each(counting, models);
        let mut parts = BinaryHeap::from(parts);
        let mut asked = Vec::new();
        let mut scratch = Default::default();
        // The meshes that may cost the most, until there is room over.
        while used > 0.7 * fits {
            let Some(Largest { most, mesh, .. }) = parts.pop() else {
                break;
            };
            let d = &layer.meshes[mesh as usize];
            let (units, at) = match self.meshes.get(&name(d)) {
                Some(&it) => it,
                None => match self.models.get(&d.mesh.model) {
                    Some(&most) => (most, 0),
                    None => {
                        let units = counting.mesh(d, &mut scratch);
                        self.keep(d, units);
                        (units, self.frame)
                    }
                },
            };
            let most = most / share;
            used += (units.saturating_sub(OP_UNITS) as f64).min(most) - most;
            asked.push((at, mesh, units));
        }
        // Some of them are counted again, those first that it is longest since.
        asked.sort_unstable();
        let near = if used > 0.85 * fits { NEAR } else { 1 };
        let mut left = Some(near * AGAIN);
        for (at, mesh, before) in asked {
            let d = &layer.meshes[mesh as usize];
            let Some(room) = left.filter(|_| at < self.frame) else {
                break;
            };
            left = room.checked_sub(d.model.indices.len() / 3);
            let units = counting.mesh(d, &mut scratch);
            used += units as f64 - before as f64;
            self.keep(d, units);
        }
        let (long, many) = FORGETS;
        if self.meshes.len() > many {
            let now = self.frame;
            self.meshes.retain(|_, &mut (_, at)| now - at < long);
        }
        (used <= fits).then_some(Charge {
            meshes: layer.meshes.len(),
            units: used.max(0.0).ceil() as u64,
            cut: None,
        })
    }
}
