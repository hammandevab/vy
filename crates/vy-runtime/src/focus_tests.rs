//! The runtime's part of the layer's depth of field (SPEC appendix L.8):
//! `dl_focus`, the order of its refusals and its place in the list.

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

/// What `dl_focus` reads (SPEC-L.8.2): `distance`, `sharp`, `range`,
/// `blur`, then `size`.
fn focus_bytes() -> Vec<u8> {
    let mut b: Vec<u8> = [6.5f32, 1.5, 20.0, 0.9]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    b.extend_from_slice(&3i32.to_le_bytes());
    b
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
/// `dl_focus(a)` (4), `dl_end` (5), `dl_look(a)` (6), a `dl_rect` (8) and
/// store byte `b` at `a` (7). Its memory holds a scene at 1024, a look at
/// 1536 and `dl_focus`'s bytes at 2048.
fn focus_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_focus" (func $dl_focus (param i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 1536) "{look}")
            (data (i32.const 2048) "{focus}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_focus (local.get 1)))))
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
        focus = wat_data(&focus_bytes()),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32) -> i32 {
    rt.event(kind, a, 0, 0, 0).unwrap();
    rt.last_event_result()
}

/// Writes `bytes` at `at` in the page's memory, a byte an event.
fn store(rt: &mut Runtime, at: i32, bytes: &[u8]) {
    for (i, b) in bytes.iter().enumerate() {
        rt.event(7, at + i as i32, i32::from(*b), 0, 0).unwrap();
    }
}

fn loaded() -> Runtime {
    let bytes = focus_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

/// SPEC-L.8.1, SPEC-L.8.2: `dl_focus` tries in the order the sentence
/// gives: no list, no `LOOK` or out of place `E_DL_STATE`, then bytes
/// outside memory `E_ARG`, then each value. A refused call writes
/// nothing, and the one that is laid decodes to the numbers read.
#[test]
fn spec_l_8_2_dl_focus_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "no LOOK");
    assert_eq!(call(&mut rt, 6, 1536), err::OK);
    assert_eq!(call(&mut rt, 4, 65_530), err::E_ARG, "outside memory");
    // distance below 0 and over 1 000 000, sharp over it, range 0, blur
    // over 1, size 0, 5 and -1, and NaN and infinity.
    let broken: [(i32, Vec<u8>); 10] = [
        (2048, (-1.0f32).to_le_bytes().to_vec()),
        (2048, 2.0e6f32.to_le_bytes().to_vec()),
        (2052, 1.5e6f32.to_le_bytes().to_vec()),
        (2056, 0.0f32.to_le_bytes().to_vec()),
        (2060, 1.5f32.to_le_bytes().to_vec()),
        (2064, 0i32.to_le_bytes().to_vec()),
        (2064, 5i32.to_le_bytes().to_vec()),
        (2064, (-1i32).to_le_bytes().to_vec()),
        (2048, f32::NAN.to_le_bytes().to_vec()),
        (2056, f32::INFINITY.to_le_bytes().to_vec()),
    ];
    let good = focus_bytes();
    for (at, bad) in &broken {
        store(&mut rt, *at, bad);
        assert_eq!(call(&mut rt, 4, 2048), err::E_ARG, "at {at}");
        let from = (*at - 2048) as usize;
        store(&mut rt, *at, &good[from..from + bad.len()]);
    }
    assert_eq!(call(&mut rt, 4, 2048), err::OK);
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "a second FOCUS");
    assert_eq!(call(&mut rt, 6, 1536), err::E_DL_STATE, "a LOOK after it");
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    let laid: Vec<_> = dl
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Focus(f) => Some(*f),
            _ => None,
        })
        .collect();
    assert_eq!(
        laid,
        [vy_dl::Focus {
            distance: 6.5,
            sharp: 1.5,
            range: 20.0,
            blur: 0.9,
            size: 3,
        }]
    );
}
