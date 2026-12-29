//! Content format (SPEC §4, §8): the manifest as canonical CBOR and as
//! JSON, validation against module and resources, the capability policy,
//! Ed25519 signatures (SPEC-7.4.1) and the package framing (SPEC-4.4.1).
//!
//! Nothing here touches the network; that is `vy-proto`.
#![deny(missing_docs)]

mod cbor;
mod delegation;
mod draft;
mod log;
mod manifest;
mod package;
mod policy;
mod sign;
mod validate;

pub use delegation::{
    delegated_keys, delegation_line, delegation_zone, dns_txt_delegation_record,
    dns_txt_delegation_zone_line, parse_dns_txt_delegation, DELEGATION_TAG,
    DNS_TXT_DELEGATION_PREFIX, MAX_DELEGATION_FILE_BYTES, MAX_DELEGATION_HOST,
    WELL_KNOWN_DELEGATION_PATH,
};
pub use draft::{mime_for_path, Draft, DraftResource, ResourceInput};
pub use log::{KeyLog, LogEntry, LOG_GENESIS, MAX_LOG_BYTES, MAX_LOG_HOST_BYTES};
pub use manifest::{
    from_hex, hex, AbiVersion, Blob, CapabilityRequests, Empty, Entry, Hash, Manifest,
    MessagingRequest, MinSize, NetRequest, Resource, SigBytes, Signature, StorageRequest, Touch,
    MAX_FALLBACK_BYTES, MAX_MANIFEST_BYTES, MAX_NAME_CHARS, MAX_NET_ORIGINS, MAX_STORAGE_QUOTA_KB,
    MAX_SUMMARY_BYTES, MIME_WASM, TOUCH_BUTTONS, TOUCH_LABEL_MAX,
};
pub use package::{
    tar_read, tar_write, Package, PackageError, ENTRY_MANIFEST, ENTRY_MODULE,
    ENTRY_RESOURCE_PREFIX, MAX_PACKAGE_BYTES, MEDIA_MANIFEST, MEDIA_PACKAGE, ZSTD_LEVEL,
};
pub use policy::{Grant, Requested, Trust};
pub use sign::{
    dns_txt_name, dns_txt_record, dns_txt_zone_line, key_file, key_id, parse_dns_txt,
    parse_key_file, PublicKey, SigningKey, DNS_TXT_LABEL, DNS_TXT_PREFIX, KEY_ID_HEX_LEN,
};
pub use validate::{
    image_dimensions, is_bcp47, is_date, is_key_id, is_origin, module_imports,
    module_initial_pages, png_dimensions, webp_dimensions, Problem, AUTO_STORAGE_QUOTA_KB,
    MAX_MODULE_BYTES, MAX_RESOURCES_BYTES, MAX_RESOURCE_BYTES, RESOURCE_MIMES,
};

use std::fmt;

/// Capabilities defined in 1.0 (SPEC-8.2.1), in id order (`vy_abi::cap`).
pub const CAPABILITIES: &[&str] = &vy_abi::cap::NAMES;

