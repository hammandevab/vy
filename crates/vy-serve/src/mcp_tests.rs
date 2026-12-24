//! The connector for assistants (`mcp.rs`, `docs/bygg/README.md`, steg 3)
//! where time is what is tried: a code's ten minutes, an authorization
//! code's two, an access token's hour, a replaced refresh token's minute;
//! and the limits and the protocol's edges. End to end over HTTP it is
//! `tests/mcp.rs`.

use crate::mcp::{Headers, AUTHORIZE_PATH, CALLS_PER_ACCOUNT, REGISTER_PATH, TOKEN_PATH};
use crate::sidor::Who;
use crate::tests::{config, site_dir};
use crate::{Reply, RequestInfo, Site};
use serde_json::{json, Value};
use std::net::IpAddr;
use std::path::PathBuf;
use vy_id::client::{self, Identity, Transport};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";
const ZONE: &str = "sidor.vy.example";
const CALLBACK: &str = "https://claude.ai/api/mcp/auth_callback";

struct Direct<'a>(&'a Site);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = self.0.reply(&RequestInfo {
            method: "POST".into(),
            url: format!("{}{verb}", vy_id::PREFIX),
            accept: None,
            if_none_match: None,
            host: Some(HOST.into()),
            body: body.to_vec(),
            from: None,
        });
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = self.0.reply(&RequestInfo {
            method: "GET".into(),
            url: vy_id::WELL_KNOWN.into(),
            accept: None,
            if_none_match: None,
            host: Some(HOST.into()),
            body: Vec::new(),
            from: None,
        });
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

/// A site that is an ID service with users' pages and builds (that are
/// queued and never sent), and so the connector.
struct World {
    site: Site,
    dir: PathBuf,
}

impl World {
    fn new() -> World {
        let (dir, _, _) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        site.set_host_name(HOST.into());
        site.open_id(&dir.join("id-data")).unwrap();
        site.open_sidor(&dir.join("sidor"), ZONE, &[], &[], u64::MAX)
            .unwrap();
        site.bygg.open_for_tests();
        site.open_mcp().unwrap();
        World { site, dir }
    }

