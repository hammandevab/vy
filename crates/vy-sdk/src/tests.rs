//! SDK tests against the mock host. Each test cites the spec sentence whose
//! rule the SDK mirrors; the host-side tests of the same rules live in
//! `vy-runtime` and `vy-dl`.

use crate::event::{button, key};
use crate::heap::{Grow, Heap, ALIGN, HEADER, PAGE, SMALL_MAX};
use crate::mock::{self, Op};
use crate::prelude::*;
use crate::{api, arena, math};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::alloc::Layout;
use vy_abi::{err, event as kind, limits};

fn style() -> StyleId {
    text_style(Font::Sans, 16.0, 400, Color::rgb(0, 0, 0)).unwrap()
}

/// SPEC-5.2.1..5.2.13, SPEC-D.2.1, SPEC-H.2.2, SPEC-2.1.3: the SDK binds
/// every import of namespace `vy` exactly once, the 32 of 1.0, the five of
/// 1.1 (`dl_sprite` and the 3D layer's, SPEC-D.5.1–D.5.4) and those of 1.2
/// to 1.9, and binds nothing the ABI does not have.
#[test]
fn spec_5_2_all_imports_bound() {
    const BOUND: [&str; 83] = [
        "abi_version",
        "log",
        "request_frame",
        "exit",
        "dl_begin",
        "dl_end",
        "dl_rect",
        "dl_text",
        "dl_image",
        "dl_path",
        "dl_clip_push",
        "dl_clip_pop",
        "text_style",
        "text_measure",
        "text_caret",
        "key_down",
        "ime_begin",
        "ime_end",
        "fetch_begin",
        "fetch_poll",
        "fetch_read",
        "fetch_cancel",
        "state_put",
        "state_get",
        "state_delete",
        "navigate",
        "link_register",
        "now_ms",
        "random",
        "clipboard_read",
        "clipboard_write",
        "sem_node",
        "dl_sprite",
        "m3_model",
        "m3_drop",
        "dl_scene",
        "dl_mesh",
        "pointer_lock",
        "snd_sample",
        "snd_drop",
        "snd_play",
        "id_sign",
        "dl_look",
        "dl_light",
        "dl_glass",
        "dl_shade",
        "dl_grade",
        "dl_relief",
        "msg_device",
        "msg_seal",
        "msg_open",
        "msg_hold",
        "msg_measure",
        "dl_letter",
        "sem_letter",
        "msg_talk",
        "dl_compose",
        "dl_find",
        "msg_forward",
        "msg_copy",
        "msg_drop",
        "m3_skin",
        "dl_bend",
        "dl_sparks",
        "dl_trail",
        "dl_toon",
        "dl_focus",
        "dl_rim",
        "dl_air",
        "dl_water",
        "dl_many",
        "dl_matter",
        "dl_cut",
        "dl_mirror",
        "dl_far",
        "dl_sheer",
        "dl_wind",
        "dl_clouds",
        "res_read",
        "dl_picture",
        "snd_open",
        "snd_scene",
        "res_ready",
    ];
    assert_eq!(BOUND.len(), vy_abi::imports().count());
    for ((sig, _), name) in vy_abi::imports().zip(BOUND) {
        assert_eq!(sig.name, name, "in the ABI's order");
    }
    for name in BOUND {
        assert!(vy_abi::import(name).is_some(), "{name} is not an import");
    }
    // The native stand-ins carry the ABI's Rust signatures (SPEC-5.3.1:
    // every fallible import returns its status).
    let _: unsafe fn(i32, *const u8, i32) -> i32 = crate::raw::log;
    let _: unsafe fn() -> i32 = crate::raw::dl_begin;
    let _: unsafe fn(*const u8, i32) -> i32 = crate::raw::m3_model;
    let _: unsafe fn(i32) -> i32 = crate::raw::m3_drop;
    let _: unsafe fn(*const u8) -> i32 = crate::raw::dl_scene;
    let _: unsafe fn(i32, *const u8) -> i32 = crate::raw::dl_mesh;
    let _: unsafe fn(*const u8, i32) -> i32 = crate::raw::m3_skin;
    let _: unsafe fn(i32, *const u8, i32) -> i32 = crate::raw::dl_bend;
    let _: unsafe fn(i32) -> i32 = crate::raw::pointer_lock;
    let _: unsafe fn(*const u8, i32, i32) -> i32 = crate::raw::snd_sample;
    let _: unsafe fn(i32) -> i32 = crate::raw::snd_drop;
    let _: unsafe fn(i32, i32, i32, i32) -> i32 = crate::raw::snd_play;
    let _: unsafe fn(*const u8, i32) -> i32 = crate::raw::id_sign;
    let _: unsafe fn(*const u8, i32) -> i32 = crate::raw::msg_device;
    let _: unsafe fn(*const u8, i32) -> i32 = crate::raw::msg_seal;
    let _: unsafe fn(*const u8, i32) -> i32 = crate::raw::msg_open;
    let _: unsafe fn(f32, f32, f32, i32, *const u8, i32) -> i64 = crate::raw::dl_text;
    let _: unsafe fn(f32, f32, f32, f32, i32, i32) -> i32 = crate::raw::dl_image;
    type SpriteFn = unsafe fn(f32, f32, f32, f32, i32, i32, i32, i32, i32, i32) -> i32;
    let _: SpriteFn = crate::raw::dl_sprite;
    let _: SpriteFn = crate::raw::dl_picture;
    let _: unsafe fn(i32, f32, *const u8, i32) -> i64 = crate::raw::text_measure;
    type SemNodeFn = unsafe fn(i32, i32, i32, f32, f32, f32, f32, *const u8, i32) -> i32;
    let _: SemNodeFn = crate::raw::sem_node;
    let _: unsafe fn(f32, f32, f32, f32) -> i32 = crate::raw::ime_begin;
    let _: unsafe fn(*mut u8, i32) -> i32 = crate::raw::random;
    mock::reset();
    assert_eq!(api::abi_version(), vy_abi::ABI_VERSION);
}

/// SPEC-A.1.1: every status code maps to one error and back; `OK` and other
/// non-negative results are not errors.
#[test]
fn spec_a_1_1_error_codes_roundtrip() {
    for code in [
        err::E_DENIED,
        err::E_ARG,
        err::E_OOM,
        err::E_QUOTA,
        err::E_RATE,
        err::E_DL_STATE,
        err::E_DL_FULL,
        err::E_DL_CLIP,
        err::E_RESOURCE,
        err::E_STYLE,
        err::E_ORIGIN,
        err::E_NET,
        err::E_TOO_LARGE,
        err::E_GESTURE,
    ] {
        let e = VyError::from_code(code).unwrap();
        assert_eq!(e.code(), code);
        assert!(!matches!(e, VyError::Unknown(_)), "{code}");
        assert_eq!(e.name(), crate::alloc::format!("{e}"));
    }
    assert_eq!(VyError::from_code(err::OK), None);
    assert_eq!(VyError::from_code(2000), None);
    assert_eq!(VyError::from_code(-99), Some(VyError::Unknown(-99)));
    assert_eq!(VyError::Unknown(-99).code(), -99);
}

struct TestApp {
    window: Window,
    abi_minor: i32,
    events: Vec<String>,
    suspended: u32,
}

impl App for TestApp {
    fn init(window: Window, abi_minor: i32) -> Result<Self, VyError> {
        log(Level::Info, "test: init")?;
        Ok(Self {
            window,
            abi_minor,
            events: Vec::new(),
            suspended: 0,
        })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let s = style();
        let area = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        f.rect(area, 0.0, Color::rgb(255, 255, 255))?;
        f.group(Role::Main, area, "", |f| {
            let h = f.text(10.0, 10.0, area.w - 20.0, s, "Hej")?.h;
            f.sem.node(
                Role::Heading,
                Rect::new(10.0, 10.0, area.w - 20.0, h),
                "Hej",
            )?;
            Ok(())
        })
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        self.events.push(crate::alloc::format!("{event:?}"));
        matches!(event, Event::PointerDown { .. } | Event::TextInput { .. })
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }

    fn suspend(&mut self) -> i32 {
        self.suspended += 1;
        7
    }
}

crate::export!(TestApp);

/// SPEC-5.1.1..5.1.6, SPEC-4.2.1: `export!` produces the six exports; init
/// builds the app, frame opens and closes the list and returns the opcode
/// count, event returns 1 only when the app wants a redraw, resize and
/// suspend forward, alloc serves a buffer the host can write to. Calls
/// before init are ignored.
#[test]
fn spec_5_1_exports_lifecycle() {
    mock::reset();
    assert_eq!(vy_frame(16), 0, "before init: ignored");
    assert_eq!(vy_event(kind::POINTER_DOWN, 0, 0, 1, 0), 0);
    assert_eq!(vy_suspend(), 0);
    vy_resize(1, 1, 1.0);
    assert!(mock::with(|h| h.ops.is_empty()));

    assert_eq!(vy_init(0, 800, 600, 2.0), 0);
    mock::with(|h| assert_eq!(h.logs, [(1, "test: init".into())]));
    let app = __VY_APP.get().unwrap();
    assert_eq!(
        app.window,
        Window {
            width: 800.0,
            height: 600.0,
            scale: 2.0
        }
    );
    assert_eq!(app.abi_minor, 0);

    let ops = vy_frame(16);
    assert_eq!(ops, 2, "a rect and a text");
    assert_eq!(
        mock::run_frame(__VY_APP.get().unwrap(), 16),
        Ok(2),
        "the native test entry draws the same frame"
    );
    mock::with(|h| {
        assert_eq!(h.ops.first(), Some(&Op::Begin));
        assert_eq!(h.ops.last(), Some(&Op::End));
        assert_eq!(h.frame_ops().len(), 2);
        assert!(!h.dl_open());
        assert_eq!(h.sem.len(), 2);
        assert_eq!((h.sem[0].id, h.sem[0].parent_id, h.sem[0].role), (1, 0, 15));
        assert_eq!((h.sem[1].id, h.sem[1].parent_id, h.sem[1].role), (2, 1, 2));
        assert!(h.refusals.is_empty(), "{:?}", h.refusals);
    });

    assert_eq!(vy_event(kind::POINTER_MOVE, 1050, 2000, 0, 0), 0);
    assert_eq!(
        vy_event(kind::POINTER_DOWN, 1050, 2000, 1, 0),
        1,
        "redraw wanted"
    );
    let (ptr, len) = arena::write("Hej då".as_bytes()).unwrap();
    assert_eq!(vy_event(kind::TEXT_INPUT, ptr, len, 0, 0), 1);
    let app = __VY_APP.get().unwrap();
    assert_eq!(app.events.len(), 3);
    assert!(app.events[0].starts_with("PointerMove { x: 10.5, y: 20.0"));
    assert_eq!(app.events[2], "TextInput { text: \"Hej då\" }");

    vy_resize(400, 300, 1.0);
    assert_eq!(app.window.width, 400.0);
    assert_eq!(vy_suspend(), 7);
    assert_eq!(app.suspended, 1);

    let p = vy_alloc(16);
    assert_ne!(p, 0);
    let d = arena::Dispatch::new();
    assert_eq!(d.bytes(p, 16).unwrap().len(), 16);
    assert_eq!(vy_alloc(-1), 0, "bad size is 0");
}

/// A page whose `init` asks for a style the host refuses and gives up.
struct FailingApp;

impl App for FailingApp {
    fn init(_: Window, _: i32) -> Result<Self, VyError> {
        text_style(Font::Sans, 0.0, 400, Color(0))?;
        unreachable!("the mock refuses a 0 px style");
    }
    fn frame(&mut self, _: &mut Frame, _: i32) -> Result<(), VyError> {
        Ok(())
    }
    fn event(&mut self, _: Event<'_>) -> bool {
        false
    }
    fn resize(&mut self, _: Window) {}
}

/// SPEC-5.1.1, SPEC-5.3.1: an error in `App::init` is `vy_init`'s return
/// value, the host's status code, logged at error level; the page is never
/// stored, so the other exports stay inert.
#[test]
fn spec_5_1_1_init_error_is_the_return_value() {
    mock::reset();
    let slot: crate::app::Slot<FailingApp> = crate::app::Slot::new();
    assert_eq!(
        crate::app::init(&slot, 0, 100, 100, 1.0),
        err::E_ARG,
        "the refused style's code"
    );
    assert_eq!(crate::app::frame(&slot, 16), 0);
    assert_eq!(crate::app::event(&slot, kind::POINTER_DOWN, 0, 0, 1, 0), 0);
    assert_eq!(crate::app::suspend(&slot), 0);
    mock::with(|h| {
        assert_eq!(h.refusals, ["text_style: E_ARG"]);
        assert_eq!(h.logs, [(Level::Error as i32, "E_ARG".into())]);
        assert!(h.ops.is_empty(), "no frame ran");
    });
}

/// SPEC-6.1.4: the SDK refuses the 33rd clip push and a pop without push
/// before the host sees them; an unbalanced frame is still ended.
#[test]
fn spec_6_1_4_clip_depth_checked_locally() {
    mock::reset();
    let mut f = Frame::begin();
    assert_eq!(f.clip_pop(), Err(VyError::DlClip));
    for _ in 0..limits::MAX_CLIP_DEPTH {
        f.clip_push(Rect::new(0.0, 0.0, 1.0, 1.0), 0.0).unwrap();
    }
    assert_eq!(
        f.clip_push(Rect::new(0.0, 0.0, 1.0, 1.0), 0.0),
        Err(VyError::DlClip)
    );
    assert_eq!(f.clip_depth(), 32);
    for _ in 0..31 {
        f.clip_pop().unwrap();
    }
    assert_eq!(f.ops(), 63);
    assert_eq!(f.end(), Err(VyError::DlClip), "one push left open");
    mock::with(|h| {
        assert!(!h.dl_open(), "dl_end was still called");
        assert_eq!(
            h.refusals,
            ["dl_end: E_DL_CLIP"],
            "the host saw only the end"
        );
    });
    // `clipped` pops even when the body fails.
    let mut f = Frame::begin();
    let r: Result<(), VyError> =
        f.clipped(Rect::new(0.0, 0.0, 1.0, 1.0), 4.0, |_| Err(VyError::Arg));
    assert_eq!(r, Err(VyError::Arg));
    assert_eq!(f.clip_depth(), 0);
    assert_eq!(f.end(), Ok(2));
    mock::with(|h| {
        assert!(
            matches!(h.frame_ops()[0], Op::ClipPush { radius, .. } if radius == 4.0),
            "the radius reaches the host (SPEC-5.2.3)"
        );
    });
}

/// SPEC-6.1.6: the 65 537th opcode is refused by the SDK, not the host.
#[test]
fn spec_6_1_6_op_count_checked_locally() {
    mock::reset();
    let mut f = Frame::begin();
    let r = Rect::new(0.0, 0.0, 1.0, 1.0);
    for _ in 0..limits::MAX_OPS_PER_FRAME {
        f.rect(r, 0.0, Color(0)).unwrap();
    }
    assert_eq!(f.rect(r, 0.0, Color(0)), Err(VyError::DlFull));
    assert_eq!(f.text(0.0, 0.0, 1.0, style(), "x"), Err(VyError::DlFull));
    assert_eq!(f.clip_push(r, 0.0), Err(VyError::DlFull));
    assert_eq!(f.end(), Ok(limits::MAX_OPS_PER_FRAME));
    mock::with(|h| {
        assert_eq!(h.frame_ops().len(), limits::MAX_OPS_PER_FRAME as usize);
        assert!(h.refusals.is_empty(), "{:?}", h.refusals);
    });
}

/// SPEC-9.3.2: every byte cap is checked by the SDK before the call, so an
/// over-long argument is `Arg` here and the host never copies anything.
#[test]
fn spec_9_3_2_byte_caps_checked_locally() {
    mock::reset();
    mock::with(|h| {
        h.caps.storage = true;
        h.caps.clipboard = true;
    });
    let over = |n: u32| "a".repeat(n as usize + 1);
    let s = style();
    assert_eq!(
        log(Level::Info, &over(limits::MAX_LOG_BYTES)),
        Err(VyError::Arg)
    );
    assert_eq!(
        text_measure(s, 0.0, &over(limits::MAX_TEXT_BYTES)),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::text_caret(s, &over(limits::MAX_TEXT_BYTES), 0),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::state_put(&over(limits::MAX_STATE_KEY_BYTES), b""),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::state_put(
            "k",
            &alloc::vec![0; limits::MAX_STATE_VALUE_BYTES as usize + 1]
        ),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::state_get(&over(limits::MAX_STATE_KEY_BYTES), &mut []),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::state_delete(&over(limits::MAX_STATE_KEY_BYTES)),
        Err(VyError::Arg)
    );
    let url = alloc::format!("vy://x/{}", over(limits::MAX_URL_BYTES));
    assert_eq!(api::navigate(&url, false), Err(VyError::Arg));
    assert_eq!(
        api::link_register(1, Rect::default(), &url),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::fetch_begin(api::Method::Get, &url, b""),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::fetch_begin(
            api::Method::Post,
            "vy://x/",
            &alloc::vec![0; limits::MAX_FETCH_BODY_BYTES as usize + 1]
        ),
        Err(VyError::Arg)
    );
    assert_eq!(
        api::clipboard_write(&over(limits::MAX_CLIPBOARD_BYTES)),
        Err(VyError::Arg)
    );
    let mut f = Frame::begin();
    assert_eq!(
        f.text(0.0, 0.0, 0.0, s, &over(limits::MAX_TEXT_BYTES)),
        Err(VyError::Arg)
    );
    assert_eq!(
        f.sem.node(
            Role::Text,
            Rect::default(),
            &over(limits::MAX_SEM_TEXT_BYTES)
        ),
        Err(VyError::Arg)
    );
    let mut p = Path::new();
    for _ in 0..=u16::MAX {
        p.line_to(0.0, 0.0);
    }
    assert_eq!(f.path(&p, Color(0), 0.0), Err(VyError::Arg));
    assert_eq!(
        f.image(Rect::default(), ResourceId(0), Fit::Cover),
        Err(VyError::Resource)
    );
    assert_eq!(f.end(), Ok(0));
    mock::with(|h| {
        assert!(
            h.refusals.is_empty(),
            "the host saw nothing: {:?}",
            h.refusals
        );
        assert!(h.logs.is_empty() && h.sem.is_empty() && h.links.is_empty());
    });

    // The caps themselves pass, and the host enforces its own rules too:
    // a style the SDK cannot know about is refused by the host, as `Style`.
    assert!(log(Level::Info, &"a".repeat(limits::MAX_LOG_BYTES as usize)).is_ok());
    assert_eq!(text_measure(StyleId(99), 0.0, "x"), Err(VyError::Style));
    mock::with(|h| assert_eq!(h.refusals, ["text_measure: E_STYLE"]));
}

