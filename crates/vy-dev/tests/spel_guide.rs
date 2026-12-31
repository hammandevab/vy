//! `docs/3d-lager/SPEL.md`, the guide to a whole drawn 3D game, against
//! what it is about (SPEC §2, principle 2): the files it points at are
//! there, the calls it puts in order are the SDK's and in the order the
//! layer takes them, and the figures it gives are the page's own.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// What stands between backquotes in `text`, line by line.
fn quoted(text: &str) -> Vec<&str> {
    text.lines()
        .flat_map(|l| l.split('`').skip(1).step_by(2))
        .collect()
}

#[test]
fn the_guide_points_at_files_that_are_there() {
    let guide = read("docs/3d-lager/SPEL.md");
    let mut seen = 0;
    for path in quoted(&guide) {
        let first = path.split('/').next().unwrap_or("");
        if matches!(first, "modules" | "docs" | "crates" | "conformance") && path.contains('/') {
            assert!(root().join(path).exists(), "{path}");
            seen += 1;
        }
    }
    assert!(seen >= 9, "{seen}");
}

/// The order of the layer's parts is the one `vy_dl` holds a list to: each
/// call the guide names is a method of the SDK's `Frame`, and the pages it
/// is about make theirs in that order.
#[test]
fn the_guide_has_the_layers_order() {
    let guide = read("docs/3d-lager/SPEL.md");
    let part = guide
        .split("## 5. Listan, i ordning")
        .nth(1)
        .and_then(|s| s.split("Allt utom").next())
        .and_then(|s| s.split("(`E_DL_STATE`):").nth(1))
        .expect("the section");
    let order = quoted(part);
    assert_eq!(order.len(), 24, "{order:?}");
    let frame = read("crates/vy-sdk/src/frame.rs");
    for call in &order {
        assert!(frame.contains(&format!("pub fn {call}(")), "{call}");
    }
    let lib = read("modules/kulle/src/lib.rs");
    let layer = lib.split("fn picture(").nth(1).expect("fn picture");
    let layer = layer.split("\n    }\n").next().expect("its body");
    let at: Vec<(usize, &str)> = order
        .iter()
        .filter_map(|call| layer.find(&format!("f.{call}(&")).map(|at| (at, *call)))
        .collect();
    assert!(at.len() >= 6, "{at:?}");
    assert!(at.windows(2).all(|w| w[0].0 < w[1].0), "{at:?}");
}

/// The times the guide calls fair are the ones the game uses.
#[test]
fn the_guides_times_are_the_games() {
    let guards = read("modules/kulle/rules/src/guards.rs");
    assert!(guards.contains("    warn: 0.95,"));
    let guide = read("docs/3d-lager/SPEL.md");
    let early = format!("{}", vy_sdk::fight::EARLY).replace('.', ",");
    assert!(guide.contains(&format!("{early} s")), "{early}");
    let people = read("modules/kulle/src/people.rs");
    assert!(people.contains("fn blow("));
}
