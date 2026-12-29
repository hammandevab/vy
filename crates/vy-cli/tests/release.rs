//! The release as `.github/workflows/release.yml` and the scripts under
//! `tools/` make it (SPEC-9.7.1, docs/RELEASING.md): what can be checked
//! of them without a runner. Unix only: the scripts are run under bash.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn run(what: &str, command: &mut Command) -> String {
    let out = command.output().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!(
        out.status.success(),
        "{what}: {}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

/// SPEC-9.7.1 (granskning 0012:1): the flags `tools/repro_env.sh` and
/// `tools/build_release.sh` hand to cargo through the environment hold
/// `/Brepro` and the targets of the path remapping, `/vy`, `/cargo` and
/// `/target`. Git Bash on Windows rewrites such values into paths under
/// its own directory on the way to a native program unless the variable
/// is listed in `MSYS2_ENV_CONV_EXCL`; the script lists the two it sets
/// flags in, after whatever was listed already.
#[test]
fn spec_9_7_1_the_build_flags_are_kept_from_git_bash() {
    let sourced = |listed: Option<&str>| -> Vec<String> {
        let mut bash = Command::new("bash");
        bash.arg("-c")
            .arg(". tools/repro_env.sh && printf '%s\\n%s' \"$MSYS2_ENV_CONV_EXCL\" \"$CARGO_ENCODED_RUSTFLAGS\"")
            .env_remove("MSYS2_ENV_CONV_EXCL")
            .env_remove("CARGO_ENCODED_RUSTFLAGS")
            .env_remove("RUSTFLAGS")
            .current_dir(root());
        if let Some(listed) = listed {
            bash.env("MSYS2_ENV_CONV_EXCL", listed);
        }
        let out = run("tools/repro_env.sh", &mut bash);
        out.lines().map(str::to_string).collect()
    };
    let out = sourced(None);
    let excluded: Vec<&str> = out[0].split(';').collect();
    assert_eq!(excluded, ["CARGO_ENCODED_RUSTFLAGS", "CFLAGS"]);
    // What the exclusion is for: values that begin a path at `/`.
    assert!(
        out[1].contains("=/vy") && out[1].contains("=/cargo"),
        "{}",
        out[1]
    );
    let release = std::fs::read_to_string(root().join("tools/build_release.sh")).unwrap();
    assert!(release.contains("-Clink-arg=/Brepro") && release.contains(". tools/repro_env.sh"));
    assert_eq!(
        sourced(Some("MY_VAR;OTHER"))[0],
        "MY_VAR;OTHER;CARGO_ENCODED_RUSTFLAGS;CFLAGS",
        "what was listed stays listed"
    );
}

/// A workflow under `.github/workflows/`, as text.
fn workflow(name: &str) -> String {
    let path = root().join(".github/workflows").join(name);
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

/// The names of a workflow's jobs, in order: the keys two spaces in
/// after the line `jobs:`.
fn jobs(workflow: &str) -> Vec<&str> {
    let (_, after) = workflow.split_once("\njobs:\n").expect("a jobs: key");
    after
        .lines()
        .filter(|l| l.starts_with("  ") && !l.starts_with("   ") && !l.starts_with("  #"))
        .filter_map(|l| l.trim().strip_suffix(':'))
        .collect()
}

/// The text of job `name`: from its key to the next job's.
fn job<'a>(workflow: &'a str, name: &str) -> &'a str {
    let start = workflow
        .find(&format!("\n  {name}:\n"))
        .unwrap_or_else(|| panic!("no job {name}"));
    let body = &workflow[start + 1..];
    let end = body
        .match_indices("\n  ")
        .map(|(i, _)| i + 1)
        .find(|i| {
            let line = body[*i..].lines().next().unwrap_or("");
            *i > 0 && !line.starts_with("   ") && !line.starts_with("  #") && line.ends_with(':')
        })
        .unwrap_or(body.len());
    &body[..end]
}

/// The steps of a job: each from its `      - ` to the next.
fn steps(job: &str) -> Vec<&str> {
    let mut starts: Vec<usize> = job
        .match_indices("\n      - ")
        .map(|(i, _)| i + 1)
        .collect();
    starts.push(job.len());
    starts.windows(2).map(|w| &job[w[0]..w[1]]).collect()
}

/// SPEC-12.3.1, SPEC-9.7.1 (granskning 0012:2): the size cap stops a
/// release on the day it is made, and the binaries of two platforms had
/// never been built by the workflow. A manual run with `dry_run` is the
/// rehearsal: it builds, measures, sums and writes the recipe as a
/// release does, and skips the one job that publishes.
#[test]
fn spec_12_3_1_a_release_can_be_rehearsed() {
    let release = workflow("release.yml");
    let text = code(&release);
    let (_, inputs) = text
        .split_once("  workflow_dispatch:\n    inputs:\n")
        .unwrap();
    let inputs = inputs.split_once("\n\n").unwrap().0;
    let (_, dry_run) = inputs
        .split_once("      dry_run:\n")
        .expect("a dry_run input");
    assert!(dry_run.contains("type: boolean") && dry_run.contains("default: false"));

    assert_eq!(
        jobs(&text)[..5],
        ["version", "binaries", "site", "sums", "release"]
    );
    // Only the release itself is left out of a rehearsal.
    for name in jobs(&text) {
        let job = job(&text, name);
        let skipped = job.contains("if: ${{ !inputs.dry_run }}");
        assert_eq!(skipped, name == "release", "{name}");
    }
    // The size check and the sums are in jobs a rehearsal runs.
    assert!(job(&text, "binaries").contains("over SPEC-12.3.1's 30000000"));
    let sums = job(&text, "sums");
    assert!(sums.contains("needs: [version, binaries, site]"));
    assert!(sums.contains("> SHA256SUMS") && sums.contains("> BUILD.md"));
    assert!(sums.contains("name: vy-sums"), "kept as an artifact");
    // The release publishes what that job made and makes nothing itself.
    let publish = job(&text, "release");
    assert!(publish.contains("needs: [version, sums]"));
    let steps = steps(publish);
    assert_eq!(steps.len(), 2, "download and publish");
    assert!(steps[0].contains("actions/download-artifact@"));
    assert!(steps[1].contains("softprops/action-gh-release@"));
    for file in ["dist/*.zip", "dist/SHA256SUMS", "dist/BUILD.md"] {
        assert!(steps[1].contains(file), "{file}");
    }
}

