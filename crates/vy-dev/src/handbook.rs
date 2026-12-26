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

/// What the newest edition has besides ([`newest`]): the way with a site of
/// one's own, which shows a page in a browser whatever ABI it is built for,
/// and the listings of the versions under work.
pub const NEWEST: &[Part] = &[
    (
        "En egen sajt på Railway",
        include_str!("../../../docs/RAILWAY.md"),
        &[],
    ),
    (
        "Grafikmotorn: allt en 3D-scen kan ha",
        include_str!("../../../docs/3d-lager/MOTORN.md"),
        &[],
    ),
    (
        "Ett tecknat 3D-spel från början till slut",
        include_str!("../../../docs/3d-lager/SPEL.md"),
        &[],
    ),
    (
        "ABI 1.6 (under arbete)",
        include_str!("../../../docs/ABI-1.6.md"),
        &[],
    ),
    (
        "ABI 1.7 (under arbete): Brev",
        include_str!("../../../docs/ABI-1.7.md"),
        &[],
    ),
    (
        "ABI 1.8 (under arbete): förseglad text",
        include_str!("../../../docs/ABI-1.8.md"),
        &[],
    ),
    (
        "ABI 1.9 (under arbete): figurer, många av dem, och handkontroll",
        include_str!("../../../docs/ABI-1.9.md"),
        &[],
    ),
    (
        "ABI 1.10 (under arbete): ljud i rymden",
        include_str!("../../../docs/ABI-1.10.md"),
        &[],
    ),
];

/// The ABI versions under work (`SPEC.md`'s status line): a section whose
/// heading names one is left out wherever it stands, for a page built
/// after it would be refused by every client released (granskning 0098,
/// fynd 1). When one is frozen, its listing comes into [`PARTS`] and it
/// goes from here; `review_0098`'s test holds both to the status line.
pub const UNDER_WORK: &[&str] = &["1.6", "1.7", "1.8", "1.9", "1.10"];

/// What comes first: how to use the handbook, and how to work.
pub const PREFACE: &str = include_str!("handbook_preface.md");

/// What the newest edition begins with, before the preface of both.
const NEWEST_FIRST: &str = include_str!("handbook_newest.md");

/// The handbook: the preface, a table of the parts, and the parts.
pub fn handbook() -> String {
    let parts: Vec<&Part> = PARTS.iter().collect();
    put_together(PREFACE.trim_end(), &parts, UNDER_WORK)
}

/// The newest edition: all of the handbook, with the sections on versions
/// under work and [`NEWEST`]. For a page on a site of one's own, which a
/// browser shows there, pinned to the commit it was built from
/// (`docs/BYGGHANDBOK-NY.md`).
pub fn newest() -> String {
    let parts: Vec<&Part> = PARTS.iter().chain(NEWEST).collect();
    let (title, rest) = PREFACE.split_once('\n').unwrap_or((PREFACE, ""));
    let (how, sections) = rest.split_once("\n## ").unwrap_or((rest, ""));
    let first = format!(
        "{title}, med det nyaste\n\n{}\n\n{}\n\n## {}",
        how.trim()
            .replace("`vy-dev handbook`", "`vy-dev handbook --newest`"),
        NEWEST_FIRST.trim(),
        sections.trim_end()
    );
    put_together(&first, &parts, &[])
}

