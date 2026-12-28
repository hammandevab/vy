//! `vy-dev host`: what the image of a project's own `Dockerfile` starts
//! (`docs/RAILWAY.md`). A site built with a key nobody keeps is signed where
//! it runs, with the host's own.

use std::path::{Path, PathBuf};
use vy_dev::host::{
    said_of_key, Host, KeyFrom, ENV_KEY, ENV_TRUST, ID_ON_VOLUME, KEY_ON_VOLUME, TRUST_NOBODY,
};
use vy_manifest::{parse_key_file, Draft, Package, PublicKey, SigningKey, MEDIA_PACKAGE};
use vy_serve::RequestInfo;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-dev-host-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A page that draws nothing, and may reach its own server if `block` is
/// one of an origin.
fn page(block: Option<&str>) -> Package {
    let data = block.map_or(String::new(), |b| {
        format!("(data (i32.const 64) \"{b:<128}\")")
    });
    let module = wat::parse_str(format!(
        r#"(module (memory (export "memory") 1 4) {data}
            (func (export "vy_init") (param i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0))"#
    ))
    .unwrap();
    let net = if block.is_some() {
        r#", "capabilities": {"net": {"origins": ["http://localhost:8080"]}}"#
    } else {
        ""
    };
    let draft = Draft::from_json(&format!(
        r#"{{"abi": "1.0", "name": "Prov", "summary": "Prov", "lang": "sv", "memory_max": 4,
             "published": "2026-12-23"{net}}}"#
    ))
    .unwrap();
    let nobody = vy_publish::keygen().unwrap();
    vy_publish::build(&draft, module, Vec::new(), &nobody).unwrap()
}

fn site(dir: &Path) -> PathBuf {
    let site = dir.join("sajt");
    // The web view's files, as a site has them.
    std::fs::create_dir_all(site.join("webb")).unwrap();
    for (name, _) in vy_serve::WEBB_FILES {
        std::fs::write(site.join("webb").join(name), name).unwrap();
    }
    std::fs::write(site.join("prov.vyp"), page(None).pack().unwrap()).unwrap();
    std::fs::write(
        site.join("tal.vyp"),
        page(Some("VY-SITE-ORIGIN http://localhost:8080"))
            .pack()
            .unwrap(),
    )
    .unwrap();
    site
}

fn host(site: &Path) -> Host {
    Host {
        bind: "127.0.0.1".into(),
        host_name: Some("prov.up.railway.app".into()),
        ..Host::from_env(site.to_path_buf(), |_| None).unwrap()
    }
}

/// A page as the site gives it, signed with the key the site gives.
fn served(hosted: &vy_dev::host::Hosted, page: &str) -> (Package, PublicKey) {
    let get = |url: &str, accept: &str| {
        let r = hosted.server.site().reply(&RequestInfo {
            method: "GET".into(),
            url: url.into(),
            accept: Some(accept.into()),
            if_none_match: None,
            host: None,
            body: Vec::new(),
            from: None,
        });
        assert_eq!(r.status, 200, "{url}");
        r.body
    };
    let keys = String::from_utf8(get("/.well-known/vy-key", "*/*")).unwrap();
    let [key] = parse_key_file(&keys).unwrap()[..] else {
        panic!("{keys}")
    };
    let package = Package::unpack(&get(&format!("/{page}"), MEDIA_PACKAGE)).unwrap();
    assert!(package.manifest.verify(&key).is_some());
    (package, key)
}

