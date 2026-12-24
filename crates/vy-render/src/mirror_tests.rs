//! The reference's part of the water's mirror (SPEC appendix L.22 and
//! L.23): the mirror image of what stands above the water's plane, read
//! by the water where it mirrors and moved by its waves; what a `MIRROR`
//! costs; and that the one who draws does not trust it.

use vy_dl::{Look, Mesh, Mirror, Op, Scene, Water};

use crate::raster::OP_UNITS;
use crate::scene3d::{charge, draw, eye_in_world, layer, mirror_view};
use crate::{ImageCache, Model};

const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye 1 above the water at z = −6, looking along +z; the sun high.
fn scene() -> Scene {
    Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0, 1.0, 6.0],
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.3, 1.0, -0.4],
        sun: [1.2, 1.1, 1.0],
        sky: [0.4, 0.5, 0.7],
        ground: [0.2, 0.15, 0.1],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 4.0],
        shadow_radius: 12.0,
        shadow_reach: 30.0,
        clear: [0.0, 0.0, 0.0],
    }
}

fn look() -> Look {
    Look {
        exposure: 1.0,
        bloom: 0.0,
        bloom_from: 1.0,
        haze: 0.0,
    }
}

/// A box from `lo` to `hi`, each face its own four corners.
fn cuboid(lo: [f32; 3], hi: [f32; 3], rgb: [u8; 3]) -> Model {
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    for axis in 0..3 {
        for side in [0, 1] {
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            let first = positions.len() as u16;
            for (s, t) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let mut p = [0.0; 3];
                p[axis] = if side == 0 { lo[axis] } else { hi[axis] };
                p[a] = if s == 0 { lo[a] } else { hi[a] };
                p[b] = if t == 0 { lo[b] } else { hi[b] };
                positions.push(p);
                let mut n = [0.0; 3];
                n[axis] = if side == 0 { -1.0 } else { 1.0 };
                normals.push(n);
            }
            indices.extend([first, first + 1, first + 2, first, first + 2, first + 3]);
        }
    }
    let n = positions.len();
    Model {
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![rgb; n],
        len: 8 + 36 * n as u64 + 2 * indices.len() as u64,
        skin: None,
        positions,
        normals,
        indices,
    }
}

/// Model 1 the water's sheet at height 0, model 2 a red pillar standing
/// in it from 0 to 2, model 3 a box under the water.
fn cache() -> ImageCache {
    let mut images = ImageCache::empty(0);
    images
        .models
        .add(Model {
            positions: vec![
                [-10.0, 0.0, -5.0],
                [10.0, 0.0, -5.0],
                [10.0, 0.0, 20.0],
                [-10.0, 0.0, 20.0],
            ],
            normals: vec![[0.0, 1.0, 0.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            colors: vec![[255; 3]; 4],
            len: 8 + 36 * 4 + 2 * 6,
            skin: None,
            indices: vec![0, 2, 1, 0, 3, 2],
        })
        .unwrap();
    images
        .models
        .add(cuboid([-0.5, 0.0, 2.5], [0.5, 2.0, 3.5], [220, 40, 30]))
        .unwrap();
    images
        .models
        .add(cuboid([-1.0, -1.5, 0.0], [1.0, -0.5, 1.0], [240, 240, 40]))
        .unwrap();
    images
}

fn mesh(model: u32) -> Mesh {
    Mesh {
        model,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 6,
    }
}

/// Still water, or water with waves.
fn water(waves: bool) -> Water {
    let h = if waves { 0.06 } else { 0.0 };
    Water {
        model: 1,
        matrix: IDENTITY,
        colour: [0.04, 0.1, 0.12],
        time: 0.5,
        waves: [
            [0.4, 1.3, h, 1.0],
            [1.9, 0.9, h, 0.7],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
        ],
    }
}

/// The pillar, `under` the box under the water, the `LOOK`, `mirror` and
/// the water.
fn ops(under: bool, mirror: Option<Mirror>, waves: bool) -> Vec<Op> {
    let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(2))];
    if under {
        ops.push(Op::Mesh(mesh(3)));
    }
    ops.push(Op::Look(look()));
    ops.extend(mirror.map(Op::Mirror));
    ops.push(Op::Water(water(waves)));
    ops
}

fn picture(ops: &[Op]) -> Vec<u8> {
    let images = cache();
    let l = layer(ops, &images).unwrap();
    draw(&l, 32, 32, 1.0, l.meshes.len())
}

fn px(p: &[u8], x: usize, y: usize) -> [u8; 3] {
    let i = 4 * (y * 32 + x);
    [p[i], p[i + 1], p[i + 2]]
}

