//! Review 0091 (PR #46, docs/reviews/0091-dns-och-provbygge.md): the
//! Windows test build published as the pre-release `provbygge`, and the
//! texts around a failed lookup of `_vy.<host>` (SPEC-7.4.7). The tests
//! here are the reviewer's. A test that is ignored is red on the branch
//! and names its finding; the others hold. Unix only, as `release.rs`:
//! the job's scripts are run under bash, with a `gh` of the test's own
//! that writes down what it is asked and never reaches GitHub.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn read(path: &str) -> String {
    let path = root().join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The lines of a workflow that are not comments.
fn code(workflow: &str) -> String {
    workflow
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The workflow without comments, split where the job `publicera` starts:
/// everything before it, and the job.
fn halves() -> (String, String) {
    let all = code(&read(".github/workflows/windows-prov.yml"));
    let (before, publish) = all
        .split_once("\n  publicera:\n")
        .expect("the job publicera");
    (before.to_string(), publish.to_string())
}

/// The scripts of a job's steps (`run: |` blocks), as bash gets them:
/// the block's lines without the block's indentation.
fn scripts(job: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut lines = job.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() != "run: |" {
            continue;
        }
        let indent = line.len() - line.trim_start().len() + 2;
        let mut script = String::new();
        while let Some(next) = lines.peek() {
            if !next.trim().is_empty() && next.len() - next.trim_start().len() < indent {
                break;
            }
            script.push_str(next.get(indent..).unwrap_or(""));
            script.push('\n');
            lines.next();
        }
        out.push(script);
    }
    out
}

/// A `gh` that writes each call, one per line, into `$FAKE_GH_LOG`, and
/// for `run download` makes the folder the build saves: the client, the
/// Arena launcher and a public key, and the thing `$FAKE_PLANT` names.
const FAKE_GH: &str = r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> "$FAKE_GH_LOG"
if [ "$1 $2" = "run download" ] && [[ "$*" == *"--name VyberWeb-installera "* ]]; then
  printf 'MZ' > VyberWeb-installera.exe
elif [ "$1 $2" = "run download" ]; then
  dir=
  while [ $# -gt 0 ]; do [ "$1" = "--dir" ] && dir=$2; shift; done
  mkdir -p "$dir/arena-sajt"
  printf 'MZ' > "$dir/VyberWeb.exe"
  printf '@echo off\r\n' > "$dir/Spela Arena via servern.cmd"
  printf 'pub' > "$dir/arena-sajt/dev.key.pub"
  case "$FAKE_PLANT" in
    key) printf 'seed' > "$dir/arena-sajt/dev.key" ;;
    accounts) mkdir -p "$dir/vy-id-konton" && printf 'x' > "$dir/vy-id-konton/issuer.key.tmp" ;;
  esac
fi
"#;

const SHA: &str = "0ff4e36c0ffee0ff4e36c0ffee0ff4e36c0ffee0";

struct Ran {
    /// Whether every step ran to its end.
    ok: bool,
    /// The calls of `gh`, one per line.
    calls: Vec<String>,
    dir: PathBuf,
}

