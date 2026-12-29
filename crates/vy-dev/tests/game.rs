//! `vy-dev new --game` gives a whole game: it passes its own tests, is
//! rustfmt-clean, is built with its room by `vy-dev serve`, and two who go in
//! by the same code are in the same room there.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use vy_dev::scaffold::Scaffold;
use vy_dev::serve::{start, ServeConfig};
use vy_manifest::Package;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The target directory scaffolded test projects share.
fn target_dir() -> PathBuf {
    root().join("target").join("vy-dev-tests")
}

fn post(port: u16, path: &str, body: &[u8]) -> (u16, Vec<u8>) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(60))).unwrap();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost:{port}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).unwrap();
    s.write_all(body).unwrap();
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).unwrap();
    let split = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let status = String::from_utf8_lossy(&raw[9..12]).parse().unwrap();
    (status, raw[split + 4..].to_vec())
}

fn game(name: &str) -> (PathBuf, Scaffold) {
    let tmp = std::env::temp_dir().join(format!("vy-dev-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let scaffold = Scaffold {
        dir: tmp.join(name),
        name: name.into(),
        sdk: Some(root()),
    };
    (tmp, scaffold)
}

#[test]
fn a_new_game_is_whole() {
    let (tmp, scaffold) = game("mitt-spel");
    scaffold.create_game().unwrap();
    let project = &scaffold.dir;

    let cargo = |args: &[&str]| {
        let out = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
            .args(args)
            .current_dir(project)
            .env("CARGO_TARGET_DIR", target_dir())
            .env("CARGO_TERM_COLOR", "never")
            .output()
            .expect("cargo runs");
        let said = String::from_utf8_lossy(&out.stdout).into_owned()
            + &String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "cargo {args:?}:\n{said}");
        said
    };
    cargo(&["fmt", "--all", "--check"]);
    let said = cargo(&["test", "--workspace"]);
    for test in [
        "every_text_has_room_in_every_window ... ok",
        "it_is_won_by_the_good_and_by_the_new ... ok",
    ] {
        assert!(said.contains(test), "{said}");
    }

    let handle = start(ServeConfig {
        port: 0,
        studio_port: 0,
        key_path: Some(tmp.join("dev.key")),
        target_dir: Some(target_dir()),
        ..ServeConfig::new(project)
    })
    .unwrap();
    let port = handle.port;
    assert!(
        handle
            .dev
            .wait_until(Duration::from_secs(600), |s| s.builds >= 1
                && !s.build_requested),
        "the first build did not finish"
    );
    let state = handle.dev.state_json();
    assert_eq!(state["build"]["status"], "ok", "{}", state["build"]["log"]);
    let log = state["build"]["log"].as_str().unwrap();
    assert!(log.contains("--profile=room"), "{log}");
    assert!(!log.contains("warning:"), "{log}");

    // The site is opened again just after the build is said to be done.
    let join = |code: &str| {
        let mut body = vec![code.len() as u8];
        body.extend_from_slice(code.as_bytes());
        body.extend_from_slice(&7u64.to_le_bytes());
        body.extend_from_slice(b"Ask");
        post(port, "/_vy/room/mitt-spel/join", &body)
    };
    let mut first = join("SAMMA");
    for _ in 0..50 {
        if first.0 == 200 {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        first = join("SAMMA");
    }
    let second = join("SAMMA");
    assert_eq!((first.0, second.0), (200, 200), "{first:?} {second:?}");
    // Ticket, seat, and the code's length and letters.
    let seat = |answer: &[u8]| answer[answer.len() - 7];
    assert_eq!((seat(&first.1), seat(&second.1)), (0, 1));
    assert!(first.1.ends_with(b"\x05SAMMA"));

    // The page looks for them on the port this server got.
    let package = project.join("target/vy-dev/site/mitt-spel.vyp");
    let package = Package::unpack(&std::fs::read(package).unwrap()).unwrap();
    let net = package.manifest.capabilities.net.unwrap();
    assert_eq!(net.origins, [format!("http://localhost:{port}")]);
    handle.stop();
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn a_game_is_not_named_as_a_part_of_it() {
    for name in ["rules", "room"] {
        let (_, scaffold) = game(name);
        assert!(scaffold.create_game().is_err());
        assert!(!scaffold.dir.exists());
    }
}
