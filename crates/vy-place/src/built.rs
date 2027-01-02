//! What is built on a place, and the thickets nobody sees through: walls,
//! roofs, jetties, and the shoots that stand before a wall of juniper. A place
//! has them only when its recipe does (`smide/bygge.py`, `smide/snar.py`): then
//! seven files lie after the other ones.

use alloc::vec::Vec;

use super::thrift::THING;
use super::{number, round, unfold, word, Block, Form, Opening, Pack};
use vy_sdk::error::VyError;
use vy_sdk::frame::Frame;
use vy_sdk::m3::{self, Cut, Glass, Mesh, RawModel, Relief, Sheer, Wind};
use vy_sdk::math::{cos, sin};
use vy_sdk::prelude::ResourceId;
use vy_sdk::sight::{self, Sight};
use vy_sdk::space::{add, cross, dot, place, scale, sub, unit, TAU, V3};

/// How many files they are, after the place's own: the models, and pictures of
/// the thicket, of its shoots, of boards, of timber and of a roof, what is seen
/// from where, and a picture of what is in the air. As `BYGGDA` in
/// `smide/ny_plats.py` has them.
pub const BUILT_FILES: u16 = 8;
const MODELS: u16 = 0;
const THICKET: u16 = 1;
const SHOOTS: u16 = 2;
const BOARDS: u16 = 3;
const TIMBER: u16 = 4;
const ROOF: u16 = 5;
const SEEN: u16 = 6;
const WEATHER: u16 = 7;

/// Where a layer has its picture.
#[derive(Clone, Copy, PartialEq)]
enum Of {
    /// One of these files.
    Built(u16),
    /// The place's own rock, what lies under its water or on its ice, and its
    /// ground.
    Rock,
    Bed,
    Ground,
    /// Its corners' colours alone.
    Plain,
}

/// The layers of `bygg.bin`: the picture, how light, how it shines, and
/// whether it throws a shadow.
const LAYERS: [(Of, f32, f32, bool); 15] = [
    // (Needles and leaves do not shine: between them it is to be dark.)
    (Of::Built(THICKET), 1.15, 0.0, true),
    (Of::Built(SHOOTS), 1.15, 0.0, false),
    (Of::Built(BOARDS), 1.0, 0.06, true),
    (Of::Built(TIMBER), 1.0, 0.07, true),
    (Of::Built(ROOF), 1.0, 0.12, true),
    (Of::Rock, 1.15, 0.10, true),
    (Of::Plain, 1.0, 0.25, true),
    (Of::Plain, 1.0, 0.92, false),
    (Of::Bed, 1.0, 0.25, false),
    (Of::Plain, 1.0, 0.0, false),
    (Of::Plain, 1.0, 0.9, false),
    (Of::Ground, 1.0, 0.10, true),
    (Of::Plain, 1.0, 0.0, false),
    (Of::Plain, 1.0, 0.0, false),
    (Of::Bed, 1.0, 0.6, false),
];
/// The daylight in a window that nobody sees out through: as light as the sky
/// is. And the panes one does see through.
const DAY: usize = 9;
const PANES: usize = 10;
/// A window with a lamp behind it, what its light does to the ground before it,
/// and what is seen in the ice: cracks, bubbles and frost.
const LIT: usize = 12;
const SHEEN: usize = 13;
const ICE: usize = 14;
/// Those that are glass.
const CLEAR: [usize; 4] = [SHALLOWS, PANES, SHEEN, ICE];
/// The one that is glass: what lies under the water, for a client that does
/// not see down through it.
const SHALLOWS: usize = 8;

/// Shoots as they are written (`kortlista` in `smide/facit.py`): where each
/// stands, which way is out, how it is turned, how large it is, which picture
/// it has and its colour.
struct Shoots<'a> {
    low: V3,
    wide: V3,
    each: &'a [u8],
}

