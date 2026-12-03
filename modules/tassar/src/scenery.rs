//! The places: what the ground of each is made of, the water, and
//! what stands around that nobody reaches. All of it is boxes in bands
//! and squares of colour, discs, cones and lumps.

use crate::course::{Block, Course, Harm, Prop, PropKind, Skin, Zone};
use crate::math::{hash, Aabb, V3};
use crate::models::{
    banded, blend, chequered, colour, cuts, shade, Build, Rgb, STONE, STONE_SIDE, WOOD, WOOD_SIDE,
};
use vy_sdk::m3::Model;

/// How a block of a skin is painted: its top in squares of two colours
/// `cell` wide, and its walls in bands from the top, a `lip` first.
struct Look {
    top: [Rgb; 2],
    cell: f32,
    lip: (f32, Rgb),
    sides: [Rgb; 2],
    band: f32,
}

const GRASS: [Rgb; 2] = [[0x86, 0xD8, 0x70], [0x76, 0xCC, 0x62]];
const GRASS_LIP: Rgb = [0x52, 0xA8, 0x50];

fn look(skin: Skin) -> Look {
    match skin {
        Skin::Grass => Look {
            top: GRASS,
            cell: 1.0,
            lip: (0.3, GRASS_LIP),
            sides: [[0xAE, 0x7E, 0x54], [0x9A, 0x6C, 0x48]],
            band: 0.65,
        },
        Skin::Terrace => Look {
            top: GRASS,
            cell: 1.0,
            lip: (0.25, GRASS_LIP),
            sides: [[0xC2, 0xBC, 0xB0], [0xAE, 0xA8, 0x9E]],
            band: 0.47,
        },
        Skin::Hedge => Look {
            top: [[0x44, 0xA2, 0x58], [0x3A, 0x96, 0x50]],
            cell: 0.8,
            lip: (0.5, [0x40, 0x9C, 0x54]),
            sides: [[0x30, 0x88, 0x48], [0x38, 0x92, 0x4E]],
            band: 1.5,
        },
        Skin::Stone => Look {
            top: STONE,
            cell: 1.0,
            lip: (0.14, STONE[1]),
            sides: [STONE_SIDE, shade(STONE_SIDE, 0.92)],
            band: 0.6,
        },
        Skin::Wood => Look {
            top: WOOD,
            cell: 0.5,
            lip: (0.12, WOOD[1]),
            sides: [WOOD_SIDE, shade(WOOD_SIDE, 0.88)],
            band: 0.5,
        },
        Skin::Crate => Look {
            top: [[0x3E, 0x9E, 0xA6], [0x38, 0x94, 0x9C]],
            cell: 0.5,
            lip: (0.14, [0x2C, 0x7C, 0x86]),
            sides: [[0x36, 0x90, 0x98], [0x2E, 0x82, 0x8C]],
            band: 0.25,
        },
        Skin::Parquet => Look {
            top: [[0xD2, 0xAC, 0x80], [0xC6, 0x9E, 0x72]],
            cell: 1.0,
            lip: (0.2, [0x9A, 0x6C, 0x42]),
            sides: [[0x8E, 0x62, 0x3C], [0x84, 0x5A, 0x36]],
            band: 0.5,
        },
        Skin::Plaster => Look {
            top: [[0xF4, 0xEC, 0xDE], [0xF4, 0xEC, 0xDE]],
            cell: 4.0,
            lip: (0.3, [0xFA, 0xF4, 0xEA]),
            sides: [[0xEE, 0xD8, 0xBC], [0xEA, 0xD2, 0xB4]],
            band: 4.0,
        },
        Skin::Books => Look {
            top: [[0xA2, 0x70, 0x46], [0x98, 0x68, 0x40]],
            cell: 1.0,
            lip: (0.12, [0x7E, 0x54, 0x32]),
            sides: [[0xB8, 0x4E, 0x4A], [0x4E, 0x7E, 0xA8]],
            band: 0.46,
        },
        Skin::Cloth => Look {
            top: [[0xEC, 0x7E, 0x6E], [0xE4, 0x72, 0x64]],
            cell: 0.7,
            lip: (0.3, [0xDC, 0x6A, 0x5E]),
            sides: [[0xCE, 0x60, 0x56], [0xC6, 0x5A, 0x50]],
            band: 0.9,
        },
        Skin::Counter => Look {
            top: [[0xEA, 0xEC, 0xF0], [0xDE, 0xE0, 0xE6]],
            cell: 1.0,
            lip: (0.2, [0x5C, 0x60, 0x70]),
            sides: [[0xF6, 0xF2, 0xE8], [0xEC, 0xE6, 0xDA]],
            band: 1.1,
        },
        Skin::Roof => Look {
            top: [[0x72, 0x76, 0x8A], [0x6A, 0x6E, 0x82]],
            cell: 1.0,
            lip: (0.4, [0x94, 0x98, 0xAC]),
            sides: [[0x6A, 0x54, 0x60], [0x60, 0x4C, 0x58]],
            band: 1.8,
        },
        Skin::Snow => Look {
            top: [[0xF4, 0xF7, 0xFC], [0xE2, 0xEA, 0xF6]],
            cell: 1.0,
            lip: (0.4, [0xDA, 0xE4, 0xF4]),
            sides: [[0x90, 0x94, 0xA8], [0x80, 0x84, 0x9A]],
            band: 1.1,
        },
        Skin::Sand => Look {
            top: [[0xF2, 0xDC, 0xA4], [0xEA, 0xD2, 0x96]],
            cell: 1.0,
            lip: (0.3, [0xE0, 0xC4, 0x86]),
            sides: [[0xD2, 0xB4, 0x78], [0xC6, 0xA8, 0x6E]],
            band: 0.7,
        },
        Skin::Hay => Look {
            top: [[0xF0, 0xC8, 0x52], [0xE6, 0xBC, 0x46]],
            cell: 0.5,
            lip: (0.14, [0xD8, 0xAA, 0x3A]),
            sides: [[0xE2, 0xB6, 0x40], [0xCE, 0xA2, 0x36]],
            band: 0.33,
        },
        Skin::Dirt => Look {
            top: [[0xB8, 0x8C, 0x62], [0xAC, 0x80, 0x58]],
            cell: 1.0,
            lip: (0.3, [0x9A, 0x70, 0x4C]),
            sides: [[0x8E, 0x66, 0x46], [0x82, 0x5C, 0x3E]],
            band: 0.65,
        },
        Skin::Rock => Look {
            top: [[0x8C, 0x7E, 0x78], [0x80, 0x72, 0x6E]],
            cell: 1.0,
            lip: (0.3, [0x74, 0x66, 0x62]),
            sides: [[0x6A, 0x5C, 0x5A], [0x5E, 0x52, 0x52]],
            band: 0.9,
        },
        Skin::Ice => Look {
            top: [[0xD6, 0xF0, 0xFA], [0xC2, 0xE6, 0xF6]],
            cell: 1.0,
            lip: (0.2, [0xF4, 0xFA, 0xFF]),
            sides: [[0x8E, 0xC8, 0xE6], [0x7C, 0xBA, 0xDE]],
            band: 0.5,
        },
        Skin::Track => Look {
            top: [[0x6E, 0x66, 0x64], [0x64, 0x5C, 0x5C]],
            cell: 0.5,
            lip: (0.2, [0x58, 0x50, 0x50]),
            sides: [[0x50, 0x48, 0x4A], [0x48, 0x40, 0x44]],
            band: 0.6,
        },
        Skin::Metal => Look {
            top: [[0xA8, 0xB2, 0xC4], [0x9C, 0xA6, 0xBA]],
            cell: 2.0,
            lip: (0.16, [0xF2, 0xC2, 0x3C]),
            sides: [[0x78, 0x82, 0x98], [0x6C, 0x76, 0x8C]],
            band: 0.8,
        },
        Skin::Belt => Look {
            top: [[0x3A, 0x3C, 0x48], [0x34, 0x36, 0x42]],
            cell: 0.5,
            lip: (0.2, [0xF2, 0xC2, 0x3C]),
            sides: [[0x5A, 0x5E, 0x70], [0x50, 0x54, 0x66]],
            band: 0.6,
        },
        Skin::Only(who) => {
            let c = colour(who);
            Look {
                top: [blend(c, [255; 3], 0.2), blend(c, [255; 3], 0.38)],
                cell: 0.5,
                lip: (0.1, c),
                sides: [shade(c, 0.8), shade(c, 0.7)],
                band: 0.5,
            }
        }
    }
}