/// SPEC-A.2.1, SPEC-A.2.2, SPEC-5.1.3: every event kind decodes with the
/// argument order of appendix A; a press names its button and a move
/// carries the held buttons as a mask; text events resolve their buffer;
/// unknown kinds and unresolvable buffers are delivered as `Unknown`.
#[test]
fn spec_a_2_1_event_decoding() {
    let none = |_, _| None;
    let dec = |k, a, b, c, d| Event::decode(k, a, b, c, d, none);
    assert_eq!(
        dec(kind::POINTER_MOVE, 1050, 2000, 1, 3),
        Event::PointerMove {
            x: 10.5,
            y: 20.0,
            buttons: button::mask(button::PRIMARY),
            modifiers: Modifiers(3)
        }
    );
    let held = button::mask(button::PRIMARY) | button::mask(button::MIDDLE);
    let Event::PointerMove { buttons, .. } = dec(kind::POINTER_MOVE, 0, 0, held, 0) else {
        panic!()
    };
    assert_eq!(buttons, 0b101, "bit n - 1 per held button n");
    assert!(buttons & button::mask(button::MIDDLE) != 0);
    assert!(buttons & button::mask(button::SECONDARY) == 0);
    let Event::PointerMove { modifiers, .. } = dec(kind::POINTER_MOVE, 0, 0, 0, 3) else {
        panic!()
    };
    assert!(modifiers.shift() && modifiers.ctrl() && !modifiers.alt() && !modifiers.meta());
    assert_eq!(
        dec(kind::POINTER_DOWN, 100, 200, 2, 0),
        Event::PointerDown {
            x: 1.0,
            y: 2.0,
            button: button::SECONDARY,
            modifiers: Modifiers(0)
        }
    );
    assert!(matches!(
        dec(kind::POINTER_UP, 0, 0, 1, 0),
        Event::PointerUp {
            button: button::PRIMARY,
            ..
        }
    ));
    assert_eq!(
        dec(kind::SCROLL, 0, -12000, 0, 0),
        Event::Scroll {
            dx: 0.0,
            dy: -120.0,
            lines: false,
            modifiers: Modifiers(0)
        }
    );
    assert!(matches!(
        dec(kind::SCROLL, 0, 300, 1, 0),
        Event::Scroll {
            dy: 3.0,
            lines: true,
            ..
        }
    ));
    assert_eq!(
        dec(kind::KEY_DOWN, key::ENTER, 1, 1, 0),
        Event::KeyDown {
            code: 0x28,
            modifiers: Modifiers(1),
            repeat: true
        }
    );
    assert_eq!(
        dec(kind::KEY_UP, key::TAB, 0, 0, 0),
        Event::KeyUp {
            code: 0x2B,
            modifiers: Modifiers(0)
        }
    );
    assert_eq!(dec(kind::POINTER_LEAVE, 0, 0, 0, 0), Event::PointerLeave);
    assert_eq!(
        dec(kind::FOCUS, 4, 1, 1, 0),
        Event::Focus {
            node: NodeId(4),
            gained: true,
            keyboard: true
        }
    );
    assert_eq!(
        dec(kind::FETCH_DONE, 3, 200, 512, 0),
        Event::FetchDone {
            request: 3,
            status: 200,
            bytes: 512
        }
    );
    assert_eq!(
        dec(kind::VISIBILITY, 0, 0, 0, 0),
        Event::Visibility { visible: false }
    );
    assert_eq!(
        dec(kind::BUDGET, 9, 8, 1, 0),
        Event::Budget {
            used_ms: 9,
            allowed_ms: 8,
            last_warning: true
        }
    );
    assert_eq!(
        dec(kind::CAPABILITY, vy_abi::cap::IME, 0, 0, 0),
        Event::Capability {
            cap: Capability::Ime,
            granted: false
        }
    );
    assert_eq!(
        dec(kind::CAPABILITY, 1, 1, 0, 0),
        Event::Capability {
            cap: Capability::Net,
            granted: true
        }
    );
    for c in Capability::ALL {
        assert_eq!(Capability::from_id(c.id()), Some(c));
        assert_eq!(vy_abi::cap::name_any(c.id()), Some(c.name()), "{c:?}");
    }
    assert_eq!(Capability::PersistFrame.id(), vy_abi::cap::PERSIST_FRAME);
    assert_eq!(Capability::Net.name(), "net");
    assert_eq!(
        dec(kind::CAPABILITY, 7, 1, 0, 0),
        Event::Capability {
            cap: Capability::Identity,
            granted: true
        },
        "capability 7 is `identity` of 1.4 (SPEC-G.2.1)"
    );
    assert_eq!(
        dec(kind::CAPABILITY, 8, 1, 0, 0),
        Event::Capability {
            cap: Capability::Messaging,
            granted: true
        },
        "capability 8 is `messaging` of 1.7 (SPEC-J.2.1)"
    );
    assert!(
        matches!(dec(kind::CAPABILITY, 9, 1, 0, 0), Event::Unknown { .. }),
        "a later version's capability id is unknown to this SDK (SPEC-A.4.1)"
    );
    assert_eq!(
        dec(99, 1, 2, 3, 4),
        Event::Unknown {
            kind: 99,
            a: 1,
            b: 2,
            c: 3,
            d: 4
        }
    );
    // Text events through the arena (SPEC-5.1.6).
    let (ptr, len) = arena::write("åäö".as_bytes()).unwrap();
    let dispatch = arena::Dispatch::new();
    let resolve = |p, l| dispatch.bytes(p, l);
    assert_eq!(
        Event::decode(kind::TEXT_INPUT, ptr, len, 0, 0, resolve),
        Event::TextInput { text: "åäö" }
    );
    assert_eq!(
        Event::decode(kind::IME_COMPOSE, ptr, len, 2, 0, resolve),
        Event::ImeCompose {
            text: "åäö",
            caret: 2
        }
    );
    assert!(matches!(
        Event::decode(kind::TEXT_INPUT, ptr, len + 1_000_000, 0, 0, resolve),
        Event::Unknown { .. }
    ));
    let (ptr, len) = arena::write(&[0xFF, 0xFE]).unwrap();
    assert!(matches!(
        Event::decode(kind::TEXT_INPUT, ptr, len, 0, 0, resolve),
        Event::Unknown { .. }
    ));
}

/// SPEC-5.1.6: `vy_alloc` hands out 8-byte aligned buffers from the arena,
/// wraps when full, and refuses sizes it cannot serve.
#[test]
fn spec_5_1_6_arena() {
    let a = arena::alloc(10);
    let b = arena::alloc(10);
    assert_ne!(a, 0);
    assert_eq!(b - a, 16, "8-byte aligned bump");
    assert_eq!(arena::alloc(arena::ARENA_BYTES as i32 + 1), 0);
    assert_eq!(arena::alloc(-1), 0);
    let big = arena::alloc(arena::ARENA_BYTES as i32);
    assert_eq!(
        arena::last(),
        (0, arena::ARENA_BYTES),
        "wrapped to the start"
    );
    let d = arena::Dispatch::new();
    assert_eq!(
        d.bytes(big, arena::ARENA_BYTES as i32).unwrap().len(),
        arena::ARENA_BYTES
    );
    assert!(d.bytes(big, arena::ARENA_BYTES as i32 + 1).is_none());
    assert!(d.bytes(-1, 1).is_none());
    assert!(d.bytes(big, -1).is_none());
}

/// SPEC-5.2.4, SPEC-5.2.5, SPEC-6.4.3: `Frame::text` returns the host's
/// width and height in logical pixels, unpacked from the same `i64` layout
/// as `text_measure`, which agrees; `max_w <= 0` wraps nothing; a refused
/// text is not counted; the page places the next element from the size it
/// got back (SPEC-2.1.3: layout lives in the module).
#[test]
fn spec_5_2_4_text_size() {
    mock::reset();
    let s = style();
    let m = text_measure(s, 100.0, "ett två tre fyra").unwrap();
    assert_eq!(m.h, 40.0, "two lines of 16 px * 1.25 under the mock model");
    assert!(m.w <= 100.0);
    let mut f = Frame::begin();
    assert_eq!(f.text(0.0, 0.0, 100.0, s, "ett två tre fyra").unwrap(), m);
    let one_line = f.text(0.0, 0.0, 0.0, s, "ett två tre fyra").unwrap();
    assert_eq!(one_line.h, 20.0, "no wrapping at max_w 0");
    assert_eq!(one_line.w, 16.0 * 0.6 * 16.0);
    assert_eq!(
        f.text(0.0, 0.0, -5.0, s, "ett två tre fyra").unwrap(),
        one_line
    );
    assert_eq!(f.text(0.0, 0.0, 0.0, StyleId(42), "x"), Err(VyError::Style));
    assert_eq!(f.ops(), 3, "a refused text is not counted");
    // The next element follows from the returned height.
    let below = f.text(20.0, 30.0 + m.h, 100.0, s, "fem").unwrap();
    assert_eq!(below.h, 20.0);
    assert_eq!(f.end(), Ok(4));
    mock::with(|h| {
        assert!(
            matches!(&h.frame_ops()[3], Op::Text { x, y, max_w, .. } if (*x, *y, *max_w) == (20.0, 70.0, 100.0))
        );
    });
    assert_eq!(api::text_caret(s, "ab\ncd", 4).unwrap(), (9.6, 20.0));
}

/// SPEC-10.1.1, SPEC-5.2.13: `Sem` numbers nodes in call order from 1,
/// nests parents with `begin`/`end`/`group`; a page's own ids are negative
/// and leave the automatic numbering alone, and a non-negative one is
/// refused, so no id is ever used twice in a frame.
#[test]
fn spec_10_1_1_sem_ids_and_parents() {
    mock::reset();
    let mut sem = Sem::new();
    let r = Rect::new(0.0, 0.0, 10.0, 10.0);
    let main = sem.begin(Role::Main, r, "").unwrap();
    assert_eq!(main, NodeId(1));
    assert_eq!(sem.node(Role::Heading, r, "H").unwrap(), NodeId(2));
    sem.group(Role::List, r, "", |sem| {
        assert_eq!(sem.node(Role::ListItem, r, "a")?, NodeId(4));
        assert_eq!(sem.node_with_id(-10, Role::ListItem, r, "b")?, NodeId(-10));
        assert_eq!(
            sem.next_id(),
            NodeId(5),
            "fixed ids do not move the counter"
        );
        assert_eq!(
            sem.node_with_id(10, Role::ListItem, r, "c"),
            Err(VyError::Arg),
            "fixed ids are negative"
        );
        assert_eq!(
            sem.node_with_id(0, Role::ListItem, r, "c"),
            Err(VyError::Arg)
        );
        Ok(())
    })
    .unwrap();
    assert_eq!(sem.parent(), 1);
    sem.end();
    sem.end();
    assert_eq!(sem.parent(), 0, "extra end is harmless");
    assert_eq!(sem.node(Role::Button, r, "Ok").unwrap(), NodeId(5));
    assert_eq!(sem.count(), 6);
    mock::with(|h| {
        let tree: Vec<(i32, i32, i32)> =
            h.sem.iter().map(|n| (n.id, n.parent_id, n.role)).collect();
        assert_eq!(
            tree,
            [
                (1, 0, 15),
                (2, 1, 2),
                (3, 1, 8),
                (4, 3, 9),
                (-10, 3, 9),
                (5, 0, 4)
            ]
        );
        assert_eq!(h.sem[5].text, "Ok");
        assert!(h.refusals.is_empty(), "the host never saw the refused ids");
    });
}

/// SPEC-5.2.3, SPEC-C.1.2: `Path` encodes 9-byte commands, `quad_to` as two;
/// `Frame::image` passes the fit mode; `Frame::path` sends the bytes.
#[test]
fn spec_c_1_2_path_and_image_encoding() {
    mock::reset();
    let mut p = Path::new();
    p.move_to(1.0, 2.0)
        .line_to(3.0, 4.0)
        .quad_to(5.0, 6.0, 7.0, 8.0)
        .close();
    assert_eq!(p.len(), 5);
    assert_eq!(p.bytes().len(), 45);
    assert_eq!(p.bytes()[0], 0);
    assert_eq!(p.bytes()[9], 1);
    assert_eq!(&p.bytes()[19..23], &7.0f32.to_le_bytes(), "end point first");
    assert_eq!(
        &p.bytes()[28..32],
        &5.0f32.to_le_bytes(),
        "then the control point"
    );
    assert_eq!(p.bytes()[36], 3);
    let mut f = Frame::begin();
    f.path(&p, Color::rgb(1, 2, 3), 2.0).unwrap();
    f.image(Rect::new(1.0, 2.0, 3.0, 4.0), ResourceId(7), Fit::Contain)
        .unwrap();
    assert_eq!(f.end(), Ok(2));
    mock::with(|h| {
        assert_eq!(
            h.frame_ops()[0],
            Op::Path {
                bytes: p.bytes().to_vec(),
                color: 0x0102_03FF,
                stroke_w: 2.0
            }
        );
        assert!(matches!(
            h.frame_ops()[1],
            Op::Image {
                resource_id: 7,
                fit: 1,
                ..
            }
        ));
    });
    // Cleared, the path is empty and builds the next from the start.
    p.clear();
    assert!(p.is_empty() && p.bytes().is_empty());
    p.move_to(9.0, 9.0);
    assert_eq!((p.len(), p.bytes().len(), p.bytes()[0]), (1, 9, 0));
}

/// SPEC-5.2.6..5.2.12: the remaining bindings pass their arguments through
/// and turn the host's codes into errors (SPEC-5.3.1: a denied capability is
/// `Denied`, the page goes on).
#[test]
fn spec_5_2_6_bindings_pass_through() {
    mock::reset();
    mock::with(|h| {
        h.keys_down.push(key::SPACE);
        h.now_ms = 42;
    });
    assert!(api::key_down(key::SPACE) && !api::key_down(key::ENTER));
    assert_eq!(api::now_ms(), 42);
    let mut buf = [0u8; 12];
    api::random(&mut buf).unwrap();
    assert_ne!(buf, [0u8; 12]);
    assert_eq!(
        api::ime_begin(Rect::new(1.0, 2.0, 3.0, 4.0)),
        Err(VyError::Denied)
    );
    assert_eq!(api::ime_end(), Err(VyError::Denied));
    assert_eq!(api::state_put("k", b"v"), Err(VyError::Denied));
    assert_eq!(api::state_delete("k"), Err(VyError::Denied));
    assert_eq!(api::clipboard_read(&mut buf), Err(VyError::Denied));
    assert_eq!(api::clipboard_write("x"), Err(VyError::Denied));
    assert_eq!(api::fetch_poll(api::Request(1)), Err(VyError::Denied));
    assert_eq!(api::fetch_cancel(api::Request(1)), Err(VyError::Denied));
    mock::with(|h| {
        assert_eq!(h.refusals.len(), 8);
        h.refusals.clear();
        h.caps.ime = true;
        h.caps.storage = true;
        h.caps.clipboard = true;
    });
    api::ime_begin(Rect::new(1.0, 2.0, 3.0, 4.0)).unwrap();
    mock::with(|h| assert_eq!(h.ime_rect, Some((1.0, 2.0, 3.0, 4.0))));
    api::ime_end().unwrap();
    api::state_put("k", "värde".as_bytes()).unwrap();
    let mut small = [0u8; 3];
    assert_eq!(
        api::state_get("k", &mut small).unwrap(),
        6,
        "full length reported"
    );
    assert_eq!(&small, b"v\xc3\xa4");
    assert_eq!(api::state_get("nej", &mut small), Err(VyError::Resource));
    api::state_delete("k").unwrap();
    assert_eq!(api::state_get("k", &mut small), Err(VyError::Resource));
    api::clipboard_write("hej").unwrap();
    let mut out = [0u8; 8];
    assert_eq!(api::clipboard_read(&mut out).unwrap(), 3);
    assert_eq!(&out[..3], b"hej");
    // An empty buffer asks for the length; a too small one is refused
    // without a copy (SPEC-5.2.12).
    assert_eq!(api::clipboard_read(&mut []).unwrap(), 3);
    let mut two = [0u8; 2];
    assert_eq!(api::clipboard_read(&mut two), Err(VyError::Arg));
    assert_eq!(two, [0, 0]);
    assert_eq!(api::navigate("ftp://x", false), Err(VyError::Arg));
    api::navigate("vy://exempel.se/", true).unwrap();
    api::link_register(3, Rect::new(0.0, 0.0, 1.0, 1.0), "https://exempel.se/").unwrap();
    api::request_frame();
    api::exit(3);
    mock::with(|h| {
        assert_eq!(h.refusals, ["clipboard_read: E_ARG"], "the small buffer");
        assert_eq!(h.navigations, [("vy://exempel.se/".into(), true)]);
        assert_eq!(h.links[0].5, "https://exempel.se/");
        assert_eq!(h.frame_requests, 1);
        assert_eq!(h.exit_code, Some(3));
    });
}

/// SPEC-5.2.9: `state_get` reports the value's full length even when `dst`
/// is shorter, and a key with no value is `Resource`, not an empty value;
/// `state_delete` makes the key missing again.
#[test]
fn spec_5_2_9_state_get_missing_key_is_resource() {
    mock::reset();
    mock::with(|h| h.caps.storage = true);
    let mut buf = [0u8; 2];
    assert_eq!(api::state_get("saknas", &mut buf), Err(VyError::Resource));
    api::state_put("k", b"abcd").unwrap();
    assert_eq!(
        api::state_get("k", &mut buf),
        Ok(4),
        "full length, two copied"
    );
    assert_eq!(&buf, b"ab");
    api::state_put("tom", b"").unwrap();
    assert_eq!(
        api::state_get("tom", &mut buf),
        Ok(0),
        "an empty value exists"
    );
    api::state_delete("k").unwrap();
    assert_eq!(api::state_get("k", &mut buf), Err(VyError::Resource));
    mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
}

