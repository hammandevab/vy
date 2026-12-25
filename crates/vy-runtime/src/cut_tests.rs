//! The runtime's part of the cut-outs (SPEC appendix L.20): `dl_cut`, the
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

/// A page whose events call `dl_begin` (2), `dl_scene(a)` (3),
/// `dl_cut(a, b)` (4) with `b` the bits of `edge`, `dl_end` (5) and a
/// `dl_rect` (8). Its memory holds a scene at 1024.
fn cut_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_cut" (func $dl_cut (param i32 f32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return
                    (call $dl_cut (local.get 1) (f32.reinterpret_i32 (local.get 2))))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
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

fn cut(rt: &mut Runtime, image: i32, edge: f32) -> i32 {
    rt.event(4, image, edge.to_bits() as i32, 0, 0).unwrap();
    rt.last_event_result()
}

/// The page with `images` resources, each a 1 x 1 image.
fn loaded(images: usize) -> Runtime {
    started(images, false)
}

/// The same, with every image here or every one still on its way.
fn started(images: usize, coming: bool) -> Runtime {
    let bytes = cut_module();
    let mut img = vy_render::RgbaImage::new(1, 1);
    img.data.fill(255);
    let png = img.encode_png().unwrap();
    let options = Options {
        resources: (0..images)
            .map(|_| vy_render::Resource::new(png.clone()))
            .collect(),
        coming: (1..=images as u16).filter(|_| coming).collect(),
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

fn cuts(rt: &Runtime) -> Vec<vy_dl::Cut> {
    vy_dl::decode(rt.display_list())
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Cut(c) => Some(*c),
            _ => None,
        })
        .collect()
}

/// SPEC-L.20.1, SPEC-L.20.2: `dl_cut` tries in the order the sentence
/// gives: no list or no `SCENE` `E_DL_STATE`, image 0 `E_ARG`, an image
/// that is not a resource `E_RESOURCE`, then a second `CUT` for the image
/// and an `edge` out of range `E_ARG`. It needs no `LOOK`, and a refused
/// call writes nothing.
#[test]
fn spec_l_20_2_dl_cut_tries_in_the_order_given() {
    let mut rt = loaded(2);
    assert_eq!(cut(&mut rt, 1, 0.5), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(cut(&mut rt, 1, 0.5), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    assert_eq!(cut(&mut rt, 0, f32::NAN), err::E_ARG, "image 0");
    assert_eq!(cut(&mut rt, 3, f32::NAN), err::E_RESOURCE, "image 3");
    assert_eq!(cut(&mut rt, -1, 0.5), err::E_RESOURCE, "image -1");
    assert_eq!(cut(&mut rt, 70_000, 0.5), err::E_RESOURCE, "image 70 000");
    for bad in [0.0f32, 0.009, 1.001, -0.5, f32::NAN, f32::INFINITY] {
        assert_eq!(cut(&mut rt, 1, bad), err::E_ARG, "edge {bad}");
    }
    assert_eq!(cut(&mut rt, 1, 0.01), err::OK, "no LOOK needed");
    assert_eq!(cut(&mut rt, 1, 0.5), err::E_ARG, "a second for image 1");
    assert_eq!(cut(&mut rt, 2, 1.0), err::OK);
    assert_eq!(call(&mut rt, 8, 0), err::OK);
    assert_eq!(cut(&mut rt, 2, 0.5), err::E_DL_STATE, "after the layer");
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    assert_eq!(
        cuts(&rt),
        [
            vy_dl::Cut {
                image: 1,
                edge: 0.01
            },
            vy_dl::Cut {
                image: 2,
                edge: 1.0
            }
        ]
    );
}

/// SPEC-M.4.2: how an image is to be drawn can be said before it is here,
/// as it could if it were: `dl_cut` draws nothing and reads nothing.
#[test]
fn spec_m_4_2_a_cut_may_name_what_is_on_its_way() {
    let lists = [false, true].map(|coming| {
        let mut rt = started(1, coming);
        assert_eq!(call(&mut rt, 2, 0), err::OK);
        assert_eq!(call(&mut rt, 3, 1024), err::OK);
        assert_eq!(cut(&mut rt, 1, 0.5), err::OK, "coming: {coming}");
        assert_eq!(cut(&mut rt, 2, 0.5), err::E_RESOURCE, "none such");
        assert_eq!(call(&mut rt, 5, 0), err::OK);
        rt.display_list().to_vec()
    });
    assert_eq!(lists[0], lists[1]);
}

/// SPEC-L.20.1, SPEC-L.20.2: a list has at most 64 `CUT`: the 65th is
/// `E_DL_FULL` before its image is looked at.
#[test]
fn spec_l_20_1_a_list_has_at_most_64_cuts() {
    let mut rt = loaded(64);
    assert_eq!(call(&mut rt, 2, 0), err::OK);
    assert_eq!(call(&mut rt, 3, 1024), err::OK);
    for image in 1..=64 {
        assert_eq!(cut(&mut rt, image, 0.5), err::OK, "image {image}");
    }
    assert_eq!(cut(&mut rt, 0, 0.5), err::E_DL_FULL);
    assert_eq!(cut(&mut rt, 65, 0.5), err::E_DL_FULL);
    assert_eq!(call(&mut rt, 5, 0), err::OK);
    assert_eq!(cuts(&rt).len(), 64);
}
