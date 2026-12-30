//! `mall/` and `mall-spel/`, the projects one starts from with only a
//! repository and a host (`docs/RAILWAY.md`), are what `vy-dev new` writes,
//! a page and a game: `tools/mall.sh` makes them, and here is what keeps
//! them together.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vy_dev::scaffold::Scaffold;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// Every file under `dir`, by its path there.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(dir: &Path, at: &str, out: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = format!("{at}{}", entry.file_name().to_string_lossy());
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), &format!("{name}/"), out);
            } else {
                out.insert(name, std::fs::read(entry.path()).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, "", &mut out);
    out
}

/// The text without what differs from day to day and from commit to commit;
/// what is no text is as it is.
fn still(bytes: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return bytes.to_vec();
    };
    let line = |l: &str| -> String {
        if l.starts_with("ARG VY=") {
            return "ARG VY=PIN".into();
        }
        if l.trim_start().starts_with("\"published\":") {
            return "\"published\": DAY".into();
        }
        // A link to a file at the commit.
        match (l.find("/vy/blob/"), l.find("/docs/")) {
            (Some(a), Some(b)) if a < b && !l.contains("<commit>") => {
                format!("{}PIN{}", &l[..a + 9], &l[b..])
            }
            _ => l.to_string(),
        }
    };
    let lines: Vec<String> = text.lines().map(line).collect();
    lines.join("\n").into_bytes()
}

/// What `vy-dev new` writes for `name`, and what is in the directory `mall`.
fn both(name: &str, mall: &str, game: bool) {
    let dir = std::env::temp_dir().join(format!("vy-{mall}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let scaffold = Scaffold {
        dir: dir.clone(),
        name: name.into(),
        sdk: None,
    };
    if game {
        scaffold.create_game().unwrap();
    } else {
        scaffold.create().unwrap();
    }
    let (mut new, mut kept) = (files(&dir), files(&root().join(mall)));
    // The SDK they carry is that of their commit, not of this one, and as
    // that commit's vy-dev wrote it.
    let changed = vy_dev::kit::touched(&root().join(mall)).unwrap();
    assert_eq!(changed, Some(Vec::new()), "{mall}/vy");
    for all in [&mut new, &mut kept] {
        assert!(all.contains_key("vy/vy-sdk/src/lib.rs"), "{mall}: its SDK");
        all.retain(|file, _| !file.starts_with("vy/"));
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(kept.remove("README.md").is_some());
    assert_eq!(
        new.keys().collect::<Vec<_>>(),
        kept.keys().collect::<Vec<_>>()
    );
    for (file, bytes) in &new {
        assert!(
            still(bytes) == still(&kept[file]),
            "{mall}/{file} is not what vy-dev new writes: run tools/mall.sh <commit>"
        );
    }
}

#[test]
fn the_template_is_what_vy_dev_new_writes() {
    both("min-sida", "mall", false);
}

#[test]
fn the_games_template_is_what_vy_dev_new_writes() {
    both("mitt-spel", "mall-spel", true);
}

/// The SDK and the tools are of one commit, a whole id, in every file that
/// names it.
#[test]
fn the_templates_pins_are_one() {
    let of = |mall: &str, file: &str, before: &str| -> String {
        let bytes = std::fs::read(root().join(mall).join(file)).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        let at = text.find(before).expect(before) + before.len();
        text[at..].chars().take(40).collect()
    };
    let sdk = of("mall", "vy/LAS-MIG.md", "commit ");
    assert!(
        sdk.len() == 40 && sdk.bytes().all(|b| b.is_ascii_hexdigit()),
        "{sdk}"
    );
    for (mall, file, before) in [
        ("mall", "Dockerfile", "ARG VY="),
        ("mall-spel", "vy/LAS-MIG.md", "commit "),
        ("mall-spel", "Dockerfile", "ARG VY="),
        ("mall-spel", "CLAUDE.md", "/vy/blob/"),
    ] {
        assert_eq!(sdk, of(mall, file, before), "{mall}/{file}");
    }
}
