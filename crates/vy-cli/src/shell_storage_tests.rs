//! The tests of a page's storage in the window (SPEC-5.2.9, SPEC-9.5.4),
//! moved from `vy-shell` as the tests of the lock and the rest were, to
//! keep the crate under SPEC-12.3.1's tokens (bilaga K needs the room).
//! Each test is as it was; only the paths say `vy_shell::`.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_abi::button;
use vy_manifest::{Draft, SigningKey};
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::{LoadedPage, Source};
use vy_shell::process::Inbound;
use vy_shell::shell::Incoming;
use vy_shell::storage::{decode, encode, load, save, save_changes, storage_path, sweep, Seen};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn module_path(name: &str) -> PathBuf {
    let p = root().join(format!("target/wasm/{name}.wasm"));
    assert!(p.is_file(), "{}: run tools/build_modules.sh", p.display());
    p
}

fn local(name: &str) -> Source {
    Source::File {
        path: module_path(name),
        draft: Some(root().join(format!("conformance/manifests/{name}.json"))),
    }
}

const TIMEOUT: Duration = Duration::from_secs(60);

fn texts(dl: &[u8]) -> Vec<String> {
    vy_dl::decode(dl)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .collect()
}

/// SPEC-5.2.9, SPEC-5.1.5, SPEC-9.5.1: what a page put in its storage
/// is saved when the tab's process is let go of, not only when the tab
/// is hidden: on a reload (F5) and a navigation in the same tab, whose
/// answer arrives under the old generation, and on Ctrl+W, after which
/// the tab is gone, as well as when the window closes. The tab runs in
/// the in-process transport; the shell persists as in a window (not
/// headless), to a scratch data directory.
#[test]
fn spec_5_2_9_storage_saved_on_reload_and_close() {
    use vy_shell::clipboard::MemoryClipboard;
    use vy_shell::external::RecordingOpener;
    use vy_shell::shell::{Config, Shell, Waker};
    // On every key: `state_put("k", [keycode])`.
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "k")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 5))
                    (then
                        (i32.store8 (i32.const 32) (local.get 1))
                        (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let data = std::env::temp_dir().join(format!("vy-storage-flush-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let origin = "vy://store.example";
    let page = LoadedPage {
        display: format!("{origin}/"),
        origin: Some(origin.into()),
        manifest: None,
        sha256: vy_runtime::sha256(&wasm),
        wasm,
        resources: Vec::new(),
        trusted: true,
        restriction: None,
        unconfirmed: None,
        verdicts: vec![("storage", vy_manifest::Grant::Auto)],
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    };
    let mut shell = Shell::new(
        Config {
            exe: None,
            data_dir: data.clone(),
            headless: false,
            opener: Box::new(RecordingOpener::default()),
            clipboard: Box::new(MemoryClipboard::new()),
            waker: Waker::none(),
            code_cache: None,
        },
        800.0,
        600.0,
        1.0,
    )
    .unwrap();
    let saved = || vy_shell::storage::load(&data.join("storage"), origin);
    let key = |shell: &mut Shell, code: i32| {
        shell.key(code, true, 0, false);
        shell.key(code, false, 0, false);
    };
    // Letting a process go does not wait for it: its answer is handled
    // when it comes, so wait until every process let go of has ended.
    let let_go = |shell: &mut Shell| {
        let deadline = Instant::now() + TIMEOUT;
        while shell.retiring() > 0 {
            assert!(Instant::now() < deadline, "a process let go of never ended");
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
                shell.handle(m);
            }
        }
        shell.drain();
    };
    // F5: the old process's answer comes under the old generation.
    let tab = shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    assert_eq!(shell.tab_badges(tab), vec![("storage", true)]);
    key(&mut shell, 0x04);
    assert!(saved().is_empty(), "nothing saved before the shell asks");
    shell.reload();
    let_go(&mut shell);
    assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x04])], "saved on F5");
    // A navigation in the same tab: the same.
    let tab = shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    key(&mut shell, 0x05);
    shell.navigate_tab(
        tab,
        Source::File {
            path: PathBuf::from("no-such-page.wasm"),
            draft: None,
        },
        true,
    );
    let_go(&mut shell);
    assert_eq!(
        saved(),
        vec![(b"k".to_vec(), vec![0x05])],
        "saved on navigation"
    );
    // Ctrl+W: the tab is gone when its answer is handled.
    shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    key(&mut shell, 0x06);
    shell.key(vy_shell::shell::hid::W, true, vy_abi::modifier::CTRL, false);
    let_go(&mut shell);
    assert_eq!(
        saved(),
        vec![(b"k".to_vec(), vec![0x06])],
        "saved on Ctrl+W"
    );
    // Two tabs of the origin (granskning 0190, fynd 2): what the other
    // one saved under the same key and one of its own is not taken back by
    // a tab that has changed nothing since it began or was last saved.
    let dir = data.join("storage");
    let other = vec![(b"k".to_vec(), vec![9]), (b"x".to_vec(), vec![9; 3000])];
    let close = |shell: &mut Shell| {
        shell.key(vy_shell::shell::hid::W, true, vy_abi::modifier::CTRL, false);
        let_go(shell);
    };
    shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    save(&dir, origin, &other).unwrap();
    close(&mut shell);
    assert_eq!(saved(), other, "a tab that changed nothing");
    // It has changed its key, and is reloaded: only that key is written.
    shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    save(&dir, origin, &[(b"y".to_vec(), vec![1])]).unwrap();
    key(&mut shell, 0x08);
    shell.reload();
    let_go(&mut shell);
    let both = vec![(b"k".to_vec(), vec![8]), (b"y".to_vec(), vec![1])];
    assert_eq!(saved(), both, "its own key, and the other tab's");
    // Saved while it runs, and then the other tab saves: nothing more to
    // write when it goes.
    shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    key(&mut shell, 0x0A);
    let deadline = Instant::now() + TIMEOUT;
    while saved().first().is_none_or(|e| e.1 != [0x0A]) {
        assert!(Instant::now() < deadline, "no snapshot was saved");
        shell.poll();
        if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
            shell.handle(m);
        }
    }
    save(&dir, origin, &other).unwrap();
    close(&mut shell);
    assert_eq!(saved(), other, "a tab saved already takes nothing back");
    save(&dir, origin, &[]).unwrap();
    // The window closing, with the tab still open.
    shell.open_tab_loaded(page);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    key(&mut shell, 0x07);
    shell.shutdown();
    assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x07])], "saved on close");
    let _ = std::fs::remove_dir_all(&data);
}

