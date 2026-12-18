//! The runtime's part of sealed text (SPEC appendix K): the order and the
//! errors of the ten imports, the mirror of handles and pairs, the answers
//! that wait for the next frame, and the keys the page does not get. The
//! client's part (the store, the looks, the boxes) is `vy-sealed`'s.

use super::*;
use vy_abi::{err, key};

/// A sealed page. Events 400 to 409 call an import with `(a, b, c, d)` and
/// return what it returned: 400 `msg_hold(a, b)`, 401 `msg_measure(a, b,
/// c)`, 402 `msg_talk(a, b)`, 403 `msg_forward(a, b)`, 404 `msg_copy(a)`,
/// 405 `msg_drop(a)`, 406 `msg_open(a, b)`, 407 `msg_seal(a, b)`, 408
/// `dl_letter(a, 8, 8, b, c, 0xff, d)` with no list open. Event 410 sets
/// what the frame draws: `dl_letter(a, 8, 8, b, c, 0xff, d)`; 411 binds
/// node `c` to letter `d` with `sem_letter`, a compose box for talk `a`
/// and, with `b`, a search box; 412 has the frame call `msg_hold(128, a)`,
/// or with `b` 1 `msg_open(128, a)`. The frame writes what each call
/// returned from 3000. Event 201 sets what `vy_alloc` returns; every other
/// event is logged from 4096 as kind, a, b, c, d, the count at 4092. Node 1
/// is `text`, node 2 a `textbox`. At 64: `msg_seal` to a session with text
/// (27 bytes); at 96 the same with the page's data; at 128: an envelope
/// (40 bytes); at 192: a recipient, a session's id (17 bytes).
fn sealed_runtime(messaging: IdGrant, sealing: Sealing) -> Runtime {
    let bytes = wat::parse_str(
        r#"(module
            (import "vy" "msg_open" (func $open (param i32 i32) (result i32)))
            (import "vy" "msg_seal" (func $seal (param i32 i32) (result i32)))
            (import "vy" "msg_hold" (func $hold (param i32 i32) (result i32)))
            (import "vy" "msg_measure" (func $measure (param i32 f32 i32) (result i32)))
            (import "vy" "dl_letter"
                (func $letter (param i32 f32 f32 f32 i32 i32 i32) (result i32)))
            (import "vy" "sem_letter" (func $sem_letter (param i32 i32) (result i32)))
            (import "vy" "msg_talk" (func $talk (param i32 i32) (result i32)))
            (import "vy" "dl_compose"
                (func $compose (param i32 i32 f32 f32 f32 f32 i32 i32 i32) (result i32)))
            (import "vy" "dl_find" (func $find (param i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "msg_forward" (func $forward (param i32 i32) (result i32)))
            (import "vy" "msg_copy" (func $copy (param i32) (result i32)))
            (import "vy" "msg_drop" (func $drop (param i32) (result i32)))
            (import "vy" "dl_begin" (func $begin (result i32)))
            (import "vy" "dl_end" (func $end (result i32)))
            (import "vy" "sem_node"
                (func $node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 64) "\02sixteen-byte-id!\00\05\00\00\00hello")
            (data (i32.const 96) "\02sixteen-byte-id!\01\05\00\00\00hello")
            (data (i32.const 128) "an-envelope-that-the-runtime-never-reads")
            (data (i32.const 192) "\02sixteen-byte-id!")
            (global $room (mut i32) (i32.const 32768))
            (global $l (mut i32) (i32.const 0))
            (global $lw (mut i32) (i32.const 0))
            (global $look (mut i32) (i32.const 0))
            (global $flags (mut i32) (i32.const 0))
            (global $t (mut i32) (i32.const 0))
            (global $f (mut i32) (i32.const 0))
            (global $sn (mut i32) (i32.const 0))
            (global $sl (mut i32) (i32.const 0))
            (global $in (mut i32) (i32.const 0))
            (global $inopen (mut i32) (i32.const 0))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $begin))
                (drop (call $node (i32.const 1) (i32.const 0) (i32.const 1)
                    (f32.const 0) (f32.const 0) (f32.const 100) (f32.const 50)
                    (i32.const 0) (i32.const 0)))
                (drop (call $node (i32.const 2) (i32.const 0) (i32.const 5)
                    (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                    (i32.const 0) (i32.const 0)))
                (if (global.get $l) (then
                    (i32.store (i32.const 3000) (call $letter (global.get $l)
                        (f32.const 8) (f32.const 8) (f32.convert_i32_s (global.get $lw))
                        (global.get $look) (i32.const 0xff) (global.get $flags)))))
                (if (global.get $sn) (then
                    (i32.store (i32.const 3004)
                        (call $sem_letter (global.get $sn) (global.get $sl)))))
                (if (global.get $t) (then
                    (i32.store (i32.const 3008) (call $compose (global.get $t) (i32.const 2)
                        (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                        (i32.const 1) (i32.const 0xff) (i32.const 280)))))
                (if (global.get $f) (then
                    (i32.store (i32.const 3012) (call $find (i32.const 2)
                        (f32.const 0) (f32.const 100) (f32.const 300) (f32.const 40)
                        (i32.const 1) (i32.const 0xff)))))
                (if (global.get $in) (then
                    (if (global.get $inopen)
                        (then (i32.store (i32.const 3016)
                            (call $open (i32.const 128) (global.get $in))))
                        (else (i32.store (i32.const 3016)
                            (call $hold (i32.const 128) (global.get $in)))))
                    (global.set $in (i32.const 0))))
                (drop (call $end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $at i32)
                (if (i32.eq (local.get 0) (i32.const 400)) (then
                    (return (call $hold (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 401)) (then
                    (return (call $measure (local.get 1) (f32.convert_i32_s (local.get 2))
                        (local.get 3)))))
                (if (i32.eq (local.get 0) (i32.const 402)) (then
                    (return (call $talk (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 403)) (then
                    (return (call $forward (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 404)) (then
                    (return (call $copy (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 405)) (then
                    (return (call $drop (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 406)) (then
                    (return (call $open (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 407)) (then
                    (return (call $seal (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 408)) (then
                    (return (call $letter (local.get 1) (f32.const 8) (f32.const 8)
                        (f32.convert_i32_s (local.get 2)) (local.get 3) (i32.const 0xff)
                        (local.get 4)))))
                (if (i32.eq (local.get 0) (i32.const 410)) (then
                    (global.set $l (local.get 1))
                    (global.set $lw (local.get 2))
                    (global.set $look (local.get 3))
                    (global.set $flags (local.get 4))
                    (return (i32.const 1))))
                (if (i32.eq (local.get 0) (i32.const 411)) (then
                    (global.set $t (local.get 1))
                    (global.set $f (local.get 2))
                    (global.set $sn (local.get 3))
                    (global.set $sl (local.get 4))
                    (return (i32.const 1))))
                (if (i32.eq (local.get 0) (i32.const 412)) (then
                    (global.set $in (local.get 1))
                    (global.set $inopen (local.get 2))
                    (return (i32.const 1))))
                (if (i32.eq (local.get 0) (i32.const 201)) (then
                    (global.set $room (local.get 1))
                    (return (i32.const 0))))
                (local.set $at (i32.add (i32.const 4096)
                    (i32.mul (i32.load (i32.const 4092)) (i32.const 20))))
                (i32.store (local.get $at) (local.get 0))
                (i32.store (i32.add (local.get $at) (i32.const 4)) (local.get 1))
                (i32.store (i32.add (local.get $at) (i32.const 8)) (local.get 2))
                (i32.store (i32.add (local.get $at) (i32.const 12)) (local.get 3))
                (i32.store (i32.add (local.get $at) (i32.const 16)) (local.get 4))
                (i32.store (i32.const 4092) (i32.add (i32.load (i32.const 4092)) (i32.const 1)))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) global.get $room))"#,
    )
    .unwrap();
    let options = Options {
        messaging,
        sealing,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(640, 480, 1.0).unwrap();
    rt
}

const HOLD: i32 = 400;
const MEASURE: i32 = 401;
const TALK: i32 = 402;
const FORWARD: i32 = 403;
const COPY: i32 = 404;
const DROP: i32 = 405;
const OPEN: i32 = 406;
const SEAL: i32 = 407;
const LETTER_NO_LIST: i32 = 408;
const ENVELOPE: (i32, i32) = (128, 40);

fn call(rt: &mut Runtime, kind: i32, a: i32, b: i32, c: i32, d: i32) -> i32 {
    rt.event(kind, a, b, c, d).unwrap();
    rt.last_event_result()
}

fn hold(rt: &mut Runtime) -> i32 {
    call(rt, HOLD, ENVELOPE.0, ENVELOPE.1, 0, 0)
}

/// The events the page has logged since the last call.
fn log(rt: &mut Runtime, seen: &mut usize) -> Vec<[i32; 5]> {
    let n = i32::from_le_bytes(rt.read_memory(4092, 4).try_into().unwrap()) as usize;
    let out = (*seen..n)
        .map(|i| {
            let b = rt.read_memory(4096 + 20 * i, 20);
            std::array::from_fn(|k| i32::from_le_bytes(b[4 * k..4 * k + 4].try_into().unwrap()))
        })
        .collect();
    *seen = n;
    out
}

fn result_at(rt: &Runtime, at: usize) -> i32 {
    i32::from_le_bytes(rt.read_memory(at, 4).try_into().unwrap())
}

/// What the client answers `msg_hold` with for a letter of text: who it
/// is from, then the art 0 and the handle (SPEC-K.2.3).
fn held(handle: i32) -> Vec<u8> {
    let mut b = vec![7; 16];
    b.push(1);
    b.push(10);
    b.extend_from_slice(b"id.exempel");
    b.extend_from_slice(&[8; 16]);
    b.push(3);
    b.extend_from_slice(b"ada");
    b.extend_from_slice(&[9; 16]);
    b.push(vy_abi::msg::ART_TEXT);
    b.extend_from_slice(&handle.to_le_bytes());
    b
}

/// A letter the client has given handle `h` and measured at 192 in look
/// 1 to 40.5 pixels, as the page has been told.
fn measured_letter(rt: &mut Runtime, seen: &mut usize, h: i32) {
    let id = hold(rt);
    rt.msg_done(id, Ok(&held(h))).unwrap();
    rt.frame().unwrap();
    let m = call(rt, MEASURE, h, 192, 1, 0);
    rt.msg_done(
        m,
        Ok(&[4050i32.to_le_bytes(), 192i32.to_le_bytes()].concat()),
    )
    .unwrap();
    rt.frame().unwrap();
    log(rt, seen);
}

/// SPEC-K.2.1: the imports of bilaga K answer `E_DENIED` to a page that is
/// not sealed, to one from a sealed origin that does not ask for `sealed`,
/// and to a sealed one without `messaging`. A sealed page and a page from
/// a sealed origin get `b = E_DENIED` from `msg_open`, and from `msg_seal`
/// with text, whatever the client answers; the page's data is sealed as
/// in bilaga J.
#[test]
fn spec_k_2_1_the_runtime_refuses_plain_text_and_k_to_the_unsealed() {
    for (grant, sealing) in [
        (IdGrant::On, Sealing::Plain),
        (IdGrant::On, Sealing::Origin),
        (IdGrant::Ask, Sealing::Page),
        (IdGrant::Off, Sealing::Page),
    ] {
        let mut rt = sealed_runtime(grant, sealing);
        for (kind, a, b, c) in [
            (HOLD, 128, 40, 0),
            (MEASURE, 1, 192, 0),
            (TALK, 192, 17, 0),
            (FORWARD, 1, 2, 0),
            (COPY, 1, 0, 0),
            (DROP, 1, 0, 0),
        ] {
            assert_eq!(
                call(&mut rt, kind, a, b, c, 0),
                err::E_DENIED,
                "{kind} {sealing:?}"
            );
        }
        assert!(rt.take_msg_requests().is_empty());
    }
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Plain);
    let open = call(&mut rt, OPEN, 128, 40, 0, 0);
    rt.msg_done(open, Ok(b"plain")).unwrap();
    assert_eq!(log(&mut rt, &mut seen)[0][..3], [event::MSG_DONE, open, 0]);
    for sealing in [Sealing::Origin, Sealing::Page] {
        let mut seen = 0;
        let mut rt = sealed_runtime(IdGrant::On, sealing);
        let open = call(&mut rt, OPEN, 128, 40, 0, 0);
        let text = call(&mut rt, SEAL, 64, 27, 0, 0);
        let data = call(&mut rt, SEAL, 96, 27, 0, 0);
        assert_eq!((open, text, data), (1, 2, 3));
        for id in [open, text, data] {
            rt.msg_done(id, Ok(b"what the client gave")).unwrap();
        }
        assert_eq!(
            log(&mut rt, &mut seen),
            [
                [event::MSG_DONE, open, err::E_DENIED, 0, 0],
                [event::MSG_DONE, text, err::E_DENIED, 0, 0],
                [event::MSG_DONE, data, 0, 32768, 20],
            ],
            "{sealing:?}"
        );
    }
}

/// SPEC-K.2.2: a handle is the instance's from the answer that carries it;
/// letters and talks are told apart, a handle of another instance is
/// nothing here, and one let go is gone.
#[test]
fn spec_k_2_2_handles_are_numbered_in_order_and_die_with_the_instance() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    let (a, b) = (hold(&mut rt), hold(&mut rt));
    let talk = call(&mut rt, TALK, 192, 17, 0, 0);
    rt.msg_done(a, Ok(&held(1))).unwrap();
    rt.msg_done(b, Ok(&held(2))).unwrap();
    // The talk's answer waits behind the letters', so that the page gets
    // the handles in the order the client gave them.
    let mut answer = 3i32.to_le_bytes().to_vec();
    answer.extend_from_slice(&[5; 16]);
    rt.msg_done(talk, Ok(&answer)).unwrap();
    assert!(log(&mut rt, &mut seen).is_empty());
    rt.frame().unwrap();
    let got: Vec<_> = log(&mut rt, &mut seen).iter().map(|e| e[1]).collect();
    assert_eq!(got, [a, b, talk]);
    assert!(call(&mut rt, MEASURE, 1, 192, 0, 0) > 0);
    assert!(call(&mut rt, MEASURE, 2, 192, 0, 0) > 0);
    assert_eq!(call(&mut rt, MEASURE, 3, 192, 0, 0), err::E_ARG, "a talk");
    assert_eq!(
        call(&mut rt, MEASURE, 4, 192, 0, 0),
        err::E_ARG,
        "no handle"
    );
    // Another instance of the same page has none of them.
    let mut other = sealed_runtime(IdGrant::On, Sealing::Page);
    assert_eq!(call(&mut other, MEASURE, 1, 192, 0, 0), err::E_ARG);
    assert_eq!(call(&mut other, DROP, 3, 0, 0, 0), err::E_ARG);
}

/// SPEC-K.2.3: `msg_hold` tries `E_DENIED`, `E_ARG` (no bytes, more than
/// 34 322, outside memory) and `E_RATE` in that order, needs no press, and
/// passes the envelope on as it is. Its answer is laid before the page's
/// next frame and no sooner (SPEC-K.2.14): the handle for text, the
/// page's data as in bilaga J, an error code as it is.
#[test]
fn spec_k_2_3_msg_hold_answers_a_handle_and_no_text() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    let over = vy_abi::msg::MAX_ENVELOPE + 1;
    assert_eq!(call(&mut rt, HOLD, 128, 0, 0, 0), err::E_ARG);
    assert_eq!(call(&mut rt, HOLD, 128, over, 0, 0), err::E_ARG);
    assert_eq!(call(&mut rt, HOLD, 65_530, 40, 0, 0), err::E_ARG);
    let id = hold(&mut rt);
    assert_eq!(
        rt.take_msg_requests(),
        [MsgRequest {
            id,
            kind: MsgKind::Hold,
            bytes: b"an-envelope-that-the-runtime-never-reads".to_vec(),
            pressed: false,
        }]
    );
    let answer = held(1);
    rt.msg_done(id, Ok(&answer)).unwrap();
    assert!(log(&mut rt, &mut seen).is_empty(), "not before the frame");
    assert!(rt.wants_frame());
    rt.frame().unwrap();
    let len = answer.len() as i32;
    assert_eq!(
        log(&mut rt, &mut seen),
        [[event::MSG_DONE, id, 0, 32768, len]]
    );
    assert_eq!(rt.read_memory(32768, answer.len()), answer);
    let net = hold(&mut rt);
    rt.msg_done(net, Err(err::E_NET)).unwrap();
    rt.frame().unwrap();
    assert_eq!(
        log(&mut rt, &mut seen),
        [[event::MSG_DONE, net, err::E_NET, 0, 0]]
    );
    for _ in 0..16 {
        assert!(hold(&mut rt) > 0);
    }
    assert_eq!(hold(&mut rt), err::E_RATE);
}

/// SPEC-K.2.4: `msg_measure` takes a letter's handle, a width from 192 to
/// 16 384 rounded down to 64 and a look 0 to 3; a fifth pair is
/// `E_QUOTA`, and a pair asked again is answered again and not counted.
/// `MSG_SIZE` comes before the next frame with the height × 100 and the
/// width.
#[test]
fn spec_k_2_4_msg_measure_takes_four_pairs_in_a_fixed_look() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    let id = hold(&mut rt);
    rt.msg_done(id, Ok(&held(1))).unwrap();
    rt.frame().unwrap();
    log(&mut rt, &mut seen);
    for (w, look) in [(191, 0), (16_385, 0), (192, 4), (192, -1)] {
        assert_eq!(
            call(&mut rt, MEASURE, 1, w, look, 0),
            err::E_ARG,
            "{w} {look}"
        );
    }
    assert_eq!(call(&mut rt, MEASURE, 9, 192, 0, 0), err::E_ARG);
    let first = call(&mut rt, MEASURE, 1, 250, 1, 0);
    let asked = rt.take_msg_requests();
    let asked = asked.last().unwrap();
    assert_eq!((asked.id, asked.kind), (first, MsgKind::Measure));
    assert_eq!(
        asked.bytes,
        [&1i32.to_le_bytes()[..], &192i32.to_le_bytes(), &[1]].concat()
    );
    for (w, look) in [(256, 1), (320, 2), (16_384, 3)] {
        assert!(call(&mut rt, MEASURE, 1, w, look, 0) > 0);
    }
    assert_eq!(call(&mut rt, MEASURE, 1, 384, 0, 0), err::E_QUOTA);
    assert!(call(&mut rt, MEASURE, 1, 255, 1, 0) > 0, "192 again");
    rt.msg_done(
        first,
        Ok(&[4050i32.to_le_bytes(), 192i32.to_le_bytes()].concat()),
    )
    .unwrap();
    assert!(log(&mut rt, &mut seen).is_empty());
    rt.frame().unwrap();
    assert_eq!(
        log(&mut rt, &mut seen),
        [[event::MSG_SIZE, first, 0, 4050, 192]]
    );
}

/// SPEC-K.2.5: `dl_letter` tries `E_DL_STATE`, `E_DL_FULL`, `E_DENIED` and
/// `E_ARG` in that order. It lays a `LETTER` only for a letter of the
/// instance at a pair whose `MSG_SIZE` the page has had, with the rounded
/// width and the measured height; flags other than bit 0 are `E_ARG`, and
/// a call that fails lays nothing.
#[test]
fn spec_k_2_5_dl_letter_draws_only_at_a_measured_pair() {
    let mut seen = 0;
    let mut plain = sealed_runtime(IdGrant::On, Sealing::Plain);
    assert_eq!(
        call(&mut plain, LETTER_NO_LIST, 1, 192, 1, 0),
        err::E_DL_STATE
    );
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    let id = hold(&mut rt);
    rt.msg_done(id, Ok(&held(1))).unwrap();
    rt.frame().unwrap();
    let m = call(&mut rt, MEASURE, 1, 192, 1, 0);
    call(&mut rt, 410, 1, 192, 1, 0);
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3000), err::E_ARG, "asked, not answered");
    rt.msg_done(
        m,
        Ok(&[4050i32.to_le_bytes(), 192i32.to_le_bytes()].concat()),
    )
    .unwrap();
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3000), 0);
    let letter = vy_dl::Letter {
        x: 8.0,
        y: 8.0,
        w: 192.0,
        h: 40.5,
        letter: 1,
        look: 1,
        color: 0xff,
        flags: 0,
    };
    assert_eq!(
        vy_dl::decode(rt.display_list()).unwrap(),
        [vy_dl::Op::Letter(letter)]
    );
    call(&mut rt, 410, 1, 255, 1, 1);
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3000), 0, "255 is 192, and bit 0 selects");
    for (h, w, look, flags) in [
        (2, 192, 1, 0),
        (1, 256, 1, 0),
        (1, 192, 0, 0),
        (1, 192, 1, 2),
    ] {
        call(&mut rt, 410, h, w, look, flags);
        rt.frame().unwrap();
        assert_eq!(result_at(&rt, 3000), err::E_ARG, "{h} {w} {look} {flags}");
        assert!(vy_dl::decode(rt.display_list()).unwrap().is_empty());
    }
    log(&mut rt, &mut seen);
}

/// SPEC-K.2.6: `sem_letter` binds a `text`, `listitem` or `cell` node of
/// the frame to a letter of the instance, for the client's tree; a node
/// of another role, one the frame has not registered, and a handle that
/// is no letter's are `E_ARG`.
#[test]
fn spec_k_2_6_sem_letter_binds_a_node_in_the_clients_tree() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    measured_letter(&mut rt, &mut seen, 1);
    call(&mut rt, 411, 0, 0, 1, 1);
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3004), 0);
    assert_eq!(rt.sem_letters(), [(1, 1)]);
    for (node, letter) in [(2, 1), (9, 1), (1, 7)] {
        call(&mut rt, 411, 0, 0, node, letter);
        rt.frame().unwrap();
        assert_eq!(result_at(&rt, 3004), err::E_ARG, "{node} {letter}");
        assert!(rt.sem_letters().is_empty());
    }
    let mut origin = sealed_runtime(IdGrant::On, Sealing::Origin);
    call(&mut origin, 411, 0, 0, 1, 1);
    origin.frame().unwrap();
    assert_eq!(result_at(&origin, 3004), err::E_DENIED);
}

/// SPEC-K.2.11: `msg_copy` needs a letter of the instance and an unused
/// press within 1 s, as a question does (SPEC-J.2.2); then it is 0 and
/// the client is told, with no id and no answer, and asks the user: the
/// page gets nothing back, and the press is used. Text alone is no press.
#[test]
fn spec_k_2_11_copy_needs_a_press_and_never_reaches_the_page() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    measured_letter(&mut rt, &mut seen, 1);
    rt.take_msg_requests();
    assert_eq!(call(&mut rt, COPY, 1, 0, 0, 0), err::E_GESTURE);
    rt.text_input("x").unwrap();
    assert_eq!(
        call(&mut rt, COPY, 1, 0, 0, 0),
        err::E_GESTURE,
        "text is no press"
    );
    rt.event(event::POINTER_DOWN, 100, 100, 1, 0).unwrap();
    assert_eq!(call(&mut rt, COPY, 7, 0, 0, 0), err::E_ARG);
    assert_eq!(call(&mut rt, COPY, 1, 0, 0, 0), 0);
    assert_eq!(
        call(&mut rt, COPY, 1, 0, 0, 0),
        err::E_GESTURE,
        "the press is used"
    );
    assert_eq!(
        rt.take_msg_requests(),
        [MsgRequest {
            id: 0,
            kind: MsgKind::Copy,
            bytes: 1i32.to_le_bytes().to_vec(),
            pressed: false,
        }]
    );
    let after = log(&mut rt, &mut seen);
    assert!(after
        .iter()
        .all(|e| e[0] == event::POINTER_DOWN || e[0] == event::TEXT_INPUT));
}

/// SPEC-K.2.12: `msg_drop` lets a letter's or a talk's handle go: 0, the
/// client is told, and from then on the handle is nothing: no measure, no
/// letter in the list, no compose box, and a second drop is `E_ARG`.
#[test]
fn spec_k_2_12_a_dropped_handle_is_gone() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    measured_letter(&mut rt, &mut seen, 1);
    let talk = call(&mut rt, TALK, 192, 17, 0, 0);
    let mut answer = 2i32.to_le_bytes().to_vec();
    answer.extend_from_slice(&[5; 16]);
    rt.msg_done(talk, Ok(&answer)).unwrap();
    call(&mut rt, 411, 2, 0, 0, 0);
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3008), 0, "a compose box for talk 2");
    rt.take_msg_requests();
    assert_eq!(call(&mut rt, DROP, 1, 0, 0, 0), 0);
    assert_eq!(call(&mut rt, DROP, 2, 0, 0, 0), 0);
    let told: Vec<_> = rt
        .take_msg_requests()
        .into_iter()
        .map(|r| (r.id, r.kind, r.bytes))
        .collect();
    assert_eq!(
        told,
        [
            (0, MsgKind::Drop, 1i32.to_le_bytes().to_vec()),
            (0, MsgKind::Drop, 2i32.to_le_bytes().to_vec())
        ]
    );
    assert_eq!(call(&mut rt, DROP, 1, 0, 0, 0), err::E_ARG);
    assert_eq!(call(&mut rt, MEASURE, 1, 192, 1, 0), err::E_ARG);
    call(&mut rt, 410, 1, 192, 1, 0);
    rt.frame().unwrap();
    assert_eq!(
        (result_at(&rt, 3000), result_at(&rt, 3008)),
        (err::E_ARG, err::E_ARG)
    );
}