/// With a volume the key is made once and is the same at the next start;
/// a page that talks to its server is fitted to the site's address.
#[test]
fn a_volume_keeps_the_key() {
    let dir = temp_dir("volym");
    let site = site(&dir);
    let mut h = host(&site);
    h.port = 0;
    h.data = Some(dir.join("data"));
    let first = h.start().unwrap();
    assert_eq!(first.pages, ["prov", "tal"]);
    let path = dir.join("data").join(KEY_ON_VOLUME);
    assert_eq!(first.key_from, KeyFrom::Volume(path.clone(), true));
    assert!(said_of_key(&first.key_from).contains("Keep the volume"));
    let (_, key) = served(&first, "prov");
    // A browser shows it too.
    let (_, shown) = first.server.site().web_view().unwrap();
    assert!(shown.contains(&"prov".to_string()), "{shown:?}");
    let (fitted, _) = served(&first, "tal");
    assert_eq!(
        fitted.manifest.capabilities.net.unwrap().origins,
        ["https://prov.up.railway.app"]
    );
    drop(first);
    let second = h.start().unwrap();
    assert_eq!(second.key_from, KeyFrom::Volume(path, false));
    assert_eq!(served(&second, "prov").1, key);
    drop(second);
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-7.2.12: a site takes the accounts of www.vyber.se with nobody having
/// set anything, another service's with `VY_ID_TRUST`, and nobody's with
/// `nej`. With a volume it keeps what its pages keep for them there; without
/// one people can log in all the same. A value that is no host and key does
/// not start.
#[test]
fn spec_7_2_12_a_site_takes_accounts_without_being_told_to() {
    let dir = temp_dir("konton");
    let site = site(&dir);
    // The key of a service: any point of the curve will do.
    let key = SigningKey::from_seed(&[5; 32]).public().to_string();
    let trust = format!("vy-id1 konton.example {key}");
    let get = |name: &str| (name == ENV_TRUST).then(|| trust.clone());
    let mut h = Host {
        port: 0,
        id_trust: Host::from_env(site.clone(), get).unwrap().id_trust,
        ..host(&site)
    };
    assert_eq!(h.id_trust.as_ref().unwrap().host, "konton.example");
    let without = h.start().unwrap();
    assert!(without.server.site().webb_issuer().is_some());
    drop(without);
    h.data = Some(dir.join("data"));
    let with = h.start().unwrap();
    assert!(with.server.site().webb_issuer().is_some());
    assert!(dir.join("data").join(ID_ON_VOLUME).exists());
    drop(with);
    let unsaid = Host::from_env(site.clone(), |_| None).unwrap();
    assert_eq!(unsaid.id_trust.unwrap().host, "www.vyber.se");
    let nobody = Host::from_env(site.clone(), |name| {
        (name == ENV_TRUST).then(|| TRUST_NOBODY.into())
    });
    h.id_trust = nobody.unwrap().id_trust;
    assert!(h.id_trust.is_none());
    let none = h.start().unwrap();
    assert_eq!(none.server.site().webb_issuer(), None);
    drop(none);
    let e = Host::from_env(site, |name| (name == ENV_TRUST).then(|| "vyber.se".into()));
    assert!(e.unwrap_err().to_string().contains(ENV_TRUST));
    let _ = std::fs::remove_dir_all(&dir);
}

/// `VY_KEY` goes before the volume, and is never said back when it is
/// wrong; without either, each start has a key of its own and says what
/// that is good for.
#[test]
fn a_secret_or_none() {
    let dir = temp_dir("hemlig");
    let site = site(&dir);
    let secret = "0f".repeat(32);
    let env = |name: &str| match name {
        "VY_KEY" => Some(format!(" {}\n", secret.to_uppercase())),
        "RAILWAY_VOLUME_MOUNT_PATH" => Some(dir.join("data").to_string_lossy().into_owned()),
        "RAILWAY_PUBLIC_DOMAIN" => Some("prov.up.railway.app".into()),
        "PORT" => Some("0".into()),
        _ => None,
    };
    let mut h = Host::from_env(site.clone(), env).unwrap();
    h.bind = "127.0.0.1".into();
    assert!(h.behind_proxy, "Railway's proxy says who asks");
    let hosted = h.start().unwrap();
    assert_eq!(hosted.key_from, KeyFrom::Environment);
    let own = vy_manifest::SigningKey::from_seed(&[0x0f; 32]).public();
    assert_eq!(served(&hosted, "prov").1, own);
    assert!(
        !dir.join("data").join(KEY_ON_VOLUME).exists(),
        "no key is made on the volume"
    );
    drop(hosted);

    h.key = Some("0f0f-hemligt".into());
    let why = format!("{:#}", h.start().err().unwrap());
    assert!(why.contains(ENV_KEY) && !why.contains("hemligt"), "{why}");

    (h.key, h.data) = (None, None);
    let (a, b) = (h.start().unwrap(), h.start().unwrap());
    assert_eq!(a.key_from, KeyFrom::ThisStart);
    assert_ne!(served(&a, "prov").1, served(&b, "prov").1);
    assert!(said_of_key(&a.key_from).contains("volume"));
    drop((a, b));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A site without a page is not served as an empty one.
#[test]
fn nothing_to_serve_is_said() {
    let dir = temp_dir("tom");
    let mut h = host(&dir);
    h.port = 0;
    let why = format!("{:#}", h.start().err().unwrap());
    assert!(why.contains("no .vyp"), "{why}");
    let _ = std::fs::remove_dir_all(&dir);
}
