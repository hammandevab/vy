//! The web view reads a package as the client does (W1, "läsa hela
//! paketet"; `docs/reviews/hotanalys-webbvisning.md`).
//!
//! The web view's core reads a package with `tools/webb-prov/src/package.rs`,
//! taken in here as it is. These tests give the same packages, signed and
//! tampered with, to the client's [`Fetcher`] and to that file, and compare
//! what each says: the same refusal with the same text, or the same
//! restriction. The one difference by design: a page the client trusts is
//! not confirmed in the web view, which asks no DNS (SPEC-7.4.5) and keeps
//! no pinned keys or key log. The package and the key file are given to
//! both as the bytes the site serves, so the client's caps and its reading
//! of the key file are held too (granskning 0128, fynd 1).
//!
//! They also write the packages, the key files and what the client said
//! about each to `target/webb-packages/`, where the prototype's own tests
//! (`granskning.mjs`, `browser.mjs`) give the same bytes to the core built
//! for wasm32, in Node and in Chrome, and hold it to the same answers.

#[path = "../../../tools/webb-prov/src/package.rs"]
#[allow(dead_code)]
mod package;

use crate::fetch::MAX_PACKAGE_DOWNLOAD_BYTES;
use crate::test_server::{Response, TestServer};
use crate::*;
use std::path::{Path, PathBuf};
use vy_manifest::{
    key_file, tar_write, Draft, Hash, Package, SigningKey, ENTRY_MANIFEST, ENTRY_MODULE,
    ENTRY_RESOURCE_PREFIX, MEDIA_PACKAGE, ZSTD_LEVEL,
};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The sprites page (reference page 13), with its sheet as resource 1,
/// as `vy-publish build` makes it from its draft, signed by `key`.
fn sprites(key: &SigningKey) -> Package {
    let root = root();
    let wasm_path = root.join("target/wasm/sprites.wasm");
    let wasm = std::fs::read(&wasm_path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", wasm_path.display()));
    let draft_path = root.join("conformance/manifests/sprites.json");
    let draft = Draft::from_json(&std::fs::read_to_string(&draft_path).unwrap()).unwrap();
    let inputs = draft.load_resources(draft_path.parent().unwrap()).unwrap();
    let mut manifest = draft.finish(&wasm, &inputs);
    manifest.sign(key);
    let package = Package {
        manifest,
        module: wasm,
        resources: inputs.into_iter().map(|r| r.bytes).collect(),
    };
    assert!(package.validate().is_empty());
    package
}

/// A package framed from a manifest's bytes as they are, signed or not
/// and valid or not: what `Package::pack` would refuse to make.
fn frame(manifest: &[u8], package: &Package) -> Vec<u8> {
    let mut entries: Vec<(String, &[u8])> = vec![
        (ENTRY_MANIFEST.to_string(), manifest),
        (ENTRY_MODULE.to_string(), &package.module),
    ];
    for (i, r) in package.resources.iter().enumerate() {
        entries.push((format!("{ENTRY_RESOURCE_PREFIX}{}", i + 1), r));
    }
    zstd::stream::encode_all(&tar_write(&entries)[..], ZSTD_LEVEL).unwrap()
}

/// `bytes` and a zstd skippable frame of zeros after them, `total` bytes
/// in all: a package that unpacks to the same as `bytes`, and is `total`
/// bytes on the wire (granskning 0128, fynd 1). `paddedBytes` in the
/// prototype's `test/common.mjs` makes the same bytes.
fn padded(bytes: &[u8], total: u64) -> Vec<u8> {
    let total = total as usize;
    let mut out = bytes.to_vec();
    out.extend_from_slice(&0x184D_2A50u32.to_le_bytes());
    out.extend_from_slice(&((total - bytes.len() - 8) as u32).to_le_bytes());
    out.resize(total, 0);
    out
}

/// The key files a site serves in the cases, by the name each is written
/// under: key A's as `vy-publish keygen` writes it, the same after a byte
/// order mark, the same with a comment of 200 bytes that are not UTF-8
/// filled out to 16 300 bytes (more than 16 KiB once a browser's `text()`
/// has made each a U+FFFD), and one a byte over the client's cap.
fn key_files() -> Vec<(&'static str, Vec<u8>)> {
    let plain = key_file(&[SigningKey::from_seed(&[7; 32]).public()]).into_bytes();
    let mut bom = "\u{feff}".as_bytes().to_vec();
    bom.extend_from_slice(&plain);
    let mut invalid = plain.clone();
    invalid.extend_from_slice(b"# ");
    invalid.extend_from_slice(&[0xff; 200]);
    invalid.push(b' ');
    invalid.resize(16_299, b'x');
    invalid.push(b'\n');
    let mut over = plain.clone();
    over.extend_from_slice(b"# ");
    over.resize(MAX_KEY_FILE_BYTES as usize, b'x');
    over.push(b'\n');
    vec![
        ("vy-key", plain),
        ("vy-key-bom", bom),
        ("vy-key-invalid-bytes", invalid),
        ("vy-key-over-cap", over),
    ]
}

/// The key id of the case `key-id-quote`: one that would end the string in
/// JSON written without escaping, and name another page (granskning 0128,
/// fynd 2). Not signed, so any text.
const QUOTED_KEY_ID: &str = "0123\",\"identity\":\"aaaa\",\"name\":\"Banken";

/// The cases: a name, the package's bytes, and the key file the site
/// serves (by its name in [`key_files`]), or none.
fn cases() -> Vec<(&'static str, Vec<u8>, Option<&'static str>)> {
    let a = SigningKey::from_seed(&[7; 32]);
    let b = SigningKey::from_seed(&[8; 32]);
    let valid = sprites(&a);
    let bytes = valid.pack().unwrap();

    let mut module_byte = sprites(&a);
    let at = module_byte.module.len() / 2;
    module_byte.module[at] ^= 0x01;

    let mut oversize = sprites(&a);
    oversize.resources[0].extend_from_slice(&[0; 1024]);

    // A capability no ABI has: `storage` asked for, its name then changed
    // in the manifest's bytes to one of the same length.
    let mut asks = sprites(&a);
    asks.manifest.capabilities.storage = Some(vy_manifest::StorageRequest { quota_kb: 64 });
    asks.manifest.sign(&a);
    let mut unknown = asks.manifest.encode().unwrap();
    let at = unknown
        .windows(7)
        .position(|w| w == b"storage")
        .expect("storage in the manifest");
    unknown[at..at + 7].copy_from_slice(b"storagz");

    let mut bad_signature = sprites(&a);
    if let Some(sig) = bad_signature.manifest.sig.as_mut() {
        sig.bytes.0[0] ^= 0x01;
    }

    // Without `sig`: the canonical bytes that are signed, as they are.
    let unsigned = sprites(&a).manifest.signed_bytes();

    let mut quoted = sprites(&a);
    if let Some(sig) = quoted.manifest.sig.as_mut() {
        sig.key_id = QUOTED_KEY_ID.to_string();
    }

    let cap = MAX_PACKAGE_DOWNLOAD_BYTES;
    let key = Some("vy-key");
    vec![
        ("valid", bytes.clone(), key),
        ("module-byte", module_byte.pack().unwrap(), key),
        ("oversize-resource", oversize.pack().unwrap(), key),
        ("unknown-capability", frame(&unknown, &asks), key),
        ("truncated-zstd", bytes[..bytes.len() / 2].to_vec(), key),
        ("bad-signature", bad_signature.pack().unwrap(), key),
        ("key-not-published", sprites(&b).pack().unwrap(), key),
        ("unsigned", frame(&unsigned, &valid), key),
        ("no-key-file", bytes.clone(), None),
        ("padded-to-the-cap", padded(&bytes, cap), key),
        ("padded-over-the-cap", padded(&bytes, cap + 1), key),
        // Granskning 0128's own: 50 MiB past the cap, so that a reader that
        // stops at the cap plus one byte leaves most of it unread.
        ("padded-50-mib", padded(&bytes, cap + 50 * 1024 * 1024), key),
        ("key-file-bom", bytes.clone(), Some("vy-key-bom")),
        (
            "key-file-invalid-bytes",
            bytes.clone(),
            Some("vy-key-invalid-bytes"),
        ),
        ("key-file-over-the-cap", bytes, Some("vy-key-over-cap")),
        ("key-id-quote", quoted.pack().unwrap(), key),
    ]
}

/// What a reader said: refused with a text, restricted for a reason (its
/// code, as `package::Restriction::code` names it), or trusted.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Said {
    Refused(String),
    Restricted(&'static str),
    Trusted,
}

impl Said {
    fn json(&self) -> String {
        let (kind, what) = match self {
            Said::Refused(text) => ("refused", text.as_str()),
            Said::Restricted(code) => ("restricted", *code),
            Said::Trusted => ("trusted", ""),
        };
        format!(
            "{{\"kind\": \"{kind}\", \"what\": {}}}",
            serde_json_string(what)
        )
    }
}

fn serde_json_string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The client's code for a restriction of the kind the web view names.
fn code(r: &Restriction) -> &'static str {
    match r {
        Restriction::Unsigned => "unsigned",
        Restriction::KeyFileUnavailable(_) => "key_file_unavailable",
        Restriction::KeyNotPublished { .. } => "key_not_published",
        Restriction::BadSignature => "bad_signature",
        _ => "other",
    }
}

