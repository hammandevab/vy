//! What a page keeps for an account (`keep.rs`): through the router, and
//! once over a socket.

use crate::keep::{MOST, PART, SESSION_MS, TOKEN, WHOLE};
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

/// SPEC-7.2.7: without `VY_WEBB_ISSUER_KEY` the site that is an ID service
/// makes a web issuer's key of its own, once, beside the service's.
#[test]
fn spec_7_2_7_a_site_makes_its_own_web_issuers_key() {
    let (site, dir, _) = site_with_service();
    assert_eq!(site.webb_issuer(), Some(format!("webb.{HOST}")));
    let r = post(&site, "/_vy/id/webb-begin", &[1u8; 1 + 32 + 88 + 64]);
    assert_eq!(r.status, 403, "{}", String::from_utf8_lossy(&r.body));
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

/// Send `bytes` in parts of at most `each`: the last answer.
fn send(site: &Site, page: &str, token: &[u8; TOKEN], bytes: &[u8], each: usize) -> Reply {
    let of = bytes.len().div_ceil(each).max(1);
    let mut last = None;
    for k in 0..of {
        let part = &bytes[(k * each).min(bytes.len())..((k + 1) * each).min(bytes.len())];
        let r = send_one(site, page, token, (k as u8, of as u8), part);
        if r.status != 200 {
            return r;
        }
        last = Some(r);
    }
    last.expect("one part at least")
}

fn send_one(site: &Site, page: &str, token: &[u8; TOKEN], (k, of): (u8, u8), b: &[u8]) -> Reply {
    let body = [&[1u8][..], token, &[k, of], b].concat();
    assert!(body.len() <= vy_id::MAX_BODY, "one the server reads");
    post(site, &format!("{KEEP_PREFIX}{page}/part"), &body)
}

fn many(n: usize, seed: u8) -> Vec<u8> {
    (0..n).map(|i| (i * 7 + i / 251) as u8 ^ seed).collect()
}

/// What is more than one body holds is sent in parts, and kept whole or not
/// at all: until the last part has come what was kept is there, and parts
/// that do not follow each other are no whole.
#[test]
fn what_is_large_is_kept_in_parts_or_not_at_all() {
    let (site, dir, _) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let (token, _) = open(&site, "hello", &ada);
    let first = many(WHOLE, 0);
    let r = send(&site, "hello", &token, &first, PART);
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let (token, kept) = open(&site, "hello", &ada);
    assert_eq!(kept, first);
    // Begun, and not ended: nothing is changed.
    let second = many(3 * PART, 9);
    for k in 0..2 {
        let r = send_one(&site, "hello", &token, (k, 3), &second[..PART]);
        assert_eq!(r.status, 200);
    }
    assert_eq!(open(&site, "hello", &ada).1, first);
    // One left out, one again, and one of another whole.
    for part in [(3, 4), (1, 3), (2, 4), (2, 3)] {
        assert_eq!(send_one(&site, "hello", &token, part, b"x").status, 409);
    }
    for (part, bytes, status) in [
        ((3, 3), 1, 400),
        ((0, 0), 1, 400),
        ((0, 2), 0, 400),
        ((0, 1), PART + 1, 413),
        ((0, 255), 1, 413),
    ] {
        let body = [&[1u8][..], &token, &[part.0, part.1], &many(bytes, 1)].concat();
        let r = post(&site, &format!("{KEEP_PREFIX}hello/part"), &body);
        assert_eq!(r.status, status, "{part:?} of {bytes}");
    }
    assert_eq!(open(&site, "hello", &ada).1, first);
    // Too soon after the last one began, whole or in parts.
    let (token, _) = open(&site, "hello", &ada);
    assert_eq!(send(&site, "hello", &token, &second, PART).status, 200);
    assert_eq!(send(&site, "hello", &token, &second, PART).status, 429);
    assert_eq!(save(&site, "hello", &token, b"x").status, 429);
    let _ = std::fs::remove_dir_all(dir);
}

/// Two of one account at once: the one that saved last is not written over
/// by one that has not seen it. That one is told, opens anew, and sees.
#[test]
fn who_has_not_seen_what_is_kept_does_not_write_over_it() {
    let (site, dir, _) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let bo = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now()).unwrap();
    let (at_home, _) = open(&site, "hello", &ada);
    let (away, _) = open(&site, "hello", &ada);
    let (bosses, _) = open(&site, "hello", &bo);
    assert_eq!(send(&site, "hello", &away, b"away", PART).status, 200);
    let r = send(&site, "hello", &at_home, b"home", PART);
    assert_eq!(r.status, 412, "{}", String::from_utf8_lossy(&r.body));
    // Another account has seen nothing of it, and has nothing to see.
    assert_eq!(send(&site, "hello", &bosses, b"bo", PART).status, 200);
    let (at_home, kept) = open(&site, "hello", &ada);
    assert_eq!(kept, b"away");
    assert_eq!(send(&site, "hello", &at_home, b"home", PART).status, 200);
    assert_eq!(open(&site, "hello", &ada).1, b"home");
    assert_eq!(open(&site, "hello", &bo).1, b"bo");
    let _ = std::fs::remove_dir_all(dir);
}

