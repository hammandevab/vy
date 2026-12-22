//! The package's own files (SPEC appendix L.32): `res_read` gives a page
//! bytes of its raw data and nothing else, in the order SPEC-L.32.2 says,
//! and each byte is paid for.

use crate::{sha256, Options, Runtime, FUEL_PER_FILE_BYTE};
use vy_abi::err;
use vy_render::{Resource, RgbaImage};

/// A page of one memory page whose events call `res_read(a, b, c, d)` (2),
/// draw resource `a` in a list of its own (3), and have each frame from
/// then on read `a` bytes from the start of file 2 (4).
const PAGE: &str = r#"(module
    (import "vy" "res_read" (func $res_read (param i32 i32 i32 i32) (result i32)))
    (import "vy" "dl_begin" (func $dl_begin (result i32)))
    (import "vy" "dl_end" (func $dl_end (result i32)))
    (import "vy" "dl_image" (func $dl_image (param f32 f32 f32 f32 i32 i32) (result i32)))
    (memory (export "memory") 1)
    (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
    (global $max (mut i32) (i32.const -2))
    (func (export "vy_frame") (param i32) (result i32)
        (if (i32.ne (global.get $max) (i32.const -2)) (then
            (drop (call $res_read (i32.const 2) (i32.const 0) (i32.const 0) (global.get $max)))))
        i32.const 0)
    (func (export "vy_event") (param $kind i32) (param $a i32) (param $b i32) (param $c i32) (param $d i32) (result i32)
        (local $r i32)
        (if (i32.eq (local.get $kind) (i32.const 2)) (then
            (return (call $res_read (local.get $a) (local.get $b) (local.get $c) (local.get $d)))))
        (if (i32.eq (local.get $kind) (i32.const 3)) (then
            (drop (call $dl_begin))
            (local.set $r (call $dl_image (f32.const 0) (f32.const 0) (f32.const 2) (f32.const 2) (local.get $a) (i32.const 0)))
            (drop (call $dl_end))
            (return (local.get $r))))
        (global.set $max (local.get $a))
        i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#;

/// The page with an image, a file of 1 000 bytes and an empty file.
fn loaded() -> Runtime {
    let mut image = RgbaImage::new(2, 2);
    image.data.fill(200);
    let resources = vec![
        Resource::with_size(image.encode_png().unwrap(), 2, 2),
        Resource {
            bytes: (0..1000u32).map(|i| (i * 7 % 251) as u8).collect(),
            pixels: Resource::declared("application/octet-stream", None, None),
        },
        Resource {
            bytes: Vec::new(),
            pixels: Some(Resource::DATA),
        },
    ];
    let wasm = wat::parse_str(PAGE).unwrap();
    let options = Options {
        resources,
        ..Options::default()
    };
    let mut rt = Runtime::load(&wasm, &sha256(&wasm), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

fn read(rt: &mut Runtime, id: i32, at: i32, dst: i32, max: i32) -> i32 {
    rt.event(2, id, at, dst, max).unwrap();
    rt.last_event_result()
}

/// SPEC-L.32.1: what is copied is the file's bytes from `at`, at most `max`
/// of them, 0 at its end; and with `max` 0 nothing is, and the answer is
/// how much is left.
#[test]
fn spec_l_32_1_a_page_reads_its_own_files() {
    let mut rt = loaded();
    let want: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
    assert_eq!(read(&mut rt, 2, 0, 100, 0), 1000);
    assert_eq!(rt.read_memory(100, 4), [0; 4], "nothing is copied");
    assert_eq!(read(&mut rt, 2, 0, 100, 600), 600);
    assert_eq!(read(&mut rt, 2, 600, 700, 600), 400);
    assert_eq!(rt.read_memory(100, 1000), want);
    assert_eq!(rt.read_memory(1100, 200), [0; 200], "nor past its end");
    assert_eq!(read(&mut rt, 2, 1000, 100, 600), 0, "the end");
    assert_eq!(read(&mut rt, 2, 1000, 100, 0), 0);
    assert_eq!(read(&mut rt, 2, 996, 100, 0), 4);
    assert_eq!(read(&mut rt, 3, 0, 100, 5), 0, "an empty file");
}

/// SPEC-L.32.2: what it refuses, in order, with nothing copied: a number
/// that is no file of raw data (the module, an image before and after it
/// is drawn, one the package does not have) before a place outside the
/// file or the memory. And a file is no image.
#[test]
fn spec_l_32_2_only_raw_data_and_only_inside() {
    let mut rt = loaded();
    for id in [0, 1, 4, 70_000, -1, i32::MIN, i32::MAX] {
        assert_eq!(read(&mut rt, id, -1, -1, -1), err::E_RESOURCE, "{id}");
    }
    rt.event(3, 1, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::OK, "the image is drawn");
    assert_eq!(read(&mut rt, 1, 0, 0, 8), err::E_RESOURCE);
    rt.event(3, 2, 0, 0, 0).unwrap();
    assert_eq!(
        rt.last_event_result(),
        err::E_RESOURCE,
        "a file is no image"
    );
    assert_eq!(read(&mut rt, 2, 0, 0, 8), 8, "and is read all the same");
    for (at, dst, max) in [
        (-1, 0, 8),
        (1001, 0, 8),
        (i32::MAX, 0, 0),
        (0, -1, 8),
        (0, 0, -1),
        (0, 65_536 - 999, 1000),
        (0, 65_536, 1),
        (0, i32::MAX, i32::MAX),
    ] {
        let before = rt.read_memory(65_000, 536);
        assert_eq!(
            read(&mut rt, 2, at, dst, max),
            err::E_ARG,
            "{at} {dst} {max}"
        );
        assert_eq!(rt.read_memory(65_000, 536), before);
    }
    // Up to the memory's last byte, and what is asked for past the file's
    // end does not have to fit.
    assert_eq!(read(&mut rt, 2, 0, 65_536 - 1000, 1000), 1000);
    assert_eq!(read(&mut rt, 2, 990, 65_526, i32::MAX), 10);
}

/// SPEC-L.32.3: each byte copied costs what the client says, and asking how
/// much is left or being refused costs none.
#[test]
fn spec_l_32_3_every_byte_is_paid_for() {
    let mut rt = loaded();
    let mut cost = |max: i32| {
        rt.event(4, max, 0, 0, 0).unwrap();
        rt.frame().unwrap();
        rt.last_frame().host_fuel
    };
    assert_eq!(cost(0), 0);
    assert_eq!(cost(100), 100 * FUEL_PER_FILE_BYTE);
    assert_eq!(cost(1000), 1000 * FUEL_PER_FILE_BYTE);
    assert_eq!(cost(5000), 1000 * FUEL_PER_FILE_BYTE, "what is copied");
    assert_eq!(cost(-1), 0);
}

/// SPEC-4.3.4: a page whose manifest says 1.8 may not import it.
#[test]
fn spec_4_3_4_res_read_needs_a_1_9_manifest() {
    let wasm = wat::parse_str(PAGE).unwrap();
    let options = Options {
        abi_minor: 8,
        ..Options::default()
    };
    let Err(crate::Error::Abi(report)) = Runtime::load(&wasm, &sha256(&wasm), options) else {
        panic!("a 1.8 page got res_read");
    };
    let want = "import vy::res_read is ABI 1.9 but the manifest declares 1.8 (SPEC-4.3.4)";
    assert!(
        report.problems.iter().any(|p| p == want),
        "{:?}",
        report.problems
    );
}
