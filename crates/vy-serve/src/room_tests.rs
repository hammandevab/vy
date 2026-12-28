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
        from: None,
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
    // The page of the test was signed to reach nothing.
    assert!(
        text(&status).ends_with("requests answered: 0\nthe page may reach: no address\n"),
        "{}",
        text(&status)
    );
    assert_eq!(site.page_reaches("hello"), "no address");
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
    // How many play in the room one names; nothing of others.
    let code = &joined.body[vy_room::TICKET + 2..];
    let counted = post(
        &site,
        "/_vy/room/hello/count",
        &[&[2, code.len() as u8][..], code, &[3], b"ZZZ"].concat(),
    );
    assert_eq!((counted.status, counted.body), (200, vec![1, 0]));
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
    assert_eq!(stats.rooms, 8);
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
    // A server that does not answer fails the test; it does not hang it.
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .unwrap();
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
    use arena_rules::{wire, Phase};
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

    // Each gets the world: the two of them and eight bots, in a round
    // that has just begun, on different teams.
    let mut question = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((0, 0), &[], &mut question);
    let (status, view) = over_tcp(
        port,
        "POST",
        &format!("{base}/sync"),
        &[&a[..vy_room::TICKET], &question[..n]].concat(),
    );
    assert_eq!(status, 200);
    let world = wire::read_view(&view).unwrap();
    assert_eq!(world.you, a[vy_room::TICKET]);
    assert_eq!(world.fig.iter().filter(|f| f.present).count(), 10);
    assert_eq!(world.phase, Phase::Freeze);
    let ada = world.me().unwrap();
    assert_eq!(ada.name(), "Ada");
    let bo = &world.fig[usize::from(b[vy_room::TICKET])];
    assert_eq!(bo.name(), "Bo");
    assert_ne!(ada.team(), bo.team());
    assert_eq!(
        world.fig.iter().filter(|f| f.has(wire::flag::BOT)).count(),
        8
    );
    let n = wire::write_ask((0, 0), &[], &mut question);
    let (_, view) = over_tcp(
        port,
        "POST",
        &format!("{base}/sync"),
        &[&b[..vy_room::TICKET], &question[..n]].concat(),
    );
    let theirs = wire::read_view(&view).unwrap();
    assert_eq!(theirs.you, b[vy_room::TICKET]);
    assert!(theirs.now >= world.now, "the room's clock does not go back");

    // A request that is too long is refused.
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

/// Send `request` on a new connection and read until the server ends
/// the connection or says nothing for `quiet` milliseconds: what came,
/// and whether the server ended it.
///
/// A server that closes with bytes of the client's unread ends the
/// connection with a reset, and what a client then gets of the answer
/// differs: on Linux all of it, on Windows sometimes none. A test that
/// sends more than the server reads asks only that the connection ended
/// and that nothing was answered that should not have been.
fn raw(port: u16, request: &[u8], quiet: u64) -> (String, bool) {
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_millis(quiet)))
        .unwrap();
    stream.write_all(request).unwrap();
    let mut got = Vec::new();
    let mut buf = [0u8; 4096];
    let ended = loop {
        match stream.read(&mut buf) {
            Ok(0) => break true,
            Ok(n) => got.extend_from_slice(&buf[..n]),
            // Quiet for too long: the server holds the connection open.
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                break false
            }
            // Reset: ended.
            Err(_) => break true,
        }
    };
    (String::from_utf8_lossy(&got).into_owned(), ended)
}

fn statuses(answers: &str) -> Vec<u16> {
    answers
        .split("HTTP/1.1 ")
        .skip(1)
        .map(|part| part[..3].parse().unwrap())
        .collect()
}

