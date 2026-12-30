//! The load deadline and the memory cap of a tab process (SPEC-9.3.10),
//! with the client's own tab processes (`vy-cli --tab`): a load that takes
//! too long, or a page that needs more memory to load than its tab is
//! given, ends that tab's process and no other; the tab says why, and the
//! next page loads. Kept here rather than in `vy-shell`, as the other shell
//! tests (`shell_lock_tests.rs`), for SPEC-12.3.1's budget.

use std::path::PathBuf;
use std::time::{Duration, Instant};
use vy_shell::headless::headless_shell;
use vy_shell::page::Source;
use vy_shell::process::TabId;
use vy_shell::shell::Shell;

const TIMEOUT: Duration = Duration::from_secs(120);

/// A shell with its tabs in processes of the test profile's `vy-cli`.
fn shell() -> Shell {
    let exe = crate::conformance::tab_executable().unwrap();
    headless_shell(Some(exe), 800.0, 600.0, 1.0).unwrap()
}

/// A page of the module `body` makes one function of, written to a file of
/// its own.
fn page(tag: &str, function: &str) -> Source {
    let wat = format!(
        r#"(module
            (memory (export "memory") 1)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 1024)
            {function})"#
    );
    let path = std::env::temp_dir().join(format!("vy-load-{tag}-{}.wasm", std::process::id()));
    std::fs::write(&path, wat::parse_str(wat).unwrap()).unwrap();
    Source::File { path, draft: None }
}

fn reference(name: &str) -> Source {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/wasm/{name}.wasm"));
    assert!(
        path.is_file(),
        "{}: run tools/build_modules.sh",
        path.display()
    );
    Source::File { path, draft: None }
}

/// Handle what comes, and the shell's own watch as the window's loop calls
/// it, until `done` holds.
fn until(shell: &mut Shell, done: impl Fn(&Shell) -> bool) {
    let deadline = Instant::now() + TIMEOUT;
    while !done(shell) {
        let status: Vec<String> = shell
            .tab_ids()
            .iter()
            .map(|&t| shell.tab_status(t))
            .collect();
        assert!(Instant::now() < deadline, "timed out: {status:?}");
        shell.poll();
        if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
            shell.handle(m);
        }
    }
}

fn status(shell: &Shell, tab: TabId) -> String {
    shell.tab_status(tab)
}

