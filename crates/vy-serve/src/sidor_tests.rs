//! The users' pages (`sidor.rs`, `docs/bygg/README.md`): through the
//! router and the upload's own reader, and once over a socket.

use crate::sidor::{
    self, MAX_PAGES, MAX_TOKENS, SIDOR_PREFIX, TICKET, TICKET_MS, TOKEN, UPLOADS_PER_HOUR,
    UPLOAD_PREFIX,
};
use crate::tests::{config, site_dir};
use crate::{start, Reply, RequestInfo, Site};
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use vy_id::client::{self, Identity, Transport};
use vy_manifest::{Package, PublicKey, SigningKey, MEDIA_MANIFEST, MEDIA_PACKAGE};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";
const ZONE: &str = "sidor.vy.example";
const BOTH: &str = "application/vy-package+zstd, application/vy-manifest+cbor";

fn request(method: &str, url: &str, host: Option<&str>, accept: &str, body: &[u8]) -> RequestInfo {
    RequestInfo {
        method: method.into(),
        url: url.into(),
        accept: Some(accept.into()),
        if_none_match: None,
        host: host.map(str::to_string),
        body: body.to_vec(),
        from: None,
    }
}

fn post(site: &Site, url: &str, body: &[u8]) -> Reply {
    site.reply(&request("POST", url, Some(HOST), "*/*", body))
}

fn get_at(site: &Site, host: &str, url: &str, accept: &str) -> Reply {
    site.reply(&request("GET", url, Some(host), accept, &[]))
}

struct Direct<'a>(&'a Site);

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = post(self.0, &format!("{}{verb}", vy_id::PREFIX), body);
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = get_at(self.0, HOST, vy_id::WELL_KNOWN, "*/*");
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// The tests' world: a site that is an ID service with users' pages
/// under [`ZONE`], its directory, and a package to sign.
struct World {
    site: Site,
    dir: PathBuf,
    package: Package,
}

impl World {
    fn new(blocked: &[&str], max_bytes: u64) -> World {
        let (dir, package, _) = site_dir();
        let site = Site::open(&config(&dir)).unwrap();
        site.set_host_name(HOST.into());
        site.open_id(&dir.join("id-data")).unwrap();
        let blocked: Vec<String> = blocked.iter().map(|b| b.to_string()).collect();
        site.open_sidor(&dir.join("sidor"), ZONE, &blocked, max_bytes)
            .unwrap();
        World { site, dir, package }
    }

    /// The same directories under a server started anew, with `blocked`.
    fn reopen(self, blocked: &[&str]) -> World {
        let World { site, dir, package } = self;
        // The ID service holds its directory while it runs.
        drop(site);
        let site = Site::open(&config(&dir)).unwrap();
        site.set_host_name(HOST.into());
        site.open_id(&dir.join("id-data")).unwrap();
        let blocked: Vec<String> = blocked.iter().map(|b| b.to_string()).collect();
        site.open_sidor(&dir.join("sidor"), ZONE, &blocked, sidor::DEFAULT_MAX_BYTES)
            .unwrap();
        World { site, dir, package }
    }

    fn done(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }

    fn register(&self, name: &str) -> Identity {
        client::register(&mut Direct(&self.site), HOST, name, PASSWORD, now_s()).unwrap()
    }

    /// Open a session on `publicera` for `who`: the ticket and the state.
    fn open(&self, who: &Identity) -> ([u8; TICKET], State) {
        let nonce = client::challenge(&mut Direct(&self.site)).unwrap();
        let assertion = who.assert(&format!("vy://{HOST}"), &nonce).unwrap();
        let r = post(
            &self.site,
            &format!("{SIDOR_PREFIX}open"),
            &[&[1u8][..], &nonce, &assertion].concat(),
        );
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        let ticket: [u8; TICKET] = r.body[1..1 + TICKET].try_into().unwrap();
        (ticket, State::read(&r.body[1 + TICKET..]))
    }