#[test]
fn a_request_that_declares_a_petabyte_does_not_stop_the_server() {
    // Granskning 0047, fynd 8 a: the library read what was left of a body
    // into a buffer of the declared length, and a process that asks for a
    // petabyte is aborted. Whatever the method and the address.
    let (dir, _, _) = site_dir();
    std::fs::write(dir.join("hello.room.wasm"), small()).unwrap();
    let handle = start(config(&dir), false).unwrap();
    let port = handle.port();
    for (line, status) in [
        ("POST /_vy/room/hello/sync", 413),
        ("POST /_vy/room/hello/join", 413),
        ("POST /hello", 405),
        ("GET /hello", 200),
        ("GET /_vy/room/hello", 200),
    ] {
        for length in ["1000000000000000", "18446744073709551615", "1025"] {
            // Nothing of the body is sent: the answer comes whole.
            let request = format!("{line} HTTP/1.1\r\nHost: x\r\nContent-Length: {length}\r\n\r\n");
            let (answer, closed) = raw(port, request.as_bytes(), 2_000);
            assert_eq!(statuses(&answer), [status], "{line} with {length}");
            // What was not read is taken for nothing: the connection ends
            // there, and the client is told.
            assert!(closed, "{line} with {length}");
            assert!(answer.contains("Connection: close"), "{answer}");
        }
    }
    // The body that was declared and never read is no request: these
    // bytes would have been one.
    let smuggled = "GET /hello HTTP/1.1\r\nHost: x\r\n\r\n";
    let request = format!(
        "POST /_vy/room/hello/sync HTTP/1.1\r\nHost: x\r\nContent-Length: 2000\r\n\r\n{smuggled}"
    );
    let (answer, closed) = raw(port, request.as_bytes(), 2_000);
    assert!(closed, "{answer}");
    assert!(
        matches!(statuses(&answer)[..], [] | [413]),
        "the body was answered as a request: {answer}"
    );
    // Nor is what follows a length that is no number: where that body
    // ends is not known, and the connection ends unanswered.
    for length in ["99999999999999999999999", "12abc", "-1", ""] {
        let request = format!(
            "POST /_vy/room/hello/join HTTP/1.1\r\nHost: x\r\nContent-Length: {length}\r\n\r\n{smuggled}"
        );
        let (answer, closed) = raw(port, request.as_bytes(), 2_000);
        assert_eq!((statuses(&answer), closed), (vec![], true), "{length:?}");
    }
    assert_eq!(over_tcp(port, "GET", "/_vy/room/hello", b"").0, 200);
    handle.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_body_that_never_comes_holds_no_worker() {
    // Granskning 0047, fynd 8 b: four bodies that were declared and never
    // sent held the four workers. Here there are sixteen of every kind,
    // all left open, and the server answers the next request.
    let (dir, _, _) = site_dir();
    std::fs::write(dir.join("hello.room.wasm"), small()).unwrap();
    let handle = start(config(&dir), false).unwrap();
    let port = handle.port();
    let mut held = Vec::new();
    for head in [
        // Longer than a room request may be.
        "Content-Length: 4000\r\n",
        // Short enough, and not there.
        "Content-Length: 300\r\n",
        // Of no stated length.
        "Transfer-Encoding: chunked\r\n",
        // Short enough, and waiting for a go-ahead.
        "Content-Length: 300\r\nExpect: 100-continue\r\n",
        // The whole connection for a body, with a length and without
        // (granskning 0047, uppföljningen, U1).
        "Connection: upgrade\r\n",
        "Connection: Upgrade\r\nUpgrade: websocket\r\nContent-Length: 300\r\n",
        "Connection: keep-alive, upgrade\r\nContent-Length: 4000\r\n",
    ] {
        for _ in 0..16 {
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            write!(
                stream,
                "POST /_vy/room/hello/sync HTTP/1.1\r\nHost: x\r\n{head}\r\n"
            )
            .unwrap();
            held.push(stream);
        }
    }
    let begun = std::time::Instant::now();
    for _ in 0..8 {
        assert_eq!(over_tcp(port, "POST", "/_vy/room/hello/join", &[0]).0, 200);
        assert_eq!(over_tcp(port, "GET", "/hello", b"").0, 200);
    }
    assert!(begun.elapsed().as_secs() < 5, "{:?}", begun.elapsed());
    // What each of them is told, where the server can tell without the
    // body: too long, no length, and no go-ahead.
    let told = |head: &str| {
        let request = format!("POST /_vy/room/hello/sync HTTP/1.1\r\nHost: x\r\n{head}\r\n");
        let (answer, closed) = raw(port, request.as_bytes(), 2_000);
        (statuses(&answer), closed)
    };
    assert_eq!(told("Content-Length: 4000\r\n"), (vec![413], true));
    assert_eq!(told("Transfer-Encoding: chunked\r\n"), (vec![411], true));
    assert_eq!(
        told("Content-Length: 300\r\nExpect: 100-continue\r\n"),
        (vec![417], true)
    );
    assert_eq!(told("Connection: upgrade\r\n"), (vec![400], true));
    assert_eq!(
        told("Connection: Upgrade\r\nUpgrade: websocket\r\nContent-Length: 300\r\n"),
        (vec![400], true)
    );
    // Whatever such a connection goes on to send is read by nobody: a
    // megabyte after the head, and the answer is the same and the server
    // as it was.
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    write!(
        stream,
        "POST /_vy/room/hello/sync HTTP/1.1\r\nHost: x\r\nConnection: upgrade\r\n\r\n"
    )
    .unwrap();
    let chunk = [7u8; 4096];
    for _ in 0..256 {
        if stream.write_all(&chunk).is_err() {
            break;
        }
    }
    // The answer, or a reset in its place (see `raw`): nothing else.
    let mut answer = Vec::new();
    let _ = stream.read_to_end(&mut answer);
    assert!(
        matches!(statuses(&String::from_utf8_lossy(&answer))[..], [] | [400]),
        "{}",
        String::from_utf8_lossy(&answer)
    );
    assert_eq!(over_tcp(port, "POST", "/_vy/room/hello/join", &[0]).0, 200);
    drop(held);
    handle.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_room_body_is_one_that_was_read_ahead() {
    // The longest body a room request may have is one the library has
    // read before a worker sees the request, so a worker never waits for
    // a body.
    let (dir, _, _) = site_dir();
    std::fs::write(dir.join("hello.room.wasm"), small()).unwrap();
    let handle = start(config(&dir), false).unwrap();
    let port = handle.port();
    let most = handle.site().max_body();
    assert!(most <= crate::READ_AHEAD, "{most}");
    assert_eq!(most, 537);

    // A player's requests go over one connection, one after another, and
    // the longest question there is goes with them.
    let join = [0u8];
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .unwrap();
    let mut exchange = |path: &str, body: &[u8]| -> (u16, Vec<u8>, String) {
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n",
            body.len()
        )
        .unwrap();
        stream.write_all(body).unwrap();
        let mut got = Vec::new();
        let mut byte = [0u8; 1];
        while !got.ends_with(b"\r\n\r\n") {
            stream.read_exact(&mut byte).unwrap();
            got.push(byte[0]);
        }
        let head = String::from_utf8(got).unwrap();
        let length: usize = head
            .lines()
            .find_map(|l| l.strip_prefix("Content-Length: "))
            .unwrap()
            .parse()
            .unwrap();
        let mut body = vec![0u8; length];
        stream.read_exact(&mut body).unwrap();
        (head[9..12].parse().unwrap(), body, head)
    };
    let (status, seat, head) = exchange("/_vy/room/hello/join", &join);
    assert_eq!(status, 200);
    assert!(!head.contains("Connection: close"), "{head}");
    let ticket = &seat[..vy_room::TICKET];
    let longest = [ticket, &vec![7u8; vy_room::Limits::default().ask_bytes][..]].concat();
    assert_eq!(longest.len(), most - 1 - vy_room::MAX_CODE);
    for _ in 0..3 {
        let (status, answer, _) = exchange("/_vy/room/hello/sync", &longest);
        assert_eq!(status, 200);
        assert_eq!(answer[4..8], 512u32.to_le_bytes());
    }
    // One byte more than a question may have, and as many as a request
    // may have at all: refused by what they are, on the same connection.
    let (status, _, _) = exchange("/_vy/room/hello/sync", &[&longest[..], &[7u8]].concat());
    assert_eq!(status, 400);
    let (status, _, _) = exchange("/_vy/room/hello/sync", &vec![7u8; most + 1]);
    assert_eq!(status, 413);
    let (status, _, _) = exchange("/_vy/room/hello/sync", &[ticket, &[1u8][..]].concat());
    assert_eq!(status, 200);

    // The status page counts what was answered: one to come in and four
    // questions.
    let status = String::from_utf8(over_tcp(port, "GET", "/_vy/room/hello", b"").1).unwrap();
    assert!(status.contains("requests answered: 5"), "{status}");
    handle.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_site_without_rooms_builds_none() {
    let (dir, _, _) = site_dir();
    let site = Site::open(&config(&dir)).unwrap();
    assert!(site.pages_with_rooms().is_empty());
    assert_eq!(get(&site, "/_vy/room/hello", "*/*").status, 404);
    assert_eq!(post(&site, "/_vy/room/hello/join", &[0]).status, 404);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_first_line_in_a_version_the_server_does_not_speak_is_answered_and_let_go() {
    // Granskning 0047, uppföljningen, U3: the library answered such a
    // line through a writer that waited for itself, and the thread stood
    // there for ever with the connection's descriptors. Each is answered
    // 505 and closed, and a few hundred later the server has the threads
    // it had.
    let (dir, _, _) = site_dir();
    let handle = start(config(&dir), false).unwrap();
    let port = handle.port();
    let threads = || -> Option<usize> {
        let status = std::fs::read_to_string("/proc/self/status").ok()?;
        let line = status.lines().find(|l| l.starts_with("Threads:"))?;
        line.split_whitespace().nth(1)?.parse().ok()
    };
    assert_eq!(over_tcp(port, "GET", "/hello", b"").0, 200);
    let before = threads();
    for version in ["HTTP/2.0", "HTTP/3.0"] {
        for _ in 0..150 {
            let request = format!("GET /hello {version}\r\nHost: x\r\n\r\n");
            let (answer, closed) = raw(port, request.as_bytes(), 5_000);
            assert!(answer.starts_with("HTTP/1.1 505 "), "{version}: {answer}");
            assert!(closed, "{version}");
        }
    }
    assert_eq!(over_tcp(port, "GET", "/hello", b"").0, 200);
    // Where a process can count its threads (Linux): none is left behind.
    // The library keeps a few idle for a while, and other tests of this
    // binary run beside this one.
    if let (Some(before), Some(after)) = (before, threads()) {
        assert!(
            after < before + 100,
            "{before} threads before, {after} after"
        );
    }
    handle.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

// granskning 0064

/// `count` over HTTP (green): a body that is not a count is `400`, one
/// longer than a room request may be `413`, a page without rooms or
/// that is not there `404`; another page's room under the same code is
/// not counted, and the rooms are as they were after it all.
#[test]
fn review_0064_count_over_http_is_refused_as_what_it_is() {
    let (dir, site) = site_with_rooms();
    // A room opened to be counted (after the review only such a room
    // is, granskning 0064, fynd 1).
    let joined = post(
        &site,
        "/_vy/room/docs/intro/join",
        &[4 | vy_room::LISTED, b'K', b'A', b'T', b'T'],
    );
    assert_eq!(joined.status, 200);
    let katt = [1, 4, b'K', b'A', b'T', b'T'];
    let counted = post(&site, "/_vy/room/docs/intro/count", &katt);
    assert_eq!((counted.status, counted.body), (200, vec![1]));
    let other = post(&site, "/_vy/room/hello/count", &katt);
    assert_eq!((other.status, other.body), (200, vec![0]));
    for bad in [&[][..], &[1, 9, b'A'], &[33], &[1, 2, b'A', b'-'], &[0, 0]] {
        assert_eq!(
            post(&site, "/_vy/room/hello/count", bad).status,
            400,
            "{bad:?}"
        );
    }
    let long = vec![0u8; crate::rooms::max_body(&vy_room::Limits::default()) + 1];
    assert_eq!(post(&site, "/_vy/room/hello/count", &long).status, 413);
    assert_eq!(post(&site, "/_vy/room/nope/count", &katt).status, 404);
    let census = text(&get(&site, "/_vy/room/hello", "*/*"));
    assert!(
        census.contains("rooms on this server: 1 of 64")
            && census.contains("players on this server: 1"),
        "{census}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The ID service as a client reaches it, without a socket.
struct Direct<'a>(&'a Site);

impl vy_id::client::Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = post(self.0, &format!("{}{verb}", vy_id::PREFIX), body);
        Ok((r.status, r.body))
    }
    fn key_file(&mut self) -> Result<String, String> {
        let r = ask(self.0, "GET", vy_id::WELL_KNOWN, &[]);
        Ok(text(&r))
    }
}

/// A room learns who a player is from the site, and from nobody else: an
/// assertion for this site over a nonce of its own, taken once, and only
/// for a module that asks (docs/multiplayer/README.md, "Vem en spelare är").
#[test]
fn a_room_learns_who_a_player_is_from_the_site() {
    const HOST: &str = "spel.example:8080";
    let named = SMALL
        .replace(
            r#"(func (export "room_abi")"#,
            r#"(global $told (mut i32) (i32.const 0))
  (func (export "room_who") (param i64 i32 i32 i32)
    (memory.copy (i32.const 4096) (local.get 2) (local.get 3))
    (global.set $told (local.get 3)))
  (func (export "room_abi")"#,
        )
        .replace(
            "(i32.store (i32.const 4096) (local.get 1))",
            "(if (global.get $told) (then (return (i64.or (i64.shl (i64.const 4096) (i64.const 32))
        (i64.extend_i32_u (global.get $told))))))
    (i32.store (i32.const 4096) (local.get 1))",
        );
    let (dir, _, _) = site_dir();
    let hello = std::fs::read(dir.join("hello.vyp")).unwrap();
    std::fs::write(dir.join("plain.vyp"), &hello).unwrap();
    std::fs::write(dir.join("hello.room.wasm"), wat::parse_str(named).unwrap()).unwrap();
    std::fs::write(dir.join("plain.room.wasm"), small()).unwrap();
    let mut config = config(&dir);
    config.id_dir = Some(dir.join("id"));
    config.host_name = Some(HOST.into());
    let server = start(config, false).unwrap();
    let site = server.site();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let ada =
        vy_id::client::register(&mut Direct(site), HOST, "ada", "en fras om älgar", now).unwrap();
    let join = |page: &str| {
        let r = post(site, &format!("{ROOM_PREFIX}{page}/join"), &[0]);
        assert_eq!(r.status, 200, "{}", text(&r));
        r.body[..vy_room::TICKET].to_vec()
    };
    let said = |origin: &str| {
        let nonce = vy_id::client::challenge(&mut Direct(site)).unwrap();
        [&nonce[..], &ada.assert(origin, &nonce).unwrap()].concat()
    };
    let who = |page: &str, ticket: &[u8], said: &[u8]| {
        post(
            site,
            &format!("{ROOM_PREFIX}{page}/who"),
            &[ticket, said].concat(),
        )
    };
    let here = format!("vy://{HOST}");
    let (one, two) = (join("hello"), join("hello"));
    // Another site's assertion, one that is cut, and none.
    assert_eq!(who("hello", &one, &said("vy://annan.example")).status, 403);
    let cut = said(&here);
    assert_ne!(who("hello", &one, &cut[..cut.len() - 1]).status, 200);
    assert_eq!(who("hello", &one, &[]).status, 400);
    assert_eq!(who("hello", &[], &[]).status, 400);
    assert_eq!(
        who("hello", &one, &vec![0; crate::rooms::WHO_BODY]).status,
        413
    );
    // This site's, once: the same bytes name no other player.
    let good = said(&here);
    let r = who("hello", &one, &good);
    assert_eq!((r.status, r.body.len()), (200, 0), "{}", text(&r));
    assert_eq!(who("hello", &two, &good).status, 403);
    assert_eq!(
        who("hello", &one, &said(&here)).status,
        400,
        "named already"
    );
    let told = post(site, &format!("{ROOM_PREFIX}hello/sync"), &two).body;
    assert_eq!(told, [&ada.who().uid[..], b"ada"].concat());
    // A ticket of nobody's costs no nonce, and a room that does not ask
    // is not told.
    let kept = said(&here);
    assert_eq!(who("hello", &[7; vy_room::TICKET], &kept).status, 410);
    assert_eq!(who("plain", &join("plain"), &kept).status, 404);
    assert_eq!(who("nope", &two, &kept).status, 404);
    assert_eq!(who("hello", &two, &kept).status, 200);
    // And over the socket the largest body arrives.
    const { assert!(crate::rooms::WHO_BODY <= crate::READ_AHEAD) };
}
