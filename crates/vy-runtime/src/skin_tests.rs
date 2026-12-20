//! The runtime's part of skin and joints (SPEC appendix L): `m3_skin` and
//! `dl_bend`, the order of their refusals, what they are charged, and that
//! a page of an older ABI may not import them.

use super::*;
use vy_abi::{err, m3};

const INIT_OK: &str =
    r#"(func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)"#;

fn wasm(wat: &str) -> Vec<u8> {
    wat::parse_str(wat).unwrap_or_else(|e| panic!("bad test WAT: {e}\n{wat}"))
}

fn wat_data(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

fn host_logs(rt: &Runtime) -> Vec<String> {
    rt.logs()
        .iter()
        .filter(|l| {
            l.source == host::LogSource::Host && !l.message.starts_with("vy_event returned ")
        })
        .map(|l| l.message.clone())
        .collect()
}

/// A triangle with a skin of `joints` joints (SPEC-L.2.1): vertex 0 on
/// joint 0, vertex 1 on the last, vertex 2 half and half.
fn skinned(joints: u32) -> Vec<u8> {
    let last = (joints - 1) as u8;
    vy_render::Model {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: vec![[0.0, 0.0, -1.0]; 3],
        uvs: vec![[0.0, 0.0]; 3],
        colors: vec![[200, 120, 60]; 3],
        indices: vec![0, 1, 2],
        len: (12 + 3 * 44 + 6) as u64,
        skin: Some(vy_render::Skin {
            joints,
            of: vec![[0, 0, 0, 0], [last, 0, 0, 0], [0, last, 0, 0]],
            weights: vec![[255, 0, 0, 0], [255, 0, 0, 0], [128, 127, 0, 0]],
        }),
    }
    .to_bytes()
}

/// What `dl_bend` reads for `joints` joints (SPEC-L.2.2): what `dl_mesh`
/// reads, with `image` and `flags`, then each joint a shift along x.
fn bend_bytes(image: i32, flags: i32, joints: u32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&image.to_le_bytes());
    for v in [1.0f32, 1.0, 1.0, 0.5] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&flags.to_le_bytes());
    for j in 0..joints {
        for v in [
            1.0f32,
            0.0,
            0.0,
            j as f32 * 0.1,
            0.0,
            1.0,
            0.0,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
        ] {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    b
}

/// The 43 values of a valid scene (SPEC-D.6.1).
fn scene_bytes() -> Vec<u8> {
    vy_dl::Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 5.0],
        focal: 100.0,
        centre: [32.0, 32.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [-0.45, 1.0, -0.55],
        sun: [0.72, 0.69, 0.62],
        sky: [0.52, 0.56, 0.62],
        ground: [0.40, 0.44, 0.54],
        fog: [0.8, 0.9, 1.0],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.62,
        shadow_centre: [0.0; 3],
        shadow_radius: 26.0,
        shadow_reach: 80.0,
        clear: [0.8, 0.9, 1.0],
    }
    .values()
    .iter()
    .flat_map(|v| v.to_le_bytes())
    .collect()
}

/// The plain triangle `m3_model` reads (SPEC-D.5.1).
fn plain() -> Vec<u8> {
    let mut m = vy_render::Model::read(&skinned(2)).unwrap();
    m.skin = None;
    m.to_bytes()
}

