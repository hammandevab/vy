//! The rules read and write the page's memory only through
//! [`PageMemory`], and only after their caps and capabilities
//! (granskning 0120, fynd 1; webbvisningen W1).
//!
//! The memory here is one a web page would hold: every read is a copy,
//! and it keeps what it was asked for. The rules are called directly,
//! without wasmtime, as the web page's kernel will call them.

use crate::host::{self, Host, MsgKind};
use crate::page::{Engine, Export, PageMemory, SliceMemory, Start};
use crate::{
    sealed, sha256, Capabilities, Error, IdGrant, Options, Runtime, Sealing, Wasmtime,
    WASM_PAGE_BYTES,
};
use std::borrow::Cow;
use std::cell::RefCell;
use vy_abi::{err, event, key, limits, modifier, role, ABI_MINOR};

/// Bytes in the recorder's memory: 256 pages, the 16 MiB of the
/// measurement in granskning 0120.
const MEMORY_BYTES: usize = 256 * 65_536;

/// A page's memory that copies what it is asked for, as a web page's
/// kernel must, and keeps every request.
struct Recorder {
    bytes: Vec<u8>,
    reads: RefCell<Vec<(u32, u32)>>,
    writes: Vec<(u32, u32)>,
    filled: u64,
}

impl Recorder {
    fn new() -> Self {
        Self {
            bytes: vec![0; MEMORY_BYTES],
            reads: RefCell::new(Vec::new()),
            writes: Vec::new(),
            filled: 0,
        }
    }

    /// Bytes the rules asked to read.
    fn read_bytes(&self) -> u64 {
        self.reads
            .borrow()
            .iter()
            .map(|&(_, len)| u64::from(len))
            .sum()
    }
}

impl PageMemory for Recorder {
    fn read(&self, ptr: u32, len: u32) -> Option<Cow<'_, [u8]>> {
        self.reads.borrow_mut().push((ptr, len));
        let start = ptr as usize;
        let range = start..start.checked_add(len as usize)?;
        self.bytes.get(range).map(|b| Cow::Owned(b.to_vec()))
    }

    fn write(&mut self, ptr: u32, len: u32, fill: &mut dyn FnMut(&mut [u8])) -> bool {
        self.writes.push((ptr, len));
        let filled = SliceMemory(&mut self.bytes).write(ptr, len, fill);
        if filled {
            self.filled += u64::from(len);
        }
        filled
    }
}

/// Everything granted: what a page could have, so that only the caps
/// stand between a call and the memory.
fn granted() -> Host {
    let mut host = Host::new(Options {
        capabilities: Capabilities {
            net: true,
            storage: true,
            clipboard: true,
            hires_time: true,
            ime: true,
            persist_frame: true,
        },
        clipboard: Some(b"urklipp".to_vec()),
        net_origins: vec!["https://example.org".into()],
        navigation: true,
        identity: IdGrant::On,
        messaging: IdGrant::On,
        sealing: Sealing::Page,
        ..Options::default()
    });
    // An open list and a style, so that the drawing calls get as far as
    // their text.
    assert_eq!(host::dl_begin(&mut host), err::OK);
    let sans = vy_abi::font::SANS;
    assert_eq!(host::text_style(&mut host, sans, 16.0, 400, 0), 1);
    host
}

type Call = fn(&mut Host, &mut dyn PageMemory, i32) -> i64;

