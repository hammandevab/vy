//! The kit in a project: `vy/`, with the SDK this `vy-dev` was built with.
//! A project carries it itself, so that it builds without a network and
//! stays as it is until somebody says `vy-dev upgrade`; whoever works in it,
//! a person or an agent, has the source to read.

use crate::project::Project;
use crate::scaffold::SdkPin;
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The files, by their place under [`DIR`]. Gathered by `build.rs`.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/kit.rs"));

/// Where in a project it lies.
pub const DIR: &str = "vy";

/// The crates in it, which a project may depend on.
const CRATES: [&str; 3] = ["vy-sdk", "vy-rules", "vy-abi"];

/// The list of what is in it, each file with its SHA-256: how a file that
/// somebody has changed, or put there, is told from ours.
const LIST: &str = "vy/filer.txt";

/// The line of a `Cargo.toml` that brings one of the kit's crates, for a
/// crate of the project that lies `up` from its root (`""` or `"../"`).
pub fn brings(krate: &str, up: &str) -> String {
    format!("{krate} = {{ path = \"{up}{DIR}/{krate}\" }}")
}

/// What stands beside the crates: where they are from.
fn note() -> String {
    format!(
        "# Vy:s SDK\n\n\
         Det här är `vy-sdk` och det den bygger på, från {}\n\
         i {}. Projektet bygger med det som ligger här, utan nät.\n\n\
         Läs gärna; ändra inget. `vy-dev upgrade` byter hela mappen mot den `vy-dev` du har, och\n\
         saknas mappen lägger `vy-dev build` dit den. Licensen står i `LICENSE`.\n",
        SdkPin::this_build().names(),
        crate::scaffold::SDK_GIT,
    )
}

/// Everything in [`DIR`], by its place in the project, the list last.
fn files() -> Vec<(String, Vec<u8>)> {
    let mut all = vec![
        (format!("{DIR}/LAS-MIG.md"), note().into_bytes()),
        (
            format!("{DIR}/LICENSE"),
            include_bytes!("../../../LICENSE").to_vec(),
        ),
    ];
    let ours = FILES.iter();
    all.extend(ours.map(|(rel, text)| (format!("{DIR}/{rel}"), text.as_bytes().to_vec())));
    let mut list = String::new();
    for (rel, bytes) in &all {
        list.push_str(&format!("{} {rel}\n", sum(bytes)));
    }
    all.push((LIST.into(), list.into_bytes()));
    all
}

/// A file's SHA-256, its line ends as we wrote them: git may turn them
/// round on the way to another computer.
fn sum(bytes: &[u8]) -> String {
    let plain: Vec<u8> = match std::str::from_utf8(bytes) {
        Ok(text) => text.replace("\r\n", "\n").into_bytes(),
        Err(_) => bytes.to_vec(),
    };
    let hash = vy_runtime::sha256(&plain);
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// The files in the project's kit that are not as they came: changed, or
/// not ours at all. `None` when what is there is no kit.
pub fn touched(dir: &Path) -> Result<Option<Vec<String>>> {
    let Ok(list) = std::fs::read_to_string(dir.join(LIST)) else {
        return Ok(None);
    };
    let came: BTreeMap<&str, &str> = list
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(sum, rel)| (rel, sum))
        .collect();
    let mut there = Vec::new();
    walk(dir, DIR, &mut there)?;
    there.retain(|rel| {
        rel != LIST
            && came.get(rel.as_str()).is_none_or(|was| {
                std::fs::read(dir.join(rel)).map_or(true, |bytes| sum(&bytes) != *was)
            })
    });
    Ok(Some(there))
}

/// Every file under `rel`, as a path from `root` with `/`.
fn walk(root: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let dir = root.join(rel);
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
        .collect();
    names.sort_by_key(std::fs::DirEntry::file_name);
    for e in names {
        let child = format!("{rel}/{}", e.file_name().to_string_lossy());
        if e.file_type()?.is_dir() {
            walk(root, &child, out)?;
        } else {
            out.push(child);
        }
    }
    Ok(())
}

