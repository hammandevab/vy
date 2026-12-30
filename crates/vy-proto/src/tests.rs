//! Spec tests for §7, against an in-process HTTP server on loopback.

use crate::test_server::{Request, Response, TestServer};
use crate::*;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vy_manifest::{
    key_file, Draft, Grant, Hash, Package, PackageError, Problem, ResourceInput, SigningKey,
};

/// RFC 8032 §7.1 test vector 1: a publicly known key, never a secret.
const SEED_A: [u8; 32] = [
    0x9d, 0x61, 0xb1, 0x9d, 0xef, 0xfd, 0x5a, 0x60, 0xba, 0x84, 0x4a, 0xf4, 0x92, 0xec, 0x2c, 0xc4,
    0x44, 0x49, 0xc5, 0x69, 0x7b, 0x32, 0x69, 0x19, 0x70, 0x3b, 0xac, 0x03, 0x1c, 0xae, 0x7f, 0x60,
];

fn key(seed: u8) -> SigningKey {
    if seed == 0 {
        SigningKey::from_seed(&SEED_A)
    } else {
        SigningKey::from_seed(&[seed; 32])
    }
}

fn module() -> Vec<u8> {
    wat::parse_str(
        r#"(module (memory (export "memory") 2)
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param i32 i32 i32 i32 i32) (result i32) i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 0))"#,
    )
    .unwrap()
}

fn png(w: u32, h: u32) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    b.extend_from_slice(&13u32.to_be_bytes());
    b.extend_from_slice(b"IHDR");
    b.extend_from_slice(&w.to_be_bytes());
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    b
}

fn draft() -> Draft {
    Draft::from_json(include_str!("../../../conformance/manifests/hello.json")).unwrap()
}

/// A signed package with one PNG resource.
fn package(key: &SigningKey, next_key_id: Option<&str>) -> Package {
    let mut d = draft();
    d.next_key_id = next_key_id.map(str::to_string);
    let res = vec![ResourceInput {
        mime: "image/png".into(),
        bytes: png(32, 16),
        size_hint: None,
    }];
    let wasm = module();
    let mut manifest = d.finish(&wasm, &res);
    manifest.sign(key);
    let p = Package {
        manifest,
        module: wasm,
        resources: res.into_iter().map(|r| r.bytes).collect(),
    };
    assert!(p.validate().is_empty());
    p
}

/// What the test site serves; tests mutate it between fetches.
struct Site {
    packages: HashMap<String, Package>,
    form: Form,
    cache_control: Option<String>,
    etag: bool,
    keys: String,
    /// Bytes to serve for a hash instead of the real ones.
    blob_override: HashMap<Hash, Vec<u8>>,
    /// Paths that redirect: path -> Location.
    redirects: HashMap<String, String>,
    /// Paths served as something else: path -> (content type, body).
    other: HashMap<String, (String, Vec<u8>)>,
}

impl Site {
    fn new(p: Package, form: Form, keys: &[SigningKey]) -> Arc<Mutex<Site>> {
        let mut packages = HashMap::new();
        packages.insert("/hello".to_string(), p);
        Arc::new(Mutex::new(Site {
            packages,
            form,
            cache_control: Some("max-age=60".into()),
            etag: true,
            keys: key_file(&keys.iter().map(|k| k.public()).collect::<Vec<_>>()),
            blob_override: HashMap::new(),
            redirects: HashMap::new(),
            other: HashMap::new(),
        }))
    }
}

fn handle(site: &Arc<Mutex<Site>>, req: &Request) -> Response {
    let site = site.lock().unwrap();
    if let Some(location) = site.redirects.get(&req.path) {
        return Response::new(302).header("Location", location);
    }
    if let Some((ct, body)) = site.other.get(&req.path) {
        return Response::ok(ct, body.clone());
    }
    if req.path == WELL_KNOWN_KEY_PATH {
        return Response::ok("text/plain", site.keys.clone());
    }
    if let Some(hex) = req.path.strip_prefix(BLOB_PATH_PREFIX) {
        let Some(hash) = vy_manifest::from_hex::<32>(hex).map(Hash) else {
            return Response::new(404);
        };
        if let Some(b) = site.blob_override.get(&hash) {
            return Response::ok("application/octet-stream", b.clone());
        }
        for p in site.packages.values() {
            if p.manifest.module.hash == hash {
                return Response::ok("application/wasm", p.module.clone());
            }
            for (r, bytes) in p.manifest.resources.iter().zip(&p.resources) {
                if r.hash == hash {
                    return Response::ok(&r.mime, bytes.clone());
                }
            }
        }
        return Response::new(404);
    }
    let Some(p) = site.packages.get(&req.path) else {
        return Response::new(404);
    };
    let (media, body) = match site.form {
        Form::Manifest => (MEDIA_MANIFEST, p.manifest.encode().unwrap()),
        Form::Package => (MEDIA_PACKAGE, p.pack().unwrap()),
    };
    // The ETag names the body, signature included, so a re-signed page
    // revalidates to new bytes.
    let etag = format!("\"{}\"", Hash::of(&body).hex());
    if site.etag && req.header("if-none-match") == Some(etag.as_str()) {
        return Response::new(304).header("ETag", &etag);
    }
    let mut resp = Response::ok(media, body);
    if site.etag {
        resp = resp.header("ETag", &etag);
    }
    if let Some(cc) = &site.cache_control {
        resp = resp.header("Cache-Control", cc);
    }
    resp
}

