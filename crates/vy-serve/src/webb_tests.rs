//! The web view's routes (SPEC-7.2.3, docs/webb/W2.md,
//! docs/reviews/hotanalys-webbvisning.md, "W2: vad sajten serverar"): its page only for the site's own packages,
//! by their name in the path and nothing else, with the strict headers;
//! its files under a version that is their hash; the pages it does not run
//! answered with why; and the links to it only where it runs the page.

use crate::tests::{config, get, site_dir};
use crate::*;
use std::path::Path;
use vy_manifest::{Draft, SigningKey};

/// A module that imports `imports` (name, params, result) from `vy`.
fn module_importing(imports: &str) -> Vec<u8> {
    wat::parse_str(format!(
        r#"(module {imports} (memory (export "memory") 2)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#
    ))
    .unwrap()
}

/// `name.vyp` in `dir` from the conformance draft `draft` with `module`,
/// declaring ABI `abi`.
fn publish(dir: &Path, name: &str, draft: &str, abi: &str, module: Vec<u8>, key: &SigningKey) {
    let path = format!(
        "{}/../../conformance/manifests/{draft}.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let json = std::fs::read_to_string(path).unwrap();
    let json = json.replacen("\"abi\": \"1.0\"", &format!("\"abi\": \"{abi}\""), 1);
    let draft = Draft::from_json(&json).unwrap();
    let package = vy_publish::build(&draft, module, Vec::new(), key).unwrap();
    std::fs::write(dir.join(format!("{name}.vyp")), package.pack().unwrap()).unwrap();
}

/// The viewer's files under `dir/webb/`, each saying its own name.
pub(crate) fn write_viewer(dir: &Path) {
    std::fs::create_dir_all(dir.join(WEBB_DIR)).unwrap();
    for (name, _) in WEBB_FILES {
        std::fs::write(dir.join(WEBB_DIR).join(name), format!("// {name}\n")).unwrap();
    }
}

/// The tests' site with the viewer, `hello` (runs), `chat` (asks for the
/// network), `kub` (draws with the 3D layer, and runs since W3) and
/// `docs/intro`.
fn site() -> (Site, std::path::PathBuf) {
    let (dir, _, key) = site_dir();
    publish(&dir, "chat", "chat", "1.0", module_importing(""), &key);
    publish(
        &dir,
        "kub",
        "hello",
        "1.1",
        module_importing(r#"(import "vy" "dl_scene" (func (param i32) (result i32)))"#),
        &key,
    );
    write_viewer(&dir);
    (Site::open(&config(&dir)).unwrap(), dir)
}

const HTML: &str = "text/html,application/xhtml+xml";

/// The version in the viewer page's script address.
fn version(body: &str) -> String {
    let at = body.find("/webb/assets/").unwrap() + "/webb/assets/".len();
    body[at..at + 16].to_string()
}

/// SPEC-7.2.3: `/webb/<page>` for a page the viewer runs is the viewer's
/// page, at an address of its own, with no script or style of its own
/// inside, the script and the stylesheet from the versioned files, and
/// the headers of the plan; `/<page>` stays the fallback.
#[test]
fn spec_7_2_3_the_viewer_page_has_the_strict_headers() {
    let (site, _) = site();
    let r = get(&site, "/webb/hello", HTML);
    assert_eq!(r.status, 200);
    assert_eq!(r.get("Content-Type"), Some("text/html; charset=utf-8"));
    assert_eq!(r.get("Content-Security-Policy"), Some(CSP_WEBB));
    assert_eq!(r.get("X-Content-Type-Options"), Some("nosniff"));
    assert_eq!(r.get("Cross-Origin-Opener-Policy"), Some("same-origin"));
    assert_eq!(r.get("Referrer-Policy"), Some("no-referrer"));
    assert_eq!(r.get("Cache-Control"), Some("no-cache"));
    let permissions = r.get("Permissions-Policy").unwrap();
    for device in [
        "camera=()",
        "microphone=()",
        "clipboard-read=()",
        "clipboard-write=()",
    ] {
        assert!(permissions.contains(device), "{permissions}");
    }
    for part in [
        "default-src 'none'",
        "script-src 'self' 'wasm-unsafe-eval'",
        "connect-src 'self'",
        "style-src 'self'",
        "frame-ancestors 'none'",
        "require-trusted-types-for 'script'",
        "trusted-types vy-webb",
    ] {
        assert!(CSP_WEBB.contains(part), "{part}");
    }
    assert!(!CSP_WEBB.contains("unsafe-inline") && !CSP_WEBB.contains("data:"));
    let body = String::from_utf8(r.body).unwrap();
    let v = version(&body);
    assert!(body.contains(&format!(
        "<script type=\"module\" src=\"/webb/assets/{v}/viewer.mjs\"></script>"
    )));
    assert!(body.contains(&format!(
        "<link rel=\"stylesheet\" href=\"/webb/assets/{v}/webb.css\">"
    )));
    assert_eq!(body.matches("<script").count(), 1, "one script, by address");
    assert!(!body.contains("<style") && !body.contains(" style="));
    assert!(body.contains("<canvas id=\"vy\" tabindex=\"0\""));
    assert!(body.contains("href=\"vy://vy.example/hello\""));
    assert!(body.contains("F6 eller Ctrl+L (Cmd+L på Mac)"));
    assert!(
        body.contains("<p class=\"stuck\">")
            && body.contains("<a href=\"/hello\">sidans reservtext</a>")
    );
    let fallback = String::from_utf8(get(&site, "/hello", HTML).body).unwrap();
    assert!(!fallback.contains("<script") && !fallback.contains("<canvas"));
}

/// SPEC-7.2.3: only the site's own packages, by the name in the path: no
/// parameter changes which page, and no name the site does not publish,
/// no directory and nothing outside the directory has a viewer page.
#[test]
fn spec_7_2_3_only_the_sites_own_pages_by_their_path() {
    let (site, _) = site();
    let hello = get(&site, "/webb/hello", HTML).body;
    for url in ["/webb/hello?package=chat", "/webb/hello?page=kub#x"] {
        assert_eq!(get(&site, url, HTML).body, hello, "{url}");
    }
    assert_eq!(get(&site, "/webb/docs/intro", HTML).status, 200);
    for url in [
        "/webb/",
        "/webb/nope",
        "/webb/docs/",
        "/webb/docs",
        "/webb/..%2fhello",
        "/webb/%2e%2e/hello",
        "/webb//evil.example/hello",
        "/webb/https://evil.example/hello",
        "/webb/.well-known/vy-key",
        "/webb/_vy/id",
        "/webb/hello/",
        "/webb/assets",
    ] {
        let r = get(&site, url, HTML);
        assert_eq!(r.status, 404, "{url}");
        assert_ne!(r.get("Content-Security-Policy"), Some(CSP_WEBB), "{url}");
    }
    let post = site.reply(&RequestInfo {
        method: "POST".into(),
        url: "/webb/hello".into(),
        accept: None,
        if_none_match: None,
        host: None,
        body: Vec::new(),
        from: None,
    });
    assert_eq!(post.status, 405);
}

/// W2: the viewer's files under the version that is their hash, kept for
/// ever; another version, another name or a path out of the directory is
/// 404. A changed file has a new version.
#[test]
fn w2_the_files_are_versioned_by_their_hash() {
    let (site, dir) = site();
    let v = version(&String::from_utf8(get(&site, "/webb/hello", HTML).body).unwrap());
    assert!(v.bytes().all(|b| b.is_ascii_hexdigit()), "{v}");
    for (name, media) in WEBB_FILES {
        let r = get(&site, &format!("/webb/assets/{v}/{name}"), "*/*");
        assert_eq!(r.status, 200, "{name}");
        assert_eq!(r.get("Content-Type"), Some(media));
        assert_eq!(r.body, format!("// {name}\n").into_bytes());
        assert_eq!(r.get("Cache-Control"), Some(CACHE_CONTROL_BLOB));
        assert_eq!(r.get("Cross-Origin-Resource-Policy"), Some("same-origin"));
        assert_eq!(r.get("X-Content-Type-Options"), Some("nosniff"));
        assert_eq!(r.get("Content-Security-Policy"), Some(CSP_WEBB));
    }
    let other = format!("{:016x}", u64::from_str_radix(&v, 16).unwrap() ^ 1);
    for url in [
        format!("/webb/assets/{other}/viewer.mjs"),
        format!("/webb/assets/{v}/index.html"),
        format!("/webb/assets/{v}/../dev.key.pub"),
        format!("/webb/assets/{v}/%2e%2e/dev.key.pub"),
        format!("/webb/assets/{v}/"),
        format!("/webb/assets/{v}"),
    ] {
        assert_eq!(get(&site, &url, "*/*").status, 404, "{url}");
    }
    assert!(site.stats().snapshot().webb >= 5);
    // A new file is a new version, for a server started with it.
    std::fs::write(dir.join(WEBB_DIR).join("viewer.mjs"), "// changed\n").unwrap();
    let again = Site::open(&config(&dir)).unwrap();
    let w = version(&String::from_utf8(get(&again, "/webb/hello", HTML).body).unwrap());
    assert_ne!(v, w);
    assert_eq!(
        get(&again, &format!("/webb/assets/{v}/viewer.mjs"), "*/*").status,
        404
    );
}

/// W2: a page that asks for the network is not run: its address says why
/// it needs VyberWeb, where VyberWeb is downloaded, and shows the
/// fallback, without a script. Since W3 a page that draws with the 3D
/// layer runs ([`w3_a_page_with_the_3d_layer_runs`]).
#[test]
fn w2_pages_the_viewer_does_not_run_say_why() {
    let (site, _) = site();
    let r = get(&site, "/webb/chat", HTML);
    assert_eq!(r.status, 200);
    assert_eq!(r.get("Content-Security-Policy"), Some(CSP_HTML));
    let body = String::from_utf8(r.body).unwrap();
    assert!(body.contains("Den här sidan behöver VyberWeb"));
    assert!(body.contains("nätet"));
    assert!(body.contains(&format!("href=\"{}\"", html::DOWNLOAD)));
    assert!(body.contains("href=\"vy://vy.example/chat\""));
    assert!(!body.contains("<script") && !body.contains("/webb/assets/"));
    let (_, pages) = site.web_view().unwrap();
    assert_eq!(pages, ["docs/intro", "hello", "kub"]);
}

/// W3 (docs/webb/W3.md): a page whose module imports `dl_scene` gets the
/// viewer's page, with its script and the strict headers, as a 2D page
/// does; the viewer draws it with WebGL 2. The GL file is served beside
/// the others, under the same version.
#[test]
fn w3_a_page_with_the_3d_layer_runs() {
    let (site, _) = site();
    let r = get(&site, "/webb/kub", HTML);
    assert_eq!(r.status, 200);
    assert_eq!(r.get("Content-Security-Policy"), Some(CSP_WEBB));
    let body = String::from_utf8(r.body).unwrap();
    assert!(!body.contains("Den här sidan behöver VyberWeb"));
    let v = version(&body);
    assert!(body.contains(&format!(
        "<script type=\"module\" src=\"/webb/assets/{v}/viewer.mjs\"></script>"
    )));
    let gl = get(&site, &format!("/webb/assets/{v}/vy-webb-gl.mjs"), "*/*");
    assert_eq!(gl.status, 200);
    assert_eq!(
        gl.get("Content-Type"),
        Some("text/javascript; charset=utf-8")
    );
    assert_eq!(gl.body, b"// vy-webb-gl.mjs\n");
}

/// Granskning 0143, fynd 5: what [`webb_fit`] decides, branch by branch. A page
/// that asks for letters needs VyberWeb, also when its module draws with
/// the 3D layer; one whose module the server cannot read needs it too;
/// every other page runs, the 3D pages among them (W3). Since W4's stage B
/// a page that asks for an identity runs as a guest, and one that asks for
/// the network is judged by [`webb_fit_here`]
/// ([`spec_7_2_6_net_only_to_the_sites_own_origin`]).
#[test]
fn w3_fit_by_its_branches() {
    let manifest = |abi: &str, caps: &str| {
        let json = format!(
            r#"{{"abi": "{abi}", "name": "T", "summary": "s", "lang": "sv", "memory_max": 2,
                "published": "2026-11-04"{caps}}}"#
        );
        Draft::from_json(&json)
            .unwrap()
            .finish(&module_importing(""), &[])
    };
    let none = || Ok(Vec::new());
    let scene = || Ok(vec!["dl_scene".to_string(), "m3_model".to_string()]);
    let net = r#", "capabilities": {"net": {"origins": ["https://vy.example"]}}"#;
    let identity = r#", "capabilities": {"identity": {}}"#;
    let messaging = r#", "capabilities": {"messaging": {"sealed": true}}"#;
    let all = r#", "capabilities": {"identity": {}, "messaging": {"sealed": true},
                  "net": {"origins": ["https://vy.example"]}}"#;
    let needs = |f: Fit| match f {
        Fit::NeedsVyberWeb(why) => why,
        Fit::Runs => "runs",
    };
    assert_eq!(webb_fit(&manifest("1.0", net), none()), Fit::Runs);
    assert_eq!(webb_fit(&manifest("1.1", net), scene()), Fit::Runs);
    assert_eq!(webb_fit(&manifest("1.4", identity), none()), Fit::Runs);
    assert_eq!(webb_fit(&manifest("1.4", identity), scene()), Fit::Runs);
    assert!(needs(webb_fit(&manifest("1.8", messaging), none())).contains("brev"));
    assert!(needs(webb_fit(&manifest("1.8", messaging), scene())).contains("brev"));
    assert!(needs(webb_fit(&manifest("1.8", all), scene())).contains("brev"));
    let unread = webb_fit(&manifest("1.0", ""), Err("not wasm".into()));
    assert!(needs(unread).contains("kan inte läsa"));
    assert_eq!(webb_fit(&manifest("1.0", ""), none()), Fit::Runs);
    assert_eq!(webb_fit(&manifest("1.1", ""), scene()), Fit::Runs);
    let storage = r#", "capabilities": {"storage": {"quota_kb": 1}, "ime": {}}"#;
    assert_eq!(webb_fit(&manifest("1.1", storage), scene()), Fit::Runs);
}

