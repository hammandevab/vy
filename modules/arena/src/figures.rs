//! The agents: six figures, three to a side, and two to each of the five
//! factions (Arena 24), each part of their bodies sculpted
//! (`res/make_figures.py`) and kept in `res/figurer.vyf`.
//!
//! The file holds each shape once, its corners with what each is made of
//! (its stuff) and how much of the sky's light reaches it there; the page
//! colours a shape for the agent who wears it ([`PALETTES`]). A shape is
//! in metres in its part's frame as the rig hangs it (`rig.rs`, the
//! parts are `models::part`): a limb is the right one, and the left is it
//! mirrored; the hand is a left hand, and the right is it mirrored.

use vy_sdk::m3::Model;

type Rgb = [u8; 3];

static PACK: &[u8] = include_bytes!("../res/figurer.vyf");

/// How many agents there are: the blue side's three, the red's, and
/// then each faction's two, in the order of `arena_rules::faction`.
pub const AGENTS: usize = 2 * TO_A_SIDE + FACTIONS * TO_A_FACTION;
/// Of them, to a side.
pub const TO_A_SIDE: usize = 3;
/// The factions that have agents of their own, and to each.
const FACTIONS: usize = arena_rules::faction::COUNT as usize;
pub const TO_A_FACTION: usize = 2;

/// What a corner of a figure is made of (`res/make_figures.py`).
pub mod stuff {
    pub const SKIN: usize = 0;
    pub const LIP: usize = 1;
    pub const EYE: usize = 2;
    pub const IRIS: usize = 3;
    pub const HAIR: usize = 4;
    pub const BROW: usize = 5;
    pub const SHIRT: usize = 6;
    pub const LEGS: usize = 7;
    pub const VEST: usize = 8;
    pub const POUCH: usize = 9;
    pub const STRAP: usize = 10;
    pub const ACCENT: usize = 11;
    pub const GLOVE: usize = 12;
    pub const BOOT: usize = 13;
    pub const SOLE: usize = 14;
    pub const BELT: usize = 15;
    pub const METAL: usize = 16;
    pub const HAT: usize = 17;
    pub const SCARF: usize = 18;
    pub const PAD: usize = 19;
    pub const LENS: usize = 20;
    pub const SHELL: usize = 21;
    pub const DARK: usize = 22;
    pub const LACE: usize = 23;
    pub const SCARF2: usize = 24;
    pub const SKIN_DEEP: usize = 25;
    pub const STUFFS: usize = 26;
}

/// What an agent wears, in the colours that differ from one to another.
struct Wear {
    skin: Rgb,
    hair: Rgb,
    iris: Rgb,
    shirt: Rgb,
    legs: Rgb,
    vest: Rgb,
    pouch: Rgb,
    strap: Rgb,
    accent: Rgb,
    glove: Rgb,
    boot: Rgb,
    belt: Rgb,
    hat: Rgb,
    scarf: Rgb,
    scarf2: Rgb,
    pad: Rgb,
    shell: Rgb,
}

/// `c` times `k` hundredths, each channel.
const fn part_of(c: Rgb, k: [u16; 3]) -> Rgb {
    [
        (c[0] as u16 * k[0] / 100) as u8,
        (c[1] as u16 * k[1] / 100) as u8,
        (c[2] as u16 * k[2] / 100) as u8,
    ]
}

/// The colour of each stuff for an agent who wears `w`.
const fn palette(w: Wear) -> [Rgb; stuff::STUFFS] {
    use stuff::*;
    let mut p = [[0u8; 3]; STUFFS];
    p[SKIN] = w.skin;
    p[LIP] = part_of(w.skin, [84, 66, 68]);
    p[EYE] = [214, 208, 200];
    p[IRIS] = w.iris;
    p[HAIR] = w.hair;
    p[BROW] = part_of(w.hair, [90, 90, 90]);
    p[SHIRT] = w.shirt;
    p[LEGS] = w.legs;
    p[VEST] = w.vest;
    p[POUCH] = w.pouch;
    p[STRAP] = w.strap;
    p[ACCENT] = w.accent;
    p[GLOVE] = w.glove;
    p[BOOT] = w.boot;
    p[SOLE] = [24, 22, 20];
    p[BELT] = w.belt;
    p[METAL] = [150, 152, 156];
    p[HAT] = w.hat;
    p[SCARF] = w.scarf;
    p[PAD] = w.pad;
    p[LENS] = [18, 22, 28];
    p[SHELL] = w.shell;
    p[DARK] = [28, 28, 30];
    p[LACE] = [40, 36, 32];
    p[SCARF2] = w.scarf2;
    p[SKIN_DEEP] = part_of(w.skin, [45, 40, 40]);
    p
}

