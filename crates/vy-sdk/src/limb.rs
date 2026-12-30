//! Limbs that end where they are asked to: a foot on a stair, a hand on a
//! rope.
//!
//! A clip knows nothing of the place it is played in. [`Limb`] is two bones
//! and what hangs at their end, found by the names of its joints; it is
//! looked at in a [`Pose`] with [`Limb::points`] and bent with
//! [`Limb::reach`], after the pose is sampled and before the figure is
//! drawn. [`bend`] is the same on three points, for a figure without joints.
//!
//! Points are in the figure's own room: metres as its file has them, before
//! the place it is drawn at.

use alloc::vec::Vec;

use crate::asset::{self, Asset, Pose, M34, NONE};
use crate::math::{self, sqrt};
use crate::space::{add, apply, cross, dot, length, scale, sub, V3};

/// A turn: `x, y, z, w`, as [`asset::Trs`] has it.
pub(crate) type Quat = [f32; 4];

pub(crate) const STILL: Quat = [0.0, 0.0, 0.0, 1.0];

/// First `b`, then `a`.
pub(crate) fn after(a: Quat, b: Quat) -> Quat {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// The other way round.
pub(crate) fn back(q: Quat) -> Quat {
    [-q[0], -q[1], -q[2], q[3]]
}

/// Of length 1, or still when it has none.
pub(crate) fn even(q: Quat) -> Quat {
    let l = q.iter().map(|v| v * v).sum::<f32>();
    if l > 1.0e-12 {
        q.map(|v| v / sqrt(l))
    } else {
        STILL
    }
}

/// `v` turned by `q`, which is of length 1.
fn turned(q: Quat, v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, q[3])), cross(u, t))
}

/// The least turn that takes the way of `a` to the way of `b`.
fn between(a: V3, b: V3) -> Quat {
    let long = sqrt(dot(a, a) * dot(b, b));
    let w = long + dot(a, b);
    if w > 1.0e-5 * long {
        let c = cross(a, b);
        return even([c[0], c[1], c[2], w]);
    }
    // Right about: round whatever is across.
    let c = if a[0].abs() < a[1].abs() {
        cross(a, [1.0, 0.0, 0.0])
    } else {
        cross(a, [0.0, 1.0, 0.0])
    };
    even([c[0], c[1], c[2], 0.0])
}

/// Bends a limb of two bones, `long` and `low`, from `hip` so that it ends
/// at `to`, or as near as it reaches, with the joint between them out
/// towards `pole` (a direction). Returns the joint and the end.
pub fn bend(hip: V3, (long, low): (f32, f32), to: V3, pole: V3) -> (V3, V3) {
    let unit = |v: V3, or: V3| {
        let l = length(v);
        if l > 1.0e-6 {
            v.map(|c| c / l)
        } else {
            or
        }
    };
    let d = sub(to, hip);
    let way = unit(d, [0.0, -1.0, 0.0]);
    // Never quite straight: there the joint would leap from side to side.
    let far = length(d).clamp((long - low).abs() + 0.02 * long, 0.9995 * (long + low));
    let along = (long * long - low * low + far * far) / (2.0 * far);
    let out = sqrt((long * long - along * along).max(0.0));
    let aside = if way[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [0.0, 1.0, 0.0]
    };
    let across = |v: V3| sub(v, scale(way, dot(v, way)));
    let aside = unit(across(aside), aside);
    let pole = unit(across(pole), aside);
    let joint = add(add(hip, scale(way, along)), scale(pole, out));
    (joint, add(hip, scale(way, far)))
}

/// How long the two bones between three points are.
pub fn long(points: &[V3; 3]) -> f32 {
    length(sub(points[1], points[0])) + length(sub(points[2], points[1]))
}

/// Two bones and what hangs at their end: thigh, shin and foot, or upper
/// arm, forearm and hand.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limb {
    joints: [usize; 3],
}

