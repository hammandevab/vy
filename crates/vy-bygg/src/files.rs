//! A page's own files, as the build service takes them: the sources under
//! `src/`, the manifest draft, the resources it names and the data under
//! `res/`. Nothing else: the service writes `Cargo.toml` and `Cargo.lock`
//! itself, so a page has no build script, no procedural macro, no
//! dependency but `vy-sdk` and no configuration of cargo's
//! (`docs/reviews/hotanalys-byggserver.md`).
//!
//! Every rule is tried, for every file, before anything is written
//! anywhere: a request that breaks one is refused whole, with the reason.

use std::collections::BTreeMap;
use vy_manifest::Draft;

/// The manifest draft's file.
pub const MANIFEST: &str = "manifest.json";
/// The crate's root, which a page must have.
pub const LIB_RS: &str = "src/lib.rs";
/// The most source files.
pub const MAX_SOURCES: usize = 64;
/// The most bytes of source, all files together.
pub const MAX_SOURCE_BYTES: usize = 1024 * 1024;
/// The most bytes of the manifest draft.
pub const MAX_MANIFEST_BYTES: usize = 64 * 1024;
/// The most bytes of resources and data, all files together: a package's
/// limit on the site (`vy_serve::SIDOR_MAX_PACKAGE`).
pub const MAX_RESOURCE_BYTES: usize = 8 * 1024 * 1024;
/// The most resource and data files.
pub const MAX_RESOURCES: usize = 64;
/// The longest path.
pub const MAX_PATH: usize = 128;
/// Where a page keeps data of its own that its code includes
/// (`include_bytes!("../res/…")`), beside the resources the manifest names.
pub const DATA_DIR: &str = "res/";

/// What cargo or rustc would read as more than a page's code, and why the
/// service will not take it: the first segment or the file name.
const REFUSED: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        "the build service writes Cargo.toml itself, with vy-sdk and nothing else",
    ),
    (
        "Cargo.lock",
        "the build service writes Cargo.lock itself, with vy-sdk and nothing else",
    ),
    (
        "build.rs",
        "a page has no build script: nothing of a page runs while it is built",
    ),
    (
        ".cargo",
        "a page has no configuration of cargo's: the build service gives cargo its own",
    ),
    (
        "rust-toolchain",
        "a page has no toolchain of its own: the build service builds with its own",
    ),
    (
        "rust-toolchain.toml",
        "a page has no toolchain of its own: the build service builds with its own",
    ),
];

/// A page's files that hold every rule.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Files {
    /// `src/**/*.rs` by path, as text.
    pub sources: BTreeMap<String, String>,
    /// The manifest draft, as it was sent.
    pub manifest: String,
    /// The resources the draft names and the files under [`DATA_DIR`], by
    /// path.
    pub resources: BTreeMap<String, Vec<u8>>,
}

/// Why `path` cannot be a path of a page's files, when it cannot: `a`–`z`,
/// `0`–`9`, `_`, `-`, `.` and `/`, at most [`MAX_PATH`] characters, not
/// beginning or ending with `/`, and no segment empty, `.`, `..` or
/// beginning with `.`. The files cargo would read as more than code are
/// named with what they are.
pub fn path_refused(path: &str) -> Option<String> {
    for segment in path.split('/') {
        if let Some((_, why)) = REFUSED.iter().find(|(name, _)| *name == segment) {
            return Some(format!("{path}: {why}"));
        }
    }
    let ok = !path.is_empty()
        && path.len() <= MAX_PATH
        && path.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.' | b'/')
        })
        && path
            .split('/')
            .all(|s| !s.is_empty() && !s.starts_with('.'));
    (!ok).then(|| {
        format!(
            "{path:?}: a path is a-z, 0-9, _, - and . with / between them, at most {MAX_PATH} characters, and no part of it empty or starting with a dot"
        )
    })
}

