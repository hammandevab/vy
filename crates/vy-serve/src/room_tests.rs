//! Rooms through the router and over a socket.

use crate::tests::{config, get, site_dir};
use crate::{start, Reply, RequestInfo, Site, ROOM_PREFIX};
use std::io::{Read, Write};
use std::path::Path;

/// A room module that takes three players and answers each question with
/// the place it was asked from and the question's length.
const SMALL: &str = r#"(module
  (memory (export "memory") 1)
  (global $players (mut i32) (i32.const 0))
  (func (export "room_abi") (result i32) (i32.const 1))
  (func (export "room_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "room_open") (param i64))
  (func (export "room_join") (param i64 i32 i32) (result i32)
    (if (result i32) (i32.ge_u (global.get $players) (i32.const 3))
      (then (i32.const -1))
      (else
        (global.set $players (i32.add (global.get $players) (i32.const 1)))
        (i32.sub (global.get $players) (i32.const 1)))))
  (func (export "room_leave") (param i64 i32))
  (func (export "room_sync") (param i64 i32 i32 i32) (result i64)
    (if (i32.and (i32.ne (local.get 3) (i32.const 0))
                 (i32.eq (i32.load8_u (local.get 2)) (i32.const 0xF4)))
      (then (unreachable)))
    (i32.store (i32.const 4096) (local.get 1))
    (i32.store (i32.const 4100) (local.get 3))
    (i64.or (i64.shl (i64.const 4096) (i64.const 32)) (i64.const 8))))"#;

fn small() -> Vec<u8> {
    wat::parse_str(SMALL).unwrap()
}

fn arena() -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/rooms/arena.wasm");
    std::fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (run tools/build_modules.sh)", path.display()))
}

fn ask(site: &Site, method: &str, url: &str, body: &[u8]) -> Reply {
    site.reply(&RequestInfo {
        method: method.into(),
        url: url.into(),
        accept: None,
        if_none_match: None,
        host: None,
        body: body.to_vec(),
    })
}

fn post(site: &Site, url: &str, body: &[u8]) -> Reply {
    ask(site, "POST", url, body)
}

fn text(reply: &Reply) -> String {
    String::from_utf8_lossy(&reply.body).into_owned()
}

/// A site whose `hello` and `docs/intro` have the small room module.
fn site_with_rooms() -> (std::path::PathBuf, Site) {
    let (dir, _, _) = site_dir();
    std::fs::write(dir.join("hello.room.wasm"), small()).unwrap();
    std::fs::write(dir.join("docs/intro.room.wasm"), small()).unwrap();
    let site = Site::open(&config(&dir)).unwrap();
    (dir, site)
}