/// The job's steps in order, in a fresh folder, as the runner runs them
/// (`bash -eo pipefail`), until one fails.
fn publish(plant: &str) -> Ran {
    let (_, job) = halves();
    let steps = scripts(&job);
    assert_eq!(steps.len(), 2, "two steps with a script");
    let dir = std::env::temp_dir().join(format!(
        "vy-review-0091-publish-{plant}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let work = dir.join("work");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&work).unwrap();
    let gh = bin.join("gh");
    std::fs::write(&gh, FAKE_GH).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let log = dir.join("gh.log");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let bash = |script: &str| {
        Command::new("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
            .current_dir(&work)
            .env("PATH", &path)
            .env("FAKE_GH_LOG", &log)
            .env("FAKE_PLANT", plant)
            .env("GH_TOKEN", "not-a-token")
            .env("GH_CONFIG_DIR", dir.join("gh-config"))
            .env("REPO", "owner/vy")
            .env("ARTIFACT", "vy-windows-prov-ofryst-abi")
            .env("GITHUB_RUN_ID", "1")
            .env("GITHUB_SHA", SHA)
            .output()
            .expect("bash")
    };
    // The gh that answers is the test's: nothing reaches GitHub.
    let which = bash("command -v gh");
    assert_eq!(
        String::from_utf8_lossy(&which.stdout).trim(),
        gh.display().to_string()
    );
    let mut ok = true;
    for script in &steps {
        if !bash(script).status.success() {
            ok = false;
            break;
        }
    }
    let calls = std::fs::read_to_string(&log)
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect();
    Ran {
        ok,
        calls,
        dir: work,
    }
}

/// Finding 5 (it holds; the branch's own test is the weaker one): the
/// job `publicera` as it runs, with a `gh` of the test's own: it
/// downloads the build's folder, zips it with the folder `VyberWeb` at the
/// top (the notes say "i mappen VyberWeb"; it was `Vy` until the owner
/// named the client, 16 December 2026), replaces the zip and the notes of the
/// pre-release `provbygge` (since finding 4; it deleted and made it again
/// before), marked as a pre-release and never the latest, and nothing
/// else; the notes name the commit. A key in the
/// folder, or an ID service's directory, stops the job before any
/// release is touched. Only that job writes, and it reads the run's
/// artifacts and nothing more. The branch's own test reads the text in
/// order; this one also fails when the search finds a key and goes on
/// (`exit 1` gone), when another release is deleted, and when the job
/// is given more rights: three faults the reviewer planted and the
/// branch's test let through.
#[test]
fn review_0091_the_publication_runs_as_written_and_stops_on_a_key() {
    let (before, job) = halves();
    assert!(job.contains("\n    if: github.ref == 'refs/heads/main'\n"));
    assert!(job.contains(
        "\n    permissions:\n      contents: write\n      actions: read\n    concurrency:\n"
    ));
    let (head, prov) = before.split_once("\njobs:\n").unwrap();
    assert!(head.contains("\npermissions:\n  contents: read\n\n"));
    // The jobs that make and try the installer read the run's artifacts.
    assert!(
        !prov.contains(": write"),
        "nothing before the publication writes"
    );

    let ran = publish("none");
    assert!(ran.ok, "{:?}", ran.calls);
    assert_eq!(
        ran.calls,
        [
            "run download 1 --repo owner/vy --name vy-windows-prov-ofryst-abi --dir VyberWeb"
                .to_string(),
            // The installer, which a job before this has run on Windows.
            "run download 1 --repo owner/vy --name VyberWeb-installera --dir .".to_string(),
            // (Since finding 4 the pre-release stays: its zip and notes
            // are replaced. Made when there is none, as the job's last
            // branch says.)
            "release view provbygge --repo owner/vy".to_string(),
            // The zip under the client's new name, and the same zip under
            // the old one, so that an old link still gives today's build
            // (16 December 2026).
            "release upload provbygge VyberWeb-Windows-provbygge.zip Vy-Windows-provbygge.zip \
             VyberWeb-installera.exe --repo owner/vy --clobber"
                .to_string(),
            "release edit provbygge --repo owner/vy --prerelease --latest=false --title VyberWeb – \
             senaste provbygge för Windows --notes-file notes.md"
                .to_string(),
        ]
    );
    let notes = std::fs::read_to_string(ran.dir.join("notes.md")).unwrap();
    assert!(notes.starts_with("Provbygge av VyberWeb för Windows, byggt från main (0ff4e36) den "));
    assert!(notes.ends_with("Mer om vad som finns i mappen står i Instruktioner.txt.\n"));
    let listed = Command::new("zip")
        .args(["-sf", "VyberWeb-Windows-provbygge.zip"])
        .current_dir(&ran.dir)
        .output()
        .expect("zip");
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.contains("VyberWeb/VyberWeb.exe"), "{listed}");
    assert!(
        listed.contains("VyberWeb/Spela Arena via servern.cmd"),
        "{listed}"
    );

    for plant in ["key", "accounts"] {
        let ran = publish(plant);
        assert!(!ran.ok, "{plant}");
        assert_eq!(ran.calls.len(), 1, "{plant}: {:?}", ran.calls);
        assert!(ran.calls[0].starts_with("run download"), "{plant}");
        assert!(
            !ran.dir.join("VyberWeb-Windows-provbygge.zip").exists(),
            "{plant}"
        );
        let _ = std::fs::remove_dir_all(ran.dir.parent().unwrap());
    }
    let _ = std::fs::remove_dir_all(ran.dir.parent().unwrap());
}

/// Finding 3: a push to main while the job `publicera` runs cancels it,
/// for the workflow's `concurrency` cancels whole runs, and the job's own
/// group cannot keep it. Cancelled between `gh release delete` and
/// `gh release create`, the link to the zip answers 404 until the next
/// build of main has finished. The cancelling belongs on the build job.
#[test]
fn review_0091_a_newer_push_does_not_cancel_a_publication_half_done() {
    let (before, _) = halves();
    let (head, prov) = before.split_once("\njobs:\n").unwrap();
    assert!(
        !head.contains("cancel-in-progress: true"),
        "the workflow cancels whole runs, publicera with them"
    );
    assert!(
        prov.contains("cancel-in-progress: true"),
        "an older build is still cancelled"
    );
}

/// Finding 4: each build deletes the pre-release and its tag and makes
/// them anew at another commit. A clone that has fetched the tag once
/// then fails `git fetch --tags` and `git pull --tags` ("would clobber
/// existing tag"), `git describe --tags` says `provbygge` (the default
/// version of `tools/build_docs.sh`), and each build is a new release
/// for those who watch the repository's releases. Kept, with the zip
/// and the notes replaced in it, the link stays the same.
#[test]
fn review_0091_the_pre_release_and_its_tag_stay_and_the_zip_is_replaced() {
    let (_, job) = halves();
    assert!(!job.contains("--cleanup-tag"), "the tag stays");
    assert!(!job.contains("gh release delete"), "the release stays");
}

/// Finding 6: what friends read is true of the build they download. The
/// part for them says to unpack the zip first (a .cmd started from
/// inside the zip in Explorer finds no `VyberWeb.exe` beside it); the
/// file names the ABI Arena needs (its manifest says which) and calls no
/// frozen ABI "under arbete" (SPEC.md's status line says which are); and
/// the release's notes say that the ABI is not frozen, as the artifact's
/// name does, so that nobody takes the build for a release.
#[test]
fn review_0091_the_instructions_for_friends_are_true_today() {
    let text = read("tools/windows_prov/Instruktioner.txt");
    let friends = text
        .split_once("Spela Arena med vänner")
        .and_then(|(_, rest)| rest.split_once("Resten av mappen"))
        .map(|(part, _)| part.to_lowercase())
        .expect("the part for friends");
    assert!(friends.contains("packa upp"), "unpack the zip first");

    let manifest = read("conformance/manifests/arena.json");
    let abi = manifest
        .split_once("\"abi\": \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(abi, _)| abi.to_string())
        .expect("Arena's ABI");
    assert!(
        text.contains(&format!("ABI {abi}")),
        "Arena needs ABI {abi}, the file does not say so"
    );
    let status = read("SPEC.md").lines().nth(2).unwrap_or("").to_string();
    // Sentences end at a full stop or a colon before white space, not at
    // the dot of "1.4".
    let flat = text.replace(['\n', '\r'], " ");
    let mut sentences = Vec::new();
    let mut start = 0;
    for (i, c) in flat.char_indices() {
        let next = flat[i + c.len_utf8()..].chars().next();
        if matches!(c, '.' | ':') && next.is_none_or(char::is_whitespace) {
            sentences.push(&flat[start..i]);
            start = i + 1;
        }
    }
    sentences.push(&flat[start..]);
    for sentence in sentences {
        if !sentence.contains("under arbete") {
            continue;
        }
        for (i, _) in sentence.match_indices("ABI 1.") {
            let version: String = sentence[i + 4..]
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            let version = version.trim_end_matches('.');
            assert!(
                status.contains(&format!("ABI {version} under arbete")),
                "the file says ABI {version} is under work; SPEC.md says it is frozen"
            );
        }
    }

    let (_, job) = halves();
    let notes = scripts(&job).pop().unwrap();
    assert!(
        notes.contains("ABI"),
        "the notes do not say that the ABI is not frozen"
    );
}

/// Finding 7: what still says that a failed lookup asks nothing. The
/// threat analysis's rule, its point 4 and its table of tests say so
/// above the section that changes it; the field `unconfirmed` of
/// `Fetched` and `unconfirmed_grants` in the policy say "no record".
#[test]
fn review_0091_no_text_still_says_a_failed_lookup_asks_nothing() {
    let analysis = read("docs/reviews/hotanalys-obekraftad-nyckel.md");
    let (rule, _) = analysis
        .split_once("## Ändring den 14 december 2026")
        .expect("the section of the change");
    for said in [
        "eller ett uppslag som misslyckas, räcker inte",
        "Ett uppslag som misslyckas ger heller ingen fråga",
        "ett misslyckat uppslag, en pinnad origin",
    ] {
        assert!(!rule.contains(said), "the analysis still says: {said}");
    }
    let fetch = read("crates/vy-proto/src/fetch.rs");
    assert!(
        !fetch.contains("/// A first visit restricted only because DNS has no record for the"),
        "Fetched::unconfirmed"
    );
    let policy = read("crates/vy-manifest/src/policy.rs");
    assert!(
        !policy.contains("which key that is, and that DNS\n    /// has no record for it"),
        "unconfirmed_grants"
    );
}