/// SPEC-5.2.13, SPEC-5.2.10: a node id used twice in one frame is refused
/// as `Arg` and not counted, like the host does; links are forgotten at
/// `dl_begin` and the same id replaces the earlier rectangle.
#[test]
fn spec_5_2_13_duplicate_ids_and_links_per_frame() {
    mock::reset();
    let r = Rect::new(0.0, 0.0, 1.0, 1.0);
    let mut f = Frame::begin();
    f.sem.node_with_id(-5, Role::Button, r, "a").unwrap();
    assert_eq!(
        f.sem.node_with_id(-5, Role::Button, r, "b"),
        Err(VyError::Arg)
    );
    assert_eq!(f.sem.count(), 1);
    api::link_register(1, r, "vy://x/").unwrap();
    api::link_register(1, r, "vy://y/").unwrap();
    mock::with(|h| {
        assert_eq!(h.links.len(), 1);
        assert_eq!(h.links[0].5, "vy://y/");
        assert_eq!(h.refusals, ["sem_node: E_ARG"]);
    });
    f.end().unwrap();
    let f = Frame::begin();
    mock::with(|h| assert!(h.links.is_empty(), "dl_begin forgets the links"));
    assert_eq!(f.end(), Ok(0));
}

/// A memory source over a static arena for testing the heap natively.
struct ArenaGrow {
    base: usize,
    pages: usize,
    cap: usize,
    /// Pages left unused after each growth, as if something else had
    /// grown the memory between: the next pages do not continue the heap.
    gap: usize,
    skipped: usize,
}

impl Grow for ArenaGrow {
    fn grow(&mut self, pages: usize) -> Option<usize> {
        if self.pages + pages > self.cap {
            return None;
        }
        let addr = self.base + (self.pages + self.skipped) * PAGE;
        self.pages += pages;
        self.skipped += self.gap;
        Some(addr)
    }
}

/// A heap over `pages` pages of `backing`, which the caller keeps alive.
fn heap_over(backing: &[u8], pages: usize) -> Heap<ArenaGrow> {
    heap_with_gaps(backing, pages, 0)
}

/// As [`heap_over`], with `gap` pages of `backing` left unused after each
/// growth: `backing` holds the pages and a gap for each.
fn heap_with_gaps(backing: &[u8], pages: usize, gap: usize) -> Heap<ArenaGrow> {
    assert!(backing.len() >= pages * (1 + gap) * PAGE + ALIGN);
    Heap::new(ArenaGrow {
        base: (backing.as_ptr() as usize).div_ceil(ALIGN) * ALIGN,
        pages: 0,
        cap: pages,
        gap,
        skipped: 0,
    })
}

/// SPEC-4.2.4: the module heap grows page by page, reuses and merges freed
/// blocks, and fails cleanly (null, never a wild write) at the memory cap.
/// The last [`HEADER`] bytes of the heap are its end marker.
#[test]
fn spec_4_2_4_heap_within_cap() {
    let backing: Vec<u8> = alloc::vec![0; 4 * PAGE + ALIGN];
    let mut heap = heap_over(&backing, 4);
    let small = Layout::from_size_align(24, 8).unwrap();
    // SAFETY: single-threaded test over memory `backing` owns.
    unsafe {
        let a = heap.alloc(small);
        let b = heap.alloc(small);
        assert!(!a.is_null() && !b.is_null());
        assert_eq!(a as usize % ALIGN, 0);
        assert_eq!(
            b as usize - a as usize,
            (24 + HEADER).div_ceil(ALIGN) * ALIGN
        );
        assert_eq!(heap.free_bytes(), PAGE - HEADER - 2 * 48);
        assert_eq!(heap.check(), 2 * 48);
        heap.dealloc(a);
        heap.dealloc(b);
        assert_eq!(heap.free_blocks(), 1, "neighbours merged");
        assert_eq!(heap.free_bytes(), PAGE - HEADER);
        let c = heap.alloc(small);
        assert_eq!(c, a, "freed memory is reused first");
        heap.dealloc(c);

        let big = Layout::from_size_align(2 * PAGE, 16).unwrap();
        let d = heap.alloc(big);
        assert!(!d.is_null(), "grew by two pages: the free page counts");
        assert_eq!(heap.source().pages, 3);
        assert_eq!(d, a, "the new pages continue the free block before them");
        assert!(
            heap.alloc(big).is_null(),
            "two more pages: over the cap of 4"
        );
        assert_eq!(heap.source().pages, 3, "a refused request grows nothing");
        assert!(
            heap.alloc(Layout::from_size_align(8, 64).unwrap())
                .is_null(),
            "alignment above 16"
        );
        assert_eq!(heap.check(), 2 * PAGE + HEADER);
        heap.dealloc(d);
        assert_eq!(heap.free_bytes(), 3 * PAGE - HEADER);
        assert_eq!(heap.free_blocks(), 1);
        assert_eq!(heap.check(), 0);
    }
    drop(backing);
}

/// SPEC-5.3.3: in a heap without holes an allocation moves a pointer and a
/// free moves it back; no list is touched. 2 000 blocks are cut from the
/// current block one after the other, and freed last to first they go
/// back into it one by one. Freed first to last, each joins the free
/// block before it, which stays where it is on its list once it is a
/// large one. This is what a frame of a page does thousands of times, and
/// what the frame budget of the heaviest pages rests on.
#[test]
fn spec_5_3_3_heap_without_holes_touches_no_list() {
    const PAGES: usize = 8;
    let backing: Vec<u8> = alloc::vec![0; PAGES * PAGE + ALIGN];
    let mut heap = heap_over(&backing, PAGES);
    let layout = |i: usize| Layout::from_size_align(8 + i % 7 * 24, 8).unwrap();
    // SAFETY: single-threaded test over memory `backing` owns.
    unsafe {
        // The heap at its full size first: new pages come by way of a list.
        let all = heap.alloc(Layout::from_size_align(7 * PAGE, 8).unwrap());
        heap.dealloc(all);
        let first = heap.alloc(layout(0));
        heap.listed = 0;
        let mut blocks: Vec<*mut u8> = (1..2000).map(|i| heap.alloc(layout(i))).collect();
        assert!(blocks.iter().all(|p| !p.is_null()));
        assert_eq!(heap.listed, 0, "cut from the current block");
        while let Some(p) = blocks.pop() {
            heap.dealloc(p);
        }
        assert_eq!(heap.listed, 0, "back into the current block");
        assert_eq!(heap.free_blocks(), 1);

        // A block that grows at the end of the heap grows where it is.
        let mut grown = heap.alloc(layout(0));
        for bytes in (64..40_000).step_by(64) {
            let to = heap.realloc(grown, bytes - 64, bytes);
            assert_eq!(to, grown);
        }
        assert_eq!(heap.listed, 0, "grown into the current block");
        heap.dealloc(grown);
        grown = core::ptr::null_mut();
        assert!(grown.is_null() && heap.free_blocks() == 1);

        blocks.extend((1..2000).map(|i| heap.alloc(layout(i))));
        heap.listed = 0;
        for p in blocks.drain(..) {
            heap.dealloc(p);
        }
        // Until the free block the first ones merge to is a large one, it
        // changes list at each: twice a step, for some tens of steps.
        assert!(heap.listed < 100, "{} list changes", heap.listed);
        heap.dealloc(first);
        assert_eq!(heap.check(), 0);
        assert_eq!(heap.free_blocks(), 1);
    }
    drop(backing);
}

/// SPEC-4.2.4: a block that has to move to grow takes a free block that is
/// large enough before the heap takes new pages, also when it is the
/// heap's last block; and a page that every frame lets a list grow and
/// makes what it keeps anew does not grow with the frames. Before, the last
/// block always grew into new pages: such a page grew by some kilobytes a
/// frame, with megabytes free, until it met its cap: the second heap here
/// had 55 pages after 4 000 frames and all of its 64 after 12 000.
#[test]
fn spec_4_2_4_heap_grows_a_block_into_free_ones_first() {
    const PAGES: usize = 64;
    let layout = |bytes: usize| Layout::from_size_align(bytes, 8).unwrap();
    let backing = alloc::vec![0u8; PAGES * PAGE + ALIGN];
    // SAFETY: every pointer comes from the heap it is given back to.
    unsafe {
        let mut heap = heap_over(&backing, PAGES);
        let hole = heap.alloc(layout(4 * PAGE));
        let last = heap.alloc(layout(64));
        heap.dealloc(hole);
        let pages = heap.source().pages;
        last.write_bytes(7, 64);
        let grown = heap.realloc(last, 64, 2 * PAGE);
        assert_eq!(grown, hole, "into the free block");
        assert_eq!(heap.source().pages, pages, "no new pages");
        assert!((0..64).all(|i| *grown.add(i) == 7));
        heap.check();
    }

    let mut dice = Dice(5);
    // SAFETY: as above.
    unsafe {
        let mut heap = heap_over(&backing, PAGES);
        let mut kept: Vec<*mut u8> = (0..40).map(|_| heap.alloc(layout(700))).collect();
        for frame in 0..12_000 {
            let mut size = 64;
            let mut list = heap.alloc(layout(size));
            let to = 40_000 + dice.roll(60_000);
            while size < to {
                list = heap.realloc(list, size, size * 2);
                assert!(!list.is_null(), "frame {frame}");
                size *= 2;
                let i = dice.roll(kept.len());
                let anew = heap.alloc(layout(300 + dice.roll(900)));
                heap.dealloc(core::mem::replace(&mut kept[i], anew));
            }
            heap.dealloc(list);
        }
        // The list and its copy are three pages, and what is kept is one.
        assert!(heap.check() < 2 * PAGE);
        let pages = heap.source().pages;
        assert!(pages <= 16, "{pages} pages");
    }
}

/// A small generator for the heap tests: the same numbers at every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % sides
    }
}

/// SPEC-4.2.4: whatever a page allocates, frees and grows, in whatever
/// order, every block keeps the bytes written to it and no two blocks
/// share a byte, the heap's own bookkeeping holds (`Heap::check` at every
/// 64th step: sizes, neighbours, merged free blocks, the lists and their
/// bits, the current block), and when everything is freed the heap is one
/// free block again. 60 000 steps over sizes from one byte to several
/// pages, with the memory cap reached on the way. An allocation is null
/// only when no free block and no pages that are left can serve it
/// (granskning 0019:3), and then what there is stays as it was.
#[test]
fn spec_4_2_4_heap_keeps_every_block_whole() {
    heap_keeps_every_block_whole(0);
}

/// SPEC-4.2.4: the same when something else grows the memory between the
/// heap's own growths, so that its pages come in parts that do not
/// continue each other (granskning 0019:3). No page or SDK code does that
/// today. When everything is freed each part is one free block.
#[test]
fn spec_4_2_4_heap_in_parts_keeps_every_block_whole() {
    heap_keeps_every_block_whole(1);
}

fn heap_keeps_every_block_whole(gap: usize) {
    const PAGES: usize = 24;
    let backing: Vec<u8> = alloc::vec![0; PAGES * (1 + gap) * PAGE + ALIGN];
    let mut heap = heap_with_gaps(&backing, PAGES, gap);
    // Whether the heap can serve `bytes`; in parts, the pages a growth
    // needs depend on where it lands, and a null is not judged.
    let left = |heap: &Heap<ArenaGrow>| heap.source().cap - heap.source().pages;
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    // Live blocks: where, how many bytes, and the byte they are filled with.
    let mut live: Vec<(*mut u8, usize, u8)> = Vec::new();
    let size = |dice: &mut Dice| match dice.roll(100) {
        0..=59 => 1 + dice.roll(64),
        60..=89 => 1 + dice.roll(SMALL_MAX + 200),
        90..=98 => 1 + dice.roll(20_000),
        _ => 1 + dice.roll(3 * PAGE),
    };
    let filled = |p: *mut u8, bytes: usize, with: u8| {
        // SAFETY: `p` is a live block of at least `bytes` bytes.
        unsafe { core::slice::from_raw_parts(p, bytes) }
            .iter()
            .all(|b| *b == with)
    };
    let (mut refused, mut in_place, mut moved) = (0, 0, 0);
    // SAFETY: single-threaded test over memory `backing` owns; every
    // pointer freed or grown came from this heap and is live.
    unsafe {
        for step in 0..60_000u32 {
            let tag = step as u8 | 1;
            match dice.roll(10) {
                0..=3 => {
                    let bytes = size(&mut dice);
                    let align = 1 << dice.roll(5);
                    let p = heap.alloc(Layout::from_size_align(bytes, align).unwrap());
                    if p.is_null() {
                        refused += 1;
                        assert!(
                            gap != 0 || !heap.can_serve(bytes, left(&heap)),
                            "step {step}: {bytes} bytes refused that fit"
                        );
                    } else {
                        assert_eq!(p as usize % ALIGN, 0);
                        core::ptr::write_bytes(p, tag, bytes);
                        live.push((p, bytes, tag));
                    }
                }
                4..=6 if !live.is_empty() => {
                    let (p, bytes, with) = live.swap_remove(dice.roll(live.len()));
                    assert!(filled(p, bytes, with), "step {step}: a block changed");
                    heap.dealloc(p);
                }
                7..=9 if !live.is_empty() => {
                    let at = dice.roll(live.len());
                    let (p, bytes, with) = live[at];
                    let to = size(&mut dice);
                    let q = heap.realloc(p, bytes, to);
                    if q.is_null() {
                        refused += 1;
                        assert!(filled(p, bytes, with), "step {step}: refused, changed");
                        assert!(
                            gap != 0 || !heap.can_serve(to, left(&heap)),
                            "step {step}: {to} bytes refused that fit"
                        );
                    } else {
                        assert!(filled(q, bytes.min(to), with), "step {step}: moved wrong");
                        if q == p {
                            in_place += 1;
                        } else {
                            moved += 1;
                        }
                        core::ptr::write_bytes(q, tag, to);
                        live[at] = (q, to, tag);
                    }
                }
                _ => {}
            }
            if step % 64 == 0 {
                let used = heap.check();
                assert!(used >= live.iter().map(|l| l.1 + HEADER).sum::<usize>());
            }
        }
        assert!(refused > 0, "the cap was reached");
        assert!(
            in_place > 1000 && moved > 1000,
            "{in_place} in place, {moved} moved"
        );
        for (p, bytes, with) in live.drain(..) {
            assert!(filled(p, bytes, with));
            heap.dealloc(p);
        }
        assert_eq!(heap.check(), 0);
        let parts = heap.parts();
        assert_eq!(parts == 1, gap == 0);
        assert_eq!(heap.free_blocks(), parts, "everything merged");
        assert_eq!(
            heap.free_bytes(),
            heap.source().pages * PAGE - parts * HEADER
        );
    }
    drop(backing);
}

/// SPEC-4.2.4 (granskning 0019:2, 0019:4): the heap grows by the pages a
/// request is short of. With a small block in a heap of two pages at
/// most, a block that with its header is a page is served, and so is one
/// of 100 000 bytes: what is free at the heap's end counts, and the end
/// marker is used again. A buffer that doubles from 64 bytes to 4 MiB
/// where the heap ends never moves, and the heap is then the 64 pages of
/// its bytes and one for its header and the end marker.
#[test]
fn spec_4_2_4_heap_grows_by_what_is_missing() {
    let backing: Vec<u8> = alloc::vec![0; 66 * PAGE + ALIGN];
    let layout = |bytes: usize| Layout::from_size_align(bytes, 8).unwrap();
    // SAFETY: single-threaded test over memory `backing` owns, one heap
    // at a time.
    unsafe {
        for bytes in [PAGE - HEADER, 100_000] {
            let mut heap = heap_over(&backing, 2);
            let small = heap.alloc(layout(8));
            let large = heap.alloc(layout(bytes));
            assert!(!small.is_null() && !large.is_null(), "{bytes} bytes");
            heap.check();
        }
        let mut heap = heap_over(&backing, 66);
        let mut bytes = 64;
        let buffer = heap.alloc(layout(bytes));
        while bytes < 64 * PAGE {
            let to = heap.realloc(buffer, bytes, 2 * bytes);
            assert_eq!(to, buffer, "moved at {bytes} bytes");
            bytes *= 2;
        }
        assert_eq!(heap.source().pages, 65);
        heap.dealloc(buffer);
        assert_eq!(heap.check(), 0);
        assert_eq!(heap.free_blocks(), 1);
    }
    drop(backing);
}

/// SPEC-4.2.4 (granskning 0019:3): when pages for once do not continue
/// the heap, a request they are then short for is asked for again, whole,
/// and the heap no longer counts on its pages continuing it. Here, after
/// a small block, a block that is what is free at the heap's end and one
/// page: the page comes apart and is 16 bytes short, and the block is
/// served by two more. A block that with its header is a page then gets
/// two pages at once, which have room for the end marker of their part
/// (granskning 0019:U3).
#[test]
fn spec_4_2_4_heap_asks_again_when_pages_do_not_continue() {
    let backing: Vec<u8> = alloc::vec![0; 16 * PAGE + ALIGN];
    let mut heap = heap_with_gaps(&backing, 8, 1);
    let layout = |bytes: usize| Layout::from_size_align(bytes, 8).unwrap();
    // SAFETY: single-threaded test over memory `backing` owns.
    unsafe {
        let small = heap.alloc(layout(8));
        let large = heap.alloc(layout(heap.free_bytes() + PAGE - HEADER));
        assert!(!small.is_null() && !large.is_null());
        assert_eq!((heap.source().pages, heap.parts()), (4, 3));
        let page = heap.alloc(layout(PAGE - HEADER));
        assert!(!page.is_null(), "a page and its end marker");
        assert_eq!((heap.source().pages, heap.parts()), (6, 4));
        heap.check();
        // Four pages are more than the two that are left: refused, and
        // nothing grows.
        assert!(heap.alloc(layout(3 * PAGE)).is_null());
        assert_eq!(heap.source().pages, 6);
        heap.dealloc(page);
        heap.dealloc(large);
        heap.dealloc(small);
        assert_eq!(heap.check(), 0);
        assert_eq!(heap.free_blocks(), 4);
    }
    drop(backing);
}

/// SPEC-4.2.4 (granskning 0019:3): memory that is free is used. A hole of
/// exactly the size asked for is taken before the current block is cut,
/// a block grows into a free block after it that is on a list, and a
/// block made smaller gives back what it no longer holds, which the next
/// request of that size gets.
#[test]
fn spec_4_2_4_heap_gives_back_and_reuses() {
    let backing: Vec<u8> = alloc::vec![0; 2 * PAGE + ALIGN];
    let mut heap = heap_over(&backing, 2);
    let layout = |bytes: usize| Layout::from_size_align(bytes, 8).unwrap();
    // SAFETY: single-threaded test over memory `backing` owns.
    unsafe {
        let a = heap.alloc(layout(100));
        let _guard = heap.alloc(layout(100));
        heap.dealloc(a);
        assert_eq!(heap.alloc(layout(100)), a, "the hole of that size");

        let x = heap.alloc(layout(100));
        let y = heap.alloc(layout(100));
        let _guard = heap.alloc(layout(100));
        heap.dealloc(y);
        assert_eq!(heap.realloc(x, 100, 200), x, "into the hole after it");

        let w = heap.alloc(layout(1000));
        let _guard = heap.alloc(layout(100));
        let free = heap.free_bytes();
        assert_eq!(heap.realloc(w, 1000, 100), w);
        assert_eq!(heap.free_bytes(), free + 1024 - 128, "given back");
        let v = heap.alloc(layout(1024 - 128 - HEADER));
        assert_eq!(v as usize, w as usize + 128, "and used");
        heap.check();
    }
    drop(backing);
}

