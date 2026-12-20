//! The runtime's part of sparks and trails (SPEC appendix L.4):
//! `dl_sparks` and `dl_trail`, the order of their refusals, what they are
//! charged, and that a page of an older ABI may not import them.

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

/// What `dl_sparks` reads for `count` sparks (SPEC-L.4.1): `image`, a
/// tint, `cells` and `flags`, then each spark along x, cell `i` mod 4.
fn sparks_bytes(image: i32, cells: i32, flags: i32, count: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&image.to_le_bytes());
    for v in [2.0f32, 1.0, 0.5] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&cells.to_le_bytes());
    b.extend_from_slice(&flags.to_le_bytes());
    for i in 0..count {
        for v in [i as f32 * 0.1, 0.0, 0.0, 0.05] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[255, 180, 90, 200, (i % 4) as u8, 0]);
        b.extend_from_slice(&((i * 1000) as u16).to_le_bytes());
    }
    b
}

/// What `dl_trail` reads for `count` points (SPEC-L.4.2).
fn trail_bytes(image: i32, flags: i32, count: u32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&image.to_le_bytes());
    for v in [1.0f32, 1.0, 1.0] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&flags.to_le_bytes());
    for i in 0..count {
        for v in [i as f32 * 0.1, 0.0, 0.0, 0.2] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[200, 220, 255, 255 - i as u8]);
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

