//! The runtime's part of many of the same (SPEC appendix L.16): `dl_many`,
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

/// What `dl_many` reads (SPEC-L.16.2) for two instances: image 0, gloss,
/// flags, then each instance's matrix and tint.
fn many_bytes() -> Vec<u8> {
    let mut b = 0i32.to_le_bytes().to_vec();
    b.extend_from_slice(&0.2f32.to_le_bytes());
    b.extend_from_slice(&6i32.to_le_bytes());
    for x in [0.0f32, 2.0] {
        let m = [1.0f32, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        for v in m.iter().chain(&[1.0, 1.0, 1.0]) {
            b.extend_from_slice(&v.to_le_bytes());
        }
    }
    b
}

/// What `m3_model` reads (SPEC-D.5.1): one triangle.
fn model_bytes() -> Vec<u8> {
    let mut b = 3u32.to_le_bytes().to_vec();
    b.extend_from_slice(&3u32.to_le_bytes());
    for p in [[0.0f32, 0.0], [1.0, 0.0], [0.0, 1.0]] {
        for v in [p[0], p[1], 0.0, 0.0, 0.0, -1.0, 0.0, 0.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[200, 160, 120, 0]);
    }
    for i in [0u16, 1, 2] {
        b.extend_from_slice(&i.to_le_bytes());
    }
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
/// `dl_many(b, a, c)` (4), `dl_end` (5), `dl_look(a)` (6), a `dl_rect` (8) and
/// store byte `b` at `a` (7), and `m3_model(a, b)` (9), and whose frame is
/// a scene and the two instances of model 1. Its memory holds a
/// scene at 1024, a look at 1536, `dl_many`'s bytes at 2048 and a model at
/// 3072.
fn many_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_many" (func $dl_many (param i32 i32 i32) (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 1536) "{look}")
            (data (i32.const 2048) "{many}")
            (data (i32.const 3072) "{model}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_scene (i32.const 1024)))
                (drop (call $dl_many (i32.const 1) (i32.const 2048) (i32.const 2)))
                (drop (call $dl_end))
                (i32.const 1))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_many (local.get 2) (local.get 1) (local.get 3)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return (call $dl_look (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (if (i32.eq (local.get 0) (i32.const 9)) (then (return (call $m3_model (local.get 1) (local.get 2)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        scene = wat_data(&scene_bytes()),
        look = wat_data(&look_bytes()),
        many = wat_data(&many_bytes()),
        model = wat_data(&model_bytes()),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32) -> i32 {
    rt.event(kind, a, 0, 0, 0).unwrap();
    rt.last_event_result()
}

fn loaded() -> Runtime {
    let bytes = many_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

fn call_with(rt: &mut Runtime, kind: i32, a: i32, b: i32, c: i32) -> i32 {
    rt.event(kind, a, b, c, 0).unwrap();
    rt.last_event_result()
}

/// SPEC-L.16.1, SPEC-L.16.2: `dl_many` tries in the order the sentence
/// gives: no list or out of place `E_DL_STATE`, then a count out of range
/// `E_ARG`, then bytes outside memory or a model that is not living
/// `E_ARG`. A refused call writes nothing.
#[test]
fn spec_l_16_2_dl_many_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(
        call_with(&mut rt, 4, 2048, 1, 2),
        err::E_DL_STATE,
        "no list"
    );
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(
        call_with(&mut rt, 4, 2048, 1, 2),
        err::E_DL_STATE,
        "no SCENE"
    );
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(call_with(&mut rt, 4, 2048, 1, 0), err::E_ARG, "count 0");
    assert_eq!(
        call_with(&mut rt, 4, 2048, 1, 4097),
        err::E_ARG,
        "count 4 097"
    );
    assert_eq!(call_with(&mut rt, 4, 2048, 1, -1), err::E_ARG, "count -1");
    // 4 096 instances want 245 772 bytes: outside one page of memory.
    assert_eq!(
        call_with(&mut rt, 4, 2048, 1, 4096),
        err::E_ARG,
        "outside memory"
    );
    assert_eq!(
        call_with(&mut rt, 4, 2048, 1, 2),
        err::E_ARG,
        "model 1 not living"
    );
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    assert!(!dl.iter().any(|op| matches!(op, vy_dl::Op::Many(_))));
}

/// SPEC-L.16.2, SPEC-L.17.2: `flags` has bits 0 to 3, the last for what has
/// no lines of its own, and it is in the list as it was given; any other
/// bit is `E_ARG`.
#[test]
fn spec_l_17_2_a_many_may_be_without_lines() {
    let mut rt = loaded();
    let len = model_bytes().len() as i32;
    assert_eq!(call_with(&mut rt, 9, 3072, len, 0), 1);
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(call_with(&mut rt, 4, 2048, 1, 2), err::OK);
    // The flags are the third word: 6 as it lies, then 14, 16 and 1 << 31.
    call_with(&mut rt, 7, 2048 + 8, 14, 0);
    assert_eq!(call_with(&mut rt, 4, 2048, 1, 2), err::OK);
    call_with(&mut rt, 7, 2048 + 8, 16, 0);
    assert_eq!(call_with(&mut rt, 4, 2048, 1, 2), err::E_ARG);
    call_with(&mut rt, 7, 2048 + 8, 6, 0);
    call_with(&mut rt, 7, 2048 + 11, 0x80, 0);
    assert_eq!(call_with(&mut rt, 4, 2048, 1, 2), err::E_ARG);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let flags: Vec<u8> = vy_dl::decode(rt.display_list())
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Many(m) => Some(m.flags),
            _ => None,
        })
        .collect();
    assert_eq!(flags, [6, 14]);
}

/// SPEC-9.3.4, SPEC-L.16.2: `dl_many` is charged per byte of its op and,
/// when it lays its `MANY`, per triangle of the model for every instance.
#[test]
fn spec_9_3_4_what_many_is_charged() {
    let mut rt = loaded();
    let len = model_bytes().len() as i32;
    let mut frame = |many: bool| {
        let list = vy_dl::decode(rt.frame_with_dt(0).unwrap()).unwrap();
        let laid = list.iter().find_map(|op| match op {
            vy_dl::Op::Many(m) => Some(m.instances.len()),
            _ => None,
        });
        assert_eq!(laid, many.then_some(2));
        let fuel = rt.last_frame().host_fuel;
        if !many {
            assert_eq!(call_with(&mut rt, 9, 3072, len, 0), 1);
        }
        fuel
    };
    // Without its model the call is refused: the scene and the END.
    let bytes = |n: usize| n as u64 * FUEL_PER_DRAW_BYTE;
    assert_eq!(frame(false), bytes(vy_dl::SCENE_BYTES + 1));
    // With it: the op, 14 bytes and 60 an instance (SPEC-L.16.3), and the
    // model's one triangle for each of the two.
    assert_eq!(
        frame(true),
        bytes(vy_dl::SCENE_BYTES + 1 + 14 + 2 * 60) + 2 * FUEL_PER_TRIANGLE
    );
}
