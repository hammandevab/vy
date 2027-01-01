//! What a layer costs, as a window asks it in each frame (SPEC-9.3.3).
//!
//! Whether a layer fits in the budget is often told without a look at its
//! triangles (`rough.rs`). A forest about the eye is not: how much of the
//! window its trees may cover says little of how much they do, and to go
//! through every triangle in every frame took Vinterbyn longer than all else
//! together. But what a mesh costs is about the same in the next frame. So a
//! mesh is counted when it is first asked for, and then held to cost that for
//! a while:
//!
//! - for [`LONG`] frames at the most, and [`SHORT`] when the eye is so near
//!   that any of it may fill the window;
//! - in the same place, and not when it may cost twice what it could when it
//!   was counted: it has come near, or into the window;
//! - and not when the eye has jumped ([`steady`]), farther than one who runs
//!   or turns his head gets between two frames: nothing is held then.
//!
//! Any other is held to cost the most it can, or is counted in the same
//! frame when that does not fit. What does not fit in the budget by this is
//! counted out whole, and cut where SPEC-D.4.1 cuts it.

use std::collections::{BinaryHeap, HashMap};
use std::hash::BuildHasher;

use crate::raster::OP_UNITS;
use crate::scene3d::{
    count_each, eye_in_world, most_of_each, sum, Charge, Counting, Drawn, Largest, Layer,
};

/// For how many frames what a mesh cost is held (SPEC-9.3.3).
const LONG: u32 = 64;
const SHORT: u32 = 8;
/// More is held when the budget is this full, and no more when it is less.
const ROOMY: f64 = 0.7;

#[derive(Clone, Copy)]
struct Known {
    units: u64,
    /// The most it could cost then, and the frame.
    most: f64,
    at: u32,
}

/// What the meshes of a page cost when they were last counted.
#[derive(Default)]
pub(crate) struct Counted {
    /// The page, and its window's size and scale.
    of: Option<(u64, u32, u32, u32)>,
    /// From where the last frame was seen.
    view: [f32; 12],
    frame: u32,
    meshes: HashMap<u64, Known>,
}

/// Whether the eye has moved by no more than two units and turned by no more
/// than 30 degrees from one view to the next: numbers that say nothing do not
/// say so.
fn steady(a: &[f32; 12], b: &[f32; 12]) -> bool {
    let (p, q) = (eye_in_world(a), eye_in_world(b));
    let moved = (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>();
    let turned = (0..3).any(|r| {
        let dot = |a: &[f32; 12], b: &[f32; 12]| (0..3).map(|c| a[4 * r + c] * b[4 * r + c]).sum();
        let (ab, aa, bb): (f32, f32, f32) = (dot(a, b), dot(a, a), dot(b, b));
        ab <= 0.866 * (aa * bb).sqrt()
    });
    moved <= 4.0 && !turned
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
        let view = layer.scene.view;
        if self.of != of || !steady(&self.view, &view) {
            self.meshes.clear();
        }
        (self.of, self.view) = (of, view);
        self.frame += 1;
        let fits = budget.saturating_sub(spare) as f64;
        let counting = Counting::new(layer, scale, w as usize, h as usize);
        if let Some(units) = self.fits(layer, models, &counting, fits) {
            let charge = Charge {
                meshes: layer.meshes.len(),
                units: units.max(0.0).ceil() as u64,
                cut: None,
            };
            return (charge, true);
        }
        let units = count_each(layer, w, h, scale);
        (sum(layer, &units, w, h, budget), false)
    }

    /// The same mesh in the same place has the same name. One that is bent, or
    /// that a strong wind moves far, is never where it was.
    fn name(&self, layer: &Layer, d: &Drawn) -> Option<u64> {
        let wind = layer.wind_for(d).map_or([0.0; 2], |w| [w.x, w.z]);
        if d.joints.is_some() || wind[0].hypot(wind[1]) > 0.25 {
            return None;
        }
        let way = (d.mesh.model, d.mesh.image, d.mesh.flags, d.blend.is_some());
        let at = (d.mesh.matrix.map(f32::to_bits), wind.map(f32::to_bits));
        Some(self.meshes.hasher().hash_one((way, at)))
    }

    /// About what the layer costs, when that fits.
    fn fits(
        &mut self,
        layer: &Layer,
        models: &crate::Models,
        counting: &Counting,
        fits: f64,
    ) -> Option<f64> {
        let (now, share) = (self.frame, counting.share as f64);
        let window = (counting.w * counting.h) as f64;
        let (mut used, parts) = most_of_each(counting, models);
        let mut parts = BinaryHeap::from(parts);
        let (mut held, mut new) = (Vec::new(), Vec::new());
        let mut scratch = Default::default();
        let mut count = |all: &mut HashMap<u64, Known>, name: Option<u64>, mesh: u32, most: f64| {
            let units = counting.mesh(&layer.meshes[mesh as usize], &mut scratch);
            if let Some(name) = name {
                let known = Known {
                    units,
                    most,
                    at: now,
                };
                all.insert(name, known);
            }
            units.saturating_sub(OP_UNITS) as f64
        };
        // Those that may cost the most first, until there is room over.
        while used > ROOMY * fits {
            let Some(Largest { most, mesh, .. }) = parts.pop() else {
                break;
            };
            let d = &layer.meshes[mesh as usize];
            let triangles = d.model.indices.len() / 3;
            let long = if most >= 0.5 * window * triangles as f64 {
                SHORT
            } else {
                LONG
            };
            let name = self.name(layer, d);
            let known = name
                .and_then(|n| self.meshes.get(&n))
                .filter(|k| now - k.at < long && most <= 2.0 * k.most);
            let Some(k) = known else {
                new.push((most, mesh, name));
                continue;
            };
            held.push((k.at + long, mesh, most, triangles, long));
            used += (k.units.saturating_sub(OP_UNITS) as f64).min(most / share) - most / share;
        }
        // New, or held for too long: what it may cost, while that fits.
        for (most, mesh, name) in new {
            if used <= fits {
                break;
            }
            let its = count(&mut self.meshes, name, mesh, most);
            used += its.min(most / share) - most / share;
        }
        // Of those that were held so many are counted again that none is held
        // for longer than it may be, those first whose time is out first.
        held.sort_unstable_by_key(|h| (h.0, h.1));
        let each = |h: &(u32, u32, f64, usize, u32)| h.3 as f64 / f64::from(h.4);
        let mut left = held.iter().map(each).sum::<f64>();
        for (_, mesh, most, triangles, _) in held {
            if left <= 0.0 {
                break;
            }
            left -= triangles as f64;
            let name = self.name(layer, &layer.meshes[mesh as usize]);
            let before = name
                .and_then(|n| self.meshes.get(&n))
                .map_or(0, |k| k.units);
            let units = count(&mut self.meshes, name, mesh, most);
            used += units - before.saturating_sub(OP_UNITS) as f64;
        }
        if self.meshes.len() > 2 * layer.meshes.len() {
            self.meshes.retain(|_, k| now - k.at < LONG);
        }
        (used <= fits).then_some(used)
    }
}