/// A top of planks lying across, `wide` each, two colours in turn.
fn planked(b: &mut Build, at: &Aabb, colours: [Rgb; 2], wide: f32) {
    let y = at.max[1];
    let xs = cuts(at.min[0], at.max[0], 3.0);
    for z in cuts(at.min[2], at.max[2], wide).windows(2) {
        let odd = libm::floorf((z[0] + z[1]) / (2.0 * wide)) as i32;
        for x in xs.windows(2) {
            b.quad(
                [
                    [x[0], y, z[0]],
                    [x[1], y, z[0]],
                    [x[1], y, z[1]],
                    [x[0], y, z[1]],
                ],
                [0.0, 1.0, 0.0],
                colours[odd.rem_euclid(2) as usize],
            );
        }
    }
}

/// A block of the course, where it stands; a belt with arrows the way
/// `belt` runs.
pub fn block(block: &Block, belt: Option<[f32; 2]>) -> Model {
    let mut b = Build::new();
    let at = &block.at;
    let look = look(block.skin);
    // A large top in larger squares: a corner costs what it costs.
    let area = (at.max[0] - at.min[0]) * (at.max[2] - at.min[2]);
    let mut cell = look.cell;
    while area / (cell * cell) > 400.0 {
        cell *= 2.0;
    }
    if block.skin == Skin::Wood {
        planked(&mut b, at, look.top, look.cell);
    } else {
        chequered(&mut b, at, look.top, cell);
    }
    banded(&mut b, at, look.lip, look.sides, look.band);
    if let Skin::Only(who) = block.skin {
        // Its dog's paw on it, for the one who has not learnt the
        // colours yet.
        let (cx, cz) = (0.5 * (at.min[0] + at.max[0]), 0.5 * (at.min[2] + at.max[2]));
        let size = 0.9 * (at.max[0] - at.min[0]).min(at.max[2] - at.min[2]).min(2.4);
        b.paw(
            [cx, at.max[1], cz - 0.15 * size],
            size,
            shade(colour(who), 0.7),
        );
        b.side(at, 1, false, shade(colour(who), 0.6));
    }
    if block.skin == Skin::Track {
        // Two rails along it.
        let long = if at.max[0] - at.min[0] >= at.max[2] - at.min[2] {
            0
        } else {
            2
        };
        let across = 2 - long;
        let mid = 0.5 * (at.min[across] + at.max[across]);
        for side in [-0.6f32, 0.6] {
            let mut rail = Aabb {
                min: [0.0, at.max[1], 0.0],
                max: [0.0, at.max[1] + 0.07, 0.0],
            };
            rail.min[long] = at.min[long];
            rail.max[long] = at.max[long];
            rail.min[across] = mid + side - 0.06;
            rail.max[across] = mid + side + 0.06;
            b.slab(
                &rail,
                [0xC8, 0xCC, 0xD8],
                [0x8A, 0x8E, 0x9C],
                [0x8A, 0x8E, 0x9C],
            );
        }
    }
    if let Some(vel) = belt {
        // Arrows the way it runs, a pace apart.
        let along = if vel[1].abs() >= vel[0].abs() { 2 } else { 0 };
        let across = 2 - along;
        let way = if vel[along / 2] >= 0.0 { 1.0 } else { -1.0 };
        let y = at.max[1] + 0.012;
        let (lo, hi) = (at.min[across] + 0.3, at.max[across] - 0.3);
        let mid = 0.5 * (lo + hi);
        let mut n = at.min[along] + 0.6;
        while n < at.max[along] - 0.5 {
            for (edge, inner) in [(lo, mid), (hi, mid)] {
                let p = |a: f32, c: f32| {
                    let mut v = [0.0, y, 0.0];
                    v[along] = n + way * a;
                    v[across] = c;
                    v
                };
                b.quad(
                    [
                        p(-0.25, edge),
                        p(-0.05, edge),
                        p(0.25, inner),
                        p(0.05, inner),
                    ],
                    [0.0, 1.0, 0.0],
                    [0xF2, 0xC2, 0x3C],
                );
            }
            n += 1.0;
        }
    }
    b.model
}

