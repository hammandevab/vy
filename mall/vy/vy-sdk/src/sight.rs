//! What a scene's eye sees, to leave out of a list what it does not.
//!
//! The client draws what the list holds, and each model costs the frame its
//! triangles whether it is seen or not. A world that stands all round its
//! eye has most of itself behind it: a page that asks a [`Sight`] first has
//! that much more room for what is ahead.

use crate::m3::Scene;
use crate::math::sqrt;
use crate::space::{add, apply, dot, length, scale, sub, M34, V3};

/// How much further a shadow is followed than it falls on even ground: what
/// stands on a height throws a longer one.
const FURTHER: f32 = 1.5;
/// The longest shadow that is followed, in radii of what throws it: a sun
/// on the horizon would never end.
const LONGEST: f32 = 24.0;

/// A box along the world's axes: its middle, and how far it reaches from there
/// along each of them. What is flat or tall is far better held by one than by a
/// ball.
pub type Block = (V3, V3);

/// What a scene's eye sees through its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// Inward normals and where each plane lies: the four sides of the
    /// window and what is before the eye.
    planes: [(V3, f32); 5],
    /// How a shadow falls for each unit of height, and how many units one is
    /// followed for each of a ball's radius.
    fall: V3,
    long: f32,
    /// How much further inside each plane it comes for each of them.
    falls: [f32; 5],
    /// How low the lowest lies that a shadow can fall on ([`Sight::above`]).
    lowest: f32,
    eye: V3,
    focal: f32,
    /// What covers fewer logical pixels than this from its middle to its
    /// edge is left out too; 0 from the start, and then nothing is too
    /// small.
    pub least: f32,
    /// How high the water's mirror lies ([`Sight::mirrored`]).
    mirror: Option<f32>,
}

impl Sight {
    /// The sight of `scene` in a window of `size` logical pixels.
    pub fn new(scene: &Scene, size: (f32, f32)) -> Self {
        let v = &scene.view;
        let row = |k: usize| [v[4 * k], v[4 * k + 1], v[4 * k + 2]];
        let (right, up, ahead) = (row(0), row(1), row(2));
        // The view turns and moves: the eye is what it takes to nothing.
        let eye = scale(
            add(
                add(scale(right, v[3]), scale(up, v[7])),
                scale(ahead, v[11]),
            ),
            -1.0,
        );
        // Through the eye, along an edge of the window `out` pixels off.
        let side = |way: V3, out: f32| {
            let n = sub(scale(ahead, out), scale(way, scene.focal));
            let n = scale(n, 1.0 / length(n).max(1e-6));
            (n, dot(n, eye))
        };
        let [x, y] = scene.centre;
        let sun = scene.sun_dir;
        let low = sun[1].max(0.02);
        let fall = scale(sun, -1.0 / low);
        let planes = [
            side(right, size.0 - x),
            side(scale(right, -1.0), x),
            // The window's y goes down.
            side(scale(up, -1.0), size.1 - y),
            side(up, y),
            (ahead, dot(ahead, eye) + scene.near),
        ];
        Sight {
            planes,
            falls: planes.map(|(n, _)| dot(n, fall)),
            fall,
            long: (2.0 * FURTHER * length(fall)).min(LONGEST) / length(fall),
            lowest: f32::MIN,
            eye,
            focal: scene.focal,
            least: 0.0,
            mirror: None,
        }
    }

    /// The same of a scene whose water mirrors at `height` (the list's
    /// `MIRROR`, SPEC-L.22): what stands above it is seen in it too, also
    /// what is outside the window itself.
    pub fn mirrored(self, height: f32) -> Self {
        Self {
            mirror: Some(height),
            ..self
        }
    }

    /// The same where nothing lies lower than `lowest`: no shadow is followed
    /// further down than that.
    pub fn above(self, lowest: f32) -> Self {
        Self { lowest, ..self }
    }

    /// Where the eye is.
    pub fn eye(&self) -> V3 {
        self.eye
    }

    /// Whether any of a ball of radius `r` round `at` may be seen, itself or
    /// in the water ([`Sight::mirrored`]). True for some that are just
    /// outside, never false for one that is not.
    pub fn sees(&self, at: V3, r: f32) -> bool {
        self.within(at, r)
            || self
                .mirror
                .is_some_and(|h| at[1] + r > h && self.within([at[0], 2.0 * h - at[1], at[2]], r))
    }

    /// Whether any of a ball of radius `r` that is `d` from the eye may be seen
    /// through the window itself: for what there is hundreds of and no water
    /// mirrors, as what floats in the air ([`crate::m3::Sparks`]).
    pub fn holds(&self, d: V3, r: f32) -> bool {
        let [sides @ .., ahead] = &self.planes;
        // (Half of what is all about an eye is behind it: that is asked first.)
        dot(ahead.0, d) > -r && sides.iter().all(|(n, _)| dot(*n, d) > -r)
    }

    fn within(&self, at: V3, r: f32) -> bool {
        self.large(at, r) && self.planes.iter().all(|(n, d)| dot(*n, at) - d > -r)
    }

