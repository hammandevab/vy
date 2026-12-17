//! The shapes of the game, worked out by the page: the maps' solids and
//! floors, the sky, a figure's limbs, the weapons and the small things a
//! shot leaves. Nothing is drawn by hand or fetched; the images they are
//! painted with are the package's (`res/`).
//!
//! Lengths are metres, x and z on the floor and y up. A face's image is
//! laid on it in metres of the world, so that the bricks of a long wall
//! are as big as those of a short one.

use crate::math::{cos, cross, dot, scale, sin, sub, unit, V3};
use arena_rules::geo::{Solid, M};
use vy_sdk::m3::Model;

type Rgb = [u8; 3];

const TAU: f32 = core::f32::consts::TAU;
const WHITE: Rgb = [255, 255, 255];

/// Units of the rules as metres.
pub fn metres(u: i32) -> f32 {
    u as f32 / M as f32
}

fn corner(m: &mut Model, p: V3, n: V3, uv: [f32; 2], c: Rgb) -> u16 {
    m.vertex(p, n, uv, c).unwrap_or(0)
}

/// A flat four-sided face, its corners in order round it, with their
/// places in the image.
fn face(m: &mut Model, p: [V3; 4], n: V3, uv: [[f32; 2]; 4], c: Rgb) {
    let i = [0, 1, 2, 3].map(|k| corner(m, p[k], n, uv[k], c));
    m.triangle(i[0], i[1], i[2]);
    m.triangle(i[0], i[2], i[3]);
}

/// How an image lies on a box's faces.
#[derive(Clone, Copy)]
pub enum Lay {
    /// In metres of the world: one image every `tile` metres.
    World { tile: f32 },
    /// Once on every face, whatever its size.
    Each,
    /// A wall with windows: upwards one image every `tile` metres, a
    /// storey; along a wall a whole number of images, so that no window
    /// is cut by a corner. A wall too short for a window shows the
    /// image's edge, which has none.
    Fit { tile: f32 },
}

/// A box from `lo` to `hi`, every face painted; `bottom` with its
/// underside too. A box that stands on the floor is darker at its foot,
/// as light reaches less of it there.
pub fn cuboid(m: &mut Model, lo: V3, hi: V3, lay: Lay, c: Rgb, bottom: bool) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let uv = |a0: f32, a1: f32, b0: f32, b1: f32| -> [[f32; 2]; 4] {
        match lay {
            Lay::World { tile } | Lay::Fit { tile } => [
                [a0 / tile, -b0 / tile],
                [a0 / tile, -b1 / tile],
                [a1 / tile, -b1 / tile],
                [a1 / tile, -b0 / tile],
            ],
            Lay::Each => [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        }
    };
    // Top and bottom: the image in metres of the world, or once.
    let flat = |x: f32, z: f32| -> [f32; 2] {
        match lay {
            Lay::World { tile } | Lay::Fit { tile } => [x / tile, z / tile],
            Lay::Each => [(x - x0) / (x1 - x0), (z - z0) / (z1 - z0)],
        }
    };
    face(
        m,
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [0.0, 1.0, 0.0],
        [flat(x0, z0), flat(x0, z1), flat(x1, z1), flat(x1, z0)],
        c,
    );
    if bottom {
        face(
            m,
            [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
            [0.0, -1.0, 0.0],
            [flat(x0, z1), flat(x0, z0), flat(x1, z0), flat(x1, z1)],
            c,
        );
    }
    // The sides, in two bands where the box stands on the floor: the
    // foot shaded, the rest as it is.
    let foot = if y0 <= 0.0 && !matches!(lay, Lay::Each) {
        (y1 - y0).min(0.7)
    } else {
        0.0
    };
    let dark = [
        (u16::from(c[0]) * 3 / 5) as u8,
        (u16::from(c[1]) * 3 / 5) as u8,
        (u16::from(c[2]) * 3 / 5) as u8,
    ];
    let side = |m: &mut Model, a: V3, b: V3, n: V3, ua: f32, ub: f32| {
        let (ua, ub) = match lay {
            Lay::Fit { tile } => {
                let l = ub - ua;
                if l < 0.2 * tile {
                    (0.0, l)
                } else {
                    (0.0, libm::roundf(l / tile).max(1.0) * tile)
                }
            }
            _ => (ua, ub),
        };
        // From corner a (low) to corner b (low) along the face; up is y.
        let band = |m: &mut Model, ya: f32, yb: f32, ca: Rgb, cb: Rgb| {
            let p = [
                [a[0], ya, a[2]],
                [a[0], yb, a[2]],
                [b[0], yb, b[2]],
                [b[0], ya, b[2]],
            ];
            let t = uv(ua, ub, ya, yb);
            let cs = [ca, cb, cb, ca];
            let i = [0, 1, 2, 3].map(|k| corner(m, p[k], n, t[k], cs[k]));
            m.triangle(i[0], i[1], i[2]);
            m.triangle(i[0], i[2], i[3]);
        };
        if foot > 0.0 {
            band(m, y0, y0 + foot, dark, c);
            if y1 > y0 + foot {
                band(m, y0 + foot, y1, c, c);
            }
        } else {
            band(m, y0, y1, c, c);
        }
    };
    side(m, [x1, y0, z0], [x0, y0, z0], [0.0, 0.0, -1.0], -x1, -x0);
    side(m, [x0, y0, z1], [x1, y0, z1], [0.0, 0.0, 1.0], x0, x1);
    side(m, [x0, y0, z0], [x0, y0, z1], [-1.0, 0.0, 0.0], z0, z1);
    side(m, [x1, y0, z1], [x1, y0, z0], [1.0, 0.0, 0.0], -z1, -z0);
}

/// A flat four-sided face with a colour at each corner.
fn quad(m: &mut Model, p: [V3; 4], n: V3, uv: [[f32; 2]; 4], c: [Rgb; 4]) {
    let i = [0, 1, 2, 3].map(|k| corner(m, p[k], n, uv[k], c[k]));
    m.triangle(i[0], i[1], i[2]);
    m.triangle(i[0], i[2], i[3]);
}

/// A rectangle on a face: from (a0, b0) to (a1, b1), in the rules' units.
type Part = (i32, i32, i32, i32);

/// Take `c` out of every rectangle of `parts`: what is left of each is
/// up to four rectangles.
fn cut(parts: &mut alloc::vec::Vec<Part>, c: Part) {
    let mut out = alloc::vec::Vec::with_capacity(parts.len() + 3);
    for &(a0, b0, a1, b1) in parts.iter() {
        let (x0, y0, x1, y1) = (a0.max(c.0), b0.max(c.1), a1.min(c.2), b1.min(c.3));
        if x0 >= x1 || y0 >= y1 {
            out.push((a0, b0, a1, b1));
            continue;
        }
        if b0 < y0 {
            out.push((a0, b0, a1, y0));
        }
        if y1 < b1 {
            out.push((a0, y1, a1, b1));
        }
        if a0 < x0 {
            out.push((a0, y0, x0, y1));
        }
        if x1 < a1 {
            out.push((x1, y0, a1, y1));
        }
    }
    *parts = out;
}

/// The part `r` (along the wall, and up) of a side of the solid `s`: the
/// side across `axis` (0 the rules' x, 1 their y) that faces the way of
/// `sign`. A wall that stands on the floor is darker at its foot, as
/// light reaches less of it there.
fn wall(m: &mut Model, s: &Solid, axis: usize, sign: i32, r: Part, lay: Lay) {
    let (a0, z0, a1, z1) = r;
    let plane = metres(match (axis, sign > 0) {
        (0, false) => s.x0,
        (0, true) => s.x1,
        (_, false) => s.y0,
        (_, true) => s.y1,
    });
    let n: V3 = if axis == 0 {
        [sign as f32, 0.0, 0.0]
    } else {
        [0.0, 0.0, sign as f32]
    };
    // The image runs the way that does not mirror it.
    let k: f32 = if (axis == 1) == (sign > 0) { 1.0 } else { -1.0 };
    let (f0, f1) = if axis == 0 {
        (s.y0, s.y1)
    } else {
        (s.x0, s.x1)
    };
    let len = metres(f1 - f0);
    let start = if k > 0.0 { metres(f0) } else { -metres(f1) };
    let u_of = |a: f32| -> f32 {
        let along = k * a - start;
        match lay {
            Lay::World { tile } => k * a / tile,
            Lay::Each => along / len,
            Lay::Fit { tile } => {
                if len < 0.2 * tile {
                    along / tile
                } else {
                    along / len * libm::roundf(len / tile).max(1.0)
                }
            }
        }
    };
    let v_of = |y: f32| -> f32 {
        match lay {
            Lay::Each => 1.0 - (y - metres(s.z0)) / metres(s.z1 - s.z0),
            Lay::World { tile } | Lay::Fit { tile } => -y / tile,
        }
    };
    let (ua, ub) = if k > 0.0 {
        (metres(a0), metres(a1))
    } else {
        (metres(a1), metres(a0))
    };
    let at = |a: f32, y: f32| -> V3 {
        if axis == 0 {
            [plane, y, a]
        } else {
            [a, y, plane]
        }
    };
    let mut band = |ya: f32, yb: f32, ca: Rgb, cb: Rgb| {
        quad(
            m,
            [at(ua, ya), at(ua, yb), at(ub, yb), at(ub, ya)],
            n,
            [
                [u_of(ua), v_of(ya)],
                [u_of(ua), v_of(yb)],
                [u_of(ub), v_of(yb)],
                [u_of(ub), v_of(ya)],
            ],
            [ca, cb, cb, ca],
        );
    };
    let (y0, y1) = (metres(z0), metres(z1));
    let foot = if z0 == 0 && !matches!(lay, Lay::Each) {
        (y1 - y0).min(0.7)
    } else {
        0.0
    };
    if foot > 0.0 {
        band(y0, y0 + foot, [153, 153, 153], WHITE);
        if y1 > y0 + foot {
            band(y0 + foot, y1, WHITE, WHITE);
        }
    } else {
        band(y0, y1, WHITE, WHITE);
    }
}

/// The slope a step of a ramp is drawn as ([`look::ramp`]): along which
/// of the rules' axes it rises (0 x, 1 y), towards which end (1 the
/// greater, -1 the lesser), and how high it is over a place along that
/// axis: half a step lower than the step's top at its low end and half a
/// step higher at its high end, so that the steps' slopes make one.
#[derive(Clone, Copy)]
struct Slope {
    axis: usize,
    up: i32,
    lo: i32,
    hi: i32,
    z1: i32,
}

impl Slope {
    fn of(s: &Solid) -> Option<Slope> {
        let way = arena_rules::maps::look::ramp(s.look)?;
        let axis = usize::from(way / 2);
        let up = if way.is_multiple_of(2) { 1 } else { -1 };
        let (a0, a1) = if axis == 0 {
            (s.x0, s.x1)
        } else {
            (s.y0, s.y1)
        };
        let (lo, hi) = if up > 0 { (a0, a1) } else { (a1, a0) };
        Some(Slope {
            axis,
            up,
            lo,
            hi,
            z1: s.z1,
        })
    }

    /// The height of the slope at `a` along its axis, in metres.
    fn at(&self, a: i32) -> f32 {
        let half = metres(arena_rules::maps::look::RAMP_RISE) / 2.0;
        let t = (a - self.lo) as f32 / (self.hi - self.lo) as f32;
        metres(self.z1) - half + 2.0 * half * t
    }

    /// The slope's height at its low end, in the rules' units: what of a
    /// side of the step is under it all along.
    fn under(&self) -> i32 {
        self.z1 - arena_rules::maps::look::RAMP_RISE / 2
    }
}

/// The part of a side of a ramp's step `s` from `a0` to `a1` along it
/// between `under` (the slope's lowest) and the slope: the side across
/// `axis` facing `sign`, the slope along the other axis.
#[allow(clippy::too_many_arguments)]
fn slope_side(
    m: &mut Model,
    s: &Solid,
    axis: usize,
    sign: i32,
    a0: i32,
    a1: i32,
    under: i32,
    sl: Slope,
    tile: f32,
) {
    let plane = metres(if sign > 0 {
        if axis == 0 {
            s.x1
        } else {
            s.y1
        }
    } else if axis == 0 {
        s.x0
    } else {
        s.y0
    });
    let n: V3 = if axis == 0 {
        [sign as f32, 0.0, 0.0]
    } else {
        [0.0, 0.0, sign as f32]
    };
    let k: f32 = if (axis == 1) == (sign > 0) { 1.0 } else { -1.0 };
    let at = |a: f32, y: f32| -> V3 {
        if axis == 0 {
            [plane, y, a]
        } else {
            [a, y, plane]
        }
    };
    let y = metres(under);
    let (ya, yb) = (sl.at(a0), sl.at(a1));
    let (fa, fb) = (metres(a0), metres(a1));
    quad(
        m,
        [at(fa, y), at(fa, ya), at(fb, yb), at(fb, y)],
        n,
        [
            [k * fa / tile, -y / tile],
            [k * fa / tile, -ya / tile],
            [k * fb / tile, -yb / tile],
            [k * fb / tile, -y / tile],
        ],
        [WHITE; 4],
    );
}

/// The part `r` (the rules' x and y) of the slope of a ramp's step.
fn slope_top(m: &mut Model, r: Part, sl: Slope, tile: f32) {
    let (x0, z0, x1, z1) = (metres(r.0), metres(r.1), metres(r.2), metres(r.3));
    let h = |x: i32, y: i32| sl.at(if sl.axis == 0 { x } else { y });
    let rise = metres(arena_rules::maps::look::RAMP_RISE) / metres(sl.hi - sl.lo).abs();
    let g = rise * sl.up as f32;
    let n = unit(
        if sl.axis == 0 {
            [-g, 1.0, 0.0]
        } else {
            [0.0, 1.0, -g]
        },
        [0.0, 1.0, 0.0],
    );
    let uv = |x: f32, zw: f32| [x / tile, zw / tile];
    quad(
        m,
        [
            [x0, h(r.0, r.1), z0],
            [x0, h(r.0, r.3), z1],
            [x1, h(r.2, r.3), z1],
            [x1, h(r.2, r.1), z0],
        ],
        n,
        [uv(x0, z0), uv(x0, z1), uv(x1, z1), uv(x1, z0)],
        [WHITE; 4],
    );
}

/// The longest a face of a solid is drawn in one piece, along each of
/// its sides: the client charges every triangle the box in the window
/// about it, and in the shadow map (SPEC-9.3.3), and a large face seen
/// along a street, a quay of the canal, is two triangles whose boxes
/// are most of the window each. In pieces it is charged nearer what it
/// covers. Nothing smaller is cut. (Four metres cost the village's
/// heaviest model a quarter of a frame more to build and send, for
/// little; eight about what they cost before.)
const PIECE: i32 = 8 * M;

/// The pieces of `a0`..`a1` along one side of a face: the whole when it
/// is no longer than [`PIECE`], else cut where the world's lines every
/// `PIECE` cross it.
fn pieces(a0: i32, a1: i32) -> impl Iterator<Item = (i32, i32)> {
    let whole = a1 - a0 <= PIECE;
    let first = if whole {
        a1
    } else {
        (a0.div_euclid(PIECE) + 1) * PIECE
    };
    let mut at = a0;
    let mut next = first.min(a1);
    core::iter::from_fn(move || {
        if at >= a1 {
            return None;
        }
        let piece = (at, next);
        at = next;
        next = (next + PIECE).min(a1);
        Some(piece)
    })
}

/// How high `t` hides what of `s` it stands against: its top, but a
/// step of a ramp only up to the lowest of the slope it is drawn as
/// (the rest of the step is not drawn), unless `s` is a step of the same
/// ramp, whose sides go up to the slope as well.
fn hides_to(s: &Solid, t: &Solid) -> i32 {
    match Slope::of(t) {
        Some(sl) if t.look != s.look => sl.under(),
        _ => t.z1,
    }
}

/// Of two solids with faces in one plane across `axis`, whether `t`'s is
/// the one drawn: the larger face, and of two alike the one that comes
/// first in an order of their boxes, so that one of the two always is.
fn first_of_two(t: &Solid, s: &Solid, axis: usize) -> bool {
    let face = |u: &Solid| {
        let along = if axis == 0 { u.y1 - u.y0 } else { u.x1 - u.x0 };
        i64::from(along) * i64::from(u.z1 - u.z0)
    };
    let key = |u: &Solid| {
        (
            face(u),
            u.z1 - u.z0,
            u.x0,
            u.y0,
            u.z0,
            u.x1,
            u.y1,
            u.z1,
            u.look,
        )
    };
    key(t) > key(s)
}

/// The part `r` cut in pieces along both its sides ([`PIECE`]).
fn in_pieces(r: Part) -> impl Iterator<Item = Part> {
    pieces(r.0, r.2)
        .flat_map(move |(a0, a1)| pieces(r.1, r.3).map(move |(b0, b1)| (a0, b0, a1, b1)))
}

/// The part `r` (the rules' x and y) of the top or the underside of the
/// solid `s`, at the height `z`.
fn level(m: &mut Model, s: &Solid, r: Part, z: i32, up: bool, lay: Lay) {
    let (x0, z0, x1, z1) = (metres(r.0), metres(r.1), metres(r.2), metres(r.3));
    let y = metres(z);
    let uv = |x: f32, zw: f32| -> [f32; 2] {
        match lay {
            Lay::World { tile } | Lay::Fit { tile } => [x / tile, zw / tile],
            Lay::Each => [
                (x - metres(s.x0)) / metres(s.x1 - s.x0),
                (zw - metres(s.y0)) / metres(s.y1 - s.y0),
            ],
        }
    };
    quad(
        m,
        [[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]],
        [0.0, if up { 1.0 } else { -1.0 }, 0.0],
        [uv(x0, z0), uv(x0, z1), uv(x1, z1), uv(x1, z0)],
        [WHITE; 4],
    );
}

/// One model of every solid of one look among `all`, on a floor of
/// `2·hx` by `2·hy`. Only what can be seen is in it: not the part of a
/// face that another solid stands against (most of each step of a
/// stair), and not the faces that look away from the floor at its edge.
/// What is not there is not drawn, and casts no shadow twice.
/// A look of a map that weighs more than [`LOOK_CHUNK`] is built in as
/// many models as it takes, up to [`LOOK_PARTS`], its weight shared out
/// evenly, so that no one frame builds and uploads too much (the
/// village's walls; the town's houses, Arena 18). A solid weighs one,
/// and one more for each solid in the squares of the map's grid it
/// reaches into ([`Grid::crowd`]): what touches it is looked for among
/// them, and cuts its faces into pieces. No map of the two teams has so
/// much of one look.
pub const LOOK_PARTS: usize = 5;
pub const LOOK_CHUNK: usize = 4500;

/// What touches `s`, the `i`th of `all`, of what `grid` holds about it
/// (which holds no prop's solids: they are not drawn as boxes, and so
/// hide nothing).
fn touching<'a>(
    all: &'a [Solid],
    grid: &Grid,
    i: usize,
    s: &Solid,
    maybe: &mut alloc::vec::Vec<u16>,
) -> alloc::vec::Vec<&'a Solid> {
    grid.about(s, maybe);
    maybe
        .iter()
        .map(|&j| (usize::from(j), &all[usize::from(j)]))
        .filter(|&(j, t)| {
            j != i
                && t.x0 <= s.x1
                && t.x1 >= s.x0
                && t.y0 <= s.y1
                && t.y1 >= s.y0
                && t.z0 <= s.z1
                && t.z1 >= s.z0
                // (A cable car's cable is drawn as a rod, not a box,
                // Arena 30: it hides nothing of what it touches.)
                && t.look != arena_rules::maps::look::CABLE
        })
        .map(|(_, t)| t)
        .collect()
}