/// SPEC-K.2.14: the imports of bilaga K count in SPEC-J.2.6's limits with
/// those of bilaga J, 16 waiting at most; a request waits until its
/// answer is laid, and `MSG_SIZE` is laid no sooner than the next frame
/// even when the client answers at once.
#[test]
fn spec_k_2_14_the_limits_are_bilaga_js() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    measured_letter(&mut rt, &mut seen, 1);
    for i in 0..16 {
        let id = match i % 3 {
            0 => call(&mut rt, OPEN, 128, 40, 0, 0),
            1 => hold(&mut rt),
            _ => call(&mut rt, MEASURE, 1, 192, 1, 0),
        };
        assert!(id > 0, "{i}");
    }
    assert_eq!(hold(&mut rt), err::E_RATE);
    assert_eq!(call(&mut rt, MEASURE, 1, 192, 1, 0), err::E_RATE);
    assert_eq!(call(&mut rt, OPEN, 128, 40, 0, 0), err::E_RATE);
    for r in rt.take_msg_requests() {
        let size = [4050i32.to_le_bytes(), 192i32.to_le_bytes()].concat();
        let answer = if r.kind == MsgKind::Measure {
            size
        } else {
            held(1)
        };
        rt.msg_done(r.id, Ok(&answer)).unwrap();
    }
    // The opens are laid now (and refused, for a sealed page); the holds
    // and the sizes wait for the frame, and keep their place.
    assert_eq!(log(&mut rt, &mut seen).len(), 6);
    assert_eq!(rt.msg_waiting(), 10);
    rt.frame().unwrap();
    let laid = log(&mut rt, &mut seen);
    assert_eq!(laid.len(), 10);
    assert!(laid
        .iter()
        .all(|e| e[0] == event::MSG_DONE || e[0] == event::MSG_SIZE));
    assert_eq!(rt.msg_waiting(), 0);
}