/// Every import that reads a length the page gives, called with that
/// length and every other length 0.
fn reading_calls() -> Vec<(&'static str, Call)> {
    vec![
        ("log", |h, m, len| host::log(h, m, 1, 0, len).into()),
        ("dl_text", |h, m, len| {
            host::dl_text(h, m, 0.0, 0.0, 100.0, 1, 0, len)
        }),
        ("m3_model", |h, m, len| host::m3_model(h, m, 0, len).into()),
        ("dl_path", |h, m, len| {
            host::dl_path(h, m, 0, len, 0, 1.0).into()
        }),
        ("text_measure", |h, m, len| {
            host::text_measure(h, m, 1, 100.0, 0, len)
        }),
        ("text_caret", |h, m, len| {
            host::text_caret(h, m, 1, 0, len, 0)
        }),
        ("id_sign", |h, m, len| host::id_sign(h, m, 0, len).into()),
        ("msg_device", |h, m, len| {
            host::msg_request(h, m, "msg_device", MsgKind::Device, 0, len).into()
        }),
        ("msg_seal", |h, m, len| {
            host::msg_request(h, m, "msg_seal", MsgKind::Seal, 0, len).into()
        }),
        ("msg_open", |h, m, len| {
            host::msg_request(h, m, "msg_open", MsgKind::Open, 0, len).into()
        }),
        ("snd_sample", |h, m, len| {
            host::snd_sample(h, m, 0, len, 44_100).into()
        }),
        ("fetch_begin url", |h, m, len| {
            host::fetch_begin(h, m, 0, 0, len, 0, 0).into()
        }),
        ("fetch_begin body", |h, m, len| {
            host::fetch_begin(h, m, 1, 0, 0, 0, len).into()
        }),
        ("state_put key", |h, m, len| {
            host::state_put(h, m, 0, len, 0, 0).into()
        }),
        ("state_put value", |h, m, len| {
            host::state_put(h, m, 0, 0, 0, len).into()
        }),
        ("state_get", |h, m, len| {
            host::state_get(h, m, 0, len, 0, 0).into()
        }),
        ("state_delete", |h, m, len| {
            host::state_delete(h, m, 0, len).into()
        }),
        ("navigate", |h, m, len| {
            host::navigate(h, m, 0, len, 0).into()
        }),
        ("link_register", |h, m, len| {
            host::link_register(h, m, 1, 0.0, 0.0, 10.0, 10.0, 0, len).into()
        }),
        ("clipboard_write", |h, m, len| {
            host::clipboard_write(h, m, 0, len).into()
        }),
        ("sem_node", |h, m, len| {
            host::sem_node(h, m, 1, 0, role::BUTTON, 0.0, 0.0, 10.0, 10.0, 0, len).into()
        }),
        ("msg_hold", |h, m, len| {
            sealed::msg_hold(h, m, 0, len).into()
        }),
        ("msg_talk", |h, m, len| {
            sealed::msg_talk(h, m, 0, len).into()
        }),
    ]
}

/// Granskning 0120, fynd 1: `log(1, 0, 0x7fffffff)` made the web page
/// copy 16 MiB before the rule ran. Through [`PageMemory`] no import is
/// asked for a byte when its length is above the cap, with everything
/// granted, and a refused call owes no fuel.
#[test]
fn review_0120_finding_1_nothing_is_read_above_a_cap() {
    for (name, call) in reading_calls() {
        let mut host = granted();
        let mut mem = Recorder::new();
        let _ = host.take_pending_fuel();
        let code = call(&mut host, &mut mem, i32::MAX);
        assert!(code < 0, "{name}: {code}");
        assert_eq!(mem.read_bytes(), 0, "{name}: {:?}", mem.reads.borrow());
        assert!(mem.writes.is_empty(), "{name}");
        assert_eq!(host.take_pending_fuel(), 0, "{name}");
    }
}

/// Granskning 0120, fynd 1: `state_put` without `storage` made the web
/// page copy 64 MiB. Without a capability nothing is read, whatever the
/// length.
#[test]
fn review_0120_finding_1_nothing_is_read_without_the_capability() {
    let gated = [
        "id_sign",
        "msg_device",
        "msg_seal",
        "msg_open",
        "fetch_begin url",
        "fetch_begin body",
        "state_put key",
        "state_put value",
        "state_get",
        "state_delete",
        "clipboard_write",
        "msg_hold",
        "msg_talk",
    ];
    let calls = reading_calls();
    for name in gated {
        let (_, call) = calls.iter().find(|(n, _)| *n == name).expect(name);
        for len in [4, i32::MAX] {
            let mut host = Host::new(Options::default());
            let mut mem = Recorder::new();
            let code = call(&mut host, &mut mem, len);
            assert_eq!(code, i64::from(err::E_DENIED), "{name} {len}");
            assert!(mem.reads.borrow().is_empty(), "{name} {len}");
        }
    }
}

