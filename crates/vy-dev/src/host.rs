//! `vy-dev host`: a site that is built already, signed and served where it
//! runs. It is what the image of a project's own `Dockerfile` starts
//! (`docs/RAILWAY.md`), so that whoever builds pages needs a git repository
//! and a host that builds a `Dockerfile`, and nothing on their own computer.
//!
//! The packages are built and checked when the image is, signed with a key
//! nobody keeps. Here, where the address and the publisher's key are known,
//! they are signed again. The key is, in this order:
//!
//! 1. `VY_KEY`, 64 hex digits: the host's own secret;
//! 2. `vy/signing.key` on the volume (`--data`, or the one Railway mounts):
//!    made at the first start and kept there;
//! 3. one of this start's own, which is gone at the next.
//!
//! The third is enough where no key can be confirmed: a host without its
//! record in DNS (`<name>.up.railway.app`) shows its pages as from an
//! unconfirmed publisher, and no client keeps their key (SPEC-7.4.7). With a
//! domain and a record of one's own the key is kept by every visitor, and
//! has to be the same for good (SPEC-7.4.4): then it is the first or the
//! second, and [`Host::start`] says so.

use crate::paths;
use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use vy_manifest::{Package, SigningKey};

/// The publisher's key in the environment, as 64 hex digits.
pub const ENV_KEY: &str = "VY_KEY";
/// The ID service whose accounts the site takes: its host and its key, as
/// its `/.well-known/vy-id` says them.
pub const ENV_TRUST: &str = "VY_ID_TRUST";
/// What it says for a site that takes nobody's accounts.
pub const TRUST_NOBODY: &str = "nej";
/// Where what the pages keep for them is, on the volume.
pub const ID_ON_VOLUME: &str = "vy/id";
/// The key's place on the volume.
pub const KEY_ON_VOLUME: &str = "vy/signing.key";
/// The public key's file in the directory served.
const PUBLIC_KEY: &str = "signing.key.pub";

/// Where the publisher's key came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyFrom {
    /// The environment.
    Environment,
    /// The volume; true when it was made now.
    Volume(PathBuf, bool),
    /// Nowhere: this start's own.
    ThisStart,
}

/// What `vy-dev host` was told, by its flags and by the environment.
#[derive(Clone, Debug, Default)]
pub struct Host {
    /// The site as built: `<page>.vyp`, `<page>.room.wasm` beside a page
    /// that has rooms, and `webb/` with the web view's files.
    pub site: PathBuf,
    /// A directory that is there after the next start too.
    pub data: Option<PathBuf>,
    /// `VY_KEY`.
    pub key: Option<String>,
    /// `VY_ID_TRUST`: the ID service whose accounts the site takes, so that
    /// its pages know who somebody is and can keep something for them. It is
    /// kept in `vy/id` in `data`; without that nothing is kept, and people
    /// are known until the next start.
    pub id_trust: Option<vy_serve::IdTrust>,
    /// The host of the site's address, with its port when that is not 443;
    /// `localhost:<port>` without one.
    pub host_name: Option<String>,
    /// The address and port to listen on; port 0 picks a free one.
    pub bind: String,
    /// See `bind`.
    pub port: u16,
    /// The asker's address is what the proxy in front says it is.
    pub behind_proxy: bool,
    /// Every answer is logged.
    pub log: bool,
}

/// A site that is served.
pub struct Hosted {
    /// The server; it stops when this is dropped.
    pub server: vy_serve::Handle,
    /// Where the publisher's key came from.
    pub key_from: KeyFrom,
    /// The publisher's public key.
    pub public: vy_manifest::PublicKey,
    /// The pages' names.
    pub pages: Vec<String>,
    /// This start's own: what is served, as it was signed here, and who is
    /// logged in when there is no volume.
    own: PathBuf,
}

impl Drop for Hosted {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.own);
    }
}

/// The key, and where it was found.
fn key(env: Option<&str>, data: Option<&Path>) -> Result<(SigningKey, KeyFrom)> {
    if let Some(text) = env {
        // Never said back: what is wrong with a secret is its length or a
        // sign in it, and its name is enough to find it.
        let seed =
            vy_manifest::from_hex::<32>(&text.trim().to_ascii_lowercase()).ok_or_else(|| {
                anyhow!("{ENV_KEY} is not 64 hex digits (openssl rand -hex 32 makes such a key)")
            })?;
        return Ok((SigningKey::from_seed(&seed), KeyFrom::Environment));
    }
    if let Some(dir) = data {
        let path = dir.join(KEY_ON_VOLUME);
        let (key, made) = paths::load_or_create_key(&path)
            .with_context(|| format!("the publisher's key in {}", path.display()))?;
        return Ok((key, KeyFrom::Volume(path, made)));
    }
    let key = vy_publish::keygen().map_err(|e| anyhow!("{e}"))?;
    Ok((key, KeyFrom::ThisStart))
}