    fn verb(&self, verb: &str, ticket: &[u8; TICKET], args: &[u8]) -> Reply {
        post(
            &self.site,
            &format!("{SIDOR_PREFIX}{verb}"),
            &[&[1u8][..], ticket, args].concat(),
        )
    }

    /// A new publishing key for the session's account.
    fn create(&self, ticket: &[u8; TICKET]) -> [u8; TOKEN] {
        let r = self.verb("create", ticket, &[]);
        assert_eq!(r.status, 200, "{}", String::from_utf8_lossy(&r.body));
        r.body[1..1 + TOKEN].try_into().unwrap()
    }

    /// The package signed by `key`, packed.
    fn packed(&self, key: &SigningKey) -> Vec<u8> {
        let mut p = self.package.clone();
        p.manifest.sign(key);
        p.pack().unwrap()
    }

    fn upload_at(
        &self,
        page: &str,
        token: &[u8; TOKEN],
        key: &PublicKey,
        package: &[u8],
        now: u64,
    ) -> Reply {
        let body = [&[1u8][..], token, &key.to_bytes(), package].concat();
        self.site
            .sidor
            .upload(page, body.len(), &mut Cursor::new(body), now)
    }

    fn upload(&self, page: &str, token: &[u8; TOKEN], key: &SigningKey) -> Reply {
        let packed = self.packed(key);
        self.upload_at(page, token, &key.public(), &packed, now_s() * 1000)
    }
}

/// The state `publicera` is told.
#[derive(Debug)]
struct State {
    label: String,
    zone: String,
    flags: u8,
    key: Option<[u8; 32]>,
    tokens: Vec<[u8; 8]>,
    pages: Vec<String>,
}

impl State {
    fn read(b: &[u8]) -> State {
        let mut at = 0;
        let mut take = |n: usize| {
            let s = &b[at..at + n];
            at += n;
            s.to_vec()
        };
        let n = take(1)[0] as usize;
        let label = String::from_utf8(take(n)).unwrap();
        let n = take(1)[0] as usize;
        let zone = String::from_utf8(take(n)).unwrap();
        let flags = take(1)[0];
        let key = (take(1)[0] == 1).then(|| take(32).try_into().unwrap());
        let n = take(1)[0] as usize;
        let tokens = (0..n)
            .map(|_| {
                let id = take(8).try_into().unwrap();
                take(16);
                id
            })
            .collect();
        let n = take(1)[0] as usize;
        let pages = (0..n)
            .map(|_| {
                let len = take(1)[0] as usize;
                let name = String::from_utf8(take(len)).unwrap();
                take(12);
                name
            })
            .collect();
        assert_eq!(at, b.len(), "the state is all read");
        State {
            label,
            zone,
            flags,
            key,
            tokens,
            pages,
        }
    }
}

fn text(r: &Reply) -> String {
    String::from_utf8_lossy(&r.body).into_owned()
}