fn serve(site: &Arc<Mutex<Site>>) -> TestServer {
    let site = Arc::clone(site);
    TestServer::start(move |req| handle(&site, req))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-proto-test-{name}-{}-{}",
        std::process::id(),
        cache::now_secs()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn fetcher(name: &str) -> (Fetcher, PathBuf) {
    let dir = temp_dir(name);
    (Fetcher::new(Options::new(&dir)).unwrap(), dir)
}

fn addr(server: &TestServer, path: &str) -> Address {
    Address::parse(&format!("vy://localhost:{}{path}", server.port())).unwrap()
}

/// A TXT resolver the tests script: an answer per name, and a count of
/// lookups so a test can assert that none was made.
#[derive(Clone, Debug, Default)]
struct FakeResolver(Arc<Mutex<FakeDns>>);

#[derive(Debug, Default)]
struct FakeDns {
    answers: HashMap<String, Result<Vec<String>, DnsError>>,
    lookups: Vec<String>,
}

impl FakeResolver {
    fn set(&self, name: &str, answer: Result<Vec<String>, DnsError>) {
        self.0
            .lock()
            .unwrap()
            .answers
            .insert(name.to_string(), answer);
    }

    fn lookups(&self) -> Vec<String> {
        self.0.lock().unwrap().lookups.clone()
    }
}

impl TxtResolver for FakeResolver {
    fn txt(&self, name: &str) -> Result<Vec<String>, DnsError> {
        let mut dns = self.0.lock().unwrap();
        dns.lookups.push(name.to_string());
        dns.answers
            .get(name)
            .cloned()
            .unwrap_or_else(|| Ok(Vec::new()))
    }
}

/// A [`FakeResolver`] whose answers wait: a lookup is counted when it
/// arrives and answered only once the test lets the lookups go.
#[derive(Clone, Debug, Default)]
struct HeldResolver {
    dns: FakeResolver,
    open: Arc<(Mutex<bool>, std::sync::Condvar)>,
}

impl HeldResolver {
    fn release(&self) {
        *self.open.0.lock().unwrap() = true;
        self.open.1.notify_all();
    }
}

impl TxtResolver for HeldResolver {
    fn txt(&self, name: &str) -> Result<Vec<String>, DnsError> {
        let answer = self.dns.txt(name);
        let mut open = self.open.0.lock().unwrap();
        while !*open {
            open = self.open.1.wait(open).unwrap();
        }
        answer
    }
}

/// Plumbing that lets a test address a loopback server by a remote name:
/// every host resolves to the server's port on 127.0.0.1, and the plain
/// TCP connection reports itself as TLS so an `https://` request goes
/// through. Only tests build agents this way; the product's agent uses
/// ureq's resolver and rustls. Names that resolve as a test says are
/// [`crate::test_net`]'s.
mod remote {
    use crate::net::Net;
    use crate::test_net::PretendTls;
    use std::net::SocketAddr;
    use ureq::config::Config;
    use ureq::unversioned::resolver::{ResolvedSocketAddrs, Resolver};
    use ureq::unversioned::transport::{Connector, NextTimeout, TcpConnector};
    use ureq::{http, Error};

    pub(crate) use crate::test_net::net_with_hosts;

    #[derive(Debug)]
    struct Loopback(u16);

    impl Resolver for Loopback {
        fn resolve(
            &self,
            _uri: &http::Uri,
            _config: &Config,
            _timeout: NextTimeout,
        ) -> Result<ResolvedSocketAddrs, Error> {
            let mut addrs = self.empty();
            addrs.push(SocketAddr::from(([127, 0, 0, 1], self.0)));
            Ok(addrs)
        }
    }

    /// Agents with `config` whose every connection goes to `port` on
    /// loopback, in plain HTTP, whatever the URL says: every name resolves
    /// to 127.0.0.1, so every page is on loopback (SPEC-9.5.3).
    pub fn net(config: Config, port: u16) -> Net {
        Net::with_parts(
            config,
            TcpConnector::default().chain(PretendTls),
            Loopback(port),
        )
    }
}

/// A fetcher that reaches `server` under any host name, with `resolver`
/// answering its TXT lookups.
fn remote_fetcher(name: &str, server: &TestServer, resolver: &FakeResolver) -> (Fetcher, PathBuf) {
    let dir = temp_dir(name);
    let options = Options::new(&dir);
    let net = remote::net(Fetcher::test_config(&options), server.port());
    (
        Fetcher::with_parts(options, Box::new(resolver.clone()), net).unwrap(),
        dir,
    )
}

/// SPEC-7.1.1: vy://host/path?q becomes https://host/path?q with the Accept header.
#[test]
fn spec_7_1_1_translation() {
    assert_eq!(
        to_https("vy://exempel.se/butik?x=1").as_deref(),
        Some("https://exempel.se/butik?x=1")
    );
    assert_eq!(
        to_https("vy://exempel.se:8443/").as_deref(),
        Some("https://exempel.se:8443/")
    );
    assert_eq!(to_https("https://exempel.se/"), None);
    let a = Address::parse("vy://Exempel.SE:443").unwrap();
    assert_eq!(a.to_string(), "vy://exempel.se/");
    assert_eq!(a.origin(), "vy://exempel.se");
    assert_eq!(a.port(), 443);
    assert_eq!(a.path(), "/");
    let b = Address::parse("vy://exempel.se:8443/a/b?c=d").unwrap();
    assert_eq!(b.origin(), "vy://exempel.se:8443");
    assert_eq!(b.query(), Some("c=d"));
    assert_eq!(b.fetch_url(), "https://exempel.se:8443/a/b?c=d");
    assert_eq!(
        Address::parse("vy://[::1]:8080/x").unwrap().fetch_url(),
        "http://[::1]:8080/x"
    );
    for bad in [
        "https://exempel.se/",
        "vy://",
        "vy:///path",
        "vy://user@host/",
        "vy://host:0/",
        "vy://host:70000/",
        "vy://host:08/",
        "vy://hos t/",
        "vy://exempel.se/sida#avsnitt",
        "vy://exämpel.se/",
    ] {
        assert!(Address::parse(bad).is_err(), "{bad}");
    }
    assert_eq!(
        ACCEPT,
        "application/vy-package+zstd, application/vy-manifest+cbor"
    );
    // The header actually sent is exactly that.
    let site = Site::new(package(&key(0), None), Form::Package, &[key(0)]);
    let server = serve(&site);
    let (f, dir) = fetcher("accept");
    f.fetch(&addr(&server, "/hello")).unwrap();
    let first = &server.requests()[0];
    assert_eq!(first.path, "/hello");
    assert_eq!(first.header("accept"), Some(ACCEPT));
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.1.2: fragments are not allowed.
#[test]
fn spec_7_1_2_no_fragments() {
    assert_eq!(to_https("vy://exempel.se/sida#avsnitt"), None);
    assert_eq!(
        Address::parse("vy://exempel.se/sida#"),
        Err(AddressError::Fragment)
    );
}

/// SPEC-7.2.1, SPEC-8.1.2: a response is the whole package or the bare
/// manifest with addresses to module and resources; both give the same
/// page, and an entry without `url` is fetched from `/_vy/<64 hex>`
/// relative to the manifest.
#[test]
fn spec_7_2_1_media_types() {
    assert_eq!(MEDIA_PACKAGE, "application/vy-package+zstd");
    assert_eq!(MEDIA_MANIFEST, "application/vy-manifest+cbor");
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Package, &[key(0)]);
    let server = serve(&site);
    let (f, dir) = fetcher("forms");
    let whole = f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(whole.form, Form::Package);
    assert_eq!(whole.package, p);
    assert_eq!(whole.identity, p.identity());
    assert!(whole.trusted());
    // Page, key discovery and the key log (SPEC-7.6.2).
    assert_eq!(whole.requests, 3);

    site.lock().unwrap().form = Form::Manifest;
    let (g, dir2) = fetcher("forms2");
    let bare = g.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(bare.form, Form::Manifest);
    assert_eq!(bare.package, p);
    // Manifest, module, resource, keys, key log.
    assert_eq!(bare.requests, 5);
    let paths: Vec<String> = server.requests().iter().map(|r| r.path.clone()).collect();
    assert!(p.manifest.module.url.is_none() && p.manifest.resources[0].url.is_none());
    assert!(paths.contains(&format!("/_vy/{}", p.manifest.module.hash.hex())));
    assert!(paths.contains(&format!("/_vy/{}", p.manifest.resources[0].hash.hex())));
    assert_eq!(BLOB_PATH_PREFIX, "/_vy/");
    assert_eq!(p.manifest.module.hash.hex().len(), 64);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}

/// SPEC-7.1.3: TLS is required; localhost is the only exception. A hop to
/// a plain `http://` host is refused before anything is connected.
#[test]
fn spec_7_1_3_tls_required() {
    assert_eq!(
        Address::parse("vy://exempel.se/").unwrap().fetch_url(),
        "https://exempel.se/"
    );
    assert!(Address::parse("vy://localhost/").unwrap().is_localhost());
    assert!(Address::parse("vy://127.0.0.1/").unwrap().is_localhost());
    assert!(!Address::parse("vy://localhost.example/")
        .unwrap()
        .is_localhost());

    let site = Site::new(package(&key(0), None), Form::Package, &[key(0)]);
    site.lock()
        .unwrap()
        .redirects
        .insert("/plain".into(), "http://example.invalid/hello".into());
    let server = serve(&site);
    let (f, dir) = fetcher("tls");
    match f.fetch(&addr(&server, "/plain")) {
        Err(Error::TlsRequired { url }) => assert_eq!(url, "http://example.invalid/hello"),
        other => panic!("expected TlsRequired, got {other:?}"),
    }
    // Only the redirecting request reached a server; `.invalid` was never resolved.
    assert_eq!(server.requests().len(), 1);
    // 127.0.0.1 is loopback too.
    let a = Address::parse(&format!("vy://127.0.0.1:{}/hello", server.port())).unwrap();
    assert!(f.fetch(&a).unwrap().trusted());

    // The exception belongs to the page's own address, not to every hop:
    // a remote page must not be able to point a redirect or a blob URL at
    // `http://localhost:<port>/...` on the user's machine (review 0003).
    let url = |s: &str| HttpUrl::parse(s).unwrap();
    for local in [
        "http://localhost:8080/x",
        "http://127.0.0.1/x",
        "http://[::1]:1/",
    ] {
        assert!(transport_allowed(true, &url(local)), "{local}");
        assert!(!transport_allowed(false, &url(local)), "{local}");
    }
    for remote in ["http://example.com/", "http://localhost.example/"] {
        assert!(!transport_allowed(true, &url(remote)), "{remote}");
        assert!(!transport_allowed(false, &url(remote)), "{remote}");
    }
    for secure in ["https://example.com/", "https://localhost:1/"] {
        assert!(transport_allowed(true, &url(secure)), "{secure}");
        assert!(transport_allowed(false, &url(secure)), "{secure}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.2.2, SPEC-1.1.1: a response with another media type (e.g. HTML)
/// is never rendered: the fetch fails naming the type.
#[test]
fn spec_7_2_2_other_media_type_not_rendered() {
    let site = Site::new(package(&key(0), None), Form::Package, &[key(0)]);
    site.lock().unwrap().other.insert(
        "/page.html".into(),
        (
            "text/html; charset=utf-8".into(),
            b"<html>no</html>".to_vec(),
        ),
    );
    site.lock().unwrap().other.insert(
        "/data".into(),
        ("application/octet-stream".into(), vec![0; 10]),
    );
    let server = serve(&site);
    let (f, dir) = fetcher("notvy");
    match f.fetch(&addr(&server, "/page.html")) {
        Err(Error::NotVy { media_type, url }) => {
            assert_eq!(media_type, "text/html");
            assert!(url.ends_with("/page.html"));
        }
        other => panic!("expected NotVy, got {other:?}"),
    }
    assert!(matches!(
        f.fetch(&addr(&server, "/data")),
        Err(Error::NotVy { media_type, .. }) if media_type == "application/octet-stream"
    ));
    assert!(matches!(
        f.fetch(&addr(&server, "/missing")),
        Err(Error::Status { status: 404, .. })
    ));
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.3.1: modules and resources are cached by SHA-256, not URL; a
/// matching hash is never refetched; bytes are verified on read.
#[test]
fn spec_7_3_1_content_addressed_cache() {
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Manifest, &[key(0)]);
    // No HTTP caching of the manifest: every fetch asks the server again.
    site.lock().unwrap().cache_control = None;
    site.lock().unwrap().etag = false;
    let server = serve(&site);
    let module_path = format!("/_vy/{}", p.manifest.module.hash.hex());
    let res_path = format!("/_vy/{}", p.manifest.resources[0].hash.hex());
    let (f, dir) = fetcher("blobs");
    f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(server.count(&module_path), 1);
    assert_eq!(server.count(&res_path), 1);
    let second = f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(server.count("/hello"), 2);
    assert_eq!(server.count(&module_path), 1, "module refetched");
    assert_eq!(server.count(&res_path), 1, "resource refetched");
    assert_eq!(second.package, p);
    assert!(f.blobs().contains(&p.manifest.module.hash));

    // Another page using the same module under another URL: not fetched.
    let mut other = p.clone();
    other.manifest.name = "Annan sida".into();
    other.manifest.module.url = Some("/elsewhere/module.wasm".into());
    other.manifest.sign(&key(0));
    site.lock()
        .unwrap()
        .packages
        .insert("/other".into(), other.clone());
    let third = f.fetch(&addr(&server, "/other")).unwrap();
    assert_eq!(third.package.module, p.module);
    assert_eq!(server.count("/elsewhere/module.wasm"), 0);
    assert_eq!(server.count(&module_path), 1);

    // A tampered cache file is a miss: verified on read, then refetched.
    std::fs::write(
        dir.join("blobs").join(p.manifest.module.hash.hex()),
        b"tampered",
    )
    .unwrap();
    f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(server.count(&module_path), 2);

    // A server answering a hash URL with other bytes is refused (SPEC-9.4.1).
    let (g, dir2) = fetcher("blobs2");
    site.lock()
        .unwrap()
        .blob_override
        .insert(p.manifest.module.hash, vec![0; p.module.len()]);
    match g.fetch(&addr(&server, "/hello")) {
        Err(Error::HashMismatch { expected, .. }) => {
            assert_eq!(expected, p.manifest.module.hash)
        }
        other => panic!("expected HashMismatch, got {other:?}"),
    }
    assert!(!g.blobs().contains(&p.manifest.module.hash));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
}

/// SPEC-4.1.5, SPEC-9.4.1: a file kept from before is held to the size the
/// manifest says, before the next one is looked at: a manifest that calls
/// a large file a byte long and names it many times gets it not once.
#[test]
fn spec_4_1_5_a_kept_file_is_held_to_its_size_too() {
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Manifest, &[key(0)]);
    let mut liar = p.clone();
    let mut one = liar.manifest.resources[0].clone();
    one.size = 1;
    liar.manifest.resources = vec![one; 40];
    liar.manifest.sign(&key(0));
    site.lock().unwrap().packages.insert("/liar".into(), liar);
    let server = serve(&site);
    let (f, dir) = fetcher("sized");
    // Kept by the page that tells the truth.
    f.fetch(&addr(&server, "/hello")).unwrap();
    let real = p.resources[0].len() as u64;
    match f.fetch(&addr(&server, "/liar")) {
        Err(Error::SizeMismatch {
            declared, actual, ..
        }) => assert_eq!((declared, actual), (1, real)),
        other => panic!("expected SizeMismatch, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-4.1.4, SPEC-4.1.5, SPEC-7.2.1: in the bare-manifest form the sizes
/// the manifest declares bound what the client downloads, and they are
/// checked before the first blob request. A manifest claiming a 1 TB
/// module used to make the client read whatever the blob URL streamed
/// until the hash check at the end (review 0003: 300 MB buffered from a
/// loopback server before it gave up).
#[test]
fn spec_4_1_4_declared_sizes_bound_blob_downloads() {
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Manifest, &[key(0)]);
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let module_path = format!("/_vy/{}", p.manifest.module.hash.hex());
    let (f, dir) = fetcher("declared");

    let mut huge = p.clone();
    huge.manifest.module.size = 1 << 40;
    huge.manifest.sign(&key(0));
    site.lock().unwrap().packages.insert("/huge".into(), huge);
    match f.fetch(&addr(&server, "/huge")) {
        Err(Error::Invalid(problems)) => assert!(
            matches!(problems.as_slice(), [Problem::ModuleTooLarge { .. }]),
            "{problems:?}"
        ),
        other => panic!("expected Invalid, got {other:?}"),
    }
    assert_eq!(server.count(&module_path), 0, "no blob was requested");

    let mut wide = p.clone();
    wide.manifest.resources[0].size = u64::MAX;
    wide.manifest.sign(&key(0));
    site.lock().unwrap().packages.insert("/wide".into(), wide);
    match f.fetch(&addr(&server, "/wide")) {
        Err(Error::Invalid(problems)) => assert!(
            matches!(
                problems.as_slice(),
                [
                    Problem::ResourceTooLarge { .. },
                    Problem::ResourcesTooLarge { .. }
                ]
            ),
            "{problems:?}"
        ),
        other => panic!("expected Invalid, got {other:?}"),
    }
    assert_eq!(server.count(&module_path), 0);
    assert_eq!(server.requests().len(), 2, "only the two manifests");
    const _: () = assert!(MAX_BLOB_BYTES <= vy_manifest::MAX_PACKAGE_BYTES);

    // The honest manifest still works, and its blob is fetched once.
    assert!(f.fetch(&addr(&server, "/hello")).unwrap().trusted());
    assert_eq!(server.count(&module_path), 1);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.3.2: `revalidate` asks the server even while the stored manifest
/// is fresh: one conditional request each time, the same hash while the
/// page is unchanged (304), a new one once it changed, and `fetch` right
/// after loads the new page. The client's live reload is built on it.
#[test]
fn spec_7_3_2_revalidate_ignores_freshness() {
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Manifest, &[key(0)]);
    let server = serve(&site);
    let (f, _dir) = fetcher("revalidate");
    let at = addr(&server, "/hello");
    f.fetch(&at).unwrap();
    let a = f.revalidate(&at).unwrap();
    let b = f.revalidate(&at).unwrap();
    assert_eq!(a, b, "unchanged");
    let conditional = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/hello" && r.header("if-none-match").is_some())
        .count();
    assert_eq!(conditional, 2, "both asked the server, both conditional");
    let mut changed = p.clone();
    changed.manifest.name = "Ny version".into();
    changed.manifest.sign(&key(0));
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), changed.clone());
    let c = f.revalidate(&at).unwrap();
    assert_ne!(c, a, "changed");
    assert_eq!(f.fetch(&at).unwrap().package.manifest.name, "Ny version");
}

/// SPEC-7.3.2, SPEC-7.4.4, SPEC-7.4.5, SPEC-7.6.2: live reload's
/// conditional GET (`Fetcher::revalidate`) decides nothing about trust: it
/// asks no DNS, fetches neither the key file nor the key log, and pins
/// nothing, so the reload that follows a change goes through `fetch` and
/// its trust decision like any visit. A first visit without a TXT record
/// stays restricted and asks DNS again; a pinned origin whose server now
/// signs with another key (and lists it) is `UnknownKey`, not re-pinned.
#[test]
fn spec_7_3_2_revalidate_keeps_the_trust_path() {
    let publisher = key(0);
    let stranger = key(4);
    let site = Site::new(
        package(&publisher, None),
        Form::Package,
        std::slice::from_ref(&publisher),
    );
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let name = vy_manifest::dns_txt_name(a.host());
    let mut log = vy_manifest::KeyLog::default();
    log.append("exempel.test", publisher.public(), "2026-11-05");
    site.lock().unwrap().other.insert(
        WELL_KNOWN_LOG_PATH.into(),
        ("text/plain".into(), log.text().into_bytes()),
    );
    let dns = FakeResolver::default();
    let (f, dir) = remote_fetcher("revalidate-trust", &server, &dns);
    let trust_requests = || {
        (
            server.count(WELL_KNOWN_KEY_PATH),
            server.count(WELL_KNOWN_LOG_PATH),
        )
    };

    // First visit, no TXT record: restricted, nothing pinned.
    let first = f.fetch(&a).unwrap();
    assert_eq!(
        first.restriction(),
        Some(&Restriction::DnsNoRecord { name: name.clone() })
    );
    assert_eq!(dns.lookups().len(), 1);
    let before = trust_requests();
    let v1 = f.revalidate(&a).unwrap();
    assert_eq!(dns.lookups().len(), 1, "revalidate asks no DNS");
    assert_eq!(trust_requests(), before, "nor the key file or the log");
    assert!(!f.keys().has_pins(&a.origin()), "and pins nothing");
    let again = f.fetch(&a).unwrap();
    assert!(!again.trusted());
    assert_eq!(dns.lookups().len(), 2, "the reload asks DNS again");

    // With the record: trusted and pinned to the publisher alone.
    dns.set(
        &name,
        Ok(vec![vy_manifest::dns_txt_record(&publisher.public())]),
    );
    assert!(f.fetch(&a).unwrap().trusted());
    let pinned = |f: &Fetcher| {
        f.keys()
            .origin(&a.origin())
            .unwrap()
            .pinned
            .keys()
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(pinned(&f), [publisher.public().key_id()]);
    let lookups = dns.lookups().len();

    // The server now signs with another key and lists it: revalidate sees
    // the change and leaves the pins alone; the reload is restricted.
    {
        let mut s = site.lock().unwrap();
        s.packages.insert("/hello".into(), package(&stranger, None));
        s.keys = key_file(&[publisher.public(), stranger.public()]);
    }
    let before = trust_requests();
    let v2 = f.revalidate(&a).unwrap();
    assert_ne!(v1, v2, "the change is seen");
    assert_eq!(trust_requests(), before);
    assert_eq!(pinned(&f), [publisher.public().key_id()]);
    let reloaded = f.fetch(&a).unwrap();
    assert!(!reloaded.trusted());
    assert!(matches!(
        reloaded.restriction(),
        Some(Restriction::UnknownKey { key_id }) if *key_id == stranger.public().key_id()
    ));
    assert_eq!(pinned(&f), [publisher.public().key_id()], "not re-pinned");
    assert_eq!(dns.lookups().len(), lookups, "a pinned origin asks no DNS");
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.3.2: manifests use ordinary HTTP caching: `max-age` serves from
/// disk without a request, `ETag` revalidates with 304, `no-store` never.
#[test]
fn spec_7_3_2_manifest_http_cache() {
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Manifest, &[key(0)]);
    let server = serve(&site);
    let (f, dir) = fetcher("http");
    let first = f.fetch(&addr(&server, "/hello")).unwrap();
    // Manifest, key file, key log (SPEC-7.6.2), module, resource.
    assert_eq!(first.requests, 5);
    // Fresh for 60 s: no request at all.
    let second = f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(second.requests, 0);
    assert_eq!(second.package, p);
    assert_eq!(server.count("/hello"), 1);

    // Stale at once, with ETag: one conditional request, answered 304.
    site.lock().unwrap().cache_control = Some("max-age=0".into());
    let (g, dir2) = fetcher("http2");
    g.fetch(&addr(&server, "/hello")).unwrap();
    let third = g.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(third.requests, 1);
    assert_eq!(third.package, p);
    let conditional = server
        .requests()
        .into_iter()
        .filter(|r| r.path == "/hello" && r.header("if-none-match").is_some())
        .count();
    assert_eq!(conditional, 1);

    // The page changes: the ETag no longer matches, the new manifest is used.
    let mut changed = p.clone();
    changed.manifest.name = "Ny version".into();
    changed.manifest.sign(&key(0));
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), changed.clone());
    let fourth = g.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(fourth.package.manifest.name, "Ny version");
    assert_eq!(fourth.requests, 1, "module and resource are unchanged");

    // no-store: refetched every time, with the body.
    site.lock().unwrap().cache_control = Some("no-store".into());
    site.lock().unwrap().etag = false;
    let (h, dir3) = fetcher("http3");
    h.fetch(&addr(&server, "/hello")).unwrap();
    let before = server.count("/hello");
    let again = h.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(again.requests, 1);
    assert_eq!(server.count("/hello"), before + 1);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
    let _ = std::fs::remove_dir_all(dir3);
}

/// SPEC-7.4.1: the Ed25519 signature covers the canonical CBOR without
/// `sig`: a manifest altered after signing is not trusted, the identity
/// does not depend on the signature.
#[test]
fn spec_7_4_1_signature_scope() {
    let p = package(&key(0), None);
    let mut altered = p.clone();
    altered.manifest.name = "Ändrad efter signering".into();
    assert_eq!(altered.manifest.sig, p.manifest.sig);
    let site = Site::new(altered.clone(), Form::Package, &[key(0)]);
    let server = serve(&site);
    let (f, dir) = fetcher("scope");
    let fetched = f.fetch(&addr(&server, "/hello")).unwrap();
    assert!(!fetched.trusted());
    assert_eq!(fetched.key_id, key(0).public().key_id());
    // Signing again with any key leaves the identity alone.
    let mut resigned = altered.clone();
    resigned.manifest.sign(&key(5));
    assert_eq!(resigned.identity(), altered.identity());
    assert_ne!(resigned.manifest.sig, altered.manifest.sig);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.2: the publisher key is read from `/.well-known/vy-key` on the
/// first visit and pinned; later visits use the pin and never ask again.
/// (The DNS TXT half is `spec_7_4_2_dns_txt_must_agree` below.)
#[test]
fn spec_7_4_2_key_discovery() {
    let p = package(&key(0), None);
    let site = Site::new(p.clone(), Form::Package, &[key(0), key(9)]);
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let (f, dir) = fetcher("tofu");
    let a = addr(&server, "/hello");
    let first = f.fetch(&a).unwrap();
    assert!(first.trusted());
    assert_eq!(server.count(WELL_KNOWN_KEY_PATH), 1);
    let pinned = f.keys().origin(&a.origin()).cloned().unwrap();
    assert_eq!(pinned.pinned.len(), 2, "every published key is pinned");

    // Same origin again: the pin answers, no discovery.
    f.fetch(&a).unwrap();
    assert_eq!(server.count(WELL_KNOWN_KEY_PATH), 1);

    // A key that appears on the site later, unannounced, is not believed.
    let mut other = p.clone();
    other.manifest.sign(&key(7));
    site.lock().unwrap().keys = key_file(&[key(0).public(), key(7).public()]);
    site.lock().unwrap().packages.insert("/hello".into(), other);
    let later = f.fetch(&a).unwrap();
    assert!(!later.trusted());
    assert_eq!(server.count(WELL_KNOWN_KEY_PATH), 1);

    // A first visit to an origin whose key file lacks the signing key.
    site.lock().unwrap().keys = key_file(&[key(0).public()]);
    let (g, dir2) = fetcher("tofu2");
    assert!(!g.fetch(&a).unwrap().trusted());
    assert!(
        g.keys().has_pins(&a.origin()),
        "published keys are pinned anyway"
    );
    // A first visit without any key file: untrusted, nothing pinned.
    site.lock().unwrap().keys.clear();
    let (h, dir3) = fetcher("tofu3");
    let none = h.fetch(&a).unwrap();
    assert!(!none.trusted());
    assert!(!h.keys().has_pins(&a.origin()));
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(dir2);
    let _ = std::fs::remove_dir_all(dir3);
}

/// SPEC-7.4.2, SPEC-7.4.5: on the first visit of a remote origin the key
/// file and the TXT records at `_vy.<host>` must agree: only keys in both
/// are pinned and only one of them makes the page trusted. A record that
/// names another key, no `v=vy1` record at all, or a lookup that fails is
/// restricted mode with the reason, nothing pinned, and the next visit asks
/// again. A pinned origin never asks DNS again, and loopback never asks at
/// all (SPEC-7.1.3).
#[test]
fn spec_7_4_2_dns_txt_must_agree() {
    let publisher = key(0);
    let backup = key(9);
    let stranger = key(4);
    let site = Site::new(
        package(&publisher, None),
        Form::Package,
        &[publisher.clone(), backup.clone()],
    );
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    assert!(!a.is_localhost());
    let name = "_vy.exempel.test";
    assert_eq!(vy_manifest::dns_txt_name(a.host()), name);

    // Agree: the record names the publisher; the backup key is only in the
    // key file and is not pinned.
    let dns = FakeResolver::default();
    dns.set(
        name,
        Ok(vec![
            "v=spf1 -all".into(),
            vy_manifest::dns_txt_record(&publisher.public()),
        ]),
    );
    let (f, dir) = remote_fetcher("dns-agree", &server, &dns);
    let first = f.fetch(&a).unwrap();
    assert!(first.trusted(), "{:?}", first.restriction());
    assert_eq!(first.restriction(), None);
    assert_eq!(dns.lookups(), [name]);
    let pins = f.keys().origin(&a.origin()).cloned().unwrap();
    assert_eq!(
        pins.pinned.keys().collect::<Vec<_>>(),
        [&publisher.public().key_id()],
        "only the key both sources publish is pinned"
    );
    // Pinned: no lookup on the next visit, and a page signed by the
    // backup key is not trusted even though the key file lists it.
    assert!(f.fetch(&a).unwrap().trusted());
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&backup, None));
    let by_backup = f.fetch(&a).unwrap();
    assert!(!by_backup.trusted());
    assert!(matches!(
        by_backup.restriction(),
        Some(Restriction::UnknownKey { key_id }) if *key_id == backup.public().key_id()
    ));
    assert_eq!(dns.lookups().len(), 1, "a pinned origin never asks DNS");
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&publisher, None));

    // Mismatch: the record names a key the key file does not have.
    let dns = FakeResolver::default();
    dns.set(
        name,
        Ok(vec![vy_manifest::dns_txt_record(&stranger.public())]),
    );
    let (g, dir2) = remote_fetcher("dns-mismatch", &server, &dns);
    let mismatch = g.fetch(&a).unwrap();
    assert!(!mismatch.trusted());
    assert_eq!(
        mismatch.restriction(),
        Some(&Restriction::DnsMismatch { name: name.into() })
    );
    assert!(!g.keys().has_pins(&a.origin()), "nothing is pinned");
    assert!(mismatch
        .restriction()
        .unwrap()
        .to_string()
        .contains("SPEC-7.4.5"));
    assert!(mismatch.grants().iter().all(|(_, g)| *g == Grant::Denied));

    // Missing: no record, or only records of other forms.
    for records in [vec![], vec!["v=spf1 -all".to_string()]] {
        let dns = FakeResolver::default();
        dns.set(name, Ok(records));
        let (h, dir3) = remote_fetcher("dns-missing", &server, &dns);
        let missing = h.fetch(&a).unwrap();
        assert!(!missing.trusted());
        assert_eq!(
            missing.restriction(),
            Some(&Restriction::DnsNoRecord { name: name.into() })
        );
        assert!(!h.keys().has_pins(&a.origin()));
        let _ = std::fs::remove_dir_all(dir3);
    }

    // The lookup fails: restricted, fail closed, and asked again next time.
    let dns = FakeResolver::default();
    dns.set(name, Err(DnsError::Timeout));
    let (t, dir4) = remote_fetcher("dns-timeout", &server, &dns);
    let timed_out = t.fetch(&a).unwrap();
    assert!(!timed_out.trusted());
    assert_eq!(
        timed_out.restriction(),
        Some(&Restriction::DnsFailed {
            name: name.into(),
            error: DnsError::Timeout
        })
    );
    assert!(!t.keys().has_pins(&a.origin()));
    dns.set(
        name,
        Ok(vec![vy_manifest::dns_txt_record(&publisher.public())]),
    );
    assert!(t.fetch(&a).unwrap().trusted(), "the next visit asks again");
    assert_eq!(dns.lookups().len(), 2);

    // The signing key is in DNS but not in the key file: not pinned.
    let dns = FakeResolver::default();
    dns.set(
        name,
        Ok(vec![
            vy_manifest::dns_txt_record(&publisher.public()),
            vy_manifest::dns_txt_record(&stranger.public()),
        ]),
    );
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&stranger, None));
    let (s, dir5) = remote_fetcher("dns-half", &server, &dns);
    let half = s.fetch(&a).unwrap();
    assert!(!half.trusted());
    assert!(matches!(
        half.restriction(),
        Some(Restriction::KeyNotPublished { key_id }) if *key_id == stranger.public().key_id()
    ));
    assert_eq!(
        s.keys()
            .origin(&a.origin())
            .unwrap()
            .pinned
            .keys()
            .collect::<Vec<_>>(),
        [&publisher.public().key_id()]
    );
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&publisher, None));

    // Loopback has no DNS: the key file alone, no lookup (SPEC-7.1.3).
    let dns = FakeResolver::default();
    let dir6 = temp_dir("dns-local");
    let l = Fetcher::with_resolver(Options::new(&dir6), Box::new(dns.clone())).unwrap();
    let local = l.fetch(&addr(&server, "/hello")).unwrap();
    assert!(local.trusted());
    assert!(dns.lookups().is_empty());
    for d in [dir, dir2, dir4, dir5, dir6] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-7.4.3: a page without a valid signature runs in restricted mode:
