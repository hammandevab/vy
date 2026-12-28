//! Runtime tests. Every module here is built from WAT so the tests do not
//! depend on `modules/hello` being compiled first.

use super::*;
use host::LogSource;
use vy_abi::{err, key, modifier};

/// The exports a test module does not care about.
const STUBS: &str = r#"
    (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
    (func (export "vy_resize") (param i32 i32 f32))
    (func (export "vy_suspend") (result i32) i32.const 0)
    (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
"#;

const INIT_OK: &str =
    r#"(func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)"#;

fn wasm(wat: &str) -> Vec<u8> {
    wat::parse_str(wat).unwrap_or_else(|e| panic!("bad test WAT: {e}\n{wat}"))
}

fn load(bytes: &[u8]) -> Runtime {
    Runtime::load(bytes, &sha256(bytes), Options::default()).unwrap()
}

fn module_logs(rt: &Runtime) -> Vec<String> {
    rt.logs()
        .iter()
        .filter(|l| l.source == LogSource::Module)
        .map(|l| l.message.clone())
        .collect()
}

/// The host's log lines, without the one note about a `vy_event` result
/// other than 0 or 1 (SPEC-5.1.3): the test modules here use that return
/// value as a channel out of the module, so nearly every test would carry
/// the note; `spec_5_1_3_event_result_other_than_0_or_1` checks it alone.
fn host_logs(rt: &Runtime) -> Vec<String> {
    rt.logs()
        .iter()
        .filter(|l| l.source == LogSource::Host && !l.message.starts_with("vy_event returned "))
        .map(|l| l.message.clone())
        .collect()
}

/// SPEC-5.2.1..5.2.13, SPEC-D.2.1, SPEC-E.2.1, SPEC-F.2.1, SPEC-G.2.2, SPEC-H.2.2: every import
/// of the ABI, the 32 of 1.0 and what 1.1 to 1.5 add, is linked with its exact signature, and
/// nothing else is (SPEC-2.1.3).
#[test]
fn spec_5_2_all_imports_linked() {
    let mut linker: Linker<Wasm> = Linker::new(engine());
    wasm::link_imports(&mut linker).unwrap();
    let limits = StoreLimitsBuilder::new().build();
    let mut store = Store::new(engine(), Wasm::new(Host::new(Options::default()), limits));
    let mut linked = 0;
    for (sig, _) in vy_abi::imports() {
        let ext = linker
            .get(&mut store, vy_abi::IMPORT_MODULE, sig.name)
            .unwrap_or_else(|e| panic!("import {} not linked: {e}", sig.name));
        let func = ext.into_func().unwrap();
        let ty = func.ty(&store);
        let params: Vec<String> = ty.params().map(|p| format!("{p}")).collect();
        let expect: Vec<String> = sig
            .params
            .iter()
            .map(|p| {
                match p {
                    vy_abi::Ty::I32 => "i32",
                    vy_abi::Ty::I64 => "i64",
                    vy_abi::Ty::F32 => "f32",
                }
                .to_string()
            })
            .collect();
        assert_eq!(params, expect, "{} params", sig.name);
        assert_eq!(
            ty.results().len(),
            usize::from(sig.result.is_some()),
            "{} result",
            sig.name
        );
        linked += 1;
    }
    assert_eq!(
        linked,
        vy_abi::IMPORTS.len()
            + vy_abi::IMPORTS_1_1.len()
            + vy_abi::IMPORTS_1_2.len()
            + vy_abi::IMPORTS_1_3.len()
            + vy_abi::IMPORTS_1_4.len()
            + vy_abi::IMPORTS_1_5.len()
            + vy_abi::IMPORTS_1_6.len()
            + vy_abi::IMPORTS_1_7.len()
            + vy_abi::IMPORTS_1_8.len()
            + vy_abi::IMPORTS_1_9.len()
            + vy_abi::IMPORTS_1_10.len()
    );
    assert_eq!(linked, 83);
    assert_eq!(linker.iter(&mut store).count(), linked);
}

/// SPEC-5.2.2, SPEC-6.2.1: a frame is wanted only after request_frame, an event
/// returning 1, a window change, or init itself.
#[test]
fn spec_6_2_1_frame_only_on_request() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "request_frame" (func $request_frame))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 1)) (then (call $request_frame)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) local.get 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let mut rt = load(&bytes);
    assert!(!rt.wants_frame(), "nothing wanted before init");
    assert!(matches!(rt.frame_with_dt(0), Err(Error::NotInitialized)));
    rt.init(100, 100, 1.0).unwrap();
    assert!(rt.wants_frame(), "init is a window change");
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.wants_frame(), "frame consumed the request");
    rt.frame_with_dt(1).unwrap();
    assert!(rt.wants_frame(), "request_frame during the frame");
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.wants_frame());
    assert!(!rt.event(event::POINTER_MOVE, 0, 0, 0, 0).unwrap());
    assert!(!rt.wants_frame(), "event returning 0 wants nothing");
    assert!(rt.event(event::POINTER_MOVE, 1, 0, 0, 0).unwrap());
    assert!(rt.wants_frame(), "event returning 1 wants a frame");
    rt.frame_with_dt(0).unwrap();
    rt.resize(200, 100, 1.0).unwrap();
    assert!(rt.wants_frame(), "resize wants a frame");
}

/// SPEC-6.2.2: an idle page consumes 0 module CPU. The host runs a frame
/// only when one is wanted (SPEC-6.2.1), so a page that neither calls
/// `request_frame` nor gets an event or a resize is never entered: a
/// thousand ticks of the shell's loop after its first frame run no frame
/// and spend no fuel. The same page animating (`request_frame` in every
/// frame, switched on by an event) gets a frame, and spends fuel, on
/// every tick, and is idle again as soon as it stops asking.
#[test]
fn spec_6_2_2_idle_is_free() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "request_frame" (func $request_frame))
            (memory (export "memory") 1)
            (global $animate (mut i32) (i32.const 0))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $i i32)
                (drop (call $dl_begin))
                (loop $work
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br_if $work (i32.lt_u (local.get $i) (i32.const 1000))))
                (drop (call $dl_end))
                (if (global.get $animate) (then (call $request_frame)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 200))
                    (then (global.set $animate (local.get 1))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ));
    let mut rt = load(&bytes);
    rt.init(100, 100, 1.0).unwrap();
    // The shell's loop: a frame on a tick only when one is wanted; the
    // fuel of every frame it ran.
    let ticks = |rt: &mut Runtime, n: usize| -> Vec<u64> {
        let mut fuel = Vec::new();
        for _ in 0..n {
            if rt.wants_frame() {
                rt.frame().unwrap();
                fuel.push(rt.last_frame().fuel);
            }
        }
        fuel
    };
    assert_eq!(ticks(&mut rt, 1).len(), 1, "the first frame after init");
    assert!(rt.last_frame().fuel > 1000, "a frame costs fuel");
    let frames = rt.frames();
    assert!(ticks(&mut rt, 1000).is_empty(), "idle: never entered");
    assert_eq!(rt.frames(), frames, "no vy_frame, so no fuel");

    assert!(
        !rt.event(200, 1, 0, 0, 0).unwrap(),
        "the event asks for nothing"
    );
    assert!(ticks(&mut rt, 10).is_empty());
    // A resize wants one frame; that frame starts the animation.
    rt.resize(120, 100, 1.0).unwrap();
    let fuel = ticks(&mut rt, 100);
    assert_eq!(fuel.len(), 100, "animating: a frame on every tick");
    assert!(fuel.iter().all(|&f| f > 1000));

    rt.event(200, 0, 0, 0, 0).unwrap();
    assert_eq!(ticks(&mut rt, 100).len(), 1, "the frame already asked for");
    let frames = rt.frames();
    assert!(ticks(&mut rt, 1000).is_empty(), "idle again");
    assert_eq!(rt.frames(), frames);
}

/// SPEC-5.3.1, SPEC-2.1.4: a call without its capability returns E_DENIED, is logged,
/// and the module keeps running.
#[test]
fn spec_5_3_1_denied_call_is_harmless() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "fetch_begin" (func $fetch_begin (param i32 i32 i32 i32 i32) (result i32)))
            (import "vy" "state_put" (func $state_put (param i32 i32 i32 i32) (result i32)))
            (import "vy" "clipboard_read" (func $clipboard_read (param i32 i32) (result i32)))
            (import "vy" "navigate" (func $navigate (param i32 i32 i32) (result i32)))
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "vy://example.test/")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $sum i32)
                (local.set $sum (call $fetch_begin (i32.const 0) (i32.const 0) (i32.const 18) (i32.const 0) (i32.const 0)))
                (local.set $sum (i32.add (local.get $sum) (call $state_put (i32.const 0) (i32.const 1) (i32.const 0) (i32.const 1))))
                (local.set $sum (i32.add (local.get $sum) (call $clipboard_read (i32.const 0) (i32.const 16))))
                (drop (call $navigate (i32.const 0) (i32.const 18) (i32.const 0)))
                (drop (call $dl_begin))
                (drop (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const 0)))
                (drop (call $dl_end))
                local.get $sum)
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    for _ in 0..2 {
        let dl = rt.frame_with_dt(16).unwrap().to_vec();
        assert_eq!(dl.len(), 26, "the frame still produced its display list");
        assert_eq!(rt.last_frame().ops_reported, 3 * err::E_DENIED);
    }
    let denied: Vec<String> = host_logs(&rt)
        .into_iter()
        .filter(|m| m.contains("E_DENIED"))
        .collect();
    assert_eq!(denied.len(), 2 * 4, "{denied:?}");
    assert!(denied.iter().any(|m| m.starts_with("fetch_begin:")));
    assert!(denied.iter().any(|m| m.starts_with("state_put:")));
    assert!(denied.iter().any(|m| m.starts_with("clipboard_read:")));
    assert!(denied.iter().any(|m| m.starts_with("navigate:")));
    assert!(!rt.is_suspended());
    assert_eq!(rt.exit_code(), None);
}

/// A module driven by `vy_event`: kind 200 calls `fetch_begin` with URL
/// `a` (0 the listed API, 1 a foreign origin, 2 not https) and returns
/// the result; 201 returns `fetch_poll(a)`; 202 returns `fetch_read(a,
/// 2048, b)`; 203 returns `fetch_cancel(a)`; 204 calls `fetch_begin` on
/// the listed API with method `a` and returns the result. Every
/// `FETCH_DONE` is recorded as three `i32`s at 4096; kind 100 returns
/// field `a` of the records, 101 clears them, 102 returns the count.
/// `FETCH_DONE` answers 1.
fn fetch_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "fetch_begin" (func $fetch_begin (param i32 i32 i32 i32 i32) (result i32)))
            (import "vy" "fetch_poll" (func $fetch_poll (param i32) (result i32)))
            (import "vy" "fetch_read" (func $fetch_read (param i32 i32 i32) (result i32)))
            (import "vy" "fetch_cancel" (func $fetch_cancel (param i32) (result i32)))
            (memory (export "memory") 1)
            (global $n (mut i32) (i32.const 0))
            (data (i32.const 0) "https://chat.example/api/messages")
            (data (i32.const 64) "https://evil.example/x")
            (data (i32.const 128) "ftp://x")
            (data (i32.const 256) "{{\"text\":\"hej\"}}")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func $begin (param $which i32) (result i32)
                (if (i32.eq (local.get $which) (i32.const 1)) (then
                    (return (call $fetch_begin (i32.const 1) (i32.const 64) (i32.const 22) (i32.const 256) (i32.const 14)))))
                (if (i32.eq (local.get $which) (i32.const 2)) (then
                    (return (call $fetch_begin (i32.const 1) (i32.const 128) (i32.const 7) (i32.const 256) (i32.const 14)))))
                (call $fetch_begin (i32.const 1) (i32.const 0) (i32.const 33) (i32.const 256) (i32.const 14)))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $p i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then (return (call $begin (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 201)) (then (return (call $fetch_poll (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 202)) (then
                    (return (call $fetch_read (local.get 1) (i32.const 2048) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 203)) (then (return (call $fetch_cancel (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 204)) (then
                    (return (call $fetch_begin (local.get 1) (i32.const 0) (i32.const 33) (i32.const 256) (i32.const 14)))))
                (if (i32.eq (local.get 0) (i32.const 100)) (then
                    (return (i32.load (i32.add (i32.const 4096) (i32.mul (local.get 1) (i32.const 4)))))))
                (if (i32.eq (local.get 0) (i32.const 101)) (then
                    (global.set $n (i32.const 0))
                    (return (i32.const 0))))
                (if (i32.eq (local.get 0) (i32.const 102)) (then (return (global.get $n))))
                (if (i32.eq (local.get 0) (i32.const 20)) (then
                    (local.set $p (i32.add (i32.const 4096) (i32.mul (global.get $n) (i32.const 12))))
                    (i32.store (local.get $p) (local.get 1))
                    (i32.store (i32.add (local.get $p) (i32.const 4)) (local.get 2))
                    (i32.store (i32.add (local.get $p) (i32.const 8)) (local.get 3))
                    (global.set $n (i32.add (global.get $n) (i32.const 1)))
                    (return (i32.const 1))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// The `FETCH_DONE` events `fetch_module` recorded since the last call, as
/// `(req_id, status, bytes)`.
fn fetch_done_events(rt: &mut Runtime) -> Vec<(i32, i32, i32)> {
    rt.event(102, 0, 0, 0, 0).unwrap();
    let n = rt.last_event_result();
    let field = |rt: &mut Runtime, i: i32| {
        rt.event(100, i, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    let out = (0..n)
        .map(|i| (field(rt, i * 3), field(rt, i * 3 + 1), field(rt, i * 3 + 2)))
        .collect();
    rt.event(101, 0, 0, 0, 0).unwrap();
    out
}

fn fetch_runtime(canned: Vec<CannedResponse>, origins: &[&str]) -> Runtime {
    let bytes = fetch_module();
    let opts = Options {
        capabilities: Capabilities::from_names(["net"]).unwrap(),
        fetch: canned,
        net_origins: origins.iter().map(|o| o.to_string()).collect(),
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    rt
}

const API: &str = "https://chat.example/api/messages";

/// SPEC-5.2.7, SPEC-A.2.1: the host buffers the whole response before
/// `FETCH_DONE`, which carries the status and the body's length;
/// `fetch_read` copies the buffered body in order and returns 0 only at
/// its end, which closes the request and frees the body; `fetch_cancel`
/// closes it early; a request is not readable before its `FETCH_DONE`;
/// the 65th open request is `E_RATE`; a body over 64 MB is `E_TOO_LARGE`
/// in `FETCH_DONE` with no body; `fetch_poll` is 0 until `FETCH_DONE`.
#[test]
fn spec_5_2_7_fetch_read_zero_only_at_end() {
    let canned = CannedResponse {
        url: API.into(),
        status: 200,
        body: b"hello world!".to_vec(),
    };
    let mut rt = fetch_runtime(vec![canned.clone()], &["https://chat.example"]);
    let call = |rt: &mut Runtime, kind: i32, a: i32, b: i32| {
        rt.event(kind, a, b, 0, 0).unwrap();
        rt.last_event_result()
    };
    assert_eq!(call(&mut rt, 200, 0, 0), 1, "first request id");
    assert_eq!((rt.open_fetches(), rt.pending_fetches()), (1, 1));
    assert_eq!(call(&mut rt, 201, 1, 0), 0, "poll: on its way");
    assert_eq!(
        call(&mut rt, 202, 1, 64),
        err::E_ARG,
        "not readable before FETCH_DONE"
    );
    assert_eq!(fetch_done_events(&mut rt), vec![]);

    assert_eq!(rt.fetch_done().unwrap(), Some(true), "the module redraws");
    assert_eq!(fetch_done_events(&mut rt), vec![(1, 200, 12)]);
    assert_eq!((rt.open_fetches(), rt.pending_fetches()), (1, 0));
    assert_eq!(call(&mut rt, 201, 1, 0), 1, "poll: body available");
    assert_eq!(rt.fetch_done().unwrap(), None, "nothing else waiting");

    assert_eq!(call(&mut rt, 202, 1, 5), 5);
    assert_eq!(rt.read_memory(2048, 5), b"hello");
    assert_eq!(call(&mut rt, 202, 1, 5), 5);
    assert_eq!(rt.read_memory(2048, 5), b" worl");
    assert_eq!(call(&mut rt, 202, 1, 5), 2, "the rest, not a full chunk");
    assert_eq!(rt.read_memory(2048, 2), b"d!");
    assert_eq!(rt.open_fetches(), 1, "still open until the 0");
    assert_eq!(call(&mut rt, 202, 1, 5), 0, "the end");
    assert_eq!(rt.open_fetches(), 0, "closed and freed by the 0");
    assert_eq!(call(&mut rt, 202, 1, 5), err::E_ARG, "no such request now");
    assert_eq!(call(&mut rt, 203, 1, 0), err::E_ARG);
    assert_eq!(
        call(&mut rt, 201, 1, 0),
        err::E_ARG,
        "poll: 0 pending, 1 done, else a negative code"
    );
    assert_eq!(call(&mut rt, 202, 1, 0), err::E_ARG, "max must be positive");

    // Cancel before FETCH_DONE: nothing is delivered for it afterwards.
    assert_eq!(call(&mut rt, 200, 0, 0), 2);
    assert_eq!(call(&mut rt, 203, 2, 0), err::OK);
    assert_eq!(rt.open_fetches(), 0);
    assert_eq!(rt.fetch_done().unwrap(), None);
    assert_eq!(fetch_done_events(&mut rt), vec![]);

    // 64 open requests at once; the 65th is E_RATE (SPEC-9.3.1).
    for i in 0..limits::MAX_OPEN_FETCHES as i32 {
        assert_eq!(call(&mut rt, 200, 0, 0), 3 + i);
    }
    assert_eq!(call(&mut rt, 200, 0, 0), err::E_RATE);
    assert_eq!(call(&mut rt, 203, 3, 0), err::OK, "closing one makes room");
    assert_eq!(
        call(&mut rt, 200, 0, 0),
        3 + limits::MAX_OPEN_FETCHES as i32
    );
    assert!(host_logs(&rt).iter().any(|l| l == "fetch_begin: E_RATE"));

    // FETCH_DONE goes to the oldest waiting request first.
    assert_eq!(rt.fetch_done().unwrap(), Some(true));
    assert_eq!(fetch_done_events(&mut rt), vec![(4, 200, 12)]);

    // A body over 64 MB: E_TOO_LARGE, no body, request closed.
    let huge = CannedResponse {
        url: API.into(),
        status: 200,
        body: vec![0; limits::MAX_FETCH_RESPONSE_BYTES as usize + 1],
    };
    let mut rt = fetch_runtime(vec![huge], &["https://chat.example"]);
    assert_eq!(call(&mut rt, 200, 0, 0), 1);
    assert_eq!(rt.fetch_done().unwrap(), Some(true));
    assert_eq!(fetch_done_events(&mut rt), vec![(1, err::E_TOO_LARGE, 0)]);
    assert_eq!(rt.open_fetches(), 0);
    assert_eq!(call(&mut rt, 202, 1, 5), err::E_ARG);
    assert!(host_logs(&rt)
        .iter()
        .any(|l| l.starts_with("fetch 1: E_TOO_LARGE")));

    // An empty body: the first read is already the end.
    let empty = CannedResponse {
        url: API.into(),
        status: 204,
        body: Vec::new(),
    };
    let mut rt = fetch_runtime(vec![empty], &["https://chat.example"]);
    assert_eq!(call(&mut rt, 200, 0, 0), 1);
    rt.fetch_done().unwrap();
    assert_eq!(fetch_done_events(&mut rt), vec![(1, 204, 0)]);
    assert_eq!(call(&mut rt, 202, 1, 5), 0);
    assert_eq!(rt.open_fetches(), 0);
}

/// SPEC-5.2.8, SPEC-9.5.1: `fetch_begin` to an origin the manifest does
/// not list is `E_ORIGIN` with no request made, even with a canned
/// response for it; origins compare as scheme, host and port; a URL that
/// is neither `https://` nor `http://` to loopback is `E_ARG`; a list
/// without an origin `origin_of` accepts (empty, or only `vy://` entries,
/// `http://` to a remote host or a bare host) admits no origin, so `net`
/// granted for such a manifest reaches nothing (SPEC-8.2.2, SPEC-8.2.3).
/// Plain http to a listed loopback origin is SPEC-7.1.3's test.
#[test]
fn spec_5_2_8_origin_gate() {
    let canned = |url: &str| CannedResponse {
        url: url.into(),
        status: 200,
        body: b"ok".to_vec(),
    };
    let responses = vec![canned(API), canned("https://evil.example/x")];
    let call = |rt: &mut Runtime, which: i32| {
        rt.event(200, which, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    let mut rt = fetch_runtime(responses.clone(), &["https://chat.example"]);
    assert_eq!(call(&mut rt, 0), 1, "listed origin");
    assert_eq!(call(&mut rt, 1), err::E_ORIGIN, "foreign origin");
    assert_eq!(rt.open_fetches(), 1, "no request was made for it");
    assert!(host_logs(&rt)
        .iter()
        .any(|l| l.starts_with("fetch_begin: E_ORIGIN (https://evil.example")));
    assert_eq!(
        call(&mut rt, 2),
        err::E_ARG,
        "ftp:// is not a fetchable URL"
    );

    let mut rt = fetch_runtime(
        responses.clone(),
        &["https://CHAT.example:443/ignored/path"],
    );
    assert_eq!(
        call(&mut rt, 0),
        err::E_ORIGIN,
        "the port is part of the origin"
    );
    let mut rt = fetch_runtime(responses.clone(), &["https://Chat.Example"]);
    assert_eq!(call(&mut rt, 0), 1, "hosts compare case-insensitively");
    // A list that names no https:// origin admits none: empty (no
    // manifest, or `"origins": []`), or only entries a request cannot go
    // to. The manifest allows `vy://` and `http://` origins (SPEC-8.2.1);
    // they never open the gate for `https://` requests.
    for origins in [
        &[][..],
        &["vy://chat.example", "http://chat.example", "chat.example"][..],
    ] {
        let mut rt = fetch_runtime(responses.clone(), origins);
        assert_eq!(call(&mut rt, 0), err::E_ORIGIN, "{origins:?}");
        assert_eq!(call(&mut rt, 1), err::E_ORIGIN, "{origins:?}");
        assert_eq!(rt.open_fetches(), 0, "{origins:?}: no request made");
        assert!(host_logs(&rt)
            .iter()
            .any(|l| l
                .contains("the manifest names no https:// or loopback http:// origin under net")));
    }

    assert_eq!(
        origin_of("https://Chat.example:8443/a?b#c").as_deref(),
        Some("https://chat.example:8443")
    );
    assert_eq!(
        origin_of("https://chat.example").as_deref(),
        Some("https://chat.example")
    );
    assert_eq!(origin_of("http://chat.example/"), None);
    assert_eq!(origin_of("https:///x"), None);
}

/// SPEC-5.2.7: `method` is 0 GET, 1 POST, 2 PUT or 3 DELETE; any other
/// value is `E_ARG`, logged, and no request is opened. The capability gate
/// still comes first (SPEC-5.3.1).
#[test]
fn spec_5_2_7_fetch_method_values() {
    let canned = CannedResponse {
        url: API.into(),
        status: 200,
        body: b"ok".to_vec(),
    };
    let mut rt = fetch_runtime(vec![canned], &["https://chat.example"]);
    let begin = |rt: &mut Runtime, method: i32| {
        rt.event(204, method, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    for (m, id) in [
        (vy_abi::method::GET, 1),
        (vy_abi::method::POST, 2),
        (vy_abi::method::PUT, 3),
        (vy_abi::method::DELETE, 4),
    ] {
        assert_eq!(begin(&mut rt, m), id, "method {m} opens a request");
    }
    assert_eq!(rt.open_fetches(), 4);
    for bad in [4, -1, 7, i32::MAX] {
        assert_eq!(begin(&mut rt, bad), err::E_ARG, "method {bad}");
    }
    assert_eq!(rt.open_fetches(), 4, "a refused method opens nothing");
    let refused: Vec<String> = host_logs(&rt)
        .into_iter()
        .filter(|l| l.starts_with("fetch_begin: E_ARG (method"))
        .collect();
    assert_eq!(refused.len(), 4, "{refused:?}");
    assert!(refused[0].contains("method 4 is not 0 GET, 1 POST, 2 PUT or 3 DELETE"));

    // Without `net` the method is never looked at: E_DENIED (SPEC-5.3.1).
    let bytes = fetch_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    assert_eq!(begin(&mut rt, 99), err::E_DENIED);
}

/// SPEC-5.2.1: `log.level` is 0 debug, 1 info, 2 warn, 3 error; the host
/// records any other value as 3 and the call still succeeds.
#[test]
fn spec_5_2_1_log_level_clamps() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "lvl")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (call $log (local.get 0) (i32.const 0) (i32.const 3)))
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    for lvl in [0, 1, 2, 3, 4, -1, 1000] {
        rt.frame_with_dt(lvl).unwrap();
        assert_eq!(rt.last_frame().ops_reported, err::OK, "level {lvl}");
    }
    let levels: Vec<i32> = rt
        .logs()
        .iter()
        .filter(|l| l.source == LogSource::Module)
        .map(|l| l.level)
        .collect();
    assert_eq!(levels, [0, 1, 2, 3, 3, 3, 3]);
    assert_eq!(vy_abi::level::name(levels[4]), "error");
    assert!(host_logs(&rt).is_empty(), "nothing was refused");
}

fn budget_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "budget")
            (data (i32.const 16) "suspend")
            (data (i32.const 32) "final")
            {INIT_OK}
            ;; Spin dt_ms times; -1 spins until the hard limit.
            (func (export "vy_frame") (param i32) (result i32)
                (local $i i32)
                (local.set $i (local.get 0))
                (block (loop
                    (br_if 1 (i32.eqz (local.get $i)))
                    (local.set $i (i32.sub (local.get $i) (i32.const 1)))
                    (br 0)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 31)) (then
                    (drop (call $log (i32.const 0) (i32.const 0) (i32.const 6)))
                    (if (i32.eq (local.get 3) (i32.const 1)) (then
                        (drop (call $log (i32.const 0) (i32.const 32) (i32.const 5)))))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32)
                (drop (call $log (i32.const 0) (i32.const 16) (i32.const 7)))
                i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-5.3.3, SPEC-9.3.1: two frames over 8 ms of logical time in a row yield KIND_BUDGET
/// and then a forced vy_suspend; a frame within budget resets the streak.
#[test]
fn spec_5_3_3_frame_budget() {
    // Soft breach: more than FRAME_BUDGET_FUEL but under the hard limit.
    let slow = 3_000_000;
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.last_frame().over_budget);
    assert!(rt.last_frame().fuel < FRAME_BUDGET_FUEL);

    rt.frame_with_dt(slow).unwrap();
    assert!(rt.last_frame().over_budget, "{:?}", rt.last_frame());
    assert_eq!(module_logs(&rt), vec!["budget"], "first breach: a warning");
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.last_frame().over_budget);
    rt.frame_with_dt(slow).unwrap();
    assert_eq!(
        module_logs(&rt),
        vec!["budget", "budget"],
        "streak was reset"
    );
    assert!(!rt.is_suspended());

    rt.frame_with_dt(slow).unwrap();
    assert_eq!(
        module_logs(&rt),
        vec!["budget", "budget", "budget", "final", "suspend"],
        "second consecutive breach: final warning then forced suspend"
    );
    assert!(rt.is_suspended());
    assert!(matches!(rt.frame_with_dt(0), Err(Error::Suspended)));

    // A forced breach (the conformance suite's simulation) takes the same
    // path: warning, then final warning and suspend on the second in a row.
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.force_budget_breach();
    rt.frame_with_dt(0).unwrap();
    assert!(rt.last_frame().over_budget);
    assert!(rt.last_frame().fuel < FRAME_BUDGET_FUEL, "it cost nothing");
    assert_eq!(module_logs(&rt), vec!["budget"]);
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.last_frame().over_budget, "one frame only");
    rt.force_budget_breach();
    rt.frame_with_dt(0).unwrap();
    rt.force_budget_breach();
    rt.frame_with_dt(0).unwrap();
    assert!(rt.is_suspended());
    assert_eq!(
        module_logs(&rt),
        vec!["budget", "budget", "budget", "final", "suspend"]
    );

    // Hard limit: the frame is aborted and counts as a breach.
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    let e = rt.frame_with_dt(-1).unwrap_err();
    assert!(
        matches!(e, Error::OverBudget { used_ms } if used_ms >= 8 * 8),
        "{e}"
    );
    assert_eq!(module_logs(&rt), vec!["budget"]);
    assert!(matches!(
        rt.frame_with_dt(-1),
        Err(Error::OverBudget { .. })
    ));
    assert!(rt.is_suspended());
    assert_eq!(
        module_logs(&rt),
        vec!["budget", "budget", "final", "suspend"]
    );
}

/// SPEC-5.3.3: a frame whose rasterization the host had to cut short is a
/// budget breach like a slow `vy_frame`: logged, `KIND_BUDGET` with `c = 0`
/// and `a` past 8, counted in the same streak so a second one in a row is
/// the final warning and a forced `vy_suspend`, and a frame within both
/// budgets resets the streak. A finished rasterization changes nothing, a
/// frame that already breached by fuel is not counted twice, and nothing
/// reaches a suspended module.
#[test]
fn spec_5_3_3_truncated_raster_is_a_budget_breach() {
    let truncated = |units: u64| RasterReport {
        truncated: true,
        ops_done: 65,
        units,
        budget: 1 << 26,
    };
    let finished = RasterReport {
        truncated: false,
        ops_done: 10,
        units: 1000,
        budget: 1 << 26,
    };
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    rt.raster_report(&finished).unwrap();
    assert!(!rt.last_frame().over_budget);
    assert!(module_logs(&rt).is_empty(), "a finished frame is no breach");

    rt.frame_with_dt(0).unwrap();
    rt.raster_report(&truncated(1 << 26)).unwrap();
    assert!(rt.last_frame().over_budget);
    assert_eq!(module_logs(&rt), vec!["budget"], "first breach: a warning");
    assert!(host_logs(&rt)
        .iter()
        .any(|l| l
            .starts_with("rasterization stopped after 65 ops at 67108864 of 67108864 work units")));
    assert!(!rt.is_suspended());

    // Within budget in between: the streak starts over.
    rt.frame_with_dt(0).unwrap();
    rt.raster_report(&finished).unwrap();
    rt.frame_with_dt(0).unwrap();
    rt.raster_report(&truncated(1 << 26)).unwrap();
    assert_eq!(module_logs(&rt), vec!["budget", "budget"]);
    assert!(!rt.is_suspended());

    // Two in a row: final warning and forced suspend; a report after that
    // is logged but delivered to nobody.
    rt.frame_with_dt(0).unwrap();
    rt.raster_report(&truncated(3 << 26)).unwrap();
    assert_eq!(
        module_logs(&rt),
        vec!["budget", "budget", "budget", "final", "suspend"]
    );
    assert!(rt.is_suspended());
    rt.raster_report(&truncated(1)).unwrap();
    assert_eq!(module_logs(&rt).len(), 5);

    // Fuel and raster breaches share the streak: a slow frame whose list
    // was also cut short counts once, and the next truncated one suspends.
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(3_000_000).unwrap();
    assert!(rt.last_frame().over_budget);
    rt.raster_report(&truncated(1 << 26)).unwrap();
    assert_eq!(module_logs(&rt), vec!["budget"], "counted once");
    rt.frame_with_dt(0).unwrap();
    rt.raster_report(&truncated(1 << 26)).unwrap();
    assert!(rt.is_suspended());
    assert_eq!(
        module_logs(&rt),
        vec!["budget", "budget", "final", "suspend"]
    );
}

/// A module whose frame does `dt_ms` text measurements of 64 KB each when
/// `dt_ms > 0`, and asks `random` for `-dt_ms` bytes when `dt_ms < 0`. Both
/// are a few wasm instructions; all the work is in the host.
fn host_work_module() -> Vec<u8> {
    let text = "a".repeat(limits::MAX_TEXT_BYTES as usize);
    wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "text_style" (func $text_style (param i32 f32 i32 i32) (result i32)))
            (import "vy" "text_measure" (func $text_measure (param i32 f32 i32 i32) (result i64)))
            (import "vy" "random" (func $random (param i32 i32) (result i32)))
            ;; page 0: the text; page 1: the log message; pages 2..: random
            (memory (export "memory") 34)
            (global $style (mut i32) (i32.const 0))
            (data (i32.const 0) "{text}")
            (data (i32.const 65536) "budget")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $style (call $text_style (i32.const -1) (f32.const 16) (i32.const 400) (i32.const 0)))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (local $i i32)
                (if (i32.lt_s (local.get 0) (i32.const 0)) (then
                    (drop (call $random (i32.const 131072) (i32.sub (i32.const 0) (local.get 0))))
                    (return (i32.const 0))))
                (local.set $i (local.get 0))
                (block (loop
                    (br_if 1 (i32.eqz (local.get $i)))
                    (drop (call $text_measure (global.get $style) (f32.const 0) (i32.const 0) (i32.const {len})))
                    (local.set $i (i32.sub (local.get $i) (i32.const 1)))
                    (br 0)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 31)) (then
                    (drop (call $log (i32.const 0) (i32.const 65536) (i32.const 6)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        len = limits::MAX_TEXT_BYTES,
    ))
}

/// A module that draws, in frame `n`: nothing (0), a rectangle (1), a
/// path of four commands (2), the text "Vy-sida" (3), all three (4), or a
/// clip pushed and popped (5), between `dl_begin` and `dl_end`.
fn charged_drawing_module() -> Vec<u8> {
    // move, line, line, close: 9 bytes each (SPEC-C.1.2).
    let mut path = Vec::new();
    for (op, x, y) in [
        (0u8, 1.0f32, 1.0f32),
        (1, 9.0, 1.0),
        (1, 5.0, 8.0),
        (3, 0.0, 0.0),
    ] {
        path.push(op);
        path.extend_from_slice(&x.to_le_bytes());
        path.extend_from_slice(&y.to_le_bytes());
    }
    let path: String = path.iter().map(|b| format!("\\{b:02x}")).collect();
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_path" (func $dl_path (param i32 i32 i32 f32) (result i32)))
            (import "vy" "dl_text" (func $dl_text (param f32 f32 f32 i32 i32 i32) (result i64)))
            (import "vy" "text_style" (func $text_style (param i32 f32 i32 i32) (result i32)))
            (import "vy" "dl_clip_push" (func $dl_clip_push (param f32 f32 f32 f32 f32) (result i32)))
            (import "vy" "dl_clip_pop" (func $dl_clip_pop (result i32)))
            (memory (export "memory") 1)
            (global $style (mut i32) (i32.const 0))
            (data (i32.const 0) "{path}")
            (data (i32.const 64) "Vy-sida")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $style (call $text_style (i32.const -1) (f32.const 16) (i32.const 400) (i32.const 0)))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (if (i32.or (i32.eq (local.get 0) (i32.const 1)) (i32.eq (local.get 0) (i32.const 4))) (then
                    (drop (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 4) (f32.const 4) (f32.const 0) (i32.const -1)))))
                (if (i32.or (i32.eq (local.get 0) (i32.const 2)) (i32.eq (local.get 0) (i32.const 4))) (then
                    (drop (call $dl_path (i32.const 0) (i32.const 36) (i32.const -1) (f32.const 0)))))
                (if (i32.or (i32.eq (local.get 0) (i32.const 3)) (i32.eq (local.get 0) (i32.const 4))) (then
                    (drop (call $dl_text (f32.const 0) (f32.const 0) (f32.const 0) (global.get $style) (i32.const 64) (i32.const 7)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then
                    (drop (call $dl_clip_push (f32.const 0) (f32.const 0) (f32.const 4) (f32.const 4) (f32.const 1)))
                    (drop (call $dl_clip_pop))))
                (drop (call $dl_end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-5.3.3: what drawing costs. Every byte a `dl_*` call reads from the
/// module or writes to the display list is charged at
/// `FUEL_PER_DRAW_BYTE`, a quarter of `FUEL_PER_HOST_BYTE`: the `END` of
/// every list, a `RECT`'s 25 bytes, a `PATH`'s commands as read (36) and
/// as written (11 + 36), a clip's push and pop. Text that `dl_text`
/// shapes is host work at the full rate; only its `TEXT` op (17 bytes and
/// the text) is drawing.
#[test]
fn spec_5_3_3_drawing_costs_a_quarter() {
    assert_eq!(FUEL_PER_HOST_BYTE, 4 * FUEL_PER_DRAW_BYTE);
    let mut rt = load(&charged_drawing_module());
    rt.init(64, 64, 1.0).unwrap();
    let mut charged = |n: i32| {
        rt.frame_with_dt(n).unwrap();
        assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
        rt.last_frame().host_fuel
    };
    let (end, rect, path, text) = (1, 25, 36 + 11 + 36, 17 + 7);
    assert_eq!(charged(0), end * FUEL_PER_DRAW_BYTE, "END");
    assert_eq!(charged(1), (rect + end) * FUEL_PER_DRAW_BYTE, "RECT");
    assert_eq!(charged(2), (path + end) * FUEL_PER_DRAW_BYTE, "PATH");
    assert_eq!(
        charged(3),
        7 * FUEL_PER_HOST_BYTE + (text + end) * FUEL_PER_DRAW_BYTE,
        "TEXT: shaped at the host rate, the op at the draw rate"
    );
    assert_eq!(
        charged(4),
        7 * FUEL_PER_HOST_BYTE + (rect + path + text + end) * FUEL_PER_DRAW_BYTE,
        "all three"
    );
    // The clip's ops, as `vy_dl` writes them.
    let clip = {
        let mut dl = vy_dl::DisplayList::new();
        dl.begin().unwrap();
        dl.clip_push(0.0, 0.0, 4.0, 4.0, 1.0).unwrap();
        dl.clip_pop().unwrap();
        dl.bytes().len() as u64
    };
    assert!(clip > 2, "{clip}");
    assert_eq!(
        charged(5),
        (clip + end) * FUEL_PER_DRAW_BYTE,
        "CLIP_PUSH, CLIP_POP"
    );
    // The path here is a triangle: 664 fuel of host work, where it cost
    // 2 656. A four-cornered face as `dockor` and `hopp` send one (five
    // commands: 45 bytes in, 56 out) is 808, where it was 3 232.
    assert_eq!(path * FUEL_PER_DRAW_BYTE, 664);
    assert_eq!((45 + 56) * FUEL_PER_DRAW_BYTE, 808);
}

/// SPEC-5.3.3, SPEC-9.3.1: host work inside imports is charged to the frame
/// budget at FUEL_PER_HOST_BYTE, so a frame of a few wasm instructions that
/// shapes four 64 KB runs breaches the 8 ms budget and gets KIND_BUDGET; a
/// large enough charge exhausts the hard limit and aborts the frame. The
/// display list's bytes are a quarter of the price (`FUEL_PER_DRAW_BYTE`):
/// what is charged for drawing is in `spec_5_3_3_drawing_costs_a_quarter`.
#[test]
fn spec_5_3_3_host_work_costs_fuel() {
    let per_measure = u64::from(limits::MAX_TEXT_BYTES) * FUEL_PER_HOST_BYTE;
    let over = (FRAME_BUDGET_FUEL / per_measure + 1) as i32;
    assert_eq!(over, 4, "the documented example: four 64 KB runs");

    let mut rt = load(&host_work_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(1).unwrap();
    let one = rt.last_frame();
    assert!(!one.over_budget, "{one:?}");
    assert_eq!(
        one.host_fuel, per_measure,
        "exactly len * FUEL_PER_HOST_BYTE"
    );
    assert!(one.fuel >= one.host_fuel, "host fuel is part of the total");
    assert!(
        one.fuel - one.host_fuel < 10_000,
        "the wasm side is cheap: {one:?}"
    );

    rt.frame_with_dt(over).unwrap();
    let four = rt.last_frame();
    assert!(four.over_budget, "{four:?}");
    assert_eq!(four.host_fuel, u64::from(over as u32) * per_measure);
    assert_eq!(module_logs(&rt), vec!["budget"], "KIND_BUDGET delivered");
    rt.frame_with_dt(over).unwrap();
    assert!(
        rt.is_suspended(),
        "second consecutive breach: forced suspend"
    );

    // The hard limit: 2 MB of random bytes is 64 M fuel, so the instruction
    // after the import traps with OutOfFuel and the frame is aborted.
    let bytes = (CALL_HARD_LIMIT_FUEL / FUEL_PER_HOST_BYTE) as i32;
    let mut rt = load(&host_work_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(-(bytes / 16)).unwrap();
    assert!(!rt.last_frame().over_budget, "{:?}", rt.last_frame());
    assert_eq!(rt.last_frame().host_fuel, CALL_HARD_LIMIT_FUEL / 16);
    let r = rt.frame_with_dt(-bytes).map(|_| ());
    assert!(
        matches!(r, Err(Error::OverBudget { .. })),
        "{r:?} {:?}",
        rt.last_frame()
    );
    assert_eq!(module_logs(&rt), vec!["budget"]);
}

/// SPEC-5.3.4, SPEC-4.2.1: the host never calls the module outside the six exports.
/// Structurally: `Runtime` wraps exactly those six, a module exporting more is
/// refused before it is compiled, and an import never re-enters the module.
#[test]
fn spec_5_3_4_no_callbacks() {
    let extra = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_tick"))
            {STUBS})"#
    ));
    match Runtime::load(&extra, &sha256(&extra), Options::default()) {
        Err(Error::Abi(report)) => assert!(
            report
                .problems
                .iter()
                .any(|p| p.contains("extra function export vy_tick")),
            "{report}"
        ),
        other => panic!("expected ABI rejection, got {:?}", other.map(|_| ())),
    }
    assert_eq!(vy_abi::EXPORTS.len(), 6);

    // request_frame inside vy_frame does not re-enter vy_frame: one call, one frame.
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "request_frame" (func $request_frame))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (call $request_frame) (call $request_frame)
                i32.const 7)
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.frames(), 1);
    assert_eq!(rt.now_ms(), host::HEADLESS_FRAME_MS);
    assert!(rt.wants_frame());
}

fn drawing_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_text" (func $dl_text (param f32 f32 f32 i32 i32 i32) (result i64)))
            (import "vy" "text_style" (func $text_style (param i32 f32 i32 i32) (result i32)))
            (import "vy" "random" (func $random (param i32 i32) (result i32)))
            (import "vy" "now_ms" (func $now_ms (result i64)))
            (memory (export "memory") 1)
            (global $style (mut i32) (i32.const 0))
            (data (i32.const 0) "Hej från Vy")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $style (call $text_style (i32.const -1) (f32.const 18) (i32.const 700) (i32.const 0x202020FF)))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $random (i32.const 64) (i32.const 4)))
                (drop (call $dl_begin))
                (drop (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 120) (f32.const 60) (f32.const 0) (i32.const 0xF0F0F0FF)))
                ;; a rectangle placed by the random source and the clock
                (drop (call $dl_rect
                    (f32.convert_i32_u (i32.rem_u (i32.load8_u (i32.const 64)) (i32.const 40)))
                    (f32.convert_i64_s (i64.rem_s (call $now_ms) (i64.const 40)))
                    (f32.const 10) (f32.const 10) (f32.const 2) (i32.const 0xFF0000FF)))
                (drop (call $dl_text (f32.const 4) (f32.const 30) (f32.const 110) (global.get $style) (i32.const 0) (i32.const 12)))
                (drop (call $dl_end))
                i32.const 3)
            {STUBS})"#
    ))
}

/// SPEC-2.1.5: same module, same input, same window gives the same display list and the
/// same pixels, byte for byte; time and randomness come from the host.
#[test]
fn spec_2_1_5_determinism() {
    let bytes = drawing_module();
    let run = || {
        let mut rt = load(&bytes);
        rt.init(120, 60, 1.0).unwrap();
        let mut dls = Vec::new();
        for _ in 0..3 {
            dls.push(rt.frame_with_dt(16).unwrap().to_vec());
        }
        let images = vy_render::ImageCache::from_bytes(Vec::new());
        let img = vy_render::render(&dls[2], 120, 60, 1.0, rt.text_engine_mut(), &images)
            .unwrap()
            .image;
        (dls, img.encode_png().unwrap())
    };
    let (a_dls, a_png) = run();
    let (b_dls, b_png) = run();
    assert_eq!(a_dls, b_dls, "display lists differ between runs");
    assert_eq!(a_png, b_png, "pixels differ between runs");
    assert_ne!(a_dls[0], a_dls[1], "the clock and random source do advance");
}

/// SPEC-2.1.5: a module cannot observe which CPU it runs on through floating
/// point. `inf - inf` yields the default NaN, whose sign bit differs between
/// x86_64 (0xFFC00000) and AArch64 (0x7FC00000); the engine canonicalises it.
/// The operands come from `dt_ms` so the compiler cannot fold the expression.
#[test]
fn spec_2_1_5_nan_is_canonical() {
    let bytes = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $inf f32)
                (local.set $inf (f32.div (f32.convert_i32_s (local.get 0)) (f32.const 0)))
                (i32.reinterpret_f32 (f32.sub (local.get $inf) (local.get $inf))))
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(1).unwrap();
    assert_eq!(
        rt.last_frame().ops_reported as u32,
        0x7FC0_0000,
        "NaN must be canonical regardless of host CPU"
    );
}

/// SPEC-2.1.5: relaxed SIMD instructions may give different results on
/// different CPUs, so a module using them is refused before it runs; the ABI
/// check and the engine agree.
#[test]
fn spec_2_1_5_relaxed_simd_refused() {
    let bytes = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (f32x4.relaxed_madd (v128.const i32x4 0 0 0 0) (v128.const i32x4 0 0 0 0) (v128.const i32x4 0 0 0 0)))
                i32.const 0)
            {STUBS})"#
    ));
    assert!(matches!(check_abi_bytes(&bytes), Err(Error::Invalid(_))));
    assert!(matches!(
        Runtime::load(&bytes, &sha256(&bytes), Options::default()),
        Err(Error::Invalid(_))
    ));
    // Plain SIMD is still fine: its semantics are fixed by the spec.
    let plain = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (i32x4.extract_lane 0 (i32x4.add (v128.const i32x4 1 0 0 0) (v128.const i32x4 2 0 0 0))))
            {STUBS})"#
    ));
    let mut rt = load(&plain);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.last_frame().ops_reported, 3);
}

/// SPEC-5.2.4, SPEC-5.2.5, SPEC-6.4.3: `dl_text` returns the laid-out width
/// × 100 in the high 32 bits and the height × 100 in the low ones, packed
/// exactly like `text_measure`; wrapping at `w` raises the height and
/// bounds the width, `w <= 0` wraps nothing, and a refused call is a
/// negative `i64`.
#[test]
fn spec_5_2_4_dl_text_size() {
    let bytes = wasm(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_text" (func $dl_text (param f32 f32 f32 i32 i32 i32) (result i64)))
            (import "vy" "text_style" (func $text_style (param i32 f32 i32 i32) (result i32)))
            (import "vy" "text_measure" (func $text_measure (param i32 f32 i32 i32) (result i64)))
            (memory (export "memory") 1)
            (global $style (mut i32) (i32.const 0))
            (global $last (mut i64) (i64.const 0))
            (data (i32.const 0) "ett två tre fyra fem sex sju åtta nio tio")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $style (call $text_style (i32.const -1) (f32.const 16) (i32.const 400) (i32.const 0)))
                i32.const 0)
            ;; dt_ms is the wrap width; -1 asks for a bad style. Returns the low half.
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (global.set $last (call $dl_text (f32.const 0) (f32.const 0) (f32.convert_i32_s (local.get 0))
                    (if (result i32) (i32.lt_s (local.get 0) (i32.const 0)) (then (i32.const 99)) (else (global.get $style)))
                    (i32.const 0) (i32.const 46)))
                (drop (call $dl_end))
                (i32.wrap_i64 (global.get $last)))
            ;; kind 0: low half of text_measure at width b; kind 1: high half of the
            ;; last dl_text; kind 2: 1 if the last dl_text was negative.
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 1)) (then
                    (return (i32.wrap_i64 (i64.shr_u (global.get $last) (i64.const 32))))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (return (i64.lt_s (global.get $last) (i64.const 0)))))
                (i32.wrap_i64 (call $text_measure (global.get $style) (f32.convert_i32_s (local.get 1)) (i32.const 0) (i32.const 46))))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    );
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(1000).unwrap();
    let one_line = rt.last_frame().ops_reported;
    assert_eq!(one_line, 2000, "16 px * 1.25 line height * 100");
    // The high half is the width: one line is wider than 100 px (the
    // width comes back through vy_event's result, which the host then
    // takes as a redraw request, SPEC-5.1.3).
    let r = rt.event(1, 0, 0, 0, 0);
    assert!(matches!(r, Ok(true)), "{r:?}");
    let wide_w = rt.last_event_result();
    assert!(wide_w > 100 * 100, "width x100: {wide_w}");
    assert!(!rt.event(2, 0, 0, 0, 0).unwrap(), "non-negative i64");

    rt.frame_with_dt(100).unwrap();
    let wrapped = rt.last_frame().ops_reported;
    assert!(wrapped > one_line, "{wrapped} > {one_line}");
    assert_eq!(wrapped % 2000, 0);
    rt.event(1, 0, 0, 0, 0).unwrap();
    let narrow_w = rt.last_event_result();
    assert!(
        narrow_w <= 100 * 100 && narrow_w > 0,
        "wrapped width x100: {narrow_w}"
    );
    let dl = rt.frame_with_dt(100).unwrap().to_vec();
    let ops = vy_dl::decode(&dl).unwrap();
    assert!(matches!(ops[0], vy_dl::Op::Text { max_w, .. } if max_w == 100.0));
    // text_measure's low 32 bits are the same height (SPEC-5.2.5); vy_event
    // here returns them, a value other than 0 or 1, which the host takes
    // as a redraw request (SPEC-5.1.3).
    assert!(rt.event(0, 100, 0, 0, 0).unwrap());
    let m = rt
        .text_engine_mut()
        .measure(1, 100.0, "ett två tre fyra fem sex sju åtta nio tio")
        .unwrap();
    assert_eq!(
        vy_render::pack_x100(m.w, m.h),
        ((i64::from(narrow_w)) << 32) | i64::from(wrapped)
    );

    // w <= 0: no wrapping, same as the wide layout (SPEC-6.4.3).
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.last_frame().ops_reported, one_line);
    rt.event(1, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), wide_w);

    // A refused call is the status code sign-extended to i64: negative as a whole.
    rt.frame_with_dt(-1).unwrap();
    assert_eq!(
        rt.last_frame().ops_reported,
        err::E_STYLE,
        "low half is the code"
    );
    assert!(
        rt.event(2, 0, 0, 0, 0).unwrap(),
        "the whole i64 is negative"
    );
    assert!(host_logs(&rt).contains(&"dl_text: E_STYLE".to_string()));
}

/// SPEC-4.2.4, SPEC-8.1.3: memory may not grow past memory_max.
#[test]
fn spec_4_2_4_memory_cap() {
    let bytes = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) (memory.grow (local.get 0)))
            {STUBS})"#
    ));
    let opts = Options {
        memory_max_pages: 4,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts.clone()).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    assert_eq!(rt.memory_pages(), 1);
    rt.frame_with_dt(2).unwrap();
    assert_eq!(rt.last_frame().ops_reported, 1, "grow returns the old size");
    assert_eq!(rt.memory_pages(), 3);
    rt.frame_with_dt(2).unwrap();
    assert_eq!(
        rt.last_frame().ops_reported,
        -1,
        "3 + 2 > 4 pages is refused"
    );
    assert_eq!(rt.memory_pages(), 3);
    rt.frame_with_dt(1).unwrap();
    assert_eq!(rt.memory_pages(), 4);
    rt.frame_with_dt(1).unwrap();
    assert_eq!(rt.last_frame().ops_reported, -1);
    assert_eq!(rt.memory_pages(), 4);

    // A module whose initial memory leaves no page to grow is refused before
    // it is compiled (SPEC-8.1.3): 8 initial pages need memory_max >= 9.
    let big = wasm(&format!(
        r#"(module (memory (export "memory") 8) {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0) {STUBS})"#
    ));
    assert!(matches!(
        Runtime::load(&big, &sha256(&big), opts),
        Err(Error::MemoryMax(4))
    ));
    for pages in [8, 9] {
        let opts = Options {
            memory_max_pages: pages,
            ..Options::default()
        };
        let r = Runtime::load(&big, &sha256(&big), opts).map(|_| ());
        assert_eq!(r.is_ok(), pages == 9, "memory_max {pages}: {r:?}");
    }
    for pages in [0, limits::MAX_MEMORY_PAGES + 1] {
        let opts = Options {
            memory_max_pages: pages,
            ..Options::default()
        };
        assert!(matches!(
            Runtime::load(&bytes, &sha256(&bytes), opts),
            Err(Error::MemoryMax(_))
        ));
    }
}

/// SPEC-9.3.1: the host enforces every per-tab limit of the sentence on
/// the page itself: memory stops at `memory_max`, a frame over 8 ms of
/// fuel is a budget breach and two in a row suspend the page, the 65th
/// open request is `E_RATE`, a minute of the page's clock carries at most
/// 256 MB of URLs, request bodies and response bodies (a request that does
/// not fit is `E_RATE` and never made, a response that does not fit is
/// `FETCH_DONE` with `E_RATE` and no body), and storage stops at
/// `quota_kb` with `E_QUOTA`. (0 CPU in the background is SPEC-13.3.2's
/// test in vy-shell; the main process holds the network limits again for
/// the tab it does not trust, `vy_shell::netlimit`.)
#[test]
fn spec_9_3_1_resource_limits() {
    let call = |rt: &mut Runtime, kind: i32, a: i32, b: i32| {
        rt.event(kind, a, b, 0, 0).unwrap();
        rt.last_event_result()
    };

    // Memory: four pages at most, however much the module asks for.
    let grow = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) (memory.grow (local.get 0)))
            {STUBS})"#
    ));
    let opts = Options {
        memory_max_pages: 4,
        ..Options::default()
    };
    let mut rt = Runtime::load(&grow, &sha256(&grow), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(100).unwrap();
    rt.frame_with_dt(3).unwrap();
    assert_eq!(rt.memory_pages(), 4);

    // CPU: 8 ms of fuel per frame; the second breach in a row suspends.
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(3_000_000).unwrap();
    assert!(rt.last_frame().over_budget);
    assert!(rt.last_frame().fuel > FRAME_BUDGET_FUEL);
    rt.frame_with_dt(3_000_000).unwrap();
    assert!(rt.is_suspended());

    // Network: 64 open requests, 256 MB a minute.
    let bytes = fetch_module();
    let opts = Options {
        capabilities: Capabilities::from_names(["net"]).unwrap(),
        net_origins: vec!["https://chat.example".into()],
        transport: Transport::External,
        clock: ClockSource::External,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    // Each request of `fetch_module` counts its URL and body.
    let per_request = (API.len() + br#"{"text":"hej"}"#.len()) as u64;
    let ids: Vec<i32> = (0..limits::MAX_OPEN_FETCHES)
        .map(|_| call(&mut rt, 200, 0, 0))
        .collect();
    assert!(ids.iter().all(|&id| id > 0));
    assert_eq!(
        call(&mut rt, 200, 0, 0),
        err::E_RATE,
        "the 65th open request"
    );
    let mut used = per_request * u64::from(limits::MAX_OPEN_FETCHES);
    let big = limits::MAX_FETCH_RESPONSE_BYTES as usize;
    for &id in &ids[..3] {
        assert_eq!(
            rt.fetch_complete(id, 200, vec![0; big]).unwrap(),
            Some(true)
        );
        assert_eq!(fetch_done_events(&mut rt), vec![(id, 200, big as i32)]);
        assert_eq!(call(&mut rt, 203, id, 0), err::OK, "cancel frees the body");
        used += big as u64;
    }
    // A fourth 64 MB body does not fit this minute: dropped, closed.
    let open = rt.open_fetches();
    assert_eq!(
        rt.fetch_complete(ids[3], 200, vec![0; big]).unwrap(),
        Some(true)
    );
    assert_eq!(fetch_done_events(&mut rt), vec![(ids[3], err::E_RATE, 0)]);
    assert_eq!(rt.open_fetches(), open - 1);
    assert!(host_logs(&rt)
        .iter()
        .any(|l| l.contains("E_RATE (response of")));
    // Fill the minute to the byte; then even a small request is refused,
    // and is not made.
    let rest = (NET_BYTES_PER_MINUTE - used) as usize;
    assert!(rest < big);
    assert_eq!(
        rt.fetch_complete(ids[4], 200, vec![0; rest]).unwrap(),
        Some(true)
    );
    assert_eq!(fetch_done_events(&mut rt), vec![(ids[4], 200, rest as i32)]);
    assert_eq!(call(&mut rt, 203, ids[4], 0), err::OK);
    let _ = rt.take_fetch_requests();
    assert_eq!(call(&mut rt, 200, 0, 0), err::E_RATE, "the minute is full");
    assert!(rt.take_fetch_requests().is_empty(), "no request was made");
    assert!(host_logs(&rt)
        .iter()
        .any(|l| l.contains("network bytes this minute; no request made")));
    // A minute later the budget is back.
    rt.set_clock_ms(60_000);
    assert!(call(&mut rt, 200, 0, 0) > 0);
    assert_eq!(rt.take_fetch_requests().len(), 1);

    // Storage: `quota_kb` (here 1 KB) bounds keys and values together.
    let store = wasm(&format!(
        r#"(module
            (import "vy" "state_put" (func $state_put (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "key")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (call $state_put (i32.const 0) (i32.const 3) (i32.const 64) (local.get 1)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ));
    let opts = Options {
        capabilities: Capabilities::from_names(["storage"]).unwrap(),
        storage_quota_bytes: 1024,
        ..Options::default()
    };
    let mut rt = Runtime::load(&store, &sha256(&store), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    assert_eq!(call(&mut rt, 300, 1021, 0), err::OK, "3 + 1021 bytes fit");
    assert_eq!(call(&mut rt, 300, 1022, 0), err::E_QUOTA, "one byte over");
    assert_eq!(rt.storage().values().map(Vec::len).sum::<usize>(), 1021);
}

/// A module whose frame calls one import with a `len` one byte over its cap,
/// selected by `dt_ms`, and returns the import's status code (0 for imports
/// without one). Case 20 is the in-range control: a 64 KB `dl_text`.
fn caps_module() -> Vec<u8> {
    let text = "a".repeat(limits::MAX_TEXT_BYTES as usize + 1);
    wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_text" (func $dl_text (param f32 f32 f32 i32 i32 i32) (result i64)))
            (import "vy" "dl_path" (func $dl_path (param i32 i32 i32 f32) (result i32)))
            (import "vy" "text_style" (func $text_style (param i32 f32 i32 i32) (result i32)))
            (import "vy" "text_measure" (func $text_measure (param i32 f32 i32 i32) (result i64)))
            (import "vy" "text_caret" (func $text_caret (param i32 i32 i32 i32) (result i64)))
            (import "vy" "sem_node" (func $sem_node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "link_register" (func $link_register (param i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "navigate" (func $navigate (param i32 i32 i32) (result i32)))
            (import "vy" "fetch_begin" (func $fetch_begin (param i32 i32 i32 i32 i32) (result i32)))
            (import "vy" "state_put" (func $state_put (param i32 i32 i32 i32) (result i32)))
            (import "vy" "state_get" (func $state_get (param i32 i32 i32 i32) (result i32)))
            (import "vy" "state_delete" (func $state_delete (param i32 i32) (result i32)))
            (import "vy" "clipboard_write" (func $clipboard_write (param i32 i32) (result i32)))
            ;; 17 pages: every oversized range below lies inside memory, so the
            ;; only reason to refuse it is the cap.
            (memory (export "memory") 17)
            (global $style (mut i32) (i32.const 0))
            (data (i32.const 0) "{text}")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $style (call $text_style (i32.const -1) (f32.const 16) (i32.const 400) (i32.const 0)))
                i32.const 0)
            (func $case (param $n i32) (result i32)
                (local $r i32)
                (block $done
                    (if (i32.eq (local.get $n) (i32.const 1)) (then
                        (drop (call $log (i32.const 0) (i32.const 0) (i32.const {log1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 2)) (then
                        (drop (call $dl_begin))
                        (local.set $r (i32.wrap_i64 (call $dl_text (f32.const 0) (f32.const 0) (f32.const 0) (global.get $style) (i32.const 0) (i32.const {text1}))))
                        (drop (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 3)) (then
                        (local.set $r (i32.wrap_i64 (call $text_measure (global.get $style) (f32.const 0) (i32.const 0) (i32.const {text1}))))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 4)) (then
                        (local.set $r (i32.wrap_i64 (call $text_caret (global.get $style) (i32.const 0) (i32.const {text1}) (i32.const 0))))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 5)) (then
                        (drop (call $dl_begin))
                        (drop (call $dl_path (i32.const 0) (i32.const {path1}) (i32.const 0) (f32.const 0)))
                        (drop (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 6)) (then
                        (drop (call $sem_node (i32.const 1) (i32.const 0) (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const {sem1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 7)) (then
                        (drop (call $link_register (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const {url1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 8)) (then
                        (drop (call $navigate (i32.const 0) (i32.const {url1}) (i32.const 0)))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 9)) (then
                        (local.set $r (call $fetch_begin (i32.const 0) (i32.const 0) (i32.const {url1}) (i32.const 0) (i32.const 0)))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 10)) (then
                        (local.set $r (call $fetch_begin (i32.const 0) (i32.const 0) (i32.const 10) (i32.const 0) (i32.const {body1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 11)) (then
                        (local.set $r (call $state_put (i32.const 0) (i32.const {key1}) (i32.const 0) (i32.const 1)))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 12)) (then
                        (local.set $r (call $state_put (i32.const 0) (i32.const 1) (i32.const 0) (i32.const {val1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 13)) (then
                        (local.set $r (call $state_get (i32.const 0) (i32.const {key1}) (i32.const 0) (i32.const 0)))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 14)) (then
                        (drop (call $state_delete (i32.const 0) (i32.const {key1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 15)) (then
                        (drop (call $clipboard_write (i32.const 0) (i32.const {clip1})))
                        (br $done)))
                    (if (i32.eq (local.get $n) (i32.const 20)) (then
                        (drop (call $log (i32.const 0) (i32.const 0) (i32.const {log0})))
                        (drop (call $dl_begin))
                        (local.set $r (i32.wrap_i64 (call $dl_text (f32.const 0) (f32.const 0) (f32.const 0) (global.get $style) (i32.const 0) (i32.const {text0}))))
                        (drop (call $dl_end))
                        (br $done))))
                local.get $r)
            (func (export "vy_frame") (param i32) (result i32) (call $case (local.get 0)))
            {STUBS})"#,
        log0 = limits::MAX_LOG_BYTES,
        log1 = limits::MAX_LOG_BYTES + 1,
        text0 = limits::MAX_TEXT_BYTES,
        text1 = limits::MAX_TEXT_BYTES + 1,
        path1 = limits::MAX_PATH_BYTES + vy_dl::PATH_CMD_BYTES as u32,
        sem1 = limits::MAX_SEM_TEXT_BYTES + 1,
        url1 = limits::MAX_URL_BYTES + 1,
        body1 = limits::MAX_FETCH_BODY_BYTES + 1,
        key1 = limits::MAX_STATE_KEY_BYTES + 1,
        val1 = limits::MAX_STATE_VALUE_BYTES + 1,
        clip1 = limits::MAX_CLIPBOARD_BYTES + 1,
    ))
}

/// SPEC-9.3.1: every copy out of module memory is capped per call. One byte
/// over the cap is E_ARG, logged with the cap, and nothing is copied; the
/// capability gate (SPEC-5.3.1) still comes first for net, storage and
/// clipboard; the cap itself is accepted.
#[test]
fn spec_9_3_1_byte_caps_per_call() {
    // (case, import, what, cap)
    let cases: [(i32, &str, &str, u32); 15] = [
        (1, "log", "message", limits::MAX_LOG_BYTES),
        (2, "dl_text", "text", limits::MAX_TEXT_BYTES),
        (3, "text_measure", "text", limits::MAX_TEXT_BYTES),
        (4, "text_caret", "text", limits::MAX_TEXT_BYTES),
        (5, "dl_path", "path", limits::MAX_PATH_BYTES),
        (6, "sem_node", "text", limits::MAX_SEM_TEXT_BYTES),
        (7, "link_register", "url", limits::MAX_URL_BYTES),
        (8, "navigate", "url", limits::MAX_URL_BYTES),
        (9, "fetch_begin", "url", limits::MAX_URL_BYTES),
        (10, "fetch_begin", "body", limits::MAX_FETCH_BODY_BYTES),
        (11, "state_put", "key", limits::MAX_STATE_KEY_BYTES),
        (12, "state_put", "value", limits::MAX_STATE_VALUE_BYTES),
        (13, "state_get", "key", limits::MAX_STATE_KEY_BYTES),
        (14, "state_delete", "key", limits::MAX_STATE_KEY_BYTES),
        (15, "clipboard_write", "text", limits::MAX_CLIPBOARD_BYTES),
    ];
    let returns_code = |case: i32| matches!(case, 2 | 3 | 4 | 9 | 10 | 11 | 12 | 13);
    let gated = |case: i32| case >= 9;

    let bytes = caps_module();
    let all = Capabilities {
        net: true,
        storage: true,
        clipboard: true,
        hires_time: false,
        ime: false,
        persist_frame: false,
    };
    for caps in [Capabilities::default(), all] {
        let opts = Options {
            capabilities: caps,
            ..Options::default()
        };
        let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
        rt.init(10, 10, 1.0).unwrap();
        for (case, name, what, cap) in cases {
            let before = rt.logs().len();
            rt.frame_with_dt(case).unwrap();
            let stats = rt.last_frame();
            let new: Vec<String> = rt.logs()[before..]
                .iter()
                .map(|l| format!("{:?} {}", l.source, l.message))
                .collect();
            let expect_cap = !gated(case) || caps == all;
            if expect_cap {
                // One byte over, or one whole command for the path buffer.
                let over = if case == 5 {
                    vy_dl::PATH_CMD_BYTES as u32
                } else {
                    1
                };
                let line = format!(
                    "Host {name}: E_ARG ({what} is {} bytes, cap is {cap}; nothing copied)",
                    cap + over
                );
                assert_eq!(new, vec![line], "case {case}");
                if returns_code(case) {
                    assert_eq!(stats.ops_reported, err::E_ARG, "case {case}");
                }
                // Nothing over the cap is read or paid for; cases 2 and 5
                // pay for dl_end's END byte, and a call pays for what it
                // read before the refusal (SPEC-9.3.8): the 10 bytes of
                // URL in case 10, the 1-byte key in case 12.
                let end = u64::from(matches!(case, 2 | 5)) * FUEL_PER_DRAW_BYTE;
                let read = match case {
                    10 => 10,
                    12 => 1,
                    _ => 0,
                } * FUEL_PER_READ_BYTE;
                assert_eq!(
                    stats.host_fuel,
                    end + read,
                    "case {case}: a refused call pays only for what it read"
                );
            } else {
                assert_eq!(new.len(), 1, "case {case}: {new:?}");
                assert!(
                    new[0].starts_with(&format!("Host {name}: E_DENIED")),
                    "case {case}: capability gate first (SPEC-5.3.1): {new:?}"
                );
                if returns_code(case) {
                    assert_eq!(stats.ops_reported, err::E_DENIED, "case {case}");
                }
            }
            assert!(rt.display_list().len() <= 1, "case {case}: nothing drawn");
            assert!(rt.semantic_tree().is_empty(), "case {case}");
            assert!(rt.links().is_empty(), "case {case}");
            assert!(
                rt.logs()
                    .iter()
                    .all(|l| l.source == LogSource::Host || l.message.is_empty()),
                "nothing was copied out of the module"
            );
        }
        assert!(!rt.is_suspended());
    }

    // The caps themselves pass: a 4 KB log line and a 64 KB text run.
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(20).unwrap();
    let stats = rt.last_frame();
    assert!(
        stats.ops_reported > 0,
        "dl_text returned a height: {stats:?}"
    );
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    let logs = module_logs(&rt);
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].len(), limits::MAX_LOG_BYTES as usize);
    let ops = vy_dl::decode(rt.display_list()).unwrap();
    assert!(
        matches!(&ops[0], vy_dl::Op::Text { text, .. } if text.len() == limits::MAX_TEXT_BYTES as usize)
    );
    assert_eq!(
        stats.host_fuel,
        FUEL_PER_HOST_BYTE * (u64::from(limits::MAX_LOG_BYTES) + u64::from(limits::MAX_TEXT_BYTES))
            + FUEL_PER_DRAW_BYTE * (u64::from(limits::MAX_TEXT_BYTES) + 17 + 1),
        "log bytes and shaped bytes at the host rate, TEXT op bytes and END at the draw rate"
    );
}

/// A module that builds the semantic tree and display list from `vy_event`:
/// kind 0 adds `a` nodes with `b` bytes of text each (ids from a running
/// counter, so no two nodes of one frame share an id, SPEC-5.2.13), kind 1
/// draws two text runs of `a` and `b` bytes and returns the status of the
/// first.
fn frame_caps_module() -> Vec<u8> {
    let text = "a".repeat(limits::MAX_SEM_TEXT_BYTES as usize);
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_text" (func $dl_text (param f32 f32 f32 i32 i32 i32) (result i64)))
            (import "vy" "text_style" (func $text_style (param i32 f32 i32 i32) (result i32)))
            (import "vy" "sem_node" (func $sem_node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $style (mut i32) (i32.const 0))
            (global $next (mut i32) (i32.const 1))
            (data (i32.const 0) "{text}")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $style (call $text_style (i32.const -1) (f32.const 16) (i32.const 400) (i32.const 0)))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (global.set $next (i32.const 1))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $i i32)
                (local $r i32)
                (if (i32.eq (local.get 0) (i32.const 0)) (then
                    (block (loop
                        (br_if 1 (i32.ge_s (local.get $i) (local.get 1)))
                        (drop (call $sem_node (global.get $next) (i32.const 0) (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (local.get 2)))
                        (global.set $next (i32.add (global.get $next) (i32.const 1)))
                        (local.set $i (i32.add (local.get $i) (i32.const 1)))
                        (br 0)))))
                (if (i32.eq (local.get 0) (i32.const 1)) (then
                    (drop (call $dl_begin))
                    (local.set $r (i32.wrap_i64 (call $dl_text (f32.const 0) (f32.const 0) (f32.const 0) (global.get $style) (i32.const 0) (local.get 1))))
                    (drop (call $dl_text (f32.const 0) (f32.const 0) (f32.const 0) (global.get $style) (i32.const 0) (local.get 2)))
                    (drop (call $dl_end))))
                local.get $r)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// A module whose event of kind 0 opens a list when its `b` is 1 and adds
/// `a` paths of 65 535 commands (zeros: `MoveTo(0, 0)`), whose event of
/// kind 1 adds `a` rectangles, whose event of kind 2 draws a sprite of a
/// resource it does not have, and whose frame draws nothing of its own:
/// the host closes the list left open.
fn long_list_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_path" (func $dl_path (param i32 i32 i32 f32) (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_sprite" (func $dl_sprite (param f32 f32 f32 f32 i32 i32 i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 10)
            (global $last (mut i32) (i32.const 0))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $i i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (return (call $dl_sprite (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1)
                        (i32.const 99) (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 1) (i32.const 0)))))
                (if (i32.eq (local.get 2) (i32.const 1)) (then (drop (call $dl_begin))))
                (local.set $i (local.get 1))
                (block (loop
                    (br_if 1 (i32.eqz (local.get $i)))
                    (if (i32.eqz (local.get 0))
                        (then (global.set $last (call $dl_path (i32.const 0) (i32.const {len}) (i32.const -1) (f32.const 0))))
                        (else (global.set $last (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                    (local.set $i (i32.sub (local.get $i) (i32.const 1)))
                    (br 0)))
                (global.get $last))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        len = limits::MAX_PATH_BYTES,
    ))
}

/// SPEC-9.3.2: a frame's display list holds at most 32 MB, also when it
/// is gathered over several calls, each with fuel of its own: a list
/// opened in an event and added to by the next ones is held there, every
/// path past it is E_DL_FULL, and the host closes the list at the frame
/// with what fits and its END (granskning 0031:2).
#[test]
fn spec_9_3_2_a_frames_list_is_at_most_32_mb() {
    let mut rt = load(&long_list_module());
    rt.init(10, 10, 1.0).unwrap();
    let path_op = 11 + limits::MAX_PATH_BYTES as usize;
    let fit = (vy_dl::MAX_LIST_BYTES - 1) / path_op;
    // Five of the longest paths an event: 47 million fuel, under the hard
    // limit of a call.
    let per_event = 5;
    let mut events = 0;
    while events * per_event <= fit {
        rt.event(0, per_event as i32, i32::from(events == 0), 0, 0)
            .unwrap();
        assert!(!rt.is_suspended());
        events += 1;
    }
    assert_eq!(rt.last_event_result(), err::E_DL_FULL);
    let refused = events * per_event - fit;
    assert_eq!(
        host_logs(&rt),
        vec!["dl_path: E_DL_FULL"; refused],
        "every path past the edge, and nothing else"
    );
    // Rectangles fill what is left to less than a sprite's 28 bytes; a
    // sprite of a resource the page does not have is then E_DL_FULL, not
    // E_RESOURCE: room comes first (SPEC-D.2.2).
    let room = vy_dl::MAX_LIST_BYTES - 1 - rt.display_list().len();
    let rects = room / 25;
    rt.event(1, rects as i32, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::OK);
    rt.event(2, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_DL_FULL);
    rt.frame_with_dt(0).unwrap();
    assert!(
        host_logs(&rt)
            .iter()
            .any(|l| l.contains("list closed by host")),
        "{:?}",
        host_logs(&rt).last()
    );
    let list = rt.display_list();
    assert!(list.len() <= vy_dl::MAX_LIST_BYTES, "{}", list.len());
    assert_eq!(
        list.len(),
        fit * path_op + rects * 25 + 1,
        "the paths and rectangles that fit, and END"
    );
    assert_eq!(vy_dl::decode(list).unwrap().len(), fit + rects);
}

/// SPEC-9.3.1, SPEC-10.1.1: per frame the semantic tree holds at most 65 536
/// nodes, and the tree and the display list together hold at most 16 MB of
/// text; the call that would exceed either is E_DL_FULL and copies nothing.
/// The tree lives until the next `vy_frame`, so it is filled from events,
/// each of which has its own fuel.
#[test]
fn spec_9_3_1_frame_caps() {
    let nodes = limits::MAX_SEM_NODES_PER_FRAME as i32;
    let mut rt = load(&frame_caps_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.event(0, nodes, 0, 0, 0).unwrap();
    assert_eq!(rt.semantic_tree().len(), nodes as usize);
    rt.event(0, 2, 0, 0, 0).unwrap();
    assert_eq!(rt.semantic_tree().len(), nodes as usize, "65 537th dropped");
    assert_eq!(host_logs(&rt), vec!["sem_node: E_DL_FULL"], "logged once");
    rt.frame_with_dt(0).unwrap();
    assert!(rt.semantic_tree().is_empty(), "a frame starts a new tree");

    // 16 MB of text in the tree, 256 nodes (1 MB) per event call.
    let mut rt = load(&frame_caps_module());
    rt.init(10, 10, 1.0).unwrap();
    let sem_len = limits::MAX_SEM_TEXT_BYTES as i32;
    let per_call = 256;
    let calls = limits::MAX_FRAME_TEXT_BYTES / (per_call as u32 * sem_len as u32);
    for _ in 0..calls {
        rt.event(0, per_call, sem_len, 0, 0).unwrap();
    }
    let full = limits::MAX_FRAME_TEXT_BYTES as usize;
    assert_eq!(
        rt.semantic_tree().len() * sem_len as usize,
        full,
        "exactly 16 MB fits"
    );
    assert!(host_logs(&rt).is_empty());
    rt.event(0, 1, 1, 0, 0).unwrap();
    assert_eq!(host_logs(&rt), vec!["sem_node: E_DL_FULL"], "one more byte");
    assert_eq!(rt.semantic_tree().len() * sem_len as usize, full);
    rt.event(0, 1, 0, 0, 0).unwrap();
    assert_eq!(
        rt.semantic_tree().len(),
        full / sem_len as usize + 1,
        "an empty node adds no text and fits"
    );

    // The display list shares the budget: with 16 MB in the tree, a one-byte
    // text run does not fit; an empty one does.
    rt.event(1, 1, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_DL_FULL);
    assert_eq!(
        host_logs(&rt),
        vec!["sem_node: E_DL_FULL", "dl_text: E_DL_FULL"]
    );
    let ops = vy_dl::decode(rt.display_list()).unwrap();
    assert_eq!(ops.len(), 1, "only the empty run was written: {ops:?}");
    assert!(matches!(&ops[0], vy_dl::Op::Text { text, .. } if text.is_empty()));

    // After a frame the tree is empty and both fit again.
    rt.frame_with_dt(0).unwrap();
    rt.event(1, 1, 1, 0, 0).unwrap();
    assert_eq!(vy_dl::decode(rt.display_list()).unwrap().len(), 2);
    assert_eq!(host_logs(&rt).len(), 2, "no new complaint");
}

/// SPEC-9.4.1, SPEC-2.1.2: a module whose hash mismatches is never run, or even parsed.
#[test]
fn spec_9_4_1_hash_mismatch_never_runs() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (start $boom)
            (func $boom (drop (call $log (i32.const 3) (i32.const 0) (i32.const 0))))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            {STUBS})"#
    ));
    let mut wrong = sha256(&bytes);
    wrong[0] ^= 0xFF;
    match Runtime::load(&bytes, &wrong, Options::default()) {
        Err(Error::HashMismatch { expected, actual }) => {
            assert_eq!(expected, wrong);
            assert_eq!(actual, sha256(&bytes));
        }
        other => panic!("expected hash mismatch, got {:?}", other.map(|_| ())),
    }
    // The hash is checked before the bytes are parsed: garbage with a wrong hash
    // is a hash mismatch, not an invalid module.
    assert!(matches!(
        Runtime::load(b"garbage", &wrong, Options::default()),
        Err(Error::HashMismatch { .. })
    ));
    // With the right hash the bytes are parsed, and a start function is a hidden
    // entry point outside the six exports (SPEC-5.3.4), so the module is refused.
    match Runtime::load(&bytes, &sha256(&bytes), Options::default()) {
        Err(Error::Abi(report)) => assert!(
            report.problems.iter().any(|p| p.contains("start function")),
            "{report}"
        ),
        other => panic!("expected ABI rejection, got {:?}", other.map(|_| ())),
    }
}

/// SPEC-9.5.1, SPEC-9.5.2: storage and state are per origin and never
/// shared. Each page instance has its own `Storage`, which the host fills
/// with exactly its origin's saved entries (on disk, one SHA-256-named file
/// per origin: `vy_shell::storage`, `spec_9_5_2_storage_is_per_origin_on_disk`);
/// a key one origin writes is not there for another, even under the same
/// name, and a later instance of the first origin, handed its storage,
/// reads it back. Grants and trust are per origin in `vy-proto` and the
/// shell (`spec_7_4_2_*`, `spec_9_2_1_*`).
#[test]
fn spec_9_5_1_per_origin_isolation() {
    let page = wasm(&format!(
        r#"(module
            (import "vy" "state_put" (func $state_put (param i32 i32 i32 i32) (result i32)))
            (import "vy" "state_get" (func $state_get (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "theme")
            (data (i32.const 16) "dark")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 300)) (then
                    (return (call $state_put (i32.const 0) (i32.const 5) (i32.const 16) (i32.const 4)))))
                (call $state_get (i32.const 0) (i32.const 5) (i32.const 64) (i32.const 16)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ));
    let instance = |storage: Storage| {
        let opts = Options {
            capabilities: Capabilities::from_names(["storage"]).unwrap(),
            storage,
            ..Options::default()
        };
        let mut rt = Runtime::load(&page, &sha256(&page), opts).unwrap();
        rt.init(10, 10, 1.0).unwrap();
        rt
    };
    let call = |rt: &mut Runtime, kind: i32| {
        rt.event(kind, 0, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    // Origin A writes; origin B, running the same module at the same
    // time, sees nothing under the same key.
    let mut a = instance(Storage::new());
    let mut b = instance(Storage::new());
    assert_eq!(call(&mut a, 300), err::OK);
    assert_eq!(call(&mut a, 301), 4, "A reads its own value");
    assert_eq!(call(&mut b, 301), err::E_RESOURCE, "B has no such key");
    assert!(b.storage().is_empty());
    // A later instance of A, handed A's entries, reads them; B's own
    // write does not reach A.
    assert_eq!(call(&mut b, 300), err::OK);
    let saved_a = a.storage().clone();
    let mut a2 = instance(saved_a.clone());
    assert_eq!(call(&mut a2, 301), 4);
    assert_eq!(a2.storage(), &saved_a);
    assert_eq!(
        saved_a.get(b"theme".as_slice()).map(Vec::as_slice),
        Some(b"dark".as_slice())
    );
}

/// SPEC-10.1.1, SPEC-10.1.2, SPEC-5.2.13: the semantic tree is rebuilt every frame via
/// sem_node; nodes with a role outside 1..=24 are ignored (and logged as E_ARG).
#[test]
fn spec_10_1_1_semantic_tree() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "sem_node" (func $sem_node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "Hej \"där\"")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $sem_node (i32.const 1) (i32.const 0) (i32.const 15) (f32.const 0) (f32.const 0) (f32.const 100) (f32.const 50) (i32.const 0) (i32.const 0)))
                (drop (call $sem_node (i32.const 2) (i32.const 1) (i32.const 2) (f32.const 4) (f32.const 4.5) (f32.const 90) (f32.const 20) (i32.const 0) (i32.const 10)))
                (drop (call $sem_node (i32.const 3) (i32.const 1) (i32.const 25) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 0)))
                (drop (call $sem_node (i32.const 4) (i32.const 1) (i32.const 0) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 0)))
                (drop (call $sem_node (i32.const 5) (i32.const 1) (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 65530) (i32.const 100)))
                i32.const 0)
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(100, 50, 1.0).unwrap();
    assert!(rt.semantic_tree().is_empty());
    for _ in 0..2 {
        rt.frame_with_dt(16).unwrap();
        let tree = rt.semantic_tree();
        assert_eq!(tree.len(), 2, "{tree:?}");
        assert_eq!(
            tree[0],
            SemNode {
                id: 1,
                parent_id: 0,
                role: vy_abi::role::MAIN,
                x: 0.0,
                y: 0.0,
                w: 100.0,
                h: 50.0,
                text: String::new()
            }
        );
        assert_eq!(tree[1].role, vy_abi::role::HEADING);
        assert_eq!(tree[1].text, "Hej \"där\"");
    }
    let bad: Vec<_> = host_logs(&rt)
        .into_iter()
        .filter(|m| m.starts_with("sem_node: E_ARG"))
        .collect();
    assert_eq!(
        bad.len(),
        2 * 3,
        "two bad roles and one bad pointer per frame"
    );
    let json = rt.semantic_tree_json();
    assert!(json.contains(r#""role_name": "main""#), "{json}");
    assert!(json.contains(r#""text": "Hej \"där\"""#), "{json}");
    assert!(json.contains(r#""y": 4.5"#), "{json}");
}

/// SPEC-5.2.11: now_ms is monotonic with 1 ms resolution; headless it advances per frame.
#[test]
fn spec_5_2_11_time_resolution() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "now_ms" (func $now_ms (result i64)))
            (memory (export "memory") 1)
            {INIT_OK}
            ;; returns now_ms, or -1 if two reads in one frame disagree
            (func (export "vy_frame") (param i32) (result i32)
                (local $a i64)
                (local.set $a (call $now_ms))
                (if (i64.ne (local.get $a) (call $now_ms)) (then (return (i32.const -1))))
                (i32.wrap_i64 (local.get $a)))
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    let mut last = -1;
    for i in 0..5 {
        rt.frame_with_dt(16).unwrap();
        let now = rt.last_frame().ops_reported;
        assert!(now > last, "monotonic: {now} after {last}");
        assert_eq!(
            i64::from(now),
            i * host::HEADLESS_FRAME_MS,
            "whole milliseconds, no wall clock"
        );
        last = now;
    }
}

/// SPEC-5.1.3, SPEC-5.1.6: committed text reaches the module through vy_alloc and vy_event.
#[test]
fn spec_5_1_6_text_input_via_alloc() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (drop (call $log (i32.const 0) (local.get 1) (local.get 2)))))
                i32.const 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 4096))"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    assert!(rt.text_input("Hej från Vy").unwrap());
    assert_eq!(module_logs(&rt), vec!["Hej från Vy"]);
    assert!(rt.wants_frame());
}

/// A module whose frame returns `dt_ms` and whose `vy_event` returns 1 for
/// kind 1; `key_down` of the code given as `a` to kind 2 decides the frame's
/// return value instead when kind 2 was the last event.
fn lifecycle_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "request_frame" (func $request_frame))
            (import "vy" "key_down" (func $key_down (param i32) (result i32)))
            (memory (export "memory") 1)
            (global $probe (mut i32) (i32.const -1))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (if (i32.ge_s (global.get $probe) (i32.const 0)) (then
                    (return (call $key_down (global.get $probe)))))
                local.get 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (global.set $probe (local.get 1))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (call $request_frame)))
                (i32.eq (local.get 0) (i32.const 1)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-5.1.2: `dt_ms` is the host clock's advance since the previous
/// `vy_frame`, 0 in the first frame after `vy_init` and in the first after
/// `VISIBILITY` shown, so a page never integrates a pause.
#[test]
fn spec_5_1_2_dt_ms_is_time_since_previous_frame() {
    let mut rt = load(&lifecycle_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame().unwrap();
    assert_eq!(rt.last_frame().ops_reported, 0, "first frame after init");
    rt.frame().unwrap();
    assert_eq!(
        rt.last_frame().ops_reported,
        host::HEADLESS_FRAME_MS as i32,
        "the headless clock advanced one frame"
    );
    rt.event(0, 0, 0, 0, 0).unwrap();
    rt.event(0, 0, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    assert_eq!(
        rt.last_frame().ops_reported,
        host::HEADLESS_FRAME_MS as i32,
        "events do not advance the headless clock"
    );
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    rt.event(event::VISIBILITY, 1, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    assert_eq!(rt.last_frame().ops_reported, 0, "first frame after shown");
    rt.frame().unwrap();
    assert_eq!(rt.last_frame().ops_reported, host::HEADLESS_FRAME_MS as i32);
}

/// SPEC-5.2.6: `key_down` is 1 from `KEY_DOWN` to `KEY_UP`; the host
/// clears every held key when the tab is hidden, so a key held across a
/// `VISIBILITY` cycle is released as far as the module can tell.
#[test]
fn spec_5_2_6_key_state_held_until_up_or_hidden() {
    let mut rt = load(&lifecycle_module());
    rt.init(10, 10, 1.0).unwrap();
    let probe = |rt: &mut Runtime, code: i32| {
        rt.event(2, code, 0, 0, 0).unwrap();
        rt.frame().unwrap();
        rt.last_frame().ops_reported
    };
    assert_eq!(probe(&mut rt, 80), 0);
    rt.event(event::KEY_DOWN, 80, 0, 0, 0).unwrap();
    rt.event(event::KEY_DOWN, 80, 0, 1, 0).unwrap();
    assert_eq!(probe(&mut rt, 80), 1, "held, repeats do not matter");
    assert_eq!(probe(&mut rt, 79), 0, "another key is not");
    rt.event(event::KEY_UP, 80, 0, 0, 0).unwrap();
    assert_eq!(probe(&mut rt, 80), 0, "released");
    rt.event(event::KEY_DOWN, 80, 0, 0, 0).unwrap();
    rt.event(event::KEY_DOWN, 79, 0, 0, 0).unwrap();
    assert_eq!(probe(&mut rt, 80), 1);
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    rt.event(event::VISIBILITY, 1, 0, 0, 0).unwrap();
    assert_eq!(probe(&mut rt, 80), 0, "hidden clears the held keys");
    assert_eq!(probe(&mut rt, 79), 0);
}

/// SPEC-6.2.1, SPEC-9.3.1, SPEC-13.3.2: no `vy_frame` while the tab is
/// hidden without `persist_frame`, whatever the module asked for; the
/// request is kept and served when the tab is shown again. With
/// `persist_frame` frames go on while hidden.
#[test]
fn spec_6_2_1_no_frame_while_hidden() {
    let mut rt = load(&lifecycle_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame().unwrap();
    assert!(!rt.wants_frame());
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    assert!(!rt.is_visible());
    assert!(
        rt.event(1, 0, 0, 0, 0).unwrap(),
        "the module asks for a redraw"
    );
    assert!(!rt.wants_frame(), "but hidden means no frame");
    rt.event(3, 0, 0, 0, 0).unwrap();
    assert!(!rt.wants_frame(), "request_frame neither");
    assert!(matches!(rt.frame(), Err(Error::Hidden)));
    assert_eq!(rt.frames(), 1, "nothing ran");
    rt.event(event::VISIBILITY, 1, 0, 0, 0).unwrap();
    assert!(rt.is_visible());
    assert!(rt.wants_frame(), "the request survived the pause");
    rt.frame().unwrap();
    assert_eq!(rt.frames(), 2);

    let bytes = lifecycle_module();
    let opts = Options {
        capabilities: Capabilities::from_names(["persist_frame"]).unwrap(),
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    rt.frame().unwrap();
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    assert!(rt.event(1, 0, 0, 0, 0).unwrap());
    assert!(rt.wants_frame(), "persist_frame: frames continue hidden");
    rt.frame().unwrap();
    assert_eq!(rt.frames(), 2);
}

/// SPEC-5.1.6: when `vy_alloc` returns 0 (or a pointer with no room) the
/// host logs it and drops the event; the module never sees a `TEXT_INPUT`
/// it has no buffer for, and the page goes on.
#[test]
fn spec_5_1_6_alloc_failure_drops_the_event() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $mode (mut i32) (i32.const 0))
            {INIT_OK}
            ;; dt_ms picks what vy_alloc answers: 0 => 0, 1 => past memory, 2 => 4096
            (func (export "vy_frame") (param i32) (result i32)
                (global.set $mode (local.get 0))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 7)) (then
                    (drop (call $log (i32.const 0) (local.get 1) (local.get 2)))))
                i32.const 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32)
                (if (i32.eq (global.get $mode) (i32.const 0)) (then (return (i32.const 0))))
                (if (i32.eq (global.get $mode) (i32.const 1)) (then (return (i32.const 65530))))
                i32.const 4096))"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.text_input("Hej").unwrap(), "dropped, no redraw asked");
    assert_eq!(
        host_logs(&rt),
        vec!["TEXT_INPUT dropped: vy_alloc(3) returned 0 (SPEC-5.1.6)"]
    );
    assert!(module_logs(&rt).is_empty(), "the module saw nothing");
    rt.frame_with_dt(1).unwrap();
    assert!(!rt.text_input("Hej från Vy").unwrap());
    assert_eq!(host_logs(&rt).len(), 2, "{:?}", host_logs(&rt));
    assert!(host_logs(&rt)[1].contains("returned 65530"));
    rt.frame_with_dt(2).unwrap();
    assert!(rt.text_input("Hej").unwrap(), "a real buffer: delivered");
    assert_eq!(module_logs(&rt), vec!["Hej"]);
    assert!(!rt.is_suspended());
}

/// SPEC-5.2.7, SPEC-5.3.1: without a canned response the headless host has
/// no transport, so `fetch_begin` is `E_DENIED` even with `net` granted
/// (noted at debug level, since the capability is there: it is the host
/// that lacks a network), the other `fetch_*` calls name no open request
/// (`E_ARG`), and the page runs on. Storage is served (SPEC-5.2.9): a key
/// nobody wrote is `E_RESOURCE`.
#[test]
fn spec_5_2_7_fetch_and_storage_denied_headless() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "fetch_begin" (func $fetch_begin (param i32 i32 i32 i32 i32) (result i32)))
            (import "vy" "fetch_poll" (func $fetch_poll (param i32) (result i32)))
            (import "vy" "fetch_read" (func $fetch_read (param i32 i32 i32) (result i32)))
            (import "vy" "fetch_cancel" (func $fetch_cancel (param i32) (result i32)))
            (import "vy" "state_get" (func $state_get (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "https://chat.example/api")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $r i32)
                (if (i32.eq (local.get 0) (i32.const 1)) (then
                    (local.set $r (call $fetch_begin (i32.const 1) (i32.const 0) (i32.const 24) (i32.const 0) (i32.const 0)))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (local.set $r (call $fetch_poll (i32.const 1)))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then
                    (local.set $r (call $fetch_read (i32.const 1) (i32.const 1024) (i32.const 64)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then
                    (local.set $r (call $fetch_cancel (i32.const 1)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then
                    (local.set $r (call $state_get (i32.const 0) (i32.const 5) (i32.const 1024) (i32.const 64)))))
                local.get $r)
            {STUBS})"#
    ));
    let opts = Options {
        capabilities: Capabilities::from_names(["net", "storage"]).unwrap(),
        net_origins: vec!["https://chat.example".into()],
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    for (case, name, code, level) in [
        (1, "fetch_begin", err::E_DENIED, 0),
        (2, "fetch_poll", err::E_ARG, 2),
        (3, "fetch_read", err::E_ARG, 2),
        (4, "fetch_cancel", err::E_ARG, 2),
        (5, "state_get", err::E_RESOURCE, 0),
    ] {
        let before = rt.logs().len();
        rt.frame_with_dt(case).unwrap();
        assert_eq!(rt.last_frame().ops_reported, code, "{name}");
        let new: Vec<&LogEntry> = rt.logs()[before..]
            .iter()
            .filter(|l| l.source == LogSource::Host)
            .collect();
        assert_eq!(new.len(), 1, "{name}: {new:?}");
        assert!(
            new[0]
                .message
                .starts_with(&format!("{name}: {}", host::err_name(code))),
            "{new:?}"
        );
        assert_eq!(
            new[0].level, level,
            "{name}: debug for the host's own limits"
        );
    }
    assert!(!rt.is_suspended());
}

/// A module driven by `vy_event`: kind 200 returns `clipboard_read(2048,
/// a)`; 201 returns `clipboard_write(0, a)` of the digits at offset 0;
/// every other kind returns `a`, so a test can hand the host any
/// `vy_event` result it likes.
fn clipboard_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "clipboard_read" (func $clipboard_read (param i32 i32) (result i32)))
            (import "vy" "clipboard_write" (func $clipboard_write (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "0123456789")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then
                    (return (call $clipboard_read (i32.const 2048) (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 201)) (then
                    (return (call $clipboard_write (i32.const 0) (local.get 1)))))
                local.get 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

fn clipboard_runtime(clipboard: Option<&[u8]>, granted: bool) -> Runtime {
    let bytes = clipboard_module();
    let opts = Options {
        capabilities: if granted {
            Capabilities::from_names(["clipboard"]).unwrap()
        } else {
            Capabilities::default()
        },
        clipboard: clipboard.map(<[u8]>::to_vec),
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    rt
}

/// SPEC-5.2.12, SPEC-5.3.1: `clipboard_read` is `E_DENIED` without the
/// capability, `E_GESTURE` without a pointer press, key or text input
/// within the last second of the host's clock, returns the clipboard's
/// length without copying when `max` is 0, copies the whole clipboard and
/// returns its length when it fits, and is `E_ARG` without a copy when it
/// does not; `clipboard_write` replaces the clipboard.
#[test]
fn spec_5_2_12_clipboard_read_returns_length_or_code() {
    let call = |rt: &mut Runtime, kind: i32, a: i32| {
        rt.event(kind, a, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    let mut rt = clipboard_runtime(Some(b"hej du"), false);
    assert_eq!(call(&mut rt, 200, 64), err::E_DENIED, "capability first");
    assert!(host_logs(&rt)[0].starts_with("clipboard_read: E_DENIED"));

    let mut rt = clipboard_runtime(Some(b"hej du"), true);
    // Kind 7 is TEXT_INPUT; the key events are gestures, pointer moves are not.
    assert_eq!(call(&mut rt, event::POINTER_MOVE, 64), 64);
    assert_eq!(call(&mut rt, 200, 64), err::E_GESTURE, "no gesture yet");
    assert_eq!(host_logs(&rt), vec!["clipboard_read: E_GESTURE"]);
    rt.event(event::KEY_DOWN, 0x04, 0, 0, 0).unwrap();
    assert_eq!(
        call(&mut rt, 200, 0),
        6,
        "max = 0: the length, nothing copied"
    );
    assert_eq!(rt.read_memory(2048, 6), [0; 6]);
    assert_eq!(
        call(&mut rt, 200, 5),
        err::E_ARG,
        "too small: nothing copied"
    );
    assert!(host_logs(&rt)
        .last()
        .unwrap()
        .starts_with("clipboard_read: E_ARG (clipboard is 6 bytes, buffer is 5"));
    assert_eq!(rt.read_memory(2048, 6), [0; 6]);
    assert_eq!(call(&mut rt, 200, 6), 6, "fits exactly: bytes written");
    assert_eq!(rt.read_memory(2048, 6), b"hej du");
    assert_eq!(
        call(&mut rt, 200, 64),
        6,
        "a bigger buffer: still the length"
    );
    assert_eq!(call(&mut rt, 200, -1), err::E_ARG);

    // The gesture window is one second of the host's clock: 16 ms per
    // frame headless, so 62 frames keep it open and the 63rd closes it.
    for _ in 0..62 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(
        call(&mut rt, 200, 64),
        6,
        "1 s after the key: still allowed"
    );
    rt.frame_with_dt(0).unwrap();
    assert_eq!(call(&mut rt, 200, 64), err::E_GESTURE, "1 016 ms: closed");
    rt.event(event::POINTER_UP, 100, 100, 1, 0).unwrap();
    assert_eq!(call(&mut rt, 200, 64), 6, "a release reopens it");

    // Writing replaces the clipboard; reading it back needs no new gesture
    // within the window.
    assert_eq!(call(&mut rt, 201, 10), err::OK);
    assert_eq!(call(&mut rt, 200, 0), 10);
    assert_eq!(call(&mut rt, 200, 10), 10);
    assert_eq!(rt.read_memory(2048, 10), b"0123456789");
    assert_eq!(call(&mut rt, 201, 0), err::OK, "an empty clipboard");
    assert_eq!(call(&mut rt, 200, 0), 0);
    assert_eq!(call(&mut rt, 200, 8), 0, "nothing to copy, nothing refused");

    // A host without a clipboard denies after the gates, at debug level.
    let mut rt = clipboard_runtime(None, true);
    rt.event(event::POINTER_DOWN, 0, 0, 1, 0).unwrap();
    assert_eq!(call(&mut rt, 200, 64), err::E_DENIED);
    assert_eq!(call(&mut rt, 201, 3), err::E_DENIED);
    let unavailable: Vec<&LogEntry> = rt
        .logs()
        .iter()
        .filter(|l| l.message.contains("not available in the headless host"))
        .collect();
    assert_eq!(unavailable.len(), 2);
    assert!(unavailable.iter().all(|l| l.level == vy_abi::level::DEBUG));
}

/// SPEC-5.1.3: `vy_event` returning 1 asks for a redraw and 0 does not;
/// any other value is treated as 1, and the host notes it once per
/// instance at debug level.
#[test]
fn spec_5_1_3_event_result_other_than_0_or_1() {
    let mut rt = clipboard_runtime(None, false);
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.event(1, 0, 0, 0, 0).unwrap(), "0: no redraw");
    assert!(!rt.wants_frame());
    assert!(rt.event(1, 1, 0, 0, 0).unwrap(), "1: redraw");
    assert!(rt.wants_frame());
    rt.frame_with_dt(0).unwrap();
    let notes = |rt: &Runtime| {
        rt.logs()
            .iter()
            .filter(|l| l.source == LogSource::Host && l.message.starts_with("vy_event returned "))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(notes(&rt).is_empty(), "0 and 1 are not noted");
    for odd in [2, -1, i32::MAX, i32::MIN] {
        assert!(rt.event(1, odd, 0, 0, 0).unwrap(), "{odd} counts as 1");
        assert!(rt.wants_frame(), "{odd}");
        rt.frame_with_dt(0).unwrap();
        assert_eq!(rt.last_event_result(), odd, "the raw value is kept");
    }
    let notes = notes(&rt);
    assert_eq!(notes.len(), 1, "noted once per instance: {notes:?}");
    assert_eq!(
        notes[0].message,
        "vy_event returned 2; treated as 1 (redraw) (SPEC-5.1.3)"
    );
    assert_eq!(notes[0].level, vy_abi::level::DEBUG);
    assert!(host_logs(&rt).is_empty(), "nothing was refused");
}

/// A module driven by `vy_event`: kind 200 puts key `k` with `a` bytes of
/// value from offset 16 (the digits "0123456789" repeated); 201 gets `k`
/// into offset 2048 with `max = a` and returns the code; 202 deletes `k`;
/// 203 puts key `big` with `a` bytes. The result of the call is the
/// event's return value.
fn storage_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "state_put" (func $state_put (param i32 i32 i32 i32) (result i32)))
            (import "vy" "state_get" (func $state_get (param i32 i32 i32 i32) (result i32)))
            (import "vy" "state_delete" (func $state_delete (param i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 0) "k")
            (data (i32.const 4) "big")
            (data (i32.const 16) "0123456789012345678901234567890123456789")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then
                    (return (call $state_put (i32.const 0) (i32.const 1) (i32.const 16) (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 201)) (then
                    (return (call $state_get (i32.const 0) (i32.const 1) (i32.const 2048) (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 202)) (then
                    (return (call $state_delete (i32.const 0) (i32.const 1)))))
                (if (i32.eq (local.get 0) (i32.const 203)) (then
                    (return (call $state_put (i32.const 4) (i32.const 3) (i32.const 16) (local.get 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-5.2.9, SPEC-9.3.1, SPEC-5.1.5: with `storage` granted the headless
/// host keeps a key space in memory: `state_get` on a key nobody wrote is
/// `E_RESOURCE`; `state_put` stores; `state_get` reports the full length
/// and copies at most `max` bytes; `state_delete` makes the key missing
/// again; the quota is enforced as `E_QUOTA`; and the storage taken from
/// one instance seeds the next, which is how values survive a suspend and
/// a fresh `vy_init`.
#[test]
fn spec_5_2_9_headless_storage() {
    let bytes = storage_module();
    let opts = Options {
        capabilities: Capabilities::from_names(["storage"]).unwrap(),
        storage_quota_bytes: 40,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    let call = |rt: &mut Runtime, kind: i32, a: i32| {
        rt.event(kind, a, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    assert_eq!(call(&mut rt, 201, 64), err::E_RESOURCE, "nothing saved yet");
    assert_eq!(call(&mut rt, 200, 10), err::OK);
    assert_eq!(rt.storage().get(b"k".as_slice()).unwrap(), b"0123456789");
    assert_eq!(call(&mut rt, 201, 4), 10, "full length, four copied");
    assert_eq!(rt.read_memory(2048, 6), b"0123\0\0");
    assert_eq!(call(&mut rt, 201, 64), 10);
    assert_eq!(rt.read_memory(2048, 10), b"0123456789");
    assert_eq!(call(&mut rt, 200, 0), err::OK, "an empty value");
    assert_eq!(call(&mut rt, 201, 64), 0, "exists, zero bytes");
    assert_eq!(call(&mut rt, 202, 0), err::OK);
    assert_eq!(call(&mut rt, 201, 64), err::E_RESOURCE, "deleted");
    assert_eq!(
        call(&mut rt, 202, 0),
        err::OK,
        "deleting a missing key is fine"
    );

    // Quota: 40 bytes for keys and values together (SPEC-9.3.1).
    assert_eq!(call(&mut rt, 200, 20), err::OK, "k + 20 = 21 bytes");
    assert_eq!(call(&mut rt, 203, 20), err::E_QUOTA, "big + 20 would be 44");
    assert_eq!(call(&mut rt, 203, 16), err::OK, "big + 16 = 19: exactly 40");
    assert_eq!(
        call(&mut rt, 200, 21),
        err::E_QUOTA,
        "replacing k: 22 + 19 = 41"
    );
    assert_eq!(call(&mut rt, 200, 5), err::OK, "replacing k with less");
    assert!(host_logs(&rt).iter().any(|l| l == "state_put: E_QUOTA"));

    // Persistence: the next instance starts with what this one saved.
    rt.suspend().unwrap();
    let saved = rt.take_storage();
    assert_eq!(saved.len(), 2);
    assert!(rt.storage().is_empty(), "taken, not copied");
    let opts = Options {
        capabilities: Capabilities::from_names(["storage"]).unwrap(),
        storage: saved,
        ..Options::default()
    };
    let mut again = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    again.init(10, 10, 1.0).unwrap();
    assert_eq!(call(&mut again, 201, 64), 5, "k came back");
    assert_eq!(again.read_memory(2048, 5), b"01234");

    // Without the capability nothing is stored, whatever was handed in.
    let opts = Options {
        storage: again.take_storage(),
        ..Options::default()
    };
    let mut denied = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    denied.init(10, 10, 1.0).unwrap();
    assert_eq!(call(&mut denied, 201, 64), err::E_DENIED);
    assert_eq!(call(&mut denied, 200, 1), err::E_DENIED);
    assert_eq!(denied.storage().len(), 2, "untouched");
}

/// SPEC-9.5.4: the runtime counts the changes to a page's storage, so a
/// host that keeps the storage elsewhere knows when to save it again: a
/// `state_put` that stored a value and a `state_delete` that removed one
/// move the count; a read, a delete of a missing key, a put the quota
/// refused and a call without the capability do not.
#[test]
fn spec_9_5_4_storage_revision_counts_changes() {
    let bytes = storage_module();
    let opts = Options {
        capabilities: Capabilities::from_names(["storage"]).unwrap(),
        storage_quota_bytes: 40,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    let call = |rt: &mut Runtime, kind: i32, a: i32| {
        rt.event(kind, a, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    assert_eq!(rt.storage_revision(), 0, "a new instance");
    assert_eq!(call(&mut rt, 201, 64), err::E_RESOURCE);
    assert_eq!(rt.storage_revision(), 0, "a read of a missing key");
    assert_eq!(call(&mut rt, 200, 10), err::OK);
    assert_eq!(rt.storage_revision(), 1, "a put");
    assert_eq!(call(&mut rt, 201, 64), 10);
    assert_eq!(rt.storage_revision(), 1, "a read");
    assert_eq!(call(&mut rt, 200, 10), err::OK);
    assert_eq!(rt.storage_revision(), 2, "a put of the same value is a put");
    assert_eq!(call(&mut rt, 202, 0), err::OK);
    assert_eq!(rt.storage_revision(), 3, "a delete");
    assert_eq!(call(&mut rt, 202, 0), err::OK);
    assert_eq!(rt.storage_revision(), 3, "a delete of a missing key");
    assert_eq!(call(&mut rt, 203, 39), err::E_QUOTA, "big + 39 = 42 bytes");
    assert_eq!(rt.storage_revision(), 3, "a put the quota refused");

    let mut denied = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    denied.init(10, 10, 1.0).unwrap();
    assert_eq!(call(&mut denied, 200, 1), err::E_DENIED);
    assert_eq!(denied.storage_revision(), 0, "without the capability");
}

/// A module with a fixed tree (main 1; button 2 at y 0, textbox 3 at y 20,
/// text 4 at y 30, link 5 at y 40, all 50 wide and 10 tall) that records
/// every event it receives as `kind * 1e6 + (a % 1000) * 1000 + (b % 10) *
/// 10 + c % 10`. Kind 100 returns record `a`, 101 clears, 102 returns the
/// count, 103 toggles whether the button (node 2) is registered at all;
/// those four are not recorded.
fn focus_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "sem_node" (func $sem_node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $n (mut i32) (i32.const 0))
            (global $hide (mut i32) (i32.const 0))
            {INIT_OK}
            (func $node (param $id i32) (param $role i32) (param $y f32)
                (drop (call $sem_node (local.get $id) (i32.const 1) (local.get $role) (f32.const 0) (local.get $y) (f32.const 50) (f32.const 10) (i32.const 0) (i32.const 0))))
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $sem_node (i32.const 1) (i32.const 0) (i32.const 15) (f32.const 0) (f32.const 0) (f32.const 100) (f32.const 100) (i32.const 0) (i32.const 0)))
                (if (i32.eqz (global.get $hide)) (then
                    (call $node (i32.const 2) (i32.const 4) (f32.const 0))))
                (call $node (i32.const 3) (i32.const 5) (f32.const 20))
                (call $node (i32.const 4) (i32.const 1) (f32.const 30))
                (call $node (i32.const 5) (i32.const 3) (f32.const 40))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 100)) (then
                    (return (i32.load (i32.add (i32.const 1024) (i32.mul (local.get 1) (i32.const 4)))))))
                (if (i32.eq (local.get 0) (i32.const 101)) (then
                    (global.set $n (i32.const 0))
                    (return (i32.const 0))))
                (if (i32.eq (local.get 0) (i32.const 102)) (then
                    (return (global.get $n))))
                (if (i32.eq (local.get 0) (i32.const 103)) (then
                    (global.set $hide (i32.sub (i32.const 1) (global.get $hide)))
                    (return (i32.const 0))))
                (i32.store (i32.add (i32.const 1024) (i32.mul (global.get $n) (i32.const 4)))
                    (i32.add
                        (i32.mul (local.get 0) (i32.const 1000000))
                        (i32.add
                            (i32.mul (i32.rem_u (local.get 1) (i32.const 1000)) (i32.const 1000))
                            (i32.add
                                (i32.mul (i32.rem_u (local.get 2) (i32.const 10)) (i32.const 10))
                                (i32.rem_u (local.get 3) (i32.const 10))))))
                (global.set $n (i32.add (global.get $n) (i32.const 1)))
                i32.const 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// The events `focus_module` recorded since the last call, decoded as
/// `(kind, a, b, c)` with `a` modulo 1000.
fn recorded(rt: &mut Runtime) -> Vec<(i32, i32, i32, i32)> {
    rt.event(102, 0, 0, 0, 0).unwrap();
    let n = rt.last_event_result();
    let mut out = Vec::new();
    for i in 0..n {
        rt.event(100, i, 0, 0, 0).unwrap();
        let v = rt.last_event_result();
        out.push((v / 1_000_000, v / 1000 % 1000, v / 10 % 10, v % 10));
    }
    rt.event(101, 0, 0, 0, 0).unwrap();
    out
}

/// SPEC-10.3.1, SPEC-10.3.2, SPEC-10.1.1: the host owns focus. Tab and
/// Shift+Tab never reach the module; they move focus through the focusable
/// nodes of the whole tree in document order (button, textbox, link; the
/// text node is skipped), wrapping, and arrive as `FOCUS` out then in with
/// `c = 1`. Enter and Escape are ordinary `KEY_DOWN`s. A pointer press
/// focuses the node under it (`c = 0`) before the press is delivered, and
/// a press on nothing focusable clears focus. A scripted `FOCUS` moves the
/// host's focus as well.
#[test]
fn spec_10_3_1_host_owns_focus() {
    use vy_abi::event::{FOCUS, KEY_DOWN, POINTER_DOWN};
    let mut rt = load(&focus_module());
    rt.init(100, 100, 1.0).unwrap();
    rt.frame().unwrap();
    assert_eq!(rt.focus(), None);
    recorded(&mut rt);

    assert!(
        rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap(),
        "focus moved: redraw"
    );
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 2, 1, 1)],
        "first focusable, no KEY_DOWN 43"
    );
    assert_eq!(rt.focus(), Some(2));
    assert!(!rt.event(vy_abi::event::KEY_UP, key::TAB, 0, 0, 0).unwrap());
    assert!(
        recorded(&mut rt).is_empty(),
        "KEY_UP of Tab is swallowed too"
    );
    rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(recorded(&mut rt), vec![(FOCUS, 2, 0, 1), (FOCUS, 3, 1, 1)]);
    rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 3, 0, 1), (FOCUS, 5, 1, 1)],
        "text skipped"
    );
    rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 5, 0, 1), (FOCUS, 2, 1, 1)],
        "wraps"
    );
    rt.event(KEY_DOWN, key::TAB, modifier::SHIFT, 0, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 2, 0, 1), (FOCUS, 5, 1, 1)],
        "Shift+Tab backwards"
    );

    rt.event(KEY_DOWN, key::ENTER, 0, 0, 0).unwrap();
    rt.event(KEY_DOWN, key::ESCAPE, 0, 0, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(KEY_DOWN, key::ENTER, 0, 0), (KEY_DOWN, key::ESCAPE, 0, 0)],
        "Enter and Escape are the module's"
    );

    // Pointer: press on the textbox (y 25), then on the text node (y 35).
    rt.event(POINTER_DOWN, 1000, 2500, 1, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 5, 0, 0), (FOCUS, 3, 1, 0), (POINTER_DOWN, 0, 0, 1)],
        "focus before the press, c = 0 for the pointer"
    );
    assert_eq!(rt.focus(), Some(3));
    rt.event(POINTER_DOWN, 1000, 3500, 1, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 3, 0, 0), (POINTER_DOWN, 0, 0, 1)]
    );
    assert_eq!(rt.focus(), None, "nothing focusable under the pointer");
    rt.event(POINTER_DOWN, 1000, 3500, 1, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(POINTER_DOWN, 0, 0, 1)],
        "no change, no FOCUS"
    );

    // A scripted FOCUS (what cases.toml sends) is the host's focus too.
    rt.event(FOCUS, 5, 1, 1, 0).unwrap();
    assert_eq!(rt.focus(), Some(5));
    rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 5, 1, 1), (FOCUS, 5, 0, 1), (FOCUS, 2, 1, 1)]
    );

    // Keys the host consumes are never "held" for `key_down`.
    assert!(!rt.host().keys_down.contains(&key::TAB));
}

/// SPEC-10.3.2, SPEC-10.3.1: focus follows node ids across frames. When the
/// focused node is left out of a frame's tree the host delivers `FOCUS`
/// out for it (`b = 0`, `c = 0`) after that frame and nothing has focus;
/// the next Tab starts from the beginning of document order, which is how
/// a page moves focus without an import: by what it registers, and in what
/// order. A node that comes back does not regain focus by itself.
#[test]
fn spec_10_3_2_focus_lost_when_node_disappears() {
    use vy_abi::event::{FOCUS, KEY_DOWN};
    let mut rt = load(&focus_module());
    rt.init(100, 100, 1.0).unwrap();
    rt.frame().unwrap();
    rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(rt.focus(), Some(2));
    recorded(&mut rt);

    // The page stops registering the button; the next frame drops focus.
    rt.event(103, 0, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    assert_eq!(rt.focus(), None, "the node is gone, so is focus");
    assert_eq!(
        recorded(&mut rt),
        vec![(FOCUS, 2, 0, 0)],
        "FOCUS out after the frame, neither keyboard nor pointer"
    );
    assert!(
        rt.wants_frame(),
        "the module answered 1 to the FOCUS out: it redraws without the ring"
    );
    rt.frame().unwrap();
    assert!(
        recorded(&mut rt).is_empty(),
        "reported once; nothing has focus so nothing more is lost"
    );

    // From nothing, Tab goes to the first focusable node now registered.
    rt.event(KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(recorded(&mut rt), vec![(FOCUS, 3, 1, 1)]);

    // The button comes back: focus stays where it is, Shift+Tab reaches it.
    rt.event(103, 0, 0, 0, 0).unwrap();
    rt.frame().unwrap();
    assert_eq!(rt.focus(), Some(3));
    assert!(recorded(&mut rt).is_empty());
    rt.event(KEY_DOWN, key::TAB, modifier::SHIFT, 0, 0).unwrap();
    assert_eq!(recorded(&mut rt), vec![(FOCUS, 3, 0, 1), (FOCUS, 2, 1, 1)]);
}

/// SPEC-10.3.1, SPEC-10.3.2: without a single focusable node Tab is consumed
/// and nothing happens; the module never sees the key.
#[test]
fn spec_10_3_2_tab_with_nothing_focusable() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "key")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (drop (call $log (i32.const 0) (i32.const 0) (i32.const 3)))
                i32.const 1)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame().unwrap();
    assert!(!rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap());
    assert!(!rt
        .event(event::KEY_DOWN, key::TAB, modifier::SHIFT, 0, 0)
        .unwrap());
    assert!(module_logs(&rt).is_empty(), "the module saw no event");
    assert!(!rt.wants_frame());
    assert!(rt.event(event::KEY_DOWN, key::ENTER, 0, 0, 0).unwrap());
    assert_eq!(module_logs(&rt), vec!["key"]);
}

/// A module whose frame draws one `IMAGE` with `resource_id = dt_ms / 10`
/// and `fit = dt_ms % 10`.
fn image_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_image" (func $dl_image (param f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_image (f32.const 0) (f32.const 0) (f32.const 4) (f32.const 2)
                    (i32.div_s (local.get 0) (i32.const 10))
                    (i32.rem_s (local.get 0) (i32.const 10))))
                (drop (call $dl_end))
                i32.const 1)
            {STUBS})"#
    ))
}

fn png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
    let mut img = vy_render::RgbaImage::new(w, h);
    for p in img.data.chunks_exact_mut(4) {
        p.copy_from_slice(&rgba);
    }
    img.encode_png().unwrap()
}

/// SPEC-5.2.3, SPEC-6.5.1, SPEC-4.5.1: `dl_image` takes `fit` 0..=2 (else
/// `E_ARG`, nothing written); the resource is decoded at the first call that
/// names it, and that decoding costs the frame nothing (SPEC-5.3.3: only
/// the opcode's bytes are charged, the same on the first frame as on the
/// next); id 0, an unknown id and an image over 8192 px are `E_RESOURCE`;
/// the decoded image reaches the pixels through the runtime's cache.
#[test]
fn spec_5_2_3_dl_image_fit_and_resources() {
    let red = png(2, 1, [255, 0, 0, 255]);
    let huge = png(limits::MAX_IMAGE_SIDE_PX + 1, 1, [0, 255, 0, 255]);
    let bad = b"not an image".to_vec();
    let opts = Options {
        resources: vec![
            vy_render::Resource::with_size(red, 2, 1),
            vy_render::Resource::new(huge),
            vy_render::Resource::new(bad),
        ],
        ..Options::default()
    };
    let bytes = image_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(4, 2, 1.0).unwrap();
    assert_eq!(rt.image_cache().decodes(), 0, "nothing decoded before use");

    // fit 3 with resource 1: E_ARG, no decode, no op.
    let dl = rt.frame_with_dt(13).unwrap().to_vec();
    assert_eq!(vy_dl::decode(&dl).unwrap().len(), 0);
    assert_eq!(host_logs(&rt), vec!["dl_image: E_ARG"]);
    assert_eq!(rt.image_cache().decodes(), 0);

    // fit 0..=2 with resource 1: decoded once, on the first call, for free.
    for fit_mode in [0, 1, 2] {
        let dl = rt.frame_with_dt(10 + fit_mode).unwrap().to_vec();
        let ops = vy_dl::decode(&dl).unwrap();
        assert!(
            matches!(ops[0], vy_dl::Op::Image { resource_id: 1, fit, .. } if fit == fit_mode as u8),
            "{ops:?}"
        );
        assert_eq!(rt.image_cache().decodes(), 1);
        assert_eq!(
            rt.last_frame().host_fuel,
            (20 + 1) * FUEL_PER_DRAW_BYTE,
            "only the IMAGE op and END are charged, decoding is not"
        );
    }
    let images = rt.image_cache();
    let img = vy_render::render(rt.display_list(), 4, 2, 1.0, &mut TextEngine::new(), images)
        .unwrap()
        .image;
    assert_eq!(
        img.pixel(3, 1).unwrap(),
        [255, 0, 0, 255],
        "stretched over 4x2"
    );

    // Refusals: id 0 (the module), id 4 (none), id 2 (too large), id 3 (not a PNG).
    for (dt, log) in [
        (0, "dl_image: E_RESOURCE"),
        (40, "dl_image: E_RESOURCE"),
        (
            20,
            "dl_image: resource 2: 8193x1 px exceeds 8192 px per side (SPEC-6.5.1)",
        ),
        (30, "dl_image: resource 3: cannot decode image: "),
    ] {
        let before = rt.logs().len();
        let dl = rt.frame_with_dt(dt).unwrap().to_vec();
        assert_eq!(
            vy_dl::decode(&dl).unwrap().len(),
            0,
            "dt {dt}: nothing written"
        );
        let new = host_logs(&rt)[before..].to_vec();
        assert!(new[0].starts_with(log), "dt {dt}: {new:?}");
        assert_eq!(
            new.last().unwrap(),
            "dl_image: E_RESOURCE",
            "dt {dt}: {new:?}"
        );
    }
    assert_eq!(
        rt.image_cache().decodes(),
        3,
        "each resource decoded at most once"
    );
    assert!(!rt.is_suspended());
}

/// SPEC-8.1.2, SPEC-6.5.1: an image whose decoded size differs from the
/// size the manifest declares for it is `E_RESOURCE` at its first
/// `dl_image`, logged with both sizes, and never drawn; the right size and
/// an undeclared size both decode.
#[test]
fn spec_8_1_2_declared_image_size_is_checked() {
    let two = png(2, 1, [255, 0, 0, 255]);
    let opts = Options {
        resources: vec![
            vy_render::Resource::with_size(two.clone(), 2, 1),
            vy_render::Resource::with_size(two.clone(), 1, 2),
            vy_render::Resource::new(two),
        ],
        ..Options::default()
    };
    let bytes = image_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(4, 2, 1.0).unwrap();
    for (id, ok) in [(1, true), (2, false), (3, true)] {
        let before = rt.logs().len();
        let dl = rt.frame_with_dt(id * 10).unwrap().to_vec();
        assert_eq!(
            vy_dl::decode(&dl).unwrap().len(),
            usize::from(ok),
            "resource {id}"
        );
        assert_eq!(rt.last_frame().ops_reported, 1);
        let new = host_logs(&rt)[before..].to_vec();
        if ok {
            assert!(new.is_empty(), "{new:?}");
        } else {
            assert_eq!(
                new,
                vec![
                    "dl_image: resource 2: 2x1 px but the manifest says 1x2 (SPEC-8.1.2)"
                        .to_string(),
                    "dl_image: E_RESOURCE".to_string()
                ]
            );
        }
    }
    assert!(matches!(
        rt.image_cache().get(2),
        Err(vy_render::ImageError::SizeMismatch { .. })
    ));
    assert_eq!(
        rt.image_cache().decoded_bytes(),
        2 * 8,
        "the refused image holds no pixels"
    );
}

/// SPEC-9.3.11: a page that draws one image after another, more than there is
/// room for in all, draws each of them: a frame lets go of what the frames
/// before it drew.
#[test]
fn spec_9_3_11_a_page_draws_more_images_than_there_is_room_for() {
    let two = |c: u8| vy_render::Resource::with_size(png(2, 1, [c, 0, 0, 255]), 2, 1);
    let opts = Options {
        resources: vec![two(1), two(2), two(3)],
        ..Options::default()
    };
    let bytes = image_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.host_mut().images.hold_at_most(16);
    rt.init(4, 2, 1.0).unwrap();
    let mut held = std::collections::BTreeSet::new();
    for id in [1u16, 2, 3, 3, 1, 2, 2, 1] {
        let dl = rt.frame_with_dt(i32::from(id) * 10).unwrap().to_vec();
        assert_eq!(vy_dl::decode(&dl).unwrap().len(), 1, "resource {id}");
        for gone in rt.take_dropped_images() {
            assert!(held.remove(&gone), "{gone} was held");
        }
        held.insert(id);
        assert!(held.len() <= 2, "never more than there is room for");
        assert_eq!(rt.image_cache().get(id).unwrap().data[0], id as u8);
        assert_eq!(rt.image_cache().decoded_bytes(), 8 * held.len());
    }
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    assert_eq!(rt.image_cache().decodes(), 3 + 2);
}

/// SPEC-9.3.11, review 0196: a frame lets go of nothing it has drawn itself,
/// however many lists it has: a page cannot have two images decoded over and
/// over in one frame.
#[test]
fn spec_9_3_11_many_lists_in_a_frame_decode_nothing_twice() {
    let two = |c: u8| vy_render::Resource::with_size(png(2, 1, [c, 0, 0, 255]), 2, 1);
    let opts = Options {
        resources: vec![two(1), two(2)],
        ..Options::default()
    };
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_image" (func $dl_image (param f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $n i32)
                (loop $again
                    (drop (call $dl_begin))
                    (drop (call $dl_image (f32.const 0) (f32.const 0) (f32.const 4) (f32.const 2)
                        (i32.add (i32.and (local.get $n) (i32.const 1)) (i32.const 1))
                        (i32.const 0)))
                    (drop (call $dl_end))
                    (local.set $n (i32.add (local.get $n) (i32.const 1)))
                    (br_if $again (i32.lt_s (local.get $n) (i32.const 50))))
                i32.const 1)
            {STUBS})"#
    ));
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.host_mut().images.hold_at_most(8);
    rt.init(4, 2, 1.0).unwrap();
    rt.frame_with_dt(16).unwrap();
    assert_eq!(rt.image_cache().decodes(), 1);
    for _ in 0..10 {
        rt.frame_with_dt(16).unwrap();
    }
    assert!(rt.image_cache().decodes() <= 3);
}

/// SPEC-8.2.1, SPEC-8.2.2: the headless host grants capabilities by their
/// six canonical names and nothing else; a granted `ime` makes `ime_begin`
/// succeed where it was `E_DENIED` (SPEC-5.2.6, SPEC-5.3.1).
#[test]
fn spec_8_2_1_capabilities_from_names() {
    let caps = Capabilities::from_names(["ime", "storage"]).unwrap();
    assert!(caps.ime && caps.storage && !caps.net && !caps.clipboard);
    assert!(caps.has(vy_abi::cap::IME) && !caps.has(vy_abi::cap::NET));
    assert!(!caps.has(0) && !caps.has(7));
    assert_eq!(
        Capabilities::from_names(["ime", "file"]),
        Err("file".into())
    );
    assert_eq!(
        Capabilities::from_names(vy_abi::cap::NAMES).unwrap(),
        Capabilities {
            net: true,
            storage: true,
            clipboard: true,
            hires_time: true,
            ime: true,
            persist_frame: true,
        }
    );
    assert_eq!(
        Capabilities::from_names([]).unwrap(),
        Capabilities::default()
    );

    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "ime_begin" (func $ime_begin (param f32 f32 f32 f32) (result i32)))
            (import "vy" "ime_end" (func $ime_end (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $ime_begin (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1)))
                (drop (call $ime_end))
                i32.const 0)
            {STUBS})"#
    ));
    for (names, denied) in [(vec![], 2), (vec!["ime"], 0)] {
        let opts = Options {
            capabilities: Capabilities::from_names(names).unwrap(),
            ..Options::default()
        };
        let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
        rt.init(10, 10, 1.0).unwrap();
        rt.frame_with_dt(0).unwrap();
        let logs = host_logs(&rt);
        assert_eq!(logs.len(), denied, "{logs:?}");
        assert!(logs.iter().all(|l| l.contains("E_DENIED")));
    }
}

/// SPEC-D.1.1, SPEC-E.1.1, SPEC-G.1.1, SPEC-H.1.1, SPEC-I.1.1, SPEC-J.1.1,
/// SPEC-K.1.1: a client tells every page what it is. `vy_init` gets
/// `abi_minor` 10 and `abi_version()` returns 110 in a 1.10 client, whatever
/// minor version the page's manifest declares: the client's own, not the
/// page's (SPEC-L.1.1, SPEC-M.1.1).
#[test]
fn spec_d_1_1_a_page_is_told_the_clients_own_version() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "abi_version" (func $abi_version (result i32)))
            (memory (export "memory") 1)
            (global $minor (mut i32) (i32.const -1))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (global.set $minor (local.get 0))
                (i32.const 0))
            (func (export "vy_frame") (param i32) (result i32)
                (select (global.get $minor) (call $abi_version) (i32.eqz (local.get 0))))
            {STUBS})"#
    ));
    for declared in [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10] {
        let opts = Options {
            abi_minor: declared,
            ..Options::default()
        };
        let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
        rt.init(10, 10, 1.0).unwrap();
        rt.frame_with_dt(0).unwrap();
        assert_eq!(
            rt.last_frame().ops_reported,
            10,
            "a page that declares 1.{declared} was given another abi_minor"
        );
        rt.frame_with_dt(1).unwrap();
        assert_eq!(
            rt.last_frame().ops_reported,
            110,
            "abi_version() for a page that declares 1.{declared}"
        );
    }
    assert_eq!((vy_abi::ABI_MINOR, vy_abi::ABI_VERSION), (10, 110));
}

/// SPEC-5.2.1: exit stops the module; later calls report the code.
#[test]
fn spec_5_2_1_exit() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "exit" (func $exit (param i32)))
            (import "vy" "abi_version" (func $abi_version (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 1)) (then (call $exit (i32.const 42))))
                (call $abi_version))
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.last_frame().ops_reported, vy_abi::ABI_VERSION);
    assert!(matches!(rt.frame_with_dt(1), Err(Error::Exited(42))));
    assert_eq!(rt.exit_code(), Some(42));
    assert!(matches!(rt.frame_with_dt(0), Err(Error::Exited(42))));
}

/// A module whose frame runs one import call selected by `dt_ms` and returns
/// the status code the import gave back.
fn status_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_image" (func $dl_image (param f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "dl_path" (func $dl_path (param i32 i32 i32 f32) (result i32)))
            (import "vy" "dl_clip_push" (func $dl_clip_push (param f32 f32 f32 f32 f32) (result i32)))
            (import "vy" "dl_clip_pop" (func $dl_clip_pop (result i32)))
            (import "vy" "ime_begin" (func $ime_begin (param f32 f32 f32 f32) (result i32)))
            (import "vy" "ime_end" (func $ime_end (result i32)))
            (import "vy" "fetch_cancel" (func $fetch_cancel (param i32) (result i32)))
            (import "vy" "state_delete" (func $state_delete (param i32 i32) (result i32)))
            (import "vy" "navigate" (func $navigate (param i32 i32 i32) (result i32)))
            (import "vy" "link_register" (func $link_register (param i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (import "vy" "random" (func $random (param i32 i32) (result i32)))
            (import "vy" "clipboard_write" (func $clipboard_write (param i32 i32) (result i32)))
            (import "vy" "sem_node" (func $sem_node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "vy://example.test/")
            (data (i32.const 32) "ftp://nej")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $r i32)
                (block $done
                    (if (i32.eq (local.get 0) (i32.const 1)) (then
                        (local.set $r (call $log (i32.const 1) (i32.const 0) (i32.const 18))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 2)) (then
                        (local.set $r (call $log (i32.const 1) (i32.const 0) (i32.const -1))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 3)) (then
                        (local.set $r (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const 0))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 4)) (then
                        (drop (call $dl_begin))
                        (local.set $r (call $dl_begin))
                        (drop (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 5)) (then
                        (drop (call $dl_begin))
                        (local.set $r (call $dl_clip_pop))
                        (drop (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 6)) (then
                        (drop (call $dl_begin))
                        (drop (call $dl_clip_push (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0)))
                        (local.set $r (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 7)) (then
                        (drop (call $dl_begin))
                        (local.set $r (call $dl_image (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 1) (i32.const 0)))
                        (drop (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 8)) (then
                        (drop (call $dl_begin))
                        (local.set $r (call $dl_path (i32.const 0) (i32.const 5) (i32.const 0) (f32.const 0)))
                        (drop (call $dl_end))
                        (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 9)) (then
                        (local.set $r (call $ime_begin (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 10)) (then
                        (local.set $r (call $ime_end)) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 11)) (then
                        (local.set $r (call $fetch_cancel (i32.const 1))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 12)) (then
                        (local.set $r (call $state_delete (i32.const 0) (i32.const 1))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 13)) (then
                        (local.set $r (call $navigate (i32.const 32) (i32.const 9) (i32.const 0))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 14)) (then
                        (local.set $r (call $navigate (i32.const 0) (i32.const 18) (i32.const 0))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 15)) (then
                        (local.set $r (call $link_register (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 18))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 16)) (then
                        (local.set $r (call $random (i32.const 0) (i32.const 8))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 17)) (then
                        (local.set $r (call $random (i32.const 65530) (i32.const 8))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 18)) (then
                        (local.set $r (call $clipboard_write (i32.const 0) (i32.const 18))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 19)) (then
                        (local.set $r (call $sem_node (i32.const 1) (i32.const 0) (i32.const 99) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 0))) (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 20)) (then
                        (drop (call $sem_node (i32.const 7) (i32.const 0) (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 0)))
                        (local.set $r (call $sem_node (i32.const 7) (i32.const 0) (i32.const 2) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 0)))
                        (br $done)))
                    (if (i32.eq (local.get 0) (i32.const 21)) (then
                        (drop (call $dl_begin))
                        (local.set $r (call $dl_end))
                        (br $done))))
                local.get $r)
            {STUBS})"#
    ))
}

/// SPEC-5.3.1, SPEC-5.3.2, SPEC-6.1.4, SPEC-5.2.1, SPEC-5.2.3, SPEC-5.2.6,
/// SPEC-5.2.7, SPEC-5.2.9, SPEC-5.2.10, SPEC-5.2.11, SPEC-5.2.12,
/// SPEC-5.2.13: every import that can refuse a call returns the status code
/// of appendix A to the module, the same code the host logs, and `OK` when
/// the call went through.
#[test]
fn spec_5_3_1_status_codes_reach_the_module() {
    let cases: [(i32, &str, i32); 21] = [
        (1, "log ok", err::OK),
        (2, "log negative len", err::E_ARG),
        (3, "dl_rect outside begin/end", err::E_DL_STATE),
        (4, "dl_begin while open", err::E_DL_STATE),
        (5, "dl_clip_pop without push", err::E_DL_CLIP),
        (6, "dl_end with an open clip", err::E_DL_CLIP),
        (7, "dl_image without resources", err::E_RESOURCE),
        (8, "dl_path with 5 bytes", err::E_ARG),
        (9, "ime_begin without ime", err::E_DENIED),
        (10, "ime_end without ime", err::E_DENIED),
        (11, "fetch_cancel without net", err::E_DENIED),
        (12, "state_delete without storage", err::E_DENIED),
        (13, "navigate ftp://", err::E_ARG),
        (14, "navigate headless", err::E_DENIED),
        (15, "link_register ok", err::OK),
        (16, "random ok", err::OK),
        (17, "random past memory", err::E_ARG),
        (18, "clipboard_write without clipboard", err::E_DENIED),
        (19, "sem_node bad role", err::E_ARG),
        (20, "sem_node duplicate id", err::E_ARG),
        (21, "dl_end ok", err::OK),
    ];
    let mut rt = load(&status_module());
    rt.init(10, 10, 1.0).unwrap();
    for (case, what, expect) in cases {
        let before = rt.logs().len();
        rt.frame_with_dt(case).unwrap();
        assert_eq!(rt.last_frame().ops_reported, expect, "case {case}: {what}");
        let logged = rt.logs()[before..]
            .iter()
            .filter(|l| l.source == LogSource::Host)
            .any(|l| l.message.contains(host::err_name(expect)));
        assert_eq!(
            logged,
            expect != err::OK,
            "case {case}: {what} logged as refused"
        );
    }
    assert!(!rt.is_suspended());
}

/// SPEC-5.2.13: a node id already registered in the same frame is `E_ARG`
/// and the second node is dropped; the next frame starts with a clean slate.
#[test]
fn spec_5_2_13_duplicate_node_id_refused() {
    let mut rt = load(&status_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(20).unwrap();
    assert_eq!(rt.last_frame().ops_reported, err::E_ARG);
    let tree = rt.semantic_tree();
    assert_eq!(tree.len(), 1, "{tree:?}");
    assert_eq!(
        (tree[0].id, tree[0].role),
        (7, vy_abi::role::TEXT),
        "the first one stays"
    );
    assert_eq!(host_logs(&rt), vec!["sem_node: E_ARG"]);
    rt.frame_with_dt(20).unwrap();
    assert_eq!(
        rt.semantic_tree().len(),
        1,
        "a new frame, the same id is free again"
    );
}

/// SPEC-5.3.3, SPEC-9.3.2, SPEC-5.2.13: a frame of 65 536 nodes is legal,
/// and the host's own work for it must stay linear in the node count. The
/// duplicate-id check used to scan the whole tree per call, which made the
/// legal maximum cost the host seconds (3 s in release, 10 s in debug)
/// that no fuel paid for; a set lookup keeps it well under a second even in
/// debug. The bound here is loose on purpose: it only has to tell linear
/// from quadratic on a slow CI machine.
#[test]
fn spec_5_3_3_full_tree_costs_linear_host_time() {
    let nodes = limits::MAX_SEM_NODES_PER_FRAME as i32;
    let mut rt = load(&frame_caps_module());
    rt.init(10, 10, 1.0).unwrap();
    let start = std::time::Instant::now();
    rt.event(0, nodes, 0, 0, 0).unwrap();
    let took = start.elapsed();
    assert_eq!(rt.semantic_tree().len(), nodes as usize);
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    assert!(
        took < std::time::Duration::from_secs(5),
        "65 536 sem_node calls took {took:?}: the duplicate check is not linear (SPEC-5.3.3)"
    );
    // The set is per frame like the tree: the same ids are free again.
    rt.frame_with_dt(0).unwrap();
    rt.event(0, nodes, 0, 0, 0).unwrap();
    assert_eq!(rt.semantic_tree().len(), nodes as usize);
    assert!(host_logs(&rt).is_empty());
}

/// A module that registers `a` links with ids from `b` in `vy_event` and
/// draws an empty frame in `vy_frame`.
fn links_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "link_register" (func $link_register (param i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "vy://example.test/")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $link_register (i32.const 1) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 18)))
                (drop (call $dl_end))
                i32.const 1)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $i i32)
                (local $r i32)
                (block (loop
                    (br_if 1 (i32.ge_s (local.get $i) (local.get 1)))
                    (local.set $r (call $link_register (i32.add (local.get 2) (local.get $i)) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (i32.const 0) (i32.const 18)))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br 0)))
                local.get $r)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-5.2.10, SPEC-9.3.2: links live per frame: `dl_begin` empties the
/// list, the same id in one frame replaces the earlier rectangle, and the
/// 4 097th link of a frame is `E_DL_FULL`.
#[test]
fn spec_5_2_10_links_per_frame() {
    let mut rt = load(&links_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.links().len(), 1, "the frame's own link");
    rt.event(0, 10, 100, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::OK);
    assert_eq!(rt.links().len(), 11, "links from events add to the frame's");
    rt.event(0, 1, 100, 0, 0).unwrap();
    assert_eq!(rt.links().len(), 11, "same id replaces, never duplicates");
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.links().len(), 1, "dl_begin emptied the list");
    let cap = limits::MAX_LINKS_PER_FRAME as i32;
    rt.event(0, cap - 1, 1000, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::OK);
    assert_eq!(rt.links().len(), cap as usize);
    rt.event(0, 1, 999_999, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_DL_FULL, "the 4 097th link");
    assert_eq!(rt.links().len(), cap as usize);
    assert_eq!(host_logs(&rt), vec!["link_register: E_DL_FULL"]);
    rt.frame_with_dt(0).unwrap();
    assert_eq!(rt.links().len(), 1, "and the next frame is free again");
}

/// SPEC-2.1.6, SPEC-4.1.4: a trapping module is reported, not interpreted around.
#[test]
fn spec_4_1_4_trap_is_reported() {
    let bytes = wasm(&format!(
        r#"(module
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) unreachable)
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    assert!(matches!(rt.frame_with_dt(0), Err(Error::Trap(_))));
    assert!(matches!(
        Runtime::load(b"garbage", &sha256(b"garbage"), Options::default()),
        Err(Error::Invalid(_))
    ));
}

/// SPEC-5.2.7, SPEC-9.1.1: under `Transport::External` a `fetch_begin`
/// that passed every gate is queued for the host process with its
/// method, URL and body, `fetch_poll` is 0 meanwhile, and
/// `fetch_complete` brings the response: `FETCH_DONE` with the status
/// and length, the body readable to its end; a cancelled request's
/// response is dropped; a transport failure is a negative status with
/// no body; nothing is queued for a refused call.
#[test]
fn spec_5_2_7_external_transport_queues_requests() {
    let bytes = fetch_module();
    let opts = Options {
        capabilities: Capabilities::from_names(["net"]).unwrap(),
        net_origins: vec!["https://chat.example".into()],
        transport: Transport::External,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    let call = |rt: &mut Runtime, kind: i32, a: i32, b: i32| {
        rt.event(kind, a, b, 0, 0).unwrap();
        rt.last_event_result()
    };
    assert_eq!(call(&mut rt, 200, 0, 0), 1, "first request id");
    assert_eq!(call(&mut rt, 200, 1, 0), err::E_ORIGIN, "foreign origin");
    assert_eq!(call(&mut rt, 200, 0, 0), 2);
    let queued = rt.take_fetch_requests();
    assert_eq!(
        queued,
        vec![
            FetchRequest {
                id: 1,
                method: vy_abi::method::POST,
                url: API.into(),
                body: br#"{"text":"hej"}"#.to_vec(),
            },
            FetchRequest {
                id: 2,
                method: vy_abi::method::POST,
                url: API.into(),
                body: br#"{"text":"hej"}"#.to_vec(),
            },
        ],
        "only calls that passed every gate are queued"
    );
    assert!(rt.take_fetch_requests().is_empty(), "taken once");
    assert_eq!(call(&mut rt, 201, 1, 0), 0, "poll: on its way");
    assert_eq!(rt.fetch_done().unwrap(), None, "nothing answered yet");
    assert_eq!((rt.open_fetches(), rt.pending_fetches()), (2, 2));

    // The host process answers request 2 first; order of arrival rules.
    assert_eq!(
        rt.fetch_complete(2, 201, b"created".to_vec()).unwrap(),
        Some(true)
    );
    assert_eq!(fetch_done_events(&mut rt), vec![(2, 201, 7)]);
    assert_eq!(call(&mut rt, 201, 2, 0), 1, "poll: readable");
    assert_eq!(call(&mut rt, 201, 1, 0), 0, "the other still on its way");
    assert_eq!(call(&mut rt, 202, 2, 64), 7);
    assert_eq!(rt.read_memory(2048, 7), b"created");
    assert_eq!(call(&mut rt, 202, 2, 64), 0, "the end closes it");
    assert_eq!(rt.open_fetches(), 1);

    // Cancelled before the answer: the answer is dropped, no event.
    assert_eq!(call(&mut rt, 203, 1, 0), err::OK);
    assert_eq!(rt.fetch_complete(1, 200, b"late".to_vec()).unwrap(), None);
    assert_eq!(fetch_done_events(&mut rt), vec![]);
    assert_eq!(rt.open_fetches(), 0);

    // A transport failure: E_NET as the status, no body (SPEC-5.2.7).
    assert_eq!(call(&mut rt, 200, 0, 0), 3);
    assert_eq!(rt.take_fetch_requests().len(), 1);
    assert_eq!(
        rt.fetch_complete(3, err::E_NET, Vec::new()).unwrap(),
        Some(true)
    );
    assert_eq!(fetch_done_events(&mut rt), vec![(3, err::E_NET, 0)]);
    assert_eq!(call(&mut rt, 202, 3, 64), 0);
    // An answer twice, or for an unknown id, is nothing.
    assert_eq!(rt.fetch_complete(3, 200, Vec::new()).unwrap(), None);
    assert_eq!(rt.fetch_complete(99, 200, Vec::new()).unwrap(), None);
    // The canned transport never queues anything.
    let mut canned = fetch_runtime(vec![], &["https://chat.example"]);
    assert_eq!(call(&mut canned, 200, 0, 0), err::E_DENIED);
    assert!(canned.take_fetch_requests().is_empty());
}

/// SPEC-5.2.10, SPEC-2.1.7: with navigation on, `navigate` is `OK` for
/// `vy://` and `https://` and the shell takes the addresses in order with
/// their `replace` flags; anything else stays `E_ARG`; the headless host
/// still denies and queues nothing.
#[test]
fn spec_5_2_10_navigate_queues_for_the_shell() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "navigate" (func $navigate (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "vy://example.test/a")
            (data (i32.const 32) "https://example.test/b")
            (data (i32.const 64) "ftp://nej")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 100)) (then
                    (return (call $navigate (i32.const 0) (i32.const 19) (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 101)) (then
                    (return (call $navigate (i32.const 32) (i32.const 22) (local.get 1)))))
                (call $navigate (i32.const 64) (i32.const 9) (i32.const 0)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let call = |rt: &mut Runtime, kind: i32, replace: i32| {
        rt.event(kind, replace, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    let opts = Options {
        navigation: true,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    assert_eq!(call(&mut rt, 100, 0), err::OK);
    assert_eq!(call(&mut rt, 101, 1), err::OK);
    assert_eq!(call(&mut rt, 102, 0), err::E_ARG, "ftp:// is not navigable");
    assert_eq!(
        rt.take_navigations(),
        vec![
            Navigation {
                url: "vy://example.test/a".into(),
                replace: false
            },
            Navigation {
                url: "https://example.test/b".into(),
                replace: true
            },
        ]
    );
    assert!(rt.take_navigations().is_empty());
    let mut headless = load(&bytes);
    headless.init(10, 10, 1.0).unwrap();
    assert_eq!(call(&mut headless, 100, 0), err::E_DENIED);
    assert!(headless.take_navigations().is_empty());
}

/// SPEC-9.2.1, SPEC-A.2.1, SPEC-5.3.1: a capability granted or revoked
/// while the page runs reaches the module as `CAPABILITY` (`a` the id,
/// `b` 1 or 0) and takes effect at the next import call; an id outside
/// 1.0 is refused and delivers nothing.
#[test]
fn spec_9_2_1_capability_change_at_runtime() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "clipboard_write" (func $clipboard_write (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "kopia")
            (global $last (mut i32) (i32.const -1))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 32)) (then
                    (global.set $last (i32.add (i32.mul (local.get 1) (i32.const 10)) (local.get 2)))
                    (return (i32.const 1))))
                (if (i32.eq (local.get 0) (i32.const 100)) (then
                    (return (call $clipboard_write (i32.const 0) (i32.const 5)))))
                global.get $last)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let opts = Options {
        clipboard: Some(Vec::new()),
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    rt.event(100, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_DENIED, "not granted yet");
    assert!(!rt.capabilities().clipboard);
    assert!(rt.set_capability(vy_abi::cap::CLIPBOARD, true).unwrap());
    assert!(rt.capabilities().clipboard);
    rt.event(101, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), 31, "CAPABILITY a=3 b=1");
    rt.event(100, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::OK);
    assert_eq!(rt.clipboard(), Some(&b"kopia"[..]));
    assert!(rt.set_capability(vy_abi::cap::CLIPBOARD, false).unwrap());
    rt.event(101, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), 30, "CAPABILITY a=3 b=0");
    rt.event(100, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), err::E_DENIED, "revoked");
    assert!(matches!(rt.set_capability(7, true), Err(Error::Trap(_))));
    rt.event(101, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), 30, "nothing delivered for id 7");
    assert_eq!(rt.capabilities().names(), vec![] as Vec<&str>);
    let mut caps = Capabilities::default();
    assert!(caps.set(vy_abi::cap::NET, true));
    assert!(caps.set(vy_abi::cap::IME, true));
    assert!(!caps.set(0, true));
    assert_eq!(caps.names(), vec!["net", "ime"]);
    rt.set_clipboard(Some(b"ny".to_vec()));
    assert_eq!(rt.clipboard(), Some(&b"ny"[..]));
}

/// SPEC-5.2.11, SPEC-5.1.2: with `ClockSource::External` the module's
/// clock is what the host process set last, never goes backwards, and
/// feeds `dt_ms`; `random` under `RandomSource::ChaCha20` gives a
/// different stream from the headless seed and the same stream for the
/// same key, so a recorded session replays exactly (SPEC-11.4.1).
#[test]
fn spec_5_2_11_external_clock_and_keyed_random() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "now_ms" (func $now_ms (result i64)))
            (import "vy" "random" (func $random (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const -7)) (then
                    (drop (call $random (i32.const 0) (i32.const 8)))
                    (return (i32.load (i32.const 0)))))
                (i32.wrap_i64 (call $now_ms)))
            {STUBS})"#
    ));
    let opts = Options {
        clock: ClockSource::External,
        random: RandomSource::ChaCha20([7; 32]),
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    rt.set_clock_ms(1_000);
    rt.frame().unwrap();
    assert_eq!(rt.last_frame().ops_reported, 1_000);
    rt.frame().unwrap();
    assert_eq!(rt.now_ms(), 1_000, "no advance without the host");
    rt.set_clock_ms(900);
    assert_eq!(rt.now_ms(), 1_000, "never backwards");
    rt.set_clock_ms(1_016);
    rt.frame().unwrap();
    assert_eq!(rt.last_frame().ops_reported, 1_016);
    let draw = |source: RandomSource| {
        let opts = Options {
            random: source,
            ..Options::default()
        };
        let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
        rt.init(10, 10, 1.0).unwrap();
        rt.frame_with_dt(-7).unwrap();
        rt.last_frame().ops_reported
    };
    let a = draw(RandomSource::ChaCha20([7; 32]));
    assert_eq!(
        a,
        draw(RandomSource::ChaCha20([7; 32])),
        "same key, same stream"
    );
    assert_ne!(a, draw(RandomSource::ChaCha20([8; 32])));
    assert_ne!(a, draw(RandomSource::default()));
    assert_eq!(draw(RandomSource::default()), draw(RandomSource::default()));
    // The headless clock is untouched by set_clock_ms.
    let mut headless = load(&bytes);
    headless.init(10, 10, 1.0).unwrap();
    headless.set_clock_ms(5_000);
    headless.frame().unwrap();
    assert_eq!(headless.last_frame().ops_reported, 0);
}

/// SPEC-7.1.3, SPEC-5.2.8: plain `http://` is fetchable only on loopback
/// and only to an origin the manifest names: a page served from
/// `vy://localhost:<port>` reaches its own `http://localhost:<port>`, while
/// `http://` to another host is `E_ARG` as before, another loopback origin
/// is `E_ORIGIN`, user info does not smuggle a host past the check, and an
/// empty list (no manifest) reaches no origin, plain http included. The
/// tab process knows only the manifest's list; `plain_http_allowed` is the
/// rule the host process, which knows the page's address, applies on top:
/// a page reaches only its own loopback origin.
#[test]
fn spec_7_1_3_plain_http_only_to_a_listed_loopback_origin() {
    let module = wasm(&format!(
        r#"(module
            (import "vy" "fetch_begin" (func $fetch_begin (param i32 i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "http://localhost:8081/_dev/state")
            (data (i32.const 64) "http://127.0.0.1:8081/_dev/state")
            (data (i32.const 128) "http://chat.example/api")
            (data (i32.const 192) "http://localhost:8081@evil.example/")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 1) (i32.const 1)) (then
                    (return (call $fetch_begin (i32.const 0) (i32.const 64) (i32.const 32) (i32.const 0) (i32.const 0)))))
                (if (i32.eq (local.get 1) (i32.const 2)) (then
                    (return (call $fetch_begin (i32.const 0) (i32.const 128) (i32.const 23) (i32.const 0) (i32.const 0)))))
                (if (i32.eq (local.get 1) (i32.const 3)) (then
                    (return (call $fetch_begin (i32.const 0) (i32.const 192) (i32.const 35) (i32.const 0) (i32.const 0)))))
                (call $fetch_begin (i32.const 0) (i32.const 0) (i32.const 32) (i32.const 0) (i32.const 0)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let state = CannedResponse {
        url: "http://localhost:8081/_dev/state".into(),
        status: 200,
        body: b"{}".to_vec(),
    };
    let runtime = |origins: &[&str]| {
        let opts = Options {
            capabilities: Capabilities::from_names(["net"]).unwrap(),
            fetch: vec![state.clone()],
            net_origins: origins.iter().map(|o| o.to_string()).collect(),
            ..Options::default()
        };
        let mut rt = Runtime::load(&module, &sha256(&module), opts).unwrap();
        rt.init(100, 100, 1.0).unwrap();
        rt
    };
    let call = |rt: &mut Runtime, which: i32| {
        rt.event(200, which, 0, 0, 0).unwrap();
        rt.last_event_result()
    };

    let mut rt = runtime(&["http://localhost:8081"]);
    assert_eq!(call(&mut rt, 0), 1, "the listed loopback origin");
    assert_eq!(rt.open_fetches(), 1);
    assert_eq!(call(&mut rt, 1), err::E_ORIGIN, "another loopback origin");
    assert_eq!(call(&mut rt, 2), err::E_ARG, "http:// to a remote host");
    assert_eq!(call(&mut rt, 3), err::E_ARG, "user info hides the host");
    assert_eq!(rt.open_fetches(), 1, "no request for any of them");

    let mut open = runtime(&[]);
    assert_eq!(
        call(&mut open, 0),
        err::E_ORIGIN,
        "an empty list (no manifest) reaches nothing, plain http included"
    );
    let mut https_only = runtime(&["https://localhost:8081"]);
    assert_eq!(
        call(&mut https_only, 0),
        err::E_ORIGIN,
        "the scheme is part of the origin"
    );

    assert_eq!(
        origin_of("http://LOCALHOST:8081/a?b").as_deref(),
        Some("http://localhost:8081")
    );
    assert_eq!(
        origin_of("http://localhost").as_deref(),
        Some("http://localhost")
    );
    assert_eq!(
        origin_of("http://[::1]:9/").as_deref(),
        Some("http://[::1]:9")
    );
    assert_eq!(
        origin_of("http://127.0.0.1/").as_deref(),
        Some("http://127.0.0.1")
    );
    for refused in [
        "http://localhost.evil.example/",
        "http://localhost:/",
        "http://localhost:80a/",
        "http://127.0.0.2/",
        "http://[::1]x/",
        "http://user@localhost/",
        "http:///x",
    ] {
        assert_eq!(origin_of(refused), None, "{refused}");
    }
    assert_eq!(
        origin_of("https://localhost:8081/").as_deref(),
        Some("https://localhost:8081")
    );

    // The host process's rule for plain http, given the page's address:
    // its own loopback origin and nothing else.
    assert!(plain_http_allowed(
        "http://localhost:8081",
        "localhost:8081"
    ));
    assert!(plain_http_allowed(
        "http://localhost:8081",
        "LOCALHOST:8081"
    ));
    assert!(
        !plain_http_allowed("http://localhost:8081", "localhost:8080"),
        "another port"
    );
    assert!(
        !plain_http_allowed("http://localhost:8081", "127.0.0.1:8081"),
        "another name"
    );
    assert!(
        !plain_http_allowed("http://localhost:8081", "page.example"),
        "a remote page"
    );
    assert!(
        !plain_http_allowed("http://page.example", "page.example"),
        "not loopback"
    );
    assert!(
        plain_http_allowed("https://api.example", "page.example"),
        "https is not this rule"
    );
}

/// A fresh directory under the temporary directory for one test.
fn cache_dir(tag: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("vy-code-{tag}-{}-{nanos}", std::process::id()))
}

/// The entries (`*.code`) in a cache directory.
fn entries(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<_> = read
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "code"))
        .collect();
    out.sort();
    out
}

fn cached_load(bytes: &[u8], cache: CompileCache) -> Runtime {
    let opts = Options {
        compile_cache: cache,
        ..Options::default()
    };
    Runtime::load(bytes, &sha256(bytes), opts).unwrap()
}

/// A load as a tab process does it: offered `code` by the host.
fn hosted_load(bytes: &[u8], code: Option<Vec<u8>>) -> Runtime {
    cached_load(bytes, CompileCache::Host { code })
}

/// The first two frames of a loaded module, for comparing instances.
fn two_frames(mut rt: Runtime) -> Vec<Vec<u8>> {
    rt.init(120, 60, 1.0).unwrap();
    let a = rt.frame().unwrap().to_vec();
    let b = rt.frame().unwrap().to_vec();
    vec![a, b]
}

/// SPEC-13.1.4: a runtime whose host holds the cache compiles a module it
/// is offered no code for and keeps the serialized module for the host;
/// the host's store keeps it, and a later load offered that code takes the
/// module from it instead of compiling and draws exactly what a compiled
/// one draws. The default is no cache, which keeps nothing.
#[test]
fn spec_13_1_4_compile_cache_hit_skips_compilation() {
    let bytes = drawing_module();
    let dir = cache_dir("hit");
    let mut off = cached_load(&bytes, CompileCache::Off);
    assert_eq!(off.load_stats().source, CompileSource::Compiled);
    assert_eq!(off.take_code(), None, "Off keeps nothing");
    let reference = two_frames(off);
    assert!(!dir.exists(), "Off touches nothing");

    let mut first = hosted_load(&bytes, None);
    assert_eq!(first.load_stats().source, CompileSource::Compiled);
    assert!(!first.load_stats().refused);
    let code = first.take_code().expect("the serialized module");
    assert_eq!(first.take_code(), None, "handed over once");
    assert_eq!(two_frames(first), reference);

    let store = CodeStore::open(&dir).expect("a private directory");
    let key = CodeKey::of(&bytes);
    assert_eq!(store.get(&key), None);
    store.put(&key, bytes.len(), &code).unwrap();
    assert_eq!(entries(&dir).len(), 1);
    assert_eq!(
        store.size(),
        std::fs::metadata(&entries(&dir)[0]).unwrap().len()
    );

    for _ in 0..2 {
        let offered = store.get(&key).expect("the entry");
        assert_eq!(offered, code);
        let mut rt = hosted_load(&bytes, Some(offered));
        let stats = rt.load_stats();
        assert_eq!(stats.source, CompileSource::CacheHit);
        assert!(!stats.refused);
        assert_eq!(rt.take_code(), None, "a hit has nothing new to keep");
        assert_eq!(two_frames(rt), reference);
    }
    assert_eq!(entries(&dir).len(), 1, "a hit writes nothing");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700, "the directory is the user's alone");
        assert_eq!(mode(&entries(&dir)[0]), 0o600);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.4.2, SPEC-13.1.4 and the threat in docs/notes/m5-polish.md: a
/// key is made from the module's bytes alone, so another module finds
/// nothing of this one's; code that does not deserialize (garbage, a
/// truncated artifact) is refused, the module is compiled after all and
/// the load says so; a damaged, truncated or oversized file is a miss and
/// is removed; code over the size caps is not kept; and a directory group
/// or others may write holds no store at all.
#[test]
fn spec_9_4_2_code_store_keeps_bytes_under_module_keys() {
    let bytes = drawing_module();
    let other = budget_module();
    let dir = cache_dir("trust");
    let store = CodeStore::open(&dir).unwrap();
    let key = CodeKey::of(&bytes);
    assert_eq!(key, CodeKey::of(&bytes), "the same bytes, the same key");
    assert_ne!(key, CodeKey::of(&other));
    let mut one_more = bytes.clone();
    one_more.push(0);
    assert_ne!(key, CodeKey::of(&one_more));
    let name = key.file_name();
    assert!(
        name.len() == 64 + ".code".len()
            && name.ends_with(".code")
            && name[..64].bytes().all(|b| b.is_ascii_hexdigit()),
        "a file name and nothing else: {name}"
    );
    // What the key is made of, in this order: the format's name, so an
    // entry of another format is never found under it, this build's
    // engine, the client's version with its length, and the SHA-256 of
    // the module (granskning 0023:2).
    {
        use sha2::{Digest, Sha256};
        use std::hash::{Hash, Hasher};
        let mut tag = std::collections::hash_map::DefaultHasher::new();
        engine().precompile_compatibility_hash().hash(&mut tag);
        let mut made = Sha256::new();
        made.update(b"VYCODE02");
        made.update(tag.finish().to_le_bytes());
        made.update((CLIENT_VERSION.len() as u64).to_le_bytes());
        made.update(CLIENT_VERSION.as_bytes());
        made.update(sha256(&bytes));
        assert_eq!(name, format!("{}.code", hex(&made.finalize())));
    }

    let code = hosted_load(&bytes, None).take_code().unwrap();
    store.put(&key, bytes.len(), &code).unwrap();
    assert_eq!(store.get(&CodeKey::of(&other)), None, "another module");
    let reference = two_frames(cached_load(&bytes, CompileCache::Off));

    // Code that is not a serialized module: refused, compiled, said.
    for bad in [
        b"not machine code".to_vec(),
        code[..code.len() / 2].to_vec(),
        Vec::new(),
    ] {
        let mut rt = hosted_load(&bytes, Some(bad));
        let stats = rt.load_stats();
        assert_eq!(stats.source, CompileSource::Compiled);
        assert!(stats.refused);
        assert_eq!(rt.take_code().as_ref(), Some(&code), "and offers its own");
        assert_eq!(two_frames(rt), reference);
    }

    // A flipped byte, a truncated file, a bare header, no code at all:
    // misses, and the file is gone.
    let entry = entries(&dir).pop().unwrap();
    let good = std::fs::read(&entry).unwrap();
    assert_eq!(&good[..8], b"VYCODE02");
    assert_eq!(good[8..16], (code.len() as u64).to_le_bytes());
    assert_eq!(good[16..20], crc32fast::hash(&code).to_le_bytes());
    assert_eq!(good[20..], code[..]);
    // One bit anywhere: in the magic, the length, the sum, and the
    // first, a middle and the last byte of the code.
    let flipped = [0, 9, 17, 20, good.len() / 2, good.len() - 1].map(|at| {
        let mut bytes = good.clone();
        bytes[at] ^= 0x40;
        bytes
    });
    // A file with a byte less or a byte more than its header says, and
    // the same two with a header that gives the new length: then the
    // sum is not the sum of what is there.
    let relabel = |mut bytes: Vec<u8>| {
        let len = (bytes.len() - 20) as u64;
        bytes[8..16].copy_from_slice(&len.to_le_bytes());
        bytes
    };
    let shorter = good[..good.len() - 1].to_vec();
    let mut longer = good.clone();
    longer.push(0);
    // Zeroes where the code was, as after a write that never reached
    // the disk.
    let mut blank = good.clone();
    blank[20..].fill(0);
    for damaged in flipped.into_iter().chain([
        good[..good.len() / 2].to_vec(),
        relabel(shorter.clone()),
        shorter,
        relabel(longer.clone()),
        longer,
        blank,
        b"VYCODE02".to_vec(),
        good[..20].to_vec(),
        // A header that is true of no code at all: the length of
        // nothing is 0 and so is its sum.
        [b"VYCODE02".as_slice(), &[0; 12]].concat(),
        Vec::new(),
    ]) {
        std::fs::write(&entry, &damaged).unwrap();
        assert_eq!(store.get(&key), None);
        assert!(!entry.exists(), "a damaged entry is removed");
    }
    // An entry of the format before this one is not read as one.
    let mut old = b"VYCODE01".to_vec();
    old.extend_from_slice(&sha256(&code));
    old.extend_from_slice(&code);
    std::fs::write(&entry, &old).unwrap();
    assert_eq!(store.get(&key), None);
    assert!(!entry.exists());
    store.put(&key, bytes.len(), &code).unwrap();
    assert_eq!(store.get(&key).as_ref(), Some(&code));
    store.remove(&key);
    assert_eq!(store.get(&key), None);

    // The size caps: none, 256 bytes per module byte, 64 MB.
    assert_eq!(store.put(&key, bytes.len(), &[]), Err(PutError::Empty));
    let per_byte = vec![1u8; 10 * MAX_CODE_PER_MODULE_BYTE + 1];
    assert_eq!(store.put(&key, 10, &per_byte), Err(PutError::TooLarge));
    assert_eq!(store.put(&key, 10, &per_byte[..per_byte.len() - 1]), Ok(()));
    let huge = vec![1u8; MAX_CODE_BYTES + 1];
    assert_eq!(
        store.put(&key, usize::MAX, &huge),
        Err(PutError::TooLarge),
        "whatever the module's size"
    );
    assert_eq!(
        store.get(&key).map(|c| c.len()),
        Some(10 * MAX_CODE_PER_MODULE_BYTE),
        "a refused put leaves the entry"
    );
    // An entry over the cap that got there some other way is not read.
    let mut oversized = b"VYCODE02".to_vec();
    oversized.extend_from_slice(&(huge.len() as u64).to_le_bytes());
    oversized.extend_from_slice(&crc32fast::hash(&huge).to_le_bytes());
    oversized.extend_from_slice(&huge);
    std::fs::write(&entry, &oversized).unwrap();
    assert_eq!(store.get(&key), None);
    assert!(!entry.exists());

    // A directory group or others may write is not trusted, before or
    // after the store was opened.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        store.put(&key, bytes.len(), &code).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(CodeStore::open(&dir).is_none());
        assert_eq!(store.get(&key), None);
        assert_eq!(
            store.put(&key, bytes.len(), &code),
            Err(PutError::NotPrivate)
        );
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(store.get(&key).as_ref(), Some(&code), "left untouched");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.4.2 (granskning 0014:1): kept code does not outlive the client
/// version that kept it. The client's version is part of the key, so an
/// entry one version kept is never what another looks up; and a directory
/// stamped by another version, by none, or with something that is no
/// stamp is emptied and stamped when the store is opened, while one this
/// version stamped is left as it is. `clear` empties it on request.
#[test]
fn spec_9_4_2_code_does_not_outlive_its_client_version() {
    let bytes = drawing_module();
    let dir = cache_dir("version");
    let code = hosted_load(&bytes, None).take_code().unwrap();
    let old = "0.0.1";
    assert_ne!(old, CLIENT_VERSION);
    let (key, old_key) = (CodeKey::of(&bytes), CodeKey::of_client(&bytes, old));
    assert_eq!(key, CodeKey::of_client(&bytes, CLIENT_VERSION));
    assert_ne!(key, old_key, "the client's version is in the key");
    assert_ne!(old_key, CodeKey::of_client(&bytes, "0.0.10"));
    let stamp = || std::fs::read_to_string(dir.join(STAMP_FILE)).unwrap();

    // The same directory, an entry under each version's key: each finds
    // its own and nothing of the other's.
    let store = CodeStore::open(&dir).unwrap();
    assert_eq!(stamp(), format!("VYCODE02 {CLIENT_VERSION}\n"));
    store.put(&old_key, bytes.len(), b"kept by 0.0.1").unwrap();
    assert_eq!(store.get(&key), None, "another version's entry is no hit");
    store.put(&key, bytes.len(), &code).unwrap();
    assert_eq!(store.get(&key).as_ref(), Some(&code));
    assert_eq!(store.get(&old_key).unwrap(), b"kept by 0.0.1");

    // Opened again by the same version: as it was.
    let again = CodeStore::open(&dir).unwrap();
    assert_eq!(again.get(&key).as_ref(), Some(&code));
    assert_eq!(entries(&dir).len(), 2);

    // A directory another version kept: emptied and stamped, other
    // files left alone, and filled again from nothing.
    let other = cache_dir("version-old");
    let kept = CodeStore::open_for(&other, old).unwrap();
    assert_eq!(
        std::fs::read_to_string(other.join(STAMP_FILE)).unwrap(),
        "VYCODE02 0.0.1\n"
    );
    kept.put(&old_key, bytes.len(), &code).unwrap();
    kept.put(&CodeKey::of_client(&[1], old), 1000, &[1; 1000])
        .unwrap();
    std::fs::write(other.join("README"), b"not the cache's").unwrap();
    assert_eq!(entries(&other).len(), 2);
    assert_eq!(
        CodeStore::open_for(&other, old).unwrap().size(),
        kept.size()
    );
    assert_eq!(entries(&other).len(), 2, "its own version leaves it");
    let now = CodeStore::open(&other).unwrap();
    assert!(entries(&other).is_empty(), "emptied");
    assert_eq!(now.size(), 0);
    assert_eq!(
        std::fs::read_to_string(other.join(STAMP_FILE)).unwrap(),
        format!("VYCODE02 {CLIENT_VERSION}\n")
    );
    assert!(other.join("README").exists());
    assert_eq!(now.get(&key), None);
    now.put(&key, bytes.len(), &code).unwrap();

    // No stamp, an empty one, one of another format, one too long to be
    // a stamp: emptied each time.
    let long = "VYCODE02 ".to_string() + &"9".repeat(4000);
    for bad in [
        None,
        Some(""),
        Some("VYCODE00 0.3.0\n"),
        Some(long.as_str()),
    ] {
        match bad {
            None => std::fs::remove_file(other.join(STAMP_FILE)).unwrap(),
            Some(text) => std::fs::write(other.join(STAMP_FILE), text).unwrap(),
        }
        let store = CodeStore::open(&other).unwrap();
        assert!(entries(&other).is_empty(), "{bad:?}");
        assert_eq!(
            std::fs::read_to_string(other.join(STAMP_FILE)).unwrap(),
            format!("VYCODE02 {CLIENT_VERSION}\n")
        );
        store.put(&key, bytes.len(), &code).unwrap();
        assert_eq!(entries(&other).len(), 1);
    }

    // On request: every entry goes, the stamp and other files stay.
    let store = CodeStore::open(&other).unwrap();
    store.put(&CodeKey::of(&[2]), 1000, &[2; 1000]).unwrap();
    assert_eq!(store.clear(), 2);
    assert!(entries(&other).is_empty());
    assert_eq!(store.clear(), 0);
    assert!(other.join(STAMP_FILE).exists() && other.join("README").exists());
    assert_eq!(CodeStore::open(&other).unwrap().get(&key), None);
    for d in [dir, other] {
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// SPEC-13.1.4: the store stays within its cap: a put that takes it over
/// removes the entries used longest ago, where reading an entry counts as
/// using it; the temporary file of an interrupted write is cleared away
/// once it is old.
#[test]
fn spec_13_1_4_code_store_evicts_least_recently_used() {
    let dir = cache_dir("lru");
    let entry = |n: u8| (CodeKey::of(&[n]), vec![n; 1000]);
    // Room for two entries of 1000 bytes and their 20-byte headers.
    let store = CodeStore::open(&dir).unwrap().with_cap(2 * 1020);
    let age = |key: &CodeKey, secs: u64| {
        let f = std::fs::OpenOptions::new()
            .write(true)
            .open(dir.join(key.file_name()))
            .unwrap();
        f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(secs))
            .unwrap();
    };
    let (a, code_a) = entry(1);
    let (b, code_b) = entry(2);
    let (c, code_c) = entry(3);
    store.put(&a, 1000, &code_a).unwrap();
    store.put(&b, 1000, &code_b).unwrap();
    assert_eq!(store.size(), 2 * 1020);
    // `a` was written an hour ago and `b` half an hour ago; then `a` is read.
    age(&a, 3600);
    age(&b, 1800);
    assert_eq!(store.get(&a).as_ref(), Some(&code_a));
    // Temporary files as the store names its own: `.<entry>.<pid>.<nanos>.tmp`.
    let stale = dir.join(format!(".{}.4242.17.tmp", c.file_name()));
    let fresh = dir.join(format!(".{}.4242.18.tmp", c.file_name()));
    std::fs::write(&stale, b"half an entry").unwrap();
    std::fs::write(&fresh, b"half an entry").unwrap();
    let f = std::fs::OpenOptions::new()
        .write(true)
        .open(&stale)
        .unwrap();
    f.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(3600))
        .unwrap();
    store.put(&c, 1000, &code_c).unwrap();
    assert_eq!(store.get(&b), None, "the least recently used is gone");
    assert_eq!(store.get(&a).as_ref(), Some(&code_a));
    assert_eq!(store.get(&c).as_ref(), Some(&code_c));
    assert_eq!(store.size(), 2 * 1020);
    assert!(!stale.exists() && fresh.exists());
    // An entry larger than the whole cap does not stay.
    let (d, code_d) = (CodeKey::of(&[4]), vec![4; 4000]);
    store.put(&d, 4000, &code_d).unwrap();
    assert!(store.size() <= 2 * 1020);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.4.2 (granskning 0014:3): the store keeps to its own directory
/// and its own files. A cache directory that is a link to another
/// directory of the user's is no store, at opening or later, and nothing
/// is written, read or removed through it. In its own directory the store
/// counts, evicts and removes only regular files that carry its names
/// (64 hex digits and `.code`; `.<entry or stamp>.<pid>.<nanos>.tmp`):
/// someone else's `notes.tmp` and `backup.code` outlive the size cap, a
/// clearing and a change of client version, however old they are. A link
/// under an entry's name is not read through: it is a miss, the link goes
/// and its target is left as it was.
#[cfg(unix)]
#[test]
fn spec_9_4_2_code_store_touches_only_its_own_files() {
    use std::os::unix::fs::symlink;
    use std::time::{Duration, SystemTime};
    let old = |path: &std::path::Path, secs: u64| {
        let f = std::fs::OpenOptions::new().write(true).open(path).unwrap();
        f.set_modified(SystemTime::now() - Duration::from_secs(secs))
            .unwrap();
    };
    let modified = |path: &std::path::Path| std::fs::metadata(path).unwrap().modified().unwrap();
    let names = |dir: &std::path::Path| {
        let mut out: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        out.sort();
        out
    };
    let root = cache_dir("own");
    compile_cache::create_dir(&root).unwrap();
    let (key, code) = (CodeKey::of(&[1]), vec![1u8; 1000]);

    // Another directory of the user's own, with files of its own.
    let elsewhere = root.join("elsewhere");
    compile_cache::create_dir(&elsewhere).unwrap();
    for name in ["notes.tmp", "backup.code"] {
        std::fs::write(elsewhere.join(name), b"not the cache's").unwrap();
        old(&elsewhere.join(name), 7200);
    }
    let theirs = names(&elsewhere);

    // The cache's name as a link to it: no store, nothing through it.
    let link = root.join("code-link");
    symlink(&elsewhere, &link).unwrap();
    assert!(
        std::fs::metadata(&link).unwrap().is_dir(),
        "the link leads to a directory"
    );
    assert!(CodeStore::open(&link).is_none(), "a link is not followed");
    assert_eq!(
        names(&elsewhere),
        theirs,
        "nothing written or removed there"
    );

    // Opened as a directory, turned into a link afterwards.
    let dir = root.join("code");
    let store = CodeStore::open(&dir).unwrap().with_cap(2 * 1020);
    store.put(&key, 1000, &code).unwrap();
    let aside = root.join("code-aside");
    std::fs::rename(&dir, &aside).unwrap();
    symlink(&elsewhere, &dir).unwrap();
    std::fs::copy(aside.join(key.file_name()), elsewhere.join(key.file_name())).unwrap();
    let theirs = names(&elsewhere);
    assert_eq!(store.get(&key), None, "not read through the link");
    assert_eq!(store.put(&key, 1000, &code), Err(PutError::NotPrivate));
    store.remove(&key);
    assert_eq!(store.clear(), 0);
    assert_eq!(store.size(), 0);
    assert_eq!(names(&elsewhere), theirs);
    std::fs::remove_file(&dir).unwrap();
    std::fs::rename(&aside, &dir).unwrap();
    assert_eq!(
        store.get(&key).as_ref(),
        Some(&code),
        "its own directory again"
    );

    // Files in the cache's directory that are not the cache's: old, and
    // large enough to be the first to go if they were counted.
    let upper = "ABCDEF0123456789".repeat(4) + ".code";
    let short = "abcdef0123456789".repeat(4)[..63].to_string() + ".code";
    let foreign = [
        "notes.tmp".to_string(),
        "backup.code".to_string(),
        upper,
        short,
        ".notes.1.2.tmp".to_string(),
        format!(".{}.tmp", key.file_name()),
        format!(".{}.x.2.tmp", key.file_name()),
    ];
    for name in &foreign {
        std::fs::write(dir.join(name), vec![0u8; 5000]).unwrap();
        old(&dir.join(name), 7200);
    }
    // Its own: an interrupted write of an entry and one of the stamp.
    let own_tmp = [
        format!(".{}.4242.17.tmp", key.file_name()),
        format!(".{STAMP_FILE}.4242.17.tmp"),
    ];
    for name in &own_tmp {
        std::fs::write(dir.join(name), b"half").unwrap();
        old(&dir.join(name), 7200);
    }
    assert_eq!(store.size(), 1020, "only its own entry counts");
    let (b, c) = (CodeKey::of(&[2]), CodeKey::of(&[3]));
    old(&dir.join(key.file_name()), 3600);
    store.put(&b, 1000, &[2; 1000]).unwrap();
    store.put(&c, 1000, &[3; 1000]).unwrap();
    assert_eq!(store.get(&key), None, "its own oldest entry was evicted");
    assert_eq!(store.size(), 2 * 1020);
    for name in &foreign {
        assert!(
            dir.join(name).exists(),
            "{name} is not the cache's to remove"
        );
    }
    for name in &own_tmp {
        assert!(!dir.join(name).exists(), "{name}: its own stale write");
    }
    // A clearing, and a change of client version.
    assert_eq!(store.clear(), 2);
    store.put(&b, 1000, &[2; 1000]).unwrap();
    let was = CodeStore::open_for(&dir, "0.0.1").unwrap();
    assert_eq!(was.size(), 0, "another version: emptied");
    for name in &foreign {
        assert!(dir.join(name).exists(), "{name}");
    }

    // A link under an entry's name, to a whole entry somewhere else.
    let target = elsewhere.join(key.file_name());
    old(&target, 3600);
    let before = (std::fs::read(&target).unwrap(), modified(&target));
    let key_old = CodeKey::of_client(&[1], "0.0.1");
    symlink(&target, dir.join(key_old.file_name())).unwrap();
    assert_eq!(was.size(), 0, "a link is no entry");
    assert_eq!(was.get(&key_old), None, "and is not read through");
    assert!(
        std::fs::symlink_metadata(dir.join(key_old.file_name())).is_err(),
        "the link is gone"
    );
    assert_eq!((std::fs::read(&target).unwrap(), modified(&target)), before);
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-5.3.3: the text of a call aborted at the hard limit is recognised
/// as that, whatever the time it names, and no other error's text is: the
/// shell explains such a stop to the user from the text a tab reports.
#[test]
fn spec_5_3_3_an_aborted_call_is_recognised_by_its_text() {
    for used_ms in [0, 64, 65, 12_345] {
        assert!(Error::is_over_budget(
            &Error::OverBudget { used_ms }.to_string()
        ));
    }
    for other in [
        Error::Suspended,
        Error::Trap("unreachable".into()),
        Error::Exited(3),
        Error::InitFailed(-2),
        Error::Hidden,
        Error::NotInitialized,
        Error::Invalid("call aborted after 64 ms of logical time".into()),
    ] {
        assert!(!Error::is_over_budget(&other.to_string()), "{other}");
    }
    for text in [
        "",
        "call aborted after",
        "call aborted after  ms of logical time",
        "call aborted after x ms of logical time",
        "the call aborted after 64 ms of logical time",
    ] {
        assert!(!Error::is_over_budget(text), "{text}");
    }
}

/// A module that calls `dl_sprite` once a frame with a fixed destination
/// and with the resource id, source rectangle and flags the test has
/// set through events (kind 1000: `sx, sy, sw, sh`; kind 1001: id, flags),
/// and returns the status. `dt_ms` 0 calls it inside a list of its own,
/// 1 outside any list, and 2 in a list that already holds 65 536 opcodes.
fn sprite_module() -> Vec<u8> {
    part_module("dl_sprite")
}

/// [`sprite_module`] for either import that draws a part of an image:
/// `dl_picture` takes what `dl_sprite` does, its tint where the flags are.
fn part_module(import: &str) -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_clip_push" (func $dl_clip_push (param f32 f32 f32 f32 f32) (result i32)))
            (import "vy" "dl_clip_pop" (func $dl_clip_pop (result i32)))
            (import "vy" "{import}" (func $dl_sprite
                (param f32 f32 f32 f32 i32 i32 i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $id (mut i32) (i32.const 1))
            (global $flags (mut i32) (i32.const 0))
            (global $sx (mut i32) (i32.const 0))
            (global $sy (mut i32) (i32.const 0))
            (global $sw (mut i32) (i32.const 1))
            (global $sh (mut i32) (i32.const 1))
            {INIT_OK}
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 1000)) (then
                    (global.set $sx (local.get 1))
                    (global.set $sy (local.get 2))
                    (global.set $sw (local.get 3))
                    (global.set $sh (local.get 4))))
                (if (i32.eq (local.get 0) (i32.const 1001)) (then
                    (global.set $id (local.get 1))
                    (global.set $flags (local.get 2))))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (local $r i32) (local $i i32)
                (if (i32.ne (local.get 0) (i32.const 1)) (then (drop (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then
                    (loop $more
                        (drop (call $dl_clip_push
                            (f32.const 0) (f32.const 0) (f32.const 9) (f32.const 9) (f32.const 0)))
                        (drop (call $dl_clip_pop))
                        (local.set $i (i32.add (local.get $i) (i32.const 1)))
                        (br_if $more (i32.lt_u (local.get $i) (i32.const 32768))))))
                (local.set $r (call $dl_sprite
                    (f32.const 1.5) (f32.const 2) (f32.const 30) (f32.const 20)
                    (global.get $id)
                    (global.get $sx) (global.get $sy) (global.get $sw) (global.get $sh)
                    (global.get $flags)))
                (if (i32.ne (local.get 0) (i32.const 1)) (then (drop (call $dl_end))))
                local.get $r)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024))"#
    ))
}

/// A 13 x 11 picture, a file that is no image, and nothing behind id 3.
fn sprite_options() -> Options {
    let mut picture = vy_render::RgbaImage::new(13, 11);
    for (i, p) in picture.data.chunks_exact_mut(4).enumerate() {
        p.copy_from_slice(&[(i % 13 * 19) as u8, (i / 13 * 23) as u8, i as u8, 255]);
    }
    Options {
        resources: vec![
            vy_render::Resource::with_size(picture.encode_png().unwrap(), 13, 11),
            vy_render::Resource::new(b"not an image".to_vec()),
            // The same picture under a manifest that says it is 12 wide.
            vy_render::Resource::with_size(picture.encode_png().unwrap(), 12, 11),
        ],
        ..Options::default()
    }
}

/// One frame of the sprite module with these arguments: the status
/// `dl_sprite` gave and the list the frame left.
fn sprite_call(rt: &mut Runtime, dt: i32, id: i32, src: [i32; 4], flags: i32) -> (i32, Vec<u8>) {
    rt.event(1000, src[0], src[1], src[2], src[3]).unwrap();
    rt.event(1001, id, flags, 0, 0).unwrap();
    let dl = rt.frame_with_dt(dt).unwrap().to_vec();
    (rt.last_frame().ops_reported, dl)
}

/// SPEC-4.3.4: a module whose manifest says 1.0 and that imports
/// `dl_sprite` is refused before loading, and the refusal names the import
/// and both versions; the same module under a manifest that says 1.1
/// loads, and a module of 1.0 imports loads under either. SPEC-4.3.3: a
/// manifest that declares a minor version this client does not have is
/// refused whatever the module imports.
#[test]
fn spec_4_3_4_a_module_imports_only_what_its_abi_has() {
    let sprite = sprite_module();
    let image = image_module();
    assert_eq!(check_abi_bytes(&sprite).unwrap().abi_minor_needed(), 1);
    assert_eq!(check_abi_bytes(&image).unwrap().abi_minor_needed(), 0);
    let load = |bytes: &[u8], abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(bytes, &sha256(bytes), options).map(|_| ())
    };
    assert_eq!(Options::default().abi_minor, vy_abi::ABI_MINOR);
    assert!(load(&sprite, 1).is_ok());
    assert!(load(&image, 0).is_ok() && load(&image, 1).is_ok());
    match load(&sprite, 0) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            ["import vy::dl_sprite is ABI 1.1 but the manifest declares 1.0 (SPEC-4.3.4)"]
        ),
        other => panic!("a 1.0 module importing dl_sprite: {other:?}"),
    }
    assert!(load(&sprite, 2).is_ok() && load(&image, 2).is_ok());
    assert!(load(&sprite, 3).is_ok() && load(&image, 3).is_ok());
    assert!(load(&sprite, 4).is_ok() && load(&image, 4).is_ok());
    assert!(load(&sprite, 5).is_ok() && load(&image, 5).is_ok());
    assert!(load(&sprite, 6).is_ok() && load(&image, 6).is_ok());
    assert!(load(&sprite, 7).is_ok() && load(&image, 7).is_ok());
    assert!(load(&sprite, 8).is_ok() && load(&image, 8).is_ok());
    assert!(load(&sprite, 9).is_ok() && load(&image, 9).is_ok());
    assert!(load(&sprite, 10).is_ok() && load(&image, 10).is_ok());
    for bytes in [&sprite, &image] {
        match load(bytes, 11) {
            Err(Error::Abi(report)) => assert_eq!(
                report.problems,
                ["the manifest declares ABI 1.11; this client has 1.10 and the page needs a newer one (SPEC-4.3.3)"]
            ),
            other => panic!("a manifest newer than the client: {other:?}"),
        }
    }
}

/// SPEC-4.3.4, SPEC-E.2.1: `pointer_lock` is of ABI 1.2; a module that
/// imports it and declares 1.1 is refused before it loads.
#[test]
fn spec_e_2_1_pointer_lock_needs_a_1_2_manifest() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (call $lock (local.get 1)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 2);
    let load = |abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(2).is_ok());
    match load(1) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            ["import vy::pointer_lock is ABI 1.2 but the manifest declares 1.1 (SPEC-4.3.4)"]
        ),
        other => panic!("a 1.1 module importing pointer_lock: {other:?}"),
    }
}

/// SPEC-D.2.1: `dl_sprite` appends one SPRITE to the open list with the
/// fields it was given, needs no capability, decodes the image at its
/// first use and only then, as `dl_image` does (SPEC-6.5.1), and charges
/// the frame for the opcode's bytes alone; the op reaches the pixels
/// through the runtime's image cache.
#[test]
fn spec_d_2_1_dl_sprite_appends_a_sprite() {
    let bytes = sprite_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), sprite_options()).unwrap();
    rt.init(40, 30, 1.0).unwrap();
    assert_eq!(rt.image_cache().decodes(), 0, "nothing decoded before use");
    for (src, flags) in [([2, 3, 4, 5], 0), ([0, 0, 13, 11], 3), ([12, 10, 1, 1], 1)] {
        let (status, dl) = sprite_call(&mut rt, 0, 1, src, flags);
        assert_eq!(status, err::OK);
        assert_eq!(dl.len(), 28 + 1, "one SPRITE and END");
        assert_eq!(
            vy_dl::decode(&dl).unwrap(),
            [vy_dl::Op::Sprite {
                x: 1.5,
                y: 2.0,
                w: 30.0,
                h: 20.0,
                resource_id: 1,
                src: src.map(|v| v as u16),
                flags: flags as u8,
            }]
        );
        assert_eq!(
            rt.image_cache().decodes(),
            1,
            "decoded once, at the first call"
        );
        assert_eq!(
            rt.last_frame().host_fuel,
            (28 + 1) * FUEL_PER_DRAW_BYTE,
            "only the SPRITE op and END are charged, decoding is not"
        );
    }
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    // The last list: the picture's bottom right pixel over the destination.
    let img = vy_render::render(
        rt.display_list(),
        40,
        30,
        1.0,
        &mut TextEngine::new(),
        rt.image_cache(),
    )
    .unwrap()
    .image;
    let corner = [(142 % 13 * 19) as u8, (142 / 13 * 23) as u8, 142, 255];
    assert_eq!(img.pixel(10, 10).unwrap(), corner);
    assert_eq!(
        img.pixel(1, 10).unwrap(),
        corner,
        "the pixel whose centre is the left edge"
    );
    assert_eq!(
        img.pixel(0, 10).unwrap(),
        [255; 4],
        "left of the destination"
    );
}

/// SPEC-L.34.1, SPEC-L.34.2: `dl_picture` appends one PICTURE to the open
/// list with the fields it was given, whatever the tint, needs no
/// capability and charges the frame for the opcode's bytes alone. It
/// answers `E_DL_STATE`, `E_DL_FULL`, `E_RESOURCE` and `E_ARG` in that
/// order, whatever else is wrong with the call, and a refused call leaves
/// the list as it was. A module that declares 1.8 may not import it
/// (SPEC-4.3.4).
#[test]
fn spec_l_34_2_dl_picture_appends_or_refuses() {
    let bytes = part_module("dl_picture");
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 9);
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), sprite_options()).unwrap();
    rt.init(40, 30, 1.0).unwrap();
    assert_eq!(rt.image_cache().decodes(), 0, "nothing decoded before use");
    let all = [0, 0, 13, 11];
    for (src, tint) in [(all, -1), ([2, 3, 4, 5], 0), ([12, 10, 1, 1], 0x1122_3344)] {
        let (status, dl) = sprite_call(&mut rt, 0, 1, src, tint);
        assert_eq!(status, err::OK);
        assert_eq!(dl.len(), vy_dl::PICTURE_BYTES + 1, "one PICTURE and END");
        assert_eq!(
            vy_dl::decode(&dl).unwrap(),
            [vy_dl::Op::Picture {
                x: 1.5,
                y: 2.0,
                w: 30.0,
                h: 20.0,
                resource_id: 1,
                src: src.map(|v| v as u16),
                tint: tint as u32,
            }]
        );
        assert_eq!(rt.image_cache().decodes(), 1);
        assert_eq!(
            rt.last_frame().host_fuel,
            (vy_dl::PICTURE_BYTES as u64 + 1) * FUEL_PER_DRAW_BYTE,
        );
    }
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));

    let (max, min) = (i32::MAX, i32::MIN);
    for (dt, id, src, want) in [
        (0, 1, [0, 0, 14, 11], err::E_ARG),
        (0, 1, [0, 0, 13, 12], err::E_ARG),
        (0, 1, [13, 0, 1, 1], err::E_ARG),
        (0, 1, [-1, 0, 1, 1], err::E_ARG),
        (0, 1, [0, 0, 0, 1], err::E_ARG),
        (0, 1, [0, 0, 1, min], err::E_ARG),
        (0, 1, [max, max, max, max], err::E_ARG),
        (0, 1, [0x1_0000, 0, 1, 1], err::E_ARG),
        (0, 0, all, err::E_RESOURCE),
        (0, 2, all, err::E_RESOURCE),
        (0, 3, [0, 0, 99, 99], err::E_RESOURCE),
        (0, 4, all, err::E_RESOURCE),
        (0, 0x1_0001, all, err::E_RESOURCE),
        (0, -1, all, err::E_RESOURCE),
        (2, 99, [9, 9, 99, 99], err::E_DL_FULL),
        (1, 99, [9, 9, 99, 99], err::E_DL_STATE),
    ] {
        let (status, dl) = sprite_call(&mut rt, dt, id, src, -1);
        assert_eq!(status, want, "resource {id}, {src:?}, dt {dt}");
        assert!(
            !vy_dl::decode(&dl)
                .unwrap()
                .iter()
                .any(|op| matches!(op, vy_dl::Op::Picture { .. })),
            "{src:?}"
        );
    }
    assert!(host_logs(&rt).iter().any(|l| l.contains("dl_picture")));
    let options = Options {
        abi_minor: 8,
        ..sprite_options()
    };
    match Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ()) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            ["import vy::dl_picture is ABI 1.9 but the manifest declares 1.8 (SPEC-4.3.4)"]
        ),
        other => panic!("a 1.8 module importing dl_picture: {other:?}"),
    }
}

/// SPEC-D.2.2: `dl_sprite` answers `E_DL_STATE`, `E_DL_FULL`, `E_RESOURCE`
/// and `E_ARG` in that order, whatever else is wrong with the call. Source
/// rectangles on every edge of the image are fine and past any edge are
/// `E_ARG`, as are negative values, empty rectangles, values whose low 16
/// bits alone would look right, sums that would wrap in 32 bits, and
/// every flag bit but 0 and 1. A refused call leaves the list as it was
/// and is logged (SPEC-6.1.6).
#[test]
fn spec_d_2_2_dl_sprite_refuses_what_it_cannot_draw() {
    let bytes = sprite_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), sprite_options()).unwrap();
    rt.init(40, 30, 1.0).unwrap();
    let sprites = |dl: &[u8]| {
        vy_dl::decode(dl)
            .unwrap()
            .iter()
            .filter(|op| matches!(op, vy_dl::Op::Sprite { .. }))
            .count()
    };
    let (max, min) = (i32::MAX, i32::MIN);

    // On the image, edge to edge: fine.
    for (src, flags) in [
        ([0, 0, 13, 11], 0),
        ([12, 10, 1, 1], 3),
        ([0, 10, 13, 1], 1),
        ([12, 0, 1, 11], 2),
        ([5, 5, 8, 6], 0),
    ] {
        let (status, dl) = sprite_call(&mut rt, 0, 1, src, flags);
        assert_eq!(
            (status, sprites(&dl)),
            (err::OK, 1),
            "{src:?} flags {flags}"
        );
    }
    assert!(host_logs(&rt).is_empty());

    // The source rectangle: E_ARG.
    let rectangles = [
        [0, 0, 14, 11],
        [0, 0, 13, 12],
        [1, 0, 13, 11],
        [0, 1, 13, 11],
        [13, 0, 1, 1],
        [0, 11, 1, 1],
        [-1, 0, 1, 1],
        [0, -1, 1, 1],
        [-1, -1, 14, 12],
        [0, 0, 0, 11],
        [0, 0, 13, 0],
        [0, 0, -1, 11],
        [0, 0, 13, -11],
        [5, 5, 9, 1],
        [5, 5, 1, 7],
        // The low 16 bits alone are a rectangle on the image.
        [65536, 0, 13, 11],
        [0, 65536, 13, 11],
        [0, 0, 65536 + 13, 11],
        [0, 0, 13, 65536 + 11],
        // Sums that wrap in 32 bits.
        [max, 0, 1, 1],
        [0, max, 1, 1],
        [1, 0, max, 1],
        [0, 1, 1, max],
        [max, max, max, max],
        [min, 0, 13, 11],
        [0, 0, min, 11],
        [min, min, min, min],
    ];
    for src in rectangles {
        for flags in [0, 3] {
            let before = host_logs(&rt).len();
            let (status, dl) = sprite_call(&mut rt, 0, 1, src, flags);
            assert_eq!(
                (status, dl.len()),
                (err::E_ARG, 1),
                "{src:?}: an empty list"
            );
            assert_eq!(host_logs(&rt)[before..], ["dl_sprite: E_ARG"], "{src:?}");
        }
    }

    // The flags: only bits 0 and 1 mean anything.
    let mut flags: Vec<i32> = (2..32).map(|bit| 1 << bit).collect();
    flags.extend([4 | 3, 0x100, 0x101, 0x1_0000, -1, max, min | 1]);
    for f in flags {
        let (status, dl) = sprite_call(&mut rt, 0, 1, [0, 0, 13, 11], f);
        assert_eq!((status, dl.len()), (err::E_ARG, 1), "flags {f:#x}");
    }

    // The resource: E_RESOURCE, before the rectangle and the flags are
    // looked at. 0 is the module, 2 is no image, 3 is an image of another
    // size than its manifest says, and the rest are not in the package.
    for id in [0, 2, 3, 4, -1, 65536 + 1, max, min] {
        for (src, flags) in [
            ([0, 0, 13, 11], 0),
            // On the picture whichever of its two sizes is believed.
            ([0, 0, 1, 1], 0),
            ([0, 0, 99, 99], 4),
            // What needs no image to be seen wrong is still not looked
            // at first.
            ([0, 0, 0, 0], 0),
            ([-1, 0, 1, 1], 0),
            ([0, 0, 1, -1], 3),
        ] {
            let (status, dl) = sprite_call(&mut rt, 0, id, src, flags);
            assert_eq!((status, dl.len()), (err::E_RESOURCE, 1), "id {id}");
            assert_eq!(host_logs(&rt).last().unwrap(), "dl_sprite: E_RESOURCE");
        }
    }

    // A full list: E_DL_FULL before the resource is looked at, and the
    // list keeps its 65 536 opcodes and no sprite.
    for (id, src, flags) in [(1, [0, 0, 13, 11], 0), (0, [0, 0, 99, 99], 4)] {
        let (status, dl) = sprite_call(&mut rt, 2, id, src, flags);
        assert_eq!(status, err::E_DL_FULL, "id {id}");
        assert_eq!(vy_dl::decode(&dl).unwrap().len(), 65_536);
        assert_eq!(sprites(&dl), 0);
        assert_eq!(host_logs(&rt).last().unwrap(), "dl_sprite: E_DL_FULL");
        // 65 536 opcodes are more than a frame's budget, and two such
        // frames in a row would suspend the page (SPEC-5.3.3): one that
        // fits in between.
        assert_eq!(sprite_call(&mut rt, 0, 1, [0, 0, 1, 1], 0).0, err::OK);
    }

    // No open list: E_DL_STATE before anything else.
    for (id, src, flags) in [(1, [0, 0, 13, 11], 0), (0, [0, 0, 99, 99], 4)] {
        let before = rt.display_list().to_vec();
        let (status, dl) = sprite_call(&mut rt, 1, id, src, flags);
        assert_eq!(status, err::E_DL_STATE, "id {id}");
        assert_eq!(dl, before, "the frame made no list");
        assert_eq!(host_logs(&rt).last().unwrap(), "dl_sprite: E_DL_STATE");
    }
    assert_eq!(
        rt.image_cache().decodes(),
        3,
        "the picture, the file that is none and the picture of another size"
    );
}

/// The bytes of a model `m3_model` reads (SPEC-D.5.1): `tris` triangles
/// of a fan.
fn model_bytes(tris: usize) -> Vec<u8> {
    let n = tris + 2;
    let mut model = vy_render::Model {
        positions: (0..n).map(|i| [i as f32, (i % 2) as f32, 0.0]).collect(),
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[0x6E, 0xD3, 0xA8]; n],
        indices: (0..tris)
            .flat_map(|t| [0, t as u16 + 1, t as u16 + 2])
            .collect(),
        len: 0,
        skin: None,
    };
    model.len = (8 + 36 * n + 6 * tris) as u64;
    model.to_bytes()
}

/// The 43 values of a valid scene (SPEC-D.6.1), as `dl_scene` reads them.
fn scene_bytes() -> Vec<u8> {
    let scene = vy_dl::Scene {
        view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 5.0],
        focal: 100.0,
        centre: [32.0, 32.0],
        near: 0.3,
        far: 900.0,
        sun_dir: [-0.45, 1.0, -0.55],
        sun: [0.72, 0.69, 0.62],
        sky: [0.52, 0.56, 0.62],
        ground: [0.40, 0.44, 0.54],
        fog: [0.8, 0.9, 1.0],
        fog_start: 14.0,
        fog_full: 66.0,
        fog_most: 0.62,
        shadow_centre: [0.0; 3],
        shadow_radius: 26.0,
        shadow_reach: 80.0,
        clear: [0.8, 0.9, 1.0],
    };
    scene
        .values()
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// What `dl_mesh` reads (SPEC-D.5.4): the identity, `image`, a tint, a
/// gloss and `flags`.
fn mesh_bytes(image: i32, flags: i32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&image.to_le_bytes());
    for v in [1.0f32, 1.0, 1.0, 0.5] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&flags.to_le_bytes());
    b
}

fn wat_data(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("\\{b:02x}")).collect()
}

/// A module that calls one 3D import an event, with the event's `a` and
/// `b` as arguments, and returns what it returned (kind 0 `m3_model`, 1
/// `m3_drop`, 2 `dl_begin`, 3 `dl_scene`, 4 `dl_mesh`, 5 `dl_end`, 6
/// `dl_rect`, 7 stores byte `b` at `a`). Its memory holds a triangle at 0,
/// a model of two triangles at 512, a scene at 1024 and the arguments of
/// a mesh without an image at 2048, with image 99 at 2304 and with image
/// 1 at 2560. Its frame `dt` draws the model at `dt` (0 or 512) with the
/// scene and the first mesh.
fn m3_module() -> Vec<u8> {
    let (one, two) = (model_bytes(1), model_bytes(2));
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (import "vy" "m3_drop" (func $m3_drop (param i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_mesh" (func $dl_mesh (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "{one}")
            (data (i32.const 512) "{two}")
            (data (i32.const 1024) "{scene}")
            (data (i32.const 2048) "{mesh}")
            (data (i32.const 2304) "{mesh99}")
            (data (i32.const 2560) "{mesh1}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32)
                (local $id i32)
                (local.set $id (call $m3_model (local.get $dt)
                    (select (i32.const {one_len}) (i32.const {two_len}) (i32.eqz (local.get $dt)))))
                (drop (call $dl_begin))
                (drop (call $dl_scene (i32.const 1024)))
                (drop (call $dl_mesh (local.get $id) (i32.const 2048)))
                (drop (call $dl_end))
                (i32.const 2))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 0)) (then (return (call $m3_model (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 1)) (then (return (call $m3_drop (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_mesh (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        one = wat_data(&one),
        two = wat_data(&two),
        scene = wat_data(&scene_bytes()),
        mesh = wat_data(&mesh_bytes(0, 7)),
        mesh99 = wat_data(&mesh_bytes(99, 7)),
        mesh1 = wat_data(&mesh_bytes(1, 7)),
        one_len = one.len(),
        two_len = two.len(),
    ))
}

/// One call into `m3_module`: what it returned.
fn m3_call(rt: &mut Runtime, kind: i32, a: i32, b: i32) -> i32 {
    rt.event(kind, a, b, 0, 0).unwrap();
    rt.last_event_result()
}

/// SPEC-D.5.1: a model gets the ids 1, 2, ...; a `len` over the largest
/// copies nothing; bytes outside memory and bytes that are not a model
/// are `E_ARG`.
#[test]
fn spec_d_5_1_m3_model_gives_ids_and_refuses_what_is_not_a_model() {
    let mut rt = load(&m3_module());
    rt.init(64, 64, 1.0).unwrap();
    let one = model_bytes(1).len() as i32;
    assert_eq!(m3_call(&mut rt, 0, 0, one), 1);
    assert_eq!(m3_call(&mut rt, 0, 512, model_bytes(2).len() as i32), 2);
    assert_eq!(m3_call(&mut rt, 0, 0, one - 1), err::E_ARG);
    assert_eq!(m3_call(&mut rt, 0, 0, 7), err::E_ARG);
    assert_eq!(
        m3_call(&mut rt, 0, 65_530, one),
        err::E_ARG,
        "outside memory"
    );
    assert_eq!(
        m3_call(&mut rt, 0, 0, vy_abi::m3::MAX_MODEL_BYTES as i32 + 1),
        err::E_ARG
    );
    assert!(
        host_logs(&rt).iter().any(|l| l.contains("model")),
        "{:?}",
        host_logs(&rt)
    );
    // The triangle's last index pointed past its vertices.
    m3_call(&mut rt, 7, one - 2, 3);
    assert_eq!(m3_call(&mut rt, 0, 0, one), err::E_ARG);
    m3_call(&mut rt, 7, one - 2, 2);
    assert_eq!(m3_call(&mut rt, 0, 0, one), 3, "ids go on after a refusal");
}

/// SPEC-D.5.2: a living model is dropped once; its id is never living
/// again, and a mesh of it is `E_ARG`.
#[test]
fn spec_d_5_2_a_dropped_id_never_comes_back() {
    let mut rt = load(&m3_module());
    rt.init(64, 64, 1.0).unwrap();
    let one = model_bytes(1).len() as i32;
    assert_eq!(m3_call(&mut rt, 0, 0, one), 1);
    assert_eq!(m3_call(&mut rt, 1, 1, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 1, 1, 0), err::E_ARG);
    assert_eq!(m3_call(&mut rt, 1, -1, 0), err::E_ARG);
    assert_eq!(m3_call(&mut rt, 0, 0, one), 2);
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 1024, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 4, 1, 2048), err::E_ARG);
    assert_eq!(m3_call(&mut rt, 4, 2, 2048), err::OK);
}

/// SPEC-D.5.3, SPEC-D.4.2: `dl_scene` wants an open, empty list, then
/// bytes in memory with valid values; a refused call writes nothing.
#[test]
fn spec_d_5_3_dl_scene_is_tried_in_order() {
    let mut rt = load(&m3_module());
    rt.init(64, 64, 1.0).unwrap();
    assert_eq!(m3_call(&mut rt, 3, 1024, 0), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 65_500, 0), err::E_ARG, "outside memory");
    // focal (value 12) set to zero: its first byte is 0 already.
    for at in 1024 + 4 * 12..1024 + 4 * 13 {
        m3_call(&mut rt, 7, at, 0);
    }
    assert_eq!(m3_call(&mut rt, 3, 1024, 0), err::E_ARG, "focal 0");
    let focal = 100.0f32.to_le_bytes();
    for (i, b) in focal.iter().enumerate() {
        m3_call(&mut rt, 7, 1024 + 48 + i as i32, i32::from(*b));
    }
    assert_eq!(m3_call(&mut rt, 3, 1024, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 3, 1024, 0),
        err::E_DL_STATE,
        "a second SCENE"
    );
    assert_eq!(m3_call(&mut rt, 5, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 6, 0, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 3, 1024, 0),
        err::E_DL_STATE,
        "after a RECT"
    );
}

/// SPEC-D.5.4, SPEC-D.4.2: `dl_mesh` wants a `SCENE` and only `MESH`
/// before it, then bytes in memory and a living model, then an image
/// that is in the package, then valid values.
#[test]
fn spec_d_5_4_dl_mesh_refuses_a_bad_model_or_image() {
    let tile = png(4, 4, [255, 255, 255, 255]);
    let wide = png(4, 2, [255, 255, 255, 255]);
    let odd = png(3, 3, [255, 255, 255, 255]);
    let opts = Options {
        resources: vec![
            vy_render::Resource::new(tile),
            vy_render::Resource::new(wide),
            vy_render::Resource::new(odd),
        ],
        ..Options::default()
    };
    let bytes = m3_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let one = model_bytes(1).len() as i32;
    assert_eq!(m3_call(&mut rt, 0, 0, one), 1);
    assert_eq!(m3_call(&mut rt, 4, 1, 2048), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 4, 1, 2048), err::E_DL_STATE, "no SCENE");
    assert_eq!(m3_call(&mut rt, 3, 1024, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 4, 1, 65_500), err::E_ARG, "outside memory");
    assert_eq!(m3_call(&mut rt, 4, 9, 2048), err::E_ARG, "no such model");
    assert_eq!(m3_call(&mut rt, 4, 1, 2304), err::E_RESOURCE, "image 99");
    assert_eq!(m3_call(&mut rt, 4, 1, 2560), err::OK, "a 4 x 4 image");
    // Image 2 is 4 x 2, image 3 is 3 x 3: not square, not a power of two.
    for image in [2u8, 3] {
        m3_call(&mut rt, 7, 2560 + 48, i32::from(image));
        assert_eq!(m3_call(&mut rt, 4, 1, 2560), err::E_ARG, "image {image}");
    }
    // An unknown flag, then a gloss over 1.
    m3_call(&mut rt, 7, 2560 + 48, 1);
    m3_call(&mut rt, 7, 2560 + 68, 8);
    assert_eq!(m3_call(&mut rt, 4, 1, 2560), err::E_ARG, "flag 8");
    m3_call(&mut rt, 7, 2560 + 68, 7);
    m3_call(&mut rt, 7, 2560 + 67, 0x40);
    assert_eq!(m3_call(&mut rt, 4, 1, 2560), err::E_ARG, "gloss 2");
    assert_eq!(m3_call(&mut rt, 4, 1, 2048), err::OK);
    assert_eq!(m3_call(&mut rt, 6, 0, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 4, 1, 2048),
        err::E_DL_STATE,
        "after a RECT"
    );
}

/// SPEC-D.5.1, SPEC-D.5.3, SPEC-D.5.4: "in this order, the first that
/// holds". A call with two faults at once returns the one that comes
/// first in the sentence, so that a page sees the same code in every
/// client: the list's state before anything else, its room before the
/// arguments, the model before the image, the image before the values;
/// and for `m3_model` the bytes before the quota.
#[test]
fn spec_d_5_two_faults_at_once_give_the_first_in_the_order() {
    let bytes = m3_module();
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), Options::default()).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let one = model_bytes(1).len() as i32;
    assert_eq!(m3_call(&mut rt, 0, 0, one), 1);

    // No list, and bytes outside memory.
    assert_eq!(
        m3_call(&mut rt, 3, 65_500, 0),
        err::E_DL_STATE,
        "dl_scene: the list's state comes before the bytes"
    );
    assert_eq!(
        m3_call(&mut rt, 4, 9, 65_500),
        err::E_DL_STATE,
        "dl_mesh: the list's state comes before the model and the bytes"
    );
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 1024, 0), err::OK);
    // A second SCENE, and bytes outside memory.
    assert_eq!(
        m3_call(&mut rt, 3, 65_500, 0),
        err::E_DL_STATE,
        "dl_scene: a second SCENE comes before the bytes"
    );
    // A model that is not living, and an image that is not in the package.
    assert_eq!(
        m3_call(&mut rt, 4, 9, 2304),
        err::E_ARG,
        "dl_mesh: the model comes before the image"
    );
    // An image that is not in the package, and a flag nobody knows.
    m3_call(&mut rt, 7, 2304 + 68, 8);
    assert_eq!(
        m3_call(&mut rt, 4, 1, 2304),
        err::E_RESOURCE,
        "dl_mesh: the image comes before the values"
    );
    // A list with all the MESH it may have, and then a model that is not
    // living, and bytes outside memory.
    for n in 0..vy_abi::m3::MAX_MESHES {
        assert_eq!(m3_call(&mut rt, 4, 1, 2048), err::OK, "mesh {n}");
    }
    assert_eq!(
        m3_call(&mut rt, 4, 9, 2048),
        err::E_DL_FULL,
        "dl_mesh: the list's room comes before the model"
    );
    assert_eq!(
        m3_call(&mut rt, 4, 1, 65_500),
        err::E_DL_FULL,
        "dl_mesh: the list's room comes before the bytes"
    );
    assert_eq!(m3_call(&mut rt, 5, 0, 0), err::OK);

    // All the models an instance may hold, and then bytes that are not a
    // model: the bytes are tried before the quota.
    for n in 1..vy_abi::m3::MAX_MODELS as i32 {
        assert_eq!(m3_call(&mut rt, 0, 0, one), n + 1);
    }
    assert_eq!(
        m3_call(&mut rt, 0, 0, one),
        err::E_QUOTA,
        "the instance holds all it may"
    );
    assert_eq!(
        m3_call(&mut rt, 0, 0, one - 1),
        err::E_ARG,
        "m3_model: the bytes come before the quota"
    );
    assert_eq!(
        m3_call(&mut rt, 0, 65_530, one),
        err::E_ARG,
        "m3_model: bytes outside memory come before the quota"
    );
}

/// SPEC-D.4.3: the host counts a list's vertices: a model of one
/// triangle and 1 800 vertices fits 555 times in a list of a million
/// vertices (999 000), and the 556th `MESH` is `E_DL_FULL`, with 555
/// triangles and meshes far under their limits (granskning 0037, fynd 4).
#[test]
fn spec_d_4_3_dl_mesh_counts_the_lists_vertices() {
    let n = 1_800usize;
    let mut model = vy_render::Model {
        positions: (0..n).map(|i| [i as f32, (i % 2) as f32, 0.0]).collect(),
        normals: vec![[0.0, 0.0, -1.0]; n],
        uvs: vec![[0.0, 0.0]; n],
        colors: vec![[0x6E, 0xD3, 0xA8]; n],
        indices: vec![0, 1, 2],
        len: 0,
        skin: None,
    };
    model.len = (8 + 36 * n + 6) as u64;
    let bytes = model.to_bytes();
    assert!(bytes.len() < 65_536);
    let module = wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_mesh" (func $dl_mesh (param i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 0) "{model}")
            (data (i32.const 65536) "{scene}")
            (data (i32.const 66048) "{mesh}")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) (i32.const 0))
            (func (export "vy_event") (param $k i32) (param $a i32) (param $b i32) (param i32 i32) (result i32)
                (local $n i32) (local $r i32)
                (if (i32.eq (local.get $k) (i32.const 0)) (then (return (call $m3_model (i32.const 0) (i32.const {len})))))
                (if (i32.eq (local.get $k) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get $k) (i32.const 3)) (then (return (call $dl_scene (i32.const 65536)))))
                ;; Kind 4: up to b meshes of model a; how many were taken,
                ;; then what the first refused one returned, in kind 5.
                (block $done
                    (loop $more
                        (local.set $r (call $dl_mesh (local.get $a) (i32.const 66048)))
                        (br_if $done (i32.ne (local.get $r) (i32.const 0)))
                        (local.set $n (i32.add (local.get $n) (i32.const 1)))
                        (br_if $more (i32.lt_u (local.get $n) (local.get $b)))))
                (if (i32.eq (local.get $k) (i32.const 5)) (then (return (local.get $r))))
                (local.get $n))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        model = wat_data(&bytes),
        scene = wat_data(&scene_bytes()),
        mesh = wat_data(&mesh_bytes(0, 7)),
        len = bytes.len(),
    ));
    let mut rt = load(&module);
    rt.init(64, 64, 1.0).unwrap();
    let id = m3_call(&mut rt, 0, 0, 0);
    assert_eq!(id, 1, "{:?}", host_logs(&rt));
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 4, id, 1_000), 555, "{:?}", host_logs(&rt));
    assert_eq!(m3_call(&mut rt, 5, id, 1), err::E_DL_FULL);
}

/// SPEC-9.3.4: what this client charges the 3D imports. A model is
/// charged by the byte; a `SCENE` and a `MESH` their bytes at the draw
/// rate, and a `dl_mesh` that lays its `MESH` in the list by the triangle
/// more: one that is refused is charged no triangle, though its model is
/// living. How much is this client's own too (4 a byte, 8 a triangle).
/// SPEC-D.4.5, the one thing of it a page can build on: bytes that
/// `m3_model` refuses before it reads them are not charged.
#[test]
fn spec_9_3_4_what_the_3d_imports_are_charged() {
    assert_eq!((FUEL_PER_MODEL_BYTE, FUEL_PER_TRIANGLE), (4, 8));
    let mut rt = load(&m3_module());
    rt.init(64, 64, 1.0).unwrap();
    let ops = (vy_dl::SCENE_BYTES + vy_dl::MESH_BYTES + 1) as u64 * FUEL_PER_DRAW_BYTE;
    rt.frame_with_dt(0).unwrap();
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    assert_eq!(
        rt.last_frame().host_fuel,
        4 * model_bytes(1).len() as u64 + ops + FUEL_PER_TRIANGLE
    );
    rt.frame_with_dt(512).unwrap();
    assert_eq!(
        rt.last_frame().host_fuel,
        4 * model_bytes(2).len() as u64 + ops + 2 * FUEL_PER_TRIANGLE
    );
    // Bytes that are read and are not a model are charged; bytes refused
    // before they are read (outside memory) are not. Neither frame gets a
    // MESH, since the id is an error.
    let scene_only = (vy_dl::SCENE_BYTES + 1) as u64 * FUEL_PER_DRAW_BYTE;
    rt.frame_with_dt(1).unwrap();
    assert_eq!(
        rt.last_frame().host_fuel,
        4 * model_bytes(2).len() as u64 + scene_only
    );
    rt.frame_with_dt(65_500).unwrap();
    assert_eq!(rt.last_frame().host_fuel, scene_only);
    let dl = vy_dl::decode(rt.frame_with_dt(0).unwrap()).unwrap();
    assert!(matches!(dl[..], [vy_dl::Op::Scene(_), vy_dl::Op::Mesh(m)] if m.model == 3));
    // A flag nobody knows in what the frame's `dl_mesh` reads: the model
    // of the frame is living and has a triangle, the `MESH` is refused,
    // and no triangle is charged; its 72 bytes were read and are
    // (SPEC-9.3.8).
    let refusals = host_logs(&rt).len();
    rt.event(7, 2048 + 68, 8, 0, 0).unwrap();
    let dl = vy_dl::decode(rt.frame_with_dt(0).unwrap()).unwrap();
    assert!(matches!(dl[..], [vy_dl::Op::Scene(_)]), "{dl:?}");
    assert_eq!(host_logs(&rt)[refusals..], ["dl_mesh: E_ARG"]);
    assert_eq!(
        rt.last_frame().host_fuel,
        4 * model_bytes(1).len() as u64
            + scene_only
            + u64::from(vy_abi::m3::MESH_ARG_BYTES) * FUEL_PER_READ_BYTE,
        "a dl_mesh that lays no MESH is charged no triangle"
    );
}

/// A page that logs the events it is given and asks for the mouse lock:
/// kind 200 calls `pointer_lock(a)` and returns its result. Every other
/// event is written at 4096 + 12·n as kind, a and b, with n at 4092.
fn lock_runtime() -> Runtime {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $at i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then
                    (return (call $lock (local.get 1)))))
                (local.set $at (i32.add (i32.const 4096)
                    (i32.mul (i32.load (i32.const 4092)) (i32.const 12))))
                (i32.store (local.get $at) (local.get 0))
                (i32.store (i32.add (local.get $at) (i32.const 4)) (local.get 1))
                (i32.store (i32.add (local.get $at) (i32.const 8)) (local.get 2))
                (i32.store (i32.const 4092) (i32.add (i32.load (i32.const 4092)) (i32.const 1)))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let mut rt = load(&bytes);
    rt.init(640, 480, 1.0).unwrap();
    rt
}

/// The events the lock page has logged since the last call, as kind, a, b.
fn lock_log(rt: &mut Runtime, seen: &mut usize) -> Vec<(i32, i32, i32)> {
    let n = i32::from_le_bytes(rt.read_memory(4092, 4).try_into().unwrap()) as usize;
    let out = (*seen..n)
        .map(|i| {
            let b = rt.read_memory(4096 + 12 * i, 12);
            let w = |k: usize| i32::from_le_bytes(b[k..k + 4].try_into().unwrap());
            (w(0), w(4), w(8))
        })
        .collect();
    *seen = n;
    out
}

fn lock_call(rt: &mut Runtime, on: i32) -> i32 {
    rt.event(200, on, 0, 0, 0).unwrap();
    rt.last_event_result()
}

/// SPEC-E.2.1: `pointer_lock` needs no capability but a press within the
/// last second of the host's clock and after the last release by the user
/// or the client: a `POINTER_DOWN`, or a `KEY_DOWN` that is not a repeat;
/// `on` other than 0 or 1 is `E_ARG`; 0 means the request is passed on,
/// and the runtime does not lock by itself.
#[test]
fn spec_e_2_1_a_lock_needs_a_press_and_no_capability() {
    let mut rt = lock_runtime();
    let mut seen = 0;
    assert_eq!(lock_call(&mut rt, 2), err::E_ARG);
    assert_eq!(lock_call(&mut rt, -1), err::E_ARG);
    rt.event(event::POINTER_MOVE, 100, 100, 0, 0).unwrap();
    assert_eq!(
        lock_call(&mut rt, 1),
        err::E_GESTURE,
        "a move is no gesture"
    );
    assert!(host_logs(&rt).contains(&"pointer_lock: E_GESTURE".to_string()));
    assert!(rt.take_lock_requests().is_empty());
    rt.event(event::POINTER_DOWN, 100, 100, 1, 0).unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::OK, "no capability is needed");
    assert_eq!(rt.take_lock_requests(), [true]);
    assert!(!rt.locked(), "asked, not locked: the host answers");
    let log = lock_log(&mut rt, &mut seen);
    assert!(log.iter().all(|e| e.0 != event::POINTER_LOCK), "{log:?}");

    // The window is one second of the host's clock: 16 ms per frame
    // headless, so 62 frames keep it open and the 63rd closes it.
    let mut rt = lock_runtime();
    rt.event(event::KEY_DOWN, 0x04, 0, 0, 0).unwrap();
    for _ in 0..62 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(lock_call(&mut rt, 1), err::OK, "1 s after: still within");
    assert_eq!(lock_call(&mut rt, 0), err::OK);
    rt.frame_with_dt(0).unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::E_GESTURE, "1 016 ms: closed");
    // A release is no press, nor a key held down and repeating, nor text.
    rt.event(event::POINTER_UP, 100, 100, 0, 0).unwrap();
    rt.event(event::KEY_UP, 0x04, 0, 0, 0).unwrap();
    rt.event(event::KEY_DOWN, 0x04, 0, 1, 0).unwrap();
    rt.text_input("a").unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::E_GESTURE, "no press");
    rt.event(event::KEY_DOWN, 0x04, 0, 0, 0).unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::OK, "a key going down");
    rt.take_lock_requests();
}

/// SPEC-E.2.2: a lock is answered once; a release by the page is answered
/// by `POINTER_LOCK` 0, 0 after the call, and a request it lets go of
/// gets no other answer; a call that changes nothing gives no event; an
/// answer the page did not ask for is not delivered.
#[test]
fn spec_e_2_2_each_request_has_one_answer() {
    let mut rt = lock_runtime();
    let mut seen = 0;
    // Nothing asked: an answer from the host is dropped.
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    assert!(!rt.locked());
    assert_eq!(lock_call(&mut rt, 0), err::OK, "nothing to let go of");
    assert!(rt.take_lock_requests().is_empty());
    assert_eq!(lock_log(&mut rt, &mut seen), []);

    rt.event(event::POINTER_DOWN, 100, 100, 1, 0).unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::OK);
    assert_eq!(lock_call(&mut rt, 1), err::OK, "asked twice: once");
    assert_eq!(rt.take_lock_requests(), [true]);
    assert!(rt.take_lock_requests().is_empty());
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    assert!(rt.locked());
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::OK, "locked: nothing changes");
    assert!(rt.take_lock_requests().is_empty());
    let log = lock_log(&mut rt, &mut seen);
    assert_eq!(
        log.iter()
            .filter(|e| e.0 == event::POINTER_LOCK)
            .collect::<Vec<_>>(),
        [&(event::POINTER_LOCK, 1, 0)],
        "one answer"
    );

    // The page lets go: the answer comes right after the call.
    assert_eq!(lock_call(&mut rt, 0), err::OK);
    assert!(!rt.locked());
    assert_eq!(rt.take_lock_requests(), [false]);
    assert_eq!(lock_log(&mut rt, &mut seen), [(event::POINTER_LOCK, 0, 0)]);

    // Asked and let go before the answer: the release is the answer, and
    // the host's late answer is dropped. The host is told both, in order.
    assert_eq!(lock_call(&mut rt, 1), err::OK, "the click still counts");
    assert_eq!(lock_call(&mut rt, 0), err::OK);
    assert_eq!(rt.take_lock_requests(), [true, false]);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    rt.event(event::POINTER_LOCK, 0, 3, 0, 0).unwrap();
    assert!(!rt.locked());
    assert_eq!(lock_log(&mut rt, &mut seen), [(event::POINTER_LOCK, 0, 0)]);

    // The host could not lock now, or cannot at all.
    assert_eq!(lock_call(&mut rt, 1), err::OK);
    rt.event(event::POINTER_LOCK, 0, 3, 0, 0).unwrap();
    assert_eq!(lock_log(&mut rt, &mut seen), [(event::POINTER_LOCK, 0, 3)]);
    assert_eq!(lock_call(&mut rt, 1), err::OK, "b = 3 needs no new press");
    rt.event(event::POINTER_LOCK, 0, 4, 0, 0).unwrap();
    assert_eq!(lock_log(&mut rt, &mut seen), [(event::POINTER_LOCK, 0, 4)]);
    rt.take_lock_requests();

    // Locked, the page lets go and asks again in one call: the release is
    // answered right after it, and the host is asked twice, in order.
    assert_eq!(lock_call(&mut rt, 1), err::OK);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    rt.take_lock_requests();
    lock_log(&mut rt, &mut seen);
    assert_eq!(lock_call(&mut rt, 0), err::OK);
    assert_eq!(
        lock_call(&mut rt, 1),
        err::OK,
        "its own release: no press needed"
    );
    assert_eq!(rt.take_lock_requests(), [false, true]);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [(event::POINTER_LOCK, 0, 0), (event::POINTER_LOCK, 1, 0)]
    );
}

/// SPEC-E.2.3: under a lock the page gets the mouse's movement, summed
/// into one `POINTER_DELTA` right before the next frame and none when it
/// sums to nothing, and no pointer moves or leaves; clicks carry its
/// middle and move no focus; a movement without a lock is not delivered.
#[test]
fn spec_e_2_3_a_locked_mouse_moves_the_page_not_the_pointer() {
    let mut rt = lock_runtime();
    let mut seen = 0;
    rt.event(event::POINTER_DELTA, 500, 0, 0, 0).unwrap();
    assert_eq!(lock_log(&mut rt, &mut seen), [], "no lock, no movement");
    rt.event(event::POINTER_DOWN, 1000, 2000, 1, 0).unwrap();
    lock_call(&mut rt, 1);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    lock_log(&mut rt, &mut seen);
    rt.event(event::POINTER_MOVE, 1234, 5678, 0, 0).unwrap();
    rt.event(event::POINTER_LEAVE, 0, 0, 0, 0).unwrap();
    rt.event(event::POINTER_DELTA, -250, 75, 1, 0).unwrap();
    rt.event(event::POINTER_DOWN, 1234, 5678, 1, 0).unwrap();
    rt.event(event::POINTER_UP, 1, 2, 1, 0).unwrap();
    rt.event(event::SCROLL, 0, 300, 0, 0).unwrap();
    rt.event(event::POINTER_DELTA, -50, 25, 0, 0).unwrap();
    assert!(rt.wants_frame(), "the client runs the next frame");
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [
            (event::POINTER_DOWN, 32_000, 24_000),
            (event::POINTER_UP, 32_000, 24_000),
            (event::SCROLL, 0, 300),
        ],
        "the movement waits for the frame"
    );
    rt.frame_with_dt(0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [(event::POINTER_DELTA, -300, 100)],
        "summed, once, before the frame"
    );
    rt.frame_with_dt(0).unwrap();
    rt.event(event::POINTER_DELTA, 40, 0, 0, 0).unwrap();
    rt.event(event::POINTER_DELTA, -40, 0, 0, 0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [],
        "none when it sums to nothing"
    );
    rt.resize(300, 101, 1.0).unwrap();
    rt.event(event::POINTER_DOWN, 1, 2, 1, 0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [(event::POINTER_DOWN, 15_000, 5_050)]
    );
    assert_eq!(rt.focus(), None);
}

/// SPEC-7.2.10, SPEC-8.1.2: a finger's tap under the lock is a click in the
/// middle as the mouse's, or where the finger was for a page that asked for
/// it; and only that tap, not the click after it. It is a press as any.
#[test]
fn spec_7_2_10_a_tap_is_where_the_page_asked_for_it() {
    let mut rt = lock_runtime();
    let mut seen = 0;
    rt.event(event::POINTER_DOWN, 1, 1, 1, 0).unwrap();
    lock_call(&mut rt, 1);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    lock_log(&mut rt, &mut seen);
    let (middle, there) = ((32_000, 24_000), (1234, 5678));
    for (asked, (x, y)) in [(false, middle), (true, there)] {
        rt.tapped(true, 1234, 5678, asked).unwrap();
        rt.tapped(false, 1234, 5678, asked).unwrap();
        assert_eq!(
            lock_log(&mut rt, &mut seen),
            [(event::POINTER_DOWN, x, y), (event::POINTER_UP, x, y)]
        );
    }
    rt.event(event::POINTER_DOWN, 1234, 5678, 1, 0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [(event::POINTER_DOWN, middle.0, middle.1)]
    );
    // The lock ends under the finger: it is still let go for the page.
    rt.tapped(true, 1234, 5678, true).unwrap();
    rt.event(event::KEY_DOWN, key::ESCAPE, 0, 0, 0).unwrap();
    rt.tapped(false, 1234, 5678, true).unwrap();
    let log = lock_log(&mut rt, &mut seen);
    assert_eq!(log.first(), Some(&(event::POINTER_DOWN, 1234, 5678)));
    assert_eq!(log.last(), Some(&(event::POINTER_UP, 1234, 5678)));
}

/// SPEC-E.2.3, SPEC-E.2.6: under a lock a click moves no focus, though
/// a focusable node lies under the middle it carries, and Tab moves none
/// either: both are the page's. Without a lock the same click focuses.
#[test]
fn spec_e_2_3_a_locked_click_moves_no_focus() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (import "vy" "sem_node" (func $sem_node (param i32 i32 i32 f32 f32 f32 f32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $sem_node (i32.const 1) (i32.const 0) (i32.const 15) (f32.const 0) (f32.const 0) (f32.const 100) (f32.const 100) (i32.const 0) (i32.const 0)))
                (drop (call $sem_node (i32.const 2) (i32.const 1) (i32.const 4) (f32.const 40) (f32.const 40) (f32.const 20) (f32.const 20) (i32.const 0) (i32.const 0)))
                (drop (call $sem_node (i32.const 3) (i32.const 1) (i32.const 4) (f32.const 0) (f32.const 80) (f32.const 20) (f32.const 20) (i32.const 0) (i32.const 0)))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then
                    (return (call $lock (local.get 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let mut rt = load(&bytes);
    rt.init(100, 100, 1.0).unwrap();
    rt.frame().unwrap();
    // A press on nothing focusable, then the lock.
    rt.event(event::POINTER_DOWN, 500, 500, 1, 0).unwrap();
    assert_eq!(rt.focus(), None);
    assert_eq!(lock_call(&mut rt, 1), err::OK);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    assert!(rt.locked());
    // The click carries the middle, over node 2: no focus.
    rt.event(event::POINTER_DOWN, 500, 500, 1, 0).unwrap();
    rt.event(event::POINTER_UP, 500, 500, 1, 0).unwrap();
    assert_eq!(rt.focus(), None, "a locked click focuses nothing");
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(rt.focus(), None, "Tab is the page's");
    // Let go: the same click focuses, and Tab moves on.
    lock_call(&mut rt, 0);
    rt.event(event::POINTER_DOWN, 5000, 5000, 1, 0).unwrap();
    assert_eq!(rt.focus(), Some(2));
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(rt.focus(), Some(3));
}

/// SPEC-E.2.4, SPEC-E.2.8: Escape under a lock is the client's, key and
/// release, and lets go with b = 1; a hidden page lets go with b = 2;
/// after either, a new lock needs a new gesture.
#[test]
fn spec_e_2_4_escape_and_hiding_let_go() {
    let mut rt = lock_runtime();
    let mut seen = 0;
    rt.event(event::POINTER_DOWN, 1, 1, 1, 0).unwrap();
    lock_call(&mut rt, 1);
    rt.take_lock_requests();
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    lock_log(&mut rt, &mut seen);
    rt.event(event::POINTER_DELTA, 70, 0, 0, 0).unwrap();
    // W is held across the Escape, and the mouse button too.
    rt.event(event::KEY_DOWN, 0x1A, 0, 0, 0).unwrap();
    rt.event(event::KEY_DOWN, key::ESCAPE, 0, 0, 0).unwrap();
    rt.event(event::KEY_UP, key::ESCAPE, 0, 0, 0).unwrap();
    rt.event(event::KEY_DOWN, 0x1A, 0, 1, 0).unwrap();
    rt.event(event::KEY_UP, 0x1A, 0, 0, 0).unwrap();
    rt.event(event::POINTER_UP, 1, 1, 0, 0).unwrap();
    assert!(!rt.locked());
    assert_eq!(rt.take_lock_requests(), [false], "the host lets go");
    rt.frame_with_dt(0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [
            (event::KEY_DOWN, 0x1A, 0),
            (event::POINTER_LOCK, 0, 1),
            (event::KEY_DOWN, 0x1A, 0),
            (event::KEY_UP, 0x1A, 0),
            (event::POINTER_UP, 1, 1),
        ],
        "the movement under the lock went with it"
    );
    assert_eq!(
        lock_call(&mut rt, 1),
        err::E_GESTURE,
        "the old click is spent, and neither Escape, W repeating, nor any release is a press"
    );
    // Without a lock, Escape is the page's again (SPEC-10.3.1).
    rt.event(event::KEY_DOWN, key::ESCAPE, 0, 0, 0).unwrap();
    rt.event(event::KEY_UP, key::ESCAPE, 0, 0, 0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [
            (event::KEY_DOWN, key::ESCAPE, 0),
            (event::KEY_UP, key::ESCAPE, 0)
        ]
    );
    assert_eq!(lock_call(&mut rt, 1), err::OK, "a key after the release");
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    lock_log(&mut rt, &mut seen);

    // The client takes the mouse back.
    rt.event(event::POINTER_LOCK, 0, 2, 0, 0).unwrap();
    assert_eq!(lock_log(&mut rt, &mut seen), [(event::POINTER_LOCK, 0, 2)]);
    assert_eq!(lock_call(&mut rt, 1), err::E_GESTURE);
    rt.event(event::POINTER_DOWN, 1, 1, 1, 0).unwrap();
    assert_eq!(lock_call(&mut rt, 1), err::OK);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    lock_log(&mut rt, &mut seen);

    // A hidden page has no lock: the release comes before VISIBILITY.
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [(event::POINTER_LOCK, 0, 2), (event::VISIBILITY, 0, 0)]
    );
    assert!(!rt.locked());
}

/// SPEC-E.2.6: under a lock Tab is the page's key and moves no focus.
#[test]
fn spec_e_2_6_tab_is_the_page_s_under_a_lock() {
    let mut rt = lock_runtime();
    let mut seen = 0;
    rt.event(event::POINTER_DOWN, 1, 1, 1, 0).unwrap();
    lock_call(&mut rt, 1);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    lock_log(&mut rt, &mut seen);
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert!(rt.host().keys_down.contains(&key::TAB));
    rt.event(event::KEY_UP, key::TAB, 1, 0, 0).unwrap();
    assert!(!rt.host().keys_down.contains(&key::TAB));
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [(event::KEY_DOWN, key::TAB, 0), (event::KEY_UP, key::TAB, 1)]
    );
    lock_call(&mut rt, 0);
    lock_log(&mut rt, &mut seen);
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(
        lock_log(&mut rt, &mut seen),
        [],
        "without a lock: the host's"
    );
}

// ---- sound (SPEC appendix F) ------------------------------------------------

/// A page that does with sound what its events say: 300 makes a sound of
/// the `b` bytes at `a`, at `c` samples a second; 301 drops sound `a`;
/// 302 plays sound `a` with the strengths `b` and `c` and the pitch `d`;
/// 303 plays sound `a` `b` times at full strength and answers how many
/// of the plays were answered with 0. Its memory holds a sound of the
/// largest size.
fn sound_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
            (import "vy" "snd_drop" (func $drop (param i32) (result i32)))
            (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 80)
            (data (i32.const 1024) "\01\02\03\04")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $n i32) (local $ok i32)
                (if (i32.eq (local.get 0) (i32.const 300)) (then
                    (return (call $sample (local.get 1) (local.get 2) (local.get 3)))))
                (if (i32.eq (local.get 0) (i32.const 301)) (then
                    (return (call $drop (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 302)) (then
                    (return (call $play (local.get 1) (local.get 2) (local.get 3) (local.get 4)))))
                (if (i32.eq (local.get 0) (i32.const 303)) (then
                    (block $done (loop $again
                        (br_if $done (i32.ge_u (local.get $n) (local.get 2)))
                        (if (i32.eqz (call $play (local.get 1)
                                (i32.const 1000) (i32.const 1000) (i32.const 1000)))
                            (then (local.set $ok (i32.add (local.get $ok) (i32.const 1)))))
                        (local.set $n (i32.add (local.get $n) (i32.const 1)))
                        (br $again)))
                    (return (local.get $ok))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

fn sound_runtime() -> Runtime {
    let mut rt = load(&sound_module());
    rt.init(640, 480, 1.0).unwrap();
    rt
}

fn sound_call(rt: &mut Runtime, kind: i32, args: [i32; 4]) -> i32 {
    rt.event(kind, args[0], args[1], args[2], args[3]).unwrap();
    rt.last_event_result()
}

/// A sound of `len` bytes at 22 050 samples a second: its id or an error.
fn sample(rt: &mut Runtime, len: i32) -> i32 {
    sound_call(rt, 300, [1024, len, 22_050, 0])
}

fn play(rt: &mut Runtime, id: i32, left: i32, right: i32, pitch: i32) -> i32 {
    sound_call(rt, 302, [id, left, right, pitch])
}

/// SPEC-4.3.4, SPEC-F.2.1: the three imports of sound are of ABI 1.3 and
/// need no capability; a module that imports them and declares 1.2 is
/// refused before it loads, each import by its name.
#[test]
fn spec_f_2_1_sound_needs_a_1_3_manifest_and_no_capability() {
    let bytes = sound_module();
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 3);
    let load = |abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(3).is_ok());
    match load(2) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            [
                "import vy::snd_sample is ABI 1.3 but the manifest declares 1.2 (SPEC-4.3.4)",
                "import vy::snd_drop is ABI 1.3 but the manifest declares 1.2 (SPEC-4.3.4)",
                "import vy::snd_play is ABI 1.3 but the manifest declares 1.2 (SPEC-4.3.4)",
            ]
        ),
        other => panic!("a 1.2 module importing sound: {other:?}"),
    }
    // No capability: the default options grant none, and a sound is made.
    let mut rt = sound_runtime();
    assert_eq!(sample(&mut rt, 64), 1, "{:?}", host_logs(&rt));
}

/// SPEC-F.2.2: `snd_sample` tries the length (2 at least, even, 4 MiB at
/// most, before any copy), the rate and the bytes, then the quotas: 256
/// living sounds and 16 MiB together. Its ids are positive and never
/// given twice. What it made is handed to the client with its bytes.
#[test]
fn spec_f_2_2_sounds_have_quotas() {
    let most = vy_abi::snd::MAX_SOUND_BYTES;
    let mut rt = sound_runtime();
    for len in [0, 1, 3, -2, most + 2, i32::MAX - 1] {
        assert_eq!(sample(&mut rt, len), err::E_ARG, "len {len}");
    }
    for rate in [0, 7_999, 48_001, -22_050] {
        assert_eq!(sound_call(&mut rt, 300, [1024, 64, rate, 0]), err::E_ARG);
    }
    // Bytes that are not all in the module's memory: 80 pages of it.
    let end = 80 * 65_536;
    assert_eq!(sound_call(&mut rt, 300, [end - 2, 4, 8_000, 0]), err::E_ARG);
    assert_eq!(sound_call(&mut rt, 300, [-4, 4, 8_000, 0]), err::E_ARG);
    assert!(rt.take_sounds().is_empty(), "nothing was made");
    // The edges are in.
    assert_eq!(sound_call(&mut rt, 300, [end - 2, 2, 8_000, 0]), 1);
    assert_eq!(sound_call(&mut rt, 300, [0, 2, 48_000, 0]), 2);
    assert_eq!(sound_call(&mut rt, 300, [1024, 4, 22_050, 0]), 3);
    let made = rt.take_sounds();
    assert_eq!(made.len(), 3);
    assert_eq!(
        made[2],
        Sound::Sample {
            id: 3,
            rate: 22_050,
            bytes: vec![1, 2, 3, 4]
        }
    );
    // 256 living sounds, and not one more; a drop makes room, and the
    // new sound has a new id.
    for id in 4..=256 {
        assert_eq!(sample(&mut rt, 2), id);
    }
    assert_eq!(sample(&mut rt, 2), err::E_QUOTA);
    assert_eq!(sound_call(&mut rt, 301, [7, 0, 0, 0]), err::OK);
    assert_eq!(sample(&mut rt, 2), 257);
    assert_eq!(sample(&mut rt, 2), err::E_QUOTA);

    // 16 MiB together: four of the largest, and then not two bytes more.
    let mut rt = sound_runtime();
    for id in 1..=4 {
        assert_eq!(sample(&mut rt, most), id, "{:?}", host_logs(&rt));
    }
    assert_eq!(sample(&mut rt, 2), err::E_QUOTA);
    assert_eq!(sound_call(&mut rt, 301, [2, 0, 0, 0]), err::OK);
    assert_eq!(sample(&mut rt, most - 2), 5);
    assert_eq!(sample(&mut rt, 2), 6);
    assert_eq!(sample(&mut rt, 2), err::E_QUOTA);
}

/// SPEC-F.2.3: `snd_drop` lets go of a living sound and answers 0, and
/// `E_ARG` for anything else; a dropped id is never living again, and
/// the client is told of the drop so that what plays of it falls silent.
/// A sound made and dropped before the client took it is one the client
/// is never handed, with what was played of it.
#[test]
fn spec_f_2_3_a_dropped_sound_never_comes_back() {
    let mut rt = sound_runtime();
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    for id in [0, 1, -1, 99] {
        assert_eq!(sound_call(&mut rt, 301, [id, 0, 0, 0]), err::E_ARG);
    }
    assert_eq!(sample(&mut rt, 64), 1);
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::OK);
    // The client takes the sound and its play, and is told of the drop.
    let asked = rt.take_sounds();
    assert!(matches!(asked[0], Sound::Sample { id: 1, .. }));
    assert_eq!(
        asked[1..],
        [Sound::Play {
            id: 1,
            left: 1000,
            right: 1000,
            pitch: 1000
        }]
    );
    assert_eq!(sound_call(&mut rt, 301, [1, 0, 0, 0]), err::OK);
    assert_eq!(sound_call(&mut rt, 301, [1, 0, 0, 0]), err::E_ARG, "twice");
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_ARG, "gone");
    assert_eq!(sample(&mut rt, 64), 2, "a new id");
    let asked = rt.take_sounds();
    assert_eq!(asked[0], Sound::Drop { id: 1 });
    assert!(matches!(asked[1], Sound::Sample { id: 2, .. }));
    assert_eq!(asked.len(), 2);
    // Made, played and dropped between two takes, with another sound's
    // play in between: the client is handed the other sound's alone.
    assert_eq!(sample(&mut rt, 64), 3);
    assert_eq!(play(&mut rt, 3, 500, 500, 1000), err::OK);
    assert_eq!(play(&mut rt, 2, 700, 700, 1000), err::OK);
    assert_eq!(sound_call(&mut rt, 301, [3, 0, 0, 0]), err::OK);
    assert_eq!(play(&mut rt, 3, 500, 500, 1000), err::E_ARG, "gone");
    assert_eq!(
        rt.take_sounds(),
        [Sound::Play {
            id: 2,
            left: 700,
            right: 700,
            pitch: 1000
        }]
    );
    assert_eq!(sample(&mut rt, 64), 4, "and its id is not given again");
}

/// SPEC-F.2.4: `snd_play` tries its arguments first (a living sound,
/// strengths of 0 to 1 000 and a pitch of 250 to 4 000), then the press,
/// then the plays of the frame: 64 are answered with 0 between two
/// frames, or before the first one, and the next with `E_QUOTA`; a
/// refused play is not counted and not passed on.
#[test]
fn spec_f_2_4_plays_have_limits() {
    let mut rt = sound_runtime();
    assert_eq!(sample(&mut rt, 64), 1);
    // The arguments before the press.
    for (id, left, right, pitch) in [
        (2, 1000, 1000, 1000),
        (0, 1000, 1000, 1000),
        (1, -1, 0, 1000),
        (1, 1001, 0, 1000),
        (1, 0, -1, 1000),
        (1, 0, 1001, 1000),
        (1, 500, 500, 249),
        (1, 500, 500, 4001),
    ] {
        assert_eq!(play(&mut rt, id, left, right, pitch), err::E_ARG);
    }
    assert_eq!(play(&mut rt, 1, 0, 0, 250), err::E_GESTURE);
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    rt.take_sounds();
    for (left, right, pitch) in [(0, 0, 250), (1000, 1000, 4000), (700, 300, 1000)] {
        assert_eq!(play(&mut rt, 1, left, right, pitch), err::OK);
    }
    assert_eq!(
        rt.take_sounds(),
        [(0, 0, 250), (1000, 1000, 4000), (700, 300, 1000)].map(|(left, right, pitch)| {
            Sound::Play {
                id: 1,
                left,
                right,
                pitch,
            }
        })
    );
    // 64 before the page's first frame has begun, as between any two
    // frames: 3 are spent, a refused one is not counted.
    assert_eq!(play(&mut rt, 1, 0, 0, 1), err::E_ARG);
    assert_eq!(sound_call(&mut rt, 303, [1, 100, 0, 0]), 61);
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_QUOTA);
    assert_eq!(rt.take_sounds().len(), 61);
    assert!(host_logs(&rt).contains(&"snd_play: E_QUOTA".to_string()));
    // A frame begins: 64 more.
    rt.frame_with_dt(0).unwrap();
    assert_eq!(sound_call(&mut rt, 303, [1, 100, 0, 0]), 64);
    rt.frame_with_dt(0).unwrap();
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::OK);
}

/// SPEC-F.2.5: nothing is played before the user has pressed a button or
/// a key in the page since it was loaded: a `POINTER_DOWN`, or a
/// `KEY_DOWN` that is not a repeat. A move, a release, a repeat and text
/// are no press. One press is enough for as long as the page runs, and a
/// page loaded anew needs its own.
#[test]
fn spec_f_2_5_no_sound_before_a_press() {
    for press in [
        (event::POINTER_DOWN, 10, 10, 1),
        (event::KEY_DOWN, 0x2C, 0, 0),
    ] {
        let mut rt = sound_runtime();
        assert_eq!(sample(&mut rt, 64), 1, "a sound is made without a press");
        assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_GESTURE);
        assert!(host_logs(&rt).contains(&"snd_play: E_GESTURE".to_string()));
        rt.event(event::POINTER_MOVE, 100, 100, 0, 0).unwrap();
        rt.event(event::POINTER_UP, 100, 100, 0, 0).unwrap();
        rt.event(event::KEY_UP, 0x04, 0, 0, 0).unwrap();
        rt.event(event::KEY_DOWN, 0x04, 0, 1, 0).unwrap();
        rt.text_input("a").unwrap();
        assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_GESTURE);
        assert!(rt
            .take_sounds()
            .iter()
            .all(|s| matches!(s, Sound::Sample { .. })));
        rt.event(press.0, press.1, press.2, press.3, 0).unwrap();
        assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::OK);
        // Long after, and without another press.
        for _ in 0..200 {
            rt.frame_with_dt(0).unwrap();
        }
        assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::OK);
    }
}

/// SPEC-F.2.7: the answers depend on the page's own calls and on the
/// press alone. A host that takes what was asked and one that never does
/// (no sound device, headless) give the same answers and are left with
/// the same living sounds, and the same calls give the same answers and
/// the same things asked every time.
#[test]
fn spec_f_2_7_the_answers_are_the_same_with_and_without_a_device() {
    // The sounds a host holds once it has done what it was handed.
    let held = |asked: &[Sound]| {
        let mut held = std::collections::BTreeSet::new();
        for s in asked {
            match s {
                Sound::Sample { id, .. } => assert!(held.insert(*id), "sound {id} twice"),
                Sound::Drop { id } => assert!(held.remove(id), "sound {id} was not held"),
                Sound::Play { id, .. } => assert!(held.contains(id), "sound {id} is not held"),
                Sound::Open { .. } | Sound::Scene { .. } => unreachable!("of ABI 1.10"),
            }
        }
        held
    };
    let run = |takes: bool| {
        let mut rt = sound_runtime();
        let mut answers = Vec::new();
        let mut asked = Vec::new();
        answers.push(play(&mut rt, 1, 1000, 1000, 1000));
        answers.push(sample(&mut rt, 4096));
        answers.push(play(&mut rt, 1, 1000, 1000, 1000));
        rt.event(event::KEY_DOWN, 0x2C, 0, 0, 0).unwrap();
        for k in 0..200 {
            answers.push(play(&mut rt, 1, k * 5, 1000 - k * 5, 250 + k * 18));
            if k % 70 == 0 {
                rt.frame_with_dt(0).unwrap();
            }
            if takes {
                asked.extend(rt.take_sounds());
            }
            if k == 150 {
                answers.push(sound_call(&mut rt, 301, [1, 0, 0, 0]));
                answers.push(sample(&mut rt, 2));
            }
        }
        asked.extend(rt.take_sounds());
        (answers, asked)
    };
    let (with, asked_with) = run(true);
    let (without, asked_without) = run(false);
    assert_eq!(with, without);
    // Sound 1 was dropped and sound 2 lives, whoever took and when; the
    // host that never took was not handed the sound that came and went.
    assert_eq!(held(&asked_with).into_iter().collect::<Vec<_>>(), [2]);
    assert_eq!(held(&asked_without).into_iter().collect::<Vec<_>>(), [2]);
    assert!(asked_with.contains(&Sound::Drop { id: 1 }));
    assert!(matches!(asked_without[..], [Sound::Sample { id: 2, .. }]));
    assert_eq!(run(true), (with.clone(), asked_with));
    assert_eq!(run(false), (without, asked_without));
    assert!(with.contains(&err::OK) && with.contains(&err::E_QUOTA) && with.contains(&err::E_ARG));
}

/// SPEC-9.3.5: what this client charges for sound. A sound is charged by
/// the byte when its bytes are read (4 a byte, as a model's), and not
/// when it is refused before that, by an argument or by a quota; a drop
/// and a play copy nothing and are charged nothing by the host.
#[test]
fn spec_9_3_5_a_sound_is_paid_for_by_the_byte() {
    assert_eq!(FUEL_PER_SOUND_BYTE, 4);
    let mut rt = sound_runtime();
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    let charged = |rt: &mut Runtime, kind: i32, args: [i32; 4]| -> (i32, u64) {
        let answer = sound_call(rt, kind, args);
        (answer, rt.host_mut().take_host_fuel())
    };
    let nothing = charged(&mut rt, 999, [0; 4]).1;
    assert_eq!(
        charged(&mut rt, 300, [1024, 10_000, 8_000, 0]),
        (1, nothing + 40_000)
    );
    assert_eq!(charged(&mut rt, 300, [1024, 2, 8_000, 0]), (2, nothing + 8));
    // Refused before the bytes are read: too long, an odd length, a rate
    // out of range, outside the memory.
    for args in [
        [1024, vy_abi::snd::MAX_SOUND_BYTES + 2, 8_000, 0],
        [1024, 9_999, 8_000, 0],
        [1024, 10_000, 7_000, 0],
        [80 * 65_536 - 2, 10_000, 8_000, 0],
    ] {
        assert_eq!(charged(&mut rt, 300, args), (err::E_ARG, nothing));
    }
    assert_eq!(
        charged(&mut rt, 302, [1, 1000, 1000, 1000]),
        (err::OK, nothing)
    );
    assert_eq!(charged(&mut rt, 301, [1, 0, 0, 0]), (err::OK, nothing));
    // Refused by a quota: nothing is read either, and nothing paid. With
    // the two bytes of sound 2, a fourth sound of 4 MiB is past the
    // 16 MiB there is.
    let most = vy_abi::snd::MAX_SOUND_BYTES;
    for _ in 0..3 {
        let (id, cost) = charged(&mut rt, 300, [1024, most, 8_000, 0]);
        assert!(id > 0);
        assert_eq!(cost, nothing + most as u64 * 4);
    }
    assert_eq!(
        charged(&mut rt, 300, [1024, most, 8_000, 0]),
        (err::E_QUOTA, nothing)
    );
}

// ---- granskning 0051 (docs/reviews/0051-abi-1.3-ljud.md) -------------------

/// SPEC-F.2.2, SPEC-F.2.4 (granskning 0051): the order holds when both
/// answers are due. With the quotas full an argument that does not hold
/// is still `E_ARG`, and only a call that holds in every argument is
/// `E_QUOTA`: 256 living sounds, 16 MiB together, 64 plays of a frame.
#[test]
fn review_0051_the_arguments_are_tried_before_the_quotas() {
    let most = vy_abi::snd::MAX_SOUND_BYTES;
    let end = 80 * 65_536;
    let refused_as_arguments = |rt: &mut Runtime| {
        for args in [
            [1024, 3, 22_050, 0],
            [1024, 0, 22_050, 0],
            [1024, most + 2, 22_050, 0],
            [1024, 2, 7_999, 0],
            [1024, 2, 48_001, 0],
            [end - 2, 4, 22_050, 0],
            [-2, 2, 22_050, 0],
        ] {
            assert_eq!(sound_call(rt, 300, args), err::E_ARG, "{args:?}");
        }
    };
    // 256 living sounds.
    let mut rt = sound_runtime();
    for id in 1..=vy_abi::snd::MAX_SOUNDS {
        assert_eq!(sample(&mut rt, 2), id);
    }
    refused_as_arguments(&mut rt);
    assert_eq!(sample(&mut rt, 2), err::E_QUOTA);
    // 16 MiB together.
    let mut rt = sound_runtime();
    for id in 1..=4 {
        assert_eq!(sample(&mut rt, most), id);
    }
    refused_as_arguments(&mut rt);
    assert_eq!(sample(&mut rt, 2), err::E_QUOTA);
    // 64 plays of a frame: a play that does not hold is `E_ARG` still,
    // and is not what the next frame's count begins with.
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(sound_call(&mut rt, 303, [1, 64, 0, 0]), 64);
    for (id, left, right, pitch) in [
        (5, 1000, 1000, 1000),
        (-1, 1000, 1000, 1000),
        (1, 1001, 0, 1000),
        (1, 0, -1, 1000),
        (1, 0, 0, 249),
        (1, 0, 0, 4001),
    ] {
        assert_eq!(play(&mut rt, id, left, right, pitch), err::E_ARG);
    }
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_QUOTA);
    // A dropped sound is an argument that does not hold, not a quota.
    assert_eq!(sound_call(&mut rt, 301, [1, 0, 0, 0]), err::OK);
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_ARG);
    assert_eq!(play(&mut rt, 2, 1000, 1000, 1000), err::E_QUOTA);
    rt.frame_with_dt(0).unwrap();
    assert_eq!(sound_call(&mut rt, 303, [2, 100, 0, 0]), 64);
}

/// SPEC-F.2.2 (granskning 0051, fynd 5): an id is "a positive number no
/// sound of the instance has had before". The counter has an end: after
/// id 2^31 − 1 there is no positive number left, and the import has to
/// say so with an error (`m3_model` says `E_QUOTA`, SPEC-D.5.1) and not
/// with a number below zero, which a page reads as an error it has no
/// name for while the runtime keeps the sound living and uncounted for.
#[test]
fn review_0051_the_ids_end_with_an_error_and_not_below_zero() {
    let mut rt = sound_runtime();
    rt.host_mut().sounds.set_given(i32::MAX as u32 - 1);
    assert_eq!(sample(&mut rt, 2), i32::MAX, "the last id there is");
    let after = sample(&mut rt, 2);
    assert_eq!(
        after,
        err::E_QUOTA,
        "after the last id: {after} ({:?})",
        host_logs(&rt).last()
    );
    // Nothing was made of it: the host is handed one sound.
    let made = rt
        .take_sounds()
        .iter()
        .filter(|s| matches!(s, Sound::Sample { .. }))
        .count();
    assert_eq!(made, 1);
}

/// A page that in one `vy_event` makes a sound it keeps and then makes
/// and drops `a` sounds of two bytes, and answers the id of the first.
fn churning_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
            (import "vy" "snd_drop" (func $drop (param i32) (result i32)))
            (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 1024) "\01\02\03\04")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $n i32) (local $first i32)
                (if (i32.eq (local.get 0) (i32.const 310)) (then
                    (local.set $first
                        (call $sample (i32.const 1024) (i32.const 4) (i32.const 22050)))
                    (block $done (loop $again
                        (br_if $done (i32.ge_u (local.get $n) (local.get 1)))
                        (drop (call $drop
                            (call $sample (i32.const 1024) (i32.const 2) (i32.const 8000))))
                        (local.set $n (i32.add (local.get $n) (i32.const 1)))
                        (br $again)))
                    (return (local.get $first))))
                (if (i32.eq (local.get 0) (i32.const 302)) (then
                    (return (call $play (local.get 1) (local.get 2) (local.get 3) (local.get 4)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-F.2.2, SPEC-F.2.3 (granskning 0051, fynd 6): what a host is
/// handed is what the page holds. A host that takes after every call,
/// as the tab process does, must be handed every sound that is living
/// when the call is over, however many others the same call made and
/// dropped: a sound the page was given an id for and may play is
/// otherwise one the client never got, and it plays nothing for good.
#[test]
fn review_0051_a_call_that_churns_sounds_loses_none_that_lives() {
    let mut rt = load(&churning_module());
    rt.init(640, 480, 1.0).unwrap();
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert!(rt.take_sounds().is_empty());
    // One call: a sound that stays, and 2 100 that come and go.
    let first = sound_call(&mut rt, 310, [2_100, 0, 0, 0]);
    assert_eq!(first, 1);
    let asked = rt.take_sounds();
    // The page may play it, and is told so.
    assert_eq!(play(&mut rt, first, 1000, 1000, 1000), err::OK);
    // What the host was handed, applied in order, is what lives.
    let mut held = std::collections::BTreeSet::new();
    for s in &asked {
        match s {
            Sound::Open { .. } | Sound::Scene { .. } => unreachable!("of ABI 1.10"),
            Sound::Sample { id, .. } => {
                held.insert(*id);
            }
            Sound::Drop { id } => {
                held.remove(id);
            }
            Sound::Play { .. } => {}
        }
    }
    assert_eq!(
        held.into_iter().collect::<Vec<_>>(),
        [first as u32],
        "the host was handed {} things and does not hold the living sound",
        asked.len()
    );
}

/// SPEC-F.2.5 (granskning 0051): what is a press for sound is what the
/// runtime is handed as one, also when the host itself uses the key: Tab
/// moves the focus (SPEC-10.3.1) and is no `KEY_DOWN` of the page's, and
/// is a press all the same, as it is for the mouse lock (SPEC-E.2.1). A
/// scroll, a resize and the page being shown again are none.
#[test]
fn review_0051_what_counts_as_a_press_for_sound() {
    let mut rt = sound_runtime();
    assert_eq!(sample(&mut rt, 64), 1);
    rt.event(event::SCROLL, 0, 120, 0, 0).unwrap();
    rt.resize(800, 600, 1.0).unwrap();
    rt.event(event::VISIBILITY, 0, 0, 0, 0).unwrap();
    rt.event(event::VISIBILITY, 1, 0, 0, 0).unwrap();
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::E_GESTURE);
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(play(&mut rt, 1, 1000, 1000, 1000), err::OK);
}

// ---- granskning 0051, uppföljning (9efd504) -------------------------------

/// SPEC-F.2.7, SPEC-F.2.2, SPEC-F.2.3 (granskning 0051, uppföljning): the
/// answers are the page's own business, and the host holds what lives.
/// The same calls, with frames between them, are answered the same
/// whether the host takes after every call, now and then, or not until
/// the end; and whenever it takes, what it has been handed, done in
/// order, leaves it holding exactly the sounds that live in the page,
/// with no id twice, no drop of a sound it does not hold and no play of
/// one. A host that never took is handed fewer plays, and nothing else
/// less.
#[test]
fn review_0051_whoever_takes_and_when_the_host_holds_what_lives() {
    // What a host holds, and how many plays it was handed.
    #[derive(Default)]
    struct Held {
        sounds: std::collections::BTreeSet<u32>,
        plays: usize,
    }
    impl Held {
        fn take(&mut self, rt: &mut Runtime) {
            for s in rt.take_sounds() {
                match s {
                    Sound::Open { .. } | Sound::Scene { .. } => unreachable!("of ABI 1.10"),
                    Sound::Sample { id, .. } => assert!(self.sounds.insert(id), "id {id} twice"),
                    Sound::Drop { id } => assert!(self.sounds.remove(&id), "{id} not held"),
                    Sound::Play { id, .. } => {
                        assert!(self.sounds.contains(&id), "a play of {id}, not held");
                        self.plays += 1;
                    }
                }
            }
        }
    }
    // The same every time: a xorshift.
    let run = |seed: u32, takes: u32| {
        let mut x = seed;
        let mut next = move |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % n
        };
        let mut rt = sound_runtime();
        rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
        let (mut living, mut answers) = (Vec::<i32>::new(), Vec::new());
        let mut host = Held::default();
        for step in 0..1_500u32 {
            // Mostly plays, many of them a frame's worth at once, so
            // that a host that never takes is past what is kept for it;
            // a sound comes and goes now and then.
            let answer = match next(20) {
                0..=2 => {
                    let id = sample(&mut rt, 2 + 2 * next(40) as i32);
                    if id > 0 {
                        living.push(id);
                    }
                    id
                }
                3..=4 if !living.is_empty() => {
                    let id = living.swap_remove(next(living.len() as u32) as usize);
                    sound_call(&mut rt, 301, [id, 0, 0, 0])
                }
                5..=6 => {
                    rt.frame_with_dt(0).unwrap();
                    0
                }
                7..=10 if !living.is_empty() => {
                    let id = living[next(living.len() as u32) as usize];
                    sound_call(&mut rt, 303, [id, 80, 0, 0])
                }
                _ => {
                    // A living sound, or now and then one that is not.
                    let id = match living.len() {
                        0 => 1,
                        n if next(10) > 0 => living[next(n as u32) as usize],
                        _ => 1 + next(400) as i32,
                    };
                    play(&mut rt, id, 1000, 500, 1000)
                }
            };
            answers.push(answer);
            if takes > 0 && step % takes == 0 {
                host.take(&mut rt);
                // (A copy: the order of `living` is part of what the
                // calls are chosen from.)
                let mut lives = living.clone();
                lives.sort_unstable();
                let held: Vec<i32> = host.sounds.iter().map(|id| *id as i32).collect();
                assert_eq!(held, lives, "step {step}, taking every {takes}");
            }
        }
        // Then more plays of one sound that stays than are kept for a
        // host that never takes: 80 frames of 64.
        if living.is_empty() {
            living.push(sample(&mut rt, 64));
        }
        for k in 0..80u32 {
            answers.push(sound_call(&mut rt, 303, [living[0], 80, 0, 0]));
            rt.frame_with_dt(0).unwrap();
            if takes > 0 && k % takes == 0 {
                host.take(&mut rt);
            }
        }
        // (Granskning 0051, andra uppföljningen.) The same of a sound
        // made now, which the host that takes seldom has not been handed
        // either: the plays kept of it are let go on the way, and then
        // the sound itself goes, with what is still kept of it.
        let fresh = sample(&mut rt, 64);
        answers.push(fresh);
        for k in 0..80u32 {
            answers.push(sound_call(&mut rt, 303, [fresh, 80, 0, 0]));
            rt.frame_with_dt(0).unwrap();
            if takes > 0 && (k + 3) % takes == 0 {
                host.take(&mut rt);
            }
        }
        answers.push(sound_call(&mut rt, 301, [fresh, 0, 0, 0]));
        // And sounds that come and go with a play each, more of them
        // than the queue keeps empty places for, among plays of one
        // that stays.
        for k in 0..300u32 {
            let id = sample(&mut rt, 2);
            answers.push(id);
            answers.push(play(&mut rt, id, 1000, 1000, 1000));
            if k % 5 == 0 {
                answers.push(play(&mut rt, living[0], 1000, 1000, 1000));
            }
            answers.push(sound_call(&mut rt, 301, [id, 0, 0, 0]));
            if k % 30 == 0 {
                rt.frame_with_dt(0).unwrap();
            }
            if takes > 0 && (k + 1) % takes == 0 {
                host.take(&mut rt);
            }
        }
        let last = sample(&mut rt, 64);
        answers.push(last);
        answers.push(play(&mut rt, last, 1000, 1000, 1000));
        living.push(last);
        host.take(&mut rt);
        living.sort_unstable();
        let held: Vec<i32> = host.sounds.iter().map(|id| *id as i32).collect();
        assert_eq!(held, living, "at the end, taking every {takes}");
        (answers, living, host.plays)
    };
    for seed in [0x51ED, 0x9E37_79B9] {
        let (answers, living, plays) = run(seed, 1);
        assert!(answers.contains(&err::OK) && answers.contains(&err::E_QUOTA));
        assert!(answers.contains(&err::E_ARG) && !living.is_empty());
        // More plays than are kept for a host that never takes.
        assert!(plays > 5_000, "{plays} plays");
        for takes in [7, 500, 0] {
            let (same, lives, handed) = run(seed, takes);
            let differs = same.iter().zip(&answers).position(|(a, b)| a != b);
            assert_eq!(differs, None, "the answers, taking every {takes}");
            assert_eq!((same.len(), lives), (answers.len(), living.clone()));
            // Plays of sounds that came and went before the host took,
            // and what was past keeping, are not handed over: never more
            // than to the host that took every time.
            assert!(handed <= plays, "{handed} plays, taking every {takes}");
            // (4 096 things are kept at most before the plays go.)
            assert!(takes > 0 || handed <= 4_096, "{handed} plays, never taken");
        }
        assert!(
            run(seed, 1) == (answers, living, plays),
            "the same every time"
        );
    }
}

/// A page that in its next `vy_frame` keeps `a` sounds and asks for `b`
/// plays of the first of them, all still kept for the host, and then
/// makes and drops `c` sounds of two bytes; with `d` set it instead drops
/// the oldest sound it keeps and makes a new one, `c` times. Event 320
/// says what the frame is to do.
fn drop_cost_module() -> Vec<u8> {
    wasm(&format!(
        r#"(module
            (import "vy" "snd_sample" (func $sample (param i32 i32 i32) (result i32)))
            (import "vy" "snd_drop" (func $drop (param i32) (result i32)))
            (import "vy" "snd_play" (func $play (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (global $keep (mut i32) (i32.const 0))
            (global $plays (mut i32) (i32.const 0))
            (global $pairs (mut i32) (i32.const 0))
            (global $oldest (mut i32) (i32.const 0))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (local $n i32) (local $first i32) (local $id i32)
                (block $d1 (loop $l1
                    (br_if $d1 (i32.ge_u (local.get $n) (global.get $keep)))
                    (local.set $id (call $sample (i32.const 1024) (i32.const 2) (i32.const 8000)))
                    (if (i32.eqz (local.get $first)) (then (local.set $first (local.get $id))))
                    (local.set $n (i32.add (local.get $n) (i32.const 1)))
                    (br $l1)))
                (local.set $n (i32.const 0))
                (block $d2 (loop $l2
                    (br_if $d2 (i32.ge_u (local.get $n) (global.get $plays)))
                    (drop (call $play (local.get $first)
                        (i32.const 1) (i32.const 1) (i32.const 1000)))
                    (local.set $n (i32.add (local.get $n) (i32.const 1)))
                    (br $l2)))
                (local.set $n (i32.const 0))
                (block $d3 (loop $l3
                    (br_if $d3 (i32.ge_u (local.get $n) (global.get $pairs)))
                    (if (global.get $oldest)
                        (then
                            (drop (call $drop (local.get $first)))
                            (local.set $first (i32.add (local.get $first) (i32.const 1)))
                            (drop (call $sample
                                (i32.const 1024) (i32.const 2) (i32.const 8000))))
                        (else
                            (drop (call $drop (call $sample
                                (i32.const 1024) (i32.const 2) (i32.const 8000))))))
                    (local.set $n (i32.add (local.get $n) (i32.const 1)))
                    (br $l3)))
                (global.set $pairs (i32.const 0))
                (local.get $first))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 320)) (then
                    (global.set $keep (local.get 1))
                    (global.set $plays (local.get 2))
                    (global.set $pairs (local.get 3))
                    (global.set $oldest (local.get 4))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
}

/// SPEC-9.3.5, SPEC-5.3.3 (granskning 0051, uppföljning, U1): what the
/// host does for a call is paid for in fuel or does not grow with what
/// the page has piled up, so that a frame within its budget is a frame
/// of about that much work. A `snd_drop` is charged as a call, so it
/// goes through no more of what is kept for the host than its own sound
/// and the plays of it: with 255 sounds and 64 plays kept, pairs of
/// `snd_sample` and `snd_drop` go through as few places of the queue as
/// with nothing kept, also when it is the oldest sound kept that is
/// dropped each time. (The review measured time for each unit of fuel,
/// 80 ms against 7 ms for 200 000 pairs; this counts the places, which
/// says the same and does not depend on the machine.)
#[test]
fn review_0051_a_drop_costs_no_more_with_much_kept_for_the_host() {
    let bytes = drop_cost_module();
    const PAIRS: i32 = 10_000;
    // Places of the queue gone through by the drops of a frame of
    // 10 000 pairs, with `keep` sounds and `plays` plays kept for the
    // host; with `oldest` it is the oldest sound kept that is dropped
    // each time.
    let gone_through = |keep: i32, plays: i32, oldest: i32| {
        let mut rt = load(&bytes);
        rt.init(640, 480, 1.0).unwrap();
        rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
        rt.frame_with_dt(0).unwrap();
        rt.event(320, keep, plays, PAIRS, oldest).unwrap();
        rt.frame_with_dt(0).unwrap();
        let stats = rt.last_frame();
        assert!(stats.ops_reported > 0 && !stats.over_budget);
        let places = rt.host_mut().sounds.gone_through;
        // The host is handed what lives, whatever was gone through.
        let made = rt
            .take_sounds()
            .iter()
            .filter(|s| matches!(s, Sound::Sample { .. }))
            .count();
        assert_eq!(made, keep as usize, "{keep} sounds are kept");
        places
    };
    let bare = gone_through(1, 0, 0);
    let piled = gone_through(255, 64, 0);
    let oldest = gone_through(255, 64, 1);
    // A place for the sound itself, and each place closed up over once
    // or twice: a handful for each pair, however much is kept.
    let most = PAIRS as u64 * 5;
    assert!(
        bare >= PAIRS as u64 && bare <= most && piled <= most && oldest <= most,
        "places gone through by 10 000 drops: {bare} with nothing kept; {piled}, and {oldest} dropping the oldest, with 255 sounds and 64 plays kept"
    );
}

/// A page for identity (SPEC appendix G): event 200 calls
/// `id_sign(a, b)` and returns what it returned; event 201 sets what
/// `vy_alloc` returns from then on; every other event is logged from 4096
/// as kind, a, b, c, d, the count at 4092. The server's question is the
/// 24 bytes at 16.
fn id_runtime(identity: IdGrant) -> Runtime {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "question-from-the-server")
            (global $room (mut i32) (i32.const 32768))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $at i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then
                    (return (call $sign (local.get 1) (local.get 2)))))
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
            (func (export "vy_alloc") (param i32) (result i32) global.get $room))"#
    ));
    let options = Options {
        identity,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(640, 480, 1.0).unwrap();
    rt
}

const ID_QUESTION: &[u8] = b"question-from-the-server";

fn id_call(rt: &mut Runtime, ptr: i32, len: i32) -> i32 {
    rt.event(200, ptr, len, 0, 0).unwrap();
    rt.last_event_result()
}

/// Ask with the question at 16.
fn id_ask(rt: &mut Runtime) -> i32 {
    id_call(rt, 16, ID_QUESTION.len() as i32)
}

/// The events the identity page has logged since the last call.
fn id_log(rt: &mut Runtime, seen: &mut usize) -> Vec<[i32; 5]> {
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

/// SPEC-G.2.2: `id_sign` is new in 1.4, so a module that imports it needs
/// a manifest that declares 1.4 (SPEC-4.3.4).
#[test]
fn spec_g_2_2_id_sign_needs_a_1_4_manifest() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (call $sign (local.get 1) (local.get 2)))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 4);
    let load = |abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(4).is_ok());
    match load(3) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            ["import vy::id_sign is ABI 1.4 but the manifest declares 1.3 (SPEC-4.3.4)"]
        ),
        other => panic!("a 1.3 module importing id_sign: {other:?}"),
    }
}

/// SPEC-G.2.2: `id_sign` tries in the order the sentence gives and returns
/// the first that holds: `E_DENIED` without the capability, `E_ARG` for a
/// question of no bytes, of more than 1 024 or outside memory, `E_RATE`
/// while a request waits, `E_GESTURE` when the user would have to be
/// asked and no press came within a second; else the request's id, 1 for
/// the first and one more for each. A refused call is logged and asks the
/// client nothing.
#[test]
fn spec_g_2_2_id_sign_is_tried_in_order() {
    // Without the capability nothing else is looked at.
    let mut rt = id_runtime(IdGrant::Off);
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(id_ask(&mut rt), err::E_DENIED);
    assert_eq!(id_call(&mut rt, 16, 0), err::E_DENIED, "before E_ARG");
    assert!(host_logs(&rt).contains(&"id_sign: E_DENIED".to_string()));
    assert!(rt.take_id_requests().is_empty());

    // The question, before anything is asked of the user.
    let mut rt = id_runtime(IdGrant::Ask);
    assert_eq!(id_call(&mut rt, 16, 0), err::E_ARG, "no question");
    assert_eq!(id_call(&mut rt, 16, -1), err::E_ARG);
    assert_eq!(id_call(&mut rt, -1, 8), err::E_ARG);
    assert_eq!(id_call(&mut rt, 16, 1025), err::E_ARG, "over 1 024 bytes");
    assert_eq!(
        id_call(&mut rt, 65_536 - 8, 9),
        err::E_ARG,
        "outside memory"
    );
    assert!(host_logs(&rt).contains(
        &"id_sign: E_ARG (challenge is 1025 bytes, cap is 1024; nothing copied)".to_string()
    ));
    // No press: the client would have to ask, and may not.
    assert_eq!(id_ask(&mut rt), err::E_GESTURE);
    rt.event(event::POINTER_MOVE, 10, 10, 0, 0).unwrap();
    assert_eq!(id_ask(&mut rt), err::E_GESTURE, "a move is no press");
    assert!(rt.take_id_requests().is_empty());
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(id_call(&mut rt, 16, 1024), 1, "1 024 bytes are within");
    let asked = rt.take_id_requests();
    assert_eq!(asked.len(), 1);
    assert_eq!((asked[0].id, asked[0].pressed), (1, true));
    assert_eq!(asked[0].challenge.len(), 1024);
    assert_eq!(&asked[0].challenge[..ID_QUESTION.len()], ID_QUESTION);
    // One waits: E_RATE, also for a call that would otherwise be E_GESTURE,
    // and E_ARG still comes before it.
    assert_eq!(id_ask(&mut rt), err::E_RATE);
    assert_eq!(id_call(&mut rt, 16, 0), err::E_ARG, "before E_RATE");
    for _ in 0..63 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(id_ask(&mut rt), err::E_RATE, "before E_GESTURE");
    assert!(rt.take_id_requests().is_empty());
    // Answered: the next may be asked, with a new press, and gets 2.
    assert!(rt.id_signed(1, Err(err::E_DENIED)).is_ok());
    assert_eq!(id_ask(&mut rt), err::E_GESTURE, "the press is 1 008 ms old");
    rt.event(event::KEY_DOWN, 0x2C, 0, 0, 0).unwrap();
    for _ in 0..62 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(id_ask(&mut rt), 2, "1 s after the press: still within");
    assert_eq!(rt.take_id_requests()[0].id, 2);

    // Granted: nothing has to be asked, so no press is needed.
    let mut rt = id_runtime(IdGrant::On);
    assert_eq!(id_ask(&mut rt), 1);
    let asked = rt.take_id_requests();
    assert_eq!(
        asked,
        [IdRequest {
            id: 1,
            challenge: ID_QUESTION.to_vec(),
            pressed: false,
        }]
    );
}

/// SPEC-G.2.2: a page gets 30 ids a minute of the host's clock and
/// `E_RATE` for the next, until the oldest of them is a minute old; a
/// refused call takes none of the 30.
#[test]
fn spec_g_2_2_thirty_requests_a_minute() {
    let mut rt = id_runtime(IdGrant::On);
    for id in 1..=30 {
        assert_eq!(id_ask(&mut rt), id);
        assert_eq!(id_ask(&mut rt), err::E_RATE, "one waits");
        assert!(rt.id_signed(id, Err(err::E_DENIED)).is_ok());
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(rt.take_id_requests().len(), 30);
    assert_eq!(id_ask(&mut rt), err::E_RATE, "the thirty-first");
    assert!(host_logs(&rt).contains(&"id_sign: E_RATE".to_string()));
    // The first was asked at 0 ms and 30 frames have passed: 480 ms. At
    // 59 984 ms it is not yet a minute old; at 60 000 it is.
    for _ in 0..(59_984 - 480) / 16 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(id_ask(&mut rt), err::E_RATE, "59 984 ms after the first");
    rt.frame_with_dt(0).unwrap();
    assert_eq!(id_ask(&mut rt), 31, "a minute after the first");
    assert!(rt.id_signed(31, Err(err::E_DENIED)).is_ok());
    assert_eq!(id_ask(&mut rt), err::E_RATE, "the second is 16 ms younger");
    rt.frame_with_dt(0).unwrap();
    assert_eq!(id_ask(&mut rt), 32);
    assert_eq!(rt.take_id_requests().len(), 2);
}

/// SPEC-G.2.3: a request with an id gets exactly one answer, `ID_SIGNED`
/// with the id in `a`: with `b = 0` the assertion is in the module's
/// memory at `c`, `d` bytes, put there through `vy_alloc`; with a code,
/// `c` and `d` are 0; `E_OOM` when `vy_alloc` gave no room. An answer to
/// a request that does not wait is not delivered.
#[test]
fn spec_g_2_3_each_request_has_one_answer() {
    let mut rt = id_runtime(IdGrant::On);
    let mut seen = 0;
    // Nothing asked: an answer is dropped.
    assert!(!rt.id_signed(1, Ok(b"VYA1...")).unwrap());
    assert_eq!(id_log(&mut rt, &mut seen), [] as [[i32; 5]; 0]);

    let assertion: Vec<u8> = (0..300u32).map(|i| (i * 7) as u8).collect();
    assert_eq!(id_ask(&mut rt), 1);
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [] as [[i32; 5]; 0],
        "no answer yet"
    );
    assert!(
        !rt.id_signed(2, Ok(&assertion)).unwrap(),
        "not the one that waits"
    );
    rt.id_signed(1, Ok(&assertion)).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::ID_SIGNED, 1, err::OK, 32768, 300]]
    );
    assert_eq!(rt.read_memory(32768, 300), assertion);
    // Answered once: a second answer is nothing.
    assert!(!rt.id_signed(1, Ok(&assertion)).unwrap());
    assert!(!rt.id_signed(1, Err(err::E_DENIED)).unwrap());
    assert_eq!(id_log(&mut rt, &mut seen), [] as [[i32; 5]; 0]);

    // The codes of the sentence, with no pointer and no length.
    for (id, code) in [(2, err::E_DENIED), (3, err::E_NET)] {
        assert_eq!(id_ask(&mut rt), id);
        rt.id_signed(id, Err(code)).unwrap();
        assert_eq!(
            id_log(&mut rt, &mut seen),
            [[event::ID_SIGNED, id, code, 0, 0]]
        );
    }
    // What is no code, and an assertion of no bytes, is a no.
    assert_eq!(id_ask(&mut rt), 4);
    rt.id_signed(4, Err(0)).unwrap();
    assert_eq!(id_ask(&mut rt), 5);
    rt.id_signed(5, Ok(b"")).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [
            [event::ID_SIGNED, 4, err::E_DENIED, 0, 0],
            [event::ID_SIGNED, 5, err::E_DENIED, 0, 0]
        ]
    );

    // No room from `vy_alloc`: null, or a place outside memory.
    for (id, room) in [(6, 0), (7, 65_536 - 299), (8, -4)] {
        rt.event(201, room, 0, 0, 0).unwrap();
        assert_eq!(id_ask(&mut rt), id);
        rt.id_signed(id, Ok(&assertion)).unwrap();
        assert_eq!(
            id_log(&mut rt, &mut seen),
            [[event::ID_SIGNED, id, err::E_OOM, 0, 0]],
            "vy_alloc returned {room}"
        );
    }
    assert!(host_logs(&rt).contains(
        &"ID_SIGNED without its assertion: vy_alloc(300) returned 0 (SPEC-5.1.6)".to_string()
    ));
    // The last byte of memory is room.
    rt.event(201, 65_536 - 300, 0, 0, 0).unwrap();
    assert_eq!(id_ask(&mut rt), 9);
    rt.id_signed(9, Ok(&assertion)).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::ID_SIGNED, 9, err::OK, 65_536 - 300, 300]]
    );
}

/// SPEC-G.2.5: the runtime, which runs the page, has no key and makes no
/// assertion: it passes the question on as the page gave it, with whether
/// the page had a press, and delivers only what the host answers.
#[test]
fn spec_g_2_5_the_runtime_asks_and_never_signs() {
    let mut rt = id_runtime(IdGrant::Ask);
    let mut seen = 0;
    rt.event(event::KEY_DOWN, 0x2C, 0, 0, 0).unwrap();
    assert_eq!(id_ask(&mut rt), 1);
    for _ in 0..200 {
        rt.frame_with_dt(0).unwrap();
    }
    assert!(
        id_log(&mut rt, &mut seen)
            .iter()
            .all(|e| e[0] != event::ID_SIGNED),
        "no answer before the host's"
    );
    assert_eq!(
        rt.take_id_requests(),
        [IdRequest {
            id: 1,
            challenge: ID_QUESTION.to_vec(),
            pressed: true,
        }]
    );
    assert!(rt.take_id_requests().is_empty(), "handed over once");
    rt.id_signed(1, Ok(b"from the window's process")).unwrap();
    let log = id_log(&mut rt, &mut seen);
    let answer = log.iter().find(|e| e[0] == event::ID_SIGNED).unwrap();
    assert_eq!(
        rt.read_memory(answer[3] as usize, answer[4] as usize),
        b"from the window's process"
    );
}

/// SPEC-G.2.6: the page is told with `CAPABILITY`, `a = 7`, `b = 1` when
/// `identity` is granted and `b = 0` when it is taken back; after that
/// `id_sign` is `E_DENIED`, and a request that waited still gets its one
/// answer from the client.
#[test]
fn spec_g_2_6_capability_seven_is_told() {
    assert_eq!(vy_abi::cap::IDENTITY, 7);
    let mut rt = id_runtime(IdGrant::Ask);
    let mut seen = 0;
    assert_eq!(rt.id_grant(), IdGrant::Ask);
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    id_log(&mut rt, &mut seen);
    assert_eq!(id_ask(&mut rt), 1);
    // The user says yes: granted, then the assertion.
    rt.set_identity(IdGrant::On).unwrap();
    rt.id_signed(1, Ok(b"VYA1")).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [
            [event::CAPABILITY, 7, 1, 0, 0],
            [event::ID_SIGNED, 1, err::OK, 32768, 4]
        ]
    );
    for _ in 0..100 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(id_ask(&mut rt), 2, "granted: no press is needed");
    // Taken back while one waits.
    rt.set_identity(IdGrant::Off).unwrap();
    assert_eq!(id_ask(&mut rt), err::E_DENIED);
    rt.id_signed(2, Err(err::E_DENIED)).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [
            [event::CAPABILITY, 7, 0, 0, 0],
            [event::ID_SIGNED, 2, err::E_DENIED, 0, 0]
        ]
    );
    // The user logged out of the client: the page may ask again, and the
    // client asks the user again.
    rt.set_identity(IdGrant::Ask).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::CAPABILITY, 7, 0, 0, 0]]
    );
    assert_eq!(id_ask(&mut rt), err::E_GESTURE);
    // The ids of 1.0 are as they were: 7 is not one of `set_capability`'s.
    assert!(rt.set_capability(7, true).is_err());
}

// ---- granskning 0068 (docs/reviews/0068-vy-id-2.md) ----
//
// A test that is ignored is red on the branch and names its finding; it
// asks for the right behaviour, and turns green when the finding is
// fixed. The others hold.

/// Finding 2. One press is good for every question the page can fit into
/// the second after it. The lock takes a press back when the user or the
/// client lets go (`pressed_since_release`, SPEC-E.2.1); `id_sign` looks
/// at the time of the press alone and does not use it up. A user who
/// closes the client's question without a yes or a no that is kept (no
/// identity, or "not now") gets it again from the same press, for as
/// long as the second lasts: here 30 requests, all the minute allows,
/// each one a question in a client with a window.
#[test]
fn review_0068_a_press_is_good_for_one_question() {
    let mut rt = id_runtime(IdGrant::Ask);
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    let mut questions = 0;
    loop {
        let id = id_ask(&mut rt);
        if id < 0 {
            break;
        }
        let asked = rt.take_id_requests();
        assert!(asked[0].pressed, "the client may ask the user (SPEC-G.2.5)");
        questions += 1;
        // The user closed the question: no yes, and no no that is kept.
        rt.id_signed(id, Err(err::E_DENIED)).unwrap();
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(
        questions, 1,
        "questions the client was asked to put for one press"
    );
}

/// Finding 2, second part. SPEC-G.2.2 says "the instance has not had a
/// press". A Tab is the host's (SPEC-10.3.1): with nothing to focus the
/// page is not called at all, and the runtime still counts the key as the
/// page's press.
#[test]
fn review_0068_a_key_the_page_never_got_is_no_press() {
    let mut rt = id_runtime(IdGrant::Ask);
    let mut seen = 0;
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [] as [[i32; 5]; 0],
        "the page was told of no key"
    );
    assert_eq!(id_ask(&mut rt), err::E_GESTURE);
}

/// Finding 10. SPEC-G.2.2: `E_RATE` while one of the page's requests
/// waits for its answer. The runtime forgets the request that waits
/// before it calls `vy_alloc` for the assertion, so a page that asks from
/// `vy_alloc` gets a new id while the answer to the one before is still
/// on its way.
#[test]
fn review_0068_no_new_request_while_an_answer_is_on_its_way() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "question-from-the-server")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 200)) (then
                    (return (call $sign (i32.const 16) (i32.const 24)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32)
                (i32.store (i32.const 4000) (call $sign (i32.const 16) (i32.const 24)))
                i32.const 32768))"#
    ));
    let options = Options {
        identity: IdGrant::On,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(640, 480, 1.0).unwrap();
    rt.event(200, 0, 0, 0, 0).unwrap();
    assert_eq!(rt.last_event_result(), 1);
    rt.id_signed(1, Ok(b"VYA1")).unwrap();
    let from_alloc = i32::from_le_bytes(rt.read_memory(4000, 4).try_into().unwrap());
    assert_eq!(
        from_alloc,
        err::E_RATE,
        "id_sign from vy_alloc, before the page has the answer to request 1"
    );
}

/// Holds. The threat analysis, point 7: the runtime has no key and makes
/// no assertion. It cannot: the crate has nothing to sign with. What
/// signs is `vy-id`, which the runtime does not link.
#[test]
fn review_0068_the_runtime_has_nothing_to_sign_with() {
    let dependencies: Vec<&str> = include_str!("../Cargo.toml")
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .collect();
    for signer in ["vy-id", "ed25519"] {
        assert!(
            dependencies.iter().all(|l| !l.contains(signer)),
            "vy-runtime depends on {signer}"
        );
    }
}

/// Holds. What the client answers is all a page is told, whatever the
/// client hands the runtime (SPEC-G.2.3): a code that is no code and an
/// assertion of no bytes are a no, an id that does not wait is nothing,
/// and when the grant is taken back the request that waited still gets
/// its one answer. A page whose grant is `Off` never reaches the client:
/// nothing is handed over, whatever it asks and however it presses.
#[test]
fn review_0068_a_page_without_the_grant_reaches_nobody() {
    let mut rt = id_runtime(IdGrant::Off);
    let mut seen = 0;
    for _ in 0..40 {
        rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
        assert_eq!(id_ask(&mut rt), err::E_DENIED);
        assert_eq!(id_call(&mut rt, 16, 1024), err::E_DENIED);
    }
    assert!(rt.take_id_requests().is_empty());
    assert!(!rt.id_signed(1, Ok(b"VYA1")).unwrap());
    let told: Vec<[i32; 5]> = id_log(&mut rt, &mut seen)
        .into_iter()
        .filter(|e| e[0] == event::ID_SIGNED || e[0] == event::CAPABILITY)
        .collect();
    assert_eq!(told, [] as [[i32; 5]; 0]);
    // Asked while the user may be asked, and the user says no: the
    // request is answered once, and nothing is asked after it.
    let mut rt = id_runtime(IdGrant::Ask);
    let mut seen = 0;
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(id_ask(&mut rt), 1);
    rt.set_id_grant(IdGrant::Off);
    assert_eq!(
        id_ask(&mut rt),
        err::E_DENIED,
        "denied comes before one waits"
    );
    assert!(rt.id_signed(1, Err(err::E_DENIED)).is_ok());
    assert!(!rt.id_signed(1, Err(err::E_DENIED)).unwrap(), "once");
    let answers: Vec<[i32; 5]> = id_log(&mut rt, &mut seen)
        .into_iter()
        .filter(|e| e[0] == event::ID_SIGNED)
        .collect();
    assert_eq!(answers, [[event::ID_SIGNED, 1, err::E_DENIED, 0, 0]]);
    assert_eq!(rt.take_id_requests().len(), 1, "the one that was asked");
}

// ---- ABI 1.5: light, glass and the layer in linear light (appendix H) ----

fn look_bytes(exposure: f32, bloom: f32, bloom_from: f32, haze: f32) -> Vec<u8> {
    [exposure, bloom, bloom_from, haze]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

fn light_bytes(color: [f32; 3], reach: f32) -> Vec<u8> {
    [0.0f32, 1.0, 2.0, color[0], color[1], color[2], reach]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

fn glass_bytes(image: i32, opacity: f32, flags: i32) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [
        1.0f32, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&image.to_le_bytes());
    for v in [3.0f32, 1.5, 0.5, 0.2, opacity] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&flags.to_le_bytes());
    b
}

/// A module of ABI 1.5 that calls one import an event and returns what it
/// returned: kind 0 `m3_model` (a triangle at 0), 2 `dl_begin`, 3
/// `dl_scene` (at 1024), 4 `dl_mesh` (model `a`, the mesh at 2048), 5
/// `dl_end`, 6 `dl_rect`, 7 stores byte `b` at `a`, 8 `dl_look(a)`, 9
/// `dl_light(a)`, 10 `dl_glass(a, b)`. Its memory holds a look at 3072, a
/// light at 3328, a glass without an image at 3584 and one with image 1 at
/// 3840. Its frame with `dt` 5 lays a scene, the look, the light and the
/// glass of model 1.
fn h_module() -> Vec<u8> {
    let one = model_bytes(1);
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_mesh" (func $dl_mesh (param i32 i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_light" (func $dl_light (param i32) (result i32)))
            (import "vy" "dl_glass" (func $dl_glass (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "{one}")
            (data (i32.const 1024) "{scene}")
            (data (i32.const 2048) "{mesh}")
            (data (i32.const 3072) "{look}")
            (data (i32.const 3328) "{light}")
            (data (i32.const 3584) "{glass}")
            (data (i32.const 3840) "{glass1}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32)
                (if (i32.eq (local.get $dt) (i32.const 5)) (then
                    (drop (call $dl_begin))
                    (drop (call $dl_scene (i32.const 1024)))
                    (drop (call $dl_look (i32.const 3072)))
                    (drop (call $dl_light (i32.const 3328)))
                    (drop (call $dl_glass (i32.const 1) (i32.const 3584)))
                    (drop (call $dl_end))))
                (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 0)) (then (return (call $m3_model (i32.const 0) (i32.const {one_len})))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (i32.const 1024)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_mesh (local.get 1) (i32.const 2048)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return (call $dl_look (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 9)) (then (return (call $dl_light (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 10)) (then (return (call $dl_glass (local.get 1) (local.get 2)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        one = wat_data(&one),
        scene = wat_data(&scene_bytes()),
        mesh = wat_data(&mesh_bytes(0, 7)),
        look = wat_data(&look_bytes(1.0, 0.3, 1.0, 0.5)),
        light = wat_data(&light_bytes([8.0, 4.0, 1.5], 6.0)),
        glass = wat_data(&glass_bytes(0, 0.6, 3)),
        glass1 = wat_data(&glass_bytes(1, 0.6, 3)),
        one_len = one.len(),
    ))
}

/// Writes `bytes` at `at` in an `h_module` instance, a byte an event.
fn h_store(rt: &mut Runtime, at: i32, bytes: &[u8]) {
    for (i, b) in bytes.iter().enumerate() {
        m3_call(rt, 7, at + i as i32, i32::from(*b));
    }
}

fn h_runtime(resources: Vec<vy_render::Resource>) -> Runtime {
    let bytes = h_module();
    let opts = Options {
        resources,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    assert_eq!(m3_call(&mut rt, 0, 0, 0), 1);
    rt
}

/// SPEC-H.2.2: `dl_look` tries the list's state (SPEC-H.2.1), then its
/// room, then the bytes and that `2^-20 ≤ exposure ≤ 64`, `0 ≤ bloom ≤ 1`,
/// `0 ≤ bloom_from ≤ 64` and `0 ≤ haze ≤ 4`; a refused call lays nothing.
#[test]
fn spec_h_2_2_dl_look_refuses_what_is_out_of_range() {
    let mut rt = h_runtime(Vec::new());
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::E_DL_STATE, "no SCENE");
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 8, 65_530, 0), err::E_ARG, "outside memory");
    for (i, bad) in [
        look_bytes(0.0, 0.3, 1.0, 0.5),
        look_bytes(64.5, 0.3, 1.0, 0.5),
        look_bytes(f32::NAN, 0.3, 1.0, 0.5),
        look_bytes(1.0, 1.5, 1.0, 0.5),
        look_bytes(1.0, 0.3, -1.0, 0.5),
        look_bytes(1.0, 0.3, 65.0, 0.5),
        look_bytes(1.0, 0.3, 1.0, 4.5),
    ]
    .iter()
    .enumerate()
    {
        h_store(&mut rt, 4000, bad);
        assert_eq!(m3_call(&mut rt, 8, 4000, 0), err::E_ARG, "look {i}");
    }
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 8, 3072, 0),
        err::E_DL_STATE,
        "a second LOOK"
    );
    assert_eq!(m3_call(&mut rt, 5, 0, 0), err::OK);
}

/// SPEC-H.2.3: `dl_light` tries the list's state (SPEC-H.2.1), its room
/// and its sixteen lights, then the bytes and the values: finite, at
/// most 2^20, a colour in 0–64 and a reach of at least 2^-20.
#[test]
fn spec_h_2_3_dl_light_refuses_what_is_out_of_range() {
    let mut rt = h_runtime(Vec::new());
    assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::E_DL_STATE, "no SCENE");
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 9, 65_530, 0), err::E_ARG, "outside memory");
    for (i, bad) in [
        light_bytes([64.5, 1.0, 1.0], 6.0),
        light_bytes([-1.0, 1.0, 1.0], 6.0),
        light_bytes([1.0, f32::NAN, 1.0], 6.0),
        light_bytes([1.0, 1.0, 1.0], 0.0),
        light_bytes([1.0, 1.0, 1.0], 2_000_000.0),
    ]
    .iter()
    .enumerate()
    {
        h_store(&mut rt, 4000, bad);
        assert_eq!(m3_call(&mut rt, 9, 4000, 0), err::E_ARG, "light {i}");
    }
    for _ in 0..vy_abi::m3::MAX_LIGHTS {
        assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::OK);
    }
    assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::E_DL_FULL, "a 17th");
    // State before room: after a 2D op the 17th is E_DL_STATE.
    assert_eq!(m3_call(&mut rt, 10, 1, 3584), err::OK);
    assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::E_DL_STATE, "after GLASS");
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::E_DL_STATE, "LOOK after");
    assert_eq!(m3_call(&mut rt, 4, 1, 0), err::E_DL_STATE, "MESH after");
}

/// SPEC-H.2.4: `dl_glass` tries as `dl_mesh` does: the list's state, its
/// room, the bytes and the model, the image, then the values (a tint in
/// 0–64, gloss and opacity in 0–1, only bits 0 to 2 in the flags); and
/// SPEC-H.2.1: a `GLASS` counts as a `MESH`, and none comes before a `MESH`.
#[test]
fn spec_h_2_4_dl_glass_refuses_a_bad_model_image_or_value() {
    let tile = png(4, 4, [255, 255, 255, 128]);
    let wide = png(4, 2, [255, 255, 255, 255]);
    let mut rt = h_runtime(vec![
        vy_render::Resource::new(tile),
        vy_render::Resource::new(wide),
    ]);
    assert_eq!(m3_call(&mut rt, 10, 1, 3584), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 10, 1, 3584), err::E_DL_STATE, "no SCENE");
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 10, 1, 65_500),
        err::E_ARG,
        "outside memory"
    );
    assert_eq!(m3_call(&mut rt, 10, 9, 3584), err::E_ARG, "no such model");
    let mut b = glass_bytes(99, 0.6, 3);
    h_store(&mut rt, 4000, &b);
    assert_eq!(m3_call(&mut rt, 10, 1, 4000), err::E_RESOURCE, "image 99");
    b = glass_bytes(2, 0.6, 3);
    h_store(&mut rt, 4000, &b);
    assert_eq!(m3_call(&mut rt, 10, 1, 4000), err::E_ARG, "4 x 2");
    for (i, bad) in [
        glass_bytes(0, 1.5, 3),
        glass_bytes(0, -0.1, 3),
        glass_bytes(0, 0.5, 8),
        glass_bytes(0, 0.5, -1),
    ]
    .iter()
    .enumerate()
    {
        h_store(&mut rt, 4000, bad);
        assert_eq!(m3_call(&mut rt, 10, 1, 4000), err::E_ARG, "glass {i}");
    }
    // A tint over 64.
    let mut b = glass_bytes(0, 0.5, 3);
    b[52..56].copy_from_slice(&64.5f32.to_le_bytes());
    h_store(&mut rt, 4000, &b);
    assert_eq!(m3_call(&mut rt, 10, 1, 4000), err::E_ARG, "tint 64.5");
    assert_eq!(
        m3_call(&mut rt, 10, 1, 3840),
        err::OK,
        "a 4 x 4 image with alpha"
    );
    assert_eq!(m3_call(&mut rt, 10, 1, 3584), err::OK);
    assert_eq!(
        m3_call(&mut rt, 4, 1, 0),
        err::E_DL_STATE,
        "a MESH after GLASS"
    );
    assert_eq!(m3_call(&mut rt, 6, 0, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 10, 1, 3584),
        err::E_DL_STATE,
        "after a RECT"
    );
    assert_eq!(m3_call(&mut rt, 5, 0, 0), err::OK);
}

/// SPEC-9.3.4: `dl_look`, `dl_light` and `dl_glass` are charged their
/// opcode's bytes at the draw rate, and a `dl_glass` that lays its
/// `GLASS` its model's triangles more, as `dl_mesh`; one that is refused
/// lays nothing and is charged no triangle, only the bytes it read
/// (SPEC-9.3.8).
#[test]
fn spec_9_3_4_what_light_and_glass_are_charged() {
    let mut rt = h_runtime(Vec::new());
    rt.frame_with_dt(5).unwrap();
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    let bytes =
        vy_dl::SCENE_BYTES + vy_dl::LOOK_BYTES + vy_dl::LIGHT_BYTES + vy_dl::GLASS_BYTES + 1;
    assert_eq!(
        rt.last_frame().host_fuel,
        bytes as u64 * FUEL_PER_DRAW_BYTE + FUEL_PER_TRIANGLE
    );
    let ops = vy_dl::decode(rt.frame_with_dt(5).unwrap()).unwrap();
    assert!(
        matches!(
            ops[..],
            [
                vy_dl::Op::Scene(_),
                vy_dl::Op::Look(_),
                vy_dl::Op::Light(_),
                vy_dl::Op::Glass(_)
            ]
        ),
        "{ops:?}"
    );
    // The glass's flags at 3584 + 72 made unknown: refused, no triangle.
    m3_call(&mut rt, 7, 3584 + 72, 8);
    rt.frame_with_dt(5).unwrap();
    let bytes = vy_dl::SCENE_BYTES + vy_dl::LOOK_BYTES + vy_dl::LIGHT_BYTES + 1;
    let read = u64::from(vy_abi::m3::GLASS_ARG_BYTES) * FUEL_PER_READ_BYTE;
    assert_eq!(
        rt.last_frame().host_fuel,
        bytes as u64 * FUEL_PER_DRAW_BYTE + read
    );
}

/// Granskning 0078: SPEC-4.3.4 for ABI 1.5. A module that imports
/// `dl_look`, `dl_light` and `dl_glass` and whose manifest declares 1.4 is
/// refused before it loads, one problem for each import; with 1.5 it loads.
#[test]
fn review_0078_a_1_4_page_may_not_import_light_or_glass() {
    let bytes = h_module();
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 5);
    let load = |abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(5).is_ok());
    match load(4) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            [
                "import vy::dl_look is ABI 1.5 but the manifest declares 1.4 (SPEC-4.3.4)",
                "import vy::dl_light is ABI 1.5 but the manifest declares 1.4 (SPEC-4.3.4)",
                "import vy::dl_glass is ABI 1.5 but the manifest declares 1.4 (SPEC-4.3.4)",
            ]
        ),
        other => panic!("a 1.4 module importing dl_look, dl_light and dl_glass: {other:?}"),
    }
}

// ---- ABI 1.6: shadow in corners, soft shadows, sharp images, shafts,
// the picture's colour and relief (appendix I) ----

fn shade_bytes(ao_radius: f32, ao_strength: f32, soft: i32, sharp: i32, shafts: f32) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&ao_radius.to_le_bytes());
    b.extend_from_slice(&ao_strength.to_le_bytes());
    b.extend_from_slice(&soft.to_le_bytes());
    b.extend_from_slice(&sharp.to_le_bytes());
    b.extend_from_slice(&shafts.to_le_bytes());
    b
}

fn grade_bytes(saturation: f32, contrast: f32, warmth: f32, vignette: f32) -> Vec<u8> {
    [saturation, contrast, warmth, vignette, 0.5]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

fn relief_bytes(image: i32, depth: f32) -> Vec<u8> {
    let mut b = image.to_le_bytes().to_vec();
    b.extend_from_slice(&depth.to_le_bytes());
    b
}

/// A module of ABI 1.6: `h_module`'s calls, and kind 40 `dl_shade(a)`, 41
/// `dl_grade(a)`, 42 `dl_relief(a)` (11 and 12 are the lock's events). Its memory holds a shade at 4352, a
/// grade at 4608 and a relief of image 1 at 4864, besides `h_module`'s.
/// Its frame with `dt` 6 lays a scene, the look, the shade, the grade and
/// the relief.
fn i_module() -> Vec<u8> {
    let one = model_bytes(1);
    wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "m3_model" (func $m3_model (param i32 i32) (result i32)))
            (import "vy" "dl_scene" (func $dl_scene (param i32) (result i32)))
            (import "vy" "dl_mesh" (func $dl_mesh (param i32 i32) (result i32)))
            (import "vy" "dl_look" (func $dl_look (param i32) (result i32)))
            (import "vy" "dl_light" (func $dl_light (param i32) (result i32)))
            (import "vy" "dl_glass" (func $dl_glass (param i32 i32) (result i32)))
            (import "vy" "dl_shade" (func $dl_shade (param i32) (result i32)))
            (import "vy" "dl_grade" (func $dl_grade (param i32) (result i32)))
            (import "vy" "dl_relief" (func $dl_relief (param i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "{one}")
            (data (i32.const 1024) "{scene}")
            (data (i32.const 2048) "{mesh}")
            (data (i32.const 3072) "{look}")
            (data (i32.const 3328) "{light}")
            (data (i32.const 3584) "{glass}")
            (data (i32.const 4352) "{shade}")
            (data (i32.const 4608) "{grade}")
            (data (i32.const 4864) "{relief}")
            {INIT_OK}
            (func (export "vy_frame") (param $dt i32) (result i32)
                (if (i32.eq (local.get $dt) (i32.const 6)) (then
                    (drop (call $dl_begin))
                    (drop (call $dl_scene (i32.const 1024)))
                    (drop (call $dl_look (i32.const 3072)))
                    (drop (call $dl_shade (i32.const 4352)))
                    (drop (call $dl_grade (i32.const 4608)))
                    (drop (call $dl_relief (i32.const 4864)))
                    (drop (call $dl_end))))
                (i32.const 0))
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 0)) (then (return (call $m3_model (i32.const 0) (i32.const {one_len})))))
                (if (i32.eq (local.get 0) (i32.const 2)) (then (return (call $dl_begin))))
                (if (i32.eq (local.get 0) (i32.const 3)) (then (return (call $dl_scene (i32.const 1024)))))
                (if (i32.eq (local.get 0) (i32.const 4)) (then (return (call $dl_mesh (local.get 1) (i32.const 2048)))))
                (if (i32.eq (local.get 0) (i32.const 5)) (then (return (call $dl_end))))
                (if (i32.eq (local.get 0) (i32.const 6)) (then (return
                    (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))))
                (if (i32.eq (local.get 0) (i32.const 8)) (then (return (call $dl_look (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 9)) (then (return (call $dl_light (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 10)) (then (return (call $dl_glass (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 40)) (then (return (call $dl_shade (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 41)) (then (return (call $dl_grade (local.get 1)))))
                (if (i32.eq (local.get 0) (i32.const 42)) (then (return (call $dl_relief (local.get 1)))))
                (i32.store8 (local.get 1) (local.get 2))
                (i32.const 0))
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
        one = wat_data(&one),
        scene = wat_data(&scene_bytes()),
        mesh = wat_data(&mesh_bytes(0, 7)),
        look = wat_data(&look_bytes(1.0, 0.3, 1.0, 0.5)),
        light = wat_data(&light_bytes([8.0, 4.0, 1.5], 6.0)),
        glass = wat_data(&glass_bytes(0, 0.6, 3)),
        shade = wat_data(&shade_bytes(0.75, 0.6, 2, 8, 0.5)),
        grade = wat_data(&grade_bytes(1.1, 1.05, 0.2, 0.25)),
        relief = wat_data(&relief_bytes(1, 0.02)),
        one_len = one.len(),
    ))
}

fn i_runtime(resources: Vec<vy_render::Resource>) -> Runtime {
    let bytes = i_module();
    let opts = Options {
        resources,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), opts).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    assert_eq!(m3_call(&mut rt, 0, 0, 0), 1);
    rt
}

/// SPEC-I.2.2: `dl_shade` tries the list's state (SPEC-I.2.1: a LOOK, and
/// last the LOOK or a LIGHT), then its room, then the bytes and that
/// `2^-20 ≤ ao_radius ≤ 16`, `0 ≤ ao_strength ≤ 1`, `0 ≤ soft ≤ 4`,
/// `1 ≤ sharp ≤ 16` and `0 ≤ shafts ≤ 4`; a refused call lays nothing.
#[test]
fn spec_i_2_2_dl_shade_refuses_what_is_out_of_range() {
    let mut rt = i_runtime(Vec::new());
    assert_eq!(m3_call(&mut rt, 40, 4352, 0), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 40, 4352, 0), err::E_DL_STATE, "no LOOK");
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 40, 65_530, 0),
        err::E_ARG,
        "outside memory"
    );
    for (i, bad) in [
        shade_bytes(0.0, 0.6, 2, 8, 0.5),
        shade_bytes(16.5, 0.6, 2, 8, 0.5),
        shade_bytes(f32::NAN, 0.6, 2, 8, 0.5),
        shade_bytes(0.75, 1.5, 2, 8, 0.5),
        shade_bytes(0.75, 0.6, -1, 8, 0.5),
        shade_bytes(0.75, 0.6, 5, 8, 0.5),
        shade_bytes(0.75, 0.6, 2, 0, 0.5),
        shade_bytes(0.75, 0.6, 2, 17, 0.5),
        shade_bytes(0.75, 0.6, 2, 8, 4.5),
        shade_bytes(0.75, 0.6, 256 + 2, 8, 0.5),
    ]
    .iter()
    .enumerate()
    {
        h_store(&mut rt, 5120, bad);
        assert_eq!(m3_call(&mut rt, 40, 5120, 0), err::E_ARG, "shade {i}");
    }
    assert_eq!(m3_call(&mut rt, 40, 4352, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 40, 4352, 0),
        err::E_DL_STATE,
        "a second SHADE"
    );
    assert_eq!(m3_call(&mut rt, 9, 3328, 0), err::E_DL_STATE, "LIGHT after");
    assert_eq!(m3_call(&mut rt, 5, 0, 0), err::OK);
}

/// SPEC-I.2.3: `dl_grade` tries the list's state, its room, then the
/// bytes and that `0 ≤ saturation ≤ 2`, `0.5 ≤ contrast ≤ 2`,
/// `−1 ≤ warmth ≤ 1`, `0 ≤ vignette ≤ 1` and `0 ≤ sharpen ≤ 1`.
#[test]
fn spec_i_2_3_dl_grade_refuses_what_is_out_of_range() {
    let mut rt = i_runtime(Vec::new());
    assert_eq!(m3_call(&mut rt, 41, 4608, 0), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 41, 4608, 0), err::E_DL_STATE, "no LOOK");
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 41, 65_530, 0),
        err::E_ARG,
        "outside memory"
    );
    for (i, bad) in [
        grade_bytes(-0.1, 1.0, 0.0, 0.0),
        grade_bytes(2.1, 1.0, 0.0, 0.0),
        grade_bytes(1.0, 0.4, 0.0, 0.0),
        grade_bytes(1.0, 2.5, 0.0, 0.0),
        grade_bytes(1.0, 1.0, -1.5, 0.0),
        grade_bytes(1.0, 1.0, 0.0, 1.5),
        grade_bytes(1.0, f32::NAN, 0.0, 0.0),
        {
            let mut b = grade_bytes(1.0, 1.0, 0.0, 0.0);
            b[16..20].copy_from_slice(&1.5f32.to_le_bytes());
            b
        },
    ]
    .iter()
    .enumerate()
    {
        h_store(&mut rt, 5120, bad);
        assert_eq!(m3_call(&mut rt, 41, 5120, 0), err::E_ARG, "grade {i}");
    }
    assert_eq!(m3_call(&mut rt, 41, 4608, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 40, 4352, 0),
        err::E_DL_STATE,
        "SHADE after"
    );
    assert_eq!(
        m3_call(&mut rt, 41, 4608, 0),
        err::E_DL_STATE,
        "a second GRADE"
    );
}

/// SPEC-I.2.4: `dl_relief` tries the list's state, its room and its 64
/// reliefs, then the bytes and image 0, the image as `dl_glass` does,
/// then its side, a second relief for it, and the depth.
#[test]
fn spec_i_2_4_dl_relief_refuses_a_bad_image_or_depth() {
    let tile = png(4, 4, [255, 255, 255, 128]);
    let wide = png(4, 2, [255, 255, 255, 255]);
    let mut rt = i_runtime(vec![
        vy_render::Resource::new(tile),
        vy_render::Resource::new(wide),
    ]);
    assert_eq!(m3_call(&mut rt, 42, 4864, 0), err::E_DL_STATE, "no list");
    assert_eq!(m3_call(&mut rt, 2, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 3, 0, 0), err::OK);
    assert_eq!(m3_call(&mut rt, 42, 4864, 0), err::E_DL_STATE, "no LOOK");
    assert_eq!(m3_call(&mut rt, 8, 3072, 0), err::OK);
    assert_eq!(
        m3_call(&mut rt, 42, 65_530, 0),
        err::E_ARG,
        "outside memory"
    );
    for (i, (bad, want)) in [
        (relief_bytes(0, 0.02), err::E_ARG),
        (relief_bytes(99, 0.02), err::E_RESOURCE),
        (relief_bytes(-1, 0.02), err::E_RESOURCE),
        (relief_bytes(70_000, 0.02), err::E_RESOURCE),
        (relief_bytes(2, 0.02), err::E_ARG),
        (relief_bytes(1, 0.0), err::E_ARG),
        (relief_bytes(1, 1.5), err::E_ARG),
        (relief_bytes(1, f32::NAN), err::E_ARG),
    ]
    .iter()
    .enumerate()
    {
        h_store(&mut rt, 5120, bad);
        assert_eq!(m3_call(&mut rt, 42, 5120, 0), *want, "relief {i}");
    }
    assert_eq!(m3_call(&mut rt, 42, 4864, 0), err::OK, "image 1, 4 x 4");
    assert_eq!(
        m3_call(&mut rt, 42, 4864, 0),
        err::E_ARG,
        "a second for image 1"
    );
    assert_eq!(
        m3_call(&mut rt, 41, 4608, 0),
        err::E_DL_STATE,
        "GRADE after"
    );
    assert_eq!(m3_call(&mut rt, 10, 1, 3584), err::OK, "GLASS after");
    assert_eq!(
        m3_call(&mut rt, 42, 4864, 0),
        err::E_DL_STATE,
        "after GLASS"
    );
}

/// SPEC-9.3.4: `dl_shade`, `dl_grade` and `dl_relief` are charged per
/// byte of their opcode, as every `dl_*`; a refused call lays nothing and
/// is charged as a call.
#[test]
fn spec_9_3_4_what_shade_grade_and_relief_are_charged() {
    let tile = png(4, 4, [255, 255, 255, 128]);
    let mut rt = i_runtime(vec![vy_render::Resource::new(tile)]);
    rt.frame_with_dt(6).unwrap();
    assert!(host_logs(&rt).is_empty(), "{:?}", host_logs(&rt));
    let bytes = vy_dl::SCENE_BYTES
        + vy_dl::LOOK_BYTES
        + vy_dl::SHADE_BYTES
        + vy_dl::GRADE_BYTES
        + vy_dl::RELIEF_BYTES
        + 1;
    assert_eq!(rt.last_frame().host_fuel, bytes as u64 * FUEL_PER_DRAW_BYTE);
    let ops = vy_dl::decode(rt.frame_with_dt(6).unwrap()).unwrap();
    assert!(
        matches!(
            ops[..],
            [
                vy_dl::Op::Scene(_),
                vy_dl::Op::Look(_),
                vy_dl::Op::Shade(_),
                vy_dl::Op::Grade(_),
                vy_dl::Op::Relief(vy_dl::Relief { image: 1, .. })
            ]
        ),
        "{ops:?}"
    );
    // The grade's contrast made 0: refused, nothing laid, and the bytes
    // it read paid for (SPEC-9.3.8).
    h_store(&mut rt, 4608 + 4, &0.0f32.to_le_bytes());
    rt.frame_with_dt(6).unwrap();
    let bytes =
        vy_dl::SCENE_BYTES + vy_dl::LOOK_BYTES + vy_dl::SHADE_BYTES + vy_dl::RELIEF_BYTES + 1;
    let read = u64::from(vy_abi::m3::GRADE_ARG_BYTES) * FUEL_PER_READ_BYTE;
    assert_eq!(
        rt.last_frame().host_fuel,
        bytes as u64 * FUEL_PER_DRAW_BYTE + read
    );
}

/// SPEC-I.1.1 with SPEC-4.3.4: a module that imports `dl_shade`,
/// `dl_grade` and `dl_relief` and whose manifest declares 1.5 is refused
/// before it loads, one problem for each import; with 1.6 it loads.
#[test]
fn spec_i_1_1_a_1_5_page_may_not_import_shade_grade_or_relief() {
    let bytes = i_module();
    assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 6);
    let load = |abi_minor: u32| {
        let options = Options {
            abi_minor,
            ..Options::default()
        };
        Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
    };
    assert!(load(6).is_ok());
    match load(5) {
        Err(Error::Abi(report)) => assert_eq!(
            report.problems,
            [
                "import vy::dl_shade is ABI 1.6 but the manifest declares 1.5 (SPEC-4.3.4)",
                "import vy::dl_grade is ABI 1.6 but the manifest declares 1.5 (SPEC-4.3.4)",
                "import vy::dl_relief is ABI 1.6 but the manifest declares 1.5 (SPEC-4.3.4)",
            ]
        ),
        other => panic!("a 1.5 module importing dl_shade, dl_grade and dl_relief: {other:?}"),
    }
}

/// SPEC-11.3.10, SPEC-5.3.3: after the forced `vy_suspend` the client may
/// let the module run again (`Runtime::wake`): frames go on, a frame only
/// if one was asked for, the streak starts afresh (one breach after
/// waking is a warning again, two in a row a suspend again), and the
/// host's log says so. A module that is not suspended is not touched.
#[test]
fn spec_11_3_10_a_suspended_module_runs_again_after_waking() {
    let slow = 3_000_000;
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.wake();
    assert!(!rt.is_suspended());
    rt.frame_with_dt(slow).unwrap();
    rt.frame_with_dt(slow).unwrap();
    assert!(rt.is_suspended());
    assert!(matches!(rt.frame_with_dt(0), Err(Error::Suspended)));
    rt.wake();
    assert!(!rt.is_suspended());
    // A frame only if it asked for one (SPEC-6.2.1); this one did not.
    assert!(!rt.wants_frame());
    assert!(host_logs(&rt)
        .iter()
        .any(|l| l.contains("frames again after a rest")));
    rt.frame_with_dt(0).unwrap();
    rt.frame_with_dt(slow).unwrap();
    assert!(!rt.is_suspended(), "one breach after waking: a warning");
    rt.frame_with_dt(slow).unwrap();
    assert!(rt.is_suspended(), "two in a row: suspended again");
    assert_eq!(
        module_logs(&rt),
        ["budget", "budget", "final", "suspend", "budget", "budget", "final", "suspend"]
    );
}

/// SPEC-11.3.10: a frame cut short at the hard limit stops nothing. It
/// counts as a breach, the request it was called for still stands, and
/// after the rest the module runs on with the memory the call left.
#[test]
fn spec_11_3_10_a_frame_cut_short_at_the_hard_limit_is_called_again() {
    let mut rt = load(&budget_module());
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.wants_frame());
    assert!(matches!(
        rt.frame_with_dt(-1),
        Err(Error::OverBudget { .. })
    ));
    assert!(
        rt.wants_frame(),
        "the frame it was called for is still owed"
    );
    assert!(!rt.is_suspended(), "one breach: a warning");
    assert!(matches!(
        rt.frame_with_dt(-1),
        Err(Error::OverBudget { .. })
    ));
    assert!(rt.is_suspended(), "two in a row");
    rt.wake();
    assert!(rt.wants_frame());
    rt.frame_with_dt(0).unwrap();
    assert!(!rt.is_suspended());
}

/// A page for Brev (SPEC appendix J): events 300, 301 and 302 call
/// `msg_device`, `msg_seal` and `msg_open` with `(a, b)` and return what
/// they returned; event 201 sets what `vy_alloc` returns from then on;
/// every other event is logged from 4096 as kind, a, b, c, d, the count
/// at 4092. At 16: `msg_device`'s request (action 1 and a 24-byte
/// challenge); at 64: a `msg_seal` request to a session with a 5-byte text
/// of the art text;
/// at 128: an envelope's 40 bytes (what the runtime passes on as it is).
fn msg_runtime(messaging: IdGrant) -> Runtime {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "msg_device" (func $device (param i32 i32) (result i32)))
            (import "vy" "msg_seal" (func $seal (param i32 i32) (result i32)))
            (import "vy" "msg_open" (func $open (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "\01challenge-from-the-relay")
            (data (i32.const 64) "\02sixteen-byte-id!\00\05\00\00\00hello")
            (data (i32.const 128) "an-envelope-that-the-runtime-never-reads")
            (global $room (mut i32) (i32.const 32768))
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (local $at i32)
                (if (i32.eq (local.get 0) (i32.const 300)) (then
                    (return (call $device (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 301)) (then
                    (return (call $seal (local.get 1) (local.get 2)))))
                (if (i32.eq (local.get 0) (i32.const 302)) (then
                    (return (call $open (local.get 1) (local.get 2)))))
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
            (func (export "vy_alloc") (param i32) (result i32) global.get $room))"#
    ));
    let options = Options {
        messaging,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(640, 480, 1.0).unwrap();
    rt
}

fn msg_call(rt: &mut Runtime, import: i32, ptr: i32, len: i32) -> i32 {
    rt.event(300 + import, ptr, len, 0, 0).unwrap();
    rt.last_event_result()
}

const MSG_DEVICE: i32 = 0;
const MSG_SEAL: i32 = 1;
const MSG_OPEN: i32 = 2;
/// The lengths of the three requests in the page's memory.
const DEVICE_LEN: i32 = 25;
const SEAL_LEN: i32 = 27;
const OPEN_LEN: i32 = 40;

/// SPEC-J.2.2: `msg_device` is new in 1.7, so a module that imports it
/// needs a manifest that declares 1.7 (SPEC-4.3.4); so do `msg_seal` and
/// `msg_open` (SPEC-J.2.3, SPEC-J.2.4).
#[test]
fn spec_j_2_2_msg_imports_need_a_1_7_manifest() {
    for name in ["msg_device", "msg_seal", "msg_open"] {
        let bytes = wasm(&format!(
            r#"(module
                (import "vy" "{name}" (func $f (param i32 i32) (result i32)))
                (memory (export "memory") 1)
                {INIT_OK}
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                    (call $f (local.get 1) (local.get 2)))
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        ));
        assert_eq!(check_abi_bytes(&bytes).unwrap().abi_minor_needed(), 7);
        let load = |abi_minor: u32| {
            let options = Options {
                abi_minor,
                ..Options::default()
            };
            Runtime::load(&bytes, &sha256(&bytes), options).map(|_| ())
        };
        assert!(load(7).is_ok());
        match load(6) {
            Err(Error::Abi(report)) => assert_eq!(
                report.problems,
                [format!(
                    "import vy::{name} is ABI 1.7 but the manifest declares 1.6 (SPEC-4.3.4)"
                )]
            ),
            other => panic!("a 1.6 module importing {name}: {other:?}"),
        }
    }
}

/// SPEC-J.2.2: `msg_device` tries in the order the sentence gives:
/// `E_DENIED` without `messaging` in the manifest or after a no, `E_ARG`
/// for fewer than two bytes, more than 1 025, an action other than 1 or 2
/// or bytes outside memory, `E_GESTURE` when the user would have to be
/// asked and the page has no unused press within a second; else the
/// request's id. A press is good for one question. Once granted, no press
/// is needed.
#[test]
fn spec_j_2_2_msg_device_is_tried_in_order() {
    let mut rt = msg_runtime(IdGrant::Off);
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN), err::E_DENIED);
    assert_eq!(
        msg_call(&mut rt, MSG_DEVICE, 16, 0),
        err::E_DENIED,
        "before E_ARG"
    );
    assert!(host_logs(&rt).contains(&"msg_device: E_DENIED".to_string()));

    let mut rt = msg_runtime(IdGrant::Ask);
    assert_eq!(
        msg_call(&mut rt, MSG_DEVICE, 16, 1),
        err::E_ARG,
        "no challenge"
    );
    assert_eq!(msg_call(&mut rt, MSG_DEVICE, 16, 1026), err::E_ARG);
    assert_eq!(
        msg_call(&mut rt, MSG_DEVICE, 17, 24),
        err::E_ARG,
        "action 'c'"
    );
    assert_eq!(msg_call(&mut rt, MSG_DEVICE, 65_536 - 8, 9), err::E_ARG);
    assert_eq!(
        msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN),
        err::E_GESTURE
    );
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN), 1);
    assert_eq!(
        msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN),
        err::E_GESTURE,
        "the press was used"
    );
    let asked = rt.take_msg_requests();
    assert_eq!(asked.len(), 1);
    assert_eq!(
        (asked[0].id, asked[0].kind, asked[0].pressed),
        (1, MsgKind::Device, true)
    );
    assert_eq!(&asked[0].bytes[..], b"\x01challenge-from-the-relay");
    // Seal and open are not the question's: denied until granted.
    assert_eq!(msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN), err::E_DENIED);
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), err::E_DENIED);

    let mut rt = msg_runtime(IdGrant::On);
    assert_eq!(
        msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN),
        1,
        "no press needed"
    );
}

/// SPEC-J.2.3: `msg_seal` is `E_DENIED` without `messaging` granted, and
/// `E_ARG` for more than 40 960 bytes, bytes outside memory, or bytes not
/// of the form (a recipient, the letter's art, 0 or 1, and a text whose
/// length is what it says, at most 32 768 bytes); else an id, with
/// whether a press came within the second, for a client that has to ask
/// about a new account.
#[test]
fn spec_j_2_3_msg_seal_needs_messaging_and_its_form() {
    let mut rt = msg_runtime(IdGrant::Ask);
    assert_eq!(msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN), err::E_DENIED);
    let mut rt = msg_runtime(IdGrant::On);
    assert_eq!(
        msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN - 1),
        err::E_ARG,
        "text cut"
    );
    assert_eq!(
        msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN + 1),
        err::E_ARG,
        "a byte more"
    );
    assert_eq!(
        msg_call(&mut rt, MSG_SEAL, 65, SEAL_LEN),
        err::E_ARG,
        "no recipient"
    );
    assert_eq!(msg_call(&mut rt, MSG_SEAL, 64, 40_961), err::E_ARG);
    assert_eq!(msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN), 1);
    rt.event(event::KEY_DOWN, 0x28, 0, 0, 0).unwrap();
    assert_eq!(msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN), 2);
    let asked = rt.take_msg_requests();
    assert_eq!(
        asked
            .iter()
            .map(|r| (r.id, r.kind, r.pressed))
            .collect::<Vec<_>>(),
        [(1, MsgKind::Seal, false), (2, MsgKind::Seal, true)]
    );
    assert_eq!(
        &asked[0].bytes[..],
        b"\x02sixteen-byte-id!\x00\x05\x00\x00\x00hello"
    );
    // The form, as the runtime reads it.
    let with_art = |n: usize, art: u8, text: usize| {
        let mut b = vec![1u8];
        b.extend_from_slice(&(n as u16).to_le_bytes());
        b.extend(std::iter::repeat_n(7, n));
        b.push(art);
        b.extend_from_slice(&(text as u32).to_le_bytes());
        b.extend(std::iter::repeat_n(b'x', text));
        b
    };
    let bundle = |n: usize, text: usize| with_art(n, 0, text);
    assert!(host::seal_form(&bundle(300, 0)));
    assert!(host::seal_form(&bundle(300, 32_768)));
    assert!(!host::seal_form(&bundle(300, 32_769)));
    assert!(!host::seal_form(&bundle(0, 5)), "a bundle of no bytes");
    assert!(!host::seal_form(&bundle(300, 5)[..309]));
    // The letter's art (beslut 23): text or the page's data, nothing else.
    assert!(host::seal_form(&with_art(300, 1, 5)));
    for art in [2, 0xFF] {
        assert!(!host::seal_form(&with_art(300, art, 5)), "art {art}");
    }
}

/// SPEC-J.2.4: `msg_open` is `E_DENIED` without `messaging` granted and
/// `E_ARG` for no bytes or more than an envelope's 34 322; it never needs
/// a press and passes the envelope on as it is.
#[test]
fn spec_j_2_4_msg_open_needs_messaging_and_never_a_press() {
    let mut rt = msg_runtime(IdGrant::Ask);
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), err::E_DENIED);
    let mut rt = msg_runtime(IdGrant::On);
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, 0), err::E_ARG);
    let over = vy_abi::msg::MAX_ENVELOPE + 1;
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, over), err::E_ARG);
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), 1);
    let asked = rt.take_msg_requests();
    assert_eq!(
        asked,
        [MsgRequest {
            id: 1,
            kind: MsgKind::Open,
            bytes: b"an-envelope-that-the-runtime-never-reads".to_vec(),
            pressed: false,
        }]
    );
}

/// SPEC-J.2.5: each request with an id gets exactly one answer, `MSG_DONE`
/// with the id in `a`: with `b = 0` the bytes are in the module's memory
/// at `c`, `d` bytes, put there through `vy_alloc`; with a code `c` and `d`
/// are 0, and a code that is none is `E_DENIED`; `E_OOM` when `vy_alloc`
/// gave no room. A second answer, and one to an id that never waited, is
/// not delivered.
#[test]
fn spec_j_2_5_each_request_has_one_answer() {
    let mut rt = msg_runtime(IdGrant::On);
    let mut seen = 0;
    for _ in 0..4 {
        assert!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN) > 0);
    }
    id_log(&mut rt, &mut seen);
    rt.msg_done(1, Ok(b"the letter's answer")).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::MSG_DONE, 1, err::OK, 32768, 19]]
    );
    assert_eq!(rt.read_memory(32768, 19), b"the letter's answer");
    assert!(!rt.msg_done(1, Ok(b"again")).unwrap(), "answered once");
    assert!(!rt.msg_done(99, Ok(b"never asked")).unwrap());
    rt.msg_done(2, Err(err::E_NET)).unwrap();
    rt.msg_done(3, Err(0)).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [
            [event::MSG_DONE, 2, err::E_NET, 0, 0],
            [event::MSG_DONE, 3, err::E_DENIED, 0, 0]
        ]
    );
    rt.event(201, 0, 0, 0, 0).unwrap();
    rt.msg_done(4, Ok(b"no room")).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::MSG_DONE, 4, err::E_OOM, 0, 0]]
    );
    assert_eq!(rt.msg_waiting(), 0);
}

/// SPEC-J.2.6: an instance has at most 16 requests waiting and gets 600
/// ids a minute of the host's clock; past either, `E_RATE`, and a refused
/// call takes none. A request waits until its `MSG_DONE` is delivered.
#[test]
fn spec_j_2_6_sixteen_waiting_and_six_hundred_a_minute() {
    let mut rt = msg_runtime(IdGrant::On);
    for id in 1..=16 {
        assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), id);
    }
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), err::E_RATE);
    assert!(host_logs(&rt).contains(&"msg_open: E_RATE".to_string()));
    rt.msg_done(1, Err(err::E_ARG)).unwrap();
    assert_eq!(msg_call(&mut rt, MSG_SEAL, 64, SEAL_LEN), 17);
    for id in 2..=17 {
        rt.msg_done(id, Err(err::E_ARG)).unwrap();
    }
    for id in 18..=600 {
        assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), id);
        rt.msg_done(id, Err(err::E_ARG)).unwrap();
    }
    assert_eq!(rt.take_msg_requests().len(), 600);
    assert_eq!(
        msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN),
        err::E_RATE,
        "the 601st"
    );
    for _ in 0..60_000 / 16 {
        rt.frame_with_dt(0).unwrap();
    }
    assert_eq!(
        msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN),
        601,
        "a minute later"
    );
}

/// SPEC-J.2.1: `messaging` granted or taken back is told to the page as
/// `CAPABILITY` with `a = 8`, `b = 1` or 0; taken back, `msg_seal` and
/// `msg_open` are `E_DENIED`, and a request that waited still gets its one
/// answer.
#[test]
fn spec_j_2_1_messaging_is_capability_eight() {
    let mut rt = msg_runtime(IdGrant::Ask);
    let mut seen = 0;
    id_log(&mut rt, &mut seen);
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    id_log(&mut rt, &mut seen);
    assert_eq!(msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN), 1);
    rt.set_messaging(IdGrant::On).unwrap();
    rt.msg_done(1, Ok(b"publication")).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [
            [event::CAPABILITY, vy_abi::cap::MESSAGING, 1, 0, 0],
            [event::MSG_DONE, 1, err::OK, 32768, 11]
        ]
    );
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), 2);
    rt.set_messaging(IdGrant::Off).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::CAPABILITY, vy_abi::cap::MESSAGING, 0, 0, 0]]
    );
    assert_eq!(msg_call(&mut rt, MSG_OPEN, 128, OPEN_LEN), err::E_DENIED);
    assert_eq!(msg_call(&mut rt, MSG_DEVICE, 16, DEVICE_LEN), err::E_DENIED);
    rt.msg_done(2, Err(err::E_DENIED)).unwrap();
    assert_eq!(
        id_log(&mut rt, &mut seen),
        [[event::MSG_DONE, 2, err::E_DENIED, 0, 0]]
    );
    assert_eq!(rt.msg_grant(), IdGrant::Off);
}

/// SPEC-9.3.6: Brev's imports are charged to the frame per byte they read
/// from the module's memory, at `FUEL_PER_HOST_BYTE` as `id_sign`'s
/// challenge is; a request refused before it reads anything costs
/// nothing, and the sealing and opening, which the wallet does outside
/// the page's time, are not the page's to pay for.
#[test]
fn spec_9_3_6_brev_is_charged_per_byte_it_reads() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "msg_open" (func $open (param i32 i32) (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $open (i32.const 0) (local.get 0)))
                (drop (call $dl_end))
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ));
    let options = Options {
        messaging: IdGrant::On,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(64, 64, 1.0).unwrap();
    let mut charged = |n: i32| {
        rt.frame_with_dt(n).unwrap();
        rt.last_frame().host_fuel
    };
    let refused = charged(0);
    assert_eq!(charged(1_000) - refused, 1_000 * FUEL_PER_HOST_BYTE);
    assert_eq!(charged(30_000) - refused, 30_000 * FUEL_PER_HOST_BYTE);
    assert_eq!(rt.take_msg_requests().len(), 2, "both went to the client");
}

/// Granskning 0120 (docs/reviews/0120-webb-w0.md), fynd 3: the client hands
/// an `f32` argument to the rule as its bits, a signalling NaN's included,
/// and `dl_rect` writes them into the list as they came. The web view's
/// half, through JavaScript, is `tools/webb-prov/test/granskning.mjs`.
#[test]
fn review_0120_nan_argument_bits_reach_the_list() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "dl_begin" (func $begin (result i32)))
            (import "vy" "dl_rect" (func $rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "dl_end" (func $end (result i32)))
            (memory (export "memory") 1)
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $begin))
                (drop (call $rect (f32.const nan:0x200001) (f32.const 1000)
                    (f32.const 1) (f32.const 1) (f32.const 0) (i32.const -1)))
                (drop (call $end))
                i32.const 0)
            {STUBS})"#
    ));
    let mut rt = load(&bytes);
    rt.init(10, 10, 1.0).unwrap();
    rt.frame_with_dt(0).unwrap();
    let (x, y) = (0x7FA0_0001u32.to_le_bytes(), 1000f32.to_le_bytes());
    assert!(
        rt.display_list()
            .windows(8)
            .any(|w| w[..4] == x && w[4..] == y),
        "the rect's x is not the page's signalling NaN"
    );
}

/// Granskning 0120, fynd 4: a `memory.fill` that passes the hard limit stops
/// the page right after it (wasmtime checks the fuel after a bulk
/// instruction), so the import the page calls next never runs.
#[test]
fn review_0120_a_fill_past_the_limit_stops_before_the_next_import() {
    let bytes = wasm(&format!(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1000)
            (data (i32.const 65100000) "after")
            {INIT_OK}
            (func (export "vy_frame") (param i32) (result i32)
                (memory.fill (i32.const 0) (i32.const 0) (i32.const 65000000))
                (drop (call $log (i32.const 1) (i32.const 65100000) (i32.const 5)))
                i32.const 0)
            {STUBS})"#
    ));
    let options = Options {
        memory_max_pages: 1001,
        ..Options::default()
    };
    let mut rt = Runtime::load(&bytes, &sha256(&bytes), options).unwrap();
    rt.init(10, 10, 1.0).unwrap();
    assert!(matches!(rt.frame_with_dt(0), Err(Error::OverBudget { .. })));
    assert!(
        !module_logs(&rt).iter().any(|l| l.contains("after")),
        "log ran after the limit: {:?}",
        module_logs(&rt)
    );
}