/// A user makes a publishing key on `publicera`, publishes a page signed by
/// a key of their own, and it is served on their host: the package or
/// the manifest and its blobs, the key, the zone's delegation of it
/// (SPEC-7.4.9), and for a browser a page with no script that says who
/// published it.
#[test]
fn a_user_publishes_on_a_host_of_their_own() {
    let w = World::new(&[], sidor::DEFAULT_MAX_BYTES);
    let ada = w.register("ada_l");
    let (ticket, state) = w.open(&ada);
    assert_eq!(state.label, "ada-l", "_ as -");
    assert_eq!(state.zone, ZONE);
    assert_eq!((state.flags, state.key), (0, None));
    assert!(state.tokens.is_empty() && state.pages.is_empty());
    let token = w.create(&ticket);
    let user = SigningKey::from_seed(&[42; 32]);
    let r = w.upload("spel", &token, &user);
    assert_eq!(r.status, 200, "{}", text(&r));
    assert_eq!(text(&r), format!("vy://ada-l.{ZONE}/spel\n"));

    let host = format!("ada-l.{ZONE}");
    let r = get_at(&w.site, &host, "/spel", MEDIA_PACKAGE);
    assert_eq!(r.status, 200);
    assert_eq!(r.get("content-type"), Some(MEDIA_PACKAGE));
    let served = Package::unpack(&r.body).unwrap();
    assert!(served.manifest.verify(&user.public()).is_some());
    // Both forms: the package, as the site's own pages are not.
    let r = get_at(&w.site, &host, "/spel", BOTH);
    assert_eq!(r.get("content-type"), Some(MEDIA_PACKAGE));
    let r = get_at(&w.site, &host, "/spel", MEDIA_MANIFEST);
    assert_eq!(r.get("content-type"), Some(MEDIA_MANIFEST));
    let blob = format!("/_vy/{}", served.manifest.module.hash.hex());
    let r = get_at(&w.site, &host, &blob, "*/*");
    assert_eq!((r.status, &r.body), (200, &served.module));
    // A port and a dot at the end are the same host.
    let r = get_at(
        &w.site,
        &format!("ADA-L.{ZONE}.:443"),
        "/spel",
        MEDIA_PACKAGE,
    );
    assert_eq!(r.status, 200);

    let r = get_at(&w.site, &host, "/.well-known/vy-key", "*/*");
    assert_eq!(
        vy_manifest::parse_key_file(&text(&r)).unwrap(),
        [user.public()]
    );
    let (_, line) = w.site.sidor_dns().unwrap();
    let zone_key = line
        .split('"')
        .nth(1)
        .and_then(vy_manifest::parse_dns_txt_delegation)
        .unwrap();
    let r = get_at(
        &w.site,
        &host,
        vy_manifest::WELL_KNOWN_DELEGATION_PATH,
        "*/*",
    );
    assert_eq!(
        vy_manifest::delegated_keys(&text(&r), &host, &[zone_key]),
        [user.public()]
    );
    // The zone's line is on the site's own DNS page for its owner.
    let r = get_at(&w.site, HOST, "/.well-known/vy-dns", "*/*");
    assert!(text(&r).contains(&line), "{}", text(&r));

    let r = get_at(&w.site, &host, "/spel", "text/html");
    assert_eq!(r.status, 200);
    assert_eq!(r.get("content-security-policy"), Some(crate::CSP_HTML));
    let html = text(&r);
    assert!(html.contains("Publicerad av ada_l"), "{html}");
    assert!(!html.contains("<script"), "{html}");
    let r = get_at(&w.site, &host, "/", "text/html");
    assert!(text(&r).contains("href=\"/spel\""), "{}", text(&r));

    // Gone again with unpublish, by the publishing key.
    let r = post(
        &w.site,
        &format!("{SIDOR_PREFIX}unpublish/spel"),
        &[&[1u8][..], &token].concat(),
    );
    assert_eq!(r.status, 200, "{}", text(&r));
    assert_eq!(get_at(&w.site, &host, "/spel", MEDIA_PACKAGE).status, 404);
    let (_, state) = w.open(&ada);
    assert_eq!(state.key, Some(user.public().to_bytes()), "the key stays");
    assert_eq!(state.tokens.len(), 1);
    w.done();
}