    fn done(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    fn who(&self, name: &str) -> (Identity, Who) {
        let id = client::register(
            &mut Direct(&self.site),
            HOST,
            name,
            PASSWORD,
            now_ms() / 1000,
        )
        .unwrap();
        let who = Who {
            uid: id.who().uid,
            name: name.into(),
        };
        (id, who)
    }

    fn client(&self) -> String {
        let r = self.site.mcp_reply_at(
            "POST",
            REGISTER_PATH,
            json!({"redirect_uris": [CALLBACK]}).to_string().as_bytes(),
            None,
            now_ms(),
        );
        assert_eq!(r.status, 201);
        json_of(&r)["client_id"].as_str().unwrap().to_string()
    }

    /// The client's request, from `from` at `at`: where its page is.
    fn authorize(&self, client: &str, from: Option<IpAddr>, at: u64) -> Reply {
        let url = format!(
            "{AUTHORIZE_PATH}?response_type=code&client_id={}&redirect_uri={}&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256&state=x",
            crate::mcp::form_encode(client),
            crate::mcp::form_encode(CALLBACK)
        );
        self.site.mcp_reply_at("GET", &url, b"", from, at)
    }

    fn rpc(&self, who: &Who, h: &Headers, body: Value) -> Reply {
        self.site.rpc(who, h, body.to_string().as_bytes(), now_ms())
    }
}

fn json_of(r: &Reply) -> Value {
    serde_json::from_slice(&r.body)
        .unwrap_or_else(|_| panic!("{}", String::from_utf8_lossy(&r.body)))
}

fn page_of(r: &Reply) -> String {
    r.get("Location")
        .unwrap()
        .strip_prefix("https://vy.example")
        .unwrap()
        .to_string()
}

/// Where the link on an approved request's page goes.
fn link_of(r: &Reply) -> String {
    let said = String::from_utf8(r.body.clone()).unwrap();
    let from = said.split("<a rel=\"noreferrer\" href=\"").nth(1).unwrap();
    from.split('"').next().unwrap().replace("&amp;", "&")
}

/// A code waits ten minutes for the person, and then the page says so
/// and sends nobody anywhere; an authorization code holds ten minutes too,
/// from when the page has its link.
#[test]
fn a_code_waits_ten_minutes_and_so_does_an_authorization_code() {
    let w = World::new();
    let client = w.client();
    let t0 = now_ms();
    let r = w.authorize(&client, None, t0);
    assert_eq!(r.status, 303);
    let page = page_of(&r);
    let shown = w.site.mcp_reply_at(
        "GET",
        &page,
        b"",
        None,
        t0 + crate::mcp::oauth::PENDING_MS - 1,
    );
    assert_eq!(shown.status, 200);
    let over = w
        .site
        .mcp_reply_at("GET", &page, b"", None, t0 + crate::mcp::oauth::PENDING_MS);
    assert_eq!(over.status, 410);
    assert_eq!(over.get("Location"), None);

    // Approved now: a link to the client, and nobody is sent there
    // (granskning 0188, fynd 1). Its authorization code is over in ten
    // minutes.
    let (_, who) = w.who("ada");
    let r = w.authorize(&client, None, now_ms());
    let page = page_of(&r);
    let html =
        String::from_utf8(w.site.mcp_reply_at("GET", &page, b"", None, now_ms()).body).unwrap();
    let code = html
        .split("<p class=\"code\">")
        .nth(1)
        .unwrap()
        .split("</p>")
        .next()
        .unwrap()
        .replace(' ', "");
    let id = w
        .site
        .sidor
        .assistant_begin(&who, "claude.ai", &client, now_ms())
        .unwrap();
    assert!(w
        .site
        .mcp
        .inner()
        .approve(code.as_bytes(), who.clone(), id, now_ms()));
    let back = w.site.mcp_reply_at("GET", &page, b"", None, now_ms());
    assert_eq!((back.status, back.get("Location")), (200, None));
    let location = link_of(&back);
    assert!(location.starts_with(&format!("{CALLBACK}?code=vyac_")));
    assert!(location.contains("&iss=https%3A%2F%2Fvy.example"));
    let auth_code = location
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap();
    let form = format!(
        "grant_type=authorization_code&code={auth_code}&code_verifier=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
    );
    let late = w.site.mcp_reply_at(
        "POST",
        TOKEN_PATH,
        form.as_bytes(),
        None,
        now_ms() + crate::mcp::oauth::AUTH_CODE_LINK_MS,
    );
    assert_eq!(late.status, 400);
    assert_eq!(json_of(&late)["error"], "invalid_grant");
    w.done();
}

/// An access token holds an hour; a replaced refresh token is taken once
/// more within a minute, and after it ends the assistant.
#[test]
fn the_hour_of_an_access_token_and_the_minute_of_a_replaced_refresh_token() {
    let w = World::new();
    let (_, who) = w.who("ada");
    let sidor = &w.site.sidor;
    let now = now_ms();
    let id = sidor.assistant_begin(&who, "claude.ai", "c", now).unwrap();
    let t = sidor.assistant_tokens(&who.uid, &id, "c", now).unwrap();
    assert!(
        sidor.assistant_tokens(&who.uid, &id, "c", now).is_none(),
        "first tokens once"
    );
    let bearer = format!("Bearer {}", t.access);
    assert!(sidor.who_by_assistant(Some(&bearer), now).is_ok());
    assert!(sidor
        .who_by_assistant(Some(&bearer), now + crate::sidor::assistants::ACCESS_MS)
        .is_err());
    // Another client's refresh is refused, and changes nothing.
    assert!(sidor.assistant_refresh(&t.refresh, Some("d"), now).is_err());
    let t2 = sidor.assistant_refresh(&t.refresh, Some("c"), now).unwrap();
    // A minute on, the replaced one ends the assistant.
    sidor.assistants_age(&who.uid, crate::sidor::assistants::GRACE_MS);
    assert!(sidor.assistant_refresh(&t.refresh, None, now).is_err());
    assert!(sidor.assistants_of(&who.uid, now).is_empty());
    assert!(sidor.assistant_refresh(&t2.refresh, None, now).is_err());
    w.done();
}

/// Granskning 0151, fynd 2: one who has stolen a refresh token and sends it
/// within its minute gets tokens, but so has the owner, and whoever of them
/// sends the token the other's took the place of ends the assistant: also
/// when the thief has gone on for several rounds.
#[test]
fn a_stolen_refresh_token_ends_the_assistant_within_its_minute_too() {
    for rounds in [0, 3] {
        let w = World::new();
        let (_, who) = w.who("ada");
        let sidor = &w.site.sidor;
        let now = now_ms();
        let id = sidor.assistant_begin(&who, "claude.ai", "c", now).unwrap();
        let t = sidor.assistant_tokens(&who.uid, &id, "c", now).unwrap();
        let owners = sidor.assistant_refresh(&t.refresh, Some("c"), now).unwrap();
        let mut thiefs = sidor.assistant_refresh(&t.refresh, None, now).unwrap();
        for _ in 0..rounds {
            // It loses an answer on purpose, for the owner's to be forgotten.
            sidor.assistant_refresh(&thiefs.refresh, None, now).unwrap();
            thiefs = sidor.assistant_refresh(&thiefs.refresh, None, now).unwrap();
        }
        assert!(sidor
            .assistant_refresh(&owners.refresh, Some("c"), now)
            .is_err());
        assert!(sidor.assistants_of(&who.uid, now).is_empty(), "{rounds}");
        assert!(sidor.assistant_refresh(&thiefs.refresh, None, now).is_err());
        let bearer = format!("Bearer {}", thiefs.access);
        assert!(sidor.who_by_assistant(Some(&bearer), now).is_err());
        w.done();
    }
}

/// An approved assistant that never gets its tokens is forgotten after a
/// quarter of an hour, and counts no longer against the five.
#[test]
fn an_unclaimed_assistant_is_forgotten() {
    let w = World::new();
    let (_, who) = w.who("ada");
    let sidor = &w.site.sidor;
    let now = now_ms();
    for _ in 0..crate::sidor::MAX_ASSISTANTS {
        sidor.assistant_begin(&who, "claude.ai", "c", now).unwrap();
    }
    assert_eq!(
        sidor
            .assistant_begin(&who, "claude.ai", "c", now)
            .unwrap_err()
            .status,
        409
    );
    let later = now + crate::sidor::assistants::UNCLAIMED_MS;
    assert!(sidor.assistants_of(&who.uid, later).is_empty());
    assert!(sidor.assistant_begin(&who, "claude.ai", "c", later).is_ok());
    w.done();
}

/// At most eight requests wait from one network, and the others' are
/// theirs.
#[test]
fn requests_from_one_network_are_few() {
    let w = World::new();
    let client = w.client();
    let a: IpAddr = "2001:db8:1:2::1".parse().unwrap();
    let a2: IpAddr = "2001:db8:1:2::2".parse().unwrap();
    let b: IpAddr = "192.0.2.7".parse().unwrap();
    for k in 0..crate::mcp::oauth::PENDING_PER_ADDRESS {
        let from = if k % 2 == 0 { a } else { a2 };
        assert_eq!(w.authorize(&client, Some(from), now_ms()).status, 303);
    }
    let full = w.authorize(&client, Some(a), now_ms());
    assert_eq!((full.status, full.get("Location")), (503, None));
    assert!(String::from_utf8_lossy(&full.body).contains("error=temporarily_unavailable"));
    assert_eq!(w.authorize(&client, Some(b), now_ms()).status, 303);
    assert_eq!(
        w.site.mcp_pending(),
        crate::mcp::oauth::PENDING_PER_ADDRESS + 1
    );
    w.done();
}

/// An account has at most four calls under way; the fifth waits.
#[test]
fn calls_at_once() {
    let w = World::new();
    let held: Vec<_> = (0..CALLS_PER_ACCOUNT)
        .map(|_| w.site.mcp.call_begins([1; 16], 100).unwrap())
        .collect();
    assert_eq!(
        w.site.mcp.call_begins([1; 16], 100).err().unwrap().status,
        429
    );
    assert!(w.site.mcp.call_begins([2; 16], 100).is_ok());
    drop(held);
    assert!(w.site.mcp.call_begins([1; 16], 100).is_ok());
    w.done();
}

/// Granskning 0151, fynd 3: a call with a build's files is one of an
/// account's own and one of four in all, and a body of nothing but zeros is
/// refused before it is read.
#[test]
fn a_large_call_is_one_of_few_and_holds_few_values() {
    use crate::mcp::{LARGE_AT_ONCE, LARGE_BODY, MAX_VALUES};
    let w = World::new();
    let begins = |who: u8, n: usize| w.site.mcp.call_begins([who; 16], n);
    let one = begins(1, LARGE_BODY + 1).unwrap();
    assert_eq!(begins(1, LARGE_BODY + 1).err().unwrap().status, 429);
    assert!(begins(1, LARGE_BODY).is_ok(), "a small one beside it");
    let more: Vec<_> = (2..=LARGE_AT_ONCE as u8)
        .map(|k| begins(k, LARGE_BODY + 1).unwrap())
        .collect();
    assert_eq!(begins(99, LARGE_BODY + 1).err().unwrap().status, 503);
    assert!(begins(99, LARGE_BODY).is_ok());
    drop(one);
    assert!(begins(1, LARGE_BODY + 1).is_ok());
    drop(more);
    let who = Who {
        uid: [1; 16],
        name: "ada".into(),
    };
    let call = |zeros: usize, text: &str| {
        let body = format!(
            r#"{{"jsonrpc":"2.0","id":1,"method":"ping","params":{{"a":[0{}],"b":"{text}"}}}}"#,
            ",0".repeat(zeros)
        );
        let r = w
            .site
            .rpc(&who, &Headers::default(), body.as_bytes(), now_ms());
        (r.status, json_of(&r)["error"]["message"].to_string())
    };
    let (status, said) = call(MAX_VALUES, "");
    assert_eq!(status, 400);
    assert!(said.contains("too many values"), "{said}");
    // What is inside a string is one value, whatever it looks like.
    let text = r#"[{,:\\\""#.repeat(MAX_VALUES);
    assert_eq!(call(10, &text).0, 200);
    w.done();
}

/// JSON-RPC at its edges, in both eras.
#[test]
fn the_protocols_edges() {
    let w = World::new();
    let who = Who {
        uid: [1; 16],
        name: "ada".into(),
    };
    let legacy = Headers::default();
    let parse = w.site.rpc(&who, &legacy, b"{", now_ms());
    assert_eq!(
        (parse.status, json_of(&parse)["error"]["code"].as_i64()),
        (400, Some(-32700))
    );
    let batch = w.rpc(
        &who,
        &legacy,
        json!([{"jsonrpc": "2.0", "id": 1, "method": "ping"}]),
    );
    assert_eq!(batch.status, 400);
    let note = w.rpc(
        &who,
        &legacy,
        json!({"jsonrpc": "2.0", "method": "notifications/cancelled"}),
    );
    assert_eq!((note.status, note.body.len()), (202, 0));
    let missing = w.rpc(
        &who,
        &legacy,
        json!({"jsonrpc": "2.0", "id": 1, "method": "resources/list"}),
    );
    assert_eq!(
        (missing.status, json_of(&missing)["error"]["code"].as_i64()),
        (200, Some(-32601))
    );
    let tool = w.rpc(
        &who,
        &legacy,
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "rm_rf"}}),
    );
    assert_eq!(json_of(&tool)["error"]["code"], -32602);
    let old = Headers {
        protocol_version: Some("2024-11-05".into()),
        ..Headers::default()
    };
    assert_eq!(
        w.rpc(
            &who,
            &old,
            json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})
        )
        .status,
        400
    );
    let said_modern = Headers {
        protocol_version: Some("2026-07-28".into()),
        ..Headers::default()
    };
    let r = w.rpc(
        &who,
        &said_modern,
        json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
    );
    assert_eq!(
        (r.status, json_of(&r)["error"]["code"].as_i64()),
        (400, Some(-32020))
    );
    // A modern client: no ping, and a method there is none of is a 404.
    let modern = Headers {
        protocol_version: Some("2026-07-28".into()),
        method: Some("ping".into()),
        ..Headers::default()
    };
    let r = w.rpc(
        &who,
        &modern,
        json!({"jsonrpc": "2.0", "id": 1, "method": "ping", "params": {"_meta": {"io.modelcontextprotocol/protocolVersion": "2026-07-28"}}}),
    );
    assert_eq!(
        (r.status, json_of(&r)["error"]["code"].as_i64()),
        (404, Some(-32601))
    );
    // initialize picks the client's version when it is one, else the
    // newest of its era.
    for (asked, given) in [("2025-06-18", "2025-06-18"), ("2024-11-05", "2025-11-25")] {
        let r = w.rpc(
            &who,
            &legacy,
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": asked}}),
        );
        assert_eq!(json_of(&r)["result"]["protocolVersion"], given);
    }
    w.done();
}

