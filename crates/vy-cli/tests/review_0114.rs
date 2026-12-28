//! Granskning 0114 (docs/reviews/0114-vyberweb.md): the client named
//! VyberWeb in the shell, the Windows test build and its publication. The
//! tests here are the reviewer's. A test that is ignored is red on the
//! branch and names its finding; the others hold. Unix only, as
//! `review_0091.rs`: the publication's scripts run under bash, with a `gh`
//! of the test's own that writes down what it is asked and never reaches
//! GitHub.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::process::Command;
use vy_render::TextEngine;
use vy_shell::address::AddressField;
use vy_shell::chrome::{draw, draw_dialog, Ask, PageView, Styles, TabInfo, View, MIN_WINDOW_W};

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

/// The scripts of a job's steps (`run: |` blocks), as the runner gets
/// them: the block's lines without the block's indentation.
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

/// The workflow without comments: the job `prov`, and the job `publicera`.
fn jobs() -> (String, String) {
    let all = code(&read(".github/workflows/windows-prov.yml"));
    let (build, publish) = all
        .split_once("\n  publicera:\n")
        .expect("the job publicera");
    (build.to_string(), publish.to_string())
}

/// The start files of the Windows test build, by name, as checked out.
fn start_files() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = std::fs::read_dir(root().join("tools/windows_prov"))
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".cmd"))
        .map(|n| {
            let text = read(&format!("tools/windows_prov/{n}"));
            (n, text)
        })
        .collect();
    files.sort();
    files
}

/// The words of `text`: what lies between characters that are neither
/// letters nor digits.
fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
}

/// Fynd 1. The steps "What the .cmd says for each log" and "What the
/// Hopp 3D .cmd says for each log" run the start file with a log and
/// look for each verdict in what it prints; a verdict the file never
/// prints fails its case, the step and the job before the folder is
/// saved, and the publication (which needs the job) never runs. Every
/// verdict the workflow looks for is in one of the file's `echo` lines.
#[test]
fn review_0114_the_workflow_looks_for_what_the_start_file_says() {
    let (build, _) = jobs();
    let mut checked = 0;
    for step in build.split("$verdicts = @(").skip(1) {
        let (list, rest) = step.split_once("\n          )").expect("the list's end");
        let verdicts: Vec<&str> = list
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| l.trim_end_matches(',').trim_matches('\''))
            .collect();
        let (_, file) = rest
            .split_once("& '.\\stage\\")
            .expect("the start file it runs");
        let (file, _) = file.split_once('\'').unwrap();
        let cmd = read(&format!("tools/windows_prov/{file}"));
        let echoed: Vec<&str> = cmd
            .lines()
            .filter_map(|l| l.trim_start().strip_prefix("echo "))
            .collect();
        for verdict in &verdicts {
            assert!(
                echoed.iter().any(|l| l.contains(verdict)),
                "the workflow looks for {verdict:?}, which {file} never prints"
            );
        }
        checked += verdicts.len();
    }
    assert_eq!(checked, 11, "five verdicts for sprites and six for Hopp 3D");
}

/// Fynd 2. What friends read says VyberWeb where it means the program:
/// no "Vys" (the client's rows, its own row, its upper part, its own
/// area) is left in the files of the folder, and the heading of
/// Instruktioner.txt is underlined to its length, as every other heading
/// in the file is.
#[test]
fn review_0114_the_folder_says_vyberweb_where_it_means_the_program() {
    let mut files = start_files();
    files.push((
        "Instruktioner.txt".to_string(),
        read("tools/windows_prov/Instruktioner.txt"),
    ));
    for (name, text) in &files {
        for (n, line) in text.lines().enumerate() {
            assert!(
                !words(line).any(|w| w == "Vys"),
                "{name}:{}: {}",
                n + 1,
                line.trim_end()
            );
        }
    }
    let text = read("tools/windows_prov/Instruktioner.txt");
    let lines: Vec<&str> = text.lines().map(str::trim_end).collect();
    let mut headings = 0;
    for pair in lines.windows(2) {
        let (heading, rule) = (pair[0], pair[1]);
        if rule.len() > 3 && rule.chars().all(|c| c == '=' || c == '-') {
            assert_eq!(
                heading.chars().count(),
                rule.chars().count(),
                "{heading:?} is underlined with {rule:?}"
            );
            headings += 1;
        }
    }
    assert!(headings >= 10, "{headings}");
}