/// SPEC-9.7.1 (granskning 0012:3): `vy-dev new` pins a new project's SDK
/// to the commit that `vy-dev` was built from (`VY_BUILD_COMMIT`, which
/// tools/build_release.sh sets through tools/repro_env.sh), which nothing
/// shows can be fetched until it is on GitHub. The last job of the
/// workflow does what someone outside does with the released `vy-dev`: a
/// new project in an empty directory, without `--sdk`, built. It fails
/// when the commit cannot be fetched or the page does not build, after a
/// release and in a dry run alike, for the commit of a dry run is on
/// GitHub too.
#[test]
fn spec_9_7_1_a_release_ends_with_a_new_project_built() {
    let release = workflow("release.yml");
    let text = code(&release);
    assert_eq!(jobs(&text).last(), Some(&"smoke"));
    let smoke = job(&text, "smoke");
    // After the release exists; and in a dry run, where that job is
    // skipped, all the same.
    assert!(smoke.contains("needs: [version, sums, release]"));
    assert!(smoke.contains(
        "if: ${{ !cancelled() && needs.sums.result == 'success' && (inputs.dry_run || needs.release.result == 'success') }}"
    ));
    // The released binary, not one built here.
    assert!(smoke.contains("name: vy-x86_64-unknown-linux-gnu"));
    assert!(!smoke.contains("cargo build") && !smoke.contains("cargo run"));
    let steps = steps(smoke);
    let run = steps.last().unwrap();
    assert!(!run.contains("--sdk"), "the pin is what is tried");
    assert!(!run.contains("DRY_RUN"), "the same in a dry run");
    let new = run
        .find("\"$vy_dev\" new \"$project\"\n")
        .expect("a new project");
    let pinned = run
        .find("rev = \\\"$GITHUB_SHA\\\"")
        .expect("pinned to this run's commit");
    let built = run
        .find("\"$vy_dev\" build \"$project\"")
        .expect("and built");
    assert!(new < pinned && pinned < built);
    // The release's `vy-dev` knows its commit: the binaries are built by
    // tools/build_release.sh, which sources tools/repro_env.sh, which sets
    // the commit's whole id; and that is what `vy-dev new` pins.
    let binaries = job(&text, "binaries");
    assert!(binaries.contains("tools/build_release.sh \"$TARGET\" stage"));
    let build = std::fs::read_to_string(root().join("tools/build_release.sh")).unwrap();
    assert!(build.contains(". tools/repro_env.sh"));
    let repro = std::fs::read_to_string(root().join("tools/repro_env.sh")).unwrap();
    assert!(repro.contains("VY_BUILD_COMMIT=$(git rev-parse HEAD 2> /dev/null || true)"));
    let scaffold = std::fs::read_to_string(root().join("crates/vy-dev/src/scaffold.rs")).unwrap();
    assert!(scaffold.contains("option_env!(\"VY_BUILD_COMMIT\")"));
    assert!(scaffold.contains("rev = \\\"{c}\\\""));
    // A `vy-dev` without its commit pins the tag of its version, which the
    // first job requires the tag to be.
    assert!(scaffold.contains("tag = \\\"{SDK_TAG}\\\""));
    assert!(job(&text, "version").contains("[workspace.package] version in Cargo.toml"));
}

/// SPEC-9.7.1 (granskning 0012:4): the workflows hold no more rights than
/// they use. Every job reads the repository and only `release` writes to
/// it; and the package signing key is in the environment of one step,
/// which compiles nothing: the tools and the modules are built by the
/// step before it, so no dependency's build script runs with the key.
#[test]
fn spec_9_7_1_the_release_gives_rights_and_the_key_only_where_used() {
    let release = workflow("release.yml");
    let text = code(&release);
    let (head, _) = text.split_once("\njobs:\n").unwrap();
    assert!(head.contains("\npermissions:\n  contents: read\n"));
    for name in jobs(&text) {
        let writes = job(&text, name).contains("contents: write");
        assert_eq!(writes, name == "release", "{name}");
    }
    let ci = code(&workflow("ci.yml"));
    let (head, _) = ci.split_once("\njobs:\n").unwrap();
    assert!(head.contains("\npermissions:\n  contents: read\n"));
    assert!(!ci.contains("contents: write") && !ci.contains("secrets."));
    // The nightly fuzzing reads the repository and nothing more
    // (granskning 0016:6).
    let fuzz = code(&workflow("fuzz.yml"));
    assert!(fuzz.contains("\npermissions:\n  contents: read\n"));
    assert!(!fuzz.contains("contents: write") && !fuzz.contains("secrets."));

    let site = job(&text, "site");
    let steps = steps(site);
    let with_key: Vec<usize> = (0..steps.len())
        .filter(|i| steps[*i].contains("secrets.VY_KEY"))
        .collect();
    assert_eq!(with_key.len(), 1, "one step holds the key");
    let sign = steps[with_key[0]];
    assert!(sign.contains("VY_SITE_PREBUILT: 1"));
    assert!(!sign.contains("cargo ") && !sign.contains("build_modules"));
    let build = steps[with_key[0] - 1];
    assert!(build.contains("cargo build --release --locked -p vy-publish -p vy-cli"));
    assert!(build.contains("tools/build_modules.sh"));
    assert!(!build.contains("VY_KEY"));
    // The script compiles nothing when told that everything is built.
    let script = std::fs::read_to_string(root().join("tools/publish_site.sh")).unwrap();
    let (_, prebuilt) = script
        .split_once("if [ \"${VY_SITE_PREBUILT:-}\" = 1 ]; then\n")
        .expect("a prebuilt branch");
    let (prebuilt, rest) = prebuilt.split_once("\nelse\n").unwrap();
    assert!(!prebuilt.contains("cargo") && !prebuilt.contains("build_modules"));
    let (built_here, _) = rest.split_once("\nfi\n").unwrap();
    assert!(built_here.contains("cargo build") && built_here.contains("tools/build_modules.sh"));

    // What is signed is built from the checkout alone: the jobs that
    // build the binaries and the site restore no cache, which a run on
    // `main` could have left. And every action, in every workflow, is the
    // commit it was read at, not a tag that can be moved (granskning
    // 0016:3).
    for name in ["binaries", "site"] {
        assert!(!job(&text, name).contains("rust-cache"), "{name}");
    }
    let mut files = vec![
        ".github/workflows/ci.yml".to_owned(),
        ".github/workflows/fuzz.yml".to_owned(),
        ".github/workflows/release.yml".to_owned(),
    ];
    for entry in std::fs::read_dir(root().join(".github/actions")).unwrap() {
        let action = entry.unwrap().path().join("action.yml");
        let action = action.strip_prefix(root()).unwrap().to_owned();
        files.push(action.to_string_lossy().into_owned());
    }
    let mut checked = 0;
    for file in &files {
        let text = code(&std::fs::read_to_string(root().join(file)).unwrap());
        for line in text.lines() {
            let Some((_, what)) = line.split_once("uses: ") else {
                continue;
            };
            let what = what.trim();
            let pinned = what.starts_with("./")
                || what.split_once('@').is_some_and(|(_, at)| {
                    let commit = at.split_whitespace().next().unwrap_or("");
                    commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit())
                });
            assert!(pinned, "{file}: {what}");
            checked += 1;
        }
    }
    assert!(checked >= 25, "{checked} actions checked");
}

