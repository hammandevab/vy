//! `vy-dev new`: a page project a person or an agent can build at once.
//!
//! The project is a crate of its own (its own `[workspace]`, so it builds
//! inside any other project) on `vy-sdk`, with the wasm32 release profile
//! of the reference modules, a manifest draft in the form of
//! `conformance/manifests/*.json`, and a `CLAUDE.md` that holds the whole
//! loop, the rules, a summary of the SDK's API and the SDK's own README, so
//! a page-authoring agent needs nothing from the network.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// The SDK README, embedded so the scaffold's `CLAUDE.md` always carries the
/// README of the SDK this binary was built from.
pub const SDK_README: &str = include_str!("../../vy-sdk/README.md");

/// The git repository the SDK comes from without `--sdk`.
pub const SDK_GIT: &str = "https://github.com/hammandevab/vy";

/// The release tag of this `vy-dev`'s version: the workspace version, which
/// release.yml requires to be the release's tag. It exists only once that
/// version is released, so a project pins it only when this `vy-dev` does
/// not know the commit it was built from ([`SdkPin::Tag`]).
pub const SDK_TAG: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// The commit this `vy-dev` was built from, when its build said so:
/// `VY_BUILD_COMMIT`, the commit's whole id, which `tools/repro_env.sh`
/// sets for every release (`tools/build_release.sh`) and `windows-prov.yml`
/// sets for the Windows test build. A plain `cargo build` leaves it out.
pub const BUILD_COMMIT: Option<&str> = option_env!("VY_BUILD_COMMIT");

/// What a project made without `--sdk` depends on: the SDK of the `vy-dev`
/// that made it, so that the template and the SDK it is written against
/// are one, released or not.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SdkPin {
    /// `rev = "<commit>"`: the commit this `vy-dev` was built from, which
    /// is there as soon as it is on GitHub, released or not, and never
    /// moves.
    Commit(String),
    /// `tag = "v<version>"`: when this `vy-dev` does not know its commit,
    /// built from a copy of the source that is no checkout. The tag is
    /// there only for a released version.
    Tag,
}

impl SdkPin {
    /// The pin of a build whose `VY_BUILD_COMMIT` was `commit`: that commit
    /// when it is a whole id (40 lowercase hex digits, as `git rev-parse
    /// HEAD` gives it, and as cargo fetches it without asking for every
    /// branch), else the tag.
    pub fn of(commit: Option<&str>) -> SdkPin {
        match commit {
            Some(c)
                if c.len() == 40 && c.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) =>
            {
                SdkPin::Commit(c.to_string())
            }
            _ => SdkPin::Tag,
        }
    }

    /// The pin of this `vy-dev`: the commit its build named, else the one
    /// the source it was built from is at. A clone of the repository and
    /// what `cargo install --git` fetched are both a checkout, so that a
    /// `vy-dev` anybody has built themselves makes a project that builds.
    pub fn this_build() -> SdkPin {
        if BUILD_COMMIT.is_some() {
            return SdkPin::of(BUILD_COMMIT);
        }
        let at = std::process::Command::new("git")
            .args(["-C", env!("CARGO_MANIFEST_DIR"), "rev-parse", "HEAD"])
            .stderr(std::process::Stdio::null())
            .output();
        let said = at.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
        SdkPin::of(said.ok().as_deref())
    }

    /// The line in the project's `Cargo.toml`.
    pub fn dependency(&self) -> String {
        self.brings("vy-sdk")
    }

    /// The line that brings one of the repository's crates.
    pub fn brings(&self, krate: &str) -> String {
        match self {
            SdkPin::Commit(c) => format!("{krate} = {{ git = \"{SDK_GIT}\", rev = \"{c}\" }}"),
            SdkPin::Tag => format!("{krate} = {{ git = \"{SDK_GIT}\", tag = \"{SDK_TAG}\" }}"),
        }
    }

    /// What the project's `Dockerfile` fetches Vy's tools at: the same
    /// commit as the SDK, or the tag.
    pub fn git_ref(&self) -> String {
        match self {
            SdkPin::Commit(c) => c.clone(),
            SdkPin::Tag => format!("refs/tags/{SDK_TAG}"),
        }
    }

    /// What `vy-dev new` says of it.
    pub fn describe(&self) -> String {
        match self {
            SdkPin::Commit(c) => format!(
                "vy-sdk: {SDK_GIT} at commit {}, the one this vy-dev was built from; the first build fetches it (once, then cargo keeps it)",
                &c[..12]
            ),
            SdkPin::Tag => format!(
                "vy-sdk: {SDK_GIT} at tag {SDK_TAG}. This vy-dev does not know the commit it was built from (VY_BUILD_COMMIT), and the tag exists only if version {} is released: built from a checkout, make the project with --sdk <checkout>",
                env!("CARGO_PKG_VERSION")
            ),
        }
    }
}

/// File name of the manifest draft in a project.
pub const MANIFEST_FILE: &str = "manifest.json";

/// What `vy-dev new` writes.
#[derive(Clone, Debug)]
pub struct Scaffold {
    /// The directory to create (it may exist but must be empty).
    pub dir: PathBuf,
    /// Crate name and address segment ([`valid_name`]).
    pub name: String,
    /// A checkout of the Vy repository, to depend on `crates/vy-sdk` by
    /// path; without one the dependency is the git repository.
    pub sdk: Option<PathBuf>,
}

/// Names cargo refuses for a package or that would clash with the page's
/// own dependency: Rust's built-in crates, the SDK, and the device names
/// Windows reserves for files.
const RESERVED: &[&str] = &[
    "alloc",
    "core",
    "std",
    "test",
    "proc-macro",
    "proc_macro",
    "vy-sdk",
    "vy_sdk",
    "vy-abi",
    "vy_abi",
    "vy-rules",
    "vy_rules",
    "con",
    "prn",
    "aux",
    "nul",
    "com1",
    "com2",
    "com3",
    "com4",
    "com5",
    "com6",
    "com7",
    "com8",
    "com9",
    "lpt1",
    "lpt2",
    "lpt3",
    "lpt4",
    "lpt5",
    "lpt6",
    "lpt7",
    "lpt8",
    "lpt9",
];

