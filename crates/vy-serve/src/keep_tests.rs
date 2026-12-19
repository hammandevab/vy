//! What a page keeps for an account (`keep.rs`): through the router, and
//! once over a socket.

use crate::keep::{MOST, SESSION_MS, TOKEN};
use crate::tests::{config, get, site_dir};
use crate::{start, Reply, RequestInfo, Site, KEEP_PREFIX};
use std::io::{Read, Write};
use std::path::PathBuf;
use vy_id::client::{self, Identity, Transport};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";

fn post(site: &Site, url: &str, body: &[u8]) -> Reply {
    site.reply(&RequestInfo {
        method: "POST".into(),
        url: url.into(),
        accept: None,
        if_none_match: None,
        host: None,
        body: body.to_vec(),
        from: None,
    })
}

/// A client's way to the site's ID service, through its router.
struct Direct<'a>(&'a Site);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = post(self.0, &format!("{}{verb}", vy_id::PREFIX), body);
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = get(self.0, vy_id::WELL_KNOWN, "*/*");
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A site with the page `hello` that is an ID service keeping its
/// accounts in a directory of its own: the site, its directory and the
/// service's.
fn site_with_service() -> (Site, PathBuf, PathBuf) {
    let (dir, _, _) = site_dir();
    let site = Site::open(&config(&dir)).unwrap();
    site.set_host_name(HOST.into());
    let id = dir.join("id-data");
    site.open_id(&id).unwrap();
    (site, dir, id)
}

/// What a page sends to open a session for `who`: the version, a fresh
/// nonce and an assertion over it for this site.
fn opening(site: &Site, who: &Identity) -> Vec<u8> {
    let nonce = client::challenge(&mut Direct(site)).unwrap();
    let assertion = who.assert(&format!("vy://{HOST}"), &nonce).unwrap();
    [&[1u8][..], &nonce, &assertion].concat()
}

/// Open a session for `who` on `page`: the token and what is kept.
fn open(site: &Site, page: &str, who: &Identity) -> ([u8; TOKEN], Vec<u8>) {
    let r = post(
        site,
        &format!("{KEEP_PREFIX}{page}/open"),
        &opening(site, who),
    );
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    assert_eq!(r.body[0], 1);
    let token: [u8; TOKEN] = r.body[1..1 + TOKEN].try_into().unwrap();
    let n = usize::from(u16::from_le_bytes([r.body[1 + TOKEN], r.body[2 + TOKEN]]));
    assert_eq!(r.body.len(), 3 + TOKEN + n);
    (token, r.body[3 + TOKEN..].to_vec())
}

fn save(site: &Site, page: &str, token: &[u8; TOKEN], bytes: &[u8]) -> Reply {
    post(
        site,
        &format!("{KEEP_PREFIX}{page}/save"),
        &[&[1u8][..], token, bytes].concat(),
    )
}

/// An account's things are kept for it alone, and a new session finds
/// what the last one saved; another account finds nothing of them.
#[test]
fn a_page_keeps_bytes_for_an_account_and_finds_them_again() {
    let (site, dir, id) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let bo = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now()).unwrap();
    let (token, kept) = open(&site, "hello", &ada);
    assert!(kept.is_empty(), "nothing yet");
    assert_eq!(
        save(&site, "hello", &token, b"inst\x00llningar").status,
        200
    );
    let (_, kept) = open(&site, "hello", &ada);
    assert_eq!(kept, b"inst\x00llningar");
    let (token_bo, kept) = open(&site, "hello", &bo);
    assert!(kept.is_empty(), "another account's");
    assert_eq!(save(&site, "hello", &token_bo, b"bo").status, 200);
    let (_, kept) = open(&site, "hello", &ada);
    assert_eq!(kept, b"inst\x00llningar");
    // Kept by the account's number, beside the accounts.
    let file = id.join("keep/hello").join(vy_id::hex(&ada.who().uid));
    assert_eq!(std::fs::read(file).unwrap(), b"inst\x00llningar");
    let _ = std::fs::remove_dir_all(dir);
}

