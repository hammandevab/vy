//! The things round the deck: the arches of the sunken hall, barrels,
//! crates, a coil of rope, the ship's wheel and a cannon, each a drawn
//! model brought in by `vy-dev import` (`res/FIGURER.md`), standing still.

use alloc::vec::Vec;
use vy_sdk::figure::Things;
use vy_sdk::math::{cos, sin};
use vy_sdk::prelude::*;
use vy_sdk::space::{chance, place, place_sized, M34, PI, TAU, V3};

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

/// A ring of the hall's `n` arches, `r` out and `k` times as large, each
/// turned towards the middle: ring 0 the near one, 1 the far.
fn arches(ring: u32, n: u32, r: f32, k: f32, y: f32) -> Vec<M34> {
    (0..n)
        .map(|i| {
            let j = ring * 50 + i;
            let a = TAU * (i as f32 + 0.35 * chance(j, 3, 1)) / n as f32 + 0.3;
            let r = r + 1.6 * (chance(j, 4, 1) - 0.5);
            let p = [r * sin(a), y - 0.5 * chance(j, 5, 1), r * cos(a)];
            place_sized(p, a, k * (0.92 + 0.2 * chance(j, 6, 1)))
        })
        .collect()
}

/// One kind of thing at each of its places, in its own colours.
fn kind(bytes: &'static [u8], image: ResourceId, at: Vec<M34>) -> Result<Things<'static>, VyError> {
    Things::new(
        bytes,
        image,
        at.into_iter().map(|m| (m, [1.0; 3])).collect(),
    )
}

/// Every kind of thing, read (not yet uploaded).
pub(crate) fn all() -> Result<Vec<Things<'static>>, VyError> {
    let on = |list: &[(f32, f32, f32, f32)]| -> Vec<M34> {
        list.iter()
            .map(|&(x, y, z, a)| place([x, y, z], a))
            .collect()
    };
    Ok(alloc::vec![
        kind(VALV, VALV_BILD, arches(0, 9, 16.0, 1.4, -2.5))?,
        kind(VALV_LANGT, VALV_BILD, arches(1, 12, 27.0, 2.3, -2.6))?,
        kind(
            TUNNA,
            TUNNA_BILD,
            on(&[
                (-8.9, 0.0, 3.2, 0.3),
                (-9.3, 0.0, 2.2, 1.4),
                (8.8, 0.0, 5.0, 2.1),
                (7.4, 0.0, 7.0, 0.6),
                (-3.2, 0.0, 9.6, 1.0),
            ])
        )?,
        kind(
            LADA,
            LADA_BILD,
            on(&[
                (-7.9, 0.0, 4.4, 0.5),
                (-8.7, 0.0, 5.0, 0.1),
                (8.0, 0.0, 6.1, 0.9),
                (3.4, 0.0, 9.4, 0.3),
                (3.5, 0.72, 9.4, 0.8),
                (9.4, 0.0, -1.0, 0.7),
            ])
        )?,
        kind(
            LYKTA,
            LYKTA_BILD,
            LANTERNS
                .iter()
                .enumerate()
                .map(|(i, &p)| place_sized(p, 0.8 * i as f32, 1.5))
                .collect()
        )?,
        kind(
            REP,
            REP_BILD,
            on(&[(-6.7, 0.0, 6.4, 0.2), (8.9, 0.0, 1.4, 1.2)])
        )?,
        kind(RODER, RODER_BILD, on(&[(0.6, 0.0, 9.7, PI)]))?,
        kind(
            KANON,
            KANON_BILD,
            on(&[(-9.4, 0.0, -1.6, 0.2), (9.2, 0.0, 3.2, PI + 0.3)])
        )?,
    ])
}