/// What a rule reads is what its `slice` asks for: the length the page
/// gave and never more, and for `log` exactly that range. With 8 bytes
/// (a model's header) every call above reads them, so it is the cap that
/// stops it there.
#[test]
fn review_0120_finding_1_a_read_is_the_range_the_page_gave() {
    for (name, call) in reading_calls() {
        let mut host = granted();
        let mut mem = Recorder::new();
        let _ = call(&mut host, &mut mem, 8);
        let reads = mem.reads.borrow();
        // Each call gets as far as its read: above, the cap stopped it.
        assert!(reads.contains(&(0, 8)), "{name}: {reads:?}");
        for &(_, len) in reads.iter() {
            assert!(len <= 8, "{name}: {reads:?}");
        }
    }
    let mut host = granted();
    let mut mem = Recorder::new();
    mem.bytes[100..107].copy_from_slice(b"hej hej");
    assert_eq!(host::log(&mut host, &mut mem, 1, 100, 7), err::OK);
    assert_eq!(*mem.reads.borrow(), [(100, 7)]);
}

/// The structures the 3D layer reads from one pointer (W0.md, fråga 3)
/// come through [`PageMemory`] too, at their fixed size.
#[test]
fn review_0120_finding_1_the_3d_structures_are_read_at_their_size() {
    use vy_abi::m3;
    type One = fn(&mut Host, &mut dyn PageMemory) -> i32;
    let calls: [(&str, One, u32); 8] = [
        (
            "dl_scene",
            |h, m| host::dl_scene(h, m, 64),
            m3::SCENE_ARG_BYTES,
        ),
        (
            "dl_mesh",
            |h, m| host::dl_mesh(h, m, 1, 64),
            m3::MESH_ARG_BYTES,
        ),
        (
            "dl_look",
            |h, m| host::dl_look(h, m, 64),
            m3::LOOK_ARG_BYTES,
        ),
        (
            "dl_light",
            |h, m| host::dl_light(h, m, 64),
            m3::LIGHT_ARG_BYTES,
        ),
        (
            "dl_glass",
            |h, m| host::dl_glass(h, m, 1, 64),
            m3::GLASS_ARG_BYTES,
        ),
        (
            "dl_shade",
            |h, m| host::dl_shade(h, m, 64),
            m3::SHADE_ARG_BYTES,
        ),
        (
            "dl_grade",
            |h, m| host::dl_grade(h, m, 64),
            m3::GRADE_ARG_BYTES,
        ),
        (
            "dl_relief",
            |h, m| host::dl_relief(h, m, 64),
            m3::RELIEF_ARG_BYTES,
        ),
    ];
    for (name, call, size) in calls {
        let mut host = granted();
        let mut mem = Recorder::new();
        let _ = call(&mut host, &mut mem);
        for &(ptr, len) in mem.reads.borrow().iter() {
            assert_eq!((ptr, len), (64, size), "{name}");
        }
        // The others need a scene or a model first; the scene is read.
        if name == "dl_scene" {
            assert_eq!(*mem.reads.borrow(), [(64, size)]);
        }
    }
}