    /// The same of the ball or the shadow it throws.
    pub fn sees_shadow(&self, at: V3, r: f32) -> bool {
        let down = (r * self.long).min((at[1] + r - self.lowest).max(0.0));
        let tip = add(at, scale(self.fall, down));
        self.large(at, r)
            && self
                .planes
                .iter()
                .all(|(n, d)| dot(*n, at).max(dot(*n, tip)) - d > -r)
    }

    /// [`Sight::sees`] of a box.
    pub fn sees_block(&self, (mid, half): &Block) -> bool {
        let fits = |at: V3| {
            self.planes
                .iter()
                .all(|(n, d)| dot(*n, at) - d > -reach(n, half))
        };
        self.large(*mid, length(*half))
            && (fits(*mid)
                || self.mirror.is_some_and(|h| {
                    mid[1] + half[1] > h && fits([mid[0], 2.0 * h - mid[1], mid[2]])
                }))
    }

    /// [`Sight::sees_shadow`] of a box.
    pub fn sees_block_shadow(&self, (mid, half): &Block) -> bool {
        let r = length(*half);
        let (low, high) = (mid[1] - half[1], mid[1] + half[1]);
        let down = (r * self.long).min((high - self.lowest).max(0.0));
        let Some((from, to)) = self.falls_in((mid, half), (0.0, down)) else {
            return false;
        };
        // What of it was lower than it has fallen by then is in the ground: of
        // the rest there may be none that is in the window.
        let low = low.max(self.lowest + from).min(high);
        let half = [half[0], 0.5 * (high - low), half[2]];
        let mid = [mid[0], 0.5 * (high + low), mid[2]];
        self.large(mid, r) && self.falls_in((&mid, &half), (from, to)).is_some()
    }

    /// Between how far and how far it has fallen a box that falls as its shadow
    /// does is in the window, of the way `from` one `to` another.
    fn falls_in(&self, (mid, half): (&V3, &V3), (from, to): (f32, f32)) -> Option<(f32, f32)> {
        let (mut from, mut to) = (from, to);
        for ((n, d), by) in self.planes.iter().zip(self.falls) {
            // How far inside the plane some of it is at first, and how that
            // changes with each unit it falls.
            let inside = dot(*n, *mid) - d + reach(n, half);
            if by > 0.0 {
                from = from.max(-inside / by);
            } else if by < 0.0 {
                to = to.min(-inside / by);
            } else if inside < 0.0 {
                return None;
            }
            if from > to {
                return None;
            }
        }
        Some((from, to))
    }

    fn large(&self, at: V3, r: f32) -> bool {
        self.least <= 0.0 || r * self.focal >= self.least * length(sub(at, self.eye))
    }
}

/// How far a box reaches from its middle along `n`.
fn reach(n: &V3, half: &V3) -> f32 {
    n[0].abs() * half[0] + n[1].abs() * half[1] + n[2].abs() * half[2]
}

/// The box that holds all of `block` where `at` puts it.
pub fn moved_block(at: &M34, (mid, half): Block) -> Block {
    let wide = |k: usize| reach(&[at[4 * k], at[4 * k + 1], at[4 * k + 2]], &half);
    (apply(at, mid), [wide(0), wide(1), wide(2)])
}

/// A model's corners (`bytes` as `m3_model` reads them, SPEC-D.5.1).
fn corners(model: &[u8]) -> impl Iterator<Item = V3> + '_ {
    let n = model
        .first_chunk::<4>()
        .map_or(0, |b| u32::from_le_bytes(*b) as usize);
    model
        .get(8..)
        .unwrap_or_default()
        .chunks_exact(36)
        .take(n)
        // The twelve bytes in one go: a page counts its fuel, and a
        // bound looked at for every byte cost more than the rest.
        .filter_map(|c| c.first_chunk::<12>())
        .map(|c| -> V3 {
            let [a, b, d, e, f, g, h, i, j, k, l, m] = *c;
            [
                f32::from_le_bytes([a, b, d, e]),
                f32::from_le_bytes([f, g, h, i]),
                f32::from_le_bytes([j, k, l, m]),
            ]
        })
}

/// The box that a model's corners fill; of none, one with no size.
pub fn block(model: &[u8]) -> Block {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in corners(model) {
        for k in 0..3 {
            if p[k] < lo[k] {
                lo[k] = p[k];
            }
            if p[k] > hi[k] {
                hi[k] = p[k];
            }
        }
    }
    if lo[0] > hi[0] {
        return ([0.0; 3], [0.0; 3]);
    }
    (scale(add(lo, hi), 0.5), scale(sub(hi, lo), 0.5))
}

/// The ball round a model's corners: the middle of the box they fill, and how
/// far off the furthest is.
pub fn ball(model: &[u8]) -> (V3, f32) {
    let (mid, _) = block(model);
    let mut far = 0.0;
    for p in corners(model) {
        let d = sub(p, mid);
        let d = dot(d, d);
        if d > far {
            far = d;
        }
    }
    (mid, sqrt(far))
}

/// A ball where `at` puts it: as large as its widest axis makes it.
pub fn moved(at: &M34, (mid, r): (V3, f32)) -> (V3, f32) {
    let axis = |k: usize| length([at[k], at[4 + k], at[8 + k]]);
    let most = axis(0).max(axis(1)).max(axis(2));
    (apply(at, mid), r * most)
}