/// A valid crate name and address segment: lowercase ASCII letters, digits,
/// `-` and `_`, starting with a letter, at most 64 characters, and not one
/// of the names cargo or Windows reserve.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !RESERVED.contains(&name)
}

/// A name derived from a directory name: lowercased, every other character
/// replaced by `-`, prefixed with `page-` when it does not start with a
/// letter, without a trailing `-`, and `page` when nothing is left.
pub fn derive_name(dir_name: &str) -> String {
    let mut name: String = dir_name
        .chars()
        .map(|c| match c.to_ascii_lowercase() {
            c if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' => c,
            _ => '-',
        })
        .collect();
    if !name.chars().next().is_some_and(|c| c.is_ascii_lowercase()) {
        name = format!("page-{name}");
    }
    name.truncate(64);
    let name = name.trim_end_matches('-').to_string();
    if valid_name(&name) {
        name
    } else if valid_name(&format!("page-{name}")) {
        format!("page-{name}")
    } else {
        "page".to_string()
    }
}

/// The library name cargo gives a crate: `-` becomes `_`. The module is
/// `<lib>.wasm`.
pub fn lib_name(crate_name: &str) -> String {
    crate_name.replace('-', "_")
}

pub use vy_bygg::template::{civil_date, display_name, today};

/// A path as a TOML basic string value: forward slashes, so a Windows
/// path needs no escaping, and `"` is never part of a path we accept.
fn toml_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

impl Scaffold {
    /// Write the project and return the files written. Fails, before
    /// writing anything, when `dir` exists and is not empty, when `name` is
    /// not [`valid_name`], or when `sdk` has no `crates/vy-sdk/Cargo.toml`.
    pub fn create(&self) -> Result<Vec<PathBuf>> {
        self.can_be()?;
        let sdk_dep = self.brings("vy-sdk")?;
        let name = self.name.as_str();
        // The page's own files are the template's (`vy_bygg::template`),
        // which the site's connector gives an assistant too.
        let [(lib_rs, lib_text), (manifest, manifest_text)] =
            vy_bygg::template::page(name, &today());
        let mut files = vec![
            (
                "Cargo.toml",
                CARGO_TOML
                    .replace("{name}", name)
                    .replace("{version}", env!("CARGO_PKG_VERSION"))
                    .replace("{sdk_dep}", &sdk_dep),
            ),
            (lib_rs, lib_text),
            (manifest, manifest_text),
            (".gitignore", GITIGNORE.to_string()),
            // The SDK README goes in last, so nothing in it is taken for a
            // placeholder.
            (
                "CLAUDE.md",
                CLAUDE_MD
                    .replace("{name}", name)
                    .replace("{lib}", &lib_name(name))
                    .replace("{sdk_readme}", SDK_README.trim_end()),
            ),
        ];
        files.extend(self.hosted());
        self.write(
            files
                .into_iter()
                .map(|(rel, text)| (rel, text.into_bytes())),
        )
    }

    /// The same for a game: a whole small one to begin one's own from, with
    /// its rules, its room and its figures ([`crate::game`]).
    pub fn create_game(&self) -> Result<Vec<PathBuf>> {
        self.can_be()?;
        let name = self.name.as_str();
        // Its three crates are of one workspace, and "rules" is what the
        // page calls the one in the middle.
        if name == "rules" || name == "room" {
            bail!("a game cannot be named {name:?}: a part of it is (--name sets another)");
        }
        let (sdk, rules) = (self.brings("vy-sdk")?, self.brings("vy-rules")?);
        let mut files = crate::game::files(name, &today(), |krate| {
            if krate == "vy-rules" { &rules } else { &sdk }.clone()
        });
        files.push((".gitignore", format!("{GITIGNORE}/bilder\n").into_bytes()));
        let told = crate::game::claude_md(name, &SdkPin::this_build());
        files.push(("CLAUDE.md", told.into_bytes()));
        files.extend(
            self.hosted()
                .into_iter()
                .map(|(rel, text)| (rel, text.into_bytes())),
        );
        self.write(files)
    }

    /// Whether the project can be made, before anything is written.
    fn can_be(&self) -> Result<()> {
        if !valid_name(&self.name) {
            bail!(
                "{:?} is not a valid page name: lowercase letters, digits, - and _, starting with a letter, not a name cargo reserves (--name sets it; the title users see is \"name\" in manifest.json)",
                self.name
            );
        }
        if self.dir.exists() {
            let mut entries = std::fs::read_dir(&self.dir)
                .with_context(|| format!("reading {}", self.dir.display()))?;
            if entries.next().is_some() {
                bail!("{} exists and is not empty", self.dir.display());
            }
        }
        Ok(())
    }

    /// The line of a `Cargo.toml` that brings one of Vy's crates: from the
    /// checkout, or from where this `vy-dev` came.
    fn brings(&self, krate: &str) -> Result<String> {
        let Some(sdk) = &self.sdk else {
            return Ok(SdkPin::this_build().brings(krate));
        };
        let sdk =
            std::path::absolute(sdk).with_context(|| format!("resolving {}", sdk.display()))?;
        let crate_dir = sdk.join("crates").join(krate);
        if !crate_dir.join("Cargo.toml").is_file() {
            bail!(
                "{} has no crates/{krate}/Cargo.toml: --sdk must name a checkout of {SDK_GIT}",
                sdk.display()
            );
        }
        let path = toml_path(&crate_dir);
        if path.contains('"') {
            bail!("{path}: a path with a quote cannot be written into Cargo.toml");
        }
        Ok(format!("{krate} = {{ path = \"{path}\" }}"))
    }

    /// What makes the project a site of its own on a host. An SDK on this
    /// computer is not in an image that is built elsewhere.
    fn hosted(&self) -> Vec<(&'static str, String)> {
        if self.sdk.is_some() {
            return Vec::new();
        }
        let vy = SdkPin::this_build().git_ref();
        vec![
            ("Dockerfile", dockerfile(&self.name, &vy)),
            (".dockerignore", DOCKERIGNORE.to_string()),
        ]
    }