#[test]
fn a_page_with_a_room_module_beside_it_has_rooms() {
    let (dir, site) = site_with_rooms();
    assert!(site.refused_room_modules().is_empty());
    assert_eq!(site.pages_with_rooms(), ["docs/intro", "hello"]);
    let status = get(&site, "/_vy/room/hello", "*/*");
    assert_eq!(status.status, 200);
    assert!(
        text(&status).contains("rooms on this server: 0 of 64"),
        "{}",
        text(&status)
    );
    assert_eq!(status.get("Cache-Control"), Some("no-store"));

    // In, a question, and out.
    let joined = post(&site, "/_vy/room/hello/join", &[0]);
    assert_eq!(joined.status, 200);
    assert_eq!(joined.get("Content-Type"), Some("application/octet-stream"));
    assert_eq!(joined.get("Cache-Control"), Some("no-store"));
    assert_eq!(joined.body.len(), vy_room::TICKET + 2 + 4);
    let ticket = &joined.body[..vy_room::TICKET];
    assert_eq!(joined.body[vy_room::TICKET], 0);
    let asked = post(
        &site,
        "/_vy/room/hello/sync",
        &[ticket, &[1, 2, 3]].concat(),
    );
    assert_eq!(asked.status, 200);
    assert_eq!(asked.body, [0, 0, 0, 0, 3, 0, 0, 0]);
    assert!(text(&get(&site, "/_vy/room/hello", "*/*")).contains("players on this server: 1"));
    let left = post(&site, "/_vy/room/hello/leave", ticket);
    assert_eq!((left.status, left.body.len()), (200, 0));
    let after = post(&site, "/_vy/room/hello/sync", ticket);
    assert_eq!(after.status, 410);
    assert_eq!(after.get("Cache-Control"), Some("no-store"));

    // A page in a directory has its rooms under its whole name.
    let nested = post(&site, "/_vy/room/docs/intro/join", &[0]);
    assert_eq!(nested.status, 200);
    assert_eq!(get(&site, "/_vy/room/docs/intro", "*/*").status, 200);
    // One page's ticket is nothing to another page.
    let other = post(
        &site,
        "/_vy/room/hello/sync",
        &nested.body[..vy_room::TICKET],
    );
    assert_eq!(other.status, 410);

    // Room requests are counted as such, the refused ones as refused.
    let stats = site.stats().snapshot();
    assert_eq!(stats.rooms, 7);
    assert_eq!(stats.rejected, 2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn what_is_not_a_room_request_is_refused_as_what_it_is() {
    let (dir, site) = site_with_rooms();
    for (method, url, body, status) in [
        ("POST", "/_vy/room/hello/dance", &[0u8][..], 404),
        ("POST", "/_vy/room/hello", &[0], 404),
        ("POST", "/_vy/room/nope/join", &[0], 404),
        ("POST", "/_vy/room/../hello/join", &[0], 404),
        ("POST", "/_vy/room//join", &[0], 404),
        ("GET", "/_vy/room/nope", &[], 404),
        ("GET", "/_vy/room/hello/join", &[], 404),
        ("PUT", "/_vy/room/hello/join", &[0], 405),
        ("DELETE", "/_vy/room/hello", &[], 405),
        ("POST", "/_vy/room/hello/join", &[], 400),
        ("POST", "/_vy/room/hello/join", &[1, b'!'], 400),
        ("POST", "/_vy/room/hello/sync", &[1, 2, 3], 400),
        ("POST", "/_vy/room/hello/sync", &[9; 16], 410),
        ("POST", "/_vy/room/hello/leave", &[9; 16], 410),
    ] {
        let reply = ask(&site, method, url, body);
        assert_eq!(reply.status, status, "{method} {url}");
        assert_eq!(
            reply.get("Cache-Control"),
            Some("no-store"),
            "{method} {url}"
        );
    }
    assert_eq!(
        ask(&site, "PUT", "/_vy/room/hello/join", &[0]).get("Allow"),
        Some("GET, HEAD, POST")
    );
    // A body longer than any room request is not looked at.
    let long = vec![0u8; site.max_body() + 1];
    assert_eq!(post(&site, "/_vy/room/hello/join", &long).status, 413);
    let fits = vec![0u8; site.max_body()];
    assert_ne!(post(&site, "/_vy/room/hello/sync", &fits).status, 413);
    // Everything else the server has is still read only.
    let elsewhere = post(&site, "/hello", &[0]);
    assert_eq!(elsewhere.status, 405);
    assert_eq!(elsewhere.get("Allow"), Some("GET, HEAD"));
    assert_eq!(post(&site, "/_vy/roomy", &[0]).status, 405);
    // The fourth to come in gets a room of its own; the small module takes three.
    for k in 0..4 {
        let joined = post(&site, "/_vy/room/hello/join", &[0]);
        assert_eq!(joined.body[vy_room::TICKET], if k == 3 { 0 } else { k });
    }
    assert!(text(&get(&site, "/_vy/room/hello", "*/*")).contains("rooms on this server: 2 of"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_room_module_that_is_refused_leaves_the_page_and_the_server_standing() {
    let (dir, _, _) = site_dir();
    // Not WebAssembly; a module with an import; one beside no package.
    std::fs::write(dir.join("hello.room.wasm"), b"not a module").unwrap();
    let importing = SMALL.replace(
        "(memory (export \"memory\") 1)",
        "(import \"wasi_snapshot_preview1\" \"clock_time_get\" (func (param i32 i64 i32) (result i32))) (memory (export \"memory\") 1)",
    );
    std::fs::write(
        dir.join("docs/intro.room.wasm"),
        wat::parse_str(importing).unwrap(),
    )
    .unwrap();
    std::fs::write(dir.join("lonely.room.wasm"), small()).unwrap();
    let site = Site::open(&config(&dir)).unwrap();
    let refused = site.refused_room_modules();
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(site.pages_with_rooms().is_empty());
    assert_eq!(refused[0].0, "docs/intro");
    assert!(refused[0]
        .1
        .contains("imports wasi_snapshot_preview1.clock_time_get"));
    assert_eq!(refused[1].0, "hello");

    // The pages are served as ever.
    assert_eq!(get(&site, "/hello", crate::MEDIA_PACKAGE).status, 200);
    // Their rooms are not, and the operator is told why.
    let status = get(&site, "/_vy/room/docs/intro", "*/*");
    assert_eq!(status.status, 500);
    assert!(
        text(&status).contains("room module refused: it imports"),
        "{}",
        text(&status)
    );
    assert_eq!(post(&site, "/_vy/room/docs/intro/join", &[0]).status, 404);
    assert_eq!(post(&site, "/_vy/room/hello/join", &[0]).status, 404);
    // A room module without its page is nobody's.
    assert_eq!(get(&site, "/_vy/room/lonely", "*/*").status, 404);
    assert_eq!(post(&site, "/_vy/room/lonely/join", &[0]).status, 404);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_room_that_fails_says_so_without_saying_how() {
    let (dir, site) = site_with_rooms();
    let joined = post(&site, "/_vy/room/hello/join", &[0]);
    let ticket = &joined.body[..vy_room::TICKET];
    let failed = post(&site, "/_vy/room/hello/sync", &[ticket, &[0xF4]].concat());
    assert_eq!(failed.status, 500);
    // The trap and its addresses are for the server's log, not for whoever asked.
    assert_eq!(text(&failed), "the room failed\n");
    assert_eq!(post(&site, "/_vy/room/hello/sync", ticket).status, 410);
    assert!(text(&get(&site, "/_vy/room/hello", "*/*")).contains("rooms that failed: 1"));
    assert_eq!(post(&site, "/_vy/room/hello/join", &[0]).status, 200);
    let _ = std::fs::remove_dir_all(&dir);
}

/// One request over a new connection: the status and the body.
fn over_tcp(port: u16, method: &str, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    let head = String::from_utf8_lossy(&response[..12]).into_owned();
    let status = head[9..12].parse().unwrap();
    let at = response.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    (status, response[at..].to_vec())
}

#[test]
fn arena_is_played_over_a_socket() {
    use arena_rules::{wire, Input, Phase};
    let (dir, _, _) = site_dir();
    std::fs::write(dir.join("hello.room.wasm"), arena()).unwrap();
    let handle = start(config(&dir), false).unwrap();
    let port = handle.port();
    let base = format!("{ROOM_PREFIX}hello");

    // Two come in to the same room.
    let (status, a) = over_tcp(port, "POST", &format!("{base}/join"), b"\x00Ada");
    assert_eq!(status, 200);
    let code = a[vy_room::TICKET + 2..].to_vec();
    let named = [&[code.len() as u8][..], &code, b"Bo"].concat();
    let (status, b) = over_tcp(port, "POST", &format!("{base}/join"), &named);
    assert_eq!(status, 200);
    assert_eq!((a[vy_room::TICKET], b[vy_room::TICKET]), (0, 1));
    assert_eq!(&b[vy_room::TICKET + 2..], &code[..]);

    // The first asks for three bots and gets the world.
    let mut question = [0u8; wire::MAX_ASK];
    let n = wire::write_ask(0, &[Input::AddBot; 3], &mut question);
    let (status, view) = over_tcp(
        port,
        "POST",
        &format!("{base}/sync"),
        &[&a[..vy_room::TICKET], &question[..n]].concat(),
    );
    assert_eq!(status, 200);
    let mut world = wire::World::new();
    let head = wire::read_view(&view, &mut world).unwrap();
    assert!(head.fresh);
    assert_eq!(head.you, 0);
    assert_eq!(world.n_fig, 5);
    assert_eq!(world.phase, Phase::Countdown);
    assert_eq!(world.figure(0).unwrap().name(), "Ada");
    assert_eq!(world.figure(1).unwrap().name(), "Bo");
    assert!(world.figure(4).unwrap().is(wire::flag::BOT));

    // The second asks with the revision it has: first none, then the room's.
    let n = wire::write_ask(0, &[], &mut question);
    let (_, view) = over_tcp(
        port,
        "POST",
        &format!("{base}/sync"),
        &[&b[..vy_room::TICKET], &question[..n]].concat(),
    );
    let mut theirs = wire::World::new();
    let first = wire::read_view(&view, &mut theirs).unwrap();
    assert_eq!((first.you, first.fresh), (1, true));
    assert_eq!(theirs.n_fig, 5);
    assert!(first.now >= head.now, "the room's clock does not go back");
    let n = wire::write_ask(first.rev, &[], &mut question);
    let (_, view) = over_tcp(
        port,
        "POST",
        &format!("{base}/sync"),
        &[&b[..vy_room::TICKET], &question[..n]].concat(),
    );
    let again = wire::read_view(&view, &mut theirs).unwrap();
    assert!(!again.fresh, "nothing has changed in a countdown");
    assert_eq!(view.len(), 13);

    // A request that is too long is refused before it is read to the end.
    let long = vec![0u8; handle.site().max_body() + 100];
    assert_eq!(
        over_tcp(port, "POST", &format!("{base}/sync"), &long).0,
        413
    );
    // The page beside the rooms is the page it was.
    assert_eq!(over_tcp(port, "GET", &base, b"").0, 200);
    assert!(handle.stats().rooms >= 5);
    handle.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