/// What is refused: a site that is no ID service has no keeping; a page
/// the site does not have, a verb it does not know, a GET, a body of
/// another version, an assertion that is not over a nonce of the
/// service's or that was made for another site, a nonce used twice; a
/// token for another page, one that never was, one that has run out; too
/// much to keep, and a second save too soon.
#[test]
fn what_a_page_may_not_do_with_what_is_kept() {
    let (dir, _, _) = site_dir();
    let plain = Site::open(&config(&dir)).unwrap();
    let r = post(&plain, &format!("{KEEP_PREFIX}hello/open"), &[1]);
    assert_eq!(r.status, 404);
    let _ = std::fs::remove_dir_all(dir);

    let (site, dir, _) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let body = opening(&site, &ada);
    let at = |page: &str, verb: &str| format!("{KEEP_PREFIX}{page}/{verb}");
    assert_eq!(post(&site, &at("nopage", "open"), &body).status, 404);
    assert_eq!(post(&site, &at("../hello", "open"), &body).status, 404);
    assert_eq!(post(&site, &at("hello", "peek"), &body).status, 404);
    assert_eq!(get(&site, &at("hello", "open"), "*/*").status, 405);
    let mut other = body.clone();
    other[0] = 2;
    assert_eq!(post(&site, &at("hello", "open"), &other).status, 400);
    assert_eq!(post(&site, &at("hello", "open"), &[1, 7, 7]).status, 400);
    // Made for another site.
    let nonce = client::challenge(&mut Direct(&site)).unwrap();
    let elsewhere = ada.assert("vy://ond.example", &nonce).unwrap();
    let r = post(
        &site,
        &at("hello", "open"),
        &[&[1u8][..], &nonce, &elsewhere].concat(),
    );
    assert_eq!(r.status, 403);
    // A nonce once.
    assert_eq!(post(&site, &at("hello", "open"), &body).status, 200);
    assert_eq!(post(&site, &at("hello", "open"), &body).status, 403);
    let (token, _) = open(&site, "hello", &ada);
    assert_eq!(save(&site, "docs", &token, b"x").status, 404);
    assert_eq!(save(&site, "hello", &[9; TOKEN], b"x").status, 403);
    assert_eq!(save(&site, "hello", &token, &vec![0; MOST + 1]).status, 413);
    assert_eq!(save(&site, "hello", &token, &vec![0; MOST]).status, 200);
    assert_eq!(save(&site, "hello", &token, b"x").status, 429);
    // A session lasts its time and no longer.
    let later = |ms: u64| {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        site.kept.reply_at(
            "POST",
            "hello/save",
            &[&[1u8][..], &token, b"x"].concat(),
            None,
            |_| true,
            &site.id,
            now + ms,
        )
    };
    assert_eq!(later(1_000).status, 200);
    assert_eq!(later(SESSION_MS + 1_000).status, 403);
    let _ = std::fs::remove_dir_all(dir);
}

