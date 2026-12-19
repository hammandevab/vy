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
/// their types. Nothing else under `webb/` is served. `vy-webb-gl.mjs` is
/// the core's GL on WebGL 2, for the pages that draw with the 3D layer
/// (W3, docs/webb/W3.md).
pub const WEBB_FILES: [(&str, &str); 6] = [
    ("viewer.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb-worker.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb-gl.mjs", "text/javascript; charset=utf-8"),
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

/// One of [`WEBB_FILES`], and its gzip beside it (`<name>.gz`) when the
/// site was published with one.
type File = (Arc<Vec<u8>>, Option<Arc<Vec<u8>>>);

/// The viewer's files, read once when the server starts.
pub struct Viewer {
    version: String,
    files: Vec<File>,
}

impl Viewer {
    /// The files under `<dir>/webb/`: `None` when the directory is not
    /// there (a site without the web view), an error when it is there
    /// and one of [`WEBB_FILES`] is missing, or has a `.gz` beside it that
    /// is not that file (by gzip's own CRC-32 and length): a site
    /// published with half a viewer, or an old one, does not start.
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
            let gz_path = dir.join(format!("{name}.gz"));
            let gz = match std::fs::read(&gz_path) {
                Ok(gz) if is_gzip_of(&gz, &bytes) => Some(Arc::new(gz)),
                Ok(_) => {
                    return Err(format!(
                        "{} is not a gzip of {name} (published from another build?)",
                        gz_path.display()
                    ))
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                Err(e) => return Err(format!("{}: {e}", gz_path.display())),
            };
            all.extend_from_slice(name.as_bytes());
            all.push(0);
            all.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            all.extend_from_slice(&bytes);
            files.push((Arc::new(bytes), gz));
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
    /// browser, and gzipped (`Content-Encoding: gzip`) when it was
    /// published with a gzip and the browser takes one (`gzip`); `None`
    /// for any other version or name.
    pub fn asset(&self, rest: &str, gzip: bool) -> Option<Reply> {
        let (version, name) = rest.strip_prefix("assets/")?.split_once('/')?;
        if version != self.version {
            return None;
        }
        let i = WEBB_FILES.iter().position(|(n, _)| *n == name)?;
        let (plain, gz) = &self.files[i];
        let reply = match gz.as_ref().filter(|_| gzip) {
            Some(gz) => Reply::new(200, gz.as_ref().clone(), WEBB_FILES[i].1)
                .header("Content-Encoding", "gzip"),
            None => Reply::new(200, plain.as_ref().clone(), WEBB_FILES[i].1),
        };
        Some(
            reply
                .header("Vary", "Accept-Encoding")
                .header("Cache-Control", crate::CACHE_CONTROL_BLOB)
                .header("Content-Security-Policy", CSP_WEBB)
                .header("X-Content-Type-Options", "nosniff")
                .header("Cross-Origin-Resource-Policy", crate::CORP),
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

/// True when `gz` is one gzip member whose content is `plain`: its magic
/// and method (RFC 1952), and its trailer's CRC-32 and length.
fn is_gzip_of(gz: &[u8], plain: &[u8]) -> bool {
    let n = gz.len();
    if n < 18 || gz[..3] != [0x1f, 0x8b, 8] {
        return false;
    }
    let le = |at: usize| u32::from_le_bytes([gz[at], gz[at + 1], gz[at + 2], gz[at + 3]]);
    le(n - 4) == plain.len() as u32 && le(n - 8) == crc32(plain)
}

/// CRC-32 (ISO 3309, as gzip has it), bit by bit: the server runs it once
/// per file when it starts.
pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in bytes {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

/// Whether an `Accept-Encoding` header takes gzip: `gzip` (or `x-gzip`)
/// with a weight over 0, or else `*` with one (RFC 9110, 12.5.3).
pub fn accepts_gzip(header: Option<&str>) -> bool {
    let Some(header) = header else {
        return false;
    };
    let mut named = None;
    let mut any = None;
    for part in header.split(',') {
        let mut fields = part.split(';');
        let coding = fields.next().unwrap_or("").trim();
        let q = fields
            .find_map(|f| f.trim().strip_prefix("q=").map(str::trim))
            .map_or(1.0, |q| q.parse::<f32>().unwrap_or(0.0));
        if coding.eq_ignore_ascii_case("gzip") || coding.eq_ignore_ascii_case("x-gzip") {
            named = Some(q);
        } else if coding == "*" {
            any = Some(q);
        }
    }
    named.or(any).is_some_and(|q| q > 0.0)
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
/// them; a module the server cannot read is not run either. A page that
/// draws with the 3D layer runs since W3: the viewer draws it with WebGL 2,
/// or says that the browser has none (docs/webb/W3.md).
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
        Ok(_) => Fit::Runs,
        Err(_) => Fit::NeedsVyberWeb("webbvisningen kan inte läsa sidans program"),
    }
}