/// The site keeps so much and no more: one more file is refused when there
/// is no room for it, what is there is still kept anew as long as it takes
/// no more, and what is saved as nothing is forgotten and leaves its room.
/// How much there is is counted when the site starts.
#[test]
fn a_site_keeps_so_much_and_no_more() {
    let (site, dir, id) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let bo = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now()).unwrap();
    site.kept.at_most(3 * 4096);
    let (token, _) = open(&site, "hello", &ada);
    assert_eq!(
        send(&site, "hello", &token, &many(8000, 1), PART).status,
        200
    );
    let (bosses, _) = open(&site, "hello", &bo);
    assert_eq!(
        send(&site, "hello", &bosses, &many(5000, 2), PART).status,
        507
    );
    assert!(open(&site, "hello", &bo).1.is_empty());
    let (token, _) = open(&site, "hello", &ada);
    assert_eq!(
        send(&site, "hello", &token, &many(7000, 3), PART).status,
        200
    );
    let again = Site::open(&config(&dir)).unwrap();
    again.set_host_name(HOST.into());
    // One service at a time has the directory.
    drop(site);
    again.open_id(&id).unwrap();
    again.kept.at_most(3 * 4096);
    let (bosses, _) = open(&again, "hello", &bo);
    assert_eq!(
        send(&again, "hello", &bosses, &many(5000, 2), PART).status,
        507
    );
    let (token, _) = open(&again, "hello", &ada);
    assert_eq!(send(&again, "hello", &token, b"", PART).status, 200);
    assert!(!id
        .join("keep/hello")
        .join(vy_id::hex(&ada.who().uid))
        .exists());
    let (bosses, _) = open(&again, "hello", &bo);
    assert_eq!(
        send(&again, "hello", &bosses, &many(5000, 2), PART).status,
        200
    );
    assert_eq!(open(&again, "hello", &bo).1, many(5000, 2));
    let _ = std::fs::remove_dir_all(dir);
}

/// A site that takes another service's accounts (`Config::id_trust`) keeps
/// for them as for its own, and is no ID service else: it has no key file,
/// gives no accounts and starts nothing that goes by accounts of its own.
/// One that has accounts of its own already is told so, and is none.
#[test]
fn spec_7_2_7_a_site_keeps_for_another_services_accounts() {
    let (home, home_dir, _) = site_with_service();
    let ada = client::register(&mut Direct(&home), HOST, "ada", PASSWORD, now()).unwrap();
    let said = get(&home, vy_id::WELL_KNOWN, "*/*").body;
    let said = String::from_utf8(said).unwrap();
    let line = said.lines().find(|l| l.starts_with("vy-id1")).unwrap();
    let trust = crate::IdTrust::parse(line).unwrap();
    assert_eq!(trust.host, HOST);
    let (dir, _, _) = site_dir();
    let there = |dir: &std::path::Path| {
        let site = Site::open(&crate::Config {
            id_trust: Some(trust.clone()),
            brev_relay: true,
            ..config(dir)
        })
        .unwrap();
        site.set_host_name("spel.example".into());
        site
    };
    let site = there(&dir);
    let id = dir.join("id-data");
    site.open_id(&id).unwrap();
    let opening = |origin: &str| {
        let nonce = client::challenge(&mut Direct(&site)).unwrap();
        let assertion = ada.assert(origin, &nonce).unwrap();
        let body = [&[1u8][..], &nonce, &assertion].concat();
        post(&site, &format!("{KEEP_PREFIX}hello/open"), &body)
    };
    assert_eq!(opening(&format!("vy://{HOST}")).status, 403);
    let r = opening("vy://spel.example");
    assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
    let token: [u8; TOKEN] = r.body[1..1 + TOKEN].try_into().unwrap();
    assert_eq!(
        send(&site, "hello", &token, &many(3000, 5), PART).status,
        200
    );
    let r = opening("vy://spel.example");
    assert_eq!(r.body[3 + TOKEN..], many(3000, 5));
    let uid = vy_id::service::guest_uid(HOST, &ada.who().uid);
    assert!(id.join("keep/hello").join(vy_id::hex(&uid)).exists());
    assert_eq!(get(&site, vy_id::WELL_KNOWN, "*/*").status, 404);
    assert_eq!(site.id_key(), None);
    assert_eq!(post(&site, "/_vy/id/register", &[1]).status, 403);
    assert_eq!(post(&site, "/_vy/brev/nonce", &[1]).status, 404);
    assert!(site
        .open_sidor(&dir.join("sidor"), "sidor.example", &[], &[], 1 << 20)
        .is_err());
    // It pairs browsers with a key it made, that is not said to anyone.
    assert_eq!(site.webb_issuer().as_deref(), Some("webb.spel.example"));
    let (other, other_dir, other_id) = site_with_service();
    client::register(&mut Direct(&other), HOST, "bosse", PASSWORD, now()).unwrap();
    drop(other);
    let e = there(&other_dir).open_id(&other_id).unwrap_err();
    assert!(e.to_string().contains("accounts of its own"), "{e}");
    let _ = std::fs::remove_dir_all(other_dir);
    let key = line.rsplit(' ').next().unwrap();
    for text in [
        "",
        HOST,
        "vy.example 12",
        &format!("{line} mer"),
        &format!("https://{HOST} {key}"),
    ] {
        assert_eq!(crate::IdTrust::parse(text), None, "{text:?}");
    }
    // As it is written in a file, and as a person may write it.
    for text in [
        format!("\"{HOST} {key}\""),
        format!(" 'Vy.Example {}' ", key.to_uppercase()),
    ] {
        assert_eq!(crate::IdTrust::parse(&text).unwrap(), trust, "{text:?}");
    }
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(home_dir);
}

