//! Sounds out of the package and the sound list (SPEC appendix M): what
//! `snd_open` and `snd_scene` take, in what order they refuse, and what
//! the client is handed.

use crate::{sha256, Options, Runtime, Sound, FUEL_PER_SCENE_BYTE, FUEL_PER_SOUND_FRAME};
use vy_abi::scene::{Head, Voice};
use vy_abi::{err, event};
use vy_render::Resource;

/// A page of one memory page whose events write the word `b` at `a` (300)
/// and call `snd_open(a)` (301), `snd_scene(a, b)` (302), `snd_drop(a)`
/// (303), `snd_sample(0, a, 48 000)` (304) and `snd_play(a, 0, 0, 1000)`
/// (305), and answer what the call did. After event 306 each frame opens
/// file 2 (`a` 1) or hands over 256 voices from 256 (`a` 2).
const PAGE: &str = r#"(module
    (import "vy" "snd_open" (func $open (param i32) (result i32)))
    (import "vy" "snd_scene" (func $scene (param i32 i32) (result i32)))
    (import "vy" "snd_drop" (func $drop (param i32) (result i32)))
    (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
    (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
    (memory (export "memory") 1)
    (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
    (global $each (mut i32) (i32.const 0))
    (func (export "vy_frame") (param i32) (result i32)
        (if (i32.eq (global.get $each) (i32.const 1)) (then
            (drop (call $open (i32.const 2)))))
        (if (i32.eq (global.get $each) (i32.const 2)) (then
            (drop (call $scene (i32.const 256) (i32.const 256)))))
        i32.const 0)
    (func (export "vy_event") (param $kind i32) (param $a i32) (param $b i32) (param $c i32) (param $d i32) (result i32)
        (if (i32.eq (local.get $kind) (i32.const 300)) (then
            (i32.store (local.get $a) (local.get $b))
            (return (i32.const 0))))
        (if (i32.eq (local.get $kind) (i32.const 301)) (then
            (return (call $open (local.get $a)))))
        (if (i32.eq (local.get $kind) (i32.const 302)) (then
            (return (call $scene (local.get $a) (local.get $b)))))
        (if (i32.eq (local.get $kind) (i32.const 303)) (then
            (return (call $drop (local.get $a)))))
        (if (i32.eq (local.get $kind) (i32.const 304)) (then
            (return (call $sample (i32.const 0) (local.get $a) (i32.const 48000)))))
        (if (i32.eq (local.get $kind) (i32.const 305)) (then
            (return (call $play (local.get $a) (i32.const 0) (i32.const 0) (i32.const 1000)))))
        (if (i32.eq (local.get $kind) (i32.const 306)) (then
            (global.set $each (local.get $a))))
        i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#;

/// A QOA file of the right form and `samples` samples, all bytes else 0.
fn file(samples: u32, channels: u8) -> Vec<u8> {
    use vy_abi::scene::{qoa_frame_bytes, QOA_FRAME};
    let mut f = b"qoaf".to_vec();
    f.extend(samples.to_be_bytes());
    let mut left = samples;
    while left > 0 {
        let here = left.min(QOA_FRAME);
        let len = qoa_frame_bytes(here, channels);
        let start = f.len();
        f.push(channels);
        f.extend(&44_100u32.to_be_bytes()[1..]);
        f.extend((here as u16).to_be_bytes());
        f.extend((len as u16).to_be_bytes());
        f.resize(start + len, 0);
        left -= here;
    }
    f
}

/// The page with an image (1), a mono file of 6 000 samples (2), a stereo
/// one of 100 (3), and one that is cut short (4).
fn loaded(pressed: bool) -> Runtime {
    let mut image = vy_render::RgbaImage::new(2, 2);
    image.data.fill(200);
    let data = |bytes| Resource {
        bytes,
        pixels: Some(Resource::DATA),
    };
    let mut cut = file(6_000, 1);
    cut.pop();
    let resources = vec![
        Resource::with_size(image.encode_png().unwrap(), 2, 2),
        data(file(6_000, 1)),
        data(file(100, 2)),
        data(cut),
    ];
    let wasm = wat::parse_str(PAGE).unwrap();
    let options = Options {
        resources,
        ..Options::default()
    };
    let mut rt = Runtime::load(&wasm, &sha256(&wasm), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    if pressed {
        rt.event(event::POINTER_DOWN, 1, 1, 1, 0).unwrap();
    }
    rt
}

fn call(rt: &mut Runtime, kind: i32, a: i32, b: i32) -> i32 {
    rt.event(kind, a, b, 0, 0).unwrap();
    rt.last_event_result()
}

const HEAD: Head = Head {
    at: [0.0; 3],
    forward: [0.0, 0.0, 1.0],
    up: [0.0, 1.0, 0.0],
    decay: 0,
    damp: 0,
};

fn voice(key: u32, sound: u32) -> Voice {
    Voice {
        key,
        sound,
        after: 0,
        at: 0,
        from: 0,
        until: 0,
        loop_from: 0,
        loop_to: 0,
        strength: 500,
        pitch: 1_000,
        muffle: 0,
        echo: 0,
        priority: 0,
        placed: false,
        place: [0.0; 3],
        near: 0.0,
        far: 0.0,
    }
}

fn list(voices: &[Voice]) -> Vec<u8> {
    let mut b = HEAD.bytes().to_vec();
    voices.iter().for_each(|v| b.extend(v.bytes()));
    b
}

/// Write `bytes` at 256 in the page and hand them over as a list.
fn scene(rt: &mut Runtime, bytes: &[u8]) -> i32 {
    for (k, w) in bytes.chunks_exact(4).enumerate() {
        let word = i32::from_le_bytes(w.try_into().unwrap());
        call(rt, 300, 256 + 4 * k as i32, word);
    }
    call(rt, 302, 256, (bytes.len() as i32 - 40) / 64)
}

/// SPEC-M.2.1: a sound of a file gets the next id, and the client is
/// handed which file it is and none of its bytes. It is let go of as any
/// sound, `snd_play` does not take it, and it counts for none of the
/// 16 MiB.
#[test]
fn spec_m_2_1_a_file_is_a_sound_without_a_byte_of_it() {
    let mut rt = loaded(true);
    assert_eq!(call(&mut rt, 304, 64, 0), 1);
    assert_eq!(call(&mut rt, 301, 2, 0), 2);
    assert_eq!(call(&mut rt, 301, 2, 0), 3, "the same file again");
    let took = rt.take_sounds();
    assert!(matches!(took[0], Sound::Sample { id: 1, .. }));
    assert_eq!(took[1..], [2, 3].map(|id| Sound::Open { id, resource: 2 }));
    assert_eq!(call(&mut rt, 305, 1, 0), err::OK);
    assert_eq!(call(&mut rt, 305, 2, 0), err::E_ARG);
    assert_eq!(call(&mut rt, 303, 2, 0), err::OK);
    assert_eq!(call(&mut rt, 303, 2, 0), err::E_ARG);
    assert!(rt.take_sounds().contains(&Sound::Drop { id: 2 }));
    // Made and dropped before the client took it: never handed over.
    assert_eq!(call(&mut rt, 301, 3, 0), 4);
    assert_eq!(call(&mut rt, 303, 4, 0), err::OK);
    assert_eq!(rt.take_sounds(), []);
}

/// SPEC-M.2.2: what `snd_open` refuses, in order: what is no raw data in
/// the package, then a file of another form, then a sound too many.
#[test]
fn spec_m_2_2_open_refuses_in_order() {
    let mut rt = loaded(false);
    for k in 1..=255 {
        assert_eq!(call(&mut rt, 304, 2, 0), k);
    }
    assert_eq!(call(&mut rt, 301, 2, 0), 256, "no press is needed");
    for id in [0, 1, 5, -1, i32::MAX] {
        assert_eq!(call(&mut rt, 301, id, 0), err::E_RESOURCE, "{id}");
    }
    assert_eq!(call(&mut rt, 301, 4, 0), err::E_ARG);
    assert_eq!(call(&mut rt, 301, 2, 0), err::E_QUOTA);
    assert_eq!(call(&mut rt, 303, 7, 0), err::OK);
    assert_eq!(call(&mut rt, 301, 3, 0), 257, "a refused one took no id");
}

/// SPEC-M.3.1, SPEC-M.3.2: a list is handed over as the page wrote it;
/// what is refused comes in order, changes nothing and is not counted.
#[test]
fn spec_m_3_2_a_list_is_taken_whole_or_not_at_all() {
    let mut rt = loaded(false);
    assert_eq!(call(&mut rt, 301, 2, 0), 1);
    assert_eq!(call(&mut rt, 301, 3, 0), 2);
    let good = list(&[voice(7, 1), voice(8, 2)]);
    assert_eq!(scene(&mut rt, &good), err::E_GESTURE);
    let placed = |v: Voice| Voice {
        placed: true,
        near: 1.0,
        far: 2.0,
        ..v
    };
    let bad = [
        voice(0, 1),
        voice(1, 3),
        placed(voice(1, 2)),
        Voice {
            from: 6_000,
            ..voice(1, 1)
        },
        Voice {
            until: 101,
            ..voice(1, 2)
        },
        Voice {
            loop_to: 6_001,
            ..voice(1, 1)
        },
        Voice {
            strength: 1_001,
            ..voice(1, 1)
        },
    ];
    for v in bad {
        assert_eq!(scene(&mut rt, &list(&[v])), err::E_ARG, "{v:?}");
    }
    rt.event(event::POINTER_DOWN, 1, 1, 1, 0).unwrap();
    rt.take_sounds();
    for v in bad {
        assert_eq!(scene(&mut rt, &list(&[v])), err::E_ARG, "{v:?}");
    }
    assert_eq!(
        scene(&mut rt, &list(&[voice(7, 1), voice(7, 1)])),
        err::E_ARG
    );
    for (ptr, count) in [
        (256, -1),
        (256, 257),
        (-1, 0),
        (65_536 - 39, 0),
        (i32::MAX, 256),
    ] {
        assert_eq!(call(&mut rt, 302, ptr, count), err::E_ARG, "{ptr} {count}");
    }
    assert_eq!(rt.take_sounds(), []);
    assert_eq!(scene(&mut rt, &good), err::OK);
    assert_eq!(
        rt.take_sounds(),
        [Sound::Scene {
            bytes: good.clone()
        }]
    );
    assert_eq!(scene(&mut rt, &list(&[placed(voice(1, 1))])), err::OK);
    // A sound that is gone is in no list.
    assert_eq!(call(&mut rt, 303, 2, 0), err::OK);
    assert_eq!(scene(&mut rt, &good), err::E_ARG);
}

/// SPEC-M.3.2: eight lists between two frames, and before the first; the
/// ninth is `E_QUOTA`, after everything else that can be wrong.
#[test]
fn spec_m_3_2_eight_lists_a_frame() {
    let mut rt = loaded(true);
    assert_eq!(call(&mut rt, 301, 2, 0), 1);
    for _ in 0..2 {
        for k in 1..=8 {
            assert_eq!(scene(&mut rt, &list(&[voice(k, 1)])), err::OK);
        }
        assert_eq!(scene(&mut rt, &list(&[voice(1, 1)])), err::E_QUOTA);
        assert_eq!(scene(&mut rt, &list(&[voice(0, 1)])), err::E_ARG);
        rt.frame_with_dt(16).unwrap();
    }
}

/// SPEC-M.3.3: the client is handed every list of a frame, since a voice
/// that is gone from one begins anew with the next, but not one that is
/// the same as the last. A host that never takes is kept 16.
#[test]
fn spec_m_3_3_each_list_that_changes_something_is_handed_over() {
    let mut rt = loaded(true);
    assert_eq!(call(&mut rt, 301, 2, 0), 1);
    rt.take_sounds();
    let (with, without) = (list(&[voice(1, 1)]), list(&[]));
    for l in [&with, &with, &without, &with, &with] {
        assert_eq!(scene(&mut rt, l), err::OK);
    }
    let lists: Vec<Vec<u8>> = rt
        .take_sounds()
        .into_iter()
        .map(|s| match s {
            Sound::Scene { bytes } => bytes,
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(lists, [with.clone(), without, with.clone()]);
    assert_eq!(scene(&mut rt, &with), err::OK);
    assert_eq!(rt.take_sounds(), [], "as the client has it");

    rt.frame_with_dt(16).unwrap();
    for k in 1..=200u32 {
        assert_eq!(scene(&mut rt, &list(&[voice(k, 1)])), err::OK);
        if k % 8 == 0 {
            rt.frame_with_dt(16).unwrap();
        }
        // The queue is closed up now and then, with plays in it.
        assert_eq!(call(&mut rt, 304, 2, 0), 1 + k as i32);
        assert_eq!(call(&mut rt, 303, 1 + k as i32, 0), err::OK);
    }
    let took = rt.take_sounds();
    let last: Vec<_> = (185..=200)
        .map(|k| Sound::Scene {
            bytes: list(&[voice(k, 1)]),
        })
        .collect();
    assert_eq!(took, last);
}

/// SPEC-9.3.5: a list is paid for by the byte and an opened file by its
/// frames, whatever is answered.
#[test]
fn spec_9_3_5_lists_and_files_are_paid_for() {
    let mut rt = loaded(true);
    let mut cost = |each| {
        call(&mut rt, 306, each, 0);
        rt.frame_with_dt(16).unwrap();
        rt.last_frame().host_fuel
    };
    let nothing = cost(0);
    let bytes = 40 + 256 * 64;
    // The list is refused (its memory is zeros) and paid for.
    assert!(cost(2) - nothing >= bytes * FUEL_PER_SCENE_BYTE);
    // Two frames.
    let open = cost(1) - nothing;
    assert!((2 * FUEL_PER_SOUND_FRAME..10_000).contains(&open), "{open}");
}

/// SPEC-4.3.4, SPEC-M.1.1: the two imports are of ABI 1.10, need no
/// capability, and a module that declares 1.9 may not have them.
#[test]
fn spec_m_1_1_the_imports_need_a_1_10_manifest() {
    let wasm = wat::parse_str(PAGE).unwrap();
    let needed = crate::check_abi_bytes(&wasm).unwrap().abi_minor_needed();
    assert_eq!(needed, 10);
    let options = Options {
        abi_minor: 9,
        ..Options::default()
    };
    match Runtime::load(&wasm, &sha256(&wasm), options).map(|_| ()) {
        Err(crate::Error::Abi(report)) => assert_eq!(
            report.problems,
            ["snd_open", "snd_scene"].map(|name| format!(
                "import vy::{name} is ABI 1.10 but the manifest declares 1.9 (SPEC-4.3.4)"
            ))
        ),
        other => panic!("a 1.9 module with a sound list: {other:?}"),
    }
}
