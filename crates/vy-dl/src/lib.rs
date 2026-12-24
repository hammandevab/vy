//! Display list buffer (SPEC appendix C).
//!
//! The module describes, the host draws (SPEC-6.1.1). A `DisplayList` is the
//! byte buffer handed from the tab process to the main process: a flat sequence
//! of opcodes, each with fixed little-endian fields. This crate owns encoding,
//! validation of the limits in SPEC §6 and decoding for the rasterizer.
#![deny(missing_docs)]

use vy_abi::{err, limits, op};

/// One path command (SPEC-C.1.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCmd {
    /// Start a new subpath.
    MoveTo(f32, f32),
    /// Straight segment.
    LineTo(f32, f32),
    /// Quadratic segment with a control point.
    QuadTo {
        /// Control point.
        ctrl: (f32, f32),
        /// End point.
        to: (f32, f32),
    },
    /// Close the current subpath.
    Close,
}

/// Image fit mode for `IMAGE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Fit {
    /// Scale to cover the rectangle, cropping.
    Cover = 0,
    /// Scale to fit inside the rectangle, letterboxing.
    Contain = 1,
    /// Stretch to the rectangle.
    Stretch = 2,
}

/// A decoded opcode.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// Rounded rectangle.
    Rect {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Corner radius.
        radius: f32,
        /// `0xRRGGBBAA`.
        color: u32,
    },
    /// Text run laid out by the host.
    Text {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Wrap width.
        max_w: f32,
        /// Style id from `text_style`.
        style_id: u16,
        /// UTF-8 bytes.
        text: Vec<u8>,
    },
    /// Image resource.
    Image {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Resource index.
        resource_id: u16,
        /// Fit mode.
        fit: u8,
    },
    /// Filled or stroked path.
    Path {
        /// `0xRRGGBBAA`.
        color: u32,
        /// 0 = fill, otherwise stroke width.
        stroke_w: f32,
        /// Commands.
        cmds: Vec<PathCmd>,
    },
    /// Push a clip rectangle with rounded corners.
    ClipPush {
        /// Left.
        x: f32,
        /// Top.
        y: f32,
        /// Width.
        w: f32,
        /// Height.
        h: f32,
        /// Corner radius; 0 is a plain rectangle.
        radius: f32,
    },
    /// Pop the last clip rectangle.
    ClipPop,
    /// Part of an image resource, since ABI 1.1 (SPEC-D.3.1). The fields
    /// are what the list holds: whoever draws checks them against the
    /// image it has (SPEC-D.3.4).
    Sprite {
        /// Left of the destination.
        x: f32,
        /// Top of the destination.
        y: f32,
        /// Width of the destination.
        w: f32,
        /// Height of the destination.
        h: f32,
        /// Resource index.
        resource_id: u16,
        /// The source rectangle in the image's own pixels: left, top,
        /// width, height.
        src: [u16; 4],
        /// Bit 0 mirrors horizontally, bit 1 vertically (SPEC-D.3.3).
        flags: u8,
    },
    /// Part of an image resource, filtered and tinted, since ABI 1.9
    /// (SPEC-L.34.3). The fields are what the list holds, as a sprite's.
    Picture {
        /// Left of the destination.
        x: f32,
        /// Top of the destination.
        y: f32,
        /// Width of the destination.
        w: f32,
        /// Height of the destination.
        h: f32,
        /// Resource index.
        resource_id: u16,
        /// The source rectangle in the image's own pixels: left, top,
        /// width, height.
        src: [u16; 4],
        /// `0xRRGGBBAA`, laid over every pixel (SPEC-L.35.4).
        tint: u32,
    },
    /// The 3D layer's scene, since ABI 1.1 (SPEC-D.6.1).
    Scene(Scene),
    /// A model drawn in the 3D layer, since ABI 1.1 (SPEC-D.6.2).
    Mesh(Mesh),
    /// The 3D layer in linear light, since ABI 1.5 (SPEC-H.2.5).
    Look(Look),
    /// A point light in the 3D layer, since ABI 1.5 (SPEC-H.2.5).
    Light(Light),
    /// A model drawn see-through or adding its light, since ABI 1.5
    /// (SPEC-H.2.5).
    Glass(Glass),
    /// How light falls in the layer, since ABI 1.6 (SPEC-I.2.5).
    Shade(Shade),
    /// How the picture is finished, since ABI 1.6 (SPEC-I.2.5).
    Grade(Grade),
    /// An image's height in its alpha, since ABI 1.6 (SPEC-I.2.5).
    Relief(Relief),
    /// A model with a skin drawn bent by its joints, since ABI 1.9
    /// (SPEC-L.2.4).
    Bend(Bend),
    /// Squares facing the eye drawn as glass, since ABI 1.9 (SPEC-L.4.4).
    Sparks(Sparks),
    /// A band facing the eye drawn as glass, since ABI 1.9 (SPEC-L.4.4).
    Trail(Trail),
    /// The layer drawn as a drawing, since ABI 1.9 (SPEC-L.6.3).
    Toon(Toon),
    /// The layer sharp at a distance and soft before and behind it, since
    /// ABI 1.9 (SPEC-L.8.3).
    Focus(Focus),
    /// A light edge on the surfaces of an image in the sun's backlight,
    /// since ABI 1.9 (SPEC-L.10.3).
    Rim(Rim),
    /// The fog and the haze thinned out with height, since ABI 1.9
    /// (SPEC-L.12.3).
    Air(Air),
    /// A model drawn as water, since ABI 1.9 (SPEC-L.14.3).
    Water(Water),
    /// A model drawn many times, since ABI 1.9 (SPEC-L.16.3).
    Many(Many),
    /// An image's map of where it shines and glows, since ABI 1.9
    /// (SPEC-L.18.3).
    Matter(Matter),
    /// An image's edge in its alpha, below which its surfaces are not
    /// there, since ABI 1.9 (SPEC-L.20.3).
    Cut(Cut),
    /// The water's plane and how far its waves move what it mirrors,
    /// since ABI 1.9 (SPEC-L.22.3).
    Mirror(Mirror),
    /// A second shadow map, where the first does not reach, since ABI
    /// 1.9 (SPEC-L.24.3).
    Far(Far),
    /// An image's translucency, since ABI 1.9 (SPEC-L.26.3).
    Sheer(Sheer),
    /// The wind's sway of an image's vertices, since ABI 1.9
    /// (SPEC-L.28.3).
    Wind(Wind),
    /// The clouds' shadow over the sun's light, since ABI 1.9
    /// (SPEC-L.30.3).
    Clouds(Clouds),
    /// A sealed letter, drawn by the client from its own store, since
    /// ABI 1.8 (SPEC-K.3.1).
    Letter(Letter),
    /// The client's compose box, since ABI 1.8 (SPEC-K.3.2).
    Compose(Compose),
    /// The client's search box, since ABI 1.8 (SPEC-K.3.3).
    Find(Find),
}

impl Op {
    /// For a `LETTER`, `COMPOSE` or `FIND` (SPEC appendix K): its name, its
    /// bytes on the wire, its handle (the talk's for `COMPOSE`, the node
    /// for `FIND`) and its box. `None` for every other op.
    pub fn sealed_box(&self) -> Option<(&'static str, usize, u32, [f32; 4])> {
        match *self {
            Op::Letter(l) => Some(("LETTER", LETTER_BYTES, l.letter, [l.x, l.y, l.w, l.h])),
            Op::Compose(c) => Some(("COMPOSE", COMPOSE_BYTES, c.talk, [c.x, c.y, c.w, c.h])),
            Op::Find(f) => Some(("FIND", FIND_BYTES, f.node, [f.x, f.y, f.w, f.h])),
            _ => None,
        }
    }
}

/// The fields of `LETTER` (SPEC-K.3.1). They are what the list holds:
/// whoever draws takes the text from its own store and checks the handle,
/// the pair and the height against what it measured itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Letter {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// The width it was measured at, a multiple of 64.
    pub w: f32,
    /// The height it was measured to.
    pub h: f32,
    /// The letter's handle.
    pub letter: u32,
    /// The fixed look, 0 to 3 (SPEC-K.2.4).
    pub look: u8,
    /// `0xRRGGBBAA`.
    pub color: u32,
    /// Bit 0: the user may select in it (SPEC-K.4.3).
    pub flags: u8,
}

/// The fields of `COMPOSE` (SPEC-K.3.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Compose {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// The talk's handle.
    pub talk: u32,
    /// The `textbox` node it is bound to.
    pub node: u32,
    /// The fixed look, 0 to 3.
    pub look: u8,
    /// `0xRRGGBBAA`.
    pub color: u32,
    /// The most bytes of text.
    pub max: u32,
}

/// The fields of `FIND` (SPEC-K.3.3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Find {
    /// Left.
    pub x: f32,
    /// Top.
    pub y: f32,
    /// Width.
    pub w: f32,
    /// Height.
    pub h: f32,
    /// The `textbox` node it is bound to.
    pub node: u32,
    /// The fixed look, 0 to 3.
    pub look: u8,
    /// `0xRRGGBBAA`.
    pub color: u32,
}

/// Bytes of a `LETTER` op on the wire (SPEC-K.3.1).
pub const LETTER_BYTES: usize = 27;
/// Bytes of a `COMPOSE` op on the wire (SPEC-K.3.2).
pub const COMPOSE_BYTES: usize = 34;
/// Bytes of a `FIND` op on the wire (SPEC-K.3.3).
pub const FIND_BYTES: usize = 26;

/// The fields of `SCENE` (SPEC-D.6.1): 43 `f32`, in this order on the wire.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    /// World to eye, 3 x 4, row by row.
    pub view: [f32; 12],
    /// Logical pixels a unit at distance 1 covers.
    pub focal: f32,
    /// Where the line of sight meets the window, in logical pixels.
    pub centre: [f32; 2],
    /// What the eye sees along its line of sight: from `near` to `far`.
    pub near: f32,
    /// See `near`.
    pub far: f32,
    /// Towards the sun.
    pub sun_dir: [f32; 3],
    /// The sun's colour.
    pub sun: [f32; 3],
    /// Light from above.
    pub sky: [f32; 3],
    /// Light from below.
    pub ground: [f32; 3],
    /// The fog's colour.
    pub fog: [f32; 3],
    /// Where the fog starts along the line of sight.
    pub fog_start: f32,
    /// Where it is full.
    pub fog_full: f32,
    /// How much full is, 0 to 1.
    pub fog_most: f32,
    /// The middle of the shadow map's area.
    pub shadow_centre: [f32; 3],
    /// Half its side.
    pub shadow_radius: f32,
    /// How far it reaches along the sun either way.
    pub shadow_reach: f32,
    /// What samples no triangle covers get.
    pub clear: [f32; 3],
}

/// Values of `SCENE` on the wire (SPEC-D.6.1).
pub const SCENE_VALUES: usize = 43;
/// Bytes of a `SCENE` op on the wire (SPEC-D.6.1).
pub const SCENE_BYTES: usize = 1 + 4 * SCENE_VALUES;
/// Bytes of a `MESH` op on the wire (SPEC-D.6.2).
pub const MESH_BYTES: usize = 72;

fn within(v: f32) -> bool {
    v.is_finite() && v.abs() <= vy_abi::m3::MAX_MAGNITUDE
}

fn colour(c: [f32; 3], most: f32) -> bool {
    c.iter().all(|&v| (0.0..=most).contains(&v))
}

impl Scene {
    /// The 43 values in their order on the wire.
    pub fn values(&self) -> [f32; SCENE_VALUES] {
        let mut v = [0.0; SCENE_VALUES];
        let mut i = 0;
        let mut put = |xs: &[f32]| {
            v[i..i + xs.len()].copy_from_slice(xs);
            i += xs.len();
        };
        put(&self.view);
        put(&[self.focal]);
        put(&self.centre);
        put(&[self.near, self.far]);
        put(&self.sun_dir);
        put(&self.sun);
        put(&self.sky);
        put(&self.ground);
        put(&self.fog);
        put(&[self.fog_start, self.fog_full, self.fog_most]);
        put(&self.shadow_centre);
        put(&[self.shadow_radius, self.shadow_reach]);
        put(&self.clear);
        v
    }

    /// A scene from its 43 values in their order on the wire.
    pub fn from_values(v: &[f32; SCENE_VALUES]) -> Self {
        let a3 = |i: usize| [v[i], v[i + 1], v[i + 2]];
        let mut view = [0.0; 12];
        view.copy_from_slice(&v[..12]);
        Self {
            view,
            focal: v[12],
            centre: [v[13], v[14]],
            near: v[15],
            far: v[16],
            sun_dir: a3(17),
            sun: a3(20),
            sky: a3(23),
            ground: a3(26),
            fog: a3(29),
            fog_start: v[32],
            fog_full: v[33],
            fog_most: v[34],
            shadow_centre: a3(35),
            shadow_radius: v[38],
            shadow_reach: v[39],
            clear: a3(40),
        }
    }

    /// True when every value is as SPEC-D.6.1 requires: finite with a
    /// magnitude of at most 2^20, a positive focal length, `2^-20 ≤ near <
    /// far`, a sun direction that is not zero, colours in 0–2 (`clear` in
    /// 0–1), `0 ≤ fog_start < fog_full`, `0 ≤ fog_most ≤ 1`, and a shadow
    /// area with a positive radius and reach.
    pub fn is_valid(&self) -> bool {
        self.values().iter().all(|&v| within(v))
            && self.focal > 0.0
            && vy_abi::m3::MIN_NEAR <= self.near
            && self.near < self.far
            && self.sun_dir.iter().any(|&v| v != 0.0)
            && [self.sun, self.sky, self.ground, self.fog]
                .iter()
                .all(|&c| colour(c, vy_abi::m3::MAX_COLOUR))
            && colour(self.clear, 1.0)
            && 0.0 <= self.fog_start
            && self.fog_start < self.fog_full
            && (0.0..=1.0).contains(&self.fog_most)
            && self.shadow_radius >= vy_abi::m3::MIN_SHADOW_SIZE
            && self.shadow_reach >= vy_abi::m3::MIN_SHADOW_SIZE
    }
}

/// The fields of `MESH` (SPEC-D.6.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mesh {
    /// The model's id (SPEC-D.5.1).
    pub model: u32,
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// The image's resource id; 0 for none.
    pub image: u16,
    /// Multiplies the colour, per channel, 0–2.
    pub tint: [f32; 3],
    /// 0–1.
    pub gloss: f32,
    /// `vy_abi::m3::UNLIT`, `CASTS`, `RECEIVES`.
    pub flags: u8,
}

impl Mesh {
    /// True when the values are as SPEC-D.5.4 requires: a finite matrix
    /// with magnitudes of at most 2^20, a tint in 0–2, a gloss in 0–1 and
    /// no unknown flag. Whether the model and the image exist is for
    /// whoever has them to say.
    pub fn values_valid(&self) -> bool {
        self.matrix.iter().all(|&v| within(v))
            && colour(self.tint, vy_abi::m3::MAX_COLOUR)
            && (0.0..=1.0).contains(&self.gloss)
            && i32::from(self.flags) & !vy_abi::m3::KNOWN == 0
    }
}

/// The fields of `LOOK` (SPEC-H.2.5): the layer drawn in linear light,
/// with an exposure, a glow and a haze towards the sun (SPEC-H.3.3 to
/// SPEC-H.3.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// What the pixels are multiplied by before the glow and the curve.
    pub exposure: f32,
    /// How much of the glow is added, 0–1.
    pub bloom: f32,
    /// What glows: the light above this.
    pub bloom_from: f32,
    /// How much the fog shines towards the sun, 0–4.
    pub haze: f32,
}

/// Bytes of a `LOOK` op on the wire (SPEC-H.2.5).
pub const LOOK_BYTES: usize = 17;
/// Bytes of a `LIGHT` op on the wire (SPEC-H.2.5).
pub const LIGHT_BYTES: usize = 29;
/// Bytes of a `GLASS` op on the wire (SPEC-H.2.5).
pub const GLASS_BYTES: usize = 76;

impl Look {
    /// True when the values are as SPEC-H.2.2 requires.
    pub fn values_valid(&self) -> bool {
        let (least, most) = vy_abi::m3::EXPOSURE;
        (least..=most).contains(&self.exposure)
            && (0.0..=1.0).contains(&self.bloom)
            && (0.0..=vy_abi::m3::MAX_BLOOM_FROM).contains(&self.bloom_from)
            && (0.0..=vy_abi::m3::MAX_HAZE).contains(&self.haze)
    }
}

/// The fields of `LIGHT` (SPEC-H.2.5): a point light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Where it is in the world.
    pub at: [f32; 3],
    /// Its colour, 0–64 a channel.
    pub color: [f32; 3],
    /// How far it reaches.
    pub reach: f32,
}

impl Light {
    /// True when the values are as SPEC-H.2.3 requires: finite with a
    /// magnitude of at most 2^20, a colour in 0–64 and a reach of at least
    /// 2^-20.
    pub fn values_valid(&self) -> bool {
        self.at.iter().chain(&self.color).all(|&v| within(v))
            && within(self.reach)
            && colour(self.color, vy_abi::m3::MAX_LIGHT_COLOUR)
            && self.reach >= vy_abi::m3::MIN_REACH
    }
}

/// The fields of `GLASS` (SPEC-H.2.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// The model's id (SPEC-D.5.1).
    pub model: u32,
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// The image's resource id; 0 for none.
    pub image: u16,
    /// Multiplies the colour, per channel, 0–64.
    pub tint: [f32; 3],
    /// 0–1.
    pub gloss: f32,
    /// How much it covers what is behind it, 0–1.
    pub opacity: f32,
    /// `vy_abi::m3::UNLIT`, `ADDITIVE`, `RECEIVES`.
    pub flags: u8,
}

impl Glass {
    /// True when the values are as SPEC-H.2.4 requires: a finite matrix
    /// with magnitudes of at most 2^20, a tint in 0–64, a gloss and an
    /// opacity in 0–1 and no unknown flag. Whether the model and the image
    /// exist is for whoever has them to say.
    pub fn values_valid(&self) -> bool {
        self.matrix.iter().all(|&v| within(v))
            && colour(self.tint, vy_abi::m3::MAX_LIGHT_COLOUR)
            && (0.0..=1.0).contains(&self.gloss)
            && (0.0..=1.0).contains(&self.opacity)
            && i32::from(self.flags) & !vy_abi::m3::GLASS_KNOWN == 0
    }
}

/// The fields of `SHADE` (SPEC-I.2.5): the shadow in corners, the
/// sun's soft shadows, sharp images and the sun's shafts (SPEC-I.3.1 to
/// SPEC-I.3.7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    /// How far round a point other surfaces darken it, in the world's
    /// units.
    pub ao_radius: f32,
    /// How dark the corners get, 0–1; 0 for none.
    pub ao_strength: f32,
    /// How soft the sun's shadow is, 0–4; 0 as SPEC-D.7.5.
    pub soft: u8,
    /// How many points an image is read at, 1–16; 1 as SPEC-D.7.3.
    pub sharp: u8,
    /// How strong the sun's shafts are, 0–4; 0 for none.
    pub shafts: f32,
}

impl Shade {
    /// True when the values are as SPEC-I.2.2 requires.
    pub fn values_valid(&self) -> bool {
        let (least, most) = vy_abi::m3::AO_RADIUS;
        (least..=most).contains(&self.ao_radius)
            && (0.0..=1.0).contains(&self.ao_strength)
            && i32::from(self.soft) <= vy_abi::m3::MAX_SOFT
            && (1..=vy_abi::m3::MAX_SHARP).contains(&i32::from(self.sharp))
            && (0.0..=vy_abi::m3::MAX_SHAFTS).contains(&self.shafts)
    }

    /// True when the layer has the pass before it (SPEC-I.3.1): the shadow
    /// in corners or the shafts are on.
    pub fn needs_depths(&self) -> bool {
        self.ao_strength > 0.0 || self.shafts > 0.0
    }
}

/// The fields of `GRADE` (SPEC-I.2.5): what is done to the picture after
/// the curve (SPEC-I.3.8).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    /// 0–2: 0 grey, 1 as it is.
    pub saturation: f32,
    /// 0.5–2: 1 as it is.
    pub contrast: f32,
    /// −1–1: above 0 redder, below bluer.
    pub warmth: f32,
    /// 0–1: how much darker the corners are.
    pub vignette: f32,
    /// 0–1: how much crisper the edges are.
    pub sharpen: f32,
}

impl Grade {
    /// True when the values are as SPEC-I.2.3 requires.
    pub fn values_valid(&self) -> bool {
        [
            self.saturation,
            self.contrast,
            self.warmth,
            self.vignette,
            self.sharpen,
        ]
        .iter()
        .zip(vy_abi::m3::GRADE_RANGES)
        .all(|(v, (least, most))| (least..=most).contains(v))
    }
}

/// The fields of `RELIEF` (SPEC-I.2.5): image `image` has a height in its
/// alpha, `depth` deep (SPEC-I.3.6).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relief {
    /// The image's resource id.
    pub image: u16,
    /// How deep the height is, in the world's units.
    pub depth: f32,
}

impl Relief {
    /// True when the depth is as SPEC-I.2.4 requires; whether the image
    /// exists is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let (least, most) = vy_abi::m3::RELIEF_DEPTH;
        self.image != 0 && (least..=most).contains(&self.depth)
    }
}

/// The fields of `BEND` (SPEC-L.2.4): the `MESH` it would be and its
/// joints' matrices.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    /// The model, matrix, image, tint, gloss and flags, as a `MESH` has
    /// them (SPEC-D.6.2).
    pub mesh: Mesh,
    /// One 3 x 4 matrix a joint, row by row, from the model's vertices as
    /// they stand to where the joint has them.
    pub joints: Vec<[f32; 12]>,
}

impl Bend {
    /// True when the values are as SPEC-L.2.2 requires: the `MESH`'s as
    /// SPEC-D.5.4 does, 1 to 256 joints, and every number in them finite
    /// with a magnitude of at most 2^20. Whether the model is there, has a
    /// skin and has as many joints is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        self.mesh.values_valid()
            && (1..=vy_abi::m3::MAX_JOINTS as usize).contains(&self.joints.len())
            && self.joints.iter().flatten().all(|&v| within(v))
    }

    /// Its bytes on the wire, with the opcode (SPEC-L.2.4).
    pub fn bytes(&self) -> usize {
        vy_abi::m3::bend_bytes(self.joints.len() as u32) as usize
    }
}

/// A spark of a `SPARKS` (SPEC-L.4.1): a square facing the eye
/// (SPEC-L.5.1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    /// Its middle in the world.
    pub at: [f32; 3],
    /// The side of its square, in the world's units.
    pub size: f32,
    /// Its colour and alpha, a byte each; the colour as a vertex's.
    pub rgba: [u8; 4],
    /// Its cell of the image, counted along the rows.
    pub cell: u8,
    /// The byte after the cell, 0 (SPEC-L.4.1): kept so that whoever
    /// draws can check it.
    pub zero: u8,
    /// How far it is turned, in 65 536ths of a turn.
    pub turn: u16,
}

/// The fields of `SPARKS` (SPEC-L.4.4).
#[derive(Clone, Debug, PartialEq)]
pub struct Sparks {
    /// The image's resource id; 0 for none.
    pub image: u16,
    /// Multiplies the colour, per channel, 0–64.
    pub tint: [f32; 3],
    /// The image's cells along a side, 1–16.
    pub cells: u8,
    /// `vy_abi::m3::ADDITIVE` or 0.
    pub flags: u8,
    /// 1 to 16 384, in the order they are drawn.
    pub sparks: Vec<Spark>,
}

impl Sparks {
    /// True when the values are as SPEC-L.4.1 requires; whether the image
    /// exists is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let cells = u32::from(self.cells);
        (1..=vy_abi::m3::MAX_SPARKS as usize).contains(&self.sparks.len())
            && colour(self.tint, vy_abi::m3::MAX_LIGHT_COLOUR)
            && (1..=vy_abi::m3::MAX_CELLS).contains(&cells)
            && i32::from(self.flags) & !vy_abi::m3::SPARKS_KNOWN == 0
            && self.sparks.iter().all(|s| {
                s.at.iter().all(|&v| within(v))
                    && within(s.size)
                    && s.size >= 0.0
                    && u32::from(s.cell) < cells * cells
                    && s.zero == 0
            })
    }

    /// Its bytes on the wire, with the opcode (SPEC-L.4.4).
    pub fn bytes(&self) -> usize {
        19 + vy_abi::m3::SPARK_BYTES as usize * self.sparks.len()
    }

    /// The triangles and vertices SPEC-D.4.3 counts for it (SPEC-L.4.3).
    pub fn counts(&self) -> (u64, u64) {
        sparks_counts(self.sparks.len() as u64)
    }
}

