//! The fuzz corpora on stable Rust (M4): every input under
//! `fuzz/corpus/<target>/` and `fuzz/artifacts/<target>/` goes through the
//! same entry points the cargo-fuzz targets use (`fuzz/src/entry.rs`), so
//! a crash a fuzzer once found, saved as an artifact, fails `cargo test`
//! forever. A deterministic mutation pass over the seeds runs the parsers
//! a few thousand times more on every test run. The parsers are the ones
//! that take bytes from outside: the manifest and its log (SPEC-4.1.3,
//! SPEC-7.6.1), display lists (SPEC-6.1.3), IPC (SPEC-11.2.1), `vy://`
//! addresses (SPEC-7.1.1), PNG (SPEC-6.5.1), the Markdown fallback
//! (SPEC-8.3.1) and DNS answers (SPEC-7.4.5).
//!
//! Here and not in vy-shell, which has all the parsers too, since vy-shell
//! with SPEC.md and CLAUDE.md came to SPEC-12.3.1's 400 000 tokens.
//!
//! `VY_WRITE_FUZZ_SEEDS=1 cargo test -p vy-cli --test fuzz_regressions`
//! writes the generated seeds into `fuzz/corpus/` first.

#[allow(dead_code)]
#[path = "../../../fuzz/src/entry.rs"]
mod entry;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every saved input of a target, corpus first, in name order.
fn inputs(target: &str) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for kind in ["corpus", "artifacts"] {
        let dir = root().join("fuzz").join(kind).join(target);
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file())
            .collect();
        files.sort();
        for p in files {
            let bytes = std::fs::read(&p).unwrap();
            out.push((p, bytes));
        }
    }
    out
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Every corpus and artifact input of every target runs without a panic,
/// and every target has seeds.
#[test]
fn fuzz_corpora_replay() {
    if std::env::var_os("VY_WRITE_FUZZ_SEEDS").is_some() {
        write_seeds();
    }
    for (name, run) in entry::TARGETS {
        let saved = inputs(name);
        assert!(
            !saved.is_empty(),
            "fuzz/corpus/{name} has no seeds (VY_WRITE_FUZZ_SEEDS=1)"
        );
        for (path, bytes) in &saved {
            let r = catch_unwind(AssertUnwindSafe(|| run(bytes)));
            assert!(r.is_ok(), "{name}: {} panics", path.display());
        }
    }
}

/// m4/fix-shell: the tab's sandbox report (`ToShell::Sandbox`, tag 78,
/// SPEC-9.1.3), as Linux sends it whole, with a layer missing, and with
/// the lockdown off: the seeds `write_seeds` writes for it.
fn sandbox_reports() -> Vec<(&'static str, vy_shell::sandbox::Report)> {
    use vy_shell::sandbox::Report;
    let lines = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    vec![
        (
            "sandbox.bin",
            Report {
                layers: lines(&[
                    "inherited descriptors closed",
                    "no_new_privs",
                    "landlock (abi 7)",
                    "seccomp allowlist",
                ]),
                warnings: Vec::new(),
            },
        ),
        (
            "sandbox-partial.bin",
            Report {
                layers: lines(&[
                    "inherited descriptors closed",
                    "no_new_privs",
                    "seccomp allowlist",
                ]),
                warnings: lines(&["landlock: Operation not supported (os error 95)"]),
            },
        ),
        (
            "sandbox-off.bin",
            Report {
                layers: Vec::new(),
                warnings: lines(&["VY_SANDBOX=off"]),
            },
        ),
    ]
}

/// The sandbox report's seeds are in the IPC corpus, byte for byte what
/// the writer makes, so `fuzz_corpora_replay` and the fuzzer start from
/// tag 78; and mutations of them (its lists, counts and line caps) never
/// panic the IPC entry point, which the first-six-seeds pass of
/// `fuzz_mutation_smoke` does not reach.
#[test]
fn fuzz_ipc_corpus_has_the_sandbox_report() {
    use vy_shell::ipc::ToShell;
    let saved = inputs("ipc");
    let mut state = 0x5A4D_B0C5_0078_0078u64;
    for (name, report) in sandbox_reports() {
        let path = root().join("fuzz/corpus/ipc").join(name);
        let seed = &saved
            .iter()
            .find(|(p, _)| *p == path)
            .unwrap_or_else(|| panic!("{} is missing (VY_WRITE_FUZZ_SEEDS=1)", path.display()))
            .1;
        assert_eq!(seed[0], 78, "{name}");
        assert_eq!(
            ToShell::decode(seed).unwrap(),
            ToShell::Sandbox(report),
            "{name}"
        );
        for _ in 0..1000 {
            let m = mutate(seed, &mut state);
            let r = catch_unwind(AssertUnwindSafe(|| entry::ipc(&m)));
            assert!(
                r.is_ok(),
                "ipc: a mutation of {name} panics; input {}",
                hex(&m)
            );
        }
    }
}