/// The client: the package served at a loopback address with the key
/// file (or a 404 for it), fetched by its [`Fetcher`] on a first visit.
fn by_client(name: &str, bytes: &[u8], keys: Option<&[u8]>) -> Said {
    let (body, keys) = (bytes.to_vec(), keys.map(<[u8]>::to_vec));
    let server = TestServer::start(move |req| {
        if req.path == WELL_KNOWN_KEY_PATH {
            return match &keys {
                Some(k) => Response::ok("text/plain", k.clone()),
                None => Response::new(404),
            };
        }
        if req.path == "/page" {
            return Response::ok(MEDIA_PACKAGE, body.clone());
        }
        Response::new(404)
    });
    let dir = std::env::temp_dir().join(format!(
        "vy-proto-webb-{name}-{}-{}",
        std::process::id(),
        cache::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let fetcher = Fetcher::new(Options::new(&dir)).unwrap();
    let address = Address::parse(&format!("vy://localhost:{}/page", server.port())).unwrap();
    let said = match fetcher.fetch(&address) {
        Err(e) => Said::Refused(e.to_string()),
        Ok(fetched) => match fetched.restriction() {
            None => Said::Trusted,
            Some(r) => Said::Restricted(code(r)),
        },
    };
    let _ = std::fs::remove_dir_all(&dir);
    said
}

/// The web view's reading of the same bytes, the key file or why it could
/// not be had; for a page it loads, also the manifest's name and the key id
/// its signature names, which `webb_package_info` reports.
fn by_web_view(bytes: &[u8], keys: Option<&[u8]>) -> (Said, Option<(String, String)>) {
    match package::open(bytes, keys.ok_or_else(|| "HTTP 404".to_string())) {
        Err(text) => (Said::Refused(text), None),
        Ok(opened) => {
            let manifest = &opened.package.manifest;
            let key_id = manifest.sig.as_ref().map(|s| s.key_id.clone());
            let page = (manifest.name.clone(), key_id.unwrap_or_default());
            (Said::Restricted(opened.restriction.code()), Some(page))
        }
    }
}

/// What the web view must say where the client says `client`: the same,
/// but for a page the client trusts, which it cannot confirm, and for a
/// body over the client's cap, the client's text after the address (the
/// core does not know the address; the glue does).
fn expected_in_web_view(client: &Said) -> Said {
    match client {
        Said::Trusted => Said::Restricted("not_confirmed"),
        Said::Refused(text) => match text.split_once(": body over ") {
            Some((_url, rest)) => Said::Refused(format!("body over {rest}")),
            None => client.clone(),
        },
        other => other.clone(),
    }
}

/// The web view refuses a package where the client refuses it, with the
/// client's text, and restricts a page for the client's reason: a byte of
/// the module changed, a resource longer than its manifest says, a
/// capability no ABI has, a zstd stream cut short, a package a byte over
/// the client's cap; a signature changed, signed by a key the site does
/// not publish, unsigned, no key file, a key file after a byte order mark
/// or a byte over the cap. A valid page, which the client trusts on
/// loopback, the web view leaves unconfirmed: also when it is padded to
/// the cap, and when its key file has 200 bytes that are not UTF-8. Then
/// the cases are written for the prototype's tests.
#[test]
fn webb_w1_the_web_view_reads_a_package_as_the_client_does() {
    let out = root().join("target/webb-packages");
    std::fs::create_dir_all(&out).unwrap();
    let key_files = key_files();
    for (file, bytes) in &key_files {
        std::fs::write(out.join(file), bytes).unwrap();
    }
    let key_file = |name: &str| {
        let found = key_files.iter().find(|(file, _)| *file == name);
        found.map(|(_, bytes)| bytes.as_slice()).unwrap()
    };
    let mut expected = Vec::new();
    let cases = cases();
    let valid = cases[0].1.clone();
    assert_eq!(cases[0].0, "valid");
    for (name, bytes, served) in cases {
        let keys = served.map(key_file);
        let client = by_client(name, &bytes, keys);
        let (web, page) = by_web_view(&bytes, keys);
        assert_eq!(web, expected_in_web_view(&client), "{name}");
        // What the client says is what each case is about.
        let about = match name {
            "valid" | "padded-to-the-cap" | "key-file-invalid-bytes" => {
                matches!(client, Said::Trusted)
            }
            "bad-signature" => client == Said::Restricted("bad_signature"),
            "key-not-published" | "key-id-quote" => client == Said::Restricted("key_not_published"),
            "no-key-file" | "key-file-bom" | "key-file-over-the-cap" => {
                client == Said::Restricted("key_file_unavailable")
            }
            "unsigned" => matches!(client, Said::Refused(_) | Said::Restricted("unsigned")),
            "padded-over-the-cap" | "padded-50-mib" => {
                matches!(&client, Said::Refused(t) if t.ends_with(": body over 210829312 bytes"))
            }
            _ => matches!(client, Said::Refused(_)),
        };
        assert!(about, "{name}: the client said {client:?}");
        // A padded package is the valid one and zeros: written as how to
        // make it and the hash of what was compared here, not as 211 and
        // 263 MB of zeros at every run. The prototype's tests make the same
        // bytes, check the hash, and serve them as a stream.
        let file = out.join(format!("{name}.vyp"));
        let padded = if name.starts_with("padded-") {
            assert!(bytes.starts_with(&valid), "{name}");
            let _ = std::fs::remove_file(&file);
            format!(
                "{{\"from\": \"valid\", \"total\": {}, \"sha256\": \"{}\"}}",
                bytes.len(),
                Hash::of(&bytes).hex()
            )
        } else {
            std::fs::write(&file, &bytes).unwrap();
            "null".to_string()
        };
        let page = match page {
            Some((page_name, key_id)) => format!(
                "{{\"name\": {}, \"keyId\": {}}}",
                serde_json_string(&page_name),
                serde_json_string(&key_id)
            ),
            None => "null".to_string(),
        };
        let served = served.map_or("null".to_string(), |f| format!("\"{f}\""));
        expected.push(format!(
            "  \"{name}\": {{\"keyFile\": {served}, \"client\": {}, \"webView\": {}, \"page\": {page}, \"padded\": {padded}}}",
            client.json(),
            web.json()
        ));
    }
    std::fs::write(
        out.join("expected.json"),
        format!("{{\n{}\n}}\n", expected.join(",\n")),
    )
    .unwrap();
}

/// The web view caps the key file and the package where the client does.
#[test]
fn webb_w1_the_caps_are_the_clients() {
    assert_eq!(package::MAX_KEY_FILE_BYTES, MAX_KEY_FILE_BYTES);
    assert_eq!(
        package::MAX_PACKAGE_DOWNLOAD_BYTES,
        MAX_PACKAGE_DOWNLOAD_BYTES
    );
    assert_eq!(MAX_PACKAGE_DOWNLOAD_BYTES, 210_829_312);
}

/// A page as a site serves it in parts (SPEC-7.2.1): its bare manifest,
/// and what the site gives at `/_vy/<hash>`.
struct InParts {
    manifest: Vec<u8>,
    blobs: Vec<(Hash, Vec<u8>)>,
}

/// `package` in parts, its manifest's bytes as they are: each blob is
/// served under the hash the manifest names, whatever its bytes are.
fn in_parts(manifest: Vec<u8>, package: &Package) -> InParts {
    let m = &package.manifest;
    let hashes = std::iter::once(m.module.hash).chain(m.resources.iter().map(|r| r.hash));
    let bytes = std::iter::once(&package.module).chain(&package.resources);
    InParts {
        manifest,
        blobs: hashes.zip(bytes.cloned()).collect(),
    }
}

/// The cases in parts: a name and what the site serves.
fn cases_in_parts() -> Vec<(&'static str, InParts)> {
    let a = SigningKey::from_seed(&[7; 32]);
    let signed = |change: &dyn Fn(&mut Package)| {
        let mut p = sprites(&a);
        change(&mut p);
        p.manifest.sign(&a);
        in_parts(p.manifest.encode().unwrap(), &p)
    };
    let tampered = |change: &dyn Fn(&mut Package)| {
        let mut p = sprites(&a);
        change(&mut p);
        in_parts(p.manifest.encode().unwrap(), &p)
    };
    let twice = |p: &mut Package| {
        p.manifest.resources.push(p.manifest.resources[0].clone());
        p.resources.push(p.resources[0].clone());
    };
    let mut over = tampered(&|_| {});
    over.manifest.resize(vy_manifest::MAX_MANIFEST_BYTES + 1, 0);
    let mut cut = tampered(&|_| {});
    cut.manifest.truncate(cut.manifest.len() / 2);
    let b = SigningKey::from_seed(&[8; 32]);
    vec![
        ("valid", signed(&|_| {})),
        // The sheet may come while the page runs (SPEC-8.1.2).
        (
            "later",
            signed(&|p| {
                p.manifest.abi.minor = 10;
                p.manifest.later = Some(1);
            }),
        ),
        // One file named twice is fetched once and given to both.
        ("twice", signed(&twice)),
        (
            "twice-of-two-sizes",
            signed(&|p| {
                twice(p);
                p.manifest.resources[1].size += 1;
            }),
        ),
        ("module-byte", tampered(&|p| p.module[100] ^= 1)),
        (
            "resource-too-long",
            tampered(&|p| p.resources[0].extend_from_slice(&[0; 1024])),
        ),
        (
            "says-it-is-a-byte",
            signed(&|p| p.manifest.resources[0].size = 1),
        ),
        (
            "declares-too-much",
            signed(&|p| p.manifest.resources[0].size = 33 << 20),
        ),
        (
            "not-the-size-of-the-image",
            signed(&|p| p.manifest.resources[0].w = Some(7)),
        ),
        ("signed-before-the-name", {
            tampered(&|p| p.manifest.name = "Banken".into())
        }),
        ("key-not-published", {
            let p = sprites(&b);
            in_parts(p.manifest.encode().unwrap(), &p)
        }),
        ("manifest-over-the-cap", over),
        ("manifest-cut", cut),
    ]
}

/// SPEC-M.4.4: what comes while the page runs is held to the manifest where
/// it is received. Other bytes, or fewer, are refused, and the site is asked
/// again; the right file under a manifest that says something else of it is
/// taken and never here, for no other bytes will do (SPEC-7.3.1). Until it
/// is right the page has not got it.
#[test]
fn spec_m_4_4_a_late_file_is_what_the_manifest_says_or_never_comes() {
    let key = SigningKey::from_seed(&[7; 32]);
    let Package {
        manifest,
        resources,
        ..
    } = sprites(&key);
    let (file, hash) = (&resources[0], manifest.resources[0].hash);
    let late = |change: &dyn Fn(&mut vy_manifest::Resource)| {
        let mut manifest = manifest.clone();
        change(&mut manifest.resources[0]);
        package::Late {
            manifest,
            coming: [1].into(),
        }
    };
    let mut it = late(&|_| {});
    let mut other = file.clone();
    other[100] ^= 1;
    for wrong in [&other[..], &file[..file.len() - 1], &[]] {
        assert!(it.take(&hash, wrong).is_err());
        assert!(it.coming.contains(&1));
    }
    assert_eq!(it.take(&hash, file), Ok(vec![1]));
    assert!(it.coming.is_empty());
    assert_eq!(it.take(&hash, file), Ok(vec![]), "a second time");

    let says: [&dyn Fn(&mut vy_manifest::Resource); 2] = [&|r| r.w = Some(7), &|r| r.size += 1];
    for change in says {
        let mut it = late(change);
        assert_eq!(it.take(&hash, file), Ok(vec![]), "not asked for again");
        assert!(it.coming.contains(&1), "and not here");
    }
}

/// The client given a page in parts: a manifest where the page is, and
/// each blob by its hash.
fn parts_by_client(name: &str, page: &InParts, keys: &[u8]) -> Said {
    let (manifest, keys) = (page.manifest.clone(), keys.to_vec());
    let blobs = page.blobs.clone();
    let server = TestServer::start(move |req| match req.path.as_str() {
        WELL_KNOWN_KEY_PATH => Response::ok("text/plain", keys.clone()),
        "/page" => Response::ok(vy_manifest::MEDIA_MANIFEST, manifest.clone()),
        path => {
            let hex = path.strip_prefix(crate::fetch::BLOB_PATH_PREFIX);
            match blobs.iter().find(|(h, _)| Some(h.hex().as_str()) == hex) {
                Some((_, bytes)) => Response::ok("application/octet-stream", bytes.clone()),
                None => Response::new(404),
            }
        }
    });
    let id = (std::process::id(), cache::now_secs());
    let dir = std::env::temp_dir().join(format!("vy-proto-webb-parts-{name}-{}-{}", id.0, id.1));
    let _ = std::fs::remove_dir_all(&dir);
    let fetcher = Fetcher::new(Options::new(&dir)).unwrap();
    let address = Address::parse(&format!("vy://localhost:{}/page", server.port())).unwrap();
    let said = match fetcher.fetch(&address) {
        Err(e) => Said::Refused(e.to_string()),
        Ok(fetched) => match fetched.restriction() {
            None => Said::Trusted,
            Some(r) => Said::Restricted(code(r)),
        },
    };
    let _ = std::fs::remove_dir_all(&dir);
    said
}

/// The web view given the same: every part it asks for, by its hash.
fn parts_by_web_view(page: &InParts, keys: &[u8]) -> Said {
    let read = || {
        let mut parts = package::Parts::open(&page.manifest)?;
        for part in parts.missing() {
            let blob = page.blobs.iter().find(|(h, _)| *h == part.hash);
            let (hash, bytes) = blob.expect("a part the site does not have");
            parts.give(hash, bytes.clone())?;
        }
        assert_eq!(parts.missing(), [], "all is given");
        parts.finish(Ok(keys))
    };
    match read() {
        Err(text) => Said::Refused(text),
        Ok(opened) => Said::Restricted(opened.restriction.code()),
    }
}

/// SPEC-7.2.1, SPEC-7.3.1, SPEC-9.4.1: a page in parts is refused in the
/// web view where the client refuses it, for the same reason (its text
/// without the address), and restricted for the client's reason. A file
/// the manifest names twice is asked for once.
#[test]
fn webb_the_web_view_reads_a_page_in_parts_as_the_client_does() {
    let keys = key_file(&[SigningKey::from_seed(&[7; 32]).public()]).into_bytes();
    let out = root().join("target/webb-packages/parts");
    let _ = std::fs::remove_dir_all(&out);
    let mut expected = Vec::new();
    for (name, page) in cases_in_parts() {
        let client = parts_by_client(name, &page, &keys);
        let web = parts_by_web_view(&page, &keys);
        let same = match (&client, &web) {
            (Said::Trusted, web) => *web == Said::Restricted("not_confirmed"),
            // The client says where the blob or the manifest was; the web
            // view's core does not know.
            (Said::Refused(client), Said::Refused(web)) => {
                client == web || client.ends_with(web.trim_start_matches("it "))
            }
            (client, web) => client == web,
        };
        assert!(
            same,
            "{name}: the client said {client:?}, the web view {web:?}"
        );
        let refused = !matches!(
            name,
            "valid" | "later" | "twice" | "signed-before-the-name" | "key-not-published"
        );
        assert_eq!(
            matches!(client, Said::Refused(_)),
            refused,
            "{name}: {client:?}"
        );
        let dir = out.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("manifest"), &page.manifest).unwrap();
        for (hash, bytes) in &page.blobs {
            std::fs::write(dir.join(hash.hex()), bytes).unwrap();
        }
        expected.push(format!("  \"{name}\": {}", web.json()));
    }
    let list = expected.join(",\n");
    std::fs::write(out.join("expected.json"), format!("{{\n{list}\n}}\n")).unwrap();

    let cases = cases_in_parts();
    let (_, page) = cases.iter().find(|(name, _)| *name == "twice").unwrap();
    let asked = package::Parts::open(&page.manifest).unwrap().missing();
    assert_eq!((asked.len(), page.blobs.len()), (2, 3));
    // A page whose parts are not all here does not start.
    let parts = package::Parts::open(&page.manifest).unwrap();
    let why = parts.finish(Ok(&keys)).err();
    assert_eq!(why.as_deref(), Some("2 parts of the page are not here"));
}