/// A page that calls one import an event and returns what it returned:
/// kind 0 `m3_skin(a, b)`, 1 `m3_model(a, b)`, 2 `dl_begin`, 3
/// `dl_scene(a)`, 4 `dl_bend(a, b, c)`, 5 `dl_end`, 6 `dl_rect`, 7 stores
/// byte `b` at `a`, 8 `dl_mesh(a, b)`, 9 `m3_drop(a)`. Its memory holds a
/// triangle with a skin of two joints at 0, one of three at 256, a plain
/// triangle at 512, a scene at 1024, `dl_bend`'s bytes for two joints at
/// 2048, for three at 2560 and with image 1 at 3072, and `dl_mesh`'s at
/// 3584. Its frame skins the model at `dt` with length `len` (event 10 sets
/// it) and draws it bent, then lays a `MESH` of it.
fn skin_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (import "vy" "m3_drop" (func $m3_drop (param i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_mesh" (func $dl_mesh (param i32 i32) (result i32)))
            (import "vy" "m3_skin" (func $m3_skin (param i32 i32) (result i32)))
            (import "vy" "dl_bend" (func $dl_bend (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "{two}")
            (data (i32.const 256) "{three}")
            (data (i32.const 512) "{plain}")
            (data (i32.const 1024) "{scene}")
            (data (i32.const 2048) "{bend2}")
            (data (i32.const 2560) "{bend3}")
            (data (i32.const 3072) "{bend_image}")
            (data (i32.const 3584) "{mesh}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32)
                (local $id i32)
                (local.set $id (call $m3_skin (local.get $dt) (i32.load (i32.const 8192))))
                (drop (call $dl_begin))
                (drop (call $dl_scene (i32.const 1024)))
                (drop (call $dl_mesh (local.get $id) (i32.const 3584)))
                (drop (call $dl_bend (local.get $id) (i32.const 2048) (i32.const 2)))
                (drop (call $dl_end))
                (i32.const 2))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 0)) (then (return (call $m3_skin (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 1)) (then (return (call $m3_model (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_bend (local.get 1) (local.get 2) (local.get 3)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return (call $dl_mesh (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 9)) (then (return (call $m3_drop (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 10)) (then (i32.store (i32.const 8192) (local.get 1)) (return (i32.const 0))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        two = wat_data(&skinned(2)),
        three = wat_data(&skinned(3)),
        plain = wat_data(&plain()),
        scene = wat_data(&scene_bytes()),
        bend2 = wat_data(&bend_bytes(0, 7, 2)),
        bend3 = wat_data(&bend_bytes(0, 7, 3)),
        bend_image = wat_data(&bend_bytes(1, 7, 2)),
        mesh = wat_data(&bend_bytes(0, 7, 0)),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32, b: i32, c: i32) -> i32 {
    rt.event(kind, a, b, c, 0).unwrap();
    rt.last_event_result()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut img = vy_render::RgbaImage::new(w, h);
    img.data.fill(255);
    img.encode_png().unwrap()
}

/// SPEC-L.2.1: `m3_skin` gives ids from the same count as `m3_model`;
/// a `len` over the largest copies nothing; bytes outside memory and bytes
/// that are not a model with a skin are `E_ARG`, as are a plain model's
/// bytes; and the model is living with its skin.
#[test]
fn spec_l_2_1_m3_skin_tries_in_the_order_given() {
    let bytes = skin_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let two = skinned(2).len() as i32;
    assert_eq!(call(&mut rt, 0, 0, two, 0), 1);
    assert_eq!(call(&mut rt, 1, 512, plain().len() as i32, 0), 2);
    assert_eq!(call(&mut rt, 0, 256, two, 0), 3);
    let models = &rt.image_cache().models;
    assert_eq!(models.get(1).unwrap().skin.as_ref().unwrap().joints, 2);
    assert!(models.get(2).unwrap().skin.is_none());
    assert_eq!(models.get(3).unwrap().skin.as_ref().unwrap().joints, 3);
    assert_eq!(models.bytes(), 2 * two as u64 + plain().len() as u64);
    // Too short, too long, outside memory, a plain model's bytes.
    assert_eq!(call(&mut rt, 0, 0, 11, 0), err::E_ARG);
    assert_eq!(
        call(&mut rt, 0, 0, m3::MAX_SKIN_BYTES as i32 + 1, 0),
        err::E_ARG
    );
    assert_eq!(call(&mut rt, 0, 65_500, two, 0), err::E_ARG);
    assert_eq!(call(&mut rt, 0, 512, plain().len() as i32, 0), err::E_ARG);
    // A joint of vertex 1 past the model's two.
    call(&mut rt, 7, 12 + 44 + 36, 2, 0);
    assert_eq!(call(&mut rt, 0, 0, two, 0), err::E_ARG);
    call(&mut rt, 7, 12 + 44 + 36, 1, 0);
    // Weights that sum to 254.
    call(&mut rt, 7, 12 + 2 * 44 + 41, 126, 0);
    assert_eq!(call(&mut rt, 0, 0, two, 0), err::E_ARG);
    call(&mut rt, 7, 12 + 2 * 44 + 41, 127, 0);
    assert_eq!(call(&mut rt, 0, 0, two, 0), 4, "ids go on after a refusal");
    assert_eq!(call(&mut rt, 9, 4, 0, 0), err::OK, "m3_drop lets it go");
    assert!(rt.image_cache().models.get(4).is_none());
    assert!(
        host_logs(&rt).iter().all(|l| l.starts_with("m3_skin")),
        "{:?}",
        host_logs(&rt)
    );
}

/// SPEC-L.2.2, SPEC-L.2.3: `dl_bend` tries in the order the sentence
/// gives: no list or out of place `E_DL_STATE`, then joints outside 1–256
/// `E_ARG`, then the room, then bytes outside memory, a model that is not
/// living or has no skin or other joints `E_ARG`, then the image, then
/// the values. A refused call writes nothing.
#[test]
fn spec_l_2_2_dl_bend_tries_in_the_order_given() {
    let opts = Options {
        resources: vec![vy_render::Resource::new(png(4, 4))],
        ..Options::default()
    };
    let bytes = skin_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let two = skinned(2).len() as i32;
    assert_eq!(call(&mut rt, 0, 0, two, 0), 1);
    assert_eq!(call(&mut rt, 1, 512, plain().len() as i32, 0), 2);
    assert_eq!(call(&mut rt, 0, 256, two, 0), 3);
    assert_eq!(call(&mut rt, 4, 1, 2048, 2), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0, 0, 0), err::OK);
    assert_eq!(call(&mut rt, 4, 1, 2048, 2), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024, 0, 0), err::OK);
    // Joints outside 1-256 before the bytes, even outside memory.
    for joints in [0, 257, -1] {
        assert_eq!(call(&mut rt, 4, 1, 65_500, joints), err::E_ARG, "{joints}");
    }
    assert_eq!(call(&mut rt, 4, 1, 65_500, 2), err::E_ARG, "outside memory");
    assert_eq!(call(&mut rt, 4, 9, 2048, 2), err::E_ARG, "no such model");
    assert_eq!(call(&mut rt, 4, 2, 2048, 2), err::E_ARG, "no skin");
    assert_eq!(
        call(&mut rt, 4, 3, 2048, 2),
        err::E_ARG,
        "three joints, not two"
    );
    assert_eq!(
        call(&mut rt, 4, 1, 2560, 3),
        err::E_ARG,
        "two joints, not three"
    );
    assert_eq!(call(&mut rt, 4, 1, 3072, 2), err::OK, "a 4 x 4 image");
    // Image 9 is not in the package: E_RESOURCE.
    call(&mut rt, 7, 3072 + 48, 9, 0);
    assert_eq!(call(&mut rt, 4, 1, 3072, 2), err::E_RESOURCE, "image 9");
    call(&mut rt, 7, 3072 + 48, 1, 0);
    // A joint's number that is not finite, then a flag nobody knows.
    let at = 2048 + 72 + 48 + 4 * 3;
    for (i, b) in f32::NAN.to_le_bytes().iter().enumerate() {
        call(&mut rt, 7, at + i as i32, i32::from(*b), 0);
    }
    assert_eq!(
        call(&mut rt, 4, 1, 2048, 2),
        err::E_ARG,
        "a joint not finite"
    );
    for (i, b) in 0.1f32.to_le_bytes().iter().enumerate() {
        call(&mut rt, 7, at + i as i32, i32::from(*b), 0);
    }
    call(&mut rt, 7, 2048 + 68, 8, 0);
    assert_eq!(call(&mut rt, 4, 1, 2048, 2), err::E_ARG, "flag 8");
    call(&mut rt, 7, 2048 + 68, 7, 0);
    assert_eq!(call(&mut rt, 4, 3, 2560, 3), err::OK);
    // After a BEND a MESH is out of place; after a RECT a BEND is.
    assert_eq!(call(&mut rt, 8, 1, 3584, 0), err::E_DL_STATE);
    assert_eq!(call(&mut rt, 6, 0, 0, 0), err::OK);
    assert_eq!(
        call(&mut rt, 4, 1, 2048, 2),
        err::E_DL_STATE,
        "after a RECT"
    );
    assert_eq!(call(&mut rt, 5, 0, 0, 0), err::OK);
    // Only the two calls that returned OK wrote a BEND.
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    let bends: Vec<_> = dl
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Bend(b) => Some((b.mesh.model, b.mesh.image, b.joints.len())),
            _ => None,
        })
        .collect();
    assert_eq!(bends, [(1, 1, 2), (3, 0, 3)]);
}

/// SPEC-9.3.4: `m3_skin` is charged per byte of `len` as `m3_model`, and
/// `dl_bend` per byte of its op and, when it lays its `BEND`, per triangle
/// of the model, as `dl_mesh`.
#[test]
fn spec_9_3_4_what_skin_and_bend_are_charged() {
    let bytes = skin_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let two = skinned(2).len();
    call(&mut rt, 10, two as i32, 0, 0);
    let dl = vy_dl::decode(rt.frame_with_dt(0).unwrap()).unwrap();
    assert!(
        matches!(&dl[..], [vy_dl::Op::Scene(_), vy_dl::Op::Mesh(_), vy_dl::Op::Bend(b)] if b.joints.len() == 2),
        "{dl:?}"
    );
    let ops = (vy_dl::SCENE_BYTES + vy_dl::MESH_BYTES + m3::bend_bytes(2) as usize + 1) as u64
        * FUEL_PER_DRAW_BYTE;
    assert_eq!(
        rt.last_frame().host_fuel,
        FUEL_PER_MODEL_BYTE * two as u64 + ops + 2 * FUEL_PER_TRIANGLE
    );
}

/// SPEC-L.1.1, SPEC-4.3.4: a module that imports `m3_skin` or `dl_bend`
/// needs ABI 1.9; under a manifest of 1.8 it is refused before it loads,
/// and the refusal names the import.
#[test]
fn spec_l_1_1_a_1_8_module_may_not_import_dl_bend() {
    let bytes = skin_module();
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 9);
    let load = |abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(9).is_ok());
    match load(8) {
        Err(Error::Abi(report)) => {
            assert!(
                report.problems.contains(
                    &"import vy::dl_bend is ABI 1.9 but the manifest declares 1.8 (SPEC-4.3.4)"
                        .to_string()
                ),
                "{:?}",
                report.problems
            );
            assert!(report.problems.iter().any(|p| p.contains("m3_skin")));
        }
        other => panic!("a 1.8 module importing dl_bend: {other:?}"),
    }
}
