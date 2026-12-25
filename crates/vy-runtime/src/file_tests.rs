//! The package's own files (SPEC appendix L.32): `res_read` gives a page
//! bytes of its raw data and nothing else, in the order SPEC-L.32.2 says,
//! and each byte is paid for.

use crate::{sha256, Options, Runtime, FUEL_PER_FILE_BYTE};
use vy_abi::err;
use vy_render::{Resource, RgbaImage};

/// A page of one memory page whose events call `res_read(a, b, c, d)` (2),
/// draw resource `a` in a list of its own (3), have each frame from then on
/// read `a` bytes from the start of file 2 (4), ask whether resource `a` is
/// here (5) and open it as a sound (6).
const PAGE: &str = r#"(module
    (import "vy" "res_read" (func $res_read (param i32 i32 i32 i32) (result i32)))
    (import "vy" "res_ready" (func $res_ready (param i32) (result i32)))
    (import "vy" "snd_open" (func $snd_open (param i32) (result i32)))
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
        (if (i32.eq (local.get $kind) (i32.const 5)) (then
            (return (call $res_ready (local.get $a)))))
        (if (i32.eq (local.get $kind) (i32.const 6)) (then
            (return (call $snd_open (local.get $a)))))
        (global.set $max (local.get $a))
        i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#;

/// The page with an image, a file of 1 000 bytes and an empty file.
fn loaded() -> Runtime {
    started(&files(), &[])
}

/// What it has: an image, a file of 1 000 bytes and an empty file.
fn files() -> Vec<Resource> {
    let mut image = RgbaImage::new(2, 2);
    image.data.fill(200);
    vec![
        Resource::with_size(image.encode_png().unwrap(), 2, 2),
        Resource {
            bytes: (0..1000u32).map(|i| (i * 7 % 251) as u8).collect(),
            pixels: Resource::declared("application/octet-stream", None, None),
        },
        Resource {
            bytes: Vec::new(),
            pixels: Some(Resource::DATA),
        },
    ]
}

/// The page started with `files`, those in `coming` still on their way:
/// with none of their bytes, as whoever loads the page has none.
fn started(files: &[Resource], coming: &[u16]) -> Runtime {
    let mut resources = files.to_vec();
    for &id in coming {
        resources[usize::from(id) - 1].bytes.clear();
    }
    let wasm = wat::parse_str(PAGE).unwrap();
    let options = Options {
        resources,
        coming: coming.iter().copied().collect(),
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

/// Event `kind` with `id`, and what the page answered.
fn ask(rt: &mut Runtime, kind: i32, id: i32) -> i32 {
    rt.event(kind, id, 0, 0, 0).unwrap();
    rt.last_event_result()
}

/// SPEC-M.4.1: every resource of a page started with all of them is here,
/// and one on its way is not, until it has come; what is no resource is
/// refused.
#[test]
fn spec_m_4_1_a_resource_is_here_or_on_its_way() {
    let mut all = loaded();
    let mut some = started(&files(), &[1, 2]);
    for id in 1..=3 {
        assert_eq!(ask(&mut all, 5, id), 1, "{id}");
        assert_eq!(ask(&mut some, 5, id), i32::from(id == 3), "{id}");
    }
    for id in [0, 4, -1, 65_537, i32::MIN, i32::MAX] {
        assert_eq!(ask(&mut some, 5, id), err::E_RESOURCE, "{id}");
    }
    assert!(some.arrived(2, files()[1].clone()));
    assert_eq!([1, 2, 3].map(|id| ask(&mut some, 5, id)), [0, 1, 1]);
    // One that is here, or that the package has not, does not come.
    for id in [0, 2, 3, 4] {
        assert!(!some.arrived(id, Resource::new(vec![1])), "{id}");
    }
    assert_eq!(read(&mut some, 2, 0, 100, 0), 1000, "and is what it was");
}

/// SPEC-M.4.2: on its way it can be neither read, drawn nor opened as a
/// sound, and is as if it had always been here when it has come: the same
/// list, the same bytes.
#[test]
fn spec_m_4_2_nothing_is_done_with_what_has_not_come() {
    let mut all = loaded();
    let mut some = started(&files(), &[1, 2, 3]);
    for _ in 0..2 {
        assert_eq!(ask(&mut some, 3, 1), err::E_RESOURCE, "drawn");
        assert_eq!(read(&mut some, 2, 0, 0, 0), err::E_RESOURCE, "read");
        assert_eq!(ask(&mut some, 6, 2), err::E_RESOURCE, "opened");
    }
    assert_eq!(some.image_cache().decodes(), 0, "and it is not tried");
    for (id, resource) in (1..).zip(files()) {
        assert!(some.arrived(id, resource));
    }
    for rt in [&mut all, &mut some] {
        assert_eq!(ask(rt, 3, 1), err::OK);
        assert_eq!(read(rt, 2, 0, 100, 1000), 1000);
        // It is raw data, though no sound (SPEC-M.2.2).
        assert_eq!(ask(rt, 6, 2), err::E_ARG);
        assert_eq!(read(rt, 3, 0, 100, 5), 0, "an empty file");
    }
    assert_eq!(all.read_memory(0, 2000), some.read_memory(0, 2000));
    assert_eq!(all.display_list(), some.display_list());
}

/// SPEC-M.4.3: what the page has asked about is told once to whoever
/// fetches, and not what is here.
#[test]
fn spec_m_4_3_what_is_asked_about_is_told_once() {
    let mut rt = started(&files(), &[1, 2]);
    assert_eq!(rt.take_asked(), []);
    for id in [3, 2, 2, 0, 2] {
        ask(&mut rt, 5, id);
    }
    assert_eq!(rt.take_asked(), [2]);
    for id in [2, 1] {
        ask(&mut rt, 5, id);
    }
    assert!(rt.arrived(1, files()[0].clone()));
    assert_eq!(rt.take_asked(), [], "one that came is not asked for");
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
