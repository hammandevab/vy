//! The things round the deck: the arches of the sunken hall, barrels,
//! crates, a coil of rope, the ship's wheel and a cannon, each a drawn
//! model brought in by `vy-dev import` (`res/FIGURER.md`), standing still.

use alloc::vec::Vec;
use vy_sdk::asset::Asset;
use vy_sdk::m3::{Instance, Mesh, ModelId};
use vy_sdk::prelude::*;

use crate::geo::*;
use crate::{KANON_BILD, LADA_BILD, LYKTA_BILD, REP_BILD, RODER_BILD, TUNNA_BILD, VALV_BILD};

static VALV: &[u8] = include_bytes!("../res/valv.vyt");
/// The same arch with 5 000 triangles of its 14 000 (`vy-dev import
/// --triangles`), for the ring far off.
static VALV_LANGT: &[u8] = include_bytes!("../res/valv-langt.vyt");
static TUNNA: &[u8] = include_bytes!("../../dacket/res/tunna.vyt");
static LADA: &[u8] = include_bytes!("../../dacket/res/lada.vyt");
static LYKTA: &[u8] = include_bytes!("../../dacket/res/lykta.vyt");
static REP: &[u8] = include_bytes!("../../dacket/res/rep.vyt");
static RODER: &[u8] = include_bytes!("../../dacket/res/roder.vyt");
static KANON: &[u8] = include_bytes!("../../dacket/res/kanon.vyt");

/// Where the lanterns stand, on the deck's edge; their light is a little
/// over.
pub(crate) const LANTERNS: [V3; 3] = [[-7.9, 0.72, 4.4], [8.3, 0.0, -3.4], [-5.0, 0.0, -8.0]];

/// One kind of thing: its asset, its parts uploaded so far, its image and
/// where each of it stands.
pub(crate) struct Ting {
    asset: Asset<'static>,
    ids: Vec<ModelId>,
    image: ResourceId,
    at: Vec<M34>,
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

    pub(crate) fn ready(&self) -> bool {
        self.ids.len() == self.asset.parts.len()
    }

    /// Uploads the next part (SPEC-5.3.3).
    pub(crate) fn upload_next(&mut self) -> Result<(), VyError> {
        self.asset.upload_next(&mut self.ids).map(|_| ())
    }

    /// Each part once with every place it stands (SPEC-L.16).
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

/// `place` with everything `k` times as large.
pub(crate) fn sized(at: V3, a: f32, k: f32) -> M34 {
    let (s, c) = (k * sin(a), k * cos(a));
    columns([c, 0.0, -s], [0.0, k, 0.0], [s, 0.0, c], at)
}

/// A ring of the hall's `n` arches, `r` out and `k` times as large, each
/// turned towards the middle: ring 0 the near one, 1 the far.
fn arches(ring: u32, n: u32, r: f32, k: f32, y: f32) -> Vec<M34> {
    (0..n)
        .map(|i| {
            let j = ring * 50 + i;
            let a = TAU * (i as f32 + 0.35 * chance(j, 3, 1)) / n as f32 + 0.3;
            let r = r + 1.6 * (chance(j, 4, 1) - 0.5);
            let p = [r * sin(a), y - 0.5 * chance(j, 5, 1), r * cos(a)];
            sized(p, a, k * (0.92 + 0.2 * chance(j, 6, 1)))
        })
        .collect()
}

/// Every kind of thing, read (not yet uploaded).
pub(crate) fn all() -> Result<Vec<Ting>, VyError> {
    let on = |list: &[(f32, f32, f32, f32)]| -> Vec<M34> {
        list.iter()
            .map(|&(x, y, z, a)| place([x, y, z], a))
            .collect()
    };
    Ok(alloc::vec![
        Ting::new(VALV, VALV_BILD, arches(0, 9, 16.0, 1.4, -2.5), true)?,
        Ting::new(VALV_LANGT, VALV_BILD, arches(1, 12, 27.0, 2.3, -2.6), true,)?,
        Ting::new(
            TUNNA,
            TUNNA_BILD,
            on(&[
                (-8.9, 0.0, 3.2, 0.3),
                (-9.3, 0.0, 2.2, 1.4),
                (8.8, 0.0, 5.0, 2.1),
                (7.4, 0.0, 7.0, 0.6),
                (-3.2, 0.0, 9.6, 1.0),
            ]),
            true,
        )?,
        Ting::new(
            LADA,
            LADA_BILD,
            on(&[
                (-7.9, 0.0, 4.4, 0.5),
                (-8.7, 0.0, 5.0, 0.1),
                (8.0, 0.0, 6.1, 0.9),
                (3.4, 0.0, 9.4, 0.3),
                (3.5, 0.72, 9.4, 0.8),
                (9.4, 0.0, -1.0, 0.7),
            ]),
            true,
        )?,
        Ting::new(
            LYKTA,
            LYKTA_BILD,
            LANTERNS
                .iter()
                .enumerate()
                .map(|(i, &p)| sized(p, 0.8 * i as f32, 1.5))
                .collect(),
            true,
        )?,
        Ting::new(
            REP,
            REP_BILD,
            on(&[(-6.7, 0.0, 6.4, 0.2), (8.9, 0.0, 1.4, 1.2)]),
            true,
        )?,
        Ting::new(RODER, RODER_BILD, on(&[(0.6, 0.0, 9.7, PI)]), true)?,
        Ting::new(
            KANON,
            KANON_BILD,
            on(&[(-9.4, 0.0, -1.6, 0.2), (9.2, 0.0, 3.2, PI + 0.3)]),
            true,
        )?,
    ])
}
