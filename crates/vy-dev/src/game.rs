//! `vy-dev new --game`: a whole small game to begin one's own from.
//!
//! It is `modules/kulle` of this repository, file for file: the game that is
//! built, drawn and played by the tests is the one a project gets. What is
//! different is what has to be: the three `Cargo.toml` and the manifest, with
//! the project's name in them, and where the pictures and figures lie.

use crate::scaffold::{display_name, SdkPin};

/// The figures and pictures: where the example has them, and where the
/// project does.
const FILES: [(&str, &str, &[u8]); 5] = [
    (
        "../../modules/dacket/res/gnista.png",
        "res/gnista.png",
        include_bytes!("../../../modules/dacket/res/gnista.png"),
    ),
    (
        "../../modules/dacket/res/svardsman-0.png",
        "res/hjalte.png",
        include_bytes!("../../../modules/dacket/res/svardsman-0.png"),
    ),
    (
        "../../modules/hamnen/res/skugga-0.png",
        "res/vakt.png",
        include_bytes!("../../../modules/hamnen/res/skugga-0.png"),
    ),
    (
        "../../modules/djupet/res/svardsman.vyt",
        "res/hjalte.vyt",
        include_bytes!("../../../modules/djupet/res/svardsman.vyt"),
    ),
    (
        "../../modules/hamnen/res/skugga.vyt",
        "res/vakt.vyt",
        include_bytes!("../../../modules/hamnen/res/skugga.vyt"),
    ),
];

macro_rules! kulle {
    ($($file:literal),* $(,)?) => {
        [$(($file, include_str!(concat!("../../../modules/kulle/", $file)))),*]
    };
}

/// The game's own text files.
const TEXTS: [(&str, &str); 15] = kulle![
    "rules/src/lib.rs",
    "rules/src/guards.rs",
    "rules/src/hill.rs",
    "rules/src/tests.rs",
    "room/src/lib.rs",
    "src/lib.rs",
    "src/fx.rs",
    "src/menu.rs",
    "src/people.rs",
    "src/sounds.rs",
    "src/steg.rs",
    "src/tests.rs",
    "src/words.rs",
    "src/world.rs",
    "shots.txt",
];

/// The line in `src/words.rs` with what the game is called.
const TITLE: &str = "TITLE: &str = \"Kullen\"";

const MANIFEST: &str = include_str!("../../../conformance/manifests/kulle.json");