/// Writes the kit into the project in `dir`, in place of the one there. It
/// is written beside it and given its name last: a write that is cut short
/// leaves the project as it was. What somebody has changed in the old one
/// is not thrown away unless it is said to be (`over`).
pub fn write(dir: &Path, over: bool) -> Result<()> {
    let at = dir.join(DIR);
    let (new, old) = (dir.join("vy.ny"), dir.join("vy.gammal"));
    if at.exists() {
        match touched(dir)? {
            None => bail!(
                "{} is there and is not Vy's kit: move it out of the way",
                at.display()
            ),
            Some(theirs) if !theirs.is_empty() && !over => bail!(
                "in {DIR}/ these files are changed or are not Vy's, and nothing was written: {}. Move what you want to keep out of {DIR}/, or write over it: vy-dev upgrade --over",
                theirs.join(", ")
            ),
            Some(_) => {}
        }
    }
    for left in [&new, &old] {
        if left.exists() {
            std::fs::remove_dir_all(left)
                .with_context(|| format!("removing {}", left.display()))?;
        }
    }
    for (rel, bytes) in files() {
        let path = new.join(rel.strip_prefix("vy/").expect("in the kit"));
        let parent = path.parent().expect("in the kit");
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
        std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
    }
    let named = |from: &Path, to: &Path| {
        std::fs::rename(from, to)
            .with_context(|| format!("renaming {} to {}", from.display(), to.display()))
    };
    if at.exists() {
        named(&at, &old)?;
    }
    named(&new, &at)?;
    if old.exists() {
        std::fs::remove_dir_all(&old).with_context(|| format!("removing {}", old.display()))?;
    }
    Ok(())
}

/// Puts the kit in a project that builds with one and has none, as a copy
/// of one may not have. What was done, for the build's log.
pub fn is_there(project: &Project) -> Result<Option<String>> {
    let read = |rel: &str| std::fs::read_to_string(project.dir.join(rel)).unwrap_or_default();
    let asks = read("Cargo.toml")
        .lines()
        .any(|l| l.starts_with("vy-sdk") && l.contains("\"vy/vy-sdk\""));
    if !asks || project.dir.join(DIR).exists() {
        return Ok(None);
    }
    write(&project.dir, false)?;
    let here = SdkPin::this_build().git_ref();
    let mut said = format!("the SDK was missing: {DIR}/ is written, from {here}");
    if let Some(tools) = read("Dockerfile")
        .lines()
        .find_map(|l| l.strip_prefix("ARG VY="))
        .filter(|tools| *tools != here)
    {
        said.push_str(&format!(
            "; the Dockerfile's tools are from {tools}: `vy-dev upgrade` makes them one"
        ));
    }
    Ok(Some(said))
}

/// `vy-dev upgrade`: the project builds with this `vy-dev`'s kit from now
/// on, whatever it built with before. What was changed, as paths. Every
/// change is reckoned before the first is made: a `Cargo.toml` in a form
/// this does not know stops it with nothing written.
pub fn upgrade(dir: &Path, over: bool) -> Result<Vec<PathBuf>> {
    let root = dir.join("Cargo.toml");
    if !std::fs::read_to_string(&root)
        .with_context(|| format!("reading {}", root.display()))?
        .contains("vy-sdk")
    {
        bail!("{} does not depend on vy-sdk", root.display());
    }
    let mut manifests = Vec::new();
    find_manifests(dir, "", &mut manifests)?;
    let mut new = Vec::new();
    for rel in manifests {
        let path = dir.join(&rel);
        let old = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let up = "../".repeat(rel.matches('/').count());
        let text = brought(&old, &up, rel == "Cargo.toml")
            .with_context(|| format!("{} is left as it is", path.display()))?;
        if text != old {
            new.push((path, text));
        }
    }
    let docker = dir.join("Dockerfile");
    if let Ok(old) = std::fs::read_to_string(&docker) {
        let commit = SdkPin::this_build().git_ref();
        let text: String = old
            .split_inclusive('\n')
            .map(|l| match l.strip_prefix("ARG VY=") {
                Some(was) => format!("ARG VY={commit}{}", end(was)),
                None => l.to_string(),
            })
            .collect();
        if text != old {
            new.push((docker, text));
        }
    }
    write(dir, over)?;
    let mut changed = vec![dir.join(DIR)];
    for (path, text) in new {
        std::fs::write(&path, text).with_context(|| format!("writing {}", path.display()))?;
        changed.push(path);
    }
    Ok(changed)
}

/// Every `Cargo.toml` of the project's own crates, from its root with `/`.
fn find_manifests(root: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let dir = root.join(rel);
    for e in std::fs::read_dir(&dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        if name == "Cargo.toml" {
            out.push(format!("{rel}{name}"));
        } else if e.file_type()?.is_dir()
            && !name.starts_with('.')
            && !matches!(
                name.as_str(),
                "target" | "res" | "src" | "vy" | "vy.ny" | "vy.gammal"
            )
        {
            find_manifests(root, &format!("{rel}{name}/"), out)?;
        }
    }
    out.sort();
    Ok(())
}