/// The weight of each solid of look `look` of `all`, in the map's
/// order, `grid` being `all`'s.
/// A prop's solids weigh nothing: they are drawn as its shape
/// (`crate::props`), not here.
pub fn look_weights(
    all: &[Solid],
    props: &[arena_rules::maps::Prop],
    grid: &Grid,
    look: u8,
) -> alloc::vec::Vec<usize> {
    all.iter()
        .enumerate()
        .filter(|(_, s)| s.look == look)
        .map(|(i, s)| {
            if crate::props::hidden(props, i) || breaks(s) {
                0
            } else if s.look == arena_rules::maps::look::RACK {
                // A rack is uprights, shelves and goods (Arena 28).
                let long = (s.x1 - s.x0).max(s.y1 - s.y0) / M;
                1 + 160 * long.max(1) as usize
            } else if s.look == arena_rules::maps::look::RAIL {
                // A rail is many pieces, a post and two bars about every
                // 1.2 m (Arena 28): it weighs as much, so that one frame
                // builds a part of the rails.
                let long = (s.x1 - s.x0).max(s.y1 - s.y0) / M;
                1 + 50 * long.max(1) as usize
            } else if s.look == arena_rules::maps::look::JUNGLE {
                // A block of the jungle and the crowns along its edges
                // (Arena 29): a crown is thirty triangles, and there are
                // as many as five along each five metres of its edges.
                let edges = (s.x1 - s.x0 + s.y1 - s.y0) / M;
                1 + grid.crowd(s) + 14 * edges.max(1) as usize
            } else if s.look == arena_rules::maps::look::FIRS
                || s.look == arena_rules::maps::look::PINES
            {
                // A thicket of the mountain's firs (Arena 30) as the
                // jungle, but a fir's top is forty triangles; and the
                // archipelago's pines (Arena 31), a pine's top as many.
                let edges = (s.x1 - s.x0 + s.y1 - s.y0) / M;
                1 + grid.crowd(s) + 19 * edges.max(1) as usize
            } else if s.look == arena_rules::maps::look::CLADDING {
                // The factory's walls (Arena 28) stand against one another
                // at every door and corner, and each is cut by all of them:
                // three times the work, so that no one frame builds them
                // all.
                3 * (1 + grid.crowd(s))
            } else {
                1 + grid.crowd(s)
            }
        })
        .collect()
}

/// How many models a look of solids of `weights` is built in.
pub fn look_parts(weights: &[usize]) -> usize {
    weights
        .iter()
        .sum::<usize>()
        .div_ceil(LOOK_CHUNK)
        .clamp(1, LOOK_PARTS)
}

#[cfg(test)]
pub fn solids(all: &[Solid], look: u8, part: u8, lay: Lay, hx: i32, hy: i32) -> Model {
    if !all.iter().any(|s| s.look == look) {
        return Model::new();
    }
    let grid = Grid::of(all, &[]);
    let weights = look_weights(all, &[], &grid, look);
    let [mut m, away] = solids_by(
        all,
        &[],
        &grid,
        &weights,
        look,
        part,
        lay,
        hx,
        hy,
        [0.0, 1.0, 0.0],
    );
    let base = m.positions.len() as u16;
    m.positions.extend_from_slice(&away.positions);
    m.normals.extend_from_slice(&away.normals);
    m.uvs.extend_from_slice(&away.uvs);
    m.colors.extend_from_slice(&away.colors);
    m.indices.extend(away.indices.iter().map(|i| i + base));
    m
}

/// A rail along the longer side of `s` (Arena 28): a post about every
/// 1.2 m and at each end, a bar along the top and one halfway down, in
/// the page's axes, a metre high to the top of `s`. (In the rules a rail
/// is only its top bar, which a shot and a look go under, granskning
/// 0106, fynd 3.)
fn rail(m: &mut Model, s: &Solid, lay: Lay) {
    let (x0, x1, z0, z1) = (metres(s.x0), metres(s.x1), metres(s.y0), metres(s.y1));
    let y1 = metres(s.z1);
    let y0 = y1 - 1.0;
    let along_x = x1 - x0 >= z1 - z0;
    let (a0, a1) = if along_x { (x0, x1) } else { (z0, z1) };
    let mid = if along_x {
        (z0 + z1) / 2.0
    } else {
        (x0 + x1) / 2.0
    };
    let piece = |m: &mut Model, b0: f32, b1: f32, w: f32, h0: f32, h1: f32| {
        let (lo, hi) = if along_x {
            ([b0, h0, mid - w], [b1, h1, mid + w])
        } else {
            ([mid - w, h0, b0], [mid + w, h1, b1])
        };
        cuboid(m, lo, hi, lay, WHITE, false);
    };
    // The bars between each two posts, not one long: the client charges
    // the box about each triangle, and a long thin one seen along has a
    // box as large as the window (SPEC-9.3.3).
    // The top bar as high as the rules' rail, which is that bar alone
    // (granskning 0106, fynd 3): what stops a shot is drawn whole.
    let bar = metres(s.z0).clamp(y0 + 0.5, y1 - 0.06);
    let n = libm::ceilf((a1 - a0) / 1.2).max(1.0) as usize;
    let half = (y0 + bar) / 2.0;
    let post = |k: usize| a0 + 0.03 + (a1 - a0 - 0.06) * k as f32 / n as f32;
    for k in 0..=n {
        let a = post(k);
        piece(m, a - 0.03, a + 0.03, 0.03, y0, bar);
        if k < n {
            let (b0, b1) = (
                if k == 0 { a0 } else { a },
                if k + 1 == n { a1 } else { post(k + 1) },
            );
            piece(m, b0, b1, 0.035, bar, y1);
            // (The middle bar from post to post: its end in the plane of
            // the end post's face is two faces in one place.)
            piece(m, a, post(k + 1), 0.02, half - 0.02, half + 0.02);
        }
    }
}

/// A length of a cable car's cable (Arena 30): in the rules a thin box
/// from the cable's height at its lower end to that at its upper end,
/// along y; drawn as the cable rising through it, a thin rod from the one
/// corner to the other, so that the lengths meet as one line.
fn cable(m: &mut Model, s: &Solid) {
    // (Fjället's cable runs along the rules' y, the page's z.)
    let (x0, x1, z0, z1) = (metres(s.x0), metres(s.x1), metres(s.y0), metres(s.y1));
    let (y0, y1) = (metres(s.z0), metres(s.z1));
    let r = 0.05;
    let dark: Rgb = [70, 70, 76];
    let x = (x0 + x1) / 2.0;
    let ring = |a: [f32; 3]| Ring {
        at: a,
        r: [r, r],
        c: dark,
    };
    loft(
        m,
        &[ring([x, y0 + r, z0]), ring([x, y1 - 0.15 + r, z1])],
        4,
        2,
    );
}

/// The crowns of the jungle's trees over a block of it (Arena 29): every
/// five metres or so along each of its edges that meets open ground,
/// a round of leaves standing on its top and leaning out over the edge,
/// so that the trails go under leaves; now and then one on a trunk,
/// higher. The rules have nothing up there: nobody stands as high. Over
/// a thicket of the mountain's firs the tops of firs instead (Arena 30).
fn canopy(m: &mut Model, s: &Solid, near: &[&Solid], hx: i32, hy: i32) {
    let (x0, x1, z0, z1) = (metres(s.x0), metres(s.x1), metres(s.y0), metres(s.y1));
    let top = metres(s.z1);
    // Whether a point beside the block (the rules' x and y, metres) is
    // open: on the floor and in no other block of the jungle.
    let open = |px: f32, pz: f32| -> bool {
        let (rx, ry) = ((px * M as f32) as i32, (pz * M as f32) as i32);
        rx.abs() < hx
            && ry.abs() < hy
            && !near
                .iter()
                .any(|t| t.look == s.look && t.x0 <= rx && rx < t.x1 && t.y0 <= ry && ry < t.y1)
    };
    const STEP: f32 = 5.0;
    let nx = libm::ceilf((x1 - x0) / STEP).max(1.0) as u32;
    let nz = libm::ceilf((z1 - z0) / STEP).max(1.0) as u32;
    let (sx, sz) = ((x1 - x0) / nx as f32, (z1 - z0) / nz as f32);
    let seed = (s.x0 as u32).wrapping_mul(31) ^ (s.y0 as u32).wrapping_mul(17);
    for i in 0..nx {
        for j in 0..nz {
            let k = seed.wrapping_add(i * 977 + j * 131);
            let cx = x0 + sx * (i as f32 + 0.3 + 0.4 * chance(k, 1));
            let cz = z0 + sz * (j as f32 + 0.3 + 0.4 * chance(k, 2));
            let edge = [
                (cx - x0, x0 - 1.5, cz),
                (x1 - cx, x1 + 1.5, cz),
                (cz - z0, cx, z0 - 1.5),
                (z1 - cz, cx, z1 + 1.5),
            ];
            if !edge.iter().any(|&(d, ox, oz)| d <= 2.6 && open(ox, oz)) {
                continue;
            }
            if s.look == arena_rules::maps::look::FIRS {
                fir_top(m, [cx, top, cz], k);
                continue;
            }
            if s.look == arena_rules::maps::look::PINES {
                pine_top(m, [cx, top, cz], k);
                continue;
            }
            let r = 2.3 + 0.9 * chance(k, 3);
            let tall = chance(k, 4) < 0.16;
            let foot = if tall { top + 3.0 } else { top };
            let ring = |y: f32, w: f32, c: Rgb| Ring {
                at: [cx, y, cz],
                r: [w, w * (0.85 + 0.3 * chance(k, 5))],
                c,
            };
            if tall {
                let bark: Rgb = [150, 130, 110];
                loft(
                    m,
                    &[ring(top - 0.5, 0.4, bark), ring(foot + 0.5, 0.3, bark)],
                    5,
                    1,
                );
            }
            let t = chance(k, 6);
            let (dark, light): (Rgb, Rgb) = (
                [(170.0 + 40.0 * t) as u8, 196, (160.0 + 30.0 * t) as u8],
                [(226.0 + 29.0 * t) as u8, 255, (214.0 + 30.0 * t) as u8],
            );
            let w = if tall { r * 1.25 } else { r };
            loft(
                m,
                &[
                    ring(foot - 0.4, w * 0.55, dark),
                    ring(foot + 0.6, w, dark),
                    ring(foot + 1.6, w * 0.82, light),
                    ring(foot + 2.4, 0.0, light),
                ],
                5,
                1,
            );
        }
    }
}

/// The top of a pine standing out of a thicket whose top is at `at`'s
/// height (Arena 31), seed `k`: a crown flat as an umbrella and wider
/// than it is high, in two clumps, one higher and to the side, on a
/// trunk whose upper part is the orange of a pine's bark, seen for a
/// metre or two over the thicket on the taller ones. It leans out over
/// the ways by up to about 1.3 m, its lowest at 6.15 m, over every head
/// (granskning 0110, fynd 7).
fn pine_top(m: &mut Model, at: [f32; 3], k: u32) {
    let [cx, top, cz] = at;
    let tall = chance(k, 4) < 0.45;
    let foot = top + if tall { 1.2 + 1.2 * chance(k, 7) } else { 0.3 };
    let r = 1.2 + 0.5 * chance(k, 3);
    let lean = 0.8 + 0.4 * chance(k, 5);
    let t = chance(k, 6);
    let (dark, light): (Rgb, Rgb) = (
        [(176.0 + 30.0 * t) as u8, 196, (170.0 + 20.0 * t) as u8],
        [255, 250, (220.0 + 30.0 * t) as u8],
    );
    let bark: Rgb = [255, 150, 96];
    let trunk = |m: &mut Model, x: f32, z: f32, y1: f32| {
        let ring = |y: f32, w: f32| Ring {
            at: [x, y, z],
            r: [w, w],
            c: bark,
        };
        loft(m, &[ring(top - 0.6, 0.2), ring(y1, 0.14)], 5, 1);
    };
    // (Forty triangles a pine: the trunk ten, its crown thirty, in two
    // clumps of fifteen.)
    trunk(m, cx, cz, foot + 0.3);
    let side = if chance(k, 8) < 0.5 { -1.0 } else { 1.0 };
    let (ox, oz) = (
        side * 0.5 * r * chance(k, 9),
        side * 0.4 * r * (chance(k, 10) - 0.5),
    );
    for (j, (dx, dz, dy, w)) in [(0.0, 0.0, 0.0, 1.0), (ox, oz, 0.55, 0.62)]
        .into_iter()
        .enumerate()
    {
        let (x, z, y) = (cx + dx, cz + dz, foot + dy);
        let w = r * w;
        let ring = |yy: f32, ww: f32, c: Rgb| Ring {
            at: [x, yy, z],
            r: [ww, ww * lean],
            c,
        };
        let c = if j == 1 { light } else { dark };
        loft(
            m,
            &[
                ring(y - 0.15, w * 0.45, dark),
                ring(y + 0.25, w, c),
                ring(y + 0.75, w * 0.7, light),
                ring(y + 0.95, 0.0, light),
            ],
            5,
            1,
        );
    }
}

