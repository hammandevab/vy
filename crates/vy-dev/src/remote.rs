//! `vy-dev build --remote` and `vy-dev publish --remote`: a page built by
//! the site's build service (`docs/bygg/README.md`, steg 2), so that
//! nothing but `vy-dev` is needed on the computer: no Rust, no cargo.
//!
//! The project's own files go to the site with the publishing key
//! (`Authorization: Bearer vypk_…`, as `vy-dev publish` sends it): every
//! `.rs` under `src/`, `manifest.json`, the resources it names and the
//! files under `res/`. Not `Cargo.toml`: the service writes its own, with
//! `vy-sdk` and nothing else. What comes back is cargo's output, the
//! checks, the module and a picture of the page.
//!
//! `publish --remote` publishes the build. The site signs it with the key
//! it keeps for the account; an account whose key is its own (its first
//! page was published with `publish.key`) gets the module, and it is
//! signed here with `publish.key` and uploaded as `vy-dev publish` does.

use crate::project::Project;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use vy_bygg::files::{is_source, Files, DATA_DIR, MANIFEST};
use vy_bygg::wire::{Preview, Request};
use vy_manifest::SigningKey;
use vy_serve::{token_text, BYGG_PREFIX, SIDOR_TOKEN};

/// How long a build may take, the queue included, before `vy-dev` stops
/// waiting.
pub const WAIT: Duration = Duration::from_secs(600);

/// A page's files as the build service takes them, from `project`, and
/// what was left out and why (a file under `src/` that is not Rust).
/// Nothing is read through a symbolic link: a link may lead out of the
/// project, to whatever the user has (granskning 0149, fynd 3), and is
/// refused with its name.
pub fn files(project: &Project) -> Result<(Files, Vec<String>)> {
    let mut taken = Vec::new();
    let mut left = Vec::new();
    taken.push((MANIFEST.to_string(), read(&project.dir, MANIFEST)?));
    let mut found = Vec::new();
    walk(&project.dir, "src", &mut found)?;
    for rel in found {
        if is_source(&rel) {
            taken.push((rel.clone(), read(&project.dir, &rel)?));
        } else {
            left.push(format!(
                "{rel} is not sent: under src/ the build service takes Rust (.rs) alone; data goes under {DATA_DIR}"
            ));
        }
    }
    let mut data = Vec::new();
    walk(&project.dir, DATA_DIR.trim_end_matches('/'), &mut data)?;
    let draft = project.draft()?;
    for r in &draft.resources {
        // Its form first: a path that leads out of the project is never
        // read.
        if let Some(why) = vy_bygg::files::path_refused(&r.path) {
            bail!("{MANIFEST} names a resource: {why}");
        }
        if !data.contains(&r.path) {
            data.push(r.path.clone());
        }
    }
    for rel in data {
        taken.push((rel.clone(), read(&project.dir, &rel)?));
    }
    let files = Files::new(taken).map_err(|why| anyhow!("{why}"))?;
    Ok((files, left))
}

fn link_refused(rel: &str) -> anyhow::Error {
    anyhow!(
        "{rel} is a symbolic link: --remote sends the project's own files and never follows a link, which may lead out of the project; put the file itself there"
    )
}

/// The bytes of `rel` (a path with `/`) in `dir`: a plain file, with no
/// symbolic link on the way to it.
fn read(dir: &Path, rel: &str) -> Result<Vec<u8>> {
    let mut path = dir.to_path_buf();
    let mut so_far = String::new();
    for part in rel.split('/') {
        path.push(part);
        if !so_far.is_empty() {
            so_far.push('/');
        }
        so_far.push_str(part);
        let meta = std::fs::symlink_metadata(&path)
            .with_context(|| format!("reading {}", dir.join(rel).display()))?;
        if meta.file_type().is_symlink() {
            return Err(link_refused(&so_far));
        }
    }
    if !std::fs::symlink_metadata(&path)?.is_file() {
        bail!("{rel} is not a file");
    }
    std::fs::read(&path).with_context(|| format!("reading {}", path.display()))
}