/// Nothing of the site's is reachable on a user's host or anywhere in
/// the zone, and the site's own host serves nothing of a user's.
#[test]
fn a_users_host_reaches_nothing_of_the_site() {
    let w = World::new(&[], sidor::DEFAULT_MAX_BYTES);
    let ada = w.register("ada");
    let (ticket, _) = w.open(&ada);
    let token = w.create(&ticket);
    let user = SigningKey::from_seed(&[42; 32]);
    assert_eq!(w.upload("spel", &token, &user).status, 200);
    let host = format!("ada.{ZONE}");
    for (method, url) in [
        ("GET", "/hello"),
        ("GET", "/docs/intro"),
        ("GET", "/_vy/room/hello"),
        ("POST", "/_vy/room/hello/join"),
        ("POST", "/_vy/id/nonce"),
        ("GET", "/.well-known/vy-id"),
        ("GET", "/.well-known/vy-dns"),
        ("GET", "/.well-known/vy-log"),
        ("POST", "/_vy/keep/hello/open"),
        ("POST", "/_vy/brev/nonce"),
        ("GET", "/webb/hello"),
        ("POST", "/_vy/sidor/open"),
        ("POST", "/_vy/sidor/unpublish/spel"),
        ("GET", "/_previews/hello.png"),
    ] {
        let r = w
            .site
            .reply(&request(method, url, Some(&host), BOTH, &[1, 2, 3]));
        assert!(
            matches!(r.status, 400 | 404 | 405),
            "{method} {url}: {} {}",
            r.status,
            text(&r)
        );
    }
    // The zone itself, a name further down and a host nobody has.
    for other in [
        ZONE.to_string(),
        format!("x.ada.{ZONE}"),
        format!("bo.{ZONE}"),
    ] {
        for url in ["/", "/spel", "/hello", "/.well-known/vy-key"] {
            let r = get_at(&w.site, &other, url, BOTH);
            assert_eq!(r.status, 404, "{other}{url}");
        }
    }
    // The site's own host has its own pages, and none of the user's.
    assert_eq!(get_at(&w.site, HOST, "/hello", BOTH).status, 200);
    for url in ["/spel", "/ada/spel", "/~ada/spel"] {
        assert_eq!(get_at(&w.site, HOST, url, BOTH).status, 404, "{url}");
    }
    // The site's key file is the site's.
    let r = get_at(&w.site, HOST, "/.well-known/vy-key", "*/*");
    assert!(!text(&r).contains(&user.public().to_string()));
    w.done();
}

/// Both keys are needed: the publishing key to change what the host
/// serves, the registered signing key for what it may serve. A key
/// taken back is refused; starting over on `publicera` forgets the signing
/// key and takes the pages.
#[test]
fn the_publishing_key_and_the_signing_key_are_both_needed() {
    let w = World::new(&[], sidor::DEFAULT_MAX_BYTES);
    let ada = w.register("ada");
    let bo = w.register("bosse");
    let (ticket, _) = w.open(&ada);
    let token = w.create(&ticket);
    let (ticket_bo, _) = w.open(&bo);
    let token_bo = w.create(&ticket_bo);
    let user = SigningKey::from_seed(&[42; 32]);
    let other = SigningKey::from_seed(&[43; 32]);

    assert_eq!(w.upload("spel", &[7; TOKEN], &user).status, 403);
    assert_eq!(w.upload("spel", &token, &user).status, 200);
    // Another key, once one is registered; a manifest signed by another
    // key than the one sent.
    let r = w.upload("spel", &token, &other);
    assert_eq!(r.status, 403, "{}", text(&r));
    let packed = w.packed(&other);
    let r = w.upload_at("spel", &token, &user.public(), &packed, now_s() * 1000);
    assert_eq!(r.status, 403, "{}", text(&r));
    // Bo's key publishes on Bo's host, whatever Ada's has.
    assert_eq!(w.upload("spel", &token_bo, &other).status, 200);
    let served = |host: &str| {
        let r = get_at(&w.site, host, "/spel", MEDIA_PACKAGE);
        Package::unpack(&r.body)
            .unwrap()
            .manifest
            .sig
            .unwrap()
            .key_id
    };
    assert_eq!(served(&format!("ada.{ZONE}")), user.public().key_id());
    assert_eq!(served(&format!("bosse.{ZONE}")), other.public().key_id());
    // Bo's key does not remove Ada's page.
    let r = post(
        &w.site,
        &format!("{SIDOR_PREFIX}unpublish/spel"),
        &[&[1u8][..], &token_bo].concat(),
    );
    assert_eq!(r.status, 200);
    assert_eq!(
        get_at(&w.site, &format!("ada.{ZONE}"), "/spel", MEDIA_PACKAGE).status,
        200
    );

    // Taken back: refused from then on.
    let (ticket, state) = w.open(&ada);
    let r = w.verb("revoke", &ticket, &state.tokens[0]);
    assert_eq!(r.status, 200, "{}", text(&r));
    assert!(State::read(&r.body[1..]).tokens.is_empty());
    assert_eq!(w.upload("spel", &token, &user).status, 403);
    let r = w.verb("revoke", &ticket, &state.tokens[0]);
    assert_eq!(r.status, 404);

    // Starting over: no key, no pages, and the next upload registers one.
    let r = w.verb("restart", &ticket, &[]);
    assert_eq!(r.status, 200);
    let state = State::read(&r.body[1..]);
    assert_eq!((state.key, state.pages.len()), (None, 0));
    assert_eq!(
        get_at(&w.site, &format!("ada.{ZONE}"), "/spel", MEDIA_PACKAGE).status,
        404
    );
    let token = w.create(&ticket);
    assert_eq!(w.upload("spel", &token, &other).status, 200);
    // A ticket is the session's alone, and lasts its time.
    assert_eq!(w.verb("state", &[9; TICKET], &[]).status, 403);
    let late = w.site.sidor.reply_at(
        "POST",
        "state",
        &[&[1u8][..], &ticket].concat(),
        None,
        &w.site.id,
        now_s() * 1000 + TICKET_MS + 1000,
    );
    assert_eq!(late.status, 403);
    w.done();
}