/// Where each picture lies: its left and upper edge, and how wide and high it
/// is, in points of 1 024. As `RUTOR` in `smide/snar.py`.
const PICTURES: [[f32; 4]; 10] = [
    [0.0, 0.0, 256.0, 320.0],
    [256.0, 0.0, 256.0, 320.0],
    [512.0, 0.0, 256.0, 320.0],
    [768.0, 0.0, 256.0, 320.0],
    [0.0, 320.0, 320.0, 320.0],
    [320.0, 320.0, 320.0, 320.0],
    [640.0, 320.0, 384.0, 320.0],
    [0.0, 640.0, 384.0, 384.0],
    [384.0, 640.0, 320.0, 384.0],
    [704.0, 640.0, 320.0, 384.0],
];

impl<'a> Shoots<'a> {
    const HEAD: usize = 8 + 24;
    const EACH: usize = 14;

    fn read(b: &'a [u8]) -> Option<Self> {
        if word(b, 0) != 0xFFFF_0002 {
            return None;
        }
        let n = |k: usize| number(b, 8 + 4 * k);
        let end = Self::HEAD.checked_add(Self::EACH.checked_mul(word(b, 4) as usize)?)?;
        Some(Shoots {
            low: [n(0), n(1), n(2)],
            wide: [n(3), n(4), n(5)],
            each: b.get(Self::HEAD..end)?,
        })
    }

    /// All of them as one model.
    fn grown(&self) -> RawModel {
        let many = self.each.len() / Self::EACH;
        let mut m = RawModel::with_room(4 * many, 2 * many);
        for b in self.each.chunks_exact(Self::EACH) {
            let at = |k: usize| self.low[k] + self.wide[k] * super::half(b, 2 * k) / 65_535.0;
            let foot = [at(0), at(1), at(2)];
            let out = unfold(b[6], b[7]);
            let turn = 0.5 * TAU * f32::from(b[8] as i8) / 127.0;
            let high = f32::from(b[9]) / 200.0;
            let [x, y, w, h] = PICTURES[usize::from(b[10]) % PICTURES.len()];
            // Up along the wall, or down, and a little out from it either way; one
            // that lies on the water has no up but its own.
            let flat = out[1] > 0.9;
            let up = if flat {
                [sin(turn), 0.0, cos(turn)]
            } else {
                let side = unit(cross([0.0, 1.0, 0.0], out));
                let (along, over) = (cos(turn), sin(turn));
                let steep = add([0.0, 0.90 * along, 0.0], scale(out, 0.36 * along.abs()));
                unit(add(steep, scale(side, over)))
            };
            let side = scale(unit(cross(up, out)), 0.5 * high * w / h);
            let lit = unit(add(out, [0.0, 0.55, 0.0]));
            let colour = [b[11], b[12], b[13]].map(|v| (u16::from(v) * 2).min(255) as u8);
            let mut first = None;
            for (across, along) in [(-1.0, 0.0), (1.0, 0.0), (-1.0, 1.0), (1.0, 1.0)] {
                let p = add(add(foot, scale(side, across)), scale(up, high * along));
                let uv = [
                    (x + w * (0.5 + 0.496 * across)) / 1024.0,
                    (y + h * (0.996 - 0.992 * along)) / 1024.0,
                ];
                let id = m.vertex(p, lit, uv, colour);
                first = first.or(id);
            }
            if let Some(k) = first {
                m.triangle(k, k + 2, k + 1);
                m.triangle(k + 1, k + 2, k + 3);
            }
        }
        m
    }
}

/// Which parts of the place can be seen, or throw a shadow that can, from each
/// square of it where someone may stand (`smide/syn.py`): among thickets six
/// metres high most of it never is. The parts are numbered as the page has
/// them: the ground's coats, what is built, and what stands.
#[derive(Default)]
pub(super) struct Seen {
    bytes: Vec<u8>,
    half: [f32; 2],
    cell: f32,
    across: [usize; 2],
    parts: usize,
}

impl Seen {
    const HEAD: usize = 32;

    fn read(bytes: Vec<u8>) -> Option<Self> {
        if bytes.get(..4) != Some(b"SYN1") {
            return None;
        }
        let whole = |k: usize| word(&bytes, 16 + 4 * k) as usize;
        let (across, parts, sorts) = ([whole(0), whole(1)], whole(2), whole(3));
        let cells = across[0].checked_mul(across[1])?;
        let long = Self::HEAD
            .checked_add(cells.checked_mul(3)?)?
            .checked_add(parts.div_ceil(8).checked_mul(sorts)?)?;
        (bytes.len() >= long).then_some(Seen {
            half: [number(&bytes, 4), number(&bytes, 8)],
            cell: number(&bytes, 12).max(0.1),
            across,
            parts,
            bytes,
        })
    }

