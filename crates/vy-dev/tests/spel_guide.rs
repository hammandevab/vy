//! `docs/3d-lager/SPEL.md`, the guide to a whole drawn 3D game, against
//! what it is about (SPEC §2, principle 2): the files it points at are
//! there, the calls it puts in order are the SDK's and in the order the
//! layer takes them, and the figures it gives are the pages' own.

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
    for page in ["djupet", "hamnen", "angen"] {
        let lib = read(&format!("modules/{page}/src/lib.rs"));
        let layer = lib.split("fn layer(").nth(1).expect("fn layer");
        let layer = layer.split("\n    }\n").next().expect("its body");
        let at: Vec<(usize, &str)> = order
            .iter()
            .filter_map(|call| layer.find(&format!("f.{call}(&")).map(|at| (at, *call)))
            .collect();
        assert!(at.len() >= 10, "{page}: {at:?}");
        assert!(at.windows(2).all(|w| w[0].0 < w[1].0), "{page}: {at:?}");
    }
}

/// The times the guide calls fair are the ones the games use.
#[test]
fn the_guides_times_are_the_games() {
    let sim = read("modules/angen/src/sim.rs");
    for line in [
        "pub(crate) const WARN: f32 = 0.75;",
        "pub(crate) const THORN_WARN: f32 = 1.0;",
        "const MERCY: f32 = 0.9;",
        "const EARLY: f32 = 0.22;",
        "self.hold = 0.035;",
        "[(0.46, 0.18, 1.0), (0.58, 0.24, 2.0)]",
    ] {
        assert!(sim.contains(line), "{line}");
    }
    let figures = read("modules/hamnen/src/figures.rs");
    assert!(figures.contains(r#"("Hugg", through(h.t, bite, long, [0.26, 0.56, 1.05]))"#));
}