impl Limb {
    /// By the names of its three joints, from the body out. `None` when one
    /// is not there, or does not hang on the one before it.
    pub fn find(asset: &Asset<'_>, names: [&str; 3]) -> Option<Self> {
        let joints = [
            asset.node(names[0])?,
            asset.node(names[1])?,
            asset.node(names[2])?,
        ];
        let hangs = |k: usize| on(asset, joints[k], joints[k - 1]) && joints[k] != joints[k - 1];
        (hangs(1) && hangs(2)).then_some(Limb { joints })
    }

    /// The node at its end: the foot or the hand.
    pub fn end(&self) -> usize {
        self.joints[2]
    }

    /// Where its three joints are in `pose`.
    pub fn points(&self, asset: &Asset<'_>, pose: &Pose) -> [V3; 3] {
        self.held(asset, pose).0
    }

    /// Where its joints are, and how what each hangs on is turned.
    fn held(&self, asset: &Asset<'_>, pose: &Pose) -> ([V3; 3], [Quat; 3]) {
        // From the end and up: the way, then down it again.
        let mut way = [0u16; 64];
        let mut n = 0;
        let mut at = Some(self.joints[2] as u16);
        while let Some(node) = at {
            if n == way.len() {
                break;
            }
            way[n] = node;
            n += 1;
            at = asset.nodes[usize::from(node)].parent;
        }
        let (mut m, mut q) = (asset::IDENTITY, STILL);
        let (mut points, mut over) = ([[0.0; 3]; 3], [STILL; 3]);
        for (k, &node) in way[..n].iter().rev().enumerate() {
            let node = usize::from(node);
            let local = &pose.local[node];
            let joint = self.joints.iter().position(|&j| j == node);
            if let Some(j) = joint {
                over[j] = q;
            }
            let own = local.matrix();
            m = if k == 0 { own } else { asset::mul(&m, &own) };
            q = even(after(q, local.r));
            if let Some(j) = joint {
                points[j] = [m[3], m[7], m[11]];
            }
        }
        (points, over)
    }

    /// Bends it in `pose` so that its end is at `to`, or as near as it
    /// reaches, with the joint between out towards `pole` (a direction).
    /// What hangs at the end is turned as it was, and `yaw` further round.
    /// Returns how far from `to` the end came.
    pub fn reach(&self, asset: &Asset<'_>, pose: &mut Pose, to: V3, pole: V3, yaw: f32) -> f32 {
        let ([hip, knee, end], over) = self.held(asset, pose);
        let (upper, lower) = (sub(knee, hip), sub(end, knee));
        let bones = (length(upper), length(lower));
        if !(bones.0 > 1.0e-5 && bones.1 > 1.0e-5) || to.iter().any(|v| !v.is_finite()) {
            return length(sub(to, end));
        }
        let (joint, tip) = bend(hip, bones, to, pole);
        let first = between(upper, sub(joint, hip));
        let second = after(between(turned(first, lower), sub(tip, joint)), first);
        let (s, c) = math::sin_cos(0.5 * yaw);
        // Each is to be turned so in the figure's room; what it hangs on is
        // turned already, by the one before it.
        let all = [(first, STILL), (second, first), ([0.0, s, 0.0, c], second)];
        for ((&node, over), (own, before)) in self.joints.iter().zip(over).zip(all) {
            let local = &mut pose.local[node];
            let mine = after(own, after(over, even(local.r)));
            local.r = even(after(back(after(before, over)), mine));
        }
        length(sub(to, tip))
    }
}

/// Whether node `n` is `root` or hangs on it, however far down.
fn on(asset: &Asset<'_>, n: usize, root: usize) -> bool {
    let mut at = Some(n);
    while let Some(k) = at {
        if k == root {
            return true;
        }
        at = asset.nodes[k].parent.map(usize::from);
    }
    false
}