/// Whether `path` is a source: under `src/`, ending in `.rs`.
pub fn is_source(path: &str) -> bool {
    path.starts_with("src/") && path.ends_with(".rs")
}

impl Files {
    /// The files `files` (path and bytes) when they hold every rule, or the
    /// first reason they do not: every path ([`path_refused`]); the
    /// manifest, which must be a draft; `src/lib.rs`; each source text
    /// (UTF-8, as rustc reads it); each resource the draft names; nothing
    /// that is none of those and not under [`DATA_DIR`]; and the limits.
    pub fn new(files: Vec<(String, Vec<u8>)>) -> Result<Files, String> {
        let mut sources = BTreeMap::new();
        let mut others = BTreeMap::new();
        let mut manifest = None;
        let mut source_bytes = 0usize;
        for (path, bytes) in files {
            if let Some(why) = path_refused(&path) {
                return Err(why);
            }
            if path == MANIFEST {
                if bytes.len() > MAX_MANIFEST_BYTES {
                    return Err(format!(
                        "{MANIFEST} is {} bytes; at most {MAX_MANIFEST_BYTES}",
                        bytes.len()
                    ));
                }
                let text = String::from_utf8(bytes)
                    .map_err(|_| format!("{MANIFEST} is not UTF-8 text"))?;
                manifest = Some(text);
            } else if is_source(&path) {
                source_bytes += bytes.len();
                let text =
                    String::from_utf8(bytes).map_err(|_| format!("{path} is not UTF-8 text"))?;
                if sources.insert(path.clone(), text).is_some() {
                    return Err(format!("{path} is sent twice"));
                }
            } else if path.starts_with("src/") {
                return Err(format!(
                    "{path}: under src/ only Rust sources (.rs); data goes under {DATA_DIR}"
                ));
            } else if others.insert(path.clone(), bytes).is_some() {
                return Err(format!("{path} is sent twice"));
            }
        }
        let manifest =
            manifest.ok_or_else(|| format!("no {MANIFEST}: a page has a manifest draft"))?;
        let draft =
            Draft::from_json(&manifest).map_err(|e| format!("{MANIFEST} is no draft: {e}"))?;
        if !sources.contains_key(LIB_RS) {
            return Err(format!("no {LIB_RS}: the page's crate starts there"));
        }
        if sources.len() > MAX_SOURCES {
            return Err(format!(
                "{} source files; at most {MAX_SOURCES}",
                sources.len()
            ));
        }
        if source_bytes > MAX_SOURCE_BYTES {
            return Err(format!(
                "{source_bytes} bytes of source; at most {} MiB",
                MAX_SOURCE_BYTES >> 20
            ));
        }
        let mut named = Vec::new();
        for r in &draft.resources {
            if let Some(why) = path_refused(&r.path) {
                return Err(format!("{MANIFEST} names a resource: {why}"));
            }
            if r.path == MANIFEST || r.path.starts_with("src/") {
                return Err(format!(
                    "{MANIFEST} names {} as a resource: a resource is not under src/ and is not the manifest",
                    r.path
                ));
            }
            if !others.contains_key(&r.path) {
                return Err(format!(
                    "{MANIFEST} names the resource {}, which was not sent",
                    r.path
                ));
            }
            named.push(r.path.as_str());
        }
        if let Some(path) = others
            .keys()
            .find(|p| !p.starts_with(DATA_DIR) && !named.contains(&p.as_str()))
        {
            return Err(format!(
                "{path}: not a source (src/**/*.rs), not {MANIFEST}, not a resource it names and not under {DATA_DIR}"
            ));
        }
        if others.len() > MAX_RESOURCES {
            return Err(format!(
                "{} resource and data files; at most {MAX_RESOURCES}",
                others.len()
            ));
        }
        let resource_bytes: usize = others.values().map(Vec::len).sum();
        if resource_bytes > MAX_RESOURCE_BYTES {
            return Err(format!(
                "{resource_bytes} bytes of resources and data; at most {} MiB",
                MAX_RESOURCE_BYTES >> 20
            ));
        }
        Ok(Files {
            sources,
            manifest,
            resources: others,
        })
    }