/// The writing imports write through [`PageMemory`] and only inside the
/// memory. `random` outside it makes no bytes: the stream is where it
/// was, as in the client before.
#[test]
fn review_0120_finding_1_a_write_outside_memory_writes_nothing() {
    let mut host = granted();
    let mut mem = Recorder::new();
    let end = MEMORY_BYTES as i32;
    assert_eq!(host::random(&mut host, &mut mem, end - 4, 8), err::E_ARG);
    assert_eq!(host::random(&mut host, &mut mem, 0, i32::MAX), err::E_ARG);
    assert_eq!(mem.filled, 0);
    assert_eq!(host.take_pending_fuel(), 0);
    assert_eq!(host::random(&mut host, &mut mem, 0, 8), err::OK);
    let first = mem.bytes[..8].to_vec();

    let mut fresh = granted();
    let mut other = Recorder::new();
    assert_eq!(host::random(&mut fresh, &mut other, 0, 8), err::OK);
    assert_eq!(
        other.bytes[..8],
        first[..],
        "a refused call moved the stream"
    );

    let clip = b"urklipp".len() as u32;
    host.last_gesture_ms = Some(host.clock_ms);
    let code = host::clipboard_read(&mut host, &mut mem, end - 2, 64);
    assert_eq!(code, err::E_ARG);
    assert_eq!(mem.writes.last(), Some(&((end - 2) as u32, clip)));
    assert_eq!(
        host::clipboard_read(&mut host, &mut mem, 4096, 64),
        clip as i32
    );
    assert_eq!(&mem.bytes[4096..4096 + clip as usize], b"urklipp");
}

/// The rules, the check of the page's program, the random source and the
/// table of imports name nothing of wasmtime (W0.md, fråga 3): a web
/// page's kernel builds them without it, and only `wasm.rs` and the call
/// order know the client's engine. A `cfg` on the `wasmtime` feature, for
/// a helper only the engine's tests use, names the feature and not the
/// engine.
#[test]
fn review_0120_the_rules_name_nothing_of_wasmtime() {
    let files = [
        ("host.rs", include_str!("host.rs")),
        ("sealed.rs", include_str!("sealed.rs")),
        ("rng.rs", include_str!("rng.rs")),
        ("abi_check.rs", include_str!("abi_check.rs")),
        ("page.rs", include_str!("page.rs")),
        ("imports.rs", include_str!("imports.rs")),
    ];
    for (name, text) in files {
        for (n, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("#[cfg(") {
                continue;
            }
            let code = line.split("//").next().unwrap_or("");
            assert!(
                !code.contains("wasmtime") && !code.contains("Caller"),
                "{name}:{}: {line}",
                n + 1
            );
        }
    }
}

/// An engine that is never started: the checks before it must refuse.
struct Never;

impl Engine for Never {
    type Memory<'a> = SliceMemory<'a>;

    fn host(&self) -> &Host {
        unreachable!("never started")
    }

    fn host_mut(&mut self) -> &mut Host {
        unreachable!("never started")
    }

    fn call(&mut self, _: Export) -> Result<(i32, u64), (Error, u64)> {
        unreachable!("never started")
    }

    fn memory(&mut self) -> SliceMemory<'_> {
        unreachable!("never started")
    }
}

fn wat(text: &str) -> Vec<u8> {
    wat::parse_str(text).unwrap_or_else(|e| panic!("bad test WAT: {e}\n{text}"))
}

