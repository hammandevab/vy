//! The deck's and the harbour's things: barrels, crates, lanterns, coils of
//! rope, the wheel, cannons, a fishing boat and the lighthouse. Each is a
//! drawn model brought in by `vy-dev import` (`res/*.vyt`, its painted
//! image `res/*-0.png`, `res/FIGURER.md`), standing on y = 0 at its own
//! height, and stands still: its meshes are worked out once, when its
//! parts are uploaded, a part a frame.

use alloc::vec::Vec;
use vy_sdk::asset::Asset;
use vy_sdk::m3::{Instance, Mesh, ModelId};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::world::DECK;
use crate::{
    BAT_BILD, FYR_BILD, KANON_BILD, LADA_BILD, LYKTA_BILD, REP_BILD, RODER_BILD, TUNNA_BILD,
};

static TUNNA: &[u8] = include_bytes!("../res/tunna.vyt");
static LADA: &[u8] = include_bytes!("../res/lada.vyt");
static LYKTA: &[u8] = include_bytes!("../res/lykta.vyt");
static REP: &[u8] = include_bytes!("../res/rep.vyt");
static RODER: &[u8] = include_bytes!("../res/roder.vyt");
static KANON: &[u8] = include_bytes!("../res/kanon.vyt");
static BAT: &[u8] = include_bytes!("../res/bat.vyt");
static FYR: &[u8] = include_bytes!("../res/fyr.vyt");

/// Where the lanterns hang: on the posts at the rails, below the arm
/// (`world.rs`), each a post's place and turn.
pub(crate) const POSTS: [(f32, f32, f32); 3] =
    [(-4.15, 3.0, 0.0), (4.15, 13.5, PI), (-4.15, 15.0, 0.0)];

/// A lantern's place under its post's arm, in the post's space; its light
/// is at the middle of the lantern.
pub(crate) const UNDER_ARM: V3 = [0.42, 1.58, 0.0];
pub(crate) const LANTERN_MIDDLE: V3 = [0.42, 1.77, 0.0];

/// One kind of thing: its asset, its parts uploaded so far, its image and
/// where each of it stands, each a matrix.
pub(crate) struct Ting {
    asset: Asset<'static>,
    ids: Vec<ModelId>,
    image: ResourceId,
    at: Vec<M34>,
    /// Whether it casts a shadow: what is far casts none.
    casts: bool,
}

impl Ting {
    fn new(
        bytes: &'static [u8],
        image: ResourceId,
        at: Vec<M34>,
        casts: bool,
    ) -> Result<Self, VyError> {
        Ok(Ting {
            asset: Asset::parse(bytes).map_err(|_| VyError::Arg)?,
            ids: Vec::new(),
            image,
            at,
            casts,
        })
    }

    /// Every part is uploaded.
    pub(crate) fn ready(&self) -> bool {
        self.ids.len() == self.asset.parts.len()
    }

    /// Uploads the next part, if there is one (SPEC-5.3.3).
    pub(crate) fn upload_next(&mut self) -> Result<(), VyError> {
        self.asset.upload_next(&mut self.ids).map(|_| ())
    }

    /// Its meshes, one a part where each of it stands, in its rest pose.
    /// Each part once with every place it stands, as instances (ABI 1.9,
    /// SPEC-L.16): the part's model, its mesh (whose image, gloss and
    /// flags all share) and the instances.
    pub(crate) fn many(&self) -> Vec<(ModelId, Mesh, Vec<Instance>)> {
        let world = self.asset.world(&self.asset.rest());
        let mut out = Vec::new();
        for (part, &id) in self.asset.parts.iter().zip(&self.ids) {
            let mut m = Mesh::new(IDENTITY);
            m.gloss = 0.0;
            m.unlit = part.unlit;
            m.casts = self.casts;
            if part.image.is_some() {
                m.image = Some(self.image);
            }
            let instances = self
                .at
                .iter()
                .map(|at| Instance {
                    matrix: mul(at, &world[part.node as usize]),
                    tint: part.tint,
                })
                .collect();
            out.push((id, m, instances));
        }
        out
    }
}

/// The quay's top, where its barrels and crates stand.
const QUAY: f32 = 1.4;