    /// The manifest draft (it held when the files were taken).
    pub fn draft(&self) -> Draft {
        Draft::from_json(&self.manifest).expect("checked in Files::new")
    }

    /// Every file by its path, the sources and the manifest as text.
    pub fn all(&self) -> Vec<(&str, &[u8])> {
        let mut out: Vec<(&str, &[u8])> = Vec::new();
        out.push((MANIFEST, self.manifest.as_bytes()));
        for (p, t) in &self.sources {
            out.push((p, t.as_bytes()));
        }
        for (p, b) in &self.resources {
            out.push((p, b));
        }
        out
    }

    /// The resources in the draft's order, as a package has them.
    pub fn resource_inputs(&self) -> Vec<vy_manifest::ResourceInput> {
        self.draft()
            .resources
            .iter()
            .map(|r| vy_manifest::ResourceInput {
                mime: r
                    .mime
                    .clone()
                    .unwrap_or_else(|| vy_manifest::mime_for_path(&r.path).to_string()),
                bytes: self.resources.get(&r.path).cloned().unwrap_or_default(),
                size_hint: r.w.zip(r.h),
            })
            .collect()
    }

    /// All bytes of the files.
    pub fn size(&self) -> usize {
        self.all().iter().map(|(_, b)| b.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const LIB: &str = "pub fn x() {}\n";
    pub(crate) const DRAFT: &str = r#"{"abi": "1.0", "name": "Prov", "summary": "Ett prov.", "lang": "sv", "memory_max": 32, "published": "2026-12-20"}"#;

    fn files(extra: &[(&str, &[u8])]) -> Result<Files, String> {
        let mut v = vec![
            (LIB_RS.to_string(), LIB.as_bytes().to_vec()),
            (MANIFEST.to_string(), DRAFT.as_bytes().to_vec()),
        ];
        v.extend(extra.iter().map(|(p, b)| (p.to_string(), b.to_vec())));
        Files::new(v)
    }

    /// The threat analysis, test 1: what cargo would read as more than
    /// code is refused by name, each kind of path that is no path of a
    /// page's is refused, and the template's files are taken.
    #[test]
    fn what_is_more_than_a_page_is_refused_before_anything_is_written() {
        assert!(files(&[]).is_ok());
        assert!(files(&[("src/ui/knapp.rs", b"pub fn k() {}")]).is_ok());
        for (path, said) in [
            ("Cargo.toml", "writes Cargo.toml itself"),
            ("Cargo.lock", "writes Cargo.lock itself"),
            ("build.rs", "no build script"),
            ("src/build.rs", "no build script"),
            (".cargo/config.toml", "no configuration of cargo's"),
            ("rust-toolchain", "no toolchain of its own"),
            ("rust-toolchain.toml", "no toolchain of its own"),
            ("../x.rs", "no part of it empty or starting with a dot"),
            (
                "src/../../x.rs",
                "no part of it empty or starting with a dot",
            ),
            ("/abs.rs", "no part of it empty or starting with a dot"),
            ("src//lib2.rs", "no part of it empty or starting with a dot"),
            (
                "src/.hidden.rs",
                "no part of it empty or starting with a dot",
            ),
            ("src/Stor.rs", "a-z, 0-9"),
            ("src/a b.rs", "a-z, 0-9"),
            ("src\\x.rs", "a-z, 0-9"),
            ("res/", "no part of it empty"),
            ("src/data.txt", "only Rust sources"),
            ("readme.md", "not a source"),
            ("vendor/x/lib.rs", "not a source"),
        ] {
            let why = files(&[(path, b"x")]).unwrap_err();
            assert!(why.contains(said), "{path}: {why}");
        }
        let long = format!("src/{}.rs", "a".repeat(MAX_PATH));
        assert!(files(&[(long.as_str(), b"")])
            .unwrap_err()
            .contains("at most 128"));
        let max = format!("src/{}.rs", "a".repeat(MAX_PATH - 7));
        assert_eq!(max.len(), MAX_PATH);
        assert!(files(&[(max.as_str(), b"")]).is_ok());
    }

    #[test]
    fn the_limits_hold() {
        let many: Vec<(String, Vec<u8>)> = (0..MAX_SOURCES)
            .map(|i| (format!("src/m{i}.rs"), Vec::new()))
            .collect();
        let refs: Vec<(&str, &[u8])> = many.iter().map(|(p, b)| (p.as_str(), &b[..])).collect();
        // With src/lib.rs, one more than the most.
        assert!(files(&refs).unwrap_err().contains("at most 64"));
        assert!(files(&refs[..MAX_SOURCES - 1]).is_ok());
        let big = vec![b'/'; MAX_SOURCE_BYTES];
        assert!(files(&[("src/big.rs", &big)])
            .unwrap_err()
            .contains("bytes of source; at most 1 MiB"));
        let data = vec![0u8; MAX_RESOURCE_BYTES];
        assert!(files(&[("res/a.bin", &data)]).is_ok());
        assert!(files(&[("res/a.bin", &data), ("res/b.bin", b"x")])
            .unwrap_err()
            .contains("at most 8 MiB"));
        assert!(files(&[("src/x.rs", &[0xff, 0xfe])])
            .unwrap_err()
            .contains("not UTF-8"));
    }

    #[test]
    fn the_manifest_and_its_resources() {
        let no_lib = Files::new(vec![(MANIFEST.into(), DRAFT.as_bytes().to_vec())]);
        assert!(no_lib.unwrap_err().contains("no src/lib.rs"));
        let no_manifest = Files::new(vec![(LIB_RS.into(), LIB.as_bytes().to_vec())]);
        assert!(no_manifest.unwrap_err().contains("no manifest.json"));
        let not_draft = Files::new(vec![
            (LIB_RS.into(), LIB.as_bytes().to_vec()),
            (MANIFEST.into(), b"{\"x\": 1}".to_vec()),
        ]);
        assert!(not_draft.unwrap_err().contains("is no draft"));

        let with = DRAFT.replace(
            "\"published\"",
            "\"resources\": [{\"path\": \"bilder/a.png\"}], \"published\"",
        );
        let take = |extra: &[(&str, &[u8])]| {
            let mut v = vec![
                (LIB_RS.to_string(), LIB.as_bytes().to_vec()),
                (MANIFEST.to_string(), with.as_bytes().to_vec()),
            ];
            v.extend(extra.iter().map(|(p, b)| (p.to_string(), b.to_vec())));
            Files::new(v)
        };
        assert!(take(&[])
            .unwrap_err()
            .contains("names the resource bilder/a.png, which was not sent"));
        let f = take(&[("bilder/a.png", b"png"), ("res/data.bin", b"d")]).unwrap();
        assert_eq!(f.resource_inputs().len(), 1);
        assert_eq!(f.resource_inputs()[0].mime, "image/png");
        assert_eq!(f.resources.len(), 2);
        assert!(take(&[("bilder/a.png", b"png"), ("bilder/b.png", b"x")])
            .unwrap_err()
            .contains("bilder/b.png: not a source"));

        let sneaky = DRAFT.replace(
            "\"published\"",
            "\"resources\": [{\"path\": \"../../etc/passwd\"}], \"published\"",
        );
        let why = Files::new(vec![
            (LIB_RS.into(), LIB.as_bytes().to_vec()),
            (MANIFEST.into(), sneaky.into_bytes()),
        ])
        .unwrap_err();
        assert!(why.contains("names a resource"), "{why}");
    }
}