    fn write(
        &self,
        files: impl IntoIterator<Item = (&'static str, Vec<u8>)>,
    ) -> Result<Vec<PathBuf>> {
        let mut written = Vec::new();
        for (rel, bytes) in files {
            let path = self.dir.join(rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
            written.push(path);
        }
        Ok(written)
    }
}

/// The project's own `Dockerfile`: the page as a site of its own on any
/// host that builds one, with Vy's tools fetched at `vy` (`docs/RAILWAY.md`).
pub fn dockerfile(name: &str, vy: &str) -> String {
    DOCKERFILE.replace("{name}", name).replace("{vy}", vy)
}

const DOCKERFILE: &str = r#"# syntax=docker/dockerfile:1
# {name} som en egen sajt. Railway, eller en annan värd som bygger en Dockerfile, behöver bara
# det här repot: https://github.com/hammandevab/vy/blob/main/docs/RAILWAY.md
#
#   docker build -t {name} . && docker run -p 8080:8080 {name}
#
# Sedan finns sidan på http://localhost:8080/webb/{name} och vy://localhost:8080/{name}.

# 1. Vy:s verktyg, vid samma commit som SDK:t i Cargo.toml. Steget är långt första gången och
#    ligger sedan kvar i värdens cache tills raden ARG VY ändras.
FROM rust:1.97-slim-bookworm AS verktyg
ENV RUSTUP_TOOLCHAIN=1.97.0 CARGO_NET_RETRY=10 CARGO_BUILD_JOBS=4
RUN apt-get update \
    && apt-get install -y --no-install-recommends git clang llvm \
    && rm -rf /var/lib/apt/lists/* \
    && rustup toolchain install 1.97.0 --profile minimal --target wasm32-unknown-unknown
ARG VY={vy}
WORKDIR /vy
RUN git init -q . \
    && for paus in 5 20 60 0; do \
         git fetch -q --depth 1 https://github.com/hammandevab/vy "$VY" && break; \
         [ "$paus" != 0 ] && sleep "$paus" || exit 1; \
       done \
    && git checkout -q FETCH_HEAD
RUN cargo build --release --locked -p vy-dev
# Webbvisningen, som visar sidan i en vanlig webbläsare.
RUN CC_wasm32_unknown_unknown=clang AR_wasm32_unknown_unknown=llvm-ar CARGO_TARGET_DIR=/vy/target \
      cargo build --release --locked --manifest-path tools/webb-prov/Cargo.toml --target wasm32-unknown-unknown \
    && tools/webb_site.sh target/wasm32-unknown-unknown/release/vy_webb_prov.wasm /webb

# 2. Sidan: byggd, kontrollerad mot ABI:t och manifestet, och signerad med en nyckel som ingen
#    behåller. Har projektet en mapp room/ byggs rummet med och läggs bredvid. Ett fel här
#    stoppar bygget, och den förra versionen ligger kvar hos värden.
FROM verktyg AS sida
WORKDIR /sida
COPY . .
RUN /vy/target/release/vy-dev build . --key /tmp/bygg.key --out /sajt/{name}.vyp \
    && cp -r /webb/webb /sajt/webb

# 3. Det som körs: sajten och ett program. Sidan signeras om när det startar, med utgivarens
#    nyckel: VY_KEY, eller en som skapas på volymen, eller en tillfällig.
FROM debian:bookworm-slim
COPY --from=verktyg /vy/target/release/vy-dev /usr/local/bin/vy-dev
COPY --from=sida /sajt /sajt
ENV PORT=8080
EXPOSE 8080
CMD ["vy-dev", "host", "/sajt"]
"#;

const DOCKERIGNORE: &str = "\
**/target
.git
**/*.key
**/*.vyp
";

const CARGO_TOML: &str = r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
publish = false
description = "A Vy page"

[lib]
crate-type = ["cdylib"]

[dependencies]
# The SDK as `vy-dev new` pinned it (vy-dev {version}).
{sdk_dep}

# The wasm32 release profile of the reference pages: small, no unwinding.
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
panic = "abort"
strip = true

[profile.dev]
panic = "abort"

# A page is its own workspace, even inside another project.
[workspace]
"#;

const GITIGNORE: &str = "/target\n*.key\n/preview*.png\n/semantic*.json\n*.vyp\n";

const CLAUDE_MD: &str = r##"# {name} – en Vy-sida

Du bygger en sida för **Vy**: en WebAssembly-modul som ritar sig själv genom ett litet värd-API.
Ingen HTML, ingen CSS, ingen JavaScript. Sidan är `src/lib.rs`, byggd på `vy-sdk`;
`manifest.json` beskriver den (namn, sammanfattning, capabilities, resurser, reservtext).
Allt du behöver för en vanlig sida står i den här filen: du behöver inget från nätet och ska inte hämta något.
Undantaget är ett spel eller en 3D-sida på en egen sajt ("Ut på nätet" nedan), när du når nätet.

## Loopen

1. Ändra `src/lib.rs` (och `manifest.json` om sidan behöver capabilities eller resurser).
2. `cargo build --release --target wasm32-unknown-unknown`
3. `vy-cli check-abi target/wasm32-unknown-unknown/release/{lib}.wasm`
4. `vy-cli render target/wasm32-unknown-unknown/release/{lib}.wasm --out preview.png --size 800x600 --grant ime --dump-semantic semantic.json`
   – `--grant` med de capabilities manifestet begär (`ime,net,storage`, …) och en
   `--resource <fil>` per resurs i manifestets ordning. `--size 400x700 --out preview-smal.png`
   prövar en smal vy.
5. Titta på `preview.png` (läs bilden) och `semantic.json`. Rätta och börja om från 1.
6. `vy-dev build` kontrollerar manifestet mot modulen och skriver det signerade paketet.

`cargo test` kör sidans egna tester nativt mot SDK:ts mock (ingen wasm-motor behövs).
Står `CARGO_TARGET_DIR` i miljön ligger modulen där i stället för under `target/`.
`vy-dev serve`, som den som startade dig kör, bygger om när du är klar och visar sidan på
`vy://localhost:8080/{name}`; du behöver inte starta något själv.

Du kör utan någon att fråga. Bash är begränsat till `cargo`, `vy-cli`, `vy-dev build` och `ls`;
filverktygen når bara den här katalogen. Avsluta med två meningar om vad du ändrade.

## Regler

- `#![no_std]` + `alloc` (`#![cfg_attr(not(test), no_std)]` så att `cargo test` fungerar).
  Bara `vy-sdk` som beroende; lägg inte till crates.
- Deterministisk: samma indata och fönster ger samma display list, byte för byte. Tid och slump
  bara via `now_ms` och `random`; inga egna klockor, inga statiska räknare som överlever en frame
  utan att vara tillstånd i sidan.
- Layout och tillstånd lever i modulen: en `layout()`-funktion räknar rektanglarna ur fönstret;
  `frame` ritar dem och `event` träfftestar mot samma rektanglar. Det finns ingen layoutmotor;
  `ui::Column`, `ui::Row` och `ui::split` staplar rektanglar.
- Använd komponenterna i `vy_sdk::ui` (textfält, knappar, kryssrutor, radioknappar, slider, lista,
  rullning) i stället för att rita egna kontroller; se *Komponenter* nedan.
- En semantisk nod (`f.sem.node`) för varje synlig text och kontroll, registrerad varje frame i
  ritordning, även utanför fönstret. Fokus ägs av värden: Tab når aldrig sidan, `Event::Focus`
  säger vilken nod som har fokus och sidan ritar ringen själv. Ett nod-id sidan väljer är negativt
  (`node_with_id(-1, …)`); välj fasta id för kontroller.
- Capabilities bara genom manifestet: `"capabilities": {"ime": {}, "net": {"origins":
  ["https://api.example"]}, "storage": {"quota_kb": 512}}`. Ett anrop utan beviljad capability ger
  `Err(VyError::Denied)` och sidan ska fortsätta fungera (visa det, krascha inte). `vy-cli render`
  nekar `fetch_begin` och lagring om du inte ger `--grant`, och även då svarar inget nät.
- `ime` i manifestet så snart sidan har ett textfält (`ui::TextBox`, `Role::Textbox`); startsidan
  begär det redan. Fältet sköter `ime_begin`/`ime_end` och `Event::TextInput` själv.
- Mät text med `text_measure` före ritning så att block följer på varandra; `max_w <= 0` betyder
  ingen radbrytning. `f.text` returnerar storleken på det som ritades.
- En panik stoppar sidan. Returnera `Err` och hantera `Err` från SDK:t i stället.
- Rör inte `[profile.release]` i `Cargo.toml`: paketet ska vara litet (sikta under 300 KB).

## Klart när

- `cargo build --release --target wasm32-unknown-unknown` går utan varningar.
- `vy-cli check-abi` slutar med `ABI 1.0: OK`. Ritar sidan sprites (`Frame::sprite`) står det
  `ABI 1.1: OK`, och då ska `manifest.json` säga `"abi": "1.1"`; låser den musen står det
  `ABI 1.2: OK` och `"abi": "1.2"`. `vy-dev build` vägrar annars.
- `vy-cli render` skriver bilden utan fel i loggen (raderna på stderr), och bilden visar det
  uppdraget bad om, i både 800x600 och 400x700.
- `semantic.json` har en nod för varje synlig text och kontroll.
- `vy-dev build` går igenom: manifestet beskriver modulen (`memory_max`, resurser, capabilities).
- `cargo test` är grönt.

## Ut på nätet

`Dockerfile` gör projektet till en egen sajt på en värd som bygger en sådan, till exempel Railway: en
push bygger sidan, kontrollerar den som `vy-dev build` och visar den i webbläsaren på `/webb/{name}` och
i VyberWeb på `/{name}`. Går bygget inte igenom ligger den förra versionen kvar. Saknar datorn `vy-dev`
och `vy-cli` är värdens bygge kontrollen: kör `cargo build` och `cargo test` före varje push. Byt aldrig
bara den ena av `rev` i `Cargo.toml` och `ARG VY` i `Dockerfile`: de är samma commit. Nycklar (`*.key`)
hör aldrig hemma i repot. Mer står i `docs/RAILWAY.md` i Vy:s repo.

En sida på en egen sajt får använda allt som finns, också det som är under arbete: vatten, väder och
figurer med skelett i 3D, ljud med plats, musik i lager, rum för flera spelare och sparat per konto. Det står i Vy:s bygghandbok med det nyaste, `docs/BYGGHANDBOK-NY.md`, på samma commit som
`rev` i `Cargo.toml`: `https://github.com/hammandevab/vy/blob/<rev>/docs/BYGGHANDBOK-NY.md`. Läs den när
uppdraget är ett spel eller en 3D-sida. En sida som ska visas i en släppt VyberWeb håller sig till det
som står i den här filen.

## Komponenter (`vy_sdk::ui`)

Allt finns i `vy_sdk::ui`; importera det sidan använder, t.ex. `use vy_sdk::ui::{self, Button, Input, Label, TextBox, Theme};`
(en import som inte används är en varning, och bygget ska gå utan varningar).

| Komponent | Nod | Gör |
| --- | --- | --- |
| `TextBox::new(id)`, `TextBox::multiline(id)` (typ `TextBox<Multiline>`) | `text` (fältets namn) + `textbox` | markör, markering (Skift, pekaren), Ctrl+A/C/X, inklistring, IME, radbrytning; `.text()`, `.set_text()`, `.with_max_len(n)`; `draw(f, r, &theme, Label::shown(etikettens_rektangel, "Namn"), platshållare)` för en etikett sidan ritar, `Label::hidden("Sök")` för ett namn som inte ritas |
| `Button::new(id)`, `Button::secondary(id)` | `button` | tryck, Enter, mellanslag |
| `Checkbox::new(id, checked)` | `checkbox` | tryck, mellanslag; `.checked` |
| `RadioGroup::new(first_id, n, selected)` | `radio` × n (id `first`, `first − 1`, …) | tryck, mellanslag; `.selected` |
| `Slider::new(id, min, max, value)` | `slider` ("Volym: 40") | dra, pilar, Page Up/Down, Home/End; `.value()` |
| `List::new(row_h)` | `list` + `listitem` per rad | ritar bara raderna i bild; pilar, Enter; `.selected()` |
| `ScrollView::new()` | – | klipper, hjul, tangenter, dragbar list; `.offset()`, `.reveal(r, vy, höjd)` |
| `Column::new(område, marginal, mellanrum)`, `Row::new(…)`, `ui::split::<N>(område, mellanrum)` | – | `next(h)`/`next(w)` ger nästa rektangel, `height()` vad ett kort behöver |

- Ett tema, byggt i `init`: `Theme::new()?` (ljust, svenska tillståndsord, 16 px). Andra färger:
  `Theme::custom(Palette { accent: …, ..Palette::LIGHT }, Font::Sans, 16.0)?`; `theme.words = Words::EN`.
- Samma form för alla: `x.draw(f, rektangel, &theme, …)` i `frame`,
  `x.event(&mut ui, rektangel, &theme, …) -> Response` i `event`, med samma rektangel.
  `List` tar raderna (`&items[..]` eller en egen `impl Rows`), `ScrollView` innehållets höjd.
- I `App::event`: `let mut ui = Input::new(event);`, ge `&mut ui` till varje komponent – inre före
  yttre (en lista eller ett fält i en `ScrollView` före den) – och returnera `ui.redraw()`. En
  komponent som använder en pekar-, tangent- eller texthändelse tar den; fokus tas aldrig. Sidans
  egna tangenter: `ui.unhandled()`.
- `Response`: `.activated()` (knapp, Enter i ett enradsfält, öppnad rad), `.changed()`, `.redraw()`.
- Fasta negativa id för allt fokuserbart (`-1`, `-2`, …) i den ordning Tab ska gå. Komponenten
  ritar sin fokusring själv.
- `List` och `ScrollView` har ingen fokuserbar roll: de tar tangenter efter ett tryck i dem, eller
  efter `set_active(true)`. När Tab flyttar fokus till en kontroll utanför bild i en `ScrollView`:
  `scroll.reveal(rektangel, vy, höjd)`.
- Rita ett fälts etikett själv ovanför med `f.text` och registrera den som `Role::Text`, före fältet.
- `ScrollView::draw` tar en closure; eftersom den är `Copy`: `let mut s = self.scroll;
  s.draw(f, vy, &t, höjd, |f| self.draw_content(f, &l))?; self.scroll = s;`.

## Determinism och budget

- Samma modul, indata och fönster ger samma display list, byte för byte. Tid bara via `now_ms()`
  och `dt_ms`, slump bara via `random()`; ingen `HashMap`, inga globala räknare.
- `frame` har 8 ms logisk tid, och värdens textformning räknas in; rasteriseringen av listan har
  samma budget räknad i pixlar. Rita bara det som syns, mät inte samma text många gånger per frame,
  sätt tak på listor och fält. `vy-dev build` varnar för en sida över budgeten och skriver sist hur
  mycket som är kvar till varje gräns (`room left: …`). Ta en varning där när den kommer.

## Vanliga misstag

| Misstag | Följd | Rätt |
| --- | --- | --- |
| Textfält utan `"ime": {}` i manifestet | sidan avvisas av konformanssviten; IME nekas | begär `ime` |
| Bild utan `w`/`h` i manifestet, eller fel storlek | manifestet valideras inte, bilden avvisas (`E_RESOURCE`) | bildens verkliga storlek i pixlar |
| Glömd semantisk nod | texten finns inte för skärmläsare, sök och markering | `f.sem.node(…)` för varje text; komponenterna för kontroller |
| Automatiskt id på en kontroll | fokus hamnar fel när en nod läggs till före | fasta negativa id |
| Obegränsad allokering per frame | minnet tar slut, budgeten spricker | tak på data, rita bara det som syns |
| `event` returnerar `false` efter en ändring | ingen ny bild | `ui.redraw()`, eller `true` när sidan ändrat något |
| `request_frame()` utan animation | sidan bränner CPU | bara medan något rör sig |
| `unwrap` och panik | fliken stoppas | returnera och hantera `Err` |
| Layout räknad på två ställen | träffytor och ritning glider isär | en `layout()` |

## API i korthet

`use vy_sdk::prelude::*;` ger `App`, `Window`, `Frame`, `Event`, `Modifiers`, `Capability`,
`Role`, `NodeId`, `Sem`, `Rect`, `Size`, `Color`, `Font`, `StyleId`, `ResourceId`, `Fit`, `Path`,
`VyError`, `Level`, `log`, `request_frame`, `text_style` och `text_measure`. Resten importeras
med namn: `use vy_sdk::{fetch_begin, fetch_poll, fetch_read, Method, state_get, state_put};`.

- `trait App`: `fn init(window: Window, abi_minor: i32) -> Result<Self, VyError>`,
  `fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError>`,
  `fn event(&mut self, event: Event<'_>) -> bool` (sant = rita om),
  `fn resize(&mut self, window: Window)`, `fn suspend(&mut self) -> i32` (valfri).
  `vy_sdk::export!(Typ);` sist i filen. `Window { width, height, scale }` i logiska pixlar.
- `Frame`: `rect(r, radius, color)`, `text(x, y, max_w, style, text) -> Size`,
  `image(r, ResourceId(i), Fit::Cover | Fit::Contain | Fit::Stretch)`, `path(&Path, color,
  stroke_w)` (`Path::new().move_to(x, y).line_to(x, y).quad_to(cx, cy, x, y).close()`),
  `clip_push(r, radius)`/`clip_pop()` eller `clipped(r, radius, |f| …)`, `group(role, r, text,
  |f| …)`, och `f.sem`: `node(role, r, text) -> NodeId`, `node_with_id(id, role, r, text)`,
  `begin`/`end`.
- `Role`: `Text`, `Heading`, `Link`, `Button`, `Textbox`, `Checkbox`, `Radio`, `List`,
  `ListItem`, `Image`, `Table`, `Row`, `Cell`, `Nav`, `Main`, `Region`, `Dialog`, `Menu`,
  `MenuItem`, `Tab`, `TabPanel`, `Progress`, `Slider`, `Separator`.
- `Event`: `PointerMove { x, y, buttons, modifiers }`, `PointerDown { x, y, button, modifiers }`,
  `PointerUp { … }`, `PointerLeave`, `Scroll { dx, dy, lines, modifiers }`,
  `KeyDown { code, modifiers, repeat }`, `KeyUp { code, modifiers }` (`code: i32`, `vy_sdk::event::key`), `TextInput { text }`,
  `ImeCompose { text, caret }`, `Focus { node, gained, keyboard }`,
  `FetchDone { request, status, bytes }`, `Visibility { visible }`,
  `PointerLock { locked, why }`, `PointerDelta { dx, dy, buttons, modifiers }` (ABI 1.2),
  `IdSigned { request, assertion }` (ABI 1.4),
  `Budget { used_ms, allowed_ms, last_warning }`, `Capability { cap, granted }`,
  `Unknown { kind, a, b, c, d }`. Tangentkoder (USB HID) i `vy_sdk::event::key`: `ENTER`,
  `ESCAPE`, `BACKSPACE`, `SPACE`, `DELETE`, `HOME`, `END`, `PAGE_UP`, `PAGE_DOWN`, `LEFT`,
  `RIGHT`, `UP`, `DOWN`.
- Text: `text_style(Font::Sans | Serif | Mono | Ui | Emoji | Resource(i), size_px, weight,
  color) -> StyleId` (vikt 1–1000, 400 normal, 700 fet), `text_measure(style, max_w, text) ->
  Size { w, h }`, `text_caret(style, text, byte_offset) -> (x, y)`;
  `f.text_centred(r, style, text)` ritar en rad mitt i en rektangel.
- Tal som text utan `format!` (som kostar modulen omkring 4 KB): `vy_sdk::num::push_int(&mut s,
  v)` och `push_decimal(&mut s, v, decimaler, ',')` för fixtal (`1995` med två decimaler blir
  `19,95`).
- Färg och geometri: `Color::rgb(r, g, b)`, `Color::rgba(r, g, b, a)`; `Rect::new(x, y, w, h)`
  med `right()`, `bottom()`, `contains(x, y)`, `inset(d)`, `offset(dx, dy)`;
  `vy_sdk::math::{floor, round, ceil, snap}`.
- Livscykel: `abi_version()`, `log(Level::Debug | Info | Warn | Error, text)`,
  `request_frame()` (nästa frame utan händelse, för animation), `exit(code)`,
  `now_ms() -> i64`, `random(&mut buf)`, `key_down(code) -> bool`.
- Inmatning (`ime`): `ime_begin(rect)`, `ime_end()`.
- Muslåsning (ABI 1.2, ingen capability): `pointer_lock(true)` när sidan hanterar ett klick eller
  en tangent som trycks ned (inte när den släpps); svaret kommer som `Event::PointerLock`, och
  medan musen är låst kommer rörelsen som `Event::PointerDelta`, en summa före varje frame. Escape släpper alltid.
  `pointer_lock(false)` släpper. En sida som låser musen ska ha `"abi": "1.2"` i manifestet.
- Ljud (ABI 1.3, i klienten från v0.6.0; ingen capability):
  `vy_sdk::snd::sample(&pcm, rate) -> SoundId` gör ett ljud av en kanal `i16`-prover som sidan
  själv räknat fram, `snd::play(id, left, right, pitch)` spelar det en gång (styrka 0–1 per kanal,
  takt 0,25–4), `snd::drop_sound(id)` släpper det. Inget hörs före ett tryck i sidan
  (`VyError::Gesture`) och bara medan fliken visas i ett fönster med fokus. Manifestet ska ha
  `"abi": "1.3"`.
- Identitet (ABI 1.4, från v0.7.0; capability `identity`): `vy_sdk::id::sign(&question) ->
  Result<i32, VyError>` ber klienten intyga för sidans server vem användaren är, över en fråga
  (1–1 024 byte) som servern har gjort. Fråga när sidan startar: den som har sagt ja förut får
  sitt intyg utan att trycka. `Err(VyError::Gesture)` betyder att klienten måste fråga
  användaren: visa då en knapp och fråga igen från dess klick (ett tryck räcker till en fråga).
  Svaret kommer som `Event::IdSigned { request, assertion }`, där `assertion` är `Ok(bytes)` att
  skicka till servern eller `Err(VyError::Denied | Net | Oom)`. Sidan kan inte pröva intyget;
  det gör servern.
  I en webbläsare visas "Logga in" bara för en sida som når sin egen server: begär både
  `identity` och `net`, och ha i modulen ett block på 128 byte som börjar `VY-SITE-ORIGIN ` (`ORIGIN` i
  `modules/arena/src/lib.rs` i Vy:s repo visar hur), så skriver `vy-dev host` in sajtens adress när den startar.
  Namnet står i intyget (`vy_sdk::id::said`), och `/_vy/keep/<sida>/` sparar åt den som är inloggad
  (`docs/identitet/README.md`, "Det en sida sparar").
- Ljus och glas i 3D-lagret (ABI 1.5, från v0.8.0; ingen capability): efter `Frame::scene` och
  alla `Frame::mesh`, i den ordningen, högst en `Frame::look(&m3::Look { exposure, bloom,
  bloom_from, haze })` (bilden i linjärt ljus, med glöd och tonkurva; färgerna räknas då som
  linjära), högst 16 `Frame::light(&m3::Light { at, color, reach })` (punktljus, färg 0–64) och
  sedan `Frame::glass(model, &m3::Glass::new(matrix, opacity))` (genomskinligt, eller med
  `additive: true` adderat, som eld; längst bort först). En `LOOK` kostar två enheter per pixel, och
  ett ljus gör det det når en fjärdedel dyrare. Manifestet ska ha `"abi": "1.5"`.
- Nät (`net`): `fetch_begin(Method::Get | Post | Put | Delete, url, body) -> Request`;
  svaret kommer som `Event::FetchDone`, därefter `fetch_poll(req)` (1 = klart) och
  `fetch_read(req, &mut buf) -> usize` tills 0; `fetch_cancel(req)`. Bara origins i manifestet.
- Lagring (`storage`): `state_put(key, bytes)`, `state_get(key, &mut buf) -> usize` (hela
  längden; `Err(VyError::Resource)` om nyckeln saknas), `state_delete(key)`.
- Navigering: `navigate(url, replace)` (`vy://` eller `https://`), `link_register(id, rect, url)`
  varje frame för en klickbar länk.
- Urklipp (`clipboard`): `clipboard_read(&mut buf)`, `clipboard_write(text)`.
- Komponenter: `vy_sdk::ui` (se *Komponenter* ovan) – `Theme`, `Palette`, `Words`, `Input`,
  `Response`, `TextBox` (radläget `Lines`: `OneLine` som standard, `Multiline`), `Button`
  (`ButtonKind`), `Checkbox`, `RadioGroup`, `Slider`, `List`, `Rows`, `ScrollView`, `Column`, `Row`,
  `split`, `CONTROL_H` (40, höjden på ett fält eller en knapp).
- Nativa tester: `vy_sdk::mock::reset()`, `mock::run_frame(&mut sida, dt) -> Result<u32, _>`
  (antal opkoder), `mock::with(|h| h.sem …)` för trädet; `h.caps.storage = true` med flera
  beviljar capabilities i mocken; `mock::as_copy_gesture(|| …)` kör en händelse under
  kopieringsgesten (Ctrl+C).

## vy-sdk

Det här är SDK:ts README, som den såg ut när `vy-dev` byggdes.

{sdk_readme}
"##;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        assert!(valid_name("min-sida"));
        assert!(valid_name("a1_b"));
        for bad in [
            "Min", "1a", "", "a b", "test", "std", "vy-sdk", "con", "lpt9",
        ] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(!valid_name(&"a".repeat(65)));
        assert_eq!(derive_name("Min Sida"), "min-sida");
        assert_eq!(derive_name("2024"), "page-2024");
        assert_eq!(derive_name("hej_då"), "hej_d");
        assert_eq!(derive_name("test"), "page-test");
        assert_eq!(derive_name("---"), "page");
        assert_eq!(lib_name("min-sida"), "min_sida");
        assert_eq!(display_name("min-sida"), "Min sida");
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_date(0), "1970-01-01");
        assert_eq!(civil_date(19_723), "2024-01-01");
        assert_eq!(civil_date(20_762), "2026-11-05");
        assert_eq!(civil_date(11_016), "2000-02-29");
        assert_eq!(today().len(), 10);
    }

    /// The tag a project pins when this `vy-dev` does not know its commit
    /// is `v` and the version in `[workspace.package]` of the root
    /// `Cargo.toml`, which release.yml requires the tag to be.
    #[test]
    fn sdk_tag_is_the_release_version() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
        let section = manifest
            .split("[workspace.package]")
            .nth(1)
            .expect("[workspace.package]");
        let version = section
            .lines()
            .find_map(|l| l.strip_prefix("version = \""))
            .and_then(|v| v.strip_suffix('"'))
            .expect("version in [workspace.package]");
        assert_eq!(SDK_TAG, format!("v{version}"));
        assert_eq!(
            SdkPin::Tag.dependency(),
            format!(
                "vy-sdk = {{ git = \"https://github.com/hammandevab/vy\", tag = \"v{version}\" }}"
            )
        );
    }

    /// A project without `--sdk` pins the SDK to the commit this `vy-dev`
    /// was built from (`VY_BUILD_COMMIT`), which is on GitHub whether or
    /// not its version is released; only a `vy-dev` that cannot find
    /// its commit pins the release tag. A commit is a whole id: anything
    /// else (a short id, a tag, a branch, nothing) gives the tag.
    #[test]
    fn sdk_is_pinned_to_the_commit_vy_dev_was_built_from() {
        let commit = "0123456789abcdef0123456789abcdef01234567";
        let pin = SdkPin::of(Some(commit));
        assert_eq!(pin, SdkPin::Commit(commit.to_string()));
        assert_eq!(
            pin.dependency(),
            format!(
                "vy-sdk = {{ git = \"https://github.com/hammandevab/vy\", rev = \"{commit}\" }}"
            )
        );
        assert!(pin.describe().contains("0123456789ab"));
        for not in [
            None,
            Some(""),
            Some("0123456789ab"),
            Some("v0.7.0"),
            Some("main"),
            Some("0123456789ABCDEF0123456789ABCDEF01234567"),
            Some("0123456789abcdef0123456789abcdef012345678"),
        ] {
            assert_eq!(SdkPin::of(not), SdkPin::Tag, "{not:?}");
        }
        assert!(SdkPin::Tag.describe().contains("--sdk"));
        // Built from a checkout without being told, it asks the checkout.
        if BUILD_COMMIT.is_none()
            && Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../.git")
                .exists()
        {
            assert!(matches!(SdkPin::this_build(), SdkPin::Commit(_)));
        }

        // What `create` writes is this build's pin.
        let dir = std::env::temp_dir().join(format!("vy-dev-sdk-pin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Scaffold {
            dir: dir.join("sida"),
            name: "sida".into(),
            sdk: None,
        }
        .create()
        .unwrap();
        let cargo = std::fs::read_to_string(dir.join("sida/Cargo.toml")).unwrap();
        let line = SdkPin::this_build().dependency();
        assert!(cargo.lines().any(|l| l == line), "{line} in {cargo}");
        assert!(cargo.contains(concat!("(vy-dev ", env!("CARGO_PKG_VERSION"), ")")));
        let _ = std::fs::remove_dir_all(&dir);

        // Every build that ships a `vy-dev` says its commit, whole: the
        // release (tools/build_release.sh sources tools/repro_env.sh) and
        // the Windows test build.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
        let repro = read("tools/repro_env.sh");
        assert!(repro.contains("VY_BUILD_COMMIT=$(git rev-parse HEAD 2> /dev/null || true)"));
        assert!(repro.contains("export VY_BUILD_COMMIT"));
        assert!(read("tools/build_release.sh").contains(". tools/repro_env.sh"));
    }

    /// The scaffold writes its files with the name filled in, refuses
    /// a non-empty directory, a checkout without the SDK and a bad name,
    /// and the `CLAUDE.md` carries the loop, the API summary and the SDK
    /// README.
    #[test]
    fn writes_a_project() {
        let dir = std::env::temp_dir().join(format!("vy-dev-scaffold-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let s = Scaffold {
            dir: dir.join("min-sida"),
            name: "min-sida".into(),
            sdk: Some(root.clone()),
        };
        let files = s.create().unwrap();
        assert_eq!(files.len(), 5);
        // An SDK on this computer is in no image: no Dockerfile.
        assert!(!dir.join("min-sida/Dockerfile").exists());
        let cargo = std::fs::read_to_string(dir.join("min-sida/Cargo.toml")).unwrap();
        assert!(cargo.contains("name = \"min-sida\""));
        assert!(cargo.contains("vy-sdk = { path = \""));
        assert!(cargo.contains("/crates/vy-sdk\" }"));
        assert!(!cargo.contains('\\'), "forward slashes only: {cargo}");
        assert!(cargo.contains("[workspace]"));
        let claude = std::fs::read_to_string(dir.join("min-sida/CLAUDE.md")).unwrap();
        assert!(claude.contains("release/min_sida.wasm"));
        assert!(claude.contains("vy://localhost:8080/min-sida"));
        assert!(claude.contains("# vy-sdk"));
        assert!(claude.contains("vy_sdk::export!(Page);"));
        assert!(!claude.contains("{lib}") && !claude.contains("{name}"));
        let lib = std::fs::read_to_string(dir.join("min-sida/src/lib.rs")).unwrap();
        assert!(lib.starts_with("//! min-sida: a Vy page"));
        let manifest = std::fs::read_to_string(dir.join("min-sida/manifest.json")).unwrap();
        let draft = vy_manifest::Draft::from_json(&manifest).unwrap();
        assert_eq!(draft.name, "Min sida");
        assert_eq!(draft.published, today());
        assert!(s.create().is_err(), "not empty");

        let git = Scaffold {
            dir: dir.join("annan"),
            name: "annan".into(),
            sdk: None,
        };
        git.create().unwrap();
        let cargo = std::fs::read_to_string(dir.join("annan/Cargo.toml")).unwrap();
        assert!(cargo.contains(&SdkPin::this_build().dependency()));
        // With one from the network, a Dockerfile that fetches the tools at
        // the same commit and keeps no key out of the repository.
        let docker = std::fs::read_to_string(dir.join("annan/Dockerfile")).unwrap();
        let vy = SdkPin::this_build().git_ref();
        assert!(docker.contains(&format!("\nARG VY={vy}\n")), "{docker}");
        assert!(docker.contains("--out /sajt/annan.vyp"));
        assert!(!docker.contains("{name}") && !docker.contains("{vy}"));
        assert!(
            !docker.contains("\\\\"),
            "one backslash ends a line: {docker}"
        );
        let ignored = std::fs::read_to_string(dir.join("annan/.dockerignore")).unwrap();
        assert!(ignored.lines().any(|l| l == "**/*.key"), "in every folder");
        let kept_out = std::fs::read_to_string(dir.join("annan/.gitignore")).unwrap();
        assert!(kept_out.lines().any(|l| l == "*.key"));
        let bad = Scaffold {
            dir: dir.join("x"),
            name: "x".into(),
            sdk: Some(dir.clone()),
        };
        assert!(bad.create().is_err(), "no SDK there");
        assert!(!dir.join("x").exists(), "nothing written");
        assert!(Scaffold {
            dir: dir.join("y"),
            name: "Y".into(),
            sdk: None
        }
        .create()
        .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The API summary in `CLAUDE.md` names every import the SDK exports,
    /// every event and every role, so it cannot drift from the SDK without
    /// this test failing.
    #[test]
    fn api_summary_covers_the_sdk() {
        let sdk = Path::new(env!("CARGO_MANIFEST_DIR")).join("../vy-sdk/src");
        let api = std::fs::read_to_string(sdk.join("api.rs")).unwrap();
        let mut names: Vec<String> = api
            .lines()
            .filter_map(|l| l.strip_prefix("pub fn "))
            .map(|l| l.split('(').next().unwrap().to_string())
            .collect();
        assert!(names.len() >= 20, "{names:?}");
        let events = std::fs::read_to_string(sdk.join("event.rs")).unwrap();
        let body = events.split("pub enum Event<'a> {").nth(1).unwrap();
        let body = body.split("\n}\n").next().unwrap();
        names.extend(
            body.lines()
                .map(str::trim)
                .filter(|l| l.chars().next().is_some_and(|c| c.is_ascii_uppercase()))
                .map(|l| {
                    l.split([' ', ',', '{', '('])
                        .next()
                        .unwrap()
                        .trim_end_matches(',')
                        .to_string()
                }),
        );
        let roles = std::fs::read_to_string(sdk.join("sem.rs")).unwrap();
        let body = roles.split("pub enum Role {").nth(1).unwrap();
        let body = body.split("\n}\n").next().unwrap();
        names.extend(
            body.lines()
                .map(str::trim)
                .filter_map(|l| l.split_once(" = role::").map(|(n, _)| n.to_string())),
        );
        // The components: every type and function `vy_sdk::ui` re-exports
        // (constants aside).
        let ui = std::fs::read_to_string(sdk.join("ui/mod.rs")).unwrap();
        for line in ui.lines().filter_map(|l| l.strip_prefix("pub use ")) {
            let list = line.split_once("::").map_or(line, |(_, rest)| rest);
            names.extend(
                list.trim_matches(|c| c == '{' || c == '}' || c == ';')
                    .split(',')
                    .map(str::trim)
                    .filter(|n| n.chars().any(|c| c.is_ascii_lowercase()))
                    .map(str::to_string),
            );
        }
        assert!(names.iter().any(|n| n == "TextBox"), "{names:?}");
        // What a version under work adds is not in the template until a
        // client with it is released (crate::handbook::UNDER_WORK): Brev's
        // answer, of ABI 1.7, the events of sealed text, of 1.8, and the
        // gamepad's, of 1.9.
        let under_work = ["MsgDone", "MsgSize", "MsgSent", "MsgShow", "Pad"];
        for version in ["1.7", "1.8", "1.9"] {
            assert!(crate::handbook::UNDER_WORK.contains(&version));
        }
        for name in under_work {
            assert!(names.iter().any(|n| n == name), "{name}");
            assert!(!CLAUDE_MD.contains(name), "{name} is of an ABI under work");
        }
        names.retain(|n| !under_work.contains(&n.as_str()));
        for name in &names {
            assert!(
                CLAUDE_MD.contains(&format!("`{name}"))
                    || CLAUDE_MD.contains(&format!(" {name}("))
                    || CLAUDE_MD.contains(&format!("`{name}`")),
                "CLAUDE.md does not mention {name}"
            );
        }
    }
}