/// Why bytes or text are not a manifest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// More than 64 KB (SPEC-4.1.3).
    TooLarge {
        /// Size given.
        size: usize,
    },
    /// Valid CBOR that is not in canonical form (SPEC-4.1.3).
    NonCanonical {
        /// Byte offset of the offending item.
        at: usize,
        /// What is wrong.
        reason: &'static str,
    },
    /// Not CBOR, or a CBOR type the schema does not use.
    Malformed {
        /// Byte offset.
        at: usize,
        /// Decoder message.
        message: String,
    },
    /// Input ended inside an item.
    Truncated,
    /// Bytes after the manifest.
    Trailing {
        /// Offset of the first extra byte.
        at: usize,
    },
    /// A key the schema does not define (SPEC-8.1.2).
    UnknownField(String),
    /// The same key twice.
    DuplicateField(String),
    /// A required field is absent (SPEC-8.1.1).
    MissingField(&'static str),
    /// A field with the right type but an impossible value.
    Field {
        /// Field name.
        field: &'static str,
        /// What is wrong.
        reason: String,
    },
    /// `encode` on a manifest without `sig` (SPEC-8.1.1).
    Unsigned,
    /// The JSON form did not parse.
    Json(String),
    /// Compression or file error.
    Io(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { size } => {
                write!(
                    f,
                    "manifest is {size} bytes, at most {MAX_MANIFEST_BYTES} (SPEC-4.1.3)"
                )
            }
            Self::NonCanonical { at, reason } => {
                write!(f, "not canonical CBOR at byte {at}: {reason} (SPEC-4.1.3)")
            }
            Self::Malformed { at, message } => write!(f, "malformed CBOR at byte {at}: {message}"),
            Self::Truncated => f.write_str("truncated CBOR"),
            Self::Trailing { at } => write!(f, "trailing bytes after the manifest at byte {at}"),
            Self::UnknownField(k) => write!(f, "unknown field {k:?} (SPEC-8.1.2)"),
            Self::DuplicateField(k) => write!(f, "duplicate field {k:?}"),
            Self::MissingField(k) => write!(f, "missing required field {k:?} (SPEC-8.1.1)"),
            Self::Field { field, reason } => write!(f, "field {field:?}: {reason}"),
            Self::Unsigned => f.write_str("manifest is not signed; sig is required (SPEC-8.1.1)"),
            Self::Json(e) => write!(f, "manifest JSON: {e}"),
            Self::Io(e) => write!(f, "io: {e}"),
        }
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cbor::{encode_key, Enc};
    use sha2::Digest;
    use std::path::{Path, PathBuf};

    /// The repository root.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .unwrap()
    }

    /// The draft of a reference module, `conformance/manifests/<name>.json`,
    /// and the directory its resource paths are relative to.
    fn conformance_draft(name: &str) -> (Draft, PathBuf) {
        let dir = root().join("conformance/manifests");
        let path = dir.join(format!("{name}.json"));
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let draft = Draft::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        (draft, dir)
    }

    /// The reference module `target/wasm/<name>.wasm`, when it is built.
    fn built_module(name: &str) -> Option<Vec<u8>> {
        let path = root().join(format!("target/wasm/{name}.wasm"));
        match std::fs::read(&path) {
            Ok(wasm) => Some(wasm),
            Err(_) => {
                eprintln!(
                    "skipped: {} missing (run tools/build_modules.sh)",
                    path.display()
                );
                None
            }
        }
    }

    /// RFC 8032 §7.1 test vector 1: a publicly known key, never a secret.
    pub(crate) const TEST_SEED: [u8; 32] = [
        0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c,
        0xc4, 0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae,
        0x7f, 0x60,
    ];
    const TEST_PUBLIC_HEX: &str =
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";

    fn test_key() -> SigningKey {
        SigningKey::from_seed(&TEST_SEED)
    }

    /// A module with `pages` initial pages and the six exports.
    fn module(pages: u32) -> Vec<u8> {
        wat::parse_str(format!(
            r#"(module (memory (export "memory") {pages})
                (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
                (func (export "vy_frame") (param i32) (result i32) i32.const 0)
                (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
                (func (export "vy_resize") (param i32 i32 f32))
                (func (export "vy_suspend") (result i32) i32.const 0)
                (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
        ))
        .unwrap()
    }

    /// A PNG header for a `w`×`h` image (signature + IHDR only).
    fn png(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        b.extend_from_slice(&13u32.to_be_bytes());
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[8, 6, 0, 0, 0]);
        b.extend_from_slice(&[0, 0, 0, 0]);
        b
    }

    fn draft() -> Draft {
        Draft::from_json(include_str!("../../../conformance/manifests/hello.json")).unwrap()
    }

    /// The hello draft, finished with a 2-page module and no resources, signed.
    fn hello() -> (Manifest, Vec<u8>) {
        let wasm = module(2);
        let mut m = draft().finish(&wasm, &[]);
        m.sign(&test_key());
        (m, wasm)
    }

    /// A manifest with a PNG resource, signed.
    fn with_image() -> (Manifest, Vec<u8>, Vec<ResourceInput>) {
        let wasm = module(2);
        let res = vec![ResourceInput {
            mime: "image/png".into(),
            bytes: png(320, 200),
            size_hint: None,
        }];
        let mut m = draft().finish(&wasm, &res);
        m.sign(&test_key());
        (m, wasm, res)
    }

    /// Top-level entries of a CBOR map as (key, encoded value) pairs.
    fn entries(bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut d = minicbor::Decoder::new(bytes);
        let n = d.map().unwrap().unwrap();
        let mut out = Vec::new();
        for _ in 0..n {
            let key = d.str().unwrap().to_string();
            let start = d.position();
            d.skip().unwrap();
            out.push((key, bytes[start..d.position()].to_vec()));
        }
        assert_eq!(d.position(), bytes.len());
        out
    }

    /// Rebuild a map from entries in the given order, without sorting.
    fn rebuild(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut e = Enc::new(Vec::new());
        e.map(entries.len() as u64).unwrap();
        let mut out = e.into_writer();
        for (k, v) in entries {
            out.extend(encode_key(k));
            out.extend_from_slice(v);
        }
        out
    }

    /// SPEC-8.2.1: the six capabilities of 1.0. The manifest form is a map
    /// from name to parameter object: `net` carries its origins, `storage`
    /// its quota, the rest an empty object (decision 31); the limits of the
    /// sentence are enforced; unknown names, parameters and the old
    /// top-level `net` are refused.
    #[test]
    fn spec_8_2_1_capability_list() {
        assert_eq!(CAPABILITIES.len(), 6);
        for c in [
            "net",
            "storage",
            "clipboard",
            "hires_time",
            "ime",
            "persist_frame",
        ] {
            assert!(CAPABILITIES.contains(&c));
        }
        let (mut m, wasm) = hello();
        m.capabilities.net = Some(NetRequest {
            origins: (0..17).map(|i| format!("https://o{i}.example")).collect(),
        });
        m.capabilities.storage = Some(StorageRequest { quota_kb: 16_385 });
        let problems = m.validate(&wasm, &Vec::<Vec<u8>>::new());
        assert!(problems.contains(&Problem::NetOriginsTooMany { count: 17 }));
        assert!(problems.contains(&Problem::StorageQuotaTooLarge { quota_kb: 16_385 }));
        m.capabilities.net.as_mut().unwrap().origins.truncate(16);
        m.capabilities.storage.as_mut().unwrap().quota_kb = 16_384;
        assert!(m.validate(&wasm, &Vec::<Vec<u8>>::new()).is_empty());

        // The JSON form of a draft.
        let d = Draft::from_json(&minimal_json(
            r#", "capabilities": {"net": {"origins": ["https://a.example"]}, "storage": {"quota_kb": 16}, "ime": {}, "clipboard": {}, "hires_time": {}, "persist_frame": {}}"#,
        ))
        .unwrap();
        assert_eq!(
            d.capabilities.net,
            Some(NetRequest {
                origins: vec!["https://a.example".into()]
            })
        );
        assert_eq!(
            d.capabilities.storage,
            Some(StorageRequest { quota_kb: 16 })
        );
        assert!(d.capabilities.requests("persist_frame") && !d.capabilities.requests("file"));
        assert_eq!(d.capabilities.iter().count(), 6);
        let (chat, _) = conformance_draft("chat");
        assert_eq!(
            chat.capabilities.net.as_ref().map(|n| n.origins.as_slice()),
            Some(&["https://chat.example".to_string()][..])
        );
        assert_eq!(
            conformance_draft("settings").0.capabilities.storage,
            Some(StorageRequest { quota_kb: 16 })
        );
        for bad in [
            r#", "capabilities": ["ime"]"#,
            r#", "capabilities": {"file": {}}"#,
            r#", "capabilities": {"ime": {"x": 1}}"#,
            r#", "capabilities": {"net": {"origins": "https://a.example"}}"#,
            r#", "capabilities": {"net": {}}"#,
            r#", "capabilities": {"storage": {}}"#,
            r#", "net": {"origins": []}"#,
        ] {
            assert!(
                matches!(Draft::from_json(&minimal_json(bad)), Err(Error::Json(_))),
                "{bad}"
            );
        }
    }

    /// A minimal valid draft as JSON text, with `extra` members spliced in.
    fn minimal_json(extra: &str) -> String {
        format!(
            r#"{{"abi": "1.0", "name": "x", "summary": "s", "lang": "sv", "memory_max": 32, "published": "2026-11-05"{extra}}}"#
        )
    }

    /// SPEC-4.1.3, SPEC-4.1.4, SPEC-4.1.5: size limits.
    #[test]
    fn spec_4_1_3_size_limits() {
        assert_eq!(MAX_MANIFEST_BYTES, 65_536);
        assert_eq!(MAX_MODULE_BYTES, 8_388_608);
        assert_eq!(MAX_RESOURCE_BYTES, 33_554_432);
        assert_eq!(MAX_RESOURCES_BYTES, 201_326_592);
        let (mut m, wasm) = hello();
        m.fallback = Some("x".repeat(MAX_MANIFEST_BYTES));
        let problems = m.validate(&wasm, &Vec::<Vec<u8>>::new());
        assert!(problems
            .iter()
            .any(|p| matches!(p, Problem::ManifestTooLarge { .. })));
        assert!(problems
            .iter()
            .any(|p| matches!(p, Problem::FallbackTooLong { .. })));
        // Decoding refuses anything over the limit before parsing it.
        let big = vec![0u8; MAX_MANIFEST_BYTES + 1];
        assert_eq!(
            Manifest::decode(&big),
            Err(Error::TooLarge {
                size: MAX_MANIFEST_BYTES + 1
            })
        );
        // Resources are bounded in all and each (SPEC-4.1.5), by declared size, and
        // the module by its bytes (SPEC-4.1.4).
        let (mut m, wasm, res) = with_image();
        m.resources[0].size = MAX_RESOURCES_BYTES + 1;
        let bytes: Vec<Vec<u8>> = res.iter().map(|r| r.bytes.clone()).collect();
        assert!(m
            .validate(&wasm, &bytes)
            .contains(&Problem::ResourcesTooLarge {
                bytes: MAX_RESOURCES_BYTES + 1
            }));
        // Seven at the limit of one are over the limit of all, and one byte
        // over the limit of one is refused though all have room.
        let (mut m, _, _) = with_image();
        let one = m.resources[0].clone();
        m.resources = vec![one; 7];
        for r in &mut m.resources {
            r.size = MAX_RESOURCE_BYTES;
        }
        assert_eq!(
            m.declared_size_problems(),
            [Problem::ResourcesTooLarge {
                bytes: 7 * MAX_RESOURCE_BYTES
            }]
        );
        m.resources.truncate(6);
        assert_eq!(m.declared_size_problems(), []);
        m.resources.truncate(1);
        m.resources[0].size += 1;
        assert_eq!(
            m.declared_size_problems(),
            [Problem::ResourceTooLarge {
                index: 1,
                bytes: MAX_RESOURCE_BYTES + 1
            }]
        );
        let (m, _) = hello();
        let huge = vec![0u8; MAX_MODULE_BYTES + 1];
        assert!(m
            .validate(&huge, &Vec::<Vec<u8>>::new())
            .contains(&Problem::ModuleTooLarge {
                bytes: MAX_MODULE_BYTES + 1
            }));
    }

    /// SPEC-4.1.1: a package is one manifest, exactly one module, zero or
    /// more resources; the manifest must account for every byte of them.
    #[test]
    fn spec_4_1_1_package_shape() {
        let (manifest, wasm) = hello();
        let p = Package {
            manifest,
            module: wasm,
            resources: vec![],
        };
        assert!(p.validate().is_empty());
        let unpacked = Package::unpack(&p.pack().unwrap()).unwrap();
        assert_eq!(unpacked, p);

        let (manifest, wasm, res) = with_image();
        let p = Package {
            manifest,
            module: wasm,
            resources: res.into_iter().map(|r| r.bytes).collect(),
        };
        assert!(p.validate().is_empty());
        assert_eq!(Package::unpack(&p.pack().unwrap()).unwrap(), p);

        // A resource the manifest does not declare, or one it declares but
        // the package lacks, is not a package.
        let mut extra = p.clone();
        extra.resources.push(vec![1, 2, 3]);
        assert!(extra.validate().contains(&Problem::ResourceCountMismatch {
            declared: 1,
            given: 2
        }));
        let mut missing = p.clone();
        missing.resources.clear();
        assert!(matches!(
            Package::unpack(&missing.pack().unwrap()),
            Err(PackageError::Invalid(problems))
                if problems.contains(&Problem::ResourceCountMismatch { declared: 1, given: 0 })
        ));
        // Exactly one module: other bytes under the manifest's hash are refused.
        let mut swapped = p.clone();
        swapped.module = module(3);
        assert!(matches!(
            Package::unpack(&swapped.pack().unwrap()),
            Err(PackageError::Invalid(problems))
                if problems.iter().any(|p| matches!(p, Problem::ModuleHashMismatch { .. }))
        ));
        // The reference drafts: hello has no resources, gallery and shop
        // eight each, and a draft without the required fields is no draft.
        assert!(conformance_draft("hello").0.resources.is_empty());
        assert_eq!(conformance_draft("gallery").0.resources.len(), 8);
        assert_eq!(conformance_draft("shop").0.resources.len(), 8);
        assert!(matches!(
            Draft::from_json(r#"{"abi": "1.0"}"#),
            Err(Error::Json(_))
        ));
    }

    /// SPEC-4.1.2, SPEC-2.1.2: package identity is SHA-256 of the canonical
    /// CBOR without `sig`, so re-signing keeps the identity and any other
    /// change moves it. The canonical bytes of the hello draft are pinned.
    #[test]
    fn spec_4_1_2_identity_is_hash_of_canonical_cbor() {
        let (signed, wasm) = hello();
        let unsigned = Manifest {
            sig: None,
            ..signed.clone()
        };
        assert_eq!(signed.identity(), unsigned.identity());
        assert_eq!(signed.identity(), Hash::of(&unsigned.signed_bytes()));
        assert_ne!(signed.signed_bytes(), signed.encode().unwrap());
        let mut other = signed.clone();
        other.name.push('!');
        assert_ne!(other.identity(), signed.identity());

        // Determinism: the hello draft with this module encodes to these bytes,
        // keys sorted by their encoding (shorter first, then bytewise).
        let module_hash = Hash::of(&wasm).hex();
        let mut expected = String::new();
        expected.push_str("a9"); // map(9)
        expected.push_str("63616269"); // "abi"
        expected.push_str(&text_hex("1.0"));
        expected.push_str("646c616e67"); // "lang"
        expected.push_str(&text_hex("sv"));
        expected.push_str("646e616d65"); // "name"
        expected.push_str(&text_hex("Hej från Vy"));
        expected.push_str("666d6f64756c65"); // "module"
        expected.push_str("a2"); // {2}
        expected.push_str("6468617368"); // "hash"
        expected.push_str(&("5820".to_string() + &module_hash));
        expected.push_str("6473697a65"); // "size"
        expected.push_str(&uint_hex(wasm.len() as u64));
        expected.push_str("6773756d6d617279"); // "summary"
        expected.push_str(&text_hex(&signed.summary));
        expected.push_str("6866616c6c6261636b"); // "fallback"
        expected.push_str(&text_hex(signed.fallback.as_ref().unwrap()));
        expected.push_str("697075626c6973686564"); // "published"
        expected.push_str(&text_hex("2026-11-04"));
        expected.push_str("6a6d656d6f72795f6d6178"); // "memory_max"
        expected.push_str("1820"); // 32
        expected.push_str("6a736f757263655f75726c"); // "source_url"
        expected.push_str(&text_hex(signed.source_url.as_ref().unwrap()));
        assert_eq!(hex(&signed.signed_bytes()), expected);
        assert_eq!(
            signed.identity().hex(),
            Hash::of(&from_hex_vec(&expected)).hex()
        );
    }

    fn text_hex(s: &str) -> String {
        let mut e = Enc::new(Vec::new());
        e.str(s).unwrap();
        hex(&e.into_writer())
    }

    fn uint_hex(v: u64) -> String {
        let mut e = Enc::new(Vec::new());
        e.u64(v).unwrap();
        hex(&e.into_writer())
    }

    fn from_hex_vec(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    /// SPEC-4.1.3: non-canonical CBOR or > 64 KB is rejected: non-shortest
    /// integers, indefinite lengths, unsorted or duplicate keys, trailing
    /// bytes, empty optional containers.
    #[test]
    fn spec_4_1_3_rejects_non_canonical() {
        let (m, _) = hello();
        let canonical = m.encode().unwrap();
        assert_eq!(Manifest::decode(&canonical).unwrap(), m);

        // memory_max 32 as 0x19 0x00 0x20 instead of 0x18 0x20.
        let mut e = entries(&canonical);
        let i = e.iter().position(|(k, _)| k == "memory_max").unwrap();
        assert_eq!(e[i].1, vec![0x18, 0x20]);
        e[i].1 = vec![0x19, 0x00, 0x20];
        assert!(matches!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::NonCanonical { reason, .. }) if reason.contains("shortest")
        ));

        // Indefinite-length top-level map.
        let mut indefinite = vec![0xbf];
        for (k, v) in entries(&canonical) {
            indefinite.extend(encode_key(&k));
            indefinite.extend(v);
        }
        indefinite.push(0xff);
        assert!(matches!(
            Manifest::decode(&indefinite),
            Err(Error::NonCanonical { reason, .. }) if reason.contains("indefinite")
        ));

        // Keys out of order.
        let mut e = entries(&canonical);
        e.swap(0, 1);
        assert!(matches!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::NonCanonical { reason, .. }) if reason.contains("order")
        ));

        // Duplicate key.
        let mut e = entries(&canonical);
        let dup = e[0].clone();
        e.insert(1, dup);
        assert!(matches!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::DuplicateField(k)) if k == "abi"
        ));

        // Trailing byte.
        let mut trailing = canonical.clone();
        trailing.push(0);
        assert!(matches!(
            Manifest::decode(&trailing),
            Err(Error::Trailing { .. })
        ));

        // Empty optional array must be omitted.
        let mut e = entries(&canonical);
        e.push(("resources".into(), vec![0x80]));
        e.sort_by_key(|a| encode_key(&a.0));
        assert!(matches!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::NonCanonical { reason, .. }) if reason.contains("omitted")
        ));

        // A float where an integer belongs is malformed, not canonical.
        let mut e = entries(&canonical);
        let i = e.iter().position(|(k, _)| k == "memory_max").unwrap();
        e[i].1 = vec![0xf9, 0x50, 0x00];
        assert!(matches!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::Malformed { .. })
        ));
    }

    /// SPEC-4.3.1: unknown ABI major version is rejected before loading.
    #[test]
    fn spec_4_3_1_unknown_major_rejected() {
        let (mut m, wasm) = hello();
        m.abi = "2.0".parse().unwrap();
        assert!(m
            .validate(&wasm, &Vec::<Vec<u8>>::new())
            .contains(&Problem::AbiMajor { found: 2 }));
        assert!(!m.abi.runs_on(AbiVersion::CURRENT));
        // The version text has one form.
        for bad in ["1", "1.0.0", "01.0", "1.00", "v1.0", "1. 0", ""] {
            assert!(bad.parse::<AbiVersion>().is_err(), "{bad:?}");
        }
        assert_eq!("1.10".parse::<AbiVersion>().unwrap(), AbiVersion::CURRENT);
    }

    /// SPEC-4.3.2: a 1.y module runs on a 1.x client when y <= x.
    #[test]
    fn spec_4_3_2_minor_compat() {
        let v = |major, minor| AbiVersion { major, minor };
        assert!(v(1, 0).runs_on(v(1, 0)));
        assert!(v(1, 0).runs_on(v(1, 3)));
        assert!(v(1, 2).runs_on(v(1, 3)));
        assert!(!v(1, 4).runs_on(v(1, 3)));
        assert!(!v(2, 0).runs_on(v(1, 9)));
        assert!(!v(0, 9).runs_on(v(1, 0)));
        // The JSON form carries the same text, and a 1.1 draft does not run
        // on a 1.0 client.
        assert!(conformance_draft("hello")
            .0
            .abi
            .runs_on(AbiVersion::CURRENT));
        let one_one = Draft::from_json(&minimal_json("").replace("\"1.0\"", "\"1.1\"")).unwrap();
        assert_eq!(one_one.abi, v(1, 1));
        assert!(!one_one.abi.runs_on(v(1, 0)));
        assert!(one_one.abi.runs_on(v(1, 1)) && one_one.abi.runs_on(v(1, 2)));
    }

    /// SPEC-4.4.1: package media type and zstd+tar framing with the entries
    /// `manifest.cbor`, `module.wasm`, `res/1`, … in that order.
    #[test]
    fn spec_4_4_1_package_framing() {
        assert_eq!(MEDIA_PACKAGE, "application/vy-package+zstd");
        let (manifest, module, res) = with_image();
        let p = Package {
            manifest,
            module,
            resources: res.into_iter().map(|r| r.bytes).collect(),
        };
        let bytes = p.pack().unwrap();
        assert_eq!(&bytes[..4], &[0x28, 0xb5, 0x2f, 0xfd], "zstd magic");
        let tar = zstd::stream::decode_all(&bytes[..]).unwrap();
        let entries = tar_read(&tar).unwrap();
        let names: Vec<&str> = entries.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["manifest.cbor", "module.wasm", "res/1"]);
        assert_eq!(entries[0].1, p.manifest.encode().unwrap());
        assert_eq!(entries[1].1, p.module);
        assert_eq!(entries[2].1, p.resources[0]);
        assert_eq!(Package::unpack(&bytes).unwrap(), p);
        // Packing is deterministic.
        assert_eq!(p.pack().unwrap(), bytes);
        // And the same bytes as of the whole archive at once, whatever the
        // entries' lengths are to the encoder's own blocks of 128 KB.
        let mut large = p.clone();
        let noise = |n: usize, by: u32| -> Vec<u8> {
            (0..n as u32)
                .map(|i| (i.wrapping_mul(by) >> 13) as u8)
                .collect()
        };
        large.resources = vec![
            noise(1, 7),
            noise(131_072 - 512, 2_654_435_761),
            noise(300_001, 40_503),
            Vec::new(),
            noise(131_073, 1),
        ];
        let manifest = large.manifest.encode().unwrap();
        let mut entries = vec![
            ("manifest.cbor".to_string(), &manifest[..]),
            ("module.wasm".to_string(), &large.module[..]),
        ];
        for (i, r) in large.resources.iter().enumerate() {
            entries.push((format!("res/{}", i + 1), &r[..]));
        }
        assert_eq!(
            large.pack().unwrap(),
            zstd::stream::encode_all(&tar_write(&entries)[..], ZSTD_LEVEL).unwrap()
        );

        // Entries out of order or extra are refused.
        let shuffled = tar_write(&[
            ("module.wasm".to_string(), &p.module[..]),
            ("manifest.cbor".to_string(), entries[0].1),
        ]);
        let z = zstd::stream::encode_all(&shuffled[..], 1).unwrap();
        assert!(matches!(
            Package::unpack(&z),
            Err(PackageError::MissingEntry("manifest.cbor"))
        ));
        let extra = tar_write(&[
            ("manifest.cbor".to_string(), entries[0].1),
            ("module.wasm".to_string(), &p.module[..]),
            ("res/1".to_string(), &p.resources[0][..]),
            ("README".to_string(), b"no"),
        ]);
        let z = zstd::stream::encode_all(&extra[..], 1).unwrap();
        assert!(matches!(
            Package::unpack(&z),
            Err(PackageError::UnexpectedEntry(n)) if n == "README"
        ));
        assert!(matches!(
            Package::unpack(b"not zstd at all"),
            Err(PackageError::Zstd(_))
        ));

        // A receiver that takes less than the format does, to the byte: what
        // is decompressed counts, not what came. Zeros after the archive
        // count too, and a stream cut short is not a package.
        let size = tar.len() as u64;
        assert_eq!(Package::unpack_within(&bytes, size).unwrap(), p);
        assert!(matches!(
            Package::unpack_within(&bytes, size - 1),
            Err(PackageError::TooLarge(n)) if n == size - 1
        ));
        let mut long = tar.clone();
        long.resize(tar.len() + 4_000_000, 0);
        let z = zstd::stream::encode_all(&long[..], 1).unwrap();
        assert!(z.len() < bytes.len() + 4_000);
        assert_eq!(Package::unpack(&z).unwrap(), p);
        assert!(matches!(
            Package::unpack_within(&z, 1_000_000),
            Err(PackageError::TooLarge(1_000_000))
        ));
        for cut in [0, 100, 512, 700, tar.len() - 1024] {
            let z = zstd::stream::encode_all(&tar[..cut], 1).unwrap();
            assert!(
                matches!(Package::unpack(&z), Err(PackageError::Tar(_))),
                "{cut}"
            );
        }

        // The tar subset is readable by the system tar, when there is one.
        let dir = std::env::temp_dir().join(format!("vy-manifest-tar-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.tar");
        std::fs::write(&path, &tar).unwrap();
        if let Ok(out) = std::process::Command::new("tar")
            .arg("-tf")
            .arg(&path)
            .output()
        {
            if out.status.success() {
                let listed = String::from_utf8_lossy(&out.stdout);
                let listed: Vec<&str> = listed.lines().collect();
                assert_eq!(listed, names);
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-4.5.1: resource index 0 is the module.
    #[test]
    fn spec_4_5_1_resource_index_zero_is_module() {
        let (m, wasm, res) = with_image();
        let e0 = m.entry(0).unwrap();
        assert_eq!(*e0.hash, Hash::of(&wasm));
        assert_eq!(e0.mime, MIME_WASM);
        let e1 = m.entry(1).unwrap();
        assert_eq!(*e1.hash, Hash::of(&res[0].bytes));
        assert_eq!(e1.mime, "image/png");
        assert!(m.entry(2).is_none());
        // Packages name resources the same way: res/1 is index 1.
        assert_eq!(ENTRY_RESOURCE_PREFIX, "res/");
        // The shop draft: eight images, ids 1 to 8, in the draft's order.
        let (shop, dir) = conformance_draft("shop");
        assert!(shop.resources[0].path.ends_with("01-mugg.png"));
        assert!(shop.resources[7].path.ends_with("08-plad.png"));
        let res = shop.load_resources(&dir).unwrap();
        let m = shop.finish(&module(2), &res);
        assert_eq!(m.entry(0).unwrap().mime, MIME_WASM);
        assert_eq!(*m.entry(1).unwrap().hash, Hash::of(&res[0].bytes));
        assert_eq!(*m.entry(8).unwrap().hash, Hash::of(&res[7].bytes));
        assert!(m.entry(9).is_none());
    }

    /// SPEC-8.1.1: required fields are enforced, each one; `published` is
    /// an ISO 8601 date as text; a hash is 32 bytes in CBOR and
    /// `sha256:<64 hex>` in JSON; `sig` is {key_id, bytes} with the key id
    /// derived from the public key; `module.url` is optional.
    #[test]
    fn spec_8_1_1_required_fields() {
        let (m, wasm) = hello();
        let canonical = m.encode().unwrap();
        // The encodings of the sentence.
        assert_eq!(m.published, "2026-11-04");
        assert!(is_date(&m.published));
        let mut undated = m.clone();
        undated.published = "4 november 2026".into();
        assert!(undated
            .validate(&wasm, &Vec::<Vec<u8>>::new())
            .contains(&Problem::PublishedInvalid("4 november 2026".into())));
        let json = m.to_json();
        assert!(json.contains(&format!("\"hash\": \"sha256:{}\"", m.module.hash.hex())));
        assert!(json.contains("\"key_id\": \""));
        assert!(json.contains("\"bytes\": \"ed25519:"));
        let e = entries(&canonical);
        let module_cbor = &e.iter().find(|(k, _)| k == "module").unwrap().1;
        assert!(
            module_cbor.windows(2).any(|w| w == [0x58, 0x20]),
            "bstr(32) hash"
        );
        assert!(m.module.url.is_none(), "url is optional");
        let sig = m.sig.as_ref().unwrap();
        assert_eq!(sig.key_id, key_id(&test_key().public().to_bytes()));
        assert_eq!(sig.key_id.len(), KEY_ID_HEX_LEN);
        let mut with_url = m.clone();
        with_url.module.url = Some("/m.wasm".into());
        with_url.sign(&test_key());
        assert_eq!(
            Manifest::decode(&with_url.encode().unwrap()).unwrap(),
            with_url
        );
        for required in [
            "abi",
            "name",
            "summary",
            "lang",
            "module",
            "memory_max",
            "published",
            "sig",
        ] {
            let e: Vec<_> = entries(&canonical)
                .into_iter()
                .filter(|(k, _)| k != required)
                .collect();
            assert_eq!(
                Manifest::decode(&rebuild(&e)),
                Err(Error::MissingField(required)),
                "{required}"
            );
        }
        // Sub-fields too.
        let mut e = entries(&canonical);
        let i = e.iter().position(|(k, _)| k == "module").unwrap();
        e[i].1 = {
            let mut enc = Enc::new(Vec::new());
            enc.map(1).unwrap().str("size").unwrap().u64(1).unwrap();
            enc.into_writer()
        };
        assert_eq!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::MissingField("hash"))
        );
        // Unsigned manifests have no canonical encoding.
        let unsigned = Manifest {
            sig: None,
            ..m.clone()
        };
        assert_eq!(unsigned.encode(), Err(Error::Unsigned));
        // Limits of the sentence.
        let mut long = m.clone();
        long.name = "å".repeat(81);
        long.summary = "s".repeat(2049);
        long.lang = "not a tag!".into();
        let problems = long.validate(&wasm, &Vec::<Vec<u8>>::new());
        assert!(problems.contains(&Problem::NameTooLong { chars: 81 }));
        assert!(problems.contains(&Problem::SummaryTooLong { bytes: 2049 }));
        assert!(problems.contains(&Problem::LangInvalid("not a tag!".into())));
        long.name = "å".repeat(80);
        long.summary = "s".repeat(2048);
        long.lang = "sv-SE".into();
        assert!(long.validate(&wasm, &Vec::<Vec<u8>>::new()).is_empty());
        long.name = String::new();
        assert!(long
            .validate(&wasm, &Vec::<Vec<u8>>::new())
            .contains(&Problem::NameEmpty));
        // The JSON form of a draft: each required field, except those
        // tooling fills (module, sig), is required there too.
        let full = minimal_json("");
        for field in [
            "\"abi\": \"1.0\", ",
            "\"name\": \"x\", ",
            "\"summary\": \"s\", ",
            "\"lang\": \"sv\", ",
            "\"memory_max\": 32, ",
            ", \"published\": \"2026-11-05\"",
        ] {
            assert!(full.contains(field), "{field}");
            assert!(
                matches!(
                    Draft::from_json(&full.replace(field, "")),
                    Err(Error::Json(_))
                ),
                "{field}"
            );
        }
        assert!(Draft::from_json(&full).is_ok());
    }

    /// SPEC-8.1.2: optional fields are accepted and unknown fields rejected,
    /// in both forms; resources are {hash, size, mime, url?, w?, h?}, `icon`
    /// and `skeleton` are resource indices, `next_key_id` is a key id, and
    /// an empty list or map is omitted from the canonical encoding.
    #[test]
    fn spec_8_1_2_optional_fields() {
        let (mut m, wasm, res) = with_image();
        // The resource shape of the sentence, and nothing of the old
        // {path, type} form.
        let r = &m.resources[0];
        assert_eq!(r.mime, "image/png");
        assert!(r.url.is_none() && r.w == Some(320) && r.h == Some(200));
        let json = m.to_json();
        assert!(json.contains("\"mime\": \"image/png\""));
        assert!(!json.contains("\"path\"") && !json.contains("\"type\""));
        // Empty optional containers are not encoded at all.
        let (bare, _) = hello();
        let keys: Vec<String> = entries(&bare.encode().unwrap())
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        for absent in ["resources", "capabilities", "links", "chunks", "embeds"] {
            assert!(!keys.contains(&absent.to_string()), "{absent}");
        }
        m.links = vec!["vy://a.example/b".into(), "https://c.example/".into()];
        m.fallback = Some("# Hej\n\nText.".into());
        m.min_size = Some(MinSize { w: 320, h: 200 });
        m.icon = Some(1);
        m.source_url = Some("https://example.com/src".into());
        m.skeleton = Some(1);
        m.chunks = vec![Blob {
            hash: Hash::of(b"chunk"),
            size: 5,
            url: Some("/_vy/chunk".into()),
        }];
        m.embeds = vec!["vy://e.example/".into()];
        m.next_key_id = Some("0123456789abcdef".into());
        m.capabilities = CapabilityRequests {
            net: Some(NetRequest {
                origins: vec!["https://api.example".into()],
            }),
            storage: Some(StorageRequest { quota_kb: 512 }),
            clipboard: Some(Empty {}),
            hires_time: Some(Empty {}),
            ime: Some(Empty {}),
            persist_frame: Some(Empty {}),
            identity: None,
            messaging: None,
        };
        m.sign(&test_key());
        let bytes: Vec<Vec<u8>> = res.iter().map(|r| r.bytes.clone()).collect();
        assert!(m.validate(&wasm, &bytes).is_empty());
        let encoded = m.encode().unwrap();
        assert_eq!(Manifest::decode(&encoded).unwrap(), m);
        assert_eq!(Manifest::from_json(&m.to_json()).unwrap(), m);
        assert!(m.verify(&test_key().public()).is_some());

        // Unknown field in CBOR.
        let mut e = entries(&encoded);
        e.push(("zzz".into(), vec![0x01]));
        e.sort_by_key(|a| encode_key(&a.0));
        assert_eq!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::UnknownField("zzz".into()))
        );
        // Unknown field in JSON.
        let json = m.to_json().replacen("\"abi\"", "\"zzz\": 1,\n  \"abi\"", 1);
        assert!(matches!(Manifest::from_json(&json), Err(Error::Json(_))));
        // Unknown capability.
        let mut e = entries(&encoded);
        let i = e.iter().position(|(k, _)| k == "capabilities").unwrap();
        e[i].1 = {
            let mut enc = Enc::new(Vec::new());
            enc.map(1).unwrap().str("file").unwrap().map(0).unwrap();
            enc.into_writer()
        };
        assert_eq!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::UnknownField("capabilities.file".into()))
        );
        // Optional references are checked.
        let mut bad = m.clone();
        bad.icon = Some(2);
        bad.skeleton = Some(0);
        bad.links.push("ftp://x".into());
        bad.embeds.push("https://x".into());
        bad.source_url = Some("http://x".into());
        bad.min_size = Some(MinSize { w: 0, h: 1 });
        let problems = bad.validate(&wasm, &bytes);
        assert!(problems.contains(&Problem::ResourceIndexOutOfRange {
            field: "icon",
            index: 2
        }));
        assert!(problems.contains(&Problem::ResourceIndexOutOfRange {
            field: "skeleton",
            index: 0
        }));
        assert!(problems.contains(&Problem::LinkInvalid("ftp://x".into())));
        assert!(problems.contains(&Problem::EmbedInvalid("https://x".into())));
        assert!(problems.contains(&Problem::SourceUrlInvalid("http://x".into())));
        assert!(problems.contains(&Problem::MinSizeZero));

        // `later`: from ABI 1.10, a resource there is, and `icon` and
        // `skeleton` before it; in the draft and in both forms.
        let mut big = m.clone();
        big.resources.push(big.resources[0].clone());
        let two = [bytes[0].clone(), bytes[0].clone()];
        let says = |m: &Manifest| m.validate(&wasm, &two);
        big.later = Some(2);
        big.abi.minor = 9;
        assert_eq!(says(&big), [Problem::LaterTooNew { declared: 9 }]);
        big.abi.minor = 10;
        assert_eq!(says(&big), []);
        big.sign(&test_key());
        assert_eq!(Manifest::decode(&big.encode().unwrap()).unwrap(), big);
        assert_eq!(Manifest::from_json(&big.to_json()).unwrap(), big);
        for (later, field) in [(0, "later"), (3, "later")] {
            big.later = Some(later);
            assert!(says(&big).contains(&Problem::ResourceIndexOutOfRange {
                field,
                index: later
            }));
        }
        big.later = Some(1);
        for field in ["icon", "skeleton"] {
            assert!(says(&big).contains(&Problem::ComesLater { field }));
        }
        // SPEC-M.4.4: one on its way is held to the manifest when it comes.
        big.later = Some(2);
        assert_eq!(big.validate_held(&wasm, &[Some(&two[0]), None]), []);
        assert_eq!(big.resource_problems(2, &two[1]), []);
        assert_eq!(big.resource_problems(2, b"else").len(), 3);
        assert_eq!(big.resource_problems(3, &two[1]).len(), 1);

        // `touch`: from ABI 1.9, buttons there are, and little text on
        // them; in both forms, and `false` and an empty list are no form.
        let mut game = m.clone();
        let touch = |json: &str| serde_json::from_str::<Touch>(json).unwrap();
        game.touch = Some(touch(
            r#"{"buttons": {"X": "Slå", "A": "Hoppa", "START": ""}, "no_look": true}"#,
        ));
        game.abi.minor = 8;
        assert_eq!(
            game.validate(&wasm, &bytes),
            [Problem::TouchTooNew { declared: 8 }]
        );
        game.abi.minor = 9;
        assert_eq!(game.validate(&wasm, &bytes), []);
        game.sign(&test_key());
        let encoded = game.encode().unwrap();
        assert_eq!(Manifest::decode(&encoded).unwrap(), game);
        assert_eq!(Manifest::from_json(&game.to_json()).unwrap(), game);
        let at = encoded
            .windows(8)
            .position(|w| w == b"\x67no_look")
            .unwrap()
            + 8;
        assert_eq!(encoded[at], 0xf5);
        let mut no = encoded.clone();
        no[at] = 0xf4;
        assert!(Manifest::decode(&no).is_err());
        game.touch = Some(Touch::default());
        assert_eq!(Manifest::decode(&game.encode().unwrap()).unwrap(), game);
        for (json, wrong) in [
            (r#"{"buttons": {"C": "Hopp"}}"#, "\"C\""),
            (
                r#"{"buttons": {"A": "Hoppa högt nu"}}"#,
                "at most 10 characters",
            ),
            (r#"{"buttons": {"A": "Hop\npa"}}"#, "none that controls"),
            // Turned, unseen, and stacked on the letter before.
            (r#"{"buttons": {"A": "\u202eappoH"}}"#, "none that controls"),
            (r#"{"buttons": {"A": "Hop\u200bpa"}}"#, "none that controls"),
            (
                r#"{"buttons": {"A": "A\u0336\u0336"}}"#,
                "none that controls",
            ),
        ] {
            game.touch = Some(touch(json));
            let said = game.validate(&wasm, &bytes);
            assert_eq!(said.len(), 1, "{json}: {said:?}");
            assert!(said[0].to_string().contains(wrong), "{}", said[0]);
        }
        assert!(serde_json::from_str::<Touch>(r#"{"stick": false}"#).is_err());

        // The JSON form of a draft: every optional field, unknown fields
        // refused at any level, `min_size` is {w, h}.
        let d = Draft::from_json(&minimal_json(
            r##", "resources": [{"path": "a.png", "mime": "image/png", "w": 320, "h": 200}, {"path": "b.bin"}], "links": ["vy://x/"], "fallback": "# x", "min_size": {"w": 320, "h": 240}, "icon": 1, "source_url": "https://x/", "skeleton": 1, "later": 2, "touch": {"buttons": {"A": "Hoppa"}, "no_stick": true, "taps": true}, "embeds": ["vy://y/"], "next_key_id": "0123456789abcdef""##,
        ))
        .unwrap();
        assert_eq!((d.resources[0].w, d.resources[0].h), (Some(320), Some(200)));
        assert_eq!(d.resources[1].mime, None);
        assert_eq!(d.links, vec!["vy://x/".to_string()]);
        assert_eq!(d.min_size, Some(MinSize { w: 320, h: 240 }));
        assert_eq!((d.icon, d.skeleton), (Some(1), Some(1)));
        assert_eq!(d.later, Some(2));
        let t = d.touch.unwrap();
        assert_eq!(
            (t.buttons["A"].as_str(), t.no_stick, t.no_look, t.taps),
            ("Hoppa", true, false, true)
        );
        for bad in [
            r#", "colour": "blue""#,
            r#", "resources": [{"path": "a.png", "alt": "x"}]"#,
            r#", "resources": [{"mime": "image/png"}]"#,
            r#", "min_size": [320]"#,
            r#", "min_size": {"w": 320}"#,
            r#", "icon": "icon.png""#,
            r#", "module": {"hash": "sha256:0", "size": 1}"#,
            r#", "sig": {"key_id": "dev", "bytes": "ed25519:0"}"#,
        ] {
            assert!(
                matches!(Draft::from_json(&minimal_json(bad)), Err(Error::Json(_))),
                "{bad}"
            );
        }
        // An image must carry w and h, both above 0 and at most 8192 px
        // (SPEC-6.5.1); a raw resource must not.
        let (base, wasm, res) = with_image();
        let bytes: Vec<Vec<u8>> = res.iter().map(|r| r.bytes.clone()).collect();
        let check = |edit: &dyn Fn(&mut Resource)| {
            let mut m = base.clone();
            edit(&mut m.resources[0]);
            m.validate(&wasm, &bytes)
        };
        assert!(check(&|r| r.h = None).contains(&Problem::ImageSizeMissing { index: 1 }));
        assert!(check(&|r| r.w = Some(0))
            .iter()
            .any(|p| matches!(p, Problem::ImageTooLarge { index: 1, .. })));
        assert!(check(&|r| r.h = Some(8193))
            .iter()
            .any(|p| matches!(p, Problem::ImageTooLarge { index: 1, .. })));
        assert!(check(&|r| r.mime = "application/octet-stream".into())
            .contains(&Problem::SizeOnNonImage { index: 1 }));
        assert!(check(&|r| {
            r.mime = "application/octet-stream".into();
            r.w = None;
            r.h = None;
        })
        .is_empty());
        // The draft's declaration is kept, not silently replaced by the
        // header, so a wrong one is reported.
        let mut declared = res.clone();
        declared[0].size_hint = Some((300, 200));
        let m = draft().finish(&wasm, &declared);
        assert_eq!((m.resources[0].w, m.resources[0].h), (Some(300), Some(200)));
        assert!(m
            .validate(&wasm, &bytes)
            .contains(&Problem::ImageSizeMismatch {
                index: 1,
                declared: (300, 200),
                actual: (320, 200)
            }));
    }

    /// SPEC-8.1.2, SPEC-6.5.1: the sizes the gallery and shop drafts declare
    /// for their images are the sizes in the PNG headers; a wrong
    /// declaration, a missing file or a non-PNG is refused.
    #[test]
    fn spec_8_1_2_image_sizes_match_the_files() {
        let wasm = module(2);
        for name in ["gallery", "shop"] {
            let (draft, dir) = conformance_draft(name);
            assert_eq!(draft.resources.len(), 8);
            assert!(draft
                .resources
                .iter()
                .all(|r| r.mime.as_deref() == Some("image/png") && r.w.is_some() && r.h.is_some()));
            let res = draft.load_resources(&dir).unwrap();
            let m = draft.finish(&wasm, &res);
            let bytes: Vec<&[u8]> = res.iter().map(|r| r.bytes.as_slice()).collect();
            let problems = m.validate(&wasm, &bytes);
            assert!(problems.is_empty(), "{name}: {problems:?}");
            assert!(m.resources.iter().all(|r| r.is_image()));
        }
        let (gallery, dir) = conformance_draft("gallery");
        let res = gallery.load_resources(&dir).unwrap();
        let bytes: Vec<&[u8]> = res.iter().map(|r| r.bytes.as_slice()).collect();
        let m = gallery.finish(&wasm, &res);
        assert_eq!((m.resources[0].w, m.resources[0].h), (Some(320), Some(200)));
        assert_eq!((m.resources[2].w, m.resources[2].h), (Some(200), Some(300)));
        let mut wrong = m.clone();
        wrong.resources[2].w = Some(300);
        wrong.resources[2].h = Some(200);
        let problems = wrong.validate(&wasm, &bytes);
        let mismatch = problems
            .iter()
            .find(|p| matches!(p, Problem::ImageSizeMismatch { index: 3, .. }))
            .unwrap();
        assert!(
            mismatch
                .to_string()
                .contains("declared 300x200, header says 200x300"),
            "{mismatch}"
        );
        let mut missing = gallery.clone();
        missing.resources[0].path = "nowhere.png".into();
        assert!(matches!(missing.load_resources(&dir), Err(Error::Io(_))));
        let mut not_png = bytes.clone();
        not_png[1] = b"not a png";
        let problems = m.validate(&wasm, &not_png);
        assert!(problems.contains(&Problem::ImageHeaderInvalid { index: 2 }));
        assert!(problems
            .iter()
            .any(|p| matches!(p, Problem::ResourceHashMismatch { index: 2, .. })));
        assert_eq!(png_dimensions(bytes[1]), Some((240, 240)));
        assert_eq!(png_dimensions(b"short"), None);
    }

    /// SPEC-8.2.2: a capability absent from the manifest can never be granted.
    #[test]
    fn spec_8_2_2_no_late_grants() {
        let (mut m, _) = hello();
        m.capabilities.ime = Some(Empty {});
        assert!(m.capabilities.requests("ime"));
        assert!(!m.capabilities.requests("clipboard"));
        // Saying yes to everything grants only what was requested.
        assert_eq!(m.capabilities.grants(|_| true), ["ime"]);
        let none = CapabilityRequests::default();
        assert!(none.grants(|_| true).is_empty());
        assert!(none.iter().next().is_none());
    }

    /// Spec question 63, review 0009 finding 3: a `net` request with an
    /// empty origin list names nothing to reach, so the default policy
    /// does not grant it, whatever the caller's own-origin test says (an
    /// `all` over no origins is true).
    #[test]
    fn spec_8_2_3_empty_net_list_is_not_granted() {
        use crate::policy::default_grant;
        let empty = NetRequest { origins: vec![] };
        assert_eq!(default_grant(&Requested::Net(&empty), true), Grant::Denied);
        assert_eq!(default_grant(&Requested::Net(&empty), false), Grant::Denied);
        let (mut m, _) = hello();
        m.capabilities = CapabilityRequests {
            net: Some(empty),
            ime: Some(Empty {}),
            ..CapabilityRequests::default()
        };
        m.sign(&test_key());
        let trust = m.verify(&test_key().public()).expect("signed by the key");
        let own = |n: &NetRequest| n.origins.iter().all(|o| o == "https://self.example");
        assert_eq!(
            m.capabilities.default_grants(Some(&trust), own),
            [("net", Grant::Denied), ("ime", Grant::Auto)]
        );
        assert_eq!(
            m.capabilities.default_grants(None, own),
            [("net", Grant::Denied), ("ime", Grant::Denied)]
        );
    }

    /// SPEC-8.2.3, SPEC-7.4.3: default grant policy per capability; the
    /// grants of a manifest's requests exist only with the `Trust` that its
    /// verification produced, and every request is `Denied` without one.
    #[test]
    fn spec_8_2_3_default_policy() {
        let net = NetRequest {
            origins: vec!["https://self.example".into()],
        };
        use crate::policy::default_grant;
        assert_eq!(default_grant(&Requested::Net(&net), true), Grant::Auto);
        assert_eq!(default_grant(&Requested::Net(&net), false), Grant::Ask);
        let small = StorageRequest { quota_kb: 1024 };
        let big = StorageRequest { quota_kb: 1025 };
        assert_eq!(
            default_grant(&Requested::Storage(&small), false),
            Grant::Auto
        );
        assert_eq!(default_grant(&Requested::Storage(&big), false), Grant::Ask);
        assert_eq!(default_grant(&Requested::Ime, false), Grant::Auto);
        assert_eq!(default_grant(&Requested::Clipboard, true), Grant::Ask);
        assert_eq!(default_grant(&Requested::PersistFrame, true), Grant::Ask);
        assert_eq!(default_grant(&Requested::HiresTime, true), Grant::Denied);
        // Names and ids line up with vy-abi.
        let all = CapabilityRequests {
            net: Some(net.clone()),
            storage: Some(small.clone()),
            clipboard: Some(Empty {}),
            hires_time: Some(Empty {}),
            ime: Some(Empty {}),
            persist_frame: Some(Empty {}),
            identity: None,
            messaging: None,
        };
        let ids: Vec<i32> = all.iter().map(|r| r.id()).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5, 6]);
        let names: Vec<&str> = all.iter().map(|r| r.name()).collect();
        assert_eq!(names, vy_abi::cap::NAMES);

        // The token comes from verification and nowhere else.
        let (mut m, _) = hello();
        m.capabilities = all.clone();
        m.sign(&test_key());
        let trust = m.verify(&test_key().public()).expect("signed by the key");
        assert!(m
            .verify(&SigningKey::from_seed(&[7u8; 32]).public())
            .is_none());
        let own = |n: &NetRequest| n.origins.iter().all(|o| o == "https://self.example");
        assert_eq!(
            all.default_grants(Some(&trust), own),
            [
                ("net", Grant::Auto),
                ("storage", Grant::Auto),
                ("clipboard", Grant::Ask),
                ("hires_time", Grant::Denied),
                ("ime", Grant::Auto),
                ("persist_frame", Grant::Ask),
            ]
        );
        assert_eq!(
            all.default_grants(Some(&trust), |_| false),
            [
                ("net", Grant::Ask),
                ("storage", Grant::Auto),
                ("clipboard", Grant::Ask),
                ("hires_time", Grant::Denied),
                ("ime", Grant::Auto),
                ("persist_frame", Grant::Ask),
            ]
        );
        assert!(
            all.default_grants(None, own)
                .iter()
                .all(|(_, g)| *g == Grant::Denied),
            "no trust, no grant"
        );
        assert!(CapabilityRequests::default()
            .default_grants(Some(&trust), own)
            .is_empty());
    }

    /// SPEC-8.3.1: fallback is shown when the module is rejected or the
    /// window is under `min_size`, in either direction; a page without a
    /// `fallback` has nothing to show; the shell asks this one function.
    #[test]
    fn spec_8_3_1_fallback_conditions() {
        let (mut m, _) = hello();
        assert!(m
            .fallback
            .as_deref()
            .is_some_and(|f| f.starts_with("# Hej")));
        assert!(m.min_size.is_none());
        assert!(!m.needs_fallback(false, 1, 1), "no min_size: any size");
        assert!(m.needs_fallback(true, 800, 600), "rejected module");
        m.min_size = Some(MinSize { w: 320, h: 240 });
        assert!(!m.needs_fallback(false, 320, 240), "exactly min_size");
        assert!(!m.needs_fallback(false, 1280, 800));
        assert!(m.needs_fallback(false, 319, 240), "too narrow");
        assert!(m.needs_fallback(false, 320, 239), "too low");
        assert!(m.needs_fallback(false, 0, 0));
        assert!(m.needs_fallback(true, 1280, 800));
        m.fallback = None;
        assert!(
            !m.needs_fallback(true, 100, 100),
            "nothing to show without a fallback"
        );
        assert!(!m.needs_fallback(false, 100, 100));
    }

    /// The names a module imports from `vy`, in order, and nothing from
    /// another module (what `vy-serve` reads of a page for the web view).
    #[test]
    fn module_imports_lists_the_vy_names() {
        let wasm = wat::parse_str(
            r#"(module
                (import "vy" "dl_begin" (func))
                (import "env" "other" (func))
                (import "vy" "dl_scene" (func (param i32)))
                (memory (export "memory") 1))"#,
        )
        .unwrap();
        assert_eq!(module_imports(&wasm).unwrap(), ["dl_begin", "dl_scene"]);
        assert_eq!(module_imports(&module(2)).unwrap(), Vec::<String>::new());
        assert!(module_imports(b"\0asm\x02").is_err());
    }

    /// SPEC-8.1.3, decision 29: `memory_max` is 1..=4096 pages and at
    /// least the module's initial memory plus one.
    #[test]
    fn spec_8_1_3_memory_max_bounds() {
        let (mut m, wasm) = hello();
        let no_res = Vec::<Vec<u8>>::new();
        assert_eq!(module_initial_pages(&wasm).unwrap(), 2);
        m.memory_max = 2;
        assert!(m
            .validate(&wasm, &no_res)
            .contains(&Problem::MemoryMaxBelowInitial {
                pages: 2,
                initial: 2
            }));
        m.memory_max = 3;
        assert!(m.validate(&wasm, &no_res).is_empty());
        m.memory_max = 4097;
        assert!(m
            .validate(&wasm, &no_res)
            .contains(&Problem::MemoryMaxOutOfRange { pages: 4097 }));
        m.memory_max = 0;
        assert!(m
            .validate(&wasm, &no_res)
            .contains(&Problem::MemoryMaxOutOfRange { pages: 0 }));
        assert!(module_initial_pages(b"\0asm").is_err());
        // The top of the range: 4096 pages holds a module starting at 4095.
        let big = module(4095);
        assert_eq!(module_initial_pages(&big).unwrap(), 4095);
        let mut m = draft().finish(&big, &[]);
        m.memory_max = 4096;
        assert!(m.validate(&big, &no_res).is_empty());
        m.memory_max = 4095;
        assert!(m
            .validate(&big, &no_res)
            .contains(&Problem::MemoryMaxBelowInitial {
                pages: 4095,
                initial: 4095
            }));
    }

    /// SPEC-7.4.1: the signature covers the canonical encoding without
    /// `sig`; any change breaks it; another key does not verify.
    #[test]
    fn spec_7_4_1_sign_and_verify() {
        let key = test_key();
        assert_eq!(key.public().to_string(), TEST_PUBLIC_HEX);
        assert_eq!(key.public().key_id().len(), KEY_ID_HEX_LEN);
        assert_eq!(key.public().key_id(), key_id(&key.public().to_bytes()));
        assert_eq!(TEST_PUBLIC_HEX.parse::<PublicKey>().unwrap(), key.public());
        let (m, _) = hello();
        assert!(m.verify(&key.public()).is_some());
        assert_eq!(m.sig.as_ref().unwrap().key_id, key.public().key_id());
        let mut tampered = m.clone();
        tampered.memory_max += 1;
        assert!(tampered.verify(&key.public()).is_none());
        let other = SigningKey::from_seed(&[7u8; 32]);
        assert!(m.verify(&other.public()).is_none());
        let unsigned = Manifest { sig: None, ..m };
        assert!(unsigned.verify(&key.public()).is_none());
        // The vy-key text form round-trips and rejects junk lines.
        let other_key = SigningKey::from_seed(&[7u8; 32]);
        let text = key_file(&[key.public(), other_key.public()]);
        assert_eq!(
            parse_key_file(&text).unwrap(),
            vec![key.public(), other_key.public()]
        );
        assert!(parse_key_file("# only a comment\n").unwrap().is_empty());
        assert!(parse_key_file("not hex\n").is_err());
    }

    /// SPEC-7.4.2, SPEC-7.4.5: the DNS TXT record at `_vy.<host>` has one
    /// form, `v=vy1; k=<64 lower-case hex digits>`, which round-trips; a
    /// record of any other form at that name is not a key (not an error:
    /// the name may carry other TXT records), and the zone line is what
    /// the operator publishes.
    #[test]
    fn spec_7_4_5_dns_txt_record_form() {
        let key = test_key().public();
        assert_eq!(dns_txt_name("exempel.se"), "_vy.exempel.se");
        assert_eq!(DNS_TXT_LABEL, "_vy");
        let record = dns_txt_record(&key);
        assert_eq!(record, format!("v=vy1; k={TEST_PUBLIC_HEX}"));
        assert_eq!(parse_dns_txt(&record), Some(key));
        assert_eq!(parse_dns_txt(&format!("  {record}\n")), Some(key));
        assert_eq!(
            dns_txt_zone_line("exempel.se", &key),
            format!("_vy.exempel.se. IN TXT \"v=vy1; k={TEST_PUBLIC_HEX}\"")
        );
        for other in [
            "",
            "v=spf1 -all",
            "v=vy1",
            "v=vy1; k=",
            &format!("v=vy2; k={TEST_PUBLIC_HEX}"),
            &format!("v=vy1;k={TEST_PUBLIC_HEX}"),
            &format!("v=vy1; k={}", TEST_PUBLIC_HEX.to_ascii_uppercase()),
            &format!("v=vy1; k={}", &TEST_PUBLIC_HEX[..62]),
            &format!("v=vy1; k={TEST_PUBLIC_HEX}00"),
            &format!("v=vy1; k={TEST_PUBLIC_HEX} extra"),
            // 32 bytes that are not a curve point (y = 2 has no x).
            &format!("v=vy1; k=02{}", "00".repeat(31)),
        ] {
            assert_eq!(parse_dns_txt(other), None, "{other:?}");
        }
    }

    /// SPEC-7.4.4, SPEC-7.4.2, SPEC-8.1.1: `next_key_id` names a key and
    /// nothing else: exactly the 16 hex digits of a key id, which is the
    /// first 16 hex digits of SHA-256 over the public key. The client copies
    /// the value into its key store, so text with a newline or a space in
    /// it would otherwise become a pin for another origin (review 0003).
    #[test]
    fn spec_7_4_4_next_key_id_is_a_key_id() {
        let (m, wasm) = hello();
        let good = test_key().public().key_id();
        assert!(is_key_id(&good));
        let digest = sha2::Sha256::digest(test_key().public().to_bytes());
        assert_eq!(
            good,
            hex(&digest[..8]),
            "the first 16 hex digits of SHA-256"
        );
        // The field survives the canonical encoding and the JSON form.
        let mut announcing = Manifest {
            next_key_id: Some(good.clone()),
            ..m.clone()
        };
        announcing.sign(&test_key());
        let decoded = Manifest::decode(&announcing.encode().unwrap()).unwrap();
        assert_eq!(decoded.next_key_id.as_deref(), Some(good.as_str()));
        assert_eq!(
            Manifest::from_json(&announcing.to_json()).unwrap(),
            announcing
        );
        let with = |id: &str| Manifest {
            next_key_id: Some(id.to_string()),
            ..m.clone()
        };
        assert!(with(&good).validate(&wasm, &[] as &[&[u8]]).is_empty());
        for bad in [
            "",
            "x",
            "0123456789abcdeF",
            "0123456789abcde",
            "0123456789abcdef0",
            "x\npin vy://bank.example 3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c",
            "0123456789abcdef pin vy://bank.example 00",
            " 123456789abcdef",
        ] {
            assert!(!is_key_id(bad), "{bad:?}");
            let problems = with(bad).validate(&wasm, &[] as &[&[u8]]);
            assert!(
                problems
                    .iter()
                    .any(|p| matches!(p, Problem::NextKeyIdInvalid(k) if k == bad)),
                "{bad:?}: {problems:?}"
            );
        }
    }

    /// Decision 7: image resources carry `w`/`h`, checked against the PNG
    /// header; SPEC-6.5.1 bounds them; SPEC-4.1.5 bounds the media types.
    #[test]
    fn image_resources_carry_dimensions() {
        let (mut m, wasm, res) = with_image();
        let bytes: Vec<Vec<u8>> = res.iter().map(|r| r.bytes.clone()).collect();
        assert_eq!((m.resources[0].w, m.resources[0].h), (Some(320), Some(200)));
        m.resources[0].w = None;
        assert!(m
            .validate(&wasm, &bytes)
            .contains(&Problem::ImageSizeMissing { index: 1 }));
        m.resources[0].w = Some(321);
        assert!(m
            .validate(&wasm, &bytes)
            .contains(&Problem::ImageSizeMismatch {
                index: 1,
                declared: (321, 200),
                actual: (320, 200)
            }));
        m.resources[0].w = Some(8193);
        assert!(m
            .validate(&wasm, &bytes)
            .iter()
            .any(|p| matches!(p, Problem::ImageTooLarge { index: 1, .. })));
        m.resources[0].w = Some(320);
        m.resources[0].mime = "image/gif".into();
        assert!(m
            .validate(&wasm, &bytes)
            .contains(&Problem::ResourceMimeUnknown {
                index: 1,
                mime: "image/gif".into()
            }));
        m.resources[0].mime = "image/png".into();
        let mut broken = bytes.clone();
        broken[0][12] = b'X';
        let problems = m.validate(&wasm, &broken);
        assert!(problems.contains(&Problem::ImageHeaderInvalid { index: 1 }));
        assert!(problems
            .iter()
            .any(|p| matches!(p, Problem::ResourceHashMismatch { index: 1, .. })));
        assert_eq!(png_dimensions(&png(1, 2)), Some((1, 2)));
        assert_eq!(png_dimensions(b"PNG"), None);
        assert_eq!(mime_for_path("a/b.PNG"), "image/png");
        assert_eq!(mime_for_path("font.woff2"), "font/woff2");
        assert_eq!(mime_for_path("data.bin"), "application/octet-stream");
    }

    /// SPEC-4.1.5, SPEC-8.1.2: a WebP says its size in its header as a PNG
    /// does, whichever of its three kinds it is; `finish` reads it, and a
    /// manifest that says another is refused.
    #[test]
    fn spec_8_1_2_webp_size_is_its_header() {
        let riff = |chunk: &[u8]| [b"RIFF\x20\0\0\0WEBP", chunk].concat();
        // 37 x 23: a lossy key frame, a lossless image, an extended file.
        let lossy = riff(b"VP8 \x10\0\0\0\x30\x01\x00\x9d\x01\x2a\x25\0\x17\0\0\0\0\0\0\0");
        let lossless = riff(b"VP8L\x10\0\0\0\x2f\x24\x80\x05\0\0\0\0\0\0\0\0\0\0\0\0\0");
        let extended = riff(b"VP8X\x0a\0\0\0\x10\0\0\0\x24\0\0\x16\0\0\0\0\0\0\0\0");
        for file in [&lossy, &lossless, &extended] {
            assert_eq!(webp_dimensions(file), Some((37, 23)));
            assert_eq!(image_dimensions("image/webp", file), Some(Some((37, 23))));
            assert_eq!(image_dimensions("image/png", file), Some(None));
            for cut in 0..30 {
                assert_eq!(webp_dimensions(&file[..cut]), None);
            }
        }
        // Not a key frame, without the start code, and of no width.
        for (at, byte) in [(20, 0x31), (23, 0), (26, 0)] {
            let mut bad = lossy.clone();
            bad[at] = byte;
            assert_eq!(webp_dimensions(&bad), None, "{at}");
        }
        assert_eq!(image_dimensions("image/avif", &lossy), None);
        assert_eq!(mime_for_path("a/b.webp"), "image/webp");

        let (gallery, _) = conformance_draft("gallery");
        let wasm = wat::parse_str("(module (memory (export \"memory\") 1))").unwrap();
        let input = ResourceInput {
            mime: "image/webp".into(),
            bytes: lossless.clone(),
            size_hint: None,
        };
        let mut m = gallery.finish(&wasm, &[input]);
        assert_eq!((m.resources[0].w, m.resources[0].h), (Some(37), Some(23)));
        m.resources[0].w = Some(38);
        assert!(m
            .validate(&wasm, &[&lossless])
            .contains(&Problem::ImageSizeMismatch {
                index: 1,
                declared: (38, 23),
                actual: (37, 23)
            }));
    }

    /// The JSON form round-trips and reads the hello draft.
    #[test]
    fn json_form_roundtrip() {
        let (mut m, _) = hello();
        m.capabilities.ime = Some(Empty {});
        m.sign(&test_key());
        let json = m.to_json();
        assert!(json.contains("\"sha256:"));
        assert!(json.contains("\"ed25519:"));
        assert!(json.contains("\"capabilities\": {\n    \"ime\": {}"));
        assert_eq!(Manifest::from_json(&json).unwrap(), m);
        assert!(Draft::from_json("{\"abi\": \"1.0\"}").is_err());
        let d = draft();
        assert_eq!(d.name, "Hej från Vy");
        assert!(d.capabilities.is_empty());
    }

    /// Every draft under `conformance/manifests/` parses, one per reference
    /// module (appendix B), runs on the current ABI, names resources that
    /// exist, and, when the module is built, describes it: hashes, sizes,
    /// image headers and `memory_max` (SPEC-8.1.3) all agree.
    #[test]
    fn conformance_manifests_validate() {
        let dir = root().join("conformance/manifests");
        let mut names: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| {
                e.file_name()
                    .to_string_lossy()
                    .trim_end_matches(".json")
                    .to_string()
            })
            .collect();
        names.sort();
        // Every module under modules/ (Studio among them), by its Cargo.toml.
        let mut module_dirs: Vec<String> = std::fs::read_dir(root().join("modules"))
            .unwrap()
            .flatten()
            .filter(|e| e.path().join("Cargo.toml").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        module_dirs.sort();
        assert_eq!(names, module_dirs, "one draft per module, no other");
        for n in &names {
            let (draft, dir) = conformance_draft(n);
            assert!(
                root().join("modules").join(n).join("Cargo.toml").is_file(),
                "{n}"
            );
            assert!(draft.abi.runs_on(AbiVersion::CURRENT), "{n}");
            let res = draft
                .load_resources(&dir)
                .unwrap_or_else(|e| panic!("{n}: {e}"));
            let Some(wasm) = built_module(n) else {
                continue;
            };
            let mut m = draft.finish(&wasm, &res);
            m.sign(&test_key());
            let bytes: Vec<&[u8]> = res.iter().map(|r| r.bytes.as_slice()).collect();
            let problems = m.validate(&wasm, &bytes);
            assert!(problems.is_empty(), "{n}: {problems:?}");
            assert_eq!(Manifest::decode(&m.encode().unwrap()).unwrap(), m, "{n}");
        }
    }

    /// SPEC-4.3.3, SPEC-8.1.2: the promise of a fallback and a line about
    /// the versions holds for a manifest the client can read. A manifest
    /// for a newer minor that has a field or a capability this client
    /// does not know is invalid, before any version is compared: there is
    /// then no manifest to take the `fallback` from. (A client that reads
    /// `abi`, `name` and `fallback` out of such a manifest all the same is
    /// not built; `vy-shell` has the ignored test for it.)
    #[test]
    fn spec_4_3_3_a_newer_manifest_the_client_cannot_read_is_invalid() {
        let (mut m, _) = hello();
        m.abi = AbiVersion {
            major: 1,
            minor: vy_abi::ABI_MINOR + 1,
        };
        m.fallback = Some("Reservtexten.".into());
        let encoded = m.encode().unwrap();
        let read = Manifest::decode(&encoded).expect("known fields: it is read");
        assert!(!read.abi.runs_on(AbiVersion::CURRENT));
        assert_eq!(read.fallback.as_deref(), Some("Reservtexten."));
        // The same manifest with a capability a later version might add.
        let capability = {
            let mut enc = Enc::new(Vec::new());
            enc.map(1).unwrap().str("audio").unwrap().map(0).unwrap();
            enc.into_writer()
        };
        let mut e = entries(&encoded);
        match e.iter().position(|(k, _)| k == "capabilities") {
            Some(i) => e[i].1 = capability,
            None => e.push(("capabilities".into(), capability)),
        }
        e.sort_by_key(|a| encode_key(&a.0));
        assert_eq!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::UnknownField("capabilities.audio".into())),
            "a newer manifest with an unknown capability"
        );
        // And with a field of its own.
        let mut e = entries(&encoded);
        e.push(("sound".into(), vec![0x01]));
        e.sort_by_key(|a| encode_key(&a.0));
        assert_eq!(
            Manifest::decode(&rebuild(&e)),
            Err(Error::UnknownField("sound".into())),
            "a newer manifest with an unknown field"
        );
    }

    /// SPEC-4.3.3: a manifest whose minor version is newer than the
    /// client's does not run on it, and is a package all the same: it
    /// validates, so that the client that refuses its module (the runtime
    /// does, `spec_4_3_4_a_module_imports_only_what_its_abi_has`) still has
    /// its name and its `fallback` to show (SPEC-8.3.1), and a server
    /// older than the page still serves it. A newer major is not one
    /// (SPEC-4.3.1).
    #[test]
    fn spec_4_3_3_a_newer_minor_is_refused() {
        let (mut m, wasm) = hello();
        let none = Vec::<Vec<u8>>::new();
        let own = AbiVersion::CURRENT;
        assert_eq!((own.major, own.minor), (1, vy_abi::ABI_MINOR));
        for minor in 0..=own.minor {
            m.abi = AbiVersion { major: 1, minor };
            assert!(m.abi.runs_on(own), "1.{minor}");
            assert_eq!(m.validate(&wasm, &none), [], "1.{minor}");
        }
        // Up to the nine digits the text form has (`parse_canonical_u32`).
        for minor in [own.minor + 1, own.minor + 2, 99, 999_999_999] {
            m.abi = AbiVersion { major: 1, minor };
            assert!(!m.abi.runs_on(own), "1.{minor}");
            assert_eq!(m.validate(&wasm, &none), [], "1.{minor} is still a package");
            let again = Manifest::decode(&m.encode().unwrap()).unwrap();
            assert_eq!(again.abi, m.abi);
            assert_eq!(again.abi.to_string(), format!("1.{minor}"));
        }
        m.abi = AbiVersion {
            major: 2,
            minor: own.minor + 5,
        };
        assert_eq!(m.validate(&wasm, &none), [Problem::AbiMajor { found: 2 }]);
    }
    /// SPEC-8.2.5, SPEC-G.2.1: `identity` {} is a capability from ABI 1.4:
    /// a manifest that declares 1.4 may ask for it and one that declares
    /// less may not; it is encoded as the others are and takes no
    /// parameter; its id is 7; and it is never granted automatically, only
    /// after asking. SPEC-G.2.7: a page DNS does not confirm may be asked
    /// about it as about `net`, and a page without trust gets nothing.
    #[test]
    fn spec_8_2_5_identity_needs_abi_1_4_and_a_question() {
        let (mut m, wasm) = hello();
        let none = Vec::<Vec<u8>>::new();
        m.capabilities.identity = Some(Empty {});
        for (abi, minor) in [("1.0", 0), ("1.3", 3)] {
            m.abi = abi.parse().unwrap();
            let problem = Problem::CapabilityTooNew {
                name: "identity",
                since: 4,
                declared: minor,
            };
            assert_eq!(m.validate(&wasm, &none), std::slice::from_ref(&problem));
            assert_eq!(
                problem.to_string(),
                format!(
                    "capability identity is ABI 1.4 but the manifest declares {abi} (SPEC-8.2.5)"
                )
            );
        }
        m.abi = "1.4".parse().unwrap();
        assert!(m.validate(&wasm, &none).is_empty());
        // A capability of 1.0 is of every minor version.
        m.capabilities.identity = None;
        m.capabilities.ime = Some(Empty {});
        m.abi = "1.0".parse().unwrap();
        assert!(m.validate(&wasm, &none).is_empty());

        // Encoded and read back; no parameter is taken.
        m.abi = "1.4".parse().unwrap();
        m.capabilities.identity = Some(Empty {});
        m.sign(&test_key());
        let encoded = m.encode().unwrap();
        assert_eq!(Manifest::decode(&encoded).unwrap(), m);
        let d = Draft::from_json(&minimal_json(r#", "capabilities": {"identity": {}}"#)).unwrap();
        assert!(d.capabilities.requests("identity"));
        assert!(Draft::from_json(&minimal_json(
            r#", "capabilities": {"identity": {"level": 2}}"#
        ))
        .is_err());

        // Its id, and the policy's verdict.
        let asked: Vec<(&str, i32)> = m.capabilities.iter().map(|r| (r.name(), r.id())).collect();
        assert_eq!(asked, [("ime", 5), ("identity", 7)]);
        use crate::policy::default_grant;
        assert_eq!(default_grant(&Requested::Identity, true), Grant::Ask);
        assert_eq!(default_grant(&Requested::Identity, false), Grant::Ask);
        let trust = m.verify(&test_key().public()).expect("signed by the key");
        let own = |_: &NetRequest| true;
        assert_eq!(
            m.capabilities.default_grants(Some(&trust), own),
            [("ime", Grant::Auto), ("identity", Grant::Ask)]
        );
        assert_eq!(
            m.capabilities.default_grants(None, own),
            [("ime", Grant::Denied), ("identity", Grant::Denied)],
            "no trust, no question"
        );
        assert_eq!(
            m.capabilities.unconfirmed_grants(&trust, own),
            [("ime", Grant::Denied), ("identity", Grant::Ask)],
            "as `net` for a page DNS says nothing about (SPEC-G.2.7)"
        );
    }

    /// SPEC-8.2.7: `messaging` {sealed: true} is a page sealed from ABI
    /// 1.8: valid there, not before, never with `clipboard`; `sealed` is
    /// true or left out, in JSON as in CBOR, and a manifest with it encodes
    /// and decodes to itself.
    #[test]
    fn spec_8_2_7_sealed_needs_abi_1_8_and_no_clipboard() {
        let (mut m, wasm) = hello();
        let none = Vec::<Vec<u8>>::new();
        m.capabilities.messaging = Some(MessagingRequest { sealed: true });
        m.abi = "1.8".parse().unwrap();
        let problems = m.validate(&wasm, &none);
        assert!(
            !problems.iter().any(|p| matches!(
                p,
                Problem::SealedTooNew { .. } | Problem::SealedWithClipboard
            )),
            "{problems:?}"
        );
        m.capabilities.clipboard = Some(Empty {});
        assert!(m
            .validate(&wasm, &none)
            .contains(&Problem::SealedWithClipboard));
        assert_eq!(
            Problem::SealedWithClipboard.to_string(),
            "a sealed page may not ask for clipboard (SPEC-8.2.7)"
        );
        m.capabilities.clipboard = None;
        m.sign(&test_key());
        let encoded = m.encode().unwrap();
        assert_eq!(Manifest::decode(&encoded).unwrap(), m);
        let sealed = Draft::from_json(&minimal_json(
            r#", "capabilities": {"messaging": {"sealed": true}}"#,
        ))
        .unwrap();
        assert_eq!(
            sealed.capabilities.messaging,
            Some(MessagingRequest { sealed: true })
        );
        let plain =
            Draft::from_json(&minimal_json(r#", "capabilities": {"messaging": {}}"#)).unwrap();
        assert_eq!(
            plain.capabilities.messaging,
            Some(MessagingRequest::default())
        );
        assert!(Draft::from_json(&minimal_json(
            r#", "capabilities": {"messaging": {"sealed": 1}}"#
        ))
        .is_err());
    }

    /// SPEC-J.2.3: a client may answer `E_DENIED` instead of sealing text
    /// from a sealed origin, where what the user writes is sealed only in
    /// the client's own box (bilaga K, steg 2). In 1.7 no origin is: the
    /// capability takes no parameter, so a page cannot ask for it, and the
    /// client has nothing else that would make one (vy-id,
    /// `spec_j_2_3_a_1_7_wallet_seals_text_wherever_it_seals_data`).
    #[test]
    fn spec_j_2_3_no_page_can_ask_for_a_sealed_origin_in_1_7() {
        for asked in [r#"{"text": "sealed"}"#, r#"{"sealed_text": true}"#] {
            let json = format!(r#", "capabilities": {{"messaging": {asked}}}"#);
            assert!(
                Draft::from_json(&minimal_json(&json)).is_err(),
                "{asked} is not a field of messaging"
            );
        }
        // `sealed` is a field from 1.8 (SPEC-8.2.7): a 1.7 manifest with it
        // is not valid, so no page of 1.7 is sealed.
        let (mut m, wasm) = hello();
        m.abi = "1.7".parse().unwrap();
        m.capabilities.messaging = Some(MessagingRequest { sealed: true });
        let none = Vec::<Vec<u8>>::new();
        assert_eq!(
            m.validate(&wasm, &none),
            [Problem::SealedTooNew { declared: 7 }]
        );
        let d = Draft::from_json(&minimal_json(r#", "capabilities": {"messaging": {}}"#)).unwrap();
        assert!(d.capabilities.requests("messaging"));
    }

    /// SPEC-8.2.6, SPEC-J.2.1: `messaging` {} is a capability from ABI
    /// 1.7: a manifest that declares 1.7 may ask for it and one that
    /// declares less may not; it is encoded as the others are and takes no
    /// parameter; its id is 8; it is never granted automatically, only
    /// after asking, and never in restricted mode but for a page DNS does
    /// not confirm (SPEC-7.4.7), where it is asked about as `identity` is
    /// (beslut 36).
    #[test]
    fn spec_8_2_6_messaging_needs_abi_1_7_and_a_question() {
        let (mut m, wasm) = hello();
        let none = Vec::<Vec<u8>>::new();
        m.capabilities.messaging = Some(MessagingRequest::default());
        for (abi, minor) in [("1.0", 0), ("1.6", 6)] {
            m.abi = abi.parse().unwrap();
            let problem = Problem::CapabilityTooNew {
                name: "messaging",
                since: 7,
                declared: minor,
            };
            assert_eq!(m.validate(&wasm, &none), std::slice::from_ref(&problem));
            assert_eq!(
                problem.to_string(),
                format!(
                    "capability messaging is ABI 1.7 but the manifest declares {abi} (SPEC-8.2.6)"
                )
            );
        }
        m.abi = "1.7".parse().unwrap();
        assert!(m.validate(&wasm, &none).is_empty());
        m.capabilities.identity = Some(Empty {});
        m.sign(&test_key());
        let encoded = m.encode().unwrap();
        assert_eq!(Manifest::decode(&encoded).unwrap(), m);
        let d = Draft::from_json(&minimal_json(r#", "capabilities": {"messaging": {}}"#)).unwrap();
        assert!(d.capabilities.requests("messaging"));
        assert!(Draft::from_json(&minimal_json(
            r#", "capabilities": {"messaging": {"relay": "x"}}"#
        ))
        .is_err());
        let asked: Vec<(&str, i32)> = m.capabilities.iter().map(|r| (r.name(), r.id())).collect();
        assert_eq!(asked, [("identity", 7), ("messaging", 8)]);
        use crate::policy::default_grant;
        assert_eq!(default_grant(&Requested::Messaging, true), Grant::Ask);
        let trust = m.verify(&test_key().public()).expect("signed by the key");
        let own = |_: &NetRequest| true;
        assert_eq!(
            m.capabilities.default_grants(Some(&trust), own),
            [("identity", Grant::Ask), ("messaging", Grant::Ask)]
        );
        assert_eq!(
            m.capabilities.default_grants(None, own),
            [("identity", Grant::Denied), ("messaging", Grant::Denied)],
            "no trust, nothing"
        );
        assert_eq!(
            m.capabilities.unconfirmed_grants(&trust, own),
            [("identity", Grant::Ask), ("messaging", Grant::Ask)],
            "asked about for a publisher DNS does not confirm (SPEC-J.2.1, SPEC-7.4.7)"
        );
    }
}