/// The triangles and vertices of `count` sparks (SPEC-L.4.3): two and
/// four each.
pub const fn sparks_counts(count: u64) -> (u64, u64) {
    (2 * count, 4 * count)
}

/// The triangles and vertices of a trail of `count` points (SPEC-L.4.3):
/// two triangles between each two points, two vertices at each.
pub const fn trail_counts(count: u64) -> (u64, u64) {
    (2 * count.saturating_sub(1), 2 * count)
}

/// A point of a `TRAIL` (SPEC-L.4.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrailPoint {
    /// Where it is in the world.
    pub at: [f32; 3],
    /// How wide the band is there, in the world's units.
    pub width: f32,
    /// Its colour and alpha, a byte each; the colour as a vertex's.
    pub rgba: [u8; 4],
}

/// The fields of `TRAIL` (SPEC-L.4.4).
#[derive(Clone, Debug, PartialEq)]
pub struct Trail {
    /// The image's resource id; 0 for none.
    pub image: u16,
    /// Multiplies the colour, per channel, 0–64.
    pub tint: [f32; 3],
    /// `vy_abi::m3::ADDITIVE` or 0.
    pub flags: u8,
    /// 2 to 256, from where the image's `u` is 0 to where it is 1.
    pub points: Vec<TrailPoint>,
}

impl Trail {
    /// True when the values are as SPEC-L.4.2 requires; whether the image
    /// exists is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let (least, most) = vy_abi::m3::TRAIL_POINTS;
        (least as usize..=most as usize).contains(&self.points.len())
            && colour(self.tint, vy_abi::m3::MAX_LIGHT_COLOUR)
            && i32::from(self.flags) & !vy_abi::m3::SPARKS_KNOWN == 0
            && self
                .points
                .iter()
                .all(|p| p.at.iter().all(|&v| within(v)) && within(p.width) && p.width >= 0.0)
    }

    /// Its bytes on the wire, with the opcode (SPEC-L.4.4).
    pub fn bytes(&self) -> usize {
        18 + vy_abi::m3::TRAIL_POINT_BYTES as usize * self.points.len()
    }

    /// The triangles and vertices SPEC-D.4.3 counts for it (SPEC-L.4.3).
    pub fn counts(&self) -> (u64, u64) {
        trail_counts(self.points.len() as u64)
    }
}

/// The fields of `TOON` (SPEC-L.6.3): the layer drawn as a drawing
/// (SPEC-L.7).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toon {
    /// 0–4 tones the sun's and the lights' light falls in; 0 as it is.
    pub bands: u8,
    /// 0–0.25: how wide the step between two tones is, in `n·l`.
    pub soft: f32,
    /// 0–2 a channel, linear: what the shadow side's sky light is times.
    pub shadow: [f32; 3],
    /// 0–1: how much the light from the sky is the same up and down.
    pub flat: f32,
    /// 0–4 logical pixels: how wide the lines are; 0 none.
    pub ink: f32,
    /// 0–1 a channel, linear: the lines' colour.
    pub ink_rgb: [f32; 3],
    /// 0.001–1: a depth jump that makes an edge, as a part of the depth.
    pub edge: f32,
    /// 0–180 degrees: a turn of the normal that makes an edge; 0 none.
    pub crease: f32,
}

impl Toon {
    /// True when the values are as SPEC-L.6.2 requires.
    pub fn values_valid(&self) -> bool {
        let r = vy_abi::m3::TOON_RANGES;
        let within = |v: f32, (least, most): (f32, f32)| (least..=most).contains(&v);
        i32::from(self.bands) <= vy_abi::m3::MAX_BANDS
            && within(self.soft, r[0])
            && self.shadow.iter().all(|&c| within(c, r[1]))
            && within(self.flat, r[2])
            && within(self.ink, r[3])
            && self.ink_rgb.iter().all(|&c| within(c, r[4]))
            && within(self.edge, r[5])
            && within(self.crease, r[6])
    }
}

/// The fields of `FOCUS` (SPEC-L.8.3): the layer sharp at `distance`
/// from the eye and soft before and behind it (SPEC-L.9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    /// 0–1 000 000: the depth from the eye that is sharp.
    pub distance: f32,
    /// 0–1 000 000: how far before and behind `distance` it stays sharp.
    pub sharp: f32,
    /// 0.001–1 000 000: how far past that it takes to be as soft as it gets.
    pub range: f32,
    /// 0–1: how soft it gets; 0 none.
    pub blur: f32,
    /// 1–4: the size of the glow's pyramid the soft part is made at.
    pub size: u8,
}

impl Focus {
    /// True when the values are as SPEC-L.8.2 requires.
    pub fn values_valid(&self) -> bool {
        let r = vy_abi::m3::FOCUS_RANGES;
        let within = |v: f32, (least, most): (f32, f32)| (least..=most).contains(&v);
        let (least, most) = vy_abi::m3::FOCUS_SIZES;
        within(self.distance, r[0])
            && within(self.sharp, r[1])
            && within(self.range, r[2])
            && within(self.blur, r[3])
            && (least..=most).contains(&i32::from(self.size))
    }
}

/// The fields of `RIM` (SPEC-L.10.3): a light edge on the surfaces of
/// `image` where they turn away from the eye with the sun behind them
/// (SPEC-L.11).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    /// The image whose surfaces have the edge; not 0.
    pub image: u16,
    /// 0–16: how bright the edge is, times the sun.
    pub strength: f32,
    /// 0.01–1: how far in from the edge it reaches, in `n·v`.
    pub width: f32,
}

impl Rim {
    /// True when the values are as SPEC-L.10.2 requires.
    pub fn values_valid(&self) -> bool {
        let r = vy_abi::m3::RIM_RANGES;
        let within = |v: f32, (least, most): (f32, f32)| (least..=most).contains(&v);
        self.image != 0 && within(self.strength, r[0]) && within(self.width, r[1])
    }
}

/// The fields of `AIR` (SPEC-L.12.3): the fog and the haze thick below
/// `base` and thinner by `1/e` for each `falloff` above it (SPEC-L.13).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// −1 048 576 to 1 048 576: the height, in the world, the fog is as
    /// thick as it is below.
    pub base: f32,
    /// 0.001–1 048 576: how far up it takes to thin by `1/e`.
    pub falloff: f32,
}

impl Air {
    /// True when the values are as SPEC-L.12.2 requires.
    pub fn values_valid(&self) -> bool {
        let r = vy_abi::m3::AIR_RANGES;
        let within = |v: f32, (least, most): (f32, f32)| (least..=most).contains(&v);
        within(self.base, r[0]) && within(self.falloff, r[1])
    }
}

/// The fields of `WATER` (SPEC-L.14.3): a model drawn as water, with four
/// waves at `time` (SPEC-L.15).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// The model's id (SPEC-D.5.1).
    pub model: u32,
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// The water's own colour, linear, 0–4 a channel.
    pub colour: [f32; 3],
    /// The page's time for the waves, of magnitude at most 2^20.
    pub time: f32,
    /// Four waves: `angle` (radians), `length`, `height` and `speed`; a
    /// height of 0 is none.
    pub waves: [[f32; 4]; 4],
}

impl Water {
    /// True when the values are as SPEC-L.14.2 requires. Whether the model
    /// exists is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let most = vy_abi::m3::MAX_MAGNITUDE;
        let within = |v: f32, (least, most): (f32, f32)| (least..=most).contains(&v);
        self.matrix.iter().all(|v| v.is_finite() && v.abs() <= most)
            && self.time.is_finite()
            && self.time.abs() <= most
            && self
                .colour
                .iter()
                .all(|&c| within(c, (0.0, vy_abi::m3::MAX_WATER_COLOUR)))
            && self.waves.iter().all(|w| {
                w.iter()
                    .zip(vy_abi::m3::WAVE_RANGES)
                    .all(|(&v, r)| within(v, r))
            })
    }
}

/// The fields of `MANY` (SPEC-L.16.3): a model drawn once for each
/// instance, with the instance's matrix and tint (SPEC-L.17).
#[derive(Clone, Debug, PartialEq)]
pub struct Many {
    /// The model's id (SPEC-D.5.1).
    pub model: u32,
    /// The image's resource id; 0 for none.
    pub image: u16,
    /// 0–1, for every instance.
    pub gloss: f32,
    /// `vy_abi::m3::UNLIT`, `CASTS`, `RECEIVES` and `UNLINED`, for every
    /// instance.
    pub flags: u8,
    /// Each instance's matrix, model to world, 3 x 4 row by row, and tint.
    pub instances: Vec<([f32; 12], [f32; 3])>,
}

impl Many {
    /// Instance `i` as the `MESH` it is drawn as (SPEC-L.17.1), with
    /// `UNLINED` left in its flags for the one who draws lines.
    pub fn mesh(&self, i: usize) -> Mesh {
        let (matrix, tint) = self.instances[i];
        Mesh {
            model: self.model,
            matrix,
            image: self.image,
            tint,
            gloss: self.gloss,
            flags: self.flags,
        }
    }

    /// True when the values are as SPEC-L.16.2 requires: 1 to 4 096
    /// instances, each a `MESH` whose values hold (SPEC-D.5.4). Whether
    /// the model and the image exist is for whoever has them to say.
    pub fn values_valid(&self) -> bool {
        (1..=vy_abi::m3::MAX_INSTANCES as usize).contains(&self.instances.len())
            && i32::from(self.flags) & !vy_abi::m3::MANY_KNOWN == 0
            && (0..self.instances.len()).all(|i| {
                let mesh = self.mesh(i);
                Mesh {
                    flags: mesh.flags & vy_abi::m3::KNOWN as u8,
                    ..mesh
                }
                .values_valid()
            })
    }
}

/// The fields of `MATTER` (SPEC-L.18.3): `map`'s red says where the
/// surfaces with `image` shine and its blue where they glow, `glow` strong
/// (SPEC-L.19).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matter {
    /// The image whose surfaces have the map; not 0.
    pub image: u16,
    /// The map, an image of the package; not 0.
    pub map: u16,
    /// 0–64: how strongly what the map's blue says glows.
    pub glow: f32,
}

impl Matter {
    /// True when the values are as SPEC-L.18.2 requires. Whether the
    /// images are there is for whoever has them to say.
    pub fn values_valid(&self) -> bool {
        self.image != 0 && self.map != 0 && (0.0..=vy_abi::m3::MAX_GLOW).contains(&self.glow)
    }
}

/// The fields of `CUT` (SPEC-L.20.3): where the alpha of `image` is below
/// `edge`, the surfaces with the image are not there (SPEC-L.21).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The image whose surfaces have holes; not 0.
    pub image: u16,
    /// 0.01–1: the least alpha where a surface is there.
    pub edge: f32,
}

impl Cut {
    /// True when the values are as SPEC-L.20.2 requires. Whether the
    /// image is there is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let (lo, hi) = vy_abi::m3::CUT_EDGE;
        self.image != 0 && (lo..=hi).contains(&self.edge)
    }
}

/// The fields of `MIRROR` (SPEC-L.22.3): the list draws its surfaces seen
/// through the plane `y = height`, and its `WATER` reads that image moved
/// by `ripple` (SPEC-L.23).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mirror {
    /// The water's plane, its y in the world.
    pub height: f32,
    /// 0–64: how far the waves move what the water mirrors.
    pub ripple: f32,
}

impl Mirror {
    /// True when the values are as SPEC-L.22.2 requires.
    pub fn values_valid(&self) -> bool {
        self.height.is_finite()
            && self.height.abs() <= vy_abi::m3::MAX_MIRROR_HEIGHT
            && (0.0..=vy_abi::m3::MAX_RIPPLE).contains(&self.ripple)
    }
}

/// The fields of `FAR` (SPEC-L.24.3): a second shadow map round `centre`,
/// `radius` across and `reach` along the sun, where the first does not
/// reach (SPEC-L.25).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Far {
    /// Its middle in the world.
    pub centre: [f32; 3],
    /// How far it reaches across the sun.
    pub radius: f32,
    /// How far it reaches along the sun.
    pub reach: f32,
}

impl Far {
    /// True when the values are as SPEC-L.24.2 requires.
    pub fn values_valid(&self) -> bool {
        let least = vy_abi::m3::MIN_SHADOW_SIZE;
        self.centre.iter().all(|&v| within(v))
            && within(self.radius)
            && within(self.reach)
            && self.radius >= least
            && self.reach >= least
    }
}

/// The fields of `SHEER` (SPEC-L.26.3): the surfaces with `image` take the
/// sun's light on their backs too, `amount` strong (SPEC-L.27).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheer {
    /// The image whose surfaces are translucent; not 0.
    pub image: u16,
    /// 0–4: how much of the sun comes through.
    pub amount: f32,
}

impl Sheer {
    /// True when the values are as SPEC-L.26.2 requires. Whether the
    /// image is there is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        self.image != 0 && (0.0..=vy_abi::m3::MAX_SHEER).contains(&self.amount)
    }
}

/// The fields of `WIND` (SPEC-L.28.3): the vertices of what has `image`
/// sway, `(x, z)` the wind at full strength per unit of height, `phase`
/// where in its swing it is (SPEC-L.29).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    /// The image whose vertices sway; not 0.
    pub image: u16,
    /// −1–1: the sway along x for each unit of height.
    pub x: f32,
    /// −1–1: the sway along z for each unit of height.
    pub z: f32,
    /// 0–2π: where in its swing the wind is.
    pub phase: f32,
}

impl Wind {
    /// True when the values are as SPEC-L.28.2 requires. Whether the image
    /// is there is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let wind = -vy_abi::m3::MAX_WIND..=vy_abi::m3::MAX_WIND;
        self.image != 0
            && wind.contains(&self.x)
            && wind.contains(&self.z)
            && (0.0..=vy_abi::m3::MAX_PHASE).contains(&self.phase)
    }
}

/// The fields of `CLOUDS` (SPEC-L.30.3): image `image` laid over the sun's
/// light along the sun onto the ground, `scale` wide and moved `(x, z)`,
/// `strength` at most (SPEC-L.31).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// The image of the clouds; not 0.
    pub image: u16,
    /// 2^-20–2^20: the world's units an image wide.
    pub scale: f32,
    /// 0–1: how far the image is moved along x, in image widths.
    pub x: f32,
    /// 0–1: how far the image is moved along z, in image widths.
    pub z: f32,
    /// 0–1: how much of the sun the darkest of the image takes.
    pub strength: f32,
}

impl Clouds {
    /// True when the values are as SPEC-L.30.2 requires. Whether the image
    /// is there is for whoever has it to say.
    pub fn values_valid(&self) -> bool {
        let (least, most) = vy_abi::m3::CLOUD_SCALE;
        self.image != 0
            && (least..=most).contains(&self.scale)
            && (0.0..=1.0).contains(&self.x)
            && (0.0..=1.0).contains(&self.z)
            && (0.0..=1.0).contains(&self.strength)
    }
}

/// The ops of a list's 3D part a `GLASS`, `SPARKS` or `TRAIL` may follow
/// (SPEC-H.2.1, SPEC-L.4.3): every one of them.
const AFTER_ANY_OF_THE_LAYER: [u8; 24] = [
    op::SCENE,
    op::MESH,
    op::LOOK,
    op::LIGHT,
    op::SHADE,
    op::GRADE,
    op::RELIEF,
    op::TOON,
    op::FOCUS,
    op::RIM,
    op::AIR,
    op::WATER,
    op::MANY,
    op::MATTER,
    op::CUT,
    op::MIRROR,
    op::FAR,
    op::SHEER,
    op::WIND,
    op::CLOUDS,
    op::BEND,
    op::GLASS,
    op::SPARKS,
    op::TRAIL,
];

/// Bytes of a `SHADE` op on the wire (SPEC-I.2.5).
pub const SHADE_BYTES: usize = 15;
/// Bytes of a `GRADE` op on the wire (SPEC-I.2.5).
pub const GRADE_BYTES: usize = 21;
/// Bytes of a `RELIEF` op on the wire (SPEC-I.2.5).
pub const RELIEF_BYTES: usize = 7;
/// Bytes of a `TOON` op on the wire (SPEC-L.6.3).
pub const TOON_BYTES: usize = vy_abi::m3::TOON_BYTES as usize;
/// Bytes of a `FOCUS` op on the wire (SPEC-L.8.3).
pub const FOCUS_BYTES: usize = vy_abi::m3::FOCUS_BYTES as usize;
/// Bytes of a `RIM` op on the wire (SPEC-L.10.3).
pub const RIM_BYTES: usize = vy_abi::m3::RIM_BYTES as usize;
/// Bytes of an `AIR` op on the wire (SPEC-L.12.3).
pub const AIR_BYTES: usize = vy_abi::m3::AIR_BYTES as usize;
/// Bytes of a `MATTER` op on the wire (SPEC-L.18.3).
pub const MATTER_BYTES: usize = vy_abi::m3::MATTER_BYTES as usize;
/// Bytes of a `CUT` op on the wire (SPEC-L.20.3).
pub const CUT_BYTES: usize = vy_abi::m3::CUT_BYTES as usize;
/// Bytes of a `MIRROR` op on the wire (SPEC-L.22.3).
pub const MIRROR_BYTES: usize = vy_abi::m3::MIRROR_BYTES as usize;
/// Bytes of a `FAR` op on the wire (SPEC-L.24.3).
pub const FAR_BYTES: usize = vy_abi::m3::FAR_BYTES as usize;
/// Bytes of a `SHEER` op on the wire (SPEC-L.26.3).
pub const SHEER_BYTES: usize = vy_abi::m3::SHEER_BYTES as usize;
/// Bytes of a `WIND` op on the wire (SPEC-L.28.3).
pub const WIND_BYTES: usize = vy_abi::m3::WIND_BYTES as usize;
/// Bytes of a `CLOUDS` op on the wire (SPEC-L.30.3).
pub const CLOUDS_BYTES: usize = vy_abi::m3::CLOUDS_BYTES as usize;
/// Bytes of a `WATER` op on the wire (SPEC-L.14.3).
pub const WATER_BYTES: usize = vy_abi::m3::WATER_BYTES as usize;

/// Encoder with the validation rules of SPEC §5.3 and §6.1.
///
/// Every method that can fail returns the ABI status code from `vy_abi::err`.
#[derive(Clone, Debug, Default)]
pub struct DisplayList {
    buf: Vec<u8>,
    ops: u32,
    clip_depth: u32,
    text_bytes: usize,
    open: bool,
    /// The list has a `SCENE` (SPEC-D.4.2).
    scene: bool,
    /// `MESH` and `GLASS` in the list and the triangles and vertices of
    /// their models (SPEC-D.4.3, SPEC-H.2.1).
    meshes: u32,
    triangles: u64,
    vertices: u64,
    /// Ops of the list's 3D part, and the opcode of the last of them
    /// (SPEC-D.4.2, SPEC-H.2.1).
    layer_ops: u32,
    last: u8,
    /// `LIGHT` in the list (SPEC-H.2.1).
    lights: u32,
    /// The list has a `LOOK` (SPEC-I.2.1).
    look: bool,
    /// The images of the list's `RELIEF`, in order (SPEC-I.2.1).
    reliefs: Vec<u16>,
    /// The images of the list's `RIM`, in order (SPEC-L.10.1).
    rims: Vec<u16>,
    /// `WATER` in the list (SPEC-L.14.1).
    waters: u32,
    /// Instances of the list's `MANY` together (SPEC-L.16.1).
    instances: u32,
    /// The images of the list's `MATTER`, in order (SPEC-L.18.1).
    matters: Vec<u16>,
    /// The images of the list's `CUT`, in order (SPEC-L.20.1).
    cuts: Vec<u16>,
    /// The images of the list's `SHEER`, in order (SPEC-L.26.1).
    sheers: Vec<u16>,
    /// The images of the list's `WIND`, in order (SPEC-L.28.1).
    winds: Vec<u16>,
    /// The list has a `COMPOSE` (SPEC-K.2.8) and a `FIND` (SPEC-K.2.9).
    compose: bool,
    find: bool,
    /// `BEND` in the list, and their joints together (SPEC-L.2.3).
    bends: u32,
    joints: u32,
    /// The sparks of the list's `SPARKS` together (SPEC-L.4.3).
    sparks: u32,
}

impl DisplayList {
    /// Empty, closed list.
    pub fn new() -> Self {
        Self::default()
    }

    /// `dl_begin`: discard the previous frame and start a new list (SPEC-6.1.2).
    ///
    /// Returns `E_DL_STATE` when a list is already open; that list is left
    /// as it is (SPEC-5.3.2).
    pub fn begin(&mut self) -> Result<(), i32> {
        if self.open {
            return Err(err::E_DL_STATE);
        }
        self.buf.clear();
        self.ops = 0;
        self.clip_depth = 0;
        self.text_bytes = 0;
        self.open = true;
        self.scene = false;
        self.meshes = 0;
        self.triangles = 0;
        self.vertices = 0;
        self.layer_ops = 0;
        self.last = 0;
        self.lights = 0;
        self.look = false;
        self.reliefs.clear();
        self.rims.clear();
        self.waters = 0;
        self.instances = 0;
        self.matters.clear();
        self.cuts.clear();
        self.sheers.clear();
        self.winds.clear();
        self.compose = false;
        self.find = false;
        self.bends = 0;
        self.joints = 0;
        self.sparks = 0;
        Ok(())
    }

    /// `dl_end`: write `END` and close the list.
    ///
    /// Returns `E_DL_STATE` if no list is open and `E_DL_CLIP` if clip pushes
    /// are unbalanced (the list is still closed in that case).
    pub fn end(&mut self) -> Result<(), i32> {
        if !self.open {
            return Err(err::E_DL_STATE);
        }
        self.buf.push(op::END);
        self.open = false;
        if self.clip_depth != 0 {
            return Err(err::E_DL_CLIP);
        }
        Ok(())
    }

    /// True between `begin` and `end`.
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Number of opcodes written in the current list (excluding `END`).
    pub fn op_count(&self) -> u32 {
        self.ops
    }

    /// Encoded bytes of the last completed or current list.
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// UTF-8 payload bytes of every `TEXT` op in the current list; the host
    /// counts them against `vy_abi::limits::MAX_FRAME_TEXT_BYTES`.
    pub fn text_bytes(&self) -> usize {
        self.text_bytes
    }

    /// True when the list has room for one more op of `size` bytes: it
    /// holds fewer than 65 536 ops (SPEC-6.1.6), and that op and the `END`
    /// after it fit in 32 MB (SPEC-9.3.2). `dl_sprite` asks before it
    /// looks at the resource, in the order SPEC-D.2.2 gives.
    pub fn has_room(&self, size: usize) -> bool {
        self.ops < limits::MAX_OPS_PER_FRAME
            && self.buf.len().saturating_add(size).saturating_add(1) <= MAX_LIST_BYTES
    }

