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

/// What a scene's eye sees through its window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// Inward normals and where each plane lies: the four sides of the
    /// window and what is before the eye.
    planes: [(V3, f32); 5],
    /// How a shadow falls for each unit of height.
    fall: V3,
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
        Sight {
            planes: [
                side(right, size.0 - x),
                side(scale(right, -1.0), x),
                // The window's y goes down.
                side(scale(up, -1.0), size.1 - y),
                side(up, y),
                (ahead, dot(ahead, eye) + scene.near),
            ],
            fall: scale(sun, -1.0 / low),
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

    fn within(&self, at: V3, r: f32) -> bool {
        self.large(at, r) && self.planes.iter().all(|(n, d)| dot(*n, at) - d > -r)
    }

    /// The same of the ball or the shadow it throws.
    pub fn sees_shadow(&self, at: V3, r: f32) -> bool {
        let long = (2.0 * FURTHER * length(self.fall)).min(LONGEST) / length(self.fall);
        let tip = add(at, scale(self.fall, r * long));
        self.large(at, r)
            && self
                .planes
                .iter()
                .all(|(n, d)| dot(*n, at).max(dot(*n, tip)) - d > -r)
    }

    fn large(&self, at: V3, r: f32) -> bool {
        let far = length(sub(at, self.eye));
        self.least <= 0.0 || r * self.focal >= self.least * far
    }
}

/// The ball round a model's corners (`bytes` as `m3_model` reads them,
/// SPEC-D.5.1): the middle of the box they fill, and how far off the
/// furthest is.
pub fn ball(model: &[u8]) -> (V3, f32) {
    let n = model
        .first_chunk::<4>()
        .map_or(0, |b| u32::from_le_bytes(*b) as usize);
    let corners = || {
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
    };
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in corners() {
        for k in 0..3 {
            if p[k] < lo[k] {
                lo[k] = p[k];
            }
            if p[k] > hi[k] {
                hi[k] = p[k];
            }
        }
    }
    if n == 0 || lo[0] > hi[0] {
        return ([0.0; 3], 0.0);
    }
    let mid = scale(add(lo, hi), 0.5);
    let mut far = 0.0;
    for p in corners() {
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