/// The top of a fir standing out of a thicket whose top is at `at`'s
/// height (Arena 30), seed `k`: three tiers of branches one over
/// another, each a cone narrower than the one under it, the lowest a
/// little under the thicket's top, and now and then a taller one with
/// more of its trunk to be seen. No wider than 1.8 m from its middle,
/// so that it leans out over the ways no more than half a metre.
fn fir_top(m: &mut Model, at: [f32; 3], k: u32) {
    let [cx, top, cz] = at;
    let tall = chance(k, 4) < 0.2;
    let foot = if tall { top + 1.6 } else { top };
    let r = 1.3 + 0.5 * chance(k, 3);
    let lean = 0.85 + 0.3 * chance(k, 5);
    let t = chance(k, 6);
    let (dark, light): (Rgb, Rgb) = (
        [(200.0 + 30.0 * t) as u8, 214, (204.0 + 30.0 * t) as u8],
        [255, 255, 255],
    );
    let ring = |y: f32, w: f32, c: Rgb| Ring {
        at: [cx, y, cz],
        r: [w, w * lean],
        c,
    };
    if tall {
        let bark: Rgb = [150, 130, 110];
        loft(
            m,
            &[ring(top - 0.5, 0.22, bark), ring(foot + 0.4, 0.16, bark)],
            5,
            1,
        );
    }
    // (Forty triangles a fir: the lowest tier has an underside, seen
    // from the ways below; the two over it are cones alone.)
    for (tier, (lo, high, w)) in [(-0.4, 1.7, 1.0), (0.7, 1.5, 0.74), (1.7, 1.4, 0.48)]
        .into_iter()
        .enumerate()
    {
        let y = foot + lo;
        let w = r * w;
        let c = if tier == 2 { light } else { dark };
        if tier == 0 {
            loft(
                m,
                &[
                    ring(y, w * 0.35, dark),
                    ring(y + 0.15, w, c),
                    ring(y + high, 0.0, light),
                ],
                5,
                1,
            );
        } else {
            loft(m, &[ring(y, w, c), ring(y + high, 0.0, light)], 5, 1);
        }
    }
}

/// A rack of goods along the longer side of `s` (Arena 28), in the page's
/// axes: orange uprights at its ends and every 2.7 m, a shelf of them at
/// the floor and at each 1.5 m, and on each shelf goods, of the whole
/// depth, between them: boxes and wrapped loads of their own heights and
/// shades, as many as fill most of the bay, so that what stops a shot in
/// the rules is seen to.
fn rack(m: &mut Model, s: &Solid, lay: Lay) {
    let (x0, x1, z0, z1) = (metres(s.x0), metres(s.x1), metres(s.y0), metres(s.y1));
    let (y0, y1) = (metres(s.z0), metres(s.z1));
    let along_x = x1 - x0 >= z1 - z0;
    let (a0, a1) = if along_x { (x0, x1) } else { (z0, z1) };
    let (b0, b1) = if along_x { (z0, z1) } else { (x0, x1) };
    let piece = |m: &mut Model, lo: [f32; 3], hi: [f32; 3], c: Rgb| {
        let (lo, hi) = if along_x {
            (lo, hi)
        } else {
            ([lo[2], lo[1], lo[0]], [hi[2], hi[1], hi[0]])
        };
        cuboid(m, lo, hi, lay, c, false);
    };
    let orange: Rgb = [236, 120, 36];
    let bays = libm::ceilf((a1 - a0) / 2.7).max(1.0) as usize;
    let bay = (a1 - a0) / bays as f32;
    let levels = libm::floorf((y1 - y0) / 1.5).max(1.0) as usize;
    let upright = |k: usize| (a0 + bay * k as f32).clamp(a0 + 0.05, a1 - 0.05);
    for k in 0..=bays {
        let a = upright(k);
        for b in [b0, b1 - 0.1] {
            piece(m, [a - 0.05, y0, b], [a + 0.05, y1, b + 0.1], orange);
        }
    }
    for l in 0..=levels {
        let y = (y0 + 1.5 * l as f32).min(y1 - 0.1);
        for k in 0..bays {
            // (A little in from the uprights' faces, and from the middle
            // of one upright to the next: two faces in one place, or an
            // end in the plane of an upright's face, flicker.)
            for b in [b0 + 0.02, b1 - 0.09] {
                piece(
                    m,
                    [upright(k), y, b],
                    [upright(k + 1), y + 0.1, b + 0.07],
                    orange,
                );
            }
            if l == levels {
                continue;
            }
            // Goods on the shelf: two loads a bay, of shades of their own
            // by where they are, filling it from upright to upright and to
            // under the next shelf, so that what stops a look in the rules
            // is seen to (granskning 0106, fynd 4). Above the lowest, where
            // a figure is not, they stand at heights of their own.
            let top = (y0 + 1.5 * (l + 1) as f32).min(y1 - 0.1) - 0.003;
            let (u0, u1) = (upright(k) + 0.053, upright(k + 1) - 0.053);
            for g in 0..2 {
                let h = (k * 7 + l * 3 + g * 5) % 9;
                let tone = 150 + (h as u8) * 10;
                let (g0, g1) = (
                    u0 + (u1 - u0) * g as f32 / 2.0,
                    u0 + (u1 - u0) * (g + 1) as f32 / 2.0,
                );
                let drop = if l == 0 { 0.0 } else { 0.03 * (h % 3) as f32 };
                piece(
                    m,
                    [g0, y + 0.103, b0 + 0.04],
                    [g1, top - drop, b1 - 0.04],
                    [tone, tone - 20, tone - 50],
                );
            }
        }
    }
}

/// [`solids`], with the grid of `all` and the weights of the look's
/// solids ([`look_weights`]) at hand: the page keeps them from one part
/// to the next. In two models: the faces that look towards `sun` (the
/// way to it), which cast the shadows, and those that look away from it,
/// which need not: the faces towards it shut out all the light the
/// solids do, and the client charges each triangle of a mesh that casts
/// the box about it in the shadow map once more (SPEC-9.3.3; the town's
/// floors and walls, Arena 18). Where a face at the floor's edge, which
/// is not drawn, looks towards the sun, all the faces of the solid and of
/// what touches it cast.
#[allow(clippy::too_many_arguments)]
pub fn solids_by(
    all: &[Solid],
    props: &[arena_rules::maps::Prop],
    grid: &Grid,
    weights: &[usize],
    look: u8,
    part: u8,
    lay: Lay,
    hx: i32,
    hy: i32,
    sun: [f32; 3],
) -> [Model; 2] {
    let mut out = [Model::new(), Model::new()];
    let parts = look_parts(weights);
    if weights.is_empty() || usize::from(part) >= parts {
        return out;
    }
    // A solid is in the part its weight begins in, the weight shared out
    // evenly.
    let each = weights.iter().sum::<usize>().div_ceil(parts).max(1);
    let (mut rank, mut before) = (0usize, 0usize);
    let mut maybe = alloc::vec::Vec::new();
    for (i, s) in all.iter().enumerate() {
        if s.look != look {
            continue;
        }
        let at = before;
        before += weights[rank];
        rank += 1;
        if at / each != usize::from(part) || crate::props::hidden(props, i) || breaks(s) {
            continue;
        }
        // A rail is posts and bars, not the thin wall it is in the rules
        // (Arena 28): all of it casts.
        if s.look == arena_rules::maps::look::RAIL {
            rail(&mut out[0], s, lay);
            continue;
        }
        if s.look == arena_rules::maps::look::RACK {
            rack(&mut out[0], s, lay);
            continue;
        }
        if s.look == arena_rules::maps::look::CABLE {
            cable(&mut out[0], s);
            continue;
        }
        // Only what touches the solid can hide any of it; in the order
        // of the map's list, as the faces are cut by them in turn.
        let slope = Slope::of(s);
        let near = touching(all, grid, i, s, &mut maybe);
        // The jungle's crowns over its edges (Arena 29), and its block
        // as any other under them.
        if s.look == arena_rules::maps::look::JUNGLE
            || s.look == arena_rules::maps::look::FIRS
            || s.look == arena_rules::maps::look::PINES
        {
            canopy(&mut out[0], s, &near, hx, hy);
        }
        let at_edge = |axis: usize, sign: i32| at_edge(s, axis, sign, hx, hy);
        let toward = |axis: usize, sign: i32| toward(sun, axis, sign);
        // A solid whose face at the edge, which is not drawn, looks
        // towards the sun is open to it there, and so is light that comes
        // in through what touches it: all their faces cast.
        let open = open_to(s, sun, hx, hy) || near.iter().any(|t| open_to(t, sun, hx, hy));
        for (axis, sign) in [(0usize, -1i32), (0, 1), (1, -1), (1, 1)] {
            let plane = match (axis, sign > 0) {
                (0, false) => s.x0,
                (0, true) => s.x1,
                (_, false) => s.y0,
                (_, true) => s.y1,
            };
            if at_edge(axis, sign) {
                continue;
            }
            let toward = toward(axis, sign);
            let m = &mut out[usize::from(!(toward || open))];
            let (a0, a1) = if axis == 0 {
                (s.y0, s.y1)
            } else {
                (s.x0, s.x1)
            };
            let mut parts = alloc::vec![(a0, s.z0, a1, s.z1)];
            for t in near.iter() {
                let (t0, t1) = if axis == 0 {
                    (t.x0, t.x1)
                } else {
                    (t.y0, t.y1)
                };
                // What fills the space just outside the face hides it.
                let covers = if sign > 0 {
                    t0 <= plane && plane < t1
                } else {
                    t0 < plane && plane <= t1
                };
                if covers {
                    let (b0, b1) = if axis == 0 {
                        (t.y0, t.y1)
                    } else {
                        (t.x0, t.x1)
                    };
                    cut(&mut parts, (b0, t.z0, b1, hides_to(s, t)));
                }
                // What has a face of its own in the same plane, the same
                // way, and more of it, is drawn there and this is not: two
                // faces in one place flicker, as a floor's edge in a
                // house's outer wall did (the owner, 14 December).
                let same = if sign > 0 { t1 == plane } else { t0 == plane };
                if same && first_of_two(t, s, axis) {
                    let (b0, b1) = if axis == 0 {
                        (t.y0, t.y1)
                    } else {
                        (t.x0, t.x1)
                    };
                    cut(&mut parts, (b0, t.z0, b1, t.z1));
                }
            }
            let tile = match lay {
                Lay::World { tile } | Lay::Fit { tile } => tile,
                Lay::Each => 1.0,
            };
            for r in parts {
                match slope {
                    // The low end of a ramp's step: only under its slope,
                    // which the step before it hides but at the first.
                    Some(sl) if sl.axis == axis && sign == -sl.up => {
                        let top = r.3.min(sl.under());
                        if r.1 < top {
                            wall(m, s, axis, sign, (r.0, r.1, r.2, top), lay);
                        }
                    }
                    // Its sides: up to the slope.
                    Some(sl) if sl.axis != axis && r.3 == s.z1 => {
                        let under = sl.under().max(r.1);
                        if r.1 < under {
                            wall(m, s, axis, sign, (r.0, r.1, r.2, under), lay);
                        }
                        slope_side(m, s, axis, sign, r.0, r.2, under, sl, tile);
                    }
                    _ => {
                        for piece in in_pieces(r) {
                            wall(m, s, axis, sign, piece, lay);
                        }
                    }
                }
            }
        }
        let m = &mut out[usize::from(sun[1] <= 0.0)];
        let mut top = alloc::vec![(s.x0, s.y0, s.x1, s.y1)];
        for t in near.iter() {
            if t.z0 <= s.z1 && s.z1 < hides_to(s, t) {
                cut(&mut top, (t.x0, t.y0, t.x1, t.y1));
            }
        }
        for r in top {
            match slope {
                Some(sl) => slope_top(
                    m,
                    r,
                    sl,
                    match lay {
                        Lay::World { tile } | Lay::Fit { tile } => tile,
                        Lay::Each => 1.0,
                    },
                ),
                None => {
                    for piece in in_pieces(r) {
                        level(m, s, piece, s.z1, true, lay);
                    }
                }
            }
        }
        if s.z0 > 0 {
            let toward = sun[1] < 0.0;
            let m = &mut out[usize::from(!(toward || open))];
            let mut under = alloc::vec![(s.x0, s.y0, s.x1, s.y1)];
            for t in near.iter() {
                if t.z0 < s.z0 && s.z0 <= t.z1 {
                    cut(&mut under, (t.x0, t.y0, t.x1, t.y1));
                }
            }
            for r in under {
                for piece in in_pieces(r) {
                    level(m, s, piece, s.z0, false, lay);
                }
            }
        }
    }
    out
}

/// Whether the face of `s` along `axis` (0 the rules' x, 1 their y) on
/// the side `sign` is at the edge of a floor of `2·hx` by `2·hy`: looking
/// out of it, and not drawn.
fn at_edge(s: &Solid, axis: usize, sign: i32, hx: i32, hy: i32) -> bool {
    let plane = match (axis, sign > 0) {
        (0, false) => s.x0,
        (0, true) => s.x1,
        (_, false) => s.y0,
        (_, true) => s.y1,
    };
    sign * plane >= if axis == 0 { hx } else { hy }
}

/// Whether that face looks towards `sun`, the way to it in the page's
/// frame: its x is the rules' x, its z their y.
fn toward(sun: [f32; 3], axis: usize, sign: i32) -> bool {
    sign as f32 * if axis == 0 { sun[0] } else { sun[2] } > 0.0
}

/// Whether `s` has a face at the floor's edge that looks towards `sun`.
fn open_to(s: &Solid, sun: [f32; 3], hx: i32, hy: i32) -> bool {
    [(0usize, -1i32), (0, 1), (1, -1), (1, 1)]
        .into_iter()
        .any(|(axis, sign)| at_edge(s, axis, sign, hx, hy) && toward(sun, axis, sign))
}

/// The solids of a map by the squares of a coarse grid over it that they
/// reach into, so that what touches a solid is looked for among the few
/// in its squares and not among them all: the village has near a
/// thousand, and one model of a look a frame, its solids each against
/// every other, came to nine tenths of a frame's budget (Arena 13).
pub(crate) struct Grid {
    x0: i32,
    y0: i32,
    w: usize,
    cells: alloc::vec::Vec<alloc::vec::Vec<u16>>,
}

/// Whether solid `s` is one that breaks (Arena 22): it is in no model of
/// the map, and hides no face of another, for it may be gone; the page
/// draws it by itself while it stands.
pub(crate) fn breaks(s: &Solid) -> bool {
    arena_rules::maps::look::breaks(s.look).is_some()
}

impl Grid {
    /// Eight metres square: a house or two.
    const CELL: i32 = 8 * M;

    /// The solids of `all` but those of `props` (`crate::props`).
    pub(crate) fn of(all: &[Solid], props: &[arena_rules::maps::Prop]) -> Grid {
        let (x0, y0, x1, y1) = all.iter().fold(
            (i32::MAX, i32::MAX, i32::MIN, i32::MIN),
            |(a, b, c, d), t| (a.min(t.x0), b.min(t.y0), c.max(t.x1), d.max(t.y1)),
        );
        let (x0, y0) = (x0.min(x1), y0.min(y1));
        let w = ((x1 - x0) / Self::CELL) as usize + 1;
        let h = ((y1 - y0) / Self::CELL) as usize + 1;
        let mut grid = Grid {
            x0,
            y0,
            w,
            cells: alloc::vec![alloc::vec::Vec::new(); w * h],
        };
        for (j, t) in all.iter().enumerate() {
            if crate::props::hidden(props, j) || breaks(t) {
                continue;
            }
            let (a, b, c, d) = grid.span(t);
            for y in c..=d {
                for x in a..=b {
                    grid.cells[y * w + x].push(j as u16);
                }
            }
        }
        grid
    }

    /// How many solids the squares `s` reaches into hold, counted in
    /// each: what looking for what touches it costs.
    pub(crate) fn crowd(&self, s: &Solid) -> usize {
        let (a, b, c, d) = self.span(s);
        (c..=d)
            .flat_map(|y| (a..=b).map(move |x| (x, y)))
            .map(|(x, y)| self.cells[y * self.w + x].len())
            .sum()
    }

    /// The columns and the rows of the squares `s` reaches into, its
    /// edges in each of them, first to last: two that only touch share a
    /// square.
    fn span(&self, s: &Solid) -> (usize, usize, usize, usize) {
        let at = |v: i32, o: i32| ((v - o) / Self::CELL) as usize;
        (
            at(s.x0, self.x0),
            at(s.x1, self.x0),
            at(s.y0, self.y0),
            at(s.y1, self.y0),
        )
    }

    /// Into `out`, in the order of the map's list and each once, every
    /// solid that shares a square with `s`: every one that touches it,
    /// and some more.
    pub(crate) fn about(&self, s: &Solid, out: &mut alloc::vec::Vec<u16>) {
        out.clear();
        let (a, b, c, d) = self.span(s);
        for y in c..=d {
            for x in a..=b {
                out.extend_from_slice(&self.cells[y * self.w + x]);
            }
        }
        out.sort_unstable();
        out.dedup();
    }
}

/// How much darker the floor is right at the foot of something that
/// stands on it, out of 255: what light from the sky does not reach there.
const FOOT_DARK: f32 = 0.6;
/// Over the floor, a skirt lies this much above it, so that it is seen
/// before the floor and not mixed with it.
const SKIRT_UP: f32 = 0.015;
/// The longest piece of a skirt: the client charges the box about each
/// triangle in the window (SPEC-9.3.3), and a long thin one seen
/// slantwise has a large box.
const SKIRT_PIECE: f32 = 3.0;