/// `p` with stuff `s` coloured `c`, for each of `with`: what a faction
/// wears that the others do not (metal that is not steel, a lens that
/// shines).
const fn with(mut p: [Rgb; stuff::STUFFS], with: &[(usize, Rgb)]) -> [Rgb; stuff::STUFFS] {
    let mut k = 0;
    while k < with.len() {
        p[with[k].0] = with[k].1;
        k += 1;
    }
    p
}

const BLUE_ACCENT: Rgb = [64, 116, 206];
const RED_ACCENT: Rgb = [184, 50, 40];

/// The six agents' colours: on the blue side one in a plate carrier
/// with a headset, one in a beanie and a softshell with a pack, one in
/// a cap and a light vest; on the red side one in a knit cap and a
/// chest rig with a scarf, one with a scarf wound about his head and a
/// belt of cartridges, one shaved and bearded in an open vest. Then the
/// factions': the infiltrators in black, their goggles' lenses green; the
/// barbarians in leather and fur, painted; the mages in robes of purple
/// and of blue, runes on them; the chemists in suits of yellow and of
/// white; the cyborgs in plates of white and of gunmetal, their lights
/// blue and red.
pub const PALETTES: [[Rgb; stuff::STUFFS]; AGENTS] = [
    palette(Wear {
        skin: [198, 150, 116],
        hair: [46, 34, 26],
        iris: [58, 84, 110],
        shirt: [50, 68, 112],
        legs: [42, 54, 84],
        vest: [36, 40, 48],
        pouch: [46, 52, 62],
        strap: [30, 32, 36],
        accent: BLUE_ACCENT,
        glove: [56, 58, 62],
        boot: [34, 32, 30],
        belt: [28, 28, 30],
        hat: [36, 38, 42],
        scarf: [60, 62, 66],
        scarf2: [44, 46, 50],
        pad: [42, 44, 48],
        shell: [38, 42, 50],
    }),
    palette(Wear {
        skin: [124, 86, 62],
        hair: [22, 18, 16],
        iris: [40, 30, 24],
        shirt: [66, 76, 94],
        legs: [54, 60, 72],
        vest: [40, 44, 52],
        pouch: [52, 56, 64],
        strap: [32, 34, 38],
        accent: BLUE_ACCENT,
        glove: [48, 50, 54],
        boot: [38, 34, 30],
        belt: [28, 28, 30],
        hat: [34, 36, 40],
        scarf: [60, 62, 66],
        scarf2: [44, 46, 50],
        pad: [42, 44, 48],
        shell: [38, 42, 50],
    }),
    palette(Wear {
        skin: [226, 184, 152],
        hair: [104, 76, 48],
        iris: [70, 96, 80],
        shirt: [58, 78, 120],
        legs: [78, 82, 90],
        vest: [72, 82, 102],
        pouch: [60, 70, 88],
        strap: [34, 36, 40],
        accent: BLUE_ACCENT,
        glove: [60, 62, 66],
        boot: [46, 40, 34],
        belt: [28, 28, 30],
        hat: [40, 54, 90],
        scarf: [60, 62, 66],
        scarf2: [44, 46, 50],
        pad: [46, 48, 52],
        shell: [38, 42, 50],
    }),
    palette(Wear {
        skin: [198, 150, 116],
        hair: [52, 36, 26],
        iris: [58, 40, 28],
        shirt: [150, 74, 54],
        legs: [140, 120, 88],
        vest: [104, 88, 62],
        pouch: [118, 100, 70],
        strap: [78, 62, 44],
        accent: RED_ACCENT,
        glove: [96, 74, 52],
        boot: [74, 54, 38],
        belt: [64, 48, 32],
        hat: [176, 42, 36],
        scarf: [184, 50, 40],
        scarf2: [140, 36, 30],
        pad: [70, 60, 48],
        shell: [120, 96, 66],
    }),
    palette(Wear {
        skin: [160, 112, 80],
        hair: [30, 24, 20],
        iris: [44, 32, 24],
        shirt: [176, 160, 128],
        legs: [118, 104, 82],
        vest: [98, 82, 58],
        pouch: [108, 92, 66],
        strap: [82, 64, 44],
        accent: RED_ACCENT,
        glove: [80, 66, 50],
        boot: [74, 54, 38],
        belt: [64, 48, 32],
        hat: [176, 42, 36],
        scarf: [196, 184, 160],
        scarf2: [146, 66, 52],
        pad: [70, 60, 48],
        shell: [120, 96, 66],
    }),
    palette(Wear {
        skin: [214, 170, 138],
        hair: [60, 42, 30],
        iris: [60, 80, 96],
        shirt: [118, 112, 100],
        legs: [84, 80, 70],
        vest: [96, 84, 62],
        pouch: [110, 96, 70],
        strap: [70, 56, 40],
        accent: RED_ACCENT,
        glove: [40, 38, 36],
        boot: [74, 54, 38],
        belt: [64, 48, 32],
        hat: [176, 42, 36],
        scarf: [96, 92, 84],
        scarf2: [70, 66, 60],
        pad: [70, 60, 48],
        shell: [120, 96, 66],
    }),
    // The infiltrators.
    with(
        palette(Wear {
            skin: [204, 160, 128],
            hair: [30, 26, 24],
            iris: [60, 80, 100],
            shirt: [34, 36, 42],
            legs: [30, 32, 38],
            vest: [22, 24, 28],
            pouch: [40, 42, 48],
            strap: [20, 20, 22],
            accent: [46, 160, 150],
            glove: [24, 24, 26],
            boot: [22, 22, 24],
            belt: [24, 24, 26],
            hat: [26, 27, 30],
            scarf: [40, 42, 46],
            scarf2: [30, 32, 36],
            pad: [36, 38, 42],
            shell: [36, 38, 44],
        }),
        &[
            (stuff::LENS, [70, 230, 140]),
            (stuff::METAL, [96, 100, 106]),
        ],
    ),
    with(
        palette(Wear {
            skin: [150, 108, 80],
            hair: [20, 18, 16],
            iris: [40, 30, 24],
            shirt: [40, 42, 50],
            legs: [34, 36, 42],
            vest: [24, 26, 30],
            pouch: [44, 46, 52],
            strap: [20, 20, 22],
            accent: [46, 160, 150],
            glove: [26, 26, 28],
            boot: [22, 22, 24],
            belt: [24, 24, 26],
            hat: [46, 50, 58],
            scarf: [40, 42, 46],
            scarf2: [28, 30, 34],
            pad: [36, 38, 42],
            shell: [36, 38, 44],
        }),
        &[
            (stuff::LENS, [70, 230, 140]),
            (stuff::METAL, [96, 100, 106]),
        ],
    ),
    // The barbarians.
    with(
        palette(Wear {
            skin: [196, 146, 108],
            hair: [150, 82, 42],
            iris: [70, 110, 90],
            shirt: [120, 90, 60],
            legs: [92, 70, 50],
            vest: [80, 60, 40],
            pouch: [104, 80, 54],
            strap: [86, 58, 36],
            accent: [168, 38, 32],
            glove: [90, 66, 44],
            boot: [70, 50, 34],
            belt: [60, 42, 28],
            hat: [90, 64, 40],
            scarf: [126, 110, 92],
            scarf2: [96, 80, 60],
            pad: [222, 210, 184],
            shell: [120, 96, 66],
        }),
        &[(stuff::METAL, [138, 120, 92])],
    ),
    with(
        palette(Wear {
            skin: [160, 112, 78],
            hair: [40, 30, 24],
            iris: [44, 32, 24],
            shirt: [120, 90, 60],
            legs: [78, 60, 44],
            vest: [80, 60, 40],
            pouch: [96, 74, 50],
            strap: [74, 50, 32],
            accent: [44, 74, 156],
            glove: [84, 60, 40],
            boot: [64, 46, 32],
            belt: [56, 40, 26],
            hat: [96, 70, 46],
            scarf: [92, 74, 58],
            scarf2: [80, 64, 48],
            pad: [216, 204, 176],
            shell: [120, 96, 66],
        }),
        &[(stuff::METAL, [138, 120, 92])],
    ),
    // The mages.
    with(
        palette(Wear {
            skin: [214, 176, 146],
            hair: [128, 118, 108],
            iris: [90, 70, 140],
            shirt: [62, 44, 108],
            legs: [44, 36, 64],
            vest: [50, 40, 80],
            pouch: [70, 56, 40],
            strap: [60, 46, 30],
            accent: [90, 214, 236],
            glove: [52, 40, 84],
            boot: [48, 36, 28],
            belt: [60, 46, 30],
            hat: [62, 44, 108],
            scarf: [172, 140, 60],
            scarf2: [204, 172, 82],
            pad: [70, 60, 48],
            shell: [120, 96, 66],
        }),
        &[(stuff::METAL, [196, 166, 92])],
    ),
    with(
        palette(Wear {
            skin: [126, 88, 62],
            hair: [228, 224, 218],
            iris: [44, 32, 24],
            shirt: [32, 56, 104],
            legs: [30, 40, 66],
            vest: [36, 50, 84],
            pouch: [70, 56, 40],
            strap: [60, 46, 30],
            accent: [244, 176, 64],
            glove: [34, 48, 86],
            boot: [48, 36, 28],
            belt: [60, 46, 30],
            hat: [32, 56, 104],
            scarf: [142, 40, 52],
            scarf2: [196, 164, 74],
            pad: [70, 60, 48],
            shell: [120, 96, 66],
        }),
        &[(stuff::METAL, [196, 166, 92])],
    ),
    // The chemists.
    with(
        palette(Wear {
            skin: [206, 164, 130],
            hair: [70, 50, 36],
            iris: [58, 84, 110],
            shirt: [204, 178, 52],
            legs: [180, 156, 46],
            vest: [150, 130, 40],
            pouch: [70, 72, 64],
            strap: [40, 40, 40],
            accent: [120, 200, 60],
            glove: [36, 40, 36],
            boot: [36, 40, 36],
            belt: [40, 40, 40],
            hat: [190, 166, 50],
            scarf: [60, 62, 66],
            scarf2: [44, 46, 50],
            pad: [46, 48, 52],
            shell: [38, 42, 50],
        }),
        &[
            (stuff::METAL, [184, 188, 180]),
            (stuff::LENS, [120, 170, 130]),
        ],
    ),
    with(
        palette(Wear {
            skin: [176, 128, 96],
            hair: [30, 24, 20],
            iris: [40, 30, 24],
            shirt: [214, 214, 206],
            legs: [190, 190, 182],
            vest: [170, 170, 164],
            pouch: [70, 72, 64],
            strap: [44, 44, 44],
            accent: [232, 120, 40],
            glove: [56, 80, 56],
            boot: [40, 44, 40],
            belt: [44, 44, 44],
            hat: [204, 204, 196],
            scarf: [60, 62, 66],
            scarf2: [44, 46, 50],
            pad: [46, 48, 52],
            shell: [38, 42, 50],
        }),
        &[
            (stuff::METAL, [170, 120, 60]),
            (stuff::LENS, [120, 170, 130]),
        ],
    ),
    // The cyborgs.
    with(
        palette(Wear {
            skin: [190, 150, 124],
            hair: [40, 40, 44],
            iris: [58, 84, 110],
            shirt: [40, 44, 52],
            legs: [44, 48, 56],
            vest: [36, 40, 46],
            pouch: [56, 60, 68],
            strap: [30, 32, 36],
            accent: [60, 200, 255],
            glove: [92, 96, 102],
            boot: [40, 42, 46],
            belt: [36, 38, 42],
            hat: [40, 44, 52],
            scarf: [60, 62, 66],
            scarf2: [44, 46, 50],
            pad: [50, 54, 60],
            shell: [184, 190, 198],
        }),
        &[
            (stuff::METAL, [110, 116, 124]),
            (stuff::LENS, [90, 224, 255]),
        ],
    ),
    with(
        palette(Wear {
            skin: [132, 96, 74],
            hair: [30, 30, 32],
            iris: [40, 30, 24],
            shirt: [34, 36, 40],
            legs: [38, 40, 44],
            vest: [30, 32, 36],
            pouch: [50, 52, 58],
            strap: [26, 26, 28],
            accent: [255, 74, 54],
            glove: [74, 78, 86],
            boot: [34, 36, 40],
            belt: [32, 34, 38],
            hat: [34, 36, 40],
            scarf: [60, 62, 66],
            scarf2: [44, 46, 50],
            pad: [46, 48, 52],
            shell: [72, 76, 84],
        }),
        &[
            (stuff::METAL, [120, 124, 130]),
            (stuff::LENS, [255, 84, 60]),
        ],
    ),
];

