//! `vy-cli id` against a real ID service on loopback
//! (docs/identitet/README.md).

use crate::id::run;
use anyhow::Result;
use std::path::PathBuf;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-cli-id-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Run `vy-cli id <line>` with `password`: what it printed, or why not.
fn id(line: &str, password: &str) -> Result<String> {
    let args: Vec<String> = line.split(' ').map(String::from).collect();
    let mut out = Vec::new();
    run(&args, &mut || Ok(password.to_string()), &mut out)?;
    Ok(String::from_utf8(out).unwrap())
}

/// The commands, one after another, as somebody would type them: an
/// account is made, the file is the identity, the service says who it
/// is, an assertion made with it holds for a server that has the
/// service's key, a new password opens it on "another computer", and a
/// removed account is gone with its file.
#[test]
fn an_account_from_the_command_line() {
    let dir = temp_dir("all");
    let site = dir.join("site");
    std::fs::create_dir_all(&site).unwrap();
    let server = vy_serve::start(
        vy_serve::Config {
            id_dir: Some(dir.join("id")),
            ..vy_serve::Config::local(&site)
        },
        false,
    )
    .unwrap();
    let host = format!("localhost:{}", server.port());
    let file = dir.join("identity");
    let file = file.to_str().unwrap();
    let first = "en lång fras om älgar";

    let made = id(&format!("register {host} ada --file {file}"), first).unwrap();
    assert!(
        made.starts_with(&format!("ada at {host} (account ")),
        "{made}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(file).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0, "the identity's file is its owner's alone");
    }
    assert_eq!(id(&format!("who --file {file}"), "").unwrap(), made);
    let said = id(&format!("check --file {file}"), "").unwrap();
    assert!(
        said.starts_with("the service says: ada (account "),
        "{said}"
    );
    assert!(id(&format!("renew --file {file}"), "").is_ok());

    // An assertion, checked the way a page's server checks one.
    let origin = "vy://spel.example";
    let hex = id(&format!("assert {origin} 0a0b0c --file {file}"), "").unwrap();
    let assertion: Vec<u8> = (0..hex.trim().len() / 2)
        .map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap())
        .collect();
    let key = vy_id::from_hex::<32>(&server.site().id_key().unwrap()).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let issuers = [vy_id::Issuer { host: &host, key }];
    let who = vy_id::verify_assertion(&assertion, origin, &[10, 11, 12], now, &issuers).unwrap();
    assert_eq!(who.name, "ada");
    assert!(vy_id::verify_assertion(
        &assertion,
        "vy://annan.example",
        &[10, 11, 12],
        now,
        &issuers
    )
    .is_err());

    // A new password, and the account opened with it into another file.
    let second = "en helt ny lång fras";
    id(&format!("password --file {file}"), second).unwrap();
    let other = dir.join("identity-2");
    let other = other.to_str().unwrap();
    assert!(id(&format!("login {host} ada --file {other}"), first).is_err());
    assert!(
        !std::path::Path::new(other).exists(),
        "a failed login writes nothing"
    );
    // The same account; its certificate is a new one, with its own time.
    let account = |said: &str| said.split(", until").next().unwrap().to_string();
    let opened = id(&format!("login {host} ada --file {other}"), second).unwrap();
    assert_eq!(account(&opened), account(&made));

    // What is not a command says how it is asked, and a file that is
    // not an identity is not taken for one.
    let unknown = id(&format!("annat --file {file}"), "")
        .unwrap_err()
        .to_string();
    assert!(unknown.contains("vy-cli id register"), "{unknown}");
    assert!(id("who", "").unwrap_err().to_string().contains("--file"));
    std::fs::write(dir.join("skrot"), b"VYI1 inte en identitet").unwrap();
    assert!(id(&format!("who --file {}", dir.join("skrot").display()), "").is_err());

    id(&format!("delete --file {file}"), "").unwrap();
    assert!(!std::path::Path::new(file).exists());
    assert!(id(&format!("login {host} ada --file {file}"), second).is_err());
    assert!(
        id(&format!("check --file {other}"), "").is_err(),
        "nobody any more"
    );
    server.stop();
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- granskning 0065 ----
//
// Review 0065 (docs/reviews/0065-vy-id-1.md). A test that is ignored is
// red on the branch and names its finding; the others hold.

