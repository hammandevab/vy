//! `vy-dev publish` and `vy-dev unpublish`: a page on a site's users'
//! pages, `vy://<name>.<zone>/<page>`, without a server of one's own
//! (`docs/bygg/README.md`, steg 1).
//!
//! Two keys, kept in the client's directory ([`paths::data_dir`]) and
//! never in the project:
//!
//! - the **signing key** ([`SIGNING_KEY_FILE`]), which signs the page's
//!   manifest (SPEC-7.4.1) and which clients pin (SPEC-7.4.4); made by the
//!   first publish. The site registers it with the first upload and
//!   refuses pages signed by another. Lost, or replaced after "Börja om"
//!   on `publicera`, it leaves everyone who visited the pages before
//!   seeing them without permissions for good: a client never forgets a
//!   pinned key. Keep it, and a copy of it ([`KEEP_THE_KEY`]).
//! - the **publishing key** ([`TOKEN_FILE`], or [`ENV_TOKEN`]), which lets
//!   this computer change what the account's host serves. It is made on
//!   the site's page `publicera` in VyberWeb and taken back there; `vy-dev
//!   publish --save-key` reads it from the keyboard without showing it and
//!   keeps it, with the site it is for, readable by the user alone. It is
//!   sent to that site and no other, and never printed.

use crate::paths;
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::time::Duration;
use vy_manifest::SigningKey;
use vy_serve::{parse_token_text, SIDOR_PREFIX, SIDOR_TOKEN, SIDOR_UPLOAD_PREFIX, SIDOR_VERSION};

/// The site published on when none is named.
pub const DEFAULT_SITE: &str = "www.vyber.se";
/// The environment variable that may hold the publishing key.
pub const ENV_TOKEN: &str = "VY_PUBLISH_KEY";
/// The publishing key's file in the client's directory.
pub const TOKEN_FILE: &str = "publish.token";
/// The signing key's file in the client's directory.
pub const SIGNING_KEY_FILE: &str = "publish.key";
/// How long an upload may take, all of it.
pub const TIMEOUT: Duration = Duration::from_secs(300);
/// The site [`ENV_TOKEN`] is for, when it is not [`DEFAULT_SITE`].
pub const ENV_TOKEN_SITE: &str = "VY_PUBLISH_SITE";
/// What `vy-dev publish` says of the signing key (granskning 0147, fynd 3).
pub const KEEP_THE_KEY: &str = "keep it, and a copy of it somewhere safe: the site takes pages signed by it alone, and if it is lost or replaced, everyone who has visited your pages sees them without permissions for good";

/// The URL of the site `to` names: a host (`www.vyber.se`), which is
/// reached over HTTPS, or a whole `https://` origin; `http://` only to a
/// loopback host, for a site on this computer. Nothing after the host.
pub fn site_url(to: &str) -> Result<String> {
    let to = to.trim().trim_end_matches('/');
    let (scheme, rest) = match to.split_once("://") {
        Some((s, r)) => (s.to_ascii_lowercase(), r),
        None => ("https".to_string(), to),
    };
    if rest.is_empty()
        || rest.contains(['/', '?', '#', '@'])
        || rest.bytes().any(|b| b <= b' ' || b >= 0x7f)
    {
        bail!("{to:?} is not a site: a host, or https://<host>[:port]");
    }
    let host = if rest.starts_with('[') {
        rest.split(']')
            .next()
            .map(|h| format!("{h}]"))
            .unwrap_or_default()
    } else {
        rest.split(':').next().unwrap_or("").to_ascii_lowercase()
    };
    match scheme.as_str() {
        "https" => Ok(format!("https://{rest}")),
        "http" if matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") => {
            Ok(format!("http://{rest}"))
        }
        "http" => bail!("{to:?}: a site is reached over https://, but on this computer"),
        _ => bail!("{to:?} is not a site: a host, or https://<host>[:port]"),
    }
}

/// Where the publishing key is kept: `<data_dir>/publish.token`.
pub fn token_path() -> Result<PathBuf> {
    paths::data_dir()
        .map(|d| d.join(TOKEN_FILE))
        .ok_or_else(|| anyhow!("no home directory in the environment: set VY_DATA_DIR"))
}

