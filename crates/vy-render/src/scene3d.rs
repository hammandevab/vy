//! The 3D layer in software (SPEC appendix D.7): the reference. A list
//! whose first op is a valid `SCENE` gets the layer drawn under it, in
//! the whole window, before its other ops (SPEC-D.4.1).
//!
//! Every quantity is an `f32`, as a GPU has it, except the edge functions
//! that decide which samples a triangle covers and the matrices of the
//! sun's shadow map, which are `f64`.
//!
//! The layer is charged against the frame's raster budget before it is
//! drawn (SPEC-D.4.1): [`charge`] says how many of its meshes fit, and
//! [`draw`] draws those. The work of drawing a mesh is bounded by what it
//! is charged: a triangle's box in the window, and in the shadow map.

use std::sync::Arc;

use vy_abi::m3;
use vy_dl::{Mesh, Op, Scene};

use crate::raster::OP_UNITS;
use crate::{ImageCache, Model, RgbaImage};

/// Where a pixel's four samples are, from its upper left corner, as GL's
/// standard 4 x pattern lies in a window counted downwards (SPEC-D.7.2):
/// `vy_abi::m3::SAMPLES`, in pixels.
pub const SAMPLES: [(f32, f32); 4] = [sample(0), sample(1), sample(2), sample(3)];

const fn sample(i: usize) -> (f32, f32) {
    let (x, y) = m3::SAMPLES[i];
    (x as f32 / 16.0, y as f32 / 16.0)
}

const SHADOW: usize = m3::SHADOW_MAP_SIDE as usize;

/// The layer of a list, as SPEC-D.4.2, D.4.3 and D.6.1 allow one: its
/// `SCENE` and the `MESH` right after it whose model and image the drawer
/// has. `None` when the list has no `SCENE`, or one that is not first or
/// not valid, or more `MESH`, triangles or vertices than allowed, or a `SCENE` or
/// `MESH` anywhere after its 3D part (SPEC-D.6.3).
pub fn layer<'a>(ops: &'a [Op], images: &'a ImageCache) -> Option<Layer<'a>> {
    let Some(Op::Scene(scene)) = ops.first() else {
        return None;
    };
    if !scene.is_valid() {
        return None;
    }
    let count = ops[1..]
        .iter()
        .take_while(|op| matches!(op, Op::Mesh(_)))
        .count();
    if ops[1 + count..]
        .iter()
        .any(|op| matches!(op, Op::Scene(_) | Op::Mesh(_)))
        || count > m3::MAX_MESHES as usize
    {
        return None;
    }
    let mut meshes = Vec::with_capacity(count);
    let (mut triangles, mut vertices) = (0u64, 0u64);
    for (at, op) in ops.iter().enumerate().take(count + 1).skip(1) {
        let Op::Mesh(mesh) = op else { unreachable!() };
        let Some(model) = images.models.get(mesh.model) else {
            continue;
        };
        triangles += model.triangles();
        vertices += model.positions.len() as u64;
        if !mesh.values_valid() {
            continue;
        }
        let image = match mesh.image {
            0 => None,
            id => match images.get(id) {
                Ok(img)
                    if img.width == img.height
                        && img.width.is_power_of_two()
                        && img.width <= m3::MAX_IMAGE_SIDE =>
                {
                    Some(img)
                }
                _ => continue,
            },
        };
        meshes.push(Drawn {
            mesh,
            model,
            image,
            at,
        });
    }
    if triangles > m3::MAX_TRIANGLES || vertices > m3::MAX_LIST_VERTICES {
        return None;
    }
    Some(Layer {
        scene,
        meshes,
        images,
    })
}

/// A list's layer: its scene and the meshes that may be drawn.
pub struct Layer<'a> {
    pub(crate) scene: &'a Scene,
    pub(crate) meshes: Vec<Drawn<'a>>,
    /// Where the images' smaller sizes are kept.
    pub(crate) images: &'a ImageCache,
}

/// A `MESH` the drawer has the model and image of (SPEC-D.6.3).
pub(crate) struct Drawn<'a> {
    pub(crate) mesh: &'a Mesh,
    pub(crate) model: &'a Arc<Model>,
    pub(crate) image: Option<&'a RgbaImage>,
    /// Its index in the list.
    at: usize,
}

impl Drawn<'_> {
    /// It is drawn into the shadow map (SPEC-D.7.5).
    pub(crate) fn casts(&self) -> bool {
        let f = i32::from(self.mesh.flags);
        f & m3::UNLIT == 0 && f & m3::CASTS != 0
    }

    /// It looks the shadow map up.
    pub(crate) fn receives(&self) -> bool {
        let f = i32::from(self.mesh.flags);
        f & m3::UNLIT == 0 && f & m3::RECEIVES != 0
    }
}

/// What a layer is charged against the raster budget (SPEC-9.3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Charge {
    /// The layer's first `meshes` meshes fit and are drawn.
    pub meshes: usize,
    /// Units charged for them and the `SCENE`.
    pub units: u64,
    /// The list index of the first `MESH` that did not fit, when one did
    /// not: it and everything after it in the list is not drawn.
    pub cut: Option<usize>,
}

/// Where a point in the eye lands in the window, in physical pixels
/// (SPEC-D.7.1).
fn to_window(sc: &Scene, scale: f32, e: [f32; 3]) -> [f64; 2] {
    [
        f64::from(scale * (sc.centre[0] + sc.focal * e[0] / e[2])),
        f64::from(scale * (sc.centre[1] - sc.focal * e[1] / e[2])),
    ]
}

/// Where a point in the sun's view lands in the shadow map, in texels
/// counted upwards from its lower edge (SPEC-D.7.5).
fn to_map(v: [f32; 3]) -> [f64; 2] {
    let side = SHADOW as f32;
    [
        f64::from((v[0] * 0.5 + 0.5) * side),
        f64::from((v[1] * 0.5 + 0.5) * side),
    ]
}

/// The pixels of the box round `p` in a `w` x `h` window (SPEC-9.3.3).
fn box_units(p: &[[f64; 2]], w: usize, h: usize) -> u64 {
    let (x0, x1, y0, y1) = bounds(p, w, h);
    (x1.saturating_sub(x0) as u64) * (y1.saturating_sub(y0) as u64)
}

fn lerp3(a: &[f32; 3], b: &[f32; 3], t: f32) -> [f32; 3] {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The units of the boxes round the polygons that clipping `tri` to
/// `lo ≤ z ≤ hi` gives, placed by `place` in a `w` x `h` raster.
fn tri_units(
    tri: [[f32; 3]; 3],
    lo: f32,
    hi: f32,
    place: impl Fn([f32; 3]) -> [f64; 2],
    w: usize,
    h: usize,
) -> u64 {
    if tri.iter().all(|v| v[2] >= lo && v[2] <= hi) {
        return box_units(&tri.map(&place), w, h);
    }
    let poly = clip(tri.to_vec(), |v| v[2], lo, hi, lerp3);
    if poly.len() < 3 {
        return 0;
    }
    let p: Vec<[f64; 2]> = poly.into_iter().map(place).collect();
    box_units(&p, w, h)
}

/// What `layer` is charged in a `w` x `h` window at scale `scale` with
/// `budget` units, and how many of its meshes fit (SPEC-D.4.1, by the
/// client's own measure, SPEC-9.3.3): per `MESH`
/// a unit per pixel of the box in the window round each polygon that
/// clipping one of its triangles gives, and when it casts a shadow a unit
/// per texel of the box round it in the shadow map, and [`OP_UNITS`] for
/// it as for any op. The meshes are taken in order while they fit.
///
/// What a mesh is charged does not depend on the others, so the meshes are
/// counted on several threads, and their sum taken in order after.
pub fn charge(layer: &Layer, w: u32, h: u32, scale: f32, budget: u64) -> Charge {
    let (w, h) = (w as usize, h as usize);
    let sc = layer.scene;
    let sun = Sun::new(sc);
    let meshes = &layer.meshes;
    let mut units = vec![0u64; meshes.len()];
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    // A few meshes are counted on this thread alone.
    let triangles: usize = meshes.iter().map(|d| d.model.indices.len() / 3).sum();
    if threads == 1 || triangles < 50_000 {
        let mut scratch = Scratch::default();
        for (u, d) in units.iter_mut().zip(meshes) {
            *u = mesh_units(d, sc, &sun, scale, w, h, &mut scratch);
        }
    } else {
        // Chunks of about the same number of triangles each.
        let per = triangles.div_ceil(threads);
        let mut cuts = vec![0];
        let mut acc = 0;
        for (i, d) in meshes.iter().enumerate() {
            acc += d.model.indices.len() / 3;
            if acc >= per && i + 1 < meshes.len() {
                cuts.push(i + 1);
                acc = 0;
            }
        }
        cuts.push(meshes.len());
        std::thread::scope(|s| {
            let mut rest: &mut [u64] = &mut units;
            for pair in cuts.windows(2) {
                let (part, after) = rest.split_at_mut(pair[1] - pair[0]);
                rest = after;
                let chunk = &meshes[pair[0]..pair[1]];
                let sun = &sun;
                s.spawn(move || {
                    let mut scratch = Scratch::default();
                    for (u, d) in part.iter_mut().zip(chunk) {
                        *u = mesh_units(d, sc, sun, scale, w, h, &mut scratch);
                    }
                });
            }
        });
    }
    let mut used = OP_UNITS;
    for (k, (d, &u)) in meshes.iter().zip(&units).enumerate() {
        if used.saturating_add(u) > budget {
            return Charge {
                meshes: k,
                units: used,
                cut: Some(d.at),
            };
        }
        used += u;
    }
    Charge {
        meshes: meshes.len(),
        units: used,
        cut: None,
    }
}

/// What [`mesh_units`] keeps between meshes: the box of the pixels round
/// where each vertex lands in the window, when the eye sees it between
/// near and far, and of the texels in the shadow map, when the sun's view
/// holds it; [`OUTSIDE`] when it does not.
#[derive(Default)]
struct Scratch {
    win: Vec<[u32; 4]>,
    map: Vec<[u32; 4]>,
}

/// A vertex that the eye or the sun does not hold: its triangles are
/// clipped.
const OUTSIDE: [u32; 4] = [u32::MAX; 4];

/// [`bounds`] of one point. The box of several points is the least of
/// their `x0` and `y0` and the most of their `x1` and `y1`: `floor`,
/// `ceil` and the clamp keep the order of what they are given. A window
/// and the map are far under `u32::MAX` on a side.
///
/// `floor` and `ceil` are worked out on integers here: on a CPU without
/// SSE 4.1 they are calls, four of them for every vertex, and the charge
/// is done for every frame. For a finite `v` the result is the same as
/// [`bounds`] gives.
fn point_bounds(p: [f64; 2], w: usize, h: usize) -> [u32; 4] {
    // `as` saturates; a value that far out is clamped to the edge anyway.
    let floor = |v: f64| {
        let i = v as i64;
        if i as f64 > v {
            i.saturating_sub(1)
        } else {
            i
        }
    };
    let ceil = |v: f64| {
        let i = v as i64;
        if (i as f64) < v {
            i.saturating_add(1)
        } else {
            i
        }
    };
    let clamp = |v: i64, n: usize| v.clamp(0, n as i64) as u32;
    [
        clamp(floor(p[0]), w),
        clamp(ceil(p[0]).saturating_add(1), w),
        clamp(floor(p[1]), h),
        clamp(ceil(p[1]).saturating_add(1), h),
    ]
}

/// The units of the box round three points' boxes: [`box_units`] of the
/// points.
fn boxes_units(a: [u32; 4], b: [u32; 4], c: [u32; 4]) -> u64 {
    let x0 = a[0].min(b[0]).min(c[0]);
    let x1 = a[1].max(b[1]).max(c[1]);
    let y0 = a[2].min(b[2]).min(c[2]);
    let y1 = a[3].max(b[3]).max(c[3]);
    u64::from(x1.saturating_sub(x0)) * u64::from(y1.saturating_sub(y0))
}

/// What one `MESH` is charged (see [`charge`]). Each vertex is placed in
/// the window and the map once, with the box of pixels round it; a
/// triangle whose three vertices need no clipping takes the box round
/// those boxes, which is what [`tri_units`] gives it, and one that does is
/// clipped as [`tri_units`] clips it.
fn mesh_units(
    d: &Drawn,
    sc: &Scene,
    sun: &Sun,
    scale: f32,
    w: usize,
    h: usize,
    s: &mut Scratch,
) -> u64 {
    let mut units = OP_UNITS;
    let casts = d.casts();
    let (positions, m) = (&d.model.positions, &d.mesh.matrix);
    s.win.clear();
    s.map.clear();
    for &p in positions {
        let world = apply(m, p);
        let e = apply(&sc.view, world);
        s.win.push(if e[2] >= sc.near && e[2] <= sc.far {
            point_bounds(to_window(sc, scale, e), w, h)
        } else {
            OUTSIDE
        });
        if casts {
            let l = sun.apply(world);
            s.map.push(if l[2] >= -1.0 && l[2] <= 1.0 {
                point_bounds(to_map(l), SHADOW, SHADOW)
            } else {
                OUTSIDE
            });
        }
    }
    let eye = |i: usize| apply(&sc.view, apply(m, positions[i]));
    let light = |i: usize| sun.apply(apply(m, positions[i]));
    for t in d.model.indices.chunks_exact(3) {
        let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
        let (pa, pb, pc) = (s.win[a], s.win[b], s.win[c]);
        units = units.saturating_add(if pa != OUTSIDE && pb != OUTSIDE && pc != OUTSIDE {
            boxes_units(pa, pb, pc)
        } else {
            tri_units(
                [eye(a), eye(b), eye(c)],
                sc.near,
                sc.far,
                |e| to_window(sc, scale, e),
                w,
                h,
            )
        });
        if casts {
            let (pa, pb, pc) = (s.map[a], s.map[b], s.map[c]);
            units = units.saturating_add(if pa != OUTSIDE && pb != OUTSIDE && pc != OUTSIDE {
                boxes_units(pa, pb, pc)
            } else {
                tri_units(
                    [light(a), light(b), light(c)],
                    -1.0,
                    1.0,
                    to_map,
                    SHADOW,
                    SHADOW,
                )
            });
        }
    }
    units
}

/// An image's smaller sizes (SPEC-D.7.3), RGB, each side a power of two
/// down to 1. The image itself is level 0 and is not copied, so that they
/// add a quarter of its bytes to the image cache (granskning 0037, fynd 3).
pub(crate) struct Mips {
    /// Levels 1 and down: side and texels.
    pub(crate) smaller: Vec<(usize, Vec<[u8; 3]>)>,
}

impl Mips {
    pub(crate) fn new(img: &RgbaImage) -> Self {
        let mut smaller: Vec<(usize, Vec<[u8; 3]>)> = Vec::new();
        let mut s = img.width as usize;
        while s > 1 {
            let h = s / 2;
            let mut next = vec![[0u8; 3]; h * h];
            {
                // The size above: the image itself first.
                let at = |yy: usize, xx: usize, c: usize| -> u16 {
                    match smaller.last() {
                        Some((_, t)) => u16::from(t[yy * s + xx][c]),
                        None => u16::from(img.data[(yy * s + xx) * 4 + c]),
                    }
                };
                for y in 0..h {
                    for x in 0..h {
                        next[y * h + x] = core::array::from_fn(|c| {
                            let sum = at(2 * y, 2 * x, c)
                                + at(2 * y + 1, 2 * x, c)
                                + at(2 * y, 2 * x + 1, c)
                                + at(2 * y + 1, 2 * x + 1, c);
                            ((sum + 2) / 4) as u8
                        });
                    }
                }
            }
            smaller.push((h, next));
            s = h;
        }
        Mips { smaller }
    }
}

/// An image with its smaller sizes, as the 3D layer samples it.
#[derive(Clone, Copy)]
pub(crate) struct Texels<'a> {
    pub(crate) base: &'a RgbaImage,
    pub(crate) mips: &'a Mips,
}