/// The file's head: how many shapes, agents and parts, and the table of
/// which shape each agent's part is.
struct Head {
    shapes: usize,
    agents: usize,
    parts: usize,
}

fn head() -> Head {
    assert_eq!(&PACK[..4], b"VYF2", "res/figurer.vyf is not a figures file");
    Head {
        shapes: usize::from(PACK[4]),
        agents: usize::from(PACK[5]),
        parts: usize::from(PACK[6]),
    }
}

/// The bytes of one corner: position, normal, image coordinate, stuff
/// and light.
const CORNER: usize = 6 + 2 + 4 + 2;

/// Which shape agent `agent` wears as part `part`, if any: as it is seen
/// near. The file holds each shape twice, near and from far off, the far
/// ones after all the near ones in the same order (`far_of`).
pub fn shape_of(agent: usize, part: usize) -> Option<usize> {
    let h = head();
    if agent >= h.agents || part >= h.parts {
        return None;
    }
    let s = PACK[7 + agent * h.parts + part];
    (usize::from(s) < h.shapes / 2).then_some(usize::from(s))
}

/// Shape `k`, seen near, as it is seen from far off: thinned to a fifth
/// or so (`res/make_figures.py`, granskning 0087, fynd 1).
pub fn far_of(k: usize) -> usize {
    k + head().shapes / 2
}