/// Where the signing key is kept: `explicit` (`--key`), else
/// `<data_dir>/publish.key`.
pub fn signing_key_path(explicit: Option<&Path>) -> Result<PathBuf> {
    if let Some(p) = explicit {
        return Ok(p.to_path_buf());
    }
    paths::data_dir()
        .map(|d| d.join(SIGNING_KEY_FILE))
        .ok_or_else(|| {
            anyhow!("no home directory in the environment: pass --key or set VY_DATA_DIR")
        })
}

/// The page `publicera` of the site at `site` (a URL from [`site_url`]),
/// where its publishing keys are made: `vy://<host>/publicera`.
pub fn publicera_address(site: &str) -> String {
    let host = site.split_once("://").map_or(site, |(_, host)| host);
    format!("vy://{host}/publicera")
}

/// What to say when there is no publishing key for the site at `site` (a
/// URL from [`site_url`]).
pub fn no_token_help(site: &str) -> String {
    let save = match site.strip_prefix("https://") {
        Some(DEFAULT_SITE) => String::from("vy-dev publish --save-key"),
        _ => format!("vy-dev publish --save-key --to {site}"),
    };
    format!(
        "no publishing key: open {} in VyberWeb, make one there, and run `{save}` (or set {ENV_TOKEN})",
        publicera_address(site)
    )
}

/// The publishing key for the site at `site` (a URL from [`site_url`]):
/// [`ENV_TOKEN`] when it is set, for the site [`ENV_TOKEN_SITE`] names (or
/// [`DEFAULT_SITE`]); else the file, for the site it was saved for. A key
/// is never handed to another site than its own (granskning 0147, fynd 8).
pub fn read_token(file: &Path, site: &str) -> Result<Option<[u8; SIDOR_TOKEN]>> {
    if let Some(text) = std::env::var(ENV_TOKEN)
        .ok()
        .filter(|v| !v.trim().is_empty())
    {
        let own =
            site_url(&std::env::var(ENV_TOKEN_SITE).unwrap_or_else(|_| DEFAULT_SITE.to_string()))?;
        if own != site {
            bail!("{ENV_TOKEN} is for {own} ({ENV_TOKEN_SITE}), not {site}");
        }
        return parse_token_text(&text)
            .map(Some)
            .ok_or_else(|| anyhow!("the publishing key is not one: vypk_ and 64 hex digits"));
    }
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("reading {}", file.display())),
    };
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let token = lines
        .next()
        .and_then(parse_token_text)
        .ok_or_else(|| anyhow!("{} holds no publishing key", file.display()))?;
    let saved = lines.find_map(|l| l.strip_prefix("site ")).ok_or_else(|| {
        anyhow!(
            "{} does not say which site its key is for: save it again with --save-key",
            file.display()
        )
    })?;
    if saved != site {
        bail!(
            "the publishing key in {} is for {saved}, not {site}: make one for {site} and save it with --save-key --to",
            file.display()
        );
    }
    Ok(Some(token))
}

/// Keep the publishing key `text` for the site at `site` in `file`,
/// readable by the user alone where the system has such a thing. Refused
/// when it is not one.
pub fn save_token(text: &str, site: &str, file: &Path) -> Result<()> {
    let token = parse_token_text(text)
        .ok_or_else(|| anyhow!("that is not a publishing key: vypk_ and 64 hex digits"))?;
    if let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let tmp = file.with_extension("tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options
        .open(&tmp)
        .with_context(|| format!("writing {}", tmp.display()))?;
    let saved = format!("{}\nsite {site}\n", vy_serve::token_text(&token));
    std::io::Write::write_all(&mut f, saved.as_bytes())
        .and_then(|()| f.sync_all())
        .with_context(|| format!("writing {}", tmp.display()))?;
    drop(f);
    std::fs::rename(&tmp, file).with_context(|| format!("writing {}", file.display()))
}

/// What the site answered: its status and its words.
fn post(url: &str, body: &[u8]) -> Result<(u16, String)> {
    let config = ureq::config::Config::builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(TIMEOUT))
        .user_agent("vy-dev")
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut resp = agent
        .post(url)
        .header("Content-Type", "application/octet-stream")
        .send(body)
        .map_err(|e| anyhow!("{url}: {e}"))?;
    let status = resp.status().as_u16();
    let bytes = resp
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_vec()
        .unwrap_or_default();
    Ok((status, String::from_utf8_lossy(&bytes).trim().to_string()))
}