/// A page that calls one import an event and returns what it returned:
/// kind 2 `dl_begin`, 3 `dl_scene(a)`, 4 `dl_sparks(a, b)`, 5 `dl_end`,
/// 6 `dl_rect`, 7 stores byte `b` at `a`, 8 `dl_trail(a, b)`, 9
/// `dl_bend(1, a, 1)`. Its memory holds a scene at 1024, `dl_sparks`'s
/// bytes for three sparks at 2048 and with image 1 at 3072, and
/// `dl_trail`'s for four points at 4096 and with image 1 at 5120. Its
/// frame lays three sparks and a trail of four points.
fn sparks_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_bend" (func $dl_bend (param i32 i32 i32) (result i32)))
            (import "vy" "dl_sparks" (func $dl_sparks (param i32 i32) (result i32)))
            (import "vy" "dl_trail" (func $dl_trail (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "{scene}")
            (data (i32.const 2048) "{sparks}")
            (data (i32.const 3072) "{sparks_image}")
            (data (i32.const 4096) "{trail}")
            (data (i32.const 5120) "{trail_image}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_scene (i32.const 1024)))
                (drop (call $dl_sparks (i32.const 2048) (i32.const 3)))
                (drop (call $dl_trail (i32.const 4096) (i32.const 4)))
                (drop (call $dl_end))
                (i32.const 2))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_sparks (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return (call $dl_trail (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 9)) (then (return (call $dl_bend (i32.const 1) (local.get 1) (i32.const 1)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        scene = wat_data(&scene_bytes()),
        sparks = wat_data(&sparks_bytes(0, 2, 2, 3)),
        sparks_image = wat_data(&sparks_bytes(1, 2, 0, 3)),
        trail = wat_data(&trail_bytes(0, 2, 4)),
        trail_image = wat_data(&trail_bytes(1, 0, 4)),
    ))
}

fn call(rt: &mut Runtime, kind: i32, a: i32, b: i32) -> i32 {
    rt.event(kind, a, b, 0, 0).unwrap();
    rt.last_event_result()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut img = vy_render::RgbaImage::new(w, h);
    img.data.fill(255);
    img.encode_png().unwrap()
}

/// Writes `bytes` at `at` in the page's memory, a byte an event.
fn store(rt: &mut Runtime, at: i32, bytes: &[u8]) {
    for (i, b) in bytes.iter().enumerate() {
        call(rt, 7, at + i as i32, i32::from(*b));
    }
}

fn loaded() -> Runtime {
    let opts = Options {
        resources: vec![
            vy_render::Resource::new(png(4, 4)),
            vy_render::Resource::new(png(4, 2)),
        ],
        ..Options::default()
    };
    let bytes = sparks_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

/// SPEC-L.4.1, SPEC-L.4.3: `dl_sparks` tries in the order the sentence
/// gives: no list or out of place `E_DL_STATE`, then a count outside
/// 1–16 384 `E_ARG`, then the room, then bytes outside memory `E_ARG`,
/// then the image, then the values. A refused call writes nothing.
#[test]
fn spec_l_4_1_dl_sparks_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(call(&mut rt, 4, 2048, 3), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(call(&mut rt, 4, 2048, 3), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024, 0), err::OK);
    // A count outside 1-16 384 before the bytes, even outside memory.
    for count in [0, 16_385, -1] {
        assert_eq!(call(&mut rt, 4, 65_500, count), err::E_ARG, "{count}");
    }
    assert_eq!(call(&mut rt, 4, 65_500, 3), err::E_ARG, "outside memory");
    // 16 384 sparks are 393 240 bytes: more than the page's memory.
    assert_eq!(call(&mut rt, 4, 0, 16_384), err::E_ARG, "16 384 sparks");
    assert_eq!(call(&mut rt, 4, 3072, 3), err::OK, "a 4 x 4 image");
    // Image 9 is not in the package: E_RESOURCE; image 2 is not square.
    store(&mut rt, 3072, &9i32.to_le_bytes());
    assert_eq!(call(&mut rt, 4, 3072, 3), err::E_RESOURCE, "image 9");
    store(&mut rt, 3072, &2i32.to_le_bytes());
    assert_eq!(call(&mut rt, 4, 3072, 3), err::E_ARG, "a 4 x 2 image");
    store(&mut rt, 3072, &1i32.to_le_bytes());
    // The values: a tint over 64, cells 17, flag 1, a size below 0, a
    // cell outside 2 x 2, the sixth byte, a position not finite.
    let spark = 2048 + 24;
    let broken: [(i32, Vec<u8>, Vec<u8>); 7] = [
        (
            2048 + 8,
            65.0f32.to_le_bytes().to_vec(),
            1.0f32.to_le_bytes().to_vec(),
        ),
        (
            2048 + 16,
            17i32.to_le_bytes().to_vec(),
            2i32.to_le_bytes().to_vec(),
        ),
        (
            2048 + 20,
            1i32.to_le_bytes().to_vec(),
            2i32.to_le_bytes().to_vec(),
        ),
        (
            spark + 12,
            (-0.5f32).to_le_bytes().to_vec(),
            0.05f32.to_le_bytes().to_vec(),
        ),
        (spark + 20, vec![4], vec![0]),
        (spark + 21, vec![1], vec![0]),
        (
            spark + 4,
            f32::NAN.to_le_bytes().to_vec(),
            0.0f32.to_le_bytes().to_vec(),
        ),
    ];
    for (at, bad, good) in &broken {
        store(&mut rt, *at, bad);
        assert_eq!(call(&mut rt, 4, 2048, 3), err::E_ARG, "at {at}");
        store(&mut rt, *at, good);
    }
    assert_eq!(call(&mut rt, 4, 2048, 3), err::OK);
    // After SPARKS a BEND is out of place; after a RECT a SPARKS is.
    assert_eq!(call(&mut rt, 9, 2048, 0), err::E_DL_STATE);
    assert_eq!(call(&mut rt, 6, 0, 0), err::OK);
    assert_eq!(call(&mut rt, 4, 2048, 3), err::E_DL_STATE, "after a RECT");
    assert_eq!(call(&mut rt, 5, 0, 0), err::OK);
    // Only the two calls that returned OK wrote a SPARKS.
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    let laid: Vec<_> = dl
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Sparks(s) => Some((s.image, s.cells, s.flags, s.sparks.len())),
            _ => None,
        })
        .collect();
    assert_eq!(laid, [(1, 2, 0, 3), (0, 2, 2, 3)]);
    let Some(vy_dl::Op::Sparks(s)) = dl.iter().find(|o| matches!(o, vy_dl::Op::Sparks(_))) else {
        unreachable!()
    };
    assert_eq!(
        s.sparks[2],
        vy_dl::Spark {
            at: [0.2, 0.0, 0.0],
            size: 0.05,
            rgba: [255, 180, 90, 200],
            cell: 2,
            zero: 0,
            turn: 2000,
        }
    );
}

/// SPEC-L.4.2, SPEC-L.4.3: `dl_trail` tries in the order the sentence
/// gives: the state, a count outside 2–256, the room, the bytes, the
/// image, then the values.
#[test]
fn spec_l_4_2_dl_trail_tries_in_the_order_given() {
    let mut rt = loaded();
    assert_eq!(call(&mut rt, 8, 4096, 4), err::E_DL_STATE, "no list");
    assert_eq!(call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(call(&mut rt, 8, 4096, 4), err::E_DL_STATE, "no SCENE");
    assert_eq!(call(&mut rt, 3, 1024, 0), err::OK);
    for count in [0, 1, 257, -1] {
        assert_eq!(call(&mut rt, 8, 65_500, count), err::E_ARG, "{count}");
    }
    assert_eq!(call(&mut rt, 8, 65_500, 4), err::E_ARG, "outside memory");
    assert_eq!(call(&mut rt, 8, 5120, 4), err::OK, "a 4 x 4 image");
    store(&mut rt, 5120, &9i32.to_le_bytes());
    assert_eq!(call(&mut rt, 8, 5120, 4), err::E_RESOURCE, "image 9");
    store(&mut rt, 5120, &1i32.to_le_bytes());
    let point = 4096 + 20;
    let broken: [(i32, Vec<u8>, Vec<u8>); 4] = [
        (
            4096 + 4,
            (-1.0f32).to_le_bytes().to_vec(),
            1.0f32.to_le_bytes().to_vec(),
        ),
        (
            4096 + 16,
            3i32.to_le_bytes().to_vec(),
            2i32.to_le_bytes().to_vec(),
        ),
        (
            point + 12,
            (-0.2f32).to_le_bytes().to_vec(),
            0.2f32.to_le_bytes().to_vec(),
        ),
        (
            point,
            f32::INFINITY.to_le_bytes().to_vec(),
            0.0f32.to_le_bytes().to_vec(),
        ),
    ];
    for (at, bad, good) in &broken {
        store(&mut rt, *at, bad);
        assert_eq!(call(&mut rt, 8, 4096, 4), err::E_ARG, "at {at}");
        store(&mut rt, *at, good);
    }
    assert_eq!(call(&mut rt, 8, 4096, 2), err::OK, "two of the points");
    assert_eq!(call(&mut rt, 5, 0, 0), err::OK);
    let dl = vy_dl::decode(rt.display_list()).unwrap();
    let laid: Vec<_> = dl
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Trail(t) => Some((t.image, t.flags, t.points.len())),
            _ => None,
        })
        .collect();
    assert_eq!(laid, [(1, 0, 4), (0, 2, 2)]);
}