/// SPEC-9.3.7: `msg_hold` is charged per byte it reads from the module's
/// memory, as `msg_open` is; laying out and measuring are not charged to
/// the page at all.
#[test]
fn spec_9_3_7_sealed_text_is_charged_per_byte_read() {
    let mut seen = 0;
    let fuel = |open: i32| {
        let mut rt = sealed_runtime(IdGrant::On, Sealing::Plain);
        call(&mut rt, 412, 40, open, 0, 0);
        rt.frame().unwrap();
        rt.last_frame().host_fuel
    };
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    rt.frame().unwrap();
    let base = rt.last_frame().host_fuel;
    call(&mut rt, 412, 40, 0, 0, 0);
    rt.frame().unwrap();
    assert!(result_at(&rt, 3016) > 0);
    let held = rt.last_frame().host_fuel;
    assert_eq!(held, fuel(1), "as msg_open");
    assert_eq!(held - base, 40 * FUEL_PER_HOST_BYTE);
    measured_letter(&mut rt, &mut seen, 1);
    call(&mut rt, 410, 1, 192, 1, 0);
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3000), 0);
    assert_eq!(
        rt.last_frame().host_fuel - base,
        vy_dl::LETTER_BYTES as u64 * FUEL_PER_DRAW_BYTE,
        "a LETTER costs its bytes in the list, whatever the text"
    );
}