/// SPEC-5.3.3 (granskning 0018:1): what an allocation and a free cost does
/// not grow with the number of holes in the heap. With 20 000 small blocks
/// of which every other is freed, 10 000 holes that cannot merge, blocks
/// of every small size are allocated, grown and freed without one block
/// being looked at and passed over, and with at most a handful of list
/// changes each: a block is found by its size. The
/// allocator before this one kept its free blocks in one list by address
/// and walked the holes at every free and every allocation, which is what
/// put `kalkyl` over the frame budget. Only a request above `SMALL_MAX`
/// searches, and only among the large free blocks.
#[test]
fn spec_5_3_3_heap_cost_does_not_grow_with_the_holes() {
    const PAGES: usize = 48;
    let backing: Vec<u8> = alloc::vec![0; PAGES * PAGE + ALIGN];
    let mut heap = heap_over(&backing, PAGES);
    let mut dice = Dice(0x2545_F491_4F6C_DD1D);
    let layout = |bytes: usize| Layout::from_size_align(bytes, 8).unwrap();
    // SAFETY: as above.
    unsafe {
        let mut blocks: Vec<*mut u8> = (0..20_000)
            .map(|i| heap.alloc(layout(16 + (i % 5) * 16)))
            .collect();
        assert!(blocks.iter().all(|p| !p.is_null()));
        for p in blocks.iter_mut().step_by(2) {
            heap.dealloc(*p);
            *p = core::ptr::null_mut();
        }
        assert!(heap.free_blocks() >= 10_000, "holes that cannot merge");
        heap.passed = 0;
        heap.listed = 0;
        let mut held: Vec<(*mut u8, usize)> = Vec::new();
        for _ in 0..50_000 {
            if held.len() < 200 && dice.roll(2) == 0 {
                let bytes = 1 + dice.roll(SMALL_MAX - HEADER);
                let p = heap.alloc(layout(bytes));
                assert!(!p.is_null());
                held.push((p, bytes));
            } else if let Some((p, bytes)) = held.pop() {
                if dice.roll(2) == 0 {
                    let to = 1 + dice.roll(SMALL_MAX - HEADER);
                    let q = heap.realloc(p, bytes, to);
                    assert!(!q.is_null());
                    held.push((q, to));
                } else {
                    heap.dealloc(p);
                }
            }
        }
        assert_eq!(heap.passed, 0, "no small block is searched for");
        assert!(
            heap.listed <= 4 * 50_000,
            "{} list changes in 50 000 steps",
            heap.listed
        );
        // A large request looks through the large free blocks only: here
        // the one that is the rest of the heap.
        let large = heap.alloc(layout(4 * SMALL_MAX));
        assert!(!large.is_null());
        assert!(heap.passed <= 1, "{} passed over", heap.passed);
        heap.check();
        heap.dealloc(large);
        for (p, _) in held {
            heap.dealloc(p);
        }
        for p in blocks.into_iter().filter(|p| !p.is_null()) {
            heap.dealloc(p);
        }
        assert_eq!(heap.check(), 0);
        assert_eq!(heap.free_blocks(), 1);
    }
    drop(backing);
}

/// SPEC-6.3.1: `math` rounds like `std` does, with casts only, and `snap`
/// lands on physical-pixel boundaries at every scale: a 1 px rule at scale
/// 1.5 becomes two whole device pixels, never one and a half.
#[test]
fn spec_6_3_1_math_rounds_like_std_and_snaps_to_device_pixels() {
    let samples = [
        0.0,
        0.25,
        0.5,
        0.75,
        1.0,
        1.5,
        2.5,
        -0.25,
        -0.5,
        -0.75,
        -1.5,
        -2.5,
        76.5,
        120.3,
        1e7,
        -1e7,
        0.499_999_97,
        16_777_217.0,
        f32::MAX,
        f32::MIN,
    ];
    for v in samples {
        assert_eq!(math::floor(v), v.floor(), "floor {v}");
        assert_eq!(math::ceil(v), v.ceil(), "ceil {v}");
        assert_eq!(math::round(v), v.round(), "round {v}");
    }
    assert!(math::floor(f32::NAN).is_nan() && math::round(f32::NAN).is_nan());
    assert_eq!(math::ceil(f32::INFINITY), f32::INFINITY);

    for scale in [1.0, 1.5, 2.0, 0.75, 3.0] {
        for v in [0.0, 0.3, 76.5, 100.2, 1.0, 999.49] {
            let s = math::snap(v, scale);
            let device = s * scale;
            assert_eq!(device, device.round(), "snap({v}, {scale}) = {s}");
            assert!((s - v).abs() <= 0.5 / scale + 1e-4);
        }
    }
    assert_eq!(math::snap(76.5, 1.0), 77.0);
    assert_eq!(math::snap(76.4, 2.0), 76.5);
    assert_eq!(
        math::snap(1.0, 1.5) * 1.5,
        2.0,
        "a hairline is two device pixels at 1.5"
    );
    assert_eq!(math::snap(1.0, 2.0), 1.0);
    assert_eq!(math::snap(3.3, 0.0), 3.3, "no scale: unchanged");
    assert_eq!(math::snap(3.3, f32::NAN), 3.3);
}

/// SPEC-2.1.5 (m5-examples, SDK-luckor): numbers become text by integer
/// arithmetic alone, so a page that writes a count, a score or a price
/// does not need `core::fmt` (about 4 KB of wasm): `push_int` writes any
/// `i64`, `push_decimal` a fixed-point value with every decimal and the
/// separator the page's language uses. The same text as `format!` gives.
#[test]
fn spec_2_1_5_numbers_as_text_without_fmt() {
    use crate::num::{push_decimal, push_int};
    let int = |v: i64| {
        let mut s = String::new();
        push_int(&mut s, v);
        s
    };
    for v in [
        0,
        1,
        -1,
        9,
        10,
        -10,
        12_345,
        -987_654_321,
        i64::from(i32::MIN),
        i64::MAX,
        i64::MIN,
    ] {
        assert_eq!(int(v), format!("{v}"));
    }
    let mut s = String::from("Poäng: ");
    push_int(&mut s, 40);
    assert_eq!(s, "Poäng: 40", "appended, not replaced");

    let dec = |v: i64, decimals: u32, point: char| {
        let mut s = String::new();
        push_decimal(&mut s, v, decimals, point);
        s
    };
    assert_eq!(dec(1995, 2, ','), "19,95");
    assert_eq!(dec(1500, 2, ','), "15,00", "every decimal is written");
    assert_eq!(dec(5, 2, '.'), "0.05");
    assert_eq!(dec(-5, 2, '.'), "-0.05");
    assert_eq!(dec(0, 3, '.'), "0.000");
    assert_eq!(dec(-1, 1, ','), "-0,1");
    assert_eq!(dec(42, 0, ','), "42", "no decimals: an integer");
    assert_eq!(dec(-42, 0, ','), "-42");
    assert_eq!(dec(i64::MAX, 18, '.'), "9.223372036854775807");
    assert_eq!(dec(i64::MIN, 18, '.'), "-9.223372036854775808");
    assert_eq!(dec(7, 40, '.'), "0.000000000000000007", "at most 18");
    // As `format!` writes a float that has that many decimals exactly.
    for (v, text) in [(125i64, "1.25"), (-30_050, "-300.50"), (99, "0.99")] {
        assert_eq!(dec(v, 2, '.'), text);
        assert_eq!(format!("{:.2}", v as f64 / 100.0), text);
    }
    // A float goes through `math::round`.
    let third = crate::math::round(100.0 / 3.0 * 100.0) as i64;
    assert_eq!(dec(third, 2, ','), "33,33");
}

/// SPEC-5.2.4, SPEC-5.2.5 (m5-examples, SDK-luckor): `Frame::text_centred`
/// measures one line and draws it in the middle of a rectangle, the
/// `text_measure` + `dl_text` every page with a control of its own wrote
/// by hand; it returns the text's size, draws unwrapped, lets a text
/// wider than the rectangle stick out equally on both sides, and passes
/// the host's refusal on.
#[test]
fn spec_5_2_4_text_centred() {
    mock::reset();
    let s = text_style(Font::Sans, 20.0, 400, Color::rgb(0, 0, 0)).unwrap();
    // 20 px text: 12 px a character, 25 px a line.
    let r = Rect::new(100.0, 50.0, 200.0, 45.0);
    let mut f = Frame::begin();
    let size = f.text_centred(r, s, "Hej!").unwrap();
    assert_eq!((size.w, size.h), (48.0, 25.0));
    let wide = f
        .text_centred(Rect::new(0.0, 0.0, 24.0, 25.0), s, "Bredare")
        .unwrap();
    assert_eq!(wide.w, 84.0);
    assert_eq!(
        f.text_centred(r, StyleId(99), "x"),
        Err(VyError::Style),
        "an unknown style is the host's refusal"
    );
    assert_eq!(f.end(), Ok(2));
    mock::with(|h| {
        assert_eq!(
            h.frame_ops(),
            [
                Op::Text {
                    x: 176.0,
                    y: 60.0,
                    max_w: 0.0,
                    style_id: s.0,
                    text: "Hej!".into()
                },
                Op::Text {
                    x: -30.0,
                    y: 0.0,
                    max_w: 0.0,
                    style_id: s.0,
                    text: "Bredare".into()
                }
            ]
        );
    });
}

/// SPEC-L.34.1, SPEC-L.34.2: `Frame::picture` passes the destination, the
/// resource, the source rectangle and the tint through as `dl_picture`'s
/// arguments; the host's refusals come back as errors, in its order, and
/// add nothing to the frame.
#[test]
fn spec_l_34_1_picture_binding() {
    mock::reset();
    mock::with(|h| {
        h.image_sizes.insert(3, (64, 48));
    });
    let r = Rect::new(10.5, 20.0, 32.0, 24.0);
    let whole = Source {
        x: 0,
        y: 0,
        w: 64,
        h: 48,
    };
    let mut f = Frame::begin();
    f.picture(r, ResourceId(3), whole, Color(0xFFFF_FF80))
        .unwrap();
    assert_eq!(
        f.picture(r, ResourceId(3), Source { w: 65, ..whole }, Color(1)),
        Err(VyError::Arg)
    );
    assert_eq!(
        f.picture(r, ResourceId(0), Source { w: 0, ..whole }, Color(1)),
        Err(VyError::Resource)
    );
    assert_eq!(f.end(), Ok(1));
    mock::with(|h| {
        assert_eq!(
            h.frame_ops(),
            [Op::Picture {
                x: 10.5,
                y: 20.0,
                w: 32.0,
                h: 24.0,
                resource_id: 3,
                src: [0, 0, 64, 48],
                tint: 0xFFFF_FF80,
            }]
        );
        assert_eq!(h.refusals, ["dl_picture: E_ARG"]);
        h.refusals.clear();
    });
    // SAFETY: no pointers.
    let raw = |id: i32, src: [i32; 4]| unsafe {
        crate::raw::dl_picture(0.0, 0.0, 1.0, 1.0, id, src[0], src[1], src[2], src[3], -1)
    };
    assert_eq!(raw(3, [0, 0, 1, 1]), err::E_DL_STATE, "outside a frame");
    // SAFETY: no pointers.
    unsafe { crate::raw::dl_begin() };
    assert_eq!(raw(0, [0, 0, 0, 0]), err::E_RESOURCE);
    assert_eq!(raw(0x1_0000, [0, 0, 1, 1]), err::E_RESOURCE);
    assert_eq!(raw(3, [-1, 0, 1, 1]), err::E_ARG);
    assert_eq!(raw(3, [i32::MAX; 4]), err::E_ARG);
}

/// SPEC-D.2.1, SPEC-D.2.2, SPEC-D.3.3: `Frame::sprite` passes the
/// destination, the resource, the source rectangle and the mirroring
/// through as `dl_sprite`'s arguments, with the flags 0 to 3; `Source::cell`
/// is the cell of a grid; the host's refusals come back as errors and add
/// nothing to the frame, in the host's order: no image behind id 0 before
/// the rectangle is looked at, and a rectangle outside the sheet is `Arg`.
#[test]
fn spec_d_2_1_sprite_binding() {
    mock::reset();
    mock::with(|h| {
        h.image_sizes.insert(3, (64, 48));
    });
    assert_eq!(
        Source::cell(3, 2, 16, 16),
        Source {
            x: 48,
            y: 32,
            w: 16,
            h: 16
        }
    );
    // A cell past what a `u16` holds is off every sheet, not wrapped
    // round onto another cell.
    assert_eq!(
        Source::cell(4096, 5000, 16, 16),
        Source {
            x: u16::MAX,
            y: u16::MAX,
            w: 16,
            h: 16
        }
    );
    assert_eq!(Mirror::default(), Mirror::None);
    let r = Rect::new(10.5, 20.0, 32.0, 32.0);
    let mut f = Frame::begin();
    for (k, mirror) in [Mirror::None, Mirror::X, Mirror::Y, Mirror::Both]
        .into_iter()
        .enumerate()
    {
        f.sprite(r, ResourceId(3), Source::cell(k as u16, 2, 16, 16), mirror)
            .unwrap();
    }
    // The whole sheet, and its last pixel.
    let whole = Source {
        x: 0,
        y: 0,
        w: 64,
        h: 48,
    };
    f.sprite(r, ResourceId(3), whole, Mirror::None).unwrap();
    f.sprite(r, ResourceId(3), Source::cell(63, 47, 1, 1), Mirror::None)
        .unwrap();
    // Outside it: one column too many, one row too far down, nothing at all.
    for src in [
        Source { w: 65, ..whole },
        Source { y: 1, ..whole },
        Source::cell(4, 0, 16, 16),
        Source { w: 0, ..whole },
        Source { h: 0, ..whole },
    ] {
        assert_eq!(
            f.sprite(r, ResourceId(3), src, Mirror::None),
            Err(VyError::Arg),
            "{src:?}"
        );
    }
    assert_eq!(
        f.sprite(r, ResourceId(0), Source { w: 65, ..whole }, Mirror::X),
        Err(VyError::Resource)
    );
    assert_eq!(
        f.sprite(
            r,
            ResourceId(9),
            Source::cell(4096, 0, 16, 16),
            Mirror::None
        ),
        Err(VyError::Arg)
    );
    // A sheet the test gave no size is as large as an image can be.
    let far = Source {
        x: 8191,
        y: 8191,
        w: 1,
        h: 1,
    };
    f.sprite(r, ResourceId(9), far, Mirror::Both).unwrap();
    assert_eq!(
        f.sprite(r, ResourceId(9), Source { w: 2, ..far }, Mirror::None),
        Err(VyError::Arg)
    );
    assert_eq!(f.end(), Ok(7));
    mock::with(|h| {
        let ops = h.frame_ops();
        assert_eq!(ops.len(), 7);
        for (k, op) in ops[..4].iter().enumerate() {
            assert_eq!(
                *op,
                Op::Sprite {
                    x: 10.5,
                    y: 20.0,
                    w: 32.0,
                    h: 32.0,
                    resource_id: 3,
                    src: [k as i32 * 16, 32, 16, 16],
                    flags: k as i32,
                }
            );
        }
        assert!(matches!(
            ops[6],
            Op::Sprite {
                resource_id: 9,
                flags: 3,
                ..
            }
        ));
        assert_eq!(
            h.refusals,
            [
                "dl_sprite: E_ARG",
                "dl_sprite: E_ARG",
                "dl_sprite: E_ARG",
                "dl_sprite: E_ARG",
                "dl_sprite: E_ARG",
                "dl_sprite: E_ARG",
                "dl_sprite: E_ARG",
            ]
        );
    });
    // Outside a frame the host refuses, as for every `dl_*` (SPEC-5.3.2).
    mock::with(|h| h.refusals.clear());
    // SAFETY: no pointers.
    let outside = unsafe { crate::raw::dl_sprite(0.0, 0.0, 1.0, 1.0, 3, 0, 0, 1, 1, 4) };
    assert_eq!(outside, err::E_DL_STATE);

    // Past the typed calls, which cannot say these: the host of a page's
    // native tests refuses what the client's host refuses, in the order
    // of SPEC-D.2.2 (granskning 0030:7).
    let raw = |id: i32, src: [i32; 4], flags: i32| {
        // SAFETY: no pointers.
        unsafe {
            crate::raw::dl_sprite(
                0.0, 0.0, 8.0, 8.0, id, src[0], src[1], src[2], src[3], flags,
            )
        }
    };
    let whole = [0, 0, 64, 48];
    let f = Frame::begin();
    assert_eq!(raw(3, whole, 3), err::OK);
    // Flags: only bits 0 and 1.
    for flags in [4, 8, 0x100, 0x1_0003, -1, i32::MIN] {
        assert_eq!(raw(3, whole, flags), err::E_ARG, "flags {flags:#x}");
    }
    // The rectangle, in 64 bits: nothing wraps into range.
    for src in [
        [-1, 0, 1, 1],
        [0, 0, 0, 1],
        [1, 0, i32::MAX, 1],
        [65536, 0, 64, 48],
    ] {
        assert_eq!(raw(3, src, 0), err::E_ARG, "{src:?}");
    }
    // The resource before the rectangle and the flags.
    for id in [0, -1, 65536 + 3, i32::MAX] {
        for (src, flags) in [(whole, 0), ([0, 0, 0, 0], 4), ([-1, 0, 1, 1], 0)] {
            assert_eq!(raw(id, src, flags), err::E_RESOURCE, "id {id} {src:?}");
        }
    }
    mock::with(|h| {
        assert_eq!(h.frame_ops().len(), 1, "the refused calls drew nothing");
        // The call outside a frame, then these.
        assert_eq!(h.refusals.len(), 1 + 6 + 4 + 12);
    });
    // Every sprite counts towards the 65 536 opcodes of a frame, and a
    // full list is said before anything else is looked at (SPEC-6.1.6).
    for _ in 1..vy_abi::limits::MAX_OPS_PER_FRAME {
        assert_eq!(raw(3, whole, 0), err::OK);
    }
    assert_eq!(raw(3, whole, 0), err::E_DL_FULL);
    assert_eq!(raw(0, [0, 0, 0, 0], 4), err::E_DL_FULL);
    drop(f);
}

