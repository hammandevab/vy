//! `vy-dev publish` and `unpublish` against a local `vy-serve` that is an
//! ID service with users' pages (`docs/bygg/README.md`): an account and a
//! publishing key made as the page `publicera` makes them, then the upload
//! and the removal over HTTP as the command sends them.

use std::path::PathBuf;
use vy_dev::publish;
use vy_id::client::{self, Transport};
use vy_manifest::{Draft, Package, SigningKey, MEDIA_PACKAGE};
use vy_serve::{start, Config, Handle, Reply, RequestInfo, Site, SIDOR_PREFIX, SIDOR_TOKEN};

const ZONE: &str = "sidor.vy.test";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-dev-publish-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn request(method: &str, url: &str, host: &str, accept: &str, body: &[u8]) -> RequestInfo {
    RequestInfo {
        method: method.into(),
        url: url.into(),
        accept: Some(accept.into()),
        if_none_match: None,
        host: Some(host.into()),
        body: body.to_vec(),
        from: None,
    }
}

struct Direct<'a>(&'a Site, String);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = self.0.reply(&request(
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            &self.1,
            "*/*",
            body,
        ));
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = self
            .0
            .reply(&request("GET", vy_id::WELL_KNOWN, &self.1, "*/*", &[]));
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

/// A site on loopback that is an ID service with users' pages, and the
/// publishing key of its account `ada`.
fn site(name: &str) -> (Handle, PathBuf, [u8; SIDOR_TOKEN]) {
    let dir = temp_dir(name);
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    let server = start(
        Config {
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            ..Config::local(&pages)
        },
        false,
    )
    .unwrap();
    let host = format!("localhost:{}", server.port());
    let site = server.site();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut t = Direct(site, host.clone());
    let ada = client::register(&mut t, &host, "ada", "en lång fras om älgar", now).unwrap();
    let nonce = client::challenge(&mut t).unwrap();
    let assertion = ada.assert(&format!("vy://{host}"), &nonce).unwrap();
    let post = |verb: &str, body: &[u8]| -> Reply {
        site.reply(&request(
            "POST",
            &format!("{SIDOR_PREFIX}{verb}"),
            &host,
            "*/*",
            body,
        ))
    };
    let opened = post("open", &[&[1u8][..], &nonce, &assertion].concat());
    assert_eq!(opened.status, 200);
    let created = post("create", &[&[1u8][..], &opened.body[1..33]].concat());
    assert_eq!(created.status, 200);
    let token = created.body[1..1 + SIDOR_TOKEN].try_into().unwrap();
    (server, dir, token)
}