/// Skirts on the floor about the foot of everything that stands on it:
/// the floor's own image, as the floor lies it (every `tile` metres),
/// darker at the foot and fading out to the floor's own colour, so that
/// where a skirt ends nothing is seen. The light of the sky reaches the
/// floor less close by a wall or a crate, and this is that shade.
///
/// Each solid's shade is as wide as the solid is tall, within reason,
/// and goes round its corners: a point of the floor is as far from it as
/// the farther of how far it is out from the solid across and along
/// (so that round an outer corner the skirts of two sides meet on the
/// corner's slant), and as dark as that is a small part of the width.
/// Where two solids' shades reach the same place, the darker one is
/// laid there and the other not: in a corner that goes in they meet on
/// a slant, between two that face each other halfway (or nearer the
/// lower one), and where one stands on in line with another, at the
/// place where they meet. So no skirt lies over another, the shade has
/// no seam, and no part of the floor beside a solid is left out. Nothing
/// under a third of a metre has one, and no side that faces away from
/// the floor at its edge; no skirt reaches past the edge of the floor.
///
/// They are built in [`skirt_parts`] models, part `part` of them the
/// solids of every such place in the map's list from `part`, so that no
/// one frame builds and uploads too much: a frame of play has room for a
/// model besides, and the village's skirts are many, and the town's
/// more (Arena 18).
pub const SKIRT_PARTS: usize = 40;

/// The solids of a map in one part of its skirts, at most.
const SKIRT_SOLIDS: usize = 48;

/// How many parts the skirts of `map` are built in.
pub fn skirt_parts(map: &arena_rules::maps::Map) -> usize {
    map.solids
        .len()
        .div_ceil(SKIRT_SOLIDS)
        .clamp(1, SKIRT_PARTS)
}

/// Whether `s` has skirts: it stands on the floor and is a third of a
/// metre tall or more, and does not break (Arena 22: what may be gone
/// leaves no shade on the floor of the map's models). Nor a step of a
/// race track's banking (Arena 32): there are hundreds, each a quarter
/// of a metre over the one below, and their skirts took the frames of
/// play after the track could be drawn.
fn skirted(s: &Solid) -> bool {
    s.z0 == 0 && metres(s.z1) >= 0.3 && !breaks(s) && s.look != arena_rules::maps::look::BANK
}

/// How far the shade of `s` reaches out from it.
fn skirt_width(s: &Solid) -> f32 {
    (0.25 + 0.15 * metres(s.z1 - s.z0)).clamp(0.3, 0.75)
}

/// A point of the floor beside a side: how far along it, and how far out
/// from it, in metres.
type Pt = [f32; 2];

/// A side of a line on the floor, `c + a·along + o·out ≥ 0`.
#[derive(Clone, Copy)]
struct Half {
    c: f32,
    a: f32,
    o: f32,
}

impl Half {
    fn at(self, p: Pt) -> f32 {
        self.c + self.a * p[0] + self.o * p[1]
    }
    fn not(self) -> Half {
        Half {
            c: -self.c,
            a: -self.a,
            o: -self.o,
        }
    }
}

/// The most corners a piece of a skirt has: each line it is cut by adds
/// at most one, and a piece is cut by its side's four and a few of each
/// solid near it; one that would have more is left as it was before the
/// cut that would give it more.
const POLY_MAX: usize = 24;

/// A convex polygon on the floor, beside a side, on the stack: building
/// skirts cuts them many times, and a page counts its fuel.
#[derive(Clone, Copy)]
struct Poly {
    n: usize,
    v: [Pt; POLY_MAX],
}

impl Poly {
    fn new(v: &[Pt]) -> Poly {
        let mut p = Poly {
            n: v.len(),
            v: [[0.0; 2]; POLY_MAX],
        };
        p.v[..v.len()].copy_from_slice(v);
        p
    }

    fn corners(&self) -> &[Pt] {
        &self.v[..self.n]
    }

    /// What of it lies on the kept side of `h`.
    fn clip(&self, h: Half) -> Poly {
        let mut out = Poly {
            n: 0,
            v: [[0.0; 2]; POLY_MAX],
        };
        let p = self.corners();
        let mut put = |v: Pt| {
            // Not a corner twice, as a line through a corner would give.
            if out.n > 0 {
                let l = out.v[out.n - 1];
                if (l[0] - v[0]).abs() + (l[1] - v[1]).abs() < 1e-5 {
                    return;
                }
            }
            if out.n < POLY_MAX {
                out.v[out.n] = v;
                out.n += 1;
            }
        };
        for k in 0..p.len() {
            let (s, e) = (p[k], p[(k + 1) % p.len()]);
            let (ds, de) = (h.at(s), h.at(e));
            if ds >= 0.0 {
                put(s);
            }
            if (ds > 0.0 && de < 0.0) || (ds < 0.0 && de > 0.0) {
                let t = ds / (ds - de);
                put([s[0] + (e[0] - s[0]) * t, s[1] + (e[1] - s[1]) * t]);
            }
        }
        if out.n > 1 {
            let (a, b) = (out.v[0], out.v[out.n - 1]);
            if (a[0] - b[0]).abs() + (a[1] - b[1]).abs() < 1e-5 {
                out.n -= 1;
            }
        }
        out
    }

    /// Whether it is a piece worth laying: three corners or more, and a
    /// square centimetre.
    fn some(&self) -> bool {
        if self.n < 3 {
            return false;
        }
        let p = self.corners();
        let mut a = 0.0;
        for k in 0..p.len() {
            let (s, e) = (p[k], p[(k + 1) % p.len()]);
            a += s[0] * e[1] - e[0] * s[1];
        }
        a.abs() > 2e-4
    }
}

pub fn skirts(map: &arena_rules::maps::Map, tile: f32, part: usize) -> Model {
    let mut m = Model::new();
    let ground = map.ground();
    let (all, hx, hy) = (map.solids, map.hx, map.hy);
    let dark = FOOT_DARK * 255.0;
    // A shade reaches another's place only within the other's width: the
    // solids that matter to a skirt stand within two widths of it.
    let reach = 2.0 * 0.75;
    let reach_u = (reach * M as f32) as i32;
    let index = |t: &Solid| {
        (t as *const Solid as usize - all.as_ptr() as usize) / core::mem::size_of::<Solid>()
    };
    let mut seen = alloc::vec![usize::MAX; all.len()];
    let mut near: alloc::vec::Vec<&Solid> = alloc::vec::Vec::new();
    let (mut pieces, mut kept) = (
        alloc::vec::Vec::<Poly>::new(),
        alloc::vec::Vec::<Poly>::new(),
    );
    let parts = skirt_parts(map);
    if part >= parts {
        return m;
    }
    let mut laid: alloc::vec::Vec<(V3, u8, u16)> = alloc::vec::Vec::new();
    for (n, s) in all.iter().enumerate().skip(part).step_by(parts) {
        if !skirted(s) {
            continue;
        }
        let w = skirt_width(s);
        laid.clear();
        // The solids near it with skirts: the rules' index holds all within
        // two metres of a point, so ask it every four metres over the
        // solid and what its shade reaches.
        near.clear();
        let (lo, hi) = (
            (s.x0 - reach_u, s.y0 - reach_u),
            (s.x1 + reach_u, s.y1 + reach_u),
        );
        let step = 4 * M;
        let mut y = lo.1 + 2 * M;
        loop {
            let mut x = lo.0 + 2 * M;
            loop {
                for t in ground.near((x.min(hi.0), y.min(hi.1))) {
                    let k = index(t);
                    if k == n || seen[k] == n || !skirted(t) {
                        continue;
                    }
                    seen[k] = n;
                    if t.x1 > lo.0 && t.x0 < hi.0 && t.y1 > lo.1 && t.y0 < hi.1 {
                        near.push(t);
                    }
                }
                if x + 2 * M >= hi.0 {
                    break;
                }
                x += step;
            }
            if y + 2 * M >= hi.1 {
                break;
            }
            y += step;
        }
        for (axis, sign) in [(0usize, -1i32), (0, 1), (1, -1), (1, 1)] {
            let plane = match (axis, sign > 0) {
                (0, false) => s.x0,
                (0, true) => s.x1,
                (_, false) => s.y0,
                (_, true) => s.y1,
            };
            let (edge, half) = if axis == 0 { (hx, hy) } else { (hy, hx) };
            if sign * plane >= edge {
                continue;
            }
            let (a0, a1) = if axis == 0 {
                (s.y0, s.y1)
            } else {
                (s.x0, s.x1)
            };
            // A solid in this side's terms: from where to where along it
            // and out from it, in metres.
            let local = |t: &Solid| -> [f32; 4] {
                let (t0, t1, b0, b1) = if axis == 0 {
                    (t.x0, t.x1, t.y0, t.y1)
                } else {
                    (t.y0, t.y1, t.x0, t.x1)
                };
                let (o0, o1) = if sign > 0 {
                    (t0 - plane, t1 - plane)
                } else {
                    (plane - t1, plane - t0)
                };
                [metres(b0), metres(b1), metres(o0), metres(o1)]
            };
            let (f0, f1) = (metres(a0), metres(a1));
            let wide = w.min(metres(edge - sign * plane));
            // The side's own shade: out to its width, and round its
            // corners on their slants; not past the floor.
            let h = metres(half);
            let cone = Poly::new(&[[f0, 0.0], [f1, 0.0], [f1 + wide, wide], [f0 - wide, wide]])
                .clip(Half {
                    c: h,
                    a: -1.0,
                    o: 0.0,
                })
                .clip(Half {
                    c: h,
                    a: 1.0,
                    o: 0.0,
                });
            pieces.clear();
            if cone.some() {
                pieces.push(cone);
            }
            // Less what another's shade is darker over: where it is
            // nearer the other, as a part of the other's width, than out
            // from this side as a part of this one's.
            for t in near.iter() {
                if pieces.is_empty() {
                    break;
                }
                let [b0, b1, o0, o1] = local(t);
                let r = skirt_width(t) / w;
                // Where the other's shade is darker lies within its own
                // reach of it, `r` times as far as out from this side.
                if b1 + r * wide <= f0 - wide
                    || b0 - r * wide >= f1 + wide
                    || o0 >= (1.0 + r) * wide
                    || (o1 < 0.0 && r <= 1.0)
                    || (o1 == 0.0 && r < 1.0)
                {
                    continue;
                }
                // Along: b0 − along < r·out, along − b1 < r·out; out:
                // o0 − out < r·out, out − o1 < r·out.
                let mut hs = [
                    Half {
                        c: -b0,
                        a: 1.0,
                        o: r,
                    },
                    Half {
                        c: b1,
                        a: -1.0,
                        o: r,
                    },
                    Half {
                        c: -o0,
                        a: 0.0,
                        o: 1.0 + r,
                    },
                    Half {
                        c: o1,
                        a: 0.0,
                        o: r - 1.0,
                    },
                ];
                let mut k = 4;
                if r == 1.0 {
                    if o1 < 0.0 || (o1 == 0.0 && index(t) > n) {
                        // Behind this side, or in line with it and as
                        // tall: the first of the two in the map's list
                        // lays the shade where they meet.
                        continue;
                    }
                    k = 3;
                }
                let hs = &mut hs[..k];
                kept.clear();
                for p in pieces.iter() {
                    if hs
                        .iter()
                        .any(|h| p.corners().iter().all(|v| h.at(*v) <= 0.0))
                    {
                        kept.push(*p);
                        continue;
                    }
                    let mut rest = *p;
                    for h in hs.iter() {
                        let (mut inside, mut outside) = (false, false);
                        for v in rest.corners() {
                            let d = h.at(*v);
                            inside |= d > 0.0;
                            outside |= d < 0.0;
                        }
                        if !outside {
                            continue;
                        }
                        if !inside {
                            kept.push(rest);
                            break;
                        }
                        let out = rest.clip(h.not());
                        if out.some() {
                            kept.push(out);
                        }
                        rest = rest.clip(*h);
                        if rest.n < 3 {
                            break;
                        }
                    }
                }
                core::mem::swap(&mut pieces, &mut kept);
            }
            // Laid in pieces no longer than `SKIRT_PIECE` along.
            let pw = metres(plane);
            for p in pieces.iter() {
                let lo = p.corners().iter().fold(f32::MAX, |a, v| a.min(v[0]));
                let hi = p.corners().iter().fold(f32::MIN, |a, v| a.max(v[0]));
                let cuts = libm::ceilf((hi - lo) / SKIRT_PIECE).max(1.0) as usize;
                for k in 0..cuts {
                    let mut q = *p;
                    if k > 0 {
                        let c = lo + (hi - lo) * k as f32 / cuts as f32;
                        q = q.clip(Half {
                            c: -c,
                            a: 1.0,
                            o: 0.0,
                        });
                    }
                    if k + 1 < cuts {
                        let c = lo + (hi - lo) * (k + 1) as f32 / cuts as f32;
                        q = q.clip(Half { c, a: -1.0, o: 0.0 });
                    }
                    if q.n < 3 {
                        continue;
                    }
                    let mut first = None;
                    let mut prev: Option<u16> = None;
                    for v in q.corners() {
                        let wv = pw + sign as f32 * v[1];
                        let pos = if axis == 0 {
                            [wv, SKIRT_UP, v[0]]
                        } else {
                            [v[0], SKIRT_UP, wv]
                        };
                        let shade = (dark + (255.0 - dark) * (v[1] / w).clamp(0.0, 1.0)) as u8;
                        // A corner its other sides' skirts have laid
                        // already is shared: the client counts every byte.
                        let same = |l: &(V3, u8, u16)| {
                            l.1 == shade && (l.0[0] - pos[0]).abs() + (l.0[2] - pos[2]).abs() < 1e-4
                        };
                        let i = match laid.iter().find(|l| same(l)) {
                            Some(l) => l.2,
                            None => {
                                let i = corner(
                                    &mut m,
                                    pos,
                                    [0.0, 1.0, 0.0],
                                    [pos[0] / tile, pos[2] / tile],
                                    [shade; 3],
                                );
                                laid.push((pos, shade, i));
                                i
                            }
                        };
                        match (first, prev) {
                            (None, _) => first = Some(i),
                            (Some(f), Some(b)) => m.triangle(f, b, i),
                            _ => {}
                        }
                        prev = Some(i);
                    }
                }
            }
        }
    }
    m
}

/// The floor: `2·hx` by `2·hz`, in squares of `cell` metres so that light
/// and fog are worked out close enough everywhere, the image every
/// `tile` metres.
pub fn floor(hx: f32, hz: f32, cell: f32, tile: f32) -> Model {
    let mut m = Model::new();
    let (nx, nz) = (((2.0 * hx) / cell) as usize, ((2.0 * hz) / cell) as usize);
    for j in 0..nz.max(1) {
        for i in 0..nx.max(1) {
            let (x0, z0) = (-hx + i as f32 * cell, -hz + j as f32 * cell);
            let (x1, z1) = ((x0 + cell).min(hx), (z0 + cell).min(hz));
            let uv = |x: f32, z: f32| [x / tile, z / tile];
            face(
                &mut m,
                [[x0, 0.0, z0], [x0, 0.0, z1], [x1, 0.0, z1], [x1, 0.0, z0]],
                [0.0, 1.0, 0.0],
                [uv(x0, z0), uv(x0, z1), uv(x1, z1), uv(x1, z0)],
                WHITE,
            );
        }
    }
    m
}

/// How far over the floor what is painted on it lies.
const PAINT_UP: f32 = 0.02;

/// A painted rectangle on the ground from `(x0, z0)` to `(x1, z1)`, cut in
/// pieces of two metres or less so that light and fog are worked out
/// close by, as the floor's own squares are.
fn painted(m: &mut Model, lo: [f32; 2], hi: [f32; 2], c: Rgb) {
    let (nx, nz) = (
        libm::ceilf((hi[0] - lo[0]) / 2.0).max(1.0) as usize,
        libm::ceilf((hi[1] - lo[1]) / 2.0).max(1.0) as usize,
    );
    let (dx, dz) = ((hi[0] - lo[0]) / nx as f32, (hi[1] - lo[1]) / nz as f32);
    for j in 0..nz {
        for i in 0..nx {
            let (x0, z0) = (lo[0] + i as f32 * dx, lo[1] + j as f32 * dz);
            let (x1, z1) = (x0 + dx, z0 + dz);
            face(
                m,
                [
                    [x0, PAINT_UP, z0],
                    [x0, PAINT_UP, z1],
                    [x1, PAINT_UP, z1],
                    [x1, PAINT_UP, z0],
                ],
                [0.0, 1.0, 0.0],
                [[0.0, 0.0]; 4],
                c,
            );
        }
    }
}