/// A page with `pages` pages of memory that does nothing.
fn idle(pages: u32) -> Vec<u8> {
    wat(&format!(
        r#"(module
            (memory (export "memory") {pages})
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
}

/// Granskning 0120, fynd 2: W0's kernel took a `memory_max` the client
/// refuses. The load refuses 0, and everything over 4 096 pages
/// (SPEC-8.1.3), and a cap the module's own memory does not fit under,
/// before any engine is started; so a web page's engine, which starts
/// through the same [`Runtime::load_with`], gets the same refusals.
#[test]
fn review_0120_finding_2_memory_max_is_refused_before_any_engine() {
    let wasm = idle(1);
    let sha = sha256(&wasm);
    let over = limits::MAX_MEMORY_PAGES + 1;
    for pages in [0, over, 65_536, u32::MAX] {
        let options = Options {
            memory_max_pages: pages,
            ..Options::default()
        };
        let refused = Runtime::<Never>::load_with(&wasm, &sha, options, |_| {
            panic!("an engine was started with memory_max {pages}")
        });
        assert!(matches!(refused, Err(Error::MemoryMax(p)) if p == pages));
    }
    // The module's two pages and one to grow by do not fit under 2.
    let two = idle(2);
    let options = Options {
        memory_max_pages: 2,
        ..Options::default()
    };
    let refused = Runtime::<Never>::load_with(&two, &sha256(&two), options, |_| {
        panic!("an engine was started under the module's own memory")
    });
    assert!(matches!(refused, Err(Error::MemoryMax(2))));

    // 4 096 is taken: the engine gets it, and the client's own grows to it
    // and no further.
    let mut given = None;
    let options = Options {
        memory_max_pages: limits::MAX_MEMORY_PAGES,
        ..Options::default()
    };
    let stopped = Runtime::<Never>::load_with(&wasm, &sha, options, |start: Start<'_>| {
        given = Some(start.memory_max_pages);
        Err(Error::Instantiate("stopped by the test".into()))
    });
    assert!(matches!(stopped, Err(Error::Instantiate(_))));
    assert_eq!(given, Some(limits::MAX_MEMORY_PAGES));
    let options = Options {
        memory_max_pages: limits::MAX_MEMORY_PAGES,
        ..Options::default()
    };
    let rt = Runtime::load(&wasm, &sha, options).unwrap();
    assert_eq!(rt.memory().len() as u64, WASM_PAGE_BYTES);
}

/// The client's engine with every export the call order makes recorded.
struct Recording {
    inner: Wasmtime,
    calls: Vec<Export>,
}

impl Engine for Recording {
    type Memory<'a> = SliceMemory<'a>;

    fn host(&self) -> &Host {
        self.inner.host()
    }

    fn host_mut(&mut self) -> &mut Host {
        self.inner.host_mut()
    }

    fn call(&mut self, export: Export) -> Result<(i32, u64), (Error, u64)> {
        self.calls.push(export);
        self.inner.call(export)
    }

    fn memory(&mut self) -> SliceMemory<'_> {
        self.inner.memory()
    }
}

/// The call order is the same code whatever the engine: frames, events,
/// focus and Tab, the text a page is handed in its own memory, a resize
/// and a suspend reach an engine as the six exports and nothing else,
/// in the order the client makes them, and cost the same fuel.
#[test]
fn review_0120_the_call_order_reaches_the_page_through_the_engine() {
    let button = role::BUTTON;
    let wasm = wat(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $begin (result i32)))
            (import "vy" "dl_end" (func $end (result i32)))
            (import "vy" "sem_node" (func $node
                (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $begin))
                (drop (call $node (i32.const 1) (i32.const 0) (i32.const {button})
                    (f32.const 0) (f32.const 0) (f32.const 100) (f32.const 40)
                    (i32.const 0) (i32.const 0)))
                (drop (call $node (i32.const 2) (i32.const 0) (i32.const {button})
                    (f32.const 0) (f32.const 50) (f32.const 100) (f32.const 40)
                    (i32.const 0) (i32.const 0)))
                (drop (call $end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ));
    let sha = sha256(&wasm);
    let mut rt = Runtime::load_with(&wasm, &sha, Options::default(), |start| {
        Ok(Recording {
            inner: Wasmtime::start(start)?,
            calls: Vec::new(),
        })
    })
    .unwrap();
    let mut plain = Runtime::load(&wasm, &sha, Options::default()).unwrap();

    let mut fuel = Vec::new();
    for rt in [&mut rt as &mut dyn Steps, &mut plain] {
        fuel.push(rt.steps());
    }
    assert_eq!(fuel[0], fuel[1], "the same frames cost the same fuel");

    let focus = |a, b, c| Export::Event {
        kind: event::FOCUS,
        a,
        b,
        c,
        d: 0,
    };
    let expected = vec![
        Export::Init {
            abi_minor: ABI_MINOR as i32,
            width: 800,
            height: 600,
            scale: 1.0,
        },
        Export::Frame { dt_ms: 0 },
        // Tab: into the first button, by the keyboard.
        focus(1, 1, 1),
        // Tab again: out of it and into the second.
        focus(1, 0, 1),
        focus(2, 1, 1),
        // Shift+Tab: back.
        focus(2, 0, 1),
        focus(1, 1, 1),
        // A press on the second button moves focus before the press.
        focus(1, 0, 0),
        focus(2, 1, 0),
        Export::Event {
            kind: event::POINTER_DOWN,
            a: 1000,
            b: 6000,
            c: 0,
            d: 0,
        },
        // Text: room from the page, then the event that points at it.
        Export::Alloc { len: 3 },
        Export::Event {
            kind: event::TEXT_INPUT,
            a: 1024,
            b: 3,
            c: 0,
            d: 0,
        },
        Export::Resize {
            width: 640,
            height: 480,
            scale: 2.0,
        },
        Export::Frame { dt_ms: 16 },
        Export::Suspend,
    ];
    assert_eq!(rt.engine.calls, expected);
    let text = rt.engine.memory().read(1024, 3).unwrap().into_owned();
    assert_eq!(text, b"hej");
}