fn package(key: &SigningKey) -> Vec<u8> {
    let draft =
        Draft::from_json(include_str!("../../../conformance/manifests/hello.json")).unwrap();
    let wasm = wat::parse_str(
        r#"(module (memory (export "memory") 2)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    manifest.sign(key);
    Package {
        manifest,
        module: wasm,
        resources: Vec::new(),
    }
    .pack()
    .unwrap()
}

/// A page published with the publishing key and the signing key is
/// served on the account's host, and unpublished it is gone; what the
/// site refuses is said with the site's words.
#[test]
fn a_page_is_published_and_unpublished_over_http() {
    let (server, dir, token) = site("roundtrip");
    let url = publish::site_url(&format!("http://127.0.0.1:{}", server.port())).unwrap();
    let key = SigningKey::from_seed(&[42; 32]);
    let packed = package(&key);
    let address = publish::upload(&url, "spel", &token, &key, &packed).unwrap();
    assert_eq!(address, format!("vy://ada.{ZONE}/spel"));
    let user_host = format!("ada.{ZONE}");
    let r = server
        .site()
        .reply(&request("GET", "/spel", &user_host, MEDIA_PACKAGE, &[]));
    assert_eq!((r.status, &r.body), (200, &packed));

    // Another signing key than the one registered, and a key the site
    // does not know: refused, with why.
    let other = SigningKey::from_seed(&[43; 32]);
    let e = publish::upload(&url, "spel", &token, &other, &package(&other)).unwrap_err();
    assert!(e.to_string().contains("403"), "{e}");
    let e = publish::upload(&url, "spel", &[7; SIDOR_TOKEN], &key, &packed).unwrap_err();
    assert!(e.to_string().contains("not known"), "{e}");
    let e = publish::upload(&url, "index", &token, &key, &packed).unwrap_err();
    assert!(e.to_string().contains("cannot be a page's name"), "{e}");

    publish::unpublish(&url, "spel", &token).unwrap();
    let r = server
        .site()
        .reply(&request("GET", "/spel", &user_host, MEDIA_PACKAGE, &[]));
    assert_eq!(r.status, 404);
    assert!(publish::unpublish(&url, "spel", &token).is_err());
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// A site is a host reached over HTTPS, or plain HTTP on this computer
/// alone; nothing after the host.
#[test]
fn a_site_is_https_but_on_this_computer() {
    let ok = |to: &str| publish::site_url(to).unwrap();
    assert_eq!(ok("www.vyber.se"), "https://www.vyber.se");
    assert_eq!(ok("https://www.vyber.se/"), "https://www.vyber.se");
    assert_eq!(ok("https://exempel.se:8443"), "https://exempel.se:8443");
    assert_eq!(ok("http://localhost:8080"), "http://localhost:8080");
    assert_eq!(ok("http://127.0.0.1:9"), "http://127.0.0.1:9");
    assert_eq!(ok("http://[::1]:9"), "http://[::1]:9");
    // Where a key for each is made, and what to run with it.
    assert_eq!(
        publish::publicera_address(&ok("www.vyber.se")),
        "vy://www.vyber.se/publicera"
    );
    assert_eq!(
        publish::publicera_address(&ok("http://127.0.0.1:9")),
        "vy://127.0.0.1:9/publicera"
    );
    let help = publish::no_token_help(&ok("www.vyber.se"));
    assert!(
        help.contains("open vy://www.vyber.se/publicera in VyberWeb"),
        "{help}"
    );
    assert!(help.contains("`vy-dev publish --save-key`"), "{help}");
    let help = publish::no_token_help(&ok("http://127.0.0.1:9"));
    assert!(help.contains("open vy://127.0.0.1:9/publicera"), "{help}");
    assert!(
        help.contains("--save-key --to http://127.0.0.1:9`"),
        "{help}"
    );
    for bad in [
        "http://www.vyber.se",
        "http://localhost.exempel.se",
        "ftp://www.vyber.se",
        "https://www.vyber.se/x",
        "https://u@www.vyber.se",
        "",
        "www.vyber.se?x",
    ] {
        assert!(publish::site_url(bad).is_err(), "{bad:?}");
    }
}

/// The publishing key is kept as its text form, readable by the user
/// alone, and read back; what is not one is refused and never kept.
#[test]
fn the_publishing_key_is_kept_for_the_user_alone() {
    let dir = temp_dir("token");
    let file = dir.join("vy").join(publish::TOKEN_FILE);
    let token = [5u8; SIDOR_TOKEN];
    let text = vy_serve::token_text(&token);
    assert!(text.starts_with("vypk_"));
    let site = "https://www.vyber.se";
    assert!(publish::save_token("vypk_00", site, &file).is_err());
    assert!(!file.exists());
    publish::save_token(&format!("  {text}\n"), site, &file).unwrap();
    if std::env::var(publish::ENV_TOKEN).is_err() {
        assert_eq!(publish::read_token(&file, site).unwrap(), Some(token));
        assert_eq!(publish::read_token(&dir.join("none"), site).unwrap(), None);
        // For its own site alone (granskning 0147, fynd 8).
        let e = publish::read_token(&file, "https://elsewhere.example").unwrap_err();
        assert!(
            e.to_string().contains("not https://elsewhere.example"),
            "{e}"
        );
        // A file that does not say which site is not used.
        std::fs::write(dir.join("bare"), format!("{text}\n")).unwrap();
        assert!(publish::read_token(&dir.join("bare"), site).is_err());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // Saved again over the first.
    publish::save_token(&vy_serve::token_text(&[6; SIDOR_TOKEN]), site, &file).unwrap();
    let _ = std::fs::remove_dir_all(dir);
}