/// no capability is granted, not even those granted automatically. The
/// grants come from `Fetched::grants` alone: the trust token behind them is
/// private to `Fetched` and made by signature verification, so a shell
/// holding the manifest's requests cannot grant past the trust decision.
#[test]
fn spec_7_4_3_restricted_mode() {
    let mut d = draft();
    d.capabilities.ime = Some(vy_manifest::Empty {});
    d.capabilities.storage = Some(vy_manifest::StorageRequest { quota_kb: 64 });
    let wasm = module();
    let mut manifest = d.finish(&wasm, &[]);
    manifest.sign(&key(0));
    let good = Package {
        manifest,
        module: wasm,
        resources: vec![],
    };
    let mut bad = good.clone();
    bad.manifest.sig.as_mut().unwrap().bytes.0[0] ^= 1;

    let site = Site::new(bad, Form::Package, &[key(0)]);
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let (f, dir) = fetcher("restricted");
    let a = addr(&server, "/hello");
    let restricted = f.fetch(&a).unwrap();
    assert!(!restricted.trusted());
    assert_eq!(
        restricted.grants(),
        [("storage", Grant::Denied), ("ime", Grant::Denied)]
    );
    // The requests are readable, but without the token every request is
    // denied whatever the caller claims about origins.
    assert!(restricted.package.manifest.capabilities.requests("storage"));
    assert!(restricted
        .package
        .manifest
        .capabilities
        .default_grants(None, |_| true)
        .iter()
        .all(|(_, g)| *g == Grant::Denied));
    site.lock().unwrap().packages.insert("/hello".into(), good);
    let trusted = f.fetch(&a).unwrap();
    assert!(trusted.trusted());
    assert_eq!(
        trusted.grants(),
        [("storage", Grant::Auto), ("ime", Grant::Auto)]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.4, SPEC-7.4.6: key rotation end to end: a manifest signed with the old
/// key names the new key id; the new key is then fetched from
/// `.well-known/vy-key` and accepted for the origin, and the old key is
/// retired at that moment (the decision: rotation takes a key out of
/// service, so a client never honours a rotated-away key again). A key the
/// site publishes without a chain from a trusted manifest is refused
/// ("ingen annan väg ger en okänd nyckel förtroende"), an announced key
/// that the key file lacks waits, and a manifest that merely names the
/// successor without being signed by it neither promotes nor retires.
#[test]
fn spec_7_4_4_key_rotation() {
    let old = key(0);
    let new = key(3);
    let stranger = key(4);
    let announcing = package(&old, Some(&new.public().key_id()));
    let site = Site::new(
        announcing.clone(),
        Form::Package,
        std::slice::from_ref(&old),
    );
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let (f, dir) = fetcher("rotation");
    let a = addr(&server, "/hello");
    assert!(f.fetch(&a).unwrap().trusted());
    assert!(f.keys().is_successor(&a.origin(), &new.public().key_id()));

    // Announced but not yet in the key file: restricted, the announcement
    // kept, and a page still signed by the old key is still trusted.
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&new, None));
    let early = f.fetch(&a).unwrap();
    assert!(!early.trusted());
    assert!(matches!(
        early.restriction(),
        Some(Restriction::SuccessorNotPublished { key_id }) if *key_id == new.public().key_id()
    ));
    assert!(f.keys().is_successor(&a.origin(), &new.public().key_id()));
    assert!(f
        .keys()
        .pinned(&a.origin(), &old.public().key_id())
        .is_some());
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), announcing.clone());
    assert!(f.fetch(&a).unwrap().trusted());

    // A manifest that names the successor's id but is signed by someone
    // else: a bad signature, and nothing changes in the store.
    let mut forged = package(&stranger, None);
    forged.manifest.sig.as_mut().unwrap().key_id = new.public().key_id();
    site.lock().unwrap().keys = key_file(&[old.public(), new.public(), stranger.public()]);
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), forged);
    let bad = f.fetch(&a).unwrap();
    assert_eq!(bad.restriction(), Some(&Restriction::BadSignature));
    assert!(f.keys().is_successor(&a.origin(), &new.public().key_id()));
    assert!(f
        .keys()
        .pinned(&a.origin(), &old.public().key_id())
        .is_some());

    // The publisher rotates: the new key signs, both keys published.
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&new, None));
    let rotated = f.fetch(&a).unwrap();
    assert!(rotated.trusted());
    assert_eq!(rotated.key_id, new.public().key_id());
    assert!(f
        .keys()
        .pinned(&a.origin(), &new.public().key_id())
        .is_some());
    assert!(!f.keys().is_successor(&a.origin(), &new.public().key_id()));
    assert_eq!(
        f.keys().pinned(&a.origin(), &old.public().key_id()),
        None,
        "the old key is retired by the rotation"
    );
    let text = std::fs::read_to_string(dir.join("keys")).unwrap();
    assert_eq!(text, format!("pin {} {}\n", a.origin(), new.public()));

    // A page still signed by the old key is restricted from now on, even
    // though the key file still lists the key.
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&old, None));
    let stale = f.fetch(&a).unwrap();
    assert!(!stale.trusted());
    assert!(matches!(
        stale.restriction(),
        Some(Restriction::UnknownKey { key_id }) if *key_id == old.public().key_id()
    ));

    // A key that was published but never announced is refused: no chain
    // from a trusted manifest, no trust.
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&stranger, None));
    let unknown = f.fetch(&a).unwrap();
    assert!(!unknown.trusted());
    assert!(matches!(
        unknown.restriction(),
        Some(Restriction::UnknownKey { key_id }) if *key_id == stranger.public().key_id()
    ));
    assert_eq!(
        server.count(WELL_KNOWN_KEY_PATH),
        4,
        "the key file is fetched only for a first visit or an announced successor"
    );
    assert!(unknown
        .restriction()
        .unwrap()
        .to_string()
        .contains("SPEC-7.4.4"));
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.4, SPEC-9.5.2: a trusted publisher cannot reach another
/// origin's trust through `next_key_id`. The key store is a text file with
/// one line per pin, so a value with a newline in it used to be written
/// as a `pin` line for whatever origin it named (review 0003). Such a
/// manifest is now refused at validation, before trust is even decided,
/// and the store never sees it.
#[test]
fn spec_7_4_4_next_key_id_cannot_forge_pins() {
    let publisher = key(0);
    let stranger = key(4);
    let forged = format!("x\npin vy://bank.example {}", stranger.public());
    let mut d = draft();
    d.next_key_id = Some(forged);
    let wasm = module();
    let mut manifest = d.finish(&wasm, &[]);
    manifest.sign(&publisher);
    let hostile = Package {
        manifest,
        module: wasm,
        resources: vec![],
    };
    assert!(matches!(
        hostile.validate().as_slice(),
        [Problem::NextKeyIdInvalid(_)]
    ));
    for form in [Form::Package, Form::Manifest] {
        let site = Site::new(hostile.clone(), form, std::slice::from_ref(&publisher));
        site.lock().unwrap().cache_control = None;
        let server = serve(&site);
        let (f, dir) = fetcher("forge");
        let a = addr(&server, "/hello");
        let err = f.fetch(&a).unwrap_err();
        assert!(
            matches!(
                &err,
                Error::Invalid(p) | Error::Package(PackageError::Invalid(p))
                    if p.iter().any(|p| matches!(p, Problem::NextKeyIdInvalid(_)))
            ),
            "{form:?}: {err}"
        );
        assert!(!f.keys().has_pins("vy://bank.example"));
        assert!(
            !f.keys().has_pins(&a.origin()),
            "nothing is pinned for a page that was never trusted"
        );
        let text = std::fs::read_to_string(dir.join("keys")).unwrap_or_default();
        assert!(!text.contains("bank.example"), "{text}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// SPEC-7.5.1: no Referer, at most 3 redirects.
#[test]
fn spec_7_5_1_no_referer_max_redirects() {
    let site = Site::new(package(&key(0), None), Form::Package, &[key(0)]);
    {
        let mut s = site.lock().unwrap();
        s.redirects.insert("/r1".into(), "/r2".into());
        s.redirects.insert("/r2".into(), "r3".into());
        s.redirects.insert("/r3".into(), "/hello".into());
        s.redirects.insert("/r0".into(), "/r1".into());
    }
    let server = serve(&site);
    let (f, dir) = fetcher("redirects");
    // Three hops: allowed.
    let fetched = f.fetch(&addr(&server, "/r1")).unwrap();
    assert!(fetched.trusted());
    // Four hops: refused at the fourth redirect, before following it.
    match f.fetch(&addr(&server, "/r0")) {
        Err(Error::TooManyRedirects { url }) => assert!(url.ends_with("/r3")),
        other => panic!("expected TooManyRedirects, got {other:?}"),
    }
    assert_eq!(MAX_REDIRECTS, 3);
    for r in server.requests() {
        assert!(r.header("referer").is_none(), "{r:?}");
    }
    assert!(server.requests().len() >= 8);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-5.2.7, SPEC-9.1.1, SPEC-7.1.3, SPEC-7.5.1: a page's own
/// `fetch_begin` is performed by the main process through
/// `Fetcher::request`: GET and POST with the body as given, the status
/// and body returned whatever the status, no `Referer`, no redirect
/// followed, plain `http://` only to loopback for a loopback page, and a
/// body over the limit refused.
#[test]
fn spec_5_2_7_page_requests_through_the_main_process() {
    let server = TestServer::start(|req| match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/api/items") => Response::ok("application/json", "[1,2,3]"),
        ("POST", "/api/messages") => {
            Response::new(201).body(format!("got {} bytes", req.body.len()))
        }
        ("GET", "/api/big") => Response::ok("text/plain", vec![b'x'; 10_000]),
        ("GET", "/api/moved") => Response::new(302).header("Location", "/api/items"),
        _ => Response::new(404).body("nope"),
    });
    let (f, dir) = fetcher("request");
    let base = format!("http://localhost:{}", server.port());
    let (status, body) = f
        .request(
            "GET",
            &format!("{base}/api/items"),
            b"",
            NetClass::Loopback,
            1 << 20,
        )
        .unwrap();
    assert_eq!((status, body.as_slice()), (200, &b"[1,2,3]"[..]));
    let (status, body) = f
        .request(
            "POST",
            &format!("{base}/api/messages"),
            br#"{"text":"hej"}"#,
            NetClass::Loopback,
            1 << 20,
        )
        .unwrap();
    assert_eq!((status, body.as_slice()), (201, &b"got 14 bytes"[..]));
    let (status, body) = f
        .request(
            "GET",
            &format!("{base}/missing"),
            b"",
            NetClass::Loopback,
            1 << 20,
        )
        .unwrap();
    assert_eq!(
        (status, body.as_slice()),
        (404, &b"nope"[..]),
        "a status, not an error"
    );
    let (status, _) = f
        .request(
            "GET",
            &format!("{base}/api/moved"),
            b"",
            NetClass::Loopback,
            1 << 20,
        )
        .unwrap();
    assert_eq!(status, 302, "redirects are the page's to handle");
    match f.request(
        "GET",
        &format!("{base}/api/big"),
        b"",
        NetClass::Loopback,
        9_999,
    ) {
        Err(Error::TooLarge { limit, .. }) => assert_eq!(limit, 9_999),
        other => panic!("expected TooLarge, got {other:?}"),
    }
    match f.request(
        "GET",
        &format!("{base}/api/items"),
        b"",
        NetClass::Public,
        1 << 20,
    ) {
        Err(Error::TlsRequired { .. }) => {}
        other => panic!("http:// for a remote page: expected TlsRequired, got {other:?}"),
    }
    assert!(f
        .request(
            "PATCH",
            &format!("{base}/api/items"),
            b"",
            NetClass::Loopback,
            1 << 20
        )
        .is_err());
    for r in server.requests() {
        assert!(r.header("referer").is_none(), "{r:?}");
    }
    assert_eq!(server.requests().len(), 5);

    // A `Requester`, from the fetcher or on its own, makes the same
    // requests under the same rules from another thread.
    for requester in [f.requester(), Requester::new(&Options::new(&dir))] {
        let url = format!("{base}/api/items");
        let got = std::thread::spawn(move || {
            requester.request("GET", &url, b"", NetClass::Loopback, 1 << 20)
        })
        .join()
        .unwrap()
        .unwrap();
        assert_eq!((got.0, got.1.as_slice()), (200, &b"[1,2,3]"[..]));
    }
    let requester = f.requester();
    match requester.request(
        "GET",
        &format!("{base}/api/items"),
        b"",
        NetClass::Public,
        1 << 20,
    ) {
        Err(Error::TlsRequired { .. }) => {}
        other => panic!("http:// for a remote page: expected TlsRequired, got {other:?}"),
    }
    match requester.request(
        "GET",
        &format!("{base}/api/big"),
        b"",
        NetClass::Loopback,
        9_999,
    ) {
        Err(Error::TooLarge { limit, .. }) => assert_eq!(limit, 9_999),
        other => panic!("expected TooLarge, got {other:?}"),
    }
    assert_eq!(server.requests().len(), 8);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.6.2, SPEC-7.6.3: the key log is consulted at the two key
/// decisions, the first visit and a rotation. A served log must list the
/// key for the origin's host (an entry for another host does not count),
/// its chain must hold, and once a head is recorded beside the pin a later
/// log must still start with those entries and must not disappear; each
/// failure is restricted mode with the pins unchanged. Without a log, ever,
/// the origin is judged by §7.4 alone.
#[test]
fn spec_7_6_2_7_6_3_key_log_checked_at_key_decisions() {
    let old = key(0);
    let new = key(3);
    let stranger = key(4);
    let site = Site::new(
        package(&old, Some(&new.public().key_id())),
        Form::Package,
        &[old.clone(), new.clone()],
    );
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let a = addr(&server, "/hello");
    let host = a.origin().strip_prefix("vy://").unwrap().to_string();
    let set_log = |body: Option<Vec<u8>>| {
        let mut s = site.lock().unwrap();
        match body {
            Some(b) => {
                s.other
                    .insert(WELL_KNOWN_LOG_PATH.into(), ("text/plain".into(), b));
            }
            None => {
                s.other.remove(WELL_KNOWN_LOG_PATH);
            }
        }
    };
    let mut log = vy_manifest::KeyLog::default();
    log.append(&host, stranger.public(), "2026-11-05");

    // A served log without the key: restricted, nothing pinned.
    set_log(Some(log.text().into_bytes()));
    let (f, dir) = fetcher("log-decisions");
    let missing = f.fetch(&a).unwrap();
    assert_eq!(
        missing.restriction(),
        Some(&Restriction::NotInLog {
            key_id: old.public().key_id()
        })
    );
    assert!(missing
        .restriction()
        .unwrap()
        .to_string()
        .contains("SPEC-7.6.2"));
    assert!(!f.keys().has_pins(&a.origin()));
    // A log whose chain does not hold.
    set_log(Some(b"zz\n".to_vec()));
    assert!(matches!(
        f.fetch(&a).unwrap().restriction(),
        Some(Restriction::LogInvalid(_))
    ));
    // An entry for another host does not count.
    let mut elsewhere = vy_manifest::KeyLog::default();
    elsewhere.append("exempel.se", old.public(), "2026-11-05");
    set_log(Some(elsewhere.text().into_bytes()));
    assert!(matches!(
        f.fetch(&a).unwrap().restriction(),
        Some(Restriction::NotInLog { .. })
    ));
    assert!(!f.keys().has_pins(&a.origin()));

    // Listed: trusted, only the listed key pinned, the head recorded.
    log.append(&host, old.public(), "2026-11-05");
    set_log(Some(log.text().into_bytes()));
    let first = f.fetch(&a).unwrap();
    assert!(first.trusted(), "{:?}", first.restriction());
    let o = f.keys().origin(&a.origin()).cloned().unwrap();
    assert_eq!(
        o.pinned.keys().collect::<Vec<_>>(),
        [&old.public().key_id()],
        "the new key is in vy-key but not in the log"
    );
    assert_eq!(o.log, Some((2, log.head())));
    assert!(f.keys().is_successor(&a.origin(), &new.public().key_id()));

    // Rotation to a key the log does not list yet: restricted, old kept.
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&new, None));
    assert_eq!(
        f.fetch(&a).unwrap().restriction(),
        Some(&Restriction::NotInLog {
            key_id: new.public().key_id()
        })
    );
    assert!(f
        .keys()
        .pinned(&a.origin(), &old.public().key_id())
        .is_some());
    // The same keys with another history: rewritten.
    let mut rewritten = vy_manifest::KeyLog::default();
    rewritten.append(&host, old.public(), "2026-11-04");
    rewritten.append(&host, new.public(), "2026-11-04");
    set_log(Some(rewritten.text().into_bytes()));
    assert_eq!(
        f.fetch(&a).unwrap().restriction(),
        Some(&Restriction::LogRewritten)
    );
    // Withdrawn after a head was recorded (SPEC-7.6.3).
    set_log(None);
    assert_eq!(
        f.fetch(&a).unwrap().restriction(),
        Some(&Restriction::LogWithdrawn)
    );
    assert!(f.keys().is_successor(&a.origin(), &new.public().key_id()));
    assert_eq!(f.keys().log_head(&a.origin()), Some((2, log.head())));

    // The log grows with the new key: the rotation goes through and the
    // recorded head moves with it.
    log.append(&host, new.public(), "2026-12-01");
    set_log(Some(log.text().into_bytes()));
    let rotated = f.fetch(&a).unwrap();
    assert!(rotated.trusted(), "{:?}", rotated.restriction());
    assert_eq!(f.keys().log_head(&a.origin()), Some((3, log.head())));
    assert!(f
        .keys()
        .pinned(&a.origin(), &old.public().key_id())
        .is_none());

    // No log, ever: a first visit is judged by §7.4 alone, no head kept.
    set_log(None);
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), package(&old, None));
    let (g, dir2) = fetcher("log-absent");
    let plain = g.fetch(&a).unwrap();
    assert!(plain.trusted(), "{:?}", plain.restriction());
    assert_eq!(g.keys().log_head(&a.origin()), None);
    for d in [dir, dir2] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// SPEC-9.5.3, review 0007 finding 3: after the host is resolved, a page
/// on a public address reaches only public addresses, one on a private
/// address private and public ones, one on loopback everything; every hop
/// of a redirect is checked, IPv4 in IPv6 form is classed as IPv4, a name
/// is classed by what it resolves to, and the page's own first request
/// cannot be served from further out than its name resolved to when it
/// was classed (DNS rebinding). A refused connection is never made.
#[test]
fn spec_9_5_3_private_network_rule() {
    let p = package(&key(0), None);
    let site = Site::new(p, Form::Package, &[key(0)]);
    let server = serve(&site);
    let port = server.port();
    {
        let mut s = site.lock().unwrap();
        s.redirects.insert(
            "/to-loopback".into(),
            format!("https://127.0.0.1:{port}/hello"),
        );
        s.redirects.insert(
            "/to-mapped".into(),
            format!("https://[::ffff:127.0.0.1]:{port}/hello"),
        );
        s.redirects.insert(
            "/to-lan".into(),
            format!("https://lan.example:{port}/hello"),
        );
        s.redirects.insert(
            "/to-public".into(),
            format!("https://public.example:{port}/hello"),
        );
    }
    let names: &[(&str, &[&str])] = &[
        ("localhost", &["127.0.0.1"]),
        ("public.example", &["93.184.216.34"]),
        ("other.example", &["8.8.8.8"]),
        ("lan.example", &["192.168.1.20"]),
        ("nas.example", &["10.1.2.3"]),
        ("metadata.example", &["169.254.169.254"]),
        ("rebind.example", &["127.0.0.1"]),
        ("mapped.example", &["::ffff:127.0.0.1"]),
        ("v6-lan.example", &["fd00::7"]),
        // Private when classed, public when connected to.
        ("flip.example", &["192.168.1.30", "93.184.216.34"]),
    ];
    let dir = temp_dir("private-network");
    let options = Options::new(&dir);
    let net = remote::net_with_hosts(Fetcher::test_config(&options), port, names);
    let f = Fetcher::with_parts(options, Box::new(FakeResolver::default()), net).unwrap();
    let at = |host: &str, path: &str| Address::parse(&format!("vy://{host}:{port}{path}")).unwrap();
    let https = |host: &str, path: &str| format!("https://{host}:{port}{path}");
    const LIMIT: u64 = 1 << 20;
    let refused = |r: Result<(u16, Vec<u8>), Error>, class: NetClass| match r {
        Err(Error::PrivateNetwork { class: c, page, .. }) => {
            assert_eq!(c, class);
            page
        }
        other => panic!("expected a refusal, got {other:?}"),
    };

    // A page on a public address: only public addresses, over every path.
    let public = f.fetch(&at("public.example", "/hello")).unwrap();
    assert_eq!(public.net_class(), NetClass::Public);
    let own = public.net_class();
    let before = server.requests().len();
    for (host, class) in [
        ("127.0.0.1", NetClass::Loopback),
        ("[::1]", NetClass::Loopback),
        ("[::ffff:127.0.0.1]", NetClass::Loopback),
        ("0.0.0.0", NetClass::Loopback),
        ("rebind.example", NetClass::Loopback),
        ("mapped.example", NetClass::Loopback),
        ("lan.example", NetClass::Private),
        ("nas.example", NetClass::Private),
        ("metadata.example", NetClass::Private),
        ("v6-lan.example", NetClass::Private),
    ] {
        let page = refused(
            f.request("GET", &https(host, "/hello"), b"", own, LIMIT),
            class,
        );
        assert_eq!(page, NetClass::Public, "{host}");
        // A requester on another thread has the same rule.
        refused(
            f.requester()
                .request("GET", &https(host, "/hello"), b"", own, LIMIT),
            class,
        );
    }
    assert_eq!(
        server.requests().len(),
        before,
        "nothing refused was connected"
    );
    let message = f
        .request("GET", &https("127.0.0.1", "/hello"), b"", own, LIMIT)
        .unwrap_err()
        .to_string();
    assert!(
        message.contains("SPEC-9.5.3") && message.contains("127.0.0.1"),
        "{message}"
    );
    let (status, _) = f
        .request("GET", &https("other.example", "/hello"), b"", own, LIMIT)
        .unwrap();
    assert_eq!(status, 200, "public to public");

    // Every hop of a redirect: a public page's own address sending the
    // client to loopback, to loopback in IPv6 form, or to the LAN.
    for (path, class) in [
        ("/to-loopback", NetClass::Loopback),
        ("/to-mapped", NetClass::Loopback),
        ("/to-lan", NetClass::Private),
    ] {
        let before = server.requests().len();
        match f.fetch(&at("public.example", path)) {
            Err(Error::PrivateNetwork {
                class: c,
                page: NetClass::Public,
                ..
            }) => assert_eq!(c, class, "{path}"),
            other => panic!("{path}: expected a refusal, got {other:?}"),
        }
        assert_eq!(
            server.requests().len(),
            before + 1,
            "{path}: only the redirecting request was made"
        );
    }
    assert!(f.fetch(&at("public.example", "/to-public")).is_ok());

    // A page on a private address: private and public, never loopback.
    let lan = f.fetch(&at("lan.example", "/hello")).unwrap();
    assert_eq!(lan.net_class(), NetClass::Private);
    for host in [
        "nas.example",
        "metadata.example",
        "v6-lan.example",
        "other.example",
    ] {
        let (status, _) = f
            .request("GET", &https(host, "/hello"), b"", lan.net_class(), LIMIT)
            .unwrap();
        assert_eq!(status, 200, "{host}");
    }
    for host in ["127.0.0.1", "rebind.example", "mapped.example"] {
        refused(
            f.request("GET", &https(host, "/hello"), b"", lan.net_class(), LIMIT),
            NetClass::Loopback,
        );
    }
    match f.fetch(&at("lan.example", "/to-loopback")) {
        Err(Error::PrivateNetwork {
            page: NetClass::Private,
            ..
        }) => {}
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(
        f.fetch(&at("lan.example", "/to-lan")).unwrap().net_class(),
        NetClass::Private
    );

    // A page on loopback reaches its own loopback, and everything else.
    let local = f.fetch(&at("localhost", "/hello")).unwrap();
    assert_eq!(local.net_class(), NetClass::Loopback);
    assert!(local.trusted());
    let own_origin = format!("http://localhost:{port}/hello");
    let (status, _) = f
        .request("GET", &own_origin, b"", local.net_class(), LIMIT)
        .unwrap();
    assert_eq!(status, 200);
    for host in ["127.0.0.1", "lan.example", "public.example"] {
        let (status, _) = f
            .request(
                "GET",
                &https(host, "/hello"),
                b"",
                NetClass::Loopback,
                LIMIT,
            )
            .unwrap();
        assert_eq!(status, 200, "{host}");
    }

    // DNS rebinding of the page's own name: classed private, then served
    // from a public address. The first hop is held to the private class,
    // so the page is not loaded with private reach from out there.
    let before = server.requests().len();
    match f.fetch(&at("flip.example", "/hello")) {
        Err(Error::PrivateNetwork {
            class: NetClass::Public,
            page: NetClass::Private,
            ..
        }) => {}
        other => panic!("expected a refusal, got {other:?}"),
    }
    assert_eq!(server.requests().len(), before);
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.5, SPEC-7.4.2, SPEC-9.5.1 (granskning 0009:2): one fetcher
/// serves many threads. Fetches of one origin take turns, so two first
/// visits of an origin at once make one DNS lookup, one request for the
/// key file and one pin: the second waits for the first and finds the
/// origin pinned. Fetches of other origins do not wait: while the first
/// visit's lookup is held open, a page of another origin is fetched,
/// trusted and pinned.
#[test]
fn spec_7_4_5_first_visits_at_once_pin_once() {
    let publisher = key(0);
    let site = Site::new(
        package(&publisher, None),
        Form::Package,
        std::slice::from_ref(&publisher),
    );
    let server = serve(&site);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let name = "_vy.exempel.test";
    let held = HeldResolver::default();
    held.dns.set(
        name,
        Ok(vec![vy_manifest::dns_txt_record(&publisher.public())]),
    );
    let dir = temp_dir("turns");
    let options = Options::new(&dir);
    let net = remote::net(Fetcher::test_config(&options), server.port());
    let f = Arc::new(Fetcher::with_parts(options, Box::new(held.clone()), net).unwrap());
    let visit = |f: &Arc<Fetcher>, a: &Address| {
        let (f, a) = (Arc::clone(f), a.clone());
        std::thread::spawn(move || f.fetch(&a).map(|p| p.trusted()))
    };
    // Each of these comes about or the test fails; neither is a matter of
    // how long anything takes.
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while !done() {
            assert!(std::time::Instant::now() < deadline, "never: {what}");
            std::thread::yield_now();
        }
    };

    // The first visit gets as far as its lookup, which is held.
    let first = visit(&f, &a);
    until("the first visit asks DNS", &|| {
        !held.dns.lookups().is_empty()
    });
    // The second waits for the origin's turn. Without turns it would be
    // at the key file and then at DNS itself.
    let second = visit(&f, &a);
    until("the second visit waits or asks DNS itself", &|| {
        f.waiting() == 1 || held.dns.lookups().len() > 1
    });
    assert_eq!(held.dns.lookups(), [name], "one lookup for the origin");
    assert_eq!(f.waiting(), 1);
    assert!(!f.keys().has_pins(&a.origin()), "nothing pinned yet");

    // Another origin meanwhile (loopback asks no DNS, SPEC-7.1.3): fetched
    // and pinned while the first origin's lookup is still held.
    let b = addr(&server, "/hello");
    let other = f.fetch(&b).unwrap();
    assert!(other.trusted(), "{:?}", other.restriction());
    assert!(f.keys().has_pins(&b.origin()));
    assert_eq!(f.waiting(), 1, "the second visit still waits");
    assert_eq!(held.dns.lookups(), [name]);

    held.release();
    assert!(first.join().unwrap().unwrap(), "the first visit is trusted");
    assert!(second.join().unwrap().unwrap(), "and so is the second");
    assert_eq!(held.dns.lookups(), [name], "still one lookup");
    assert_eq!(f.waiting(), 0);
    let key_files = server
        .requests()
        .iter()
        .filter(|r| r.path == WELL_KNOWN_KEY_PATH)
        .filter(|r| r.header("host") == Some("exempel.test"))
        .count();
    assert_eq!(key_files, 1, "the key file was asked for once");
    let pins = f.keys().origin(&a.origin()).cloned().unwrap();
    assert_eq!(
        pins.pinned.keys().collect::<Vec<_>>(),
        [&publisher.public().key_id()]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// A package signed by `key` that asks for `net` to `origins` and for
/// storage, the clipboard and text input.
fn asking_package(key: &SigningKey, origins: &[&str]) -> Package {
    let mut d = draft();
    d.capabilities.net = Some(vy_manifest::NetRequest {
        origins: origins.iter().map(|o| o.to_string()).collect(),
    });
    d.capabilities.storage = Some(vy_manifest::StorageRequest { quota_kb: 64 });
    d.capabilities.clipboard = Some(vy_manifest::Empty {});
    d.capabilities.ime = Some(vy_manifest::Empty {});
    let wasm = module();
    let mut manifest = d.finish(&wasm, &[]);
    manifest.sign(key);
    Package {
        manifest,
        module: wasm,
        resources: vec![],
    }
}

/// SPEC-7.4.7, SPEC-7.4.3, SPEC-7.4.5: a first visit that DNS alone keeps
/// from trust, because `_vy.<host>` has no `v=vy1` record, of a page
/// signed by a key its origin serves: still restricted and nothing
/// pinned, but `net` to the page's own origin is a question and every
/// other request is denied. The answer belongs to the origin and that
/// key (`Fetched::unconfirmed_key`).
#[test]
fn spec_7_4_7_a_page_dns_says_nothing_about_may_ask_for_its_own_server() {
    let publisher = key(0);
    let site = Site::new(
        asking_package(&publisher, &["https://exempel.test"]),
        Form::Package,
        std::slice::from_ref(&publisher),
    );
    site.lock().unwrap().cache_control = None;
    let server = serve(&site);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let name = vy_manifest::dns_txt_name(a.host());
    let dns = FakeResolver::default();
    let (f, dir) = remote_fetcher("unconfirmed", &server, &dns);

    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsNoRecord { name: name.clone() })
    );
    // The whole key, not its 64-bit id.
    assert_eq!(
        page.unconfirmed_key(),
        Some(publisher.public().to_string().as_str())
    );
    assert_eq!(
        page.grants(),
        [
            ("net", Grant::Ask),
            ("storage", Grant::Denied),
            ("clipboard", Grant::Denied),
            ("ime", Grant::Denied),
        ]
    );
    assert!(!f.keys().has_pins(&a.origin()), "nothing is pinned");
    assert_eq!(dns.lookups().len(), 1);
    // The next visit decides again, the same way.
    let again = f.fetch(&a).unwrap();
    assert_eq!(dns.lookups().len(), 2);
    assert_eq!(again.unconfirmed_key(), page.unconfirmed_key());

    // A page that asks for another origin as well gets no question, nor
    // one whose origins only look like its own, nor one that names none.
    for origins in [
        &["https://exempel.test", "https://annan.test"][..],
        &["vy://exempel.test"],
        &["http://exempel.test"],
        &["https://exempel.test:8443"],
        &["https://sub.exempel.test"],
        &["https://exempel.test.annan"],
        &[],
    ] {
        site.lock()
            .unwrap()
            .packages
            .insert("/hello".into(), asking_package(&publisher, origins));
        let wider = f.fetch(&a).unwrap();
        assert!(
            wider.grants().iter().all(|(_, g)| *g == Grant::Denied),
            "{origins:?}: {:?}",
            wider.grants()
        );
        assert_eq!(wider.unconfirmed_key(), page.unconfirmed_key());
    }

    // Once the record is there the page is trusted as any other, and
    // what it gets is the default policy's.
    site.lock().unwrap().packages.insert(
        "/hello".into(),
        asking_package(&publisher, &["https://exempel.test"]),
    );
    dns.set(
        &name,
        Ok(vec![vy_manifest::dns_txt_record(&publisher.public())]),
    );
    let trusted = f.fetch(&a).unwrap();
    assert!(trusted.trusted());
    assert_eq!(trusted.unconfirmed_key(), None);
    assert_eq!(trusted.grants()[0], ("net", Grant::Auto));
    let _ = std::fs::remove_dir_all(dir);
}

/// A package signed by `key` that asks for `identity` (ABI 1.4) and for
/// storage.
fn identity_package(key: &SigningKey) -> Package {
    let mut d = draft();
    d.abi = "1.4".parse().unwrap();
    d.capabilities.identity = Some(vy_manifest::Empty {});
    d.capabilities.storage = Some(vy_manifest::StorageRequest { quota_kb: 64 });
    let wasm = module();
    let mut manifest = d.finish(&wasm, &[]);
    manifest.sign(key);
    Package {
        manifest,
        module: wasm,
        resources: vec![],
    }
}

/// SPEC-7.4.7, SPEC-G.2.7: from ABI 1.4 a page DNS says nothing about,
/// signed by a key its origin serves, can be asked about `identity` as
/// about `net`, and still about nothing else. A page restricted for any
/// other reason cannot; and once DNS confirms the key, `identity` is the
/// question it is for every trusted page, never a grant.
#[test]
fn spec_7_4_7_an_unconfirmed_page_may_be_asked_who_the_user_is() {
    let publisher = key(0);
    let stranger = key(4);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let name = vy_manifest::dns_txt_name(a.host());
    let site_with = |package: Package, keys: &[SigningKey]| {
        let site = Site::new(package, Form::Package, keys);
        site.lock().unwrap().cache_control = None;
        site
    };

    let site = site_with(
        identity_package(&publisher),
        std::slice::from_ref(&publisher),
    );
    let server = serve(&site);
    let dns = FakeResolver::default();
    let (f, dir) = remote_fetcher("unconfirmed-identity", &server, &dns);
    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsNoRecord { name: name.clone() })
    );
    assert!(page.unconfirmed_key().is_some());
    assert_eq!(
        page.grants(),
        [("storage", Grant::Denied), ("identity", Grant::Ask)]
    );
    // Confirmed by DNS: trusted, and `identity` is still only a question.
    dns.set(
        &name,
        Ok(vec![vy_manifest::dns_txt_record(&publisher.public())]),
    );
    let trusted = f.fetch(&a).unwrap();
    assert!(trusted.trusted());
    assert_eq!(
        trusted.grants(),
        [("storage", Grant::Auto), ("identity", Grant::Ask)]
    );
    let _ = std::fs::remove_dir_all(dir);

    // Signed by a key the origin does not serve: restricted, and nothing
    // to ask about, `identity` included.
    let site = site_with(
        identity_package(&stranger),
        std::slice::from_ref(&publisher),
    );
    let server = serve(&site);
    let dns = FakeResolver::default();
    let (f, dir) = remote_fetcher("stranger-identity", &server, &dns);
    let page = f.fetch(&a).unwrap();
    assert!(!page.trusted());
    assert_eq!(page.unconfirmed_key(), None);
    assert_eq!(
        page.grants(),
        [("storage", Grant::Denied), ("identity", Grant::Denied)]
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.7: only a missing record lets a page ask about all it may
/// (and a lookup that fails about `net` alone, SPEC-7.4.8). A record that
/// names another key (the owner has said which key is right), a record
/// that does not read, a key the origin does not serve, a signature that
/// does not verify, a key log that does not list the key, and an origin
/// that has a pinned key (SPEC-7.4.4) leave the page restricted with
/// nothing to ask, as before.
#[test]
fn spec_7_4_7_nothing_else_lets_a_restricted_page_ask() {
    let publisher = key(0);
    let stranger = key(4);
    let only_net = |p: &crate::Fetched| {
        p.unconfirmed_key().is_none() && p.grants().iter().all(|(_, g)| *g == Grant::Denied)
    };
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let name = vy_manifest::dns_txt_name(a.host());
    let fresh = |tag: &str, site: &Arc<Mutex<Site>>, dns: &FakeResolver| {
        let server = serve(site);
        let (f, dir) = remote_fetcher(tag, &server, dns);
        let page = f.fetch(&a).unwrap();
        assert!(!page.trusted(), "{tag}");
        assert!(!f.keys().has_pins(&a.origin()), "{tag}");
        let _ = std::fs::remove_dir_all(dir);
        (page, server)
    };
    let site_with = |package: Package, keys: &[SigningKey]| {
        let site = Site::new(package, Form::Package, keys);
        site.lock().unwrap().cache_control = None;
        site
    };
    let own = ["https://exempel.test"];

    // A record that names another key.
    let dns = FakeResolver::default();
    dns.set(
        &name,
        Ok(vec![vy_manifest::dns_txt_record(&stranger.public())]),
    );
    let (page, _s) = fresh(
        "unconfirmed-mismatch",
        &site_with(
            asking_package(&publisher, &own),
            std::slice::from_ref(&publisher),
        ),
        &dns,
    );
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsMismatch { name: name.clone() })
    );
    assert!(only_net(&page));

    // A record that means to be one and does not read: its owner has said
    // something. Capitals, no space, kept quotes; the right key or another.
    for record in [
        format!("v=vy1; k={}", publisher.public().to_string().to_uppercase()),
        format!("v=vy1;k={}", publisher.public()),
        format!("\"v=vy1; k={}\"", publisher.public()),
        format!("V=VY1; k={}", stranger.public()),
        "v=vy1; k=".to_string(),
        format!("\u{201c}v=vy1; k={}\u{201d}", publisher.public()),
        format!("'v=vy1; k={}'", publisher.public()),
        format!("\"v=vy1; k={}", publisher.public()),
        format!("\u{feff}v=vy1; k={}", publisher.public()),
        format!("v = vy1; k={}", publisher.public()),
        format!("\"\"v=vy1; k={}\"\"", publisher.public()),
    ] {
        let dns = FakeResolver::default();
        dns.set(&name, Ok(vec!["some other record".into(), record.clone()]));
        let (page, _s) = fresh(
            "unconfirmed-unreadable",
            &site_with(
                asking_package(&publisher, &own),
                std::slice::from_ref(&publisher),
            ),
            &dns,
        );
        assert_eq!(
            page.restriction(),
            Some(&Restriction::DnsUnreadable { name: name.clone() }),
            "{record}"
        );
        assert!(only_net(&page), "{record}");
    }
    // A record of another kind is no record: the question is there.
    let dns = FakeResolver::default();
    dns.set(&name, Ok(vec!["google-site-verification=abc".into()]));
    let (page, _s) = fresh(
        "unconfirmed-other-record",
        &site_with(
            asking_package(&publisher, &own),
            std::slice::from_ref(&publisher),
        ),
        &dns,
    );
    assert_eq!(page.grants()[0], ("net", Grant::Ask));

    // A lookup that fails is SPEC-7.4.8's (since 14 December 2026), and
    // asks about `net` alone: `spec_7_4_8_a_failed_lookup_asks_about_net_alone`.

    // A key the origin does not serve.
    let dns = FakeResolver::default();
    let (page, _s) = fresh(
        "unconfirmed-unserved",
        &site_with(
            asking_package(&stranger, &own),
            std::slice::from_ref(&publisher),
        ),
        &dns,
    );
    assert!(only_net(&page));
    // The graver reason is the one shown.
    assert!(matches!(
        page.restriction(),
        Some(Restriction::KeyNotPublished { .. })
    ));

    // A signature that does not verify.
    let mut forged = asking_package(&publisher, &own);
    forged.manifest.sig.as_mut().unwrap().bytes.0[0] ^= 1;
    let (page, _s) = fresh(
        "unconfirmed-forged",
        &site_with(forged, std::slice::from_ref(&publisher)),
        &dns,
    );
    assert!(only_net(&page));
    assert_eq!(page.restriction(), Some(&Restriction::BadSignature));

    // A key log that does not list the key.
    let site = site_with(
        asking_package(&publisher, &own),
        &[publisher.clone(), stranger.clone()],
    );
    let mut log = vy_manifest::KeyLog::default();
    log.append("exempel.test", stranger.public(), "2026-12-06");
    site.lock().unwrap().other.insert(
        WELL_KNOWN_LOG_PATH.into(),
        ("text/plain".into(), log.text().into_bytes()),
    );
    let (page, _s) = fresh("unconfirmed-unlogged", &site, &dns);
    assert!(only_net(&page));
    assert!(matches!(
        page.restriction(),
        Some(Restriction::NotInLog { .. })
    ));
    // A log that does not read, as one that is not served at all would
    // not be: no question (granskning 0048, fynd 3).
    site.lock().unwrap().other.insert(
        WELL_KNOWN_LOG_PATH.into(),
        ("text/plain".into(), b"this is not a key log\n".to_vec()),
    );
    let (page, _s) = fresh("unconfirmed-badlog", &site, &dns);
    assert!(only_net(&page));
    assert!(matches!(
        page.restriction(),
        Some(Restriction::LogInvalid(_))
    ));
    // And one that does: the question is there.
    let mut log = vy_manifest::KeyLog::default();
    log.append("exempel.test", publisher.public(), "2026-12-06");
    site.lock().unwrap().other.insert(
        WELL_KNOWN_LOG_PATH.into(),
        ("text/plain".into(), log.text().into_bytes()),
    );
    let (page, _s) = fresh("unconfirmed-logged", &site, &dns);
    assert_eq!(page.grants()[0], ("net", Grant::Ask));

    // An origin with a pinned key: a key it does not know is unknown, and
    // that is all, record or no record.
    let site = site_with(
        asking_package(&publisher, &own),
        &[publisher.clone(), stranger.clone()],
    );
    let server = serve(&site);
    let dns = FakeResolver::default();
    dns.set(
        &name,
        Ok(vec![vy_manifest::dns_txt_record(&publisher.public())]),
    );
    let (f, dir) = remote_fetcher("unconfirmed-pinned", &server, &dns);
    assert!(f.fetch(&a).unwrap().trusted());
    site.lock()
        .unwrap()
        .packages
        .insert("/hello".into(), asking_package(&stranger, &own));
    dns.set(&name, Ok(vec![]));
    let page = f.fetch(&a).unwrap();
    assert!(matches!(
        page.restriction(),
        Some(Restriction::UnknownKey { .. })
    ));
    assert!(only_net(&page));
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.7, SPEC-7.4.4, SPEC-7.6.2 (granskning 0048, fynd 3): nothing
/// of an unconfirmed origin is kept. No key is pinned, no key log head is
/// saved, and a successor its manifest names is not announced: were it,
/// a later rotation would take that key from the key file without DNS.
#[test]
fn spec_7_4_7_nothing_is_kept_for_an_unconfirmed_origin() {
    let publisher = key(0);
    let successor = key(5);
    let mut d = draft();
    d.capabilities.net = Some(vy_manifest::NetRequest {
        origins: vec!["https://exempel.test".into()],
    });
    d.next_key_id = Some(successor.public().key_id());
    let wasm = module();
    let mut manifest = d.finish(&wasm, &[]);
    manifest.sign(&publisher);
    let site = Site::new(
        Package {
            manifest,
            module: wasm,
            resources: vec![],
        },
        Form::Package,
        &[publisher.clone(), successor.clone()],
    );
    site.lock().unwrap().cache_control = None;
    let mut log = vy_manifest::KeyLog::default();
    log.append("exempel.test", publisher.public(), "2026-12-06");
    log.append("exempel.test", successor.public(), "2026-12-06");
    site.lock().unwrap().other.insert(
        WELL_KNOWN_LOG_PATH.into(),
        ("text/plain".into(), log.text().into_bytes()),
    );
    let server = serve(&site);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let dns = FakeResolver::default();
    let (f, dir) = remote_fetcher("unconfirmed-nothing-kept", &server, &dns);
    let page = f.fetch(&a).unwrap();
    assert!(page.unconfirmed_key().is_some());
    assert_eq!(f.keys().log_head(&a.origin()), None, "no log head");
    assert!(
        !f.keys()
            .is_successor(&a.origin(), &successor.public().key_id()),
        "no successor"
    );
    assert!(f.keys().origin(&a.origin()).is_none(), "nothing at all");
    let _ = std::fs::remove_dir_all(dir);
}

/// SPEC-7.4.8: a first visit whose lookup of `_vy.<host>` fails, however
/// it fails, is restricted for that reason and may ask about `net` for its
/// own `https://` origin and nothing else: not `identity`, which a missing
/// record does ask about (SPEC-G.2.7 follows SPEC-7.4.7 only). On the
/// owner's new computer (14 December 2026) the lookup of the Railway host
/// failed and Arena could not reach its server.
#[test]
fn spec_7_4_8_a_failed_lookup_asks_about_net_alone() {
    let publisher = key(0);
    let a = Address::parse("vy://exempel.test/hello").unwrap();
    let name = vy_manifest::dns_txt_name(a.host());
    let own = ["https://exempel.test"];
    let site = Site::new(
        asking_package(&publisher, &own),
        Form::Package,
        std::slice::from_ref(&publisher),
    );
    site.lock().unwrap().cache_control = None;
    for error in [
        DnsError::Timeout,
        DnsError::ServerFailure(2),
        DnsError::NoResolver,
        DnsError::Io("DnsQuery_UTF8 failed with 123".into()),
    ] {
        let dns = FakeResolver::default();
        dns.set(&name, Err(error.clone()));
        let server = serve(&site);
        let (f, dir) = remote_fetcher("failed-net-alone", &server, &dns);
        let page = f.fetch(&a).unwrap();
        assert!(!page.trusted(), "{error}");
        assert!(!f.keys().has_pins(&a.origin()), "{error}");
        assert_eq!(
            page.restriction(),
            Some(&Restriction::DnsFailed {
                name: name.clone(),
                error: error.clone()
            })
        );
        assert!(page.unconfirmed_key().is_some(), "{error}");
        for (cap, grant) in page.grants() {
            let want = if cap == "net" {
                Grant::Ask
            } else {
                Grant::Denied
            };
            assert_eq!(grant, want, "{error}: {cap}");
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// Granskning 0111, fynd 2: a page's letter to Brev's relay (`send`) and
/// its request for keys (`keys`) go on connections of their own: never one
/// that carried a request before, the page's proof of its device in
/// `fetch` or `ack`, and none after them goes on it. The page's other
/// requests keep sharing one, as before. The server here keeps every
/// connection open and says which each request came on.
#[test]
fn brev_a_letter_goes_on_a_connection_of_its_own() {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen: Arc<Mutex<Vec<(usize, String)>>> = Arc::default();
    {
        let seen = Arc::clone(&seen);
        std::thread::spawn(move || {
            for (n, stream) in listener.incoming().enumerate() {
                let Ok(stream) = stream else { return };
                let seen = Arc::clone(&seen);
                std::thread::spawn(move || {
                    let mut out = stream.try_clone().unwrap();
                    let mut reader = BufReader::new(stream);
                    loop {
                        let mut line = String::new();
                        if reader.read_line(&mut line).unwrap_or(0) == 0 {
                            return;
                        }
                        let path = line.split(' ').nth(1).unwrap_or("").to_string();
                        let mut len = 0;
                        loop {
                            let mut h = String::new();
                            reader.read_line(&mut h).unwrap();
                            if h == "\r\n" {
                                break;
                            }
                            if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                                len = v.trim().parse().unwrap();
                            }
                        }
                        let mut body = vec![0; len];
                        reader.read_exact(&mut body).unwrap();
                        seen.lock().unwrap().push((n, path));
                        out.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok")
                            .unwrap();
                    }
                });
            }
        });
    }
    let requester = Requester::new(&Options::new(temp_dir("brev-alone")));
    let base = format!("http://127.0.0.1:{port}/_vy/brev");
    for verb in ["fetch", "send", "fetch", "keys", "ack", "send"] {
        let got = requester
            .request(
                "POST",
                &format!("{base}/{verb}"),
                &[1],
                NetClass::Loopback,
                64,
            )
            .unwrap();
        assert_eq!(got, (200, b"ok".to_vec()), "{verb}");
    }
    let seen = seen.lock().unwrap().clone();
    let on = |n: usize| seen.iter().filter(|(c, _)| *c == n).count();
    for (n, path) in &seen {
        if path.ends_with("/send") || path.ends_with("/keys") {
            assert_eq!(on(*n), 1, "{path} shared its connection: {seen:?}");
        }
    }
    let proofs: Vec<usize> = seen
        .iter()
        .filter(|(_, p)| p.ends_with("/fetch") || p.ends_with("/ack"))
        .map(|(n, _)| *n)
        .collect();
    assert_eq!(proofs.len(), 3);
    assert!(
        proofs.iter().all(|n| *n == proofs[0]),
        "the page's other requests share one connection, as before: {seen:?}"
    );
}

/// A zone that vouches for the keys of the hosts below it.
#[path = "delegation_tests.rs"]
mod delegation;

/// The package of [`package`] with these resources instead of its own.
fn package_of(key: &SigningKey, files: &[Vec<u8>]) -> Package {
    let input = |bytes: &Vec<u8>| ResourceInput {
        mime: "application/octet-stream".into(),
        bytes: bytes.clone(),
        size_hint: None,
    };
    let res: Vec<ResourceInput> = files.iter().map(input).collect();
    let wasm = module();
    let mut manifest = draft().finish(&wasm, &res);
    manifest.sign(key);
    Package {
        manifest,
        module: wasm,
        resources: files.to_vec(),
    }
}

/// A page's files are asked for several at a time, at most
/// [`crate::files::AT_ONCE`], and come out in the manifest's order; one
/// named twice is fetched once; and the next fetch asks for none of them
/// (SPEC-7.3.1).
#[test]
fn spec_7_3_1_files_come_several_at_a_time() {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    let mut files: Vec<Vec<u8>> = (0..40u8).map(|k| vec![k; 100 + usize::from(k)]).collect();
    files.push(files[3].clone());
    let site = Site::new(package_of(&key(0), &files), Form::Manifest, &[key(0)]);
    let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let server = {
        let (site, now, most) = (Arc::clone(&site), Arc::clone(&now), Arc::clone(&most));
        TestServer::start_together(move |req| {
            if req.path.starts_with(BLOB_PATH_PREFIX) {
                most.fetch_max(now.fetch_add(1, SeqCst) + 1, SeqCst);
                std::thread::sleep(std::time::Duration::from_millis(30));
                now.fetch_sub(1, SeqCst);
            }
            handle(&site, req)
        })
    };
    let (f, dir) = fetcher("together");
    let got = f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(got.package.resources, files);
    let most = most.load(SeqCst);
    assert!(
        (3..=crate::files::AT_ONCE).contains(&most),
        "{most} at once"
    );
    // The manifest, the module, forty files, the keys and the key log.
    assert_eq!(got.requests, 44);
    assert_eq!(f.blobs().len(), 41);

    // From the cache, also in a process that starts after this one.
    drop(f);
    let g = Fetcher::new(Options::new(&dir)).unwrap();
    let before = server.requests().len();
    let again = g.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(again.package.resources, files);
    let asked = &server.requests()[before..];
    assert!(asked.iter().all(|r| !r.path.starts_with(BLOB_PATH_PREFIX)));
    let _ = std::fs::remove_dir_all(dir);
}

/// A file that is not what the manifest says is the error, however many
/// were on their way: at once, also when the one before it takes its time,
/// and the files are not all asked for when one has failed (SPEC-9.4.1).
#[test]
fn spec_9_4_1_a_wrong_file_is_the_error_at_once() {
    let files: Vec<Vec<u8>> = (0..200u8).map(|k| vec![k; 64]).collect();
    let p = package_of(&key(0), &files);
    let slow = p.manifest.resources[4].hash.hex();
    let wrong = [5, 6, 7].map(|k| p.manifest.resources[k].hash);
    let site = Site::new(p, Form::Manifest, &[key(0)]);
    for hash in wrong {
        let mut site = site.lock().unwrap();
        site.blob_override.insert(hash, b"something else".to_vec());
    }
    let server = {
        let site = Arc::clone(&site);
        TestServer::start_together(move |req| {
            if req.path.ends_with(&slow) {
                std::thread::sleep(std::time::Duration::from_secs(8));
            }
            handle(&site, req)
        })
    };
    let (f, dir) = fetcher("wrong");
    let began = std::time::Instant::now();
    match f.fetch(&addr(&server, "/hello")) {
        Err(Error::HashMismatch { expected, .. }) => assert!(wrong.contains(&expected)),
        other => panic!("{other:?}"),
    }
    assert!(began.elapsed().as_secs() < 5, "{:?}", began.elapsed());
    let blobs = |r: &&Request| r.path.starts_with(BLOB_PATH_PREFIX);
    assert!(server.requests().iter().filter(blobs).count() < 60);
    let _ = std::fs::remove_dir_all(dir);
}

/// A page that is held opens when the cache's list cannot be written, as
/// on a full disk (SPEC-7.3.1); and what a client that ended left half
/// written is gone an hour later.
#[test]
fn spec_7_3_1_a_held_page_opens_without_room_for_the_list() {
    let files: Vec<Vec<u8>> = (0..9u8).map(|k| vec![k; 64]).collect();
    let site = Site::new(package_of(&key(0), &files), Form::Manifest, &[key(0)]);
    let server = serve(&site);
    let (f, dir) = fetcher("no-room");
    f.fetch(&addr(&server, "/hello")).unwrap();
    let blobs = dir.join("blobs");
    // Where the list is written before it is given its name.
    std::fs::create_dir(blobs.join("index.tmp")).unwrap();
    assert!(f.blobs().save().is_err(), "the list can be written");
    let got = f.fetch(&addr(&server, "/hello")).unwrap();
    assert_eq!(got.package.resources, files);
    drop(f);

    let (old, new) = (blobs.join("a.1-1.tmp"), blobs.join("a.1-2.tmp"));
    std::fs::write(&new, b"half").unwrap();
    let file = std::fs::File::create(&old).unwrap();
    let past = std::time::SystemTime::now() - std::time::Duration::from_secs(4000);
    file.set_modified(past).unwrap();
    drop(file);
    Fetcher::new(Options::new(&dir)).unwrap();
    assert!(!old.exists() && new.exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// Two names for one file that do not agree of its size: the second is not
/// handed out (SPEC-4.1.5).
#[test]
fn spec_4_1_5_a_file_named_twice_has_one_size() {
    let files = vec![vec![7u8; 900], vec![7u8; 900]];
    let mut p = package_of(&key(0), &files);
    p.manifest.resources[1].size = 1;
    p.manifest.sign(&key(0));
    let server = serve(&Site::new(p, Form::Manifest, &[key(0)]));
    let (f, dir) = fetcher("twice");
    match f.fetch(&addr(&server, "/hello")) {
        Err(Error::SizeMismatch {
            declared, actual, ..
        }) => assert_eq!((declared, actual), (1, 900)),
        other => panic!("{other:?}"),
    }
    let _ = std::fs::remove_dir_all(dir);
}
