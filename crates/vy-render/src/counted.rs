//! What a layer costs, as a window asks it in each frame (SPEC-9.3.3).
//!
//! Whether a layer fits in the budget is often told without a look at its
//! triangles (`rough.rs`). A forest about the eye is not: how much of the
//! window its trees may cover says little of how much they do, and to go
//! through every triangle in every frame took Vinterbyn longer than all else
//! together. But of small parts of a tree the bounds say about enough, and
//! those few for which they do not are soon counted. And what a mesh costs is
//! about the same in the next frame. So it is asked about by its parts when
//! it is first needed, and then held to cost what they came to for a while:
//!
//! - for [`LONG`] frames at the most from when any of it was counted, and
//!   [`SHORT`] when the eye is so near that it may fill the window;
//! - in the same place, and not when it may cost twice what it could then: it
//!   has come near, or into the window;
//! - and not when the eye has jumped ([`steady`]), farther than one who runs
//!   or turns his head gets between two frames: nothing is held then.
//!
//! Any other is held to cost the most it can, in all or by its parts, or is
//! counted in the same frame when that does not fit. What does not fit in the
//! budget by this is counted out whole, and cut where SPEC-D.4.1 cuts it.

use std::collections::{BinaryHeap, HashMap};
use std::hash::BuildHasher;

use crate::model::rough::Stand;
use crate::scene3d::{
    count_each, eye_in_world, most_of_each, sum, Charge, Counting, Drawn, Largest, Layer, Scratch,
    BOTH,
};

/// For how many frames what a mesh cost is held (SPEC-9.3.3).
const LONG: u32 = 64;
const SHORT: u32 = 8;
/// More is asked about while the budget is this full, and no more when it is
/// less.
const ROOMY: f64 = 0.7;
/// What may cost no more than this share of it in all is not asked about.
const LITTLE: f64 = 0.02;
/// How much of it the bounds of the parts may be over what they cost.
const SLACK: f64 = 0.3;
/// What is bent is asked about in parts of so many triangles, and in smaller
/// ones while one of them may cost more than such a share of the budget.
const BENT: u32 = 200;
const FINE: f64 = 0.004;
/// So many parts are counted in a frame before they must be.
const AHEAD: usize = 40;

/// What a part of a mesh is held to cost, the most it could when it was asked
/// about, and the frame it is held until.
#[derive(Clone, Copy)]
struct Known {
    boxes: f64,
    most: f64,
    until: u32,
}

