//! The shapes of the game, worked out by the page: the maps' solids and
//! floors, the sky, a figure's limbs, the weapons and the small things a
//! shot leaves. Nothing is drawn by hand or fetched; the images they are
//! painted with are the package's (`res/`).
//!
//! Lengths are metres, x and z on the floor and y up. A face's image is
//! laid on it in metres of the world, so that the bricks of a long wall
//! are as big as those of a short one.

use crate::math::{cos, sin, V3};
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
}

/// A box from `lo` to `hi`, every face painted; `bottom` with its
/// underside too. A box that stands on the floor is darker at its foot,
/// as light reaches less of it there.
pub fn cuboid(m: &mut Model, lo: V3, hi: V3, lay: Lay, c: Rgb, bottom: bool) {
    let [x0, y0, z0] = lo;
    let [x1, y1, z1] = hi;
    let uv = |a0: f32, a1: f32, b0: f32, b1: f32| -> [[f32; 2]; 4] {
        match lay {
            Lay::World { tile } => [
                [a0 / tile, -b0 / tile],
                [a0 / tile, -b1 / tile],
                [a1 / tile, -b1 / tile],
                [a1 / tile, -b0 / tile],
            ],
            Lay::Each => [[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]],
        }
    };
    // Top.
    face(
        m,
        [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
        [0.0, 1.0, 0.0],
        uv(z0, z1, x0, x1),
        c,
    );
    if bottom {
        face(
            m,
            [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
            [0.0, -1.0, 0.0],
            uv(z0, z1, x0, x1),
            c,
        );
    }
    // The sides, in two bands where the box stands on the floor: the
    // foot shaded, the rest as it is.
    let foot = if y0 <= 0.0 && matches!(lay, Lay::World { .. }) {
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

/// A solid of the rules in metres of the world: x stays x, the rules' y
/// is the world's z and their z is up.
pub fn bounds(s: &Solid) -> (V3, V3) {
    (
        [metres(s.x0), metres(s.z0), metres(s.y0)],
        [metres(s.x1), metres(s.z1), metres(s.y1)],
    )
}

/// One model of every solid of one look.
pub fn solids(all: &[Solid], look: u8, lay: Lay) -> Model {
    let mut m = Model::new();
    for s in all.iter().filter(|s| s.look == look) {
        let (lo, hi) = bounds(s);
        cuboid(&mut m, lo, hi, lay, WHITE, lo[1] > 0.0);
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
pub fn dome(r: f32, around: usize, up: usize) -> Model {
    let mut m = Model::new();
    let rows = up + 1;
    for j in 0..=rows {
        // From the top (0) to a little below the horizon.
        let a = (j as f32 / up as f32) * (TAU / 4.0);
        let (y, ring) = (r * cos(a), r * sin(a));
        for i in 0..=around {
            let b = i as f32 / around as f32 * TAU;
            let p = [ring * sin(b), y, ring * cos(b)];
            let n = [-p[0] / r, -p[1] / r, -p[2] / r];
            let v = (j as f32 / up as f32).min(1.0) * 0.995;
            corner(&mut m, p, n, [i as f32 / around as f32 * 2.0, v], WHITE);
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

/// A box about its middle `c`, `s` across, all faces, painted once each.
fn block(m: &mut Model, c: V3, s: V3, col: Rgb) {
    let lo = [c[0] - s[0] / 2.0, c[1] - s[1] / 2.0, c[2] - s[2] / 2.0];
    let hi = [c[0] + s[0] / 2.0, c[1] + s[1] / 2.0, c[2] + s[2] / 2.0];
    cuboid(m, lo, hi, Lay::World { tile: 0.5 }, col, true);
}

/// A ball of radius `r` about `c`.
fn ball(m: &mut Model, c: V3, r: f32, around: usize, col: Rgb) {
    let up = around / 2;
    let base = m.vertices() as u16;
    for j in 0..=up {
        let a = j as f32 / up as f32 * (TAU / 2.0);
        let (y, ring) = (cos(a), sin(a));
        for i in 0..=around {
            let b = i as f32 / around as f32 * TAU;
            let n = [ring * sin(b), y, ring * cos(b)];
            let p = [c[0] + r * n[0], c[1] + r * n[1], c[2] + r * n[2]];
            corner(
                m,
                p,
                n,
                [i as f32 / around as f32, j as f32 / up as f32],
                col,
            );
        }
    }
    let w = (around + 1) as u16;
    for j in 0..up as u16 {
        for i in 0..around as u16 {
            let a = base + j * w + i;
            m.triangle(a, a + w, a + 1);
            m.triangle(a + 1, a + w, a + w + 1);
        }
    }
}

/// The parts of a figure, each about its own joint: a figure is drawn by
/// placing them. Clothes are pale and take the team's colour; the skin
/// and the boots keep theirs.
pub mod part {
    pub const TORSO: usize = 0;
    pub const HEAD: usize = 1;
    pub const UPPER_ARM: usize = 2;
    pub const FOREARM: usize = 3;
    pub const THIGH: usize = 4;
    pub const SHIN: usize = 5;
    pub const HIPS: usize = 6;
    pub const PARTS: usize = 7;
}

const SKIN: Rgb = [214, 168, 132];
const BOOT: Rgb = [58, 52, 46];
const GEAR: Rgb = [120, 124, 112];

/// Part `k` of a figure (`part`), in metres about its joint.
pub fn figure_part(k: usize) -> Model {
    let mut m = Model::new();
    match k {
        // From the waist up: the chest, a vest over it, the shoulders.
        part::TORSO => {
            block(
                &mut m,
                [0.0, 0.28, 0.0],
                [0.46, 0.56, 0.26],
                [235, 235, 235],
            );
            block(&mut m, [0.0, 0.3, 0.0], [0.48, 0.36, 0.3], GEAR);
            block(&mut m, [0.0, 0.58, 0.0], [0.16, 0.06, 0.14], SKIN);
        }
        // From the neck up: the head, a helmet, the face's band.
        part::HEAD => {
            ball(&mut m, [0.0, 0.14, 0.0], 0.13, 12, SKIN);
            ball(&mut m, [0.0, 0.18, -0.01], 0.145, 12, [86, 92, 78]);
            block(&mut m, [0.0, 0.13, 0.115], [0.16, 0.04, 0.04], [40, 40, 44]);
        }
        // From the shoulder down.
        part::UPPER_ARM => block(
            &mut m,
            [0.0, -0.15, 0.0],
            [0.11, 0.32, 0.11],
            [235, 235, 235],
        ),
        // From the elbow down, the hand at its end.
        part::FOREARM => {
            block(&mut m, [0.0, -0.13, 0.0], [0.1, 0.27, 0.1], [235, 235, 235]);
            block(&mut m, [0.0, -0.3, 0.0], [0.09, 0.09, 0.09], SKIN);
        }
        // From the hip down.
        part::THIGH => block(
            &mut m,
            [0.0, -0.21, 0.0],
            [0.15, 0.44, 0.16],
            [235, 235, 235],
        ),
        // From the knee down, the boot at its end.
        part::SHIN => {
            block(
                &mut m,
                [0.0, -0.18, 0.0],
                [0.13, 0.38, 0.14],
                [235, 235, 235],
            );
            block(&mut m, [0.0, -0.4, 0.04], [0.14, 0.1, 0.24], BOOT);
        }
        // The hips and the belt.
        _ => {
            block(
                &mut m,
                [0.0, -0.06, 0.0],
                [0.4, 0.16, 0.24],
                [235, 235, 235],
            );
            block(&mut m, [0.0, 0.03, 0.0], [0.42, 0.05, 0.26], BOOT);
        }
    }
    m
}

/// Weapon `id` of the rules, its grip at the origin and its barrel along
/// +z, in metres.
pub fn weapon(id: u8) -> Model {
    let mut m = Model::new();
    let dark: Rgb = [118, 122, 128];
    let wood: Rgb = [150, 104, 66];
    let black: Rgb = [76, 78, 82];
    match id {
        // The knife: a handle and a blade.
        0 => {
            block(&mut m, [0.0, 0.0, 0.0], [0.03, 0.035, 0.12], black);
            block(
                &mut m,
                [0.0, 0.01, 0.15],
                [0.008, 0.03, 0.18],
                [200, 204, 210],
            );
        }
        // Pistols: a grip, a slide, the heavy one longer.
        1 | 2 => {
            let long = if id == 2 { 1.25 } else { 1.0 };
            block(&mut m, [0.0, -0.05, -0.01], [0.03, 0.1, 0.05], black);
            block(
                &mut m,
                [0.0, 0.02, 0.06 * long],
                [0.035, 0.045, 0.2 * long],
                dark,
            );
            block(
                &mut m,
                [0.0, 0.035, 0.17 * long],
                [0.012, 0.012, 0.04],
                black,
            );
        }
        // The machine pistol: short, a long magazine below.
        3 => {
            block(&mut m, [0.0, 0.02, 0.08], [0.05, 0.07, 0.3], dark);
            block(&mut m, [0.0, -0.08, 0.06], [0.03, 0.16, 0.04], black);
            block(&mut m, [0.0, 0.03, 0.27], [0.02, 0.02, 0.1], black);
            block(&mut m, [0.0, -0.03, -0.12], [0.04, 0.06, 0.14], black);
        }
        // The shotgun: a long barrel over a pump, a wooden stock.
        4 => {
            block(&mut m, [0.0, 0.03, 0.18], [0.035, 0.035, 0.7], dark);
            block(&mut m, [0.0, -0.01, 0.22], [0.05, 0.04, 0.2], wood);
            block(&mut m, [0.0, 0.0, -0.05], [0.05, 0.08, 0.18], dark);
            block(&mut m, [0.0, -0.03, -0.27], [0.045, 0.09, 0.26], wood);
        }
        // The rifle: body, barrel, a curved magazine, stock, a handguard.
        5 => {
            block(&mut m, [0.0, 0.02, 0.05], [0.05, 0.08, 0.34], dark);
            block(&mut m, [0.0, 0.03, 0.39], [0.022, 0.022, 0.36], black);
            block(&mut m, [0.0, 0.025, 0.28], [0.055, 0.06, 0.2], wood);
            block(&mut m, [0.0, -0.09, 0.1], [0.035, 0.17, 0.06], black);
            block(&mut m, [0.0, -0.01, -0.26], [0.045, 0.1, 0.26], wood);
            block(&mut m, [0.0, 0.075, 0.0], [0.02, 0.03, 0.06], black);
        }
        // The heavy rifle: a long barrel, a scope, a thick stock.
        _ => {
            block(&mut m, [0.0, 0.02, 0.05], [0.05, 0.08, 0.4], [60, 76, 58]);
            block(&mut m, [0.0, 0.03, 0.5], [0.024, 0.024, 0.55], black);
            block(&mut m, [0.0, 0.1, 0.06], [0.045, 0.045, 0.3], black);
            block(&mut m, [0.0, -0.08, 0.08], [0.035, 0.12, 0.07], black);
            block(&mut m, [0.0, -0.01, -0.3], [0.05, 0.12, 0.3], [60, 76, 58]);
        }
    }
    m
}

/// A hand that holds a weapon in front of the eye: a glove at the grip
/// and a cuff of the sleeve under it, going down out of sight.
pub fn hands() -> Model {
    let mut m = Model::new();
    block(&mut m, [0.0, -0.04, 0.0], [0.05, 0.06, 0.07], [52, 54, 50]);
    block(
        &mut m,
        [0.0, -0.1, -0.03],
        [0.062, 0.07, 0.07],
        [92, 98, 80],
    );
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

/// A flash at a muzzle: three crossed blades of light along +z.
pub fn flash() -> Model {
    let mut m = Model::new();
    for k in 0..3 {
        let a = k as f32 * TAU / 6.0;
        let (s, c) = (sin(a) * 0.09, cos(a) * 0.09);
        let n = [c, -s, 0.0];
        face(
            &mut m,
            [
                [-s, -c, 0.0],
                [s, c, 0.0],
                [s * 0.3, c * 0.3, 0.32],
                [-s * 0.3, -c * 0.3, 0.32],
            ],
            n,
            [[0.0, 0.0]; 4],
            [255, 230, 160],
        );
    }
    m
}