/// xorshift64*: the same mutations on every run and machine.
/// m5/polish: the compilation cache's two messages (SPEC-9.4.2): the code
/// the main process offers ahead of a load (`ToTab::CodeCache`, tag 15),
/// with and without code, and the tab's report (`ToShell::Code`, tag 79),
/// compiled and from the cache: the seeds `write_seeds` writes for them.
fn code_messages() -> Vec<(&'static str, u8, Vec<u8>)> {
    use vy_shell::ipc::{ToShell, ToTab};
    let code = b"\x7fELF\x02\x01\x01\x00 not a module, only its shape".to_vec();
    vec![
        (
            "code-cache.bin",
            15,
            ToTab::CodeCache {
                code: Some(code.clone()),
            }
            .encode(),
        ),
        (
            "code-cache-none.bin",
            15,
            ToTab::CodeCache { code: None }.encode(),
        ),
        (
            "code.bin",
            79,
            ToShell::Code {
                cached: false,
                micros: 41_500,
                code,
            }
            .encode(),
        ),
        (
            "code-hit.bin",
            79,
            ToShell::Code {
                cached: true,
                micros: 300,
                code: Vec::new(),
            }
            .encode(),
        ),
    ]
}

/// The compilation cache's seeds are in the IPC corpus, byte for byte
/// what the writer makes, each decodes in its own direction only, and
/// mutations of them (the flags, the length, the size cap) never panic
/// the IPC entry point.
#[test]
fn fuzz_ipc_corpus_has_the_code_cache() {
    use vy_shell::ipc::{ToShell, ToTab};
    let saved = inputs("ipc");
    let mut state = 0x5A4D_B0C5_000F_004Fu64;
    for (name, tag, body) in code_messages() {
        let path = root().join("fuzz/corpus/ipc").join(name);
        let seed = &saved
            .iter()
            .find(|(p, _)| *p == path)
            .unwrap_or_else(|| panic!("{} is missing (VY_WRITE_FUZZ_SEEDS=1)", path.display()))
            .1;
        assert_eq!(seed, &body, "{name}");
        assert_eq!(seed[0], tag, "{name}");
        assert_eq!(
            ToTab::decode(seed).is_ok(),
            tag == 15,
            "{name}: to the tab only"
        );
        assert_eq!(
            ToShell::decode(seed).is_ok(),
            tag == 79,
            "{name}: to the shell only"
        );
        for _ in 0..1000 {
            let m = mutate(seed, &mut state);
            let r = catch_unwind(AssertUnwindSafe(|| entry::ipc(&m)));
            assert!(
                r.is_ok(),
                "ipc: a mutation of {name} panics; input {}",
                hex(&m)
            );
        }
    }
}