/// A zone's letter, 2 by 2.8 metres, read by one who comes from the
/// west: its top to the east.
fn letter(m: &mut Model, rows: [&[u8; 5]; 7], mid: [f32; 2], c: Rgb) {
    let cell = 0.4;
    for (r, row) in rows.iter().enumerate() {
        // Cells beside each other in a row are one stroke.
        let mut col = 0;
        while col < 5 {
            if row[col] != b'#' {
                col += 1;
                continue;
            }
            let first = col;
            while col < 5 && row[col] == b'#' {
                col += 1;
            }
            let x = mid[0] + (3.0 - r as f32) * cell;
            // The left of the letter is to the north.
            let z_hi = mid[1] + (2.5 - first as f32) * cell;
            let z_lo = mid[1] + (2.5 - col as f32) * cell;
            painted(m, [x - cell / 2.0, z_lo], [x + cell / 2.0, z_hi], c);
        }
    }
}

/// What is painted on the ground of map `map`: the letters of its two
/// zones where they are (`zones`, in metres), in red earth. It lies flat
/// a little over the floor; what a solid stands on is not seen. (Until
/// Arena 19 the harbour, the town, the goods yard and the warehouse yard
/// had lines of their own, chosen by the map's number; the maps left have
/// none, and the numbers mean other maps since: granskning 0090, fynd 1.
/// A new map's lines come here by its name.)
pub fn markings(map: usize, zones: Option<[[f32; 2]; 2]>) -> Model {
    const OCHRE: Rgb = [138, 70, 44];
    const A: [&[u8; 5]; 7] = [
        b".###.", b"#...#", b"#...#", b"#####", b"#...#", b"#...#", b"#...#",
    ];
    const B: [&[u8; 5]; 7] = [
        b"####.", b"#...#", b"#...#", b"####.", b"#...#", b"#...#", b"####.",
    ];
    let mut m = Model::new();
    if let Some(zones) = zones {
        letter(&mut m, A, zones[0], OCHRE);
        letter(&mut m, B, zones[1], OCHRE);
    }
    if let Some(map) = arena_rules::maps::MAPS
        .get(map)
        .filter(|k| k.plays(arena_rules::mode::RACE))
    {
        let track = map.track.unwrap_or(&arena_rules::virveln::TRACK);
        race_marks(&mut m, track, map.solids);
    }
    m
}

/// A flat rectangle painted `up` metres over the floor, from `(x0, z0)`
/// to `(x1, z1)`.
fn flat(m: &mut Model, (x0, z0, x1, z1): (f32, f32, f32, f32), up: f32, c: Rgb) {
    face(
        m,
        [[x0, up, z0], [x0, up, z1], [x1, up, z1], [x1, up, z0]],
        [0.0, 1.0, 0.0],
        [[0.0, 0.0]; 4],
        c,
    );
}

/// A race's paint (Arena 32; any track's since Arena 33): the chequered
/// line where the race starts and ends, a box for each bike on the grid,
/// the boost pads with their arrows the way the racing line goes there,
/// and the toll's stripes across the shortcut's lane. Paint on a ramp
/// lies on its slope (Lavinen's climb).
fn race_marks(m: &mut Model, track: &arena_rules::race::Track, solids: &[Solid]) {
    const WHITE: Rgb = [236, 236, 230];
    const BLACK: Rgb = [24, 24, 26];
    let up = PAINT_UP;
    // The line, two squares deep across the front straight.
    let g = track.gates[0];
    let x = metres((g.x0 + g.x1) / 2);
    let (z0, z1) = (metres(g.y0) + 1.0, metres(g.y1) - 1.0);
    let n = libm::floorf((z1 - z0) / 0.5) as usize;
    for r in 0..n {
        for col in 0..2 {
            let (a, b) = (x - 0.5 + col as f32 * 0.5, z0 + r as f32 * 0.5);
            let c = if (r + col) % 2 == 0 { WHITE } else { BLACK };
            flat(m, (a, b, a + 0.5, b + 0.5), up, c);
        }
    }
    // The grid: a box open to the front for each bike.
    for &(gx, gy) in track.grid.iter() {
        let (x, z) = (metres(gx), metres(gy));
        flat(m, (x - 1.4, z - 1.1, x - 1.25, z + 1.1), up, WHITE);
        flat(m, (x - 1.4, z - 1.1, x + 0.9, z - 0.95), up, WHITE);
        flat(m, (x - 1.4, z + 0.95, x + 0.9, z + 1.1), up, WHITE);
    }
    // The pads: blue, with three arrows the way the racing line goes from
    // its point nearest the pad (on Virveln +x on the front straight, −x
    // on the back; up Lavinen's climb +y).
    let line = track.line;
    for p in track.pads.iter() {
        let mid = ((p.x0 + p.x1) / 2, (p.y0 + p.y1) / 2);
        let after = arena_rules::race::line_after(track, mid);
        let near = (after + line.len() - 1) % line.len();
        let (dx, dy) = (
            line[after].p.0 - line[near].p.0,
            line[after].p.1 - line[near].p.1,
        );
        // Along x of the page, or along its z (the rules' y): the pad's
        // corners in the frame of its arrows, `a` along the way and `b`
        // across it.
        let along_x = dx.abs() >= dy.abs();
        let way = if (if along_x { dx } else { dy }) >= 0 {
            1.0
        } else {
            -1.0
        };
        let flat_y = metres(p.z) + up;
        let y_at = |x: f32, z: f32| painted_y(solids, x, z).map_or(flat_y, |y| y + up);
        let page = |a: f32, b: f32| if along_x { (a, b) } else { (b, a) };
        let (a0, b0, a1, b1) = if along_x {
            (metres(p.x0), metres(p.y0), metres(p.x1), metres(p.y1))
        } else {
            (metres(p.y0), metres(p.x0), metres(p.y1), metres(p.x1))
        };
        let corner = |a: f32, b: f32, lift: f32| {
            let (x, z) = page(a, b);
            [x, y_at(x, z) + lift, z]
        };
        face(
            m,
            [
                corner(a0, b0, 0.0),
                corner(a0, b1, 0.0),
                corner(a1, b1, 0.0),
                corner(a1, b0, 0.0),
            ],
            [0.0, 1.0, 0.0],
            [[0.0, 0.0]; 4],
            [30, 70, 150],
        );
        let mid = (b0 + b1) / 2.0;
        let half = (b1 - b0) / 2.0 - 0.4;
        for k in 0..3 {
            let tip = (a0 + a1) / 2.0 + way * (k as f32 - 1.0) * 1.1 + way * 0.5;
            for side in [-1.0f32, 1.0] {
                let (a, b) = (tip - way * half * 0.8, mid + side * half);
                face(
                    m,
                    [
                        corner(tip, mid, 0.002),
                        corner(tip - way * 0.35, mid, 0.002),
                        corner(a - way * 0.35, b, 0.002),
                        corner(a, b, 0.002),
                    ],
                    [0.0, 1.0, 0.0],
                    [[0.0, 0.0]; 4],
                    [120, 230, 250],
                );
            }
        }
    }
    // A pit (Lavinen's gorge, Arena 33): its floor dark, as deep, and red
    // and white across the floor beside its two edges along x, where the
    // track ends in the air and where it goes on lower.
    for &(px0, py0, px1, py1, _) in track.pits {
        let (x0, z0, x1, z1) = (metres(px0), metres(py0), metres(px1), metres(py1));
        flat(m, (x0, z0, x1, z1), up, [30, 36, 58]);
        for (a, b) in [(x0 - 0.6, x0), (x1, x1 + 0.6)] {
            let y = floor_top(solids, (a + b) / 2.0, (z0 + z1) / 2.0) + up;
            let n = libm::floorf((z1 - z0) / 0.5) as usize;
            for k in 0..n {
                let c = if k % 2 == 0 { [200, 40, 36] } else { WHITE };
                let s = z0 + k as f32 * 0.5;
                flat(m, (a, s, b, s + 0.5), y, c);
            }
        }
    }
    // The toll: yellow and black across the lane.
    let toll = track.toll;
    let (x0, z0, x1, z1) = (
        metres(toll.0),
        metres(toll.1),
        metres(toll.2),
        metres(toll.3),
    );
    let n = libm::floorf((z1 - z0) / 0.6) as usize;
    for k in 0..n {
        let b = z0 + k as f32 * 0.6;
        let c = if k % 2 == 0 { [230, 186, 30] } else { BLACK };
        flat(m, (x0, b, x1, b + 0.6), up, c);
    }
}

/// The top of what stands from the floor at `(x, z)` of the page (metres),
/// or the floor.
fn floor_top(solids: &[Solid], x: f32, z: f32) -> f32 {
    let k = M as f32;
    let (px, py) = ((x * k) as i32, (z * k) as i32);
    solids
        .iter()
        .filter(|s| s.z0 == 0 && px >= s.x0 && px < s.x1 && py >= s.y0 && py < s.y1)
        .map(|s| metres(s.z1))
        .fold(0.0, f32::max)
}

/// How high the floor is that paint lies on at `(x, z)` of the page
/// (metres) when it is a ramp's step: its slope there ([`Slope`]).
pub(crate) fn painted_y(solids: &[Solid], x: f32, z: f32) -> Option<f32> {
    let k = M as f32;
    let (px, py) = ((x * k) as i32, (z * k) as i32);
    solids
        .iter()
        .filter(|s| px >= s.x0 && px < s.x1 && py >= s.y0 && py < s.y1)
        .find_map(|s| Slope::of(s).map(|sl| sl.at(if sl.axis == 0 { px } else { py })))
}

/// Ground beyond the fence, to the horizon: a wide ring around the floor
/// that the fog swallows.
pub fn outskirts(hx: f32, hz: f32, far: f32, tile: f32) -> Model {
    let mut m = Model::new();
    let uv = |x: f32, z: f32| [x / tile, z / tile];
    let n = [0.0, 1.0, 0.0];
    let y = -0.01;
    let mut quad = |x0: f32, z0: f32, x1: f32, z1: f32| {
        face(
            &mut m,
            [[x0, y, z0], [x0, y, z1], [x1, y, z1], [x1, y, z0]],
            n,
            [uv(x0, z0), uv(x0, z1), uv(x1, z1), uv(x1, z0)],
            [200, 200, 200],
        );
    };
    quad(-far, -far, far, -hz);
    quad(-far, hz, far, far);
    quad(-far, -hz, -hx, hz);
    quad(hx, -hz, far, hz);
    m
}

/// The sky: half a ball of `r` metres around the eye, seen from inside,
/// a little past the horizon. The image's top row is the top of the sky.
/// Its corners are lighter towards the sun, `sun` (pointing at it), and a
/// little towards the horizon: the glow of the light in the air, which
/// the image, the same for every sky, has not. At most four fifths of
/// white, so that the page's tint for the sky can make the glow.
pub fn dome(r: f32, around: usize, up: usize, sun: V3) -> Model {
    let mut m = Model::new();
    let rows = up + 1;
    let l = libm::sqrtf(sun[0] * sun[0] + sun[1] * sun[1] + sun[2] * sun[2]).max(1e-6);
    let sun = [sun[0] / l, sun[1] / l, sun[2] / l];
    for j in 0..=rows {
        // From the top (0) to a little below the horizon.
        let a = (j as f32 / up as f32) * (TAU / 4.0);
        let (y, ring) = (r * cos(a), r * sin(a));
        for i in 0..=around {
            let b = i as f32 / around as f32 * TAU;
            let p = [ring * sin(b), y, ring * cos(b)];
            let n = [-p[0] / r, -p[1] / r, -p[2] / r];
            let v = (j as f32 / up as f32).min(1.0) * 0.995;
            let d = [p[0] / r, p[1] / r, p[2] / r];
            let s = (d[0] * sun[0] + d[1] * sun[1] + d[2] * sun[2]).max(0.0);
            let s4 = s * s * s * s;
            let glow = 0.74 + 0.16 * s4 + 0.1 * s4 * s4 * s4 * s4 + 0.06 * (1.0 - d[1].max(0.0));
            let c = |k: f32| (glow * k * 255.0).clamp(0.0, 255.0) as u8;
            // Warmer by the sun.
            corner(
                &mut m,
                p,
                n,
                [i as f32 / around as f32 * 2.0, v],
                [c(1.0), c(1.0 - 0.04 * s4), c(1.0 - 0.1 * s4)],
            );
        }
    }
    let w = (around + 1) as u16;
    for j in 0..rows as u16 {
        for i in 0..around as u16 {
            let a = j * w + i;
            m.triangle(a, a + w, a + 1);
            m.triangle(a + 1, a + w, a + w + 1);
        }
    }
    m
}

/// A round hill of `h` metres about `at` on the floor, `rx` by `rz`
/// across its foot, `low` at its foot and `high` at its top: a few rings,
/// steeper above, and its top round.
fn mound(m: &mut Model, at: [f32; 2], rx: f32, rz: f32, h: f32, low: Rgb, high: Rgb) {
    let tone = |t: f32| -> Rgb {
        [0, 1, 2].map(|k| (f32::from(low[k]) + (f32::from(high[k]) - f32::from(low[k])) * t) as u8)
    };
    let rings = [
        (0.0, 1.0),
        (0.4, 0.84),
        (0.75, 0.52),
        (0.95, 0.2),
        (1.0, 0.0),
    ]
    .map(|(y, r)| Ring {
        at: [at[0], h * y, at[1]],
        r: [rx * r, rz * r],
        c: tone(y),
    });
    loft(m, &rings, 8, 1);
}

/// A pine of `h` metres at `at`, its foot `y` up (Arena 31): a tall
/// trunk, orange above, and a flat crown on top of it.
fn pine(m: &mut Model, at: [f32; 2], y: f32, h: f32) {
    let ring = |yy: f32, r: f32, c: Rgb| Ring {
        at: [at[0], y + yy, at[1]],
        r: [r, r],
        c,
    };
    let (low, high): (Rgb, Rgb) = ([92, 70, 54], [170, 96, 58]);
    loft(m, &[ring(0.0, 0.3, low), ring(h * 0.8, 0.2, high)], 4, 1);
    let (dark, light): (Rgb, Rgb) = ([30, 56, 34], [50, 84, 44]);
    loft(
        m,
        &[
            ring(h * 0.66, 0.0, dark),
            ring(h * 0.72, 2.8, dark),
            ring(h * 0.92, 2.0, light),
            ring(h, 0.0, light),
        ],
        6,
        1,
    );
}

/// A fir of `h` metres at `at` on the floor: a trunk, and its crown in two
/// cones, darker below.
fn fir(m: &mut Model, at: [f32; 2], h: f32) {
    let ring = |y: f32, r: f32, c: Rgb| Ring {
        at: [at[0], y, at[1]],
        r: [r, r],
        c,
    };
    let bark: Rgb = [84, 60, 40];
    loft(m, &[ring(0.0, 0.35, bark), ring(h * 0.3, 0.3, bark)], 4, 1);
    let (dark, light): (Rgb, Rgb) = ([28, 58, 36], [44, 82, 46]);
    loft(
        m,
        &[
            ring(h * 0.16, 0.0, dark),
            ring(h * 0.16, 2.6, dark),
            ring(h * 0.62, 0.0, light),
        ],
        6,
        1,
    );
    loft(
        m,
        &[
            ring(h * 0.48, 0.0, dark),
            ring(h * 0.48, 1.9, dark),
            ring(h, 0.0, light),
        ],
        6,
        1,
    );
}

/// A tree of the jungle of `h` metres at `at` on the floor (Arena 29): a
/// tall trunk, and a broad crown `r` metres about, darker below.
fn broadleaf(m: &mut Model, at: [f32; 2], h: f32, r: f32) {
    let ring = |y: f32, w: f32, c: Rgb| Ring {
        at: [at[0], y, at[1]],
        r: [w, w],
        c,
    };
    let bark: Rgb = [92, 78, 60];
    loft(m, &[ring(0.0, 0.6, bark), ring(h * 0.62, 0.4, bark)], 5, 1);
    let (dark, light): (Rgb, Rgb) = ([30, 64, 32], [60, 100, 46]);
    loft(
        m,
        &[
            ring(h * 0.55, r * 0.4, dark),
            ring(h * 0.7, r, dark),
            ring(h * 0.86, r * 0.88, light),
            ring(h, 0.0, light),
        ],
        7,
        1,
    );
}

/// A box about its middle `c`, `s` across, all faces, painted once each.
fn block(m: &mut Model, c: V3, s: V3, col: Rgb) {
    bevelled(m, c, s, 0.0, col);
}

/// A triangle whose front is towards `out`, whichever way its corners
/// were given.
fn tri_out(m: &mut Model, i: [u16; 3], p: [V3; 3], out: V3) {
    let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
    if dot(n, out) >= 0.0 {
        m.triangle(i[0], i[1], i[2]);
    } else {
        m.triangle(i[0], i[2], i[1]);
    }
}