const STILL: Mirror = Mirror {
    height: 0.0,
    ripple: 0.0,
};

/// SPEC-L.23.1: `view · S` sees a point where `view` sees its image in
/// the plane, and the eye of `view · S` is the eye's image.
#[test]
fn spec_l_23_1_the_eye_sees_through_the_plane() {
    // A turn about y, then a tilt about x, and a move: an eye's view.
    let (ct, st, cp, sp) = (0.8f32, 0.6f32, 0.96f32, 0.28f32);
    let v = [
        ct,
        0.0,
        -st,
        1.0, //
        sp * st,
        cp,
        sp * ct,
        -2.0, //
        cp * st,
        -sp,
        cp * ct,
        7.0,
    ];
    let apply = |m: &[f32; 12], p: [f32; 3]| -> [f32; 3] {
        core::array::from_fn(|r| {
            m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
        })
    };
    let height = 0.75;
    let m = mirror_view(&v, height);
    for p in [[0.0, 2.0, 1.0], [-3.0, 0.75, 4.0], [1.5, -1.0, 0.2]] {
        let image = [p[0], 2.0 * height - p[1], p[2]];
        let (a, b) = (apply(&m, p), apply(&v, image));
        for i in 0..3 {
            assert!((a[i] - b[i]).abs() < 1e-4, "{p:?}: {a:?} {b:?}");
        }
    }
    let (e, f) = (eye_in_world(&v), eye_in_world(&m));
    assert!((f[0] - e[0]).abs() < 1e-3);
    assert!((f[1] - (2.0 * height - e[1])).abs() < 1e-3);
    assert!((f[2] - e[2]).abs() < 1e-3);
}

/// SPEC-L.23.1, SPEC-L.23.2: with a `MIRROR` the water below the pillar
/// shows the pillar, redder than the sky it shows without; where the
/// mirror image has nothing the water is as without, and so is all that
/// is not water. What stands under the plane is not in the mirror.
#[test]
fn spec_l_23_2_the_water_mirrors_what_stands_above_it() {
    let sky = picture(&ops(false, None, false));
    let seen = picture(&ops(false, Some(STILL), false));
    // Row 23, under the pillar's foot (row 20), is water before it.
    let (a, b) = (px(&sky, 16, 23), px(&seen, 16, 23));
    assert!(
        i32::from(b[0]) > i32::from(a[0]) + 10 && b[2] <= a[2],
        "the pillar in the water: {b:?}, the sky alone: {a:?}"
    );
    // Beside the reflection the water mirrors the sky as before.
    assert_eq!(px(&seen, 4, 23), px(&sky, 4, 23));
    assert_eq!(px(&seen, 28, 26), px(&sky, 28, 26));
    // Above the water, the pillar and the sky are as before.
    for y in 0..16 {
        for x in 0..32 {
            assert_eq!(px(&seen, x, y), px(&sky, x, y), "({x}, {y})");
        }
    }
    // A box under the water is hidden by it and not in its mirror.
    assert_eq!(picture(&ops(true, Some(STILL), false)), seen);
}

/// SPEC-L.23.2: the waves move where the water reads the mirror image,
/// by `ripple` pixels at most; still water reads it in place.
#[test]
fn spec_l_23_2_the_waves_move_what_the_water_mirrors() {
    let still = picture(&ops(false, Some(STILL), true));
    let moved = picture(&ops(
        false,
        Some(Mirror {
            height: 0.0,
            ripple: 12.0,
        }),
        true,
    ));
    let differ = (16..32)
        .flat_map(|y| (0..32).map(move |x| (x, y)))
        .filter(|&(x, y)| px(&still, x, y) != px(&moved, x, y))
        .count();
    assert!(differ > 4, "{differ} pixels of the water differ");
    for y in 0..16 {
        for x in 0..32 {
            assert_eq!(px(&still, x, y), px(&moved, x, y), "({x}, {y})");
        }
    }
}