/// Upload `package`, signed by `key`, as `page` of the account whose
/// publishing key is `token`, to the site at `site` (a URL from
/// [`site_url`]): the page's `vy://` address.
pub fn upload(
    site: &str,
    page: &str,
    token: &[u8; SIDOR_TOKEN],
    key: &SigningKey,
    package: &[u8],
) -> Result<String> {
    if !vy_serve::sidor_page_name_ok(page) {
        bail!("{page:?} cannot be a page's name: a-z, 0-9, - and _, at most 64, not index");
    }
    if package.len() > vy_serve::SIDOR_MAX_PACKAGE {
        bail!(
            "the package is {} bytes; a site takes at most {} MiB",
            package.len(),
            vy_serve::SIDOR_MAX_PACKAGE >> 20
        );
    }
    if let Err(vy_manifest::PackageError::TooLarge(most)) =
        vy_manifest::Package::unpack_within(package, vy_serve::SIDOR_MAX_UNPACKED)
    {
        bail!("a site takes at most {} MiB unpacked", most >> 20);
    }
    let mut body = Vec::with_capacity(vy_serve::SIDOR_UPLOAD_HEAD + package.len());
    body.push(SIDOR_VERSION);
    body.extend_from_slice(token);
    body.extend_from_slice(&key.public().to_bytes());
    body.extend_from_slice(package);
    let (status, text) = post(&format!("{site}{SIDOR_UPLOAD_PREFIX}{page}"), &body)?;
    match status {
        200 => Ok(text),
        404 => bail!("{site} publishes no users' pages ({status})"),
        _ => bail!("{site} said {status}: {text}"),
    }
}

/// Remove `page` of the account whose publishing key is `token`.
pub fn unpublish(site: &str, page: &str, token: &[u8; SIDOR_TOKEN]) -> Result<()> {
    if !vy_serve::sidor_page_name_ok(page) {
        bail!("{page:?} cannot be a page's name");
    }
    let body = [&[SIDOR_VERSION][..], token].concat();
    let (status, text) = post(&format!("{site}{SIDOR_PREFIX}unpublish/{page}"), &body)?;
    match status {
        200 => Ok(()),
        _ => bail!("{site} said {status}: {text}"),
    }
}

/// One line from standard input, not shown as it is typed or pasted when
/// standard input is a terminal (granskning 0147, fynd 8).
pub fn read_secret_line() -> std::io::Result<String> {
    use std::io::IsTerminal;
    let stdin = std::io::stdin();
    let shown = stdin.is_terminal();
    let hidden = shown.then(Hidden::begin);
    let mut line = String::new();
    let read = stdin.read_line(&mut line);
    drop(hidden);
    if shown {
        eprintln!();
    }
    read.map(|_| line)
}

/// The terminal's echo, off while this lives.
#[cfg(unix)]
struct Hidden;

#[cfg(unix)]
impl Hidden {
    fn begin() -> Hidden {
        let _ = std::process::Command::new("stty").arg("-echo").status();
        Hidden
    }
}

#[cfg(unix)]
impl Drop for Hidden {
    fn drop(&mut self) {
        let _ = std::process::Command::new("stty").arg("echo").status();
    }
}

/// The console's echo, off while this lives.
#[cfg(windows)]
struct Hidden(Option<u32>);

#[cfg(windows)]
impl Hidden {
    fn begin() -> Hidden {
        use windows_sys::Win32::System::Console::{
            GetConsoleMode, GetStdHandle, SetConsoleMode, ENABLE_ECHO_INPUT, STD_INPUT_HANDLE,
        };
        // SAFETY: the standard input's handle, and a mode the call that
        // reads it writes.
        unsafe {
            let input = GetStdHandle(STD_INPUT_HANDLE);
            let mut mode = 0u32;
            if GetConsoleMode(input, &mut mode) == 0 {
                return Hidden(None);
            }
            SetConsoleMode(input, mode & !ENABLE_ECHO_INPUT);
            Hidden(Some(mode))
        }
    }
}

#[cfg(windows)]
impl Drop for Hidden {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Console::{GetStdHandle, SetConsoleMode, STD_INPUT_HANDLE};
        if let Some(mode) = self.0 {
            // SAFETY: the standard input's handle and the mode it had.
            unsafe {
                SetConsoleMode(GetStdHandle(STD_INPUT_HANDLE), mode);
            }
        }
    }
}

#[cfg(not(any(unix, windows)))]
struct Hidden;

#[cfg(not(any(unix, windows)))]
impl Hidden {
    fn begin() -> Hidden {
        Hidden
    }
}