/// A round of a shape that is drawn round by round: where its middle is,
/// how wide it is across its two ways, and its colour.
#[derive(Clone, Copy)]
struct Ring {
    at: V3,
    r: [f32; 2],
    c: Rgb,
}

fn ring(y: f32, rx: f32, rz: f32, c: Rgb) -> Ring {
    Ring {
        at: [0.0, y, 0.0],
        r: [rx, rz],
        c,
    }
}

/// A skin over rounds, each an oval of `sides` corners about its middle,
/// one after the other along `axis` (1 up y, 2 along z): a limb, a body,
/// a barrel. A round of no width closes an end. The skin is smooth: each
/// corner faces out from the middle of its round, and along the shape
/// where the shape narrows.
fn loft(m: &mut Model, rings: &[Ring], sides: usize, axis: usize) {
    let base = m.vertices() as u16;
    let n = rings.len();
    let mut pts: alloc::vec::Vec<V3> = alloc::vec::Vec::with_capacity(n * (sides + 1));
    // The two ways across, for each axis the shape runs along.
    let (ua, va) = if axis == 1 { (0, 2) } else { (0, 1) };
    for (j, r) in rings.iter().enumerate() {
        // How fast it narrows here, from the rounds before and after.
        let (a, b) = (&rings[j.saturating_sub(1)], &rings[(j + 1).min(n - 1)]);
        let along = b.at[axis] - a.at[axis];
        let wide = (b.r[0] + b.r[1]) - (a.r[0] + a.r[1]);
        let slope = if along.abs() > 1e-5 {
            -(wide * 0.5) / along
        } else {
            0.0
        };
        for i in 0..=sides {
            let t = i as f32 / sides as f32 * TAU;
            let (su, sv) = (sin(t), cos(t));
            let mut p = r.at;
            p[ua] += r.r[0] * su;
            p[va] += r.r[1] * sv;
            let mut nrm = [0.0f32; 3];
            nrm[ua] = su * r.r[1].max(1e-3);
            nrm[va] = sv * r.r[0].max(1e-3);
            let flat = libm::sqrtf(nrm[ua] * nrm[ua] + nrm[va] * nrm[va]).max(1e-6);
            nrm[ua] /= flat;
            nrm[va] /= flat;
            nrm[axis] = slope;
            if r.r[0] < 2e-3 && r.r[1] < 2e-3 {
                // The end of it: it faces along the shape.
                nrm = [0.0; 3];
                nrm[axis] = if j == 0 {
                    -along.signum()
                } else {
                    along.signum()
                };
                if along == 0.0 {
                    nrm[axis] = 1.0;
                }
            }
            let l = libm::sqrtf(dot(nrm, nrm)).max(1e-6);
            let nrm = [nrm[0] / l, nrm[1] / l, nrm[2] / l];
            corner(
                m,
                p,
                nrm,
                [i as f32 / sides as f32 * 2.0, -r.at[axis] * 3.0],
                r.c,
            );
            pts.push(p);
        }
    }
    let w = sides + 1;
    for j in 0..n - 1 {
        for i in 0..sides {
            let k = [
                j * w + i,
                (j + 1) * w + i,
                j * w + i + 1,
                (j + 1) * w + i + 1,
            ];
            let idx = k.map(|v| base + v as u16);
            // Out from the middle between the two rounds.
            let mid = [
                (rings[j].at[0] + rings[j + 1].at[0]) * 0.5,
                (rings[j].at[1] + rings[j + 1].at[1]) * 0.5,
                (rings[j].at[2] + rings[j + 1].at[2]) * 0.5,
            ];
            let centre = [
                (pts[k[0]][0] + pts[k[3]][0]) * 0.5,
                (pts[k[0]][1] + pts[k[3]][1]) * 0.5,
                (pts[k[0]][2] + pts[k[3]][2]) * 0.5,
            ];
            let mut out = sub(centre, mid);
            if dot(out, out) < 1e-10 {
                out = [0.0; 3];
                out[axis] = if j == 0 { -1.0 } else { 1.0 };
            }
            tri_out(
                m,
                [idx[0], idx[1], idx[2]],
                [pts[k[0]], pts[k[1]], pts[k[2]]],
                out,
            );
            tri_out(
                m,
                [idx[2], idx[1], idx[3]],
                [pts[k[2]], pts[k[1]], pts[k[3]]],
                out,
            );
        }
    }
}

/// A round bar along z from `z0` to `z1`, `r` thick, about (`x`, `y`).
fn bar(m: &mut Model, x: f32, y: f32, z0: f32, z1: f32, r: f32, c: Rgb) {
    let at = |z: f32, r: f32| Ring {
        at: [x, y, z],
        r: [r, r],
        c,
    };
    loft(m, &[at(z0, 0.0), at(z0, r), at(z1, r), at(z1, 0.0)], 8, 2);
}

/// A ball of radius `r` about `c`.
fn ball(m: &mut Model, c: V3, r: f32, around: usize, col: Rgb) {
    let up = around / 2;
    let rings: alloc::vec::Vec<Ring> = (0..=up)
        .map(|j| {
            let a = j as f32 / up as f32 * (TAU / 2.0);
            let w = r * sin(a);
            Ring {
                at: [c[0], c[1] + r * cos(a), c[2]],
                r: [w, w],
                c: col,
            }
        })
        .collect();
    loft(m, &rings, around, 1);
}

/// The parts of a figure, each about its own joint: a figure is drawn by
/// placing them (`crate::rig`). A limb's part hangs from its joint along
/// −y; the hips, the chest and the head stand on theirs.
pub mod part {
    pub const PELVIS: usize = 0;
    pub const CHEST: usize = 1;
    pub const HEAD: usize = 2;
    pub const HELMET: usize = 3;
    pub const UPPER_ARM: usize = 4;
    pub const FOREARM: usize = 5;
    pub const HAND: usize = 6;
    pub const THIGH: usize = 7;
    pub const SHIN: usize = 8;
    pub const BOOT: usize = 9;
    /// The hand under a long gun's fore-end in the first person: as
    /// `HAND`, its thumb along the near side of what it holds and its
    /// first finger round it with the others.
    pub const HAND_ON_FORE: usize = 10;
    /// The head under a helmet: as `HEAD` with what the agent wears on
    /// it taken off.
    pub const HEAD_BARE: usize = 11;
    pub const PARTS: usize = 12;
}

/// The middle of the hole of a closed hand, in its frame (y and z, at
/// x = 0): what it holds runs through it across the palm, slanted
/// (`GRIP_SLANT`, `part::HAND`).
pub const FIST: (f32, f32) = (-0.07, 0.032);

/// How what a closed hand holds runs across the palm: towards the thumb
/// (−x) by one, it comes this much farther from the wrist (−y), as a
/// grip lies in a hand from the heel of it to the root of the first
/// finger.
pub const GRIP_SLANT: f32 = 0.3;

/// A finger of the hand (`part::HAND`): where its knuckle is (x and y),
/// how long its three bones are from the knuckle out, how thick it is,
/// and how far it bends at each of its three joints, in degrees towards
/// the palm (+z), each on from the one before. The sculpted hand
/// (`res/make_figures.py`) bends its fingers so, and the weapons are put
/// in it by `FIST` and `GRIP_SLANT`; a test holds the hand to these
/// (`the_sculpted_hand_closes_where_its_fingers_bend`).
#[cfg(test)]
#[derive(Clone, Copy)]
pub struct Finger {
    pub x: f32,
    pub y: f32,
    pub bones: [f32; 3],
    pub r: f32,
    pub bends: [f32; 3],
}

/// The hand's fingers, the first to the little: the first lies along
/// the trigger, the others round a grip as deep as a pistol's (`FIST`).
#[cfg(test)]
pub const FINGERS: [Finger; 4] = [
    Finger {
        x: -0.027,
        y: -0.094,
        bones: [0.044, 0.026, 0.021],
        r: 0.0092,
        bends: [10.0, 48.0, 22.0],
    },
    Finger {
        x: -0.009,
        y: -0.098,
        bones: [0.048, 0.029, 0.023],
        r: 0.0096,
        bends: [78.0, 84.0, 20.0],
    },
    Finger {
        x: 0.0095,
        y: -0.096,
        bones: [0.045, 0.027, 0.022],
        r: 0.0092,
        bends: [84.0, 72.0, 25.0],
    },
    Finger {
        x: 0.027,
        y: -0.088,
        bones: [0.036, 0.021, 0.019],
        r: 0.0082,
        bends: [76.0, 56.0, 35.0],
    },
];

/// How the first finger bends when it goes round what is held with the
/// others (`part::HAND_ON_FORE`).
#[cfg(test)]
pub const ROUND_FIRST: [f32; 3] = [60.0, 84.0, 30.0];

#[cfg(test)]
impl Finger {
    /// The joints of the finger, from the knuckle to the tip's end.
    pub fn joints(&self) -> [V3; 4] {
        let mut p = [self.x, self.y, 0.001];
        let mut out = [p; 4];
        let mut a = 0.0f32;
        for k in 0..3 {
            a += self.bends[k] / 360.0 * TAU;
            p = crate::math::add(p, scale([0.0, -cos(a), sin(a)], self.bones[k]));
            out[k + 1] = p;
        }
        out
    }
}

/// Part `k` of agent `agent` (`part`, `crate::figures`), in metres
/// about its joint.
pub fn figure_part(k: usize, agent: usize) -> Model {
    crate::figures::figure(agent, k)
}

/// Weapon `id` of the rules, its grip at the origin and its barrel along
/// +z, in metres ([`crate::arms`]).
pub fn weapon(id: u8) -> Model {
    built(&crate::arms::weapon(id))
}

/// Knife `make` (`arena_rules::weapons::blade`), as [`weapon`].
pub fn knife(make: u8) -> Model {
    built(&crate::arms::knife(make))
}

/// The butterfly knife's blade, or the rest of it
/// ([`crate::arms::butterfly`]).
pub fn butterfly(blade: bool) -> Model {
    built(&crate::arms::butterfly(blade))
}

/// [`built`], for the tests.
#[cfg(test)]
pub(crate) fn built_for_tests(pieces: &[crate::arms::Piece]) -> Model {
    built(pieces)
}

/// A model of the pieces of a weapon.
fn built(pieces: &[crate::arms::Piece]) -> Model {
    use crate::arms::Piece;
    let mut m = Model::new();
    for p in pieces {
        match *p {
            Piece::Block { c, s, tilt, col } => bevelled(&mut m, c, s, tilt, col),
            Piece::Bar {
                x,
                y,
                z0,
                z1,
                r,
                col,
            } => bar(&mut m, x, y, z0, z1, r, col),
        }
    }
    m
}

/// A worked box: about its middle `c`, `s` across, tilted by `tilt`
/// radians about the x axis (its front end up for a positive tilt), its
/// edges and corners taken off. Each face is drawn a little inset, and
/// between two faces lies a strip whose corners have the two faces' own
/// normals, so that the light goes over it from the one to the other and
/// the edge catches it as a filed edge does; a small triangle closes each
/// corner. It has as many corners as a plain box: the client counts every
/// byte of a model.
fn bevelled(m: &mut Model, c: V3, s: V3, tilt: f32, col: Rgb) {
    let (sn, cs) = (sin(tilt), cos(tilt));
    let h = [s[0] / 2.0, s[1] / 2.0, s[2] / 2.0];
    let b = (0.3 * h[0].min(h[1]).min(h[2])).min(0.004);
    let turn = |v: V3| -> V3 { [v[0], v[2] * sn + v[1] * cs, v[2] * cs - v[1] * sn] };
    // The sign of corner `k` of the box on each axis.
    let sign = |k: usize, i: usize| if k >> i & 1 == 1 { 1.0 } else { -1.0 };
    // The corner of face `f` (its axis `f / 2`, the far one for odd `f`)
    // at corner `k` of the box; the face's own corners only are made.
    let mut at = [[0u16; 8]; 6];
    for (f, corners) in at.iter_mut().enumerate() {
        let a = f / 2;
        let mut n = [0.0; 3];
        n[a] = if f % 2 == 1 { 1.0 } else { -1.0 };
        for (k, slot) in corners.iter_mut().enumerate() {
            if sign(k, a) != n[a] {
                continue;
            }
            let p: V3 = core::array::from_fn(|i| sign(k, i) * if i == a { h[i] } else { h[i] - b });
            let (u, v) = ((a + 1) % 3, (a + 2) % 3);
            let uv = [(c[u] + p[u]) / 0.5, -(c[v] + p[v]) / 0.5];
            let q = turn(p);
            *slot = corner(m, [c[0] + q[0], c[1] + q[1], c[2] + q[2]], turn(n), uv, col);
        }
    }
    // The corner of the box at the given signs.
    let k_of = |x: f32, y: f32, z: f32| {
        usize::from(x > 0.0) | usize::from(y > 0.0) << 1 | usize::from(z > 0.0) << 2
    };
    let k_on = |i: usize, si: f32, j: usize, sj: f32, l: usize, sl: f32| {
        let mut g = [0.0; 3];
        (g[i], g[j], g[l]) = (si, sj, sl);
        k_of(g[0], g[1], g[2])
    };
    for a in 0..3 {
        let (u, v) = ((a + 1) % 3, (a + 2) % 3);
        for sa in [-1.0f32, 1.0] {
            let f = 2 * a + usize::from(sa > 0.0);
            // The face.
            let q = [
                k_on(a, sa, u, -1.0, v, -1.0),
                k_on(a, sa, u, 1.0, v, -1.0),
                k_on(a, sa, u, 1.0, v, 1.0),
                k_on(a, sa, u, -1.0, v, 1.0),
            ]
            .map(|k| at[f][k]);
            m.triangle(q[0], q[1], q[2]);
            m.triangle(q[0], q[2], q[3]);
            // The strip to the next axis's faces, along the third.
            for su in [-1.0f32, 1.0] {
                let g = 2 * u + usize::from(su > 0.0);
                let k0 = k_on(a, sa, u, su, v, -1.0);
                let k1 = k_on(a, sa, u, su, v, 1.0);
                let e = [at[f][k0], at[f][k1], at[g][k1], at[g][k0]];
                m.triangle(e[0], e[1], e[2]);
                m.triangle(e[0], e[2], e[3]);
            }
        }
    }
    // The corners.
    for k in 0..8usize {
        let face = |a: usize| at[2 * a + usize::from(sign(k, a) > 0.0)][k];
        m.triangle(face(0), face(1), face(2));
    }
}