/// A site holds the pages a released client opens: every draft but
/// Studio, since v0.4.0 those for ABI 1.1 too (SPEC-D.1.2), since
/// v0.5.0 those for ABI 1.2 (SPEC-E.1.2), since v0.6.0 Arena, which
/// sounds, for ABI 1.3 (SPEC-F.1.2), and since v0.7.0 Intyg, which asks
/// who the user is, for ABI 1.4 (SPEC-G.1.2), and since v0.8.0 Arena
/// again, which draws with light and glass, for ABI 1.5 (SPEC-H.1.2).
/// ABI 1.6 and 1.7 are under work. `tools/publish_site.sh` leaves out a draft that
/// needs an ABI no released client has unless `VY_SITE_AHEAD` names it,
/// and refuses a name that is not such a draft before it builds anything;
/// today that is Arena, which draws with the shadow in corners, relief
/// and the picture's colour (ABI 1.6) and which the public server's image
/// names; and Brev, which has letters sealed by the client (ABI 1.7). (How a
/// page ahead of its release is published is tried in
/// `the_site_script_publishes_what_it_lists`.)
#[test]
fn a_site_holds_the_pages_a_released_client_opens() {
    let list = |ahead: Option<&str>| {
        let mut bash = Command::new("bash");
        bash.args(["tools/publish_site.sh", "--list"])
            .env_remove("VY_SITE_AHEAD")
            .current_dir(root());
        if let Some(ahead) = ahead {
            bash.env("VY_SITE_AHEAD", ahead);
        }
        let out = bash.output().unwrap();
        let names: Vec<String> = String::from_utf8(out.stdout)
            .unwrap()
            .lines()
            .map(str::to_string)
            .collect();
        (
            out.status.success(),
            names,
            String::from_utf8(out.stderr).unwrap(),
        )
    };
    // The drafts, by the ABI they need.
    let (mut first, mut second, mut fourth, mut ahead) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for entry in std::fs::read_dir(root().join("conformance/manifests")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let draft = std::fs::read_to_string(&path).unwrap();
        if name == "studio" {
            continue;
        }
        if draft.contains("\"abi\": \"1.0\"") {
            first.push(name);
        } else if draft.contains("\"abi\": \"1.1\"") {
            second.push(name);
        } else if draft.contains("\"abi\": \"1.4\"") {
            // No draft is for 1.2, 1.3 or 1.5 alone any more: Arena, the
            // page they came with, draws with ABI 1.6 since motor 2.
            fourth.push(name);
        } else {
            assert!(
                ["1.6", "1.7", "1.8", "1.9", "1.10"]
                    .iter()
                    .any(|v| draft.contains(&format!("\"abi\": \"{v}\""))),
                "{name}"
            );
            ahead.push(name);
        }
    }
    second.sort();
    fourth.sort();
    assert_eq!(first.len(), 20, "{first:?}");
    assert_eq!(second, ["hopp3d", "hoppsprite", "sprites", "tassar"]);
    fourth.sort();
    // Koppla (docs/webb/W4.md, step C) pairs a browser with the account
    // from a released client: id_sign of ABI 1.4 is all it needs. Publicera,
    // the site's page for publishing keys (docs/bygg/README.md), too.
    assert_eq!(fourth, ["intyg", "koppla", "publicera"]);
    // Arena needs ABI 1.6, which no released client has: it is on the
    // public server ahead of its release (the Dockerfile below names it),
    // where the owner plays it with a test build of the client.
    // Brev needs ABI 1.8, under work too (SPEC appendix J and K), and
    // Däcket, Djupet, Hamnen and Ängen ABI 1.9 (SPEC appendix L), and
    // Ljud i rymden and Kullen ABI 1.10 (SPEC appendix M).
    ahead.sort();
    assert_eq!(
        ahead,
        ["angen", "arena", "brev", "dacket", "djupet", "hamnen", "kulle", "ljud"]
    );
    // The fallback of a page ahead of its release says that no client for
    // it is released, and no other does (granskning 0079, fynd 2;
    // docs/RELEASING.md).
    for entry in std::fs::read_dir(root().join("conformance/manifests")).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        let draft = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            draft.contains("ingen sådan klient är släppt än"),
            ahead.contains(&name),
            "{}: the fallback and the release",
            path.display()
        );
    }
    // The client has ABI 1.10; 1.6 to 1.10 are under work (SPEC appendix I
    // to M): no client with them is released, and a page for one joins the
    // site with the release that freezes it.
    assert_eq!(
        (vy_abi::ABI_MAJOR, vy_abi::ABI_MINOR),
        (1, 10),
        "a client with a newer ABI: its pages join the site with its release"
    );
    assert!(
        std::fs::read_to_string(root().join("tools/publish_site.sh"))
            .unwrap()
            .contains("\nreleased=\" 1.0 1.1 1.2 1.3 1.4 1.5 \"\n"),
        "the site's released versions"
    );
    let mut all = [first, second, fourth].concat();
    all.sort();

    let (ok, names, said) = list(None);
    assert!(ok, "{said}");
    assert_eq!(names, all, "a site holds what a released client opens");
    assert!(
        said.contains("not on the site: arena needs ABI 1.6")
            && said.contains("not on the site: brev needs ABI 1.8"),
        "{said}"
    );
    // Named, Arena is on it too, and Brev.
    let (ok, names, said) = list(Some("arena"));
    assert!(ok, "{said}");
    let mut with_arena = [all.clone(), vec!["arena".to_string()]].concat();
    with_arena.sort();
    assert_eq!(names, with_arena);
    let (ok, names, said) = list(Some("arena brev"));
    assert!(ok, "{said}");
    let mut with_both = [with_arena.clone(), vec!["brev".to_string()]].concat();
    with_both.sort();
    assert_eq!(names, with_both);

    // No other name is taken: not one of the pages for 1.1 or 1.4, not a
    // misspelt one, not a page every client opens and not the one that is
    // only run locally.
    for wrong in [
        "tassar",
        "arena intyg",
        "intyg",
        "tasar",
        "hello",
        "studio",
        "hopp3d hello",
    ] {
        let (ok, _, said) = list(Some(wrong));
        assert!(!ok, "VY_SITE_AHEAD={wrong} was taken");
        assert!(
            said.contains("error: VY_SITE_AHEAD names"),
            "{wrong}: {said}"
        );
    }
    // And before anything is built.
    let script = std::fs::read_to_string(root().join("tools/publish_site.sh")).unwrap();
    let (before, _) = script.split_once("cargo build").unwrap();
    assert!(
        before.contains("\nnames=$(site_names)\n"),
        "the names are not read before the builds"
    );

    // A preview is taken when the page's world is built, at the frame a
    // conformance case of the page draws, and not at the first: Tassar's
    // at 24 and Hopp 3D's at the 1000 its cases run at most.
    let cases = std::fs::read_to_string(root().join("conformance/cases.toml")).unwrap();
    for (page, case, frames) in [
        ("tassar", "tassar-800x600@1", 24),
        ("hopp3d", "hopp3d-1280x800@1", 1000),
    ] {
        assert!(
            script.contains(&format!("    {page}) echo {frames} ;;\n")),
            "the preview of {page} is not taken at frame {frames}"
        );
        let (_, first) = cases
            .split_once(&format!("name = \"{case}\""))
            .unwrap_or_else(|| panic!("{case}"));
        let (first, _) = first.split_once("[[case]]").unwrap();
        assert!(first.contains(&format!("\nframes = {frames}\n")), "{first}");
    }

    // The public server's image names Arena and Brev ahead of their
    // release and no other page, and the step fails when the script does;
    // no workflow names a page. Brev is there for the owner's test build
    // (docs/brev/README.md, beslut 20), and the image turns its relay on.
    let docker = std::fs::read_to_string(root().join("Dockerfile")).unwrap();
    let published: Vec<&str> = docker
        .lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#') && l.contains("tools/publish_site.sh"))
        .collect();
    assert_eq!(
        published,
        ["VY_SITE_AHEAD=\"arena brev\" VY_SITE_ORIGIN=\"$origin\" VY_SITE_ROOMS=\"$rooms\" VY_SITE_WEBB=1 tools/publish_site.sh /srv $key; \\"]
    );
    // The web view (docs/webb/W2.md): the image builds its core in a step
    // of its own, the site is published with it or not at all
    // (VY_SITE_WEBB=1), and the step checks that it is there.
    let (build, _) = docker.split_once("\nFROM scratch").unwrap();
    assert!(build.contains(
        "--no-install-recommends musl-tools clang llvm \\\n    && rm -rf /var/lib/apt/lists/*"
    ));
    assert!(build.contains("cargo build --release --locked --target wasm32-unknown-unknown"));
    assert!(build.contains("test -s /srv/webb/vy-webb.wasm"));
    let env = docker
        .lines()
        .find(|l| l.starts_with("ENV VY_DIR="))
        .expect("the image's environment");
    assert!(env.contains(" VY_BREV_RELAY=1"), "{env}");
    // The origin the image's site is built for: the one given, else the
    // host name Railway gives the build, else none, and then the build
    // says so (granskning 0047, fynd 11). The Dockerfile's own line, run
    // by sh.
    let line = docker
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("origin="))
        .expect("the Dockerfile sets origin")
        .trim_end_matches('\\')
        .trim()
        .to_string();
    // Rooms are left out of a site that was given no address at all, and
    // are there for every address it was given, Railway's shared name
    // too: a page there reaches them once the user says yes (SPEC-7.4.7).
    // The line after the origin's.
    let rooms = docker
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("case \"$origin\" in"))
        .expect("the Dockerfile decides whether rooms are published")
        .trim_end_matches('\\')
        .trim()
        .to_string();
    for (given, railway, want) in [
        (None, None, " 0"),
        (
            None,
            Some("vy.up.railway.app"),
            "https://vy.up.railway.app 1",
        ),
        (
            Some(""),
            Some("vy.up.railway.app"),
            "https://vy.up.railway.app 1",
        ),
        (
            Some("https://vy.example"),
            Some("vy.up.railway.app"),
            "https://vy.example 1",
        ),
        // Railway gives a service with a name of its own that name.
        (None, Some("spel.vy.example"), "https://spel.vy.example 1"),
        (
            Some("http://localhost:8099"),
            None,
            "http://localhost:8099 1",
        ),
        (
            Some("https://vy.up.railway.app"),
            None,
            "https://vy.up.railway.app 1",
        ),
        (Some(""), Some(""), " 0"),
    ] {
        let mut sh = Command::new("sh");
        sh.args([
            "-eu",
            "-c",
            &format!("{line} {rooms} printf '%s %s' \"$origin\" \"$rooms\""),
        ])
        .env_remove("VY_SITE_ORIGIN")
        .env_remove("RAILWAY_PUBLIC_DOMAIN");
        // An ARG without a value is an empty variable in the RUN.
        sh.env("VY_SITE_ORIGIN", given.unwrap_or(""));
        sh.env("RAILWAY_PUBLIC_DOMAIN", railway.unwrap_or(""));
        assert_eq!(
            run("the Dockerfile's origin and rooms", &mut sh),
            want,
            "{given:?} {railway:?}"
        );
    }
    assert!(
        docker.contains("echo \"rooms: left out."),
        "the build does not say that it leaves the rooms out"
    );
    assert!(
        docker.contains("echo \"site origin: $origin\"")
            && docker.contains("echo \"site origin: none given"),
        "the build does not say which origin it took"
    );
    assert_eq!(
        docker.matches("VY_SITE_AHEAD=").count(),
        docker.matches("VY_SITE_AHEAD=\"arena brev\" ").count(),
        "the image names another page"
    );
    for name in ["release.yml", "macos-app.yml"] {
        assert!(
            !code(&workflow(name)).contains("VY_SITE_AHEAD"),
            "{name} names a page ahead of its release"
        );
    }

    // The Windows test build opens it at the public server's address, the
    // one docs/MAC.md gives for Hopp.
    let mac = std::fs::read_to_string(root().join("docs/MAC.md")).unwrap();
    let (_, host) = mac.split_once("vy://").unwrap();
    let (host, _) = host.split_once("/hopp").unwrap();
    let cmd =
        std::fs::read_to_string(root().join("tools/windows_prov/Spela Tassar via servern.cmd"))
            .unwrap();
    assert!(
        cmd.contains(&format!("VyberWeb.exe\" \"vy://{host}/tassar\" 2>")),
        "the .cmd does not open vy://{host}/tassar"
    );
}

