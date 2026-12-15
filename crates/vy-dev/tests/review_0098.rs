//! Review 0098: the build handbook (`vy-dev handbook`, docs/BYGGHANDBOK.md).
//! The tests here are the reviewer's, not the branch's; each says what it
//! shows. A test that shows a finding to fix is ignored and fails with
//! `--ignored`.

use std::io::Read;
use std::process::{Command, Stdio};
use vy_dev::handbook::{handbook, PARTS};

const SPEC: &str = include_str!("../../../SPEC.md");
const M3: &str = include_str!("../../vy-sdk/src/m3.rs");
const CLI_MAIN: &str = include_str!("../../vy-cli/src/main.rs");

/// A file of the repository, read as the test runs.
fn repo_file(rel: &str) -> Option<String> {
    std::fs::read_to_string(format!("{}/../../{rel}", env!("CARGO_MANIFEST_DIR"))).ok()
}

/// Whether `word` stands in `text` as a whole word: no letter, digit or
/// `_` on either side.
fn has_word(text: &str, word: &str) -> bool {
    let inner = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(inner) && !after.is_some_and(inner)
    })
}

/// The status line at the top of SPEC.md: the minor versions it says are
/// frozen, and those under work with their appendix.
fn status() -> (Vec<u32>, Vec<(u32, char)>) {
    let line = SPEC
        .lines()
        .find(|l| l.contains("Status:"))
        .expect("SPEC.md has a status line");
    let (mut frozen, mut work) = (Vec::new(), Vec::new());
    for part in line.split(" · ") {
        let part = part.trim_start_matches("Status: ");
        let Some(rest) = part.strip_prefix("ABI 1.") else {
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        let Ok(minor) = digits.parse::<u32>() else {
            continue;
        };
        let rest = &rest[digits.len()..];
        if rest.starts_with(" fryst") {
            frozen.push(minor);
        } else if rest.starts_with(" under arbete") {
            let letter = rest
                .split("bilaga ")
                .nth(1)
                .and_then(|s| s.chars().next())
                .expect("a version under work names its appendix");
            work.push((minor, letter));
        }
    }
    (frozen, work)
}

/// The names a listing's tables write in backticks, up to the first
/// character that is not part of a name: imports, opcodes and fields such
/// as `dl_shade`, `SHADE` and `ao_radius`. Plain words (`depth`, `soft`)
/// are left out, since a page's own code may use them too.
fn listing_names(listing: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in listing.lines().filter(|l| l.starts_with('|')) {
        for (k, piece) in line.split('`').enumerate() {
            let name: String = piece
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            let starts_a_name = name.chars().next().is_some_and(|c| !c.is_ascii_digit());
            let distinct = name.contains('_')
                || (name.len() >= 3 && name.chars().all(|c| c.is_ascii_uppercase()));
            if k % 2 == 1 && starts_a_name && distinct && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// The public fields of `pub struct <name>` in `vy_sdk::m3`.
fn fields(name: &str) -> Vec<String> {
    let start = M3
        .find(&format!("pub struct {name} {{"))
        .unwrap_or_else(|| panic!("vy_sdk::m3 has no struct {name}"));
    let body = &M3[start..];
    let body = &body[..body.find("\n}").expect("the struct ends")];
    body.lines()
        .filter_map(|l| l.trim().strip_prefix("pub "))
        .filter_map(|l| l.split_once(':'))
        .map(|(f, _)| f.to_string())
        .collect()
}

/// Fynd 1 (a guard, green today). The handbook follows the status line of
/// SPEC.md, not a list in the code: the listing of every version the line
/// says is frozen is in it, under its own title one level down, and
/// nothing a version under work adds is: not its number, its appendix, its
/// ids or any name its listing adds. The branch's own test only looks for
/// "Vy ABI 1.6", and its other half is true from the preface alone. This
/// one fails the day SDK.md gets a section on 1.6 that the handbook takes
/// in, and the day 1.6 is frozen without its listing in the handbook.
#[test]
fn review_0098_the_handbook_follows_the_status_line_of_the_spec() {
    let h = handbook();
    let (frozen, work) = status();
    assert!(frozen.contains(&0), "the status line says 1.0 is frozen");
    for m in &frozen {
        assert!(
            h.contains(&format!("\n## Vy ABI 1.{m} ")),
            "ABI 1.{m} is frozen but its listing is not in the handbook"
        );
    }
    let mut known: Vec<String> = Vec::new();
    for m in &frozen {
        let listing = repo_file(&format!("docs/ABI-1.{m}.md")).expect("a frozen listing");
        known.extend(listing_names(&listing));
    }
    for (n, letter) in &work {
        let number = format!("ABI 1.{n}");
        assert!(!has_word(&h, &number), "the handbook names {number}");
        let appendix = format!("bilaga {letter}");
        assert!(!has_word(&h, &appendix), "the handbook names {appendix}");
        let ids = format!("SPEC-{letter}.");
        assert!(!h.contains(&ids), "the handbook cites {ids}");
        if let Some(listing) = repo_file(&format!("docs/ABI-1.{n}.md")) {
            for name in listing_names(&listing) {
                if !known.contains(&name) {
                    assert!(
                        !has_word(&h, &name),
                        "the handbook names `{name}` of {number}"
                    );
                }
            }
        }
    }
}

/// The headings went one level down and make a table of contents: the
/// title, then "Del k: <title>" for each part in the order "Delarna"
/// lists them, as the only top-level headings, and no heading more than
/// one level below the one before it. Green.
#[test]
fn review_0098_the_headings_make_a_table_of_contents() {
    let h = handbook();
    let mut code = false;
    let mut tops = Vec::new();
    let mut previous = 0;
    for line in h.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        let level = line.chars().take_while(|&c| c == '#').count();
        if code || level == 0 || !line[level..].starts_with(' ') {
            continue;
        }
        assert!(level <= previous + 1, "a heading jumps a level: {line:?}");
        previous = level;
        if level == 1 {
            tops.push(line.to_string());
        }
    }
    let mut want = vec!["# Bygghandbok för Vy".to_string()];
    for (k, (title, _, _)) in PARTS.iter().enumerate() {
        want.push(format!("# Del {}: {title}", k + 1));
        assert!(h.contains(&format!("\n{}. {title}\n", k + 1)), "{title}");
    }
    assert_eq!(tops, want);
}

/// Fynd 2. A 3D page cannot be written from the handbook alone: the
/// fields a page fills in `m3::Scene` and `m3::Mesh`, and the calls that
/// build a model, are not in it. Its listing of `SCENE` and `MESH` has
/// other names (`cx, cy`, `shadow_c`, `shadow_r`, `m[12]`, `flags`).
#[test]
fn review_0098_a_3d_page_can_be_written_from_the_handbook_alone() {
    let h = handbook();
    let mut missing: Vec<String> = Vec::new();
    for name in ["Scene", "Mesh"] {
        for f in fields(name) {
            if !has_word(&h, &f) {
                missing.push(format!("m3::{name}::{f}"));
            }
        }
    }
    for call in ["Model::new", ".vertex(", ".triangle(", "Mesh::new"] {
        if !h.contains(call) {
            missing.push(call.to_string());
        }
    }
    assert!(missing.is_empty(), "not in the handbook: {missing:?}");
}

/// Fynd 3. The handbook's way to see a page, `vy-cli render`, cannot show
/// a page with images or one that builds over several frames: neither
/// `--resource` nor `--frames` is in it.
#[test]
fn review_0098_the_handbook_renders_a_page_with_images_and_many_frames() {
    for flag in ["--resource <file>", "--frames MAX"] {
        assert!(CLI_MAIN.contains(flag), "vy-cli render has {flag}");
    }
    let h = handbook();
    for flag in ["--resource", "--frames"] {
        assert!(h.contains(flag), "the handbook never says {flag}");
    }
}

/// Fynd 7. `vy-dev handbook | head` panics when the reader stops reading.
#[test]
fn review_0098_the_handbook_to_a_closed_pipe_does_not_panic() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_vy-dev"))
        .arg("handbook")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut first = [0u8; 16];
    child.stdout.take().unwrap().read_exact(&mut first).unwrap();
    let out = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("panicked"), "{stderr}");
}
