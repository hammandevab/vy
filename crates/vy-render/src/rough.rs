//! What a model costs at the most (SPEC-9.3.3), without a look at its
//! triangles. The window's path asks each frame whether a layer fits in the
//! budget, and [`crate::scene3d::charge`] goes through every triangle to
//! say how much of it is used: in a web page with a city of 430 000
//! triangles that took two thirds of a frame. Here each model is measured
//! once, when it is first drawn, and a mesh of it is then never counted for
//! less than it is charged. Only where that does not fit are the largest
//! meshes counted triangle by triangle.

use crate::model::Model;

/// A ball: its middle and how far out it goes.
type Ball = ([f32; 3], f32);

/// A model's measures: of all of it, of its two halves, of theirs, and so
/// on, those of its triangles that are near each other together.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rough {
    vertices: u64,
    /// All of it first.
    parts: Vec<Part>,
    /// The model's triangles in the order of the parts.
    triangles: Vec<u32>,
    /// The joints of the parts, one part's after the other's.
    joints: Vec<u8>,
}

/// Some triangles of a model. A triangle's `a` is its longest side;
/// `turned` is how much of its corners' weights are not the same, 0 to 1.
///
/// How far a triangle reaches along `u` is the most of `|e · u|` for its
/// sides `e`, whose sum is nothing: its square is two thirds of the sum of
/// the three squares at the most. So `sides`, the sum of `e eᵀ` over all
/// the sides, says it for all of the triangles at once and for any `u`.
#[derive(Clone, Debug, Default)]
struct Part {
    n: f64,
    /// `xx`, `yy`, `zz`, `xy`, `xz` and `yz`.
    sides: [f64; 6],
    /// The sums over the triangles of `a²` and `turned²`.
    aa: f64,
    tt: f64,
    ball: Ball,
    /// Which of [`Rough::triangles`] are its.
    triangles: (u32, u32),
    /// Which of [`Rough::joints`] move it, the one that moves it the most
    /// first.
    joints: (u32, u32),
    /// Its halves, among [`Rough::parts`], when it has any.
    halves: Option<(u32, u32)>,
}

/// How a mesh stands in the world.
pub(crate) struct Stand {
    /// The matrix, and how much longer it makes a length at the most.
    m: ([f32; 12], f32),
    /// For a `BEND`, the same for each joint, the mesh's own after it.
    joints: Vec<([f32; 12], f32)>,
    /// How far out the numbers go on the way there: what the joints and the
    /// matrix move, and how much larger a joint makes the model at the most
    /// before the matrix makes it smaller again.
    far: f32,
    pulls: f32,
}

impl Stand {
    pub(crate) fn new(m: &[f32; 12], joints: Option<&[[f32; 12]]>) -> Stand {
        let far = |m: &[f32; 12]| len([m[3], m[7], m[11]]);
        let size = stretch(m);
        let joints = joints.unwrap_or(&[]);
        let most = joints.iter().map(far).fold(0.0, f32::max);
        let pulls = joints.iter().map(stretch).fold(0.0, f32::max);
        let after = |j: &[f32; 12]| {
            let j = core::array::from_fn(|k| {
                let (r, c) = (4 * (k / 4), k % 4);
                let by = m[r] * j[c] + m[r + 1] * j[4 + c] + m[r + 2] * j[8 + c];
                if c == 3 {
                    by + m[r + 3]
                } else {
                    by
                }
            });
            (j, stretch(&j))
        };
        Stand {
            m: (*m, size),
            joints: joints.iter().map(after).collect(),
            far: most * size + far(m),
            pulls: pulls * size,
        }
    }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    let d = [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt()
}

/// `m` applied to a point.
fn apply(m: &[f32; 12], p: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|r| {
        m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
    })
}

/// The length of `p`.
fn len(p: [f32; 3]) -> f32 {
    dist(p, [0.0; 3])
}

/// How far a point that far out may land from where it should, in the
/// numbers the count is done in: they hold 24 bits.
fn off(far: f32) -> f32 {
    far * 1e-6
}

/// The most `m` makes any length: at least the largest singular value of
/// its three by three, and just that when its columns are square to each
/// other, as a turn's and a size's are.
fn stretch(m: &[f32; 12]) -> f32 {
    let g = |i: usize, j: usize| (0..3).map(|r| m[4 * r + i] * m[4 * r + j]).sum::<f32>();
    (0..3)
        .map(|i| {
            (0..3)
                .map(|j| if i == j { g(i, i) } else { g(i, j).abs() })
                .sum::<f32>()
        })
        .fold(0.0, f32::max)
        .sqrt()
}