/// SPEC-K.4.1, the runtime's part: while the node bound to a compose box
/// has focus the page gets no key but Escape and Tab's `FOCUS`, no text
/// (none is put in its memory) and no pointer event in the box; the press
/// that moves focus there is the page's.
#[test]
fn spec_k_4_1_the_page_gets_no_key_while_a_box_has_focus() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    let talk = call(&mut rt, TALK, 192, 17, 0, 0);
    let mut answer = 1i32.to_le_bytes().to_vec();
    answer.extend_from_slice(&[5; 16]);
    rt.msg_done(talk, Ok(&answer)).unwrap();
    call(&mut rt, 411, 1, 0, 0, 0);
    rt.frame().unwrap();
    assert_eq!(result_at(&rt, 3008), 0);
    log(&mut rt, &mut seen);
    rt.event(event::POINTER_DOWN, 1000, 11_000, 1, 0).unwrap();
    assert_eq!(rt.focus(), Some(2));
    assert!(matches!(rt.sealed_focus(), Some(SealedBox::Compose(c)) if c.talk == 1));
    let got = log(&mut rt, &mut seen);
    assert!(got.iter().any(|e| e[0] == event::POINTER_DOWN), "the press");
    rt.event(event::POINTER_UP, 1000, 11_000, 1, 0).unwrap();
    rt.event(event::KEY_DOWN, 4, 0, 0, 0).unwrap();
    rt.event(event::KEY_UP, 4, 0, 0, 0).unwrap();
    rt.event(event::IME_COMPOSE, 0, 0, 0, 0).unwrap();
    assert!(!rt.text_input("hemligt").unwrap());
    assert!(log(&mut rt, &mut seen).is_empty());
    let memory = rt.read_memory(0, 65_536);
    assert!(!memory.windows(7).any(|w| w == b"hemligt"));
    rt.event(event::KEY_DOWN, key::ESCAPE, 0, 0, 0).unwrap();
    assert_eq!(
        log(&mut rt, &mut seen)[0][..2],
        [event::KEY_DOWN, key::ESCAPE]
    );
    rt.event(event::POINTER_DOWN, 50_000, 40_000, 1, 0).unwrap();
    assert_ne!(rt.focus(), Some(2));
    assert!(rt.sealed_focus().is_none());
    rt.event(event::KEY_DOWN, 4, 0, 0, 0).unwrap();
    assert!(log(&mut rt, &mut seen)
        .iter()
        .any(|e| e[0] == event::KEY_DOWN && e[1] == 4));
}