/// What an account may have: pages of a name that is one, so many
/// pages, so many uploads an hour, so many publishing keys, and the
/// zone so many bytes.
#[test]
fn an_account_is_held_to_its_limits() {
    let w = World::new(&[], sidor::DEFAULT_MAX_BYTES);
    let ada = w.register("ada");
    let (ticket, _) = w.open(&ada);
    let token = w.create(&ticket);
    let user = SigningKey::from_seed(&[42; 32]);
    for bad in [
        "",
        "Spel",
        "-spel",
        "_spel",
        "index",
        "a/b",
        "..",
        &"x".repeat(65),
    ] {
        assert_eq!(w.upload(bad, &token, &user).status, 400, "{bad:?}");
    }
    let packed = w.packed(&user);
    let hour = 3_600_000u64;
    let t0 = now_s() * 1000;
    for i in 0..MAX_PAGES {
        let r = w.upload_at(&format!("s{i}"), &token, &user.public(), &packed, t0);
        assert_eq!(r.status, 200, "{i}: {}", text(&r));
    }
    let r = w.upload_at("one-more", &token, &user.public(), &packed, t0 + hour);
    assert_eq!(r.status, 409, "{}", text(&r));
    // An existing page may be replaced.
    let r = w.upload_at("s0", &token, &user.public(), &packed, t0 + hour);
    assert_eq!(r.status, 200, "{}", text(&r));
    // So many an hour.
    for _ in 0..UPLOADS_PER_HOUR - 1 {
        w.upload_at("s1", &token, &user.public(), &packed, t0 + hour);
    }
    let r = w.upload_at("s1", &token, &user.public(), &packed, t0 + hour);
    assert_eq!(r.status, 429, "{}", text(&r));
    let r = w.upload_at("s1", &token, &user.public(), &packed, t0 + 2 * hour);
    assert_eq!(r.status, 200, "{}", text(&r));
    // Not a package; a body cut short.
    let r = w.upload_at("s1", &token, &user.public(), b"not zstd", t0 + 2 * hour);
    assert_eq!(r.status, 400);
    let body = [&[1u8][..], &token, &user.public().to_bytes(), &packed].concat();
    let r = w
        .site
        .sidor
        .upload("s1", body.len() + 10, &mut Cursor::new(body), t0 + 2 * hour);
    assert_eq!(r.status, 400, "{}", text(&r));
    // So many publishing keys.
    for _ in 1..MAX_TOKENS {
        w.create(&ticket);
    }
    assert_eq!(w.verb("create", &ticket, &[]).status, 409);

    // A zone with room for one package and no more.
    let small = World::new(&[], packed.len() as u64 + 10);
    let bo = small.register("bosse");
    let (ticket, _) = small.open(&bo);
    let token = small.create(&ticket);
    assert_eq!(small.upload("a", &token, &user).status, 200);
    let r = small.upload("b", &token, &user);
    assert_eq!(r.status, 507, "{}", text(&r));
    // In place of itself it fits.
    assert_eq!(small.upload("a", &token, &user).status, 200);
    small.done();
    w.done();
}