/// The steps of the test above, for a runtime in either engine; the fuel
/// of each frame.
trait Steps {
    fn steps(&mut self) -> Vec<u64>;
}

impl<E: Engine> Steps for Runtime<E> {
    fn steps(&mut self) -> Vec<u64> {
        let mut fuel = Vec::new();
        self.init(800, 600, 1.0).unwrap();
        self.frame().unwrap();
        fuel.push(self.last_frame().fuel);
        for (kind, a, b) in [
            (event::KEY_DOWN, key::TAB, 0),
            (event::KEY_UP, key::TAB, 0),
            (event::KEY_DOWN, key::TAB, 0),
            (event::KEY_UP, key::TAB, 0),
            (event::KEY_DOWN, key::TAB, modifier::SHIFT),
            (event::KEY_UP, key::TAB, modifier::SHIFT),
            (event::POINTER_DOWN, 1000, 6000),
        ] {
            self.event(kind, a, b, 0, 0).unwrap();
        }
        assert_eq!(self.focus(), Some(2));
        self.text_input("hej").unwrap();
        self.resize(640, 480, 2.0).unwrap();
        self.frame().unwrap();
        fuel.push(self.last_frame().fuel);
        self.suspend().unwrap();
        fuel
    }
}

/// SPEC-9.3.8: every byte a call reads from the page's memory is paid for,
/// at least [`crate::FUEL_PER_READ_BYTE`] each, whether the call goes on to
/// succeed or is refused. Every import that reads a length the page gives
/// is called with 8 bytes, with everything granted.
#[test]
fn spec_9_3_8_every_byte_read_is_paid_refused_or_not() {
    for (name, call) in reading_calls() {
        let mut host = granted();
        let _ = host.take_pending_fuel();
        let mut mem = Recorder::new();
        let _ = call(&mut host, &mut mem, 8);
        let read = mem.read_bytes();
        assert!(read > 0, "{name}");
        let paid = host.take_pending_fuel();
        assert!(
            paid >= read * crate::FUEL_PER_READ_BYTE,
            "{name}: read {read} bytes, paid {paid}"
        );
    }
}

/// Granskning 0122, fynd 1: a call that reads and is then refused paid
/// nothing for what it read. `msg_open` refused for the requests that
/// wait (`E_RATE`) has read its whole envelope, and pays for it.
#[test]
fn review_0122_finding_1_a_read_before_a_refusal_is_paid() {
    let mut host = granted();
    host.msg_waiting = (1..=vy_abi::msg::MAX_PENDING).collect();
    let _ = host.take_pending_fuel();
    let mut mem = Recorder::new();
    let len = vy_abi::msg::MAX_ENVELOPE;
    let code = host::msg_request(&mut host, &mut mem, "msg_open", MsgKind::Open, 0, len);
    assert_eq!(code, err::E_RATE);
    assert_eq!(mem.read_bytes(), len as u64);
    assert_eq!(
        host.take_pending_fuel(),
        len as u64 * crate::FUEL_PER_READ_BYTE
    );
}

