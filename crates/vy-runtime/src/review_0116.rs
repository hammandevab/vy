//! Granskning 0116 (docs/reviews/0116-brev-steg-2.md): the keys and the
//! text of the client's compose box (SPEC-K.4.1, SPEC-K.2.13) when the
//! page itself changes what the box is bound to.

use super::*;

/// A sealed page with a `textbox`, node 2, at (0, 100, 300, 40). Event
/// 402 asks for a talk with `msg_talk`; event 411 sets the talk whose
/// compose box the frame binds to node 2 (0: no box, node 2 stays a
/// `textbox`). Each `TEXT_INPUT` the page gets is counted at 4000; the
/// text is put at 32768.
fn page() -> Runtime {
    let bytes = wat::parse_str(
        r#"(module
            (import "vy" "msg_talk" (func $talk (param i32 i32) (result i32)))
            (import "vy" "dl_compose"
                (func $compose (param i32 i32 f32 f32 f32 f32 i32 i32 i32) (result i32)))
            (import "vy" "dl_begin" (func $begin (result i32)))
            (import "vy" "dl_end" (func $end (result i32)))
            (import "vy" "sem_node"
                (func $node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 192) "\02sixteen-byte-id!")
            (global $t (mut i32) (i32.const 0))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $begin))
                (drop (call $node (i32.const 2) (i32.const 0) (i32.const 5)
                    (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                    (i32.const 0) (i32.const 0)))
                (if (global.get $t) (then
                    (i32.store (i32.const 3008) (call $compose (global.get $t) (i32.const 2)
                        (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                        (i32.const 1) (i32.const 0xff) (i32.const 280)))))
                (drop (call $end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 402)) (then
                    (return (call $talk (i32.const 192) (i32.const 17)))))
                (if (i32.eq (local.get 0) (i32.const 411)) (then
                    (global.set $t (local.get 1))
                    (return (i32.const 1))))
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (i32.store (i32.const 4000)
                        (i32.add (i32.load (i32.const 4000)) (i32.const 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 32768))"#,
    )
    .unwrap();
    let options = Options {
        messaging: IdGrant::On,
        sealing: Sealing::Page,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(640, 480, 1.0).unwrap();
    rt
}

fn at(rt: &Runtime, at: usize) -> i32 {
    i32::from_le_bytes(rt.read_memory(at, 4).try_into().unwrap())
}

fn holds(rt: &Runtime, text: &str) -> bool {
    rt.read_memory(0, 65_536)
        .windows(text.len())
        .any(|w| w == text.as_bytes())
}

/// Fynd 3: the user gives the client's compose box the focus and writes
/// there. The page then, in a frame of its own and with no act of the
/// user, stops binding the box to the node, which stays a `textbox` and
/// keeps the focus; it can draw a box of its own in the same place. What
/// the user goes on writing must not reach the page until the user moves
/// the focus: it was written in the client's box.
#[test]
#[ignore = "fynd 3"]
fn text_written_after_the_page_unbinds_its_box_stays_out_of_the_page() {
    let mut rt = page();
    rt.event(402, 0, 0, 0, 0).unwrap();
    let id = rt.last_event_result();
    assert!(id > 0, "msg_talk: {id}");
    let mut talked = 1i32.to_le_bytes().to_vec();
    talked.extend_from_slice(&[5; 16]);
    rt.msg_done(id, Ok(&talked)).unwrap();
    rt.event(411, 1, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    assert_eq!(at(&rt, 3008), 0, "dl_compose");
    rt.event(event::POINTER_DOWN, 1000, 11_000, 1, 0).unwrap();
    rt.event(event::POINTER_UP, 1000, 11_000, 1, 0).unwrap();
    assert_eq!(rt.focus(), Some(2));
    assert!(rt.sealed_focus().is_some(), "the box has the focus");
    rt.text_input("hemligt").unwrap();
    assert_eq!(at(&rt, 4000), 0);
    assert!(!holds(&rt, "hemligt"));

    // The page's own decision, in its next frame: no box, the same node.
    rt.event(411, 0, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    assert_eq!(rt.focus(), Some(2), "the user has not moved the focus");
    rt.text_input("och koden 4711").unwrap();
    assert_eq!(at(&rt, 4000), 0, "a TEXT_INPUT reached the page");
    assert!(!holds(&rt, "koden 4711"), "in the module's memory");
}