/// Granskning 0151, fynd 4: a link to the site is no way to somewhere
/// else. A site that a client registered is not sent to with an error; a
/// program on the person's own computer is.
#[test]
fn an_error_goes_nowhere_by_itself_but_home() {
    let w = World::new();
    for (home, back) in [
        (true, "http://localhost:4711/cb"),
        (true, "http://127.0.0.1/cb"),
        (false, "https://evil.example/cb"),
        (false, "https://localhost.evil.example/cb"),
        (false, "https://evil.example/cb?a=\"><b>"),
    ] {
        let r = w.site.mcp_reply_at(
            "POST",
            REGISTER_PATH,
            json!({"redirect_uris": [back]}).to_string().as_bytes(),
            None,
            now_ms(),
        );
        assert_eq!(r.status, 201, "{back}");
        let client = json_of(&r)["client_id"].as_str().unwrap().to_string();
        for (rest, error) in [
            ("response_type=token", "unsupported_response_type"),
            ("response_type=code", "invalid_request"),
        ] {
            let url = format!(
                "{AUTHORIZE_PATH}?{rest}&client_id={}&redirect_uri={}&state=%22%3E%3Cb%3E",
                crate::mcp::form_encode(&client),
                crate::mcp::form_encode(back)
            );
            let r = w.site.mcp_reply_at("GET", &url, b"", None, now_ms());
            if home {
                assert_eq!(r.status, 302, "{back}");
                let to = r.get("Location").unwrap();
                assert!(to.starts_with(back) && to.contains(error), "{to}");
            } else {
                assert_eq!((r.status, r.get("Location")), (400, None), "{back}");
                let said = String::from_utf8_lossy(&r.body).into_owned();
                let host = back.split('/').nth(2).unwrap();
                assert!(said.contains(&format!("Tillbaka till {host}")), "{said}");
                assert!(said.contains(error) && !said.contains("<b>"), "{said}");
            }
        }
    }
    w.done();
}