/// Where shape `k` begins in the file, and its corners and triangles.
fn find(k: usize) -> (usize, usize, usize) {
    let h = head();
    let mut at = 7 + h.agents * h.parts;
    for i in 0..h.shapes {
        let nv = usize::from(u16::from_le_bytes([PACK[at], PACK[at + 1]]));
        let nt = usize::from(u16::from_le_bytes([PACK[at + 2], PACK[at + 3]]));
        if i == k {
            return (at + 4, nv, nt);
        }
        at += 4 + nv * CORNER + nt * 6;
    }
    panic!("no shape {k} in res/figurer.vyf");
}

fn i16_at(b: &[u8], at: usize) -> f32 {
    f32::from(i16::from_le_bytes([b[at], b[at + 1]]))
}

/// A normal kept as two signed bytes on an octahedron.
fn octahedral(x: i8, y: i8) -> [f32; 3] {
    let (mut x, mut y) = (f32::from(x) / 127.0, f32::from(y) / 127.0);
    let z = 1.0 - x.abs() - y.abs();
    if z < 0.0 {
        let (ox, oy) = (x, y);
        x = (1.0 - oy.abs()) * if ox >= 0.0 { 1.0 } else { -1.0 };
        y = (1.0 - ox.abs()) * if oy >= 0.0 { 1.0 } else { -1.0 };
    }
    let l = libm::sqrtf(x * x + y * y + z * z).max(1e-6);
    [x / l, y / l, z / l]
}

