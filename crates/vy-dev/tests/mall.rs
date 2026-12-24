//! `mall/`, the project one starts from with only a repository and a host
//! (`docs/RAILWAY.md`), is what `vy-dev new` writes: `tools/mall.sh` makes
//! it, and here is what keeps the two together.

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
fn files(dir: &Path) -> BTreeMap<String, String> {
    fn walk(dir: &Path, at: &str, out: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let name = format!("{at}{}", entry.file_name().to_string_lossy());
            if entry.file_type().unwrap().is_dir() {
                walk(&entry.path(), &format!("{name}/"), out);
            } else {
                let text = std::fs::read_to_string(entry.path()).unwrap();
                out.insert(name, text.replace("\r\n", "\n"));
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, "", &mut out);
    out
}

/// The text without what differs from day to day and from commit to commit.
fn still(text: &str) -> String {
    text.lines()
        .map(|l| {
            if l.starts_with("vy-sdk = {") {
                "vy-sdk = PIN"
            } else if l.starts_with("ARG VY=") {
                "ARG VY=PIN"
            } else if l.trim_start().starts_with("\"published\":") {
                "\"published\": DAY"
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_template_is_what_vy_dev_new_writes() {
    let dir = std::env::temp_dir().join(format!("vy-mall-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Scaffold {
        dir: dir.clone(),
        name: "min-sida".into(),
        sdk: None,
    }
    .create()
    .unwrap();
    let (new, mut mall) = (files(&dir), files(&root().join("mall")));
    let _ = std::fs::remove_dir_all(&dir);
    assert!(mall.remove("README.md").is_some());
    assert_eq!(
        new.keys().collect::<Vec<_>>(),
        mall.keys().collect::<Vec<_>>()
    );
    for (name, text) in &new {
        assert!(
            still(text) == still(&mall[name]),
            "mall/{name} is not what vy-dev new writes: run tools/mall.sh <commit>"
        );
    }
}

/// The SDK and the tools are of one commit, a whole id.
#[test]
fn the_templates_two_pins_are_one() {
    let mall = files(&root().join("mall"));
    let of = |name: &str, before: &str| -> String {
        let text = &mall[name];
        let at = text.find(before).expect(before) + before.len();
        text[at..].chars().take(40).collect()
    };
    let sdk = of("Cargo.toml", "rev = \"");
    assert_eq!(sdk, of("Dockerfile", "ARG VY="));
    assert!(sdk.bytes().all(|b| b.is_ascii_hexdigit()), "{sdk}");
}