/// SPEC-D.4.3: the mock counts a list's vertices as the host does: a
/// model of one triangle and 2 000 vertices fits 500 times in a list of a
/// million vertices, and the 501st `MESH` is `E_DL_FULL` (granskning 0037,
/// fynd 4).
#[test]
fn spec_d_4_3_the_mock_counts_a_lists_vertices() {
    use crate::m3::{self, Mesh, Model, Scene};
    crate::mock::reset();
    let mut model = Model::new();
    for i in 0..2_000 {
        model
            .vertex([i as f32, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
            .unwrap();
    }
    model.triangle(0, 1, 2);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    for i in 0..500 {
        f.mesh(id, &Mesh::new(Mesh::IDENTITY))
            .unwrap_or_else(|e| panic!("mesh {i}: {e:?}"));
    }
    assert_eq!(f.mesh(id, &Mesh::new(Mesh::IDENTITY)), Err(VyError::DlFull));
}

/// SPEC-D.5.1, SPEC-D.6.1: the mock holds a page to the two limits the
/// host got before the freeze. The last id an instance is given is
/// 2^31 − 1, so that an id is never a negative number, and after it
/// `m3_model` is `E_QUOTA`; and a scene's `near` is at least 2^-20.
#[test]
fn spec_d_5_1_the_mock_has_the_hosts_last_id_and_least_near() {
    use crate::m3::{self, Mesh, Model, Scene};
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let bytes = model.to_bytes();
    crate::mock::with(|h| h.last_model = i32::MAX - 1);
    let last = m3::upload(&bytes).unwrap();
    assert_eq!(last.get(), vy_abi::m3::LAST_MODEL_ID);
    assert_eq!(i32::try_from(last.get()), Ok(i32::MAX));
    assert_eq!(
        m3::upload(&bytes),
        Err(VyError::Quota),
        "an id past the last"
    );
    // Dropping the last frees no id: an id never comes back.
    m3::drop_model(last).unwrap();
    assert_eq!(m3::upload(&bytes), Err(VyError::Quota));

    let scene = |near: f32| Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let floor = vy_abi::m3::MIN_NEAR;
    assert_eq!(floor, 1.0 / 1_048_576.0);
    for under in [floor * 0.999, floor / 2.0, 1e-38, 0.0, -1.0] {
        let mut f = Frame::begin();
        assert_eq!(f.scene(&scene(under)), Err(VyError::Arg), "near {under}");
        assert!(crate::mock::with(|h| h.frame_ops().is_empty()));
        f.end().unwrap();
    }
    let mut f = Frame::begin();
    f.scene(&scene(floor)).unwrap();
}

/// SPEC-D.4.2, SPEC-D.5.1–D.5.4: the 3D layer through the SDK, as the
/// host would take it: a model uploaded gets id 1, the scene is first and
/// the meshes follow it, and the mock refuses what the host refuses.
#[test]
fn spec_d_5_1_the_3d_layer_through_the_sdk() {
    use crate::m3::{self, Mesh, Model, Scene};
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0], [255, 0, 0])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0], [0, 255, 0])
        .unwrap();
    let c = model
        .vertex([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 1.0], [0, 0, 255])
        .unwrap();
    model.triangle(a, b, c);
    let bytes = model.to_bytes();
    assert_eq!(bytes.len(), 8 + 3 * 36 + 6);
    // n, k, then the second vertex: x = 1.0, its colour, a 0, and the
    // indices 0, 1, 2.
    assert_eq!(&bytes[..8], &[3, 0, 0, 0, 3, 0, 0, 0]);
    assert_eq!(&bytes[44..48], &1.0f32.to_le_bytes());
    assert_eq!(&bytes[76..80], &[0, 255, 0, 0]);
    assert_eq!(&bytes[116..], &[0, 0, 1, 0, 2, 0]);
    let id = m3::upload(&bytes).unwrap();
    assert_eq!(id.get(), 1);
    let mut broken = model.clone();
    broken.indices[2] = 3;
    assert_eq!(m3::upload(&broken.to_bytes()), Err(VyError::Arg));
    // The same bytes again: a model of its own.
    let again = m3::upload(&bytes).unwrap();
    assert_eq!(again.get(), 2);
    assert_eq!(m3::drop_model(again), Ok(()));
    assert_eq!(m3::upload(&bytes[..10]), Err(VyError::Arg));
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let mut f = Frame::begin();
    assert_eq!(
        f.mesh(id, &Mesh::new(Mesh::IDENTITY)),
        Err(VyError::DlState),
        "no scene yet"
    );
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    let mut bad = Mesh::new(Mesh::IDENTITY);
    bad.gloss = 2.0;
    assert_eq!(f.mesh(id, &bad), Err(VyError::Arg));
    // A tint is at most 2 a channel (SPEC-D.5.4), as in the host.
    let mut tinted = Mesh::new(Mesh::IDENTITY);
    tinted.tint = [vy_abi::m3::MAX_COLOUR, 0.0, 1.0];
    f.mesh(id, &tinted).unwrap();
    tinted.tint = [1.0, 2.001, 1.0];
    assert_eq!(f.mesh(id, &tinted), Err(VyError::Arg));
    tinted.tint = [1.0, 1.0, -0.001];
    assert_eq!(f.mesh(id, &tinted), Err(VyError::Arg));
    f.rect(Rect::new(0.0, 0.0, 1.0, 1.0), 0.0, Color(0xFFFF_FFFF))
        .unwrap();
    assert_eq!(
        f.mesh(id, &Mesh::new(Mesh::IDENTITY)),
        Err(VyError::DlState),
        "after a rect"
    );
    assert_eq!(f.scene(&scene), Err(VyError::DlState));
    let ops = crate::mock::with(|h| h.frame_ops().to_vec());
    assert!(matches!(ops[0], crate::mock::Op::Scene(v) if v[12] == 100.0));
    assert!(matches!(ops[1], crate::mock::Op::Mesh { model: 1, .. }));
    m3::drop_model(id).unwrap();
    assert_eq!(m3::drop_model(id), Err(VyError::Arg));
}

/// The mock holds a page's requests open when `net` is granted: a test
/// reads what the page asked, gives the answer, and the page reads it as
/// it would from the host (SPEC-5.2.7).
#[test]
fn spec_5_2_7_the_mock_holds_requests_for_a_test_to_answer() {
    mock::reset();
    assert_eq!(
        api::fetch_begin(api::Method::Post, "https://x/a", b"q"),
        Err(VyError::Denied)
    );
    mock::with(|h| {
        h.refusals.clear();
        h.caps.net = true;
    });
    let first = api::fetch_begin(api::Method::Post, "https://x/a", b"one").unwrap();
    let second = api::fetch_begin(api::Method::Get, "https://x/b", b"").unwrap();
    assert_ne!(first, second);
    mock::with(|h| {
        assert_eq!(h.fetches.len(), 2);
        assert_eq!(h.fetches[0].id, first.0);
        assert_eq!(
            (
                h.fetches[0].method,
                h.fetches[0].url.as_str(),
                &h.fetches[0].body[..]
            ),
            (vy_abi::method::POST, "https://x/a", &b"one"[..])
        );
        assert_eq!(h.fetches[1].method, vy_abi::method::GET);
    });
    // Nothing to read before the answer, and no such request is `Arg`.
    assert_eq!(api::fetch_poll(first), Ok(0));
    let mut buf = [0u8; 4];
    assert_eq!(api::fetch_read(first, &mut buf), Err(VyError::Arg));
    assert_eq!(api::fetch_poll(api::Request(99)), Err(VyError::Arg));
    assert!(!mock::with(|h| h.answer_fetch(99, Vec::new())));

    assert!(mock::with(|h| h.answer_fetch(first.0, b"answer".to_vec())));
    assert_eq!(api::fetch_poll(first), Ok(1));
    assert_eq!(api::fetch_read(first, &mut buf), Ok(4));
    assert_eq!(&buf, b"answ");
    // No buffer is no read: refused as the host refuses it, and the
    // request stays open.
    assert_eq!(api::fetch_read(first, &mut []), Err(VyError::Arg));
    mock::with(|h| {
        assert_eq!(h.refusals, ["fetch_read: E_ARG"]);
        h.refusals.clear();
        assert_eq!(h.fetches.len(), 2);
    });
    assert_eq!(api::fetch_read(first, &mut buf), Ok(2));
    assert_eq!(&buf[..2], b"er");
    // The 0 at the end closes the request.
    assert_eq!(api::fetch_read(first, &mut buf), Ok(0));
    assert_eq!(api::fetch_read(first, &mut buf), Err(VyError::Arg));
    assert_eq!(api::fetch_cancel(second), Ok(()));
    assert_eq!(api::fetch_cancel(second), Err(VyError::Arg));
    mock::with(|h| {
        assert!(h.fetches.is_empty());
        assert!(h.refusals.is_empty(), "{:?}", h.refusals);
    });
    // 64 at once, and then no more (SPEC-9.3.1).
    for _ in 0..limits::MAX_OPEN_FETCHES {
        api::fetch_begin(api::Method::Get, "https://x/", b"").unwrap();
    }
    assert_eq!(
        api::fetch_begin(api::Method::Get, "https://x/", b""),
        Err(VyError::Rate)
    );
    // A page that leaves requests open until there are too many is told
    // so by the mock as by the host: a test that looks at the refusals
    // sees it.
    mock::with(|h| assert_eq!(h.refusals, ["fetch_begin: E_RATE"]));
}

/// SPEC-E.2.1, SPEC-E.2.3: `pointer_lock` passes `on` as 1 or 0 and
/// reports a refusal; `POINTER_LOCK` and `POINTER_DELTA` decode to their
/// events.
#[test]
fn spec_e_2_1_pointer_lock_in_the_sdk() {
    crate::mock::reset();
    assert_eq!(crate::pointer_lock(true), Ok(()));
    assert_eq!(crate::pointer_lock(false), Ok(()));
    crate::mock::with(|m| m.lock_refusal = vy_abi::err::E_GESTURE);
    assert_eq!(crate::pointer_lock(true), Err(VyError::Gesture));
    assert_eq!(crate::mock::with(|m| m.lock_calls.clone()), [1, 0, 1]);
    let none = |_: i32, _: i32| None;
    assert_eq!(
        Event::decode(vy_abi::event::POINTER_LOCK, 0, 1, 0, 0, none),
        Event::PointerLock {
            locked: false,
            why: vy_abi::lock::BY_USER
        }
    );
    assert_eq!(
        Event::decode(vy_abi::event::POINTER_DELTA, -250, 75, 1, 2, none),
        Event::PointerDelta {
            dx: -2.5,
            dy: 0.75,
            buttons: 1,
            modifiers: Modifiers(2)
        }
    );
}

/// SPEC-L.33.1: a `PAD` decodes to a state whose sticks reach exactly 1,
/// and two states tell what was pressed.
#[test]
fn spec_l_33_1_the_gamepad_in_the_sdk() {
    use crate::event::{pad, Pad};
    let b = pad::stick(pad::FULL, -pad::FULL);
    let c = pad::stick(0, 16_384);
    let d = pad::triggers(0, pad::FULL);
    let a = pad::SOUTH | pad::RIGHT;
    let got = Event::decode(vy_abi::event::PAD, a, b, c, d, |_, _| None);
    let Event::Pad(now) = got else {
        panic!("{got:?}")
    };
    assert_eq!(now.left, (1.0, -1.0));
    assert_eq!(now.right.0, 0.0);
    assert!((now.right.1 - 0.5).abs() < 1e-4);
    assert_eq!(now.triggers, (0.0, 1.0));
    assert!(now.down(pad::SOUTH) && now.down(pad::RIGHT | pad::UP) && !now.down(pad::EAST));
    let rest = Pad::default();
    assert!(now.pressed(&rest, pad::SOUTH));
    assert!(!now.pressed(&now, pad::SOUTH), "held, not pressed");
    assert!(!rest.pressed(&now, pad::SOUTH), "let go of");
    assert_eq!(
        Event::decode(vy_abi::event::PAD, 0, 0, 0, 0, |_, _| None),
        Event::Pad(rest)
    );
}

/// SPEC-F.2.2 to SPEC-F.2.4: sound in the SDK. `snd::sample` hands the
/// samples over as the bytes they are and gives the id; `snd::play`
/// brings strengths and pitch into their ranges as thousandths;
/// refusals come back as errors, and the mock holds a page to the quotas
/// and the order of the appendix as a client does.
#[test]
fn spec_f_2_4_sound_in_the_sdk() {
    use crate::snd::{self, SoundId};
    crate::mock::reset();
    let tone: Vec<i16> = (0..100).map(|i| i * 100).collect();
    assert_eq!(snd::sample(&tone, 22_050), Ok(SoundId(1)));
    assert_eq!(snd::sample(&tone, 48_000), Ok(SoundId(2)));
    crate::mock::with(|m| {
        assert_eq!(m.sounds[&1], (200, 22_050));
        assert_eq!(m.sounds[&2], (200, 48_000));
    });
    assert_eq!(snd::sample(&[], 22_050), Err(VyError::Arg));
    assert_eq!(snd::sample(&tone, 7_999), Err(VyError::Arg));
    assert_eq!(snd::sample(&tone, 48_001), Err(VyError::Arg));
    let long = alloc::vec![0i16; vy_abi::snd::MAX_SOUND_BYTES as usize / 2 + 1];
    assert_eq!(snd::sample(&long, 22_050), Err(VyError::Arg));
    // Plays: in range as they are, out of range brought in.
    assert_eq!(snd::play(SoundId(1), 1.0, 0.5, 1.0), Ok(()));
    assert_eq!(snd::play(SoundId(1), 7.0, -1.0, 0.1), Ok(()));
    assert_eq!(snd::play(SoundId(2), 0.25, 0.75, 9.0), Ok(()));
    assert_eq!(snd::play(SoundId(9), 1.0, 1.0, 1.0), Err(VyError::Arg));
    assert_eq!(
        snd::play_thousandths(SoundId(1), 1_001, 0, 1_000),
        Err(VyError::Arg)
    );
    assert_eq!(
        crate::mock::with(|m| m.plays.clone()),
        [
            (1, 1_000, 500, 1_000),
            (1, 1_000, 0, 250),
            (2, 250, 750, 4_000)
        ]
    );
    // Before a press, and past the plays of a frame.
    crate::mock::with(|m| m.play_refusal = vy_abi::err::E_GESTURE);
    assert_eq!(snd::play(SoundId(1), 1.0, 1.0, 1.0), Err(VyError::Gesture));
    crate::mock::with(|m| m.play_refusal = vy_abi::err::OK);
    for _ in 3..vy_abi::snd::MAX_PLAYS_PER_FRAME {
        assert_eq!(snd::play(SoundId(1), 1.0, 1.0, 1.0), Ok(()));
    }
    assert_eq!(snd::play(SoundId(1), 1.0, 1.0, 1.0), Err(VyError::Quota));
    // A drop: the id is gone for good.
    assert_eq!(snd::drop_sound(SoundId(1)), Ok(()));
    assert_eq!(snd::drop_sound(SoundId(1)), Err(VyError::Arg));
    assert_eq!(snd::play(SoundId(1), 1.0, 1.0, 1.0), Err(VyError::Arg));
    assert_eq!(snd::sample(&tone, 8_000), Ok(SoundId(3)));
}

/// SPEC-G.2.2, SPEC-G.2.3: identity in the SDK. `id_sign` hands the
/// challenge over and gives the request's id; the SDK tries nothing
/// itself, so that refusals come back as errors in the order of the
/// sentence, also for a challenge of no bytes or of more than 1 024
/// (review 0068:11). `ID_SIGNED` decodes to the
/// assertion as the bytes the host wrote, or to why there is none.
#[test]
fn spec_g_2_2_identity_in_the_sdk() {
    crate::mock::reset();
    let challenge = b"question-from-the-server";
    assert_eq!(crate::id::sign(challenge), Err(VyError::Denied));
    crate::mock::with(|m| m.caps.identity = true);
    assert_eq!(crate::id::sign(b""), Err(VyError::Arg));
    assert_eq!(crate::id::sign(&[7; 1025]), Err(VyError::Arg));
    crate::mock::with(|m| {
        assert_eq!(
            m.refusals,
            ["id_sign: E_DENIED", "id_sign: E_ARG", "id_sign: E_ARG"],
            "the client refuses, not the SDK"
        );
        m.id_refusal = vy_abi::err::E_GESTURE;
    });
    assert_eq!(crate::id::sign(challenge), Err(VyError::Gesture));
    crate::mock::with(|m| m.id_refusal = 0);
    assert_eq!(crate::id::sign(&[7; 1024]), Ok(1));
    assert_eq!(crate::id::sign(challenge), Err(VyError::Rate), "one waits");
    crate::mock::with(|m| m.id_waiting = false);
    assert_eq!(crate::id::sign(challenge), Ok(2));
    crate::mock::with(|m| {
        assert_eq!(m.id_challenges, [[7; 1024].to_vec(), challenge.to_vec()]);
    });

    // The answer: the assertion is bytes, not text.
    let assertion = [b'V', b'Y', b'A', b'1', 0xFF, 0x00, 0xFE];
    let (ptr, len) = arena::write(&assertion).unwrap();
    let dispatch = arena::Dispatch::new();
    let resolve = |p, l| dispatch.bytes(p, l);
    let kind = vy_abi::event::ID_SIGNED;
    assert_eq!(
        Event::decode(kind, 2, 0, ptr, len, resolve),
        Event::IdSigned {
            request: 2,
            assertion: Ok(&assertion)
        }
    );
    for (code, why) in [
        (vy_abi::err::E_DENIED, VyError::Denied),
        (vy_abi::err::E_NET, VyError::Net),
        (vy_abi::err::E_OOM, VyError::Oom),
    ] {
        assert_eq!(
            Event::decode(kind, 3, code, 0, 0, resolve),
            Event::IdSigned {
                request: 3,
                assertion: Err(why)
            }
        );
    }
    // An answer that says it has an assertion and has none is not one.
    assert!(matches!(
        Event::decode(kind, 4, 0, ptr, len + 1_000_000, resolve),
        Event::Unknown { .. }
    ));
    assert!(matches!(
        Event::decode(kind, 4, 0, 0, 0, resolve),
        Event::Unknown { .. }
    ));
    assert_eq!(Capability::Identity.name(), "identity");
    assert_eq!(Capability::from_id(7), Some(Capability::Identity));
}

