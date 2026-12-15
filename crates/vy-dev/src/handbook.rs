//! The build handbook (`vy-dev handbook`): one Markdown file with all a
//! person, or an assistant such as Claude in a chat, needs to build a Vy
//! page or game: how to work, then the guides and the frozen ABI as they
//! stand in the repository, put together so that it cannot drift from
//! them. `docs/BYGGHANDBOK.md` is this text, and a test fails when it is
//! not (the owner, 14 December 2026).

/// The parts after the preface: a title of the handbook's own, the
/// document as it stands in `docs/`, its headings one level down, and the
/// sections of it left out, by their headings: what is written for the
/// project rather than for one who builds a page (Arena's rules, the
/// owner's decisions, the server on Railway: granskning 0098, fynd 8).
pub type Part = (&'static str, &'static str, &'static [&'static str]);

/// The parts, in their order.
pub const PARTS: &[Part] = &[
    (
        "Arbetsgången: bygga, kontrollera, publicera",
        include_str!("../../../docs/DEVELOPING.md"),
        &[],
    ),
    (
        "SDK:t: skriva sidan",
        include_str!("../../../docs/SDK.md"),
        &[],
    ),
    (
        "Värdens anrop: ABI 1.0",
        include_str!("../../../docs/ABI-1.0.md"),
        &[],
    ),
    (
        "ABI 1.1: sprites och 3D-lagret",
        include_str!("../../../docs/ABI-1.1.md"),
        &[],
    ),
    (
        "ABI 1.2: muslåsningen",
        include_str!("../../../docs/ABI-1.2.md"),
        &[],
    ),
    (
        "ABI 1.3: ljud",
        include_str!("../../../docs/ABI-1.3.md"),
        &[],
    ),
    (
        "ABI 1.4: identitet",
        include_str!("../../../docs/ABI-1.4.md"),
        &[],
    ),
    (
        "ABI 1.5: ljus, glas och linjärt ljus",
        include_str!("../../../docs/ABI-1.5.md"),
        &[],
    ),
    (
        "Rum för flera spelare",
        include_str!("../../../docs/multiplayer/README.md"),
        &[
            "Det viktigaste att veta först",
            "Arena",
            "Vad som är ägarens beslut",
        ],
    ),
    (
        "Vy-ID",
        include_str!("../../../docs/identitet/README.md"),
        &["På Railway"],
    ),
    (
        "Ett spel från grunden",
        include_str!("../../../docs/SPEL.md"),
        &[],
    ),
];

/// The ABI versions under work (`SPEC.md`'s status line): a section whose
/// heading names one is left out wherever it stands, for a page built
/// after it would be refused by every client released (granskning 0098,
/// fynd 1). When one is frozen, its listing comes into [`PARTS`] and it
/// goes from here; `review_0098`'s test holds both to the status line.
pub const UNDER_WORK: &[&str] = &["1.6"];

/// What comes first: how to use the handbook, and how to work.
pub const PREFACE: &str = include_str!("handbook_preface.md");

/// The handbook: the preface, a table of the parts, and the parts.
pub fn handbook() -> String {
    let mut out = String::from(PREFACE.trim_end());
    out.push_str("\n\n## Delarna\n\n");
    for (k, (title, _, _)) in PARTS.iter().enumerate() {
        out.push_str(&format!("{}. {title}\n", k + 1));
    }
    for (k, (title, text, skip)) in PARTS.iter().enumerate() {
        out.push_str(&format!("\n\n# Del {}: {title}\n\n", k + 1));
        out.push_str(down(&leave_out(text, skip)).trim());
        out.push('\n');
    }
    out
}

/// A Markdown heading's level and title, outside code.
fn heading(line: &str) -> Option<(usize, &str)> {
    let level = line.chars().take_while(|&c| c == '#').count();
    let title = line[level..].strip_prefix(' ')?;
    (level > 0).then_some((level, title.trim()))
}

/// Whether a section with this title is left out: it is one of `skip`,
/// or it names an ABI version under work.
fn left_out(title: &str, skip: &[&str]) -> bool {
    skip.contains(&title)
        || UNDER_WORK
            .iter()
            .any(|v| title.contains(&format!("ABI {v}")) || title.contains(&format!("({v})")))
}

/// `text` without the sections [`left_out`]: from such a heading to the
/// next of its level or above.
fn leave_out(text: &str, skip: &[&str]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut code = false;
    let mut until: Option<usize> = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
        } else if !code {
            if let Some((level, title)) = heading(line) {
                if until.is_some_and(|l| level <= l) {
                    until = None;
                }
                if until.is_none() && left_out(title, skip) {
                    until = Some(level);
                }
            }
        }
        if until.is_none() {
            out.push_str(line);
            out.push('\n');
        }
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
            assert!(h.contains(&format!("\n## Vy ABI {v} ")), "{v}");
        }
        for v in UNDER_WORK {
            assert!(!h.contains(&format!("ABI {v}")), "{v}");
        }
    }

    /// A section that names a version under work goes, with what is under
    /// it, and so does one the part leaves out; the rest stays, and a
    /// heading in code is no heading.
    #[test]
    fn sections_under_work_and_left_out_go() {
        let t = "# A\n## Ljud (ABI 1.3)\nkept\n## Skugga (ABI 1.6)\ngone\n### Under\ngone\n\
                 ## Arena\ngone\n```\n## Arena\n```\n## B\nkept\n";
        assert_eq!(
            leave_out(t, &["Arena"]),
            "# A\n## Ljud (ABI 1.3)\nkept\n## B\nkept\n"
        );
    }
}