/// The texts of the chrome's display list for tab `tab`: what the user sees.
fn shown(shell: &mut Shell, tab: TabId) -> String {
    while shell.active_tab() != Some(tab) {
        shell.switch_tab(true);
    }
    let dl = shell.chrome_display_list();
    vy_dl::decode(&dl)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Whether process `pid` is gone (or a zombie no one waits for yet). Read
/// from `/proc`, so Linux only.
#[cfg(target_os = "linux")]
fn gone(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.is_empty() || stat.split_whitespace().nth(2) == Some("Z")
}

/// A page slow to load in a release build as well as a debug one: 8 192
/// functions of 16 `call_indirect`, 131 072 in all, at SPEC-9.3.9's limit
/// for a module, which a release build compiles in 4 to 9 s (two builds of
/// the timing tool, `docs/notes/kompileringsvakt.md`) and a debug build in
/// minutes: either way well past the test's deadline of 1 s. Each test
/// names its own file (`tag`): two tests that write the same file at once
/// read each other's half-written page (granskning 0131, fynd 6).
fn slow_page(tag: &str) -> Source {
    let function = format!(
        "(func {})\n",
        "(call_indirect (type $t) (i32.const 0)) ".repeat(16)
    );
    let module = format!(
        "(type $t (func)) (table 1 funcref) (elem (i32.const 0) $nop) (func $nop) {}",
        function.repeat(8192)
    );
    page(&format!("slow-{tag}"), &module)
}

/// A page whose module is more than a MiB has five seconds more for each
/// whole one: with a deadline of one second it still loads when two have
/// gone, and its reason says six.
#[test]
fn spec_9_3_10_a_big_module_has_longer() {
    let mut shell = shell();
    shell.set_load_deadline(Some(Duration::from_secs(1)));
    let function = format!(
        "(func {})\n",
        "(call_indirect (type $t) (i32.const 0)) ".repeat(16)
    );
    let module = format!(
        "(type $t (func)) (table 1 funcref) (elem (i32.const 0) $nop) (func $nop) (data \"{}\") {}",
        "a".repeat(1100 << 10),
        function.repeat(8192)
    );
    let big = shell.open_tab(Some(page("slow-big", &module)));
    until(&mut shell, |s| s.tab_pid(big).is_some());
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(2) {
        shell.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!status(&shell, big).starts_with("stopped"));
    // A release build on many cores may be done before the six.
    until(&mut shell, |s| status(s, big) != "loading");
    let ended = status(&shell, big);
    assert!(
        ended == "running" || ended.contains("load stopped after 6s"),
        "{ended}"
    );
}

/// The deadline of these tests: past what `hello` takes while a slow page is
/// compiled on every core beside it, and well before the slow one is done,
/// in either build.
const SHORT: Duration = Duration::from_secs(if cfg!(debug_assertions) { 4 } else { 1 });

/// A page that takes longer to load than the deadline ([`slow_page`]) has
/// its tab's process ended at the deadline, [`SHORT`] here, in either
/// build (granskning 0131:4); the tab says why, and the explanation is the
/// one for a load. Meanwhile another tab loads `hello` and keeps running:
/// the shell waits for no load. The same tab then loads `hello`.
#[test]
fn spec_9_3_10_a_load_past_the_deadline_is_stopped_and_the_next_page_loads() {
    let mut shell = shell();
    shell.set_load_deadline(Some(SHORT));
    let slow = shell.open_tab(Some(slow_page("deadline")));
    until(&mut shell, |s| s.tab_pid(slow).is_some());
    let started = Instant::now();
    let pid = shell.tab_pid(slow).unwrap();
    let other = shell.open_tab(Some(reference("hello")));
    until(&mut shell, |s| status(s, other) == "running");
    assert_eq!(
        status(&shell, slow),
        "loading",
        "hello ran while the slow page loaded"
    );

    until(&mut shell, |s| status(s, slow).starts_with("stopped"));
    let after = started.elapsed();
    assert!(after < SHORT + Duration::from_secs(5), "{after:?}");
    let reason = status(&shell, slow);
    assert!(
        reason.contains(&format!("load stopped after {SHORT:?}")) && reason.contains("SPEC-9.3.10"),
        "{reason}"
    );
    // The process is gone (looked for in /proc, so on Linux) and the
    // reason stays.
    #[cfg(target_os = "linux")]
    until(&mut shell, |_| gone(pid));
    let _ = pid;
    assert_eq!(status(&shell, other), "running");
    let view = shown(&mut shell, slow);
    for part in [
        "Sidan tog för lång tid att ladda",
        "load stopped after",
        "Ladda om",
    ] {
        assert!(view.contains(part), "{part}: {view}");
    }
    until(&mut shell, |s| s.tab_pid(slow).is_none());
    assert!(status(&shell, slow).starts_with("stopped: load stopped after"));

    shell.navigate_tab(slow, reference("hello"), true);
    until(&mut shell, |s| status(s, slow) == "running");
    shell.shutdown();
}

/// A new address takes the last page's load clock with it (granskning
/// 0131:2): a file that does not exist, opened while a slow page loads,
/// fails as it does and stays failed past the slow page's deadline.
#[test]
fn spec_9_3_10_a_new_address_takes_the_old_clock_with_it() {
    let mut shell = shell();
    shell.set_load_deadline(Some(SHORT));
    let tab = shell.open_tab(Some(slow_page("new-address")));
    until(&mut shell, |s| s.tab_pid(tab).is_some());
    let missing = std::env::temp_dir().join(format!("vy-load-missing-{}.wasm", std::process::id()));
    shell.navigate_tab(
        tab,
        Source::File {
            path: missing,
            draft: None,
        },
        true,
    );
    until(&mut shell, |s| status(s, tab).starts_with("failed"));
    let failed = status(&shell, tab);
    let past = Instant::now() + SHORT + Duration::from_millis(500);
    while Instant::now() < past {
        shell.poll();
        if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
            shell.handle(m);
        }
    }
    assert_eq!(status(&shell, tab), failed);
    shell.shutdown();
}