/// Part `part` of agent `agent`, coloured for the agent: an empty model
/// for a part the agent has none of.
pub fn figure(agent: usize, part: usize) -> Model {
    let mut m = Model::new();
    let Some(k) = shape_of(agent, part) else {
        return m;
    };
    let colours = &PALETTES[agent.min(AGENTS - 1)];
    let (at, nv, nt) = find(k);
    for i in 0..nv {
        let c = at + i * CORNER;
        let p = [
            i16_at(PACK, c) / 32768.0,
            i16_at(PACK, c + 2) / 32768.0,
            i16_at(PACK, c + 4) / 32768.0,
        ];
        let n = octahedral(PACK[c + 6] as i8, PACK[c + 7] as i8);
        let uv = [i16_at(PACK, c + 8) / 4096.0, i16_at(PACK, c + 10) / 4096.0];
        let s = usize::from(PACK[c + 12]).min(stuff::STUFFS - 1);
        let light = f32::from(PACK[c + 13]) / 255.0;
        let col = colours[s].map(|v| (f32::from(v) * light + 0.5) as u8);
        m.vertex(p, n, uv, col);
    }
    let t0 = at + nv * CORNER;
    for t in 0..nt {
        let b = t0 + t * 6;
        let idx = |o: usize| u16::from_le_bytes([PACK[b + o], PACK[b + o + 1]]);
        m.triangle(idx(0), idx(2), idx(4));
    }
    m
}