/// An ID service on loopback with no pages and no accounts: the server,
/// its `localhost:<port>`, and the directory to remove after.
fn service(name: &str) -> (vy_serve::Handle, String, PathBuf) {
    let dir = temp_dir(name);
    let site = dir.join("site");
    std::fs::create_dir_all(&site).unwrap();
    let server = vy_serve::start(
        vy_serve::Config {
            id_dir: Some(dir.join("id")),
            ..vy_serve::Config::local(&site)
        },
        false,
    )
    .unwrap();
    let host = format!("localhost:{}", server.port());
    (server, host, dir)
}

/// Finding 10. The identity's file is its owner's alone, also when a
/// file was there before with the name it is written under.
///
/// On the branch: the mode is given only to a file that is made. Over a
/// file that was there (an empty one somebody made first, an older
/// identity copied from a backup, anything a program with the usual
/// mask wrote) the key is written and the file stays readable by
/// everyone on the machine.
#[cfg(unix)]
#[test]
fn review_0065_an_identity_written_over_a_file_that_was_there_is_its_owner_s_alone() {
    use std::os::unix::fs::PermissionsExt;
    let (server, host, dir) = service("review-mode");
    let file = dir.join("identity");
    std::fs::write(&file, b"").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    let made = id(
        &format!("register {host} ada --file {}", file.display()),
        "en lång fras om älgar",
    );
    let mode = std::fs::metadata(&file).unwrap().permissions().mode();
    let holds_a_key = std::fs::read(&file).unwrap().starts_with(b"VYI1");
    server.stop();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(made.is_ok() && holds_a_key, "{made:?}");
    assert_eq!(mode & 0o077, 0, "the mode is {:o}", mode & 0o777);
}

/// Only this machine is asked without TLS, and only under one of its
/// three names: a host that merely has `localhost` in it, or resolves
/// to this machine under another spelling, is asked over HTTPS as a
/// public one or not at all. So no host a person can be talked into
/// typing has a password's proof or an identity's signature sent in the
/// clear. Nothing reaches the service here, and no file is written.
#[test]
fn review_0065_only_this_machine_under_its_own_name_is_asked_without_tls() {
    let (server, host, dir) = service("review-hosts");
    let port = server.port();
    let file = dir.join("identity");
    for other in [
        format!("user@localhost:{port}"),
        format!("localhost:{port}@127.0.0.1:{port}"),
        format!("LOCALHOST:{port}"),
        format!("localhost.:{port}"),
        format!("127.0.0.2:{port}"),
        format!("127.1:{port}"),
        format!("localhost:{port}/x"),
        format!("localhost:{port}?x="),
        format!("localhost:{port}#"),
        format!("http://localhost:{port}"),
        format!(" localhost:{port}"),
        "localhost:x".to_string(),
        String::new(),
    ] {
        let args: Vec<String> = ["login", &other, "ada", "--file", file.to_str().unwrap()]
            .iter()
            .map(|a| a.to_string())
            .collect();
        let mut out = Vec::new();
        let asked = run(
            &args,
            &mut || Ok("en lång fras om älgar".to_string()),
            &mut out,
        );
        assert!(asked.is_err(), "{other:?}");
        assert!(!file.exists(), "{other:?}");
    }
    let stats = server.stats();
    assert_eq!((stats.ids, stats.keys), (0, 0), "nothing was asked");
    // The same question under the machine's own name is answered.
    let wrong = id(
        &format!("login {host} ada --file {}", file.display()),
        "en lång fras om älgar",
    );
    assert!(
        wrong.unwrap_err().to_string().contains("is wrong"),
        "asked, and no such account"
    );
    assert!(server.stats().ids >= 2 && !file.exists());
    server.stop();
    let _ = std::fs::remove_dir_all(&dir);
}