/// The manifest draft: the example's, with the project's name and files.
pub fn manifest(name: &str, date: &str) -> String {
    let mut text = MANIFEST.replace("\r\n", "\n");
    for (theirs, ours, _) in FILES {
        text = text.replace(theirs, ours);
    }
    let mut out = String::new();
    for line in text.lines() {
        let key = line.trim_start();
        let line = if key.starts_with("\"name\":") {
            format!("  \"name\": \"{}\",", display_name(name))
        } else if key.starts_with("\"published\":") {
            format!("  \"published\": \"{date}\",")
        } else if key.starts_with("\"source_url\":") {
            // The project is not in this repository. It is the last line, so
            // the comma before it goes too.
            out.truncate(out.trim_end().trim_end_matches(',').len());
            out.push('\n');
            continue;
        } else {
            line.replace("\"# Kullen", &format!("\"# {}", display_name(name)))
        };
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// Everything in the project but its `CLAUDE.md`, `.gitignore` and
/// `Dockerfile`: where it lies and what is in it. `crate_at` is the line of a
/// `Cargo.toml` that brings one of Vy's crates.
pub fn files(
    name: &str,
    date: &str,
    crate_at: impl Fn(&str) -> String,
) -> Vec<(&'static str, Vec<u8>)> {
    let fill = |text: &str| {
        text.replace("{name}", name)
            .replace("{sdk}", &crate_at("vy-sdk"))
            .replace("{rules}", &crate_at("vy-rules"))
            .into_bytes()
    };
    let mut out = vec![
        ("Cargo.toml", fill(CARGO_TOML)),
        ("rules/Cargo.toml", fill(RULES_TOML)),
        ("room/Cargo.toml", fill(ROOM_TOML)),
        (
            crate::scaffold::MANIFEST_FILE,
            manifest(name, date).into_bytes(),
        ),
    ];
    for (file, text) in TEXTS {
        let mut text = text.replace("\r\n", "\n");
        for (theirs, ours, _) in FILES {
            // `src/tests.rs` reads them from beside itself.
            let theirs = theirs.replace("../../modules/", "../../");
            text = text.replace(&theirs, &format!("../{ours}"));
        }
        // The title is the game's name, when it has room in every window.
        let title = display_name(name);
        if title.chars().count() <= 16 {
            text = text.replace(TITLE, &TITLE.replace("Kullen", &title));
        }
        out.push((file, text.into_bytes()));
    }
    out.extend(FILES.map(|(_, ours, bytes)| (ours, bytes.to_vec())));
    out
}

/// What an agent, or a person, is told of the project.
pub fn claude_md(name: &str, pin: &SdkPin) -> String {
    CLAUDE_MD
        .replace("{name}", name)
        .replace("{lib}", &crate::scaffold::lib_name(name))
        .replace("{git}", crate::scaffold::SDK_GIT)
        .replace("{ref}", &pin.git_ref())
}

const CARGO_TOML: &str = r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
publish = false
description = "A Vy game"

[lib]
crate-type = ["cdylib"]

[dependencies]
# Vy's crates are of one commit, here, in rules/ and in room/, and the
# Dockerfile's ARG VY is the same.
{sdk}
# The game itself: `rules::` in the page.
rules = { package = "{name}-rules", path = "rules" }

[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
panic = "abort"
strip = true

# The room module runs on a server, where what a call costs counts and the
# size of the module hardly does.
[profile.room]
inherits = "release"
opt-level = 3

[profile.dev]
panic = "abort"

# Those who play the rules without a picture go through the game many times.
[profile.test]
opt-level = 2

# The page, its rules and the room module that runs the rules on a server.
[workspace]
members = ["rules", "room"]
"#;

const RULES_TOML: &str = r#"[package]
name = "{name}-rules"
version = "0.1.0"
edition = "2021"
publish = false
description = "The game's rules, the same to the bit in the page and in its room"

[dependencies]
{rules}
"#;

const ROOM_TOML: &str = r#"[package]
name = "{name}-room"
version = "0.1.0"
edition = "2021"
publish = false
description = "The rules behind the functions a room server calls"

[lib]
crate-type = ["cdylib"]

[dependencies]
rules = { package = "{name}-rules", path = "../rules" }
{rules}
"#;

const CLAUDE_MD: &str = include_str!("game_claude.md");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_manifest_is_the_projects() {
        let text = manifest("mitt-spel", "2027-01-02");
        let draft = vy_manifest::Draft::from_json(&text).unwrap();
        assert_eq!(draft.name, "Mitt spel");
        assert_eq!(draft.resources.len(), FILES.len());
        for (r, (_, ours, _)) in draft.resources.iter().zip(FILES) {
            assert_eq!(r.path, ours);
        }
        assert!(text.contains("\"2027-01-02\""));
        assert!(!text.contains("source_url") && !text.contains("modules/"));
        assert!(draft.fallback.unwrap().starts_with("# Mitt spel\n"));
    }

    /// Nothing in a project reaches out of it, and no file says the
    /// example's crate name.
    #[test]
    fn the_files_are_the_projects_own() {
        for (file, bytes) in files("mitt-spel", "2027-01-02", |c| format!("{c} = \"1\"")) {
            let Ok(text) = String::from_utf8(bytes) else {
                continue;
            };
            for not in ["kulle-", "kulle_", "kulle.", "modules/", "../../", "{name}"] {
                assert!(!text.contains(not), "{file} says {not}");
            }
            if file == "src/words.rs" {
                assert!(text.contains("TITLE: &str = \"Mitt spel\""));
            }
        }
    }
}