/// A part of more triangles than this has halves.
const PART: usize = 48;

impl Rough {
    pub(crate) fn of(model: &Model) -> Rough {
        let p = &model.positions;
        let mut all: Vec<([f32; 3], u32)> = (0..model.triangles() as u32)
            .map(|k| {
                let [a, b, c] = corners(model, k).map(|i| p[i]);
                (core::array::from_fn(|x| a[x] + b[x] + c[x]), k)
            })
            .collect();
        let mut r = Rough {
            vertices: p.len() as u64,
            ..Rough::default()
        };
        if !all.is_empty() {
            r.measure(model, &mut all, 0);
        }
        r.triangles = all.into_iter().map(|t| t.1).collect();
        r
    }

    /// Measures the triangles `these`, which are the model's from number
    /// `from` in the order they get: each half of them, split across their
    /// longest side, and then all of them from that.
    fn measure(&mut self, model: &Model, these: &mut [([f32; 3], u32)], from: u32) -> Made {
        let at = self.parts.len();
        self.parts.push(Part::default());
        let mut made = if these.len() <= PART {
            few(model, these)
        } else {
            let mut lo = [f32::INFINITY; 3];
            let mut hi = [f32::NEG_INFINITY; 3];
            for (p, _) in these.iter() {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
            let long = |k: &usize| hi[*k] - lo[*k];
            let axis = (0..3).max_by(|a, b| long(a).total_cmp(&long(b)));
            let (axis, half) = (axis.unwrap_or(0), these.len() / 2);
            these.select_nth_unstable_by(half, |a, b| a.0[axis].total_cmp(&b.0[axis]));
            let (one, other) = these.split_at_mut(half);
            let first = self.parts.len() as u32;
            let one = self.measure(model, one, from);
            let second = self.parts.len() as u32;
            let other = self.measure(model, other, from + half as u32);
            let mut both = one.and(&other);
            both.part.halves = Some((first, second));
            both
        };
        made.by.sort_unstable_by_key(|b| core::cmp::Reverse(b.1));
        let first = self.joints.len() as u32;
        self.joints.extend(made.by.iter().map(|b| b.0));
        self.parts[at] = Part {
            triangles: (from, from + these.len() as u32),
            joints: (first, self.joints.len() as u32),
            ..made.part.clone()
        };
        made
    }

    /// Part `k` where the mesh stands: 0 is all of it. `None` for a model
    /// without triangles.
    pub(crate) fn placed(&self, k: u32, stand: &Stand) -> Option<Placed> {
        let part = self.parts.get(k as usize)?;
        if stand.joints.is_empty() {
            return Some(part.placed(&stand.m.0, stand.m.1));
        }
        let its = &self.joints[part.joints.0 as usize..part.joints.1 as usize];
        let first = stand.far + stand.pulls * (len(part.ball.0) + part.ball.1);
        Some(part.bent(its, &stand.joints, first))
    }

    /// The halves of part `k`.
    pub(crate) fn halves(&self, k: u32) -> Option<(u32, u32)> {
        self.parts[k as usize].halves
    }

    /// The model's triangles in its part `k`.
    pub(crate) fn triangles(&self, k: u32) -> &[u32] {
        let (from, to) = self.parts[k as usize].triangles;
        &self.triangles[from as usize..to as usize]
    }

    pub(crate) fn vertices(&self) -> u64 {
        self.vertices
    }
}

/// A part being measured.
struct Made {
    part: Part,
    /// The box round it.
    lo: [f32; 3],
    hi: [f32; 3],
    /// The joints that move any of it, and how much.
    by: Vec<(u8, u32)>,
}

impl Made {
    /// Both halves of a part together.
    fn and(&self, other: &Made) -> Made {
        let lo = core::array::from_fn(|k| self.lo[k].min(other.lo[k]));
        let hi = core::array::from_fn(|k| self.hi[k].max(other.hi[k]));
        let mid = core::array::from_fn(|k| 0.5 * (lo[k] + hi[k]));
        let (a, b) = (&self.part, &other.part);
        // The ball round both balls, or round the box when that is less.
        let out = |b: &Ball| dist(b.0, mid) + b.1;
        let r = out(&a.ball).max(out(&b.ball)).min(dist(hi, mid));
        let mut by = self.by.clone();
        for &(j, w) in &other.by {
            add(&mut by, j, w);
        }
        Made {
            part: Part {
                n: a.n + b.n,
                sides: core::array::from_fn(|k| a.sides[k] + b.sides[k]),
                aa: a.aa + b.aa,
                tt: a.tt + b.tt,
                ball: (mid, r * 1.000_01),
                ..Part::default()
            },
            lo,
            hi,
            by,
        }
    }
}

fn add(by: &mut Vec<(u8, u32)>, j: u8, w: u32) {
    match by.iter_mut().find(|b| b.0 == j) {
        Some(b) => b.1 += w,
        None => by.push((j, w)),
    }
}

/// A part without halves, measured triangle by triangle.
fn few(model: &Model, these: &[([f32; 3], u32)]) -> Made {
    let p = &model.positions;
    let of = || these.iter().flat_map(|t| corners(model, t.1).map(|i| p[i]));
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for q in of() {
        for k in 0..3 {
            lo[k] = lo[k].min(q[k]);
            hi[k] = hi[k].max(q[k]);
        }
    }
    let mid = core::array::from_fn(|k| 0.5 * (lo[k] + hi[k]));
    let mut part = Part {
        n: these.len() as f64,
        ball: (mid, of().map(|q| dist(q, mid)).fold(0.0, f32::max)),
        ..Part::default()
    };
    let mut by = Vec::new();
    for (_, k) in these {
        let t = corners(model, *k);
        let [a, b, c] = t.map(|i| p[i]);
        let long = f64::from(dist(a, b).max(dist(b, c)).max(dist(c, a)));
        part.aa += long * long;
        for (p, q) in [(a, b), (b, c), (c, a)] {
            let [x, y, z] = core::array::from_fn(|k| f64::from(q[k]) - f64::from(p[k]));
            let its = [x * x, y * y, z * z, x * y, x * z, y * z];
            for (s, v) in part.sides.iter_mut().zip(its) {
                *s += v;
            }
        }
        let Some(s) = &model.skin else {
            continue;
        };
        // Each joint of the three and what it moves each of them.
        let (mut its, mut n) = ([(0u8, [0i32; 3]); 12], 0);
        for (c, i) in t.into_iter().enumerate() {
            for (&j, &w) in s.of[i].iter().zip(&s.weights[i]) {
                if w == 0 {
                    continue;
                }
                let at = its[..n].iter().position(|b| b.0 == j).unwrap_or(n);
                its[at].0 = j;
                its[at].1[c] += i32::from(w);
                n = n.max(at + 1);
            }
        }
        let mut turned = 0;
        for (x, y) in [(0, 1), (1, 2), (2, 0)] {
            let d = its[..n].iter().map(|(_, w)| (w[x] - w[y]).abs()).sum();
            turned = i32::max(turned, d);
        }
        part.tt += (f64::from(turned) / 510.0).powi(2);
        for (j, w) in &its[..n] {
            add(&mut by, *j, w.iter().sum::<i32>() as u32);
        }
    }
    Made { part, lo, hi, by }
}

fn corners(model: &Model, triangle: u32) -> [usize; 3] {
    let i = 3 * triangle as usize;
    [0, 1, 2].map(|c| usize::from(model.indices[i + c]))
}

impl Part {
    /// It in the world, placed by `m`, which makes a length `size` times
    /// longer at the most.
    fn placed(&self, m: &[f32; 12], size: f32) -> Placed {
        let (mid, r) = self.ball;
        let far = size * (len(mid) + r) + len([m[3], m[7], m[11]]);
        Placed {
            n: self.n,
            sides: self.sides,
            by: *m,
            more: 0.0,
            long: self.aa.sqrt() * f64::from(size),
            mid: apply(m, mid),
            r: r * size,
        }
        .loose(off(far))
    }