/// Part `part` of agent `agent` as `m3_model` takes it (SPEC-D.5.1),
/// written straight from the file without a `Model` in between: a part
/// is read in the frame it is uploaded in, and the larger ones cost a
/// frame much of its budget the long way (the client normalises the
/// normals, and they are not here). Empty for a part the agent has none
/// of.
pub fn figure_bytes(agent: usize, part: usize, far: bool) -> alloc::vec::Vec<u8> {
    let Some(k) = shape_of(agent, part) else {
        return alloc::vec::Vec::new();
    };
    let k = if far { far_of(k) } else { k };
    let colours = &PALETTES[agent.min(AGENTS - 1)];
    let (at, nv, nt) = find(k);
    let mut out = alloc::vec![0u8; 8 + 36 * nv + 6 * nt];
    out[..4].copy_from_slice(&(nv as u32).to_le_bytes());
    out[4..8].copy_from_slice(&((3 * nt) as u32).to_le_bytes());
    for i in 0..nv {
        let c = at + i * CORNER;
        let (x, y) = (f32::from(PACK[c + 6] as i8), f32::from(PACK[c + 7] as i8));
        let z = 127.0 - x.abs() - y.abs();
        let (x, y) = if z < 0.0 {
            (
                (127.0 - y.abs()) * if x >= 0.0 { 1.0 } else { -1.0 },
                (127.0 - x.abs()) * if y >= 0.0 { 1.0 } else { -1.0 },
            )
        } else {
            (x, y)
        };
        let floats = [
            i16_at(PACK, c) / 32768.0,
            i16_at(PACK, c + 2) / 32768.0,
            i16_at(PACK, c + 4) / 32768.0,
            x,
            y,
            z,
            i16_at(PACK, c + 8) / 4096.0,
            i16_at(PACK, c + 10) / 4096.0,
        ];
        let dst = &mut out[8 + 36 * i..8 + 36 * (i + 1)];
        for (d, v) in dst[..32].chunks_exact_mut(4).zip(floats) {
            d.copy_from_slice(&v.to_le_bytes());
        }
        let s = usize::from(PACK[c + 12]).min(stuff::STUFFS - 1);
        let light = u16::from(PACK[c + 13]);
        for ch in 0..3 {
            dst[32 + ch] = ((u16::from(colours[s][ch]) * light + 127) / 255) as u8;
        }
    }
    let t0 = at + nv * CORNER;
    out[8 + 36 * nv..].copy_from_slice(&PACK[t0..t0 + 6 * nt]);
    out
}

/// Which agent the figure in place `i` of the world's list is, of `side`
/// (0 the blue, 1 the red): the place says which of the side's three.
pub fn agent_of(side: usize, i: usize) -> usize {
    side.min(1) * TO_A_SIDE + i % TO_A_SIDE
}

/// Which agent the figure in place `i` is when its team is of `faction`
/// (`arena_rules::faction`, Arena 24): one of the faction's two, by the
/// place among its team's (the rules seat a team every other place:
/// `i % 2` would give a team one agent only, granskning 0099, fynd 1);
/// of no faction, as [`agent_of`] has it for `side`.
pub fn agent_of_faction(faction: u8, side: usize, i: usize) -> usize {
    let f = usize::from(faction);
    if f >= FACTIONS {
        return agent_of(side, i);
    }
    2 * TO_A_SIDE + f * TO_A_FACTION + (i / 2) % TO_A_FACTION
}

/// The agent drawn in `agent`'s place until its own parts are built: the
/// first of its faction's, or of its side's.
pub fn first_of(agent: usize) -> usize {
    if agent < 2 * TO_A_SIDE {
        agent - agent % TO_A_SIDE
    } else {
        agent - (agent - 2 * TO_A_SIDE) % TO_A_FACTION
    }
}

/// The corners of agent `agent`'s part `part` made of `stuff`, for tests.
#[cfg(test)]
pub fn corners_of(agent: usize, part: usize, stuff: usize) -> alloc::vec::Vec<[f32; 3]> {
    let Some(k) = shape_of(agent, part) else {
        return alloc::vec::Vec::new();
    };
    let (at, nv, _) = find(k);
    (0..nv)
        .filter(|i| usize::from(PACK[at + i * CORNER + 12]) == stuff)
        .map(|i| {
            let c = at + i * CORNER;
            [
                i16_at(PACK, c) / 32768.0,
                i16_at(PACK, c + 2) / 32768.0,
                i16_at(PACK, c + 4) / 32768.0,
            ]
        })
        .collect()
}