/// SPEC-G.2.4: what a page can read in an assertion of the form `VYA1`,
/// put together here as the sentence says it: the account's name and
/// number, its service, the level and until when. No signature is
/// looked at, and bytes of any other form say nothing.
#[test]
fn spec_g_2_4_what_an_assertion_says() {
    let mut cert = b"VYC1".to_vec();
    cert.push(1);
    cert.extend([9u8; 16]);
    cert.extend([4u8; 32]);
    cert.extend(1_800_000_000u64.to_le_bytes());
    cert.extend(1_800_086_400u64.to_le_bytes());
    cert.push(3);
    cert.extend(b"ada");
    cert.push(10);
    cert.extend(b"id.example");
    cert.extend([0xAA; 64]);
    let mut assertion = b"VYA1".to_vec();
    assertion.extend((cert.len() as u16).to_le_bytes());
    assertion.extend(&cert);
    assertion.extend([0xBB; 64]);
    assert_eq!(
        crate::id::said(&assertion),
        Some(crate::id::Said {
            name: "ada",
            account: [9; 16],
            service: "id.example",
            level: 1,
            expires: 1_800_086_400,
        })
    );
    // Cut anywhere, or with a byte after, or of another form: nothing.
    for len in 0..assertion.len() {
        assert_eq!(crate::id::said(&assertion[..len]), None, "{len} bytes");
    }
    let mut longer = assertion.clone();
    longer.push(0);
    assert_eq!(crate::id::said(&longer), None);
    let mut other = assertion.clone();
    other[3] = b'2';
    assert_eq!(crate::id::said(&other), None, "VYA2 is another form");
    let mut not_text = assertion.clone();
    not_text[4 + 2 + 4 + 1 + 16 + 32 + 16 + 1] = 0xFF;
    assert_eq!(crate::id::said(&not_text), None, "a name that is not text");
}

// ---- granskning 0068 (docs/reviews/0068-vy-id-2.md) ----
//
// A test that is ignored is red on the branch and names its finding; it
// asks for the right behaviour, and turns green when the finding is
// fixed. The others hold.

/// An assertion of the form `VYA1` (SPEC-G.2.4) whose certificate names
/// `name` at `service`, with signatures that are no signatures.
fn review_0068_assertion(name: &[u8], service: &[u8]) -> Vec<u8> {
    let mut cert = b"VYC1".to_vec();
    cert.push(1);
    cert.extend([9u8; 16]);
    cert.extend([4u8; 32]);
    cert.extend(1_800_000_000u64.to_le_bytes());
    cert.extend(1_800_086_400u64.to_le_bytes());
    cert.push(name.len() as u8);
    cert.extend(name);
    cert.push(service.len() as u8);
    cert.extend(service);
    cert.extend([0xAA; 64]);
    let mut assertion = b"VYA1".to_vec();
    assertion.extend((cert.len() as u16).to_le_bytes());
    assertion.extend(&cert);
    assertion.extend([0xBB; 64]);
    assertion
}

/// Finding 7. `id::said` is for showing a name. A page's server reads
/// the same bytes with `vy_id::Cert::parse`, which takes a name only
/// when an account can have it (`vy_id::name_ok`: 3 to 20 of `a`–`z`,
/// `0`–`9` and `_`, the first a letter). `said` takes any text of up to
/// 255 bytes: nothing, a line break, capitals that look like another
/// name, a character that turns the reading direction. What no server
/// would take as an assertion, a page should not be handed as a name to
/// put on the screen.
#[test]
fn review_0068_said_reads_no_name_an_account_cannot_have() {
    let read = |name: &str| {
        let bytes = review_0068_assertion(name.as_bytes(), b"id.example");
        crate::id::said(&bytes).map(|s| String::from(s.name))
    };
    assert_eq!(read("ada").as_deref(), Some("ada"));
    assert_eq!(
        read("ada_lovelace_1815").as_deref(),
        Some("ada_lovelace_1815")
    );
    let long = "a".repeat(21);
    for name in [
        "",
        "ab",
        "Ada",
        "1ada",
        "ada lovelace",
        "ada\nKonto: 0000 0000",
        "ada\u{202e}",
        "\u{430}da",
        long.as_str(),
    ] {
        assert_eq!(read(name), None, "{name:?} is no account's name");
    }
}

/// Finding 11. SPEC-G.2.2 gives the order: `E_DENIED` first. `id::sign`
/// tries the length itself before the host is asked, so a page without
/// the capability is told `Arg` where the host would say `Denied`
/// (`VyError`: "the SDK raises the same variant the host would log").
#[test]
fn review_0068_sign_refuses_in_the_order_of_the_sentence() {
    crate::mock::reset();
    assert_eq!(crate::id::sign(b"question"), Err(VyError::Denied));
    assert_eq!(crate::id::sign(b""), Err(VyError::Denied));
    assert_eq!(crate::id::sign(&[7; 1025]), Err(VyError::Denied));
}

/// Holds. `id::said` takes any bytes: it never reads outside them and
/// never panics, whatever the lengths inside say, and what it gives is
/// the text that was there. Every length byte and length field of an
/// assertion set to every value, a quarter of a million assertions with
/// bytes changed at random, and the longest name and service a
/// certificate has room for.
#[test]
fn review_0068_said_takes_any_bytes() {
    let whole = review_0068_assertion(b"ada", b"id.example");
    let at_len = 4;
    let at_name = 4 + 2 + 4 + 1 + 16 + 32 + 8 + 8;
    let at_service = at_name + 1 + 3;
    for at in [at_len, at_len + 1, at_name, at_service] {
        for value in 0..=255u8 {
            let mut bytes = whole.clone();
            bytes[at] = value;
            let said = crate::id::said(&bytes);
            assert_eq!(said.is_some(), value == whole[at], "byte {at} = {value}");
        }
    }
    // A generator of the same bytes each run (xorshift64).
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut read = 0;
    for _ in 0..250_000 {
        let mut bytes = whole.clone();
        for _ in 0..1 + next() % 4 {
            let at = (next() % bytes.len() as u64) as usize;
            bytes[at] = next() as u8;
        }
        let keep = (next() % (bytes.len() as u64 + 1)) as usize;
        if next() % 4 == 0 {
            bytes.truncate(keep);
        }
        if let Some(said) = crate::id::said(&bytes) {
            read += 1;
            // A name an account can have (finding 7), and a host.
            assert!((3..=20).contains(&said.name.len()) && said.service.len() <= 255);
        }
    }
    assert!(read > 0, "some of them still had the form");
    let (name, service) = ([b'a'; 20], [b'b'; 255]);
    let longest = review_0068_assertion(&name, &service);
    let said = crate::id::said(&longest).expect("the form holds");
    assert_eq!((said.name.len(), said.service.len()), (20, 255));
    assert_eq!(crate::id::said(&longest[..longest.len() - 1]), None);
}

/// Holds. `Event::decode` takes bytes where it took text (the assertion
/// of `ID_SIGNED` is not text). Text is still text: what is not UTF-8 is
/// no `TextInput` and no `ImeCompose`, an empty text is one, and an
/// `ID_SIGNED` with a code never looks at the pointer it came with.
#[test]
fn review_0068_text_events_are_still_text() {
    let dispatch = arena::Dispatch::new();
    let resolve = |p, l| dispatch.bytes(p, l);
    let (ptr, len) = arena::write("smörgås".as_bytes()).unwrap();
    assert_eq!(
        Event::decode(kind::TEXT_INPUT, ptr, len, 0, 0, resolve),
        Event::TextInput { text: "smörgås" }
    );
    assert_eq!(
        Event::decode(kind::IME_COMPOSE, ptr, len, 3, 0, resolve),
        Event::ImeCompose {
            text: "smörgås",
            caret: 3
        }
    );
    // Cut in the middle of `ö`: not text.
    for k in [kind::TEXT_INPUT, kind::IME_COMPOSE] {
        assert!(matches!(
            Event::decode(k, ptr, 3, 0, 0, resolve),
            Event::Unknown { .. }
        ));
    }
    assert_eq!(
        Event::decode(kind::IME_COMPOSE, ptr, 0, 0, 0, resolve),
        Event::ImeCompose { text: "", caret: 0 }
    );
    // The same bytes as an assertion are bytes.
    assert_eq!(
        Event::decode(vy_abi::event::ID_SIGNED, 9, 0, ptr, 3, resolve),
        Event::IdSigned {
            request: 9,
            assertion: Ok(&"smörgås".as_bytes()[..3])
        }
    );
    // With a code the pointer is not read, wherever it points.
    assert_eq!(
        Event::decode(vy_abi::event::ID_SIGNED, 9, -1, i32::MAX, i32::MAX, resolve),
        Event::IdSigned {
            request: 9,
            assertion: Err(VyError::Denied)
        }
    );
}