/// Grenade `kind` (`arena_rules::nade`), standing on its bottom at the
/// origin, in metres: the bursting one an olive body grooved in squares
/// with its lever and pin, the blinding one a grey can with holes round
/// it, the smoke a taller dark can with a white band and holes at its
/// top. Each has the same head: the fuse, the lever down its side, and
/// the ring of the pin.
pub fn grenade(kind: u8) -> Model {
    let mut m = Model::new();
    let steel: Rgb = [150, 154, 160];
    let dark: Rgb = [70, 72, 76];
    if kind == arena_rules::nade::SHELL {
        return shell();
    }
    if kind == arena_rules::nade::MINE {
        return mine();
    }
    let top = match kind {
        0 => {
            // An egg of olive, grooved.
            let olive: Rgb = [74, 88, 52];
            let groove: Rgb = [48, 58, 34];
            loft(
                &mut m,
                &[
                    ring(0.0, 0.0, 0.0, olive),
                    ring(0.004, 0.018, 0.018, olive),
                    ring(0.016, 0.028, 0.028, olive),
                    ring(0.036, 0.031, 0.031, olive),
                    ring(0.058, 0.027, 0.027, olive),
                    ring(0.074, 0.016, 0.016, olive),
                    ring(0.078, 0.0, 0.0, olive),
                ],
                12,
                1,
            );
            for y in [0.022, 0.04, 0.058] {
                loft(
                    &mut m,
                    &[
                        ring(y - 0.002, 0.0, 0.0, groove),
                        ring(y - 0.002, 0.032, 0.032, groove),
                        ring(y + 0.002, 0.032, 0.032, groove),
                        ring(y + 0.002, 0.0, 0.0, groove),
                    ],
                    12,
                    1,
                );
            }
            0.074
        }
        1 => {
            // A can of grey with rows of holes.
            let grey: Rgb = [176, 180, 184];
            loft(
                &mut m,
                &[
                    ring(0.0, 0.0, 0.0, grey),
                    ring(0.0, 0.022, 0.022, grey),
                    ring(0.09, 0.022, 0.022, grey),
                    ring(0.094, 0.018, 0.018, grey),
                    ring(0.094, 0.0, 0.0, grey),
                ],
                12,
                1,
            );
            for k in 0..6 {
                let a = k as f32 / 6.0 * TAU;
                for y in [0.03, 0.062] {
                    block(
                        &mut m,
                        [sin(a) * 0.022, y, cos(a) * 0.022],
                        [0.009, 0.012, 0.009],
                        [36, 38, 40],
                    );
                }
            }
            0.094
        }
        3 => {
            // Napalm: a squat red can with two black bands and a yellow
            // one between, and a wide cap.
            let red: Rgb = [150, 40, 30];
            let black: Rgb = [26, 24, 24];
            let yellow: Rgb = [214, 170, 40];
            loft(
                &mut m,
                &[
                    ring(0.0, 0.0, 0.0, red),
                    ring(0.0, 0.03, 0.03, red),
                    ring(0.018, 0.03, 0.03, red),
                    ring(0.018, 0.0306, 0.0306, black),
                    ring(0.028, 0.0306, 0.0306, black),
                    ring(0.028, 0.0306, 0.0306, yellow),
                    ring(0.04, 0.0306, 0.0306, yellow),
                    ring(0.04, 0.0306, 0.0306, black),
                    ring(0.05, 0.0306, 0.0306, black),
                    ring(0.05, 0.03, 0.03, red),
                    ring(0.082, 0.03, 0.03, red),
                    ring(0.088, 0.022, 0.022, red),
                    ring(0.088, 0.0, 0.0, red),
                ],
                12,
                1,
            );
            0.088
        }
        _ => {
            // A taller can, dark, with a white band and holes on top.
            let can: Rgb = [58, 66, 62];
            let band: Rgb = [226, 226, 218];
            loft(
                &mut m,
                &[
                    ring(0.0, 0.0, 0.0, can),
                    ring(0.0, 0.025, 0.025, can),
                    ring(0.05, 0.025, 0.025, can),
                    ring(0.05, 0.0256, 0.0256, band),
                    ring(0.068, 0.0256, 0.0256, band),
                    ring(0.068, 0.025, 0.025, can),
                    ring(0.108, 0.025, 0.025, can),
                    ring(0.112, 0.02, 0.02, can),
                    ring(0.112, 0.0, 0.0, can),
                ],
                12,
                1,
            );
            for k in 0..4 {
                let a = k as f32 / 4.0 * TAU + 0.4;
                block(
                    &mut m,
                    [sin(a) * 0.012, 0.112, cos(a) * 0.012],
                    [0.006, 0.003, 0.006],
                    [24, 26, 26],
                );
            }
            0.112
        }
    };
    // The fuse on top, the lever down the side, the ring of the pin.
    loft(
        &mut m,
        &[
            ring(top - 0.002, 0.0, 0.0, steel),
            ring(top - 0.002, 0.009, 0.009, steel),
            ring(top + 0.016, 0.009, 0.009, steel),
            ring(top + 0.018, 0.0, 0.0, steel),
        ],
        8,
        1,
    );
    block(
        &mut m,
        [0.0, top + 0.014, 0.012],
        [0.012, 0.006, 0.016],
        steel,
    );
    block(
        &mut m,
        [0.0, top - 0.022, 0.03],
        [0.012, 0.05, 0.004],
        steel,
    );
    // The ring: four short bars about a square.
    let r = 0.011;
    let (cx, cy) = (0.016, top + 0.012);
    block(&mut m, [cx - r, cy, 0.0], [0.003, 0.003, 2.0 * r], dark);
    block(&mut m, [cx + r, cy, 0.0], [0.003, 0.003, 2.0 * r], dark);
    block(&mut m, [cx, cy, -r], [2.0 * r, 0.003, 0.003], dark);
    block(&mut m, [cx, cy, r], [2.0 * r, 0.003, 0.003], dark);
    m
}

/// A mine (`nade::MINE`, Arena 24), lying on the floor at the origin, in
/// metres: a flat drum of olive with a rim, a plate on top that is pressed,
/// and a red light at its side.
fn mine() -> Model {
    let mut m = Model::new();
    let olive: Rgb = [74, 82, 52];
    let dark: Rgb = [46, 50, 34];
    let plate: Rgb = [112, 116, 98];
    loft(
        &mut m,
        &[
            ring(0.0, 0.0, 0.0, dark),
            ring(0.0, 0.1, 0.1, dark),
            ring(0.005, 0.106, 0.106, olive),
            ring(0.034, 0.106, 0.106, olive),
            ring(0.041, 0.096, 0.096, olive),
            ring(0.041, 0.052, 0.052, dark),
            ring(0.046, 0.05, 0.05, plate),
            ring(0.054, 0.046, 0.046, plate),
            ring(0.056, 0.0, 0.0, plate),
        ],
        16,
        1,
    );
    block(
        &mut m,
        [0.104, 0.02, 0.0],
        [0.006, 0.006, 0.006],
        [230, 48, 36],
    );
    m
}

/// A launcher's round (`nade::SHELL`), along +z, nose forward: a short
/// fat case of brass, a band of copper, and an olive head rounding to a
/// point of steel.
fn shell() -> Model {
    let mut m = Model::new();
    let brass: Rgb = [176, 140, 70];
    let copper: Rgb = [150, 88, 52];
    let olive: Rgb = [84, 96, 60];
    let steel: Rgb = [150, 154, 160];
    let at = |z: f32, r: f32, c: Rgb| Ring {
        at: [0.0, 0.0, z],
        r: [r, r],
        c,
    };
    loft(
        &mut m,
        &[
            at(-0.05, 0.0, brass),
            at(-0.05, 0.021, brass),
            at(-0.046, 0.021, brass),
            at(-0.045, 0.02, brass),
            at(0.0, 0.02, brass),
            at(0.0, 0.0205, copper),
            at(0.008, 0.0205, copper),
            at(0.008, 0.02, olive),
            at(0.03, 0.019, olive),
            at(0.045, 0.014, olive),
            at(0.052, 0.008, steel),
            at(0.056, 0.0, steel),
        ],
        12,
        2,
    );
    m
}

/// A tongue of fire, a metre high and a metre wide at its foot, in three
/// planes through its middle a third of a turn apart, so that it is seen
/// from any side: blue at the foot, orange in its body and red at the
/// tip, and brighter, yellow, along its middle than at its edges. It is
/// drawn unlit (it is the light).
pub fn flame() -> Model {
    let mut m = Model::new();
    // Up the tongue: how high, how wide either side, the colour at its
    // edges and along its middle.
    let rows: [(f32, f32, Rgb, Rgb); 5] = [
        (0.0, 0.3, [40, 90, 255], [130, 180, 255]),
        (0.16, 0.48, [240, 90, 20], [255, 205, 90]),
        (0.45, 0.38, [255, 115, 25], [255, 238, 150]),
        (0.75, 0.18, [230, 75, 20], [255, 175, 60]),
        (1.0, 0.0, [200, 50, 15], [200, 50, 15]),
    ];
    for k in 0..3 {
        let a = k as f32 * TAU / 6.0;
        let (sx, sz) = (cos(a), sin(a));
        let n = [-sz, 0.0, sx];
        let mut prev: Option<[u16; 3]> = None;
        for &(y, w, edge, mid) in &rows {
            let row = [
                corner(&mut m, [-sx * w, y, -sz * w], n, [0.0; 2], edge),
                corner(&mut m, [0.0, y, 0.0], n, [0.0; 2], mid),
                corner(&mut m, [sx * w, y, sz * w], n, [0.0; 2], edge),
            ];
            if let Some(p) = prev {
                for j in 0..2 {
                    m.triangle(p[j], p[j + 1], row[j + 1]);
                    m.triangle(p[j], row[j + 1], row[j]);
                }
            }
            prev = Some(row);
        }
    }
    m
}

/// The ground where napalm burns, a metre about: black in the middle and
/// a dark brown at its edge.
pub fn scorch() -> Model {
    let mut m = Model::new();
    let up = [0.0, 1.0, 0.0];
    let mid = corner(&mut m, [0.0, 0.0, 0.0], up, [0.0; 2], [22, 18, 16]);
    let n = 24;
    let rim: alloc::vec::Vec<u16> = (0..n)
        .map(|k| {
            let a = k as f32 * TAU / n as f32;
            let r = 1.0 - 0.12 * chance(k as u32, 7);
            corner(
                &mut m,
                [sin(a) * r, 0.0, cos(a) * r],
                up,
                [0.0; 2],
                [58, 46, 36],
            )
        })
        .collect();
    for k in 0..n {
        m.triangle(mid, rim[(k + 1) % n], rim[k]);
    }
    m
}

/// A cube of side 1 about its middle, painted pale: tracers, puffs and
/// marks are made of it.
pub fn cube() -> Model {
    let mut m = Model::new();
    cuboid(
        &mut m,
        [-0.5, -0.5, -0.5],
        [0.5, 0.5, 0.5],
        Lay::Each,
        WHITE,
        true,
    );
    m
}

/// A ball of radius one about nothing: a grenade, a puff of smoke and a
/// burst are this, sized and tinted.
pub fn sphere() -> Model {
    let mut m = Model::new();
    ball(&mut m, [0.0, 0.0, 0.0], 1.0, 12, WHITE);
    m
}

/// The lumps a cloud of smoke is heaped of (`cloud`): each a middle and a
/// radius, in the cloud's unit, a large one about the middle and smaller
/// ones on it, more of them low, where smoke spreads along the ground.
pub const LUMPS: [(V3, f32); 14] = [
    ([0.0, 0.05, 0.0], 0.86),
    ([0.38, 0.1, 0.12], 0.7),
    ([-0.34, 0.14, -0.2], 0.72),
    ([0.1, 0.12, 0.4], 0.66),
    ([-0.16, 0.08, 0.36], 0.64),
    ([0.22, 0.12, -0.38], 0.66),
    ([0.0, 0.42, 0.06], 0.62),
    ([0.25, 0.36, -0.12], 0.58),
    ([-0.24, 0.38, 0.14], 0.58),
    ([0.5, -0.12, -0.18], 0.56),
    ([-0.5, -0.12, 0.22], 0.57),
    ([0.2, -0.14, 0.5], 0.56),
    ([-0.28, -0.14, -0.46], 0.56),
    ([0.0, 0.6, -0.1], 0.42),
];

/// How far the heap of [`LUMPS`] reaches from the middle along `dir` (a
/// unit long): the lumps' far sides along it, blended where they meet so
/// that one rolls into the next as smoke does, and not in a crease.
pub fn cloud_reach(dir: V3) -> f32 {
    let mut sum = 0.0f32;
    for (c, r) in LUMPS {
        let b = dot(dir, c);
        let disc = b * b - dot(c, c) + r * r;
        if disc > 0.0 {
            let t = b + libm::sqrtf(disc);
            if t > 0.0 {
                let t8 = t * t * t * t;
                sum += t8 * t8;
            }
        }
    }
    // The eighth root: three square roots.
    libm::sqrtf(libm::sqrtf(libm::sqrtf(sum)))
}

/// How far a cloud's heap reaches at most, in its unit: the lumps on its
/// top (`heap_reach`). The page asks whether a heap is in the window
/// with a ball of this size (granskning 0085, fynd 4).
pub const HEAP_MOST: f32 = 1.25;

/// How far the heap reaches along `dir`, in its unit as the page draws
/// it (`three::heap`: 0.12 of the cloud's size up and flattened to 0.82):
/// the ball the old cloud was, or the lumps where they reach further; but
/// where a figure stands, up to as high as a figure on a roof's eye, no
/// further than the room's ball of smoke (`nade::CLOUD_R` about the
/// cloud's middle), so that one outside the rule's smoke is outside the
/// heap too and sees out (granskning 0085, fynd 2). Only the top is
/// lumpy; its puffs of glass give the rest its shape.
pub fn heap_reach(dir: V3) -> f32 {
    let lumps = cloud_reach(dir).max(1.0);
    if dir[1] > 0.45 {
        return lumps.min(HEAP_MOST);
    }
    // Where the line along `dir` leaves the rule's ball: |(t x, 0.12 +
    // 0.82 t y, t z)| = 1.
    let a = dir[0] * dir[0] + 0.6724 * dir[1] * dir[1] + dir[2] * dir[2];
    let b = 2.0 * 0.12 * 0.82 * dir[1];
    let c = 0.0144 - 1.0;
    let rule = (-b + libm::sqrtf(b * b - 4.0 * a * c)) / (2.0 * a);
    lumps.min(rule.max(1.0))
}

/// A cloud of smoke's heap, the size of a unit: as far out as
/// [`heap_reach`] says along every way from the middle, lighter on top
/// where the sky falls on it. It holds the ball the old cloud was, and
/// where figures stand it is no larger than the room's ball of smoke.
pub fn cloud() -> Model {
    let mut m = Model::new();
    let (around, up) = (24usize, 12usize);
    let mut pts = alloc::vec::Vec::new();
    for j in 0..=up {
        let a = j as f32 / up as f32 * (TAU / 2.0);
        for i in 0..=around {
            let b = i as f32 / around as f32 * TAU;
            let dir = [sin(a) * cos(b), cos(a), sin(a) * sin(b)];
            pts.push(scale(dir, heap_reach(dir)));
        }
    }
    let w = around + 1;
    let at = |j: usize, i: usize| pts[j * w + i];
    // Each corner's normal from those about it on the surface.
    for j in 0..=up {
        for i in 0..=around {
            let p = at(j, i);
            let n = if j == 0 {
                [0.0, 1.0, 0.0]
            } else if j == up {
                [0.0, -1.0, 0.0]
            } else {
                let e = sub(at(j, (i + 1) % around), at(j, (i + around - 1) % around));
                let f = sub(at(j + 1, i), at(j - 1, i));
                let n = cross(f, e);
                let n = unit(n, unit(p, [0.0, 1.0, 0.0]));
                if dot(n, p) < 0.0 {
                    scale(n, -1.0)
                } else {
                    n
                }
            };
            let light = 0.62 + 0.38 * (p[1] * 0.5 + 0.5).clamp(0.0, 1.0);
            let c = (255.0 * light) as u8;
            m.vertex(
                p,
                n,
                [i as f32 / around as f32 * 4.0, j as f32 / up as f32 * 2.0],
                [c, c, c],
            );
        }
    }
    for j in 0..up {
        for i in 0..around {
            let k = |jj: usize, ii: usize| (jj * w + ii) as u16;
            m.triangle(k(j, i), k(j + 1, i), k(j, i + 1));
            m.triangle(k(j, i + 1), k(j + 1, i), k(j + 1, i + 1));
        }
    }
    m
}