    /// An op of `size` bytes other than `SCENE` and `MESH` may be written:
    /// the list is open and has room for it. Once it is written the list's
    /// 3D part has ended (SPEC-D.4.2); a call refused here writes nothing
    /// and ends nothing.
    fn gate(&mut self, size: usize) -> Result<(), i32> {
        if !self.open {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(size) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// The list has a `SCENE` and its last op is one of `after`: every op
    /// in it belongs to its 3D part (SPEC-D.4.2, SPEC-H.2.1).
    fn in_layer(&self, after: &[u8]) -> bool {
        self.scene && self.ops == self.layer_ops && after.contains(&self.last)
    }

    /// An op of the 3D part was written.
    fn layered(&mut self, code: u8) {
        self.ops += 1;
        self.layer_ops += 1;
        self.last = code;
    }

    /// `dl_scene` may write its op, as SPEC-D.5.3 tries it: the list is
    /// open and empty (SPEC-D.4.2), then has room. The values are the
    /// caller's to check, after this.
    pub fn may_scene(&self) -> Result<(), i32> {
        if !self.open || self.ops != 0 {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(SCENE_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_mesh` may write a `MESH` for a model of `triangles` triangles
    /// and `vertices` vertices, as SPEC-D.5.4 tries it: the list is open
    /// with a `SCENE` and only `MESH` after it (SPEC-D.4.2), then has room
    /// for the op, one more `MESH`, the triangles and the vertices
    /// (SPEC-D.4.3).
    pub fn may_mesh(&self, triangles: u64, vertices: u64) -> Result<(), i32> {
        if !self.open || !self.in_layer(&[op::SCENE, op::MESH]) {
            return Err(err::E_DL_STATE);
        }
        self.room_for_model(MESH_BYTES, triangles, vertices)
    }

    /// Room for an op of `size` bytes that draws a model of `triangles`
    /// triangles and `vertices` vertices: one more `MESH` or `GLASS`
    /// (SPEC-D.4.3, SPEC-H.2.1).
    fn room_for_model(&self, size: usize, triangles: u64, vertices: u64) -> Result<(), i32> {
        if !self.has_room(size)
            || self.meshes >= vy_abi::m3::MAX_MESHES
            || self.triangles.saturating_add(triangles) > vy_abi::m3::MAX_TRIANGLES
            || self.vertices.saturating_add(vertices) > vy_abi::m3::MAX_LIST_VERTICES
        {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_look` may write a `LOOK`, as SPEC-H.2.2 tries it: the list is
    /// open with a `SCENE` and only `MESH` after it (SPEC-H.2.1), then has
    /// room. The values are the caller's to check, after this.
    pub fn may_look(&self) -> Result<(), i32> {
        if !self.open || !self.in_layer(&[op::SCENE, op::MESH]) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(LOOK_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_light` may write a `LIGHT`, as SPEC-H.2.3 tries it: the list's
    /// last op is its `SCENE`, a `MESH`, its `LOOK` or a `LIGHT`
    /// (SPEC-H.2.1), then it has room and fewer than 16 `LIGHT`.
    pub fn may_light(&self) -> Result<(), i32> {
        if !self.open || !self.in_layer(&[op::SCENE, op::MESH, op::LOOK, op::LIGHT]) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(LIGHT_BYTES) || self.lights >= vy_abi::m3::MAX_LIGHTS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_glass` may write a `GLASS` for a model of `triangles` triangles
    /// and `vertices` vertices, as SPEC-H.2.4 tries it: the list's last op
    /// is any of its 3D part's (SPEC-H.2.1), then it has room for the op,
    /// and for one more `MESH` or `GLASS` and their triangles and vertices.
    pub fn may_glass(&self, triangles: u64, vertices: u64) -> Result<(), i32> {
        if !self.open || !self.in_layer(&AFTER_ANY_OF_THE_LAYER) {
            return Err(err::E_DL_STATE);
        }
        self.room_for_model(GLASS_BYTES, triangles, vertices)
    }

    /// `dl_sparks` may write a `SPARKS` of `count` sparks, as SPEC-L.4.1
    /// tries it: the list's last op is any of its 3D part's (SPEC-L.4.3),
    /// then `count` is 1–16 384, then it has room for the op, one more
    /// `MESH` with two triangles and four vertices a spark, and the sparks
    /// among 65 536.
    pub fn may_sparks(&self, count: u32) -> Result<(), i32> {
        if !self.open || !self.in_layer(&AFTER_ANY_OF_THE_LAYER) {
            return Err(err::E_DL_STATE);
        }
        if !(1..=vy_abi::m3::MAX_SPARKS).contains(&count) {
            return Err(err::E_ARG);
        }
        if self.sparks.saturating_add(count) > vy_abi::m3::MAX_LIST_SPARKS {
            return Err(err::E_DL_FULL);
        }
        let (triangles, vertices) = sparks_counts(u64::from(count));
        self.room_for_model(
            vy_abi::m3::sparks_bytes(count) as usize,
            triangles,
            vertices,
        )
    }

    /// `SPARKS` (SPEC-L.4.4), after [`DisplayList::may_sparks`] and the
    /// caller's check of the values.
    pub fn sparks(&mut self, sparks: &Sparks) -> Result<(), i32> {
        let count = u32::try_from(sparks.sparks.len()).unwrap_or(u32::MAX);
        self.may_sparks(count)?;
        self.buf.push(op::SPARKS);
        self.u16(sparks.image);
        for v in sparks.tint {
            self.f(v);
        }
        self.buf.push(sparks.cells);
        self.buf.push(sparks.flags);
        self.u16(count as u16);
        for s in &sparks.sparks {
            for v in s.at {
                self.f(v);
            }
            self.f(s.size);
            self.buf.extend_from_slice(&s.rgba);
            self.buf.push(s.cell);
            self.buf.push(s.zero);
            self.u16(s.turn);
        }
        let (triangles, vertices) = sparks.counts();
        self.layered(op::SPARKS);
        self.meshes += 1;
        self.triangles += triangles;
        self.vertices += vertices;
        self.sparks += count;
        Ok(())
    }

    /// `dl_trail` may write a `TRAIL` of `count` points, as SPEC-L.4.2
    /// tries it: the list's last op is any of its 3D part's (SPEC-L.4.3),
    /// then `count` is 2–256, then it has room for the op and one more
    /// `MESH` with its triangles and vertices.
    pub fn may_trail(&self, count: u32) -> Result<(), i32> {
        if !self.open || !self.in_layer(&AFTER_ANY_OF_THE_LAYER) {
            return Err(err::E_DL_STATE);
        }
        let (least, most) = vy_abi::m3::TRAIL_POINTS;
        if !(least..=most).contains(&count) {
            return Err(err::E_ARG);
        }
        let (triangles, vertices) = trail_counts(u64::from(count));
        self.room_for_model(vy_abi::m3::trail_bytes(count) as usize, triangles, vertices)
    }

    /// `TRAIL` (SPEC-L.4.4), after [`DisplayList::may_trail`] and the
    /// caller's check of the values.
    pub fn trail(&mut self, trail: &Trail) -> Result<(), i32> {
        let count = u32::try_from(trail.points.len()).unwrap_or(u32::MAX);
        self.may_trail(count)?;
        self.buf.push(op::TRAIL);
        self.u16(trail.image);
        for v in trail.tint {
            self.f(v);
        }
        self.buf.push(trail.flags);
        self.u16(count as u16);
        for p in &trail.points {
            for v in p.at {
                self.f(v);
            }
            self.f(p.width);
            self.buf.extend_from_slice(&p.rgba);
        }
        let (triangles, vertices) = trail.counts();
        self.layered(op::TRAIL);
        self.meshes += 1;
        self.triangles += triangles;
        self.vertices += vertices;
        Ok(())
    }

    /// `dl_bend` may write a `BEND` of `joints` joints for a model of
    /// `triangles` triangles and `vertices` vertices, as SPEC-L.2.2 tries
    /// it: the list's last op is its `SCENE`, a `MESH`, its `LOOK`, a
    /// `LIGHT`, its `SHADE`, its `GRADE`, a `RELIEF`, its `TOON`, its
    /// `FOCUS`, a `RIM`, its `AIR` or a `BEND` (SPEC-L.2.3), then `joints` is 1–256, then it has room for the op,
    /// one more `MESH` and their triangles and vertices, fewer than 1 024
    /// `BEND` and room for the joints among 65 536.
    pub fn may_bend(&self, joints: u32, triangles: u64, vertices: u64) -> Result<(), i32> {
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::BEND,
            op::MANY,
        ];
        if !self.open || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !(1..=vy_abi::m3::MAX_JOINTS).contains(&joints) {
            return Err(err::E_ARG);
        }
        if self.bends >= vy_abi::m3::MAX_BENDS
            || self.joints.saturating_add(joints) > vy_abi::m3::MAX_LIST_JOINTS
        {
            return Err(err::E_DL_FULL);
        }
        self.room_for_model(vy_abi::m3::bend_bytes(joints) as usize, triangles, vertices)
    }

    /// `BEND` (SPEC-L.2.4) for a model of `triangles` triangles and
    /// `vertices` vertices, after [`DisplayList::may_bend`] and the
    /// caller's checks.
    pub fn bend(&mut self, bend: &Bend, triangles: u64, vertices: u64) -> Result<(), i32> {
        let joints = u32::try_from(bend.joints.len()).unwrap_or(u32::MAX);
        self.may_bend(joints, triangles, vertices)?;
        let mesh = &bend.mesh;
        self.buf.push(op::BEND);
        self.u32(mesh.model);
        for v in mesh.matrix {
            self.f(v);
        }
        self.u16(mesh.image);
        for v in mesh.tint {
            self.f(v);
        }
        self.f(mesh.gloss);
        self.buf.push(mesh.flags);
        self.u16(joints as u16);
        for j in &bend.joints {
            for v in j {
                self.f(*v);
            }
        }
        self.layered(op::BEND);
        self.meshes += 1;
        self.triangles += triangles;
        self.vertices += vertices;
        self.bends += 1;
        self.joints += joints;
        Ok(())
    }

    /// `LOOK` (SPEC-H.2.5), after [`DisplayList::may_look`] and the
    /// caller's check of the values.
    pub fn look(&mut self, look: &Look) -> Result<(), i32> {
        self.may_look()?;
        self.buf.push(op::LOOK);
        for v in [look.exposure, look.bloom, look.bloom_from, look.haze] {
            self.f(v);
        }
        self.layered(op::LOOK);
        self.look = true;
        Ok(())
    }

    /// `dl_shade` may write a `SHADE`, as SPEC-I.2.2 tries it: the list has
    /// a `LOOK` and its last op is the `LOOK` or a `LIGHT` (SPEC-I.2.1),
    /// then it has room. The values are the caller's to check, after this.
    pub fn may_shade(&self) -> Result<(), i32> {
        if !self.open || !self.look || !self.in_layer(&[op::LOOK, op::LIGHT]) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(SHADE_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_grade` may write a `GRADE`, as SPEC-I.2.3 tries it: the list
    /// has a `LOOK` and its last op is the `LOOK`, a `LIGHT` or the `SHADE`
    /// (SPEC-I.2.1), then it has room.
    pub fn may_grade(&self) -> Result<(), i32> {
        if !self.open || !self.look || !self.in_layer(&[op::LOOK, op::LIGHT, op::SHADE]) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(GRADE_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_relief` may write a `RELIEF`, as SPEC-I.2.4 tries it: the list
    /// has a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`,
    /// the `GRADE` or a `RELIEF` (SPEC-I.2.1), then it has room and fewer
    /// than 64 `RELIEF`. Whether the image is there and has one already is
    /// the caller's to check, after this ([`DisplayList::has_relief`]).
    pub fn may_relief(&self) -> Result<(), i32> {
        let after = [op::LOOK, op::LIGHT, op::SHADE, op::GRADE, op::RELIEF];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(RELIEF_BYTES) || self.reliefs.len() as u32 >= vy_abi::m3::MAX_RELIEFS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `dl_toon` may write a `TOON`, as SPEC-L.6.2 tries it: the list has
    /// a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`, the
    /// `GRADE` or a `RELIEF` (SPEC-L.6.1), so it has no `TOON` yet, then it
    /// has room. The values are the caller's to check, after this.
    pub fn may_toon(&self) -> Result<(), i32> {
        let after = [op::LOOK, op::LIGHT, op::SHADE, op::GRADE, op::RELIEF];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(TOON_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `TOON` (SPEC-L.6.3), after [`DisplayList::may_toon`] and the
    /// caller's check of the values.
    pub fn toon(&mut self, toon: &Toon) -> Result<(), i32> {
        self.may_toon()?;
        self.buf.push(op::TOON);
        self.buf.push(toon.bands);
        self.f(toon.soft);
        for v in toon.shadow {
            self.f(v);
        }
        self.f(toon.flat);
        self.f(toon.ink);
        for v in toon.ink_rgb {
            self.f(v);
        }
        self.f(toon.edge);
        self.f(toon.crease);
        self.layered(op::TOON);
        Ok(())
    }

    /// `dl_focus` may write a `FOCUS`, as SPEC-L.8.2 tries it: the list
    /// has a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`,
    /// the `GRADE`, a `RELIEF` or the `TOON` (SPEC-L.8.1), so it has no
    /// `FOCUS` yet, then it has room. The values are the caller's to check,
    /// after this.
    pub fn may_focus(&self) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(FOCUS_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `FOCUS` (SPEC-L.8.3), after [`DisplayList::may_focus`] and the
    /// caller's check of the values.
    pub fn focus(&mut self, focus: &Focus) -> Result<(), i32> {
        self.may_focus()?;
        self.buf.push(op::FOCUS);
        for v in [focus.distance, focus.sharp, focus.range, focus.blur] {
            self.f(v);
        }
        self.buf.push(focus.size);
        self.layered(op::FOCUS);
        Ok(())
    }

    /// `dl_rim` may write a `RIM`, as SPEC-L.10.2 tries it: the list has a
    /// `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`, the
    /// `GRADE`, a `RELIEF`, the `TOON`, the `FOCUS` or a `RIM`
    /// (SPEC-L.10.1), then it has room and fewer than 64 `RIM`. Whether the
    /// image is there and has one already is the caller's to check, after
    /// this ([`DisplayList::has_rim`]).
    pub fn may_rim(&self) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(RIM_BYTES) || self.rims.len() as u32 >= vy_abi::m3::MAX_RIMS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// True when the list has a `RIM` for image `image` (SPEC-L.10.2).
    pub fn has_rim(&self, image: u16) -> bool {
        self.rims.contains(&image)
    }

    /// `RIM` (SPEC-L.10.3), after [`DisplayList::may_rim`] and the caller's
    /// check of the image and the values; a second for an image is
    /// `E_ARG`.
    pub fn rim(&mut self, rim: &Rim) -> Result<(), i32> {
        self.may_rim()?;
        if self.has_rim(rim.image) {
            return Err(err::E_ARG);
        }
        self.buf.push(op::RIM);
        self.u16(rim.image);
        self.f(rim.strength);
        self.f(rim.width);
        self.layered(op::RIM);
        self.rims.push(rim.image);
        Ok(())
    }

    /// `dl_air` may write an `AIR`, as SPEC-L.12.2 tries it: the list has
    /// a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`, the
    /// `GRADE`, a `RELIEF`, the `TOON`, the `FOCUS` or a `RIM`
    /// (SPEC-L.12.1), so it has no `AIR` yet, then it has room. The values
    /// are the caller's to check, after this.
    pub fn may_air(&self) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(AIR_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `AIR` (SPEC-L.12.3), after [`DisplayList::may_air`] and the
    /// caller's check of the values.
    pub fn air(&mut self, air: &Air) -> Result<(), i32> {
        self.may_air()?;
        self.buf.push(op::AIR);
        self.f(air.base);
        self.f(air.falloff);
        self.layered(op::AIR);
        Ok(())
    }

    /// `dl_matter` may write a `MATTER`, as SPEC-L.18.2 tries it: the list
    /// has a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`,
    /// the `GRADE`, a `RELIEF`, the `TOON`, the `FOCUS`, a `RIM`, the `AIR`
    /// or a `MATTER` (SPEC-L.18.1), then it has room and fewer than 64
    /// `MATTER`. Whether the images are there and the image has one
    /// already is the caller's to check, after this
    /// ([`DisplayList::has_matter`]).
    pub fn may_matter(&self) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(MATTER_BYTES) || self.matters.len() as u32 >= vy_abi::m3::MAX_MATTERS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// True when the list has a `MATTER` for image `image` (SPEC-L.18.2).
    pub fn has_matter(&self, image: u16) -> bool {
        self.matters.contains(&image)
    }

    /// `MATTER` (SPEC-L.18.3), after [`DisplayList::may_matter`] and the
    /// caller's checks; a second for an image is `E_ARG`.
    pub fn matter(&mut self, matter: &Matter) -> Result<(), i32> {
        self.may_matter()?;
        if self.has_matter(matter.image) {
            return Err(err::E_ARG);
        }
        self.buf.push(op::MATTER);
        self.u16(matter.image);
        self.u16(matter.map);
        self.f(matter.glow);
        self.layered(op::MATTER);
        self.matters.push(matter.image);
        Ok(())
    }

    /// `dl_cut` may write a `CUT`, as SPEC-L.20.2 tries it: the list has a
    /// `SCENE` and its last op is the `SCENE`, a `MESH`, the `LOOK`, a
    /// `LIGHT`, the `SHADE`, the `GRADE`, a `RELIEF`, the `TOON`, the
    /// `FOCUS`, a `RIM`, the `AIR`, a `MATTER` or a `CUT` (SPEC-L.20.1),
    /// then it has room and fewer than 64 `CUT`. Whether the image is a
    /// resource and has one already is the caller's to check, after this
    /// ([`DisplayList::has_cut`]).
    pub fn may_cut(&self) -> Result<(), i32> {
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
        ];
        if !self.open || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(CUT_BYTES) || self.cuts.len() as u32 >= vy_abi::m3::MAX_CUTS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// True when the list has a `CUT` for image `image` (SPEC-L.20.2).
    pub fn has_cut(&self, image: u16) -> bool {
        self.cuts.contains(&image)
    }

    /// `CUT` (SPEC-L.20.3), after [`DisplayList::may_cut`] and the
    /// caller's checks; a second for an image is `E_ARG`.
    pub fn cut(&mut self, cut: &Cut) -> Result<(), i32> {
        self.may_cut()?;
        if self.has_cut(cut.image) {
            return Err(err::E_ARG);
        }
        self.buf.push(op::CUT);
        self.u16(cut.image);
        self.f(cut.edge);
        self.layered(op::CUT);
        self.cuts.push(cut.image);
        Ok(())
    }

    /// `dl_mirror` may write a `MIRROR`, as SPEC-L.22.2 tries it: the list
    /// has a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`,
    /// the `GRADE`, a `RELIEF`, the `TOON`, the `FOCUS`, a `RIM`, the
    /// `AIR`, a `MATTER` or a `CUT` (SPEC-L.22.1), so that a second is
    /// refused, then it has room. The values are the caller's to check,
    /// after this.
    pub fn may_mirror(&self) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(MIRROR_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `MIRROR` (SPEC-L.22.3), after [`DisplayList::may_mirror`]; values
    /// out of range are `E_ARG`.
    pub fn mirror(&mut self, mirror: &Mirror) -> Result<(), i32> {
        self.may_mirror()?;
        if !mirror.values_valid() {
            return Err(err::E_ARG);
        }
        self.buf.push(op::MIRROR);
        self.f(mirror.height);
        self.f(mirror.ripple);
        self.layered(op::MIRROR);
        Ok(())
    }

    /// `dl_far` may write a `FAR`, as SPEC-L.24.2 tries it: the list has a
    /// `SCENE` and its last op is the `SCENE`, a `MESH`, the `LOOK`, a
    /// `LIGHT`, the `SHADE`, the `GRADE`, a `RELIEF`, the `TOON`, the
    /// `FOCUS`, a `RIM`, the `AIR`, a `MATTER`, a `CUT` or the `MIRROR`
    /// (SPEC-L.24.1), so that a second is refused, then it has room.
    pub fn may_far(&self) -> Result<(), i32> {
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
        ];
        if !self.open || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(FAR_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `FAR` (SPEC-L.24.3), after [`DisplayList::may_far`]; values out of
    /// range are `E_ARG`.
    pub fn far(&mut self, far: &Far) -> Result<(), i32> {
        self.may_far()?;
        if !far.values_valid() {
            return Err(err::E_ARG);
        }
        self.buf.push(op::FAR);
        for v in far.centre {
            self.f(v);
        }
        self.f(far.radius);
        self.f(far.reach);
        self.layered(op::FAR);
        Ok(())
    }

    /// `dl_sheer` may write a `SHEER`, as SPEC-L.26.2 tries it: the list
    /// has a `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`,
    /// the `GRADE`, a `RELIEF`, the `TOON`, the `FOCUS`, a `RIM`, the
    /// `AIR`, a `MATTER`, a `CUT`, the `MIRROR`, the `FAR` or a `SHEER`
    /// (SPEC-L.26.1), then it has room and fewer than 64 `SHEER`. Whether
    /// the image is a resource and has one already is the caller's to
    /// check, after this ([`DisplayList::has_sheer`]).
    pub fn may_sheer(&self) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(SHEER_BYTES) || self.sheers.len() as u32 >= vy_abi::m3::MAX_SHEERS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// True when the list has a `SHEER` for image `image` (SPEC-L.26.2).
    pub fn has_sheer(&self, image: u16) -> bool {
        self.sheers.contains(&image)
    }

    /// `SHEER` (SPEC-L.26.3), after [`DisplayList::may_sheer`] and the
    /// caller's checks; a second for an image is `E_ARG`.
    pub fn sheer(&mut self, sheer: &Sheer) -> Result<(), i32> {
        self.may_sheer()?;
        if self.has_sheer(sheer.image) {
            return Err(err::E_ARG);
        }
        self.buf.push(op::SHEER);
        self.u16(sheer.image);
        self.f(sheer.amount);
        self.layered(op::SHEER);
        self.sheers.push(sheer.image);
        Ok(())
    }

    /// `dl_wind` may write a `WIND`, as SPEC-L.28.2 tries it: the list has
    /// a `SCENE` and its last op is the `SCENE`, a `MESH`, the `LOOK`, a
    /// `LIGHT`, the `SHADE`, the `GRADE`, a `RELIEF`, the `TOON`, the
    /// `FOCUS`, a `RIM`, the `AIR`, a `MATTER`, a `CUT`, the `MIRROR`, the
    /// `FAR`, a `SHEER` or a `WIND` (SPEC-L.28.1), then it has room and
    /// fewer than 64 `WIND`. Whether the image is a resource and has one
    /// already is the caller's to check, after this
    /// ([`DisplayList::has_wind`]).
    pub fn may_wind(&self) -> Result<(), i32> {
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
        ];
        if !self.open || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(WIND_BYTES) || self.winds.len() as u32 >= vy_abi::m3::MAX_WINDS {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// True when the list has a `WIND` for image `image` (SPEC-L.28.2).
    pub fn has_wind(&self, image: u16) -> bool {
        self.winds.contains(&image)
    }

    /// `WIND` (SPEC-L.28.3), after [`DisplayList::may_wind`] and the
    /// caller's checks; a second for an image is `E_ARG`.
    pub fn wind(&mut self, wind: &Wind) -> Result<(), i32> {
        self.may_wind()?;
        if self.has_wind(wind.image) {
            return Err(err::E_ARG);
        }
        self.buf.push(op::WIND);
        self.u16(wind.image);
        self.f(wind.x);
        self.f(wind.z);
        self.f(wind.phase);
        self.layered(op::WIND);
        self.winds.push(wind.image);
        Ok(())
    }

    /// `dl_clouds` may write a `CLOUDS`, as SPEC-L.30.2 tries it: the list
    /// has a `SCENE` and its last op is the `SCENE`, a `MESH`, the `LOOK`,
    /// a `LIGHT`, the `SHADE`, the `GRADE`, a `RELIEF`, the `TOON`, the
    /// `FOCUS`, a `RIM`, the `AIR`, a `MATTER`, a `CUT`, the `MIRROR`, the
    /// `FAR`, a `SHEER` or a `WIND` (SPEC-L.30.1), so that a second is
    /// refused, then it has room. Whether the image is a resource is the
    /// caller's to check, after this.
    pub fn may_clouds(&self) -> Result<(), i32> {
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
        ];
        if !self.open || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !self.has_room(CLOUDS_BYTES) {
            return Err(err::E_DL_FULL);
        }
        Ok(())
    }

    /// `CLOUDS` (SPEC-L.30.3), after [`DisplayList::may_clouds`] and the
    /// caller's checks; values out of range are `E_ARG`.
    pub fn clouds(&mut self, clouds: &Clouds) -> Result<(), i32> {
        self.may_clouds()?;
        if !clouds.values_valid() {
            return Err(err::E_ARG);
        }
        self.buf.push(op::CLOUDS);
        self.u16(clouds.image);
        self.f(clouds.scale);
        self.f(clouds.x);
        self.f(clouds.z);
        self.f(clouds.strength);
        self.layered(op::CLOUDS);
        Ok(())
    }

    /// `dl_water` may write a `WATER` for a model of `triangles` triangles
    /// and `vertices` vertices, as SPEC-L.14.2 tries it: the list has a
    /// `LOOK` and its last op is the `LOOK`, a `LIGHT`, the `SHADE`, the
    /// `GRADE`, a `RELIEF`, the `TOON`, the `FOCUS`, a `RIM`, the `AIR`, a
    /// `BEND` or a `WATER` (SPEC-L.14.1), then it has room for the op, one
    /// more `MESH` and their triangles and vertices, and fewer than 16
    /// `WATER`.
    pub fn may_water(&self, triangles: u64, vertices: u64) -> Result<(), i32> {
        let after = [
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::BEND,
            op::MANY,
            op::WATER,
        ];
        if !self.open || !self.look || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if self.waters >= vy_abi::m3::MAX_WATERS {
            return Err(err::E_DL_FULL);
        }
        self.room_for_model(WATER_BYTES, triangles, vertices)
    }

    /// `WATER` (SPEC-L.14.3) for a model of `triangles` triangles and
    /// `vertices` vertices, after [`DisplayList::may_water`] and the
    /// caller's checks.
    pub fn water(&mut self, water: &Water, triangles: u64, vertices: u64) -> Result<(), i32> {
        self.may_water(triangles, vertices)?;
        self.buf.push(op::WATER);
        self.u32(water.model);
        for v in water.matrix {
            self.f(v);
        }
        for v in water.colour {
            self.f(v);
        }
        self.f(water.time);
        for w in water.waves {
            for v in w {
                self.f(v);
            }
        }
        self.layered(op::WATER);
        self.meshes += 1;
        self.triangles += triangles;
        self.vertices += vertices;
        self.waters += 1;
        Ok(())
    }

    /// `dl_many` may write a `MANY` of `count` instances of a model of
    /// `triangles` triangles and `vertices` vertices, as SPEC-L.16.2 tries
    /// it: the list's last op is its `SCENE`, a `MESH`, its `LOOK`, a
    /// `LIGHT`, its `SHADE`, its `GRADE`, a `RELIEF`, its `TOON`, its
    /// `FOCUS`, a `RIM`, its `AIR`, a `BEND` or a `MANY` (SPEC-L.16.1), then
    /// `count` is 1–4 096, then it has room for the op, one more `MESH`,
    /// the model's triangles and vertices once an instance, and the
    /// instances among 65 536.
    pub fn may_many(&self, count: u32, triangles: u64, vertices: u64) -> Result<(), i32> {
        let after = [
            op::SCENE,
            op::MESH,
            op::LOOK,
            op::LIGHT,
            op::SHADE,
            op::GRADE,
            op::RELIEF,
            op::TOON,
            op::FOCUS,
            op::RIM,
            op::AIR,
            op::MATTER,
            op::CUT,
            op::MIRROR,
            op::FAR,
            op::SHEER,
            op::WIND,
            op::CLOUDS,
            op::BEND,
            op::MANY,
        ];
        if !self.open || !self.in_layer(&after) {
            return Err(err::E_DL_STATE);
        }
        if !(1..=vy_abi::m3::MAX_INSTANCES).contains(&count) {
            return Err(err::E_ARG);
        }
        if self.instances.saturating_add(count) > vy_abi::m3::MAX_LIST_INSTANCES {
            return Err(err::E_DL_FULL);
        }
        let n = u64::from(count);
        self.room_for_model(
            vy_abi::m3::many_bytes(count) as usize,
            triangles.saturating_mul(n),
            vertices.saturating_mul(n),
        )
    }

    /// `MANY` (SPEC-L.16.3) of a model of `triangles` triangles and
    /// `vertices` vertices, after [`DisplayList::may_many`] and the
    /// caller's checks.
    pub fn many(&mut self, many: &Many, triangles: u64, vertices: u64) -> Result<(), i32> {
        let count = u32::try_from(many.instances.len()).unwrap_or(u32::MAX);
        self.may_many(count, triangles, vertices)?;
        self.buf.push(op::MANY);
        self.u32(many.model);
        self.u16(many.image);
        self.f(many.gloss);
        self.buf.push(many.flags);
        self.u16(count as u16);
        for (matrix, tint) in &many.instances {
            for v in matrix.iter().chain(tint) {
                self.f(*v);
            }
        }
        self.layered(op::MANY);
        let n = u64::from(count);
        self.meshes += 1;
        self.triangles += triangles * n;
        self.vertices += vertices * n;
        self.instances += count;
        Ok(())
    }

    /// True when the list has a `RELIEF` for image `image` (SPEC-I.2.4).
    pub fn has_relief(&self, image: u16) -> bool {
        self.reliefs.contains(&image)
    }

    /// `SHADE` (SPEC-I.2.5), after [`DisplayList::may_shade`] and the
    /// caller's check of the values.
    pub fn shade(&mut self, shade: &Shade) -> Result<(), i32> {
        self.may_shade()?;
        self.buf.push(op::SHADE);
        self.f(shade.ao_radius);
        self.f(shade.ao_strength);
        self.buf.push(shade.soft);
        self.buf.push(shade.sharp);
        self.f(shade.shafts);
        self.layered(op::SHADE);
        Ok(())
    }

    /// `GRADE` (SPEC-I.2.5), after [`DisplayList::may_grade`] and the
    /// caller's check of the values.
    pub fn grade(&mut self, grade: &Grade) -> Result<(), i32> {
        self.may_grade()?;
        self.buf.push(op::GRADE);
        for v in [
            grade.saturation,
            grade.contrast,
            grade.warmth,
            grade.vignette,
            grade.sharpen,
        ] {
            self.f(v);
        }
        self.layered(op::GRADE);
        Ok(())
    }

    /// `RELIEF` (SPEC-I.2.5), after [`DisplayList::may_relief`] and the
    /// caller's checks; a second `RELIEF` for the same image is `E_ARG`.
    pub fn relief(&mut self, relief: &Relief) -> Result<(), i32> {
        self.may_relief()?;
        if self.has_relief(relief.image) {
            return Err(err::E_ARG);
        }
        self.buf.push(op::RELIEF);
        self.u16(relief.image);
        self.f(relief.depth);
        self.layered(op::RELIEF);
        self.reliefs.push(relief.image);
        Ok(())
    }

    /// `LIGHT` (SPEC-H.2.5), after [`DisplayList::may_light`] and the
    /// caller's check of the values.
    pub fn light(&mut self, light: &Light) -> Result<(), i32> {
        self.may_light()?;
        self.buf.push(op::LIGHT);
        for v in light.at.iter().chain(&light.color).chain([&light.reach]) {
            self.f(*v);
        }
        self.layered(op::LIGHT);
        self.lights += 1;
        Ok(())
    }

    /// `GLASS` (SPEC-H.2.5) for a model of `triangles` triangles and
    /// `vertices` vertices, after [`DisplayList::may_glass`] and the
    /// caller's checks.
    pub fn glass(&mut self, glass: &Glass, triangles: u64, vertices: u64) -> Result<(), i32> {
        self.may_glass(triangles, vertices)?;
        self.buf.push(op::GLASS);
        self.u32(glass.model);
        for v in glass.matrix {
            self.f(v);
        }
        self.u16(glass.image);
        for v in glass.tint {
            self.f(v);
        }
        self.f(glass.gloss);
        self.f(glass.opacity);
        self.buf.push(glass.flags);
        self.layered(op::GLASS);
        self.meshes += 1;
        self.triangles += triangles;
        self.vertices += vertices;
        Ok(())
    }

    /// `SCENE` (SPEC-D.6.1), after [`DisplayList::may_scene`] and the
    /// caller's check of the values.
    pub fn scene(&mut self, scene: &Scene) -> Result<(), i32> {
        self.may_scene()?;
        self.buf.push(op::SCENE);
        for v in scene.values() {
            self.f(v);
        }
        self.layered(op::SCENE);
        self.scene = true;
        Ok(())
    }

    /// `MESH` (SPEC-D.6.2) for a model of `triangles` triangles and
    /// `vertices` vertices, after [`DisplayList::may_mesh`] and the
    /// caller's checks.
    pub fn mesh(&mut self, mesh: &Mesh, triangles: u64, vertices: u64) -> Result<(), i32> {
        self.may_mesh(triangles, vertices)?;
        self.buf.push(op::MESH);
        self.u32(mesh.model);
        for v in mesh.matrix {
            self.f(v);
        }
        self.u16(mesh.image);
        for v in mesh.tint {
            self.f(v);
        }
        self.f(mesh.gloss);
        self.buf.push(mesh.flags);
        self.layered(op::MESH);
        self.meshes += 1;
        self.triangles += triangles;
        self.vertices += vertices;
        Ok(())
    }

    fn f(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    fn u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    /// `RECT`.
    pub fn rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: u32,
    ) -> Result<(), i32> {
        self.gate(25)?;
        self.buf.push(op::RECT);
        for v in [x, y, w, h, radius] {
            self.f(v);
        }
        self.u32(color);
        self.ops += 1;
        Ok(())
    }

    /// `TEXT`. Text longer than 65 535 bytes is `E_ARG`.
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        max_w: f32,
        style_id: u16,
        text: &[u8],
    ) -> Result<(), i32> {
        self.gate(17 + text.len())?;
        let len = u16::try_from(text.len()).map_err(|_| err::E_ARG)?;
        self.buf.push(op::TEXT);
        for v in [x, y, max_w] {
            self.f(v);
        }
        self.u16(style_id);
        self.u16(len);
        self.buf.extend_from_slice(text);
        self.text_bytes += text.len();
        self.ops += 1;
        Ok(())
    }

    /// `IMAGE`.
    pub fn image(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        fit: Fit,
    ) -> Result<(), i32> {
        self.gate(20)?;
        self.buf.push(op::IMAGE);
        for v in [x, y, w, h] {
            self.f(v);
        }
        self.u16(resource_id);
        self.buf.push(fit as u8);
        self.ops += 1;
        Ok(())
    }

    /// `SPRITE` (SPEC-D.3.1): the source rectangle `src` (left, top, width,
    /// height in the image's own pixels) of `resource_id` over the
    /// destination. Written as given; `dl_sprite` is what refuses a
    /// rectangle outside the image and unknown flags (SPEC-D.2.2).
    #[allow(clippy::too_many_arguments)]
    pub fn sprite(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        src: [u16; 4],
        flags: u8,
    ) -> Result<(), i32> {
        self.gate(SPRITE_BYTES)?;
        self.buf.push(op::SPRITE);
        for v in [x, y, w, h] {
            self.f(v);
        }
        self.u16(resource_id);
        for v in src {
            self.u16(v);
        }
        self.buf.push(flags);
        self.ops += 1;
        Ok(())
    }

    /// `PICTURE` (SPEC-L.34.3): the source rectangle `src` of
    /// `resource_id` over the destination, filtered, under `tint`. Written
    /// as given, as [`DisplayList::sprite`].
    #[allow(clippy::too_many_arguments)]
    pub fn picture(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        resource_id: u16,
        src: [u16; 4],
        tint: u32,
    ) -> Result<(), i32> {
        self.gate(PICTURE_BYTES)?;
        self.buf.push(op::PICTURE);
        for v in [x, y, w, h] {
            self.f(v);
        }
        self.u16(resource_id);
        for v in src {
            self.u16(v);
        }
        self.u32(tint);
        self.ops += 1;
        Ok(())
    }

    /// `PATH`. `QuadTo` occupies two commands on the wire (SPEC-C.1.2).
    pub fn path(&mut self, color: u32, stroke_w: f32, cmds: &[PathCmd]) -> Result<(), i32> {
        let wire_count: usize = cmds
            .iter()
            .map(|c| {
                if matches!(c, PathCmd::QuadTo { .. }) {
                    2
                } else {
                    1
                }
            })
            .sum();
        self.gate(11 + PATH_CMD_BYTES * wire_count)?;
        let n = u16::try_from(wire_count).map_err(|_| err::E_ARG)?;
        self.buf.push(op::PATH);
        self.u32(color);
        self.f(stroke_w);
        self.u16(n);
        for c in cmds {
            match *c {
                PathCmd::MoveTo(x, y) => {
                    self.buf.push(0);
                    self.f(x);
                    self.f(y);
                }
                PathCmd::LineTo(x, y) => {
                    self.buf.push(1);
                    self.f(x);
                    self.f(y);
                }
                PathCmd::QuadTo { ctrl, to } => {
                    self.buf.push(2);
                    self.f(to.0);
                    self.f(to.1);
                    self.buf.push(2);
                    self.f(ctrl.0);
                    self.f(ctrl.1);
                }
                PathCmd::Close => {
                    self.buf.push(3);
                    self.f(0.0);
                    self.f(0.0);
                }
            }
        }
        self.ops += 1;
        Ok(())
    }

    /// `CLIP_PUSH` with corner `radius` (SPEC-5.2.3). Depth above 32 is
    /// `E_DL_CLIP` (SPEC-6.1.4).
    pub fn clip_push(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32) -> Result<(), i32> {
        self.gate(21)?;
        if self.clip_depth >= limits::MAX_CLIP_DEPTH {
            return Err(err::E_DL_CLIP);
        }
        self.buf.push(op::CLIP_PUSH);
        for v in [x, y, w, h, radius] {
            self.f(v);
        }
        self.clip_depth += 1;
        self.ops += 1;
        Ok(())
    }

    /// Whether the list has a `COMPOSE` and whether it has a `FIND`: each
    /// is in a list once at most (SPEC-K.2.8, SPEC-K.2.9).
    pub fn has_boxes(&self) -> (bool, bool) {
        (self.compose, self.find)
    }

    /// `LETTER` (SPEC-K.3.1), written as given: `dl_letter` is what
    /// refuses a handle, a pair or flags the instance does not have.
    pub fn letter(&mut self, l: &Letter) -> Result<(), i32> {
        self.gate(LETTER_BYTES)?;
        self.buf.push(op::LETTER);
        for v in [l.x, l.y, l.w, l.h] {
            self.f(v);
        }
        self.u32(l.letter);
        self.buf.push(l.look);
        self.u32(l.color);
        self.buf.push(l.flags);
        self.ops += 1;
        Ok(())
    }

    /// `COMPOSE` (SPEC-K.3.2); a second in the list is `E_ARG`.
    pub fn compose(&mut self, c: &Compose) -> Result<(), i32> {
        self.gate(COMPOSE_BYTES)?;
        if self.compose {
            return Err(err::E_ARG);
        }
        self.buf.push(op::COMPOSE);
        for v in [c.x, c.y, c.w, c.h] {
            self.f(v);
        }
        self.u32(c.talk);
        self.u32(c.node);
        self.buf.push(c.look);
        self.u32(c.color);
        self.u32(c.max);
        self.compose = true;
        self.ops += 1;
        Ok(())
    }

    /// `FIND` (SPEC-K.3.3); a second in the list is `E_ARG`.
    pub fn find(&mut self, f: &Find) -> Result<(), i32> {
        self.gate(FIND_BYTES)?;
        if self.find {
            return Err(err::E_ARG);
        }
        self.buf.push(op::FIND);
        for v in [f.x, f.y, f.w, f.h] {
            self.f(v);
        }
        self.u32(f.node);
        self.buf.push(f.look);
        self.u32(f.color);
        self.find = true;
        self.ops += 1;
        Ok(())
    }

    /// `CLIP_POP`. Pop without push is `E_DL_CLIP` (SPEC-6.1.4).
    pub fn clip_pop(&mut self) -> Result<(), i32> {
        self.gate(1)?;
        if self.clip_depth == 0 {
            return Err(err::E_DL_CLIP);
        }
        self.buf.push(op::CLIP_POP);
        self.clip_depth -= 1;
        self.ops += 1;
        Ok(())
    }
}

/// Why a buffer failed to decode.
#[derive(Debug, PartialEq, Eq)]
pub enum DecodeError {
    /// Buffer ended inside an opcode.
    Truncated,
    /// Unknown opcode byte at the given offset.
    UnknownOp(usize, u8),
    /// No `END` marker.
    MissingEnd,
    /// More than 65 536 opcodes (SPEC-6.1.6). No importer writes such a
    /// list, and an opcode takes far more room decoded than in the buffer.
    TooManyOps,
}

struct Cursor<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cursor<'a> {
    fn u8(&mut self) -> Result<u8, DecodeError> {
        let v = *self.b.get(self.i).ok_or(DecodeError::Truncated)?;
        self.i += 1;
        Ok(v)
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        let s = self
            .b
            .get(self.i..self.i + 2)
            .ok_or(DecodeError::Truncated)?;
        self.i += 2;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        let s = self
            .b
            .get(self.i..self.i + 4)
            .ok_or(DecodeError::Truncated)?;
        self.i += 4;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_le_bytes(self.u32()?.to_le_bytes()))
    }
    fn bytes(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        let s = self
            .b
            .get(self.i..self.i + n)
            .ok_or(DecodeError::Truncated)?;
        self.i += n;
        Ok(s)
    }
}

/// Size of one path command on the wire (SPEC-C.1.2).
pub const PATH_CMD_BYTES: usize = 9;

/// The most bytes a frame's display list holds, its `END` included
/// (SPEC-9.3.2): an op that would take it past this is `E_DL_FULL` and
/// writes nothing. Fuel bounds what one call writes, not a frame: a list
/// opened in `vy_event` stays open across calls, each with its own fuel.
/// This bounds what the main process decodes for a frame without a budget
/// of its own (granskning 0031:2). A page within its budget writes about
/// a megabyte at most.
pub const MAX_LIST_BYTES: usize = 32 << 20;

/// Bytes of a `SPRITE` op on the wire (SPEC-D.3.1).
pub const SPRITE_BYTES: usize = 28;
/// Bytes of a `PICTURE` op on the wire (SPEC-L.34.3).
pub const PICTURE_BYTES: usize = 31;

/// Decode a sequence of 9-byte path commands (SPEC-C.1.2): the payload of a
/// `PATH` op and also the buffer a module hands to `dl_path`.
///
/// `UnknownOp(offset, byte)` reports a bad command type; `Truncated` a length
/// that is not a multiple of 9 or a `quadTo` without its control point.
pub fn decode_path_cmds(bytes: &[u8]) -> Result<Vec<PathCmd>, DecodeError> {
    if !bytes.len().is_multiple_of(PATH_CMD_BYTES) {
        return Err(DecodeError::Truncated);
    }
    let mut c = Cursor { b: bytes, i: 0 };
    let mut cmds = Vec::with_capacity(bytes.len() / PATH_CMD_BYTES);
    while c.i < bytes.len() {
        let at = c.i;
        let t = c.u8()?;
        let a = c.f32()?;
        let b = c.f32()?;
        cmds.push(match t {
            0 => PathCmd::MoveTo(a, b),
            1 => PathCmd::LineTo(a, b),
            2 => {
                // control point follows as a second command
                let _t2 = c.u8()?;
                let cx = c.f32()?;
                let cy = c.f32()?;
                PathCmd::QuadTo {
                    ctrl: (cx, cy),
                    to: (a, b),
                }
            }
            3 => PathCmd::Close,
            other => return Err(DecodeError::UnknownOp(at, other)),
        });
    }
    Ok(cmds)
}

/// Decode a buffer produced by [`DisplayList`] into opcodes, in order (SPEC-6.1.3).
pub fn decode(bytes: &[u8]) -> Result<Vec<Op>, DecodeError> {
    let mut c = Cursor { b: bytes, i: 0 };
    let mut out = Vec::new();
    loop {
        let at = c.i;
        let code = c.u8()?;
        if code != op::END && out.len() >= limits::MAX_OPS_PER_FRAME as usize {
            return Err(DecodeError::TooManyOps);
        }
        match code {
            op::END => return Ok(out),
            op::RECT => out.push(Op::Rect {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                radius: c.f32()?,
                color: c.u32()?,
            }),
            op::TEXT => {
                let x = c.f32()?;
                let y = c.f32()?;
                let max_w = c.f32()?;
                let style_id = c.u16()?;
                let len = c.u16()? as usize;
                let text = c.bytes(len)?.to_vec();
                out.push(Op::Text {
                    x,
                    y,
                    max_w,
                    style_id,
                    text,
                });
            }
            op::IMAGE => out.push(Op::Image {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                resource_id: c.u16()?,
                fit: c.u8()?,
            }),
            op::SCENE => {
                let mut v = [0.0; SCENE_VALUES];
                for x in &mut v {
                    *x = c.f32()?;
                }
                out.push(Op::Scene(Scene::from_values(&v)));
            }
            op::MESH => {
                let model = c.u32()?;
                let mut matrix = [0.0; 12];
                for x in &mut matrix {
                    *x = c.f32()?;
                }
                out.push(Op::Mesh(Mesh {
                    model,
                    matrix,
                    image: c.u16()?,
                    tint: [c.f32()?, c.f32()?, c.f32()?],
                    gloss: c.f32()?,
                    flags: c.u8()?,
                }));
            }
            op::LOOK => out.push(Op::Look(Look {
                exposure: c.f32()?,
                bloom: c.f32()?,
                bloom_from: c.f32()?,
                haze: c.f32()?,
            })),
            op::LIGHT => out.push(Op::Light(Light {
                at: [c.f32()?, c.f32()?, c.f32()?],
                color: [c.f32()?, c.f32()?, c.f32()?],
                reach: c.f32()?,
            })),
            op::SHADE => out.push(Op::Shade(Shade {
                ao_radius: c.f32()?,
                ao_strength: c.f32()?,
                soft: c.u8()?,
                sharp: c.u8()?,
                shafts: c.f32()?,
            })),
            op::GRADE => out.push(Op::Grade(Grade {
                saturation: c.f32()?,
                contrast: c.f32()?,
                warmth: c.f32()?,
                vignette: c.f32()?,
                sharpen: c.f32()?,
            })),
            op::RELIEF => out.push(Op::Relief(Relief {
                image: c.u16()?,
                depth: c.f32()?,
            })),
            op::TOON => out.push(Op::Toon(Toon {
                bands: c.u8()?,
                soft: c.f32()?,
                shadow: [c.f32()?, c.f32()?, c.f32()?],
                flat: c.f32()?,
                ink: c.f32()?,
                ink_rgb: [c.f32()?, c.f32()?, c.f32()?],
                edge: c.f32()?,
                crease: c.f32()?,
            })),
            op::MATTER => out.push(Op::Matter(Matter {
                image: c.u16()?,
                map: c.u16()?,
                glow: c.f32()?,
            })),
            op::CUT => out.push(Op::Cut(Cut {
                image: c.u16()?,
                edge: c.f32()?,
            })),
            op::MIRROR => out.push(Op::Mirror(Mirror {
                height: c.f32()?,
                ripple: c.f32()?,
            })),
            op::SHEER => out.push(Op::Sheer(Sheer {
                image: c.u16()?,
                amount: c.f32()?,
            })),
            op::CLOUDS => out.push(Op::Clouds(Clouds {
                image: c.u16()?,
                scale: c.f32()?,
                x: c.f32()?,
                z: c.f32()?,
                strength: c.f32()?,
            })),
            op::WIND => out.push(Op::Wind(Wind {
                image: c.u16()?,
                x: c.f32()?,
                z: c.f32()?,
                phase: c.f32()?,
            })),
            op::FAR => out.push(Op::Far(Far {
                centre: [c.f32()?, c.f32()?, c.f32()?],
                radius: c.f32()?,
                reach: c.f32()?,
            })),
            op::MANY => {
                let model = c.u32()?;
                let image = c.u16()?;
                let gloss = c.f32()?;
                let flags = c.u8()?;
                let count = c.u16()?;
                let mut instances = Vec::with_capacity(usize::from(count));
                for _ in 0..count {
                    let mut matrix = [0.0; 12];
                    for x in &mut matrix {
                        *x = c.f32()?;
                    }
                    instances.push((matrix, [c.f32()?, c.f32()?, c.f32()?]));
                }
                out.push(Op::Many(Many {
                    model,
                    image,
                    gloss,
                    flags,
                    instances,
                }));
            }
            op::WATER => {
                let model = c.u32()?;
                let mut matrix = [0.0; 12];
                for x in &mut matrix {
                    *x = c.f32()?;
                }
                let colour = [c.f32()?, c.f32()?, c.f32()?];
                let time = c.f32()?;
                let mut waves = [[0.0; 4]; 4];
                for w in &mut waves {
                    for x in w.iter_mut() {
                        *x = c.f32()?;
                    }
                }
                out.push(Op::Water(Water {
                    model,
                    matrix,
                    colour,
                    time,
                    waves,
                }));
            }
            op::AIR => out.push(Op::Air(Air {
                base: c.f32()?,
                falloff: c.f32()?,
            })),
            op::RIM => out.push(Op::Rim(Rim {
                image: c.u16()?,
                strength: c.f32()?,
                width: c.f32()?,
            })),
            op::FOCUS => out.push(Op::Focus(Focus {
                distance: c.f32()?,
                sharp: c.f32()?,
                range: c.f32()?,
                blur: c.f32()?,
                size: c.u8()?,
            })),
            op::BEND => {
                let model = c.u32()?;
                let mut matrix = [0.0; 12];
                for x in &mut matrix {
                    *x = c.f32()?;
                }
                let mesh = Mesh {
                    model,
                    matrix,
                    image: c.u16()?,
                    tint: [c.f32()?, c.f32()?, c.f32()?],
                    gloss: c.f32()?,
                    flags: c.u8()?,
                };
                let n = c.u16()? as usize;
                let mut joints = Vec::with_capacity(n.min(vy_abi::m3::MAX_JOINTS as usize));
                for _ in 0..n {
                    let mut j = [0.0; 12];
                    for x in &mut j {
                        *x = c.f32()?;
                    }
                    joints.push(j);
                }
                out.push(Op::Bend(Bend { mesh, joints }));
            }
            op::SPARKS => {
                let image = c.u16()?;
                let tint = [c.f32()?, c.f32()?, c.f32()?];
                let (cells, flags) = (c.u8()?, c.u8()?);
                let n = c.u16()? as usize;
                let mut sparks = Vec::with_capacity(n.min(vy_abi::m3::MAX_SPARKS as usize));
                for _ in 0..n {
                    sparks.push(Spark {
                        at: [c.f32()?, c.f32()?, c.f32()?],
                        size: c.f32()?,
                        rgba: [c.u8()?, c.u8()?, c.u8()?, c.u8()?],
                        cell: c.u8()?,
                        zero: c.u8()?,
                        turn: c.u16()?,
                    });
                }
                out.push(Op::Sparks(Sparks {
                    image,
                    tint,
                    cells,
                    flags,
                    sparks,
                }));
            }
            op::TRAIL => {
                let image = c.u16()?;
                let tint = [c.f32()?, c.f32()?, c.f32()?];
                let flags = c.u8()?;
                let n = c.u16()? as usize;
                let most = vy_abi::m3::TRAIL_POINTS.1 as usize;
                let mut points = Vec::with_capacity(n.min(most));
                for _ in 0..n {
                    points.push(TrailPoint {
                        at: [c.f32()?, c.f32()?, c.f32()?],
                        width: c.f32()?,
                        rgba: [c.u8()?, c.u8()?, c.u8()?, c.u8()?],
                    });
                }
                out.push(Op::Trail(Trail {
                    image,
                    tint,
                    flags,
                    points,
                }));
            }
            op::GLASS => {
                let model = c.u32()?;
                let mut matrix = [0.0; 12];
                for x in &mut matrix {
                    *x = c.f32()?;
                }
                out.push(Op::Glass(Glass {
                    model,
                    matrix,
                    image: c.u16()?,
                    tint: [c.f32()?, c.f32()?, c.f32()?],
                    gloss: c.f32()?,
                    opacity: c.f32()?,
                    flags: c.u8()?,
                }));
            }
            op::SPRITE => out.push(Op::Sprite {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                resource_id: c.u16()?,
                src: [c.u16()?, c.u16()?, c.u16()?, c.u16()?],
                flags: c.u8()?,
            }),
            op::PICTURE => out.push(Op::Picture {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                resource_id: c.u16()?,
                src: [c.u16()?, c.u16()?, c.u16()?, c.u16()?],
                tint: c.u32()?,
            }),
            op::PATH => {
                let color = c.u32()?;
                let stroke_w = c.f32()?;
                let n = c.u16()? as usize;
                let raw = c.bytes(n * PATH_CMD_BYTES)?;
                let cmds = decode_path_cmds(raw).map_err(|e| match e {
                    DecodeError::UnknownOp(at, t) => {
                        DecodeError::UnknownOp(at + c.i - raw.len(), t)
                    }
                    other => other,
                })?;
                out.push(Op::Path {
                    color,
                    stroke_w,
                    cmds,
                });
            }
            op::CLIP_PUSH => out.push(Op::ClipPush {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                radius: c.f32()?,
            }),
            op::CLIP_POP => out.push(Op::ClipPop),
            op::LETTER => out.push(Op::Letter(Letter {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                letter: c.u32()?,
                look: c.u8()?,
                color: c.u32()?,
                flags: c.u8()?,
            })),
            op::COMPOSE => out.push(Op::Compose(Compose {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                talk: c.u32()?,
                node: c.u32()?,
                look: c.u8()?,
                color: c.u32()?,
                max: c.u32()?,
            })),
            op::FIND => out.push(Op::Find(Find {
                x: c.f32()?,
                y: c.f32()?,
                w: c.f32()?,
                h: c.f32()?,
                node: c.u32()?,
                look: c.u8()?,
                color: c.u32()?,
            })),
            // 0x07 and 0x08 are reserved (SPEC-C.1.3) and decode as unknown.
            other => return Err(DecodeError::UnknownOp(at, other)),
        }
        if c.i >= bytes.len() {
            return Err(DecodeError::MissingEnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> DisplayList {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl
    }

    /// SPEC-C.1.1, SPEC-5.2.3: RECT is 25 bytes, CLIP_PUSH 21 (with its
    /// radius), CLIP_POP 1, END 1; the radius round-trips.
    #[test]
    fn spec_c_1_1_fixed_sizes() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0xFF00_00FF).unwrap();
        assert_eq!(dl.bytes().len(), 25);
        dl.clip_push(0.0, 0.0, 1.0, 1.0, 2.5).unwrap();
        assert_eq!(dl.bytes().len(), 25 + 21);
        dl.clip_pop().unwrap();
        assert_eq!(dl.bytes().len(), 25 + 21 + 1);
        dl.end().unwrap();
        assert_eq!(dl.bytes().len(), 25 + 21 + 1 + 1);
        assert_eq!(*dl.bytes().last().unwrap(), op::END);
        let ops = decode(dl.bytes()).unwrap();
        assert!(matches!(ops[1], Op::ClipPush { radius, .. } if radius == 2.5));
    }

    /// SPEC-C.1.3, SPEC-C.1.1: the withdrawn `LINE` (0x07) and `SHADOW`
    /// (0x08) opcodes are reserved; the encoder has no way to write them and
    /// the decoder rejects them like any unknown byte.
    #[test]
    fn spec_c_1_3_line_and_shadow_withdrawn() {
        for reserved in [0x07u8, 0x08] {
            let mut bytes = vec![reserved];
            bytes.extend_from_slice(&[0; 28]);
            bytes.push(op::END);
            assert_eq!(decode(&bytes), Err(DecodeError::UnknownOp(0, reserved)));
        }
    }

    /// SPEC-C.1.1: TEXT is 17 + len and IMAGE is 20.
    #[test]
    fn spec_c_1_1_text_and_image_sizes() {
        let mut dl = open();
        dl.text(0.0, 0.0, 100.0, 7, b"hej").unwrap();
        assert_eq!(dl.bytes().len(), 17 + 3);
        dl.image(0.0, 0.0, 1.0, 1.0, 2, Fit::Contain).unwrap();
        assert_eq!(dl.bytes().len(), 17 + 3 + 20);
    }

    /// SPEC-C.1.2: path commands are 9 bytes and quadTo takes two.
    #[test]
    fn spec_c_1_2_path_encoding_roundtrip() {
        let mut dl = open();
        let cmds = [
            PathCmd::MoveTo(0.0, 0.0),
            PathCmd::LineTo(10.0, 0.0),
            PathCmd::QuadTo {
                ctrl: (10.0, 10.0),
                to: (0.0, 10.0),
            },
            PathCmd::Close,
        ];
        dl.path(0x1122_33FF, 0.0, &cmds).unwrap();
        // 1 + 4 + 4 + 2 header, 5 wire commands * 9
        assert_eq!(dl.bytes().len(), 11 + 9 * 5);
        dl.end().unwrap();
        let ops = decode(dl.bytes()).unwrap();
        assert_eq!(
            ops,
            vec![Op::Path {
                color: 0x1122_33FF,
                stroke_w: 0.0,
                cmds: cmds.to_vec()
            }]
        );
        // The same 9-byte encoding is what a module hands to dl_path.
        let raw = &dl.bytes()[11..11 + 9 * 5];
        assert_eq!(decode_path_cmds(raw).unwrap(), cmds.to_vec());
        assert_eq!(decode_path_cmds(&raw[..10]), Err(DecodeError::Truncated));
        let mut bad = raw.to_vec();
        bad[0] = 7;
        assert_eq!(decode_path_cmds(&bad), Err(DecodeError::UnknownOp(0, 7)));
    }

    /// SPEC-5.3.2: dl_* outside begin/end is E_DL_STATE and ignored; a second
    /// begin inside an open list is E_DL_STATE too and leaves the list alone.
    #[test]
    fn spec_5_3_2_calls_outside_begin_end() {
        let mut dl = DisplayList::new();
        assert_eq!(dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0), Err(err::E_DL_STATE));
        assert_eq!(dl.end(), Err(err::E_DL_STATE));
        assert!(dl.bytes().is_empty());
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.begin(), Err(err::E_DL_STATE));
        assert_eq!(dl.op_count(), 1, "the open list is kept");
        dl.end().unwrap();
        assert_eq!(dl.clip_pop(), Err(err::E_DL_STATE));
    }

    /// SPEC-6.1.2: begin discards the previous frame.
    #[test]
    fn spec_6_1_2_begin_resets() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        dl.end().unwrap();
        dl.begin().unwrap();
        assert!(dl.bytes().is_empty());
        assert_eq!(dl.op_count(), 0);
    }

    /// SPEC-6.1.3: ops decode in the order they were written.
    #[test]
    fn spec_6_1_3_order_preserved() {
        let mut dl = open();
        dl.rect(1.0, 2.0, 3.0, 4.0, 5.0, 6).unwrap();
        dl.text(1.0, 2.0, 3.0, 4, b"ab").unwrap();
        dl.path(
            7,
            2.0,
            &[PathCmd::MoveTo(0.0, 0.0), PathCmd::LineTo(1.0, 1.0)],
        )
        .unwrap();
        dl.end().unwrap();
        let ops = decode(dl.bytes()).unwrap();
        assert!(matches!(ops[0], Op::Rect { .. }));
        assert!(matches!(ops[1], Op::Text { .. }));
        assert!(matches!(ops[2], Op::Path { .. }));
        assert_eq!(ops.len(), 3);
    }

    /// SPEC-6.1.4: clip depth is at most 32; pop without push is E_DL_CLIP.
    #[test]
    fn spec_6_1_4_clip_depth() {
        let mut dl = open();
        assert_eq!(dl.clip_pop(), Err(err::E_DL_CLIP));
        for _ in 0..32 {
            dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0).unwrap();
        }
        assert_eq!(dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0), Err(err::E_DL_CLIP));
        for _ in 0..32 {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
    }

    /// SPEC-6.1.4: unbalanced clips at end are reported.
    #[test]
    fn spec_6_1_4_unbalanced_at_end() {
        let mut dl = open();
        dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0).unwrap();
        assert_eq!(dl.end(), Err(err::E_DL_CLIP));
        assert!(!dl.is_open());
    }

    /// SPEC-6.1.5: color is passed through as 0xRRGGBBAA.
    #[test]
    fn spec_6_1_5_color_passthrough() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0x1234_56FF).unwrap();
        dl.end().unwrap();
        match &decode(dl.bytes()).unwrap()[0] {
            Op::Rect { color, .. } => assert_eq!(*color, 0x1234_56FF),
            other => panic!("{other:?}"),
        }
    }

    /// SPEC-6.1.6: at most 65 536 ops per frame; the 65 537th is E_DL_FULL.
    #[test]
    fn spec_6_1_6_op_limit() {
        let mut dl = open();
        for _ in 0..65_536 {
            dl.clip_pop().err(); // cheap failing call must not count
            dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        }
        assert_eq!(dl.op_count(), 65_536);
        assert_eq!(dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0), Err(err::E_DL_FULL));
    }

    /// SPEC-6.1.6: the decoder holds the limit too. Its input is what a
    /// page's process sends, and one that is no longer the client's own
    /// could send 32 MB of one-byte ops, each some hundred times larger
    /// once decoded.
    #[test]
    fn spec_6_1_6_the_decoder_holds_the_op_limit() {
        let mut list = vec![op::CLIP_POP; 65_536];
        list.push(op::END);
        assert_eq!(decode(&list).unwrap().len(), 65_536);
        list.insert(0, op::CLIP_POP);
        assert_eq!(decode(&list), Err(DecodeError::TooManyOps));
    }

    /// SPEC-9.3.2: a list holds at most 32 MB, its `END` included. The op
    /// that would take it past is `E_DL_FULL` and writes nothing, a smaller
    /// one that fits is written, and every op's size is the one `gate` is
    /// told: each kind fills the list to the last byte it may.
    #[test]
    fn spec_9_3_2_list_bytes_limit() {
        let longest: Vec<PathCmd> = vec![PathCmd::MoveTo(0.0, 0.0); u16::MAX as usize];
        let path_bytes = 11 + PATH_CMD_BYTES * longest.len();
        let mut dl = open();
        let fit = (MAX_LIST_BYTES - 1) / path_bytes;
        for _ in 0..fit {
            dl.path(0, 0.0, &longest).unwrap();
        }
        assert_eq!(dl.bytes().len(), fit * path_bytes);
        let before = dl.bytes().len();
        assert_eq!(dl.path(0, 0.0, &longest), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before, "nothing written");
        assert_eq!(dl.op_count() as usize, fit);
        // Each kind of op exactly at the edge: with as much room as it
        // takes it is written and the END still fits, the list then
        // holding 32 MB to the byte; with one byte less it is E_DL_FULL
        // and nothing is written. Text runs bring the room to the edge.
        let room = |dl: &DisplayList| MAX_LIST_BYTES - 1 - dl.bytes().len();
        let to_room = |dl: &mut DisplayList, t: usize| loop {
            let over = room(dl) - t;
            if over == 0 {
                break;
            }
            assert!(over >= 17, "{over}");
            let mut len = (over - 17).min(usize::from(u16::MAX));
            if (1..17).contains(&(over - 17 - len)) {
                len -= 17;
            }
            dl.text(0.0, 0.0, 1.0, 1, &vec![b'x'; len]).unwrap();
        };
        // One clip pushed, so that a pop has one to pop.
        dl.clip_push(0.0, 0.0, 1.0, 1.0, 0.0).unwrap();
        type Write = fn(&mut DisplayList) -> Result<(), i32>;
        let kinds: [(usize, Write); 8] = [
            (25, |d| d.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0)),
            (17 + 3, |d| d.text(0.0, 0.0, 1.0, 1, b"hej")),
            (20, |d| d.image(0.0, 0.0, 1.0, 1.0, 1, Fit::Cover)),
            (SPRITE_BYTES, |d| {
                d.sprite(0.0, 0.0, 1.0, 1.0, 1, [0, 0, 1, 1], 0)
            }),
            (PICTURE_BYTES, |d| {
                d.picture(0.0, 0.0, 1.0, 1.0, 1, [0, 0, 1, 1], 0)
            }),
            (21, |d| d.clip_push(0.0, 0.0, 1.0, 1.0, 0.0)),
            (1, |d| d.clip_pop()),
            // A quadTo is two commands on the wire: 11 + 3 · 9.
            (11 + 27, |d| {
                d.path(
                    0,
                    0.0,
                    &[
                        PathCmd::MoveTo(0.0, 0.0),
                        PathCmd::QuadTo {
                            ctrl: (1.0, 0.0),
                            to: (1.0, 1.0),
                        },
                    ],
                )
            }),
        ];
        for (size, write) in kinds {
            let mut fits = dl.clone();
            to_room(&mut fits, size);
            write(&mut fits).unwrap();
            assert_eq!(room(&fits), 0, "{size}");
            fits.end().ok();
            assert_eq!(fits.bytes().len(), MAX_LIST_BYTES, "{size}");

            let mut over = dl.clone();
            to_room(&mut over, size - 1);
            assert!(!over.has_room(size) && over.has_room(size - 1), "{size}");
            let before = over.bytes().len();
            assert_eq!(write(&mut over), Err(err::E_DL_FULL), "{size}");
            assert_eq!(over.bytes().len(), before, "{size}: nothing written");
        }
    }

    /// SPEC-9.3.1, SPEC-C.1.1: a text run longer than the `len: u16` field is
    /// E_ARG and writes nothing; the list counts the text bytes it holds and
    /// forgets them at the next `begin`.
    #[test]
    fn spec_9_3_1_text_bytes_counted() {
        let mut dl = open();
        assert_eq!(dl.text_bytes(), 0);
        dl.text(0.0, 0.0, 1.0, 1, b"hej").unwrap();
        dl.text(0.0, 0.0, 1.0, 1, b"och hopp").unwrap();
        assert_eq!(dl.text_bytes(), 3 + 8);
        let before = dl.bytes().len();
        let too_long = vec![b'x'; usize::from(u16::MAX) + 1];
        assert_eq!(dl.text(0.0, 0.0, 1.0, 1, &too_long), Err(err::E_ARG));
        assert_eq!(dl.bytes().len(), before, "nothing written");
        assert_eq!(dl.text_bytes(), 3 + 8);
        assert_eq!(dl.op_count(), 2);
        let max = vec![b'x'; usize::from(u16::MAX)];
        dl.text(0.0, 0.0, 1.0, 1, &max).unwrap();
        assert_eq!(dl.text_bytes(), 3 + 8 + usize::from(u16::MAX));
        dl.end().unwrap();
        dl.begin().unwrap();
        assert_eq!(dl.text_bytes(), 0);
    }

    /// SPEC-C.1.1: a truncated or unterminated buffer is rejected.
    #[test]
    fn spec_c_1_1_decode_rejects_truncated() {
        let mut dl = open();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(decode(dl.bytes()), Err(DecodeError::MissingEnd));
        assert_eq!(decode(&dl.bytes()[..10]), Err(DecodeError::Truncated));
        assert_eq!(decode(&[0x42, 0xFF]), Err(DecodeError::UnknownOp(0, 0x42)));
    }

    /// SPEC-L.34.3: PICTURE is opcode 0x25, 31 bytes with its fields in
    /// order, little-endian, and round-trips through the decoder, whatever
    /// the fields hold; cut short it is refused. SPEC-L.34.1: it is no op
    /// of the 3D part, which is over once one is written.
    #[test]
    fn spec_l_34_3_picture_on_the_wire() {
        let mut dl = open();
        dl.picture(
            1.5,
            -2.0,
            64.0,
            32.0,
            0x0102,
            [3, 4, 0x2000, 0x1FFF],
            0x1122_3344,
        )
        .unwrap();
        assert_eq!(dl.op_count(), 1);
        let bytes = dl.bytes().to_vec();
        assert_eq!(bytes.len(), 31);
        let mut want = vec![0x25];
        for v in [1.5f32, -2.0, 64.0, 32.0] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.extend_from_slice(&[0x02, 0x01]);
        for v in [3u16, 4, 0x2000, 0x1FFF] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.extend_from_slice(&[0x44, 0x33, 0x22, 0x11]);
        assert_eq!(bytes, want);
        dl.end().unwrap();
        let picture = Op::Picture {
            x: 1.5,
            y: -2.0,
            w: 64.0,
            h: 32.0,
            resource_id: 0x0102,
            src: [3, 4, 0x2000, 0x1FFF],
            tint: 0x1122_3344,
        };
        assert_eq!(decode(dl.bytes()), Ok(vec![picture]));
        let mut wild = vec![0x25];
        wild.extend_from_slice(&[0xFF; 30]);
        wild.push(vy_abi::op::END);
        assert!(matches!(
            decode(&wild).as_deref(),
            Ok([Op::Picture {
                resource_id: 0xFFFF,
                tint: 0xFFFF_FFFF,
                ..
            }])
        ));
        for cut in 1..31 {
            assert_eq!(
                decode(&want[..cut]),
                Err(DecodeError::Truncated),
                "{cut} bytes"
            );
        }

        let mut dl = open();
        dl.picture(0.0, 0.0, 1.0, 1.0, 1, [0, 0, 1, 1], 0).unwrap();
        assert_eq!(dl.may_scene(), Err(err::E_DL_STATE));
    }

    /// SPEC-D.3.1: SPRITE is opcode 0x09, 28 bytes with its fields in
    /// order, little-endian, and round-trips through the decoder, whatever
    /// the fields hold; cut short it is refused, and 0x07 and 0x08 are
    /// still unknown opcodes.
    #[test]
    fn spec_d_3_1_sprite_on_the_wire() {
        let mut dl = open();
        dl.sprite(1.5, -2.0, 64.0, 32.0, 0x0102, [3, 4, 0x2000, 0x1FFF], 0b11)
            .unwrap();
        assert_eq!(dl.op_count(), 1);
        let bytes = dl.bytes().to_vec();
        assert_eq!(bytes.len(), 28);
        let mut want = vec![0x09];
        for v in [1.5f32, -2.0, 64.0, 32.0] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.extend_from_slice(&[0x02, 0x01]);
        for v in [3u16, 4, 0x2000, 0x1FFF] {
            want.extend_from_slice(&v.to_le_bytes());
        }
        want.push(0b11);
        assert_eq!(bytes, want);
        dl.end().unwrap();
        let sprite = Op::Sprite {
            x: 1.5,
            y: -2.0,
            w: 64.0,
            h: 32.0,
            resource_id: 0x0102,
            src: [3, 4, 0x2000, 0x1FFF],
            flags: 0b11,
        };
        assert_eq!(decode(dl.bytes()), Ok(vec![sprite]));
        // Every field value decodes: the decoder judges nothing
        // (SPEC-D.3.4 is the renderer's).
        let mut wild = vec![0x09];
        wild.extend_from_slice(&[0xFF; 27]);
        wild.push(vy_abi::op::END);
        assert!(matches!(
            decode(&wild).as_deref(),
            Ok([Op::Sprite {
                resource_id: 0xFFFF,
                src: [0xFFFF, 0xFFFF, 0xFFFF, 0xFFFF],
                flags: 0xFF,
                ..
            }])
        ));
        for cut in 1..28 {
            assert_eq!(decode(&bytes[..cut]), Err(DecodeError::Truncated), "{cut}");
        }
        for reserved in vy_abi::op::RESERVED {
            assert_eq!(
                decode(&[reserved, vy_abi::op::END]),
                Err(DecodeError::UnknownOp(0, reserved))
            );
        }
    }

    /// A scene as Hopp's camera sees it in the facit: valid by SPEC-D.6.1.
    fn hopp_scene() -> Scene {
        Scene {
            view: [
                1.0,
                0.0,
                0.0,
                0.0,
                0.0,
                15.0 / 17.0,
                8.0 / 17.0,
                -1.0,
                0.0,
                -8.0 / 17.0,
                15.0 / 17.0,
                10.0,
            ],
            focal: 856.0,
            centre: [640.0, 416.0],
            near: 0.3,
            far: 900.0,
            sun_dir: [-0.45, 1.0, -0.55],
            sun: [0.72, 0.69, 0.62],
            sky: [0.52, 0.56, 0.62],
            ground: [0.40, 0.44, 0.54],
            fog: [0.8, 0.91, 0.97],
            fog_start: 14.0,
            fog_full: 66.0,
            fog_most: 0.62,
            shadow_centre: [0.0, 0.0, 12.0],
            shadow_radius: 26.0,
            shadow_reach: 80.0,
            clear: [0.8, 0.91, 0.97],
        }
    }

    fn mesh(model: u32) -> Mesh {
        Mesh {
            model,
            matrix: [1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, -1.0],
            image: 3,
            tint: [1.25, 1.0, 0.5],
            gloss: 0.85,
            flags: (vy_abi::m3::CASTS | vy_abi::m3::RECEIVES) as u8,
        }
    }

    /// SPEC-D.6.1, SPEC-D.6.2: `SCENE` is 0x0A and 173 bytes with its 43
    /// values in order, `MESH` 0x0B and 72 bytes, and both decode to what
    /// was written.
    #[test]
    fn spec_d_6_1_scene_and_mesh_on_the_wire() {
        let mut dl = open();
        let scene = hopp_scene();
        dl.scene(&scene).unwrap();
        assert_eq!(dl.bytes().len(), SCENE_BYTES);
        assert_eq!((dl.bytes()[0], SCENE_BYTES), (op::SCENE, 173));
        assert_eq!(&dl.bytes()[1..5], 1.0f32.to_le_bytes());
        assert_eq!(&dl.bytes()[169..173], scene.clear[2].to_le_bytes());
        dl.mesh(&mesh(7), 12, 3).unwrap();
        assert_eq!(dl.bytes().len(), SCENE_BYTES + MESH_BYTES);
        let m = &dl.bytes()[SCENE_BYTES..];
        assert_eq!((m[0], &m[1..5]), (op::MESH, &7u32.to_le_bytes()[..]));
        assert_eq!(&m[53..55], 3u16.to_le_bytes());
        assert_eq!(m[71], 6);
        dl.end().unwrap();
        assert_eq!(
            decode(dl.bytes()).unwrap(),
            [Op::Scene(scene), Op::Mesh(mesh(7))]
        );
        assert_eq!(Scene::from_values(&scene.values()), scene);
    }

    /// SPEC-D.6.1: what a scene's values must be, one rule at a time.
    #[test]
    fn spec_d_6_1_scene_values_are_checked() {
        assert!(hopp_scene().is_valid());
        let broken: [fn(&mut Scene); 20] = [
            |s| s.view[3] = f32::NAN,
            |s| s.view[0] = f32::INFINITY,
            |s| s.view[11] = 2.0e6,
            |s| s.focal = 0.0,
            |s| s.near = 0.0,
            // Under 2^-20: the window would divide by it (granskning
            // före frysningen, 3D-lagret, punkt 10).
            |s| s.near = 0.9 / 1_048_576.0,
            |s| s.near = 1.0e-38,
            |s| s.far = s.near,
            |s| s.sun_dir = [0.0; 3],
            |s| s.sun[1] = 2.5,
            |s| s.ground[0] = -0.1,
            |s| s.clear[2] = 1.01,
            |s| s.fog_start = -1.0,
            |s| s.fog_full = s.fog_start,
            |s| s.fog_most = 1.5,
            |s| s.shadow_radius = 0.0,
            |s| s.shadow_reach = -1.0,
            |s| s.shadow_centre[1] = f32::NEG_INFINITY,
            // Under 2^-20, down to subnormal: the sun's view would divide
            // by them into infinities (granskning 0037, fynd 5).
            |s| s.shadow_radius = 1.0e-7,
            |s| s.shadow_reach = 1.0e-40,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut s = hopp_scene();
            b(&mut s);
            assert!(!s.is_valid(), "rule {i}");
        }
        // Colours up to 2 are light, not paint: a sun at 2 is valid.
        let mut s = hopp_scene();
        s.sun = [2.0; 3];
        assert!(s.is_valid());
        // The least shadow area is valid.
        s.shadow_radius = vy_abi::m3::MIN_SHADOW_SIZE;
        s.shadow_reach = vy_abi::m3::MIN_SHADOW_SIZE;
        assert!(s.is_valid());
        // And the least near.
        s.near = vy_abi::m3::MIN_NEAR;
        assert!(s.is_valid());
    }

    /// SPEC-D.5.4: a mesh's own values; the model and the image are for
    /// whoever has them.
    #[test]
    fn spec_d_5_4_mesh_values_are_checked() {
        assert!(mesh(1).values_valid());
        let broken: [fn(&mut Mesh); 6] = [
            |m| m.matrix[3] = f32::NAN,
            |m| m.matrix[0] = 1.0e7,
            |m| m.tint[0] = 2.01,
            |m| m.tint[2] = -0.01,
            |m| m.gloss = 1.5,
            |m| m.flags = 8,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut m = mesh(1);
            b(&mut m);
            assert!(!m.values_valid(), "rule {i}");
        }
    }

    /// SPEC-D.4.2: the 3D part is a `SCENE` first and the `MESH` right
    /// after it; one `SCENE` a list; nothing written when refused.
    #[test]
    fn spec_d_4_2_the_3d_part_comes_first() {
        let scene = hopp_scene();
        // No list: E_DL_STATE.
        let mut dl = DisplayList::new();
        assert_eq!(dl.scene(&scene), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        // A MESH without a SCENE.
        let mut dl = open();
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        // A SCENE after another op.
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.scene(&scene), Err(err::E_DL_STATE));
        // A second SCENE, and a MESH after a 2D op.
        let mut dl = open();
        dl.scene(&scene).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.scene(&scene), Err(err::E_DL_STATE));
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        let before = dl.bytes().len();
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        assert_eq!((dl.bytes().len(), dl.op_count()), (before, 3));
        // A new list starts over.
        dl.end().unwrap();
        dl.begin().unwrap();
        dl.scene(&scene).unwrap();
        dl.mesh(&mesh(2), 1, 3).unwrap();
        // A 2D call that is refused writes nothing, so the last op is still
        // a MESH and another may follow (review 0034, finding 8).
        assert_eq!(dl.clip_pop(), Err(err::E_DL_CLIP));
        dl.mesh(&mesh(3), 1, 3).unwrap();
        assert_eq!(dl.op_count(), 3);
    }

    /// SPEC-D.4.3: at most 4 096 `MESH`, a million triangles and a
    /// million vertices a list.
    #[test]
    fn spec_d_4_3_a_list_holds_at_most_4096_meshes_and_a_million_triangles() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..vy_abi::m3::MAX_MESHES {
            dl.mesh(&mesh(1), 1, 3).unwrap();
        }
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_FULL));
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 999_990, 3).unwrap();
        dl.mesh(&mesh(2), 10, 3).unwrap();
        let before = dl.bytes().len();
        assert_eq!(dl.mesh(&mesh(3), 1, 3), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before);
        // After the 3D part, 2D ops are counted as before.
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        // Vertices: a model of one triangle and 65 536 vertices is as
        // much work for the vertices as one of many triangles.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 999_990).unwrap();
        dl.mesh(&mesh(2), 1, 10).unwrap();
        let before = dl.bytes().len();
        assert_eq!(dl.mesh(&mesh(3), 1, 1), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before);
        assert_eq!(dl.may_mesh(1, 0), Ok(()));
    }

    fn look() -> Look {
        Look {
            exposure: 1.0,
            bloom: 0.3,
            bloom_from: 1.0,
            haze: 0.5,
        }
    }

    fn light() -> Light {
        Light {
            at: [1.0, 2.0, 3.0],
            color: [8.0, 4.0, 1.5],
            reach: 6.0,
        }
    }

    fn glass(model: u32) -> Glass {
        Glass {
            model,
            matrix: [1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 1.5, 0.0, 0.0, 1.0, -2.0],
            image: 0,
            tint: [3.0, 1.5, 0.5],
            gloss: 0.2,
            opacity: 0.6,
            flags: (vy_abi::m3::ADDITIVE | vy_abi::m3::UNLIT) as u8,
        }
    }

    /// SPEC-H.2.5: `LOOK`, `LIGHT` and `GLASS` on the wire: their codes,
    /// their fields in order, little-endian, and 17, 29 and 76 bytes with
    /// the opcode; they decode to what was written.
    #[test]
    fn spec_h_2_5_look_light_and_glass_on_the_wire() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(7), 1, 3).unwrap();
        let at = dl.bytes().len();
        dl.look(&look()).unwrap();
        dl.light(&light()).unwrap();
        dl.glass(&glass(9), 2, 4).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, LOOK_BYTES + LIGHT_BYTES + GLASS_BYTES + 1);
        assert_eq!((LOOK_BYTES, LIGHT_BYTES, GLASS_BYTES), (17, 29, 76));
        assert_eq!(b[at], 0x0C);
        assert_eq!(&b[at + 1..at + 5], &1.0f32.to_le_bytes());
        assert_eq!(b[at + 17], 0x0D);
        assert_eq!(&b[at + 18..at + 22], &1.0f32.to_le_bytes());
        assert_eq!(&b[at + 42..at + 46], &6.0f32.to_le_bytes());
        let g = at + 17 + 29;
        assert_eq!(b[g], 0x0E);
        assert_eq!(&b[g + 1..g + 5], &9u32.to_le_bytes());
        assert_eq!(&b[g + 53..g + 55], &0u16.to_le_bytes());
        assert_eq!(&b[g + 67..g + 71], &0.2f32.to_le_bytes());
        assert_eq!(&b[g + 71..g + 75], &0.6f32.to_le_bytes());
        assert_eq!(b[g + 75], 3);
        assert_eq!(
            decode(b).unwrap()[2..],
            [Op::Look(look()), Op::Light(light()), Op::Glass(glass(9))]
        );
    }

    /// SPEC-H.2.2 to SPEC-H.2.4: the values the calls try, which the one
    /// who draws tries again (SPEC-H.2.6).
    #[test]
    fn spec_h_2_5_look_light_and_glass_values_are_checked() {
        assert!(look().values_valid());
        let broken: [fn(&mut Look); 9] = [
            |l| l.exposure = 0.0,
            |l| l.exposure = 64.5,
            |l| l.exposure = f32::NAN,
            |l| l.bloom = -0.1,
            |l| l.bloom = 1.1,
            |l| l.bloom_from = -1.0,
            |l| l.bloom_from = 65.0,
            |l| l.haze = 4.5,
            |l| l.haze = f32::INFINITY,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut l = look();
            b(&mut l);
            assert!(!l.values_valid(), "look {i}");
        }
        let edge = Look {
            exposure: vy_abi::m3::EXPOSURE.0,
            bloom: 1.0,
            bloom_from: 64.0,
            haze: 4.0,
        };
        assert!(edge.values_valid());
        assert!(light().values_valid());
        let broken: [fn(&mut Light); 6] = [
            |l| l.at[0] = f32::NAN,
            |l| l.at[2] = 2_000_000.0,
            |l| l.color[1] = -0.5,
            |l| l.color[2] = 64.5,
            |l| l.reach = 0.0,
            |l| l.reach = f32::INFINITY,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut l = light();
            b(&mut l);
            assert!(!l.values_valid(), "light {i}");
        }
        assert!(glass(1).values_valid());
        let broken: [fn(&mut Glass); 8] = [
            |g| g.matrix[3] = f32::NAN,
            |g| g.matrix[0] = -2_000_000.0,
            |g| g.tint[0] = 64.5,
            |g| g.tint[1] = -1.0,
            |g| g.gloss = 1.5,
            |g| g.opacity = -0.1,
            |g| g.opacity = 1.1,
            |g| g.flags = 8,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut g = glass(1);
            b(&mut g);
            assert!(!g.values_valid(), "glass {i}");
        }
    }

    /// SPEC-H.2.1: after the `SCENE` and its `MESH`, at most one `LOOK`,
    /// then at most 16 `LIGHT`, then `GLASS`; a `MESH` after any of them is
    /// `E_DL_STATE` (SPEC-D.4.2), and a refused call writes nothing.
    #[test]
    fn spec_h_2_1_the_order_of_the_3d_part() {
        // No list, and no SCENE.
        let mut dl = DisplayList::new();
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
        assert_eq!(dl.glass(&glass(1), 1, 3), Err(err::E_DL_STATE));
        let mut dl = open();
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
        assert_eq!(dl.glass(&glass(1), 1, 3), Err(err::E_DL_STATE));
        // Straight after the SCENE, each may come.
        for k in 0..3 {
            let mut dl = open();
            dl.scene(&hopp_scene()).unwrap();
            match k {
                0 => dl.look(&look()).unwrap(),
                1 => dl.light(&light()).unwrap(),
                _ => dl.glass(&glass(1), 1, 3).unwrap(),
            }
            assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        }
        // In order: what comes after another may not come before it again.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        dl.look(&look()).unwrap();
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        dl.light(&light()).unwrap();
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.glass(&glass(2), 1, 3).unwrap();
        let before = (dl.bytes().len(), dl.op_count());
        assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        assert_eq!((dl.bytes().len(), dl.op_count()), before);
        // After a 2D op the 3D part has ended.
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.glass(&glass(3), 1, 3), Err(err::E_DL_STATE));
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
        // A new list starts over.
        dl.end().unwrap();
        dl.begin().unwrap();
        dl.scene(&hopp_scene()).unwrap();
        dl.look(&look()).unwrap();
        assert_eq!(dl.op_count(), 2);
    }

    /// SPEC-H.2.1, SPEC-H.2.3: at most 16 `LIGHT`, the 17th `E_DL_FULL`;
    /// and every `GLASS` counts as a `MESH` against SPEC-D.4.3's limits.
    #[test]
    fn spec_h_2_1_at_most_sixteen_lights_and_glass_counts_as_mesh() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..vy_abi::m3::MAX_LIGHTS {
            dl.light(&light()).unwrap();
        }
        let before = dl.bytes().len();
        assert_eq!(dl.light(&light()), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before);
        dl.glass(&glass(1), 1, 3).unwrap();
        // MESH and GLASS together: 4 096.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..vy_abi::m3::MAX_MESHES - 1 {
            dl.mesh(&mesh(1), 1, 3).unwrap();
        }
        dl.glass(&glass(1), 1, 3).unwrap();
        assert_eq!(dl.glass(&glass(1), 1, 3), Err(err::E_DL_FULL));
        // Triangles and vertices together.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 999_990, 3).unwrap();
        dl.glass(&glass(2), 10, 3).unwrap();
        assert_eq!(dl.glass(&glass(3), 1, 3), Err(err::E_DL_FULL));
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.glass(&glass(1), 1, 999_999).unwrap();
        assert_eq!(dl.glass(&glass(2), 1, 2), Err(err::E_DL_FULL));
        assert_eq!(dl.may_glass(1, 1), Ok(()));
    }

    fn shade() -> Shade {
        Shade {
            ao_radius: 0.75,
            ao_strength: 0.6,
            soft: 2,
            sharp: 8,
            shafts: 0.5,
        }
    }

    fn grade() -> Grade {
        Grade {
            saturation: 1.1,
            contrast: 1.05,
            warmth: 0.2,
            vignette: 0.25,
            sharpen: 0.5,
        }
    }

    fn relief(image: u16) -> Relief {
        Relief { image, depth: 0.02 }
    }

    /// A list with its `SCENE`, a `MESH` and its `LOOK`.
    fn looked() -> DisplayList {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        dl.look(&look()).unwrap();
        dl
    }

    fn toon() -> Toon {
        Toon {
            bands: 2,
            soft: 0.05,
            shadow: [0.55, 0.5, 0.8],
            flat: 0.6,
            ink: 1.5,
            ink_rgb: [0.02, 0.015, 0.03],
            edge: 0.02,
            crease: 50.0,
        }
    }

    /// SPEC-L.6.1: a `TOON` stands after the `LOOK`, its `LIGHT`, `SHADE`,
    /// `GRADE` and `RELIEF`, at most one, and needs the `LOOK`; nothing of
    /// the layer before it may come after it, while a `BEND`, a `GLASS`
    /// and sparks may (SPEC-L.2.3, SPEC-L.4.3).
    #[test]
    fn spec_l_6_1_toon_stands_after_the_look_and_before_the_bends() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.toon(&toon()), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.shade(&shade()).unwrap();
        dl.grade(&grade()).unwrap();
        dl.relief(&relief(4)).unwrap();
        dl.toon(&toon()).unwrap();
        assert_eq!(dl.toon(&toon()), Err(err::E_DL_STATE), "a second TOON");
        assert_eq!(dl.may_shade(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_grade(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_relief(), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.end().unwrap();
        // Right after the LOOK, as the only op after it.
        let mut dl = looked();
        dl.toon(&toon()).unwrap();
        dl.end().unwrap();
        // Not without an open list.
        let mut dl = looked();
        dl.end().unwrap();
        assert_eq!(dl.may_toon(), Err(err::E_DL_STATE));
    }

    /// SPEC-L.6.3: `TOON` on the wire: 0x18, `bands` a byte, then eleven
    /// `f32` little-endian, 46 bytes with the opcode; it decodes to what
    /// was written. SPEC-L.6.2: its values are checked.
    #[test]
    fn spec_l_6_3_toon_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.toon(&toon()).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, TOON_BYTES + 1);
        assert_eq!(TOON_BYTES, 46);
        assert_eq!((b[at], b[at + 1]), (0x18, 2));
        assert_eq!(&b[at + 2..at + 6], &0.05f32.to_le_bytes());
        assert_eq!(&b[at + 6..at + 10], &0.55f32.to_le_bytes());
        assert_eq!(&b[at + 18..at + 22], &0.6f32.to_le_bytes());
        assert_eq!(&b[at + 22..at + 26], &1.5f32.to_le_bytes());
        assert_eq!(&b[at + 38..at + 42], &0.02f32.to_le_bytes());
        assert_eq!(&b[at + 42..at + 46], &50.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Toon(toon())]);
        assert!(toon().values_valid());
        let broken: [fn(&mut Toon); 11] = [
            |t| t.bands = 5,
            |t| t.soft = 0.26,
            |t| t.soft = f32::NAN,
            |t| t.shadow[1] = 2.1,
            |t| t.flat = -0.1,
            |t| t.ink = 4.5,
            |t| t.ink_rgb[2] = 1.5,
            |t| t.edge = 0.0,
            |t| t.edge = f32::INFINITY,
            |t| t.crease = 181.0,
            |t| t.crease = -1.0,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut t = toon();
            f(&mut t);
            assert!(!t.values_valid(), "{i}");
        }
    }

    fn focus() -> Focus {
        Focus {
            distance: 6.5,
            sharp: 1.5,
            range: 20.0,
            blur: 0.9,
            size: 3,
        }
    }

    /// SPEC-L.8.1: a `FOCUS` stands after the `LOOK`, its `LIGHT`,
    /// `SHADE`, `GRADE`, `RELIEF` and `TOON`, at most one, and needs the
    /// `LOOK`; nothing of the layer before it may come after it, while a
    /// `BEND`, a `GLASS` and sparks may (SPEC-L.2.3, SPEC-L.4.3).
    #[test]
    fn spec_l_8_1_focus_stands_after_the_toon_and_before_the_bends() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.focus(&focus()), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.shade(&shade()).unwrap();
        dl.grade(&grade()).unwrap();
        dl.relief(&relief(4)).unwrap();
        dl.toon(&toon()).unwrap();
        dl.focus(&focus()).unwrap();
        assert_eq!(dl.focus(&focus()), Err(err::E_DL_STATE), "a second FOCUS");
        assert_eq!(dl.may_toon(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_shade(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_grade(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_relief(), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_focus(), Err(err::E_DL_STATE), "after a BEND");
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.end().unwrap();
        // Right after the LOOK, and a GLASS right after it.
        let mut dl = looked();
        dl.focus(&focus()).unwrap();
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.end().unwrap();
        // A TOON may not follow it.
        let mut dl = looked();
        dl.focus(&focus()).unwrap();
        assert_eq!(dl.toon(&toon()), Err(err::E_DL_STATE));
        // Not without an open list.
        let mut dl = looked();
        dl.end().unwrap();
        assert_eq!(dl.may_focus(), Err(err::E_DL_STATE));
    }

    /// SPEC-L.8.3: `FOCUS` on the wire: 0x19, four `f32` little-endian and
    /// `size` a byte, 18 bytes with the opcode; it decodes to what was
    /// written. SPEC-L.8.2: its values are checked.
    #[test]
    fn spec_l_8_3_focus_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.focus(&focus()).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, FOCUS_BYTES + 1);
        assert_eq!(FOCUS_BYTES, 18);
        assert_eq!(b[at], 0x19);
        assert_eq!(&b[at + 1..at + 5], &6.5f32.to_le_bytes());
        assert_eq!(&b[at + 5..at + 9], &1.5f32.to_le_bytes());
        assert_eq!(&b[at + 9..at + 13], &20.0f32.to_le_bytes());
        assert_eq!(&b[at + 13..at + 17], &0.9f32.to_le_bytes());
        assert_eq!(b[at + 17], 3);
        assert_eq!(decode(b).unwrap()[3..], [Op::Focus(focus())]);
        assert!(focus().values_valid());
        let broken: [fn(&mut Focus); 10] = [
            |f| f.distance = -0.1,
            |f| f.distance = f32::NAN,
            |f| f.sharp = 1_000_001.0,
            |f| f.range = 0.0,
            |f| f.range = f32::INFINITY,
            |f| f.blur = 1.01,
            |f| f.blur = -0.01,
            |f| f.size = 0,
            |f| f.size = 5,
            |f| f.sharp = f32::NEG_INFINITY,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut x = focus();
            f(&mut x);
            assert!(!x.values_valid(), "{i}");
        }
    }

    fn rim(image: u16) -> Rim {
        Rim {
            image,
            strength: 2.5,
            width: 0.35,
        }
    }

    /// SPEC-L.10.1: a `RIM` stands after the `LOOK`, its `LIGHT`,
    /// `SHADE`, `GRADE`, `RELIEF`, `TOON` and `FOCUS`, up to 64 and one an
    /// image, and needs the `LOOK`; nothing of the layer before it may come
    /// after it, while a `BEND`, a `GLASS` and sparks may.
    #[test]
    fn spec_l_10_1_rim_stands_after_the_focus_and_before_the_bends() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.rim(&rim(4)), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.toon(&toon()).unwrap();
        dl.focus(&focus()).unwrap();
        dl.rim(&rim(4)).unwrap();
        dl.rim(&rim(5)).unwrap();
        assert_eq!(dl.rim(&rim(4)), Err(err::E_ARG), "a second for image 4");
        assert_eq!(dl.may_focus(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_toon(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_relief(), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_rim(), Err(err::E_DL_STATE), "after a BEND");
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.end().unwrap();
        // Up to 64.
        let mut dl = looked();
        for image in 1..=64 {
            dl.rim(&rim(image)).unwrap();
        }
        assert_eq!(dl.rim(&rim(65)), Err(err::E_DL_FULL));
        dl.end().unwrap();
        // Not without an open list.
        let mut dl = looked();
        dl.end().unwrap();
        assert_eq!(dl.may_rim(), Err(err::E_DL_STATE));
    }

    /// SPEC-L.10.3: `RIM` on the wire: 0x1A, `image` two bytes and two
    /// `f32`, little-endian, 11 bytes with the opcode; it decodes to what
    /// was written. SPEC-L.10.2: its values are checked.
    #[test]
    fn spec_l_10_3_rim_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.rim(&rim(7)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, RIM_BYTES + 1);
        assert_eq!(RIM_BYTES, 11);
        assert_eq!(b[at], 0x1A);
        assert_eq!(&b[at + 1..at + 3], &7u16.to_le_bytes());
        assert_eq!(&b[at + 3..at + 7], &2.5f32.to_le_bytes());
        assert_eq!(&b[at + 7..at + 11], &0.35f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Rim(rim(7))]);
        assert!(rim(7).values_valid());
        let broken: [fn(&mut Rim); 6] = [
            |r| r.image = 0,
            |r| r.strength = -0.1,
            |r| r.strength = 16.5,
            |r| r.width = 0.0,
            |r| r.width = 1.5,
            |r| r.width = f32::NAN,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut r = rim(7);
            f(&mut r);
            assert!(!r.values_valid(), "{i}");
        }
    }

    fn air() -> Air {
        Air {
            base: 1.5,
            falloff: 12.0,
        }
    }

    /// SPEC-L.12.1: an `AIR` stands after the `LOOK`, its `LIGHT`,
    /// `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS` and `RIM`, at most one,
    /// and needs the `LOOK`; nothing of the layer before it may come after
    /// it, while a `BEND`, a `GLASS` and sparks may.
    #[test]
    fn spec_l_12_1_air_stands_after_the_rims_and_before_the_bends() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.air(&air()), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.focus(&focus()).unwrap();
        dl.rim(&rim(4)).unwrap();
        dl.air(&air()).unwrap();
        assert_eq!(dl.air(&air()), Err(err::E_DL_STATE), "a second AIR");
        assert_eq!(dl.may_rim(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_focus(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_toon(), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_air(), Err(err::E_DL_STATE), "after a BEND");
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.end().unwrap();
        // Right after the LOOK, and a GLASS right after it.
        let mut dl = looked();
        dl.air(&air()).unwrap();
        dl.glass(&glass(1), 1, 3).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        dl.end().unwrap();
        assert_eq!(dl.may_air(), Err(err::E_DL_STATE));
    }

    /// SPEC-L.12.3: `AIR` on the wire: 0x1B and two `f32` little-endian, 9
    /// bytes with the opcode; it decodes to what was written. SPEC-L.12.2:
    /// its values are checked.
    #[test]
    fn spec_l_12_3_air_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.air(&air()).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, AIR_BYTES + 1);
        assert_eq!(AIR_BYTES, 9);
        assert_eq!(b[at], 0x1B);
        assert_eq!(&b[at + 1..at + 5], &1.5f32.to_le_bytes());
        assert_eq!(&b[at + 5..at + 9], &12.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Air(air())]);
        assert!(air().values_valid());
        assert!(Air {
            base: -1_048_576.0,
            falloff: 0.001
        }
        .values_valid());
        let broken: [fn(&mut Air); 5] = [
            |a| a.base = 2.0e6,
            |a| a.base = f32::NAN,
            |a| a.falloff = 0.0,
            |a| a.falloff = -1.0,
            |a| a.falloff = f32::INFINITY,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut a = air();
            f(&mut a);
            assert!(!a.values_valid(), "{i}");
        }
    }

    fn water() -> Water {
        Water {
            model: 3,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -0.2, 0.0, 0.0, 1.0, 0.0],
            colour: [0.05, 0.12, 0.15],
            time: 6.5,
            waves: [
                [0.3, 4.0, 0.05, 1.2],
                [1.9, 1.7, 0.02, 0.8],
                [0.0, 1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0, 0.0],
            ],
        }
    }

    /// SPEC-L.14.1: a `WATER` stands after the `LOOK`, its `LIGHT`,
    /// `SHADE`, `GRADE`, `RELIEF`, `TOON`, `FOCUS`, `RIM`, `AIR` and
    /// `BEND`, up to 16, and needs the `LOOK`; nothing of the layer before
    /// it may come after it, a `BEND` neither, while a `GLASS` and sparks
    /// may; and it counts as a `MESH` with its model's triangles and
    /// vertices.
    #[test]
    fn spec_l_14_1_water_stands_after_the_bends_and_before_the_glass() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.water(&water(), 2, 4), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.air(&air()).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        let (meshes, triangles) = (dl.meshes, dl.triangles);
        dl.water(&water(), 2, 4).unwrap();
        assert_eq!((dl.meshes, dl.triangles), (meshes + 1, triangles + 2));
        dl.water(&water(), 2, 4).unwrap();
        assert_eq!(dl.may_bend(1, 1, 3), Err(err::E_DL_STATE));
        assert_eq!(dl.may_air(), Err(err::E_DL_STATE));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        dl.glass(&glass(1), 1, 3).unwrap();
        assert_eq!(dl.may_water(2, 4), Err(err::E_DL_STATE), "after a GLASS");
        dl.end().unwrap();
        // Up to 16.
        let mut dl = looked();
        for _ in 0..16 {
            dl.water(&water(), 2, 4).unwrap();
        }
        assert_eq!(dl.water(&water(), 2, 4), Err(err::E_DL_FULL));
        dl.end().unwrap();
    }

    /// SPEC-L.14.3: `WATER` on the wire: 0x1C, the model's id, then the
    /// matrix, the colour, the time and four waves, little-endian, 133
    /// bytes with the opcode; it decodes to what was written. SPEC-L.14.2:
    /// its values are checked.
    #[test]
    fn spec_l_14_3_water_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, WATER_BYTES + 1);
        assert_eq!(WATER_BYTES, 133);
        assert_eq!(b[at], 0x1C);
        assert_eq!(&b[at + 1..at + 5], &3u32.to_le_bytes());
        assert_eq!(&b[at + 33..at + 37], &(-0.2f32).to_le_bytes());
        assert_eq!(&b[at + 53..at + 57], &0.05f32.to_le_bytes());
        assert_eq!(&b[at + 65..at + 69], &6.5f32.to_le_bytes());
        assert_eq!(&b[at + 69..at + 73], &0.3f32.to_le_bytes());
        assert_eq!(&b[at + 129..at + 133], &0.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Water(water())]);
        assert!(water().values_valid());
        let broken: [fn(&mut Water); 9] = [
            |w| w.matrix[3] = f32::NAN,
            |w| w.matrix[0] = 2.0e6,
            |w| w.colour[1] = 4.5,
            |w| w.time = f32::INFINITY,
            |w| w.time = -2.0e6,
            |w| w.waves[0][0] = 1001.0,
            |w| w.waves[1][1] = 0.0,
            |w| w.waves[2][2] = -0.1,
            |w| w.waves[3][3] = 2.0e5,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut w = water();
            f(&mut w);
            assert!(!w.values_valid(), "{i}");
        }
    }

    fn many(count: usize) -> Many {
        Many {
            model: 2,
            image: 4,
            gloss: 0.3,
            flags: 6,
            instances: (0..count)
                .map(|i| {
                    let x = i as f32;
                    (
                        [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0],
                        [1.0, 0.9, 0.8],
                    )
                })
                .collect(),
        }
    }

    /// SPEC-L.16.1: a `MANY` stands where a `BEND` may, in any order with
    /// them, before a `WATER` and a `GLASS`, with or without a `LOOK`;
    /// nothing of the layer before it may come after it; it counts as one
    /// `MESH` and its model once an instance, at most 65 536 instances.
    #[test]
    fn spec_l_16_1_many_stands_with_the_bends() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.many(&many(3), 2, 4).unwrap();
        assert_eq!((dl.meshes, dl.triangles, dl.vertices), (1, 6, 12));
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        assert_eq!(dl.may_look(), Err(err::E_DL_STATE));
        dl.end().unwrap();
        let mut dl = looked();
        dl.air(&air()).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        dl.many(&many(2), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        dl.many(&many(1), 2, 4).unwrap();
        assert_eq!(dl.may_air(), Err(err::E_DL_STATE));
        dl.water(&water(), 2, 4).unwrap();
        assert_eq!(dl.may_many(1, 2, 4), Err(err::E_DL_STATE), "after a WATER");
        dl.end().unwrap();
        // The count, and the instances of a list.
        let mut dl = looked();
        assert_eq!(dl.may_many(0, 1, 1), Err(err::E_ARG));
        assert_eq!(dl.may_many(4097, 1, 1), Err(err::E_ARG));
        for _ in 0..16 {
            dl.may_many(4096, 1, 1).unwrap();
            dl.many(&many(4096), 1, 1).unwrap();
        }
        assert_eq!(dl.may_many(1, 1, 1), Err(err::E_DL_FULL));
        dl.end().unwrap();
        // The triangles of every instance count.
        let mut dl = looked();
        assert_eq!(dl.may_many(4, 300_000, 3), Err(err::E_DL_FULL));
        dl.end().unwrap();
    }

    /// SPEC-L.16.3: `MANY` on the wire: 0x1D, the model, the image, the
    /// gloss, the flags and the count, then each instance's matrix and
    /// tint, little-endian, 14 + 60 · count bytes with the opcode; it
    /// decodes to what was written. SPEC-L.16.2: its values are checked.
    #[test]
    fn spec_l_16_3_many_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.many(&many(2), 2, 4).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, 14 + 120 + 1);
        assert_eq!(b[at], 0x1D);
        assert_eq!(&b[at + 1..at + 5], &2u32.to_le_bytes());
        assert_eq!(&b[at + 5..at + 7], &4u16.to_le_bytes());
        assert_eq!(&b[at + 7..at + 11], &0.3f32.to_le_bytes());
        assert_eq!(b[at + 11], 6);
        assert_eq!(&b[at + 12..at + 14], &2u16.to_le_bytes());
        // The second instance's x and its tint's blue.
        assert_eq!(
            &b[at + 14 + 60 + 12..at + 14 + 60 + 16],
            &1.0f32.to_le_bytes()
        );
        assert_eq!(&b[at + 14 + 120 - 4..at + 14 + 120], &0.8f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Many(many(2))]);
        assert!(many(2).values_valid());
        assert!(!many(0).values_valid());
        // SPEC-L.17.2: bit 3, without lines, is a `MANY`'s alone.
        let grass = Many {
            flags: 14,
            ..many(2)
        };
        assert!(grass.values_valid());
        assert!(!grass.mesh(0).values_valid());
        let broken: [fn(&mut Many); 4] = [
            |m| m.gloss = 1.5,
            |m| m.flags = 16,
            |m| m.instances[1].0[3] = f32::NAN,
            |m| m.instances[0].1[2] = 2.5,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut m = many(2);
            f(&mut m);
            assert!(!m.values_valid(), "{i}");
        }
    }

    fn matter(image: u16) -> Matter {
        Matter {
            image,
            map: 9,
            glow: 3.0,
        }
    }

    /// SPEC-L.18.1: a `MATTER` stands after the `AIR` and the rest of the
    /// layer's settings, up to 64 and one an image, and needs the `LOOK`;
    /// nothing before it may come after it, while a `BEND`, a `MANY` and a
    /// `WATER` may.
    #[test]
    fn spec_l_18_1_matter_stands_after_the_air() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.matter(&matter(4)), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.rim(&rim(4)).unwrap();
        dl.air(&air()).unwrap();
        dl.matter(&matter(4)).unwrap();
        dl.matter(&matter(5)).unwrap();
        assert_eq!(dl.matter(&matter(4)), Err(err::E_ARG), "a second for 4");
        assert_eq!(dl.may_air(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_rim(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_matter(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        for image in 1..=64 {
            dl.matter(&matter(image)).unwrap();
        }
        assert_eq!(dl.matter(&matter(65)), Err(err::E_DL_FULL));
        dl.end().unwrap();
    }

    /// SPEC-L.18.3: `MATTER` on the wire: 0x1E, `image` and `map` two bytes
    /// each and `glow`, 9 bytes with the opcode; it decodes to what was
    /// written. SPEC-L.18.2: its values are checked.
    #[test]
    fn spec_l_18_3_matter_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.matter(&matter(7)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, MATTER_BYTES + 1);
        assert_eq!(MATTER_BYTES, 9);
        assert_eq!(b[at], 0x1E);
        assert_eq!(&b[at + 1..at + 3], &7u16.to_le_bytes());
        assert_eq!(&b[at + 3..at + 5], &9u16.to_le_bytes());
        assert_eq!(&b[at + 5..at + 9], &3.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Matter(matter(7))]);
        for broken in [
            Matter {
                image: 0,
                ..matter(7)
            },
            Matter {
                map: 0,
                ..matter(7)
            },
            Matter {
                glow: 65.0,
                ..matter(7)
            },
            Matter {
                glow: f32::NAN,
                ..matter(7)
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
        }
    }

    fn cut(image: u16) -> Cut {
        Cut { image, edge: 0.5 }
    }

    /// SPEC-L.20.1: a `CUT` stands after the `MATTER` and the rest of the
    /// layer's settings, up to 64 and one an image, and needs no `LOOK`;
    /// nothing before it may come after it, while a `BEND`, a `MANY` and a
    /// `WATER` may.
    #[test]
    fn spec_l_20_1_cut_stands_after_the_matter() {
        let mut dl = open();
        assert_eq!(dl.cut(&cut(4)), Err(err::E_DL_STATE), "no SCENE");
        dl.scene(&hopp_scene()).unwrap();
        dl.cut(&cut(3)).unwrap();
        assert_eq!(dl.may_mesh(1, 3), Err(err::E_DL_STATE), "a MESH after it");
        dl.end().unwrap();
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        dl.cut(&cut(3)).unwrap();
        assert_eq!(dl.may_look(), Err(err::E_DL_STATE), "a LOOK after it");
        dl.end().unwrap();
        let mut dl = looked();
        dl.rim(&rim(4)).unwrap();
        dl.air(&air()).unwrap();
        dl.matter(&matter(4)).unwrap();
        dl.cut(&cut(4)).unwrap();
        dl.cut(&cut(5)).unwrap();
        assert_eq!(dl.cut(&cut(4)), Err(err::E_ARG), "a second for 4");
        assert_eq!(dl.may_matter(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_air(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_cut(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        for image in 1..=64 {
            dl.cut(&cut(image)).unwrap();
        }
        assert_eq!(dl.cut(&cut(65)), Err(err::E_DL_FULL));
        dl.end().unwrap();
    }

    fn mirror() -> Mirror {
        Mirror {
            height: 0.5,
            ripple: 6.0,
        }
    }

    /// SPEC-L.22.1: a `MIRROR` stands after the `CUT` and the rest of the
    /// layer's settings, one at most, and needs the `LOOK`; nothing before
    /// it may come after it, while a `BEND`, a `MANY` and a `WATER` may.
    #[test]
    fn spec_l_22_1_mirror_stands_after_the_cut() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.mirror(&mirror()), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.matter(&matter(4)).unwrap();
        dl.cut(&cut(4)).unwrap();
        dl.mirror(&mirror()).unwrap();
        assert_eq!(dl.mirror(&mirror()), Err(err::E_DL_STATE), "a second");
        assert_eq!(dl.may_cut(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_matter(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_mirror(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
    }

    /// SPEC-L.22.3: `MIRROR` on the wire: 0x20, `height` and `ripple`, 9
    /// bytes with the opcode; it decodes to what was written. SPEC-L.22.2:
    /// its values are checked.
    #[test]
    fn spec_l_22_3_mirror_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.mirror(&mirror()).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, MIRROR_BYTES + 1);
        assert_eq!(MIRROR_BYTES, 9);
        assert_eq!(b[at], 0x20);
        assert_eq!(&b[at + 1..at + 5], &0.5f32.to_le_bytes());
        assert_eq!(&b[at + 5..at + 9], &6.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Mirror(mirror())]);
        for broken in [
            Mirror {
                height: f32::NAN,
                ..mirror()
            },
            Mirror {
                height: 2.0e6,
                ..mirror()
            },
            Mirror {
                ripple: -1.0,
                ..mirror()
            },
            Mirror {
                ripple: 65.0,
                ..mirror()
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
            let mut dl = looked();
            assert_eq!(dl.mirror(&broken), Err(err::E_ARG));
        }
    }

    fn far() -> Far {
        Far {
            centre: [0.0, 0.0, 60.0],
            radius: 120.0,
            reach: 200.0,
        }
    }

    /// SPEC-L.24.1: a `FAR` stands after the `MIRROR` and the rest of the
    /// layer's settings, one at most, and needs no `LOOK`; nothing before
    /// it may come after it, while a `BEND`, a `MANY` and a `WATER` may.
    #[test]
    fn spec_l_24_1_far_stands_after_the_mirror() {
        let mut dl = open();
        assert_eq!(dl.far(&far()), Err(err::E_DL_STATE), "no SCENE");
        dl.scene(&hopp_scene()).unwrap();
        dl.far(&far()).unwrap();
        assert_eq!(dl.far(&far()), Err(err::E_DL_STATE), "a second");
        assert_eq!(dl.may_mesh(1, 3), Err(err::E_DL_STATE));
        dl.end().unwrap();
        let mut dl = looked();
        dl.cut(&cut(4)).unwrap();
        dl.mirror(&mirror()).unwrap();
        dl.far(&far()).unwrap();
        assert_eq!(dl.may_mirror(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_cut(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_far(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
    }

    /// SPEC-L.24.3: `FAR` on the wire: 0x21, the middle, the radius and the
    /// reach, 21 bytes with the opcode; it decodes to what was written.
    /// SPEC-L.24.2: its values are checked.
    #[test]
    fn spec_l_24_3_far_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.far(&far()).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, FAR_BYTES + 1);
        assert_eq!(FAR_BYTES, 21);
        assert_eq!(b[at], 0x21);
        assert_eq!(&b[at + 9..at + 13], &60.0f32.to_le_bytes());
        assert_eq!(&b[at + 13..at + 17], &120.0f32.to_le_bytes());
        assert_eq!(&b[at + 17..at + 21], &200.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Far(far())]);
        for broken in [
            Far {
                centre: [f32::NAN, 0.0, 0.0],
                ..far()
            },
            Far {
                centre: [0.0, 2.0e6, 0.0],
                ..far()
            },
            Far {
                radius: 0.0,
                ..far()
            },
            Far {
                reach: -1.0,
                ..far()
            },
            Far {
                radius: f32::INFINITY,
                ..far()
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
            let mut dl = looked();
            assert_eq!(dl.far(&broken), Err(err::E_ARG));
        }
    }

    fn sheer(image: u16) -> Sheer {
        Sheer { image, amount: 1.5 }
    }

    /// SPEC-L.26.1: a `SHEER` stands after the `FAR` and the rest of the
    /// layer's settings, up to 64 and one an image, and needs the `LOOK`;
    /// nothing before it may come after it, while a `BEND`, a `MANY` and a
    /// `WATER` may.
    #[test]
    fn spec_l_26_1_sheer_stands_after_the_far() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        assert_eq!(dl.sheer(&sheer(4)), Err(err::E_DL_STATE), "no LOOK");
        dl.look(&look()).unwrap();
        dl.mirror(&mirror()).unwrap();
        dl.far(&far()).unwrap();
        dl.sheer(&sheer(4)).unwrap();
        dl.sheer(&sheer(5)).unwrap();
        assert_eq!(dl.sheer(&sheer(4)), Err(err::E_ARG), "a second for 4");
        assert_eq!(dl.may_far(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_mirror(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_sheer(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        for image in 1..=64 {
            dl.sheer(&sheer(image)).unwrap();
        }
        assert_eq!(dl.sheer(&sheer(65)), Err(err::E_DL_FULL));
        dl.end().unwrap();
    }

    /// SPEC-L.26.3: `SHEER` on the wire: 0x22, `image` two bytes and
    /// `amount`, 7 bytes with the opcode; it decodes to what was written.
    /// SPEC-L.26.2: its values are checked.
    #[test]
    fn spec_l_26_3_sheer_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.sheer(&sheer(7)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, SHEER_BYTES + 1);
        assert_eq!(SHEER_BYTES, 7);
        assert_eq!(b[at], 0x22);
        assert_eq!(&b[at + 1..at + 3], &7u16.to_le_bytes());
        assert_eq!(&b[at + 3..at + 7], &1.5f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Sheer(sheer(7))]);
        for broken in [
            Sheer {
                image: 0,
                amount: 1.0,
            },
            Sheer {
                image: 1,
                amount: -0.5,
            },
            Sheer {
                image: 1,
                amount: 4.5,
            },
            Sheer {
                image: 1,
                amount: f32::NAN,
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
        }
    }

    fn wind(image: u16) -> Wind {
        Wind {
            image,
            x: 0.25,
            z: -0.5,
            phase: 2.0,
        }
    }

    /// SPEC-L.28.1: a `WIND` stands after the `SHEER` and the rest of the
    /// layer's settings, up to 64 and one an image, and needs no `LOOK`;
    /// nothing before it may come after it, while a `BEND`, a `MANY` and a
    /// `WATER` may.
    #[test]
    fn spec_l_28_1_wind_stands_after_the_sheer() {
        let mut dl = open();
        assert_eq!(dl.wind(&wind(4)), Err(err::E_DL_STATE), "no SCENE");
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        dl.wind(&wind(3)).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        dl.far(&far()).unwrap();
        dl.sheer(&sheer(4)).unwrap();
        dl.wind(&wind(4)).unwrap();
        dl.wind(&wind(5)).unwrap();
        assert_eq!(dl.wind(&wind(4)), Err(err::E_ARG), "a second for 4");
        assert_eq!(dl.may_sheer(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_far(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_mirror(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_wind(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        dl.wind(&wind(9)).unwrap();
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
        let mut dl = looked();
        for image in 1..=64 {
            dl.wind(&wind(image)).unwrap();
        }
        assert_eq!(dl.wind(&wind(65)), Err(err::E_DL_FULL));
        dl.end().unwrap();
    }

    /// SPEC-L.28.3: `WIND` on the wire: 0x23, `image` two bytes, `x`, `z`
    /// and `phase`, 15 bytes with the opcode; it decodes to what was
    /// written. SPEC-L.28.2: its values are checked.
    #[test]
    fn spec_l_28_3_wind_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.wind(&wind(7)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, WIND_BYTES + 1);
        assert_eq!(WIND_BYTES, 15);
        assert_eq!(b[at], 0x23);
        assert_eq!(&b[at + 1..at + 3], &7u16.to_le_bytes());
        assert_eq!(&b[at + 3..at + 7], &0.25f32.to_le_bytes());
        assert_eq!(&b[at + 7..at + 11], &(-0.5f32).to_le_bytes());
        assert_eq!(&b[at + 11..at + 15], &2.0f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Wind(wind(7))]);
        assert!(Wind {
            x: -1.0,
            z: 1.0,
            phase: core::f32::consts::TAU,
            ..wind(1)
        }
        .values_valid());
        for broken in [
            Wind {
                image: 0,
                ..wind(1)
            },
            Wind { x: 1.5, ..wind(1) },
            Wind {
                z: -1.01,
                ..wind(1)
            },
            Wind {
                x: f32::NAN,
                ..wind(1)
            },
            Wind {
                phase: -0.1,
                ..wind(1)
            },
            Wind {
                phase: 6.3,
                ..wind(1)
            },
            Wind {
                phase: f32::INFINITY,
                ..wind(1)
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
        }
    }

    fn clouds(image: u16) -> Clouds {
        Clouds {
            image,
            scale: 12.0,
            x: 0.25,
            z: 0.75,
            strength: 0.6,
        }
    }

    /// SPEC-L.30.1: a `CLOUDS` stands after the `WIND` and the rest of the
    /// layer's settings, one at most, and needs no `LOOK`; nothing before
    /// it may come after it, while a `BEND`, a `MANY` and a `WATER` may.
    #[test]
    fn spec_l_30_1_clouds_stand_after_the_wind() {
        let mut dl = open();
        assert_eq!(dl.clouds(&clouds(4)), Err(err::E_DL_STATE), "no SCENE");
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        dl.clouds(&clouds(3)).unwrap();
        assert_eq!(dl.clouds(&clouds(3)), Err(err::E_DL_STATE), "a second");
        dl.end().unwrap();
        let mut dl = looked();
        dl.sheer(&sheer(4)).unwrap();
        dl.wind(&wind(4)).unwrap();
        dl.clouds(&clouds(4)).unwrap();
        assert_eq!(dl.may_wind(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_sheer(), Err(err::E_DL_STATE));
        assert_eq!(dl.may_far(), Err(err::E_DL_STATE));
        dl.many(&many(1), 2, 4).unwrap();
        dl.bend(&bend(2, 1), 1, 3).unwrap();
        assert_eq!(dl.may_clouds(), Err(err::E_DL_STATE), "after a BEND");
        dl.water(&water(), 2, 4).unwrap();
        dl.end().unwrap();
    }

    /// SPEC-L.30.3: `CLOUDS` on the wire: 0x24, `image` two bytes and the
    /// four numbers, 19 bytes with the opcode; it decodes to what was
    /// written. SPEC-L.30.2: its values are checked.
    #[test]
    fn spec_l_30_3_clouds_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.clouds(&clouds(7)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, CLOUDS_BYTES + 1);
        assert_eq!(CLOUDS_BYTES, 19);
        assert_eq!(b[at], 0x24);
        assert_eq!(&b[at + 1..at + 3], &7u16.to_le_bytes());
        assert_eq!(&b[at + 3..at + 7], &12.0f32.to_le_bytes());
        assert_eq!(&b[at + 15..at + 19], &0.6f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Clouds(clouds(7))]);
        for broken in [
            Clouds {
                image: 0,
                ..clouds(1)
            },
            Clouds {
                scale: 0.0,
                ..clouds(1)
            },
            Clouds {
                scale: 2e6,
                ..clouds(1)
            },
            Clouds {
                x: 1.5,
                ..clouds(1)
            },
            Clouds {
                z: -0.1,
                ..clouds(1)
            },
            Clouds {
                strength: 1.1,
                ..clouds(1)
            },
            Clouds {
                strength: f32::NAN,
                ..clouds(1)
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
            let mut dl = looked();
            assert_eq!(dl.clouds(&broken), Err(err::E_ARG));
        }
    }

    /// SPEC-L.20.3: `CUT` on the wire: 0x1F, `image` two bytes and `edge`,
    /// 7 bytes with the opcode; it decodes to what was written.
    /// SPEC-L.20.2: its values are checked.
    #[test]
    fn spec_l_20_3_cut_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.cut(&cut(7)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, CUT_BYTES + 1);
        assert_eq!(CUT_BYTES, 7);
        assert_eq!(b[at], 0x1F);
        assert_eq!(&b[at + 1..at + 3], &7u16.to_le_bytes());
        assert_eq!(&b[at + 3..at + 7], &0.5f32.to_le_bytes());
        assert_eq!(decode(b).unwrap()[3..], [Op::Cut(cut(7))]);
        assert!(Cut {
            image: 1,
            edge: 0.01
        }
        .values_valid());
        assert!(Cut {
            image: 1,
            edge: 1.0
        }
        .values_valid());
        for broken in [
            Cut {
                image: 0,
                edge: 0.5,
            },
            Cut {
                image: 1,
                edge: 0.0,
            },
            Cut {
                image: 1,
                edge: 1.01,
            },
            Cut {
                image: 1,
                edge: f32::NAN,
            },
            Cut {
                image: 1,
                edge: f32::INFINITY,
            },
        ] {
            assert!(!broken.values_valid(), "{broken:?}");
        }
    }

    /// SPEC-I.2.5: `SHADE`, `GRADE` and `RELIEF` on the wire: their codes,
    /// their fields in order, little-endian, and 15, 21 and 7 bytes with
    /// the opcode; they decode to what was written.
    #[test]
    fn spec_i_2_5_shade_grade_and_relief_on_the_wire() {
        let mut dl = looked();
        let at = dl.bytes().len();
        dl.shade(&shade()).unwrap();
        dl.grade(&grade()).unwrap();
        dl.relief(&relief(4)).unwrap();
        dl.end().unwrap();
        let b = dl.bytes();
        assert_eq!(b.len() - at, SHADE_BYTES + GRADE_BYTES + RELIEF_BYTES + 1);
        assert_eq!((SHADE_BYTES, GRADE_BYTES, RELIEF_BYTES), (15, 21, 7));
        assert_eq!(b[at], 0x0F);
        assert_eq!(&b[at + 1..at + 5], &0.75f32.to_le_bytes());
        assert_eq!(&b[at + 5..at + 9], &0.6f32.to_le_bytes());
        assert_eq!((b[at + 9], b[at + 10]), (2, 8));
        assert_eq!(&b[at + 11..at + 15], &0.5f32.to_le_bytes());
        let g = at + 15;
        assert_eq!(b[g], 0x10);
        assert_eq!(&b[g + 1..g + 5], &1.1f32.to_le_bytes());
        assert_eq!(&b[g + 13..g + 17], &0.25f32.to_le_bytes());
        assert_eq!(&b[g + 17..g + 21], &0.5f32.to_le_bytes());
        let r = g + 21;
        assert_eq!(b[r], 0x11);
        assert_eq!(&b[r + 1..r + 3], &4u16.to_le_bytes());
        assert_eq!(&b[r + 3..r + 7], &0.02f32.to_le_bytes());
        assert_eq!(
            decode(b).unwrap()[3..],
            [
                Op::Shade(shade()),
                Op::Grade(grade()),
                Op::Relief(relief(4))
            ]
        );
    }

    /// SPEC-I.2.2 to SPEC-I.2.4: the values the calls try, which the one
    /// who draws tries again (SPEC-I.2.6).
    #[test]
    fn spec_i_2_2_shade_grade_and_relief_values_are_checked() {
        assert!(shade().values_valid());
        let broken: [fn(&mut Shade); 10] = [
            |s| s.ao_radius = 0.0,
            |s| s.ao_radius = 16.5,
            |s| s.ao_radius = f32::NAN,
            |s| s.ao_strength = -0.1,
            |s| s.ao_strength = 1.1,
            |s| s.soft = 5,
            |s| s.sharp = 0,
            |s| s.sharp = 17,
            |s| s.shafts = 4.5,
            |s| s.shafts = f32::INFINITY,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut sh = shade();
            b(&mut sh);
            assert!(!sh.values_valid(), "shade {i}");
        }
        let edge = Shade {
            ao_radius: vy_abi::m3::AO_RADIUS.0,
            ao_strength: 0.0,
            soft: 0,
            sharp: 1,
            shafts: 0.0,
        };
        assert!(edge.values_valid() && !edge.needs_depths());
        assert!(Shade {
            soft: 4,
            sharp: 16,
            ao_radius: 16.0,
            ao_strength: 1.0,
            shafts: 4.0
        }
        .values_valid());
        assert!(grade().values_valid());
        let broken: [fn(&mut Grade); 11] = [
            |g| g.saturation = -0.1,
            |g| g.saturation = 2.1,
            |g| g.contrast = 0.4,
            |g| g.contrast = 2.1,
            |g| g.warmth = -1.1,
            |g| g.warmth = 1.1,
            |g| g.vignette = -0.1,
            |g| g.vignette = 1.1,
            |g| g.contrast = f32::NAN,
            |g| g.sharpen = -0.1,
            |g| g.sharpen = 1.1,
        ];
        for (i, b) in broken.iter().enumerate() {
            let mut gr = grade();
            b(&mut gr);
            assert!(!gr.values_valid(), "grade {i}");
        }
        assert!(relief(1).values_valid());
        for depth in [0.0, 1.5, f32::NAN, -0.01] {
            assert!(!Relief { image: 1, depth }.values_valid(), "{depth}");
        }
        assert!(!relief(0).values_valid());
        assert!(Relief {
            image: 1,
            depth: 1.0
        }
        .values_valid());
    }

    /// SPEC-I.2.1: `SHADE`, `GRADE` and `RELIEF` need a `LOOK`, stand after
    /// its `LOOK` and `LIGHT` and before its `GLASS`, in that order, one
    /// `SHADE`, one `GRADE` and at most 64 `RELIEF`, one an image; nothing
    /// of the 3D part before them may come after them, and a refused call
    /// writes nothing.
    #[test]
    fn spec_i_2_1_the_order_of_shade_grade_and_relief() {
        // No list, no SCENE, no LOOK.
        let mut dl = DisplayList::new();
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 3).unwrap();
        dl.light(&light()).unwrap();
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        assert_eq!(dl.grade(&grade()), Err(err::E_DL_STATE));
        assert_eq!(dl.relief(&relief(1)), Err(err::E_DL_STATE));
        // Straight after the LOOK, or after its LIGHT, each may come.
        for k in 0..3 {
            for lit in [false, true] {
                let mut dl = looked();
                if lit {
                    dl.light(&light()).unwrap();
                }
                match k {
                    0 => dl.shade(&shade()).unwrap(),
                    1 => dl.grade(&grade()).unwrap(),
                    _ => dl.relief(&relief(1)).unwrap(),
                }
                assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
                assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
                assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
                dl.glass(&glass(1), 1, 3).unwrap();
            }
        }
        // In order, one SHADE and one GRADE.
        let mut dl = looked();
        dl.shade(&shade()).unwrap();
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        dl.grade(&grade()).unwrap();
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        assert_eq!(dl.grade(&grade()), Err(err::E_DL_STATE));
        dl.relief(&relief(1)).unwrap();
        assert_eq!(dl.grade(&grade()), Err(err::E_DL_STATE));
        // One RELIEF an image: a second is E_ARG and writes nothing.
        let before = (dl.bytes().len(), dl.op_count());
        assert_eq!(dl.relief(&relief(1)), Err(err::E_ARG));
        assert_eq!((dl.bytes().len(), dl.op_count()), before);
        assert!(dl.has_relief(1) && !dl.has_relief(2));
        dl.relief(&relief(2)).unwrap();
        dl.glass(&glass(1), 1, 3).unwrap();
        let before = (dl.bytes().len(), dl.op_count());
        assert_eq!(dl.relief(&relief(3)), Err(err::E_DL_STATE));
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        assert_eq!(dl.grade(&grade()), Err(err::E_DL_STATE));
        assert_eq!((dl.bytes().len(), dl.op_count()), before);
        // At most 64 RELIEF.
        let mut dl = looked();
        for i in 1..=vy_abi::m3::MAX_RELIEFS as u16 {
            dl.relief(&relief(i)).unwrap();
        }
        assert_eq!(dl.relief(&relief(65)), Err(err::E_DL_FULL));
        // A new list starts over: no LOOK, no RELIEF.
        dl.end().unwrap();
        dl.begin().unwrap();
        dl.scene(&hopp_scene()).unwrap();
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        dl.look(&look()).unwrap();
        dl.relief(&relief(1)).unwrap();
    }

    /// SPEC-K.3.1 to SPEC-K.3.3: `LETTER` is 27 bytes, `COMPOSE` 34 and
    /// `FIND` 26, each round-trips, and a list holds one `COMPOSE` and one
    /// `FIND` at most; a second is `E_ARG` and writes nothing.
    #[test]
    fn spec_k_3_sealed_ops_have_their_sizes() {
        let mut dl = open();
        let letter = Letter {
            x: 1.0,
            y: 2.0,
            w: 192.0,
            h: 40.5,
            letter: 7,
            look: 3,
            color: 0x1122_33FF,
            flags: 1,
        };
        let compose = Compose {
            x: 0.0,
            y: 500.0,
            w: 400.0,
            h: 60.0,
            talk: 2,
            node: 9,
            look: 1,
            color: 0x0000_00FF,
            max: 280,
        };
        let find = Find {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 30.0,
            node: 10,
            look: 0,
            color: 0x4444_44FF,
        };
        let mut at = dl.bytes().len();
        dl.letter(&letter).unwrap();
        assert_eq!(dl.bytes().len() - at, LETTER_BYTES);
        at = dl.bytes().len();
        dl.compose(&compose).unwrap();
        assert_eq!(dl.bytes().len() - at, COMPOSE_BYTES);
        at = dl.bytes().len();
        dl.find(&find).unwrap();
        assert_eq!(dl.bytes().len() - at, FIND_BYTES);
        assert_eq!(dl.has_boxes(), (true, true));
        let n = dl.bytes().len();
        assert_eq!(dl.compose(&compose), Err(err::E_ARG));
        assert_eq!(dl.find(&find), Err(err::E_ARG));
        assert_eq!((dl.bytes().len(), dl.op_count()), (n, 3));
        dl.end().unwrap();
        assert_eq!(
            decode(dl.bytes()).unwrap(),
            [Op::Letter(letter), Op::Compose(compose), Op::Find(find)]
        );
        dl.begin().unwrap();
        assert_eq!(dl.has_boxes(), (false, false));
        assert_eq!(
            Op::Find(find).sealed_box(),
            Some(("FIND", FIND_BYTES, 10, [0.0, 0.0, 200.0, 30.0]))
        );
        assert_eq!(Op::ClipPop.sealed_box(), None);
    }

    fn bend(model: u32, joints: usize) -> Bend {
        Bend {
            mesh: mesh(model),
            joints: (0..joints)
                .map(|j| {
                    let t = j as f32 * 0.25;
                    [1.0, 0.0, 0.0, t, 0.0, 1.0, 0.0, -t, 0.0, 0.0, 1.0, 0.5]
                })
                .collect(),
        }
    }

    /// SPEC-L.2.4: `BEND` on the wire: its code, the `MESH`'s fields,
    /// the number of joints and their matrices, little-endian, 74 + 48
    /// bytes a joint with the opcode; it decodes to what was written.
    #[test]
    fn spec_l_2_4_bend_on_the_wire() {
        for joints in [1, 3, 256] {
            let mut dl = open();
            dl.scene(&hopp_scene()).unwrap();
            let at = dl.bytes().len();
            let b = bend(9, joints);
            dl.bend(&b, 2, 4).unwrap();
            let written = &dl.bytes()[at..];
            assert_eq!(written.len(), 74 + 48 * joints);
            assert_eq!(written.len(), b.bytes());
            assert_eq!(written[0], op::BEND);
            assert_eq!(&written[1..5], &9u32.to_le_bytes());
            assert_eq!(&written[72..74], &(joints as u16).to_le_bytes());
            let last = f32::from_le_bytes(written[written.len() - 4..].try_into().unwrap());
            assert_eq!(last, 0.5);
            dl.end().unwrap();
            let ops = decode(dl.bytes()).unwrap();
            assert_eq!(ops[1], Op::Bend(b));
        }
    }

    /// SPEC-L.2.2: a `BEND`'s values: the `MESH`'s, 1 to 256 joints, and
    /// every number of a joint finite and at most 2^20.
    #[test]
    fn spec_l_2_2_bend_values_are_checked() {
        assert!(bend(1, 1).values_valid());
        assert!(bend(1, 256).values_valid());
        assert!(!bend(1, 0).values_valid());
        assert!(!bend(1, 257).values_valid());
        for bad in [f32::NAN, f32::INFINITY, 2.0e6] {
            let mut b = bend(1, 2);
            b.joints[1][7] = bad;
            assert!(!b.values_valid(), "{bad}");
        }
        let mut b = bend(1, 2);
        b.mesh.gloss = 2.0;
        assert!(!b.values_valid());
    }

    /// SPEC-L.2.3: a `BEND` comes after the `SCENE`, its `MESH`, `LOOK`,
    /// `LIGHT`, `SHADE`, `GRADE` and `RELIEF` and before its `GLASS`; after
    /// a `BEND` none of those may come but a `GLASS`; and a count of joints
    /// outside 1–256 is `E_ARG`. A refused call writes nothing.
    #[test]
    fn spec_l_2_3_bend_stands_after_relief_and_before_glass() {
        let mut dl = DisplayList::new();
        assert_eq!(dl.bend(&bend(1, 2), 1, 3), Err(err::E_DL_STATE));
        let mut dl = open();
        assert_eq!(dl.bend(&bend(1, 2), 1, 3), Err(err::E_DL_STATE));
        // After each op of the 3D part but GLASS.
        for k in 0..8 {
            let mut dl = open();
            dl.scene(&hopp_scene()).unwrap();
            match k {
                0 => {}
                1 => dl.mesh(&mesh(1), 1, 3).unwrap(),
                2 => dl.look(&look()).unwrap(),
                3 => dl.light(&light()).unwrap(),
                4 => {
                    dl.look(&look()).unwrap();
                    dl.shade(&shade()).unwrap();
                }
                5 => {
                    dl.look(&look()).unwrap();
                    dl.grade(&grade()).unwrap();
                }
                6 => {
                    dl.look(&look()).unwrap();
                    dl.relief(&Relief {
                        image: 3,
                        depth: 0.01,
                    })
                    .unwrap();
                }
                _ => dl.bend(&bend(2, 1), 1, 3).unwrap(),
            }
            dl.bend(&bend(1, 2), 1, 3).unwrap();
        }
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.look(&look()).unwrap();
        dl.bend(&bend(1, 2), 1, 3).unwrap();
        let before = (dl.bytes().len(), dl.op_count());
        assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
        assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
        assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
        assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
        assert_eq!(dl.grade(&grade()), Err(err::E_DL_STATE));
        assert_eq!(
            dl.relief(&Relief {
                image: 3,
                depth: 0.01
            }),
            Err(err::E_DL_STATE)
        );
        assert_eq!((dl.bytes().len(), dl.op_count()), before);
        // Joints outside 1-256: E_ARG, after the state and before the room.
        assert_eq!(dl.bend(&bend(1, 0), 1, 3), Err(err::E_ARG));
        assert_eq!(dl.bend(&bend(1, 257), 1, 3), Err(err::E_ARG));
        assert_eq!((dl.bytes().len(), dl.op_count()), before);
        dl.glass(&glass(1), 1, 3).unwrap();
        assert_eq!(dl.bend(&bend(1, 2), 1, 3), Err(err::E_DL_STATE));
        // After a 2D op the 3D part has ended.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.bend(&bend(1, 2), 1, 3), Err(err::E_DL_STATE));
    }

    /// SPEC-L.2.3: at most 1 024 `BEND` and 65 536 joints in them a list,
    /// and each `BEND` counts as a `MESH` against SPEC-D.4.3.
    #[test]
    fn spec_l_2_3_a_list_holds_1024_bend_and_65536_joints() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..vy_abi::m3::MAX_BENDS {
            dl.bend(&bend(1, 1), 1, 3).unwrap();
        }
        let before = dl.bytes().len();
        assert_eq!(dl.bend(&bend(1, 1), 1, 3), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before);
        // 256 BEND of 256 joints are 65 536 joints.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..256 {
            dl.bend(&bend(1, 256), 1, 3).unwrap();
        }
        assert_eq!(dl.bend(&bend(1, 1), 1, 3), Err(err::E_DL_FULL));
        assert_eq!(dl.may_bend(1, 1, 3), Err(err::E_DL_FULL));
        // MESH and BEND together: 4 096.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..vy_abi::m3::MAX_MESHES - 1 {
            dl.mesh(&mesh(1), 1, 3).unwrap();
        }
        dl.bend(&bend(1, 1), 1, 3).unwrap();
        assert_eq!(dl.bend(&bend(1, 1), 1, 3), Err(err::E_DL_FULL));
        assert_eq!(dl.glass(&glass(1), 1, 3), Err(err::E_DL_FULL));
        // Triangles and vertices together.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 999_990, 3).unwrap();
        dl.bend(&bend(2, 1), 10, 3).unwrap();
        assert_eq!(dl.bend(&bend(3, 1), 1, 3), Err(err::E_DL_FULL));
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.bend(&bend(1, 1), 1, 999_999).unwrap();
        assert_eq!(dl.bend(&bend(2, 1), 1, 2), Err(err::E_DL_FULL));
        // A new list starts over.
        dl.end().unwrap();
        dl.begin().unwrap();
        dl.scene(&hopp_scene()).unwrap();
        assert_eq!(dl.may_bend(256, 1, 3), Ok(()));
    }

    fn sparks(count: usize) -> Sparks {
        Sparks {
            image: 0,
            tint: [2.0, 1.0, 0.5],
            cells: 2,
            flags: vy_abi::m3::ADDITIVE as u8,
            sparks: (0..count)
                .map(|i| Spark {
                    at: [i as f32, 1.0, 5.0],
                    size: 0.25,
                    rgba: [255, 200, 100, 128],
                    cell: (i % 4) as u8,
                    zero: 0,
                    turn: 16_384,
                })
                .collect(),
        }
    }

    fn trail(count: usize) -> Trail {
        Trail {
            image: 0,
            tint: [1.0; 3],
            flags: 0,
            points: (0..count)
                .map(|i| TrailPoint {
                    at: [i as f32 * 0.1, 1.0, 5.0],
                    width: 0.2,
                    rgba: [200, 220, 255, (255 - i.min(255)) as u8],
                })
                .collect(),
        }
    }

    /// SPEC-L.4.4: `SPARKS` and `TRAIL` on the wire: their codes, the
    /// header and each spark or point, little-endian, 19 + 24 a spark and
    /// 18 + 20 a point with the opcode; they decode to what was written.
    #[test]
    fn spec_l_4_4_sparks_and_trail_on_the_wire() {
        for count in [1, 3, 16_384] {
            let mut dl = open();
            dl.scene(&hopp_scene()).unwrap();
            let at = dl.bytes().len();
            let s = sparks(count);
            dl.sparks(&s).unwrap();
            let written = &dl.bytes()[at..];
            assert_eq!(written.len(), 19 + 24 * count);
            assert_eq!(written.len(), s.bytes());
            assert_eq!(written[0], op::SPARKS);
            assert_eq!(&written[1..3], &0u16.to_le_bytes());
            assert_eq!(&written[3..7], &2.0f32.to_le_bytes());
            assert_eq!((written[15], written[16]), (2, 2));
            assert_eq!(&written[17..19], &(count as u16).to_le_bytes());
            // The first spark: x, y, z, size, the six bytes and the turn.
            assert_eq!(&written[19..23], &0.0f32.to_le_bytes());
            assert_eq!(&written[31..35], &0.25f32.to_le_bytes());
            assert_eq!(&written[35..41], &[255, 200, 100, 128, 0, 0]);
            assert_eq!(&written[41..43], &16_384u16.to_le_bytes());
            dl.end().unwrap();
            assert_eq!(decode(dl.bytes()).unwrap()[1], Op::Sparks(s));
        }
        for count in [2, 256] {
            let mut dl = open();
            dl.scene(&hopp_scene()).unwrap();
            let at = dl.bytes().len();
            let t = trail(count);
            dl.trail(&t).unwrap();
            let written = &dl.bytes()[at..];
            assert_eq!(written.len(), 18 + 20 * count);
            assert_eq!(written.len(), t.bytes());
            assert_eq!(written[0], op::TRAIL);
            assert_eq!(written[15], 0);
            assert_eq!(&written[16..18], &(count as u16).to_le_bytes());
            assert_eq!(&written[18 + 12..18 + 16], &0.2f32.to_le_bytes());
            assert_eq!(&written[18 + 16..18 + 20], &[200, 220, 255, 255]);
            dl.end().unwrap();
            assert_eq!(decode(dl.bytes()).unwrap()[1], Op::Trail(t));
        }
    }

    /// SPEC-L.4.1, SPEC-L.4.2: the values of a `SPARKS` and a `TRAIL`.
    #[test]
    fn spec_l_4_1_sparks_and_trail_values_are_checked() {
        assert!(sparks(1).values_valid());
        assert!(sparks(16_384).values_valid());
        assert!(!sparks(0).values_valid());
        assert!(!sparks(16_385).values_valid());
        let broken: [fn(&mut Sparks); 10] = [
            |s| s.tint[1] = 65.0,
            |s| s.tint[0] = -0.5,
            |s| s.cells = 0,
            |s| s.cells = 17,
            |s| s.flags = 1,
            |s| s.sparks[0].at[2] = f32::NAN,
            |s| s.sparks[0].size = -0.25,
            |s| s.sparks[0].size = 2.0e6,
            |s| s.sparks[3].cell = 4,
            |s| s.sparks[0].zero = 1,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut s = sparks(4);
            f(&mut s);
            assert!(!s.values_valid(), "{i}");
        }
        let mut s = sparks(4);
        s.cells = 16;
        s.sparks[0].cell = 255;
        assert!(s.values_valid());
        assert!(trail(2).values_valid());
        assert!(trail(256).values_valid());
        assert!(!trail(1).values_valid());
        assert!(!trail(257).values_valid());
        let broken: [fn(&mut Trail); 5] = [
            |t| t.tint[2] = 64.5,
            |t| t.flags = 4,
            |t| t.points[1].at[0] = f32::INFINITY,
            |t| t.points[1].width = -1.0,
            |t| t.points[0].width = f32::NAN,
        ];
        for (i, f) in broken.iter().enumerate() {
            let mut t = trail(3);
            f(&mut t);
            assert!(!t.values_valid(), "{i}");
        }
    }

    /// SPEC-L.4.3: `SPARKS` and `TRAIL` may follow any op of the 3D part
    /// and stand in any order with its `GLASS`; after them none of the
    /// rest of the part may come; a count outside 1–16 384 or 2–256 is
    /// `E_ARG` after the state and before the room. A refused call writes
    /// nothing.
    #[test]
    fn spec_l_4_3_sparks_and_trail_stand_among_the_glass() {
        let mut dl = DisplayList::new();
        assert_eq!(dl.sparks(&sparks(1)), Err(err::E_DL_STATE));
        let mut dl = open();
        assert_eq!(dl.trail(&trail(2)), Err(err::E_DL_STATE));
        for k in 0..11 {
            for which in 0..2 {
                let mut dl = open();
                dl.scene(&hopp_scene()).unwrap();
                match k {
                    0 => {}
                    1 => dl.mesh(&mesh(1), 1, 3).unwrap(),
                    2 => dl.look(&look()).unwrap(),
                    3 => dl.light(&light()).unwrap(),
                    4 => {
                        dl.look(&look()).unwrap();
                        dl.shade(&shade()).unwrap();
                    }
                    5 => {
                        dl.look(&look()).unwrap();
                        dl.grade(&grade()).unwrap();
                    }
                    6 => {
                        dl.look(&look()).unwrap();
                        dl.relief(&Relief {
                            image: 3,
                            depth: 0.01,
                        })
                        .unwrap();
                    }
                    7 => dl.bend(&bend(2, 1), 1, 3).unwrap(),
                    8 => dl.glass(&glass(1), 1, 3).unwrap(),
                    9 => dl.sparks(&sparks(2)).unwrap(),
                    _ => dl.trail(&trail(2)).unwrap(),
                }
                if which == 0 {
                    dl.sparks(&sparks(3)).unwrap();
                } else {
                    dl.trail(&trail(3)).unwrap();
                }
                // A GLASS after either.
                dl.glass(&glass(1), 1, 3).unwrap();
            }
        }
        for which in 0..2 {
            let mut dl = open();
            dl.scene(&hopp_scene()).unwrap();
            dl.look(&look()).unwrap();
            if which == 0 {
                dl.sparks(&sparks(1)).unwrap();
            } else {
                dl.trail(&trail(2)).unwrap();
            }
            let before = (dl.bytes().len(), dl.op_count());
            assert_eq!(dl.mesh(&mesh(1), 1, 3), Err(err::E_DL_STATE));
            assert_eq!(dl.look(&look()), Err(err::E_DL_STATE));
            assert_eq!(dl.light(&light()), Err(err::E_DL_STATE));
            assert_eq!(dl.shade(&shade()), Err(err::E_DL_STATE));
            assert_eq!(dl.grade(&grade()), Err(err::E_DL_STATE));
            assert_eq!(
                dl.relief(&Relief {
                    image: 3,
                    depth: 0.01
                }),
                Err(err::E_DL_STATE)
            );
            assert_eq!(dl.bend(&bend(1, 2), 1, 3), Err(err::E_DL_STATE));
            assert_eq!(dl.sparks(&sparks(0)), Err(err::E_ARG));
            assert_eq!(dl.sparks(&sparks(16_385)), Err(err::E_ARG));
            assert_eq!(dl.trail(&trail(1)), Err(err::E_ARG));
            assert_eq!(dl.trail(&trail(257)), Err(err::E_ARG));
            assert_eq!((dl.bytes().len(), dl.op_count()), before);
        }
        // After a 2D op the 3D part has ended.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        assert_eq!(dl.sparks(&sparks(1)), Err(err::E_DL_STATE));
        assert_eq!(dl.trail(&trail(2)), Err(err::E_DL_STATE));
    }

    /// SPEC-L.4.3: at most 65 536 sparks a list; each `SPARKS` and `TRAIL`
    /// counts as a `MESH` against SPEC-D.4.3, with two triangles and four
    /// vertices a spark and 2 · (count − 1) triangles and 2 · count
    /// vertices a trail.
    #[test]
    fn spec_l_4_3_a_list_holds_65536_sparks_and_counts_them_as_meshes() {
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..4 {
            dl.sparks(&sparks(16_384)).unwrap();
        }
        let before = dl.bytes().len();
        assert_eq!(dl.sparks(&sparks(1)), Err(err::E_DL_FULL));
        assert_eq!(dl.may_sparks(1), Err(err::E_DL_FULL));
        assert_eq!(dl.bytes().len(), before);
        // A trail still fits: it has no sparks.
        dl.trail(&trail(2)).unwrap();
        // The vertices: 999 996 of a MESH leave room for one spark of four.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 1, 999_996).unwrap();
        assert_eq!(dl.may_sparks(2), Err(err::E_DL_FULL));
        dl.sparks(&sparks(1)).unwrap();
        assert_eq!(dl.may_trail(2), Err(err::E_DL_FULL));
        // The triangles: 999 998 leave room for a trail of two points.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        dl.mesh(&mesh(1), 999_998, 3).unwrap();
        assert_eq!(dl.may_trail(3), Err(err::E_DL_FULL));
        dl.trail(&trail(2)).unwrap();
        // MESH, GLASS, SPARKS and TRAIL together: 4 096.
        let mut dl = open();
        dl.scene(&hopp_scene()).unwrap();
        for _ in 0..vy_abi::m3::MAX_MESHES - 2 {
            dl.mesh(&mesh(1), 1, 3).unwrap();
        }
        dl.sparks(&sparks(1)).unwrap();
        dl.trail(&trail(2)).unwrap();
        assert_eq!(dl.glass(&glass(1), 1, 3), Err(err::E_DL_FULL));
        assert_eq!(dl.may_sparks(1), Err(err::E_DL_FULL));
        assert_eq!(dl.may_trail(2), Err(err::E_DL_FULL));
    }
}