/// A line's own end: `\r\n`, `\n` or none.
fn end(line: &str) -> &str {
    &line[line.trim_end_matches(['\r', '\n']).len()..]
}

/// `text`, a `Cargo.toml` that lies `up` from the project's root, with the
/// kit's crates taken from the kit; features and comments stay.
fn brought(text: &str, up: &str, root: bool) -> Result<String> {
    let known = "write it on one line, as `vy-sdk = { path = \"vy/vy-sdk\" }`, and run vy-dev upgrade again";
    let mut out = String::new();
    let (mut table, mut excludes) = (String::new(), None);
    for line in text.split_inclusive('\n') {
        let bare = line.trim_end_matches(['\r', '\n']);
        let said = bare.split('#').next().unwrap_or("").trim();
        if said.starts_with('[') {
            table = said.to_string();
            if CRATES
                .iter()
                .any(|k| said.ends_with(&format!("dependencies.{k}]")))
            {
                bail!("{said}: a table of its own is a form this does not know; {known}");
            }
            if root && said == "[workspace]" {
                excludes = Some(out.len() + line.len());
            }
        }
        let deps = table.ends_with("dependencies]");
        let found = CRATES.iter().find(|k| {
            deps && said
                .strip_prefix(**k)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        });
        if let Some(krate) = found {
            let Some((kept, comment)) = said
                .split_once('{')
                .and_then(|(_, rest)| rest.strip_suffix('}'))
                .map(|inner| (parts(inner), bare.find('#').map(|at| &bare[at..])))
            else {
                bail!("`{said}` is a form this does not know; {known}");
            };
            let from = ["git", "rev", "tag", "branch", "path", "version"];
            let mut all = vec![format!("path = \"{up}{DIR}/{krate}\"")];
            all.extend(kept.into_iter().filter(|p| {
                let key = p.split('=').next().unwrap_or("").trim();
                !from.contains(&key)
            }));
            out.push_str(&format!("{krate} = {{ {} }}", all.join(", ")));
            if let Some(comment) = comment {
                out.push(' ');
                out.push_str(comment);
            }
            out.push_str(end(line));
            continue;
        }
        // The kit is no part of the project's own workspace.
        if root && table == "[workspace]" && said.starts_with("exclude") {
            excludes = None;
            if !text.contains("\"vy\"") {
                out.push_str(&line.replacen('[', "[\"vy\", ", 1));
                continue;
            }
        }
        out.push_str(line);
    }
    if let Some(at) = excludes {
        let ends = if text.contains("\r\n") { "\r\n" } else { "\n" };
        out.insert_str(at, &format!("exclude = [\"vy\"]{ends}"));
    }
    Ok(out)
}

