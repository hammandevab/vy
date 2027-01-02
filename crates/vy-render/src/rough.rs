//! What a model costs at the most (SPEC-9.3.3), without a look at its
//! triangles. The window's path asks each frame whether a layer fits in the
//! budget, and [`crate::scene3d::charge`] goes through every triangle to
//! say how much of it is used: in a web page with a city of 430 000
//! triangles that took two thirds of a frame. Here each model is measured
//! once, when it is first drawn, and a mesh of it is then never counted for
//! less than it is charged. Only where that does not fit are the largest
//! meshes counted triangle by triangle.

use crate::model::Model;
use crate::scene3d::Few;

/// A ball: its middle and how far out it goes.
type Ball = ([f32; 3], f32);

/// A model's measures: of all of it, of its two halves, of theirs, and so
/// on, those of its triangles that are near each other together.
#[derive(Clone, Debug, Default)]
pub(crate) struct Rough {
    vertices: u64,
    /// All of it first.
    parts: Vec<Part>,
    /// The corners of the parts without halves, each once in a part, and the
    /// triangles in the order of the parts, by their places among those.
    corners: Vec<u16>,
    triangles: Vec<[u8; 3]>,
    /// The joints of the parts, one part's after the other's.
    joints: Vec<Pull>,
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
    /// The sum over the triangles of `a²`.
    aa: f64,
    ball: Ball,
    /// Which of [`Rough::triangles`] are its.
    triangles: (u32, u32),
    /// And of [`Rough::corners`], when it has no halves.
    corners: (u32, u32),
    /// Which of [`Rough::joints`] move it, the one that moves it the most
    /// first.
    joints: (u32, u32),
    /// Its halves, among [`Rough::parts`], when it has any.
    halves: Option<(u32, u32)>,
}