/// Uppdraget, fråga 2 (it holds): the build names the client VyberWeb.exe
/// in the folder, every step that starts it starts that name, and every
/// start file starts `%~dp0VyberWeb.exe` (CRLF, as cmd.exe wants it); the
/// publication downloads the folder as `VyberWeb`, looks for keys there
/// before it zips, checks for the same VyberWeb.exe the build made, and
/// names the zip under both names; nothing in it deletes a release, an
/// asset or a tag.
#[test]
fn review_0114_the_build_and_the_publication_name_the_client_alike() {
    let (build, publish) = jobs();
    assert!(build.contains("cp target/release/vy-shell.exe stage/VyberWeb.exe"));
    for line in build.lines() {
        assert!(
            !line.contains("stage/vy-shell") && !line.contains("stage\\vy-shell"),
            "{line}"
        );
    }
    let started = build
        .lines()
        .filter(|l| {
            let l = l.trim_start();
            l.starts_with("stage/VyberWeb.exe ") || l.starts_with("stage\\VyberWeb.exe ")
        })
        .count();
    assert_eq!(
        started, 10,
        "six packages, Arena from its server, and the probe"
    );
    for (name, cmd) in start_files() {
        assert!(!cmd.contains("vy-shell.exe"), "{name}");
        let opens: Vec<&str> = cmd
            .split('\n')
            .filter(|l| l.contains(".exe\" ") && !l.contains("vy-serve.exe"))
            .collect();
        assert_eq!(opens.len(), 1, "{name}: {opens:?}");
        assert!(
            opens[0].starts_with("\"%~dp0VyberWeb.exe\" "),
            "{name}: {}",
            opens[0]
        );
        assert!(
            cmd.split('\n')
                .filter(|l| !l.is_empty())
                .all(|l| l.ends_with('\r')),
            "{name}: a line without CRLF"
        );
    }
    let downloaded = publish
        .find("--dir VyberWeb\n")
        .expect("downloaded as VyberWeb");
    let searched = publish
        .find("find VyberWeb -name '*.key'")
        .expect("a search for keys in VyberWeb");
    let checked = publish
        .find("[ -s VyberWeb/VyberWeb.exe ]")
        .expect("the client checked");
    let zipped = publish
        .find("zip -qr VyberWeb-Windows-provbygge.zip VyberWeb\n")
        .expect("the folder zipped");
    let copied = publish
        .find("cp VyberWeb-Windows-provbygge.zip Vy-Windows-provbygge.zip")
        .expect("the zip under its old name");
    assert!(downloaded < searched && searched < checked && checked < zipped && zipped < copied);
    let mut published = 0;
    for (at, _) in publish.match_indices("gh release ") {
        let call = &publish[at..];
        let call = &call[..call.find('\n').unwrap()];
        if call.starts_with("gh release upload") || call.starts_with("gh release create") {
            assert!(
                call.contains("VyberWeb-Windows-provbygge.zip Vy-Windows-provbygge.zip"),
                "{call}"
            );
            published += 1;
        }
    }
    assert_eq!(published, 2, "an upload, and a create when there is none");
    for gone in [
        "release delete",
        "delete-asset",
        "--cleanup-tag",
        "git push",
        "git tag",
        "-X DELETE",
    ] {
        assert!(!publish.contains(gone), "{gone}");
    }
}