impl Host {
    /// As the environment has it: Railway's names, and `vy-serve`'s own.
    /// `get` gives a variable that is set and not empty.
    pub fn from_env(site: PathBuf, get: impl Fn(&str) -> Option<String>) -> Result<Host> {
        let on_railway = get("RAILWAY_PUBLIC_DOMAIN").is_some();
        let port = get("PORT").unwrap_or_else(|| "8080".into());
        Ok(Host {
            site,
            data: get("RAILWAY_VOLUME_MOUNT_PATH").map(PathBuf::from),
            key: get(ENV_KEY),
            id_trust: match get(ENV_TRUST) {
                // Who has logged in at www.vyber.se is the same person here,
                // and whoever runs the site has done nothing for it.
                None => vy_serve::IdTrust::parse(vy_serve::VYBER_ID),
                Some(text) if text.trim() == TRUST_NOBODY => None,
                Some(text) => Some(vy_serve::IdTrust::parse(&text).ok_or_else(|| {
                    anyhow!("{ENV_TRUST} is not a host and its key, as https://<host>/.well-known/vy-id says them, nor {TRUST_NOBODY:?}")
                })?),
            },
            host_name: get("VY_HOST_NAME").or_else(|| get("RAILWAY_PUBLIC_DOMAIN")),
            bind: get("VY_BIND").unwrap_or_else(|| "0.0.0.0".into()),
            port: port
                .parse()
                .map_err(|_| anyhow!("PORT is {port:?}, not a port"))?,
            behind_proxy: on_railway || get("VY_BEHIND_PROXY").is_some_and(|v| v != "0"),
            log: true,
        })
    }

    /// The site's origin, which a page that talks to its own server is
    /// fitted to: HTTPS, but for a name that is this computer.
    fn origin(&self) -> String {
        let host = self
            .host_name
            .clone()
            .unwrap_or_else(|| format!("localhost:{}", self.port));
        let name = host.split(':').next().unwrap_or("");
        let local = name == "localhost" || name == "127.0.0.1" || host.starts_with("[::1]");
        format!("{}://{host}", if local { "http" } else { "https" })
    }

    /// Signs what is in the site and serves it.
    pub fn start(&self) -> Result<Hosted> {
        let (key, key_from) = key(self.key.as_deref(), self.data.as_deref())?;
        let own = scratch()?;
        let signed = own.join("sajt");
        std::fs::create_dir_all(&signed)
            .with_context(|| format!("creating {}", signed.display()))?;
        let made = self.sign(&key, &signed);
        let pages = match made {
            Ok(pages) => pages,
            Err(e) => {
                let _ = std::fs::remove_dir_all(&own);
                return Err(e);
            }
        };
        let config = vy_serve::Config {
            bind: self.bind.clone(),
            port: self.port,
            host_name: self.host_name.clone(),
            public_key_file: Some(signed.join(PUBLIC_KEY)),
            behind_proxy: self.behind_proxy,
            id_dir: self.id_trust.as_ref().map(|_| match &self.data {
                Some(d) => d.join(ID_ON_VOLUME),
                None => own.join("id"),
            }),
            id_fleeting: self.data.is_none(),
            id_trust: self.id_trust.clone(),
            ..vy_serve::Config::local(&signed)
        };
        let server = vy_serve::start(config, self.log).map_err(|e| anyhow!("{e}"))?;
        Ok(Hosted {
            server,
            key_from,
            public: key.public(),
            pages,
            own,
        })
    }

    /// The site's packages signed into `out`, with what else it has.
    fn sign(&self, key: &SigningKey, out: &Path) -> Result<Vec<String>> {
        let mut pages = Vec::new();
        let origin = self.origin();
        let entries = std::fs::read_dir(&self.site)
            .with_context(|| format!("reading the site {}", self.site.display()))?;
        for entry in entries {
            let from = entry?.path();
            let Some(name) = from.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let to = out.join(name);
            if let Some(page) = name.strip_suffix(".vyp") {
                // Each is dropped as soon as the next is made of it: a
                // package can be as large as a small host's memory.
                let package = {
                    let bytes = std::fs::read(&from)
                        .with_context(|| format!("reading {}", from.display()))?;
                    Package::unpack(&bytes).map_err(|e| anyhow!("{name}: {e}"))?
                };
                let bytes = vy_publish::sign_again(package, &origin, key)
                    .map_err(|e| anyhow!("{name}: {e}"))?
                    .pack()
                    .map_err(|e| anyhow!("{name}: {e}"))?;
                std::fs::write(&to, bytes)?;
                pages.push(page.to_string());
            } else if from.is_dir() {
                std::fs::create_dir_all(&to)?;
                for file in std::fs::read_dir(&from)? {
                    let file = file?;
                    if file.file_type()?.is_file() {
                        std::fs::copy(file.path(), to.join(file.file_name()))?;
                    }
                }
            } else {
                std::fs::copy(&from, &to)?;
            }
        }
        if pages.is_empty() {
            bail!("{} has no .vyp: nothing to serve", self.site.display());
        }
        pages.sort();
        std::fs::write(out.join(PUBLIC_KEY), vy_manifest::key_file(&[key.public()]))?;
        Ok(pages)
    }
}

/// A directory of this start's own.
fn scratch() -> Result<PathBuf> {
    let mut id = [0u8; 8];
    getrandom::getrandom(&mut id).map_err(|e| anyhow!("no entropy: {e}"))?;
    let dir = std::env::temp_dir().join(format!("vy-host-{}", vy_manifest::hex(&id)));
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

/// What is said of the key at the start, to whoever reads the host's log.
pub fn said_of_key(from: &KeyFrom) -> String {
    match from {
        KeyFrom::Environment => format!("the publisher's key is {ENV_KEY}'s"),
        KeyFrom::Volume(path, true) => format!(
            "made a publisher's key in {}. Keep the volume: with a domain of your own, visitors know your pages by this key",
            path.display()
        ),
        KeyFrom::Volume(path, false) => {
            format!("the publisher's key is the one in {}", path.display())
        }
        KeyFrom::ThisStart => format!(
            "the publisher's key is this start's own and gone at the next. That is enough on an address whose publisher cannot be confirmed (….up.railway.app). BEFORE you publish a TXT record for a domain of your own: mount a volume, or set {ENV_KEY}"
        ),
    }
}