/// A zone of what harms, where it is: the top of the water, or thorns.
pub fn zone(zone: &Zone, water: Rgb, seed: u32) -> Model {
    match zone.harm {
        Harm::Thorns => crate::models::thorns(&zone.at, seed),
        Harm::Water => {
            let mut b = Build::new();
            b.side(&zone.at, 1, true, water);
            b.model
        }
        // Molten rock: it glows, darker where it has a skin.
        Harm::Lava => {
            let mut b = Build::new();
            chequered(
                &mut b,
                &zone.at,
                [[0xFF, 0x8A, 0x22], [0xE8, 0x54, 0x1C]],
                1.5,
            );
            b.model
        }
        // A stove: black glass, and its rings glowing.
        Harm::Heat => {
            let mut b = Build::new();
            let at = &zone.at;
            chequered(&mut b, at, [[0x26, 0x26, 0x2E], [0x2C, 0x2C, 0x36]], 3.0);
            let y = at.max[1];
            for x in cuts(at.min[0] + 1.0, at.max[0] - 1.0, 2.4).windows(2) {
                for z in cuts(at.min[2] + 0.6, at.max[2] - 0.6, 2.4).windows(2) {
                    let (cx, cz) = (0.5 * (x[0] + x[1]), 0.5 * (z[0] + z[1]));
                    let r = 0.42 * (x[1] - x[0]).min(z[1] - z[0]);
                    b.disc(
                        [cx, y, cz],
                        r,
                        0.012,
                        14,
                        [0xFF, 0x5A, 0x2A],
                        [0xFF, 0x5A, 0x2A],
                    );
                    b.disc(
                        [cx, y + 0.012, cz],
                        r * 0.62,
                        0.004,
                        14,
                        [0xFF, 0x9A, 0x3A],
                        [0xFF, 0x9A, 0x3A],
                    );
                }
            }
            b.model
        }
    }
}