/// Every file under `rel` in `root`, as a path from `root` with `/`,
/// without hidden entries (editors' swap files); a symbolic link is
/// refused, not followed.
fn walk(root: &Path, rel: &str, out: &mut Vec<String>) -> Result<()> {
    let dir = root.join(rel);
    match std::fs::symlink_metadata(&dir) {
        Err(_) => return Ok(()),
        Ok(m) if m.file_type().is_symlink() => return Err(link_refused(rel)),
        Ok(m) if !m.is_dir() => bail!("{rel} is not a directory"),
        Ok(_) => {}
    }
    let mut entries: Vec<_> = std::fs::read_dir(&dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name();
        let Some(name) = name.to_str() else {
            bail!("{}: not a name the build service takes", e.path().display());
        };
        if name.starts_with('.') {
            continue;
        }
        let child = format!("{rel}/{name}");
        let meta = std::fs::symlink_metadata(e.path())
            .with_context(|| format!("reading {}", e.path().display()))?;
        if meta.file_type().is_symlink() {
            return Err(link_refused(&child));
        }
        if meta.is_dir() {
            walk(root, &child, out)?;
        } else {
            out.push(child);
        }
    }
    Ok(())
}

/// What the project's `Cargo.toml` depends on beside `vy-sdk`, which the
/// build service does not have.
pub fn other_dependencies(project: &Project) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(project.dir.join("Cargo.toml")) else {
        return Vec::new();
    };
    let mut in_deps = false;
    let mut out = Vec::new();
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
            continue;
        }
        if let Some((name, _)) = line.split_once('=').filter(|_| in_deps) {
            let name = name.trim();
            if name != "vy-sdk" {
                out.push(name.to_string());
            }
        }
    }
    out
}

fn agent() -> ureq::Agent {
    let config = ureq::config::Config::builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(crate::publish::TIMEOUT))
        .user_agent("vy-dev")
        .build();
    ureq::Agent::new_with_config(config)
}

/// What the site answered: its status and body.
fn send(
    method: &str,
    url: &str,
    token: &[u8; SIDOR_TOKEN],
    body: Option<&[u8]>,
) -> Result<(u16, Vec<u8>)> {
    let auth = format!("Bearer {}", token_text(token));
    let agent = agent();
    let response = match body {
        Some(body) => agent
            .post(url)
            .header("Authorization", &auth)
            .header("Content-Type", "application/json")
            .send(body),
        None => match method {
            "GET" => agent.get(url).header("Authorization", &auth).call(),
            _ => bail!("{method}: not a method here"),
        },
    };
    let mut response = response.map_err(|e| anyhow!("{url}: {e}"))?;
    let status = response.status().as_u16();
    let bytes = response
        .body_mut()
        .with_config()
        .limit(32 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| anyhow!("{url}: {e}"))?;
    Ok((status, bytes))
}

fn said(status: u16, body: &[u8]) -> String {
    format!("{status}: {}", String::from_utf8_lossy(body).trim())
}

/// Queue `request` on the site at `site` for the account of `token`: the
/// job's id.
pub fn submit(site: &str, token: &[u8; SIDOR_TOKEN], request: &Request) -> Result<String> {
    let url = format!("{site}{BYGG_PREFIX}build");
    let (status, body) = send("POST", &url, token, Some(&request.to_json()))?;
    match status {
        202 => serde_json::from_slice::<Value>(&body)
            .ok()
            .and_then(|v| v["job"].as_str().map(str::to_string))
            .ok_or_else(|| anyhow!("{site} said 202 but named no job")),
        404 => bail!("{site} does not build pages (not switched on there)"),
        _ => bail!("{site} said {}", said(status, &body)),
    }
}