impl Texels<'_> {
    /// How many sizes there are, the image's own included.
    pub(crate) fn levels(&self) -> usize {
        1 + self.mips.smaller.len()
    }

    /// The side of size `level`.
    pub(crate) fn side(&self, level: usize) -> usize {
        match level {
            0 => self.base.width as usize,
            l => self.mips.smaller[l - 1].0,
        }
    }

    /// Texel `i` of size `level`, row by row.
    fn texel(&self, level: usize, i: usize) -> [u8; 3] {
        match level {
            0 => {
                let p = &self.base.data[i * 4..i * 4 + 3];
                [p[0], p[1], p[2]]
            }
            l => self.mips.smaller[l - 1].1[i],
        }
    }

    fn bilinear(&self, level: usize, u: f32, v: f32) -> [f32; 3] {
        let side = self.side(level);
        let n = side as i64;
        let (x, y) = (u * side as f32 - 0.5, v * side as f32 - 0.5);
        let (fx, fy) = (x.floor(), y.floor());
        let (ax, ay) = (x - fx, y - fy);
        // Wrapped first, so that a neighbour of a huge coordinate does not
        // overflow (review 0034, finding 8).
        let (x0, y0) = ((fx as i64).rem_euclid(n), (fy as i64).rem_euclid(n));
        let at = |xx: i64, yy: i64| {
            let t = self.texel(level, (yy.rem_euclid(n) * n + xx.rem_euclid(n)) as usize);
            [f32::from(t[0]), f32::from(t[1]), f32::from(t[2])]
        };
        let (a, b, c, d) = (
            at(x0, y0),
            at(x0 + 1, y0),
            at(x0, y0 + 1),
            at(x0 + 1, y0 + 1),
        );
        core::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * ax;
            let bottom = c[i] + (d[i] - c[i]) * ax;
            (top + (bottom - top) * ay) / 255.0
        })
    }

    /// Trilinear, repeated, at level of detail `lambda` (SPEC-D.7.3).
    fn sample(&self, u: f32, v: f32, lambda: f32) -> [f32; 3] {
        let top = (self.levels() - 1) as f32;
        if lambda <= 0.0 || !lambda.is_finite() && lambda < 0.0 {
            return self.bilinear(0, u, v);
        }
        let lambda = lambda.min(top);
        let d1 = lambda.floor();
        if d1 >= top {
            return self.bilinear(top as usize, u, v);
        }
        let t = lambda - d1;
        let (a, b) = (
            self.bilinear(d1 as usize, u, v),
            self.bilinear(d1 as usize + 1, u, v),
        );
        core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

/// `l` of SPEC-D.7.4: `sun_dir` normed. SPEC-D.6.1 lets `sun_dir` be any
/// vector but zero, also one so short that its squared length is nothing
/// in an `f32`; such a one is first made longer by a power of two, which
/// changes no bit of its direction (granskning 0045, fynd 11). A vector of
/// ordinary length is normed as before, bit for bit.
pub(crate) fn sun_direction(d: [f32; 3]) -> [f32; 3] {
    // 2^-40 and 2^100: the squares of what is left are well inside an f32.
    const SHORT: f32 = 1.0 / 1_099_511_627_776.0;
    const LONGER: f32 = 1_267_650_600_228_229_401_496_703_205_376.0;
    let most = d[0].abs().max(d[1].abs()).max(d[2].abs());
    if most < SHORT {
        norm3(d.map(|v| v * LONGER))
    } else {
        norm3(d)
    }
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `m · (p, 1)` for a 3 x 4 matrix, row by row.
fn apply(m: &[f32; 12], p: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|r| {
        m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
    })
}

/// The cofactor matrix of the upper 3 x 3 of `m`, negated when its
/// determinant is negative: its inverse transpose times the determinant's
/// magnitude, which is defined for every matrix (SPEC-D.7.4). The normal is
/// normalised after it, so only its direction matters.
pub(crate) fn normal_matrix(m: &[f32; 12]) -> [[f32; 3]; 3] {
    let a = |r: usize, c: usize| f64::from(m[4 * r + c]);
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let det = a(0, 0) * cof(0, 0) + a(0, 1) * cof(0, 1) + a(0, 2) * cof(0, 2);
    let sign = if det < 0.0 { -1.0 } else { 1.0 };
    core::array::from_fn(|r| core::array::from_fn(|c| (sign * cof(r, c)) as f32))
}

/// The eye in the world: -R^T t of the view matrix `v` (SPEC-D.7.4).
pub(crate) fn eye_in_world(v: &[f32; 12]) -> [f32; 3] {
    let r = |i: usize, j: usize| f64::from(v[4 * i + j]);
    let t = [f64::from(v[3]), f64::from(v[7]), f64::from(v[11])];
    core::array::from_fn(|j| (-(r(0, j) * t[0] + r(1, j) * t[1] + r(2, j) * t[2])) as f32)
}

/// How far along the normal a point is moved before the shadow map is
/// looked up, for a shadow area of `radius` (SPEC-D.7.5): 2.8 times the
/// radius over the map's side, which is 1.4 of the map's texels, since
/// the map is two radii wide.
pub(crate) fn shadow_offset(radius: f32) -> f32 {
    m3::SHADOW_OFFSET * radius / SHADOW as f32
}

/// The margin a point may be behind the shadow map's depth and still be
/// lit (SPEC-D.7.5): `shadow_reach` / 1000 in the world, which is half of
/// a thousandth of the map's depth, since the map is two reaches deep.
pub(crate) const SHADOW_MARGIN: f32 = 1.0 / m3::SHADOW_MARGIN_DIVISOR / 2.0;

/// The sun's view (SPEC-D.7.5): world to the shadow map's [-1, 1]^3.
pub(crate) struct Sun {
    pub(crate) rows: [[f32; 4]; 3],
}

impl Sun {
    pub(crate) fn new(scene: &Scene) -> Self {
        let l = scene.sun_dir.map(f64::from);
        let len = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        let fwd = [-l[0] / len, -l[1] / len, -l[2] / len];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let mut right = cross(fwd, [0.0, 1.0, 0.0]);
        let rl = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt();
        if rl > 0.0 {
            right = right.map(|v| v / rl);
        } else {
            // The sun straight above or below: any right will do.
            right = [1.0, 0.0, 0.0];
        }
        let up = cross(right, fwd);
        let c = scene.shadow_centre.map(f64::from);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let row = |v: [f64; 3], s: f64| {
            [
                (v[0] / s) as f32,
                (v[1] / s) as f32,
                (v[2] / s) as f32,
                (-dot(v, c) / s) as f32,
            ]
        };
        let (r, reach) = (
            f64::from(scene.shadow_radius),
            f64::from(scene.shadow_reach),
        );
        Sun {
            rows: [row(right, r), row(up, r), row(fwd, reach)],
        }
    }

    fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        core::array::from_fn(|i| {
            let r = &self.rows[i];
            r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]
        })
    }
}

/// A clipped vertex: its position in the window and what is interpolated.
#[derive(Clone, Copy)]
struct Vtx {
    /// The eye's position of it, before projection.
    eye: [f32; 3],
    world: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 3],
}

fn lerp_vtx(a: &Vtx, b: &Vtx, t: f32) -> Vtx {
    let l3 = |x: [f32; 3], y: [f32; 3]| core::array::from_fn(|i| x[i] + (y[i] - x[i]) * t);
    Vtx {
        eye: l3(a.eye, b.eye),
        world: l3(a.world, b.world),
        normal: l3(a.normal, b.normal),
        uv: [
            a.uv[0] + (b.uv[0] - a.uv[0]) * t,
            a.uv[1] + (b.uv[1] - a.uv[1]) * t,
        ],
        color: l3(a.color, b.color),
    }
}

/// Clips a polygon to `lo ≤ key(v) ≤ hi` (Sutherland–Hodgman).
fn clip<T: Copy>(
    poly: Vec<T>,
    key: impl Fn(&T) -> f32,
    lo: f32,
    hi: f32,
    lerp: impl Fn(&T, &T, f32) -> T,
) -> Vec<T> {
    let mut poly = poly;
    for (bound, keep_above) in [(lo, true), (hi, false)] {
        if poly.is_empty() {
            break;
        }
        let inside = |v: &T| {
            if keep_above {
                key(v) >= bound
            } else {
                key(v) <= bound
            }
        };
        let mut out = Vec::with_capacity(poly.len() + 2);
        for i in 0..poly.len() {
            let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
            let (ia, ib) = (inside(a), inside(b));
            if ia {
                out.push(*a);
            }
            if ia != ib {
                let t = (bound - key(a)) / (key(b) - key(a));
                out.push(lerp(a, b, t));
            }
        }
        poly = out;
    }
    poly
}

/// Edge function setup of a triangle in the window: the samples it covers
/// by the top-left rule (SPEC-D.7.2), in `f64`.
struct Edges {
    e: [[f64; 3]; 3],
    /// Whether a sample exactly on edge `i` is covered.
    on: [bool; 3],
}

impl Edges {
    fn new(p: [[f64; 2]; 3]) -> Option<Self> {
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area == 0.0 || !area.is_finite() {
            return None;
        }
        let s = area.signum();
        let mut e = [[0.0; 3]; 3];
        let mut on = [false; 3];
        for i in 0..3 {
            let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
            // E(x, y) = s · ((b - a) × (q - a)), positive inside.
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            e[i] = [-dy * s, dx * s, (dy * a[0] - dx * a[1]) * s];
            // In a window counted downwards: a top edge is level with the
            // inside below it, a left edge has the inside to its right.
            let (ex, ey) = (e[i][0], e[i][1]);
            on[i] = (ey > 0.0 && ex == 0.0) || ex > 0.0;
        }
        Some(Edges { e, on })
    }