/// SPEC-9.5.4: what a page stores is on disk about a second after the
/// shell let its code run, with the tab neither hidden, reloaded nor
/// closed, so a client that is ended abruptly keeps it. The shell asks
/// only a tab it sent something to: once the page rests, nothing is
/// due. A snapshot that arrives after its process was let go of is
/// saved without standing in for the process's last word: the answer
/// to the shutdown, made after `vy_suspend`, is still waited for and
/// is what stays. Headless, where nothing is persisted, nothing is
/// asked. The tab runs in the in-process transport; the shell
/// persists as in a window, to a scratch data directory.
#[test]
fn spec_9_5_4_storage_is_saved_while_the_page_runs() {
    use vy_shell::clipboard::MemoryClipboard;
    use vy_shell::external::RecordingOpener;
    use vy_shell::shell::{Config, Shell, Waker, STORAGE_SAVE_MS};
    // On every key down: `state_put("k", [keycode])`, except key 0x20,
    // which puts a megabyte less a byte under "b" (with its key, the
    // megabyte a page has without the user being asked); `vy_suspend`
    // puts the last keycode under "s".
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 18)
            (data (i32.const 16) "k")
            (data (i32.const 20) "s")
            (data (i32.const 24) "b")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 5))
                    (then
                        (if (i32.eq (local.get 1) (i32.const 0x20))
                            (then
                                (drop (call $put (i32.const 24) (i32.const 1) (i32.const 65536) (i32.const 1048575))))
                            (else
                                (i32.store8 (i32.const 32) (local.get 1))
                                (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32)
                (drop (call $put (i32.const 20) (i32.const 1) (i32.const 32) (i32.const 1)))
                i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let data = std::env::temp_dir().join(format!("vy-storage-live-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let origin = "vy://live.example";
    let page = LoadedPage {
        display: format!("{origin}/"),
        origin: Some(origin.into()),
        manifest: None,
        sha256: vy_runtime::sha256(&wasm),
        wasm,
        resources: Vec::new(),
        trusted: true,
        restriction: None,
        unconfirmed: None,
        verdicts: vec![("storage", vy_manifest::Grant::Auto)],
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    };
    let config = |headless: bool| Config {
        exe: None,
        data_dir: data.clone(),
        headless,
        opener: Box::new(RecordingOpener::default()),
        clipboard: Box::new(MemoryClipboard::new()),
        waker: Waker::none(),
        code_cache: None,
    };
    // What a client ended in the middle of a save left behind is
    // gone when the next one starts (granskning 0017:6).
    let left = data.join("storage").join("left.tmp4711");
    std::fs::create_dir_all(data.join("storage")).unwrap();
    std::fs::write(&left, b"half").unwrap();
    std::fs::File::options()
        .write(true)
        .open(&left)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(3600))
        .unwrap();
    let mut shell = Shell::new(config(false), 800.0, 600.0, 1.0).unwrap();
    assert!(!left.exists(), "swept at start");
    let saved = || vy_shell::storage::load(&data.join("storage"), origin);
    let key = |shell: &mut Shell, code: i32| {
        shell.key(code, true, 0, false);
        shell.key(code, false, 0, false);
    };
    // What the window's loop does between events: ask what is due and
    // handle what came, until `done`.
    let run_until = |shell: &mut Shell, done: &dyn Fn(&Shell) -> bool, what: &str| {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            shell.poll();
            if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
                shell.handle(m);
            }
            if done(shell) {
                return;
            }
            assert!(Instant::now() < deadline, "{what}");
        }
    };
    let put_k = |code: u8| (b"k".to_vec(), vec![code]);
    let put_s = |code: u8| (b"s".to_vec(), vec![code]);

    let tab = shell.open_tab_loaded(page.clone());
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_badges(tab), vec![("storage", true)]);
    // The ask the load itself caused is answered "unchanged", which
    // is what lets the tab be asked again (granskning 0017:V2): were
    // that answer lost, nothing below would ever reach the disk.
    run_until(
        &mut shell,
        &|s| s.poll_in().is_some(),
        "the load is not asked about",
    );
    std::thread::sleep(Duration::from_millis(STORAGE_SAVE_MS as u64 + 50));
    run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
    assert!(saved().is_empty(), "nothing stored, nothing saved");
    // A change, and then only the clock: the value reaches the disk.
    let asked = Instant::now();
    key(&mut shell, 0x04);
    assert!(saved().is_empty(), "nothing saved before the shell asks");
    run_until(&mut shell, &|_| saved() == vec![put_k(0x04)], "never saved");
    assert!(
        asked.elapsed() >= Duration::from_millis(STORAGE_SAVE_MS as u64 / 2),
        "saved by the ask, which comes after a wait"
    );
    // `vy_suspend` was not called for it (SPEC-5.1.5): no "s".
    assert_eq!(saved(), vec![put_k(0x04)]);
    // The page rests: after the asks its own messages caused, nothing
    // is due, and the loop would sleep.
    run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
    std::thread::sleep(Duration::from_millis(50));
    shell.poll();
    shell.drain();
    assert!(shell.poll_in().is_none(), "a resting page is not asked");
    // A snapshot nobody asked for is not written: the pace of these
    // writes is the shell's, not a tab process's.
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::StorageSnapshot(vec![(
            b"unasked".to_vec(),
            b"x".to_vec(),
        )])),
    ));
    assert_eq!(saved(), vec![put_k(0x04)]);
    assert!(shell
        .tab_logs(tab)
        .iter()
        .any(|l| l.contains("storage snapshot not saved: none was asked for")));
    // The wait before an ask is a second, and a second more for every
    // megabyte the last answer held: a megabyte a second at most.
    assert_eq!(vy_shell::shell::storage_save_delay_ms(0), STORAGE_SAVE_MS);
    assert_eq!(
        vy_shell::shell::storage_save_delay_ms((1 << 20) - 1),
        STORAGE_SAVE_MS
    );
    assert_eq!(
        vy_shell::shell::storage_save_delay_ms(1 << 20),
        2 * STORAGE_SAVE_MS
    );
    assert_eq!(
        vy_shell::shell::storage_save_delay_ms(16 << 20),
        17 * STORAGE_SAVE_MS
    );
    // A second change is saved the same way.
    key(&mut shell, 0x05);
    assert!(shell.poll_in().is_none(), "armed by the loop, not the key");
    shell.poll();
    assert!(
        shell
            .poll_in()
            .is_some_and(|d| d <= Duration::from_millis(STORAGE_SAVE_MS as u64)),
        "due within a second of the key"
    );
    run_until(&mut shell, &|_| saved() == vec![put_k(0x05)], "never saved");
    // Two changes with the tab's answers unread in between, as when a
    // tab lags behind the shell: one ask is open at a time, the second
    // goes out when the first is answered, and the later change
    // reaches the disk (granskning 0017:U1: with two asks open the
    // second answer was taken for one nobody asked for).
    let wait = Duration::from_millis(STORAGE_SAVE_MS as u64 + 50);
    key(&mut shell, 0x08);
    shell.poll();
    std::thread::sleep(wait);
    shell.poll();
    key(&mut shell, 0x09);
    shell.poll();
    std::thread::sleep(wait);
    shell.poll();
    assert!(
        shell.poll_in().is_none(),
        "an ask that is due waits for the open one, without the loop spinning"
    );
    run_until(
        &mut shell,
        &|_| saved() == vec![put_k(0x09)],
        "the later change was never saved",
    );
    // An ask whose answer arrives after the process was let go of:
    // the snapshot is saved, and the shutdown's answer after it is
    // still the one that stays.
    run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
    key(&mut shell, 0x06);
    shell.poll();
    std::thread::sleep(wait);
    shell.poll();
    std::thread::sleep(Duration::from_millis(100));
    shell.reload();
    // One message at a time, looking at the disk after each: the
    // snapshot and the last word may both be waiting when the process
    // has ended (granskning 0017:V1).
    let mut snapshot_saved = saved() == vec![put_k(0x06)];
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match shell.inbox().recv_timeout(Duration::from_millis(50)) {
            Ok(m) => {
                shell.handle(m);
                snapshot_saved |= saved() == vec![put_k(0x06)];
            }
            Err(_) if shell.retiring() == 0 => break,
            Err(_) => assert!(Instant::now() < deadline, "a process let go of never ended"),
        }
    }
    assert!(
        snapshot_saved,
        "the snapshot asked for before the process was let go of was saved"
    );
    assert_eq!(
        saved(),
        vec![put_k(0x06), put_s(0x06)],
        "the shutdown's answer, not the snapshot before it"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&data);

    // A page that stores in `vy_init`, in a tab that is in the
    // background when its load is answered and so is never ticked:
    // the load itself counts as something sent (granskning 0017:1).
    std::fs::create_dir_all(&data).unwrap();
    let stores_at_start = wat::parse_str(
        r#"(module
            (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "i")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (drop (call $put (i32.const 16) (i32.const 1) (i32.const 16) (i32.const 1)))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let visits = "vy://visits.example";
    let mut counted = page.clone();
    counted.display = format!("{visits}/");
    counted.origin = Some(visits.into());
    counted.sha256 = vy_runtime::sha256(&stores_at_start);
    counted.wasm = stores_at_start;
    let mut shell = Shell::new(config(false), 800.0, 600.0, 1.0).unwrap();
    let behind = shell.open_tab_loaded(counted);
    let front = shell.open_tab_loaded(page.clone());
    assert_eq!(shell.active_tab(), Some(front));
    let stored_at_start = || vy_shell::storage::load(&data.join("storage"), visits);
    run_until(
        &mut shell,
        &|_| stored_at_start() == vec![(b"i".to_vec(), b"i".to_vec())],
        "what vy_init stored in a background tab is never saved",
    );
    assert_eq!(shell.tab_frames(behind), 0, "it was never ticked");
    // A megabyte saved: the next ask waits two seconds, not one
    // (granskning 0017:2, `storage_save_delay_ms`).
    key(&mut shell, 0x20);
    run_until(
        &mut shell,
        &|_| {
            saved()
                .iter()
                .map(|(k, v)| k.len() + v.len())
                .sum::<usize>()
                == 1 << 20
        },
        "the megabyte was never saved",
    );
    run_until(&mut shell, &|s| s.poll_in().is_none(), "asks never end");
    key(&mut shell, 0x21);
    shell.poll();
    let due = shell.poll_in().expect("an ask is due");
    assert!(
        due > Duration::from_millis(STORAGE_SAVE_MS as u64)
            && due <= Duration::from_millis(2 * STORAGE_SAVE_MS as u64),
        "{due:?}"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&data);

    // Headless nothing is persisted, so nothing is asked.
    let mut shell = Shell::new(config(true), 800.0, 600.0, 1.0).unwrap();
    shell.open_tab_loaded(page);
    settle(&mut shell, 1, TIMEOUT).unwrap();
    key(&mut shell, 0x07);
    shell.poll();
    assert!(shell.poll_in().is_none());
    shell.shutdown();
}