    /// It in the world, moved by `its` joints of `all`.
    ///
    /// A side of a triangle from `p` to `q` becomes
    /// `Σ w(p)·J(p − q) + Σ (w(p) − w(q))·J q`: what the first joint makes
    /// it, at the most as much more as another makes of it than that, and
    /// what its ends' weights differ by times how far apart two joints put
    /// the same point.
    fn bent(&self, its: &[u8], all: &[([f32; 12], f32)], first: f32) -> Placed {
        let (mid, r) = self.ball;
        let (mut grows, mut other, mut far) = (0.0f32, 0.0f32, 0.0f32);
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        // How far from where the first joint puts a point the two that put
        // it the farthest away do.
        let mut away = [0.0f32; 2];
        let main = all[usize::from(its[0])].0;
        for (k, &j) in its.iter().enumerate() {
            let (m, own) = &all[usize::from(j)];
            grows = grows.max(*own);
            far = far.max(own * (len(mid) + r) + len([m[3], m[7], m[11]]));
            // A vertex is a mean of where its joints put it: it lies in the
            // box round their balls.
            let at = apply(m, mid);
            for x in 0..3 {
                lo[x] = lo[x].min(at[x] - r * own);
                hi[x] = hi[x].max(at[x] + r * own);
            }
            if k > 0 {
                let by: [f32; 12] = core::array::from_fn(|x| m[x] - main[x]);
                let much = stretch(&by);
                other = other.max(much);
                let d = len(apply(&by, mid)) + r * much;
                if d > away[0] {
                    away = [d, away[0]];
                } else if d > away[1] {
                    away[1] = d;
                }
            }
        }
        let mid = core::array::from_fn(|k| 0.5 * (lo[k] + hi[k]));
        let (o, d) = (f64::from(other), f64::from(away[0] + away[1]));
        Placed {
            n: self.n,
            sides: self.sides,
            by: main,
            more: o * self.aa.sqrt() + d * self.tt.sqrt(),
            long: f64::from(grows) * self.aa.sqrt() + d * self.tt.sqrt(),
            mid,
            r: dist(hi, mid),
        }
        .loose(off(far + first))
    }
}

/// Some triangles in the world.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Placed {
    /// How many.
    n: f64,
    /// Their sides in the model ([`Part::sides`]), and the matrix that
    /// places them.
    sides: [f64; 6],
    by: [f32; 12],
    /// How much longer than that each may be, squared and summed, and the
    /// root of it. Such a root for two is at the most the sum of theirs.
    more: f64,
    /// The same of their longest sides.
    long: f64,
    /// The ball they all are in.
    mid: [f32; 3],
    r: f32,
}

