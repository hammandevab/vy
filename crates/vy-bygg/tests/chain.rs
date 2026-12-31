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

/// Steg 3 on top of the chain: an assistant connected to the site as
/// claude.ai connects one (registration, the page with the code, the code
/// approved as `koppla` approves it, the code traded for tokens with
/// PKCE), and the connector's tools: the template's files from
/// `vy_new_page`, built for real by this service through `vy_build`, whose
/// answer has the checks and the picture, and published with `vy_publish`,
/// signed by the site with the key it keeps for the account.
#[test]
fn a_page_goes_from_a_chat_through_the_connector_and_is_published() {
    let dir = temp_dir("mcp");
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
    let site = server.site();
    let host = format!("localhost:{}", server.port());
    let issuer = format!("http://{host}");
    let callback = "https://claude.ai/api/mcp/auth_callback";
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let mut t = Direct(&server, host.clone());
    let ada = client::register(&mut t, &host, "ada", "en lång fras om älgar", now).unwrap();
    let json = |r: &vy_serve::Reply| -> serde_json::Value {
        serde_json::from_slice(&r.body)
            .unwrap_or_else(|_| panic!("{} {}", r.status, String::from_utf8_lossy(&r.body)))
    };

    let registered = site.mcp_reply(
        "POST",
        "/_vy/mcp/register",
        serde_json::json!({"redirect_uris": [callback]})
            .to_string()
            .as_bytes(),
        None,
    );
    let client_id = json(&registered)["client_id"].as_str().unwrap().to_string();
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let r = site.mcp_reply(
        "GET",
        &format!(
            "/_vy/mcp/authorize?response_type=code&client_id={}&redirect_uri={}&state=s&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256",
            vy_serve::mcp_form_encode(&client_id),
            vy_serve::mcp_form_encode(callback)
        ),
        b"",
        None,
    );
    assert_eq!(r.status, 303);
    let page = r
        .get("Location")
        .unwrap()
        .strip_prefix(&issuer)
        .unwrap()
        .to_string();
    let html = String::from_utf8(site.mcp_reply("GET", &page, b"", None).body).unwrap();
    let code = html
        .split("<p class=\"code\">")
        .nth(1)
        .unwrap()
        .split("</p>")
        .next()
        .unwrap()
        .replace(' ', "");
    for verb in ["webb-code", "webb-approve"] {
        let nonce = client::challenge(&mut t).unwrap();
        let assertion = ada.assert(&format!("vy://{host}"), &nonce).unwrap();
        let r = ask(
            &server,
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            &host,
            "*/*",
            &[&[1u8][..], code.as_bytes(), &nonce, &assertion].concat(),
        );
        assert_eq!(
            r.status,
            200,
            "{verb}: {}",
            String::from_utf8_lossy(&r.body)
        );
    }
    let back = site.mcp_reply("GET", &page, b"", None);
    // A site gets the code only by the link on the page (granskning 0188).
    assert_eq!((back.status, back.get("Location")), (200, None));
    let said = String::from_utf8(back.body).unwrap();
    let location = said
        .split("<a rel=\"noreferrer\" href=\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap()
        .replace("&amp;", "&");
    let auth_code = location
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    let tokens = site.mcp_reply(
        "POST",
        "/_vy/mcp/token",
        format!(
            "grant_type=authorization_code&code={auth_code}&code_verifier={verifier}&client_id={}",
            vy_serve::mcp_form_encode(&client_id)
        )
        .as_bytes(),
        None,
    );
    assert_eq!(
        tokens.status,
        200,
        "{}",
        String::from_utf8_lossy(&tokens.body)
    );
    let access = json(&tokens)["access_token"].as_str().unwrap().to_string();
    let headers = vy_serve::McpHeaders {
        authorization: Some(format!("Bearer {access}")),
        ..vy_serve::McpHeaders::default()
    };
    let tool = |name: &str, args: serde_json::Value| -> serde_json::Value {
        let r = site.mcp_call(
            &headers,
            serde_json::json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})
                .to_string()
                .as_bytes(),
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        json(&r)["result"].clone()
    };

    let new = tool("vy_new_page", serde_json::json!({"name": "min-sida"}));
    let files: serde_json::Value =
        serde_json::from_str(new["content"][0]["text"].as_str().unwrap()).unwrap();
    let built = tool("vy_build", serde_json::json!({"files": files["files"]}));
    let text = built["content"][0]["text"].as_str().unwrap();
    assert_eq!(built["isError"], false, "{text}");
    assert!(text.contains("ABI 1.0: OK"), "{text}");
    assert!(text.contains("Compiling page v0.1.0 (/page)"), "{text}");
    let picture =
        vy_bygg::wire::from_base64(built["content"][1]["data"].as_str().unwrap()).unwrap();
    assert_eq!(&picture[1..4], b"PNG");
    let job = text.lines().next().unwrap().strip_prefix("job: ").unwrap();
    let published = tool(
        "vy_publish",
        serde_json::json!({"job": job, "page": "min-sida"}),
    );
    assert_eq!(published["isError"], false, "{published}");
    let seed: [u8; 32] = std::fs::read(
        dir.join("sidor/accounts")
            .join(vy_manifest::hex(&ada.who().uid))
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
    assert_eq!(package.manifest.name, "Min sida");

    // And the game template, with one word of it changed: built for real,
    // within the budget, and with a picture.
    let read = serde_json::json!({"name": "natten", "game": true, "read": ["src/words.rs"]});
    let read = tool("vy_new_page", read);
    let files: serde_json::Value =
        serde_json::from_str(read["content"][0]["text"].as_str().unwrap()).unwrap();
    let words = files["files"]["src/words.rs"].as_str().unwrap();
    let words = words.replace("Fyren brinner", "Det är ljust igen");
    let built = tool(
        "vy_build",
        serde_json::json!({
            "from": "game:natten",
            "files": {"src/words.rs": words},
            "preview": {"size": "480x300", "frames": 120},
        }),
    );
    let text = built["content"][0]["text"].as_str().unwrap();
    assert_eq!(built["isError"], false, "{text}");
    assert_eq!(built["content"][1]["type"], "image", "{text}");
    println!("{text}");

    server.stop();
    service.stop();
    let _ = std::fs::remove_dir_all(dir);
}
