//! The runtime's part of the material (SPEC appendix L.18): `dl_matter`,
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

/// What `dl_matter` reads (SPEC-L.18.2): `image`, `map` (image 1 for
/// both) and `glow`.
fn matter_bytes(image: i32) -> Vec<u8> {
    let mut b = image.to_le_bytes().to_vec();
    b.extend_from_slice(&1i32.to_le_bytes());
    b.extend_from_slice(&3.0f32.to_le_bytes());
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
/// `dl_matter(a)` (4), `dl_end` (5), `dl_look(a)` (6), a `dl_rect` (8) and
/// store byte `b` at `a` (7). Its memory holds a scene at 1024, a look at
/// 1536 and `dl_matter`'s bytes at 2048.
fn matter_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_matter" (func $dl_matter (param i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 1536) "{look}")
            (data (i32.const 2048) "{matter}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_matter (local.get 1)))))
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
        matter = wat_data(&matter_bytes(1)),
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
    let bytes = matter_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

/// SPEC-L.18.1, SPEC-L.18.2: `dl_matter` tries in the order the
/// sentence gives: no list, no `LOOK` or out of place `E_DL_STATE`, then
/// bytes outside memory and ids 0 `E_ARG`, ids that are not resources
/// `E_RESOURCE`. A refused call writes nothing.
#[test]
fn spec_l_18_2_dl_matter_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(call(&mut rt, 4, 2048), err::E_DL_STATE, "no LOOK");
    assert_eq!(call(&mut rt, 6, 1536), err::OK);
    assert_eq!(call(&mut rt, 4, 65_530), err::E_ARG, "outside memory");
    store(&mut rt, 2052, &0i32.to_le_bytes());
    assert_eq!(call(&mut rt, 4, 2048), err::E_ARG, "map 0");
    store(&mut rt, 2052, &1i32.to_le_bytes());
    // The page has no resources: image 1 is not one.
    assert_eq!(call(&mut rt, 4, 2048), err::E_RESOURCE, "image 1");
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    assert!(!dl.iter().any(|op| matches!(op, vy_dl::Op::Matter(_))));
}

/// SPEC-L.18.2: with the image and the map there, `glow` is tried, a
/// second `MATTER` for the image is `E_ARG`, and the one laid decodes to
/// the numbers read.
#[test]
fn spec_l_18_2_dl_matter_tries_the_glow_of_images_there() {
    let bytes = matter_module();
    let mut img = vy_render::RgbaImage::new(2, 2);
    img.data.fill(255);
    let options = Options {
        resources: vec![vy_render::Resource::new(img.encode_png().unwrap())],
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(call(&mut rt, 6, 1536), err::OK);
    for bad in [65.0f32, -1.0, f32::NAN] {
        store(&mut rt, 2056, &bad.to_le_bytes());
        assert_eq!(call(&mut rt, 4, 2048), err::E_ARG, "glow {bad}");
    }
    store(&mut rt, 2056, &3.0f32.to_le_bytes());
    assert_eq!(call(&mut rt, 4, 2048), err::OK);
    assert_eq!(call(&mut rt, 4, 2048), err::E_ARG, "a second for image 1");
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    let laid: Vec<_> = dl
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Matter(m) => Some(*m),
            _ => None,
        })
        .collect();
    assert_eq!(
        laid,
        [vy_dl::Matter {
            image: 1,
            map: 1,
            glow: 3.0,
        }]
    );
}