/// Granskning 0122, fynd 1: what the lengths and ids tell is tried before
/// anything is read. A sound past the quota is not read and costs as a
/// call (SPEC-9.3.5, SPEC-F.2.2); a value past the storage quota is not
/// read, only its key; a host without a clipboard reads nothing of a
/// write to it. (A `dl_mesh` of a model that does not live reads nothing
/// either: `spec_9_3_4_what_the_3d_imports_are_charged`.)
#[test]
fn review_0122_finding_1_past_a_quota_nothing_is_read() {
    let sound = vy_abi::snd::MAX_SOUND_BYTES;
    let mut host = granted();
    host.sounds.set_given(i32::MAX as u32);
    let mut mem = Recorder::new();
    let code = host::snd_sample(&mut host, &mut mem, 0, sound, 44_100);
    assert_eq!(code, err::E_QUOTA);
    assert_eq!(mem.read_bytes(), 0);
    assert_eq!(host.take_pending_fuel(), 0);

    let mut host = granted();
    let value = limits::MAX_STATE_VALUE_BYTES as i32;
    let mut mem = Recorder::new();
    let code = host::state_put(&mut host, &mut mem, 0, 1, 16, value);
    assert_eq!(code, err::E_QUOTA);
    assert_eq!(mem.read_bytes(), 1, "the key alone");
    assert_eq!(host.take_pending_fuel(), crate::FUEL_PER_READ_BYTE);

    let mut host = granted();
    host.clipboard = None;
    let mut mem = Recorder::new();
    let code = host::clipboard_write(&mut host, &mut mem, 0, 1 << 20);
    assert_eq!(code, err::E_DENIED);
    assert_eq!(mem.read_bytes(), 0);
}

/// SPEC-9.3.8: what the lengths tell is tried before the bytes it is
/// about are read. A value one byte over its cap is refused before it is
/// read; the key the call needs to try the quota may be read first, and
/// is paid for like any read (granskning 0124, fynd 1).
#[test]
fn spec_9_3_8_a_cap_is_tried_before_the_bytes_it_concerns() {
    let mut host = granted();
    let _ = host.take_pending_fuel();
    let value = limits::MAX_STATE_VALUE_BYTES as i32 + 1;
    let mut mem = Recorder::new();
    let code = host::state_put(&mut host, &mut mem, 0, 1, 16, value);
    assert_eq!(code, err::E_ARG);
    assert_eq!(mem.read_bytes(), 1, "the key alone, not the value");
    assert_eq!(host.take_pending_fuel(), crate::FUEL_PER_READ_BYTE);
}

/// The floor goes through the engine: a page that asks 1 000 times in a
/// frame for a value under a 200-byte key that has none (`E_RESOURCE`)
/// pays for the 200 000 bytes it had read.
#[test]
fn spec_9_3_8_a_refused_read_is_paid_in_the_frame() {
    let wasm = wat(r#"(module
        (import "vy" "state_get" (func $get (param i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
        (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
        (func (export "vy_frame") (param i32) (result i32) (local $i i32)
            (loop $again
                (drop (call $get (i32.const 0) (i32.const 200) (i32.const 0) (i32.const 0)))
                (local.set $i (i32.add (local.get $i) (i32.const 1)))
                (br_if $again (i32.lt_u (local.get $i) (i32.const 1000))))
            i32.const 0)
        (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
        (func (export "vy_resize") (param i32 i32 f32))
        (func (export "vy_suspend") (result i32) i32.const 0)
        (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#);
    let options = Options {
        capabilities: Capabilities {
            storage: true,
            ..Capabilities::default()
        },
        ..Options::default()
    };
    let mut rt = Runtime::load(&wasm, &sha256(&wasm), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    rt.frame().unwrap();
    let stats = rt.last_frame();
    assert_eq!(stats.host_fuel, 1000 * 200 * crate::FUEL_PER_READ_BYTE);
    assert!(stats.fuel > stats.host_fuel);
}
