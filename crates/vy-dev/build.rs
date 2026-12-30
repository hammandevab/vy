//! Gathers the kit a page is built with, so that `vy-dev` can lay it into a
//! project (`src/kit.rs`): the sources of `vy-sdk`, `vy-abi` and `vy-rules`
//! without their tests, and a `Cargo.toml` for each that needs no
//! workspace. The repository they come from is close to a gigabyte of
//! history; they are one megabyte.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

const CRATES: [&str; 3] = ["vy-abi", "vy-rules", "vy-sdk"];

fn main() {
    let here = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let crates = here.join("..");
    println!("cargo:rerun-if-changed=build.rs");
    source_commit(&here);
    let workspace = read(&crates.join("../Cargo.toml"));
    let mut files = BTreeMap::new();
    for name in CRATES {
        let dir = crates.join(name);
        println!("cargo:rerun-if-changed={}", dir.display());
        files.insert(
            format!("{name}/Cargo.toml"),
            manifest(&read(&dir.join("Cargo.toml")), &workspace),
        );
        module(&dir, "src/lib.rs", name, &mut files);
    }
    let mut out = String::from("&[\n");
    for (path, text) in files {
        writeln!(out, "    ({path:?}, {text:?}),").expect("to a string");
    }
    out.push(']');
    let to = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo")).join("kit.rs");
    fs::write(to, out).expect("writing the kit");
}

/// The commit the kit is gathered at, for a build that is not told its own
/// (`VY_BUILD_COMMIT`): asked here and not when the tool runs, when the
/// checkout may have moved on.
fn source_commit(here: &Path) {
    println!("cargo:rerun-if-env-changed=VY_BUILD_COMMIT");
    if env::var_os("VY_BUILD_COMMIT").is_some_and(|v| !v.is_empty()) {
        return;
    }
    let git = |args: &[&str]| {
        let out = Command::new("git").arg("-C").arg(here).args(args).output();
        let out = out.ok().filter(|o| o.status.success())?;
        Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    if let Some(commit) = git(&["rev-parse", "HEAD"]) {
        println!("cargo:rustc-env=VY_SOURCE_COMMIT={commit}");
    }
    // It grows with every commit and every change of branch.
    let log = git(&["rev-parse", "--git-path", "logs/HEAD"]).map(|p| here.join(p));
    if let Some(log) = log.filter(|p| p.is_file()) {
        println!("cargo:rerun-if-changed={}", log.display());
    }
}

/// As text with `\n`, whatever git made of it on this computer.
fn read(path: &Path) -> String {
    fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n")
}

/// The file `rel` of the crate in `dir` and every module it names, but
/// those that are only there for tests; they are taken out of the text too,
/// for `cargo fmt` looks for the file of every `mod` it sees.
fn module(dir: &Path, rel: &str, krate: &str, files: &mut BTreeMap<String, String>) {
    let text = read(&dir.join(rel));
    let lines: Vec<&str> = text.lines().collect();
    let mut kept: Vec<&str> = Vec::new();
    for line in &lines {
        let name = line
            .trim_start_matches("pub ")
            .trim_start_matches("pub(crate) ")
            .strip_prefix("mod ")
            .and_then(|l| l.strip_suffix(';'));
        let Some(name) = name else {
            // One that is written another way would be left out unseen.
            let code = line.split("//").next().unwrap_or("").trim();
            let odd = code.ends_with(';') && code.split_whitespace().any(|w| w == "mod");
            assert!(!odd, "{krate}/{rel}: `{line}`: write it as `mod name;`");
            kept.push(line);
            continue;
        };
        // Its attributes and its documentation stand right over it.
        let from = kept
            .iter()
            .rposition(|l| !(l.starts_with("#[") || l.starts_with("//")))
            .map_or(0, |i| i + 1);
        let tests = ["#[cfg(test)]", "#[cfg(all(test,"];
        if kept[from..]
            .iter()
            .any(|l| tests.iter().any(|t| l.starts_with(t)))
        {
            kept.truncate(from);
            continue;
        }
        let path = kept[from..]
            .iter()
            .find_map(|l| l.strip_prefix("#[path = \"")?.strip_suffix("\"]"));
        kept.push(line);
        let beside = Path::new(rel).parent().expect("in src");
        let stem = Path::new(rel).file_stem().and_then(|s| s.to_str());
        let own = match stem {
            Some("lib" | "mod") => beside.to_path_buf(),
            stem => beside.join(stem.expect("a name")),
        };
        let found = match path {
            Some(p) => beside.join(p),
            None if dir.join(own.join(format!("{name}.rs"))).is_file() => {
                own.join(format!("{name}.rs"))
            }
            None => own.join(name).join("mod.rs"),
        };
        let found = found.to_str().expect("a name in ASCII").replace('\\', "/");
        module(dir, &found, krate, files);
    }
    // One empty line at most where a module was, and none at the end.
    let mut text = String::new();
    for line in kept {
        if line.is_empty() && (text.is_empty() || text.ends_with("\n\n")) {
            continue;
        }
        text.push_str(line);
        text.push('\n');
    }
    files.insert(format!("{krate}/{rel}"), format!("{}\n", text.trim_end()));
}

/// The crate's `Cargo.toml` with what it takes from the workspace written
/// out, and its neighbours beside it.
fn manifest(own: &str, workspace: &str) -> String {
    let said = |key: &str| {
        let (_, part) = workspace
            .split_once("[workspace.package]")
            .expect("the workspace's package");
        part.lines()
            .find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('='))
            .unwrap_or_else(|| panic!("no {key} in the workspace"))
            .trim()
            .to_string()
    };
    let mut out = String::new();
    for line in own.lines() {
        match line.strip_suffix(".workspace = true") {
            Some(krate) if CRATES.contains(&krate) => {
                writeln!(out, "{krate} = {{ path = \"../{krate}\" }}")
            }
            Some(key) => writeln!(out, "{key} = {}", said(key)),
            None => writeln!(out, "{line}"),
        }
        .expect("to a string");
    }
    // What a newer Rust has to say of this code is not the page's to hear.
    out.push_str("\n[lints.rust]\nwarnings = \"allow\"\n");
    out
}
