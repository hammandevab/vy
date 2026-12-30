//! The kit in a project: `vy/`, with the SDK this `vy-dev` was built with.
//! A project carries it itself, so that it builds without a network and
//! stays as it is until somebody says `vy-dev upgrade`; whoever works in it,
//! a person or an agent, has the source to read.

use crate::project::Project;
use crate::scaffold::SdkPin;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

/// The files, by their place under [`DIR`]. Gathered by `build.rs`.
const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/kit.rs"));

/// Where in a project it lies.
pub const DIR: &str = "vy";

/// The crate a page depends on, in the kit.
const SDK: &str = "vy/vy-sdk/Cargo.toml";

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
         saknas mappen lägger `vy-dev build` dit den.\n",
        SdkPin::this_build().names(),
        crate::scaffold::SDK_GIT,
    )
}

/// Everything in [`DIR`], by its place in the project.
pub fn files() -> impl Iterator<Item = (String, Vec<u8>)> {
    let note = (format!("{DIR}/LAS-MIG.md"), note().into_bytes());
    FILES
        .iter()
        .map(|(rel, text)| (format!("{DIR}/{rel}"), text.as_bytes().to_vec()))
        .chain([note])
}

/// Writes the kit into the project in `dir`, in place of the one there.
pub fn write(dir: &Path) -> Result<()> {
    let at = dir.join(DIR);
    if at.exists() {
        // Only what is a kit is thrown away.
        if !dir.join(SDK).is_file() {
            bail!(
                "{} is there and is not Vy's kit: move it out of the way",
                at.display()
            );
        }
        std::fs::remove_dir_all(&at).with_context(|| format!("removing {}", at.display()))?;
    }
    for (rel, bytes) in files() {
        let path = dir.join(rel);
        let parent = path.parent().expect("in the project");
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
        std::fs::write(&path, bytes).with_context(|| format!("writing {}", path.display()))?;
    }
    Ok(())
}

/// Puts the kit in a project that builds with one and has none, as a fresh
/// copy of a template has not; true when it did.
pub fn is_there(project: &Project) -> Result<bool> {
    let text = std::fs::read_to_string(project.dir.join("Cargo.toml")).unwrap_or_default();
    let asks = text.lines().any(|l| l.trim() == brings("vy-sdk", ""));
    if !asks || project.dir.join(SDK).is_file() {
        return Ok(false);
    }
    write(&project.dir)?;
    Ok(true)
}

/// `vy-dev upgrade`: the project builds with this `vy-dev`'s kit from now
/// on, whatever it built with before. What was changed, as paths.
pub fn upgrade(dir: &Path) -> Result<Vec<PathBuf>> {
    let root = dir.join("Cargo.toml");
    if !std::fs::read_to_string(&root)
        .with_context(|| format!("reading {}", root.display()))?
        .contains("vy-sdk")
    {
        bail!("{} does not depend on vy-sdk", root.display());
    }
    write(dir)?;
    let mut changed = vec![dir.join(DIR)];
    let commit = SdkPin::this_build().git_ref();
    for (rel, up) in [
        ("Cargo.toml", ""),
        ("rules/Cargo.toml", "../"),
        ("room/Cargo.toml", "../"),
        ("Dockerfile", ""),
    ] {
        let path = dir.join(rel);
        let Ok(old) = std::fs::read_to_string(&path) else {
            continue;
        };
        let mut new = String::new();
        for line in old.lines() {
            let krate = ["vy-sdk", "vy-rules"]
                .into_iter()
                .find(|k| line.starts_with(&format!("{k} = ")));
            match krate {
                Some(krate) => new.push_str(&brings(krate, up)),
                None if line.starts_with("ARG VY=") => new.push_str(&format!("ARG VY={commit}")),
                None => new.push_str(line),
            }
            new.push('\n');
            // The kit is no part of the project's own workspace.
            if rel == "Cargo.toml" && line == "[workspace]" && !old.contains("exclude = [\"vy\"]") {
                new.push_str("exclude = [\"vy\"]\n");
            }
        }
        if new != old {
            std::fs::write(&path, new).with_context(|| format!("writing {}", path.display()))?;
            changed.push(path);
        }
    }
    Ok(changed)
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

    /// A project from before the kit, which took the SDK out of git, is
    /// brought to it; one that has it gets the new one; and a directory
    /// that only has the name is left alone.
    #[test]
    fn an_older_project_is_brought_to_the_kit() {
        let dir = std::env::temp_dir().join(format!("vy-dev-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("rules")).unwrap();
        let git = "{ git = \"https://github.com/hammandevab/vy\", rev = \"0123\" }";
        let cargo =
            format!("[package]\nname = \"a\"\n\n[dependencies]\nvy-sdk = {git}\n\n[workspace]\n");
        std::fs::write(dir.join("Cargo.toml"), cargo).unwrap();
        std::fs::write(
            dir.join("rules/Cargo.toml"),
            format!("[dependencies]\nvy-rules = {git}\n"),
        )
        .unwrap();
        std::fs::write(dir.join("Dockerfile"), "ARG VY=0123\nRUN x\n").unwrap();
        assert_eq!(upgrade(&dir).unwrap().len(), 4);
        let read = |p: &str| std::fs::read_to_string(dir.join(p)).unwrap();
        let cargo = read("Cargo.toml");
        assert!(cargo.contains("vy-sdk = { path = \"vy/vy-sdk\" }\n"));
        assert!(cargo.contains("[workspace]\nexclude = [\"vy\"]\n"));
        assert!(read("rules/Cargo.toml").contains("vy-rules = { path = \"../vy/vy-rules\" }"));
        assert!(!read("Dockerfile").contains("0123"));
        assert!(dir.join("vy/vy-abi/src/lib.rs").is_file());
        // Again: only the kit itself is written.
        std::fs::write(dir.join("vy/vy-abi/src/old.rs"), "").unwrap();
        assert_eq!(upgrade(&dir).unwrap().len(), 1);
        assert!(!dir.join("vy/vy-abi/src/old.rs").exists());
        std::fs::remove_dir_all(dir.join("vy")).unwrap();
        std::fs::create_dir_all(dir.join("vy")).unwrap();
        std::fs::write(dir.join("vy/mitt.txt"), "eget").unwrap();
        assert!(upgrade(&dir)
            .unwrap_err()
            .to_string()
            .contains("not Vy's kit"));
        assert_eq!(read("vy/mitt.txt"), "eget");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
