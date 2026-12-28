//! The gamepad (SPEC appendix L.33): one `PAD` before a frame when the
//! state is new, nothing before a button is pressed, and a press that
//! counts for sound alone.

use crate::{sha256, Capabilities, IdGrant, Options, Runtime};
use vy_abi::{err, event, pad};

/// A page that writes down each event it is given, and each frame as kind
/// −1, at 4096 + 20·n as five numbers, with n at 4092. Kind 200 calls
/// `pointer_lock(1)`, 201 `clipboard_read(0, 0)`, 202 `id_sign(0, 4)` and
/// 203 `snd_play(1, 0, 0, 1000)`, sound 1 being made at the start; those
/// are not written down.
const PAGE: &str = r#"(module
    (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
    (import "vy" "clipboard_read" (func $clip (param i32 i32) (result i32)))
    (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
    (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
    (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
    (memory (export "memory") 1)
    (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
        (drop (call $sample (i32.const 1024) (i32.const 64) (i32.const 22050)))
        i32.const 0)
    (func $note (param i32 i32 i32 i32 i32)
        (local $at i32)
        (local.set $at (i32.add (i32.const 4096)
            (i32.mul (i32.load (i32.const 4092)) (i32.const 20))))
        (i32.store (local.get $at) (local.get 0))
        (i32.store offset=4 (local.get $at) (local.get 1))
        (i32.store offset=8 (local.get $at) (local.get 2))
        (i32.store offset=12 (local.get $at) (local.get 3))
        (i32.store offset=16 (local.get $at) (local.get 4))
        (i32.store (i32.const 4092) (i32.add (i32.load (i32.const 4092)) (i32.const 1))))
    (func (export "vy_frame") (param i32) (result i32)
        (call $note (i32.const -1) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0))
        i32.const 0)
    (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
        (if (i32.eq (local.get 0) (i32.const 200)) (then
            (return (call $lock (i32.const 1)))))
        (if (i32.eq (local.get 0) (i32.const 201)) (then
            (return (call $clip (i32.const 0) (i32.const 0)))))
        (if (i32.eq (local.get 0) (i32.const 202)) (then
            (return (call $sign (i32.const 0) (i32.const 4)))))
        (if (i32.eq (local.get 0) (i32.const 203)) (then
            (return (call $play (i32.const 1) (i32.const 0) (i32.const 0) (i32.const 1000)))))
        (call $note (local.get 0) (local.get 1) (local.get 2) (local.get 3) (local.get 4))
        i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#;

fn loaded(abi_minor: u32) -> Runtime {
    let wasm = wat::parse_str(PAGE).unwrap();
    let options = Options {
        abi_minor,
        capabilities: Capabilities {
            clipboard: true,
            ..Capabilities::default()
        },
        identity: IdGrant::Ask,
        ..Options::default()
    };
    let mut rt = Runtime::load(&wasm, &sha256(&wasm), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt
}

const FRAME: [i32; 5] = [-1, 0, 0, 0, 0];

/// A `PAD` with these buttons and the left stick this far to the right.
fn state(buttons: i32, x: i32) -> [i32; 5] {
    [event::PAD, buttons, pad::stick(x, 0), 0, 0]
}

fn give(rt: &mut Runtime, e: [i32; 5]) -> bool {
    rt.event(e[0], e[1], e[2], e[3], e[4]).unwrap()
}

/// What the page was given since the last look.
fn seen(rt: &Runtime, from: &mut usize) -> Vec<[i32; 5]> {
    let n = i32::from_le_bytes(rt.read_memory(4092, 4).try_into().unwrap()) as usize;
    let out = (*from..n)
        .map(|i| {
            let b = rt.read_memory(4096 + 20 * i, 20);
            core::array::from_fn(|k| i32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap()))
        })
        .collect();
    *from = n;
    out
}

/// SPEC-L.33.2: the state waits for the frame and comes once, right before
/// it, however often the host gives it; a state the page has already is
/// not given again, and one that is new asks for a frame.
#[test]
fn spec_l_33_2_one_pad_a_frame_and_only_a_new_state() {
    let mut rt = loaded(9);
    let mut from = 0;
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME], "at rest: nothing to tell");
    assert!(give(&mut rt, state(pad::SOUTH, 0)));
    assert!(rt.wants_frame(), "a change asks for a frame");
    give(&mut rt, state(pad::SOUTH, 9000));
    give(&mut rt, state(pad::SOUTH | pad::UP, 12_000));
    assert_eq!(seen(&rt, &mut from), [[0; 5]; 0], "it waits for the frame");
    rt.frame().unwrap();
    let last = state(pad::SOUTH | pad::UP, 12_000);
    assert_eq!(seen(&rt, &mut from), [last, FRAME]);
    assert!(!give(&mut rt, last), "the page has it");
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME]);
    // There and back again between two frames is no change.
    give(&mut rt, state(0, 0));
    give(&mut rt, last);
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME]);
    // Whatever the host says is cut to the table (SPEC-L.33.1).
    give(&mut rt, [event::PAD, -1, i32::MIN, 0, -1]);
    rt.frame().unwrap();
    let cut = [event::PAD, pad::BUTTONS, pad::stick(0, -32767), 0, 0];
    assert_eq!(seen(&rt, &mut from), [cut, FRAME]);
}

