//! The game template as the connector gives it (`vy_new_page` with `game`):
//! `modules/kulle`, which `vy-dev new --game` writes as a project, made into
//! the files of one page, as the build service takes them. The rules lie in
//! `src/rules.rs` and `src/rules/` instead of in a crate of their own, and
//! the page has no room on the site: one plays alone.
//!
//! An assistant that begins from it sends only what it has changed
//! (`vy_build`'s `from`): the figures and pictures are three megabytes that
//! never go through a chat.

use vy_bygg::files::MANIFEST;
use vy_bygg::template::display_name;

macro_rules! kulle {
    ($as:ident: $($file:literal),* $(,)?) => {
        [$(($file, $as!(concat!("../../../../modules/kulle/", $file)))),*]
    };
}

/// The figures and the pictures.
const FILES: [(&str, &[u8]); 5] = [
    (
        "res/gnista.png",
        include_bytes!("../../../../modules/kulle/res/gnista.png"),
    ),
    (
        "res/hjalte.png",
        include_bytes!("../../../../modules/kulle/res/hjalte.png"),
    ),
    (
        "res/vakt.png",
        include_bytes!("../../../../modules/kulle/res/vakt.png"),
    ),
    (
        "res/hjalte.vyt",
        include_bytes!("../../../../modules/kulle/res/hjalte.vyt"),
    ),
    (
        "res/vakt.vyt",
        include_bytes!("../../../../modules/kulle/res/vakt.vyt"),
    ),
];

/// The page's sources.
const PAGE: [(&str, &str); 8] = kulle![include_str:
    "src/lib.rs",
    "src/fx.rs",
    "src/menu.rs",
    "src/people.rs",
    "src/sounds.rs",
    "src/steg.rs",
    "src/words.rs",
    "src/world.rs",
];

/// The rules', and where they lie in the page.
const RULES: [(&str, &str); 3] = [
    (
        "src/rules.rs",
        include_str!("../../../../modules/kulle/rules/src/lib.rs"),
    ),
    (
        "src/rules/guards.rs",
        include_str!("../../../../modules/kulle/rules/src/guards.rs"),
    ),
    (
        "src/rules/hill.rs",
        include_str!("../../../../modules/kulle/rules/src/hill.rs"),
    ),
];

const DRAFT: &str = include_str!("../../../../conformance/manifests/kulle.json");

/// About how many bytes the files are.
pub(crate) fn length() -> usize {
    let texts = PAGE.iter().chain(&RULES).map(|(_, t)| t.len());
    let files = FILES.iter().map(|(_, b)| b.len());
    DRAFT.len() + texts.sum::<usize>() + files.sum::<usize>()
}

/// Every file of a game called `name`, begun on `date`.
pub(crate) fn files(name: &str, date: &str) -> Vec<(String, Vec<u8>)> {
    let mut out = vec![(MANIFEST.to_string(), manifest(name, date).into_bytes())];
    for (path, text) in PAGE {
        out.push((path.into(), page(path, text, name).into_bytes()));
    }
    for (path, text) in RULES {
        out.push((path.into(), rules(text).into_bytes()));
    }
    for (path, bytes) in FILES {
        out.push((path.into(), bytes.to_vec()));
    }
    out
}

/// `text` without the module of tests, which the service does not run.
fn untested(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace("#[cfg(test)]\nmod tests;\n", "")
}

/// `text` with every path that begins with `rules::` from the page's root.
fn from_root(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("rules::") {
        let (before, at) = rest.split_at(i);
        out.push_str(before);
        let part_of_more = before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | ':'));
        if !part_of_more {
            out.push_str("crate::");
        }
        out.push_str("rules::");
        rest = &at["rules::".len()..];
    }
    out.push_str(rest);
    out
}

fn page(path: &str, text: &str, name: &str) -> String {
    let mut text = from_root(&untested(text));
    if path == "src/lib.rs" {
        text = text
            .replace("mod people;\n", "mod people;\npub mod rules;\n")
            .replace("env!(\"CARGO_PKG_NAME\")", &format!("\"{name}\""))
            .replace("const ROOMS: bool = true;", "const ROOMS: bool = false;")
            .replace("up to four in the same room, a pause", "a pause")
            .replace("`rules/src/lib.rs`", "`src/rules.rs`")
            .replace("`rules/src/guards.rs`", "`src/rules/guards.rs`")
            .replace("`rules/src/hill.rs`", "`src/rules/hill.rs`");
        // What the page has not got is not in its list.
        let gone = ["| `rules/src/tests.rs`", "| `room/`"];
        let kept = text.lines().filter(|l| !gone.iter().any(|g| l.contains(g)));
        text = kept.collect::<Vec<_>>().join("\n") + "\n";
    } else if path == "src/words.rs" {
        text = text.replace(
            "TITLE: &str = \"Kullen\"",
            &format!("TITLE: &str = \"{}\"", display_name(name)),
        );
    }
    text
}

fn rules(text: &str) -> String {
    untested(text)
        .replace("#![cfg_attr(not(test), no_std)]\n", "")
        .replace("extern crate alloc;\n", "")
        .replace("crate::", "crate::rules::")
        .replace("vy_rules::", "vy_sdk::")
        .replace(
            " The tests in `tests.rs`\n//! walk into every corner of it.",
            "\n//! Walk into every corner of it: nobody is to be stuck there.",
        )
        .replace("a hill, guards round the beacon at its top, and up to four\n//! who light it again.", "a hill, guards round the beacon at its top, and the\n//! one who lights it again.")
        .replace("//! The same code runs in the page and in the room on the server\n//! (`vy_sdk::room`), so nothing here", "//! Nothing here")
        .replace("//! - Here is the world, one step of it, and what the room needs to know.", "//! - Here is the world and one step of it. A game with a server of its own\n//!   runs the same code in a room there (`vy_sdk::room`); this one has none.")
}