fn put_together(first: &str, parts: &[&Part], under_work: &[&str]) -> String {
    let mut out = String::from(first);
    out.push_str("\n\n## Delarna\n\n");
    for (k, (title, _, _)) in parts.iter().enumerate() {
        out.push_str(&format!("{}. {title}\n", k + 1));
    }
    for (k, (title, text, skip)) in parts.iter().enumerate() {
        out.push_str(&format!("\n\n# Del {}: {title}\n\n", k + 1));
        out.push_str(down(&leave_out(text, skip, under_work)).trim());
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
/// or it names one of the ABI versions `under_work`.
fn left_out(title: &str, skip: &[&str], under_work: &[&str]) -> bool {
    skip.contains(&title)
        || under_work
            .iter()
            .any(|v| title.contains(&format!("ABI {v}")) || title.contains(&format!("({v})")))
}

/// `text` without the sections [`left_out`]: from such a heading to the
/// next of its level or above.
fn leave_out(text: &str, skip: &[&str], under_work: &[&str]) -> String {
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
                if until.is_none() && left_out(title, skip, under_work) {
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
    /// Part 11 (docs/SPEL.md) names other parts by number and files by
    /// path: each part it names is the one it means, and each file is
    /// there, at the root, in Arena or in Hopp 3D (granskning 0105, fynd 6).
    #[test]
    fn the_game_part_names_parts_and_files_that_are_there() {
        let text = include_str!("../../../docs/SPEL.md");
        let meant: &[(usize, &str)] = &[
            (1, "Arbetsgången"),
            (2, "SDK"),
            (4, "3D"),
            (5, "mus"),
            (6, "ljud"),
            (8, "ljus"),
            (9, "Rum"),
        ];
        let mut named = 0;
        for (at, _) in text.match_indices("del ") {
            let n: String = text[at + 4..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            let Ok(n) = n.parse::<usize>() else {
                continue;
            };
            let (_, word) = meant
                .iter()
                .find(|(k, _)| *k == n)
                .unwrap_or_else(|| panic!("del {n}: say which it is in this test"));
            let title = PARTS[n - 1].0.to_lowercase();
            assert!(title.contains(&word.to_lowercase()), "del {n} is {title}");
            named += 1;
        }
        assert!(named >= 10, "{named}");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = 0;
        for piece in text.split('`').skip(1).step_by(2) {
            let path = piece.split(' ').next().unwrap_or("");
            let is_path = path.contains('/')
                && !path.contains("::")
                && !path.contains('{')
                && !path.starts_with("http")
                && path
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
            if !is_path || path.starts_with("target/") || path.starts_with("undan/") {
                continue;
            }
            let there = [".", "modules/arena", "modules/hopp3d"]
                .iter()
                .any(|base| root.join(base).join(path).exists());
            assert!(there, "{path} is nowhere");
            files += 1;
        }
        assert!(files >= 10, "{files}");
    }

    /// Part 1 tells someone with no checkout how to begin on Windows, and
    /// how to publish on vyber.se with the limits the site has: each
    /// number and reserved name is the server's own (`vy_serve::sidor`),
    /// so the part cannot drift from it. And how to build without Rust,
    /// with the build service's limits and the site's (`vy_bygg`,
    /// `vy_serve::bygg`).
    #[test]
    fn part_one_starts_on_windows_and_publishes_with_the_sites_limits() {
        let text = PARTS[0].1;
        let section = |heading: &str| {
            let (_, rest) = text
                .split_once(&format!("\n## {heading}\n"))
                .unwrap_or_else(|| panic!("no section {heading}"));
            rest.split("\n## ").next().unwrap()
        };
        let start = section("Kom igång på Windows");
        for said in [
            "rustup target add wasm32-unknown-unknown",
            "VyberWeb-Windows-provbygge.zip",
            "vy-dev new min-sida",
            "vy-cli check-abi",
            "vy-cli render",
            "vy-dev handbook --out",
        ] {
            assert!(start.contains(said), "{said}");
        }
        assert!(!start.contains("--sdk") && !start.contains("git clone"));

        let vyber = section("Publicera på vyber.se");
        for said in [
            "vy://www.vyber.se/publicera",
            "vy-dev publish --save-key",
            "VY_PUBLISH_KEY",
            "vy-dev unpublish <sida>",
            "publish.key",
            "Börja om",
            "Inte påslaget än",
            ".sidor.vyber.se/<sida>",
        ] {
            assert!(vyber.contains(said), "{said}");
        }
        let mib = |b: u64| b >> 20;
        let rows = [
            format!(
                "| Ett paket | {} MiB, och {} MiB uppackat |",
                mib(vy_serve::SIDOR_MAX_PACKAGE as u64),
                mib(vy_serve::SIDOR_MAX_UNPACKED)
            ),
            format!("| Sidor per konto | {} |", vy_serve::SIDOR_MAX_PAGES),
            format!(
                "| Paket per konto, sammanlagt | {} MiB |",
                mib(vy_serve::SIDOR_MAX_ACCOUNT_BYTES)
            ),
            format!(
                "| Uppladdningar | {} i timmen per konto, en åt gången |",
                vy_serve::SIDOR_UPLOADS_PER_HOUR
            ),
        ];
        for row in &rows {
            assert!(vyber.contains(row.as_str()), "{row}");
        }
        assert_eq!(vy_serve::SIDOR_MAX_TOKENS, 5);
        assert!(vyber.contains("| Publiceringsnycklar | fem per konto |"));
        let names = vyber
            .lines()
            .find(|l| l.starts_with("| Kontots namn |"))
            .expect("the row of names");
        for name in vy_serve::SIDOR_RESERVED {
            assert!(names.contains(&format!("`{name}`")), "{name}");
        }
        let page = vyber
            .lines()
            .find(|l| l.starts_with("| En sidas namn |"))
            .expect("the row of a page's name");
        assert!(page.contains("1–64 tecken") && page.contains("`index`"));
        assert!(vy_serve::sidor_page_name_ok(&"a".repeat(64)));
        assert!(!vy_serve::sidor_page_name_ok(&"a".repeat(65)));
        assert!(!vy_serve::sidor_page_name_ok("index"));
        assert_eq!(vy_serve::sidor_label("ada_l"), "ada-l");
        assert!(vyber.contains("`ada_l` publicerar på `ada-l.sidor.vyber.se`"));

        // Building without Rust, with the build service's own limits and
        // the site's (vy_bygg::files, vy_serve::bygg).
        let remote = section("Bygga utan Rust");
        for said in [
            "vy-dev build --remote",
            "vy-dev publish --remote",
            "`res/`",
            "`publish.key`",
            "Börja om",
        ] {
            assert!(remote.contains(said), "{said}");
        }
        let rows = [
            format!(
                "| Filerna | högst {} källfiler, {} MiB källkod och {} MiB resurser och data |",
                vy_bygg::files::MAX_SOURCES,
                vy_bygg::files::MAX_SOURCE_BYTES >> 20,
                vy_bygg::files::MAX_RESOURCE_BYTES >> 20
            ),
            format!(
                "| Byggen | {} i timmen och {} om dygnet per konto, ett åt gången |",
                vy_serve::BYGG_BUILDS_PER_HOUR,
                vy_serve::BYGG_BUILDS_PER_DAY
            ),
            format!(
                "| Ett bygge | {} s processortid, {} s i allt |",
                vy_bygg::CPU_SECONDS,
                vy_bygg::WALL_SECONDS
            ),
            format!(
                "| Resultatet | sparas på sajten i {} minuter |",
                vy_serve::BYGG_KEEP_MS / 60_000
            ),
        ];
        for row in &rows {
            assert!(remote.contains(row.as_str()), "{row}");
        }

        // Building with an assistant through the site's connector (steg
        // 3), with the connector's address and its limits.
        let connector = section("Bygg med en assistent genom vyber.se");
        for said in [
            &format!("https://www.vyber.se{}", vy_serve::MCP_PATH)[..],
            "claude mcp add --transport http vyber",
            "vy://www.vyber.se/koppla",
            "vy://www.vyber.se/publicera",
            "Granska",
            "Godkänn",
            "vy_build",
            "vy_publish",
            "Börja om",
        ] {
            assert!(connector.contains(said), "{said}");
        }
        assert_eq!(vy_serve::SIDOR_MAX_ASSISTANTS, 5);
        assert!(connector.contains("| Assistenter | fem per konto |"));
        assert_eq!(vy_serve::MCP_WAIT_S, 200);
        assert!(connector.contains("i högst 200 s"));
        assert_eq!(vy_serve::MCP_PENDING_MS, 10 * 60 * 1000);
        assert!(connector.contains("| Koden | gäller i tio minuter |"));
    }

    #[test]
    fn the_handbook_in_docs_is_made_from_its_parts() {
        let kept = include_str!("../../../docs/BYGGHANDBOK.md");
        assert!(
            kept == handbook(),
            "docs/BYGGHANDBOK.md is not as its parts are: run cargo run -p vy-dev -- handbook --out docs/BYGGHANDBOK.md"
        );
    }

    /// `docs/BYGGHANDBOK-NY.md` is the newest edition as the documents
    /// stand. It has every listing there is, the sections on what is under
    /// work, and the way with a site of one's own; it says first what that
    /// costs; and its parts have the numbers they have in the other one,
    /// for the documents name parts by number.
    #[test]
    fn the_newest_edition_has_what_is_under_work_and_says_so() {
        let kept = include_str!("../../../docs/BYGGHANDBOK-NY.md");
        let h = newest();
        assert!(
            kept == h,
            "docs/BYGGHANDBOK-NY.md is not as its parts are: run cargo run -p vy-dev -- handbook --newest --out docs/BYGGHANDBOK-NY.md"
        );
        for v in ["1.0", "1.1", "1.2", "1.3", "1.4", "1.5"]
            .iter()
            .chain(UNDER_WORK)
        {
            assert!(h.contains(&format!("\n## Vy ABI {v} ")), "{v}");
        }
        for said in [
            "### Handkontroll (ABI 1.9, under arbete)",
            "New Project → Deploy from GitHub repo",
            "| `clouds` |",
            "`mall/`",
        ] {
            assert!(h.contains(said), "{said}");
        }
        let first = &h[..h.find("## Till dig som hjälper").unwrap()];
        for said in [
            "kan ändras",
            "samma commit",
            "webbläsare",
            "BYGGHANDBOK.md",
            "`vy-dev handbook --newest`",
            "Så arbetar ni när inget är installerat",
            "warning: a frame was drawn only in part",
        ] {
            assert!(first.contains(said), "{said}");
        }
        for (k, (title, _, _)) in PARTS.iter().enumerate() {
            assert!(
                h.contains(&format!("\n# Del {}: {title}\n", k + 1)),
                "{title}"
            );
        }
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
            leave_out(t, &["Arena"], UNDER_WORK),
            "# A\n## Ljud (ABI 1.3)\nkept\n## B\nkept\n"
        );
        assert!(leave_out(t, &["Arena"], &[]).contains("## Skugga (ABI 1.6)\ngone\n### Under"));
    }
}
