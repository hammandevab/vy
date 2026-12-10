//! `vy-cli id`: an account at an ID service, without a window
//! (docs/identitet/README.md).
//!
//! What the client's own login does, as commands: make an account, open
//! one, see whose identity a file holds, have the service say who it is,
//! change the password, remove the account. The identity is kept in the
//! file named with `--file`, **which holds the key**: whoever reads it is
//! the account.
//!
//! A password is read from the environment (`VY_ID_PASSWORD`) or as a
//! line on standard input, never from the command line, where every
//! process on the machine could read it.

use anyhow::{anyhow, bail, Context, Result};
use std::io::Write;
use std::path::Path;
use vy_id::client::{self, Identity, Transport};
use vy_proto::{NetClass, Options, Requester};

/// What `vy-cli id` is asked with.
pub const USAGE: &str = "\
vy-cli id register <host> <name> --file <identity>   (the password: VY_ID_PASSWORD, or a line on standard input)
  vy-cli id login <host> <name> --file <identity>
  vy-cli id who --file <identity>
  vy-cli id renew --file <identity>
  vy-cli id check --file <identity>                    (the service says who the identity is)
  vy-cli id assert <origin> <challenge hex> --file <identity>
  vy-cli id password --file <identity>                 (a new password, read as above)
  vy-cli id delete --file <identity>";

/// The most bytes of an answer from a service.
const ANSWER_MAX: u64 = 4096;

/// A service over HTTPS, or over HTTP when it is this machine
/// (SPEC-7.1.3).
struct Http {
    requester: Requester,
    base: String,
    class: NetClass,
}

impl Http {
    fn to(host: &str) -> Http {
        let name = host.rsplit_once(':').map_or(host, |(name, port)| {
            if port.bytes().all(|b| b.is_ascii_digit()) {
                name
            } else {
                host
            }
        });
        let local = matches!(name, "localhost" | "127.0.0.1" | "[::1]");
        Http {
            // Nothing is cached: the directory is never made.
            requester: Requester::new(&Options::new(std::env::temp_dir().join("vy-cli-id"))),
            base: format!("{}://{host}", if local { "http" } else { "https" }),
            class: if local {
                NetClass::Loopback
            } else {
                NetClass::Public
            },
        }
    }

    fn ask(&self, method: &str, path: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.requester
            .request(
                method,
                &format!("{}{path}", self.base),
                body,
                self.class,
                ANSWER_MAX,
            )
            .map_err(|e| e.to_string())
    }
}

impl Transport for Http {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        self.ask("POST", &format!("{}{verb}", vy_id::PREFIX), body)
    }

    fn key_file(&mut self) -> Result<String, String> {
        match self.ask("GET", vy_id::WELL_KNOWN, b"")? {
            (200, body) => String::from_utf8(body).map_err(|e| e.to_string()),
            (status, _) => Err(format!("{} answered {status}", vy_id::WELL_KNOWN)),
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The password: the environment's, or a line on standard input.
pub fn password_from_env_or_stdin() -> Result<String> {
    if let Ok(password) = std::env::var("VY_ID_PASSWORD") {
        return Ok(password);
    }
    eprint!("password (shown as it is typed): ");
    let mut line = String::new();
    std::io::stdin()
        .read_line(&mut line)
        .context("reading the password")?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

fn load(file: &Path) -> Result<Identity> {
    let bytes = std::fs::read(file).with_context(|| file.display().to_string())?;
    Identity::from_bytes(&bytes).ok_or_else(|| anyhow!("{}: not an identity", file.display()))
}

/// Write the identity for its owner alone: the file is the account.
/// Also when a file was there before, whoever could read that one.
fn save(file: &Path, identity: &Identity) -> Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let write = || -> std::io::Result<()> {
        let mut f = options.open(file)?;
        // A file that was there keeps the mode it had: made the
        // owner's alone before anything of the key is in it.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        f.set_len(0)?;
        f.write_all(&identity.to_bytes())
    };
    write().with_context(|| file.display().to_string())
}

fn hex_bytes(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(text.get(2 * i..2 * i + 2)?, 16).ok())
        .collect()
}

/// Run `vy-cli id <args>`: what it says goes to `out`, and a password,
/// when one is needed, comes from `password`.
pub fn run(
    args: &[String],
    password: &mut dyn FnMut() -> Result<String>,
    out: &mut dyn Write,
) -> Result<()> {
    let mut file = None;
    let mut rest = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--file" {
            file = it.next().cloned();
        } else {
            rest.push(a.as_str());
        }
    }
    let file = file.ok_or_else(|| anyhow!("--file <identity> is required\n  {USAGE}"))?;
    let file = Path::new(&file);
    let said = |out: &mut dyn Write, identity: &Identity| -> Result<()> {
        let who = identity.who();
        writeln!(
            out,
            "{} at {} (account {}, until {})",
            who.name,
            identity.issuer(),
            vy_id::hex(&who.uid),
            who.expires
        )?;
        Ok(())
    };
    match rest.as_slice() {
        ["register", host, name] => {
            let identity = client::register(&mut Http::to(host), host, name, &password()?, now())?;
            save(file, &identity)?;
            said(out, &identity)
        }
        ["login", host, name] => {
            let identity = client::login(&mut Http::to(host), host, name, &password()?, now())?;
            save(file, &identity)?;
            said(out, &identity)
        }
        ["who"] => said(out, &load(file)?),
        ["renew"] => {
            let mut identity = load(file)?;
            client::renew(&mut Http::to(identity.issuer()), &mut identity, now())?;
            save(file, &identity)?;
            said(out, &identity)
        }
        ["check"] => {
            let identity = load(file)?;
            let mut t = Http::to(identity.issuer());
            let challenge = client::challenge(&mut t)?;
            let origin = format!("vy://{}", identity.issuer());
            let assertion = identity
                .assert(&origin, &challenge)
                .ok_or_else(|| anyhow!("{origin} is too long an address to sign for"))?;
            let (level, uid, name) = client::check(&mut t, &challenge, &assertion)?;
            writeln!(
                out,
                "the service says: {name} (account {}, level {level})",
                vy_id::hex(&uid)
            )?;
            Ok(())
        }
        ["assert", origin, challenge] => {
            let challenge =
                hex_bytes(challenge).ok_or_else(|| anyhow!("the challenge is not hex"))?;
            if challenge.is_empty() || challenge.len() > vy_id::CHALLENGE_MAX {
                bail!("a challenge is 1 to {} bytes", vy_id::CHALLENGE_MAX);
            }
            let assertion = load(file)?
                .assert(origin, &challenge)
                .ok_or_else(|| anyhow!("{origin} is too long an address to sign for"))?;
            writeln!(out, "{}", vy_id::hex(&assertion))?;
            Ok(())
        }
        ["password"] => {
            let identity = load(file)?;
            client::change_password(&mut Http::to(identity.issuer()), &identity, &password()?)?;
            writeln!(out, "the password is changed")?;
            Ok(())
        }
        ["delete"] => {
            let identity = load(file)?;
            client::delete(&mut Http::to(identity.issuer()), &identity)?;
            std::fs::remove_file(file).with_context(|| file.display().to_string())?;
            writeln!(out, "the account is removed")?;
            Ok(())
        }
        _ => bail!("usage:\n  {USAGE}"),
    }
}