/// What `tools/publish_site.sh --list` prints is what a run publishes:
/// the script itself, run in a directory of its own against stand-ins for
/// `vy-publish` and `vy-cli` that write down what they are asked for.
/// It builds the twenty-seven, Tassar's preview at frame 24, Hopp 3D's at
/// 1000, Arena's at 6 and every other at the first. Arena and Publicera, the
/// pages with a server of their own, are fitted to the site's origin, and
/// Arena gets its room module beside its package; no other page does
/// either. A draft for an ABI no released
/// client has (here one made up for 1.6) is left out unless it is named,
/// and a wrong name stops the script before a tool is called (granskning
/// 0044:1).
#[test]
fn the_site_script_publishes_what_it_lists() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("vy-site-script-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for sub in [
        "tools",
        "conformance/manifests",
        "target/release",
        "target/wasm",
        "target/rooms",
        "modules/arena/room",
    ] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
    }
    // The script, and the one it has the web view's files put in place by.
    for script in ["tools/publish_site.sh", "tools/webb_site.sh"] {
        std::fs::copy(root().join(script), dir.join(script)).unwrap();
    }
    for entry in std::fs::read_dir(root().join("conformance/manifests")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "json") {
            std::fs::copy(
                &path,
                dir.join("conformance/manifests")
                    .join(path.file_name().unwrap()),
            )
            .unwrap();
        }
    }
    std::fs::write(dir.join("target/wasm/hello.wasm"), b"").unwrap();
    // A page with a server of its own: the origin block in its module,
    // and a room module.
    std::fs::write(
        dir.join("target/wasm/arena.wasm"),
        b"\0asm..VY-SITE-ORIGIN http://localhost:8080   ..",
    )
    .unwrap();
    std::fs::write(dir.join("target/rooms/arena.wasm"), b"the rules").unwrap();
    // A page with a server of its own and no room module.
    std::fs::write(
        dir.join("target/wasm/publicera.wasm"),
        b"\0asm..VY-SITE-ORIGIN http://localhost:8080   ..",
    )
    .unwrap();
    // Left behind by a page that has no room module any more.
    std::fs::write(dir.join("target/rooms/hello.wasm"), b"old rules").unwrap();
    // Arena, ahead of its release on the public server, is published here
    // as a released page: it is the script that is tried here.
    let arena = std::fs::read_to_string(dir.join("conformance/manifests/arena.json")).unwrap();
    assert!(arena.contains("\"abi\": \"1.6\""));
    std::fs::write(
        dir.join("conformance/manifests/arena.json"),
        arena.replace("\"abi\": \"1.6\"", "\"abi\": \"1.5\""),
    )
    .unwrap();
    // A page ahead of its release: hello under a manifest that says 1.6.
    let hello = std::fs::read_to_string(dir.join("conformance/manifests/hello.json")).unwrap();
    assert!(hello.contains("\"abi\": \"1.0\""));
    std::fs::write(
        dir.join("conformance/manifests/framtid.json"),
        hello.replace("\"abi\": \"1.0\"", "\"abi\": \"1.6\""),
    )
    .unwrap();
    // `vy-publish`: a key, a public key, and for `build` an empty package
    // and the line the script reads the number of resources from.
    let publish = r#"#!/bin/sh
