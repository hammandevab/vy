//! How a course looks: the colours of its sky, its sea, its air and its
//! islands. Six courses share a look, and there are four: meadows by
//! day, an evening, a night and a frost.

/// A colour, 8 bits a channel.
pub type Rgb = (u8, u8, u8);

/// The colours of an island: the edge of its top, the top, the darker
/// squares on it, the lip over its sides, the sides, the rock under it.
pub struct Earth {
    /// The edge of the top.
    pub edge: Rgb,
    /// The top; a test looks for it.
    pub top: Rgb,
    /// The darker squares on the top.
    pub tile: Rgb,
    /// The lip over the sides.
    pub lip: Rgb,
    /// The sides.
    pub wall: Rgb,
    /// The rock under it.
    pub rock: Rgb,
}

/// A look.
pub struct Look {
    /// The sky, from the top of the window down to the horizon.
    pub sky_high: Rgb,
    /// See `sky_high`.
    pub sky_low: Rgb,
    /// The sea under the eye; further off it goes over into the air.
    pub sea: Rgb,
    /// The sea far off, under its glitter.
    pub sea_far: Rgb,
    /// What everything fades into with distance: the air over the sea.
    pub haze: Rgb,
    /// The clouds, and their undersides.
    pub cloud: Rgb,
    /// See `cloud`.
    pub cloud_shade: Rgb,
    /// The islands of earth.
    pub earth: Earth,
    /// The crowns of the trees, the dark and the light of them.
    pub leaf: (Rgb, Rgb),
    /// The crowns of the trees in bloom.
    pub bloom: (Rgb, Rgb),
    /// The blades of grass.
    pub blades: [Rgb; 2],
}

/// The looks, in the order the courses come to them.
pub const LOOKS: [Look; 4] = [
    // Meadows by day.
    Look {
        sky_high: (0x74, 0xC4, 0xFF),
        sky_low: (0xDD, 0xF2, 0xFF),
        sea: (0x2E, 0x8A, 0xD4),
        sea_far: (0x86, 0xC6, 0xF0),
        haze: (0xCB, 0xE9, 0xF8),
        cloud: (0xFF, 0xFF, 0xFF),
        cloud_shade: (0xD0, 0xE4, 0xF6),
        earth: Earth {
            edge: (0x8E, 0xE2, 0xBE),
            top: (0x6E, 0xD3, 0xA8),
            tile: (0x60, 0xC6, 0x9A),
            lip: (0x3C, 0xA7, 0x7E),
            wall: (0x6C, 0x70, 0xB2),
            rock: (0x5E, 0x60, 0x96),
        },
        leaf: ((0x2A, 0x90, 0x6C), (0x58, 0xC8, 0x92)),
        bloom: ((0xF0, 0x78, 0xA8), (0xFF, 0xB8, 0xD2)),
        blades: [(0x4C, 0xB8, 0x8C), (0x9C, 0xE8, 0xC4)],
    },
    // An evening: a low sun over a violet sea, dry grass, trees in
    // their autumn.
    Look {
        sky_high: (0x6C, 0x5C, 0xC4),
        sky_low: (0xFF, 0xC4, 0x96),
        sea: (0x5C, 0x50, 0xB0),
        sea_far: (0xE6, 0xA6, 0xA4),
        haze: (0xF4, 0xC2, 0xB0),
        cloud: (0xFF, 0xE4, 0xD4),
        cloud_shade: (0xEE, 0xB4, 0xB0),
        earth: Earth {
            edge: (0xF4, 0xDC, 0x90),
            top: (0xE6, 0xC4, 0x6E),
            tile: (0xDA, 0xB6, 0x60),
            lip: (0xC2, 0x90, 0x3E),
            wall: (0x8C, 0x5E, 0x9C),
            rock: (0x72, 0x4C, 0x88),
        },
        leaf: ((0xC4, 0x56, 0x3A), (0xF0, 0x96, 0x50)),
        bloom: ((0xE8, 0x70, 0x90), (0xFF, 0xB8, 0xC4)),
        blades: [(0xC6, 0x9E, 0x46), (0xF6, 0xE4, 0xA0)],
    },
    // A night: a moon, a dark sea, islands in blue green.
    Look {
        sky_high: (0x10, 0x14, 0x40),
        sky_low: (0x3C, 0x44, 0x90),
        sea: (0x14, 0x22, 0x62),
        sea_far: (0x30, 0x3E, 0x88),
        haze: (0x2E, 0x3A, 0x80),
        cloud: (0x90, 0x9C, 0xDC),
        cloud_shade: (0x60, 0x6C, 0xB4),
        earth: Earth {
            edge: (0x70, 0xCC, 0xC4),
            top: (0x40, 0xA4, 0xA0),
            tile: (0x36, 0x94, 0x92),
            lip: (0x24, 0x78, 0x7C),
            wall: (0x40, 0x42, 0x86),
            rock: (0x30, 0x32, 0x6C),
        },
        leaf: ((0x20, 0x6E, 0x7C), (0x40, 0xA4, 0xAC)),
        bloom: ((0x9C, 0x7C, 0xF0), (0xC8, 0xB4, 0xFF)),
        blades: [(0x2E, 0x8C, 0x8C), (0x80, 0xDC, 0xD4)],
    },
    // A frost: snow on the islands, a pale sea, trees in rime.
    Look {
        sky_high: (0x9C, 0xC8, 0xF0),
        sky_low: (0xF4, 0xFA, 0xFF),
        sea: (0x5E, 0xA8, 0xC8),
        sea_far: (0xC8, 0xE4, 0xF0),
        haze: (0xEA, 0xF3, 0xFA),
        cloud: (0xFF, 0xFF, 0xFF),
        cloud_shade: (0xDA, 0xE6, 0xF2),
        earth: Earth {
            edge: (0xFF, 0xFF, 0xFF),
            top: (0xEC, 0xF3, 0xFC),
            tile: (0xDA, 0xE7, 0xF6),
            lip: (0xB6, 0xCE, 0xE8),
            wall: (0x7E, 0x92, 0xBA),
            rock: (0x66, 0x7A, 0xA6),
        },
        leaf: ((0x2E, 0x72, 0x6E), (0x6E, 0xB2, 0xA6)),
        bloom: ((0xD4, 0xEA, 0xF8), (0xFF, 0xFF, 0xFF)),
        blades: [(0xB2, 0xCA, 0xE2), (0xFF, 0xFF, 0xFF)],
    },
];