    fn covers(&self, x: f64, y: f64) -> bool {
        (0..3).all(|i| {
            let v = self.e[i][0] * x + self.e[i][1] * y + self.e[i][2];
            v > 0.0 || (v == 0.0 && self.on[i])
        })
    }
}

/// The shadow map: the nearest depth per texel, `[0, 1]` along the sun.
struct ShadowMap {
    depth: Vec<f32>,
}

impl ShadowMap {
    /// The map of `meshes`, the layer's meshes that are drawn.
    fn draw(meshes: &[Drawn], sun: &Sun) -> Self {
        let mut map = ShadowMap {
            depth: vec![1.0; SHADOW * SHADOW],
        };
        for d in meshes.iter().filter(|d| d.casts()) {
            let (mesh, model) = (d.mesh, d.model);
            let light: Vec<[f32; 3]> = model
                .positions
                .iter()
                .map(|&p| sun.apply(apply(&mesh.matrix, p)))
                .collect();
            for t in model.indices.chunks_exact(3) {
                let poly = vec![
                    light[t[0] as usize],
                    light[t[1] as usize],
                    light[t[2] as usize],
                ];
                let poly = clip(
                    poly,
                    |v| v[2],
                    -1.0,
                    1.0,
                    |a, b, t| core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t),
                );
                for k in 1..poly.len().saturating_sub(1) {
                    let tri = [poly[0], poly[k], poly[k + 1]];
                    // The map counts rows upwards from y = -1, as GL does.
                    let win: [[f64; 2]; 3] = tri.map(to_map);
                    let Some(edges) = Edges::new(win) else {
                        continue;
                    };
                    let depth = tri.map(|v| v[2] * 0.5 + 0.5);
                    let (x0, x1, y0, y1) = bounds(&win, SHADOW, SHADOW);
                    let plane = Plane::new(&win, depth);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (sx, sy) = (x as f64 + 0.5, y as f64 + 0.5);
                            if !edges.covers(sx, sy) {
                                continue;
                            }
                            let d = plane.at(sx, sy);
                            let slot = &mut map.depth[y * SHADOW + x];
                            if d < *slot {
                                *slot = d;
                            }
                        }
                    }
                }
            }
        }
        map
    }

    /// SPEC-D.7.5: the share of the 3 x 3 texels round `s` that are not
    /// nearer the sun than it, less the margin.
    fn lit(&self, s: [f32; 3], margin: f32) -> f32 {
        if !(0.0..=1.0).contains(&s[0])
            || !(0.0..=1.0).contains(&s[1])
            || !(0.0..=1.0).contains(&s[2])
        {
            return 1.0;
        }
        let side = SHADOW as i64;
        let (x, y) = (
            (s[0] * SHADOW as f32).floor() as i64,
            (s[1] * SHADOW as f32).floor() as i64,
        );
        // The 3 x 3 texels round the point's own.
        let reach = i64::from(m3::SHADOW_TAPS) / 2;
        let mut lit = 0.0;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (qx, qy) = ((x + dx).clamp(0, side - 1), (y + dy).clamp(0, side - 1));
                if s[2] - margin <= self.depth[(qy * side + qx) as usize] {
                    lit += 1.0;
                }
            }
        }
        lit / (m3::SHADOW_TAPS * m3::SHADOW_TAPS) as f32
    }
}

/// The pixels a triangle's box covers in a window of `w` x `h`: columns
/// `x0..x1`, rows `y0..y1`.
fn bounds(p: &[[f64; 2]], w: usize, h: usize) -> (usize, usize, usize, usize) {
    let min = |i: usize| p.iter().map(|v| v[i]).fold(f64::INFINITY, f64::min);
    let max = |i: usize| p.iter().map(|v| v[i]).fold(f64::NEG_INFINITY, f64::max);
    let clamp = |v: f64, n: usize| v.clamp(0.0, n as f64) as usize;
    (
        clamp(min(0).floor(), w),
        clamp(max(0).ceil() + 1.0, w),
        clamp(min(1).floor(), h),
        clamp(max(1).ceil() + 1.0, h),
    )
}

/// A quantity that is affine in the window: `a·x + b·y + c`.
#[derive(Clone, Copy)]
struct Plane {
    a: f32,
    b: f32,
    c: f32,
}

impl Plane {
    fn new(p: &[[f64; 2]; 3], v: [f32; 3]) -> Self {
        let (x0, y0) = (p[0][0], p[0][1]);
        let (x1, y1) = (p[1][0] - x0, p[1][1] - y0);
        let (x2, y2) = (p[2][0] - x0, p[2][1] - y0);
        let det = x1 * y2 - x2 * y1;
        let (d1, d2) = (f64::from(v[1] - v[0]), f64::from(v[2] - v[0]));
        let a = (d1 * y2 - d2 * y1) / det;
        let b = (x1 * d2 - x2 * d1) / det;
        let c = f64::from(v[0]) - a * x0 - b * y0;
        Plane {
            a: a as f32,
            b: b as f32,
            c: c as f32,
        }
    }

    fn at(&self, x: f64, y: f64) -> f32 {
        (f64::from(self.a) * x + f64::from(self.b) * y + f64::from(self.c)) as f32
    }
}

/// Draws the first `meshes` meshes of a list's layer, those that fit in
/// the budget ([`charge`]), into `w` x `h` physical pixels at scale
/// `scale`: opaque RGBA, the canvas the list's other ops are drawn on.
/// Nothing but the canvas is made when no mesh is drawn, and no shadow
/// map when none casts or none receives a shadow, which would change
/// nothing.
pub fn draw(layer: &Layer, w: u32, h: u32, scale: f32, meshes: usize) -> Vec<u8> {
    let (w, h) = (w as usize, h as usize);
    let sc = layer.scene;
    let clear = sc.clear.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let drawn = &layer.meshes[..meshes.min(layer.meshes.len())];
    if drawn.is_empty() {
        let mut out = vec![255u8; w * h * 4];
        for o in out.chunks_exact_mut(4) {
            o[..3].copy_from_slice(&clear);
        }
        return out;
    }
    // The samples' colours and depths, in buffers kept between frames:
    // fresh ones of a 4K window cost more than drawing a small scene
    // (granskning 0035, fynd 5).
    let (mut colour, mut depth) = SAMPLE_BUFFERS.with(|b| std::mem::take(&mut *b.borrow_mut()));
    colour.clear();
    colour.resize(w * h * 4, clear);
    depth.clear();
    depth.resize(w * h * 4, f32::INFINITY);
    let sun = Sun::new(sc);
    let shadows = (drawn.iter().any(|d| d.casts()) && drawn.iter().any(|d| d.receives()))
        .then(|| ShadowMap::draw(drawn, &sun));
    let l = sun_direction(sc.sun_dir);
    let v = &sc.view;
    let eye_world = eye_in_world(v);
    let (near, far) = (sc.near, sc.far);
    let za = (far + near) / (far - near);
    let zb = -2.0 * far * near / (far - near);
    let offset = shadow_offset(sc.shadow_radius);
    let margin = SHADOW_MARGIN;
    for d in drawn {
        let (mesh, model) = (d.mesh, d.model);
        // The image's smaller sizes, made the first time it is drawn and
        // kept with it (SPEC-D.7.3).
        let tex: Option<Texels<'_>> = d.image.and(layer.images.mips(mesh.image));
        let flags = i32::from(mesh.flags);
        let unlit = flags & m3::UNLIT != 0;
        let receives = flags & m3::RECEIVES != 0;
        let nm = normal_matrix(&mesh.matrix);
        let verts: Vec<Vtx> = (0..model.positions.len())
            .map(|i| {
                let world = apply(&mesh.matrix, model.positions[i]);
                let n = model.normals[i];
                Vtx {
                    eye: apply(v, world),
                    world,
                    normal: core::array::from_fn(|r| {
                        nm[r][0] * n[0] + nm[r][1] * n[1] + nm[r][2] * n[2]
                    }),
                    uv: model.uvs[i],
                    color: model.colors[i].map(|c| f32::from(c) / 255.0),
                }
            })
            .collect();
        let side = tex.map_or(1.0, |t| t.side(0) as f32);
        for t in model.indices.chunks_exact(3) {
            let poly = vec![
                verts[t[0] as usize],
                verts[t[1] as usize],
                verts[t[2] as usize],
            ];
            let poly = clip(poly, |v| v.eye[2], near, far, lerp_vtx);
            for k in 1..poly.len().saturating_sub(1) {
                let tri = [poly[0], poly[k], poly[k + 1]];
                let win: [[f64; 2]; 3] = tri.map(|p| to_window(sc, scale, p.eye));
                let Some(edges) = Edges::new(win) else {
                    continue;
                };
                let (x0, x1, y0, y1) = bounds(&win, w, h);
                if x0 >= x1 || y0 >= y1 {
                    continue;
                }
                let inv_w = tri.map(|p| 1.0 / p.eye[2]);
                let zp = Plane::new(&win, tri.map(|p| (za * p.eye[2] + zb) / p.eye[2]));
                let wp = Plane::new(&win, inv_w);
                let over = |f: &dyn Fn(&Vtx) -> f32| {
                    Plane::new(
                        &win,
                        [
                            f(&tri[0]) * inv_w[0],
                            f(&tri[1]) * inv_w[1],
                            f(&tri[2]) * inv_w[2],
                        ],
                    )
                };
                let world: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.world[i]));
                let normal: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.normal[i]));
                let color: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.color[i]));
                let uv: [Plane; 2] = core::array::from_fn(|i| over(&|p| p.uv[i]));
                let ez = over(&|p| p.eye[2]);
                for y in y0..y1 {
                    for x in x0..x1 {
                        let mut wins = [false; 4];
                        let base = (y * w + x) * 4;
                        for (s, &(ox, oy)) in SAMPLES.iter().enumerate() {
                            let (sx, sy) = (x as f64 + f64::from(ox), y as f64 + f64::from(oy));
                            if edges.covers(sx, sy) {
                                let z = zp.at(sx, sy);
                                if z < depth[base + s] {
                                    wins[s] = true;
                                }
                            }
                        }
                        if !wins.iter().any(|&b| b) {
                            continue;
                        }
                        let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                        let iw = wp.at(cx, cy);
                        let get = |p: &Plane| p.at(cx, cy) / iw;
                        let base_rgb = {
                            let c: [f32; 3] = core::array::from_fn(|i| get(&color[i]));
                            let t = match tex {
                                Some(m) => {
                                    let (u, vv) = (get(&uv[0]), get(&uv[1]));
                                    // d(a/w ÷ 1/w): the derivative of a
                                    // perspective interpolant at the centre.
                                    let d = |p: &Plane, dx: bool| {
                                        let (pa, wa) = if dx { (p.a, wp.a) } else { (p.b, wp.b) };
                                        (pa * iw - p.at(cx, cy) * wa) / (iw * iw)
                                    };
                                    let (dudx, dvdx) =
                                        (d(&uv[0], true) * side, d(&uv[1], true) * side);
                                    let (dudy, dvdy) =
                                        (d(&uv[0], false) * side, d(&uv[1], false) * side);
                                    let rho = (dudx * dudx + dvdx * dvdx)
                                        .sqrt()
                                        .max((dudy * dudy + dvdy * dvdy).sqrt());
                                    m.sample(u, vv, rho.log2())
                                }
                                None => [1.0; 3],
                            };
                            [
                                c[0] * t[0] * mesh.tint[0],
                                c[1] * t[1] * mesh.tint[1],
                                c[2] * t[2] * mesh.tint[2],
                            ]
                        };
                        let pos: [f32; 3] = core::array::from_fn(|i| get(&world[i]));
                        let mut c = if unlit {
                            base_rgb
                        } else {
                            let n = norm3(core::array::from_fn(|i| get(&normal[i])));
                            let vdir = norm3([
                                eye_world[0] - pos[0],
                                eye_world[1] - pos[1],
                                eye_world[2] - pos[2],
                            ]);
                            let hv = norm3([l[0] + vdir[0], l[1] + vdir[1], l[2] + vdir[2]]);
                            let nl = dot3(n, l);
                            let s = if nl > 0.0 {
                                if let (true, Some(shadows)) = (receives, &shadows) {
                                    let p = [
                                        pos[0] + n[0] * offset,
                                        pos[1] + n[1] * offset,
                                        pos[2] + n[2] * offset,
                                    ];
                                    let q = sun.apply(p).map(|v| v * 0.5 + 0.5);
                                    shadows.lit(q, margin)
                                } else {
                                    1.0
                                }
                            } else {
                                0.0
                            };
                            let up = 0.5 + 0.5 * n[1];
                            let down = 0.5 - 0.5 * n[1];
                            let mut c: [f32; 3] = core::array::from_fn(|i| {
                                base_rgb[i]
                                    * (sc.sky[i] * up
                                        + sc.ground[i] * down
                                        + sc.sun[i] * nl.max(0.0) * s)
                            });
                            if nl > 0.0 {
                                let spec = mesh.gloss
                                    * dot3(n, hv).max(0.0).powf(
                                        m3::GLOSS_EXPONENT.0 + m3::GLOSS_EXPONENT.1 * mesh.gloss,
                                    )
                                    * s;
                                for (ci, sun) in c.iter_mut().zip(sc.sun) {
                                    *ci += sun * spec;
                                }
                            }
                            c
                        };
                        let d = get(&ez);
                        let t = ((d - sc.fog_start) / (sc.fog_full - sc.fog_start)).clamp(0.0, 1.0)
                            * sc.fog_most;
                        for (ci, fog) in c.iter_mut().zip(sc.fog) {
                            *ci += (fog - *ci) * t;
                        }
                        let out = c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                        for s in 0..4 {
                            if wins[s] {
                                // The depth again: `wins` was decided before
                                // shading, and nothing else wrote in between.
                                let (ox, oy) = SAMPLES[s];
                                depth[base + s] =
                                    zp.at(x as f64 + f64::from(ox), y as f64 + f64::from(oy));
                                colour[base + s] = out;
                            }
                        }
                    }
                }
            }
        }
    }
    let mut out = vec![255u8; w * h * 4];
    for (px, o) in out.chunks_exact_mut(4).enumerate() {
        for c in 0..3 {
            let sum: u16 = (0..4).map(|s| u16::from(colour[px * 4 + s][c])).sum();
            o[c] = ((sum + 2) / 4) as u8;
        }
    }
    if w * h <= KEEP_SAMPLES_UP_TO {
        SAMPLE_BUFFERS.with(|b| *b.borrow_mut() = (colour, depth));
    }
    out
}