    /// The parts to be listed for an eye at `eye`, or `None` for all of them:
    /// from over the place, and where nobody was reckoned to stand.
    pub fn from(&self, eye: V3) -> Option<&[u8]> {
        let [x, z] = [(eye[0], 0), (eye[2], 1)].map(|(at, k)| (at + self.half[k]) / self.cell);
        if x < 0.0 || z < 0.0 || x as usize >= self.across[0] || z as usize >= self.across[1] {
            return None;
        }
        let (cells, k) = (
            self.across[0] * self.across[1],
            z as usize * self.across[0] + x as usize,
        );
        let sort = super::half(&self.bytes, Self::HEAD + 2 * k) as usize;
        let high = 0.05 * f32::from(*self.bytes.get(Self::HEAD + 2 * cells + k)?);
        if sort == 0xFFFF || eye[1] > high {
            return None;
        }
        let each = self.parts.div_ceil(8);
        let at = Self::HEAD + 3 * cells + each * sort;
        self.bytes.get(at..at + each)
    }
}

/// Whether part `k` is one of `parts` ([`Seen::from`]).
pub(super) fn among(parts: Option<&[u8]>, k: usize) -> bool {
    parts.is_none_or(|b| b.get(k / 8).is_none_or(|v| v & 1 << (k % 8) != 0))
}

/// Whether a part that throws a shadow is so near the eye that the light about
/// it is wrong without it, also when it is behind.
pub(super) fn about(sight: &Sight, (mid, half): &Block) -> bool {
    let eye = sight.eye();
    let off = |k: usize| ((mid[k] - eye[k]).abs() - half[k]).max(0.0);
    let d = [off(0), off(1), off(2)];
    dot(d, d) < ABOUT * ABOUT
}

const ABOUT: f32 = 9.0;
/// How far the wind may take a shoot, metres.
const SWAYS: f32 = 0.15;

/// How far off the shoots on a thicket are drawn.
const SHOOTS_TO: f32 = 45.0;

fn near(sight: &Sight, mid: V3, r: f32, off: f32) -> bool {
    let d = sub(mid, sight.eye());
    dot(d, d) < (r + off) * (r + off)
}

/// All of it.
#[derive(Default)]
pub(super) struct Built {
    /// Its first file in the package, or 0 when the place has none; and the
    /// number of each where they do not lie in a row.
    first: u16,
    files: &'static [u16],
    open: Option<(Pack, usize)>,
    opening: Opening,
    coats: Vec<(usize, Form, Block)>,
    /// What is seen from where, and how many parts the ground has before these.
    pub seen: Seen,
    pub before: usize,
    done: bool,
}

impl Built {
    /// The one whose files begin at `first`, or are these.
    pub fn new(first: u16, files: Option<&'static [u16]>) -> Self {
        Built {
            first,
            files: files.unwrap_or_default(),
            ..Self::default()
        }
    }

    /// The picture of what is in the air (`super::weather`).
    pub fn weather(&self) -> ResourceId {
        self.id(WEATHER)
    }

    fn id(&self, k: u16) -> ResourceId {
        ResourceId(
            self.files
                .get(usize::from(k))
                .copied()
                .unwrap_or(self.first + k),
        )
    }

    /// Whether the place has none of it.
    pub fn none(&self) -> bool {
        self.first == 0
    }