fn next(state: &mut u64) -> u64 {
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    state.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// One mutation of `seed`: flip bits, overwrite with an extreme byte,
/// truncate, duplicate a slice, or insert random bytes.
fn mutate(seed: &[u8], state: &mut u64) -> Vec<u8> {
    let mut m = seed.to_vec();
    for _ in 0..1 + next(state) % 4 {
        let at = if m.is_empty() {
            0
        } else {
            (next(state) % m.len() as u64) as usize
        };
        match next(state) % 5 {
            0 if !m.is_empty() => m[at] ^= 1 << (next(state) % 8),
            1 if !m.is_empty() => m[at] = [0x00, 0xFF, 0x7F, 0x80][(next(state) % 4) as usize],
            2 => m.truncate(at),
            3 if !m.is_empty() => {
                let end = (at + 1 + (next(state) % 16) as usize).min(m.len());
                let piece = m[at..end].to_vec();
                m.splice(at..at, piece);
            }
            _ => {
                let n = 1 + next(state) % 8;
                for _ in 0..n {
                    m.insert(at.min(m.len()), next(state) as u8);
                }
            }
        }
    }
    m
}

/// Deterministic mutations of the first seeds of every target: no panic.
/// `VY_FUZZ_SMOKE_ROUNDS` (default 250 per seed) runs more by hand.
#[test]
fn fuzz_mutation_smoke() {
    let rounds: usize = std::env::var("VY_FUZZ_SMOKE_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(250);
    let mut state = std::env::var("VY_FUZZ_SMOKE_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0x9E37_79B9_7F4A_7C15u64);
    for (name, run) in entry::TARGETS {
        for (path, seed) in inputs(name).iter().take(6) {
            for _ in 0..rounds {
                let m = mutate(seed, &mut state);
                let r = catch_unwind(AssertUnwindSafe(|| run(&m)));
                assert!(
                    r.is_ok(),
                    "{name}: a mutation of {} panics; input {}",
                    path.display(),
                    hex(&m)
                );
            }
        }
    }
}

fn write(target: &str, name: &str, bytes: &[u8]) {
    let dir = root().join("fuzz/corpus").join(target);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(name), bytes).unwrap();
}

fn module(name: &str) -> Vec<u8> {
    let p = root().join(format!("target/wasm/{name}.wasm"));
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}; run tools/build_modules.sh", p.display()))
}

/// Seeds from the conformance material: the reference manifests signed
/// with a fixed test key, a packed package, a key log, display lists the
/// reference modules draw, IPC messages, addresses, small PNGs, the
/// fallback texts and DNS answers.
fn write_seeds() {
    use vy_manifest::{Draft, KeyLog, Package, SigningKey};
    let key = SigningKey::from_seed(&[7; 32]);
    let manifests = root().join("conformance/manifests");
    let mut names: Vec<String> = std::fs::read_dir(&manifests)
        .unwrap()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_suffix(".json")
                .map(str::to_string)
        })
        .collect();
    names.sort();
    for name in &names {
        let path = manifests.join(format!("{name}.json"));
        let draft = Draft::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let wasm = module(name);
        let resources = draft.load_resources(Path::new(&manifests)).unwrap();
        let mut m = draft.finish(&wasm, &resources);
        m.sign(&key);
        write("manifest", &format!("{name}.cbor"), &m.encode().unwrap());
        if let Some(text) = &draft.fallback {
            write("markdown", &format!("{name}.md"), text.as_bytes());
        }
        if name == "hello" {
            let p = Package {
                manifest: m.clone(),
                module: wasm.clone(),
                resources: resources.into_iter().map(|r| r.bytes).collect(),
            };
            write("manifest", "hello.vyp", &p.pack().unwrap());
        }
    }
    let mut log = KeyLog::default();
    log.append("exempel.se", key.public(), "2026-11-05");
    log.append(
        "localhost:8080",
        SigningKey::from_seed(&[8; 32]).public(),
        "2026-11-06",
    );
    write("manifest", "log-entry.cbor", &log.entries[0].encode());
    write("manifest", "vy-log.txt", log.text().as_bytes());

    // Sprites (ABI 1.1): the reference page's list, drawn with its sheet,
    // and a list of sprites that lie about their source (SPEC-D.3.4):
    // mutated, they are what the renderer must not trust.
    {
        let wasm = module("sprites");
        let sheet = std::fs::read(root().join("modules/sprites/res/ark.png")).unwrap();
        let options = vy_runtime::Options {
            resources: vec![vy_render::Resource::with_size(sheet, 64, 48)],
            ..vy_runtime::Options::default()
        };
        let mut rt = vy_runtime::Runtime::load(&wasm, &vy_runtime::sha256(&wasm), options).unwrap();
        rt.init(400, 300, 1.0).unwrap();
        write("display_list", "sprites.dl", rt.frame().unwrap());
        let mut dl = vy_dl::DisplayList::new();
        dl.begin().unwrap();
        dl.clip_push(2.0, 2.0, 50.0, 40.0, 6.0).unwrap();
        for (id, src, flags) in [
            (1u16, [0u16, 0, 9, 7], 0u8),
            (1, [8, 6, 1, 1], 3),
            (1, [0, 0, 10, 7], 0),
            (1, [9, 0, 1, 1], 1),
            (1, [0, 0, 0, 0], 2),
            (1, [u16::MAX; 4], 0xFF),
            (2, [0, 0, 9, 7], 0),
            (0, [0, 0, 1, 1], 4),
        ] {
            dl.sprite(1.5, 2.25, 40.0, 30.5, id, src, flags).unwrap();
        }
        dl.sprite(f32::NAN, 0.0, f32::INFINITY, -1.0, 1, [0, 0, 9, 7], 0)
            .unwrap();
        dl.clip_pop().unwrap();
        dl.end().unwrap();
        write("display_list", "sprite-lies.dl", dl.bytes());
    }

    // Display lists as the reference modules draw them, and IPC frames.
    use vy_shell::ipc::{ToShell, ToTab};
    for name in ["hello", "shop", "text", "dashboard"] {
        let wasm = module(name);
        let mut rt = vy_runtime::Runtime::load(
            &wasm,
            &vy_runtime::sha256(&wasm),
            vy_runtime::Options::default(),
        )
        .unwrap();
        rt.init(400, 300, 1.0).unwrap();
        let dl = rt.frame().unwrap().to_vec();
        write("display_list", &format!("{name}.dl"), &dl);
        if name == "hello" {
            let frame = ToShell::Frame {
                display_list: dl,
                styles: Vec::new(),
                wants_more: false,
                over_budget: false,
            };
            write("ipc", "frame.bin", &frame.encode());
        }
    }
    let messages: Vec<(&str, Vec<u8>)> = vec![
        ("tick.bin", ToTab::Tick { clock_ms: 16 }.encode()),
        (
            "event.bin",
            ToTab::Event {
                kind: 3,
                a: 1,
                b: 2,
                c: 1,
                d: 0,
                clock_ms: 32,
            }
            .encode(),
        ),
        (
            "text.bin",
            ToTab::TextInput {
                text: "hej å".into(),
                clock_ms: 48,
            }
            .encode(),
        ),
        (
            "resize.bin",
            ToTab::Resize {
                width: 800,
                height: 600,
                scale: 1.5,
            }
            .encode(),
        ),
        (
            "fetch-response.bin",
            ToTab::FetchResponse {
                id: 1,
                status: 200,
                body: b"{}".to_vec(),
            }
            .encode(),
        ),
        (
            "fetch-request.bin",
            ToShell::FetchRequest {
                id: 1,
                method: 0,
                url: "https://chat.example/api".into(),
                body: Vec::new(),
            }
            .encode(),
        ),
        (
            "navigate.bin",
            ToShell::Navigate {
                url: "vy://exempel.se/".into(),
                replace: false,
            }
            .encode(),
        ),
        (
            "storage.bin",
            ToShell::Storage(vec![(b"k".to_vec(), b"v".to_vec())]).encode(),
        ),
        (
            "log.bin",
            ToShell::Log {
                module: true,
                level: 1,
                message: "init".into(),
            }
            .encode(),
        ),
        ("shutdown.bin", ToTab::Shutdown.encode()),
        // m4/ux: the copy gesture (SPEC-8.2.4), devtools recording, focus.
        ("copy-gesture.bin", ToTab::CopyGesture.encode()),
        ("stop-recording.bin", ToTab::StopRecording.encode()),
        ("focus.bin", ToShell::Focus(Some(-10)).encode()),
    ];
    for (name, bytes) in messages {
        write("ipc", name, &bytes);
    }
    for (name, report) in sandbox_reports() {
        write("ipc", name, &ToShell::Sandbox(report).encode());
    }
    for (name, _, body) in code_messages() {
        write("ipc", name, &body);
    }

    for (i, a) in [
        "vy://exempel.se/",
        "vy://localhost:8080/hello?x=1",
        "vy://[::1]:8443/a/b",
        "vy://EXEMPEL.se:443/sida",
        "https://exempel.se/a/b\n../c?d",
    ]
    .iter()
    .enumerate()
    {
        write("address", &format!("{i}.txt"), a.as_bytes());
    }

    let res = root().join("modules/gallery/res");
    let mut pngs: Vec<PathBuf> = std::fs::read_dir(&res)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "png"))
        .collect();
    pngs.sort_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(u64::MAX));
    for p in pngs.iter().take(2) {
        write(
            "png",
            p.file_name().unwrap().to_str().unwrap(),
            &std::fs::read(p).unwrap(),
        );
    }

    // DNS: an id, then an answer with a v=vy1 record and one with a CNAME.
    let q = vy_proto::dns::build_query(0x1234, "_vy.exempel.se").unwrap();
    let record = vy_manifest::dns_txt_record(&key.public());
    let mut a = q.clone();
    a[2..4].copy_from_slice(&0x8180u16.to_be_bytes());
    a[6..8].copy_from_slice(&1u16.to_be_bytes());
    a.extend_from_slice(&[0xC0, 12, 0, 16, 0, 1, 0, 0, 1, 44]);
    a.extend_from_slice(&((record.len() + 1) as u16).to_be_bytes());
    a.push(record.len() as u8);
    a.extend_from_slice(record.as_bytes());
    let mut seed = vec![0x12, 0x34];
    seed.extend_from_slice(&a);
    write("dns", "txt.bin", &seed);
    let mut nx = q.clone();
    nx[2..4].copy_from_slice(&0x8183u16.to_be_bytes());
    let mut seed = vec![0x12, 0x34];
    seed.extend_from_slice(&nx);
    write("dns", "nxdomain.bin", &seed);
}
