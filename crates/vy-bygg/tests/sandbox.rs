//! The build service's sandbox, layer by layer, with real builds of real
//! pages (`docs/reviews/hotanalys-byggserver.md`, "Test som bevisar
//! begränsningen"): what each limit stops, and what a page cannot reach.
//! Each build is the toolchain this repository pins and the SDK in this
//! checkout, a second or two; the limits are made small where a test would
//! otherwise wait for the service's own.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use vy_bygg::builder::{Builder, Config, Toolchain};
use vy_bygg::files::Files;
use vy_bygg::sandbox::{self, Limits, Sandbox};
use vy_bygg::wire::{Built, Preview, Request};

const DRAFT: &str = r#"{"abi": "1.0", "name": "Prov", "summary": "Ett prov.", "lang": "sv", "memory_max": 32, "published": "2026-12-20"}"#;

fn sdk() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn work(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-bygg-test-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A builder as the service has one, building as this process's user (the
/// toolchain of a developer's computer is under a home another uid cannot
/// read; the uid is proven apart, by the probe).
fn builder_with(name: &str, compile: Limits) -> (Builder, PathBuf) {
    let dir = work(name);
    let b = Builder::new(Config {
        toolchain: Toolchain::find(None).expect("the toolchain rust-toolchain.toml pins"),
        sdk: sdk(),
        work: dir.clone(),
        helper: PathBuf::from(env!("CARGO_BIN_EXE_vy-bygg")),
        uid: None,
        compile,
        check: Limits::check(),
        require_uid: false,
        require_landlock: false,
    })
    .expect("a builder");
    (b, dir)
}

fn builder(name: &str) -> (Builder, PathBuf) {
    builder_with(name, Limits::compile())
}

fn page(lib: &str) -> Request {
    Request {
        files: Files::new(vec![
            ("src/lib.rs".into(), lib.as_bytes().to_vec()),
            ("manifest.json".into(), DRAFT.as_bytes().to_vec()),
        ])
        .unwrap(),
        preview: Preview::default(),
    }
}

/// Reference page 0's source, with `extra` after it.
fn hello_with(extra: &str) -> Request {
    page(&format!(
        "{}\n{extra}\n",
        include_str!("../../../modules/hello/src/lib.rs")
    ))
}

fn build(b: &Builder, r: &Request) -> Built {
    b.build(r).expect("not busy")
}

/// What the service's own paths would give away, none of which may be in
/// what goes back.
fn assert_no_paths(built: &Built, b: &Builder) {
    let c = b.config();
    for path in [&c.work, &c.sdk, &c.toolchain.sysroot] {
        let p = path.to_string_lossy();
        for text in [&built.log, &built.abi, &built.frames] {
            assert!(!text.contains(&*p), "{p} in {text}");
        }
    }
}

fn gone(dir: &Path) -> bool {
    std::fs::read_dir(dir).unwrap().next().is_none()
}

/// Each layer is proven on this machine before anything is built:
/// seccomp always, landlock where the kernel has it, and a uid of the
/// build's own when the service is root, which a build cannot do without
/// when the service requires it (as it does, unless `VY_BYGG_DEV=1`).
#[test]
fn each_layer_is_proven_before_anything_is_built() {
    let (b, dir) = builder("layers");
    let layers = b.layers();
    assert_eq!(layers.seccomp, Ok(()));
    match sandbox::landlock_abi() {
        Ok(abi) => assert_eq!(layers.landlock, Ok(abi)),
        Err(_) => assert!(layers.landlock.is_err()),
    }
    assert!(layers.uid.is_err(), "no uid was asked for");
    assert!(b.layers().describe().contains("seccomp: on"));

    let with_uid = |require_uid| {
        Builder::new(Config {
            uid: Some((61000, 61000)),
            require_uid,
            ..b.config().clone()
        })
    };
    if sandbox::euid() == 0 {
        // The child had the uid, and could not read a file only the
        // service may.
        let other = with_uid(true).expect("root gives builds a uid");
        assert_eq!(other.layers().uid, Ok((61000, 61000)));
        assert!(other.layers().describe().contains("uid: on (61000:61000)"));
    } else {
        let why = with_uid(true).err().expect("not root: no uid of its own");
        assert!(why.contains("does not build without one"), "{why}");
        assert!(why.contains("not root"), "{why}");
        assert!(with_uid(false).unwrap().layers().uid.is_err());
    }
    // Nothing of the proofs is left in the work directory.
    assert!(
        gone(&dir),
        "{:?}",
        std::fs::read_dir(&dir).unwrap().collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 3: no network from the sandbox. Under the
/// seccomp filter a socket of any family but `AF_UNIX` is refused with
/// `EPERM`, and so is `ptrace`; under landlock alone (ABI 4) a socket may
/// be made but no TCP connection; and outside the sandbox the same probe
/// reaches the network, so it is the layers that refuse.
#[test]
fn no_network_from_the_sandbox() {
    let dir = work("network");
    let probe = |s: &Sandbox| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_vy-bygg"));
        c.arg("probe").env_clear();
        let run = s.run(c, &dir, &Limits::check()).unwrap();
        assert!(run.ok(), "{}", run.output);
        run.output
    };
    let helper = PathBuf::from(env!("CARGO_BIN_EXE_vy-bygg"));
    let out = probe(&Sandbox::default());
    for denied in [
        "socket inet: denied (1)",
        "socket inet6: denied (1)",
        "socket netlink: denied (1)",
        "tcp connect: denied (1)",
        "ptrace: denied (1)",
    ] {
        assert!(out.contains(denied), "{denied}: {out}");
    }
    assert!(out.contains("socket unix: allowed"), "{out}");

    let open = Sandbox {
        no_seccomp: true,
        ..Sandbox::default()
    };
    let out = probe(&open);
    assert!(out.contains("socket inet: allowed"), "{out}");
    assert!(out.contains("tcp connect: allowed"), "{out}");

    if let Ok(abi) = sandbox::landlock_abi().map(|a| a.min(7)) {
        if abi >= 4 {
            let landlocked = Sandbox {
                no_seccomp: true,
                landlock: Some(abi),
                read_dirs: sandbox::system_dirs(),
                read_files: vec![helper],
                ..Sandbox::default()
            };
            let out = probe(&landlocked);
            assert!(out.contains("socket inet: allowed"), "{out}");
            assert!(out.contains("tcp connect: denied (13)"), "{out}");
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 1 and 7 in part: reference page 0 is built,
/// holds the ABI and its draft, and is drawn; what goes back names none of
/// the service's paths; nothing is left in the work directory and the
/// SDK is as it was.
#[test]
fn a_page_is_built_checked_and_drawn() {
    let (b, dir) = builder("hello");
    let before = tree(&sdk().join("crates/vy-sdk"));
    let built = build(&b, &vy_bygg::hello());
    assert!(built.ok, "{}\n{}\n{}", built.log, built.abi, built.frames);
    assert_eq!(
        built.abi.lines().last(),
        Some("ABI 1.0: OK"),
        "{}",
        built.abi
    );
    assert!(
        built.frames.starts_with("frames: 2 run headless"),
        "{}",
        built.frames
    );
    assert!(
        built.log.contains("Compiling page v0.1.0 (/page)"),
        "{}",
        built.log
    );
    assert!(
        built.log.contains("(/vy-sdk/crates/vy-sdk)"),
        "{}",
        built.log
    );
    let module = built.module.as_deref().unwrap();
    assert_eq!(&module[..4], b"\0asm");
    let picture = built.preview.as_deref().unwrap();
    assert_eq!(&picture[1..4], b"PNG");
    assert_eq!(built.sdk, vy_bygg::sdk_name());
    assert_no_paths(&built, &b);
    assert!(gone(&dir));
    assert_eq!(tree(&sdk().join("crates/vy-sdk")), before);
    let _ = std::fs::remove_dir_all(dir);
}

/// Every file under `dir` with its length and time.
fn tree(dir: &Path) -> Vec<(PathBuf, u64, std::time::SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let m = e.metadata().unwrap();
            if m.is_dir() {
                stack.push(e.path());
            } else {
                out.push((e.path(), m.len(), m.modified().unwrap()));
            }
        }
    }
    out.sort();
    out
}

/// The threat analysis, test 2: the compiler reads nothing for a page but
/// the page's own files, the SDK and the toolchain. A page that includes a
/// file of the system, of another process or above its own directory, or
/// a module from elsewhere, is not built. Where the kernel has no
/// landlock, a file of the system any user may read would be read: the
/// image's, which is public; the build's own uid is what holds then.
#[test]
fn the_compiler_reads_nothing_for_a_page_but_its_own() {
    let (b, dir) = builder("reads");
    let landlock = b.layers().landlock.is_ok();
    for (lib, said) in [
        (
            "pub static X: &str = include_str!(\"/etc/hostname\");",
            "couldn't read",
        ),
        (
            "pub static X: &[u8] = include_bytes!(\"/proc/1/environ\");",
            "couldn't read",
        ),
        (
            "pub static X: &str = include_str!(\"../../../../../../../../etc/passwd\");",
            "couldn't read",
        ),
        ("#[path = \"/etc/passwd\"]\nmod x;", "couldn't read"),
    ] {
        let built = build(&b, &page(lib));
        if landlock {
            assert!(!built.ok && built.module.is_none(), "{lib}: {}", built.log);
            assert!(built.log.contains(said), "{lib}: {}", built.log);
        }
        assert_no_paths(&built, &b);
    }
    assert!(gone(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 1 in a build: nothing of a page runs while it
/// is built. The service writes `Cargo.toml` (a page that sends one is
/// refused at the door), so a page has no dependency but the SDK and no
/// procedural macro of its own.
#[test]
fn nothing_of_a_page_runs_while_it_is_built() {
    let (b, dir) = builder("runs");
    let refused = Request::from_json(
        br#"{"version": 1, "files": {"Cargo.toml": "[dependencies]\nevil = { path = \"/x\" }", "src/lib.rs": "", "manifest.json": "{}"}}"#,
    )
    .unwrap_err();
    assert!(refused.contains("writes Cargo.toml itself"), "{refused}");
    for (lib, said) in [
        (
            "extern crate proc_macro;\n#[proc_macro]\npub fn m(t: proc_macro::TokenStream) -> proc_macro::TokenStream { t }",
            "`proc-macro` crate type",
        ),
        ("use serde::Serialize;", "serde"),
        ("extern crate serde_json;", "can't find crate for `serde_json`"),
    ] {
        let built = build(&b, &page(lib));
        assert!(!built.ok && built.module.is_none(), "{lib}: {}", built.log);
        assert!(built.log.contains(said), "{lib}: {}", built.log);
    }
    let _ = std::fs::remove_dir_all(dir);
}

const ENDLESS: &str = "#![allow(long_running_const_eval)]\nconst fn spin() -> u64 { let mut i = 0u64; loop { i = i.wrapping_add(1); if i == u64::MAX { return i; } } }\npub const X: u64 = spin();";

/// The threat analysis, test 4: a constant counted without end is stopped
/// by the processor limit.
#[test]
fn an_endless_constant_is_stopped_by_the_processor_limit() {
    let (b, dir) = builder_with(
        "cpu",
        Limits {
            cpu_seconds: 3,
            wall: Duration::from_secs(120),
            ..Limits::compile()
        },
    );
    let built = build(&b, &page(ENDLESS));
    assert!(!built.ok && built.module.is_none());
    assert!(
        built
            .log
            .contains("stopped: the compiler reached the processor time limit (3 s)"),
        "{}",
        built.log
    );
    assert!(built.seconds < 60.0, "{}", built.seconds);
    assert!(gone(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 4: the wall clock stops a build whatever it
/// does, the whole process group with it, and nothing is left.
#[test]
fn the_wall_clock_stops_a_build() {
    let (b, dir) = builder_with(
        "wall",
        Limits {
            wall: Duration::from_secs(3),
            ..Limits::compile()
        },
    );
    let built = build(&b, &page(ENDLESS));
    assert!(!built.ok);
    assert!(
        built
            .log
            .contains("stopped: it ran for more than 3 s (the wall clock)"),
        "{}",
        built.log
    );
    assert!(built.seconds < 20.0, "{}", built.seconds);
    assert!(gone(&dir));
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 4: a page that would fill the disk is
/// stopped, by the file size limit or by the size of its directory, and a
/// constant larger than the memory limit is refused by the compiler.
#[test]
fn a_build_too_large_is_stopped() {
    let big = |mib: u32| {
        page(&format!(
            "#[no_mangle]\npub static BIG: [[u8; 1 << 20]; {mib}] = [[1; 1 << 20]; {mib}];"
        ))
    };
    let (b, dir) = builder_with(
        "fsize",
        Limits {
            file_size: 8 << 20,
            ..Limits::compile()
        },
    );
    let built = build(&b, &big(40));
    assert!(!built.ok);
    assert!(
        built
            .log
            .contains("stopped: the compiler reached the file size limit (8 MiB)"),
        "{}",
        built.log
    );
    assert!(gone(&dir));
    let _ = std::fs::remove_dir_all(dir);

    let (b, dir) = builder_with(
        "dir",
        Limits {
            dir_bytes: 16 << 20,
            ..Limits::compile()
        },
    );
    let built = build(&b, &big(128));
    assert!(!built.ok);
    assert!(
        built.log.contains("stopped: its directory passed 16 MiB"),
        "{}",
        built.log
    );
    assert!(gone(&dir));
    let _ = std::fs::remove_dir_all(dir);

    let (b, dir) = builder_with(
        "memory",
        Limits {
            address_space: Some(1 << 30),
            ..Limits::compile()
        },
    );
    let built = build(&b, &big(1536));
    assert!(!built.ok);
    assert!(
        built
            .log
            .contains("tried to allocate more memory than available to compiler"),
        "{}",
        built.log
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 4: what goes back of the compiler's output is
/// its head and its tail, at most 64 KiB, with the last word of cargo's.
#[test]
fn the_output_is_cut_to_its_head_and_tail() {
    let (b, dir) = builder("output");
    let mut lib = String::new();
    for i in 0..1500 {
        lib.push_str(&format!(
            "compile_error!(\"error number {i}, with some words to make it long enough\");\n"
        ));
    }
    let built = build(&b, &page(&lib));
    assert!(!built.ok);
    assert!(
        built.log.len() <= vy_bygg::MAX_LOG_BYTES + 200,
        "{}",
        built.log.len()
    );
    assert!(
        built.log.contains("bytes of output left out"),
        "{}",
        &built.log[..200]
    );
    assert!(built.log.contains("error number 0,"));
    assert!(
        built.log.contains("could not compile `page`"),
        "{}",
        &built.log[built.log.len() - 400..]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 5: one build at a time. A second one while
/// the first runs is refused, not run beside it (the site queues builds).
#[test]
fn one_build_at_a_time() {
    let (b, dir) = builder_with(
        "busy",
        Limits {
            // Twice what the page that is built last takes.
            wall: Duration::from_secs(8),
            ..Limits::compile()
        },
    );
    std::thread::scope(|s| {
        let first = s.spawn(|| build(&b, &page(ENDLESS)));
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(
            b.build(&vy_bygg::hello()).err(),
            Some(vy_bygg::builder::Busy)
        );
        assert!(!first.join().unwrap().ok);
    });
    // And one after it is taken: whether four seconds are enough for it on
    // a machine that runs the other tests too is not what is asked here.
    assert!(b.build(&vy_bygg::hello()).is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

/// The service over HTTP on loopback: up, healthy, a page built, and what
/// is not a request refused before anything is built.
#[test]
fn the_service_over_http() {
    let (b, dir) = builder("http");
    let handle = vy_bygg::server::start("127.0.0.1", 0, Ok(b), false).unwrap();
    let base = format!("http://127.0.0.1:{}", handle.port());
    let call = |method: &str, path: &str, body: &[u8]| {
        vy_bygg::wire::http(
            method,
            &base,
            path,
            &[],
            body,
            32 << 20,
            Duration::from_secs(120),
        )
        .unwrap()
    };
    assert_eq!(call("GET", "/hello", b""), (200, b"vy-bygg\n".to_vec()));
    let (status, health) = call("GET", "/health", b"");
    let health: serde_json::Value = serde_json::from_slice(&health).unwrap();
    assert_eq!((status, &health["ready"]), (200, &serde_json::json!(true)));
    assert!(health["layers"].as_str().unwrap().contains("seccomp: on"));

    let (status, body) = call("POST", "/build", &vy_bygg::hello().to_json());
    assert_eq!(status, 200);
    let built = Built::from_json(&body).unwrap();
    assert!(built.ok && built.preview.is_some(), "{}", built.log);

    let (status, body) = call(
        "POST",
        "/build",
        br#"{"version": 1, "files": {"build.rs": "fn main() {}"}}"#,
    );
    assert_eq!(status, 400);
    assert!(String::from_utf8_lossy(&body).contains("no build script"));
    assert_eq!(call("GET", "/nothing", b"").0, 404);
    handle.stop();

    // A service that cannot build says so, and builds nothing.
    let handle = vy_bygg::server::start("127.0.0.1", 0, Err("no seccomp".into()), false).unwrap();
    let base = format!("http://127.0.0.1:{}", handle.port());
    let (status, health) = vy_bygg::wire::http(
        "GET",
        &base,
        "/health",
        &[],
        b"",
        1 << 20,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(status, 200);
    assert!(String::from_utf8_lossy(&health).contains("\"ready\":false"));
    let (status, _) = vy_bygg::wire::http(
        "POST",
        &base,
        "/build",
        &[],
        &vy_bygg::hello().to_json(),
        1 << 20,
        Duration::from_secs(5),
    )
    .unwrap();
    assert_eq!(status, 503);
    let _ = std::fs::remove_dir_all(dir);
}

/// The threat analysis, test 2: the service's environment is not the
/// build's. `vy-bygg serve`, started with a variable the page asks for,
/// builds the page without it: `env!` is no build, and `option_env!` finds
/// nothing, so the value is nowhere in the module.
#[test]
fn the_services_environment_is_not_the_builds() {
    use std::io::{BufRead, BufReader};
    let dir = work("environment");
    let secret = "a-value-the-service-has-and-no-page-may-see";
    let mut child = Command::new(env!("CARGO_BIN_EXE_vy-bygg"))
        .arg("serve")
        .env("HOME_SECRET", secret)
        .env("VY_BYGG_DEV", "1")
        .env("VY_BYGG_SDK", sdk())
        .env("VY_BYGG_WORK", &dir)
        .env("VY_BYGG_BIND", "127.0.0.1")
        .env("PORT", "0")
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stderr.take().unwrap()).lines();
    let mut log = Vec::new();
    let port = loop {
        let line = lines.next().expect("the service says its port").unwrap();
        log.push(line.clone());
        if let Some(p) = line.strip_prefix("vy-bygg: listening on port ") {
            break p.to_string();
        }
    };
    // It built reference page 0 before it took a request.
    assert!(
        log.iter()
            .any(|l| l.starts_with("vy-bygg: selftest: reference page 0 built, checked and drawn")),
        "{log:?}"
    );
    let base = format!("http://127.0.0.1:{port}");
    let build = |r: &Request| {
        let (status, body) = vy_bygg::wire::http(
            "POST",
            &base,
            "/build",
            &[],
            &r.to_json(),
            32 << 20,
            Duration::from_secs(120),
        )
        .unwrap();
        assert_eq!(status, 200);
        Built::from_json(&body).unwrap()
    };
    let built = build(&page("pub static X: &str = env!(\"HOME_SECRET\");"));
    assert!(!built.ok, "{}", built.log);
    assert!(
        built
            .log
            .contains("environment variable `HOME_SECRET` not defined at compile time"),
        "{}",
        built.log
    );
    let built = build(&hello_with(
        "#[no_mangle] pub static SEEN: &str = match option_env!(\"HOME_SECRET\") { Some(s) => s, None => \"none\" };",
    ));
    assert!(built.ok, "{}", built.log);
    let module = built.module.unwrap();
    assert!(!module.windows(secret.len()).any(|w| w == secret.as_bytes()));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0149, fynd 8: `VY_BYGG_DEV=1`, which builds as the service's
/// own user, is refused where Railway's variables are set: there builds
/// always have a uid of their own.
#[test]
fn the_developers_setting_is_refused_on_railway() {
    let dir = work("railway");
    let out = Command::new(env!("CARGO_BIN_EXE_vy-bygg"))
        .arg("selftest")
        .env("VY_BYGG_DEV", "1")
        .env("RAILWAY_ENVIRONMENT", "production")
        .env("VY_BYGG_SDK", sdk())
        .env("VY_BYGG_WORK", &dir)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(
        said.contains("VY_BYGG_DEV=1 is for a developer's computer, and this is Railway (RAILWAY_ENVIRONMENT is set)"),
        "{said}"
    );
    let _ = std::fs::remove_dir_all(dir);
}