/// A `gh` that writes each call into `$FAKE_GH_LOG`, makes for `run
/// download` the folder the build saves (with the client by the name the
/// build job gives it, `$FAKE_CLIENT`), and has no release to view: the
/// publication's last branch, which makes the pre-release, runs.
const FAKE_GH: &str = r#"#!/usr/bin/env bash
printf '%s\n' "$*" >> "$FAKE_GH_LOG"
if [ "$1 $2" = "run download" ] && [[ "$*" == *"--name VyberWeb-installera "* ]]; then
  printf 'MZ' > VyberWeb-installera.exe
elif [ "$1 $2" = "run download" ]; then
  dir=
  while [ $# -gt 0 ]; do [ "$1" = "--dir" ] && dir=$2; shift; done
  mkdir -p "$dir/arena-sajt"
  printf 'MZ' > "$dir/$FAKE_CLIENT"
  printf '@echo off\r\n' > "$dir/Spela Arena via servern.cmd"
  printf 'pub' > "$dir/arena-sajt/dev.key.pub"
fi
if [ "$1 $2" = "release view" ]; then
  exit 1
fi
"#;

const SHA: &str = "0ff4e36c0ffee0ff4e36c0ffee0ff4e36c0ffee0";

/// Uppdraget, fråga 2, as it runs (it holds): with no pre-release yet the
/// publication makes it, with the zip under the new name and the old, as
/// a pre-release that is never the latest; the two files are the same
/// bytes, and the zip holds the folder VyberWeb with the client by the
/// name the build job gives it. (`review_0091.rs` runs the other branch,
/// where the pre-release is there.)
#[test]
fn review_0114_the_first_publication_makes_the_pre_release_with_both_names() {
    let (build, publish) = jobs();
    let client = build
        .split_once("cp target/release/vy-shell.exe stage/")
        .and_then(|(_, rest)| rest.split_whitespace().next())
        .expect("the client's name in the folder")
        .to_string();
    let steps = scripts(&publish);
    assert_eq!(steps.len(), 2, "two steps with a script");
    let dir = std::env::temp_dir().join(format!("vy-review-0114-publish-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (bin, work) = (dir.join("bin"), dir.join("work"));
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
    for script in &steps {
        let out = Command::new("bash")
            .args(["--noprofile", "--norc", "-eo", "pipefail", "-c", script])
            .current_dir(&work)
            .env("PATH", &path)
            .env("FAKE_GH_LOG", &log)
            .env("FAKE_CLIENT", &client)
            .env("GH_TOKEN", "not-a-token")
            .env("GH_CONFIG_DIR", dir.join("gh-config"))
            .env("REPO", "owner/vy")
            .env("ARTIFACT", "vy-windows-prov-ofryst-abi")
            .env("GITHUB_RUN_ID", "1")
            .env("GITHUB_SHA", SHA)
            .output()
            .expect("bash");
        assert!(
            out.status.success(),
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let calls: Vec<String> = std::fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(
        calls,
        [
            "run download 1 --repo owner/vy --name vy-windows-prov-ofryst-abi --dir VyberWeb"
                .to_string(),
            "run download 1 --repo owner/vy --name VyberWeb-installera --dir .".to_string(),
            "release view provbygge --repo owner/vy".to_string(),
            format!(
                "release create provbygge VyberWeb-Windows-provbygge.zip Vy-Windows-provbygge.zip \
                 VyberWeb-installera.exe \
                 --repo owner/vy --prerelease --latest=false --target {SHA} --title VyberWeb – \
                 senaste provbygge för Windows --notes-file notes.md"
            ),
        ]
    );
    let new = std::fs::read(work.join("VyberWeb-Windows-provbygge.zip")).unwrap();
    let old = std::fs::read(work.join("Vy-Windows-provbygge.zip")).unwrap();
    assert_eq!(new, old, "the same zip under both names");
    let listed = Command::new("zip")
        .args(["-sf", "Vy-Windows-provbygge.zip"])
        .current_dir(&work)
        .output()
        .expect("zip");
    let listed = String::from_utf8_lossy(&listed.stdout);
    assert!(listed.contains("VyberWeb/VyberWeb.exe"), "{listed}");
    let notes = std::fs::read_to_string(work.join("notes.md")).unwrap();
    assert!(
        notes.contains("Ladda ner VyberWeb-Windows-provbygge.zip"),
        "{notes}"
    );
    assert!(notes.contains("i mappen VyberWeb."), "{notes}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Uppdraget, fråga 3, for the log (it holds): the client's own lines
/// still begin `vy-shell:`, as the workflow's logs in the verdict steps
/// and Instruktioner.txt quote them, and none begins with the new name.
#[test]
fn review_0114_the_log_lines_keep_their_prefix() {
    let (build, _) = jobs();
    let quoted = build.matches("'vy-shell: ").count();
    assert!(quoted >= 12, "{quoted}");
    for (file, print) in [
        (
            "crates/vy-shell/src/window.rs",
            "eprintln!(\"vy-shell: {line}\")",
        ),
        (
            "crates/vy-shell/src/gl.rs",
            "eprintln!(\"vy-shell: {line}\")",
        ),
        (
            "crates/vy-audio/src/lib.rs",
            "eprintln!(\"vy-shell: sound output open:",
        ),
    ] {
        assert!(read(file).contains(print), "{file}: {print}");
    }
    assert!(
        read("tools/windows_prov/Instruktioner.txt").contains("\"vy-shell: sound output open\"")
    );
    for dir in [
        "crates/vy-shell/src",
        "crates/vy-audio/src",
        "crates/vy-render/src",
        "crates/vy-ipc/src",
        "crates/vy-sandbox/src",
    ] {
        for entry in std::fs::read_dir(root().join(dir)).unwrap().flatten() {
            let text = std::fs::read_to_string(entry.path()).unwrap_or_default();
            assert!(
                !text.contains("eprintln!(\"VyberWeb"),
                "{}",
                entry.path().display()
            );
        }
    }
}

/// One text the chrome draws: top, wrap width, style and the text.
type Drawn = (f32, f32, u16, String);

/// The texts of a window `width` wide whose page area shows the error
/// `title` over a detail.
fn error_view(text: &mut TextEngine, styles: &Styles, width: f32, title: &str) -> Vec<Drawn> {
    let tabs = [TabInfo {
        id: 1,
        title: "Sida".into(),
        loading: false,
    }];
    let address = AddressField::new();
    let view = View {
        listening: None,
        volume: 100,
        width,
        height: 600.0,
        tabs: &tabs,
        active: 0,
        address: &address,
        can_back: false,
        can_forward: false,
        restricted: false,
        restriction: None,
        sandbox: None,
        inaccessible: false,
        needs_gpu: false,
        too_slow: false,
        locked: false,
        sealed_box: false,
        withheld: None,
        close_again: false,
        sound: None,
        loading: false,
        badges: &[],
        ask: None,
        page: PageView::Error {
            title,
            detail: "the manifest declares ABI 1.9; this client has 1.7 and the page needs a \
                     newer one (SPEC-4.3.3)",
            external: None,
        },
        zoom: 1.0,
        find: false,
        devtools: false,
        account: None,
        panel: None,
        fullscreen: false,
        bare: None,
    };
    let (list, _) = draw(&view, text, styles);
    vy_dl::decode(&list)
        .unwrap()
        .iter()
        .filter_map(|op| match op {
            vy_dl::Op::Text {
                y,
                max_w,
                style_id,
                text,
                ..
            } => Some((
                *y,
                *max_w,
                *style_id,
                String::from_utf8_lossy(text).into_owned(),
            )),
            _ => None,
        })
        .collect()
}

/// Fynd 3. The error view gives its title one line's room above the
/// detail. In the narrowest window (`MIN_WINDOW_W`) and one a little
/// wider, every title the shell shows has one line and ends above the
/// detail. "Sidan kräver en nyare version av VyberWeb" wraps in a window
/// narrower than about 609 px, and its second line lies over the detail.
#[test]
fn review_0114_every_error_title_has_one_line_in_the_narrowest_window() {
    let shell = read("crates/vy-shell/src/shell.rs");
    let (_, rest) = shell
        .split_once("title: if newer.is_some() {")
        .expect("the title of a page for a newer client");
    let (both, _) = rest.split_once("},\n").unwrap();
    let mut titles: Vec<String> = both
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect();
    assert_eq!(titles.len(), 2, "{titles:?}");
    let page = read("crates/vy-shell/src/page.rs");
    let (_, rest) = page.split_once("pub fn title(&self)").unwrap();
    let (body, _) = rest.split_once("\n    }\n").unwrap();
    titles.extend(body.split('"').skip(1).step_by(2).map(str::to_string));
    assert_eq!(titles.len(), 7, "{titles:?}");
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    for width in [MIN_WINDOW_W, 560.0, 800.0] {
        for title in &titles {
            let shown = error_view(&mut text, &styles, width, title);
            let at = shown.iter().position(|t| &t.3 == title).expect("the title");
            let (y, max_w, style, _) = shown[at].clone();
            let detail = &shown[at + 1];
            let size = text.measure(style, max_w, title).unwrap();
            assert!(
                y + size.h <= detail.0,
                "{width}: {title:?} ends at {} and the detail begins at {}",
                y + size.h,
                detail.0
            );
        }
    }
}

/// Fynd 4. The question about Brev in the client's row says the whole
/// ("Nycklarna stannar i ... och sajten ser bara förseglade brev") when
/// it has room. In a window of the size the client opens with (1024
/// logical pixels, window.rs), with the public server as site and ID
/// service, it had room for an account's name of up to twelve characters
/// while the sentence said "Vy"; with "VyberWeb" it has room up to six.
#[test]
fn review_0114_the_brev_question_is_whole_for_the_names_it_was_whole_for() {
    assert!(read("crates/vy-shell/src/window.rs").contains("LogicalSize::new(1024.0, 720.0)"));
    let host = "vy-production-d83b.up.railway.app";
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    for (n, sealed) in (1..=12).flat_map(|n| [(n, true), (n, false)]) {
        let name = "a".repeat(n);
        let ask = Ask::Messaging {
            host,
            name: &name,
            service: host,
            unconfirmed: true,
            sealed,
        };
        let (_, what) = ask.row_lines();
        let (list, _, _) = draw_dialog(&mut text, &styles, &ask, 1024.0);
        let shown: Vec<String> = vy_dl::decode(&list)
            .unwrap()
            .iter()
            .filter_map(|op| match op {
                vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(shown[1], what[0], "a name of {n} characters");
    }
}

/// Fynd 5. docs/notes/vyberweb.md is true of the code and the spec: the
/// name the commit gives the tab processes in Windows is that of an
/// AppContainer profile (made only with `VY_SANDBOX=strict`, once, and
/// kept), not a desktop's; and six normative sentences name the client's
/// window "Vy:s fönster" (SPEC-11.3.5 to SPEC-11.3.11), so the note does
/// not say that none names the client.
#[test]
fn review_0114_the_note_is_true() {
    let note = read("docs/notes/vyberweb.md");
    let sandbox = read("crates/vy-sandbox/src/lib.rs");
    assert!(sandbox.contains("CreateAppContainerProfile("));
    assert!(
        !note.contains("skrivbord") || sandbox.contains("CreateDesktop"),
        "the note names a desktop, and the code makes none"
    );
    let spec = read("SPEC.md");
    let naming: Vec<&str> = spec
        .lines()
        .filter(|l| l.starts_with("- **[SPEC-") && l.contains("Vy:s fönster"))
        .map(|l| &l[5..l.find(']').unwrap()])
        .collect();
    // Seven since Brev step 2 added SPEC-11.3.12 (the sealed text's row),
    // eight with the gamepad's SPEC-11.3.14, nine with the sound list's
    // SPEC-11.3.15.
    assert_eq!(naming.len(), 9, "{naming:?}");
    assert!(
        !note.contains("Ingen normativ mening i specen namnger klienten"),
        "the note says no normative sentence names the client; {naming:?} do"
    );
}