/// A tree with a round crown, standing on `at`.
fn tree(b: &mut Build, at: V3, size: f32, seed: u32) {
    let tall = 0.9 * size;
    b.disc(
        at,
        0.09 * size,
        tall,
        7,
        [0x8E, 0x62, 0x40],
        [0x7A, 0x52, 0x34],
    );
    let leaf: Rgb = if hash(seed).is_multiple_of(4) {
        [0xF2, 0x9A, 0xBE]
    } else {
        [0x4C, 0xB0, 0x6A]
    };
    let r = 0.5 * size;
    b.lump(
        [at[0], at[1] + tall + r * 0.5, at[2]],
        [r, r * 0.9, r],
        leaf,
    );
    b.lump(
        [at[0] + 0.5 * r, at[1] + tall + r * 0.1, at[2] + 0.3 * r],
        [r * 0.62; 3],
        shade(leaf, 0.9),
    );
    b.lump(
        [at[0] - 0.45 * r, at[1] + tall + r * 0.25, at[2] - 0.35 * r],
        [r * 0.55; 3],
        shade(leaf, 1.06),
    );
}

/// A pine in snow.
fn pine(b: &mut Build, at: V3, size: f32) {
    b.disc(
        at,
        0.1 * size,
        0.5 * size,
        6,
        [0x7A, 0x52, 0x34],
        [0x6A, 0x46, 0x2C],
    );
    for (n, (y, r)) in [(0.35, 0.62), (0.8, 0.5), (1.25, 0.36)]
        .into_iter()
        .enumerate()
    {
        let green = shade([0x3C, 0x8A, 0x62], 1.0 + 0.08 * n as f32);
        b.cone(
            [at[0], at[1] + y * size, at[2]],
            r * size,
            0.85 * size,
            7,
            green,
            [0xF4, 0xF8, 0xFF],
        );
    }
}