/// A page as a signed package on a loopback server of its own, with
/// its key at `/.well-known/vy-key`: fetched, it is trusted (loopback
/// needs no DNS record, SPEC-7.4.5), so it gets the `storage` it asks
/// for, and it can be loaded again. Returns its address and origin.
fn signed_site(wasm: Vec<u8>, name: &str) -> (String, String) {
    use std::io::{BufRead, BufReader, Write};
    let draft = Draft::from_json(&format!(
        r##"{{"abi": "1.0", "name": "{name}", "summary": "En testsida som sparar.",
            "lang": "sv", "memory_max": 16, "published": "2026-11-13",
            "capabilities": {{"storage": {{"quota_kb": 64}}}},
            "fallback": "# {name}\n\nReservtexten."}}"##
    ))
    .unwrap();
    let key = SigningKey::from_seed(&[11; 32]);
    let mut manifest = draft.finish(&wasm, &[]);
    manifest.sign(&key);
    let package = vy_manifest::Package {
        manifest,
        module: wasm,
        resources: Vec::new(),
    }
    .pack()
    .unwrap();
    let key_file = vy_manifest::key_file(&[key.public()]);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream);
            let mut first = String::new();
            let _ = reader.read_line(&mut first);
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
            }
            let path = first.split(' ').nth(1).unwrap_or("").to_string();
            let (status, media, body) = match path.as_str() {
                "/" => ("200 OK", "application/vy-package+zstd", package.clone()),
                "/.well-known/vy-key" => ("200 OK", "text/plain", key_file.clone().into_bytes()),
                _ => ("404 Not Found", "text/plain", Vec::new()),
            };
            let mut out = reader.into_inner();
            let _ = out.write_all(
                format!(
                    "HTTP/1.1 {status}\r\nContent-Type: {media}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .as_bytes(),
            );
            let _ = out.write_all(&body);
        }
    });
    (
        format!("vy://127.0.0.1:{port}/"),
        format!("vy://127.0.0.1:{port}"),
    )
}

