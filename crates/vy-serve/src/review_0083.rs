//! Granskning 0083 (PR #36, konto): what a page keeps for an account
//! (`keep.rs`), tried from outside.
//!
//! Written by the reviewer of PR 36, who did not write the code. Every
//! test here was green on the branch as reviewed. Where one showed a
//! flaw, `docs/reviews/0083-konto-installningar.md` names the finding;
//! since it was mended the test holds the mend, and says what it showed.

use crate::keep::{MOST, TOKEN};
use crate::tests::{config, get, site_dir};
use crate::{Reply, RequestInfo, Site, KEEP_PREFIX};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use vy_id::client::{self, Identity, Transport};

const PASSWORD: &str = "en lång fras om älgar";
const HOST: &str = "vy.example";

fn post_from(site: &Site, url: &str, body: &[u8], from: Option<IpAddr>) -> Reply {
    site.reply(&RequestInfo {
        method: "POST".into(),
        url: url.into(),
        accept: None,
        if_none_match: None,
        host: None,
        body: body.to_vec(),
        from,
    })
}

fn post(site: &Site, url: &str, body: &[u8]) -> Reply {
    post_from(site, url, body, None)
}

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

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn now_ms() -> u64 {
    now_s() * 1000
}

/// A site that is an ID service, with the pages `hello` and `other` (a
/// copy of `hello`): the site, its directory, the service's directory.
fn site() -> (Site, PathBuf, PathBuf) {
    let (dir, _, _) = site_dir();
    std::fs::copy(dir.join("hello.vyp"), dir.join("other.vyp")).unwrap();
    let site = Site::open(&config(&dir)).unwrap();
    site.set_host_name(HOST.into());
    let id = dir.join("id-data");
    site.open_id(&id).unwrap();
    (site, dir, id)
}

/// Open a session on `page` for `who`, asking from `from`: the status,
/// and the token when there is one.
fn open_from(
    site: &Site,
    page: &str,
    who: &Identity,
    from: Option<IpAddr>,
) -> (u16, Option<[u8; TOKEN]>, Vec<u8>) {
    let r = post_from(site, &format!("{}nonce", vy_id::PREFIX), &[1], from);
    assert_eq!(r.status, 200);
    let nonce = &r.body[1..89];
    let assertion = who.assert(&format!("vy://{HOST}"), nonce).unwrap();
    let r = post_from(
        site,
        &format!("{KEEP_PREFIX}{page}/open"),
        &[&[1u8][..], nonce, &assertion].concat(),
        from,
    );
    if r.status != 200 {
        return (r.status, None, Vec::new());
    }
    let token: [u8; TOKEN] = r.body[1..1 + TOKEN].try_into().unwrap();
    (200, Some(token), r.body[3 + TOKEN..].to_vec())
}

/// A save at `now` (milliseconds), past the router's clock.
fn save_at(site: &Site, page: &str, token: &[u8; TOKEN], bytes: &[u8], now: u64) -> u16 {
    site.kept
        .reply_at(
            "POST",
            &format!("{page}/save"),
            &[&[1u8][..], token, bytes].concat(),
            None,
            |p| p == "hello" || p == "other",
            &site.id,
            now,
        )
        .status
}

/// Every file under `dir`, as paths relative to it.
fn files(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                // With `/` between the parts, also on Windows.
                let parts: Vec<String> = p
                    .strip_prefix(dir)
                    .unwrap()
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.push(parts.join("/"));
            }
        }
    }
    out.sort();
    out
}

/// No request chooses the file: a page name with dots, slashes, escapes
/// or capitals, a page that is a package in a folder, a verb with more
/// path after it, all are 404, and nothing is written but
/// `keep/<page>/<uid hex>`. A session is for its page alone. Pages of one
/// site share an origin, so an assertion any of them gets opens another's
/// keeping: the page's name is a place to keep, not a wall between pages
/// (as the client's own `state_put` is per origin too).
#[test]
fn review_0083_no_request_names_the_file_and_pages_of_a_site_share_their_keeping() {
    let (site, dir, id) = site();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now_s()).unwrap();
    let body = {
        let nonce = client::challenge(&mut Direct(&site)).unwrap();
        let assertion = ada.assert(&format!("vy://{HOST}"), &nonce).unwrap();
        [&[1u8][..], &nonce, &assertion].concat()
    };
    for rest in [
        "../hello/open",
        "..%2fhello/open",
        "%2e%2e/open",
        "./open",
        "HELLO/open",
        "hello.vyp/open",
        "hel lo/open",
        "/open",
        "docs/intro/open",
        "docs%2fintro/open",
        "hello/open/../../x",
        "hello/open/",
        "hello",
        "",
    ] {
        let r = post(&site, &format!("{KEEP_PREFIX}{rest}"), &body);
        assert_eq!(r.status, 404, "{rest}");
    }
    let (status, token, _) = open_from(&site, "hello", &ada, None);
    assert_eq!(status, 200);
    let token = token.unwrap();
    assert_eq!(save_at(&site, "hello", &token, b"ada's", now_ms()), 200);
    // A session for one page saves nothing for another.
    assert_eq!(save_at(&site, "other", &token, b"x", now_ms() + 1000), 403);
    let uid = vy_id::hex(&ada.who().uid);
    let kept: Vec<String> = files(&id)
        .into_iter()
        .filter(|f| f.starts_with("keep"))
        .collect();
    assert_eq!(kept, [format!("keep/hello/{uid}")]);
    // Any page of the site gets an assertion for the site's origin, and
    // so the keeping of every page of it.
    let (status, token, _) = open_from(&site, "other", &ada, None);
    assert_eq!(status, 200);
    assert_eq!(
        save_at(&site, "other", &token.unwrap(), b"o", now_ms()),
        200
    );
    let _ = std::fs::remove_dir_all(dir);
}

