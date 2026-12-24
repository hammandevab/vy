//! The reference's part of the air (SPEC appendix L.12 and L.13): the fog
//! thinned out with height, what an `AIR` costs, and that the one who
//! draws does not trust it.

use vy_dl::{Air, DisplayList, Op, Scene};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, layer};
use crate::stage::{facing, look, mesh, models, picture, pixel, stage};
use crate::{ImageCache, Model};

/// Fog as thick as it gets at any depth: red.
fn scene() -> Scene {
    Scene {
        fog: [0.9, 0.0, 0.0],
        fog_start: 0.0,
        fog_full: 1.0,
        fog_most: 1.0,
        ..stage()
    }
}

/// A grey wall facing the eye at depth 8, from height −4 to 4: from row 0
/// of a 32 x 32 window to row 32.
fn wall() -> Model {
    facing(4.0, 8.0, [120, 120, 120])
}

fn cache() -> ImageCache {
    models(vec![wall()])
}

fn list(air: Option<Air>) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.scene(&scene()).unwrap();
    dl.mesh(&mesh(), 2, 4).unwrap();
    dl.look(&look()).unwrap();
    if let Some(a) = air {
        dl.air(&a).unwrap();
    }
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// SPEC-L.13.1: without an `AIR` the wall is all fog; with one whose base
/// is the wall's middle the fog is as before below it and thins out
/// above it, the more the higher.
#[test]
fn spec_l_13_1_the_fog_thins_out_with_height() {
    let plain = picture(&list(None), &cache());
    let aired = picture(
        &list(Some(Air {
            base: 0.0,
            falloff: 1.0,
        })),
        &cache(),
    );
    // All fog without: red, no green.
    assert_eq!(pixel(&plain, 16, 2)[1], 0);
    assert_eq!(pixel(&plain, 16, 28)[1], 0);
    // Below the base: as before.
    assert_eq!(pixel(&aired, 16, 28), pixel(&plain, 16, 28));
    // Above it: the wall's grey comes through, more near the top (row 2,
    // height 3.5) than just over the base (row 13, height 0.75).
    let (top, low) = (pixel(&aired, 16, 2), pixel(&aired, 16, 13));
    assert!(top[1] > low[1] && low[1] > 0, "{top:?} {low:?}");
    assert!(top[1] > 100, "{top:?}");
}

/// SPEC-L.12.4: the one who draws does not trust the list: an `AIR`
/// without a `LOOK`, two of them, one out of place or with a value out of
/// range, and there is no layer.
#[test]
fn spec_l_12_4_the_drawer_does_not_trust_an_air() {
    let images = cache();
    let sc = scene();
    let a = Air {
        base: 0.0,
        falloff: 1.0,
    };
    let ok = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Air(a),
    ];
    assert!(layer(&ok, &images).is_some());
    let no_look = [Op::Scene(sc), Op::Mesh(mesh()), Op::Air(a)];
    assert!(layer(&no_look, &images).is_none());
    let twice = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Look(look()),
        Op::Air(a),
        Op::Air(a),
    ];
    assert!(layer(&twice, &images).is_none());
    let before_look = [
        Op::Scene(sc),
        Op::Mesh(mesh()),
        Op::Air(a),
        Op::Look(look()),
    ];
    assert!(layer(&before_look, &images).is_none());
    for broken in [
        Air { falloff: 0.0, ..a },
        Air {
            base: f32::NAN,
            ..a
        },
        Air { base: 2.0e6, ..a },
    ] {
        let ops = [
            Op::Scene(sc),
            Op::Mesh(mesh()),
            Op::Look(look()),
            Op::Air(broken),
        ];
        assert!(layer(&ops, &images).is_none(), "{broken:?}");
    }
}

/// SPEC-L.12.5, SPEC-9.3.3: an `AIR` costs an op.
#[test]
fn spec_l_12_5_what_an_air_costs() {
    let images = cache();
    let units = |bytes: &[u8]| {
        let ops = vy_dl::decode(bytes).unwrap();
        let l = layer(&ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    let a = Air {
        base: 0.0,
        falloff: 1.0,
    };
    assert_eq!(units(&list(Some(a))), units(&list(None)) + OP_UNITS);
}