    /// Some more of it; true when all of it is there, or there is none.
    pub fn builds(&mut self, portion: usize) -> Result<bool, VyError> {
        if self.first == 0 || self.done {
            return Ok(true);
        }
        let id = self.id(MODELS);
        let Some((pack, at)) = &mut self.open else {
            self.open = Some((Pack::new(vy_sdk::res::read(id)?), 0));
            return Ok(false);
        };
        let mut spent = 0;
        while let Some((layer, model)) = pack.get(*at) {
            // A shoot is written small and is ten times as much when grown.
            let shoots = Shoots::read(model);
            let long = if shoots.is_some() { 10 } else { 1 } * model.len();
            if spent > 0 && spent + long > portion {
                return Ok(false);
            }
            let (form, block) = if let Some(shoots) = shoots {
                let m = shoots.grown();
                let bytes = m.to_bytes();
                let (mid, half) = sight::block(&bytes);
                let form = (m3::upload(&bytes)?, super::fuel(m.triangles()));
                (form, (mid, add(half, [SWAYS; 3])))
            } else {
                match self.opening.goes_on(model)? {
                    Some(there) => there,
                    None => return Ok(false),
                }
            };
            self.coats.push((layer, form, block));
            spent += long;
            *at += 1;
        }
        self.open = None;
        self.seen = Seen::read(vy_sdk::res::read(self.id(SEEN))?).unwrap_or_default();
        self.done = true;
        Ok(true)
    }

    /// How many parts there are before what stands.
    pub fn parts(&self) -> usize {
        self.before + self.coats.len()
    }

    fn image(&self, of: Of, [rock, bed, ground]: [ResourceId; 3]) -> Option<ResourceId> {
        match of {
            Of::Built(k) => Some(self.id(k)),
            Of::Rock => Some(rock),
            Of::Bed => Some(bed),
            Of::Ground => Some(ground),
            Of::Plain => None,
        }
    }

    /// Among the meshes, with the sky as bright as `day`; what they cost.
    pub fn meshes(
        &self,
        f: &mut Frame,
        sight: &Sight,
        own: [ResourceId; 3],
        day: f32,
    ) -> Result<f32, VyError> {
        let mut laid = 0.0;
        let (parts, here) = (self.seen.from(sight.eye()), place([0.0; 3], 0.0));
        for (k, (layer, (id, fuel), block)) in self.coats.iter().enumerate() {
            let Some(&(of, tint, gloss, casts)) = LAYERS.get(*layer) else {
                continue;
            };
            if CLEAR.contains(layer) || !among(parts, self.before + k) {
                continue;
            }
            let shade = || about(sight, block) || sight.sees_block_shadow(block);
            let seen = sight.sees_block(block) || casts && shade();
            // (Shoots a hand long are not missed where they are a few pixels.)
            let (mid, r) = round(*block);
            if !seen || of == Of::Built(SHOOTS) && !near(sight, mid, r, SHOOTS_TO) {
                continue;
            }
            let mut mesh = Mesh::new(here);
            mesh.image = self.image(of, own);
            (mesh.gloss, mesh.tint, mesh.casts) = (gloss, [tint; 3], casts);
            if *layer == DAY {
                (mesh.unlit, mesh.receives, mesh.tint) = (true, false, [0.45 * day; 3]);
            }
            if *layer == LIT {
                (mesh.unlit, mesh.receives, mesh.tint) = (true, false, [2.0; 3]);
            }
            f.mesh(*id, &mesh)?;
            laid += fuel + THING;
        }
        Ok(laid)
    }

    /// How deep its pictures are.
    pub fn reliefs(&self, f: &mut Frame) -> Result<(), VyError> {
        for (image, depth) in [
            (THICKET, 0.035),
            (BOARDS, 0.012),
            (TIMBER, 0.010),
            (ROOF, 0.03),
        ] {
            if self.first > 0 {
                let image = self.id(image);
                f.relief(&Relief { image, depth })?;
            }
        }
        Ok(())
    }

    /// Where the shoots are cut out.
    pub fn cuts(&self, f: &mut Frame) -> Result<(), VyError> {
        if self.first == 0 {
            return Ok(());
        }
        let (image, edge) = (self.id(SHOOTS), 0.42);
        f.cut(&Cut { image, edge })
    }

    /// How much light goes through them.
    pub fn sheers(&self, f: &mut Frame) -> Result<(), VyError> {
        if self.first == 0 {
            return Ok(());
        }
        let (image, amount) = (self.id(SHOOTS), 0.30);
        f.sheer(&Sheer { image, amount })
    }

    /// How they sway: little, for nobody is to be hidden by it.
    pub fn sways(&self, f: &mut Frame, wind: f32, phase: f32) -> Result<(), VyError> {
        if self.first == 0 {
            return Ok(());
        }
        let x = 0.010 * wind;
        f.wind(&Wind {
            image: self.id(SHOOTS),
            x,
            z: 0.55 * x,
            phase,
        })
    }