/// The entries of an inline table, cut at the commas that are its own and
/// not a list's or a string's.
fn parts(inner: &str) -> Vec<String> {
    let (mut out, mut now) = (Vec::new(), String::new());
    let (mut depth, mut quoted) = (0, false);
    for c in inner.chars() {
        match c {
            '"' => quoted = !quoted,
            '[' | '{' if !quoted => depth += 1,
            ']' | '}' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                out.push(std::mem::take(&mut now));
                continue;
            }
            _ => {}
        }
        now.push(c);
    }
    out.push(now);
    out.iter()
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_is_the_crates_without_their_tests() {
        let has = |p: &str| FILES.iter().find(|f| f.0 == p).map(|f| f.1);
        let sdk = has("vy-sdk/Cargo.toml").unwrap();
        assert!(sdk.contains("vy-abi = { path = \"../vy-abi\" }"), "{sdk}");
        assert!(sdk.contains(concat!("version = \"", env!("CARGO_PKG_VERSION"), "\"")));
        for (path, text) in FILES {
            assert!(!text.contains(".workspace"), "{path}");
            assert!(!text.contains('\r'), "{path}");
            assert!(!path.contains("tests"), "{path}");
        }
        assert!(has("vy-sdk/src/lib.rs").unwrap().contains("pub mod m3;"));
        assert!(has("vy-abi/src/lib.rs").is_some() && has("vy-rules/src/lib.rs").is_some());
        let bytes: usize = FILES.iter().map(|f| f.1.len()).sum();
        assert!(bytes < 1_500_000, "{bytes}");
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vy-dev-kit-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rules")).unwrap();
        dir
    }

    const GIT: &str = "git = \"https://github.com/hammandevab/vy\", rev = \"0123\"";

    /// A project from before the kit, which took the SDK out of git, is
    /// brought to it, and one that has it gets the new one.
    #[test]
    fn an_older_project_is_brought_to_the_kit() {
        let dir = scratch("old");
        let cargo = format!(
            "[package]\nname = \"a\"\n\n[dependencies]\nvy-sdk = {{ {GIT} }}\n\n[workspace]\n"
        );
        std::fs::write(dir.join("Cargo.toml"), cargo).unwrap();
        let rules = format!("[dependencies]\nvy-rules = {{ {GIT} }}\n");
        std::fs::write(dir.join("rules/Cargo.toml"), rules).unwrap();
        std::fs::write(dir.join("Dockerfile"), "ARG VY=0123\nRUN x\n").unwrap();
        assert_eq!(upgrade(&dir, false).unwrap().len(), 4);
        let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
        let cargo = read("Cargo.toml");
        assert!(cargo.contains("vy-sdk = { path = \"vy/vy-sdk\" }\n"));
        assert!(cargo.contains("[workspace]\nexclude = [\"vy\"]\n"));
        assert!(read("rules/Cargo.toml").contains("vy-rules = { path = \"../vy/vy-rules\" }"));
        assert!(!read("Dockerfile").contains("0123"));
        assert!(dir.join("vy/vy-abi/src/lib.rs").is_file());
        assert_eq!(upgrade(&dir, false).unwrap().len(), 1, "only the kit");
        assert!(!dir.join("vy.ny").exists() && !dir.join("vy.gammal").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Features, comments, other excludes and Windows' line ends stay
    /// (granskning 0214, fynd 1); a form it does not know stops it with
    /// nothing written.
    #[test]
    fn a_manifest_keeps_what_is_the_projects() {
        let text = format!(
            "[dependencies]\r\nvy-sdk = {{ {GIT}, features = [\"shots\", \"spans\"] }} # för bilderna\r\n\r\n[workspace]\r\nexclude = [\"tools\"]\r\n"
        );
        assert_eq!(
            brought(&text, "", true).unwrap(),
            "[dependencies]\r\nvy-sdk = { path = \"vy/vy-sdk\", features = [\"shots\", \"spans\"] } # för bilderna\r\n\r\n[workspace]\r\nexclude = [\"vy\", \"tools\"]\r\n"
        );
        let same = "[dependencies]\nvy-sdk = { path = \"vy/vy-sdk\" }\n[workspace]\nexclude = [\"vy\", \"tools\"]\n";
        assert_eq!(brought(same, "", true).unwrap(), same);
        // Neither a crate that only begins like ours nor another table.
        let other = "[dependencies]\nvy-sdk-more = \"1\"\n[features]\nvy-sdk = []\n";
        assert_eq!(brought(other, "", true).unwrap(), other);
        for odd in [
            "[dependencies]\nvy-sdk = \"0.8\"\n",
            "[dependencies.vy-sdk]\ngit = \"x\"\n",
        ] {
            let dir = scratch("odd");
            std::fs::write(dir.join("Cargo.toml"), odd).unwrap();
            let why = format!("{:#}", upgrade(&dir, false).unwrap_err());
            assert!(why.contains("does not know"), "{why}");
            assert!(!dir.join("vy").exists());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// What somebody has changed in the kit, or put there, is not thrown
    /// away without a word (granskning 0214, fynd 2); and a folder that
    /// only has the name is left alone.
    #[test]
    fn what_is_theirs_is_not_thrown_away() {
        let dir = scratch("theirs");
        write(&dir, false).unwrap();
        assert_eq!(touched(&dir).unwrap(), Some(Vec::new()));
        // Git on Windows may have turned the line ends.
        let lib = dir.join("vy/vy-abi/src/lib.rs");
        let text = std::fs::read_to_string(&lib).unwrap();
        std::fs::write(&lib, text.replace('\n', "\r\n")).unwrap();
        write(&dir, false).unwrap();
        std::fs::write(dir.join("vy/mitt.txt"), "eget").unwrap();
        std::fs::write(&lib, "// min rättning").unwrap();
        let why = write(&dir, false).unwrap_err().to_string();
        assert!(why.contains("vy/mitt.txt, vy/vy-abi/src/lib.rs"), "{why}");
        assert_eq!(std::fs::read_to_string(&lib).unwrap(), "// min rättning");
        write(&dir, true).unwrap();
        assert!(!dir.join("vy/mitt.txt").exists());
        std::fs::remove_dir_all(dir.join("vy")).unwrap();
        std::fs::create_dir_all(dir.join("vy")).unwrap();
        std::fs::write(dir.join("vy/mitt.txt"), "eget").unwrap();
        let why = write(&dir, true).unwrap_err().to_string();
        assert!(why.contains("not Vy's kit"), "{why}");
        assert!(dir.join("vy/mitt.txt").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