/// SPEC-K.4.1 (granskning 0116, fynd 3): once the user has given a box
/// the focus, the keys and the text stay the client's when the page stops
/// binding it, until the user moves the focus: with Tab (here back to the
/// same node, which no box is bound to now) or with a press elsewhere.
#[test]
fn spec_k_4_1_the_keys_stay_with_the_box_until_the_user_moves_the_focus() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    let talk = call(&mut rt, TALK, 192, 17, 0, 0);
    let mut answer = 1i32.to_le_bytes().to_vec();
    answer.extend_from_slice(&[5; 16]);
    rt.msg_done(talk, Ok(&answer)).unwrap();
    call(&mut rt, 411, 1, 0, 0, 0);
    rt.frame().unwrap();
    rt.event(event::POINTER_DOWN, 1000, 11_000, 1, 0).unwrap();
    rt.event(event::POINTER_UP, 1000, 11_000, 1, 0).unwrap();
    assert!(rt.sealed_focus().is_some());
    // The page's own decision: no box from its next frame on.
    call(&mut rt, 411, 0, 0, 0, 0);
    rt.frame().unwrap();
    assert!(rt.sealed_focus().is_none(), "no box is bound now");
    assert!(
        matches!(rt.sealed_typing(), Some(SealedBox::Compose(c)) if c.talk == 1),
        "the keys are still the box's"
    );
    log(&mut rt, &mut seen);
    rt.event(event::KEY_DOWN, 4, 0, 0, 0).unwrap();
    rt.event(event::KEY_UP, 4, 0, 0, 0).unwrap();
    assert!(!rt.text_input("hemligt").unwrap());
    assert!(
        log(&mut rt, &mut seen).is_empty(),
        "the page got a key or text"
    );
    assert!(!rt
        .read_memory(0, 65_536)
        .windows(7)
        .any(|w| w == b"hemligt"));
    // Tab: the user moves the focus, and from then on the keys are the
    // page's again.
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert!(rt.sealed_typing().is_none());
    rt.event(event::KEY_DOWN, 4, 0, 0, 0).unwrap();
    assert!(log(&mut rt, &mut seen)
        .iter()
        .any(|e| e[0] == event::KEY_DOWN && e[1] == 4));
    // Bound and focused again, then a press elsewhere lets it go too.
    call(&mut rt, 411, 1, 0, 0, 0);
    rt.frame().unwrap();
    rt.event(event::POINTER_DOWN, 1000, 11_000, 1, 0).unwrap();
    call(&mut rt, 411, 0, 0, 0, 0);
    rt.frame().unwrap();
    assert!(rt.sealed_typing().is_some());
    rt.event(event::POINTER_DOWN, 50_000, 40_000, 1, 0).unwrap();
    assert!(rt.sealed_typing().is_none());
}

