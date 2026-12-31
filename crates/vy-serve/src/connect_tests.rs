//! From a login in a browser to a page of one's own that any browser opens
//! (`docs/bygg/README.md`, "I webbläsaren" and "En länk och en nyckel";
//! `docs/reviews/hotanalys-lank-och-nyckel.md`).

use crate::mcp::{Headers, AUTHORIZE_PATH, REGISTER_PATH, TOKEN_PATH};
use crate::tests::{config, get, site_dir};
use crate::webb_tests::write_viewer;
use crate::*;
use serde_json::{json, Value};
use std::io::Cursor;
use std::path::PathBuf;
use vy_id::client::{self, Identity, Transport};
use vy_manifest::{Package, SigningKey};

const HOST: &str = "vy.example";
const PASSWORD: &str = "en lång fras om älgar";
const HTML: &str = "text/html";
const CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";
/// RFC 7636's example: the challenge of [`VERIFIER`].
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";

struct Direct<'a>(&'a Site);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = post(self.0, &format!("/_vy/id/{verb}"), body);
        Ok((r.status, r.body))
    }
    fn key_file(&mut self) -> Result<String, String> {
        Ok(String::from_utf8(get(self.0, "/.well-known/vy-id", "*/*").body).unwrap())
    }
}

fn post(site: &Site, url: &str, body: &[u8]) -> Reply {
    site.reply(&RequestInfo {
        method: "POST".into(),
        url: url.into(),
        body: body.to_vec(),
        accept: None,
        host: Some(HOST.into()),
        if_none_match: None,
        from: None,
    })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn text(r: &Reply) -> String {
    String::from_utf8_lossy(&r.body).into_owned()
}

fn header(r: &Reply, name: &str) -> String {
    let found = r.headers.iter().find(|(n, _)| n == name);
    found.map(|(_, v)| v.clone()).unwrap_or_default()
}

/// A site as the image of www.vyber.se starts: no zone in DNS, the viewer,
/// accounts of its own and builds.
fn world() -> (Site, PathBuf, Package) {
    let (dir, package, _) = site_dir();
    write_viewer(&dir);
    let site = open(&dir, &[]);
    (site, dir, package)
}

fn open(dir: &std::path::Path, blocked: &[String]) -> Site {
    let site = Site::open(&config(dir)).unwrap();
    site.set_host_name(HOST.into());
    site.open_id(&dir.join("id-data")).unwrap();
    let sidor = dir.join("sidor");
    site.open_sidor(&sidor, "sidor.vy.example", blocked, &[], u64::MAX)
        .unwrap();
    site.sidor.show_at(format!("https://{HOST}"), true);
    site.bygg.open_for_tests();
    site.open_mcp().unwrap();
    site
}

/// A browser that is logged in.
struct Browser {
    key: SigningKey,
    public: [u8; 32],
    /// The account its page shows; zeros for none in particular.
    on: [u8; 16],
}

impl Browser {
    fn new(seed: u8) -> Browser {
        let key = SigningKey::from_seed(&[seed; 32]);
        let public = key.public().to_bytes();
        let on = [0; 16];
        Browser { key, public, on }
    }

    fn signed(&self, tag: &[u8], before: &[u8], nonce: &[u8]) -> Vec<u8> {
        let body = [&[1u8][..], before, &self.public, nonce].concat();
        let host = [&[HOST.len() as u8][..], HOST.as_bytes()].concat();
        let sig = self.key.sign_bytes(&[tag, &host, &body].concat());
        [&body[..], &sig].concat()
    }

    /// Logged in to `who`'s account, as with a code from VyberWeb.
    fn login(&self, site: &Site, who: &Identity) {
        let nonce = client::challenge(&mut Direct(site)).unwrap();
        let begin = self.signed(vy_id::tag::WEBB_BEGIN, &[], &nonce);
        let r = post(site, "/_vy/id/webb-begin", &begin);
        assert_eq!(r.status, 200, "{}", text(&r));
        let nonce = client::challenge(&mut Direct(site)).unwrap();
        let yes = who.assert(&format!("vy://{HOST}"), &nonce).unwrap();
        let approve = [&[1u8][..], &r.body[1..], &nonce, &yes].concat();
        let r = post(site, "/_vy/id/webb-approve", &approve);
        assert_eq!(r.status, 200, "{}", text(&r));
    }

    fn body(&self, site: &Site, what: u8, named: &[u8], label: &str, now: u64) -> Vec<u8> {
        let mut arg = [0u8; 16];
        arg[..named.len()].copy_from_slice(named);
        let nonce = site.id.at("nonce", &[1], now)[1..89].to_vec();
        let label = [&[label.len() as u8][..], label.as_bytes()].concat();
        let before = [&[what][..], &arg, &label, &self.on].concat();
        self.signed(vy_id::tag::SITE, &before, &nonce)
    }

    fn asks(&self, site: &Site, what: u8, named: &[u8], label: &str, now: u64) -> Reply {
        site.browser_asks("POST", &self.body(site, what, named, label, now), now)
    }

    fn told(&self, site: &Site, what: u8, named: &[u8], label: &str) -> Value {
        let r = self.asks(site, what, named, label, now_ms());
        assert_eq!(r.status, 200, "{}", text(&r));
        serde_json::from_slice(&r.body).unwrap()
    }
}

/// A call's headers with the key of an assistant.
fn by(key: &str) -> Headers {
    Headers {
        authorization: Some(format!("Bearer {key}")),
        ..Headers::default()
    }
}

fn register(site: &Site, name: &str) -> Identity {
    client::register(&mut Direct(site), HOST, name, PASSWORD, now_ms() / 1000).unwrap()
}

/// `package` published as `page` of `who`, signed with `key`: what the site
/// answered.
fn publish(site: &Site, who: &Identity, package: &Package, page: &str, key: &SigningKey) -> Reply {
    let nonce = client::challenge(&mut Direct(site)).unwrap();
    let yes = who.assert(&format!("vy://{HOST}"), &nonce).unwrap();
    let opened = post(
        site,
        "/_vy/sidor/open",
        &[&[1u8][..], &nonce, &yes].concat(),
    );
    assert_eq!(opened.status, 200, "{}", text(&opened));
    let ticket = &opened.body[1..33];
    let made = post(site, "/_vy/sidor/create", &[&[1u8][..], ticket].concat());
    let token = &made.body[1..33];
    let mut package = package.clone();
    package.manifest.sign(key);
    let packed = package.pack().unwrap();
    let body = [&[1u8][..], token, &key.public().to_bytes(), &packed].concat();
    site.sidor
        .upload(page, body.len(), &mut Cursor::new(body), now_ms())
}

/// SPEC-7.2.13: a page somebody publishes opens in any browser, on the site itself,
/// without anything in DNS: in the web view, with whose it is, and with
/// its own files and its own key; and nothing says an address that no
/// client finds.
#[test]
fn spec_7_2_13_a_users_page_opens_in_a_browser_on_the_site() {
    let (site, dir, package) = world();
    let ada = register(&site, "ada_l");
    let key = SigningKey::from_seed(&[9; 32]);
    let r = publish(&site, &ada, &package, "spel", &key);
    assert_eq!(
        (r.status, text(&r).trim_end()),
        (200, "https://vy.example/~ada-l/spel")
    );

    let r = get(&site, "/~ada-l/spel", HTML);
    let html = text(&r);
    assert_eq!(r.status, 200);
    assert!(html.contains("/viewer.mjs") && html.contains("av ada_l"));
    assert_eq!(header(&r, "Content-Security-Policy"), CSP_WEBB);
    // Nothing for the page to know who the user is by, and no address that
    // leads nowhere.
    assert!(!html.contains("vy-id") && !html.contains("vy://"), "{html}");
    let manifest = get(&site, "/~ada-l/spel", vy_manifest::MEDIA_MANIFEST);
    assert_eq!(
        header(&manifest, "Content-Type"),
        vy_manifest::MEDIA_MANIFEST
    );
    let m = vy_manifest::Manifest::decode(&manifest.body).unwrap();
    let blob = format!("/_vy/{}", m.module.hash.hex());
    assert_eq!(get(&site, &format!("/~ada-l{blob}"), "*/*").status, 200);
    let own = text(&get(&site, "/~ada-l/.well-known/vy-key", "*/*"));
    assert!(own.contains(&key.public().to_string()));
    assert!(!text(&get(&site, "/.well-known/vy-key", "*/*")).contains(&key.public().to_string()));

    let to = get(&site, "/~ada-l", HTML);
    assert_eq!(
        (to.status, header(&to, "Location").as_str()),
        (308, "/~ada-l/")
    );
    let all = text(&get(&site, "/~ada-l/", HTML));
    assert!(all.contains("href=\"/~ada-l/spel\"") && !all.contains("vy://"));
    // Nothing of the site's is under the account's place, and nothing of
    // another's.
    for path in [
        "/~ada-l/hello",
        "/~ada-l/../hello",
        "/~bo/",
        "/~bosse/spel",
        "/~",
        "/~/",
        "/~Ada",
        "/~ada-l//evil.example",
    ] {
        assert_eq!(get(&site, path, HTML).status, 404, "{path}");
    }
    // No rooms there: what is under `_vy/` is a file of the page's, by its hash.
    assert_eq!(get(&site, "/~ada-l/_vy/room/x/join", HTML).status, 400);
    assert_eq!(post(&site, "/~ada-l/spel", b"").status, 405);

    // Its text, with where to report it, and the report.
    let r = get(&site, "/~ada-l/spel?om", HTML);
    let om = text(&r);
    assert!(om.contains("Anmäl sidan") && !om.contains("<script"));
    assert!(header(&r, "Content-Security-Policy").contains("form-action 'self'"));
    let r = post(
        &site,
        "/~ada-l/spel?anmal",
        "varfor=Den+l%C3%A5tsas%0Avara+banken".as_bytes(),
    );
    assert_eq!(r.status, 200);
    let kept = std::fs::read_to_string(dir.join("sidor/reports.log")).unwrap();
    assert!(
        kept.ends_with(" ~ada-l/spel: Den låtsas vara banken\n"),
        "{kept}"
    );
    assert_eq!(kept.lines().count(), 1, "one line, whatever it said");
    for _ in 1..60 {
        post(&site, "/~ada-l/spel?anmal", b"varfor=x");
    }
    assert_eq!(post(&site, "/~ada-l/spel?anmal", b"varfor=x").status, 429);
    assert_eq!(post(&site, "/~bo/x?anmal", b"varfor=x").status, 404);

    // Taken down by the site.
    drop(site);
    let site = open(&dir, &["ada_l".to_string()]);
    assert_eq!(get(&site, "/~ada-l/spel", HTML).status, 410);
    assert_eq!(get(&site, "/~ada-l/spel?om", HTML).status, 410);
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// A key made in a browser opens the connector for its account and nothing
/// else; it is made and removed only by a browser logged in there, and
/// made only by one logged in moments ago.
#[test]
fn a_key_is_made_in_the_browser_and_opens_the_connector_alone() {
    let (site, dir, _) = world();
    let (ada, bo) = (register(&site, "ada_l"), register(&site, "bo_ek"));
    let b = Browser::new(21);
    let r = b.asks(&site, 5, &[], "", now_ms());
    assert_eq!(r.status, 410, "nobody is logged in: {}", text(&r));
    b.login(&site, &ada);
    let s = b.told(&site, 5, &[], "");
    assert_eq!(s["link"], "https://vy.example/_vy/mcp");
    assert_eq!(s["mine"], "https://vy.example/~ada-l/");
    assert_eq!(
        (s["name"].as_str(), s["may"].as_bool()),
        (Some("ada_l"), Some(true))
    );

    let key = b.told(&site, 4, &[], "Claude Code")["key"].clone();
    let key = key.as_str().unwrap();
    assert!(key.starts_with("vybk_") && key.len() == 69);
    let now = now_ms();
    let who = site.mcp_who(&by(key), now).unwrap();
    assert_eq!(who.name, "ada_l");
    // A year, and no more.
    let year = 365 * 24 * 3600 * 1000;
    assert!(site.mcp_who(&by(key), now + year - 60_000).is_ok());
    assert!(site.mcp_who(&by(key), now + year + 60_000).is_err());
    // It is no publishing key, and no refresh token.
    let bearer = format!("Bearer {key}");
    assert!(site.sidor.who_by_bearer(Some(&bearer), now).is_err());
    let form = format!("grant_type=refresh_token&refresh_token={key}");
    let r = site.mcp_reply_at("POST", TOKEN_PATH, form.as_bytes(), None, now);
    assert_eq!(r.status, 400);
    // The server keeps no key.
    let kept: String = std::fs::read_dir(dir.join("sidor/accounts"))
        .unwrap()
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("assistants")).ok())
        .collect();
    assert!(!kept.is_empty() && !kept.contains(&key[5..]));

    // Hours later the browser looks and removes, and makes no key.
    let later = now + 3 * 3600 * 1000;
    assert_eq!(b.asks(&site, 4, &[], "till", later).status, 401);
    let s: Value = serde_json::from_slice(&b.asks(&site, 5, &[], "", later).body).unwrap();
    assert_eq!(s["assistants"][0]["client"], "Claude Code");
    assert_eq!(s["assistants"][0]["key"], true);
    let id = s["assistants"][0]["id"].as_str().unwrap();
    let id = vy_manifest::from_hex::<8>(id).unwrap();
    // Nobody removes another account's.
    let other = Browser::new(22);
    other.login(&site, &bo);
    assert_eq!(other.asks(&site, 6, &id, "", now_ms()).status, 404);
    assert!(site.mcp_who(&by(key), now).is_ok());
    assert_eq!(b.asks(&site, 6, &id, "", later).status, 200);
    assert!(site.mcp_who(&by(key), now).is_err());

    // A request is good once, and only as it was signed.
    let body = b.body(&site, 5, &[], "", now);
    assert_eq!(site.browser_asks("POST", &body, now).status, 200);
    assert_eq!(site.browser_asks("POST", &body, now).status, 403);
    let mut changed = b.body(&site, 5, &[], "", now);
    changed[1] = 4;
    assert_eq!(site.browser_asks("POST", &changed, now).status, 403);
    for bad in [&b""[..], &[1], &[1; 40], &[2; 300]] {
        assert_eq!(site.browser_asks("POST", bad, now).status, 400);
    }
    // Names of keys.
    for bad in ["", "  ", "\u{7}", &"x".repeat(41)] {
        assert_eq!(b.asks(&site, 4, &[], bad, now_ms()).status, 400);
    }
    // As many as an account may have.
    for i in 0..SIDOR_MAX_ASSISTANTS {
        let r = b.asks(&site, 4, &[], &format!("nyckel {i}"), now_ms());
        assert_eq!(r.status, 200);
    }
    assert_eq!(b.asks(&site, 4, &[], "en till", now_ms()).status, 409);
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// An assistant is connected in the browser its page was opened in: the
/// person says yes there, and that browser goes back with the code.
#[test]
fn an_assistant_is_approved_in_the_browser() {
    let (site, dir, _) = world();
    let ada = register(&site, "ada_l");
    let b = Browser::new(23);
    b.login(&site, &ada);
    let now = now_ms();
    let r = site.mcp_reply_at(
        "POST",
        REGISTER_PATH,
        json!({"redirect_uris": [CALLBACK]}).to_string().as_bytes(),
        None,
        now,
    );
    let client: Value = serde_json::from_slice(&r.body).unwrap();
    let client = client["client_id"].as_str().unwrap();
    let begins = || {
        let url = format!(
            "{AUTHORIZE_PATH}?response_type=code&client_id={}&redirect_uri={}&code_challenge={CHALLENGE}&code_challenge_method=S256&state=x",
            mcp_form_encode(client),
            mcp_form_encode(CALLBACK)
        );
        let r = site.mcp_reply_at("GET", &url, b"", None, now_ms());
        let to = header(&r, "Location");
        let handle = to.strip_prefix("https://vy.example/logga-in?assistent=");
        vy_manifest::from_hex::<16>(handle.unwrap_or_else(|| panic!("{to}"))).unwrap()
    };
    let handle = begins();
    assert_eq!(
        b.told(&site, 1, &handle, ""),
        json!({"client": "claude.ai", "at": "/api/mcp/auth_callback", "name": "ada_l"})
    );
    // Not by a browser that was logged in long ago.
    let later = now + 11 * 60 * 1000;
    let r = b.asks(&site, 2, &handle, "", later);
    assert_eq!(r.status, 401);

    let to = b.told(&site, 2, &handle, "")["to"].clone();
    let to = to
        .as_str()
        .unwrap()
        .strip_prefix(&format!("{CALLBACK}?"))
        .unwrap();
    let mut back = mcp::form_params(to).unwrap();
    assert_eq!(back["state"], "x");
    assert_eq!(back["iss"], "https://vy.example");
    let code = back.remove("code").unwrap();
    let form = format!(
        "grant_type=authorization_code&code={code}&client_id={}&redirect_uri={}&code_verifier={VERIFIER}",
        mcp_form_encode(client),
        mcp_form_encode(CALLBACK)
    );
    let r = site.mcp_reply_at("POST", TOKEN_PATH, form.as_bytes(), None, now_ms());
    assert_eq!(r.status, 200, "{}", text(&r));
    let tokens: Value = serde_json::from_slice(&r.body).unwrap();
    let h = Headers {
        authorization: Some(format!(
            "Bearer {}",
            tokens["access_token"].as_str().unwrap()
        )),
        ..Headers::default()
    };
    assert_eq!(site.mcp_who(&h, now_ms()).unwrap().name, "ada_l");
    // Once, and it leaves nothing for whoever else has the page's address.
    assert_eq!(b.asks(&site, 2, &handle, "", now_ms()).status, 410);
    let url = format!("{AUTHORIZE_PATH}?request={}", vy_manifest::hex(&handle));
    let waiting = site.mcp_reply_at("GET", &url, b"", None, now_ms());
    assert_eq!(waiting.status, 410);

    // No is no: the assistant is told, and nothing is connected.
    let handle = begins();
    let to = b.told(&site, 3, &handle, "")["to"].clone();
    assert!(to.as_str().unwrap().contains("error=access_denied"));
    assert_eq!(b.asks(&site, 2, &handle, "", now_ms()).status, 410);
    assert_eq!(
        b.told(&site, 5, &[], "")["assistants"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    // Another account's browser that is given the address approves for its
    // own account and is sent on itself; a guest approves nothing.
    let handle = begins();
    let guest = Browser::new(24);
    assert_eq!(guest.asks(&site, 2, &handle, "", now_ms()).status, 410);
    assert_eq!(b.asks(&site, 1, &[7; 16], "", now_ms()).status, 410);
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// The page for it is there where people's pages are shown, and links to
/// it from the front page; and it may write to the clipboard, which no
/// other page of the viewer's may.
#[test]
fn the_page_with_the_link_is_where_pages_are_shown() {
    let (site, dir, _) = world();
    let r = get(&site, "/bygg", HTML);
    assert_eq!(r.status, 200);
    assert!(text(&r).contains("bygg.mjs") && text(&r).contains("Bygg en egen"));
    assert_eq!(header(&r, "Content-Security-Policy"), CSP_WEBB);
    assert!(header(&r, "Permissions-Policy").contains("clipboard-write=(self)"));
    let konto = get(&site, "/konto", HTML);
    assert!(header(&konto, "Permissions-Policy").contains("clipboard-write=()"));
    assert!(text(&get(&site, "/", HTML)).contains("href=\"/bygg\""));
    drop(site);
    // A site that shows none has none of it.
    let site = Site::open(&config(&dir)).unwrap();
    site.set_host_name(HOST.into());
    assert_eq!(get(&site, "/bygg", HTML).status, 404);
    assert_eq!(get(&site, "/~ada-l/spel", HTML).status, 404);
    assert!(!text(&get(&site, "/", HTML)).contains("/bygg"));
    let r = post(&site, BROWSER_PATH, &[1; 200]);
    assert_eq!(r.status, 404);
    let _ = std::fs::remove_dir_all(dir);
}

/// A nonce and what `b`, a browser that is logged in, asserts over it with
/// its web certificate, as `keep` takes one.
fn web_assertion(site: &Site, b: &Browser) -> Vec<u8> {
    let nonce = client::challenge(&mut Direct(site)).unwrap();
    let r = post(
        site,
        "/_vy/id/webb-cert",
        &b.signed(vy_id::tag::WEBB_CERT, &[], &nonce),
    );
    assert_eq!((r.status, r.body[1]), (200, 1), "{}", text(&r));
    let cert = &r.body[2..];
    let nonce = client::challenge(&mut Direct(site)).unwrap();
    let origin = format!("vy://{HOST}");
    // What `vy_id` signs in an assertion (SPEC-G.2.4).
    let message = [
        vy_id::tag::ASSERT,
        &[origin.len() as u8],
        origin.as_bytes(),
        &(nonce.len() as u16).to_le_bytes(),
        &nonce,
        &vy_manifest::Hash::of(cert).0,
    ]
    .concat();
    [
        &nonce[..],
        b"VYA1",
        &(cert.len() as u16).to_le_bytes(),
        cert,
        &b.key.sign_bytes(&message),
    ]
    .concat()
}

/// Granskning 0206, fynd 1: a browser's certificate opens no session for
/// publishing, however lately it logged in, and what the account can
/// publish with is seen in the browser and gone with a new password.
#[test]
fn review_0206_a_browser_makes_no_publishing_key_and_a_new_password_ends_them() {
    let (site, dir, package) = world();
    let ada = register(&site, "ada_l");
    let b = Browser::new(41);
    b.login(&site, &ada);
    let said = web_assertion(&site, &b);
    // It holds: the ID service says who it is.
    let checked = post(&site, "/_vy/id/check", &[&[1u8][..], &said].concat());
    assert_eq!(checked.status, 200, "{}", text(&checked));
    let said = web_assertion(&site, &b);
    let r = post(&site, "/_vy/sidor/open", &[&[1u8][..], &said].concat());
    assert_eq!(r.status, 403, "{}", text(&r));

    // One made in VyberWeb is seen in the browser, and removed there.
    let key = SigningKey::from_seed(&[42; 32]);
    assert_eq!(publish(&site, &ada, &package, "spel", &key).status, 200);
    let state = b.told(&site, 5, &[], "");
    let keys = state["keys"].as_array().unwrap();
    assert_eq!(keys.len(), 1, "{state}");
    let id = vy_manifest::from_hex::<8>(keys[0]["id"].as_str().unwrap()).unwrap();
    let other = Browser::new(43);
    other.login(&site, &register(&site, "bo_ek"));
    assert_eq!(other.asks(&site, 8, &id, "", now_ms()).status, 404);
    assert!(b.told(&site, 8, &id, "")["keys"]
        .as_array()
        .unwrap()
        .is_empty());

    // A page is removed only by whoever showed who they are moments ago.
    let later = now_ms() + 3 * 3600 * 1000;
    assert_eq!(b.asks(&site, 7, &[], "spel", later).status, 401);

    // A session, a publishing key and an assistant's key, and a new password.
    let session = |site: &Site| {
        let nonce = client::challenge(&mut Direct(site)).unwrap();
        let yes = ada.assert(&format!("vy://{HOST}"), &nonce).unwrap();
        let r = post(
            site,
            "/_vy/sidor/open",
            &[&[1u8][..], &nonce, &yes].concat(),
        );
        assert_eq!(r.status, 200, "{}", text(&r));
        r.body[1..33].to_vec()
    };
    let ticket = session(&site);
    let verb = |site: &Site, verb: &str, ticket: &[u8]| {
        let body = [&[1u8][..], ticket].concat();
        post(site, &format!("/_vy/sidor/{verb}"), &body)
    };
    let made = verb(&site, "create", &ticket);
    assert_eq!(made.status, 200);
    let token = crate::token_text(&made.body[1..33].try_into().unwrap());
    let bearer = format!("Bearer {token}");
    assert!(site.sidor.who_by_bearer(Some(&bearer), now_ms()).is_ok());
    let vybk = b.told(&site, 4, &[], "nyckel")["key"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(site.mcp_who(&by(&vybk), now_ms()).is_ok());
    let gone = |site: &Site| {
        assert!(site.sidor.who_by_bearer(Some(&bearer), now_ms()).is_err());
        assert!(site.mcp_who(&by(&vybk), now_ms()).is_err());
    };
    client::change_password(&mut Direct(&site), &ada, "en annan lång fras om älgar").unwrap();
    gone(&site);
    assert_ne!(verb(&site, "state", &ticket).status, 200);
    // And after a restart.
    drop(site);
    let site = open(&dir, &[]);
    gone(&site);
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0206, fynd 2: a page that shows one account does nothing with
/// another's that has logged in in the same browser since.
#[test]
fn review_0206_a_page_of_one_account_does_nothing_with_another_s() {
    let (site, dir, _) = world();
    let (ada, bo) = (register(&site, "ada_l"), register(&site, "bo_ek"));
    let mut b = Browser::new(44);
    b.login(&site, &bo);
    b.on = bo.who().uid;
    assert_eq!(b.told(&site, 5, &[], "")["name"], "bo_ek");
    b.on = ada.who().uid;
    for what in [4, 5, 6, 7, 8] {
        let r = b.asks(&site, what, &[], "nyckel", now_ms());
        assert_eq!(r.status, 412, "{what}: {}", text(&r));
    }
    b.on = [0; 16];
    let s = b.told(&site, 5, &[], "");
    assert!(s["assistants"].as_array().unwrap().is_empty());
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0206, fynd 5: one address, or one page, does not use up what
/// everybody may report in an hour.
#[test]
fn review_0206_one_visitor_does_not_close_the_reports() {
    let (site, dir, package) = world();
    let ada = register(&site, "ada_l");
    let key = SigningKey::from_seed(&[45; 32]);
    for page in ["spel", "annat"] {
        assert_eq!(publish(&site, &ada, &package, page, &key).status, 200);
    }
    let now = now_ms();
    let from = |n: u8| Some(std::net::IpAddr::from([10, 0, 0, n]));
    let report = |page: &str, n: u8, now: u64| {
        let r = site.sidor.report("ada-l", page, "elak", from(n), now);
        (r.status, text(&r))
    };
    let mut told = 0;
    for _ in 0..40 {
        told += usize::from(report("spel", 1, now).0 == 200);
    }
    assert_eq!(told, 5, "one address");
    assert_eq!(report("annat", 1, now).0, 429);
    assert_eq!(report("annat", 2, now).0, 200, "another one");
    // A page many report is known: they are thanked, and it is written 20 times.
    for n in 3..60 {
        assert_eq!(report("spel", n, now).0, 200);
    }
    let kept = std::fs::read_to_string(dir.join("sidor/reports.log")).unwrap();
    assert_eq!(kept.matches("~ada-l/spel").count(), 20);
    assert_eq!(kept.matches("~ada-l/annat").count(), 1);
    assert_eq!(report("annat", 1, now + 3_600_001).0, 200, "an hour later");
    // A full file is kept, and the next one begun.
    let full = "x".repeat(1 << 20);
    std::fs::write(dir.join("sidor/reports.log"), &full).unwrap();
    assert_eq!(report("annat", 70, now + 3_600_001).0, 200);
    let kept = std::fs::read_to_string(dir.join("sidor/reports.log")).unwrap();
    assert_eq!(kept.lines().count(), 1);
    assert_eq!(
        std::fs::read_to_string(dir.join("sidor/reports.old.log")).unwrap(),
        full
    );
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0206, fynd 6: a server that died between an account's removal
/// and that of its pages finishes it when it starts, and an account whose
/// number the ID service has never given is left as it is.
#[test]
fn review_0206_what_a_removed_account_had_is_gone_after_a_restart() {
    let (site, dir, package) = world();
    let (ada, bo) = (register(&site, "ada_l"), register(&site, "bo_ek"));
    let key = SigningKey::from_seed(&[46; 32]);
    for who in [&ada, &bo] {
        assert_eq!(publish(&site, who, &package, "spel", &key).status, 200);
    }
    let b = Browser::new(47);
    b.login(&site, &ada);
    let vybk = b.told(&site, 4, &[], "nyckel")["key"]
        .as_str()
        .unwrap()
        .to_string();
    let accounts = dir.join("sidor/accounts");
    let of = |who: &Identity| accounts.join(vy_manifest::hex(&who.who().uid));
    // As it was before the removal, put back after it.
    let aside = dir.join("aside");
    let copy = |from: &std::path::Path, to: &std::path::Path| {
        assert!(std::process::Command::new("cp")
            .arg("-r")
            .args([from, to])
            .status()
            .unwrap()
            .success());
    };
    copy(&of(&ada), &aside);
    client::delete(&mut Direct(&site), &ada).unwrap();
    assert!(!of(&ada).exists());
    drop(site);
    copy(&aside, &of(&ada));
    let stranger = accounts.join("ab".repeat(16));
    copy(&aside, &stranger);
    std::fs::remove_file(stranger.join("assistants")).unwrap();
    let site = open(&dir, &[]);
    assert!(!of(&ada).exists(), "the removed account's pages are back");
    assert!(site.mcp_who(&by(&vybk), now_ms()).is_err());
    assert!(of(&bo).exists() && stranger.exists());
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0206, fynd 18: a line of the accounts' file that cannot be
/// read is not a removed account: what the person has published stays, the
/// line is written back as it stood, and once it can be read again the
/// account is as it was.
#[test]
fn review_0206_an_account_that_cannot_be_read_keeps_its_pages() {
    let (site, dir, package) = world();
    let ada = register(&site, "ada_l");
    let key = SigningKey::from_seed(&[48; 32]);
    assert_eq!(publish(&site, &ada, &package, "spel", &key).status, 200);
    drop(site);
    let file = dir.join("id-data").join(vy_id::service::ACCOUNTS_FILE);
    let whole = std::fs::read_to_string(&file).unwrap();
    // A field more, as a later version might write.
    let later = whole.replace('\n', "\tnytt\n");
    std::fs::write(&file, &later).unwrap();
    let site = open(&dir, &[]);
    let pages = dir
        .join("sidor/accounts")
        .join(vy_manifest::hex(&ada.who().uid));
    assert!(pages.join("pages/spel.vyp").exists());
    let word = client::login(&mut Direct(&site), HOST, "ada_l", PASSWORD, now_ms() / 1000);
    assert!(word.is_err(), "it opens for nobody");
    // Whatever has the file written anew.
    let bo = register(&site, "bo_ek");
    client::change_password(&mut Direct(&site), &bo, "en annan lång fras om älgar").unwrap();
    let now = std::fs::read_to_string(&file).unwrap();
    assert!(now.contains(later.trim_end()), "{}", now.len());
    drop(site);
    std::fs::write(&file, now.replace("\tnytt", "")).unwrap();
    let site = open(&dir, &[]);
    assert!(pages.join("pages/spel.vyp").exists());
    client::login(&mut Direct(&site), HOST, "ada_l", PASSWORD, now_ms() / 1000).unwrap();
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// Granskning 0206, fynd 19: a password changed while the site's files
/// could not be written says so, and the second change writes them.
#[test]
fn review_0206_the_second_new_password_writes_what_the_first_could_not() {
    let (site, dir, _) = world();
    let ada = register(&site, "ada_l");
    let b = Browser::new(49);
    b.login(&site, &ada);
    let key = b.told(&site, 4, &[], "nyckel")["key"]
        .as_str()
        .unwrap()
        .to_string();
    let uid = ada.who().uid;
    let account = dir.join("sidor/accounts").join(vy_manifest::hex(&uid));
    // What a file is written through is a directory; and the file cannot
    // be removed either, for it is one.
    let (file, aside) = (account.join("assistants"), dir.join("aside"));
    std::fs::rename(&file, &aside).unwrap();
    std::fs::create_dir_all(file.join("x")).unwrap();
    assert!(!site.sidor.new_password(&uid));
    assert!(site.mcp_who(&by(&key), now_ms()).is_err(), "out at once");
    std::fs::remove_dir_all(&file).unwrap();
    std::fs::rename(&aside, &file).unwrap();
    assert!(site.sidor.new_password(&uid));
    drop(site);
    let site = open(&dir, &[]);
    assert!(
        site.mcp_who(&by(&key), now_ms()).is_err(),
        "and after a restart"
    );
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// What a passkey made for this site says to `challenge`, and its public
/// half as a request has it (SPEC-7.2.11).
struct Passkey(ring::signature::EcdsaKeyPair);

impl Passkey {
    fn new() -> Passkey {
        use ring::signature::{EcdsaKeyPair, ECDSA_P256_SHA256_ASN1_SIGNING as ALG};
        let rng = ring::rand::SystemRandom::new();
        let made = EcdsaKeyPair::generate_pkcs8(&ALG, &rng).unwrap();
        Passkey(EcdsaKeyPair::from_pkcs8(&ALG, made.as_ref(), &rng).unwrap())
    }

    fn public(&self) -> Vec<u8> {
        use ring::signature::KeyPair;
        let key = self.0.public_key().as_ref();
        [&b16(b"nyckel")[..], &[1], &b16(key), &b16(&[])].concat()
    }

    fn answer(&self, challenge: &[u8]) -> Vec<u8> {
        let hash = |b: &[u8]| vy_manifest::Hash::of(b).0;
        // Somebody was there and was known; it does not count.
        let said = [&hash(HOST.as_bytes())[..], &[0b101], &[0; 4]].concat();
        let asked = format!(
            r#"{{"type":"webauthn.get","challenge":"{}","origin":"https://{HOST}","crossOrigin":false}}"#,
            crate::mcp::b64url(challenge)
        );
        let message = [&said[..], &hash(asked.as_bytes())].concat();
        let rng = ring::rand::SystemRandom::new();
        let sig = self.0.sign(&rng, &message).unwrap();
        [&b"nyckel"[..], &said, asked.as_bytes(), sig.as_ref()]
            .iter()
            .flat_map(|b| b16(b))
            .collect()
    }
}

fn b16(bytes: &[u8]) -> Vec<u8> {
    [&(bytes.len() as u16).to_le_bytes()[..], bytes].concat()
}

/// SPEC-7.2.14: an account made in VyberWeb gets another password there
/// with a code from a browser whose passkey is a day old, and what the old
/// one had opened on the site is out, as after any new password.
#[test]
fn spec_7_2_14_a_password_replaced_with_a_code_ends_what_the_old_one_opened() {
    let (site, dir, _) = world();
    let ada = register(&site, "ada_l");
    let b = Browser::new(51);
    b.login(&site, &ada);
    let key = b.told(&site, 4, &[], "nyckel")["key"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(site.mcp_who(&by(&key), now_ms()).is_ok());
    let uid = ada.who().uid;
    // A passkey today, and a login with it a day from now.
    let ask = |verb: &str, tag: &[u8], before: &[u8], now: u64| {
        let nonce = site.id.at("nonce", &[1], now)[1..89].to_vec();
        site.id.at(verb, &b.signed(tag, before, &nonce), now)
    };
    let passkey = Passkey::new();
    let now = now_ms();
    let added = [&passkey.public()[..], &uid].concat();
    assert_eq!(ask("pk-add", vy_id::tag::PK_ADD, &added, now)[0], 1);
    let later = now + 24 * 3600 * 1000 + 1_000;
    let nonce = site.id.at("nonce", &[1], later)[1..89].to_vec();
    let answer = passkey.answer(&[&nonce[..], &b.public].concat());
    let host = [&[HOST.len() as u8][..], HOST.as_bytes()].concat();
    let mut login = [&[1u8][..], &uid, &b.public, &answer, &nonce].concat();
    let sig = b
        .key
        .sign_bytes(&[vy_id::tag::PK_LOGIN, &host, &login].concat());
    login.extend(sig);
    assert_eq!(site.id.at("pk-login", &login, later), [1]);
    let code = ask("pk-code", vy_id::tag::PK_CODE, &uid, later);
    assert_eq!(code[0], 1, "{}", String::from_utf8_lossy(&code));
    let name = format!("ada_l+{}", String::from_utf8_lossy(&code[1..]));
    let word = "en annan lång fras om älgar";
    let new = client::register(&mut Direct(&site), HOST, &name, word, now_ms() / 1000).unwrap();
    assert_eq!(new.who().uid, uid);
    assert!(site.mcp_who(&by(&key), now_ms()).is_err());
    let nonce = client::challenge(&mut Direct(&site)).unwrap();
    let old = ada.assert(&format!("vy://{HOST}"), &nonce).unwrap();
    let r = post(
        &site,
        "/_vy/sidor/open",
        &[&[1u8][..], &nonce, &old].concat(),
    );
    assert_eq!(r.status, 403, "the old identity publishes");
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}

/// The register of every page there has been (`docs/registret/README.md`):
/// the owner sees it and nobody else, it has what was built, published,
/// removed and written in, and it outlives the server.
#[test]
fn the_owner_sees_every_page_there_has_been() {
    let (site, dir, package) = world();
    let (ada, bo) = (register(&site, "ada_l"), register(&site, "bosse"));
    let (owner, other) = (Browser::new(61), Browser::new(62));
    owner.login(&site, &ada);
    other.login(&site, &bo);
    // No owner is named: there is no page, and nobody is told anything.
    assert_eq!(get(&site, "/alla", HTML).status, 404);
    assert_eq!(owner.asks(&site, 9, &[], "", now_ms()).status, 404);
    site.sidor.set_owners(&["ada_l".into()]);
    assert_eq!(get(&site, "/alla", HTML).status, 200);
    assert_eq!(owner.told(&site, 5, &[], "")["owner"], true);
    assert_eq!(other.told(&site, 5, &[], "")["owner"], false);
    for what in [9, 10, 11] {
        assert_eq!(
            other
                .asks(&site, what, &[], "vy://a.example/x", now_ms())
                .status,
            404
        );
    }

    let key = SigningKey::from_seed(&[9; 32]);
    assert_eq!(publish(&site, &bo, &package, "spel", &key).status, 200);
    let all = owner.told(&site, 9, &[], "");
    let line = |all: &Value, at: &str| -> Option<Value> {
        let pages = all["pages"].as_array().unwrap();
        pages.iter().find(|p| p["at"] == at).cloned()
    };
    let spel = line(&all, "~bosse/spel").unwrap();
    assert_eq!(
        (&spel["how"], &spel["who"]),
        (&json!("utlagd"), &json!("bosse"))
    );
    assert_eq!((&spel["gone"], &spel["times"]), (&json!(false), &json!(1)));
    assert!(
        spel["open"].as_str().unwrap().ends_with("/~bosse/spel"),
        "{spel}"
    );

    // One on another server is written in, and struck out.
    let r = owner.asks(&site, 10, &[], "ingen adress", now_ms());
    assert_eq!(r.status, 400);
    let said = "https://spel.example/webb/natt Natten";
    let all = owner.told(&site, 10, &[], said);
    let natt = line(&all, "spel.example/natt").unwrap();
    assert_eq!(
        (&natt["title"], &natt["how"]),
        (&json!("Natten"), &json!("annanstans"))
    );
    assert_eq!(natt["open"], "https://spel.example/webb/natt");
    assert_eq!(
        owner.asks(&site, 11, &[], "~bosse/spel", now_ms()).status,
        404
    );
    let all = owner.told(&site, 11, &[], "spel.example/natt");
    assert!(line(&all, "spel.example/natt").is_none());

    // Removed, its line says so, and so it does after a new start.
    assert_eq!(other.asks(&site, 7, &[], "spel", now_ms()).status, 200);
    let gone = line(&owner.told(&site, 9, &[], ""), "~bosse/spel").unwrap();
    assert_eq!((&gone["gone"], &gone["open"]), (&json!(true), &Value::Null));
    drop(site);
    let site = open(&dir, &[]);
    site.sidor.set_owners(&["ada_l".into()]);
    assert_eq!(
        line(&owner.told(&site, 9, &[], ""), "~bosse/spel").unwrap(),
        gone
    );
    drop(site);
    let _ = std::fs::remove_dir_all(dir);
}