/// A joint that moves a part: its number, the most it weighs in a corner
/// there and how much in all, out of 255; and the sum over the triangles of
/// the square of the most it weighs in a corner times `a`.
///
/// With `to`, what weight goes from that joint to another between two corners
/// of a triangle: the sum of the squares of the most of it.
#[derive(Clone, Copy, Debug)]
struct Pull {
    joint: u8,
    to: Option<u8>,
    most: u8,
    all: u32,
    sum: f64,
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
        r
    }

    /// Measures the triangles `these`, which are the model's from number
    /// `from` in the order they get: each half of them, split across their
    /// longest side, and then all of them from that.
    fn measure(&mut self, model: &Model, these: &mut [([f32; 3], u32)], from: u32) -> Made {
        let at = self.parts.len();
        self.parts.push(Part::default());
        let start = self.corners.len();
        let mut made = if these.len() <= PART {
            for (_, k) in these.iter() {
                let t = corners(model, *k).map(|i| {
                    let its = &self.corners[start..];
                    let at = its.iter().position(|&c| usize::from(c) == i);
                    at.unwrap_or_else(|| {
                        self.corners.push(i as u16);
                        self.corners.len() - 1 - start
                    }) as u8
                });
                self.triangles.push(t);
            }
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
        made.by.sort_by_key(|b| b.to.is_some());
        let first = self.joints.len() as u32;
        self.joints.extend(&made.by);
        self.parts[at] = Part {
            triangles: (from, from + these.len() as u32),
            corners: (start as u32, self.corners.len() as u32),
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

    /// The parts the model falls into that have no more than `most` triangles
    /// each, and those that have no halves.
    #[cfg(any(feature = "gpu", test))]
    pub(crate) fn of_at_most(&self, most: u32) -> Vec<u32> {
        let (mut left, mut out) = (vec![0], Vec::new());
        while let Some(k) = left.pop() {
            let part = &self.parts[k as usize];
            match part.halves {
                Some((a, b)) if part.triangles.1 - part.triangles.0 > most => left.extend([a, b]),
                _ => out.push(k),
            }
        }
        out
    }

    /// How many triangles there are in part `k`.
    pub(crate) fn triangles(&self, k: u32) -> usize {
        let (from, to) = self.parts[k as usize].triangles;
        (to - from) as usize
    }

    /// The corners of part `k`, which has no halves, and its triangles by
    /// their places among them.
    pub(crate) fn few(&self, k: u32) -> Few<'_> {
        let Part {
            corners: (a, b),
            triangles: (c, d),
            ..
        } = self.parts[k as usize];
        Few {
            corners: &self.corners[a as usize..b as usize],
            triangles: &self.triangles[c as usize..d as usize],
        }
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
    /// The joints that move any of it.
    by: Vec<Pull>,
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
        for p in &other.by {
            add(&mut by, *p);
        }
        Made {
            part: Part {
                n: a.n + b.n,
                sides: core::array::from_fn(|k| a.sides[k] + b.sides[k]),
                aa: a.aa + b.aa,
                ball: (mid, r * 1.000_01),
                ..Part::default()
            },
            lo,
            hi,
            by,
        }
    }
}

fn add(by: &mut Vec<Pull>, p: Pull) {
    match by.iter_mut().find(|b| (b.joint, b.to) == (p.joint, p.to)) {
        Some(b) => {
            b.most = b.most.max(p.most);
            b.all += p.all;
            b.sum += p.sum;
        }
        None => by.push(p),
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
        for &(joint, w) in &its[..n] {
            let most = w[0].max(w[1]).max(w[2]);
            let p = Pull {
                joint,
                to: None,
                most: most as u8,
                all: w.iter().sum::<i32>() as u32,
                sum: (f64::from(most) / 255.0 * long).powi(2),
            };
            add(&mut by, p);
        }
        let mut goes: Vec<(u8, u8, i32)> = Vec::new();
        for (x, y) in [(0, 1), (1, 2), (2, 0)] {
            let mut d = its.map(|(_, w)| w[x] - w[y]);
            loop {
                let most = (0..n).max_by_key(|&k| d[k]).unwrap_or(0);
                let least = (0..n).min_by_key(|&k| d[k]).unwrap_or(0);
                let w = d[most].min(-d[least]);
                if w <= 0 {
                    break;
                }
                d[most] -= w;
                d[least] += w;
                let (a, b) = (its[most].0, its[least].0);
                let (a, b) = (a.min(b), a.max(b));
                match goes.iter_mut().find(|g| (g.0, g.1) == (a, b)) {
                    Some(g) => g.2 = g.2.max(w),
                    None => goes.push((a, b, w)),
                }
            }
        }
        for (joint, to, w) in goes {
            let p = Pull {
                joint,
                to: Some(to),
                most: 0,
                all: 0,
                sum: (f64::from(w) / 255.0).powi(2),
            };
            add(&mut by, p);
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
    /// A corner `p` becomes `M p + Σ w_j(p) · D_j p`, with `M` about what the
    /// joints make of it together and `D_j = J_j − M`. And a side from `p` to
    /// `q` becomes `M (q − p) + Σ w_j(q) · D_j (q − p) + Σ (w_j(q) − w_j(p)) ·
    /// J_j p`, where what goes from one joint to another is as long as the
    /// two are apart.
    fn bent(&self, its: &[Pull], all: &[([f32; 12], f32)], first: f32) -> Placed {
        let (mid, r) = self.ball;
        let joints = its.iter().filter(|p| p.to.is_none());
        let sum = joints.clone().map(|p| p.all as f32).sum::<f32>();
        let mut main = [0.0f32; 12];
        for p in joints.clone() {
            let m = &all[usize::from(p.joint)].0;
            for (a, b) in main.iter_mut().zip(m) {
                *a += p.all as f32 / sum * b;
            }
        }
        let own = stretch(&main);
        let out = |m: &[f32; 12], size: f32| size * (len(mid) + r) + len([m[3], m[7], m[11]]);
        let mut far = out(&main, own);
        // How far what `by` makes of a point there is from nothing.
        let less = |a: &[f32; 12], b: &[f32; 12]| core::array::from_fn(|x| a[x] - b[x]);
        // How much longer the sides may be, and how far a corner is moved.
        let (mut more, mut away) = (0.0f64, [(0.0f32, 0.0f32); 16]);
        for (k, p) in its.iter().enumerate() {
            let (m, size) = &all[usize::from(p.joint)];
            if let Some(to) = p.to {
                let by: [f32; 12] = less(m, &all[usize::from(to)].0);
                more += p.sum.sqrt() * f64::from(len(apply(&by, mid)) + r * stretch(&by));
                continue;
            }
            far = far.max(out(m, *size));
            let by: [f32; 12] = less(m, &main);
            let much = stretch(&by);
            more += p.sum.sqrt() * f64::from(much);
            let d = len(apply(&by, mid)) + r * much;
            let k = k.min(15);
            away[k] = (away[k].0.max(d), away[k].1 + f32::from(p.most) / 255.0);
        }
        // The weights in a corner are one in all.
        away.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let (mut moves, mut left) = (0.0, 1.0f32);
        for (d, most) in away {
            moves += d * most.min(left);
            left = (left - most).max(0.0);
        }
        Placed {
            n: self.n,
            sides: self.sides,
            by: main,
            more,
            long: f64::from(own) * self.aa.sqrt() + more,
            mid: apply(&main, mid),
            r: r * own + moves,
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
        // What is cut at `near` lands so far from there, and may land on the
        // other side of the eye when the ends of a side are far apart.
        let cut = off(z1 - z0);
        if z0 < sc.near && cut > 0.25 * sc.near {
            return self.n * w as f64 * h as f64;
        }
        let off = wide + cut;
        let near = f64::from(z0.max(sc.near - cut));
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