/// A cottage, its door towards the eye.
fn house(b: &mut Build, at: V3, size: f32) {
    let (w, h, d) = (size, 0.8 * size, 0.7 * size);
    let body = Aabb {
        min: [at[0] - w, at[1], at[2] - d],
        max: [at[0] + w, at[1] + h, at[2] + d],
    };
    let wall = [0xD8, 0x4A, 0x40];
    banded(
        b,
        &body,
        (0.3, [0xF8, 0xF4, 0xEC]),
        [wall, shade(wall, 0.94)],
        0.5,
    );
    let roof = [0x4A, 0x4E, 0x62];
    let (eave, ridge) = (at[1] + h - 0.1, at[1] + h + 0.75 * size);
    let ex = w + 0.4;
    for side in [-1.0f32, 1.0] {
        b.quad(
            [
                [at[0] + side * ex, eave, body.min[2] - 0.4],
                [at[0], ridge, body.min[2] - 0.4],
                [at[0], ridge, body.max[2] + 0.4],
                [at[0] + side * ex, eave, body.max[2] + 0.4],
            ],
            [side * 0.6, 0.8, 0.0],
            if side < 0.0 { roof } else { shade(roof, 0.9) },
        );
    }
    b.tri(
        [
            [body.min[0], at[1] + h, body.min[2]],
            [body.max[0], at[1] + h, body.min[2]],
            [at[0], ridge - 0.15, body.min[2]],
        ],
        [0.0, 0.0, -1.0],
        wall,
    );
}

/// A lamp post: the post; its light is in [`glow`].
fn lamp_post(b: &mut Build, at: V3) {
    b.disc(at, 0.07, 2.6, 6, [0x3C, 0x40, 0x52], [0x30, 0x34, 0x44]);
    b.disc(
        [at[0], at[1] + 2.6, at[2]],
        0.22,
        0.08,
        8,
        [0x30, 0x34, 0x44],
        [0x30, 0x34, 0x44],
    );
}

/// A house in a town: `size` wide, from far below up to `at`.
fn tower(b: &mut Build, at: V3, size: f32) {
    let body = Aabb {
        min: [at[0] - size / 2.0, -27.0, at[2] - size / 2.0],
        max: [at[0] + size / 2.0, at[1], at[2] + size / 2.0],
    };
    let look = look(Skin::Roof);
    b.side(&body, 1, true, look.top[0]);
    banded(b, &body, look.lip, look.sides, 3.6);
}

/// A boat lying at `at` on the water.
fn boat(b: &mut Build, at: V3, size: f32) {
    b.round(
        [at[0], at[1] + 0.35 * size, at[2]],
        [1.1 * size, 0.45 * size, 2.4 * size],
        0.4 * size,
        |p, _| {
            if p[1] > 0.15 * size {
                [0xF4, 0xEE, 0xE0]
            } else {
                [0xB8, 0x4A, 0x40]
            }
        },
    );
    let cabin = Aabb {
        min: [at[0] - 0.6 * size, at[1] + 0.8 * size, at[2] - 1.2 * size],
        max: [at[0] + 0.6 * size, at[1] + 1.6 * size, at[2] + 0.1 * size],
    };
    b.slab(
        &cabin,
        [0x3E, 0x62, 0x8E],
        [0xF8, 0xF4, 0xEC],
        [0xF8, 0xF4, 0xEC],
    );
}

/// A lighthouse in red and white.
fn lighthouse(b: &mut Build, at: V3) {
    for n in 0..5 {
        let c = if n % 2 == 0 {
            [0xF6, 0xF2, 0xEA]
        } else {
            [0xD8, 0x48, 0x40]
        };
        let r = 1.9 - 0.2 * n as f32;
        b.disc([at[0], at[1] + 2.2 * n as f32, at[2]], r, 2.2, 12, c, c);
    }
    b.disc(
        [at[0], at[1] + 11.0, at[2]],
        1.4,
        0.3,
        12,
        [0x3C, 0x40, 0x52],
        [0x3C, 0x40, 0x52],
    );
    b.cone(
        [at[0], at[1] + 12.6, at[2]],
        1.3,
        1.2,
        12,
        [0xD8, 0x48, 0x40],
        [0xD8, 0x48, 0x40],
    );
}