/// SPEC-L.33.2, SPEC-E.2.3: the locked mouse's movement comes first.
#[test]
fn spec_l_33_2_the_pad_comes_after_the_mouse() {
    let mut rt = loaded(9);
    let mut from = 0;
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    rt.event(200, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::OK);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    seen(&rt, &mut from);
    give(&mut rt, state(pad::EAST, 0));
    rt.event(event::POINTER_DELTA, 300, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    let kinds: Vec<i32> = seen(&rt, &mut from).iter().map(|e| e[0]).collect();
    assert_eq!(kinds, [event::POINTER_DELTA, event::PAD, -1]);
}

/// SPEC-L.33.3: a stick or a trigger tells a page nothing until a button
/// has been pressed, so it cannot see that there is a gamepad at all.
#[test]
fn spec_l_33_3_nothing_before_a_button() {
    let mut rt = loaded(9);
    let mut from = 0;
    assert!(!give(&mut rt, state(0, 20_000)));
    assert!(!give(&mut rt, [event::PAD, 0, 0, 5, pad::triggers(9, 9)]));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME]);
    give(&mut rt, state(pad::START, 20_000));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [state(pad::START, 20_000), FRAME]);
    // From then on the sticks alone are told of.
    give(&mut rt, state(0, 7));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [state(0, 7), FRAME]);
}

/// SPEC-L.33.3, SPEC-7.2.10: the pad a client draws on a touch screen is the
/// page's from the first touch, without a button; hidden, it is not any more,
/// and it is no press for sound.
#[test]
fn spec_l_33_3_a_drawn_pad_needs_no_button() {
    let mut rt = loaded(9);
    let mut from = 0;
    rt.pad_drawn();
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME], "at rest: nothing to tell");
    assert!(give(&mut rt, state(0, 20_000)));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [state(0, 20_000), FRAME]);
    rt.event(203, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_GESTURE);
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    rt.pad_drawn();
    rt.event(event::VISIBILITY, 1, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    seen(&rt, &mut from);
    assert!(
        !give(&mut rt, state(0, 9000)),
        "touched while it was hidden"
    );
    rt.pad_drawn();
    assert!(give(&mut rt, state(0, 9000)));
    // A page of an earlier ABI has no gamepad, drawn or not.
    let mut old = loaded(8);
    old.pad_drawn();
    assert!(!give(&mut old, state(0, 9000)));
}

/// SPEC-L.33.4: hidden, the pad is at rest and the page's again from the
/// next button pressed; one held down since before is no press.
#[test]
fn spec_l_33_4_a_hidden_page_lets_go_of_the_pad() {
    let mut rt = loaded(9);
    let mut from = 0;
    give(&mut rt, state(pad::SOUTH, 9000));
    rt.frame().unwrap();
    seen(&rt, &mut from);
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    assert!(!give(&mut rt, state(pad::SOUTH | pad::WEST, 9000)));
    rt.event(event::VISIBILITY, 1, 0, 0, 0).unwrap();
    assert!(
        give(&mut rt, state(pad::SOUTH | pad::WEST, 9000)),
        "at rest"
    );
    rt.frame().unwrap();
    let hidden = [event::VISIBILITY, 0, 0, 0, 0];
    let shown = [event::VISIBILITY, 1, 0, 0, 0];
    let rest = [event::PAD, 0, 0, 0, 0];
    assert_eq!(seen(&rt, &mut from), [hidden, shown, rest, FRAME]);
    give(&mut rt, state(pad::WEST, 9000));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME], "held since before");
    give(&mut rt, state(0, 0));
    give(&mut rt, state(pad::WEST, 1));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [state(pad::WEST, 1), FRAME]);
}

/// SPEC-L.33.4: a page whose manifest says an earlier ABI gets no event it
/// does not know, and no press for sound out of it either.
#[test]
fn spec_l_33_4_an_older_page_gets_no_pad() {
    let mut rt = loaded(8);
    let mut from = 0;
    assert!(!give(&mut rt, state(pad::SOUTH, 9000)));
    rt.frame().unwrap();
    assert_eq!(seen(&rt, &mut from), [FRAME]);
    rt.event(203, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_GESTURE);
}

/// SPEC-L.33.5: a button is a press for sound and opens nothing else: no
/// mouse lock, no clipboard, no question about who the user is.
#[test]
fn spec_l_33_5_a_button_is_a_press_for_sound_alone() {
    let mut rt = loaded(9);
    let ask = |rt: &mut Runtime, kind: i32| {
        rt.event(kind, 0, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    give(&mut rt, state(0, 32_000));
    assert_eq!(ask(&mut rt, 203), err::E_GESTURE, "a stick is no press");
    give(&mut rt, state(pad::SOUTH, 0));
    assert_eq!(ask(&mut rt, 200), err::E_GESTURE, "pointer_lock");
    assert_eq!(ask(&mut rt, 201), err::E_GESTURE, "clipboard_read");
    assert_eq!(ask(&mut rt, 202), err::E_GESTURE, "id_sign");
    assert_eq!(ask(&mut rt, 203), err::OK, "sound may be played");
    // The same calls after a press of the mouse, so that the refusals
    // above are the press's and not something else's.
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(ask(&mut rt, 200), err::OK);
    assert_ne!(ask(&mut rt, 201), err::E_GESTURE);
    assert!(ask(&mut rt, 202) > 0);
}
