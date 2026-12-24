//! The runtime's part of the water's mirror (SPEC appendix L.22):
//! `dl_mirror`, the order of its refusals and its place in the list.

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

fn look_bytes() -> Vec<u8> {
    [1.0f32, 0.2, 1.0, 0.5]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// A page whose events call `dl_begin` (2), `dl_scene(a)` (3),
/// `dl_mirror(a, b)` (4) with `a` and `b` the bits of the height and the
/// ripple, `dl_end` (5), `dl_look(a)` (6) and a `dl_rect` (8). Its memory
/// holds a scene at 1024 and a look at 1536.
fn mirror_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_mirror" (func $dl_mirror (param f32 f32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 1536) "{look}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return
                    (call $dl_mirror (f32.reinterpret_i32 (local.get 1)) (f32.reinterpret_i32 (local.get 2))))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return (call $dl_look (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        scene = wat_data(&scene_bytes()),
        look = wat_data(&look_bytes()),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32) -> i32 {
    rt.event(kind, a, 0, 0, 0).unwrap();
    rt.last_event_result()
}

fn mirror(rt: &mut Runtime, height: f32, ripple: f32) -> i32 {
    rt.event(4, height.to_bits() as i32, ripple.to_bits() as i32, 0, 0)
        .unwrap();
    rt.last_event_result()
}

fn loaded() -> Runtime {
    let bytes = mirror_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

/// SPEC-L.22.1, SPEC-L.22.2: `dl_mirror` tries in the order the sentence
/// gives: no list, no `SCENE` or no `LOOK` `E_DL_STATE`, then numbers out
/// of range `E_ARG`; a second is `E_DL_STATE`, and one after the layer
/// too. A refused call writes nothing.
#[test]
fn spec_l_22_2_dl_mirror_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(mirror(&mut rt, 0.0, 4.0), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(mirror(&mut rt, 0.0, 4.0), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(mirror(&mut rt, 0.0, 4.0), err::E_DL_STATE, "no LOOK");
    assert_eq!(call(&mut rt, 6, 1536), err::OK);
    for (height, ripple) in [
        (f32::NAN, 4.0),
        (f32::INFINITY, 4.0),
        (2.0e6, 4.0),
        (0.0, -0.5),
        (0.0, 64.5),
        (0.0, f32::NAN),
    ] {
        assert_eq!(
            mirror(&mut rt, height, ripple),
            err::E_ARG,
            "{height} {ripple}"
        );
    }
    assert_eq!(mirror(&mut rt, -1_048_576.0, 64.0), err::OK);
    assert_eq!(mirror(&mut rt, 0.0, 0.0), err::E_DL_STATE, "a second");
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let laid: Vec<_> = vy_dl::decode(rt.display_list())
        .unwrap()
        .into_iter()
        .filter_map(|op| match op {
            vy_dl::Op::Mirror(m) => Some(m),
            _ => None,
        })
        .collect();
    assert_eq!(
        laid,
        [vy_dl::Mirror {
            height: -1_048_576.0,
            ripple: 64.0
        }]
    );
}