/// What sums in single numbers may be off by.
const SLACK: f64 = 1.02;

/// The rows of `m` along each axis.
fn row(m: &[f32; 12], k: usize) -> [f64; 3] {
    [0, 1, 2].map(|c| f64::from(m[4 * k + c]))
}

fn length(u: [f64; 3]) -> f64 {
    (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt()
}

impl Placed {
    /// With every corner up to `by` from where it was.
    fn loose(mut self, by: f32) -> Placed {
        self.more += 2.0 * f64::from(by) * self.n.sqrt();
        self.long += 2.0 * f64::from(by) * self.n.sqrt();
        self.r += by;
        self
    }

    /// With a `WIND` that moves what is `h` over `foot` by up to `h`
    /// times its strength.
    pub(crate) fn blown(mut self, foot: f32, wind: &vy_dl::Wind) -> Placed {
        let much = (wind.x * wind.x + wind.z * wind.z).sqrt();
        let high = (self.mid[1] + self.r - foot).max(0.0);
        // How quickly `scene3d::sway` changes along the wind is 0.625 at
        // the most, and itself 1.
        let more = f64::from(much * (1.0 + 0.625 * high)) * self.long;
        self.more += more;
        self.long += more;
        self.r += much * high;
        self
    }

    /// How far each reaches along `u`, squared and summed, and the root of
    /// it: at the most.
    fn along(&self, u: [f64; 3]) -> f64 {
        // `u` as the model has it.
        let m = &self.by;
        let [x, y, z] = [0, 1, 2].map(|c| {
            f64::from(m[c]) * u[0] + f64::from(m[4 + c]) * u[1] + f64::from(m[8 + c]) * u[2]
        });
        let s = &self.sides;
        let all = s[0] * x * x
            + s[1] * y * y
            + s[2] * z * z
            + 2.0 * (s[3] * x * y + s[4] * x * z + s[5] * y * z);
        (all.max(0.0) * (2.0 / 3.0)).sqrt() + self.more * length(u)
    }

    /// The most the boxes of its triangles are in all, in a raster, when
    /// how far each reaches across and down, squared and summed, has the
    /// roots `x` and `y` at the most, and it all lies in `wide` x `high`
    /// pixels. Each box is drawn out to whole pixels: less than three more
    /// each way.
    fn boxes(&self, (x, y): (f64, f64), (wide, high): (f64, f64)) -> f64 {
        if wide <= 0.0 || high <= 0.0 {
            return 0.0;
        }
        let sum = x * y + 3.0 * self.n.sqrt() * (x + y) + 9.0 * self.n;
        (SLACK * sum).min(self.n * wide * high)
    }

    /// Of its boxes in a `w` x `h` window at `scale` (SPEC-D.7.1).
    pub(crate) fn window(&self, sc: &vy_dl::Scene, scale: f32, w: usize, h: usize) -> f64 {
        let v = &sc.view;
        let (e, all) = (apply(v, self.mid), stretch(v));
        let far = all * (len(self.mid) + self.r) + len([v[3], v[7], v[11]]);
        let wide = off(far);
        let r = (self.r * all + wide) * 1.001;
        let (z0, z1) = (e[2] - r, e[2] + r);
        if z1 < sc.near || z0 > sc.far {
            return 0.0;
        }
        // What is cut at `near` may land on the other side of the eye, where
        // the ends of a side are that far from it.
        if z0 < sc.near && off(z1 - z0) > 1e-4 * sc.near {
            return self.n * w as f64 * h as f64;
        }
        let off = wide;
        let near = f64::from(z0.max(sc.near));
        let far = f64::from(z1.min(sc.far)).max(near);
        let (f, scale) = (f64::from(sc.focal), f64::from(scale));
        let away = row(v, 2);
        let deep = self.along(away);
        // Along one axis of the window: how many pixels it all lies in, and
        // how far each reaches. A side from `p` to `q` in the eye reaches
        // `f · ((q − p).x − (q − p).z · p.x / p.z) / q.z`.
        let axis = |k: usize, centre: f32, side: usize| {
            let (mid, u) = if k == 1 {
                // Upwards in the eye is upwards in the window.
                (-e[1], row(v, 1).map(|x| -x))
            } else {
                (e[0], row(v, 0))
            };
            let (lo, hi) = (f64::from(mid - r), f64::from(mid + r));
            let (lo, hi) = ((lo / near).min(lo / far), (hi / near).max(hi / far));
            let (c, side) = (f64::from(centre), side as f64);
            let from = (scale * (c + f * lo) - 2.0).clamp(0.0, side);
            let to = (scale * (c + f * hi) + 2.0).clamp(0.0, side);
            // What is outside the window counts no further than its edge.
            let (first, last) = (-c / f, (side / scale - c) / f);
            let (lo, hi) = (lo.clamp(first, last), hi.clamp(first, last));
            let (mid, half) = (0.5 * (lo + hi), 0.5 * (hi - lo));
            let u = core::array::from_fn(|x| u[x] - mid * away[x]);
            let more = 2.0 * f64::from(off) * self.n.sqrt() * (1.0 + lo.abs().max(hi.abs()));
            let reach = self.along(u) + half * deep + more;
            (to - from, scale * f / near * reach)
        };
        let (wide, x) = axis(0, sc.centre[0], w);
        let (high, y) = axis(1, sc.centre[1], h);
        self.boxes((x, y), (wide, high))
    }

    /// Of its boxes in a shadow map of `side` texels a side, seen as
    /// `rows` see it (SPEC-D.7.5).
    pub(crate) fn map(&self, rows: &[[f32; 4]; 3], side: usize) -> f64 {
        let side = side as f64;
        let axis = |k: usize| {
            let [a, b, c, d] = rows[k];
            let one = len([a, b, c]);
            let off = off(one * (len(self.mid) + self.r) + d.abs());
            let at = a * self.mid[0] + b * self.mid[1] + c * self.mid[2] + d;
            let r = (self.r * one + off) * 1.001;
            (f64::from(at - r), f64::from(at + r), f64::from(off))
        };
        let (z0, z1, _) = axis(2);
        if z1 < -1.0 || z0 > 1.0 {
            return 0.0;
        }
        let across = |k: usize| {
            let (lo, hi, off) = axis(k);
            let texel = |v: f64| (0.5 * v + 0.5) * side;
            let from = (texel(lo) - 2.0).clamp(0.0, side);
            let to = (texel(hi) + 2.0).clamp(0.0, side);
            let [a, b, c, _] = rows[k].map(f64::from);
            let reach = self.along([a, b, c]) + 2.0 * off * self.n.sqrt();
            (to - from, 0.5 * side * reach)
        };
        let ((wide, x), (high, y)) = (across(0), across(1));
        self.boxes((x, y), (wide, high))
    }

    /// The ball they all are in.
    #[cfg(feature = "gpu")]
    pub(crate) fn ball(&self) -> Ball {
        (self.mid, self.r)
    }

    /// How many of `lights` may reach it.
    pub(crate) fn reached(&self, lights: &[vy_dl::Light]) -> u32 {
        // By the box round the ball, as a triangle's by its own box.
        let near = |li: &&vy_dl::Light| {
            let d2: f32 = (0..3)
                .map(|k| ((li.at[k] - self.mid[k]).abs() - self.r * 1.001).max(0.0))
                .map(|d| d * d)
                .sum();
            d2 < li.reach * li.reach
        };
        lights.iter().filter(near).count() as u32
    }
}