/// A shell that persists as in a window (not headless) to `data`, its
/// tabs on threads, without a window.
fn persisting_shell(data: &Path) -> vy_shell::shell::Shell {
    use vy_shell::clipboard::MemoryClipboard;
    use vy_shell::external::RecordingOpener;
    use vy_shell::shell::{Config, Shell, Waker};
    Shell::new(
        Config {
            exe: None,
            data_dir: data.to_path_buf(),
            headless: false,
            opener: Box::new(RecordingOpener::default()),
            clipboard: Box::new(MemoryClipboard::new()),
            waker: Waker::none(),
            code_cache: None,
        },
        900.0,
        600.0,
        1.0,
    )
    .unwrap()
}

/// Handle what arrives until every process let go of has ended and
/// `done` holds.
fn until(shell: &mut vy_shell::shell::Shell, done: impl Fn(&vy_shell::shell::Shell) -> bool) {
    let deadline = Instant::now() + TIMEOUT;
    while shell.retiring() > 0 || !done(shell) {
        assert!(
            Instant::now() < deadline,
            "timed out: {} processes still let go of, the active tab {}",
            shell.retiring(),
            shell
                .active_tab()
                .map(|t| shell.tab_status(t))
                .unwrap_or_default()
        );
        if shell.wants_tick() && !shell.tick_pending() {
            shell.tick();
        }
        if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
            shell.handle(m);
        }
    }
    shell.drain();
}