/// Moves node `n` of `pose`, and all that hangs on it, `by` in the figure's
/// room.
pub fn shift(asset: &Asset<'_>, pose: &mut Pose, n: usize, by: V3) {
    if by == [0.0; 3] {
        return;
    }
    let mut m = asset::IDENTITY;
    let mut at = asset.nodes[n].parent;
    while let Some(k) = at {
        let k = usize::from(k);
        m = asset::mul(&pose.local[k].matrix(), &m);
        at = asset.nodes[k].parent;
    }
    // Back through what it hangs on: by the three rows across each other.
    let row = |r: usize| [m[4 * r], m[4 * r + 1], m[4 * r + 2]];
    let (a, b, c) = (row(0), row(1), row(2));
    let (bc, ca, ab) = (cross(b, c), cross(c, a), cross(a, b));
    let all = dot(a, bc);
    if all.abs() < 1.0e-12 {
        return;
    }
    let own = add(add(scale(bc, by[0]), scale(ca, by[1])), scale(ab, by[2]));
    let t = &mut pose.local[n].t;
    *t = add(*t, scale(own, 1.0 / all));
}

/// A corner of the figure that a joint moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    at: V3,
    /// Its skin and the joints that move it with how much, or the node its
    /// part hangs on.
    by: Result<(u16, [(u8, f32); 4]), u16>,
}

impl Corner {
    /// Where it is when the nodes are at `world` ([`Asset::world`]).
    pub fn at(&self, asset: &Asset<'_>, world: &[M34]) -> V3 {
        let (skin, by) = match self.by {
            Ok(by) => by,
            Err(node) => return apply(&world[usize::from(node)], self.at),
        };
        let skin = &asset.skins[usize::from(skin)];
        let mut out = [0.0; 3];
        for (j, w) in by.into_iter().filter(|(_, w)| *w > 0.0) {
            let j = usize::from(j);
            let own = apply(&skin.inverse_binds[j], self.at);
            let there = apply(&world[usize::from(skin.joints[j])], own);
            out = add(out, scale(there, w));
        }
        out
    }
}

/// The corners that node `n`, and what hangs on it, moves more than all else
/// does: a foot with its toes. For a tool or a page that has the time: it
/// goes through every corner of the figure.
pub fn corners(asset: &Asset<'_>, n: usize) -> Vec<Corner> {
    let mut out = Vec::new();
    let mine: Vec<bool> = (0..asset.nodes.len()).map(|k| on(asset, k, n)).collect();
    for part in &asset.parts {
        let (points, _) = part.model[8..].as_chunks::<36>();
        let points = points.iter().take(part.vertices()).map(|c| -> V3 {
            let word = |k: usize| f32::from_le_bytes([c[k], c[k + 1], c[k + 2], c[k + 3]]);
            [word(0), word(4), word(8)]
        });
        match (part.skin, part.skin_bytes) {
            (Some(s), Some(bytes)) => {
                let skin = &asset.skins[usize::from(s)];
                for (at, b) in points.zip(bytes.as_chunks::<8>().0) {
                    let sum = b[4..].iter().map(|w| f32::from(*w)).sum::<f32>().max(1.0);
                    let by: [(u8, f32); 4] =
                        core::array::from_fn(|k| (b[k], f32::from(b[4 + k]) / sum));
                    let ours = |j: u8| {
                        let node = skin.joints.get(usize::from(j)).copied().unwrap_or(NONE);
                        mine.get(usize::from(node)).copied().unwrap_or(false)
                    };
                    let much: f32 = by.iter().filter(|(j, _)| ours(*j)).map(|(_, w)| w).sum();
                    if much > 0.5 {
                        out.push(Corner {
                            at,
                            by: Ok((s, by)),
                        });
                    }
                }
            }
            _ if mine[usize::from(part.node)] => {
                out.extend(points.map(|at| Corner {
                    at,
                    by: Err(part.node),
                }));
            }
            _ => {}
        }
    }
    out
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;