/// Barrels and crates on the quay: groups along it from the stern to far
/// ahead, each a few barrels round a stack of crates, turned by a fixed
/// pattern so that no two look placed alike.
fn on_the_quay() -> (Vec<M34>, Vec<M34>) {
    let (mut barrels, mut crates) = (Vec::new(), Vec::new());
    let groups = [
        (-12.0f32, -4.0f32),
        (-13.5, 6.0),
        (-11.8, 15.5),
        (-14.2, 24.0),
    ];
    for (g, &(x, z)) in groups.iter().enumerate() {
        let turn = 0.7 * g as f32;
        for k in 0..3 {
            let a = turn + 2.1 * k as f32;
            let (dx, dz) = (0.9 * libm::cosf(a), 0.9 * libm::sinf(a));
            barrels.push(place([x + dx + 1.6, QUAY, z + dz], a));
        }
        crates.push(place([x, QUAY, z], turn));
        crates.push(place([x + 0.1, QUAY + 0.72, z - 0.05], turn + 0.3));
        if g % 2 == 0 {
            crates.push(place([x - 0.8, QUAY, z + 0.6], turn - 0.4));
        }
    }
    (barrels, crates)
}

/// A place on the deck, turned `a` about y.
fn on_deck(x: f32, z: f32, y: f32, a: f32) -> M34 {
    place([x, DECK + y, z], a)
}

/// Every kind of thing, read (not yet uploaded), in the order they are
/// uploaded.
pub(crate) fn all() -> Result<Vec<Ting>, VyError> {
    let barrels = [
        (3.45f32, 11.0f32, 0.0f32, 0.3f32),
        (2.75, 11.3, 0.0, 1.1),
        (3.4, 11.75, 0.0, 2.0),
        (3.1, 11.4, 1.0, 0.7),
        (-3.4, -1.5, 0.0, 0.4),
        (-3.35, -0.75, 0.0, 1.9),
        (-2.65, 5.0, 0.0, 2.6),
    ];
    let crates = [
        (-3.3f32, 7.0f32, 0.0f32, 0.2f32),
        (-2.5, 7.3, 0.0, -0.3),
        (-3.15, 7.1, 0.72, 0.5),
        (-3.1, 12.6, 0.0, 0.8),
        (2.9, 15.2, 0.6, 0.1),
    ];
    let lanterns = POSTS
        .iter()
        .map(|&(x, z, a)| mul(&place([x, DECK + 0.9, z], a), &place(UNDER_ARM, 0.0)))
        .collect();
    // And on the quay, stacked and in rows along it: the same barrels and
    // crates many times over (ABI 1.9, SPEC-L.16).
    let (quay_barrels, quay_crates) = on_the_quay();
    Ok(alloc::vec![
        Ting::new(
            TUNNA,
            TUNNA_BILD,
            barrels
                .iter()
                .map(|&(x, z, y, a)| on_deck(x, z, y, a))
                .chain(quay_barrels)
                .collect(),
            true,
        )?,
        Ting::new(
            LADA,
            LADA_BILD,
            crates
                .iter()
                .map(|&(x, z, y, a)| on_deck(x, z, y, a))
                .chain(quay_crates)
                .collect(),
            true,
        )?,
        Ting::new(LYKTA, LYKTA_BILD, lanterns, true)?,
        Ting::new(
            REP,
            REP_BILD,
            alloc::vec![on_deck(1.9, 12.7, 0.0, 0.4), on_deck(-2.4, 1.4, 0.0, 2.2)],
            true,
        )?,
        // The wheel on the raised deck at the bow, the captain behind it.
        Ting::new(
            RODER,
            RODER_BILD,
            alloc::vec![on_deck(0.0, 15.4, 0.6, PI)],
            true
        )?,
        // Two cannons at the rails, their muzzles out (the model's muzzle
        // is along -x).
        Ting::new(
            KANON,
            KANON_BILD,
            alloc::vec![on_deck(3.3, 7.4, 0.0, PI), on_deck(-3.3, 10.2, 0.0, 0.0)],
            true,
        )?,
        // A fishing boat in the water off the starboard side.
        Ting::new(
            BAT,
            BAT_BILD,
            alloc::vec![place([8.8, -1.45, 13.0], 0.6)],
            false
        )?,
        // The lighthouse, far ahead on the left, by the quay.
        Ting::new(
            FYR,
            FYR_BILD,
            alloc::vec![place([-34.0, 0.0, 120.0], 0.0)],
            false
        )?,
    ])
}