/// SPEC-5.2.9, SPEC-9.5.2 (granskning 0013): the user can clear what a
/// page's origin has saved. "Rensa sidans lagring" in the devtools
/// panel asks first, with the question capabilities are asked with:
/// "Avbryt" leaves everything, "Rensa" counts only once the question
/// has been up for `DIALOG_ARM_MS`. Then the origin's file is gone,
/// every tab of that origin is loaded again, what their old processes
/// answer with on the way out is not saved, and another origin's
/// storage and tab are untouched. The page starts from nothing and
/// saves again as before. A local file has nothing to clear.
#[test]
fn spec_5_2_9_the_user_can_clear_a_pages_storage() {
    use vy_shell::devtools::{Command, Pane};
    // On every key: `state_put("k", [keycode])`.
    let wasm = wat::parse_str(
        r#"(module
            (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "k")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 5))
                    (then
                        (i32.store8 (i32.const 32) (local.get 1))
                        (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let data = std::env::temp_dir().join(format!("vy-storage-clear-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let (address_a, origin_a) = signed_site(wasm.clone(), "Sparar A");
    let (address_b, origin_b) = signed_site(wasm, "Sparar B");
    let saved = |origin: &str| vy_shell::storage::load(&data.join("storage"), origin);
    let k = |v: u8| vec![(b"k".to_vec(), vec![v])];
    let mut shell = persisting_shell(&data);
    let key = |shell: &mut vy_shell::shell::Shell, code: i32| {
        shell.key(code, true, 0, false);
        shell.key(code, false, 0, false);
    };
    let click = |shell: &mut vy_shell::shell::Shell, r: vy_shell::chrome::Rect| {
        shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
    };
    let open = |shell: &mut vy_shell::shell::Shell, address: &str| {
        let tab = shell.open_tab(Some(Source::parse(address).unwrap()));
        settle(shell, 1, TIMEOUT).unwrap();
        assert_eq!(shell.tab_status(tab), "running");
        assert_eq!(shell.tab_badges(tab), vec![("storage", true)], "trusted");
        tab
    };

    // Origin A saves 4, origin B saves 5; a second tab of A holds 6.
    let a = open(&mut shell, &address_a);
    key(&mut shell, 0x04);
    shell.reload();
    until(&mut shell, |s| s.tab_status(a) == "running");
    assert_eq!(saved(&origin_a), k(0x04));
    let b = open(&mut shell, &address_b);
    key(&mut shell, 0x05);
    shell.reload();
    until(&mut shell, |s| s.tab_status(b) == "running");
    assert_eq!(saved(&origin_b), k(0x05));
    let a2 = open(&mut shell, &address_a);
    key(&mut shell, 0x06);
    assert_eq!(
        saved(&origin_a),
        k(0x04),
        "the second tab's is in its process"
    );

    // "Rensa sidans lagring" in the panel: a question, nothing done.
    shell.toggle_devtools();
    shell.set_devtools_pane(Pane::Studio);
    let line = shell
        .devtools_lines()
        .into_iter()
        .find(|l| l.command == Some(Command::ClearStorage))
        .expect("Rensa sidans lagring");
    assert_eq!(line.text, format!("Rensa sidans lagring ({origin_a})"));
    assert_eq!(shell.question(), None);
    shell.devtools_run(Command::ClearStorage);
    let asked = format!("Rensa allt som {origin_a} har sparat? Det går inte att ångra.");
    assert_eq!(shell.question().as_deref(), Some(asked.as_str()));
    shell.frame();
    let generations = |shell: &vy_shell::shell::Shell| [a, b, a2].map(|t| shell.tab_generation(t));
    let before = generations(&shell);
    // "Avbryt": as it was.
    let at = shell.layout().deny.expect("Avbryt");
    click(&mut shell, at);
    assert_eq!(shell.question(), None);
    assert!(shell.layout().dialog.is_none());
    assert_eq!((saved(&origin_a), saved(&origin_b)), (k(0x04), k(0x05)));
    assert_eq!(generations(&shell), before);
    // "Rensa" at once: too soon to count.
    shell.devtools_run(Command::ClearStorage);
    shell.frame();
    let at = shell.layout().allow.expect("Rensa");
    click(&mut shell, at);
    assert_eq!(
        shell.question().as_deref(),
        Some(asked.as_str()),
        "still asked"
    );
    assert!(shell
        .tab_logs(a2)
        .iter()
        .any(|l| l.contains("click on Rensa ignored")));
    assert_eq!(saved(&origin_a), k(0x04));
    // Once the question has been up for a moment it counts.
    std::thread::sleep(Duration::from_millis(
        vy_shell::shell::DIALOG_ARM_MS as u64 + 60,
    ));
    let at = shell.layout().allow.expect("Rensa");
    click(&mut shell, at);
    assert_eq!(shell.question(), None);
    assert!(saved(&origin_a).is_empty(), "gone at once");
    assert_eq!(saved(&origin_b), k(0x05), "another origin's is untouched");
    let after = generations(&shell);
    assert_eq!(
        (after[0], after[1], after[2]),
        (before[0] + 1, before[1], before[2] + 1),
        "every tab of the origin is loaded again, and no other"
    );
    // Their old processes answer with 4 and 6 on the way out: not saved.
    until(&mut shell, |s| {
        s.tab_status(a) == "running" && s.tab_status(a2) == "running"
    });
    assert!(saved(&origin_a).is_empty(), "nothing comes back");
    assert_eq!(saved(&origin_b), k(0x05));
    assert_eq!(shell.tab_status(b), "running");
    assert!(shell
        .devtools_lines()
        .iter()
        .any(|l| l.text == format!("Lagringen för {origin_a} rensad; 2 flikar laddas om.")));
    assert!(shell
        .tab_logs(a2)
        .iter()
        .any(|l| l.contains("cleared at the user's request")));

    // The page starts from nothing and saves again as before.
    settle(&mut shell, 1, TIMEOUT).unwrap();
    key(&mut shell, 0x07);
    shell.reload();
    until(&mut shell, |s| s.tab_status(a2) == "running");
    assert_eq!(saved(&origin_a), k(0x07));

    // A local file has no origin and nothing saved: nothing to clear.
    shell.open_tab(Some(local("hello")));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert!(shell
        .devtools_lines()
        .iter()
        .all(|l| l.command != Some(Command::ClearStorage)));
    shell.ask_clear_storage();
    assert_eq!(shell.question(), None);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&data);
}

/// A page that saves a byte under "k" on every key, and that cannot
/// get through `vy_init` once something is saved: it spins there until
/// the hard limit (SPEC-5.3.3). What `skriv` and `kalkyl` did on their
/// own saved data (granskning 0013).
fn page_stuck_on_its_storage() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (import "vy" "state_put" (func $put (param i32 i32 i32 i32) (result i32)))
            (import "vy" "state_get" (func $get (param i32 i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "k")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32)
                (if (i32.gt_s
                        (call $get (i32.const 16) (i32.const 1) (i32.const 64) (i32.const 16))
                        (i32.const 0))
                    (then (loop $spin (br $spin))))
                i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32)
                (if (i32.eq (local.get 0) (i32.const 5))
                    (then
                        (i32.store8 (i32.const 32) (local.get 1))
                        (drop (call $put (i32.const 16) (i32.const 1) (i32.const 32) (i32.const 1)))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap()
}

/// SPEC-5.2.9, SPEC-9.5.2: a tab process whose page never started has
/// none of the origin's storage, and what it says of storage on its
/// way out does not erase what the origin has saved. A page saves,
/// and when loaded again cannot get through `vy_init` (the call is
/// aborted at the hard limit). Its process, let go of by a reload and
/// then by closing the tab, answers its shutdown with an empty
/// storage, as a process without a page does: the saved data is still
/// there, so the page fails the same way again instead of starting
/// from nothing behind the user's back.
#[test]
fn spec_5_2_9_a_page_that_never_started_does_not_erase_its_storage() {
    let data = std::env::temp_dir().join(format!("vy-storage-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let (address, origin) = signed_site(page_stuck_on_its_storage(), "Fastnar");
    let saved = || vy_shell::storage::load(&data.join("storage"), &origin);
    let kept = vec![(b"k".to_vec(), vec![0x04])];
    let mut shell = persisting_shell(&data);
    let answered = |s: &vy_shell::shell::Shell, tab| s.tab_status(tab) != "loading";
    let tab = shell.open_tab(Some(Source::parse(&address).unwrap()));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    shell.key(0x04, true, 0, false);
    shell.key(0x04, false, 0, false);
    // Loaded again, three times over: it never starts, and what it
    // saved stays.
    for round in 0..3 {
        shell.reload();
        until(&mut shell, |s| answered(s, tab));
        let status = shell.tab_status(tab);
        assert!(
            status.contains("call aborted after"),
            "round {round}: the page starts from what it saved and fails: {status}"
        );
        assert_eq!(saved(), kept, "round {round}");
    }
    // The tab closed while its page is down: the same.
    shell.open_tab(None);
    shell.close_tab(tab);
    until(&mut shell, |_| true);
    assert_eq!(saved(), kept, "after closing the tab");
    shell.shutdown();
    assert_eq!(saved(), kept, "after closing the window");
    let _ = std::fs::remove_dir_all(&data);
}

/// SPEC-5.3.3, SPEC-5.2.9 (granskning 0013, 0015): a page stopped by
/// the client's hard limit is told to the user in plain words, with
/// the two ways out. A page that cannot get through `vy_init` once it
/// has saved something (as `skriv` and `kalkyl` could not) is loaded,
/// saves, and is loaded again: its init is aborted at the hard limit.
/// The tab then shows that the page stopped, what that means and what
/// the runtime said, with "Ladda om" and "Rensa sidans lagring", not
/// the manifest's fallback as for a rejected module. "Ladda om" loads
/// it again (and it stops again); "Rensa sidans lagring" asks, and
/// once answered the page runs. A frame that never returns is cut
/// short and called again after a rest, however often, and never
/// stopped (SPEC-11.3.10); a trap in a local file is shown with its
/// reason, no talk of time, and only "Ladda om".
#[test]
fn spec_5_3_3_a_page_stopped_at_the_hard_limit_says_so_and_offers_ways_out() {
    let sticks = page_stuck_on_its_storage();
    let data = std::env::temp_dir().join(format!("vy-stopped-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    std::fs::create_dir_all(&data).unwrap();
    let (address, origin) = signed_site(sticks, "Fastnar");
    let saved = || vy_shell::storage::load(&data.join("storage"), &origin);
    let mut shell = persisting_shell(&data);
    let shown = |shell: &mut vy_shell::shell::Shell| texts(&shell.chrome_display_list());
    let has = |texts: &[String], part: &str| texts.iter().any(|t| t.contains(part));
    let click = |shell: &mut vy_shell::shell::Shell, r: vy_shell::chrome::Rect| {
        shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
        shell.pointer_button(button::PRIMARY, true);
        shell.pointer_button(button::PRIMARY, false);
    };
    let stopped = |s: &vy_shell::shell::Shell, tab| s.tab_status(tab).starts_with("stopped");

    let tab = shell.open_tab(Some(Source::parse(&address).unwrap()));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    assert_eq!(shell.tab_status(tab), "running");
    assert!(!has(&shown(&mut shell), "Sidan stannade"));
    shell.key(0x04, true, 0, false);
    shell.key(0x04, false, 0, false);
    shell.reload();
    until(&mut shell, |s| stopped(s, tab));
    assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x04])]);
    assert!(
        shell.tab_status(tab).contains("call aborted after"),
        "{}",
        shell.tab_status(tab)
    );

    // What the user sees: what happened, what it means, two ways out.
    let view = shown(&mut shell);
    for part in [
        "Sidan stannade",
        "Sidan tog för lång tid på sig och avbröts",
        "call aborted after",
        "Ladda om",
        "Rensa sidans lagring",
        "Andra flikar påverkas inte.",
    ] {
        assert!(has(&view, part), "{part}: {view:?}");
    }
    for not in ["Reservtexten", "Modulen avvisades"] {
        assert!(!has(&view, not), "{not}: {view:?}");
    }
    shell.frame();
    let page = shell.layout().page;
    let (reload, clear) = (
        shell.layout().reload_page.expect("Ladda om"),
        shell.layout().clear_storage.expect("Rensa sidans lagring"),
    );
    for r in [reload, clear] {
        assert!(
            r.x >= page.x && r.right() <= page.right() && r.y > page.y,
            "{r:?}"
        );
    }
    assert!(clear.x > reload.right());

    // "Ladda om": loaded again, and stuck again on what it saved.
    let generation = shell.tab_generation(tab);
    click(&mut shell, reload);
    assert_eq!(shell.tab_generation(tab), generation + 1);
    until(&mut shell, |s| stopped(s, tab));
    assert_eq!(saved(), vec![(b"k".to_vec(), vec![0x04])]);

    // "Rensa sidans lagring": asked, answered, and the page runs.
    shell.frame();
    let clear = shell.layout().clear_storage.expect("still offered");
    click(&mut shell, clear);
    assert_eq!(
        shell.question(),
        Some(format!(
            "Rensa allt som {origin} har sparat? Det går inte att ångra."
        ))
    );
    std::thread::sleep(Duration::from_millis(
        vy_shell::shell::DIALOG_ARM_MS as u64 + 60,
    ));
    shell.frame();
    let yes = shell.layout().allow.expect("Rensa");
    click(&mut shell, yes);
    until(&mut shell, |s| s.tab_status(tab) == "running");
    assert!(saved().is_empty());
    let view = shown(&mut shell);
    assert!(!has(&view, "Sidan stannade"), "{view:?}");
    shell.frame();
    assert!(shell.layout().reload_page.is_none() && shell.layout().clear_storage.is_none());
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&data);

    // A frame that never returns, and a trap, in local files.
    let module = |frame: &str| {
        wat::parse_str(format!(
            r#"(module
                (memory (export "memory") 1)
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) {frame} i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        ))
        .unwrap()
    };
    let dir = std::env::temp_dir().join(format!("vy-stopped-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    for (name, frame, slow) in [
        ("spins", "(loop $spin (br $spin))", true),
        ("traps", "unreachable", false),
    ] {
        let path = dir.join(format!("{name}.wasm"));
        std::fs::write(&path, module(frame)).unwrap();
        let tab = shell.open_tab(Some(Source::File { path, draft: None }));
        settle(&mut shell, 2, TIMEOUT).unwrap();
        if slow {
            // Cut short twice, a rest, and cut short again: running.
            settle(&mut shell, 24, TIMEOUT).unwrap();
            assert_eq!(shell.tab_status(tab), "running", "{name}");
            assert!(!has(&shown(&mut shell), "Sidan stannade"), "{name}");
            assert!(shell.wants_tick(), "{name}: ticked on");
            continue;
        }
        assert!(stopped(&shell, tab), "{name}: {}", shell.tab_status(tab));
        let view = shown(&mut shell);
        assert!(
            has(&view, "Sidan stannade") && has(&view, "Ladda om"),
            "{view:?}"
        );
        assert_eq!(has(&view, "tog för lång tid"), slow, "{name}: {view:?}");
        assert_eq!(has(&view, "module trapped"), !slow, "{name}: {view:?}");
        assert!(!has(&view, "Rensa sidans lagring"), "no origin: {view:?}");
        shell.frame();
        assert!(shell.layout().clear_storage.is_none());
        let generation = shell.tab_generation(tab);
        let reload = shell.layout().reload_page.expect("Ladda om");
        click(&mut shell, reload);
        assert_eq!(shell.tab_generation(tab), generation + 1, "{name}");
        settle(&mut shell, 2, TIMEOUT).unwrap();
        assert!(stopped(&shell, tab));
    }
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.5.4 (granskning 0190, fynd 2): two tabs of an origin each
/// have a copy from when they were opened, and neither takes back what
/// the other saved: only what a page changed is written.
#[test]
fn spec_9_5_4_a_tab_saves_only_what_its_page_changed() {
    let dir = std::env::temp_dir().join(format!("vy-storage-tabs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let origin = "vy://tabs.example";
    let e = |k: &str, v: &str| (k.as_bytes().to_vec(), v.as_bytes().to_vec());
    let first = vec![e("a", "1"), e("b", "1"), e("c", "1")];
    save(&dir, origin, &first).unwrap();
    let seen = Seen::of(&first);
    // One changes a, takes b away and adds d; the other changes c.
    let one = vec![e("a", "2"), e("c", "1"), e("d", "1")];
    save_changes(&dir, origin, &mut seen.clone(), &one).unwrap();
    let other = vec![e("a", "1"), e("b", "1"), e("c", "2")];
    save_changes(&dir, origin, &mut seen.clone(), &other).unwrap();
    let both = vec![e("a", "2"), e("c", "2"), e("d", "1")];
    assert_eq!(load(&dir, origin), both);
    // A page that changed nothing writes nothing.
    save_changes(&dir, origin, &mut seen.clone(), &first).unwrap();
    assert_eq!(load(&dir, origin), both);
    // The same key: the one that saves last.
    save_changes(&dir, origin, &mut seen.clone(), &[e("a", "3")]).unwrap();
    assert_eq!(load(&dir, origin), vec![e("a", "3"), e("d", "1")]);
    // Together no more than a file of it may hold, which is as it was.
    let much = |k: u8| (vec![k], vec![k; 1 << 20]);
    let all: Vec<vy_shell::ipc::Entry> = (0..15).map(much).collect();
    save_changes(&dir, origin, &mut Seen::default(), &all).unwrap();
    let was = load(&dir, origin);
    let more = [much(20), much(21)];
    assert!(save_changes(&dir, origin, &mut Seen::default(), &more).is_err());
    assert_eq!(load(&dir, origin), was);
    // The page's own changes are seen once they are saved.
    let mut own = seen.clone();
    save_changes(&dir, origin, &mut own, &[e("a", "4")]).unwrap();
    assert!(own == Seen::of(&[e("a", "4")]));
    // A file that can not be read just now is not taken for an empty one:
    // here a directory is in its place.
    let two = vec![e("a", "1"), e("b", "1")];
    let path = storage_path(&dir, origin);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let mut held = Seen::of(&two);
    assert!(save_changes(&dir, origin, &mut held, &[e("a", "2"), e("b", "1")]).is_err());
    assert!(held == Seen::of(&two), "tried again at the next save");
    std::fs::remove_dir(&path).unwrap();
    // A damaged one gets all the page has, also what it has not changed.
    std::fs::write(&path, [9, 9, 9]).unwrap();
    let all = vec![e("a", "2"), e("b", "1")];
    save_changes(&dir, origin, &mut held, &all).unwrap();
    assert_eq!(load(&dir, origin), all);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.3.2: the storage caps the main process holds a tab's
/// messages to (`ipc`'s test of the caps) hold for the file the shell
/// reads back.
#[test]
fn spec_9_3_2_the_storage_file_is_held_to_the_caps() {
    let big = encode(&[(
        Vec::new(),
        vec![0; vy_abi::limits::MAX_STATE_VALUE_BYTES as usize + 1],
    )]);
    assert_eq!(decode(&big), None);
}

/// SPEC-9.5.4 (granskning 0017:6): a save is a temporary file renamed
/// over the origin's, and a client ended between the two leaves the
/// temporary one. The next client removes those that are old, and
/// nothing else: not an origin's file, not a temporary file another
/// client may be writing right now.
#[test]
fn spec_9_5_4_left_over_temporary_files_are_swept() {
    let dir = std::env::temp_dir().join(format!("vy-storage-sweep-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let origin = "vy://sweep.example";
    save(&dir, origin, &[(b"k".to_vec(), b"v".to_vec())]).unwrap();
    let kept = storage_path(&dir, origin);
    let left = kept.with_extension("tmp4711");
    let fresh = kept.with_extension("tmp4712");
    std::fs::write(&left, b"half").unwrap();
    std::fs::write(&fresh, b"half").unwrap();
    let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    std::fs::File::options()
        .write(true)
        .open(&left)
        .unwrap()
        .set_modified(long_ago)
        .unwrap();
    sweep(&dir);
    assert!(!left.exists(), "an old temporary file is removed");
    assert!(fresh.exists(), "one that may be in use is not");
    assert_eq!(load(&dir, origin), vec![(b"k".to_vec(), b"v".to_vec())]);
    sweep(&dir.join("no-such-directory"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-9.5.1, SPEC-9.5.2, SPEC-5.2.9: storage round-trips through
/// the file, each origin has its own file and reads nothing of
/// another's, and a damaged file is empty storage.
#[test]
fn spec_9_5_2_storage_is_per_origin_on_disk() {
    let dir = std::env::temp_dir().join(format!("vy-storage-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let a = vec![
        (b"theme".to_vec(), b"dark".to_vec()),
        (vec![], vec![0, 1, 2]),
    ];
    save(&dir, "vy://a.example", &a).unwrap();
    save(&dir, "vy://b.example", &[(b"x".to_vec(), b"y".to_vec())]).unwrap();
    assert_eq!(load(&dir, "vy://a.example"), a);
    assert_eq!(
        load(&dir, "vy://b.example"),
        vec![(b"x".to_vec(), b"y".to_vec())]
    );
    assert_eq!(load(&dir, "vy://c.example"), vec![]);
    assert_ne!(
        storage_path(&dir, "vy://a.example"),
        storage_path(&dir, "vy://a.example:8443"),
        "the port is part of the origin"
    );
    assert!(storage_path(&dir, "vy://../x")
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .ends_with(".bin"));
    std::fs::write(storage_path(&dir, "vy://a.example"), [9, 9, 9]).unwrap();
    assert_eq!(load(&dir, "vy://a.example"), vec![], "damaged is empty");
    save(&dir, "vy://b.example", &[]).unwrap();
    assert!(!storage_path(&dir, "vy://b.example").exists());
    assert_eq!(decode(&encode(&a)), Some(a));
    assert_eq!(decode(&[1, 0, 0, 0]), None);
    let _ = std::fs::remove_dir_all(&dir);
}