/// Two clients of one account save at once, each with its session: the
/// file is always one of the two wholes, never a mix or a part, and the
/// last rename wins. (Each session writes a file of its own first.)
#[test]
fn review_0083_two_sessions_of_one_account_saving_at_once_leave_a_whole_file() {
    let (site, dir, id) = site();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now_s()).unwrap();
    let (_, a, _) = open_from(&site, "hello", &ada, None);
    let (_, b, _) = open_from(&site, "hello", &ada, None);
    let (a, b) = (a.unwrap(), b.unwrap());
    let file = id.join("keep/hello").join(vy_id::hex(&ada.who().uid));
    let whole_a = vec![b'a'; MOST];
    let whole_b = vec![b'b'; MOST];
    let base = now_ms();
    let stop = std::sync::atomic::AtomicBool::new(false);
    let (reads, odd) = std::thread::scope(|s| {
        let reader = s.spawn(|| {
            let (mut reads, mut odd) = (0u32, 0u32);
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                if let Ok(bytes) = std::fs::read(&file) {
                    reads += 1;
                    if bytes != whole_a && bytes != whole_b {
                        odd += 1;
                    }
                }
            }
            (reads, odd)
        });
        let writers: Vec<_> = [(a, &whole_a), (b, &whole_b)]
            .into_iter()
            .map(|(token, bytes)| {
                let site = &site;
                s.spawn(move || {
                    for i in 0..300u64 {
                        // A clock half a second on each time: the limit of
                        // a session is not what this tries.
                        assert_eq!(save_at(site, "hello", &token, bytes, base + i * 600), 200);
                    }
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        reader.join().unwrap()
    });
    assert!(reads > 0);
    assert_eq!(odd, 0, "a file read while two saved was not one whole");
    // No file of a session's own is left.
    let left: Vec<String> = files(&id)
        .into_iter()
        .filter(|f| f.ends_with(".tmp"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    let _ = std::fs::remove_dir_all(dir);
}

/// Finding 3 of the page (2 in the order written here): deleting an
/// account left what its pages kept, and a session opened before saved
/// on for up to twelve hours. Mended: when the ID service has deleted an
/// account, `keep/<page>/<uid>` goes and so do its sessions; a new one is
/// refused, as before.
#[test]
fn review_0083_a_deleted_account_takes_its_keeping_and_its_sessions_with_it() {
    let (site, dir, id) = site();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now_s()).unwrap();
    let bosse = client::register(&mut Direct(&site), HOST, "bosse", PASSWORD, now_s()).unwrap();
    let (_, token, _) = open_from(&site, "hello", &ada, None);
    let token = token.unwrap();
    let (_, other, _) = open_from(&site, "hello", &bosse, None);
    let other = other.unwrap();
    assert_eq!(
        save_at(&site, "hello", &token, b"Ada, sens 77", now_ms()),
        200
    );
    assert_eq!(save_at(&site, "hello", &other, b"Bosse", now_ms()), 200);
    client::delete(&mut Direct(&site), &ada).unwrap();
    let file = id.join("keep/hello").join(vy_id::hex(&ada.who().uid));
    assert!(!file.exists(), "gone with the account");
    // The session from before is gone too.
    assert_eq!(
        save_at(&site, "hello", &token, b"after", now_ms() + 1_000),
        403
    );
    assert!(!file.exists());
    // A new one is refused: the account is nobody now.
    assert_eq!(open_from(&site, "hello", &ada, None).0, 403);
    // Another account's is as it was.
    let kept = id.join("keep/hello").join(vy_id::hex(&bosse.who().uid));
    assert_eq!(std::fs::read(kept).unwrap(), b"Bosse");
    assert_eq!(save_at(&site, "hello", &other, b"B", now_ms() + 1_000), 200);
    let _ = std::fs::remove_dir_all(dir);
}

/// Finding 4 of the page (1 in the order written here): one account held
/// as many sessions as it opened, 60 a minute from one address, so that
/// one account could fill the table of 10 000 in under three hours, and
/// every other open was refused until they ran out. Mended: an account
/// holds at most four on a page; a new one takes the place of the one of
/// them that runs out first (and in a full table, of the one of all).
/// Here 60 from one address in one minute: the last four save, the
/// others are gone.
#[test]
fn review_0083_one_account_holds_a_few_sessions_on_a_page() {
    let (site, dir, _) = site();
    let ada = client::register(&mut Direct(&site), HOST, "ada", PASSWORD, now_s()).unwrap();
    let from = Some(IpAddr::V4(Ipv4Addr::new(203, 0, 113, 7)));
    let mut tokens = Vec::new();
    for _ in 0..60 {
        let (status, token, _) = open_from(&site, "hello", &ada, from);
        assert_eq!(status, 200);
        tokens.push(token.unwrap());
    }
    // The 121st request of the minute from the address is refused.
    let r = post_from(&site, &format!("{}nonce", vy_id::PREFIX), &[1], from);
    assert_eq!(r.status, 429);
    let at = now_ms();
    let saved: Vec<u16> = tokens
        .iter()
        .map(|t| save_at(&site, "hello", t, b"x", at))
        .collect();
    assert!(saved[..56].iter().all(|&s| s == 403), "{saved:?}");
    assert!(saved[56..].iter().all(|&s| s == 200), "{saved:?}");
    // One on another page is the account's too, and takes none of these.
    let (status, token, _) = open_from(&site, "other", &ada, None);
    assert_eq!(status, 200);
    assert_eq!(save_at(&site, "other", &token.unwrap(), b"y", at), 200);
    assert_eq!(save_at(&site, "hello", &tokens[59], b"z", at + 1_000), 200);
    let _ = std::fs::remove_dir_all(dir);
}