/// SPEC-7.2.6 (W4, stage B): the web view grants `net` only to the site's
/// own origin, so a page whose `net` names another needs VyberWeb, and one
/// that names only the site's own runs: `https://` and the host it is
/// reached as, or on loopback any of loopback's names with the same port,
/// and nothing but `:` and a port after the name (granskning 0145, fynd
/// 2). The server judges by the name it is set to have (SPEC-7.2.3). A
/// page that asks for an identity runs without it, and one that sends
/// letters does not run.
#[test]
fn spec_7_2_6_net_only_to_the_sites_own_origin() {
    for (origin, host, own) in [
        ("https://vy.example", "vy.example", true),
        ("HTTPS://VY.example", "vy.example", true),
        ("https://vy.example:8443", "vy.example:8443", true),
        ("http://vy.example", "vy.example", false),
        ("https://chat.example", "vy.example", false),
        ("https://vy.example.evil", "vy.example", false),
        ("https://vy.example/", "vy.example", false),
        ("https://user@vy.example", "vy.example", false),
        ("https://vy.example:443", "vy.example:8443", false),
        ("http://127.0.0.1:8080", "localhost:8080", true),
        ("http://localhost:8080", "localhost:8080", true),
        ("http://[::1]:8080", "localhost:8080", true),
        ("https://localhost:8080", "localhost:8080", true),
        ("http://127.0.0.1:8081", "localhost:8080", false),
        ("http://127.0.0.1", "localhost:8080", false),
        ("http://evil.example:8080", "localhost:8080", false),
        ("ftp://vy.example", "vy.example", false),
        // Nothing but `:` and a port after the name (granskning 0145, fynd 2).
        ("https://[::1]evil.example", "localhost", false),
        ("https://[::1]evil.example", "localhost:443", false),
        (
            "http://localhost.evil.example:8080",
            "localhost:8080",
            false,
        ),
        ("http://127.0.0.1:8080x", "localhost:8080", false),
        ("http://127.0.0.1:", "localhost:8080", false),
        ("http://127.0.0.1:99999", "localhost:8080", false),
        ("http://[::1", "localhost:8080", false),
        ("https://[::1]", "localhost", true),
        ("https://[::1]:443", "localhost", true),
        ("https://vy.example:", "vy.example:", false),
        ("https://", "", false),
    ] {
        assert_eq!(own_origin(origin, host), own, "{origin} on {host}");
    }
    // On the tests' site, reached as vy.example.
    let (dir, _, key) = site_dir();
    let with = |caps: &str| {
        let path = format!(
            "{}/../../conformance/manifests/hello.json",
            env!("CARGO_MANIFEST_DIR")
        );
        let json = std::fs::read_to_string(path).unwrap();
        json.replacen(
            r#""abi": "1.0""#,
            &format!(r#""abi": "1.8", "capabilities": {caps}"#),
            1,
        )
    };
    for (name, caps) in [
        ("rum", r#"{"net": {"origins": ["https://vy.example"]}}"#),
        (
            "annan",
            r#"{"net": {"origins": ["https://vy.example", "https://chat.example"]}}"#,
        ),
        ("gast", r#"{"identity": {}, "ime": {}}"#),
        ("brev", r#"{"messaging": {"sealed": true}}"#),
    ] {
        let draft = Draft::from_json(&with(caps)).unwrap();
        let package = vy_publish::build(&draft, module_importing(""), Vec::new(), &key).unwrap();
        std::fs::write(dir.join(format!("{name}.vyp")), package.pack().unwrap()).unwrap();
    }
    write_viewer(&dir);
    let site = Site::open(&config(&dir)).unwrap();
    let viewer = |page: &str| {
        let body = String::from_utf8(get(&site, &format!("/webb/{page}"), HTML).body).unwrap();
        (body.contains("/webb/assets/"), body)
    };
    assert!(
        viewer("rum").0,
        "a page that reaches the site's own origin does not run"
    );
    assert!(
        viewer("gast").0,
        "a page that asks who you are does not run as a guest"
    );
    let (runs, body) = viewer("annan");
    assert!(
        !runs && body.contains("en annan sajt"),
        "a page that reaches another site runs"
    );
    let (runs, body) = viewer("brev");
    assert!(
        !runs && body.contains("brev"),
        "a page that sends letters runs"
    );
    let (_, pages) = site.web_view().unwrap();
    assert_eq!(pages, ["docs/intro", "gast", "hello", "rum"]);
}

/// Granskning 0133: a package in `<dir>/webb/` is not taken: its address
/// would be the web view's, so it would be listed and never reached.
#[test]
fn w2_no_package_is_taken_from_the_viewers_directory() {
    let (_, dir) = site();
    std::fs::copy(dir.join("hello.vyp"), dir.join(WEBB_DIR).join("gömd.vyp")).unwrap();
    let site = Site::open(&config(&dir)).unwrap();
    assert!(
        !site.packages().iter().any(|p| p.starts_with("webb/")),
        "{:?}",
        site.packages()
    );
    let front = String::from_utf8(get(&site, "/", HTML).body).unwrap();
    assert!(!front.contains("webb/g"), "the front page lists it");
}

/// W2: "Öppna i webbläsaren" beside "Öppna i VyberWeb", on the front page
/// and on the page's own fallback, for the pages the viewer runs only,
/// and nowhere on a site published without the viewer.
#[test]
fn w2_the_browser_link_only_where_the_viewer_runs_the_page() {
    let (site, dir) = site();
    let front = String::from_utf8(get(&site, "/", HTML).body).unwrap();
    let link = |page: &str| format!("<a href=\"/webb/{page}\">Öppna i webbläsaren</a>");
    assert!(front.contains(&link("hello")));
    assert!(front.contains(&link("docs/intro")));
    assert!(front.contains(&link("kub")));
    assert!(!front.contains(&link("chat")));
    let hello = String::from_utf8(get(&site, "/hello", HTML).body).unwrap();
    assert!(hello.contains(&link("hello")));
    assert!(hello.contains("href=\"vy://vy.example/hello\""));
    let chat = String::from_utf8(get(&site, "/chat", HTML).body).unwrap();
    assert!(!chat.contains("/webb/"));
    // Without the viewer's files: no web view, and no link to one.
    std::fs::remove_dir_all(dir.join(WEBB_DIR)).unwrap();
    let bare = Site::open(&config(&dir)).unwrap();
    assert!(bare.web_view().is_none());
    assert_eq!(get(&bare, "/webb/hello", HTML).status, 404);
    let front = String::from_utf8(get(&bare, "/", HTML).body).unwrap();
    assert!(!front.contains("/webb/"));
}

/// Granskning 0133, fynd 4: what the web view fetches from the site, the
/// package and the key file, and the module and resources by hash, have
/// `Cross-Origin-Resource-Policy: same-origin` too, as the viewer's files
/// do; a page of another site cannot load them into itself.
#[test]
fn w2_packages_and_the_key_file_are_same_origin_resources() {
    let (site, _) = site();
    let package = get(&site, "/hello", vy_manifest::MEDIA_PACKAGE);
    let manifest = get(&site, "/hello", vy_manifest::MEDIA_MANIFEST);
    let key = get(&site, WELL_KNOWN_KEY_PATH, "*/*");
    let decoded = vy_manifest::Manifest::decode(&manifest.body).unwrap();
    let blob = get(
        &site,
        &format!("{BLOB_PREFIX}{}", decoded.module.hash.hex()),
        "*/*",
    );
    for (what, r) in [
        ("package", package),
        ("manifest", manifest),
        ("key file", key),
        ("module", blob),
    ] {
        assert_eq!(r.status, 200, "{what}");
        assert_eq!(r.get("Cross-Origin-Resource-Policy"), Some(CORP), "{what}");
    }
}

/// `plain` as one gzip member of stored (uncompressed) deflate blocks:
/// what `gzip` writes, without a compressor in the tests.
fn gzip_stored(plain: &[u8]) -> Vec<u8> {
    let mut gz = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    let chunks: Vec<&[u8]> = plain.chunks(0xffff).collect();
    for (i, chunk) in chunks.iter().enumerate() {
        gz.push(u8::from(i + 1 == chunks.len()));
        let len = chunk.len() as u16;
        gz.extend_from_slice(&len.to_le_bytes());
        gz.extend_from_slice(&(!len).to_le_bytes());
        gz.extend_from_slice(chunk);
    }
    gz.extend_from_slice(&crate::webb::crc32(plain).to_le_bytes());
    gz.extend_from_slice(&(plain.len() as u32).to_le_bytes());
    gz
}

/// Granskning 0133, fynd 5: a file published with its gzip beside it goes
/// gzipped to a browser that takes gzip, and as it is to one that does
/// not; both answers say they vary by `Accept-Encoding`. A gzip that is
/// not of its file stops the server, as half a viewer does.
#[test]
fn w2_the_files_go_gzipped_to_a_browser_that_takes_it() {
    let (_, dir) = site();
    for (name, _) in WEBB_FILES {
        let plain = std::fs::read(dir.join(WEBB_DIR).join(name)).unwrap();
        std::fs::write(
            dir.join(WEBB_DIR).join(format!("{name}.gz")),
            gzip_stored(&plain),
        )
        .unwrap();
    }
    let site = Site::open(&config(&dir)).unwrap();
    let v = version(&String::from_utf8(get(&site, "/webb/hello", HTML).body).unwrap());
    let url = format!("/webb/assets/{v}/vy-webb.wasm");
    let plain = b"// vy-webb.wasm\n".to_vec();
    let asked = |encoding: Option<&str>| {
        let req = RequestInfo {
            method: "GET".into(),
            url: url.clone(),
            accept: Some("*/*".into()),
            if_none_match: None,
            host: None,
            body: Vec::new(),
            from: None,
        };
        site.reply_encoded(&req, encoding)
    };
    for encoding in [
        Some("gzip"),
        Some("br, gzip;q=0.5"),
        Some("*"),
        Some("x-gzip"),
        Some("gzip, deflate, br, zstd"),
    ] {
        let r = asked(encoding);
        assert_eq!(r.get("Content-Encoding"), Some("gzip"), "{encoding:?}");
        assert_eq!(r.body, gzip_stored(&plain), "{encoding:?}");
        assert_eq!(r.get("Content-Type"), Some("application/wasm"));
        assert_eq!(r.get("Vary"), Some("Accept-Encoding"));
    }
    for encoding in [
        None,
        Some("identity"),
        Some("gzip;q=0"),
        Some("br"),
        Some("*;q=0"),
        Some("gzip;q=0, *"),
    ] {
        let r = asked(encoding);
        assert_eq!(r.get("Content-Encoding"), None, "{encoding:?}");
        assert_eq!(r.body, plain, "{encoding:?}");
        assert_eq!(r.get("Vary"), Some("Accept-Encoding"));
    }
    // Over TCP, from the request's own header.
    {
        use std::io::{Read, Write};
        let handle = start(config(&dir), false).unwrap();
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", handle.port())).unwrap();
        write!(
            stream,
            "GET {url} HTTP/1.1\r\nHost: x\r\nAccept-Encoding: gzip, br\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        let at = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let head = String::from_utf8_lossy(&response[..at]).to_ascii_lowercase();
        assert!(
            head.starts_with("http/1.1 200") && head.contains("content-encoding: gzip"),
            "{head}"
        );
        assert_eq!(response[at..], gzip_stored(&plain)[..]);
        handle.stop();
    }
    // A gzip of something else: the server does not start.
    std::fs::write(
        dir.join(WEBB_DIR).join("viewer.mjs.gz"),
        gzip_stored(b"// old\n"),
    )
    .unwrap();
    let Err(Error::Io(why)) = Site::open(&config(&dir)) else {
        panic!("a site whose viewer.mjs.gz is not viewer.mjs opened");
    };
    assert!(why.contains("viewer.mjs.gz"), "{why}");
}

/// W2: a site with half a viewer does not start: a missing file is an
/// error, not a site that serves a page whose script is not there.
#[test]
fn w2_half_a_viewer_does_not_start() {
    let (_, dir) = site();
    std::fs::remove_file(dir.join(WEBB_DIR).join("vy-webb.wasm")).unwrap();
    let Err(Error::Io(why)) = Site::open(&config(&dir)) else {
        panic!("a site without the core opened");
    };
    assert!(why.contains("vy-webb.wasm"), "{why}");
}

/// W2: the files the server serves are the prototype's own, and
/// `tools/webb_site.sh`, which `tools/publish_site.sh` and a project's own
/// image call, copies each of them.
#[test]
fn w2_the_files_are_the_prototypes() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let copies = std::fs::read_to_string(format!("{root}/tools/webb_site.sh")).unwrap();
    let publish = std::fs::read_to_string(format!("{root}/tools/publish_site.sh")).unwrap();
    assert!(publish.contains("tools/webb_site.sh"));
    for (name, _) in WEBB_FILES {
        assert!(copies.contains(name), "webb_site.sh copies {name}");
        if name != "vy-webb.wasm" {
            let path = match name {
                "LICENSE-SADIE-II.txt" => format!("{root}/crates/vy-audio/LICENSE-SADIE-II"),
                _ => format!("{root}/tools/webb-prov/web/{name}"),
            };
            assert!(Path::new(&path).is_file(), "{path}");
        }
    }
    let worker =
        std::fs::read_to_string(format!("{root}/tools/webb-prov/web/vy-webb.mjs")).unwrap();
    assert!(
        worker.contains("createPolicy('vy-webb'"),
        "the one Trusted Types policy"
    );
}

/// SPEC-7.2.7 (docs/webb/W4.md, step C): the viewer is told the host of
/// the site's ID service, in `<meta name="vy-id">`, only when the site is
/// one: with the operator's web issuer key or one of its own. On a site
/// that is no ID service nothing is said, and the web view runs every page
/// as a guest, without `identity` (SPEC-7.2.3). The same sites, and no
/// other, have the pages where a person logs in (SPEC-7.2.11): with the
/// viewer's policy, never in another page's frame, and never in place of a
/// package of that name.
#[test]
fn spec_7_2_7_the_viewer_is_told_of_pairing_only_with_a_web_issuer() {
    let (dir, _, _) = site_dir();
    write_viewer(&dir);
    let meta = |key: Option<[u8; 32]>, id: bool| -> Option<String> {
        let site = Site::open(&Config {
            webb_issuer_key: key.map(WebbIssuerKey::from_seed),
            ..config(&dir)
        })
        .unwrap();
        site.set_host_name("vy.example".into());
        let data = dir.join(format!("id-{}", u8::from(key.is_some())));
        if id {
            site.open_id(&data).unwrap();
        }
        let body = String::from_utf8(get(&site, "/webb/hello", HTML).body).unwrap();
        assert!(body.contains("/webb/assets/"), "the page runs");
        for (path, title) in [
            ("/logga-in", "Logga in med Vy-ID"),
            ("/konto", "Ditt Vy-ID"),
        ] {
            let page = get(&site, path, HTML);
            assert_eq!(page.status, if id { 200 } else { 404 }, "{path}");
            if id {
                let html = String::from_utf8(page.body.clone()).unwrap();
                assert!(html.contains(title) && html.contains("konto.mjs"));
                assert!(html.contains("<meta name=\"vy-id\" content=\"vy.example\">"));
                let csp = page
                    .headers
                    .iter()
                    .find(|(n, _)| n == "Content-Security-Policy")
                    .map(|(_, v)| v.clone())
                    .unwrap();
                assert!(csp.contains("frame-ancestors 'none'") && !csp.contains("unsafe-inline"));
            }
        }
        let _ = std::fs::remove_dir_all(&data);
        body.split_once("<meta name=\"vy-id\" content=\"")
            .map(|(_, rest)| rest.split('"').next().unwrap().to_string())
    };
    assert_eq!(meta(Some([44; 32]), true).as_deref(), Some("vy.example"));
    assert_eq!(meta(None, true).as_deref(), Some("vy.example"));
    assert_eq!(meta(Some([44; 32]), false), None);
    // A key that is not 64 hex digits is none, and none is ever printed.
    assert!(WebbIssuerKey::from_hex("abc").is_none());
    let key = WebbIssuerKey::from_hex(&"ab".repeat(32)).unwrap();
    assert!(!format!("{key:?}").contains("ab"));
    let _ = std::fs::remove_dir_all(dir);
}