/// SPEC-H.2.1 to SPEC-H.2.5: the SDK writes a look, lights and glass as
/// the host reads them, and the mock holds a page to their order: after
/// the scene and the meshes, one look, at most sixteen lights, then glass;
/// a mesh after any of them is `DlState`, and a value out of range `Arg`.
#[test]
fn spec_h_2_1_the_sdk_lays_look_light_and_glass_in_order() {
    use crate::m3::{self, Glass, Light, Look, Mesh, Model, Scene};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let look = Look {
        exposure: 1.0,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.5,
    };
    let light = Light {
        at: [1.0, 2.0, 3.0],
        color: [8.0, 4.0, 1.0],
        reach: 6.0,
    };
    let mut fire = Glass::new(Mesh::IDENTITY, 0.8);
    fire.additive = true;
    fire.tint = [6.0, 3.0, 1.0];
    let mut f = Frame::begin();
    assert_eq!(f.look(&look), Err(VyError::DlState), "no scene");
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    f.look(&look).unwrap();
    assert_eq!(f.look(&look), Err(VyError::DlState), "a second look");
    for _ in 0..16 {
        f.light(&light).unwrap();
    }
    assert_eq!(f.light(&light), Err(VyError::DlFull), "a 17th light");
    let mut bad = fire;
    bad.opacity = 1.5;
    assert_eq!(f.glass(id, &bad), Err(VyError::Arg));
    f.glass(id, &fire).unwrap();
    assert_eq!(
        f.light(&light),
        Err(VyError::DlState),
        "a light after glass"
    );
    assert_eq!(
        f.mesh(id, &Mesh::new(Mesh::IDENTITY)),
        Err(VyError::DlState),
        "a mesh after glass"
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops.iter().position(|o| matches!(o, Op::Look(_))).unwrap();
    assert_eq!(ops[at], Op::Look([1.0, 0.4, 1.0, 0.5]));
    assert_eq!(ops[at + 1], Op::Light([1.0, 2.0, 3.0, 8.0, 4.0, 1.0, 6.0]));
    let Op::Glass { model, args } = &ops[at + 17] else {
        panic!("{:?}", ops[at + 17]);
    };
    assert_eq!(model.clone(), id.get() as i32);
    assert_eq!(&args[52..56], &6.0f32.to_le_bytes(), "the tint");
    assert_eq!(&args[68..72], &0.8f32.to_le_bytes(), "the opacity");
    assert_eq!(
        i32::from_le_bytes(args[72..76].try_into().unwrap()),
        vy_abi::m3::UNLIT | vy_abi::m3::ADDITIVE
    );
}

/// SPEC-I.2.1 to SPEC-I.2.5: the SDK writes a shade, a grade and reliefs
/// as the host reads them, and the mock holds a page to their order: they
/// need a look, come after its lights and before the glass, one shade, one
/// grade and one relief an image; a value out of range is `Arg`.
#[test]
fn spec_i_2_1_the_sdk_lays_shade_grade_and_relief_in_order() {
    use crate::m3::{self, Glass, Grade, Light, Look, Mesh, Model, Relief, Scene, Shade};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let look = Look {
        exposure: 1.0,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.5,
    };
    let light = Light {
        at: [1.0, 2.0, 3.0],
        color: [8.0, 4.0, 1.0],
        reach: 6.0,
    };
    let shade = Shade {
        ao_radius: 0.75,
        ao_strength: 0.6,
        soft: 2,
        sharp: 8,
        shafts: 0.5,
    };
    let grade = Grade {
        saturation: 1.1,
        contrast: 1.05,
        warmth: 0.2,
        vignette: 0.25,
        sharpen: 0.5,
    };
    let relief = |image: u16| Relief {
        image: ResourceId(image),
        depth: 0.02,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.shade(&shade), Err(VyError::DlState), "no look");
    assert_eq!(f.relief(&relief(1)), Err(VyError::DlState), "no look");
    f.look(&look).unwrap();
    f.light(&light).unwrap();
    let mut bad = shade;
    bad.sharp = 0;
    assert_eq!(f.shade(&bad), Err(VyError::Arg));
    f.shade(&shade).unwrap();
    assert_eq!(f.shade(&shade), Err(VyError::DlState), "a second shade");
    assert_eq!(f.light(&light), Err(VyError::DlState), "a light after");
    let mut bad = grade;
    bad.contrast = 3.0;
    assert_eq!(f.grade(&bad), Err(VyError::Arg));
    f.grade(&grade).unwrap();
    f.relief(&relief(1)).unwrap();
    assert_eq!(f.relief(&relief(1)), Err(VyError::Arg), "twice an image");
    assert_eq!(f.relief(&relief(0)), Err(VyError::Arg), "image 0");
    f.relief(&relief(2)).unwrap();
    assert_eq!(f.grade(&grade), Err(VyError::DlState), "a grade after");
    f.glass(id, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    assert_eq!(f.relief(&relief(3)), Err(VyError::DlState), "after glass");
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops.iter().position(|o| matches!(o, Op::Shade(_))).unwrap();
    let Op::Shade(args) = &ops[at] else {
        unreachable!()
    };
    assert_eq!(&args[0..4], &0.75f32.to_le_bytes());
    assert_eq!(i32::from_le_bytes(args[8..12].try_into().unwrap()), 2);
    assert_eq!(i32::from_le_bytes(args[12..16].try_into().unwrap()), 8);
    assert_eq!(ops[at + 1], Op::Grade([1.1, 1.05, 0.2, 0.25, 0.5]));
    assert_eq!(
        ops[at + 2],
        Op::Relief {
            image: 1,
            depth: 0.02
        }
    );
    assert!(matches!(ops[at + 3], Op::Relief { image: 2, .. }));
    assert!(matches!(ops[at + 4], Op::Glass { .. }));
}

/// SPEC-J.2.2 to SPEC-J.2.5: the page's side of Brev. `msg::publish`,
/// `prove`, `seal_to`, `seal_in` and `open` hand the client the bytes of
/// the appendix (an action and a challenge; a recipient, the letter's art
/// and a text with its length; an envelope as it is), refused by the
/// client, not the SDK;
/// the answer comes as `Event::MsgDone`, and `msg::sealed` and
/// `msg::opened` read it. `messaging` is capability 8.
#[test]
fn spec_j_2_5_msg_requests_and_answers() {
    use crate::msg;
    crate::mock::reset();
    assert_eq!(msg::publish(b"challenge"), Err(VyError::Denied));
    crate::mock::with(|m| m.caps.messaging = true);
    assert_eq!(msg::publish(b"challenge"), Ok(1));
    assert_eq!(msg::prove(b"challenge"), Ok(2));
    assert_eq!(msg::publish(b""), Err(VyError::Arg), "no challenge");
    assert_eq!(msg::seal_to(b"bundle", msg::ART_TEXT, "hej"), Ok(3));
    assert_eq!(msg::seal_in(&[7; 16], msg::ART_DATA, "svar"), Ok(4));
    assert_eq!(msg::open(b"envelope"), Ok(5));
    assert_eq!(msg::open(b""), Err(VyError::Arg));
    crate::mock::with(|m| m.msg_refusal = vy_abi::err::E_GESTURE);
    assert_eq!(msg::publish(b"challenge"), Err(VyError::Gesture));
    let got = crate::mock::with(|m| {
        assert_eq!(
            m.refusals,
            [
                "msg_device: E_DENIED",
                "msg_device: E_ARG",
                "msg_open: E_ARG",
                "msg_device: E_GESTURE"
            ],
            "the client refuses, not the SDK"
        );
        m.msg_requests.clone()
    });
    assert_eq!(got[0], ("msg_device", b"\x01challenge".to_vec()));
    assert_eq!(got[1], ("msg_device", b"\x02challenge".to_vec()));
    assert_eq!(
        got[2],
        (
            "msg_seal",
            b"\x01\x06\x00bundle\x00\x03\x00\x00\x00hej".to_vec()
        )
    );
    let mut in_session = alloc::vec![2u8];
    in_session.extend_from_slice(&[7; 16]);
    in_session.extend_from_slice(b"\x01\x04\x00\x00\x00svar");
    assert_eq!(got[3], ("msg_seal", in_session));
    assert_eq!(got[4], ("msg_open", b"envelope".to_vec()));

    // The answers, as the client gives them.
    let mut seal = alloc::vec![1u8; 16];
    seal.extend_from_slice(&[2; 16]);
    seal.extend_from_slice(b"envelope");
    let s = msg::sealed(&seal).unwrap();
    assert_eq!(
        (s.session, s.device, s.envelope),
        ([1; 16], [2; 16], &b"envelope"[..])
    );
    assert_eq!(msg::sealed(&seal[..32]), None);
    let mut open = alloc::vec![3u8; 16];
    open.push(vy_abi::msg::NEW);
    open.push(15);
    open.extend_from_slice(b"id.exempel.test");
    open.extend_from_slice(&[4; 16]);
    open.push(3);
    open.extend_from_slice(b"ada");
    open.extend_from_slice(&[5; 16]);
    open.push(msg::ART_DATA);
    open.extend_from_slice(&3u32.to_le_bytes());
    open.extend_from_slice(b"hej");
    let o = msg::opened(&open).unwrap();
    assert_eq!(
        (o.session, o.status, o.service, o.account),
        ([3; 16], 1, "id.exempel.test", [4; 16])
    );
    assert_eq!(
        (o.name, o.device, o.art, o.text),
        ("ada", [5; 16], msg::ART_DATA, "hej")
    );
    assert_eq!(msg::opened(&open[..open.len() - 1]), None);
    let mut more = open.clone();
    more.push(0);
    assert_eq!(msg::opened(&more), None);

    let (ptr, len) = arena::write(&seal).unwrap();
    let dispatch = arena::Dispatch::new();
    let resolve = |p, l| dispatch.bytes(p, l);
    let kind = vy_abi::event::MSG_DONE;
    assert_eq!(
        Event::decode(kind, 9, 0, ptr, len, resolve),
        Event::MsgDone {
            request: 9,
            answer: Ok(&seal[..])
        }
    );
    for (code, why) in [
        (vy_abi::err::E_DENIED, VyError::Denied),
        (vy_abi::err::E_NET, VyError::Net),
        (vy_abi::err::E_OOM, VyError::Oom),
    ] {
        assert_eq!(
            Event::decode(kind, 9, code, 0, 0, resolve),
            Event::MsgDone {
                request: 9,
                answer: Err(why)
            }
        );
    }
    assert_eq!(Capability::from_id(8), Some(Capability::Messaging));
}

/// SPEC-K.2.3 to SPEC-K.2.12: the page's side of sealed text. The ten
/// imports are handed what the appendix says and refused by the client,
/// not the SDK; `sealed::held`, `talked` and `sent` read the answers, and
/// `MSG_SIZE`, `MSG_SENT` and `MSG_SHOW` decode to their events.
#[test]
fn spec_k_2_sealed_requests_and_answers() {
    use crate::sealed::{self, Content};
    crate::mock::reset();
    assert_eq!(sealed::hold(b"envelope"), Ok(1));
    assert_eq!(sealed::measure(1, 300.0, 2), Ok(2));
    assert_eq!(
        sealed::letter(1, 4.0, 8.0, 300.0, 2, Color(0x2220_1CFF), true),
        Ok(())
    );
    assert_eq!(sealed::describe(NodeId(7), 1), Ok(()));
    assert_eq!(sealed::talk_in(&[3; 16]), Ok(3));
    assert_eq!(sealed::forward(1, 5), Ok(4));
    assert_eq!(sealed::copy(1), Ok(()));
    assert_eq!(sealed::drop_handle(1), Ok(()));
    crate::mock::with(|m| m.sealed_refusal = vy_abi::err::E_DENIED);
    assert_eq!(sealed::hold(b"envelope"), Err(VyError::Denied));
    let calls = crate::mock::with(|m| m.sealed_calls.clone());
    let names: alloc::vec::Vec<_> = calls.iter().map(|c| c.0).collect();
    assert_eq!(
        names,
        [
            "msg_hold",
            "msg_measure",
            "dl_letter",
            "sem_letter",
            "msg_talk",
            "msg_forward",
            "msg_copy",
            "msg_drop"
        ]
    );
    assert_eq!(calls[0].2, b"envelope");
    assert_eq!(calls[2].1[6], f64::from(vy_abi::sealed::FLAG_SELECT));
    let mut session = alloc::vec![vy_abi::msg::TO_SESSION];
    session.extend_from_slice(&[3; 16]);
    assert_eq!(calls[4].2, session);

    // A letter of text: its handle and nothing of the text.
    let mut answer = alloc::vec![9u8; 16];
    answer.push(vy_abi::msg::NEW);
    answer.extend_from_slice(b"\x0fbrev.exempel.se");
    answer.extend_from_slice(&[4; 16]);
    answer.extend_from_slice(b"\x03ada");
    answer.extend_from_slice(&[5; 16]);
    let mut text = answer.clone();
    text.push(vy_abi::msg::ART_TEXT);
    text.extend_from_slice(&7i32.to_le_bytes());
    let got = sealed::held(&text).unwrap();
    assert_eq!(
        (got.status, got.service, got.name, got.content),
        (
            vy_abi::msg::NEW,
            "brev.exempel.se",
            "ada",
            Content::Letter(7)
        )
    );
    let mut data = answer.clone();
    data.push(vy_abi::msg::ART_DATA);
    data.extend_from_slice(&2u32.to_le_bytes());
    data.extend_from_slice(b"{}");
    assert_eq!(sealed::held(&data).unwrap().content, Content::Data(b"{}"));
    assert_eq!(sealed::held(&data[..data.len() - 1]), None);
    text.push(0);
    assert_eq!(sealed::held(&text), None, "nothing after a handle");

    let mut talk = 3i32.to_le_bytes().to_vec();
    talk.extend_from_slice(&[6; 16]);
    assert_eq!(sealed::talked(&talk), Some((3, [6; 16])));
    let mut sent = alloc::vec![1u8; 16];
    sent.extend_from_slice(&8i32.to_le_bytes());
    sent.extend_from_slice(&[6; 16]);
    sent.extend_from_slice(&3u16.to_le_bytes());
    sent.extend_from_slice(b"env");
    let s = sealed::sent(&sent).unwrap();
    assert_eq!((s.letter, s.device, s.envelope), (8, [6; 16], &b"env"[..]));
    assert_eq!(sealed::sent(&sent[..sent.len() - 1]), None);

    let none = |_, _| None;
    assert_eq!(
        Event::decode(vy_abi::event::MSG_SIZE, 2, 0, 4_250, 256, none),
        Event::MsgSize {
            request: 2,
            height: Ok(42.5),
            width: 256
        }
    );
    assert_eq!(
        Event::decode(vy_abi::event::MSG_SIZE, 2, vy_abi::err::E_QUOTA, 0, 0, none),
        Event::MsgSize {
            request: 2,
            height: Err(VyError::Quota),
            width: 0
        }
    );
    assert_eq!(
        Event::decode(vy_abi::event::MSG_SHOW, 7, 1_200, 0, 0, none),
        Event::MsgShow { letter: 7, y: 12.0 }
    );
    assert_eq!(
        Event::decode(vy_abi::event::MSG_SENT, 3, vy_abi::err::E_NET, 0, 0, none),
        Event::MsgSent {
            talk: 3,
            answer: Err(VyError::Net)
        }
    );
}

/// SPEC-L.2.1 to SPEC-L.2.4: the SDK uploads a model with a skin as the
/// host reads it, from a model's bytes and eight a vertex, and lays a bend
/// with its joints after the meshes, the look and the lights and before
/// the glass; the mock refuses one of other joints, and a mesh after it.
#[test]
fn spec_l_2_2_the_sdk_uploads_a_skin_and_lays_a_bend() {
    use crate::m3::{self, Glass, Look, Mesh, Model, Scene};
    crate::mock::reset();
    let mut model = Model::new();
    for p in [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]] {
        model
            .vertex(p, [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
            .unwrap();
    }
    model.triangle(0, 1, 2);
    let plain = model.to_bytes();
    let skin = [
        0u8, 0, 0, 0, 255, 0, 0, 0, 1, 0, 0, 0, 255, 0, 0, 0, 0, 1, 0, 0, 128, 127, 0, 0,
    ];
    let bytes = m3::skin_bytes(&plain, &skin, 2).unwrap();
    assert_eq!(bytes.len(), 12 + 3 * 44 + 6);
    assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
    assert_eq!(&bytes[12 + 36..12 + 44], &skin[..8]);
    assert!(m3::skin_bytes(&plain, &skin[..16], 2).is_none());
    let rigid = m3::upload(&plain).unwrap();
    let id = m3::upload_skin(&bytes).unwrap();
    assert_eq!(id.get(), rigid.get() + 1, "ids from the same count");
    // A joint past the model's two, weights that do not sum to 255.
    let mut bad = bytes.clone();
    bad[12 + 44 + 36] = 2;
    assert_eq!(m3::upload_skin(&bad), Err(VyError::Arg));
    bad[12 + 44 + 36] = 1;
    bad[12 + 44 + 40] = 254;
    assert_eq!(m3::upload_skin(&bad), Err(VyError::Arg));
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let joints = [
        Mesh::IDENTITY,
        [1.0, 0.0, 0.0, 0.5, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    ];
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(rigid, &Mesh::new(Mesh::IDENTITY)).unwrap();
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.4,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    assert_eq!(
        f.bend(id, &Mesh::new(Mesh::IDENTITY), &joints[..1]),
        Err(VyError::Arg)
    );
    assert_eq!(
        f.bend(id, &Mesh::new(Mesh::IDENTITY), &[]),
        Err(VyError::Arg)
    );
    assert_eq!(
        f.bend(rigid, &Mesh::new(Mesh::IDENTITY), &joints),
        Err(VyError::Arg),
        "no skin"
    );
    f.bend(id, &Mesh::new(Mesh::IDENTITY), &joints).unwrap();
    assert_eq!(
        f.mesh(rigid, &Mesh::new(Mesh::IDENTITY)),
        Err(VyError::DlState)
    );
    f.bend(id, &Mesh::new(Mesh::IDENTITY), &joints).unwrap();
    f.glass(rigid, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    assert_eq!(
        f.bend(id, &Mesh::new(Mesh::IDENTITY), &joints),
        Err(VyError::DlState)
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let bends: Vec<_> = ops
        .iter()
        .filter_map(|o| match o {
            Op::Bend { model, args } => Some((*model, args.len())),
            _ => None,
        })
        .collect();
    assert_eq!(bends, [(id.get() as i32, 72 + 2 * 48); 2]);
    let Some(Op::Bend { args, .. }) = ops.iter().find(|o| matches!(o, Op::Bend { .. })) else {
        unreachable!()
    };
    assert_eq!(
        &args[72 + 48 + 12..72 + 48 + 16],
        &0.5f32.to_le_bytes(),
        "joint 1's x"
    );
}

/// SPEC-L.4.1 to SPEC-L.4.4: the SDK lays sparks and a trail with the
/// bytes the host reads, among the glass and in any order with it; the
/// mock refuses a count out of range, a cell outside the grid and a mesh
/// after them.
#[test]
fn spec_l_4_1_the_sdk_lays_sparks_and_a_trail() {
    use crate::m3::{self, Glass, Mesh, Model, Scene, Spark, Sparks, Trail, TrailPoint};
    crate::mock::reset();
    let mut model = Model::new();
    for p in [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]] {
        model
            .vertex(p, [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
            .unwrap();
    }
    model.triangle(0, 1, 2);
    let rigid = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.6,
        shadow_centre: [0.0; 3],
        shadow_radius: 20.0,
        shadow_reach: 80.0,
        clear: [0.8; 3],
    };
    let spark = |i: u8| Spark {
        at: [f32::from(i) * 0.1, 0.0, 5.0],
        size: 0.1,
        rgba: [255, 160, 60, 200],
        cell: i % 4,
        turn: 1000 * u16::from(i),
    };
    let look = Sparks {
        cells: 2,
        ..Sparks::glowing([3.0, 1.2, 0.3])
    };
    let points: Vec<TrailPoint> = (0..5)
        .map(|i| TrailPoint {
            at: [i as f32 * 0.2, 1.0, 5.0],
            width: 0.1,
            rgba: [200, 220, 255, 255 - 50 * i as u8],
        })
        .collect();
    let band = Trail {
        image: None,
        tint: [1.3, 1.7, 2.4],
        additive: true,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(rigid, &Mesh::new(Mesh::IDENTITY)).unwrap();
    let three: Vec<Spark> = (0..3).map(spark).collect();
    f.sparks(&look, &three).unwrap();
    f.glass(rigid, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    f.trail(&band, &points).unwrap();
    f.sparks(&look, &three[..1]).unwrap();
    assert_eq!(f.sparks(&look, &[]), Err(VyError::Arg));
    assert_eq!(f.trail(&band, &points[..1]), Err(VyError::Arg));
    let mut off = three.clone();
    off[1].cell = 4;
    assert_eq!(f.sparks(&look, &off), Err(VyError::Arg), "cell 4 of 2 x 2");
    let too_bright = Sparks {
        tint: [65.0, 1.0, 1.0],
        ..look
    };
    assert_eq!(f.sparks(&too_bright, &three), Err(VyError::Arg));
    assert_eq!(
        f.mesh(rigid, &Mesh::new(Mesh::IDENTITY)),
        Err(VyError::DlState)
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let laid: Vec<_> = ops
        .iter()
        .filter_map(|o| match o {
            Op::Sparks { args } => Some(("sparks", args.len())),
            Op::Trail { args } => Some(("trail", args.len())),
            Op::Glass { .. } => Some(("glass", 76)),
            _ => None,
        })
        .collect();
    assert_eq!(
        laid,
        [
            ("sparks", 24 + 3 * 24),
            ("glass", 76),
            ("trail", 20 + 5 * 20),
            ("sparks", 24 + 24)
        ]
    );
    let Some(Op::Sparks { args }) = ops.iter().find(|o| matches!(o, Op::Sparks { .. })) else {
        unreachable!()
    };
    // The header: image 0, the tint, two cells, ADDITIVE.
    assert_eq!(&args[0..4], &0i32.to_le_bytes());
    assert_eq!(&args[4..8], &3.0f32.to_le_bytes());
    assert_eq!(&args[16..24], &[2, 0, 0, 0, 2, 0, 0, 0]);
    // Spark 2: x 0.2, its bytes, cell 2 and the zero, turn 2000.
    let at = 24 + 2 * 24;
    assert_eq!(&args[at..at + 4], &0.2f32.to_le_bytes());
    assert_eq!(&args[at + 16..at + 22], &[255, 160, 60, 200, 2, 0]);
    assert_eq!(&args[at + 22..at + 24], &2000u16.to_le_bytes());
}

/// SPEC-L.6.1, SPEC-L.6.2: the SDK writes a toon as the host reads it,
/// `bands` as an `i32` and eleven numbers, and the mock holds a page to
/// its place: it needs a look, comes after the reliefs and before the
/// glass, one a frame; a value out of range is `Arg`.
#[test]
fn spec_l_6_1_the_sdk_lays_a_toon_after_the_look() {
    use crate::m3::{self, Glass, Look, Mesh, Model, Scene, Toon};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let look = Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    };
    let toon = Toon {
        bands: 2,
        soft: 0.05,
        shadow: [0.6, 0.5, 0.8],
        flat: 0.5,
        ink: 1.5,
        ink_rgb: [0.02; 3],
        edge: 0.02,
        crease: 45.0,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.toon(&toon), Err(VyError::DlState), "no look");
    f.look(&look).unwrap();
    let mut bad = toon;
    bad.bands = 5;
    assert_eq!(f.toon(&bad), Err(VyError::Arg));
    let mut bad = toon;
    bad.edge = 0.0;
    assert_eq!(f.toon(&bad), Err(VyError::Arg));
    f.toon(&toon).unwrap();
    assert_eq!(f.toon(&toon), Err(VyError::DlState), "a second toon");
    f.glass(id, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops.iter().position(|o| matches!(o, Op::Toon(..))).unwrap();
    assert_eq!(
        ops[at],
        Op::Toon(
            2,
            [0.05, 0.6, 0.5, 0.8, 0.5, 1.5, 0.02, 0.02, 0.02, 0.02, 45.0]
        )
    );
}

/// SPEC-L.8.1, SPEC-L.8.2: the SDK writes a focus as the host reads it,
/// four numbers and `size` as an `i32`, and the mock holds a page to its
/// place: it needs a look, comes after the toon and before the glass, one
/// a frame, and no toon after it; a value out of range is `Arg`.
#[test]
fn spec_l_8_1_the_sdk_lays_a_focus_after_the_toon() {
    use crate::m3::{self, Focus, Glass, Look, Mesh, Model, Scene, Toon};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let look = Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    };
    let toon = Toon {
        bands: 2,
        soft: 0.05,
        shadow: [0.6, 0.5, 0.8],
        flat: 0.5,
        ink: 1.5,
        ink_rgb: [0.02; 3],
        edge: 0.02,
        crease: 45.0,
    };
    let focus = Focus {
        distance: 6.5,
        sharp: 1.5,
        range: 20.0,
        blur: 0.9,
        size: 3,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.focus(&focus), Err(VyError::DlState), "no look");
    f.look(&look).unwrap();
    f.toon(&toon).unwrap();
    let mut bad = focus;
    bad.size = 5;
    assert_eq!(f.focus(&bad), Err(VyError::Arg));
    let mut bad = focus;
    bad.range = 0.0;
    assert_eq!(f.focus(&bad), Err(VyError::Arg));
    f.focus(&focus).unwrap();
    assert_eq!(f.focus(&focus), Err(VyError::DlState), "a second focus");
    f.glass(id, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops.iter().position(|o| matches!(o, Op::Focus(..))).unwrap();
    assert!(matches!(ops[at - 1], Op::Toon(..)));
    assert_eq!(ops[at], Op::Focus([6.5, 1.5, 20.0, 0.9], 3));
}

/// SPEC-L.10.1, SPEC-L.10.2: the SDK writes a rim as the host reads it,
/// `image` as an `i32` and two numbers, and the mock holds a page to its
/// place: it needs a look, comes after the focus and before the glass, one
/// an image; image 0 and a value out of range are `Arg`.
#[test]
fn spec_l_10_1_the_sdk_lays_a_rim_after_the_focus() {
    use crate::m3::{self, Focus, Glass, Look, Mesh, Model, Rim, Scene};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let look = Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    };
    let rim = Rim {
        image: ResourceId(3),
        strength: 2.5,
        width: 0.35,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.rim(&rim), Err(VyError::DlState), "no look");
    f.look(&look).unwrap();
    f.focus(&Focus {
        distance: 5.0,
        sharp: 1.0,
        range: 4.0,
        blur: 1.0,
        size: 2,
    })
    .unwrap();
    let mut bad = rim;
    bad.image = ResourceId(0);
    assert_eq!(f.rim(&bad), Err(VyError::Arg));
    let mut bad = rim;
    bad.width = 0.0;
    assert_eq!(f.rim(&bad), Err(VyError::Arg));
    f.rim(&rim).unwrap();
    assert_eq!(f.rim(&rim), Err(VyError::Arg), "a second for the image");
    f.glass(id, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Rim { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Focus(..)));
    assert_eq!(
        ops[at],
        Op::Rim {
            image: 3,
            strength: 2.5,
            width: 0.35
        }
    );
}

/// SPEC-L.12.1, SPEC-L.12.2: the SDK writes an air as the host reads it,
/// two numbers, and the mock holds a page to its place: it needs a look,
/// comes after the rims and before the glass, one a frame; a value out of
/// range is `Arg`.
#[test]
fn spec_l_12_1_the_sdk_lays_an_air_after_the_rims() {
    use crate::m3::{self, Air, Glass, Look, Mesh, Model, Rim, Scene};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let air = Air {
        base: 1.5,
        falloff: 12.0,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.air(&air), Err(VyError::DlState), "no look");
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    f.rim(&Rim {
        image: ResourceId(3),
        strength: 2.0,
        width: 0.3,
    })
    .unwrap();
    let mut bad = air;
    bad.falloff = 0.0;
    assert_eq!(f.air(&bad), Err(VyError::Arg));
    f.air(&air).unwrap();
    assert_eq!(f.air(&air), Err(VyError::DlState), "a second air");
    f.glass(id, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops.iter().position(|o| matches!(o, Op::Air(_))).unwrap();
    assert!(matches!(ops[at - 1], Op::Rim { .. }));
    assert_eq!(ops[at], Op::Air([1.5, 12.0]));
}

/// SPEC-L.14.1, SPEC-L.14.2: the SDK writes a water as the host reads it,
/// 32 numbers after the model's id, and the mock holds a page to its
/// place: it needs a look, comes after the bent models and before the
/// glass; a value out of range is `Arg`.
#[test]
fn spec_l_14_1_the_sdk_lays_water_after_the_bends() {
    use crate::m3::{self, Glass, Look, Mesh, Model, Scene, Water};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 1.0, 0.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 0.0, 2.0], [0.0, 1.0, 0.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let water = Water {
        matrix: Mesh::IDENTITY,
        colour: [0.05, 0.12, 0.15],
        time: 2.0,
        waves: [
            [0.3, 4.0, 0.05, 1.2],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
        ],
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.water(id, &water), Err(VyError::DlState), "no look");
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    let mut bad = water;
    bad.waves[0][1] = 0.0;
    assert_eq!(f.water(id, &bad), Err(VyError::Arg));
    f.water(id, &water).unwrap();
    f.glass(id, &Glass::new(Mesh::IDENTITY, 0.5)).unwrap();
    assert_eq!(
        f.water(id, &water),
        Err(VyError::DlState),
        "after the glass"
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Water { .. }))
        .unwrap();
    let Op::Water { model, values } = &ops[at] else {
        unreachable!()
    };
    assert_eq!(*model, id.0 as i32);
    assert_eq!(values.len(), 32);
    assert_eq!(&values[12..16], &[0.05, 0.12, 0.15, 2.0]);
    assert_eq!(&values[16..20], &[0.3, 4.0, 0.05, 1.2]);
}

/// SPEC-L.16.1, SPEC-L.16.2, SPEC-L.17.2: the SDK writes a many as the host reads it,
/// 12 bytes and 60 an instance, and the mock holds a page to its place: it
/// stands with the bent models, with or without a look; no instances, or
/// a tint out of range, are `Arg`.
#[test]
fn spec_l_16_1_the_sdk_lays_many_with_the_bends() {
    use crate::m3::{self, Instance, Look, Many, Mesh, Model, Scene};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let two = [
        Instance {
            matrix: Mesh::IDENTITY,
            tint: [1.0; 3],
        },
        Instance {
            matrix: [1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            tint: [0.8, 0.9, 1.0],
        },
    ];
    let many = Many {
        image: None,
        gloss: 0.2,
        unlit: false,
        casts: true,
        receives: true,
        lined: true,
        instances: &two,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    f.many(id, &many).unwrap();
    f.many(
        id,
        &Many {
            lined: false,
            ..many
        },
    )
    .unwrap();
    assert_eq!(
        f.many(
            id,
            &Many {
                instances: &[],
                ..many
            }
        ),
        Err(VyError::Arg)
    );
    let bad = [Instance {
        matrix: Mesh::IDENTITY,
        tint: [2.5, 1.0, 1.0],
    }];
    assert_eq!(
        f.many(
            id,
            &Many {
                instances: &bad,
                ..many
            }
        ),
        Err(VyError::Arg)
    );
    assert_eq!(
        f.look(&Look {
            exposure: 1.0,
            bloom: 0.2,
            bloom_from: 1.0,
            haze: 0.5,
        }),
        Err(VyError::DlState),
        "no look after it"
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Many { .. }))
        .unwrap();
    let Op::Many { model, count, args } = &ops[at] else {
        unreachable!()
    };
    assert_eq!((*model, *count, args.len()), (id.0 as i32, 2, 12 + 120));
    assert_eq!(&args[4..8], &0.2f32.to_le_bytes());
    assert_eq!(&args[8..12], &6i32.to_le_bytes());
    // SPEC-L.17.2: without lines of its own, bit 3.
    let grass = ops[at + 1..]
        .iter()
        .find_map(|o| match o {
            Op::Many { args, .. } => Some(args),
            _ => None,
        })
        .unwrap();
    assert_eq!(&grass[8..12], &14i32.to_le_bytes());
    assert_eq!(&args[12 + 60 + 12..12 + 60 + 16], &2.0f32.to_le_bytes());
}

/// SPEC-L.18.1, SPEC-L.18.2: the SDK writes a matter as the host reads it,
/// and the mock holds a page to its place: it needs a look and comes after
/// the air; ids 0 and a glow out of range are `Arg`.
#[test]
fn spec_l_18_1_the_sdk_lays_a_matter_after_the_air() {
    use crate::m3::{self, Air, Look, Matter, Mesh, Model, Scene};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let matter = Matter {
        image: ResourceId(3),
        map: ResourceId(4),
        glow: 2.0,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.matter(&matter), Err(VyError::DlState), "no look");
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    f.air(&Air {
        base: 0.0,
        falloff: 5.0,
    })
    .unwrap();
    assert_eq!(
        f.matter(&Matter {
            map: ResourceId(0),
            ..matter
        }),
        Err(VyError::Arg)
    );
    assert_eq!(
        f.matter(&Matter {
            glow: 70.0,
            ..matter
        }),
        Err(VyError::Arg)
    );
    f.matter(&matter).unwrap();
    assert_eq!(
        f.matter(&matter),
        Err(VyError::Arg),
        "a second for the image"
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Matter { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Air(_)));
    assert_eq!(
        ops[at],
        Op::Matter {
            image: 3,
            map: 4,
            glow: 2.0
        }
    );
}

/// SPEC-L.20.1, SPEC-L.20.2: the SDK lays a `CUT` after the layer's
/// settings, without a `LOOK`, one an image, and refuses an edge out of
/// range and image 0; nothing of the settings may follow it.
#[test]
fn spec_l_20_1_the_sdk_lays_a_cut_without_a_look() {
    use crate::m3::{self, Cut, Mesh, Model, Scene};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let cut = Cut {
        image: ResourceId(3),
        edge: 0.5,
    };
    let mut f = Frame::begin();
    assert_eq!(f.cut(&cut), Err(VyError::DlState), "no scene");
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    for edge in [0.0, 1.5, f32::NAN] {
        assert_eq!(f.cut(&Cut { edge, ..cut }), Err(VyError::Arg), "{edge}");
    }
    assert_eq!(
        f.cut(&Cut {
            image: ResourceId(0),
            ..cut
        }),
        Err(VyError::Arg)
    );
    f.cut(&cut).unwrap();
    assert_eq!(f.cut(&cut), Err(VyError::Arg), "a second for the image");
    assert_eq!(
        f.mesh(id, &Mesh::new(Mesh::IDENTITY)),
        Err(VyError::DlState),
        "a mesh after it"
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Cut { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Mesh { .. }));
    assert_eq!(
        ops[at],
        Op::Cut {
            image: 3,
            edge: 0.5
        }
    );
}

/// SPEC-L.22.1, SPEC-L.22.2: the SDK lays a `MIRROR` after the layer's
/// settings, after the `LOOK`, one a frame, and refuses numbers out of
/// range; nothing of the settings may follow it, while the water may.
#[test]
fn spec_l_22_1_the_sdk_lays_a_mirror_after_the_look() {
    use crate::m3::{self, Look, Mesh, Mirror, Model, Scene};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let mirror = Mirror {
        height: 0.25,
        ripple: 6.0,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.mirror(&mirror), Err(VyError::DlState), "no look");
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    for (height, ripple) in [(f32::NAN, 6.0), (2.0e6, 6.0), (0.0, 65.0), (0.0, -1.0)] {
        assert_eq!(
            f.mirror(&Mirror { height, ripple }),
            Err(VyError::Arg),
            "{height} {ripple}"
        );
    }
    f.mirror(&mirror).unwrap();
    assert_eq!(f.mirror(&mirror), Err(VyError::DlState), "a second");
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Mirror { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Look(_)));
    assert_eq!(
        ops[at],
        Op::Mirror {
            height: 0.25,
            ripple: 6.0
        }
    );
}

/// SPEC-L.24.1, SPEC-L.24.2: the SDK lays a `FAR` after the layer's
/// settings, without a `LOOK`, one a frame, and refuses numbers out of
/// range.
#[test]
fn spec_l_24_1_the_sdk_lays_a_far_without_a_look() {
    use crate::m3::{self, Far, Mesh, Model, Scene};
    use crate::mock::Op;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let far = Far {
        centre: [0.0, 0.0, 60.0],
        radius: 120.0,
        reach: 200.0,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    for broken in [
        Far { radius: 0.0, ..far },
        Far {
            centre: [f32::NAN, 0.0, 0.0],
            ..far
        },
        Far {
            reach: 3.0e6,
            ..far
        },
    ] {
        assert_eq!(f.far(&broken), Err(VyError::Arg), "{broken:?}");
    }
    f.far(&far).unwrap();
    assert_eq!(f.far(&far), Err(VyError::DlState), "a second");
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Far { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Mesh { .. }));
    assert_eq!(
        ops[at],
        Op::Far {
            centre: [0.0, 0.0, 60.0],
            radius: 120.0,
            reach: 200.0
        }
    );
}

/// SPEC-L.26.1, SPEC-L.26.2: the SDK lays a `SHEER` after the `LOOK`,
/// one an image, and refuses an amount out of range and image 0.
#[test]
fn spec_l_26_1_the_sdk_lays_a_sheer_after_the_look() {
    use crate::m3::{self, Look, Mesh, Model, Scene, Sheer};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let sheer = Sheer {
        image: ResourceId(3),
        amount: 1.5,
    };
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    assert_eq!(f.sheer(&sheer), Err(VyError::DlState), "no look");
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    for amount in [-1.0, 4.5, f32::NAN] {
        assert_eq!(
            f.sheer(&Sheer { amount, ..sheer }),
            Err(VyError::Arg),
            "{amount}"
        );
    }
    assert_eq!(
        f.sheer(&Sheer {
            image: ResourceId(0),
            ..sheer
        }),
        Err(VyError::Arg)
    );
    f.sheer(&sheer).unwrap();
    assert_eq!(f.sheer(&sheer), Err(VyError::Arg), "a second for the image");
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Sheer { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Look(_)));
    assert_eq!(
        ops[at],
        Op::Sheer {
            image: 3,
            amount: 1.5
        }
    );
}

/// SPEC-L.28.1, SPEC-L.28.2: the SDK lays a `WIND` after the meshes
/// without a `LOOK`, and after a `SHEER`, one an image, and refuses its
/// numbers out of range and image 0.
#[test]
fn spec_l_28_1_the_sdk_lays_a_wind_after_the_meshes() {
    use crate::m3::{self, Look, Mesh, Model, Scene, Sheer, Wind};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let wind = Wind {
        image: ResourceId(3),
        x: 0.3,
        z: -0.2,
        phase: 1.0,
    };
    let mut f = Frame::begin();
    assert_eq!(f.wind(&wind), Err(VyError::DlState), "no scene");
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    f.wind(&Wind {
        image: ResourceId(5),
        ..wind
    })
    .unwrap();
    drop(f);
    crate::mock::reset();
    let id = m3::upload(&model.to_bytes()).unwrap();
    let mut f = Frame::begin();
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.2,
        bloom_from: 1.0,
        haze: 0.5,
    })
    .unwrap();
    f.sheer(&Sheer {
        image: ResourceId(3),
        amount: 1.0,
    })
    .unwrap();
    for (x, z, phase) in [(1.5, 0.0, 1.0), (0.0, -2.0, 1.0), (f32::NAN, 0.0, 1.0)]
        .into_iter()
        .chain([(0.0, 0.0, -0.1), (0.0, 0.0, 6.3), (0.0, 0.0, f32::INFINITY)])
    {
        assert_eq!(
            f.wind(&Wind {
                x,
                z,
                phase,
                ..wind
            }),
            Err(VyError::Arg),
            "{x} {z} {phase}"
        );
    }
    assert_eq!(
        f.wind(&Wind {
            image: ResourceId(0),
            ..wind
        }),
        Err(VyError::Arg)
    );
    f.wind(&wind).unwrap();
    assert_eq!(f.wind(&wind), Err(VyError::Arg), "a second for the image");
    assert_eq!(
        f.sheer(&Sheer {
            image: ResourceId(4),
            amount: 1.0,
        }),
        Err(VyError::DlState),
        "a SHEER after a WIND"
    );
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .rposition(|o| matches!(o, Op::Wind { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Sheer { .. }));
    assert_eq!(
        ops[at],
        Op::Wind {
            image: 3,
            v: [0.3, -0.2, 1.0]
        }
    );
}

/// SPEC-L.30.1, SPEC-L.30.2: the SDK lays a `CLOUDS` after the `WIND`,
/// one a frame and without a `LOOK`, and refuses numbers out of range and
/// image 0.
#[test]
fn spec_l_30_1_the_sdk_lays_clouds_after_the_wind() {
    use crate::m3::{self, Clouds, Mesh, Model, Scene, Wind};
    use crate::mock::Op;
    use crate::ResourceId;
    crate::mock::reset();
    let mut model = Model::new();
    let a = model
        .vertex([0.0, 0.0, 1.0], [0.0, 0.0, -1.0], [0.0, 0.0], [255; 3])
        .unwrap();
    let b = model
        .vertex([1.0, 0.0, 1.0], [0.0, 0.0, -1.0], [1.0, 0.0], [255; 3])
        .unwrap();
    let c = model
        .vertex([0.0, 1.0, 1.0], [0.0, 0.0, -1.0], [0.0, 1.0], [255; 3])
        .unwrap();
    model.triangle(a, b, c);
    let id = m3::upload(&model.to_bytes()).unwrap();
    let scene = Scene {
        view: Mesh::IDENTITY,
        focal: 100.0,
        centre: [50.0, 50.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [0.0, 1.0, 0.0],
        sun: [0.7; 3],
        sky: [0.5; 3],
        ground: [0.4; 3],
        fog: [0.8; 3],
        fog_start: 10.0,
        fog_full: 100.0,
        fog_most: 0.5,
        shadow_centre: [0.0; 3],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.1; 3],
    };
    let clouds = Clouds {
        image: ResourceId(3),
        scale: 20.0,
        x: 0.5,
        z: 0.25,
        strength: 0.7,
    };
    let mut f = Frame::begin();
    assert_eq!(f.clouds(&clouds), Err(VyError::DlState), "no scene");
    f.scene(&scene).unwrap();
    f.mesh(id, &Mesh::new(Mesh::IDENTITY)).unwrap();
    f.wind(&Wind {
        image: ResourceId(4),
        x: 0.1,
        z: 0.0,
        phase: 0.5,
    })
    .unwrap();
    for broken in [
        Clouds {
            scale: 0.0,
            ..clouds
        },
        Clouds { x: 1.5, ..clouds },
        Clouds {
            z: f32::NAN,
            ..clouds
        },
        Clouds {
            strength: -0.1,
            ..clouds
        },
        Clouds {
            image: ResourceId(0),
            ..clouds
        },
    ] {
        assert_eq!(f.clouds(&broken), Err(VyError::Arg), "{broken:?}");
    }
    f.clouds(&clouds).unwrap();
    assert_eq!(f.clouds(&clouds), Err(VyError::DlState), "a second");
    drop(f);
    let ops = crate::mock::with(|h| h.ops.clone());
    let at = ops
        .iter()
        .position(|o| matches!(o, Op::Clouds { .. }))
        .unwrap();
    assert!(matches!(ops[at - 1], Op::Wind { .. }));
    assert_eq!(
        ops[at],
        Op::Clouds {
            image: 3,
            v: [20.0, 0.5, 0.25, 0.7]
        }
    );
}

/// SPEC-L.32.1, SPEC-L.32.2: a file is opened with its size, read on over
/// as many calls as the page likes and is then the file's bytes; what is
/// not raw data of the package is `Resource`.
#[test]
fn spec_l_32_1_a_file_is_read_a_piece_at_a_time() {
    use crate::res::{self, File};
    use crate::ResourceId;
    crate::mock::reset();
    let want: Vec<u8> = (0..2500u32).map(|i| (i % 253) as u8).collect();
    crate::mock::with(|h| {
        h.files.insert(3, want.clone());
        h.files.insert(4, Vec::new());
    });
    let mut file = File::open(ResourceId(3)).unwrap();
    assert_eq!((file.size(), file.ready()), (2500, false));
    assert_eq!(file.read_next(1000), Ok(false));
    assert_eq!(file.read_next(0), Ok(false));
    assert_eq!(file.read_next(1000), Ok(false));
    assert_eq!(file.read_next(1000), Ok(true));
    assert_eq!(file.read_next(1000), Ok(true), "nothing more to read");
    assert_eq!(file.clone().into_bytes(), want);
    assert_eq!(file.keep(), &want[..]);
    assert_eq!(res::read(ResourceId(3)), Ok(want));
    assert!(File::open(ResourceId(4)).unwrap().ready(), "an empty file");
    assert_eq!(res::read(ResourceId(4)), Ok(Vec::new()));
    assert_eq!(File::open(ResourceId(5)).unwrap_err(), VyError::Resource);
    assert_eq!(res::read(ResourceId(0)).unwrap_err(), VyError::Resource);
}

/// SPEC-M.4.1, SPEC-M.4.2: a file on its way is not ready and cannot be
/// opened, and when it has come it is as any other; the module is no
/// resource.
#[test]
fn spec_m_4_1_a_file_may_be_on_its_way() {
    use crate::res::{self, File};
    use crate::ResourceId;
    crate::mock::reset();
    let ids = [3, 4].map(ResourceId);
    crate::mock::with(|h| {
        h.files.insert(3, [1, 2].to_vec());
        h.files.insert(4, [3].to_vec());
        h.coming.insert(4);
    });
    assert_eq!(ids.map(res::ready), [Ok(true), Ok(false)]);
    assert_eq!(res::all_ready(ids), Ok(false));
    assert_eq!(File::open(ids[1]).unwrap_err(), VyError::Resource);
    crate::mock::with(|h| h.coming.remove(&4));
    assert_eq!(res::all_ready(ids), Ok(true));
    assert_eq!(res::read(ids[1]), Ok([3].to_vec()));
    assert_eq!(res::ready(ResourceId(0)), Err(VyError::Resource));
}