/// SPEC-9.3.4: `dl_sparks` and `dl_trail` are charged per byte of their op
/// and, when they lay it, per triangle SPEC-L.4.3 counts for it: two a
/// spark and two between each two points.
#[test]
fn spec_9_3_4_what_sparks_and_trail_are_charged() {
    let bytes = sparks_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let dl = vy_dl::decode(rt.frame_with_dt(0).unwrap()).unwrap();
    assert!(
        matches!(&dl[..], [vy_dl::Op::Scene(_), vy_dl::Op::Sparks(s), vy_dl::Op::Trail(t)]
            if s.sparks.len() == 3 && t.points.len() == 4),
        "{dl:?}"
    );
    let ops = (vy_dl::SCENE_BYTES + m3::sparks_bytes(3) as usize + m3::trail_bytes(4) as usize + 1)
        as u64
        * FUEL_PER_DRAW_BYTE;
    assert_eq!(
        rt.last_frame().host_fuel,
        ops + (2 * 3 + 2 * 3) * FUEL_PER_TRIANGLE
    );
}

/// SPEC-L.1.1, SPEC-4.3.4: a module that imports `dl_sparks` or
/// `dl_trail` needs ABI 1.9; under a manifest of 1.8 it is refused before
/// it loads, and the refusal names the import.
#[test]
fn spec_l_1_1_a_1_8_module_may_not_import_dl_sparks() {
    let bytes = sparks_module();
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
            for name in ["dl_sparks", "dl_trail"] {
                let want = format!(
                    "import vy::{name} is ABI 1.9 but the manifest declares 1.8 (SPEC-4.3.4)"
                );
                assert!(report.problems.contains(&want), "{:?}", report.problems);
            }
        }
        other => panic!("a 1.8 module importing dl_sparks: {other:?}"),
    }
}