/// A page that needs more memory to compile than its tab is given ends
/// that tab's process and no other (Linux: `RLIMIT_DATA`). The headroom
/// over `memory_max` is 64 MiB here instead of 1 GiB: a function of 8 000
/// locals read after 8 000 blocks, under SPEC-9.3.9's limit, takes about
/// 250 MiB to compile. The tab says that it needed more memory; a tab with
/// `hello` keeps running, and the same tab then loads `hello` under the
/// same cap.
#[cfg(target_os = "linux")]
#[test]
fn spec_9_3_10_a_page_over_the_memory_cap_ends_only_its_tab() {
    let mut shell = shell();
    shell.set_memory_headroom(64 << 20);
    let other = shell.open_tab(Some(reference("hello")));
    until(&mut shell, |s| status(s, other) == "running");
    let n = 8000;
    let reads: String = (0..n).map(|i| format!("(drop (local.get {i}))")).collect();
    let heavy = format!(
        "(func (local {}) {} {reads})",
        "i32 ".repeat(n),
        "(block) ".repeat(n)
    );
    let big = shell.open_tab(Some(page("heavy", &heavy)));
    until(&mut shell, |s| {
        !matches!(status(s, big).as_str(), "loading" | "empty")
    });
    let reason = status(&shell, big);
    assert!(
        reason.contains("SIGABRT") && reason.contains("medan sidan laddades"),
        "{reason}"
    );
    let view = shown(&mut shell, big);
    assert!(view.contains("behövde mer minne för att laddas"), "{view}");
    assert_eq!(status(&shell, other), "running");

    shell.navigate_tab(big, reference("hello"), true);
    until(&mut shell, |s| status(s, big) == "running");
    shell.shutdown();
}

/// The process's data, `RLIMIT_DATA`'s measure, in KiB.
#[cfg(target_os = "linux")]
fn data_kib(pid: u32) -> u64 {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let line = status.lines().find(|l| l.starts_with("VmData:"));
    line.and_then(|l| l.split_whitespace().nth(1)?.parse().ok())
        .unwrap_or(0)
}

/// The largest real pages load far under the cap: with a quarter of the
/// headroom, 256 MiB over `memory_max`, Hopp 3D and Arena load and run.
/// What their tab processes' data came to while they loaded, sampled, and
/// how long the load took (a debug build) is printed for the note.
#[cfg(target_os = "linux")]
#[test]
fn spec_9_3_10_the_largest_pages_load_under_a_quarter_of_the_cap() {
    let mut shell = shell();
    shell.set_memory_headroom(256 << 20);
    for name in ["hopp3d", "arena"] {
        let started = Instant::now();
        let tab = shell.open_tab(Some(reference(name)));
        let mut most = 0;
        let deadline = Instant::now() + TIMEOUT;
        while matches!(status(&shell, tab).as_str(), "loading" | "empty") {
            assert!(Instant::now() < deadline, "{name}: {}", status(&shell, tab));
            if let Some(pid) = shell.tab_pid(tab) {
                most = most.max(data_kib(pid));
            }
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(5)) {
                shell.handle(m);
            }
        }
        assert_eq!(status(&shell, tab), "running", "{name}");
        eprintln!(
            "SPEC-9.3.10: {name} loaded in {:?}, its tab process's data at most {} MiB",
            started.elapsed(),
            most >> 10
        );
        assert!(most < 256 << 10, "{name}: {most} KiB");
    }
    shell.shutdown();
}
