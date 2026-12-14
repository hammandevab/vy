//! Review 0093 (docs/reviews/0093-vila.md): a page that goes over its
//! frame budget twice in a row rests 250 ms and runs again instead of
//! being stopped (SPEC-11.3.10, SPEC-5.3.3). The tab loop is driven over
//! channels as in `tab.rs`'s own tests, and the whole shell headless
//! where it is the main process that decides. Every page here is WAT.

use crate::headless::{headless_shell, settle};
use crate::ipc::{ChannelTransport, LoadRequest, ToShell, ToTab};
use crate::page::Source;
use crate::tab::{TabLoop, REST_MS};
use std::sync::mpsc;
use std::time::Duration;
use vy_runtime::RandomSource;

/// How a test page spends its time.
struct Spend {
    /// Turns of a loop in each `vy_frame`: 3 million is over the 8 ms
    /// budget and under the hard limit.
    frame: i32,
    /// The warning (`KIND_BUDGET` with `c = 0`) spins until the hard limit.
    warning_forever: bool,
    /// `vy_suspend` spins until the hard limit.
    suspend_forever: bool,
}

const OVER: Spend = Spend {
    frame: 3_000_000,
    warning_forever: false,
    suspend_forever: false,
};

/// A page that asks for a frame in `vy_init` and in every frame, spends
/// as `spend` says, and logs "warn" and "final" for the budget's two
/// events, "suspend" in `vy_suspend`, "vis 0" and "vis 1" for
/// `VISIBILITY`, and "event" for a `POINTER_MOVE`.
fn page(spend: &Spend) -> Vec<u8> {
    let forever = "(loop (br 0))";
    let warning = if spend.warning_forever { forever } else { "" };
    let suspend = if spend.suspend_forever { forever } else { "" };
    let frame = spend.frame;
    wat::parse_str(format!(
        r#"(module
            (import "vy" "request_frame" (func $more))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "warn")
            (data (i32.const 8) "final")
            (data (i32.const 16) "suspend")
            (data (i32.const 32) "vis 0")
            (data (i32.const 40) "vis 1")
            (data (i32.const 48) "event")
            (func $spin (param $n i32)
                (block (loop
                    (br_if 1 (i32.eqz (local.get $n)))
                    (local.set $n (i32.sub (local.get $n) (i32.const 1)))
                    (br 0))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                call $more
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (call $spin (i32.const {frame}))
                call $more
                i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 31)) (then
                    (if (i32.eqz (local.get 3))
                        (then
                            (drop (call $log (i32.const 1) (i32.const 0) (i32.const 4)))
                            {warning})
                        (else
                            (drop (call $log (i32.const 1) (i32.const 8) (i32.const 5)))))))
                (if (i32.eq (local.get 0) (i32.const 30)) (then
                    (if (i32.eqz (local.get 1))
                        (then (drop (call $log (i32.const 1) (i32.const 32) (i32.const 5))))
                        (else (drop (call $log (i32.const 1) (i32.const 40) (i32.const 5)))))))
                (if (i32.eq (local.get 0) (i32.const 1)) (then
                    (drop (call $log (i32.const 1) (i32.const 48) (i32.const 5)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32)
                (drop (call $log (i32.const 1) (i32.const 16) (i32.const 7)))
                {suspend}
                i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
    .unwrap()
}

/// A load request for `wasm` at 800 × 600 with no capabilities.
fn load_request(wasm: Vec<u8>) -> LoadRequest {
    LoadRequest {
        sha256: vy_runtime::sha256(&wasm),
        wasm,
        abi_minor: vy_abi::ABI_MINOR,
        memory_max_pages: 64,
        capabilities: 0,
        resources: Vec::new(),
        storage: Vec::new(),
        storage_quota_bytes: 1 << 20,
        net_origins: Vec::new(),
        random: RandomSource::default(),
        width: 800,
        height: 600,
        scale: 1.0,
        clock_ms: 0,
        clipboard: None,
        identity: crate::ipc::ID_OFF,
    }
}

/// The tab loop on a thread over channels, with `wasm` loaded.
struct Tab {
    tx: mpsc::Sender<Vec<u8>>,
    rx: mpsc::Receiver<Vec<u8>>,
    h: std::thread::JoinHandle<()>,
}

impl Tab {
    fn start(wasm: Vec<u8>) -> Self {
        let (tx, tab_rx) = mpsc::channel();
        let (tab_tx, rx) = mpsc::channel();
        let h = std::thread::spawn(move || {
            TabLoop::new(ChannelTransport {
                tx: tab_tx,
                rx: tab_rx,
            })
            .run()
            .unwrap();
        });
        let tab = Self { tx, rx, h };
        tab.send(ToTab::Load(Box::new(load_request(wasm))));
        tab.until(|m| matches!(m, ToShell::Loaded { ok: true, .. }));
        tab
    }

    fn send(&self, m: ToTab) {
        self.tx.send(m.encode()).unwrap();
    }

    /// Messages until one satisfies `stop`, that one included.
    fn until(&self, stop: impl Fn(&ToShell) -> bool) -> Vec<ToShell> {
        let mut out = Vec::new();
        loop {
            let body = self
                .rx
                .recv_timeout(Duration::from_secs(30))
                .expect("a message");
            let m = ToShell::decode(&body).unwrap();
            let done = stop(&m);
            out.push(m);
            if done {
                return out;
            }
        }
    }

    /// A tick at `clock_ms` and its answer: what came, and last the
    /// `Frame`, `Idle` or `Again` that ends it, or the `Stopped` of a
    /// frame that stopped the page.
    fn tick(&self, clock_ms: i64) -> Vec<ToShell> {
        self.send(ToTab::Tick { clock_ms });
        self.until(|m| {
            matches!(
                m,
                ToShell::Frame { .. } | ToShell::Idle | ToShell::Again | ToShell::Stopped { .. }
            )
        })
    }

    fn end(self) {
        self.send(ToTab::Shutdown);
        self.h.join().unwrap();
    }
}

/// The page's own log lines in `msgs`.
fn said(msgs: &[ToShell]) -> Vec<&str> {
    msgs.iter()
        .filter_map(|m| match m {
            ToShell::Log {
                module: true,
                message,
                ..
            } => Some(message.as_str()),
            _ => None,
        })
        .collect()
}

fn stopped(msgs: &[ToShell]) -> Option<&str> {
    msgs.iter().find_map(|m| match m {
        ToShell::Stopped { reason } => Some(reason.as_str()),
        _ => None,
    })
}

fn framed(msgs: &[ToShell]) -> bool {
    matches!(msgs.last(), Some(ToShell::Frame { .. }))
}

/// Ticks at 16 and 32: two frames over the budget in a row, and the
/// page rests from the second until 32 + [`REST_MS`].
fn to_rest(tab: &Tab) -> i64 {
    let first = tab.tick(16);
    assert!(framed(&first), "{first:?}");
    let second = tab.tick(32);
    assert!(framed(&second), "{second:?}");
    assert_eq!(said(&second), ["final", "suspend"], "{second:?}");
    32 + REST_MS
}

/// Finding 1. SPEC-11.3.10, SPEC-6.2.1: in the window it is the main
/// process that sends ticks, and while the page rests the tab answers
/// each `Idle`, which the main process takes as a page that wants
/// nothing more (`wants_more = false`). Nothing ticks the tab after
/// that until the user gives the page input: a page that animates on
/// its own, or a player in Arena who holds still, stays frozen on its
/// last frame however long the rest was. (Arena's room drops a player
/// it has not heard from in 10 s, `vy_room::Limits::idle_ms`.) The
/// tab-loop test of the PR sends its ticks by hand and does not see it.
#[test]
fn review_0093_a_resting_page_runs_again_without_input() {
    let dir = std::env::temp_dir().join(format!("vy-review-0093-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("over.wasm");
    std::fs::write(&path, page(&OVER)).unwrap();
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    let tab = shell.open_tab(Some(Source::File { path, draft: None }));
    let timeout = Duration::from_secs(60);
    // Two ticks with a frame each, over the budget, and one in the rest.
    let frames = settle(&mut shell, 3, timeout).unwrap();
    assert_eq!(frames, 2, "two frames over the budget, then the rest");
    assert_eq!(shell.tab_status(tab), "running", "not stopped");
    // Ten seconds go by, forty times the rest, with no input.
    shell.advance_clock(10_001);
    let frames = settle(&mut shell, 40, timeout).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        frames > 2,
        "the page rested {REST_MS} ms and runs again: {frames} frames, and the shell wants a tick: {}",
        shell.wants_tick()
    );
    shell.shutdown();
}

/// Finding 2. SPEC-11.3.10, SPEC-5.3.3: after the rest the budget's
/// count starts from the beginning. The main process reports how
/// rasterizing a frame went after the frame (`ToTab::Raster`); the
/// report for the frame that sent the page to rest arrives while it
/// rests, is held, and is handed to the runtime after `Runtime::wake`
/// has cleared the frame's mark that it was already counted. It then
/// counts as a new breach: the page hears a warning for a frame from
/// before its rest, and its first frame over the budget after the rest
/// is the second in a row and sends it to rest again.
#[test]
fn review_0093_a_raster_report_from_before_the_rest_is_not_counted_after_it() {
    let tab = Tab::start(page(&OVER));
    let until = to_rest(&tab);
    // The frame that sent it to rest was cut short when drawn too.
    tab.send(ToTab::Raster {
        truncated: true,
        ops_done: 0,
        units: 2_000_000,
        budget: 1_000_000,
    });
    let woken = tab.tick(until);
    assert!(framed(&woken), "{woken:?}");
    let next = tab.tick(until + 16);
    tab.end();
    assert_eq!(
        said(&woken),
        ["warn"],
        "the first frame after the rest is the first over the budget: a warning"
    );
    assert!(framed(&next), "the page runs a second frame: {next:?}");
}

/// Finding 3. SPEC-11.3.10's last sentence, as the PR had it: a single
/// call that reaches the hard limit stops the page. The two calls the
/// budget itself makes into the module (the warning `vy_event` and the
/// forced `vy_suspend`, `Runtime::breach`) were made with their results
/// thrown away, and reached the hard limit without a stop. Since the
/// review the owner's word is that no page is ever stopped for its time
/// (SPEC-11.3.10 as it reads now): those calls, like a frame, are cut
/// short at the hard limit, and the page rests and runs on.
#[test]
fn review_0093_a_call_the_budget_makes_that_reaches_the_hard_limit_is_cut_short() {
    for (what, spend) in [
        (
            "vy_suspend",
            Spend {
                suspend_forever: true,
                ..OVER
            },
        ),
        (
            "the warning",
            Spend {
                warning_forever: true,
                ..OVER
            },
        ),
    ] {
        let tab = Tab::start(page(&spend));
        let mut msgs = tab.tick(16);
        msgs.extend(tab.tick(32));
        msgs.extend(tab.tick(32 + REST_MS));
        let after = tab.tick(32 + REST_MS + 16);
        tab.end();
        let reason = stopped(&msgs).or(stopped(&after));
        assert_eq!(
            reason,
            None,
            "{what} ran into the hard limit: {:?}",
            said(&msgs)
        );
        assert!(
            framed(&msgs[msgs.len() - 1..]) || framed(&after),
            "{what}: the page runs on after its rest: {msgs:?} {after:?}"
        );
    }
}

/// Finding 5 (the owner's decision), as the PR has it: a page whose
/// every frame is over its budget is never stopped. It runs two frames,
/// rests 250 ms of the shell's clock, and runs two again, as long as the
/// tab is open and shown; each frame may cost up to the hard limit, 64
/// ms of logical time. Nothing tells the main process that the page
/// rests: the user sees a page that draws seven times a second and no
/// word of why, where before the PR the tab said that the page was
/// stopped and why.
#[test]
fn review_0093_a_page_always_over_its_budget_runs_on_without_end() {
    let tab = Tab::start(page(&OVER));
    let mut clock = 0;
    let mut frames = 0;
    let mut rests = 0;
    let mut resting = false;
    // Two seconds of the shell's clock at a tick every 16 ms.
    while clock < 2_000 {
        clock += 16;
        let msgs = tab.tick(clock);
        assert_eq!(stopped(&msgs), None, "never stopped");
        // Only the frame, its logs and the end of a tick: nothing that
        // says the page rests.
        assert!(
            msgs.iter().all(|m| matches!(
                m,
                ToShell::Frame { .. } | ToShell::Idle | ToShell::Again | ToShell::Log { .. }
            )),
            "{msgs:?}"
        );
        if framed(&msgs) {
            frames += 1;
            resting = false;
        } else if !resting {
            resting = true;
            rests += 1;
        }
    }
    tab.end();
    // A frame at 16 and 32, the rest to 282, frames at 288 and 304, ...
    assert_eq!((frames, rests), (16, 8), "frames and rests in 2 s");
}

/// Finding 6. SPEC-5.1.5, SPEC-9.5.4: a tab that is hidden while its page
/// rests is not told so then. The `Visibility` is held with the rest; the
/// page gets its `vy_suspend` and `VISIBILITY` 0 only when the tab is
/// shown again, right before `VISIBILITY` 1, and the storage that a
/// hidden tab sends at once (and the shell writes) comes only with the
/// shell's next ask for it.
#[test]
fn review_0093_a_tab_hidden_while_its_page_rests_is_told_at_once() {
    let tab = Tab::start(page(&OVER));
    to_rest(&tab);
    tab.send(ToTab::Visibility {
        visible: false,
        clock_ms: 40,
    });
    // An ask that is answered at once, even while the page rests.
    tab.send(ToTab::SaveStorage);
    let msgs = tab.until(|m| matches!(m, ToShell::StorageSnapshot(_) | ToShell::StorageUnchanged));
    tab.end();
    assert!(
        msgs.iter().any(|m| matches!(m, ToShell::Storage(_))),
        "a hidden tab sends its storage: {msgs:?}"
    );
    assert_eq!(said(&msgs), ["suspend", "vis 0"], "{msgs:?}");
}

/// SPEC-11.3.10: what comes for a resting page is given to it in order
/// before the frame that ends the rest, and a tick before the end of the
/// rest is answered `Idle`: the rest is 250 ms of the shell's clock.
#[test]
fn review_0093_what_comes_while_the_page_rests_is_given_in_order() {
    let tab = Tab::start(page(&OVER));
    let until = to_rest(&tab);
    for (i, clock) in [40, 60].into_iter().enumerate() {
        tab.send(ToTab::Event {
            kind: vy_abi::event::POINTER_MOVE,
            a: i as i32,
            b: 0,
            c: 0,
            d: 0,
            clock_ms: clock,
        });
    }
    let early = tab.tick(until - 1);
    // (Answered `Again` since the review: the shell ticks on.)
    assert_eq!(early, [ToShell::Again]);
    let woken = tab.tick(until);
    tab.end();
    assert!(framed(&woken), "{woken:?}");
    assert_eq!(said(&woken), ["event", "event", "warn"], "{woken:?}");
}
