//! The build handbook (`vy-dev handbook`): one Markdown file with all a
//! person, or an assistant such as Claude in a chat, needs to build a Vy
//! page or game: how to work, then the guides and the frozen ABI as they
//! stand in the repository, put together so that it cannot drift from
//! them. `docs/BYGGHANDBOK.md` is this text, and a test fails when it is
//! not (the owner, 14 December 2026).

/// The parts after the preface: a title of the handbook's own and the
/// document as it stands in `docs/`, its headings one level down.
pub const PARTS: &[(&str, &str)] = &[
    (
        "Arbetsgången: bygga, kontrollera, publicera",
        include_str!("../../../docs/DEVELOPING.md"),
    ),
    ("SDK:t: skriva sidan", include_str!("../../../docs/SDK.md")),
    (
        "Värdens anrop: ABI 1.0",
        include_str!("../../../docs/ABI-1.0.md"),
    ),
    (
        "ABI 1.1: sprites och 3D-lagret",
        include_str!("../../../docs/ABI-1.1.md"),
    ),
    (
        "ABI 1.2: muslåsningen",
        include_str!("../../../docs/ABI-1.2.md"),
    ),
    ("ABI 1.3: ljud", include_str!("../../../docs/ABI-1.3.md")),
    (
        "ABI 1.4: identitet",
        include_str!("../../../docs/ABI-1.4.md"),
    ),
    (
        "ABI 1.5: ljus, glas och linjärt ljus",
        include_str!("../../../docs/ABI-1.5.md"),
    ),
    (
        "Rum för flera spelare",
        include_str!("../../../docs/multiplayer/README.md"),
    ),
    ("Vy-ID", include_str!("../../../docs/identitet/README.md")),
];

/// What comes first: how to use the handbook, and how to work.
pub const PREFACE: &str = include_str!("handbook_preface.md");

/// The handbook: the preface, a table of the parts, and the parts.
pub fn handbook() -> String {
    let mut out = String::from(PREFACE.trim_end());
    out.push_str("\n\n## Delarna\n\n");
    for (k, (title, _)) in PARTS.iter().enumerate() {
        out.push_str(&format!("{}. {title}\n", k + 1));
    }
    for (k, (title, text)) in PARTS.iter().enumerate() {
        out.push_str(&format!("\n\n# Del {}: {title}\n\n", k + 1));
        out.push_str(down(text).trim());
        out.push('\n');
    }
    out
}

/// `text` with every heading one level down, but in code, where a `#`
/// is no heading.
fn down(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 64);
    let mut code = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        }
        if !code && line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
            out.push('#');
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `docs/BYGGHANDBOK.md` is the handbook as the documents stand: run
    /// `cargo run -p vy-dev -- handbook --out docs/BYGGHANDBOK.md` after
    /// changing one of them.
    #[test]
    fn the_handbook_in_docs_is_made_from_its_parts() {
        let kept = include_str!("../../../docs/BYGGHANDBOK.md");
        assert!(
            kept == handbook(),
            "docs/BYGGHANDBOK.md is not as its parts are: run cargo run -p vy-dev -- handbook --out docs/BYGGHANDBOK.md"
        );
    }

    /// A heading goes one level down, and a `#` in code does not.
    #[test]
    fn headings_go_down_and_code_stays() {
        let t = "# A\n## B\n```rust\n#![no_std]\n# not a heading\n```\n#nope\n";
        assert_eq!(
            down(t),
            "## A\n### B\n```rust\n#![no_std]\n# not a heading\n```\n#nope\n"
        );
    }

    /// Every released ABI's listing is in it, and none under work.
    #[test]
    fn the_handbook_has_the_released_abi_and_no_more() {
        let h = handbook();
        for v in ["1.0", "1.1", "1.2", "1.3", "1.4", "1.5"] {
            assert!(h.contains(&format!("ABI {v}")), "{v}");
        }
        assert!(!h.contains("Vy ABI 1.6"));
    }
}
