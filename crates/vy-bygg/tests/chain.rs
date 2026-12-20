//! The whole chain on loopback (`docs/reviews/hotanalys-byggserver.md`,
//! test 7): `vy-dev` sends the template's files (`vy-dev new`) to
//! `vy-serve` with a publishing key, the site has this service build them
//! for real in its sandbox, and `vy-dev publish --remote` publishes the
//! page on a local zone, signed by the site with the key it keeps for the
//! account; an account whose key is its own signs the same build on its
//! own computer.
#![cfg(target_os = "linux")]

use std::path::{Path, PathBuf};
use vy_bygg::builder::{Builder, Config, Toolchain};
use vy_bygg::sandbox::Limits;
use vy_bygg::wire::Preview;
use vy_dev::remote::{self, Published};
use vy_id::client::{self, Transport};
use vy_manifest::{Package, SigningKey, MEDIA_PACKAGE};
use vy_serve::{start, Handle, RequestInfo, SIDOR_PREFIX, SIDOR_TOKEN};

const ZONE: &str = "sidor.vy.test";

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-bygg-chain-{}-{name}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ask(
    server: &Handle,
    method: &str,
    url: &str,
    host: &str,
    accept: &str,
    body: &[u8],
) -> vy_serve::Reply {
    server.site().reply(&RequestInfo {
        method: method.into(),
        url: url.into(),
        accept: Some(accept.into()),
        if_none_match: None,
        host: Some(host.into()),
        body: body.to_vec(),
        from: None,
    })
}

struct Direct<'a>(&'a Handle, String);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = ask(
            self.0,
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            &self.1,
            "*/*",
            body,
        );
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = ask(self.0, "GET", vy_id::WELL_KNOWN, &self.1, "*/*", b"");
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

/// An account `name` and a publishing key of it, made as `publicera` does.
fn account(server: &Handle, name: &str) -> ([u8; SIDOR_TOKEN], [u8; 16]) {
    let host = format!("localhost:{}", server.port());
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut t = Direct(server, host.clone());
    let who = client::register(&mut t, &host, name, "en lång fras om älgar", now).unwrap();
    let nonce = client::challenge(&mut t).unwrap();
    let assertion = who.assert(&format!("vy://{host}"), &nonce).unwrap();
    let post = |verb: &str, body: &[u8]| {
        ask(
            server,
            "POST",
            &format!("{SIDOR_PREFIX}{verb}"),
            &host,
            "*/*",
            body,
        )
    };
    let opened = post("open", &[&[1u8][..], &nonce, &assertion].concat());
    assert_eq!(opened.status, 200);
    let created = post("create", &[&[1u8][..], &opened.body[1..33]].concat());
    assert_eq!(created.status, 200);
    (
        created.body[1..1 + SIDOR_TOKEN].try_into().unwrap(),
        who.who().uid,
    )
}

#[test]
fn a_page_goes_from_vy_dev_through_the_site_and_the_service_and_is_published() {
    let dir = temp_dir("chain");
    let sdk = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let builder = Builder::new(Config {
        toolchain: Toolchain::find(None).unwrap(),
        sdk,
        work: dir.join("work"),
        helper: PathBuf::from(env!("CARGO_BIN_EXE_vy-bygg")),
        uid: None,
        compile: Limits::compile(),
        check: Limits::check(),
        require_uid: false,
        require_landlock: false,
    })
    .unwrap();
    let service = vy_bygg::server::start("127.0.0.1", 0, Ok(builder), false).unwrap();
    let pages = dir.join("site");
    std::fs::create_dir_all(&pages).unwrap();
    let server = start(
        vy_serve::Config {
            id_dir: Some(dir.join("id")),
            sidor_zone: Some(ZONE.into()),
            bygg_url: Some(format!("http://127.0.0.1:{}", service.port())),
            ..vy_serve::Config::local(&pages)
        },
        false,
    )
    .unwrap();
    let (ada, uid) = account(&server, "ada");
    let site = vy_dev::publish::site_url(&format!("http://127.0.0.1:{}", server.port())).unwrap();

    // The template, as `vy-dev new` makes it; its Cargo.toml stays home.
    let project_dir = dir.join("min-sida");
    vy_dev::scaffold::Scaffold {
        dir: project_dir.clone(),
        name: "min-sida".into(),
        sdk: None,
    }
    .create()
    .unwrap();
    let project = vy_dev::Project::open(&project_dir).unwrap();
    let mut said = Vec::new();
    let built = remote::build(&site, &ada, &project, Preview::default(), &mut |l| {
        said.push(l.to_string())
    })
    .unwrap();
    assert!(built.ok, "{}", built.state);
    assert!(
        said.iter().any(|l| l.starts_with("sending 2 file(s)")),
        "{said:?}"
    );
    assert_eq!(
        built.state["abi"].as_str().unwrap().lines().last(),
        Some("ABI 1.0: OK")
    );
    assert!(built.state["log"]
        .as_str()
        .unwrap()
        .contains("Compiling page v0.1.0 (/page)"));
    let module = built.module.clone().unwrap();
    assert_eq!(&module[..4], b"\0asm");
    assert_eq!(&built.preview.as_deref().unwrap()[1..4], b"PNG");

    let published = remote::publish(&site, &ada, &project, &built, &|| {
        panic!("the site signs for an account without a key")
    })
    .unwrap();
    assert_eq!(
        published,
        Published::BySite(format!("vy://ada.{ZONE}/min-sida"))
    );
    let seed: [u8; 32] = std::fs::read(
        dir.join("sidor/accounts")
            .join(vy_manifest::hex(&uid))
            .join("managed.key"),
    )
    .unwrap()
    .try_into()
    .unwrap();
    let served = ask(
        &server,
        "GET",
        "/min-sida",
        &format!("ada.{ZONE}"),
        MEDIA_PACKAGE,
        b"",
    );
    assert_eq!(served.status, 200);
    let package = Package::unpack(&served.body).unwrap();
    assert!(package
        .manifest
        .verify(&SigningKey::from_seed(&seed).public())
        .is_some());
    assert_eq!(package.module, module);

    // An account whose first page was its own: the same build is signed
    // here, with its own key, and uploaded.
    let (bob, _) = account(&server, "bob");
    let own = SigningKey::from_seed(&[11; 32]);
    let draft = project.draft().unwrap();
    let first = vy_publish::build(&draft, module.clone(), Vec::new(), &own).unwrap();
    vy_dev::publish::upload(&site, "egen", &bob, &own, &first.pack().unwrap()).unwrap();
    let built = remote::build(&site, &bob, &project, Preview::default(), &mut |_| {}).unwrap();
    let published = remote::publish(&site, &bob, &project, &built, &|| Ok(own.clone())).unwrap();
    assert_eq!(
        published,
        Published::Here(format!("vy://bob.{ZONE}/min-sida"))
    );
    let served = ask(
        &server,
        "GET",
        "/min-sida",
        &format!("bob.{ZONE}"),
        MEDIA_PACKAGE,
        b"",
    );
    let package = Package::unpack(&served.body).unwrap();
    assert!(package.manifest.verify(&own.public()).is_some());

    server.stop();
    service.stop();
    let _ = std::fs::remove_dir_all(dir);
}
