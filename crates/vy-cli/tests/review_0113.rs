//! Granskning 0113 (Brev på main, PR #68): the Windows test build's start
//! files and the release workflow, as `docs/reviews/0113-brev-pa-main.md`
//! asks about them. All five hold: among them the one for fynd 1, mended
//! by beslut 36, and the one for fynd 7, mended in the documents.

use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    let p = root().join(path);
    std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The start files of the Windows test build.
fn start_files() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root().join("tools/windows_prov"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".cmd"))
        .collect();
    names.sort();
    names
}

/// What a start file sets with `set "NAME=value"`.
fn set(cmd: &str, name: &str) -> Option<String> {
    let prefix = format!("set \"{name}=");
    cmd.lines()
        .map(str::trim_end)
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .map(|v| v.trim_end_matches('"').to_string())
}

/// The host of the `vy://` address a start file opens, and the line.
fn opened(cmd: &str) -> (String, &str) {
    let line = cmd
        .lines()
        .find(|l| l.contains("VyberWeb.exe\" \"vy://"))
        .expect("the line that opens a page");
    let (_, rest) = line.split_once("\"vy://").unwrap();
    let (host, _) = rest.split_once('/').unwrap();
    (host.to_string(), line)
}

/// Uppdraget, fråga 4. The release workflow's step that refuses an ABI
/// under work, run as the runner runs it against three versions of
/// SPEC.md's status line: as it is (1.6, 1.7 and, since steg 2 of Brev,
/// 1.8 under work), with 1.6 frozen and bilaga J and K still under work,
/// and with all of them frozen. Only the last one is released; every later
/// job needs the step's job.
/// The step runs in bash on release.yml's Linux runner, and so does this
/// test: on Windows `bash` may be another program, or none (the platform
/// job refused all four runs).
#[cfg(unix)]
#[test]
fn review_0113_no_client_is_released_while_bilaga_j_is_under_work() {
    let release = read(".github/workflows/release.yml");
    let (_, step) = release
        .split_once("- name: No release of an ABI that is not frozen\n")
        .expect("the step");
    let (_, run) = step.split_once("run: |\n").unwrap();
    let script: String = run
        .lines()
        .take_while(|l| l.starts_with("          ") || l.trim().is_empty())
        .map(|l| format!("{}\n", l.trim_start()))
        .collect();
    assert!(script.contains("exit 1"), "{script}");

    let spec = read("SPEC.md");
    let status = spec.lines().nth(2).unwrap();
    assert!(
        status.contains("ABI 1.7 under arbete (bilaga J)"),
        "{status}"
    );
    let i_frozen = spec.replacen(
        "ABI 1.6 under arbete (bilaga I)",
        "ABI 1.6 fryst sedan v0.9.0 (SPEC-I.1.2 gäller)",
        1,
    );
    assert_ne!(i_frozen, spec);
    let both_frozen = i_frozen
        .replacen(
            "ABI 1.7 under arbete (bilaga J)",
            "ABI 1.7 fryst sedan v0.9.0 (SPEC-J.1.2 gäller)",
            1,
        )
        .replacen(
            "ABI 1.8 under arbete (bilaga K)",
            "ABI 1.8 fryst sedan v0.9.0 (SPEC-K.1.2 gäller)",
            1,
        )
        // And ABI 1.9 (bilaga L, the 3D layer's studio graphics), under
        // work too: frozen with the others for this case.
        .replacen(
            "ABI 1.9 under arbete (bilaga L)",
            "ABI 1.9 fryst sedan v0.9.0 (SPEC-L.1.2 gäller)",
            1,
        )
        // And ABI 1.10 (bilaga M, the sound list).
        .replacen(
            "ABI 1.10 under arbete (bilaga M)",
            "ABI 1.10 fryst sedan v0.9.0 (SPEC-M.1.2 gäller)",
            1,
        );
    assert!(!both_frozen.contains("under arbete"), "every one frozen");

    let dir = std::env::temp_dir().join(format!("vy-review-0113-release-{}", std::process::id()));
    let mut refused = Vec::new();
    for (text, dry) in [
        (&spec, "false"),
        (&i_frozen, "false"),
        (&both_frozen, "false"),
        (&spec, "true"),
    ] {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SPEC.md"), text).unwrap();
        let ran = Command::new("bash")
            .args(["-eo", "pipefail", "-c", &script])
            .current_dir(&dir)
            .env("DRY_RUN", dry)
            .output()
            .expect("bash");
        refused.push(!ran.status.success());
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        refused,
        [true, true, false, false],
        "refused: as it is, with 1.6 frozen, with both frozen, a rehearsal"
    );
    let needs = |job: &str| {
        let (_, rest) = release.split_once(&format!("\n  {job}:\n")).unwrap();
        rest.lines()
            .find(|l| l.contains("needs:"))
            .unwrap()
            .to_string()
    };
    assert!(needs("binaries").contains("version"));
    assert!(needs("sums").contains("binaries"));
    assert!(needs("release").contains("sums"));
}

/// Uppdraget, fråga 3. Every start file goes into the folder and is
/// checked for CRLF there, and git checks the folder out with CRLF.
#[test]
fn review_0113_every_start_file_is_shipped_and_checked_for_crlf() {
    let workflow = read(".github/workflows/windows-prov.yml");
    let (_, folder) = workflow.split_once("- name: The folder\n").unwrap();
    let (copied, rest) = folder
        .split_once("tools/windows_prov/Instruktioner.txt stage/\n")
        .unwrap();
    let (_, checked) = rest.split_once("for cmd in ").unwrap();
    let (checked, _) = checked.split_once("; do").unwrap();
    let files = start_files();
    assert!(files.iter().any(|f| f == "Brev - person 1.cmd"));
    for name in &files {
        assert!(
            copied.contains(&format!("\"tools/windows_prov/{name}\"")),
            "{name} is not copied into the folder"
        );
        assert!(
            checked.contains(&format!("\"{name}\"")),
            "{name} is not checked for CRLF"
        );
    }
    assert!(read(".gitattributes")
        .lines()
        .any(|l| l == "tools/windows_prov/* text eol=crlf"));
}