/// What the meshes of a page cost when they were last counted.
#[derive(Default)]
pub(crate) struct Counted {
    /// The page, and its window's size and scale.
    of: Option<(u64, u32, u32, u32)>,
    /// From where the last frame was seen.
    view: [f32; 12],
    frame: u32,
    /// [`SLACK`], or less when the layer did not fit by that.
    slack: f64,
    meshes: HashMap<u64, Known>,
    scratch: Scratch,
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
        self.frame += 1;
        let late = self.slack < SLACK && self.frame.is_multiple_of(LONG);
        if self.of != of || !steady(&self.view, &view) || late {
            self.meshes.clear();
            self.slack = SLACK;
        }
        (self.of, self.view) = (of, view);
        let fits = budget.saturating_sub(spare) as f64;
        let counting = Counting::new(layer, scale, w as usize, h as usize);
        while self.slack > 0.0 {
            if let Some(units) = self.fits(layer, models, &counting, fits) {
                let charge = Charge {
                    meshes: layer.meshes.len(),
                    units: units.max(0.0).ceil() as u64,
                    cut: None,
                };
                return (charge, true);
            }
            // Closer; and when that does not tell, to the triangle.
            self.slack = if self.slack > 0.02 {
                self.slack / 4.0
            } else {
                0.0
            };
            self.meshes.clear();
        }
        let units = count_each(layer, w, h, scale);
        (sum(layer, &units, w, h, budget), false)
    }

    /// The same mesh in the same place has the same name. One that is bent, or
    /// that a strong wind moves far, is never where it was.
    fn name(&self, layer: &Layer, d: &Drawn) -> Option<u64> {
        let strong = |w: vy_dl::Wind| w.x.hypot(w.z) > 0.25;
        if d.joints.is_some() || layer.wind_for(d).is_some_and(strong) {
            return None;
        }
        let kind = (d.mesh.flags, d.blend.is_some(), d.water.is_some());
        let at = d.mesh.matrix.map(f32::to_bits);
        Some(self.meshes.hasher().hash_one((d.mesh.model, kind, at)))
    }

    /// The name of a part of the mesh `mesh`, for what it costs in `of`
    /// ([`Counting::boxes`]).
    fn part(&self, mesh: Option<u64>, part: u32, of: [bool; 2]) -> Option<u64> {
        mesh.map(|n| self.meshes.hasher().hash_one((n, part, of)))
    }

    /// What is known of `name`, when it is held still and may not cost twice
    /// what it could.
    fn known(&self, name: Option<u64>, most: f64) -> Option<&Known> {
        let known = name.and_then(|n| self.meshes.get(&n));
        known.filter(|k| self.frame < k.until && most <= 2.0 * k.most)
    }

    /// Until when what is counted now is held, for `long` frames at the most:
    /// all that is counted in one frame is not to be counted again in one.
    fn until(&self, name: Option<u64>, long: u32) -> u32 {
        self.frame + long - name.map_or(0, |n| (n >> 32) as u32 % (long / 2 + 1))
    }

    /// About what the layer costs, when that fits.
    fn fits(
        &mut self,
        layer: &Layer,
        models: &crate::Models,
        counting: &Counting,
        fits: f64,
    ) -> Option<f64> {
        // All but `used` is before the share of a LOOK is taken.
        let share = counting.share as f64;
        let [little, fine] = [LITTLE, FINE].map(|of| of * fits * share);
        let of = |mesh: u32| {
            let d = &layer.meshes[mesh as usize];
            Some((d, models.rough(d.mesh.model)?))
        };
        // Whether any of so many triangles may fill about half the window.
        let window = (counting.w * counting.h) as f64;
        let near = |most: f64, triangles: usize| most >= 0.5 * window * triangles as f64;
        let split = |p: &Largest, into: &[u32], out: &mut BinaryHeap<Largest>| {
            let (d, rough) = of(p.mesh)?;
            let stand = Stand::new(&d.mesh.matrix, d.joints);
            let mut more = -p.most;
            for &part in into {
                let (mesh, most) = (p.mesh, counting.at_most(d, rough, part, &stand)?);
                more += most;
                out.push(Largest { most, mesh, part });
            }
            Some(more)
        };
        let (mut used, parts) = most_of_each(counting, models);
        let all = (parts.iter()).map(|p| of(p.mesh).map_or(0, |o| o.1.triangles(0)));
        let enough = self.slack * fits * share / all.sum::<usize>().max(1) as f64;
        // What is bent is never held: its parts say more.
        let bent = |p: &Largest| layer.meshes[p.mesh as usize].joints.is_some();
        let (bent, parts): (Vec<_>, Vec<_>) = parts.into_iter().partition(bent);
        let mut bent = BinaryHeap::from(bent);
        while let Some(p) = bent.pop() {
            let rough = of(p.mesh)?.1;
            let large = p.part == 0 && rough.triangles(0) > BENT as usize;
            let into = match rough.halves(p.part).filter(|_| p.most > fine) {
                Some(_) if large => rough.of_at_most(BENT),
                Some((a, b)) => vec![a, b],
                None => Vec::new(),
            };
            if into.is_empty() {
                bent.push(p);
                break;
            }
            used += split(&p, &into, &mut bent)? / share;
        }
        // Of the others those that may cost the most first, until there is
        // room over, or little to win.
        let mut left = parts.iter().map(|p| p.most).sum::<f64>();
        let mut parts = BinaryHeap::from(parts);
        let mut new = Vec::new();
        while used > ROOMY * fits && left > little {
            let Some(p) = parts.pop() else {
                break;
            };
            left -= p.most;
            let (d, rough) = of(p.mesh)?;
            let mesh = self.name(layer, d);
            if let Some(k) = self.known(self.part(mesh, p.part, BOTH), p.most) {
                used += (k.boxes.min(p.most) - p.most) / share;
                continue;
            }
            // What is about the eye is held in parts: few of them are.
            let about = near(p.most, rough.triangles(p.part));
            match rough.halves(p.part).filter(|_| about) {
                Some((a, b)) => {
                    let more = split(&p, &[a, b], &mut parts)?;
                    used += more / share;
                    left += p.most + more;
                }
                None => new.push((p, mesh, 0.0, 0)),
            }
        }
        // What is new, or was held for too long, is held to cost what each of
        // its small parts does at the most, or did when that was counted.
        let mut few = Vec::new();
        for (at, (p, mesh, boxes, until)) in new.iter_mut().enumerate() {
            if used <= ROOMY * fits {
                break;
            }
            let (d, rough) = of(p.mesh)?;
            let stand = Stand::new(&d.mesh.matrix, d.joints);
            let long = self.until(*mesh, LONG);
            *until = long;
            let mut left = vec![p.part];
            while let Some(part) = left.pop() {
                let each = counting.each_at_most(d, rough, part, &stand);
                let (most, triangles) = (each[0] + each[1], rough.triangles(part));
                if most <= enough * triangles as f64 {
                    *boxes += most;
                    continue;
                }
                if let Some((a, b)) = rough.halves(part) {
                    left.extend([a, b]);
                    continue;
                }
                for (most, of) in each.into_iter().zip([[true, false], [false, true]]) {
                    let name = self.part(*mesh, part, of);
                    let known = self.known(name, most);
                    // Not when all of it had to be asked about again so soon.
                    if let Some(k) = known.filter(|k| k.until > self.frame + SHORT) {
                        *boxes += k.boxes.min(most);
                        *until = k.until.min(*until);
                        continue;
                    }
                    let long = if near(most, triangles) {
                        self.until(name, SHORT)
                    } else {
                        long
                    };
                    *boxes += most;
                    *until = long.min(*until);
                    few.push((most, at, part, of, long));
                }
            }
            used += (*boxes - p.most) / share;
        }
        // And those that may cost the most are counted, while that is needed,
        // and some more that there is time for.
        few.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        for (k, (most, at, part, of_it, until)) in few.into_iter().enumerate() {
            if used <= if k < AHEAD { ROOMY * fits } else { fits } {
                break;
            }
            let (p, mesh, all, _) = &mut new[at];
            let (d, rough) = of(p.mesh)?;
            let few = Some(rough.few(part));
            let boxes = counting.boxes(d, few, of_it, &mut self.scratch) as f64;
            *all += boxes - most;
            used += (boxes - most) / share;
            if let Some(name) = self.part(*mesh, part, of_it) {
                self.meshes.insert(name, Known { boxes, most, until });
            }
        }
        for (p, mesh, boxes, until) in new {
            let most = p.most;
            if let Some(name) = self.part(mesh, p.part, BOTH).filter(|_| until > 0) {
                self.meshes.insert(name, Known { boxes, most, until });
            }
        }
        while used > fits {
            let p = bent.pop()?;
            let (d, rough) = of(p.mesh)?;
            used += match rough.halves(p.part) {
                Some((a, b)) => split(&p, &[a, b], &mut bent)?,
                None => {
                    let few = Some(rough.few(p.part));
                    counting.boxes(d, few, BOTH, &mut self.scratch) as f64 - p.most
                }
            } / share;
        }
        if self.meshes.len() > 2 * layer.meshes.len() + 4096 {
            self.meshes.retain(|_, k| self.frame < k.until);
        }
        Some(used)
    }
}