/// SPEC-L.22.4: the one who draws does not trust the list: two `MIRROR`,
/// one without a `LOOK`, one out of place or with a value out of range,
/// and there is no layer.
#[test]
fn spec_l_22_4_the_drawer_does_not_trust_a_mirror() {
    let images = cache();
    assert_eq!(
        layer(&ops(false, Some(STILL), false), &images)
            .unwrap()
            .mirror,
        Some(STILL)
    );
    let mut twice = ops(false, Some(STILL), false);
    twice.insert(3, Op::Mirror(STILL));
    assert!(layer(&twice, &images).is_none(), "two");
    let no_look = [Op::Scene(scene()), Op::Mesh(mesh(2)), Op::Mirror(STILL)];
    assert!(layer(&no_look, &images).is_none(), "no LOOK");
    let mut late = ops(false, None, false);
    late.push(Op::Mirror(STILL));
    assert!(layer(&late, &images).is_none(), "after the WATER");
    for broken in [
        Mirror {
            height: f32::NAN,
            ripple: 0.0,
        },
        Mirror {
            height: 2.0e6,
            ripple: 0.0,
        },
        Mirror {
            height: 0.0,
            ripple: 65.0,
        },
        Mirror {
            height: 0.0,
            ripple: -1.0,
        },
    ] {
        assert!(
            layer(&ops(false, Some(broken), false), &images).is_none(),
            "{broken:?}"
        );
    }
}

/// SPEC-L.22.5, SPEC-9.3.3: a `MIRROR` costs an op, and what is drawn in
/// its image costs its boxes there; the water is not drawn in it.
#[test]
fn spec_l_22_5_what_a_mirror_costs() {
    let images = cache();
    let units = |ops: &[Op]| {
        let l = layer(ops, &images).unwrap();
        charge(&l, 32, 32, 1.0, u64::MAX).units
    };
    // The boxes of the pillar's polygons, seen by an eye, from a list
    // without a LOOK, where a unit is a pixel.
    let seen = |sc: Scene| units(&[Op::Scene(sc), Op::Mesh(mesh(2))]) - 2 * OP_UNITS;
    let map = {
        // What of it is the shadow map's is the same for both.
        let flat = Mesh {
            flags: 4,
            ..mesh(2)
        };
        seen(scene()) - (units(&[Op::Scene(scene()), Op::Mesh(flat)]) - 2 * OP_UNITS)
    };
    let through = seen(Scene {
        view: mirror_view(&scene().view, STILL.height),
        ..scene()
    }) - map;
    assert!(through > 100, "{through}");
    let with = |mirror: Option<Mirror>| {
        let mut ops = vec![Op::Scene(scene()), Op::Mesh(mesh(2)), Op::Look(look())];
        ops.extend(mirror.map(Op::Mirror));
        units(&ops)
    };
    let own = 3 * OP_UNITS + 2 * 32 * 32;
    assert_eq!(with(None), own + seen(scene()) / 8);
    // An eighth of them all, the mirror's with the window's.
    assert_eq!(
        with(Some(STILL)),
        own + OP_UNITS + 32 * 32 + (seen(scene()) + through) / 8
    );
    let water_alone = |mirror: Option<Mirror>| {
        let mut ops = vec![Op::Scene(scene()), Op::Look(look())];
        ops.extend(mirror.map(Op::Mirror));
        ops.push(Op::Water(water(false)));
        units(&ops)
    };
    // And its image, a frame of the window's size, whatever is in it.
    assert_eq!(
        water_alone(Some(STILL)),
        water_alone(None) + OP_UNITS + 32 * 32
    );
}

/// SPEC-L.23.2: `ripple` is in the page's own pixels: at scale 2 the waves
/// move the image twice as many of the window's, to the same place.
#[test]
fn spec_l_23_2_the_ripple_follows_the_scale() {
    let images = cache();
    // How far across the pillar's image is, in the page's pixels: the
    // middle of the red below its foot.
    let across = |scale: usize, ripple: f32| {
        // A wave so long that the water leans the same way everywhere.
        let mut sea = water(false);
        sea.waves[0] = [0.0, 10_000.0, 1000.0, 0.0];
        let list = [
            Op::Scene(scene()),
            Op::Mesh(mesh(2)),
            Op::Look(look()),
            Op::Mirror(Mirror {
                height: 0.0,
                ripple,
            }),
            Op::Water(sea),
        ];
        let l = layer(&list, &images).unwrap();
        let side = 32 * scale;
        let p = draw(&l, side as u32, side as u32, scale as f32, l.meshes.len());
        let (mut sum, mut red) = (0.0, 0.0);
        for y in 21 * scale..26 * scale {
            for x in 0..side {
                let i = 4 * (y * side + x);
                let r = (f32::from(p[i]) - f32::from(p[i + 2])).max(0.0);
                sum += r * (x as f32 + 0.5) / scale as f32;
                red += r;
            }
        }
        assert!(red > 0.0, "no image of the pillar");
        sum / red
    };
    let (still, one, two) = (across(1, 0.0), across(1, 12.0), across(2, 12.0));
    assert!((one - still).abs() > 4.0, "{still} {one}");
    // The image is read a pixel at a time: to the nearest one.
    assert!((one - two).abs() < 1.0, "{one} {two}");
}
