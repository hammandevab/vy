//! Review 0093 (docs/reviews/0093-vila.md): `Runtime::wake`, which lets a
//! module run again after the forced `vy_suspend` of SPEC-5.3.3
//! (SPEC-11.3.10). The modules are WAT, as in `tests.rs`.

use super::*;

/// A module on the clock a tab process gives it (`ClockSource::External`).
fn load(bytes: &[u8]) -> Runtime {
    let options = Options {
        clock: ClockSource::External,
        ..Options::default()
    };
    Runtime::load(bytes, &sha256(bytes), options).unwrap()
}

/// A module that asks for no frame of its own: `vy_frame` spins as many
/// turns as `$spin` holds (3 million is over the 8 ms budget) and
/// returns its `dt_ms` as its count of ops, so that the host can read it
/// in `FrameStats::ops_reported`. `vy_event` and `vy_suspend` do nothing.
fn quiet_but_slow() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param $dt i32) (result i32)
                (local $i i32)
                (local.set $i (i32.const 3000000))
                (block (loop
                    (br_if 1 (i32.eqz (local.get $i)))
                    (local.set $i (i32.sub (local.get $i) (i32.const 1)))
                    (br 0)))
                local.get $dt)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap()
}

/// Two frames over the budget through the host's own `frame`, at the
/// clocks 16 and 32: the module is suspended after the second.
fn suspended(wasm: &[u8]) -> Runtime {
    let mut rt = load(wasm);
    rt.set_clock_ms(0);
    rt.init(800, 600, 1.0).unwrap();
    for clock in [16, 32] {
        rt.set_clock_ms(clock);
        rt.frame().unwrap();
        assert!(rt.last_frame().over_budget);
    }
    assert!(rt.is_suspended());
    rt
}

/// Finding 4. SPEC-6.2.1: the host calls `vy_frame` only after
/// `vy_init`, after `request_frame`, after a `vy_event` that returned 1,
/// or after a window change. `wake` wants a frame of every module, also
/// of one that asked for none: none of the four happened, and the next
/// tick calls `vy_frame` all the same (a page whose frames are slow and
/// that draws only when it has to gets one more slow frame for nothing).
/// SPEC-6.2.1 is not frozen. Either `wake` keeps only the request the
/// module had made, as a tab that is hidden does, or the end of the rest
/// is added to the sentence's list by a `spec:` commit that names
/// SPEC-11.3.10 there: the frame is of use to a page that pauses in its
/// `vy_suspend` (Hopp, Block, Tassar) and has not drawn that yet. This
/// test is green either way.
#[test]
#[ignore = "granskning 0093, fynd 4"]
fn review_0093_waking_asks_for_no_frame_the_page_did_not_ask_for() {
    let spec = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../SPEC.md"),
    )
    .unwrap();
    let sentence = spec
        .lines()
        .find(|l| l.contains("**[SPEC-6.2.1]**"))
        .expect("SPEC-6.2.1");
    let mut rt = suspended(&quiet_but_slow());
    assert!(!rt.wants_frame(), "the module asked for nothing");
    rt.wake();
    assert!(!rt.is_suspended());
    assert!(
        !rt.wants_frame() || sentence.contains("SPEC-11.3.10"),
        "a frame nothing in SPEC-6.2.1 asks for: {sentence}"
    );
}

/// Finding 7. SPEC-11.3.10 says the page runs again "som en flik som
/// visas igen", and `wake` says "as a tab that is shown again does". A
/// tab shown again gets `VISIBILITY` 1 and a first frame with `dt_ms` 0
/// (SPEC-5.1.2); a page after its rest gets neither: its first frame has
/// the time since its last one, the rest included. That is what the
/// frozen SPEC-5.1.2 asks for when no `VISIBILITY` came between, and the
/// code is right; the words "as a tab shown again" are what is not.
#[test]
fn review_0093_the_first_frame_after_a_rest_has_the_time_since_the_last() {
    let mut rt = suspended(&quiet_but_slow());
    rt.wake();
    rt.set_clock_ms(32 + 250);
    rt.frame().unwrap();
    assert_eq!(
        rt.last_frame().ops_reported,
        250,
        "dt_ms of the first frame"
    );
}