/// Uppdraget, fråga 3. The files that open a page from the public server
/// fill in that server as the ID service (`VY_ID_SERVICE`, which the
/// client puts in the login form and nowhere else), and Brev's two give
/// each person a folder of their own for the client's data
/// (`VY_DATA_DIR`), set before the client starts.
#[test]
fn review_0113_the_start_files_set_what_they_say() {
    let mut data = Vec::new();
    for name in [
        "Brev - person 1.cmd",
        "Brev - person 2.cmd",
        "Spela Arena via servern.cmd",
        "Spela Tassar via servern.cmd",
    ] {
        let cmd = read(&format!("tools/windows_prov/{name}"));
        let (host, line) = opened(&cmd);
        assert_eq!(
            set(&cmd, "VY_ID_SERVICE").as_deref(),
            Some(host.as_str()),
            "{name}"
        );
        let at = |s: &str| cmd.find(s).unwrap();
        assert!(at("set \"VY_ID_SERVICE=") < at(line), "{name}");
        if name.starts_with("Brev") {
            let dir = set(&cmd, "VY_DATA_DIR").expect("a folder of its own");
            assert!(dir.starts_with("%~dp0"), "{name}: {dir}");
            assert!(at("set \"VY_DATA_DIR=") < at(line), "{name}");
            data.push(dir);
        } else {
            assert_eq!(set(&cmd, "VY_DATA_DIR"), None, "{name}");
        }
    }
    assert_ne!(data[0], data[1], "two people, two folders");
}

/// Fynd 1. Until beslut 36 SPEC-J.2.1 never granted `messaging` to a page
/// that SPEC-7.4.7 applies to: one whose host has no `_vy.<host>` record.
/// A host under `up.railway.app` cannot have one (vy-serve says so when it
/// starts there), so Brev from the public server opened and could never
/// connect, and the start files told steps that never came. As long as
/// SPEC-J.2.1 says so, the start files must open Brev where the record can
/// be, or from a server on the same machine, where none is needed
/// (SPEC-7.4.5). Since `33dd9b1` it does not, and this holds.
#[test]
fn review_0113_brev_opens_where_messaging_can_be_granted() {
    let spec = read("SPEC.md");
    let j_2_1 = spec
        .lines()
        .find(|l| l.starts_with("- **[SPEC-J.2.1]**"))
        .unwrap();
    let never = j_2_1.contains("inte heller för en sida som SPEC-7.4.7");
    let serve = read("crates/vy-serve/src/main.rs");
    assert!(serve.contains("host.ends_with(\".up.railway.app\")"));
    for name in ["Brev - person 1.cmd", "Brev - person 2.cmd"] {
        let cmd = read(&format!("tools/windows_prov/{name}"));
        let (host, _) = opened(&cmd);
        let local = host.starts_with("127.0.0.1") || host.starts_with("localhost");
        let no_record = host.ends_with(".up.railway.app");
        assert!(
            !never || local || !no_record,
            "{name} opens Brev at {host}, which can have no _vy record, and SPEC-J.2.1 never grants messaging there"
        );
    }
}

/// Fynd 7 (9ecc1a4). SPEC-12.3.1's cap, as SPEC.md gives it in MB, is the
/// one the size test and release.yml hold, in bytes; and no document of
/// how the client is built and released gives the old cap as the rule.
#[test]
fn review_0113_the_size_cap_is_the_same_everywhere() {
    let spec = read("SPEC.md");
    let line = spec
        .lines()
        .find(|l| l.starts_with("- **[SPEC-12.3.1]**"))
        .unwrap();
    let (_, rest) = line.split_once("högst ").unwrap();
    let (mb, _) = rest.split_once(" MB").unwrap();
    let cap: u64 = mb.parse::<u64>().unwrap() * 1_000_000;
    let bench = read("crates/vy-cli/src/bench_tests.rs");
    let (_, rest) = bench.split_once("const CLIENT_MAX_BYTES: u64 = ").unwrap();
    let (n, _) = rest.split_once(';').unwrap();
    assert_eq!(n.replace('_', "").parse::<u64>().unwrap(), cap);
    let release = read(".github/workflows/release.yml");
    let gt: Vec<&str> = release
        .split("[ \"$size\" -gt ")
        .skip(1)
        .map(|r| r.split(' ').next().unwrap())
        .collect();
    assert_eq!(gt.len(), 2);
    for n in gt {
        assert_eq!(n.parse::<u64>().unwrap(), cap);
    }
    let spaced = |n: u64| format!("{} {:03} {:03}", n / 1_000_000, n / 1000 % 1000, n % 1000);
    let old = 25_000_000;
    for path in [
        "docs/RELEASING.md",
        "docs/MAC.md",
        ".github/workflows/ci.yml",
    ] {
        let text = read(path);
        for said in [
            spaced(old),
            old.to_string(),
            "SPEC-12.3.1:s 25 MB".to_string(),
        ] {
            assert!(
                !text.contains(&said),
                "{path} says {said:?}; the cap is {cap}"
            );
        }
    }
}