/// The draft with the game's own name, for a page that asks nobody for
/// anything: what it keeps lies on the computer.
fn manifest(name: &str, date: &str) -> String {
    let mut draft: serde_json::Value =
        serde_json::from_str(DRAFT).expect("the example's draft is JSON");
    let title = display_name(name);
    draft["name"] = title.clone().into();
    draft["published"] = date.into();
    draft["capabilities"] = serde_json::json!({"ime": {}, "storage": {"quota_kb": 512}});
    if let Some(d) = draft.as_object_mut() {
        d.remove("source_url");
    }
    for field in ["fallback", "summary"] {
        let text = draft[field].as_str().unwrap_or_default();
        let text = text
            .replace("# Kullen", &format!("# {title}"))
            .replace(
                "Spelas ensam eller upp till fyra i samma rum, med",
                "Spelas med",
            )
            .replace(
                " Reglerna är en egen del som körs likadant i sidan och på servern.",
                "",
            );
        draft[field] = text.into();
    }
    for r in draft["resources"].as_array_mut().into_iter().flatten() {
        let path = r["path"].as_str().unwrap_or_default();
        r["path"] = path.replace("../../modules/kulle/", "").into();
    }
    serde_json::to_string_pretty(&draft).unwrap_or_default() + "\n"
}

/// What a file is, in its own first words: the first line of its `//!`.
pub(crate) fn about(path: &str, bytes: &[u8]) -> String {
    let text = if path.starts_with("src/") {
        std::str::from_utf8(bytes).unwrap_or_default()
    } else {
        ""
    };
    let mut said = String::new();
    for line in text.lines().map_while(|l| l.strip_prefix("//!")) {
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        said.push_str(line);
        said.push(' ');
    }
    let said = match path {
        MANIFEST => "the draft: name, summary, what the page may do, the files it has",
        "res/hjalte.vyt" => "the hero: a skeleton, a skin, a sword and fifteen movements",
        "res/vakt.vyt" => "a guard: a skeleton, a skin and seven movements",
        "res/hjalte.png" | "res/vakt.png" => "its painted image",
        "res/gnista.png" => "a spark",
        _ => said.split(". ").next().unwrap_or_default().trim(),
    };
    format!("{} bytes. {}", bytes.len(), said)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vy_bygg::files::Files;

    #[test]
    fn the_game_is_one_page_that_the_service_takes() {
        let all = files("min-kulle", "2026-12-31");
        let held = Files::new(all.clone()).expect("the files hold");
        assert_eq!(held.draft().name, "Min kulle");
        assert_eq!(held.resources.len(), 5);
        for (path, text) in &held.sources {
            for not in ["vy_rules", "cfg(test)", "CARGO_PKG_NAME", "Kullen\""] {
                assert!(!text.contains(not), "{path} has {not}");
            }
        }
        let root = &held.sources["src/lib.rs"];
        assert!(root.contains("pub mod rules;") && root.contains("ROOMS: bool = false"));
        assert!(root.contains("PAGE: &str = \"min-kulle\""));
        assert!(!root.contains("`room/`"));
        assert!(root.contains("const STARTS: bool = false;"));
        assert!(root.contains("concat!(\"min-kulle\", \"-home\")"));
        // Nothing says that there is a room, a server or a test there is not.
        for not in ["rum", "server", "fyra"] {
            let draft = held.manifest.to_lowercase();
            assert!(!draft.contains(not), "the draft says {not}");
        }
        for (path, text) in &held.sources {
            for not in [
                "in the same room",
                "up to four",
                "tests.rs",
                "rules/src/",
                "on the server",
            ] {
                assert!(!text.contains(not), "{path} says {not}");
            }
        }
        assert!(held.sources["src/words.rs"].contains("TITLE: &str = \"Min kulle\""));
        assert!(!held.manifest.contains("localhost") && !held.manifest.contains("identity"));
        for (path, bytes) in &all {
            let said = about(path, bytes);
            assert!(said.len() > 14 && said.len() < 400, "{path}: {said}");
        }
    }

    /// A file more in the game is a file more here.
    #[test]
    fn all_of_the_games_sources_come_along() {
        let game = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules/kulle");
        for (dir, many) in [("src", PAGE.len()), ("rules/src", RULES.len())] {
            let there = std::fs::read_dir(game.join(dir)).unwrap();
            let there = there.map(|f| f.unwrap().file_name().into_string().unwrap());
            let there: Vec<String> = there.filter(|f| f != "tests.rs").collect();
            assert_eq!(there.len(), many, "{dir}: {there:?}");
        }
        let bytes: usize = files("a", "2026-12-31").iter().map(|(_, b)| b.len()).sum();
        assert!(bytes.abs_diff(length()) < 40_000, "{bytes} {}", length());
    }

    /// Set `VY_GAME_OUT` to a folder, and the files are written there, to be
    /// built by hand as the service builds them.
    #[test]
    fn the_games_files_can_be_looked_at() {
        let Ok(dir) = std::env::var("VY_GAME_OUT") else {
            return;
        };
        for (path, bytes) in files("min-kulle", "2026-12-31") {
            let at = std::path::Path::new(&dir).join(path);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, bytes).unwrap();
        }
    }
}