/// Over a socket a save's body is read as the ID service's are: up to a
/// kilobyte, the most a page keeps with the version and the token.
#[test]
fn a_save_of_the_most_a_page_keeps_comes_over_a_socket() {
    let (dir, _, _) = site_dir();
    let id = dir.join("id-data");
    let server = start(
        crate::Config {
            id_dir: Some(id.clone()),
            ..config(&dir)
        },
        false,
    )
    .unwrap();
    let send = |path: &str, body: &[u8]| -> (u16, Vec<u8>) {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", server.port())).unwrap();
        let head = format!(
            "POST {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
            body.len()
        );
        stream.write_all(head.as_bytes()).unwrap();
        let _ = stream.write_all(body);
        let mut answer = Vec::new();
        let _ = stream.read_to_end(&mut answer);
        let split = answer.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let status = String::from_utf8_lossy(&answer[..split])
            .split(' ')
            .nth(1)
            .unwrap()
            .parse()
            .unwrap();
        (status, answer[split + 4..].to_vec())
    };
    type Send<'a> = &'a dyn Fn(&str, &[u8]) -> (u16, Vec<u8>);
    struct Sock<'a>(Send<'a>);
    impl Transport for Sock<'_> {
        fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
            Ok((self.0)(&format!("{}{verb}", vy_id::PREFIX), body))
        }
        fn key_file(&mut self) -> Result<String, String> {
            Err("not asked".into())
        }
    }
    let site = server.site();
    let ada = client::register(&mut Direct(site), HOST, "ada", PASSWORD, now()).unwrap();
    let nonce = client::challenge(&mut Sock(&send)).unwrap();
    let assertion = ada.assert(&format!("vy://{HOST}"), &nonce).unwrap();
    let (status, answer) = send(
        &format!("{KEEP_PREFIX}hello/open"),
        &[&[1u8][..], &nonce, &assertion].concat(),
    );
    assert_eq!(status, 200);
    let token = &answer[1..1 + TOKEN];
    let most = vec![7u8; MOST];
    let (status, _) = send(
        &format!("{KEEP_PREFIX}hello/save"),
        &[&[1u8][..], token, &most].concat(),
    );
    assert_eq!(status, 200);
    let (status, _) = send(
        &format!("{KEEP_PREFIX}hello/save"),
        &[&[1u8][..], token, &most, &[7]].concat(),
    );
    assert_eq!(status, 413, "a byte more than a kilobyte is not read");
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.2.7 (docs/webb/W4.md, step C): a browser paired from VyberWeb
/// keeps what its page keeps under the account, as VyberWeb does. The
/// browser asks for a code with its web key; Ada approves it with her
/// identity; the browser's web certificate opens a session for the page,
/// and what it saves is what Ada's own client then reads. The site's
/// `check` is the one place a web certificate holds.
#[test]
fn spec_7_2_7_a_paired_browser_keeps_for_the_account() {
    let (dir, _, _) = site_dir();
    let issuer_seed = [44u8; 32];
    let site = Site::open(&crate::Config {
        webb_issuer_key: Some(crate::WebbIssuerKey::from_seed(issuer_seed)),
        ..config(&dir)
    })
    .unwrap();
    site.set_host_name(HOST.into());
    site.open_id(&dir.join("id-data")).unwrap();
    assert_eq!(site.webb_issuer().as_deref(), Some("webb.vy.example"));
    let origin = format!("vy://{HOST}");
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let web = vy_manifest::SigningKey::from_seed(&[3; 32]);
    let public: [u8; 32] = vy_id::from_hex(&web.public().to_string()).unwrap();
    let by_web_key = |tag: &[u8]| -> Vec<u8> {
        let nonce = client::challenge(&mut Direct(&site)).unwrap();
        let mut body = vec![1u8];
        body.extend_from_slice(&public);
        body.extend_from_slice(&nonce);
        let mut host = vec![HOST.len() as u8];
        host.extend_from_slice(HOST.as_bytes());
        let sig = web.sign_bytes(&[tag, &host, &body].concat());
        body.extend_from_slice(&sig);
        body
    };
    let r = post(
        &site,
        "/_vy/id/webb-begin",
        &by_web_key(vy_id::tag::WEBB_BEGIN),
    );
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let code = r.body[1..].to_vec();
    let nonce = client::challenge(&mut Direct(&site)).unwrap();
    let yes = ada.assert(&origin, &nonce).unwrap();
    let r = post(
        &site,
        "/_vy/id/webb-approve",
        &[&[1u8][..], &code, &nonce, &yes].concat(),
    );
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let r = post(
        &site,
        "/_vy/id/webb-cert",
        &by_web_key(vy_id::tag::WEBB_CERT),
    );
    assert_eq!((r.status, r.body[1]), (200, 1));
    let issuer_key: [u8; 32] = vy_id::from_hex(
        &vy_manifest::SigningKey::from_seed(&issuer_seed)
            .public()
            .to_string(),
    )
    .unwrap();
    let browser =
        Identity::from_parts("webb.vy.example", issuer_key, [3; 32], r.body[2..].to_vec())
            .expect("a web certificate of the web key");
    // The page keeps from the browser.
    let open = |who: &Identity| -> Reply {
        let nonce = client::challenge(&mut Direct(&site)).unwrap();
        let assertion = who.assert(&origin, &nonce).unwrap();
        post(
            &site,
            &format!("{KEEP_PREFIX}hello/open"),
            &[&[1u8][..], &nonce, &assertion].concat(),
        )
    };
    let r = open(&browser);
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let token = r.body[1..1 + TOKEN].to_vec();
    let r = post(
        &site,
        &format!("{KEEP_PREFIX}hello/save"),
        &[&[1u8][..], &token, b"fran webben"].concat(),
    );
    assert_eq!(r.status, 200);
    // And Ada's own client reads it.
    let r = open(&ada);
    assert_eq!(r.status, 200);
    assert_eq!(&r.body[1 + TOKEN + 2..], b"fran webben");
    // The browser ends its pairing: its certificate opens nothing more.
    let r = post(&site, "/_vy/id/webb-end", &by_web_key(vy_id::tag::WEBB_END));
    assert_eq!(r.status, 200);
    assert_eq!(open(&browser).status, 403);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.2.7: without `VY_WEBB_ISSUER_KEY` the site that is an ID
/// service pairs no browser, and says so.
#[test]
fn spec_7_2_7_no_web_issuer_key_no_pairing() {
    let (site, dir, _) = site_with_service();
    assert_eq!(site.webb_issuer(), None);
    let r = post(&site, "/_vy/id/webb-begin", &[1u8; 1 + 32 + 88 + 64]);
    assert_eq!(r.status, 503, "{}", String::from_utf8_lossy(&r.body));
    let _ = std::fs::remove_dir_all(dir);
}

// ---- granskning 0146 (docs/reviews/0146-webb-vy-id.md) ----

/// A browser's web key, as the web view has one (SPEC-7.2.7).
struct WebKey {
    key: vy_manifest::SigningKey,
    public: [u8; 32],
}

impl WebKey {
    fn new(seed: u8) -> WebKey {
        let key = vy_manifest::SigningKey::from_seed(&[seed; 32]);
        let public = vy_id::from_hex(&key.public().to_string()).unwrap();
        WebKey { key, public }
    }

    /// The version, the key, a fresh nonce and the key's signature over
    /// `tag`, the host and those.
    fn signed(&self, site: &Site, tag: &[u8]) -> Vec<u8> {
        let nonce = client::challenge(&mut Direct(site)).unwrap();
        let mut body = vec![1u8];
        body.extend_from_slice(&self.public);
        body.extend_from_slice(&nonce);
        let mut host = vec![HOST.len() as u8];
        host.extend_from_slice(HOST.as_bytes());
        body.extend_from_slice(&self.key.sign_bytes(&[tag, &host, &body].concat()));
        body
    }

    /// Paired with `who`'s account: the browser as an identity of its web
    /// certificate.
    fn pair(&self, site: &Site, who: &Identity, issuer_seed: [u8; 32], seed: u8) -> Identity {
        let r = post(
            site,
            "/_vy/id/webb-begin",
            &self.signed(site, vy_id::tag::WEBB_BEGIN),
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        let code = r.body[1..].to_vec();
        let nonce = client::challenge(&mut Direct(site)).unwrap();
        let yes = who.assert(&format!("vy://{HOST}"), &nonce).unwrap();
        let r = post(
            site,
            "/_vy/id/webb-approve",
            &[&[1u8][..], &code, &nonce, &yes].concat(),
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        let r = post(
            site,
            "/_vy/id/webb-cert",
            &self.signed(site, vy_id::tag::WEBB_CERT),
        );
        assert_eq!((r.status, r.body[1]), (200, 1));
        let issuer_key = vy_id::from_hex(
            &vy_manifest::SigningKey::from_seed(&issuer_seed)
                .public()
                .to_string(),
        )
        .unwrap();
        Identity::from_parts(
            "webb.vy.example",
            issuer_key,
            [seed; 32],
            r.body[2..].to_vec(),
        )
        .expect("a web certificate of the web key")
    }
}

/// Fynd 1 (before the key is set on the site): a session a browser's web
/// certificate opened ends when its pairing does, at its next save: after
/// `webb-end`, after `webb-remove` from VyberWeb, after a new password
/// and after the account is removed. A session Ada's own identity opened
/// goes on.
#[test]
fn review_0146_finding_1_a_removed_pairing_ends_its_sessions() {
    let (dir, _, _) = site_dir();
    let issuer_seed = [44u8; 32];
    let site = Site::open(&crate::Config {
        webb_issuer_key: Some(crate::WebbIssuerKey::from_seed(issuer_seed)),
        ..config(&dir)
    })
    .unwrap();
    site.set_host_name(HOST.into());
    site.open_id(&dir.join("id-data")).unwrap();
    let origin = format!("vy://{HOST}");
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let open = |who: &Identity| -> Vec<u8> {
        let nonce = client::challenge(&mut Direct(&site)).unwrap();
        let assertion = who.assert(&origin, &nonce).unwrap();
        let r = post(
            &site,
            &format!("{KEEP_PREFIX}hello/open"),
            &[&[1u8][..], &nonce, &assertion].concat(),
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        r.body[1..1 + TOKEN].to_vec()
    };
    let save = |token: &[u8], what: &[u8]| {
        // Saves of one session are half a second apart at least.
        std::thread::sleep(std::time::Duration::from_millis(520));
        post(
            &site,
            &format!("{KEEP_PREFIX}hello/save"),
            &[&[1u8][..], token, what].concat(),
        )
        .status
    };
    // webb-end: the browser ends its own pairing.
    let one = WebKey::new(3);
    let browser = one.pair(&site, &ada, issuer_seed, 3);
    let token = open(&browser);
    let own = open(&ada);
    assert_eq!(save(&token, b"fran webben"), 200);
    let r = post(
        &site,
        "/_vy/id/webb-end",
        &one.signed(&site, vy_id::tag::WEBB_END),
    );
    assert_eq!(r.status, 200);
    assert_eq!(
        save(&token, b"efter slutet"),
        403,
        "the session outlived its pairing"
    );
    assert_eq!(save(&token, b"igen"), 403);
    assert_eq!(
        save(&own, b"fran vyberweb"),
        200,
        "Ada's own session goes on"
    );
    // webb-remove: VyberWeb removes it.
    let two = WebKey::new(4);
    let browser = two.pair(&site, &ada, issuer_seed, 4);
    let token = open(&browser);
    let nonce = client::challenge(&mut Direct(&site)).unwrap();
    let yes = ada.assert(&origin, &nonce).unwrap();
    let r = post(
        &site,
        "/_vy/id/webb-list",
        &[&[1u8][..], &nonce, &yes].concat(),
    );
    let id = r.body[2..10].to_vec();
    let nonce = client::challenge(&mut Direct(&site)).unwrap();
    let yes = ada.assert(&origin, &nonce).unwrap();
    let r = post(
        &site,
        "/_vy/id/webb-remove",
        &[&[1u8][..], &id, &nonce, &yes].concat(),
    );
    assert_eq!(r.status, 200);
    assert_eq!(save(&token, b"efter borttagningen"), 403);
    // A new password ends every browser of the account.
    let three = WebKey::new(5);
    let browser = three.pair(&site, &ada, issuer_seed, 5);
    let token = open(&browser);
    client::change_password(&mut Direct(&site), &ada, "en annan lång fras om älgar").unwrap();
    assert_eq!(save(&token, b"efter losenordet"), 403);
    let r = post(
        &site,
        "/_vy/id/webb-cert",
        &three.signed(&site, vy_id::tag::WEBB_CERT),
    );
    assert_eq!(r.status, 410);
    // A removed account ends them too.
    let four = WebKey::new(6);
    let browser = four.pair(&site, &ada, issuer_seed, 6);
    let token = open(&browser);
    client::delete(&mut Direct(&site), &ada).unwrap();
    assert_eq!(save(&token, b"efter kontot"), 403);
    let _ = std::fs::remove_dir_all(dir);
}
