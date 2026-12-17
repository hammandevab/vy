//! The rules read and write the page's memory only through
//! [`PageMemory`], and only after their caps and capabilities
//! (granskning 0120, fynd 1; webbvisningen W1).
//!
//! The memory here is one a web page would hold: every read is a copy,
//! and it keeps what it was asked for. The rules are called directly,
//! without wasmtime, as the web page's kernel will call them.

use crate::host::{self, Host, MsgKind};
use crate::page::{PageMemory, SliceMemory};
use crate::{sealed, Capabilities, IdGrant, Options, Sealing};
use std::borrow::Cow;
use std::cell::RefCell;
use vy_abi::{err, role};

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
/// gave and never more, and for `log` exactly that range. With 4 bytes
/// every call above reads them, so it is the cap that stops it there.
#[test]
fn review_0120_finding_1_a_read_is_the_range_the_page_gave() {
    for (name, call) in reading_calls() {
        let mut host = granted();
        let mut mem = Recorder::new();
        let _ = call(&mut host, &mut mem, 4);
        let reads = mem.reads.borrow();
        // Each call gets as far as its read: above, the cap stopped it.
        assert!(reads.contains(&(0, 4)), "{name}: {reads:?}");
        for &(_, len) in reads.iter() {
            assert!(len <= 4, "{name}: {reads:?}");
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

/// The rules, the check of the page's program and the random source
/// name nothing of wasmtime (W0.md, fråga 3): a web page's kernel builds
/// them as they are, and only `wasm.rs` and the call order know the
/// client's engine.
#[test]
fn review_0120_the_rules_name_nothing_of_wasmtime() {
    let files = [
        ("host.rs", include_str!("host.rs")),
        ("sealed.rs", include_str!("sealed.rs")),
        ("rng.rs", include_str!("rng.rs")),
        ("abi_check.rs", include_str!("abi_check.rs")),
        ("page.rs", include_str!("page.rs")),
    ];
    for (name, text) in files {
        for (n, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            assert!(
                !code.contains("wasmtime") && !code.contains("Caller"),
                "{name}:{}: {line}",
                n + 1
            );
        }
    }
}