/// A zone's mark on the ground: a flat ring of radius one, a sixteenth
/// wide, with a short kerb standing on its outside so that it is seen
/// from along the ground too.
/// The wall of the ring where everyone is on their own: bars of light
/// about the middle, a unit from it and a unit high, a gap between each
/// two; drawn scaled to the ring's radius and as high as it stands.
pub fn ring_wall() -> Model {
    let mut m = Model::new();
    let n = 180;
    let c: Rgb = [255, 255, 255];
    for k in 0..n {
        let a0 = k as f32 / n as f32 * TAU;
        let a1 = (k as f32 + 0.22) / n as f32 * TAU;
        let at = |a: f32, y: f32| [sin(a), y, cos(a)];
        let normal = [-sin(a0), 0.0, -cos(a0)];
        face(
            &mut m,
            [at(a0, 0.0), at(a0, 1.0), at(a1, 1.0), at(a1, 0.0)],
            normal,
            [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
            c,
        );
    }
    m
}

/// A vest with a helmet on it, as it lies on the ground: a plate of
/// olive cloth with pouches and straps, the helmet on top.
pub fn vest() -> Model {
    let mut m = Model::new();
    let lay = Lay::World { tile: 0.6 };
    let olive: Rgb = [92, 102, 70];
    let dark: Rgb = [58, 64, 46];
    cuboid(
        &mut m,
        [-0.22, 0.0, -0.28],
        [0.22, 0.07, 0.28],
        lay,
        olive,
        true,
    );
    for (x0, z0) in [(-0.18, -0.24), (0.02, -0.24), (-0.18, 0.02), (0.02, 0.02)] {
        cuboid(
            &mut m,
            [x0, 0.07, z0],
            [x0 + 0.16, 0.1, z0 + 0.2],
            lay,
            dark,
            false,
        );
    }
    cuboid(
        &mut m,
        [-0.24, 0.0, -0.3],
        [-0.2, 0.08, 0.3],
        lay,
        dark,
        false,
    );
    cuboid(
        &mut m,
        [0.2, 0.0, -0.3],
        [0.24, 0.08, 0.3],
        lay,
        dark,
        false,
    );
    // The helmet: a round of three steps.
    for (k, (r, h)) in [(0.13, 0.05), (0.11, 0.1), (0.07, 0.13)]
        .into_iter()
        .enumerate()
    {
        let lo = 0.1 + if k == 0 { 0.0 } else { [0.0, 0.05, 0.1][k] };
        cuboid(
            &mut m,
            [-r, lo, -r - 0.1],
            [r, 0.1 + h, r - 0.1],
            lay,
            [70, 80, 58],
            true,
        );
    }
    m
}

pub fn zone_ring() -> Model {
    let mut m = Model::new();
    let n = 40;
    let (inner, outer, high) = (0.94, 1.0, 0.035);
    for k in 0..n {
        let a0 = k as f32 / n as f32 * TAU;
        let a1 = (k + 1) as f32 / n as f32 * TAU;
        let at = |a: f32, r: f32, y: f32| [sin(a) * r, y, cos(a) * r];
        // The flat of it, facing up.
        face(
            &mut m,
            [
                at(a0, inner, high),
                at(a0, outer, high),
                at(a1, outer, high),
                at(a1, inner, high),
            ],
            [0.0, 1.0, 0.0],
            [[0.0, 0.0]; 4],
            WHITE,
        );
        // The kerb, outwards and inwards.
        let mid = (a0 + a1) / 2.0;
        face(
            &mut m,
            [
                at(a0, outer, 0.0),
                at(a1, outer, 0.0),
                at(a1, outer, high),
                at(a0, outer, high),
            ],
            [sin(mid), 0.0, cos(mid)],
            [[0.0, 0.0]; 4],
            WHITE,
        );
        face(
            &mut m,
            [
                at(a1, inner, 0.0),
                at(a0, inner, 0.0),
                at(a0, inner, high),
                at(a1, inner, high),
            ],
            [-sin(mid), 0.0, -cos(mid)],
            [[0.0, 0.0]; 4],
            WHITE,
        );
    }
    m
}

/// The flash at a muzzle, the muzzle at the origin and the shot going
/// along +z: a star across the muzzle, seen from behind the weapon as a
/// burst, and four tongues of flame ahead of it in a cross, seen from the
/// side. White-hot where they start and orange at their ends: the drawer
/// draws it unlit, and the page tints it brighter still. Turned and sized
/// anew for every shot ([`flash_turn`]), so that no two look the same.
pub fn flash() -> Model {
    let mut m = Model::new();
    let hot: Rgb = [255, 250, 226];
    let warm: Rgb = [255, 196, 96];
    let tip: Rgb = [255, 128, 36];
    // The star: eight points, long and short, about a hot middle.
    let mid = corner(&mut m, [0.0, 0.0, 0.01], [0.0, 0.0, -1.0], [0.0; 2], hot);
    let rim: alloc::vec::Vec<u16> = (0..16)
        .map(|k| {
            let a = k as f32 * TAU / 16.0;
            let r = match k % 4 {
                0 => 0.085,
                2 => 0.055,
                _ => 0.022,
            };
            let c = if k % 2 == 0 { tip } else { warm };
            corner(
                &mut m,
                [sin(a) * r, cos(a) * r, 0.01],
                [0.0, 0.0, -1.0],
                [0.0; 2],
                c,
            )
        })
        .collect();
    for k in 0..16 {
        m.triangle(mid, rim[k], rim[(k + 1) % 16]);
    }
    // The tongues: each a long diamond in a plane through the shot's line,
    // widest a little ahead of the muzzle.
    for k in 0..4 {
        let a = k as f32 * TAU / 8.0 + TAU / 16.0;
        let (sx, sy) = (sin(a), cos(a));
        let long = if k % 2 == 0 { 0.34 } else { 0.24 };
        let wide = if k % 2 == 0 { 0.05 } else { 0.036 };
        let n = [sy, -sx, 0.0];
        let p = [
            ([0.0, 0.0, 0.0], hot),
            ([sx * wide, sy * wide, long * 0.3], warm),
            ([0.0, 0.0, long], tip),
            ([-sx * wide, -sy * wide, long * 0.3], warm),
        ];
        let i = p.map(|(at, c)| corner(&mut m, at, n, [0.0; 2], c));
        m.triangle(i[0], i[1], i[2]);
        m.triangle(i[0], i[2], i[3]);
        // A hot core along the middle of each.
        let core = [
            ([0.0, 0.0, 0.0], hot),
            ([sx * wide * 0.4, sy * wide * 0.4, long * 0.25], hot),
            ([0.0, 0.0, long * 0.6], warm),
            ([-sx * wide * 0.4, -sy * wide * 0.4, long * 0.25], hot),
        ];
        let i = core.map(|(at, c)| {
            corner(
                &mut m,
                [at[0] + n[0] * 0.001, at[1] + n[1] * 0.001, at[2]],
                n,
                [0.0; 2],
                c,
            )
        });
        m.triangle(i[0], i[1], i[2]);
        m.triangle(i[0], i[2], i[3]);
    }
    m
}

/// How the flash of the shot fired at `when` is turned about the shot's
/// line and sized: the same for the same shot, another for the next.
pub fn flash_turn(when: i64) -> crate::math::M34 {
    let a = chance(when as u32, 7);
    let b = chance(when as u32, 11);
    let size = 0.85 + 0.3 * b;
    crate::math::mul(
        &crate::math::turn_z(a * TAU),
        &crate::math::sized([size, size, 0.8 + 0.45 * a]),
    )
}

/// Where a shot took a solid or the ground: a hole on the face in the
/// xy plane, facing +z, reaching a unit from its middle: black there, dark about
/// it, and a ragged ring of broken face about that, which the page tints
/// by what the face is of. Drawn turned at random, so that no
/// two are alike.
pub fn hole() -> Model {
    let mut m = Model::new();
    let n = [0.0, 0.0, 1.0];
    let mid = corner(&mut m, [0.0; 3], n, [0.5; 2], [22, 20, 18]);
    let at = |a: f32, r: f32| [sin(a) * r, cos(a) * r, 0.0];
    let inner: alloc::vec::Vec<u16> = (0..7)
        .map(|k| {
            let a = k as f32 * TAU / 7.0;
            corner(
                &mut m,
                at(a, 0.34 + 0.08 * chance(k, 1)),
                n,
                [0.5; 2],
                [44, 42, 40],
            )
        })
        .collect();
    let outer: alloc::vec::Vec<u16> = (0..7)
        .map(|k| {
            let a = (k as f32 + 0.5) * TAU / 7.0;
            let shade = (140.0 + 40.0 * chance(k, 3)) as u8;
            corner(
                &mut m,
                at(a, 0.7 + 0.3 * chance(k, 2)),
                n,
                [0.5; 2],
                [shade; 3],
            )
        })
        .collect();
    for k in 0..7 {
        let l = (k + 1) % 7;
        m.triangle(mid, inner[k], inner[l]);
        m.triangle(inner[k], outer[k], inner[l]);
        m.triangle(inner[l], outer[k], outer[l]);
    }
    m
}

/// A number from two, the same every time: what stands far off is not
/// laid out by hand.
pub(crate) fn chance(a: u32, b: u32) -> f32 {
    let mut x = a.wrapping_mul(0x9E37_79B9) ^ b.wrapping_mul(0x85EB_CA6B);
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    (x & 0xFFFF) as f32 / 65_536.0
}

/// What stands beyond the ground of a theme, far enough to be half lost
/// in the haze: cranes, sheds and a ship for the harbour, roofs and a
/// tower for the town, rocks for the ruins. Nobody goes there.
/// The horizon is built in this many models, each of every so many of its
/// things from its part on, so that no one frame builds too much.
pub const HORIZON_PARTS: usize = 2;

pub fn horizon(theme: u8, hx: f32, hz: f32, part: usize) -> Model {
    let mut m = Model::new();
    let lay = Lay::World { tile: 6.0 };
    let n = 44u32;
    for k in (part as u32..n).step_by(HORIZON_PARTS) {
        let a = (k as f32 + 0.3 * chance(k, 1)) / n as f32 * TAU;
        let far = 62.0 + 46.0 * chance(k, 2) + hx.max(hz) * 0.5;
        let (x, z) = (far * sin(a), far * cos(a));
        let (r1, r2, r3) = (chance(k, 3), chance(k, 4), chance(k, 5));
        match theme {
            0 => {
                if r1 < 0.2 {
                    // A crane: a tower, a cab, a boom towards the quay.
                    let c: Rgb = [176, 124, 60];
                    let h = 26.0 + 14.0 * r2;
                    cuboid(
                        &mut m,
                        [x - 1.2, 0.0, z - 1.2],
                        [x + 1.2, h, z + 1.2],
                        lay,
                        c,
                        false,
                    );
                    cuboid(
                        &mut m,
                        [x - 2.0, h, z - 2.0],
                        [x + 2.0, h + 3.0, z + 2.0],
                        lay,
                        c,
                        true,
                    );
                    // The boom goes in over the quay along x or z, with a
                    // short arm and a weight behind.
                    let (sx, sz) = (-sin(a), -cos(a));
                    let (lo, hi) = if sx.abs() > sz.abs() {
                        let d = sx.signum();
                        (
                            [x.min(x + d * 22.0).min(x - d * 7.0), z - 0.7],
                            [x.max(x + d * 22.0).max(x - d * 7.0), z + 0.7],
                        )
                    } else {
                        let d = sz.signum();
                        (
                            [x - 0.7, z.min(z + d * 22.0).min(z - d * 7.0)],
                            [x + 0.7, z.max(z + d * 22.0).max(z - d * 7.0)],
                        )
                    };
                    cuboid(
                        &mut m,
                        [lo[0], h + 3.0, lo[1]],
                        [hi[0], h + 4.2, hi[1]],
                        lay,
                        c,
                        true,
                    );
                } else if r1 < 0.62 {
                    // A stack of containers.
                    let tints: [Rgb; 4] =
                        [[150, 70, 54], [62, 96, 150], [70, 120, 84], [170, 150, 90]];
                    let rows = 1 + (r2 * 4.0) as u32;
                    for j in 0..rows {
                        let c = tints[((k + j) % 4) as usize];
                        let y = j as f32 * 2.6;
                        let w = 6.0 + 6.0 * chance(k, 10 + j);
                        cuboid(
                            &mut m,
                            [x - w, y, z - 3.0],
                            [x + w, y + 2.6, z + 3.0],
                            lay,
                            c,
                            j > 0,
                        );
                    }
                } else {
                    // A shed.
                    let (w, h) = (9.0 + 12.0 * r2, 7.0 + 6.0 * r3);
                    cuboid(
                        &mut m,
                        [x - w, 0.0, z - 7.0],
                        [x + w, h, z + 7.0],
                        lay,
                        [142, 146, 150],
                        false,
                    );
                    cuboid(
                        &mut m,
                        [x - w - 0.6, h, z - 7.6],
                        [x + w + 0.6, h + 0.7, z + 7.6],
                        lay,
                        [92, 96, 104],
                        true,
                    );
                }
            }
            1 => {
                // Houses with roofs, and now and then a tower.
                let wall: Rgb = if r1 < 0.5 {
                    [206, 190, 164]
                } else {
                    [172, 108, 82]
                };
                let (w, d, h) = (6.0 + 7.0 * r2, 6.0 + 5.0 * r3, 7.0 + 9.0 * r1);
                cuboid(
                    &mut m,
                    [x - w, 0.0, z - d],
                    [x + w, h, z + d],
                    lay,
                    wall,
                    false,
                );
                cuboid(
                    &mut m,
                    [x - w - 0.5, h, z - d - 0.5],
                    [x + w + 0.5, h + 0.8, z + d + 0.5],
                    lay,
                    [124, 70, 54],
                    true,
                );
                cuboid(
                    &mut m,
                    [x - w * 0.6, h + 0.8, z - d * 0.6],
                    [x + w * 0.6, h + 2.2, z + d * 0.6],
                    lay,
                    [112, 62, 48],
                    true,
                );
                if k % 11 == 5 {
                    cuboid(
                        &mut m,
                        [x - 2.4, h, z - 2.4],
                        [x + 2.4, h + 16.0, z + 2.4],
                        lay,
                        [214, 204, 184],
                        false,
                    );
                    cuboid(
                        &mut m,
                        [x - 1.4, h + 16.0, z - 1.4],
                        [x + 1.4, h + 22.0, z + 1.4],
                        lay,
                        [90, 110, 104],
                        true,
                    );
                }
            }
            3 => {
                // The village's: round green hills, and firs before them.
                if r1 < 0.45 {
                    let (w, d, h) = (14.0 + 18.0 * r2, 10.0 + 12.0 * r3, 6.0 + 9.0 * r2);
                    mound(&mut m, [x, z], w, d, h, [62, 92, 50], [96, 124, 66]);
                } else {
                    // Two firs, a trunk and a crown in two tiers each.
                    for j in 0..2 {
                        let (fx, fz) = (x + (j as f32 - 0.5) * 5.0, z + chance(k + j, 6) * 4.0);
                        let h = 9.0 + 7.0 * chance(k + j, 7);
                        fir(&mut m, [fx, fz], h);
                    }
                }
            }
            5 => {
                // The mountain's (Arena 30): peaks white over grey rock,
                // and dark firs on the slopes before them.
                if r1 < 0.55 {
                    let (w, d, h) = (20.0 + 26.0 * r2, 16.0 + 18.0 * r3, 18.0 + 26.0 * r2);
                    mound(&mut m, [x, z], w, d, h, [92, 102, 116], [244, 246, 252]);
                } else {
                    for j in 0..3 {
                        let (fx, fz) = (x + (j as f32 - 1.0) * 4.0, z + chance(k + j, 6) * 4.0);
                        let h = 8.0 + 6.0 * chance(k + j, 7);
                        fir(&mut m, [fx, fz], h);
                    }
                }
            }
            6 => {
                // The archipelago's (Arena 31): low islands of granite out
                // on the sea, pines on most of them, now and then a red
                // cottage or a white sea mark; open water between.
                if r1 < 0.2 {
                    continue;
                }
                let (w, d, h) = (10.0 + 18.0 * r2, 8.0 + 12.0 * r3, 2.0 + 5.0 * r2);
                mound(&mut m, [x, z], w, d, h, [124, 108, 100], [172, 150, 138]);
                if k % 9 == 4 {
                    // A red cottage on the island, a white sea mark beside.
                    cuboid(
                        &mut m,
                        [x - 3.0, h * 0.6, z - 2.2],
                        [x + 3.0, h * 0.6 + 3.2, z + 2.2],
                        lay,
                        [150, 44, 34],
                        false,
                    );
                    cuboid(
                        &mut m,
                        [x - 3.3, h * 0.6 + 3.2, z - 2.5],
                        [x + 3.3, h * 0.6 + 3.8, z + 2.5],
                        lay,
                        [60, 58, 60],
                        true,
                    );
                    cuboid(
                        &mut m,
                        [x + 6.0, h * 0.5, z - 0.8],
                        [x + 7.6, h * 0.5 + 6.0, z + 0.8],
                        lay,
                        [236, 236, 232],
                        false,
                    );
                } else if r1 > 0.35 {
                    for j in 0..2 + (r3 * 3.0) as u32 {
                        let (px, pz) = (
                            x + (chance(k + j, 6) - 0.5) * w * 0.9,
                            z + (chance(k + j, 7) - 0.5) * d * 0.9,
                        );
                        let ph = 7.0 + 6.0 * chance(k + j, 8);
                        pine(&mut m, [px, pz], h * 0.7, ph);
                    }
                }
            }
            4 => {
                // The jungle's (Arena 29): tall trees with broad crowns
                // over the growth, and low hills dark with it behind.
                if r1 < 0.3 {
                    let (w, d, h) = (16.0 + 16.0 * r2, 12.0 + 10.0 * r3, 8.0 + 8.0 * r2);
                    mound(&mut m, [x, z], w, d, h, [34, 62, 34], [58, 92, 46]);
                } else {
                    for j in 0..2 {
                        let (tx, tz) = (x + (j as f32 - 0.5) * 7.0, z + chance(k + j, 6) * 5.0);
                        let h = 16.0 + 12.0 * chance(k + j, 7);
                        broadleaf(&mut m, [tx, tz], h, 4.0 + 3.0 * chance(k + j, 8));
                    }
                }
            }
            _ => {
                // Rocks: a wide foot and a narrower top; a column or two.
                let c: Rgb = [196, 160, 112];
                let (w, d, h) = (8.0 + 14.0 * r1, 7.0 + 10.0 * r2, 5.0 + 12.0 * r3);
                cuboid(
                    &mut m,
                    [x - w, 0.0, z - d],
                    [x + w, h * 0.55, z + d],
                    lay,
                    c,
                    false,
                );
                cuboid(
                    &mut m,
                    [x - w * 0.62, h * 0.55, z - d * 0.6],
                    [x + w * 0.62, h, z + d * 0.6],
                    lay,
                    [206, 172, 124],
                    true,
                );
                if k % 7 == 3 {
                    for j in 0..3 {
                        let cx = x + (j as f32 - 1.0) * 5.0;
                        cuboid(
                            &mut m,
                            [cx - 0.7, h, z - 0.7],
                            [cx + 0.7, h + 8.0, z + 0.7],
                            lay,
                            [214, 186, 140],
                            false,
                        );
                    }
                }
            }
        }
    }
    m
}