/// Wait for job `job` to be done, telling `progress` where it is: its
/// state when it is `built` or `failed`.
pub fn wait(
    site: &str,
    token: &[u8; SIDOR_TOKEN],
    job: &str,
    progress: &mut dyn FnMut(&str),
) -> Result<Value> {
    let url = format!("{site}{BYGG_PREFIX}job/{job}");
    let started = Instant::now();
    let mut last = String::new();
    loop {
        let (status, body) = send("GET", &url, token, None)?;
        if status != 200 {
            bail!("{site} said {}", said(status, &body));
        }
        let v: Value = serde_json::from_slice(&body).map_err(|e| anyhow!("{url}: {e}"))?;
        let state = v["state"].as_str().unwrap_or_default().to_string();
        let now = match (state.as_str(), v["queue"].as_u64()) {
            ("queued", Some(n)) if n > 0 => format!("queued, {n} before it"),
            (s, _) => s.to_string(),
        };
        if now != last {
            progress(&now);
            last = now;
        }
        if state == "built" || state == "failed" {
            return Ok(v);
        }
        if started.elapsed() > WAIT {
            bail!("the build was not done in {} s", WAIT.as_secs());
        }
        // Once a second, then every third once a build has taken half a
        // minute: each question is a request to the site.
        std::thread::sleep(if started.elapsed() < Duration::from_secs(30) {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(3)
        });
    }
}

/// `module.wasm` or `preview.png` of job `job`.
pub fn fetch(site: &str, token: &[u8; SIDOR_TOKEN], job: &str, which: &str) -> Result<Vec<u8>> {
    let url = format!("{site}{BYGG_PREFIX}job/{job}/{which}");
    let (status, body) = send("GET", &url, token, None)?;
    match status {
        200 => Ok(body),
        _ => bail!("{site} said {}", said(status, &body)),
    }
}

/// What a build on the site came to.
#[derive(Debug)]
pub struct Remote {
    /// The job.
    pub job: String,
    /// It was built and holds: it may be published.
    pub ok: bool,
    /// Its state as the site said it: the log, the checks, the SDK.
    pub state: Value,
    /// The module, when one was built.
    pub module: Option<Vec<u8>>,
    /// The picture, when the module was drawn.
    pub preview: Option<Vec<u8>>,
}

/// Build `project` on the site at `site`: its files, queued, waited for,
/// and the module and the picture fetched. `progress` gets what is said
/// on the way.
pub fn build(
    site: &str,
    token: &[u8; SIDOR_TOKEN],
    project: &Project,
    preview: Preview,
    progress: &mut dyn FnMut(&str),
) -> Result<Remote> {
    let (files, left) = files(project)?;
    for l in left {
        progress(&format!("warning: {l}"));
    }
    let others = other_dependencies(project);
    if !others.is_empty() {
        progress(&format!(
            "warning: Cargo.toml depends on {}; the build service builds with vy-sdk alone",
            others.join(", ")
        ));
    }
    progress(&format!(
        "sending {} file(s), {} bytes, to {site}",
        files.all().len(),
        files.size()
    ));
    let job = submit(site, token, &Request { files, preview })?;
    let state = wait(site, token, &job, progress)?;
    let ok = state["state"] == "built";
    let module = if state["size"].as_u64().unwrap_or(0) > 0 {
        Some(fetch(site, token, &job, "module.wasm")?)
    } else {
        None
    };
    let preview = if state["preview"] == true {
        Some(fetch(site, token, &job, "preview.png")?)
    } else {
        None
    };
    Ok(Remote {
        job,
        ok,
        state,
        module,
        preview,
    })
}

/// How a build on the site was published.
#[derive(Debug, PartialEq, Eq)]
pub enum Published {
    /// Signed by the site with the key it keeps for the account: the
    /// page's address.
    BySite(String),
    /// Signed here with the account's own key and uploaded: the page's
    /// address.
    Here(String),
}