/// SPEC-K.4.1 (granskning 0134, fynd 5): the page may bind the node with
/// focus to another box, the compose box of another talk or the search
/// box. That box has the keys from the frame that binds it, and the page
/// gets no key and no text all the while.
#[test]
fn spec_k_4_1_a_box_bound_anew_to_the_node_with_focus_takes_the_keys() {
    let mut seen = 0;
    let mut rt = sealed_runtime(IdGrant::On, Sealing::Page);
    for (handle, id) in [(1i32, 5u8), (2, 6)] {
        let talk = call(&mut rt, TALK, 192, 17, 0, 0);
        let mut answer = handle.to_le_bytes().to_vec();
        answer.extend_from_slice(&[id; 16]);
        rt.msg_done(talk, Ok(&answer)).unwrap();
    }
    call(&mut rt, 411, 1, 0, 0, 0);
    rt.frame().unwrap();
    rt.event(event::POINTER_DOWN, 1000, 11_000, 1, 0).unwrap();
    rt.event(event::POINTER_UP, 1000, 11_000, 1, 0).unwrap();
    assert!(matches!(rt.sealed_typing(), Some(SealedBox::Compose(c)) if c.talk == 1));
    log(&mut rt, &mut seen);
    for (talk, find) in [(2, 0), (0, 1)] {
        call(&mut rt, 411, talk, find, 0, 0);
        rt.frame().unwrap();
        match rt.sealed_typing() {
            Some(SealedBox::Compose(c)) => assert_eq!((c.talk, find), (2, 0)),
            Some(SealedBox::Find(_)) => assert_eq!(find, 1),
            None => panic!("no box has the keys"),
        }
        rt.event(event::KEY_DOWN, 4, 0, 0, 0).unwrap();
        rt.event(event::KEY_UP, 4, 0, 0, 0).unwrap();
        assert!(!rt.text_input("hemligt").unwrap());
        assert!(
            log(&mut rt, &mut seen).is_empty(),
            "the page got a key or text"
        );
    }
    assert!(!rt
        .read_memory(0, 65_536)
        .windows(7)
        .any(|w| w == b"hemligt"));
}

/// SPEC-K.2.3 to SPEC-K.2.12 with SPEC-4.3.4: the imports of bilaga K are
/// new in 1.8, so a module that imports one needs a manifest that
/// declares 1.8.
#[test]
fn spec_k_2_the_imports_of_k_need_a_1_8_manifest() {
    let bytes = wat::parse_str(
        r#"(module
            (import "vy" "msg_hold" (func (param i32 i32) (result i32)))
            (import "vy" "dl_letter" (func (param i32 f32 f32 f32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#,
    )
    .unwrap();
    let load = |abi_minor| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(8).is_ok());
    match load(7) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            [
                "import vy::msg_hold is ABI 1.8 but the manifest declares 1.7 (SPEC-4.3.4)",
                "import vy::dl_letter is ABI 1.8 but the manifest declares 1.7 (SPEC-4.3.4)",
            ]
        ),
        other => panic!("a 1.7 module importing msg_hold: {other:?}"),
    }
}
