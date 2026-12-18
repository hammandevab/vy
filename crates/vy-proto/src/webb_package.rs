//! The web view reads a package as the client does (W1, "läsa hela
//! paketet"; `docs/reviews/hotanalys-webbvisning.md`).
//!
//! The web view's core reads a package with `tools/webb-prov/src/package.rs`,
//! taken in here as it is. These tests give the same packages, signed and
//! tampered with, to the client's [`Fetcher`] and to that file, and compare
//! what each says: the same refusal with the same text, or the same
//! restriction. The one difference by design: a page the client trusts is
//! not confirmed in the web view, which cannot ask DNS (SPEC-7.4.5).
//!
//! They also write the packages, the key file and what the client said
//! about each to `target/webb-packages/`, where the prototype's own tests
//! (`granskning.mjs`, `browser.mjs`) give the same bytes to the core built
//! for wasm32, in Node and in Chrome, and hold it to the same answers.

#[path = "../../../tools/webb-prov/src/package.rs"]
#[allow(dead_code)]
mod package;

use crate::test_server::{Response, TestServer};
use crate::*;
use std::path::{Path, PathBuf};
use vy_manifest::{
    key_file, tar_write, Draft, Package, SigningKey, ENTRY_MANIFEST, ENTRY_MODULE,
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

/// The cases: a name, the package's bytes, and whether the site serves its
/// key file (with key A in it).
fn cases() -> Vec<(&'static str, Vec<u8>, bool)> {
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

    vec![
        ("valid", bytes.clone(), true),
        ("module-byte", module_byte.pack().unwrap(), true),
        ("oversize-resource", oversize.pack().unwrap(), true),
        ("unknown-capability", frame(&unknown, &asks), true),
        ("truncated-zstd", bytes[..bytes.len() / 2].to_vec(), true),
        ("bad-signature", bad_signature.pack().unwrap(), true),
        ("key-not-published", sprites(&b).pack().unwrap(), true),
        ("unsigned", frame(&unsigned, &valid), true),
        ("no-key-file", bytes, false),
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
fn by_client(name: &str, bytes: &[u8], keys: Option<&str>) -> Said {
    let (body, keys) = (bytes.to_vec(), keys.map(str::to_string));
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
/// not be had.
fn by_web_view(bytes: &[u8], keys: Option<&str>) -> Said {
    match package::open(bytes, keys.ok_or_else(|| "HTTP 404".to_string())) {
        Err(text) => Said::Refused(text),
        Ok(opened) => Said::Restricted(opened.restriction.code()),
    }
}

/// What the web view must say where the client says `client`: the same,
/// but for a page the client trusts, which it cannot confirm in DNS.
fn expected_in_web_view(client: &Said) -> Said {
    match client {
        Said::Trusted => Said::Restricted("not_confirmed_in_dns"),
        other => other.clone(),
    }
}

/// The web view refuses a package where the client refuses it, with the
/// client's text, and restricts a page for the client's reason: a byte of
/// the module changed, a resource longer than its manifest says, a
/// capability no ABI has, a zstd stream cut short; a signature changed,
/// signed by a key the site does not publish, unsigned, and no key file.
/// A valid page, which the client trusts on loopback, the web view leaves
/// unconfirmed. Then the cases are written for the prototype's tests.
#[test]
fn webb_w1_the_web_view_reads_a_package_as_the_client_does() {
    let keys = key_file(&[SigningKey::from_seed(&[7; 32]).public()]);
    let out = root().join("target/webb-packages");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("vy-key"), &keys).unwrap();
    let mut expected = Vec::new();
    for (name, bytes, serve_keys) in cases() {
        let keys = serve_keys.then_some(keys.as_str());
        let client = by_client(name, &bytes, keys);
        let web = by_web_view(&bytes, keys);
        assert_eq!(web, expected_in_web_view(&client), "{name}");
        // What the client says is what each case is about.
        let about = match name {
            "valid" => matches!(client, Said::Trusted),
            "bad-signature" => client == Said::Restricted("bad_signature"),
            "key-not-published" => client == Said::Restricted("key_not_published"),
            "no-key-file" => client == Said::Restricted("key_file_unavailable"),
            "unsigned" => matches!(client, Said::Refused(_) | Said::Restricted("unsigned")),
            _ => matches!(client, Said::Refused(_)),
        };
        assert!(about, "{name}: the client said {client:?}");
        std::fs::write(out.join(format!("{name}.vyp")), &bytes).unwrap();
        expected.push(format!(
            "  \"{name}\": {{\"keyFile\": {serve_keys}, \"client\": {}, \"webView\": {}}}",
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

/// The web view caps the key file where the client does.
#[test]
fn webb_w1_the_key_file_cap_is_the_clients() {
    assert_eq!(package::MAX_KEY_FILE_BYTES, MAX_KEY_FILE_BYTES);
}