echo "vy-publish $*" >> "$(dirname "$0")/asked.log"
case "$1" in
  keygen) printf k > "$3" ;;
  pubkey) printf p > "$5" ;;
  build)
    n=$(tr -d '\n\r' < "$3" | { grep -o '{[^{}]*"path"[^{}]*}' || true; } | wc -l | tr -d ' ')
    : > "$9"
    echo "module:   1 bytes, $n resources, package 1 bytes -> $9"
    ;;
esac
"#;
    let render = r#"#!/bin/sh
echo "vy-cli $*" >> "$(dirname "$0")/asked.log"
: > "$4"
"#;
    for (name, text) in [("vy-publish", publish), ("vy-cli", render)] {
        let path = dir.join("target/release").join(name);
        std::fs::write(&path, text).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let asked = dir.join("target/release/asked.log");

    let site = |ahead: Option<&str>, out: &str| {
        let _ = std::fs::remove_file(&asked);
        let mut bash = Command::new("bash");
        bash.args(["tools/publish_site.sh", out])
            .env("VY_SITE_PREBUILT", "1")
            .env_remove("VY_SITE_AHEAD")
            .env_remove("VY_SITE_ORIGIN")
            .env_remove("VY_SITE_WEBB")
            .env_remove("VY_WEBB_CORE")
            .env_remove("CARGO_TARGET_DIR")
            .current_dir(&dir);
        // The second site is one on the net.
        if out == "out-ahead" {
            bash.env("VY_SITE_ORIGIN", "https://vy.example");
        }
        if let Some(ahead) = ahead {
            bash.env("VY_SITE_AHEAD", ahead);
        }
        let done = bash.output().unwrap();
        let log = std::fs::read_to_string(&asked).unwrap_or_default();
        let mut packages: Vec<String> = std::fs::read_dir(dir.join(out))
            .map(|entries| {
                entries
                    .map(|e| e.unwrap().file_name().into_string().unwrap())
                    .filter_map(|f| f.strip_suffix(".vyp").map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        packages.sort();
        (done.status.success(), packages, log)
    };
    let listed = |ahead: Option<&str>| {
        let mut bash = Command::new("bash");
        bash.args(["tools/publish_site.sh", "--list"])
            .env_remove("VY_SITE_AHEAD")
            .current_dir(&dir);
        if let Some(ahead) = ahead {
            bash.env("VY_SITE_AHEAD", ahead);
        }
        let out = run("tools/publish_site.sh --list", &mut bash);
        out.lines().map(str::to_string).collect::<Vec<_>>()
    };
    // The frames each preview was asked for, by page.
    let previews = |log: &str| -> Vec<(String, Option<String>)> {
        log.lines()
            .filter(|l| l.starts_with("vy-cli render "))
            .map(|l| {
                let words: Vec<&str> = l.split(' ').collect();
                let page = words[2]
                    .strip_prefix("target/wasm/")
                    .and_then(|w| w.strip_suffix(".wasm"))
                    .unwrap_or_else(|| panic!("{l}"));
                let frames = words
                    .iter()
                    .position(|w| *w == "--frames")
                    .map(|i| words[i + 1].to_string());
                (page.to_string(), frames)
            })
            .collect()
    };

    // The frame each page's preview is to be taken at.
    let want = |page: &str| match page {
        "tassar" => Some("24".to_string()),
        "hopp3d" => Some("1000".to_string()),
        "arena" => Some("6".to_string()),
        _ => None,
    };
    // The origin each package was built for, by page: only a page with
    // the origin block is given one.
    let origins = |log: &str| -> Vec<(String, String)> {
        log.lines()
            .filter(|l| l.starts_with("vy-publish build ") && l.contains(" --origin "))
            .map(|l| {
                let words: Vec<&str> = l.split(' ').collect();
                let at = |flag: &str| words[words.iter().position(|w| *w == flag).unwrap() + 1];
                let page = at("--module")
                    .strip_prefix("target/wasm/")
                    .and_then(|w| w.strip_suffix(".wasm"))
                    .unwrap();
                (page.to_string(), at("--origin").to_string())
            })
            .collect()
    };
    let room_modules = |out: &str| -> Vec<String> {
        let mut all: Vec<String> = std::fs::read_dir(dir.join(out))
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .filter(|f| f.ends_with(".room.wasm"))
            .collect();
        all.sort();
        all
    };

    let (ok, packages, log) = site(None, "out-plain");
    assert!(ok, "{log}");
    assert_eq!(packages, listed(None), "unnamed: built and listed");
    // Koppla (docs/webb/W4.md, step C) and Publicera (docs/bygg/README.md) too.
    assert_eq!(packages.len(), 28);
    assert!(!packages.contains(&"framtid".to_string()), "{packages:?}");
    let shots = previews(&log);
    assert_eq!(shots.len(), 28, "a preview of each");
    for (page, frames) in shots {
        assert_eq!(frames, want(&page), "the frame of the preview of {page}");
    }
    // With nothing said, a site is for the server `vy-serve` starts here.
    assert_eq!(
        origins(&log),
        [
            ("arena".to_string(), "http://localhost:8080".to_string()),
            ("publicera".to_string(), "http://localhost:8080".to_string())
        ]
    );
    assert_eq!(room_modules("out-plain"), ["arena.room.wasm"]);
    assert_eq!(
        std::fs::read(dir.join("out-plain/arena.room.wasm")).unwrap(),
        b"the rules"
    );

    let (ok, packages, log) = site(Some("framtid"), "out-ahead");
    assert!(ok, "{log}");
    assert_eq!(packages, listed(Some("framtid")), "named: built and listed");
    assert!(packages.contains(&"framtid".to_string()) && packages.len() == 29);
    let shots = previews(&log);
    assert_eq!(shots.len(), 29, "a preview of each");
    for (page, frames) in shots {
        assert_eq!(frames, want(&page), "the frame of the preview of {page}");
    }
    assert_eq!(
        origins(&log),
        [
            ("arena".to_string(), "https://vy.example".to_string()),
            ("publicera".to_string(), "https://vy.example".to_string())
        ]
    );
    assert_eq!(room_modules("out-ahead"), ["arena.room.wasm"]);

    // A site that is to have no rooms has the pages and no room module.
    let with_rooms = |out: &str, rooms: &str| {
        let mut bash = Command::new("bash");
        bash.args(["tools/publish_site.sh", out])
            .env("VY_SITE_PREBUILT", "1")
            .env("VY_SITE_ROOMS", rooms)
            .env_remove("VY_SITE_AHEAD")
            .env_remove("VY_SITE_ORIGIN")
            .env_remove("VY_SITE_WEBB")
            .env_remove("VY_WEBB_CORE")
            .env_remove("CARGO_TARGET_DIR")
            .current_dir(&dir);
        bash.output().unwrap().status.success()
    };
    assert!(with_rooms("out-roomless", "0"));
    assert!(dir.join("out-roomless/arena.vyp").exists());
    assert!(room_modules("out-roomless").is_empty());
    assert!(with_rooms("out-roomed", "1"));
    assert_eq!(room_modules("out-roomed"), ["arena.room.wasm"]);

    // A room module that is not built stops the script: a page is not
    // published without the rules it asks for.
    std::fs::remove_file(dir.join("target/rooms/arena.wasm")).unwrap();
    let (ok, _, _) = site(None, "out-unbuilt");
    assert!(!ok, "a site was published without Arena's room module");
    assert!(!dir.join("out-unbuilt/arena.room.wasm").exists());
    assert!(
        !dir.join("out-unbuilt/arena.vyp").exists(),
        "the page was published without its rules"
    );
    std::fs::write(dir.join("target/rooms/arena.wasm"), b"the rules").unwrap();

    // The web view (docs/webb/W2.md): without its core the site is
    // published without it, unless VY_SITE_WEBB=1 (the image) says it must
    // be there; with the core, the core and the five files beside it
    // (vy-webb-gl.mjs since W3, docs/webb/W3.md) are in <out>/webb/, the
    // six vy-serve serves.
    assert!(!dir.join("out-plain/webb").exists());
    let webb = |out: &str, core: Option<&Path>, must: bool| {
        let mut bash = Command::new("bash");
        bash.args(["tools/publish_site.sh", out])
            .env("VY_SITE_PREBUILT", "1")
            .env_remove("VY_SITE_AHEAD")
            .env_remove("VY_SITE_ORIGIN")
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("VY_WEBB_CORE")
            .env_remove("VY_SITE_WEBB")
            .current_dir(&dir);
        if let Some(core) = core {
            bash.env("VY_WEBB_CORE", core);
        }
        if must {
            bash.env("VY_SITE_WEBB", "1");
        }
        let done = bash.output().unwrap();
        (
            done.status.success(),
            String::from_utf8_lossy(&done.stdout).to_string(),
        )
    };
    let (ok, said) = webb("out-webb-none", None, false);
    assert!(ok && said.contains("web view: left out"), "{said}");
    let (ok, _) = webb("out-webb-must", None, true);
    assert!(!ok, "VY_SITE_WEBB=1 published a site without the web view");
    std::fs::create_dir_all(dir.join("tools/webb-prov/web")).unwrap();
    for f in [
        "viewer.mjs",
        "vy-webb.mjs",
        "vy-webb-worker.mjs",
        "vy-webb-gl.mjs",
        "webb.css",
        "konto.mjs",
        "konto.css",
        "bygg.mjs",
    ] {
        std::fs::write(dir.join("tools/webb-prov/web").join(f), f).unwrap();
    }
    std::fs::create_dir_all(dir.join("crates/vy-audio")).unwrap();
    std::fs::write(dir.join("crates/vy-audio/LICENSE-SADIE-II"), "licence").unwrap();
    // A stand-in core, and its dep-info as cargo writes it beside the
    // core: the files the build read, here two, older than the core.
    let ago = |secs: u64| std::time::SystemTime::now() - std::time::Duration::from_secs(secs);
    let aged = |path: &Path, secs: u64| {
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(ago(secs))
            .unwrap();
    };
    let read = [
        dir.join("tools/webb-prov/src/lib.rs"),
        dir.join("crates/vy-runtime/src/host.rs"),
    ];
    for f in &read {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, "// read by the core").unwrap();
        aged(f, 7200);
    }
    std::fs::write(dir.join("core.wasm"), b"\0asm core").unwrap();
    aged(&dir.join("core.wasm"), 3600);
    let real = dir.canonicalize().unwrap();
    let dep_info = |files: &[PathBuf]| {
        let listed: Vec<String> = files
            .iter()
            .map(|f| {
                real.join(f.strip_prefix(&dir).unwrap())
                    .display()
                    .to_string()
            })
            .collect();
        std::fs::write(
            dir.join("core.d"),
            format!(
                "{}: {}\n",
                real.join("core.wasm").display(),
                listed.join(" ")
            ),
        )
        .unwrap();
    };
    dep_info(&read);
    let (ok, said) = webb("out-webb", Some(&dir.join("core.wasm")), true);
    assert!(ok, "{said}");
    let mut files: Vec<String> = std::fs::read_dir(dir.join("out-webb/webb"))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    let all = [
        "LICENSE-SADIE-II.txt",
        "bygg.mjs",
        "konto.css",
        "konto.mjs",
        "viewer.mjs",
        "vy-webb-gl.mjs",
        "vy-webb-worker.mjs",
        "vy-webb.mjs",
        "vy-webb.wasm",
        "webb.css",
    ];
    let mut want: Vec<String> = all
        .iter()
        .flat_map(|f| [f.to_string(), format!("{f}.gz")])
        .collect();
    want.sort();
    assert_eq!(files, want);
    assert_eq!(
        std::fs::read(dir.join("out-webb/webb/vy-webb.wasm")).unwrap(),
        b"\0asm core"
    );
    // Each gzip is its file: gzip itself says so (granskning 0133, fynd 5).
    for f in all {
        let gz = dir.join("out-webb/webb").join(format!("{f}.gz"));
        let unzipped = Command::new("gzip").arg("-dc").arg(&gz).output().unwrap();
        assert!(unzipped.status.success(), "{f}.gz");
        assert_eq!(
            unzipped.stdout,
            std::fs::read(dir.join("out-webb/webb").join(f)).unwrap()
        );
    }
    // A core older than a file its build read is refused, and only that
    // (granskning 0133, fynd 7): the files are the ones its dep-info
    // lists. A file the core does not read, newer than it, does not
    // matter; one it reads does; so does a dep-info that is gone, and one
    // from another checkout.
    std::fs::write(dir.join("crates/vy-runtime/src/wasm.rs"), "// not read").unwrap();
    let (ok, said) = webb("out-webb-unread", Some(&dir.join("core.wasm")), true);
    assert!(ok, "a file the core does not read stopped it: {said}");
    std::fs::write(&read[1], "// read, and newer").unwrap();
    let (ok, _) = webb("out-webb-old", Some(&dir.join("core.wasm")), true);
    assert!(!ok, "an old core was published");
    assert!(!dir.join("out-webb-old/webb").exists());
    aged(&read[1], 7200);
    let (ok, said) = webb("out-webb-again", Some(&dir.join("core.wasm")), true);
    assert!(ok, "{said}");
    std::fs::write(
        dir.join("core.d"),
        format!(
            "{}: /elsewhere/vy/crates/vy-abi/src/lib.rs\n",
            real.join("core.wasm").display()
        ),
    )
    .unwrap();
    let (ok, _) = webb("out-webb-elsewhere", Some(&dir.join("core.wasm")), true);
    assert!(!ok, "a core built from another checkout was published");
    std::fs::remove_file(dir.join("core.d")).unwrap();
    let (ok, _) = webb("out-webb-no-deps", Some(&dir.join("core.wasm")), true);
    assert!(!ok, "a core without its dep-info was published");

    // A wrong name: nothing is asked of any tool and nothing is written.
    // Tassar is a wrong name too, since its ABI is released.
    for wrong in ["framtida", "*", "framtid hello", "tassar"] {
        let (ok, packages, log) = site(Some(wrong), "out-wrong");
        assert!(!ok, "VY_SITE_AHEAD={wrong} was taken");
        assert!(packages.is_empty() && log.is_empty(), "{wrong}: {log}");
        assert!(!dir.join("out-wrong").exists(), "{wrong}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// SPEC-9.7.1 (granskning 0012:5): `SHA256SUMS` has a line for every
/// file a release attaches. `BUILD.md` is written first and summed with
/// the site and conformance zips; the platform zips and the files in
/// them come from each build's own sums.
#[test]
fn spec_9_7_1_sha256sums_covers_every_release_asset() {
    let release = workflow("release.yml");
    let text = code(&release);
    let sums = job(&text, "sums");
    let recipe = sums.find("build-md ../tools/BUILD.md.in").unwrap();
    let summed = sums
        .find("sums \"\" vy-site-*.zip vy-conformance-*.zip BUILD.md")
        .expect("BUILD.md is summed with the zips");
    assert!(recipe < summed, "the recipe exists before it is summed");
    assert!(sums.contains("cat vy-*.sha256"));
    // What the release attaches is what was summed, and nothing else.
    let attached = job(&text, "release");
    for file in ["dist/*.zip", "dist/SHA256SUMS", "dist/BUILD.md"] {
        assert!(attached.contains(file), "{file}");
    }
    assert_eq!(attached.matches("dist/").count(), 3);
}

/// The Windows test build is where the owner tries Vy-ID with a server
/// of his own on the same machine: "Prova Vy-ID.cmd"
/// opens the reference page Intyg from the little server on the same
/// machine, which is an ID service whichever of the two start files
/// started it, for they start it with the same line. A server started
/// while the folder is built makes a key and a directory of accounts:
/// the workflow removes them, and fails when a key is left, before the
/// folder is saved. The owner's server makes its own.
#[test]
fn the_windows_test_build_tries_vy_id_and_ships_no_key() {
    let prov = |name: &str| {
        let path = root().join("tools/windows_prov").join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    };
    let start = |cmd: &str| {
        cmd.lines()
            .find(|l| l.starts_with("start \"Vy-server\""))
            .map(|l| l.trim_end().to_string())
            .expect("the line that starts the server")
    };
    let (arena, id) = (prov("Spela Arena.cmd"), prov("Prova Vy-ID.cmd"));
    assert_eq!(
        start(&arena),
        start(&id),
        "one server, started the same way by either file"
    );
    assert!(start(&id).contains("--id-dir \"%~dp0vy-id-konton\""));
    assert!(id.contains("vy://127.0.0.1:%PORT%/intyg"));
    // The file waits for the ID service, at the address a service has.
    assert!(id.contains(&format!("http://127.0.0.1:%PORT%{}", vy_id::WELL_KNOWN)));
    assert!(prov("Instruktioner.txt").contains("Prova Vy-ID.cmd"));

    let workflow = code(&workflow("windows-prov.yml"));
    assert!(workflow.contains("--out stage/arena-sajt/intyg.vyp"));
    assert!(workflow.contains("\"tools/windows_prov/Prova Vy-ID.cmd\""));
    let removed = workflow
        .find("rm -rf stage/vy-id-konton")
        .expect("what an ID service kept is removed");
    let checked = workflow
        .find("find stage -name '*.key'")
        .expect("and the folder is searched for a key");
    let saved = workflow.find("path: stage/").expect("the folder is saved");
    assert!(
        removed < checked && checked < saved,
        "before the folder is saved"
    );
}

/// The Windows test build from main is published for anyone to download
/// (the owner, 14 December 2026): as the pre-release `provbygge`, never a
/// release of its own and never marked the latest, made afresh from each
/// build so that the link to its zip stays the same. Only a build of main
/// publishes, only the job that does may write to the repository, and the
/// folder is searched for a key once more, as it is downloaded, before it
/// is zipped and published.
#[test]
fn the_windows_test_build_is_published_as_a_pre_release_with_no_key() {
    let text = workflow("windows-prov.yml");
    let all = code(&text);
    // Nothing is published before the installer has been run on Windows.
    let names = ["prov", "installerare", "prova-installeraren", "publicera"];
    assert_eq!(jobs(&text), names);
    let (_, publish) = all
        .split_once("\n  publicera:\n")
        .expect("the job publicera");
    assert!(publish.contains("needs: [prov, prova-installeraren]"));
    assert!(publish.contains("if: github.ref == 'refs/heads/main'"));
    assert!(publish.contains("contents: write"));
    // The workflow as a whole reads only; the build job writes nothing.
    let (head, _) = all.split_once("\njobs:\n").unwrap();
    assert!(head.contains("permissions:\n  contents: read"));
    let (build, _) = all.split_once("\n  publicera:\n").unwrap();
    assert!(!build.contains("contents: write"));
    // Searched, then zipped, then published.
    let searched = publish
        .find("find VyberWeb -name '*.key'")
        .expect("a search for keys");
    let zipped = publish.find("zip -qr").expect("a zip");
    let published = publish
        .find("gh release create provbygge")
        .expect("the pre-release");
    assert!(searched < zipped && zipped < published);
    assert!(publish.contains("--prerelease --latest=false"));
    assert!(!publish.contains("release create v"), "no tag of a release");
}

/// The Windows test build carries the tools of someone who builds pages,
/// so that nobody needs Vy's source to build one: `vy-dev.exe` and
/// `vy-cli.exe` beside VyberWeb.exe (with `vy-publish.exe` and Studio).
/// They are built in a cargo call without the client, as
/// tools/build_release.sh builds them (features unify within a call, and
/// vy-cli's vy-shell has no window), and they know the commit they are
/// built from, which `vy-dev new` pins a project's vy-sdk to. A step does
/// what someone outside does: a new project, pinned to the build's
/// commit, built against vy-sdk from GitHub, checked and drawn, before
/// the folder is saved. `Instruktioner.txt` says how, in its own part.
#[test]
fn the_windows_test_build_ships_the_tools_to_build_a_page() {
    let text = code(&workflow("windows-prov.yml"));
    let build = job(&text, "prov");
    let steps = steps(build);
    let compile = steps
        .iter()
        .find(|s| s.contains("cargo build --release --locked -p vy-shell"))
        .expect("the build");
    assert!(compile.contains("VY_BUILD_COMMIT: ${{ github.sha }}"));
    let tools = compile
        .lines()
        .find(|l| l.contains("-p vy-dev"))
        .expect("vy-dev is built");
    assert!(tools.contains("-p vy-cli"), "{tools}");
    assert!(!tools.contains("vy-shell"), "{tools}: a call of its own");
    assert!(compile.contains("for exe in vy-shell vy-dev vy-cli; do"));
    assert!(build.contains(
        "cp target/release/vy-dev.exe target/release/vy-cli.exe target/release/vy-publish.exe stage/"
    ));
    assert!(build.contains("tools/build_studio.sh stage/studio.vyp"));

    let tried = steps
        .iter()
        .position(|s| s.contains("stage/vy-dev.exe new \"$project\""))
        .expect("a step makes a new project with the folder's vy-dev.exe");
    let step = steps[tried];
    let pinned = step.find("rev = \\\"$GITHUB_SHA\\\"").expect("pinned");
    let built = step
        .find("stage/vy-dev.exe build \"$project\"")
        .expect("built");
    let checked = step.find("stage/vy-cli.exe check-abi").expect("checked");
    let drawn = step.find("stage/vy-cli.exe render").expect("drawn");
    assert!(pinned < built && built < checked && checked < drawn);
    assert!(!step.contains("--sdk"), "the pin is what is tried");
    let saved = steps
        .iter()
        .position(|s| s.contains("path: stage/"))
        .expect("the folder is saved");
    let searched = steps
        .iter()
        .position(|s| s.contains("find stage -name '*.key'"))
        .expect("and searched for keys");
    assert!(tried < searched && searched < saved);

    let read = |p: &str| std::fs::read_to_string(root().join(p)).unwrap();
    let howto = read("tools/windows_prov/Instruktioner.txt");
    let (_, own) = howto
        .split_once("Bygg en egen sida\r\n-----------------")
        .expect("a part on building a page");
    for said in [
        "rustup target add wasm32-unknown-unknown",
        "vy-dev new min-sida",
        "cargo build --release --target wasm32-unknown-unknown",
        "vy-cli check-abi target\\wasm32-unknown-unknown\\release\\min_sida.wasm",
        "vy-cli render target\\wasm32-unknown-unknown\\release\\min_sida.wasm",
        "vy-dev serve",
        "vy-dev handbook --out BYGGHANDBOK.md",
        "vy://www.vyber.se/publicera",
        "vy-dev publish --save-key",
        "publish.key",
    ] {
        assert!(own.contains(said), "{said}");
    }
    assert!(!own.contains("--sdk") && !own.contains("git clone"));
}
