//! The web view (docs/webb/W2.md): the site's own pages shown in an
//! ordinary browser at `/webb/<page>`, run by the core of
//! `tools/webb-prov` in a Worker, in restricted mode. The server's part is
//! small: the HTML around the canvas, the five files of the viewer from
//! `<dir>/webb/` under a versioned path, the headers, and the decision
//! which pages the viewer runs at all ([`fit`]).

use crate::{html, Hash, Manifest, Reply};
use std::path::Path;
use std::sync::Arc;

/// Where the web view lives on the site: `/webb/<page>` and
/// `/webb/assets/<version>/<file>`. A package under `webb/` in the site
/// directory is not served by its name, as one under `_vy/` is not.
pub const WEBB_PREFIX: &str = "/webb/";
/// The subdirectory of the site directory holding the viewer's files.
pub const WEBB_DIR: &str = "webb";
/// The files of the viewer, as `tools/publish_site.sh` copies them, with
/// their types. Nothing else under `webb/` is served.
pub const WEBB_FILES: [(&str, &str); 5] = [
    ("viewer.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb-worker.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb.wasm", "application/wasm"),
    ("webb.css", "text/css; charset=utf-8"),
];
/// `Content-Security-Policy` of the viewer's page and of its files (a
/// Worker runs under the policy its script came with): scripts from this
/// site only, WebAssembly compiled from bytes, connections to this site
/// only, the stylesheet from this site only, nothing inline, and the one
/// Trusted Types policy that starts the Worker (`vy-webb.mjs`).
pub const CSP_WEBB: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; \
                            worker-src 'self'; connect-src 'self'; style-src 'self'; \
                            img-src 'self'; base-uri 'none'; form-action 'none'; \
                            frame-ancestors 'none'; require-trusted-types-for 'script'; \
                            trusted-types vy-webb";
/// `Permissions-Policy` of the viewer's page: none of the browser's
/// devices or the clipboard, for the page or anything it could start.
pub const PERMISSIONS_POLICY: &str = "camera=(), microphone=(), geolocation=(), usb=(), \
                                      serial=(), hid=(), bluetooth=(), payment=(), \
                                      clipboard-read=(), clipboard-write=()";
/// `Cache-Control` of the viewer's page: asked again each time, so a new
/// version of the files is used at once.
pub const CACHE_CONTROL_VIEWER: &str = "no-cache";

/// The viewer's files, read once when the server starts.
pub struct Viewer {
    version: String,
    files: Vec<Arc<Vec<u8>>>,
}

impl Viewer {
    /// The files under `<dir>/webb/`: `None` when the directory is not
    /// there (a site without the web view), an error when it is there
    /// and one of [`WEBB_FILES`] is missing: a site published with half a
    /// viewer does not start.
    pub fn open(dir: &Path) -> Result<Option<Viewer>, String> {
        let dir = dir.join(WEBB_DIR);
        if !dir.is_dir() {
            return Ok(None);
        }
        let mut files = Vec::new();
        let mut all = Vec::new();
        for (name, _) in WEBB_FILES {
            let bytes = std::fs::read(dir.join(name))
                .map_err(|e| format!("{}: {e}", dir.join(name).display()))?;
            all.extend_from_slice(name.as_bytes());
            all.push(0);
            all.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            all.extend_from_slice(&bytes);
            files.push(Arc::new(bytes));
        }
        let version = Hash::of(&all).hex()[..16].to_string();
        Ok(Some(Viewer { version, files }))
    }

    /// The version in the files' path: the first 16 hex digits of
    /// SHA-256 over every file, so a changed file has a new address.
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The URL path the files of this version are under, ending in `/`.
    pub fn assets(&self) -> String {
        format!("{WEBB_PREFIX}assets/{}/", self.version)
    }

    /// `/webb/assets/<version>/<file>`: the file, kept for ever by the
    /// browser; `None` for any other version or name.
    pub fn asset(&self, rest: &str) -> Option<Reply> {
        let (version, name) = rest.strip_prefix("assets/")?.split_once('/')?;
        if version != self.version {
            return None;
        }
        let i = WEBB_FILES.iter().position(|(n, _)| *n == name)?;
        Some(
            Reply::new(200, self.files[i].as_ref().clone(), WEBB_FILES[i].1)
                .header("Cache-Control", crate::CACHE_CONTROL_BLOB)
                .header("Content-Security-Policy", CSP_WEBB)
                .header("X-Content-Type-Options", "nosniff")
                .header("Cross-Origin-Resource-Policy", "same-origin"),
        )
    }

    /// The viewer's page for package `name`, which [`fit`] lets it run.
    pub fn page(&self, manifest: &Manifest, name: &str, vy_address: &str) -> Reply {
        let body = html::viewer(manifest, name, vy_address, &self.assets());
        with_viewer_headers(Reply::new(
            200,
            body.into_bytes(),
            "text/html; charset=utf-8",
        ))
    }
}

/// The headers of the viewer's page.
fn with_viewer_headers(reply: Reply) -> Reply {
    reply
        .header("Cache-Control", CACHE_CONTROL_VIEWER)
        .header("Content-Security-Policy", CSP_WEBB)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cross-Origin-Opener-Policy", "same-origin")
        .header("Referrer-Policy", "no-referrer")
        .header("Permissions-Policy", PERMISSIONS_POLICY)
}

/// Whether the web view runs a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    /// It runs, in restricted mode: whatever the manifest asks for is not
    /// granted, and the page does without it (`storage`, `ime`,
    /// `clipboard`, `hires_time`, `persist_frame`).
    Runs,
    /// It needs VyberWeb, for the reason given (Swedish, for the page).
    NeedsVyberWeb(&'static str),
}

/// What the web view does with a page, from what the server can read of
/// it: its manifest and the names its module imports. A page that asks
/// for the network, an identity or letters does nothing useful without
/// them, and one that draws with the 3D layer is drawn in software here,
/// far slower than its frame (W3 brings WebGL); a module the server
/// cannot read is not run either.
pub fn fit(manifest: &Manifest, imports: Result<Vec<String>, String>) -> Fit {
    let caps = &manifest.capabilities;
    if caps.net.is_some() {
        return Fit::NeedsVyberWeb("den hämtar från nätet, och det får ingen sida i webbläsaren");
    }
    if caps.identity.is_some() {
        return Fit::NeedsVyberWeb("den frågar vem du är, och det kan bara VyberWeb svara på");
    }
    if caps.messaging.is_some() {
        return Fit::NeedsVyberWeb("den skickar brev, och nycklarna finns bara i VyberWeb");
    }
    match imports {
        Ok(names) if names.iter().any(|n| n == "dl_scene") => {
            Fit::NeedsVyberWeb("den ritar med 3D-lagret, som webbvisningen inte har än")
        }
        Ok(_) => Fit::Runs,
        Err(_) => Fit::NeedsVyberWeb("webbvisningen kan inte läsa sidans program"),
    }
}
