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

/// Whether process `pid` is gone (or a zombie no one waits for yet).
fn gone(pid: u32) -> bool {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
    stat.is_empty() || stat.split_whitespace().nth(2) == Some("Z")
}

/// A page that takes longer to load than the deadline, two functions of
/// 4 000 `loop`s, under SPEC-9.3.9's limits, which a debug build compiles
/// in about twenty seconds, has its tab's process ended at the deadline,
/// one second here; the tab says why, and the explanation is the one for a
/// load. Meanwhile another tab loads `hello` and keeps running: the
/// shell waits for no load. The same tab then loads `hello`.
#[test]
#[ignore = "SPEC-9.3.10: the load deadline and the memory cap come in the next commit"]
fn spec_9_3_10_a_load_past_the_deadline_is_stopped_and_the_next_page_loads() {
    let mut shell = shell();
    shell.set_load_deadline(Some(Duration::from_secs(1)));
    let loops = format!("(func {})", "(loop) ".repeat(4000));
    let slow = shell.open_tab(Some(page("slow", &format!("{loops} {loops}"))));
    let started = Instant::now();
    until(&mut shell, |s| s.tab_pid(slow).is_some());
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
    assert!(
        after >= Duration::from_secs(1) && after < Duration::from_secs(6),
        "{after:?}"
    );
    let reason = status(&shell, slow);
    assert!(
        reason.contains("load stopped after 1s") && reason.contains("SPEC-9.3.10"),
        "{reason}"
    );
    until(&mut shell, |_| gone(pid));
    assert_eq!(status(&shell, other), "running");
    let view = shown(&mut shell, slow);
    for part in [
        "Sidan tog för lång tid att ladda",
        "load stopped after",
        "Ladda om",
    ] {
        assert!(view.contains(part), "{part}: {view}");
    }
    // The process is gone and the reason stays.
    until(&mut shell, |s| s.tab_pid(slow).is_none() || gone(pid));
    assert!(status(&shell, slow).starts_with("stopped: load stopped after"));

    shell.navigate_tab(slow, reference("hello"), true);
    until(&mut shell, |s| status(s, slow) == "running");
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
#[ignore = "SPEC-9.3.10: the load deadline and the memory cap come in the next commit"]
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
    assert!(
        view.contains("Sidan behövde mer minne för att laddas"),
        "{view}"
    );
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
#[ignore = "SPEC-9.3.10: the load deadline and the memory cap come in the next commit"]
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