/// A mountain far off, with snow on its top.
fn peak(b: &mut Build, at: V3, size: f32) {
    b.cone(
        at,
        size,
        1.5 * size,
        9,
        [0x9C, 0xA4, 0xBC],
        [0xFF, 0xFF, 0xFF],
    );
    b.cone(
        [at[0] + 0.5 * size, at[1], at[2] + 0.3 * size],
        0.7 * size,
        0.9 * size,
        7,
        [0x8E, 0x96, 0xB0],
        [0xF4, 0xF8, 0xFF],
    );
}

/// A tent or a parasol in stripes: a pole, and a cone on it.
fn tent(b: &mut Build, at: V3, size: f32, seed: u32) {
    let tall = 0.9 * size;
    b.disc(
        at,
        0.05 * size,
        tall,
        6,
        [0xEE, 0xE8, 0xDC],
        [0xD8, 0xD2, 0xC8],
    );
    let colours: [Rgb; 3] = [[0xE8, 0x4E, 0x48], [0x3E, 0x9C, 0xDA], [0xF2, 0xB8, 0x30]];
    let c = colours[(hash(seed) % 3) as usize];
    let sides = 12;
    let (base, r, h) = ([at[0], at[1] + tall, at[2]], 0.5 * size, 0.45 * size);
    for k in 0..sides {
        let a0 = core::f32::consts::TAU * k as f32 / sides as f32;
        let a1 = core::f32::consts::TAU * (k + 1) as f32 / sides as f32;
        let p = |a: f32| {
            [
                base[0] + libm::sinf(a) * r,
                base[1],
                base[2] + libm::cosf(a) * r,
            ]
        };
        let am = 0.5 * (a0 + a1);
        let n = [libm::sinf(am), r / h, libm::cosf(am)];
        let stripe = if k % 2 == 0 { c } else { [0xFA, 0xF6, 0xEE] };
        b.tri([p(a0), p(a1), [base[0], base[1] + h, base[2]]], n, stripe);
        // And its underside, for the eye that looks up under it.
        b.tri(
            [p(a1), p(a0), [base[0], base[1] + h, base[2]]],
            [-n[0], -n[1], -n[2]],
            shade(stripe, 0.7),
        );
    }
}

/// What stands around a course, one model for each: where it stands.
pub fn prop(prop: &Prop, seed: u32) -> Model {
    let mut b = Build::new();
    match prop.kind {
        PropKind::Tree => tree(&mut b, prop.at, prop.size, seed),
        PropKind::Pine => pine(&mut b, prop.at, prop.size),
        PropKind::House => house(&mut b, prop.at, prop.size),
        PropKind::Lamp => lamp_post(&mut b, prop.at),
        PropKind::Tower => tower(&mut b, prop.at, prop.size),
        PropKind::Boat => boat(&mut b, prop.at, prop.size),
        PropKind::Lighthouse => lighthouse(&mut b, prop.at),
        PropKind::Peak => peak(&mut b, prop.at, prop.size),
        PropKind::Tent => tent(&mut b, prop.at, prop.size, seed),
        // A window is light only.
        PropKind::Window => {}
    }
    b.model
}

/// Windows on the walls of `body` that face the eye and the sides, some
/// of them lit, from under its top downwards.
fn lit_windows(b: &mut Build, body: &Aabb, floors: u32, seed: u32) {
    let warm = [0xFF, 0xD8, 0x7A];
    let cool = [0xBC, 0xD8, 0xFF];
    let mut n = seed;
    for floor in 0..floors {
        let top = body.max[1] - 1.0 - 1.8 * floor as f32;
        // The wall towards the eye.
        for x in cuts(body.min[0] + 0.5, body.max[0] - 0.5, 1.5).windows(2) {
            n += 1;
            if x[1] - x[0] < 1.0 || hash(n) % 5 < 2 {
                continue;
            }
            let c = if hash(n + 99).is_multiple_of(3) {
                cool
            } else {
                warm
            };
            let z = body.min[2] - 0.03;
            b.quad(
                [
                    [x[0] + 0.3, top - 0.9, z],
                    [x[1] - 0.3, top - 0.9, z],
                    [x[1] - 0.3, top, z],
                    [x[0] + 0.3, top, z],
                ],
                [0.0, 0.0, -1.0],
                c,
            );
        }
        // And those towards the sides.
        for (wall, out) in [(body.min[0] - 0.03, -1.0), (body.max[0] + 0.03, 1.0)] {
            for z in cuts(body.min[2] + 0.5, body.max[2] - 0.5, 1.5).windows(2) {
                n += 1;
                if z[1] - z[0] < 1.0 || hash(n) % 5 < 3 {
                    continue;
                }
                let c = if hash(n + 99).is_multiple_of(3) {
                    cool
                } else {
                    warm
                };
                b.quad(
                    [
                        [wall, top - 0.9, z[0] + 0.3],
                        [wall, top - 0.9, z[1] - 0.3],
                        [wall, top, z[1] - 0.3],
                        [wall, top, z[0] + 0.3],
                    ],
                    [out, 0.0, 0.0],
                    c,
                );
            }
        }
    }
}