/// Publish `remote`, a build of `project` on the site at `site`, as the
/// project's page: signed by the site, or, when the account's key is its
/// own, here with `key` and uploaded as `vy-dev publish` does.
pub fn publish(
    site: &str,
    token: &[u8; SIDOR_TOKEN],
    project: &Project,
    remote: &Remote,
    key: &dyn Fn() -> Result<SigningKey>,
) -> Result<Published> {
    if !remote.ok {
        bail!("the build did not hold: nothing is published");
    }
    let url = format!("{site}{BYGG_PREFIX}job/{}/publish", remote.job);
    let body = serde_json::to_vec(&serde_json::json!({"page": project.name}))?;
    let (status, answer) = send("POST", &url, token, Some(&body))?;
    match status {
        200 => Ok(Published::BySite(
            String::from_utf8_lossy(&answer).trim().to_string(),
        )),
        // The account signs its own pages.
        409 if String::from_utf8_lossy(&answer).contains(vy_serve::SIDOR_OWN_KEY) => {
            let module = remote
                .module
                .clone()
                .ok_or_else(|| anyhow!("the build made no module"))?;
            let draft = project.draft()?;
            let resources = vy_publish::load_resources(&project.manifest_path(), &draft, &[])
                .map_err(|e| anyhow!("{e}"))?;
            let key = key()?;
            let package =
                vy_publish::build(&draft, module, resources, &key).map_err(|e| anyhow!("{e}"))?;
            let bytes = package.pack().map_err(|e| anyhow!("packing: {e}"))?;
            crate::publish::upload(site, &project.name, token, &key, &bytes).map(Published::Here)
        }
        _ => bail!("{site} said {}", said(status, &answer)),
    }
}

/// The account's own signing key at `path`, for a build whose account
/// signs its pages itself: read, never made. A new key would sign a page
/// the site refuses, and stay behind on this computer as one that is no
/// key of the account's (granskning 0149, fynd 9).
pub fn own_key(path: &Path) -> Result<SigningKey> {
    if !path.is_file() {
        bail!(
            "this account signs its pages with a key of its own, and there is none at {}: copy publish.key there from the computer that published the account's first page (or name it with --key), or start over on publicera to let the site sign",
            path.display()
        );
    }
    vy_publish::read_key(path).map_err(|e| anyhow!("{e}"))
}