/// A blocked account is not served and cannot publish; a reserved name
/// cannot publish. Unblocked, the pages are there again.
#[test]
fn the_site_blocks_an_account_and_reserves_names() {
    let w = World::new(&[], sidor::DEFAULT_MAX_BYTES);
    let ada = w.register("ada");
    let admin = w.register("webb");
    let (ticket, _) = w.open(&ada);
    let token = w.create(&ticket);
    let user = SigningKey::from_seed(&[42; 32]);
    assert_eq!(w.upload("spel", &token, &user).status, 200);
    let (ticket_admin, state) = w.open(&admin);
    assert_eq!(state.flags, 2);
    assert_eq!(w.verb("create", &ticket_admin, &[]).status, 403);

    let w = w.reopen(&["ada"]);
    let r = get_at(&w.site, &format!("ada.{ZONE}"), "/spel", MEDIA_PACKAGE);
    assert_eq!(r.status, 410);
    let r = get_at(
        &w.site,
        &format!("ada.{ZONE}"),
        "/.well-known/vy-key",
        "*/*",
    );
    assert_eq!(r.status, 410);
    assert_eq!(w.upload("spel", &token, &user).status, 403);
    let (ticket, state) = w.open(&ada);
    assert_eq!(state.flags, 1);
    assert_eq!(w.verb("create", &ticket, &[]).status, 403);
    // The files are kept: without the block the pages are there.
    let w = w.reopen(&[]);
    let r = get_at(&w.site, &format!("ada.{ZONE}"), "/spel", MEDIA_PACKAGE);
    assert_eq!(r.status, 200);
    w.done();
}

/// What an account has is kept across a restart of the server, and a
/// deleted account takes it all along; its name, and so its host, is
/// nobody else's.
#[test]
fn an_account_is_kept_and_a_deleted_one_takes_its_pages() {
    let w = World::new(&[], sidor::DEFAULT_MAX_BYTES);
    let ada = w.register("ada");
    let (ticket, _) = w.open(&ada);
    let token = w.create(&ticket);
    let user = SigningKey::from_seed(&[42; 32]);
    assert_eq!(w.upload("spel", &token, &user).status, 200);
    let w = w.reopen(&[]);
    let host = format!("ada.{ZONE}");
    assert_eq!(get_at(&w.site, &host, "/spel", MEDIA_PACKAGE).status, 200);
    let r = w.upload("spel", &token, &user);
    assert_eq!(r.status, 200, "{}", text(&r));
    // Kept as a hash: the key itself is in no file.
    let token_hex = vy_manifest::hex(&token);
    for entry in walk(&w.dir.join("sidor")) {
        let bytes = std::fs::read(&entry).unwrap();
        assert!(
            !String::from_utf8_lossy(&bytes).contains(&token_hex)
                && !bytes.windows(TOKEN).any(|win| win == token),
            "{}",
            entry.display()
        );
    }

    client::delete(&mut Direct(&w.site), &ada).unwrap();
    assert_eq!(get_at(&w.site, &host, "/spel", MEDIA_PACKAGE).status, 404);
    assert_eq!(w.upload("spel", &token, &user).status, 403);
    let uid = vy_id::hex(&ada.who().uid);
    assert!(!w.dir.join("sidor/accounts").join(uid).exists());
    w.done();
}

/// `package` with an image of 8 KB that does not compress, signed by
/// `key` and packed.
fn big_package(package: &Package, key: &SigningKey) -> Vec<u8> {
    let draft =
        vy_manifest::Draft::from_json(include_str!("../../../conformance/manifests/hello.json"))
            .unwrap();
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    png.extend_from_slice(&13u32.to_be_bytes());
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&4u32.to_be_bytes());
    png.extend_from_slice(&4u32.to_be_bytes());
    png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    let mut x = 0x2545_f491_4f6c_dd1du64;
    for _ in 0..8192 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        png.push(x as u8);
    }
    let res = vec![vy_manifest::ResourceInput {
        mime: "image/png".into(),
        bytes: png,
        size_hint: None,
    }];
    let mut manifest = draft.finish(&package.module, &res);
    manifest.sign(key);
    let p = Package {
        manifest,
        module: package.module.clone(),
        resources: res.into_iter().map(|r| r.bytes).collect(),
    };
    assert!(p.validate().is_empty(), "{:?}", p.validate());
    p.pack().unwrap()
}