/// Everything in `course` that gives light, as one model drawn without
/// light on it: lamps, windows, the lighthouse's lantern. Empty when the
/// course has none.
pub fn glow(course: &Course) -> Model {
    let mut b = Build::new();
    let seed = u32::from(course.number) * 3_001;
    for (i, block) in course.blocks.iter().enumerate() {
        if block.skin == Skin::Roof {
            lit_windows(&mut b, &block.at, 3, seed + 101 * i as u32);
        }
    }
    for (i, prop) in course.props.iter().enumerate() {
        let at = prop.at;
        match prop.kind {
            PropKind::Lamp => {
                b.lump(
                    [at[0], at[1] + 2.44, at[2]],
                    [0.26, 0.16, 0.26],
                    [0xFF, 0xE2, 0x9A],
                );
            }
            PropKind::Lighthouse => {
                b.disc(
                    [at[0], at[1] + 11.3, at[2]],
                    1.0,
                    1.2,
                    12,
                    [0xFF, 0xEC, 0xA8],
                    [0xFF, 0xEC, 0xA8],
                );
            }
            PropKind::Tower => {
                let body = Aabb {
                    min: [at[0] - prop.size / 2.0, -27.0, at[2] - prop.size / 2.0],
                    max: [at[0] + prop.size / 2.0, at[1], at[2] + prop.size / 2.0],
                };
                lit_windows(&mut b, &body, 5, seed + 211 * i as u32);
            }
            PropKind::House => {
                for side in [-0.5f32, 0.5] {
                    let (x, y, z) = (
                        at[0] + side * prop.size,
                        at[1] + 0.3 * prop.size,
                        at[2] - 0.7 * prop.size - 0.03,
                    );
                    b.quad(
                        [
                            [x - 0.5, y, z],
                            [x + 0.5, y, z],
                            [x + 0.5, y + 1.0, z],
                            [x - 0.5, y + 1.0, z],
                        ],
                        [0.0, 0.0, -1.0],
                        [0xFF, 0xE2, 0x9A],
                    );
                }
            }
            PropKind::Window => {
                // On the wall at its x, facing the middle of the room:
                // the evening outside, and its frame.
                let out = if at[0] < 0.0 { 1.0 } else { -1.0 };
                let x = at[0] + 0.03 * out;
                let half = prop.size / 2.0;
                let pane =
                    |b: &mut Build, z0: f32, z1: f32, y0: f32, y1: f32, c: Rgb, lift: f32| {
                        let x = x + lift * out;
                        b.quad(
                            [[x, y0, z0], [x, y0, z1], [x, y1, z1], [x, y1, z0]],
                            [out, 0.0, 0.0],
                            c,
                        );
                    };
                pane(
                    &mut b,
                    at[2] - half - 0.12,
                    at[2] + half + 0.12,
                    at[1] - 0.92,
                    at[1] + 0.92,
                    [0xFA, 0xF6, 0xEE],
                    0.0,
                );
                pane(
                    &mut b,
                    at[2] - half,
                    at[2] - 0.05,
                    at[1] - 0.8,
                    at[1] + 0.8,
                    [0x6E, 0x86, 0xD8],
                    0.01,
                );
                pane(
                    &mut b,
                    at[2] + 0.05,
                    at[2] + half,
                    at[1] - 0.8,
                    at[1] + 0.8,
                    [0x7C, 0x92, 0xE0],
                    0.01,
                );
            }
            _ => {}
        }
    }
    b.model
}
