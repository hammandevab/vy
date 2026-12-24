//! The runtime's part of the water (SPEC appendix L.14): `dl_water`, the
//! order of its refusals and its place in the list.

use super::*;
use vy_abi::err;

const INIT_OK: &str =
    r#"(func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)"#;

fn wasm(wat: &str) -> Vec<u8> {
    wat::parse_str(wat).unwrap_or_else(|e| panic!("bad test WAT: {e}\n{wat}"))
}

fn wat_data(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

/// What `dl_water` reads (SPEC-L.14.2): the matrix, the colour, the time
/// and four waves.
fn water_bytes() -> Vec<u8> {
    let mut v = vec![
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    v.extend([0.05, 0.12, 0.15, 2.0]);
    v.extend([0.3, 4.0, 0.05, 1.2]);
    for _ in 0..3 {
        v.extend([0.0, 1.0, 0.0, 0.0]);
    }
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// The 43 values of a valid scene (SPEC-D.6.1), and a look's four.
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

fn look_bytes() -> Vec<u8> {
    [1.0f32, 0.2, 1.0, 0.5]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// A page whose events call `dl_begin` (2), `dl_scene(a)` (3),
/// `dl_water(b, a)` (4), `dl_end` (5), `dl_look(a)` (6), a `dl_rect` (8) and
/// store byte `b` at `a` (7). Its memory holds a scene at 1024, a look at
/// 1536 and `dl_water`'s bytes at 2048.
fn water_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_water" (func $dl_water (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 1536) "{look}")
            (data (i32.const 2048) "{water}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_water (local.get 2) (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return (call $dl_look (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        scene = wat_data(&scene_bytes()),
        look = wat_data(&look_bytes()),
        water = wat_data(&water_bytes()),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32) -> i32 {
    rt.event(kind, a, 0, 0, 0).unwrap();
    rt.last_event_result()
}

fn loaded() -> Runtime {
    let bytes = water_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

fn call_on(rt: &mut Runtime, kind: i32, a: i32, b: i32) -> i32 {
    rt.event(kind, a, b, 0, 0).unwrap();
    rt.last_event_result()
}

/// SPEC-L.14.1, SPEC-L.14.2: `dl_water` tries in the order the sentence
/// gives: no list, no `LOOK` or out of place `E_DL_STATE`, then bytes
/// outside memory or a model that is not living `E_ARG`. A refused call
/// writes nothing.
#[test]
fn spec_l_14_2_dl_water_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(call_on(&mut rt, 4, 2048, 1), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(call_on(&mut rt, 4, 2048, 1), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(call_on(&mut rt, 4, 2048, 1), err::E_DL_STATE, "no LOOK");
    assert_eq!(call(&mut rt, 6, 1536), err::OK);
    assert_eq!(call_on(&mut rt, 4, 65_500, 1), err::E_ARG, "outside memory");
    assert_eq!(
        call_on(&mut rt, 4, 2048, 1),
        err::E_ARG,
        "model 1 not living"
    );
    assert_eq!(call_on(&mut rt, 4, 2048, -1), err::E_ARG, "model -1");
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    assert!(!dl.iter().any(|op| matches!(op, vy_dl::Op::Water(_))));
}

/// SPEC-9.3.4: `dl_water` is charged per byte of its op and, when it lays
/// its `WATER`, per triangle of the model, as `dl_glass`.
#[test]
fn spec_9_3_4_what_water_is_charged() {
    let mut model = vy_render::Model {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0],
            [1.0, 0.0, 1.0],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![[255; 3]; 4],
        indices: vec![0, 1, 2, 1, 3, 2],
        len: 0,
        skin: None,
    };
    model.len = (8 + 36 * 4 + 6 * 2) as u64;
    let model = model.to_bytes();
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (import "vy" "dl_water" (func $dl_water (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 1536) "{look}")
            (data (i32.const 2048) "{water}")
            (data (i32.const 4096) "{data}")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (drop (call $m3_model (i32.const 4096) (i32.const {len}))) (i32.const 0))
            (func (export "vy_frame") (param $dt i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_scene (i32.const 1024)))
                (drop (call $dl_look (i32.const 1536)))
                (drop (call $dl_water (i32.const 1) (i32.const 2048)))
                (drop (call $dl_end))
                (i32.const 1))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        scene = wat_data(&scene_bytes()),
        look = wat_data(&look_bytes()),
        water = wat_data(&water_bytes()),
        data = wat_data(&model),
        len = model.len(),
    ));
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let dl = vy_dl::decode(rt.frame_with_dt(0).unwrap()).unwrap();
    assert!(
        dl.iter().any(|op| matches!(op, vy_dl::Op::Water(_))),
        "{dl:?}"
    );
    let ops = vy_dl::SCENE_BYTES + vy_dl::LOOK_BYTES + vy_dl::WATER_BYTES + 1;
    assert_eq!(
        rt.last_frame().host_fuel,
        ops as u64 * FUEL_PER_DRAW_BYTE + 2 * FUEL_PER_TRIANGLE
    );
}