fn walk(dir: &std::path::Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            out.extend(walk(&p));
        } else {
            out.push(p);
        }
    }
    out
}

/// Over a socket: an upload's body is read apart from the workers, after
/// its key; one too long, one on a user's host or of no stated length is
/// refused unread; the page is then served to a request with the user's
/// host.
#[test]
fn an_upload_over_a_socket() {
    let (dir, package, _) = site_dir();
    let server = start(
        crate::Config {
            id_dir: Some(dir.join("id-data")),
            sidor_zone: Some(ZONE.into()),
            ..config(&dir)
        },
        false,
    )
    .unwrap();
    let port = server.port();
    assert_eq!(
        server.site().sidor.zone(),
        Some(ZONE),
        "beside the ID service's directory"
    );
    assert!(dir.join("sidor/zone.key").is_file());
    let site = server.site();
    let ada = client::register(&mut Direct(site), HOST, "ada", PASSWORD, now_s()).unwrap();
    let nonce = client::challenge(&mut Direct(site)).unwrap();
    let assertion = ada.assert(&format!("vy://{HOST}"), &nonce).unwrap();
    let opened = post(
        site,
        &format!("{SIDOR_PREFIX}open"),
        &[&[1u8][..], &nonce, &assertion].concat(),
    );
    let ticket = &opened.body[1..1 + TICKET];
    let created = post(
        site,
        &format!("{SIDOR_PREFIX}create"),
        &[&[1u8][..], ticket].concat(),
    );
    let token = &created.body[1..1 + TOKEN];
    let user = SigningKey::from_seed(&[42; 32]);
    let packed = big_package(&package, &user);
    assert!(packed.len() > 4096, "past what is read ahead");
    let body = [&[1u8][..], token, &user.public().to_bytes(), &packed].concat();

    let send = |host: &str, url: &str, head: &str, body: &[u8]| -> (u16, String) {
        let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
        let req = format!("POST {url} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{head}\r\n");
        s.write_all(req.as_bytes()).unwrap();
        let _ = s.write_all(body);
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        let status = out
            .split(' ')
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        (status, out)
    };
    let url = format!("{UPLOAD_PREFIX}spel");
    let length = format!("Content-Length: {}\r\n", body.len());
    let (status, out) = send(HOST, &url, &length, &body);
    assert_eq!(status, 200, "{out}");
    assert!(out.ends_with(&format!("vy://ada.{ZONE}/spel\n")), "{out}");
    // Refused unread.
    let huge = format!("Content-Length: {}\r\n", sidor::MAX_UPLOAD_BODY + 1);
    assert_eq!(send(HOST, &url, &huge, &[]).0, 413);
    assert_eq!(send(&format!("ada.{ZONE}"), &url, &length, &body).0, 404);
    assert_eq!(
        send(HOST, &url, "Transfer-Encoding: chunked\r\n", b"0\r\n\r\n").0,
        411
    );
    // A key that is not known: refused after the head alone.
    let mut wrong = body.clone();
    wrong[1] ^= 1;
    assert_eq!(send(HOST, &url, &length, &wrong).0, 403);

    let mut s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    let req = format!(
        "GET /spel HTTP/1.1\r\nHost: ada.{ZONE}\r\nAccept: {MEDIA_PACKAGE}\r\nConnection: close\r\n\r\n"
    );
    s.write_all(req.as_bytes()).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    assert!(out.ends_with(&packed), "the package as it was sent");
    server.stop();
    let _ = std::fs::remove_dir_all(dir);
}
