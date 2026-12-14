//! Review 0091 (PR #46): a failed lookup of `_vy.<host>` asks as a missing
//! record does (SPEC-7.4.7). The tests here are the reviewer's, not the
//! branch's; each says what it shows. A test that shows a finding to fix
//! is ignored and fails with `--ignored`.

use crate::test_server::{Response, TestServer};
use crate::*;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use vy_manifest::{dns_txt_name, dns_txt_record, key_file, Grant, Package, SigningKey};

const HOST: &str = "exempel.test";

fn key(seed: u8) -> SigningKey {
    SigningKey::from_seed(&[seed; 32])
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

/// A page as Arena is one: ABI 1.4 or later, asking for `net` to its own
/// server and for `identity`, signed by `key`.
fn arena_like(key: &SigningKey) -> Package {
    let mut d =
        vy_manifest::Draft::from_json(include_str!("../../../conformance/manifests/hello.json"))
            .unwrap();
    d.abi = "1.4".parse().unwrap();
    d.capabilities.net = Some(vy_manifest::NetRequest {
        origins: vec![format!("https://{HOST}")],
    });
    d.capabilities.identity = Some(vy_manifest::Empty {});
    let wasm = module();
    let mut manifest = d.finish(&wasm, &[]);
    manifest.sign(key);
    Package {
        manifest,
        module: wasm,
        resources: vec![],
    }
}

/// What the origin's web server serves: one page and a key file.
struct Served {
    page: Package,
    keys: String,
}

fn serve(served: &Arc<Mutex<Served>>) -> TestServer {
    let served = Arc::clone(served);
    TestServer::start(move |req| {
        let s = served.lock().unwrap();
        match req.path.as_str() {
            WELL_KNOWN_KEY_PATH => Response::ok("text/plain", s.keys.clone()),
            "/arena" => Response::ok(MEDIA_PACKAGE, s.page.pack().unwrap()),
            _ => Response::new(404),
        }
    })
}

/// What a lookup answers.
type Answer = Result<Vec<String>, DnsError>;

/// A TXT resolver that answers what the test last set, and counts.
#[derive(Clone, Default)]
struct Dns(Arc<Mutex<(Option<Answer>, usize)>>);

impl Dns {
    fn answer(&self, answer: Answer) {
        self.0.lock().unwrap().0 = Some(answer);
    }
    fn lookups(&self) -> usize {
        self.0.lock().unwrap().1
    }
}

impl TxtResolver for Dns {
    fn txt(&self, _name: &str) -> Answer {
        let mut d = self.0.lock().unwrap();
        d.1 += 1;
        d.0.clone().unwrap_or_else(|| Ok(Vec::new()))
    }
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vy-review-0091-{tag}-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// A fetcher with an empty key store that reaches `server` as `HOST`, a
/// public address, with `dns` answering its TXT lookups.
fn fetcher(tag: &str, server: &TestServer, dns: &Dns) -> (Fetcher, PathBuf) {
    let dir = temp_dir(tag);
    let f = crate::test_net::fetcher(
        Options::new(&dir),
        Box::new(dns.clone()),
        server.port(),
        &[(HOST, &["93.184.216.34"])],
    )
    .unwrap();
    (f, dir)
}

fn address() -> Address {
    Address::parse(&format!("vy://{HOST}/arena")).unwrap()
}

/// What a fresh client gets on a first visit with `answer` from DNS.
fn first_visit(
    tag: &str,
    served: &Arc<Mutex<Served>>,
    answer: Result<Vec<String>, DnsError>,
) -> Fetched {
    let server = serve(served);
    let dns = Dns::default();
    dns.answer(answer);
    let (f, dir) = fetcher(tag, &server, &dns);
    let page = f.fetch(&address()).unwrap();
    assert!(!page.trusted(), "{tag}");
    assert!(
        !f.keys().has_pins(&address().origin()),
        "{tag}: nothing pinned"
    );
    let _ = std::fs::remove_dir_all(dir);
    page
}

/// Finding 2 (the owner's decision), as things are on the branch. The
/// origin's owner has published `_vy.<host>` naming key A. The web server
/// is taken over and serves key B, and a page signed with B that asks
/// for its own server and for who the user is. A client whose lookup
/// answers sees the record and asks nothing, as before. A client whose
/// lookup fails, by itself or because someone between the user and the
/// resolver drops the answers, now asks about `net` and `identity` for
/// B. Where DNS is protected (a validating resolver answers SERVFAIL for
/// a forged answer; DNS over TLS or HTTPS can be blocked but not forged)
/// a failure is what an attacker can bring about and a forged "no
/// record" is not: the record no longer keeps the question away.
#[test]
fn review_0091_a_server_taken_over_behind_a_record_is_asked_about_when_the_lookup_fails() {
    let owner = key(1);
    let taker = key(2);
    let served = Arc::new(Mutex::new(Served {
        page: arena_like(&taker),
        keys: key_file(&[taker.public()]),
    }));
    let name = dns_txt_name(HOST);

    // DNS answers: the owner's record says A, the page is signed with B.
    let page = first_visit("record", &served, Ok(vec![dns_txt_record(&owner.public())]));
    assert_eq!(
        page.restriction(),
        Some(&Restriction::DnsMismatch { name: name.clone() })
    );
    assert_eq!(page.unconfirmed_key(), None);
    assert!(page.grants().iter().all(|(_, g)| *g == Grant::Denied));

    // DNS fails, as a validating resolver does for a forged answer, or as
    // a lookup does whose answers are dropped.
    for error in [DnsError::ServerFailure(2), DnsError::Timeout] {
        let page = first_visit("failed", &served, Err(error.clone()));
        assert_eq!(
            page.restriction(),
            Some(&Restriction::DnsFailed {
                name: name.clone(),
                error: error.clone()
            })
        );
        assert_eq!(
            page.unconfirmed_key(),
            Some(taker.public().to_string().as_str()),
            "{error}: the taker's key, whole"
        );
        // (`net` alone since finding 1 was set right: SPEC-7.4.8.)
        assert_eq!(
            page.grants(),
            [("net", Grant::Ask), ("identity", Grant::Denied)],
            "{error}"
        );
    }
}

/// Finding 1: a failed lookup also lets the page ask who the user is,
/// for SPEC-G.2.7 follows SPEC-7.4.7. The branch's threat analysis says
/// "bara om `net`", and the identity threat analysis
/// (`hotanalys-identitet-2.md`, point 10) names the DNS record as what
/// keeps a taken-over web server from getting assertions for the
/// origin. What Arena needs to reach its server is `net`; a failed
/// lookup that asked about `net` alone would give the owner what he
/// asked for and leave appendix G's reach where it was. A missing record
/// still asks about both.
#[test]
fn review_0091_a_failed_lookup_asks_about_net_and_not_who_the_user_is() {
    let publisher = key(3);
    let served = Arc::new(Mutex::new(Served {
        page: arena_like(&publisher),
        keys: key_file(&[publisher.public()]),
    }));
    let silent = first_visit("silent", &served, Ok(vec![]));
    assert_eq!(
        silent.grants(),
        [("net", Grant::Ask), ("identity", Grant::Ask)]
    );
    let failed = first_visit("failed-id", &served, Err(DnsError::ServerFailure(2)));
    assert_eq!(failed.grants()[0], ("net", Grant::Ask));
    assert_eq!(
        failed.grants()[1],
        ("identity", Grant::Denied),
        "a lookup that failed says nothing of what the owner said in DNS"
    );
}

/// Every kind of failure a resolver can give, the two the branch's test
/// leaves out included (a name that cannot be asked, an answer that does
/// not parse), asks as a missing record does, under the whole key. And
/// the answer does not outlive the failure: once DNS answers that the
/// origin's key is another, there is nothing to ask, so a yes given
/// while DNS failed has nothing to apply to.
#[test]
fn review_0091_each_failure_asks_under_the_whole_key_and_a_later_record_ends_it() {
    let owner = key(4);
    let taker = key(5);
    let served = Arc::new(Mutex::new(Served {
        page: arena_like(&taker),
        keys: key_file(&[taker.public()]),
    }));
    for error in [
        DnsError::NoResolver,
        DnsError::Timeout,
        DnsError::ServerFailure(1),
        DnsError::ServerFailure(2),
        DnsError::ServerFailure(4),
        DnsError::ServerFailure(5),
        DnsError::BadName,
        DnsError::Malformed("TCP answer over the size cap"),
        DnsError::Io("DnsQuery_UTF8 failed with 9852".into()),
    ] {
        let page = first_visit("each", &served, Err(error.clone()));
        assert_eq!(
            page.unconfirmed_key(),
            Some(taker.public().to_string().as_str()),
            "{error}"
        );
        assert_eq!(page.grants()[0], ("net", Grant::Ask), "{error}");
    }

    // One client: DNS fails at the first visit, answers at the second.
    let server = serve(&served);
    let dns = Dns::default();
    dns.answer(Err(DnsError::Timeout));
    let (f, dir) = fetcher("later-record", &server, &dns);
    let first = f.fetch(&address()).unwrap();
    assert!(first.unconfirmed_key().is_some());
    dns.answer(Ok(vec![dns_txt_record(&owner.public())]));
    let second = f.fetch(&address()).unwrap();
    assert!(matches!(
        second.restriction(),
        Some(Restriction::DnsMismatch { .. })
    ));
    assert_eq!(second.unconfirmed_key(), None);
    assert!(second.grants().iter().all(|(_, g)| *g == Grant::Denied));
    assert_eq!(dns.lookups(), 2);
    let _ = std::fs::remove_dir_all(dir);
}

/// A pinned origin is outside SPEC-7.4.7 whatever DNS does: a key it does
/// not know is unknown, DNS is not asked, and nothing is asked of the
/// user (SPEC-7.4.4, SPEC-7.4.5).
#[test]
fn review_0091_a_pinned_origin_is_not_asked_whatever_dns_does() {
    let owner = key(6);
    let taker = key(7);
    let served = Arc::new(Mutex::new(Served {
        page: arena_like(&owner),
        keys: key_file(&[owner.public()]),
    }));
    let server = serve(&served);
    let dns = Dns::default();
    dns.answer(Ok(vec![dns_txt_record(&owner.public())]));
    let (f, dir) = fetcher("pinned", &server, &dns);
    assert!(f.fetch(&address()).unwrap().trusted());
    assert_eq!(dns.lookups(), 1);

    *served.lock().unwrap() = Served {
        page: arena_like(&taker),
        keys: key_file(&[taker.public()]),
    };
    for error in [DnsError::Timeout, DnsError::ServerFailure(2)] {
        dns.answer(Err(error.clone()));
        let page = f.fetch(&address()).unwrap();
        assert!(
            matches!(page.restriction(), Some(Restriction::UnknownKey { .. })),
            "{error}: {:?}",
            page.restriction()
        );
        assert_eq!(page.unconfirmed_key(), None, "{error}");
        assert!(page.grants().iter().all(|(_, g)| *g == Grant::Denied));
    }
    assert_eq!(dns.lookups(), 1, "a pinned origin never asks DNS again");
    let _ = std::fs::remove_dir_all(dir);
}
