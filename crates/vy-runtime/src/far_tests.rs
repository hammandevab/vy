//! The runtime's part of the far shadows (SPEC appendix L.24): `dl_far`,
//! the order of its refusals and its place in the list.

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

/// A page whose events call `dl_begin` (2), `dl_scene(a)` (3), `dl_far`
/// (4) with the numbers stored at 2048, `dl_end` (5), a `dl_rect` (8) and
/// store byte `b` at `a` (7). Its memory holds a scene at 1024.
fn far_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_far" (func $dl_far (param f32 f32 f32 f32 f32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return
                    (call $dl_far (f32.load (i32.const 2048)) (f32.load (i32.const 2052))
                        (f32.load (i32.const 2056)) (f32.load (i32.const 2060)) (f32.load (i32.const 2064))))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        scene = wat_data(&scene_bytes()),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32) -> i32 {
    rt.event(kind, a, 0, 0, 0).unwrap();
    rt.last_event_result()
}

/// `dl_far` with `values`, stored at 2048 a byte an event.
fn far(rt: &mut Runtime, values: [f32; 5]) -> i32 {
    for (i, b) in values.iter().flat_map(|v| v.to_le_bytes()).enumerate() {
        rt.event(7, 2048 + i as i32, i32::from(b), 0, 0).unwrap();
    }
    call(rt, 4, 0)
}

fn loaded() -> Runtime {
    let bytes = far_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

/// SPEC-L.24.1, SPEC-L.24.2: `dl_far` tries in the order the sentence
/// gives: no list or no `SCENE` `E_DL_STATE`, then numbers out of range
/// `E_ARG`; it needs no `LOOK`, a second is `E_DL_STATE`, and a refused
/// call writes nothing.
#[test]
fn spec_l_24_2_dl_far_tries_in_the_order_given() {
    let mut rt = loaded();
    let good = [0.0, 0.0, 60.0, 120.0, 200.0];
    assert_eq!(far(&mut rt, good), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(far(&mut rt, good), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    for bad in [
        [f32::NAN, 0.0, 60.0, 120.0, 200.0],
        [0.0, 2.0e6, 60.0, 120.0, 200.0],
        [0.0, 0.0, 60.0, 0.0, 200.0],
        [0.0, 0.0, 60.0, 120.0, -1.0],
        [0.0, 0.0, 60.0, f32::INFINITY, 200.0],
    ] {
        assert_eq!(far(&mut rt, bad), err::E_ARG, "{bad:?}");
    }
    assert_eq!(far(&mut rt, good), err::OK, "no LOOK needed");
    assert_eq!(far(&mut rt, good), err::E_DL_STATE, "a second");
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let laid: Vec<_> = vy_dl::decode(rt.display_list())
        .unwrap()
        .into_iter()
        .filter_map(|op| match op {
            vy_dl::Op::Far(f) => Some(f),
            _ => None,
        })
        .collect();
    assert_eq!(
        laid,
        [vy_dl::Far {
            centre: [0.0, 0.0, 60.0],
            radius: 120.0,
            reach: 200.0
        }]
    );
}