/// Where `build --remote` keeps what came back: `<name>.wasm` and
/// `<name>.png` in the project's scratch directory.
pub fn outputs(project: &Project) -> (PathBuf, PathBuf) {
    let dir = project.scratch_dir();
    (
        dir.join(format!("{}.wasm", project.name)),
        dir.join(format!("{}.png", project.name)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The template's files, and data under `res/`, go; what is not Rust
    /// under `src/` is said and left; hidden files and `Cargo.toml` stay;
    /// a dependency beside `vy-sdk` is named.
    #[test]
    fn a_projects_own_files_go() {
        let dir = std::env::temp_dir().join(format!("vy-dev-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        crate::scaffold::Scaffold {
            dir: dir.clone(),
            name: "min-sida".into(),
            sdk: None,
        }
        .create()
        .unwrap();
        std::fs::create_dir_all(dir.join("res/ljud")).unwrap();
        std::fs::write(dir.join("res/ljud/a.qoa"), b"qoa").unwrap();
        std::fs::write(dir.join("src/.lib.rs.swp"), b"x").unwrap();
        std::fs::write(dir.join("src/notes.txt"), b"x").unwrap();
        std::fs::create_dir_all(dir.join("src/ui")).unwrap();
        std::fs::write(dir.join("src/ui/knapp.rs"), b"pub fn k() {}").unwrap();
        let project = Project::open(&dir).unwrap();
        let (taken, left) = files(&project).unwrap();
        let paths: Vec<&str> = taken.all().iter().map(|(p, _)| *p).collect();
        assert_eq!(
            paths,
            [
                "manifest.json",
                "src/lib.rs",
                "src/ui/knapp.rs",
                "res/ljud/a.qoa"
            ]
        );
        assert_eq!(left.len(), 1);
        assert!(left[0].starts_with("src/notes.txt is not sent"), "{left:?}");
        assert!(other_dependencies(&project).is_empty());

        let cargo = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap();
        std::fs::write(
            dir.join("Cargo.toml"),
            cargo.replace("[dependencies]\n", "[dependencies]\nserde = \"1\"\n"),
        )
        .unwrap();
        assert_eq!(other_dependencies(&project), ["serde"]);

        // A resource the draft names that is not there is said before
        // anything is sent.
        let draft = std::fs::read_to_string(dir.join("manifest.json")).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            draft.replace(
                "\"published\"",
                "\"resources\": [{\"path\": \"bilder/a.png\"}], \"published\"",
            ),
        )
        .unwrap();
        let e = files(&project).unwrap_err().to_string();
        assert!(e.contains("bilder/a.png"), "{e}");
        // A resource the draft names above the project is never read.
        std::fs::write(
            dir.join("manifest.json"),
            draft.replace(
                "\"published\"",
                "\"resources\": [{\"path\": \"../hemlig.txt\"}], \"published\"",
            ),
        )
        .unwrap();
        let e = files(&project).unwrap_err().to_string();
        assert!(e.contains("names a resource"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Granskning 0149, fynd 9: for an account with a key of its own the
    /// key is read, never made.
    #[test]
    fn an_own_key_is_read_never_made() {
        let dir = std::env::temp_dir().join(format!("vy-dev-own-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("publish.key");
        let e = own_key(&path).unwrap_err().to_string();
        assert!(e.contains("a key of its own, and there is none at"), "{e}");
        assert!(!path.exists(), "no key is made");
        let key = SigningKey::from_seed(&[3; 32]);
        vy_publish::write_key(&path, &key).unwrap();
        assert_eq!(own_key(&path).unwrap().public(), key.public());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Granskning 0149, fynd 3: a symbolic link is never followed, to a
    /// file or to a directory, under `res/`, under `src/`, as a resource
    /// the draft names or on the way to one; each is refused with its name
    /// before anything is sent.
    #[cfg(unix)]
    #[test]
    fn a_symbolic_link_is_refused_not_followed() {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("vy-dev-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let outside = base.join("utanfor");
        std::fs::create_dir_all(outside.join(".ssh")).unwrap();
        std::fs::write(outside.join("hemlig.txt"), b"hemligt").unwrap();
        std::fs::write(outside.join(".ssh/id_ed25519"), b"nyckel").unwrap();
        let dir = base.join("min-sida");
        crate::scaffold::Scaffold {
            dir: dir.clone(),
            name: "min-sida".into(),
            sdk: None,
        }
        .create()
        .unwrap();
        let project = Project::open(&dir).unwrap();
        let draft = std::fs::read_to_string(dir.join("manifest.json")).unwrap();
        let refused = |said: &str| {
            let e = files(&project).unwrap_err().to_string();
            assert!(e.contains(&format!("{said} is a symbolic link")), "{e}");
            assert!(!e.contains("hemligt") && !e.contains("nyckel"));
        };
        std::fs::create_dir_all(dir.join("res")).unwrap();

        symlink(outside.join("hemlig.txt"), dir.join("res/data.txt")).unwrap();
        refused("res/data.txt");
        std::fs::remove_file(dir.join("res/data.txt")).unwrap();

        symlink(outside.join(".ssh"), dir.join("res/hem")).unwrap();
        refused("res/hem");
        std::fs::remove_file(dir.join("res/hem")).unwrap();

        symlink(outside.join("hemlig.txt"), dir.join("src/annan.rs")).unwrap();
        refused("src/annan.rs");
        std::fs::remove_file(dir.join("src/annan.rs")).unwrap();

        // A resource the draft names, through a linked directory.
        symlink(&outside, dir.join("bilder")).unwrap();
        std::fs::write(
            dir.join("manifest.json"),
            draft.replace(
                "\"published\"",
                "\"resources\": [{\"path\": \"bilder/hemlig.txt\"}], \"published\"",
            ),
        )
        .unwrap();
        refused("bilder");
        std::fs::remove_file(dir.join("bilder")).unwrap();

        // The manifest itself.
        std::fs::remove_file(dir.join("manifest.json")).unwrap();
        std::fs::write(outside.join("manifest.json"), &draft).unwrap();
        symlink(outside.join("manifest.json"), dir.join("manifest.json")).unwrap();
        refused("manifest.json");
        std::fs::remove_file(dir.join("manifest.json")).unwrap();
        std::fs::write(dir.join("manifest.json"), &draft).unwrap();

        // Without links, the same project goes.
        assert!(files(&project).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }
}