/// The largest window, in pixels, whose sample buffers [`draw`] keeps for
/// the next frame: 1920 x 1200, 64 MB on the thread. A larger one has
/// them made every frame and let go after it, so that one frame of a 4K
/// window does not leave 230 MB on a thread that may never draw a layer
/// again (granskning 0037, fynd 3).
pub(crate) const KEEP_SAMPLES_UP_TO: usize = 1920 * 1200;

thread_local! {
    /// [`draw`]'s buffers of the samples, kept for the next frame on this
    /// thread, up to [`KEEP_SAMPLES_UP_TO`].
    static SAMPLE_BUFFERS: std::cell::RefCell<(Vec<[u8; 3]>, Vec<f32>)> =
        const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Model, TextEngine};

    /// The charge's box of a point, worked out on integers, is
    /// [`bounds`]'s: at integers and halves, just off them, far out on
    /// both sides and at the window's edges.
    #[test]
    fn spec_9_3_3_a_points_box_is_the_bounds_of_it() {
        let mut values = vec![
            0.0,
            -0.0,
            0.5,
            -0.5,
            1e-300,
            -1e-300,
            4_095.999_999_999,
            4_096.0,
            4_096.000_000_001,
            1e12,
            -1e12,
            1e19,
            -1e19,
            1e300,
            -1e300,
        ];
        let mut x = 0.123_456_789f64;
        for _ in 0..2000 {
            x = (x * 7919.0 + 0.618_033_988_7).fract();
            values.push((x - 0.5) * 3000.0);
            values.push(((x - 0.5) * 3000.0).round());
            values.push(((x - 0.5) * 3000.0).round() + f64::EPSILON * 1024.0);
        }
        for &a in &values {
            for &b in values.iter().step_by(37) {
                for (w, h) in [(1280, 800), (SHADOW, SHADOW), (1, 1)] {
                    let (x0, x1, y0, y1) = bounds(&[[a, b]], w, h);
                    assert_eq!(
                        point_bounds([a, b], w, h),
                        [x0 as u32, x1 as u32, y0 as u32, y1 as u32],
                        "{a} {b} in {w} x {h}"
                    );
                }
            }
        }
    }
    use vy_dl::DisplayList;

    /// A quad of two triangles from four corners, one colour, normal `n`.
    fn quad(corners: [[f32; 3]; 4], n: [f32; 3], rgb: [u8; 3]) -> Model {
        Model {
            positions: corners.to_vec(),
            normals: vec![n; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![rgb; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            len: 8 + 4 * 36 + 12,
        }
    }

    /// An eye at the origin looking along +z, 32 x 32 pixels, focal 32:
    /// the window spans x and y from -0.5 to 0.5 at distance 1. Grey sky
    /// and ground, a white sun from behind the eye, no fog.
    fn scene() -> Scene {
        Scene {
            view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            focal: 32.0,
            centre: [16.0, 16.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.0, 0.0, -1.0],
            sun: [0.5, 0.5, 0.5],
            sky: [0.25, 0.25, 0.25],
            ground: [0.25, 0.25, 0.25],
            fog: [0.0, 0.0, 1.0],
            fog_start: 50.0,
            fog_full: 60.0,
            fog_most: 0.0,
            shadow_centre: [0.0, 0.0, 5.0],
            shadow_radius: 10.0,
            shadow_reach: 20.0,
            clear: [0.0, 0.0, 0.0],
        }
    }

    fn mesh(model: u32, flags: i32) -> Mesh {
        Mesh {
            model,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            flags: flags as u8,
        }
    }

    /// The reference's picture of `scene` with `models` drawn by `meshes`,
    /// then `after` (2D ops) on top.
    fn draw_list(
        scene: &Scene,
        models: Vec<Model>,
        meshes: &[Mesh],
        after: impl Fn(&mut DisplayList),
    ) -> RgbaImage {
        let mut images = ImageCache::empty(0);
        for m in models {
            images.models.add(m).unwrap();
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(scene).unwrap();
        for m in meshes {
            dl.mesh(m, 2, 4).unwrap();
        }
        after(&mut dl);
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
    }

    /// A wall facing the eye at distance `z`, covering the window.
    fn wall(z: f32, rgb: [u8; 3]) -> Model {
        quad(
            [
                [-9.0, -9.0, z],
                [9.0, -9.0, z],
                [9.0, 9.0, z],
                [-9.0, 9.0, z],
            ],
            [0.0, 0.0, -1.0],
            rgb,
        )
    }

    /// SPEC-D.7.4: a white wall facing a sun behind the eye is lit by sky
    /// and ground half each and the sun fully: 0.25 + 0.5 = 0.75; unlit,
    /// it is its own colour.
    #[test]
    fn spec_d_7_4_light_is_the_rule() {
        let lit = draw_list(
            &scene(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::RECEIVES)],
            |_| {},
        );
        assert_eq!(lit.pixel(16, 16), Some([191, 191, 191, 255]));
        let unlit = draw_list(
            &scene(),
            vec![wall(5.0, [200, 100, 50])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(unlit.pixel(3, 29), Some([200, 100, 50, 255]));
        // Glossy, the sun's highlight adds where the half vector meets the
        // normal: at the window's middle n·h = 1 and it adds sun · gloss.
        let mut glossy = mesh(1, 0);
        glossy.gloss = 0.5;
        let g = draw_list(&scene(), vec![wall(5.0, [128; 3])], &[glossy], |_| {});
        // At the centre of pixel (16, 16) the wall is at (1/64, -1/64) · 5:
        // n·h is a little under 1, to the power 8 + 60.
        let p = [5.0 / 64.0, -5.0 / 64.0, 5.0f64];
        let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        let v = p.map(|c| -c / len);
        let hl = (v[0] * v[0] + v[1] * v[1] + (v[2] - 1.0) * (v[2] - 1.0)).sqrt();
        let nh = -(v[2] - 1.0) / hl;
        let want = (128.0 / 255.0 * 0.75 + 0.5 * 0.5 * nh.powi(68)) * 255.0;
        assert_eq!(want.round(), 159.0, "{want}");
        let got = f64::from(g.pixel(16, 16).unwrap()[0]);
        assert!((got - want).abs() <= 0.5 + 1e-3, "{got} {want}");
    }

    /// SPEC-D.7.6: the fog by distance along the line of sight.
    #[test]
    fn spec_d_7_6_fog_by_distance() {
        let mut sc = scene();
        sc.fog_start = 0.0;
        sc.fog_full = 10.0;
        sc.fog_most = 0.5;
        let img = draw_list(
            &sc,
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        // t = 5/10 · 0.5 = 0.25 of blue over white: (0.75, 0.75, 1).
        assert_eq!(img.pixel(16, 16), Some([191, 191, 255, 255]));
    }

    /// SPEC-D.7.1: a triangle behind the eye draws nothing, one beyond
    /// `far` nothing, one through the near plane what is in front of it;
    /// nothing is divided by zero.
    #[test]
    fn spec_d_7_1_triangles_are_clipped_before_they_are_projected() {
        let behind = draw_list(
            &scene(),
            vec![wall(-5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        assert!(behind.data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        let beyond = draw_list(
            &scene(),
            vec![wall(200.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        assert!(beyond.data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        // A floor from behind the eye to far ahead, below it: through the
        // eye's plane z = 0, where a division would blow up.
        let floor = quad(
            [
                [-50.0, -1.0, -50.0],
                [50.0, -1.0, -50.0],
                [50.0, -1.0, 50.0],
                [-50.0, -1.0, 50.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let img = draw_list(&scene(), vec![floor], &[mesh(1, m3::UNLIT)], |_| {});
        assert_eq!(
            img.pixel(16, 31),
            Some([255, 255, 255, 255]),
            "the floor below"
        );
        assert_eq!(img.pixel(16, 0), Some([0, 0, 0, 255]), "the sky above");
    }

    /// SPEC-D.7.2: an edge across a pixel covers the samples on its side:
    /// a wall whose left edge lies 0.3 into column 20 covers three of its
    /// four samples (at 6, 14 and 10 sixteenths), and the pixel is the
    /// mean, rounded.
    #[test]
    fn spec_d_7_2_four_samples_a_pixel() {
        // x = 20.3 in the window is 4.3/32 at distance 1: at z = 5, 0.671875.
        let x = 4.3 / 32.0 * 5.0;
        let right = quad(
            [
                [x, -9.0, 5.0],
                [9.0, -9.0, 5.0],
                [9.0, 9.0, 5.0],
                [x, 9.0, 5.0],
            ],
            [0.0, 0.0, -1.0],
            [255; 3],
        );
        let img = draw_list(&scene(), vec![right], &[mesh(1, m3::UNLIT)], |_| {});
        assert_eq!(
            img.pixel(20, 16),
            Some([191, 191, 191, 255]),
            "(3 · 255 + 0 + 2) / 4"
        );
        assert_eq!(img.pixel(19, 16), Some([0, 0, 0, 255]));
        assert_eq!(img.pixel(21, 16), Some([255, 255, 255, 255]));
        // The nearer of two walls wins, whichever comes first.
        let near_first = draw_list(
            &scene(),
            vec![wall(5.0, [255, 0, 0]), wall(7.0, [0, 255, 0])],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        let far_first = draw_list(
            &scene(),
            vec![wall(7.0, [0, 255, 0]), wall(5.0, [255, 0, 0])],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(near_first.pixel(16, 16), Some([255, 0, 0, 255]));
        assert_eq!(far_first, near_first);
    }

    /// SPEC-D.7.3: each smaller size is the rounded mean of 2 x 2.
    #[test]
    fn spec_d_7_3_smaller_sizes_are_rounded_means() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                0, 10, 255, 255, 1, 11, 255, 255, 2, 12, 255, 255, 3, 12, 254, 255,
            ],
        };
        let smaller = Mips::new(&img);
        let mips = Texels {
            base: &img,
            mips: &smaller,
        };
        assert_eq!(mips.levels(), 2);
        // (0+1+2+3+2)/4 = 2, (10+11+12+12+2)/4 = 11, (255·3+254+2)/4 = 255.
        assert_eq!(smaller.smaller, vec![(1, vec![[2, 11, 255]])]);
        // Magnified, level 0; minified past the last level, the last.
        assert_eq!(mips.sample(0.25, 0.25, -1.0), [0.0, 10.0 / 255.0, 1.0]);
        assert_eq!(mips.sample(0.5, 0.5, 5.0), [2.0 / 255.0, 11.0 / 255.0, 1.0]);
    }

    /// SPEC-D.7.5: a lid between the sun and a floor shades the floor
    /// beside it, where the slanting sun throws its shadow; not a floor
    /// that does not receive shadows, and an unlit lid casts none.
    #[test]
    fn spec_d_7_5_the_sun_casts_shadows() {
        let mut sc = scene();
        // The sun up and to the right: a lid 2 above the floor throws its
        // shadow 2 to the left of it.
        sc.sun_dir = [1.0, 1.0, 0.0];
        // The eye 10 above the floor, looking straight down, x to the right
        // and z up the window.
        sc.view = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 10.0];
        let floor = quad(
            [
                [-9.0, 0.0, -9.0],
                [9.0, 0.0, -9.0],
                [9.0, 0.0, 9.0],
                [-9.0, 0.0, 9.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let lid = quad(
            [
                [-1.0, 2.0, -1.0],
                [1.0, 2.0, -1.0],
                [1.0, 2.0, 1.0],
                [-1.0, 2.0, 1.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let both = |floor_flags: i32, lid_flags: i32| {
            draw_list(
                &sc,
                vec![floor.clone(), lid.clone()],
                &[mesh(1, floor_flags), mesh(2, lid_flags)],
                |_| {},
            )
        };
        // Lit, the floor is sky + sun · cos 45°: 0.25 + 0.5 · 0.7071 →
        // 154; in shadow, the sky alone: 64. Column 9 is 2 to the left.
        let shaded = both(m3::RECEIVES, m3::CASTS);
        assert_eq!(
            shaded.pixel(2, 16),
            Some([154, 154, 154, 255]),
            "the floor far from the lid"
        );
        assert_eq!(
            shaded.pixel(9, 16),
            Some([64, 64, 64, 255]),
            "in the lid's shadow"
        );
        assert_eq!(
            shaded.pixel(16, 16),
            Some([154, 154, 154, 255]),
            "the lid, lit itself"
        );
        let ignored = both(0, m3::CASTS);
        assert_eq!(
            ignored.pixel(9, 16),
            Some([154, 154, 154, 255]),
            "a floor that receives none"
        );
        let unlit = both(m3::RECEIVES, m3::CASTS | m3::UNLIT);
        assert_eq!(
            unlit.pixel(9, 16),
            Some([154, 154, 154, 255]),
            "an unlit lid casts none"
        );
        let no_cast = both(m3::RECEIVES, 0);
        assert_eq!(
            no_cast.pixel(9, 16),
            Some([154, 154, 154, 255]),
            "a lid that casts none"
        );
    }

    /// SPEC-D.4.1: the list's 2D ops are drawn over the layer.
    #[test]
    fn spec_d_4_1_the_list_is_drawn_over_the_layer() {
        let img = draw_list(
            &scene(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |dl| {
                dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0xFF00_00FF).unwrap();
            },
        );
        assert_eq!(img.pixel(2, 2), Some([255, 0, 0, 255]));
        assert_eq!(img.pixel(20, 20), Some([255, 255, 255, 255]));
    }

    /// SPEC-D.6.3: whoever draws trusts no list: no layer for a `SCENE`
    /// that is not valid or a `MESH` after a 2D op; a `MESH` whose model
    /// is missing draws nothing and the rest does.
    #[test]
    fn spec_d_6_3_the_drawer_trusts_no_list() {
        let white_canvas = |img: &RgbaImage| img.data.iter().all(|&b| b == 255);
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255, 0, 0])).unwrap();
        let render = |bytes: &[u8]| {
            crate::raster::render(bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        // A list as a forged tab could send it, byte by byte.
        let list = |ops: &[Vec<u8>]| {
            let mut b: Vec<u8> = ops.concat();
            b.push(vy_abi::op::END);
            b
        };
        let scene_op = |s: &Scene| {
            let mut b = vec![vy_abi::op::SCENE];
            for v in s.values() {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b
        };
        let mesh_op = |m: &Mesh| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.scene(&scene()).unwrap();
            dl.mesh(m, 1, 3).unwrap();
            dl.bytes()[vy_dl::SCENE_BYTES..].to_vec()
        };
        let rect = {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0xFFFF_FFFF).unwrap();
            dl.bytes().to_vec()
        };
        let good = render(&list(&[scene_op(&scene()), mesh_op(&mesh(1, m3::UNLIT))]));
        assert_eq!(good.pixel(16, 16), Some([255, 0, 0, 255]));
        let mut bad = scene();
        bad.focal = -1.0;
        assert!(white_canvas(&render(&list(&[
            scene_op(&bad),
            mesh_op(&mesh(1, m3::UNLIT))
        ]))));
        assert!(white_canvas(&render(&list(&[
            scene_op(&scene()),
            rect.clone(),
            mesh_op(&mesh(1, m3::UNLIT))
        ]))));
        assert!(white_canvas(&render(&list(&[
            rect.clone(),
            scene_op(&scene())
        ]))));
        let missing = render(&list(&[
            scene_op(&scene()),
            mesh_op(&mesh(9, m3::UNLIT)),
            mesh_op(&mesh(1, m3::UNLIT)),
        ]));
        assert_eq!(
            missing, good,
            "the missing model draws nothing, the next draws"
        );
        let mut flags = mesh(1, m3::UNLIT);
        flags.flags = 8;
        let unknown = render(&list(&[scene_op(&scene()), mesh_op(&flags)]));
        assert_eq!(
            unknown.pixel(16, 16),
            Some([0, 0, 0, 255]),
            "an unknown flag: not drawn"
        );
    }

    /// The bytes of a list of `scene` and `meshes`, then `after`, as
    /// `dl_scene` and `dl_mesh` write them.
    fn list_of(scene: &Scene, meshes: &[Mesh], after: impl Fn(&mut DisplayList)) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(scene).unwrap();
        for m in meshes {
            dl.mesh(m, 2, 4).unwrap();
        }
        after(&mut dl);
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// SPEC-D.4.1: the accounting pass of the fast and GL paths starts
    /// where the layer's charge left off and gives every op of the list a
    /// footprint, the layer's none: an op after the layer is found at its
    /// own index (`GlRaster::build` reads them so), and the report is the
    /// reference's.
    #[test]
    fn spec_d_4_1_the_dry_pass_follows_the_layer() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let list = list_of(&scene(), &[mesh(1, m3::UNLIT), mesh(1, 0)], |dl| {
            dl.rect(2.0, 2.0, 4.0, 4.0, 0.0, 0xFF00_00FF).unwrap();
        });
        let ops = vy_dl::decode(&list).unwrap();
        let lay = layer(&ops, &images).unwrap();
        let budget = crate::raster::raster_budget_units(32, 32);
        let charged = charge(&lay, 32, 32, 1.0, budget);
        let text = vec![None; ops.len()];
        let (report, footprints) =
            crate::raster::dry_pass(&ops, 32, 32, 1.0, &text, &[], &images, charged.units).unwrap();
        assert_eq!(footprints.len(), ops.len());
        assert!(footprints[..3].iter().all(Option::is_none));
        assert!(footprints[3].is_some(), "the rect has its own footprint");
        let mut t = TextEngine::new();
        let want = crate::raster::render(&list, 32, 32, 1.0, &mut t, &images).unwrap();
        assert_eq!(report, want.report);
    }

    /// A model of the triangles `indices` over `positions`, white, facing
    /// the eye, with image coordinates `uvs`.
    fn model(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u16>) -> Model {
        let n = positions.len();
        Model {
            normals: vec![[0.0, 0.0, -1.0]; n],
            colors: vec![[255; 3]; n],
            len: (8 + 36 * n + 2 * indices.len()) as u64,
            positions,
            uvs,
            indices,
        }
    }

    /// SPEC-9.3.3: a mesh costs the pixels of its triangles' boxes in the
    /// window, and when it casts a shadow their texels in the shadow map,
    /// besides its op; a mesh that does not fit is not drawn.
    #[test]
    fn spec_9_3_3_the_layer_is_charged_by_its_boxes() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let charged = |flags: i32, budget: u64| {
            let bytes = list_of(&scene(), &[mesh(1, flags)], |_| {});
            let ops = vy_dl::decode(&bytes).unwrap();
            charge(&layer(&ops, &images).unwrap(), 32, 32, 1.0, budget)
        };
        // Both triangles reach past the 32 x 32 window: each box is all of it.
        let plain = charged(m3::UNLIT, u64::MAX);
        assert_eq!(
            plain,
            Charge {
                meshes: 1,
                units: 2 * OP_UNITS + 2 * 32 * 32,
                cut: None
            }
        );
        // Casting, each box in the shadow map too: the wall's ±9 in a map of
        // ±10 round its middle is texels 102 to 1946, 1 845 a side.
        let casting = charged(m3::CASTS, u64::MAX);
        assert_eq!(casting.units, plain.units + 2 * 1845 * 1845);
        // An unlit mesh casts nothing, whatever its flags say.
        assert_eq!(charged(m3::UNLIT | m3::CASTS, u64::MAX), plain);
        // A budget one unit short: the mesh does not fit and nothing is drawn.
        assert_eq!(
            charged(m3::UNLIT, plain.units - 1),
            Charge {
                meshes: 0,
                units: OP_UNITS,
                cut: Some(1)
            }
        );
    }

    /// SPEC-9.3.3, SPEC-D.7.1: a triangle that reaches behind `near` is
    /// charged the box round the polygon clipping leaves of it (review
    /// 0035, finding 3): here the corners (37.3, 16), (48, 16), (16, -16)
    /// and (16, -5.3), whose box in the 32 x 32 window is columns 16 to 31
    /// and rows 0 to 16.
    #[test]
    fn spec_9_3_3_a_clipped_triangle_is_charged_its_polygon() {
        let mut images = ImageCache::empty(0);
        let tri = model(
            vec![[0.0, 0.0, 0.25], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
            vec![[0.0; 2]; 3],
            vec![0, 1, 2],
        );
        images.models.add(tri).unwrap();
        let bytes = list_of(&scene(), &[mesh(1, m3::UNLIT)], |_| {});
        let ops = vy_dl::decode(&bytes).unwrap();
        let c = charge(&layer(&ops, &images).unwrap(), 32, 32, 1.0, u64::MAX);
        assert_eq!(c.units, 2 * OP_UNITS + 16 * 17);
    }

    /// SPEC-D.4.1: the meshes that fit are drawn; the first that does not,
    /// everything after it and the list's 2D ops are not, and the frame is
    /// reported as over its budget.
    #[test]
    fn spec_d_4_1_what_does_not_fit_is_cut_and_reported() {
        // Twelve casting walls, each nearer than the one before and in a
        // colour of its own, then a white rect over the window. A wall costs
        // its op, 2 · 1 024 pixels and 2 · 1 845² texels; the budget of a
        // 32 x 32 window, 64 Mi units, holds nine.
        let mut images = ImageCache::empty(0);
        for k in 0..12u8 {
            let rgb = [k * 20, 0, 255 - k * 20];
            images
                .models
                .add(wall(9.0 - 0.5 * f32::from(k), rgb))
                .unwrap();
        }
        let meshes: Vec<Mesh> = (1..=12).map(|id| mesh(id, m3::CASTS)).collect();
        let bytes = list_of(&scene(), &meshes, |dl| {
            dl.rect(0.0, 0.0, 32.0, 32.0, 0.0, 0xFFFF_FFFF).unwrap();
        });
        let each = OP_UNITS + 2 * 32 * 32 + 2 * 1845 * 1845;
        let budget = crate::raster_budget_units(32, 32);
        assert_eq!((budget - OP_UNITS) / each, 9);
        let out =
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images).unwrap();
        assert!(out.report.truncated);
        assert_eq!(out.report.ops_done, 10, "the tenth MESH, op 10, is cut");
        assert_eq!(out.report.units, OP_UNITS + 9 * each);
        // The ninth wall is the nearest drawn, lit by sky, ground and sun
        // (0.75 of its colour); neither the tenth nor the rect is drawn.
        assert_eq!(out.image.pixel(16, 16), Some([120, 0, 71, 255]));
    }

    /// SPEC-D.7.8, SPEC-D.4.1: a layer that is left out is left out as if
    /// it had been drawn. When its meshes do not fit the budget the list
    /// is cut at the same op, drawn or not: a window that leaves the layer
    /// out shows the clear colour and nothing of the list's 2D part, and
    /// reports what headless rendering reports (granskning 0045, U1).
    #[test]
    fn spec_d_7_8_a_layer_past_the_budget_is_cut_the_same_when_left_out() {
        // The twelve walls and the rect of the test above, over blue.
        let mut images = ImageCache::empty(0);
        for k in 0..12u8 {
            let rgb = [k * 20, 0, 255 - k * 20];
            images
                .models
                .add(wall(9.0 - 0.5 * f32::from(k), rgb))
                .unwrap();
        }
        let meshes: Vec<Mesh> = (1..=12).map(|id| mesh(id, m3::CASTS)).collect();
        let mut sc = scene();
        sc.clear = [0.0, 0.0, 1.0];
        let bytes = list_of(&sc, &meshes, |dl| {
            dl.rect(0.0, 0.0, 32.0, 32.0, 0.0, 0xFFFF_FFFF).unwrap();
        });
        let drawn =
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images).unwrap();
        assert!(drawn.report.truncated);
        assert_eq!(drawn.report.ops_done, 10, "the tenth MESH is cut");
        // The limit of a window of these pixels.
        let (left, fate) = crate::raster::render_limited(
            &bytes,
            32,
            32,
            1.0,
            &mut TextEngine::new(),
            &images,
            Some(32 * 32),
        )
        .unwrap();
        assert_eq!(fate, crate::LayerFate::LeftOut);
        assert_eq!(left.report, drawn.report, "the same report");
        assert!(
            left.image
                .data
                .chunks_exact(4)
                .all(|p| p == [0, 0, 255, 255]),
            "the clear colour all over: no wall, and no rect after the cut"
        );
    }

    /// SPEC-D.4.1, SPEC-9.3.3, review 0034 finding 2: a million triangles that each
    /// cover the whole window cost hours in the reference without the
    /// budget. Their first mesh alone is a thousand boxes of 1280 x 800,
    /// more than the budget holds, so the layer draws nothing and the
    /// frame is done at once.
    #[test]
    fn spec_d_4_1_a_million_triangles_over_the_window_draw_nothing() {
        let big = model(
            vec![
                [-1.0e4, -1.0e4, 5.0],
                [1.0e4, -1.0e4, 5.0],
                [0.0, 1.0e4, 5.0],
            ],
            vec![[0.0; 2]; 3],
            (0..1000).flat_map(|_| [0u16, 1, 2]).collect(),
        );
        let mut images = ImageCache::empty(0);
        images.models.add(big).unwrap();
        let mut sc = scene();
        sc.focal = 800.0;
        sc.centre = [640.0, 400.0];
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&sc).unwrap();
        for _ in 0..1000 {
            dl.mesh(&mesh(1, m3::UNLIT), 1000, 4).unwrap();
        }
        dl.end().unwrap();
        let out =
            crate::raster::render(dl.bytes(), 1280, 800, 1.0, &mut TextEngine::new(), &images)
                .unwrap();
        assert!(out.report.truncated);
        assert_eq!((out.report.ops_done, out.report.units), (1, OP_UNITS));
        assert!(out.image.data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
    }

    /// SPEC-D.4.3, SPEC-D.6.3: a list past the limits gets no layer, even
    /// when a forged tab writes it byte by byte.
    #[test]
    fn spec_d_4_3_a_list_past_the_limits_gets_no_layer() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let mesh_op = list_of(&scene(), &[mesh(1, m3::UNLIT)], |_| {})
            [vy_dl::SCENE_BYTES..vy_dl::SCENE_BYTES + vy_dl::MESH_BYTES]
            .to_vec();
        let forged = |meshes: usize| {
            let mut b = list_of(&scene(), &[], |_| {});
            b.pop();
            for _ in 0..meshes {
                b.extend_from_slice(&mesh_op);
            }
            b.push(vy_abi::op::END);
            b
        };
        let ops = vy_dl::decode(&forged(m3::MAX_MESHES as usize)).unwrap();
        assert!(layer(&ops, &images).is_some());
        let ops = vy_dl::decode(&forged(m3::MAX_MESHES as usize + 1)).unwrap();
        assert!(layer(&ops, &images).is_none(), "4 097 MESH");
        let mut images = ImageCache::empty(0);
        let tris = model(
            vec![[0.0, 0.0, 5.0], [1.0, 0.0, 5.0], [0.0, 1.0, 5.0]],
            vec![[0.0; 2]; 3],
            (0..1000).flat_map(|_| [0u16, 1, 2]).collect(),
        );
        images.models.add(tris).unwrap();
        let ops = vy_dl::decode(&forged(1000)).unwrap();
        assert!(layer(&ops, &images).is_some());
        let ops = vy_dl::decode(&forged(1001)).unwrap();
        assert!(layer(&ops, &images).is_none(), "1 001 000 triangles");
        // A model of one triangle and 62 500 vertices: 16 of them are a
        // million vertices, 17 too many.
        let mut images = ImageCache::empty(0);
        let n = 62_500;
        let wide = model(
            (0..n).map(|i| [i as f32 * 1e-4, 0.0, 5.0]).collect(),
            vec![[0.0; 2]; n],
            vec![0, 1, 2],
        );
        images.models.add(wide).unwrap();
        let ops = vy_dl::decode(&forged(16)).unwrap();
        assert!(layer(&ops, &images).is_some());
        let ops = vy_dl::decode(&forged(17)).unwrap();
        assert!(layer(&ops, &images).is_none(), "1 062 500 vertices");
    }

    /// SPEC-D.7.2: GL's depth, and at the same depth the triangle drawn
    /// first keeps the sample; each sample is rounded before the mean.
    #[test]
    fn spec_d_7_2_a_tie_keeps_the_first_and_samples_are_rounded() {
        let tie = draw_list(
            &scene(),
            vec![wall(5.0, [255, 0, 0]), wall(5.0, [0, 255, 0])],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(tie.pixel(16, 16), Some([255, 0, 0, 255]));
        // An edge along 2x + y = 1.25 from pixel (16, 16)'s corner covers one
        // of its samples, the one at (2, 6) sixteenths; D3D's pattern, the
        // same mirrored, would cover two. One white sample of four on black:
        // (255 + 2) / 4 = 64.
        let sliver = model(
            vec![
                [0.625 / 32.0, 0.0, 1.0],
                [0.0, -1.25 / 32.0, 1.0],
                [-1.25, 1.25, 1.0],
            ],
            vec![[0.0; 2]; 3],
            vec![0, 1, 2],
        );
        let img = draw_list(&scene(), vec![sliver], &[mesh(1, m3::UNLIT)], |_| {});
        assert_eq!(img.pixel(16, 16), Some([64, 64, 64, 255]));
    }

    /// SPEC-D.7.3: λ from the derivatives. A quad 8 pixels wide that
    /// repeats a 2 x 2 image 8 times has ρ = 2, λ = 1: the 1 x 1 size, the
    /// rounded mean of the four texels. The quad lies a quarter pixel off,
    /// so that pixel (16, 16)'s middle is a texel's middle and λ = 0 would
    /// give that texel's red (review 0035, finding 3).
    #[test]
    fn spec_d_7_3_lambda_picks_the_smaller_size() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        };
        let quad_of = |repeat: f32| {
            // Window columns and rows 12.25 to 20.25; u and v grow right
            // and down, so the middle of pixel (16, 16) is at (4.25, 4.25)
            // for 8 repeats: texel (8.0, 8.0) after the half-texel shift.
            let (lo, hi) = (-3.75 / 32.0, 4.25 / 32.0);
            model(
                vec![
                    [lo, -lo, 1.0],
                    [hi, -lo, 1.0],
                    [hi, -hi, 1.0],
                    [lo, -hi, 1.0],
                ],
                vec![[0.0, 0.0], [repeat, 0.0], [repeat, repeat], [0.0, repeat]],
                vec![0, 1, 2, 0, 2, 3],
            )
        };
        let drawn = |repeat: f32| {
            let mut images = ImageCache::empty(2);
            assert!(images.set_decoded(1, img.clone()));
            images.models.add(quad_of(repeat)).unwrap();
            let mut m = mesh(1, m3::UNLIT);
            m.image = 1;
            let bytes = list_of(&scene(), &[m], |_| {});
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        assert_eq!(drawn(8.0).pixel(16, 16), Some([128, 128, 128, 255]));
        assert_ne!(drawn(1.0).pixel(16, 16), Some([128, 128, 128, 255]));
    }

    /// SPEC-D.7.3: which way the picture lies. A 32 x 32 image over the
    /// 32 x 32 window, one point a pixel: `(u, v) = (0, 0)` is the upper
    /// left corner of the image's upper left point, `u` grows to the right
    /// and `v` downwards, and a point's middle is at its half, so pixel
    /// `(i, j)` is exactly point `(i, j)`. The image's alpha is not read;
    /// and with no image the mesh is its own colour, as under a white one.
    #[test]
    fn spec_d_7_3_the_picture_lies_from_its_upper_left_and_has_no_alpha() {
        let mut data = Vec::new();
        for j in 0..32u32 {
            for i in 0..32u32 {
                // Red by the column, green by the row, and an alpha that
                // would show if it were read.
                data.extend([(i * 8) as u8, (j * 8) as u8, 77, ((i + j) * 4) as u8]);
            }
        }
        let img = RgbaImage {
            width: 32,
            height: 32,
            data,
        };
        // The window's corners at distance 1, upper left first.
        let over = model(
            vec![
                [-0.5, 0.5, 1.0],
                [0.5, 0.5, 1.0],
                [0.5, -0.5, 1.0],
                [-0.5, -0.5, 1.0],
            ],
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            vec![0, 1, 2, 0, 2, 3],
        );
        let drawn = |image: u16| {
            let mut images = ImageCache::empty(2);
            assert!(images.set_decoded(1, img.clone()));
            images.models.add(over.clone()).unwrap();
            let mut m = mesh(1, m3::UNLIT);
            m.image = image;
            let bytes = list_of(&scene(), &[m], |_| {});
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        let with = drawn(1);
        for (i, j) in [(0u32, 0u32), (31, 0), (0, 31), (31, 31), (5, 20), (20, 5)] {
            assert_eq!(
                with.pixel(i, j),
                Some([(i * 8) as u8, (j * 8) as u8, 77, 255]),
                "pixel ({i}, {j}) is not point ({i}, {j}) of the image"
            );
        }
        assert_eq!(
            drawn(0).pixel(5, 20),
            Some([255, 255, 255, 255]),
            "a mesh without an image is not its own colour"
        );
    }

    /// SPEC-D.7.4: the sky lights what faces up and the ground what faces
    /// down, half each what faces the horizon. With the sun dark, a white
    /// floor is the sky's colour, a white ceiling the ground's, and a
    /// white wall the mean of the two.
    #[test]
    fn spec_d_7_4_the_sky_is_above_and_the_ground_below() {
        let mut sc = scene();
        sc.sun = [0.0; 3];
        sc.sky = [0.6, 0.4, 0.2];
        sc.ground = [0.12, 0.32, 0.52];
        // A floor one below the eye and a ceiling one above, from 2 to 8
        // ahead, and a wall across at 9.
        let level = |y: f32, n: [f32; 3]| {
            quad(
                [[-9.0, y, 2.0], [9.0, y, 2.0], [9.0, y, 8.0], [-9.0, y, 8.0]],
                n,
                [255; 3],
            )
        };
        let img = draw_list(
            &sc,
            vec![
                level(-1.0, [0.0, 1.0, 0.0]),
                level(1.0, [0.0, -1.0, 0.0]),
                wall(9.0, [255; 3]),
            ],
            &[mesh(1, 0), mesh(2, 0), mesh(3, 0)],
            |_| {},
        );
        // A row 8.5 pixels under the middle sees the floor at 32 / 8.5 =
        // 3.8 ahead, and the same over it the ceiling; the middle the wall.
        assert_eq!(
            img.pixel(16, 24),
            Some([153, 102, 51, 255]),
            "a floor is lit by the sky alone"
        );
        assert_eq!(
            img.pixel(16, 7),
            Some([31, 82, 133, 255]),
            "a ceiling is lit by the ground alone"
        );
        assert_eq!(
            img.pixel(16, 16),
            Some([92, 92, 92, 255]),
            "a wall is lit by half of each"
        );
        // And in between by the height of the normal as it is, not by a
        // step or a curve: a wall whose normal leans three in five up is
        // lit 0.8 by the sky and 0.2 by the ground, and one that leans
        // as much down the other way round.
        for (ny, want) in [(0.6, [129, 98, 67, 255]), (-0.6, [55, 86, 116, 255])] {
            let leaning = quad(
                [
                    [-9.0, -9.0, 9.0],
                    [9.0, -9.0, 9.0],
                    [9.0, 9.0, 9.0],
                    [-9.0, 9.0, 9.0],
                ],
                [0.0, ny, -0.8],
                [255; 3],
            );
            let img = draw_list(&sc, vec![leaning], &[mesh(1, 0)], |_| {});
            assert_eq!(img.pixel(16, 16), Some(want), "a normal {ny} up");
        }
    }

    /// SPEC-D.7.4: `l` is `sun_dir` normed, however short it is. A sun
    /// direction too short for its squared length to be anything in an
    /// `f32` lights the floor as the same direction of length one does,
    /// to the byte; and so do a long one and a slanted one (granskning
    /// 0045, fynd 11).
    #[test]
    fn spec_d_7_4_a_short_sun_is_still_a_direction() {
        let floor = quad(
            [
                [-9.0, -1.0, 2.0],
                [9.0, -1.0, 2.0],
                [9.0, -1.0, 8.0],
                [-9.0, -1.0, 8.0],
            ],
            [0.0, 1.0, 0.0],
            [200, 150, 100],
        );
        let lit_by = |sun_dir: [f32; 3]| {
            let mut sc = scene();
            sc.sun_dir = sun_dir;
            let mut m = mesh(1, 0);
            m.gloss = 0.5;
            draw_list(&sc, vec![floor.clone()], &[m], |_| {})
        };
        for (unit, same) in [
            (
                [0.0, 1.0, 0.0],
                vec![[0.0, 1e-30, 0.0], [0.0, 1e-40, 0.0], [0.0, 1e6, 0.0]],
            ),
            (
                [0.6, 0.8, 0.0],
                vec![[3e-31, 4e-31, 0.0], [3e-40, 4e-40, 0.0], [3e5, 4e5, 0.0]],
            ),
        ] {
            let want = lit_by(unit);
            assert_ne!(
                want.pixel(16, 24),
                lit_by([0.0, -1.0, 0.0]).pixel(16, 24),
                "the sun lights the floor"
            );
            for d in same {
                let got = lit_by(d);
                let off = got
                    .data
                    .iter()
                    .zip(&want.data)
                    .map(|(a, b)| a.abs_diff(*b))
                    .max();
                assert!(
                    off <= Some(1),
                    "sun_dir {d:?} is off by {off:?} from {unit:?}"
                );
            }
        }
        // A direction of ordinary length is normed as it always was.
        for d in [[0.0f32, 0.0, -1.0], [0.3, 0.8, 0.5], [-2.0, 7.0, 0.25]] {
            assert_eq!(sun_direction(d), norm3(d));
        }
        assert_eq!(sun_direction([0.0, 1e-40, 0.0]), [0.0, 1.0, 0.0]);
        assert_eq!(sun_direction([0.0, 0.0, -1e-30]), [0.0, 0.0, -1.0]);
    }

    /// SPEC-D.7.3: `ρ` is the greatest of the two lengths, not the least.
    /// A 4 x 4 image of black and white columns drawn just under four of
    /// its points to a pixel across and one to a pixel down has λ = log2
    /// 3.875 = 1.95, its 2 x 2 and 1 x 1 sizes, which are both grey all
    /// over; by the lesser length it would be read as it is, in black
    /// and white, at a place in the image that drifts from pixel to
    /// pixel.
    #[test]
    fn spec_d_7_3_the_size_follows_the_greater_stretch() {
        let img = RgbaImage {
            width: 4,
            height: 4,
            data: (0..16)
                .flat_map(|i| if i % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] })
                .collect(),
        };
        // First u goes 31 times round the image over the 32 pixels
        // across and v a quarter round for every pixel down: the greater
        // length is the one along the window's x. Then the other way
        // round, u a quarter round for every pixel across and v 31 times
        // round over the 32 pixels down: the greater is the one along y,
        // and by the one along x alone the columns would be read as they
        // are (granskning 0045, U6).
        for (name, uvs) in [
            ("across", [[0.0, 0.0], [31.0, 0.0], [31.0, 8.0], [0.0, 8.0]]),
            ("down", [[0.0, 0.0], [8.0, 0.0], [8.0, 31.0], [0.0, 31.0]]),
        ] {
            let over = model(
                vec![
                    [-0.5, 0.5, 1.0],
                    [0.5, 0.5, 1.0],
                    [0.5, -0.5, 1.0],
                    [-0.5, -0.5, 1.0],
                ],
                uvs.to_vec(),
                vec![0, 1, 2, 0, 2, 3],
            );
            let mut images = ImageCache::empty(2);
            assert!(images.set_decoded(1, img.clone()));
            images.models.add(over).unwrap();
            let mut m = mesh(1, m3::UNLIT);
            m.image = 1;
            let bytes = list_of(&scene(), &[m], |_| {});
            let drawn = crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image;
            for x in 0..32 {
                assert_eq!(
                    drawn.pixel(x, 16),
                    Some([128, 128, 128, 255]),
                    "stretched {name}: pixel {x} of row 16 is not of the image's smaller sizes"
                );
            }
        }
    }

    /// SPEC-D.7.2, SPEC-D.7.5: the numbers of the rules are the ones of
    /// `vy_abi::m3`, which the listing of ABI 1.1 holds, and they come
    /// out as the rules have them: the four samples, a point moved 2.8
    /// radii over the map's side, and a margin of a thousandth of the
    /// reach, which is half a thousandth of the map's depth.
    #[test]
    fn spec_d_7_5_the_numbers_are_the_abis() {
        assert_eq!(
            SAMPLES,
            [
                (6.0 / 16.0, 14.0 / 16.0),
                (14.0 / 16.0, 10.0 / 16.0),
                (2.0 / 16.0, 6.0 / 16.0),
                (10.0 / 16.0, 2.0 / 16.0),
            ]
        );
        assert_eq!(SHADOW, 2048);
        assert_eq!(shadow_offset(2048.0), 2.8);
        assert_eq!(shadow_offset(10.0), 2.8 * 10.0 / 2048.0);
        assert_eq!(SHADOW_MARGIN, 0.0005);
    }

    /// SPEC-D.7.4: where the eye is. The highlight is taken halfway
    /// between the sun and the direction from the point to the eye, and
    /// the eye is at -Rᵀ·t of `view` = [R | t]: for a view that turns the
    /// world a quarter and doubles it, that is not where the lines of
    /// sight meet, and the rule is the formula. The wall faces a sun
    /// behind the eye; twelve pixels right of the middle the highlight is
    /// what the formula gives, far from what the meeting point would.
    #[test]
    fn spec_d_7_4_the_eye_is_where_the_formula_says() {
        let mut sc = scene();
        // e = 2·R·p + t, with R turning world x into the line of sight
        // and world z into the eye's left, and t four ahead.
        sc.view = [0.0, 0.0, -2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 4.0];
        sc.sun_dir = [-1.0, 0.0, 0.0];
        // A wall across world x = 0.5, at 5 along the line of sight.
        let across = quad(
            [
                [0.5, -9.0, 9.0],
                [0.5, -9.0, -9.0],
                [0.5, 9.0, -9.0],
                [0.5, 9.0, 9.0],
            ],
            [-1.0, 0.0, 0.0],
            [128; 3],
        );
        let mut glossy = mesh(1, 0);
        glossy.gloss = 1.0;
        let img = draw_list(&sc, vec![across], &[glossy], |_| {});
        // The middle of pixel (28, 16): 12.5 right and half a pixel down.
        let e = [5.0 * 12.5 / 32.0, -5.0 * 0.5 / 32.0, 5.0f64];
        let p = [(e[2] - 4.0) / 2.0, e[1] / 2.0, -e[0] / 2.0];
        let colour = |eye: [f64; 3]| {
            let v = [eye[0] - p[0], eye[1] - p[1], eye[2] - p[2]];
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let h = [v[0] / len - 1.0, v[1] / len, v[2] / len];
            let hl = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
            let nh = -h[0] / hl;
            (128.0 / 255.0 * 0.75 + 0.5 * nh.powi(128)) * 255.0
        };
        // -Rᵀ·t with R the view's first three columns: (-8, 0, 0). The
        // lines of sight meet at (-2, 0, 0).
        let (want, meeting) = (colour([-8.0, 0.0, 0.0]), colour([-2.0, 0.0, 0.0]));
        assert!((want - meeting).abs() > 50.0, "{want} {meeting}");
        let got = f64::from(img.pixel(28, 16).unwrap()[0]);
        assert!(
            (got - want).abs() <= 1.0,
            "the highlight is {got}; the eye at -Rᵀ·t gives {want}, the meeting point {meeting}"
        );
    }

    /// SPEC-D.7.6: the fog is by depth along the line of sight, not by
    /// distance from the eye. A wall across at 5 is at the same depth in
    /// every pixel, and with fog from 0 to 10 it is half fog everywhere:
    /// in the corner, where it is 5.8 from the eye, as in the middle.
    #[test]
    fn spec_d_7_6_fog_is_by_depth_not_by_distance() {
        let mut sc = scene();
        sc.fog_start = 0.0;
        sc.fog_full = 10.0;
        sc.fog_most = 1.0;
        let img = draw_list(
            &sc,
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        for at in [(16, 16), (1, 1), (30, 2), (2, 30)] {
            assert_eq!(
                img.pixel(at.0, at.1),
                Some([128, 128, 255, 255]),
                "the fog at {at:?}"
            );
        }
    }

    /// SPEC-D.7.3: between two sizes the picture is blended by what is
    /// left of λ. A 2 x 2 image drawn at one and a half points a pixel
    /// has λ = log2 1.5 = 0.585: 0.415 of the image itself and 0.585 of
    /// its 1 x 1 size, the grey mean of its four points. The middle of
    /// pixel (16, 16) is the middle of the white point, and that of
    /// (17, 16) halfway between the blue and the white.
    #[test]
    fn spec_d_7_3_two_sizes_are_blended_by_the_rest_of_lambda() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        };
        // u · 2 = 1.5 · x + 0.75 over the window's 32 columns, v likewise.
        let (lo, hi) = (0.375, (1.5 * 32.0 + 0.75) / 2.0);
        let over = model(
            vec![
                [-0.5, 0.5, 1.0],
                [0.5, 0.5, 1.0],
                [0.5, -0.5, 1.0],
                [-0.5, -0.5, 1.0],
            ],
            vec![[lo, lo], [hi, lo], [hi, hi], [lo, hi]],
            vec![0, 1, 2, 0, 2, 3],
        );
        let mut images = ImageCache::empty(2);
        assert!(images.set_decoded(1, img));
        images.models.add(over).unwrap();
        let mut m = mesh(1, m3::UNLIT);
        m.image = 1;
        let bytes = list_of(&scene(), &[m], |_| {});
        let drawn = crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image;
        let rest = 1.5f64.log2();
        let blend = |own: f64| (own + (128.0 - own) * rest).round() as u8;
        assert_eq!((blend(255.0), blend(127.5)), (181, 128));
        assert_eq!(
            drawn.pixel(16, 16),
            Some([181, 181, 181, 255]),
            "the white point, and 0.585 of the grey size"
        );
        assert_eq!(
            drawn.pixel(17, 16),
            Some([128, 128, 181, 255]),
            "between the blue and the white point, and 0.585 of the grey size"
        );
    }

    /// SPEC-D.7.5: the two numbers of the shadow. A point is moved 2.8
    /// radii over the map's side along its normal before it is looked up, and is
    /// lit when it is at most `shadow_reach` / 1000 behind what the map
    /// holds. Under a sun straight above, a floor that casts and receives
    /// is not in its own shadow, and a sheet just over it shades it only
    /// from higher up than the two together: with a radius of 10 and a
    /// reach of 20 that is 0.0137 + 0.02, with 40 and 2 it is 0.0547 +
    /// 0.002. The eye is under the floor and sees its underside, which is
    /// lit as its normal says.
    #[test]
    fn spec_d_7_5_the_offset_and_the_margin_of_the_shadow() {
        let level = |y: f32| {
            quad(
                [[-9.0, y, 2.0], [9.0, y, 2.0], [9.0, y, 8.0], [-9.0, y, 8.0]],
                [0.0, 1.0, 0.0],
                [255; 3],
            )
        };
        let floor_under = |radius: f32, reach: f32, over: f32| {
            let mut sc = scene();
            sc.sun_dir = [0.0, 1.0, 0.0];
            sc.shadow_centre = [0.0, 1.0, 5.0];
            sc.shadow_radius = radius;
            sc.shadow_reach = reach;
            let img = draw_list(
                &sc,
                vec![level(1.0), level(1.0 + over)],
                &[mesh(1, m3::CASTS | m3::RECEIVES), mesh(2, m3::CASTS)],
                |_| {},
            );
            img.pixel(16, 7).unwrap()
        };
        // Sky on what faces up, and the sun: 0.25 + 0.5; without it 0.25.
        let (lit, shaded) = ([191, 191, 191, 255], [64, 64, 64, 255]);
        for (radius, reach, under, past) in [(10.0, 20.0, 0.031, 0.036), (40.0, 2.0, 0.054, 0.059)]
        {
            let at = 2.8 * radius / 2048.0 + reach / 1000.0;
            assert!(under < at && at < past, "{at}");
            assert_eq!(
                floor_under(radius, reach, under),
                lit,
                "radius {radius}, reach {reach}: a sheet {under} over the floor shades it"
            );
            assert_eq!(
                floor_under(radius, reach, past),
                shaded,
                "radius {radius}, reach {reach}: a sheet {past} over the floor does not shade it"
            );
        }
    }

    /// SPEC-D.7.4: the normal goes through the cofactor matrix. A wall
    /// flattened to its plane by a matrix of determinant 0 is lit as the
    /// wall is, not black; and a plane stretched along x gets the normal
    /// of the inverse transpose.
    #[test]
    fn spec_d_7_4_the_normal_goes_through_the_cofactors() {
        let mut flat = mesh(1, 0);
        flat.matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 5.0];
        let img = draw_list(&scene(), vec![wall(0.0, [255; 3])], &[flat], |_| {});
        assert_eq!(img.pixel(16, 16), Some([191, 191, 191, 255]));
        // The plane x + z = 2.5, normal (-1, 0, -1), stretched twice along
        // x: x/2 + z = 2.5, whose normal is (-1, 0, -2) normalised. Lit by
        // the sun behind the eye: 0.25 + 0.5 · 2/√5 = 0.6972 → 178. The
        // stretch itself would give 121, and no transform 154.
        let mut slant = quad(
            [
                [-5.0, -9.0, 7.5],
                [5.0, -9.0, -2.5],
                [5.0, 9.0, -2.5],
                [-5.0, 9.0, 7.5],
            ],
            [-1.0, 0.0, -1.0],
            [255; 3],
        );
        slant.len = 8 + 4 * 36 + 12;
        let mut wide = mesh(1, 0);
        wide.matrix = [2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let img = draw_list(&scene(), vec![slant], &[wide], |_| {});
        assert_eq!(img.pixel(16, 16), Some([178, 178, 178, 255]));
        // Mirrored along x the determinant is negative: the cofactors turn
        // the normal away from the sun and the sign turns it back, so the
        // wall is lit as before (191), not by the sky alone (64).
        let mut mirrored = mesh(1, 0);
        mirrored.matrix = [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let img = draw_list(&scene(), vec![wall(5.0, [255; 3])], &[mirrored], |_| {});
        assert_eq!(img.pixel(16, 16), Some([191, 191, 191, 255]));
    }

    /// SPEC-D.7.5: with the sun straight above the map's right is the
    /// world's x, and a lid throws its shadow straight down.
    #[test]
    fn spec_d_7_5_a_sun_straight_above_casts_straight_down() {
        let mut sc = scene();
        sc.sun_dir = [0.0, 1.0, 0.0];
        // The eye 10 above the floor, looking straight down (as in
        // `spec_d_7_5_the_sun_casts_shadows`).
        sc.view = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 10.0];
        let floor = quad(
            [
                [-9.0, 0.0, -9.0],
                [9.0, 0.0, -9.0],
                [9.0, 0.0, 9.0],
                [-9.0, 0.0, 9.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        // A lid 2 above the floor from x = 3 to 5: in the window from column
        // 28 on, its shadow on the floor from column 25.6 on.
        let lid = quad(
            [
                [3.0, 2.0, -1.0],
                [5.0, 2.0, -1.0],
                [5.0, 2.0, 1.0],
                [3.0, 2.0, 1.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let img = draw_list(
            &sc,
            vec![floor, lid],
            &[mesh(1, m3::RECEIVES), mesh(2, m3::CASTS)],
            |_| {},
        );
        // Lit, sky and sun: 0.75 → 191; in the shadow, the sky alone: 64.
        assert_eq!(img.pixel(22, 16), Some([191, 191, 191, 255]));
        assert_eq!(img.pixel(26, 16), Some([64, 64, 64, 255]));
    }

    /// SPEC-D.7.2: a sample's depth is GL's, the eye's depth through the
    /// projection interpolated across the window, which keeps a slanted
    /// wall's true distance at every sample. A floor going from 1 to 99
    /// away is, under the middle of the window, at about 2 (where 1/z is
    /// halfway), not 50 (where z is): it hides a wall at 30 there.
    #[test]
    fn spec_d_7_2_depth_is_the_projections_not_linear() {
        // The slanted floor: across the window from the left edge at z = 1
        // to the right edge at z = 99, filling it top to bottom.
        let left = 16.0 / 32.0;
        let slanted = quad(
            [
                [-left, -9.0, 1.0],
                [99.0 * left, -9.0 * 99.0, 99.0],
                [99.0 * left, 9.0 * 99.0, 99.0],
                [-left, 9.0, 1.0],
            ],
            [0.0, 0.0, -1.0],
            [255, 0, 0],
        );
        // The middle column: 1/z halfway between 1 and 1/99 is z = 1.98.
        let img = draw_list(
            &scene(),
            vec![wall(30.0, [0, 255, 0]), slanted],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(img.pixel(16, 16), Some([255, 0, 0, 255]));
    }

    /// SPEC-D.7.5: the shadow map holds a caster's depth in the texels
    /// whose centres it covers, and in no other. With the sun straight
    /// above and a shadow area of 1 024 a world unit is a texel: texel
    /// 1 024 has its centre at x = 0.5.
    #[test]
    fn spec_d_7_5_a_texel_is_taken_at_its_centre() {
        let mut sc = scene();
        sc.sun_dir = [0.0, 1.0, 0.0];
        sc.shadow_centre = [0.0; 3];
        sc.shadow_radius = 1024.0;
        let sun = Sun::new(&sc);
        let strip = |x0: f32, x1: f32| {
            Arc::new(quad(
                [
                    [x0, 1.0, -0.9],
                    [x1, 1.0, -0.9],
                    [x1, 1.0, -0.1],
                    [x0, 1.0, -0.1],
                ],
                [0.0, 1.0, 0.0],
                [255; 3],
            ))
        };
        let m = mesh(1, m3::CASTS);
        let written = |model: &Arc<Model>| {
            let d = Drawn {
                mesh: &m,
                model,
                image: None,
                at: 1,
            };
            let map = ShadowMap::draw(&[d], &sun);
            let lit: Vec<usize> = (0..map.depth.len())
                .filter(|&i| map.depth[i] < 1.0)
                .collect();
            lit.iter()
                .map(|&i| (i % SHADOW, i / SHADOW))
                .collect::<Vec<_>>()
        };
        // Over the centre of texel (1 024, 1 024): that texel alone.
        assert_eq!(written(&strip(0.4, 0.6)), vec![(1024, 1024)]);
        // Beside it, over no centre: nothing.
        assert_eq!(written(&strip(0.6, 0.9)), vec![]);
    }

    /// SPEC-D.7.5: `S` is the share of the 3 x 3 texels round the point's
    /// texel that are not nearer the sun, a neighbour outside the map
    /// taken from the nearest texel in it.
    #[test]
    fn spec_d_7_5_a_share_of_nine_texels() {
        let at = |x: usize, y: usize| {
            [
                (x as f32 + 0.5) / SHADOW as f32,
                (y as f32 + 0.5) / SHADOW as f32,
                0.5,
            ]
        };
        let mut map = ShadowMap {
            depth: vec![1.0; SHADOW * SHADOW],
        };
        for y in 0..SHADOW {
            map.depth[y * SHADOW + 1024] = 0.0;
        }
        assert_eq!(map.lit(at(1023, 500), 0.0005), 6.0 / 9.0);
        assert_eq!(map.lit(at(1000, 500), 0.0005), 1.0);
        let mut map = ShadowMap {
            depth: vec![1.0; SHADOW * SHADOW],
        };
        map.depth[0] = 0.0;
        // Four of the nine neighbours of texel (0, 0) are it.
        assert_eq!(map.lit(at(0, 0), 0.0005), 5.0 / 9.0);
    }

    /// Review 0034, finding 8: an image coordinate far out, or not a
    /// number, wraps without overflowing.
    #[test]
    fn a_huge_image_coordinate_wraps() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![9; 16],
        };
        let smaller = Mips::new(&img);
        let mips = Texels {
            base: &img,
            mips: &smaller,
        };
        assert_eq!(mips.sample(1.0e30, -1.0e30, 0.0), [9.0 / 255.0; 3]);
        // Not a number gives not a number, which is drawn black; what
        // matters is that it does not panic in a debug build.
        for (u, v) in [
            (f32::NAN, 0.5),
            (f32::INFINITY, 0.0),
            (0.5, f32::NEG_INFINITY),
        ] {
            let _ = mips.sample(u, v, 0.0);
        }
    }

    /// SPEC-D.7.2: each sample is rounded before the four are averaged.
    /// A wall whose unlit colour is 100.6 covers two samples of pixel
    /// (20, 16), the edge at window x 20.5: rounded first, (101 + 101 + 2)
    /// / 4 = 51; the mean of the values rounded would be 50 (granskning
    /// 0037, fynd 5).
    #[test]
    fn spec_d_7_2_each_sample_is_rounded_before_the_mean() {
        let x = 4.5 / 32.0;
        let half = quad(
            [
                [x, -9.0, 1.0],
                [9.0, -9.0, 1.0],
                [9.0, 9.0, 1.0],
                [x, 9.0, 1.0],
            ],
            [0.0, 0.0, -1.0],
            [255; 3],
        );
        let mut m = mesh(1, m3::UNLIT);
        m.tint = [100.6 / 255.0; 3];
        let img = draw_list(&scene(), vec![half], &[m], |_| {});
        assert_eq!(img.pixel(22, 16), Some([101, 101, 101, 255]), "whole");
        assert_eq!(img.pixel(18, 16), Some([0, 0, 0, 255]), "outside");
        assert_eq!(img.pixel(20, 16), Some([51, 51, 51, 255]), "two of four");
    }

    /// SPEC-11.3.4: a window without a GPU draws a layer charged no more
    /// units than it has pixels and leaves a heavier one out. SPEC-D.7.8,
    /// what the appendix lets it do and what a page then sees: the
    /// layer's area is the clear colour, the list's 2D part is drawn over
    /// it, and the report is the one with the layer drawn. Headless
    /// rendering draws every layer.
    #[test]
    fn spec_11_3_4_a_window_without_a_gpu_leaves_a_heavy_layer_out() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255, 0, 0])).unwrap();
        let mut sc = scene();
        sc.clear = [0.0, 0.0, 1.0];
        let list = list_of(&sc, &[mesh(1, m3::UNLIT)], |dl| {
            dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0x00FF_00FF).unwrap();
        });
        let ops = vy_dl::decode(&list).unwrap();
        let units = charge(
            &layer(&ops, &images).unwrap(),
            32,
            32,
            1.0,
            crate::raster::raster_budget_units(32, 32),
        )
        .units;
        assert!(units > 32 * 32, "a wall over the window is heavy: {units}");
        let mut text = TextEngine::new();
        let drawn = crate::raster::render(&list, 32, 32, 1.0, &mut text, &images).unwrap();
        assert_eq!(drawn.image.pixel(20, 20), Some([255, 0, 0, 255]));
        let limited = |limit| {
            crate::raster::render_limited(
                &list,
                32,
                32,
                1.0,
                &mut TextEngine::new(),
                &images,
                limit,
            )
            .unwrap()
        };
        // Light enough: drawn, the same picture.
        let (r, fate) = limited(Some(units));
        assert_eq!(fate, crate::LayerFate::Drawn);
        assert_eq!((r.image, r.report), (drawn.image.clone(), drawn.report));
        // One unit too heavy: left out, the 2D part drawn, the same report.
        let (r, fate) = limited(Some(units - 1));
        assert_eq!(fate, crate::LayerFate::LeftOut);
        assert_eq!(r.report, drawn.report);
        assert_eq!(r.image.pixel(20, 20), Some([0, 0, 255, 255]), "clear");
        assert_eq!(r.image.pixel(2, 2), Some([0, 255, 0, 255]), "the 2D part");
        // The renderer of a window: its pixels are the limit, on both
        // paths; headless, the layer is drawn.
        for path in [crate::RasterPath::Reference, crate::RasterPath::Fast] {
            let mut renderer = crate::Renderer::new(path);
            renderer
                .render(&list, 32, 32, 1.0, &mut text, &images)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::Drawn);
            assert_eq!(renderer.image().pixel(20, 20), Some([255, 0, 0, 255]));
            renderer.set_light_layers_only(true);
            let report = renderer
                .render(&list, 32, 32, 1.0, &mut text, &images)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::LeftOut, "{path:?}");
            assert_eq!(report, drawn.report);
            assert_eq!(renderer.image().pixel(20, 20), Some([0, 0, 255, 255]));
        }
        // A small quad in the middle is light: drawn in the window too.
        let mut small = ImageCache::empty(0);
        let e = 2.0 / 32.0;
        small
            .models
            .add(quad(
                [[-e, -e, 1.0], [e, -e, 1.0], [e, e, 1.0], [-e, e, 1.0]],
                [0.0, 0.0, -1.0],
                [255, 0, 0],
            ))
            .unwrap();
        let light = list_of(&sc, &[mesh(1, m3::UNLIT)], |_| {});
        let mut renderer = crate::Renderer::new(crate::RasterPath::Fast);
        renderer.set_light_layers_only(true);
        renderer
            .render(&light, 32, 32, 1.0, &mut text, &small)
            .unwrap();
        assert_eq!(renderer.info().layer, crate::LayerFate::Drawn);
        assert!(renderer.report().units <= 32 * 32);
        assert_eq!(renderer.image().pixel(16, 16), Some([255, 0, 0, 255]));
        // A list without a layer, and one whose SCENE breaks SPEC-D.6.1,
        // which nobody draws (SPEC-D.6.3): no layer, drawn or left out.
        let flat = {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0x00FF_00FF).unwrap();
            dl.end().unwrap();
            dl.bytes().to_vec()
        };
        let mut broken = light.clone();
        // focal, the 13th value after the opcode, made 0.
        broken[1 + 4 * 12..1 + 4 * 13].copy_from_slice(&0.0f32.to_le_bytes());
        for list in [&flat, &broken] {
            renderer
                .render(list, 32, 32, 1.0, &mut text, &small)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::None);
        }
    }
}
