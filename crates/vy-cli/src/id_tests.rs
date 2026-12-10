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