    /// The bottom painted over the water: among the glass.
    pub fn glass(&self, f: &mut Frame, sight: &Sight, bed: ResourceId) -> Result<(), VyError> {
        let parts = self.seen.from(sight.eye());
        for (k, (layer, (id, _), block)) in self.coats.iter().enumerate() {
            let seen = sight.sees_block(block) && among(parts, self.before + k);
            if !CLEAR.contains(layer) || !seen {
                continue;
            }
            if *layer == PANES {
                let mut pane = Glass::new(place([0.0; 3], 0.0), 0.05);
                (pane.gloss, pane.tint) = (0.9, [0.5; 3]);
                f.glass(*id, &pane)?;
                continue;
            }
            if *layer == SHEEN {
                let mut sheen = Glass::new(place([0.0; 3], 0.0), 1.0);
                sheen.additive = true;
                f.glass(*id, &sheen)?;
                continue;
            }
            if *layer == ICE {
                let mut ice = Glass::new(place([0.0; 3], 0.0), 1.0);
                (ice.image, ice.gloss) = (Some(bed), 0.3);
                (ice.unlit, ice.receives) = (false, false);
                f.glass(*id, &ice)?;
                continue;
            }
            // The bottom as it is seen through a hand's depth of sea.
            let mut glass = Glass::new(place([0.0; 3], 0.0), 0.86);
            (glass.image, glass.gloss) = (Some(bed), 0.0);
            glass.tint = [0.10, 0.25, 0.27];
            (glass.unlit, glass.receives) = (false, true);
            f.glass(*id, &glass)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two squares of two metres and ten parts: in the first somebody stands and
    /// sees the first part and the last, in the other nobody was reckoned to.
    #[test]
    fn only_what_is_seen_from_a_square_is_listed_there() {
        let mut b = b"SYN1".to_vec();
        for v in [2.0f32, 1.0, 2.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [2u32, 1, 10, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[0, 0, 255, 255, 60, 0, 0b0000_0001, 0b0000_0010]);
        let seen = Seen::read(b.clone()).expect("a list");
        let parts = seen.from([-1.0, 1.7, 0.0]);
        let listed: Vec<usize> = (0..10).filter(|&k| among(parts, k)).collect();
        assert_eq!(listed, [0, 9]);
        // Over three metres up, in the other square and outside both: all.
        for eye in [[-1.0, 3.2, 0.0], [1.0, 1.7, 0.0], [5.0, 1.7, 0.0]] {
            assert!(seen.from(eye).is_none(), "{eye:?}");
        }
        assert!((0..10).all(|k| among(None, k)));
        assert!(Seen::read(b[..b.len() - 1].to_vec()).is_none());
        assert!(Seen::default().from([0.0; 3]).is_none());
    }

    /// Two shoots: one on a wall that faces east, one on the water.
    #[test]
    fn a_shoot_stands_along_its_wall_and_reaches_little_out_of_it() {
        let mut b = Vec::new();
        for v in [0xFFFF_0002u32, 2] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [1.0f32, 0.0, 2.0, 1.0, 2.0, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[0, 0, 0, 0, 0, 0, 127, 0, 0, 80, 1, 128, 128, 128]);
        b.extend_from_slice(&[255, 255, 0, 0, 255, 255, 0, 0, 0, 100, 6, 64, 64, 64]);
        let shoots = Shoots::read(&b).expect("shoots");
        let m = shoots.grown();
        assert_eq!((m.vertices(), m.triangles()), (8, 4));
        let bytes = m.to_bytes();
        let at = |k: usize| [0, 1, 2].map(|i| number(&bytes, 8 + 36 * k + 4 * i));
        // Forty centimetres high, and out no more than a third of that.
        let tip = at(2);
        assert!(
            (tip[1] - 0.37).abs() < 0.02 && tip[0] - 1.0 < 0.16,
            "{tip:?}"
        );
        // The other one lies flat.
        assert!((4..8).all(|k| at(k)[1].abs() < 1.0e-4));
        assert!(Shoots::read(&b[..b.len() - 1]).is_none());
        assert!(Shoots::read(&bytes).is_none());
    }
}