/// Two sessions of an account whose last parts come at the same time: one
/// is kept, and the other is told that it has not seen it (granskning 0202,
/// fynd 2).
#[test]
fn review_0202_finding_2_of_two_at_once_one_is_told() {
    let (site, dir, _) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    // As many as one address may ask for in a minute.
    for _ in 0..14 {
        let two = [open(&site, "hello", &ada).0, open(&site, "hello", &ada).0];
        let at_once = std::sync::Barrier::new(2);
        let said = std::thread::scope(|s| {
            let each = [0u8, 1].map(|k| {
                let (site, token, at_once) = (&site, &two[usize::from(k)], &at_once);
                s.spawn(move || {
                    at_once.wait();
                    send_one(site, "hello", token, (0, 1), &[k; 600]).status
                })
            });
            each.map(|t| t.join().unwrap())
        });
        let kept = open(&site, "hello", &ada).1;
        match said {
            [200, 412] => assert_eq!(kept, [0; 600]),
            [412, 200] => assert_eq!(kept, [1; 600]),
            other => panic!("{other:?}"),
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// How much is kept is what the files take, however many save at once and
/// take it away again (granskning 0202, fynd 3); and what was being written
/// when the server stopped is taken away when it starts (fynd 8).
#[test]
fn review_0202_finding_3_what_is_kept_is_what_is_there() {
    let (site, dir, id) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    for _ in 0..12 {
        let two = [open(&site, "hello", &ada).0, open(&site, "hello", &ada).0];
        std::thread::scope(|s| {
            for token in &two {
                let site = &site;
                s.spawn(move || save(site, "hello", token, &[7; 900]).status);
            }
        });
        assert_eq!(site.kept.all_kept(), 4096);
        let (token, _) = open(&site, "hello", &ada);
        assert_eq!(save(&site, "hello", &token, b"").status, 200);
        assert_eq!(site.kept.all_kept(), 0);
    }
    let folder = id.join("keep/hello");
    std::fs::write(folder.join("0011.2233.tmp"), [1; 9000]).unwrap();
    std::fs::write(folder.join("0011"), [1; 5000]).unwrap();
    drop(site);
    let again = Site::open(&config(&dir)).unwrap();
    again.set_host_name(HOST.into());
    again.open_id(&id).unwrap();
    assert_eq!(again.kept.all_kept(), 8192);
    assert!(!folder.join("0011.2233.tmp").exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// An account has one sending at a time, whichever of its sessions it is
/// from, so that a few accounts cannot fill the room there is for everyone's
/// (granskning 0202, fynd 5); and the one that is on its way is let through,
/// while the other waits for it, so that both get there (fynd 11). One that
/// nobody goes on with stands in nobody's way for long.
#[test]
fn review_0202_finding_11_the_one_on_its_way_is_let_through() {
    let (site, dir, _) = site_with_service();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now()).unwrap();
    let bo = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now()).unwrap();
    let (one, _) = open(&site, "hello", &ada);
    let (two, _) = open(&site, "hello", &ada);
    let (bosses, _) = open(&site, "hello", &bo);
    let send = |token, part, bytes: &[u8]| send_one(&site, "hello", token, part, bytes).status;
    assert_eq!(send(&one, (0, 3), b"a"), 200);
    assert_eq!(send(&two, (0, 2), b"x"), 429);
    assert_eq!(send(&bosses, (0, 2), b"m"), 200);
    assert_eq!(send(&one, (1, 3), b"b"), 200);
    assert_eq!(send(&two, (0, 1), b"x"), 429);
    assert_eq!(send(&one, (2, 3), b"c"), 200);
    assert_eq!(send(&bosses, (1, 2), b"n"), 200);
    // It has not seen that; and with a session that has, it is its turn.
    assert_eq!(send(&two, (0, 2), b"x"), 412);
    let (two, kept) = open(&site, "hello", &ada);
    assert_eq!(kept, b"abc");
    assert_eq!(send(&two, (0, 2), b"x"), 200);
    // Left there: after a while another begins.
    let (three, _) = open(&site, "hello", &ada);
    assert_eq!(send(&three, (0, 1), b"y"), 429);
    std::thread::sleep(std::time::Duration::from_millis(5_100));
    assert_eq!(send(&three, (0, 1), b"y"), 200);
    assert_eq!(send(&two, (1, 2), b"z"), 412);
    assert_eq!(open(&site, "hello", &ada).1, b"y");
    let _ = std::fs::remove_dir_all(dir);
}
