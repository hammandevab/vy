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
/// (W3, docs/webb/W3.md). The licence is that of the measured ear in the
/// core (`crates/vy-audio`): whoever is given the core is given it too.
pub const WEBB_FILES: [(&str, &str); 10] = [
    ("viewer.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb-worker.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb-gl.mjs", "text/javascript; charset=utf-8"),
    ("vy-webb.wasm", "application/wasm"),
    ("webb.css", "text/css; charset=utf-8"),
    ("konto.mjs", "text/javascript; charset=utf-8"),
    ("konto.css", "text/css; charset=utf-8"),
    ("bygg.mjs", "text/javascript; charset=utf-8"),
    ("LICENSE-SADIE-II.txt", "text/plain; charset=utf-8"),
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

    /// The viewer's page for package `name`, which [`fit`] lets it run;
    /// `id_host` is the host of the site's ID service when it pairs
    /// browsers (SPEC-7.2.7), for the viewer to know it may, and `home` the
    /// service whose accounts the site takes, for the viewer to go there
    /// with whoever logs in (SPEC-7.2.12).
    pub fn page(
        &self,
        manifest: &Manifest,
        name: &str,
        vy_address: &str,
        id_host: Option<String>,
        home: Option<String>,
    ) -> Reply {
        self.shows(&html::View {
            manifest,
            href: name,
            address: Some(vy_address),
            assets: &self.assets(),
            id_host: id_host.as_deref(),
            home: home.as_deref(),
            by: None,
        })
    }

    /// The viewer's page for a page of the account `by`, whose text is at
    /// `href` on the site: nothing is said of the ID service, for such a
    /// page never learns who the user is there.
    pub fn users_page(
        &self,
        manifest: &Manifest,
        href: &str,
        vy_address: Option<&str>,
        by: &str,
    ) -> Reply {
        self.shows(&html::View {
            manifest,
            href,
            address: vy_address,
            assets: &self.assets(),
            id_host: None,
            home: None,
            by: Some(by),
        })
    }

    fn shows(&self, view: &html::View<'_>) -> Reply {
        let body = html::viewer(view);
        with_viewer_headers(Reply::new(
            200,
            body.into_bytes(),
            "text/html; charset=utf-8",
        ))
    }
}

/// The pages of the viewer's that are about a person's account, by their
/// address: where they log in and see what is open in their name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    /// `/logga-in`: log in, or go back to the site that asked.
    LogIn,
    /// `/konto`: what the account has.
    Mine,
    /// `/bygg`: the link and the key for an assistant that builds pages
    /// (`connect.rs`), on a site that shows the pages people publish.
    Bygg,
    /// `/alla`: every page there has been, for the site's owner
    /// (`registret.rs`).
    Alla,
}

/// The account's page at `path`, when it is one.
pub fn account_page(path: &str) -> Option<Account> {
    match path {
        "/logga-in" => Some(Account::LogIn),
        "/konto" => Some(Account::Mine),
        crate::BYGG_PAGE => Some(Account::Bygg),
        crate::ALLA_PAGE => Some(Account::Alla),
        _ => None,
    }
}

impl Viewer {
    /// A page of the account's ([`Account`]) on the site whose service signs
    /// as `host`: the same headers as the viewer's own pages, which let
    /// nothing in from elsewhere and no other site show it in a frame.
    pub fn account(&self, page: Account, host: &str) -> Reply {
        let body = html::account(page, &self.assets(), host);
        let mut reply = with_viewer_headers(Reply::new(
            200,
            body.into_bytes(),
            "text/html; charset=utf-8",
        ));
        if page == Account::Bygg {
            // The link and the key are copied from it with a button.
            for (name, value) in &mut reply.headers {
                if name == "Permissions-Policy" {
                    *value = value.replace("clipboard-write=()", "clipboard-write=(self)");
                }
            }
        }
        reply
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
    /// It runs, in the web view's mode (SPEC-7.2.3): `net` to the site's
    /// own rooms and `ime` are granted (SPEC-7.2.6, W4 stage B), `storage`
    /// where the browser can keep it (SPEC-7.2.8), and the page does
    /// without whatever else it asks for (`clipboard`, `hires_time`,
    /// `persist_frame`, `identity`).
    Runs,
    /// It needs VyberWeb, for the reason given (Swedish, for the page).
    NeedsVyberWeb(&'static str),
}

/// What the web view does with a page, from what the server can read of
/// it: its manifest and the names its module imports. A page that sends
/// letters does nothing useful without them (Brev stays out of the
/// browser); a module the server cannot read is not run either. A page
/// that draws with the 3D layer runs since W3: the viewer draws it with
/// WebGL 2, or says that the browser has none (docs/webb/W3.md). Since W4's
/// stage B (docs/webb/W4.md) a page that asks for an identity runs without
/// it, as a guest (`id_sign` is `E_DENIED`), and whether one that asks for
/// the network runs depends on where the site is reached ([`fit_here`]).
pub fn fit(manifest: &Manifest, imports: Result<Vec<String>, String>) -> Fit {
    if manifest.capabilities.messaging.is_some() {
        return Fit::NeedsVyberWeb("den skickar brev, och nycklarna finns bara i VyberWeb");
    }
    match imports {
        Ok(_) => Fit::Runs,
        Err(_) => Fit::NeedsVyberWeb("webbvisningen kan inte läsa sidans program"),
    }
}

/// What the web view does with a page that [`fit`] judged `fit`, on a site
/// reached as `host` (`www.vyber.se`, `localhost:8080`): a page whose `net`
/// names an origin that is not the site's own ([`own_origin`]) needs
/// VyberWeb, for the web view grants `net` only to its own origin
/// (SPEC-7.2.6); every other page is as `fit` says.
pub fn fit_here(manifest: &Manifest, fit: Fit, host: &str) -> Fit {
    if fit != Fit::Runs {
        return fit;
    }
    let others = manifest
        .capabilities
        .net
        .as_ref()
        .is_some_and(|net| !net.origins.iter().all(|o| own_origin(o, host)));
    if others {
        return Fit::NeedsVyberWeb(
            "den hämtar från en annan sajt på nätet än den här, och det får ingen sida i webbläsaren",
        );
    }
    fit
}

/// Whether `origin` (as a manifest names it under `net`) is the site's own
/// when it is reached as `host`: `https://` and that host and port; or,
/// for a site on loopback, `http://` or `https://` to any of loopback's
/// names (`localhost`, `127.0.0.1`, `[::1]`) with the same port, as a page
/// there is reached at any of them. A port is `:` and digits and nothing
/// else follows the name (`https://[::1]evil.com` is no loopback;
/// granskning 0145, fynd 2). The viewer holds the page to the one it was
/// loaded from (`location.origin`), so a site reached under another name
/// runs it without `net` (SPEC-7.2.3).
pub fn own_origin(origin: &str, host: &str) -> bool {
    let origin = origin.to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    let (scheme, authority) = match origin.split_once("://") {
        Some(("https", a)) => ("https", a),
        Some(("http", a)) => ("http", a),
        _ => return false,
    };
    if crate::is_loopback_host(&host) {
        let default = if scheme == "https" { 443 } else { 80 };
        return match (name_and_port(authority), name_and_port(&host)) {
            (Some((name, port)), Some((_, own))) => {
                crate::is_loopback_host(name) && port.unwrap_or(default) == own.unwrap_or(443)
            }
            _ => false,
        };
    }
    scheme == "https" && name_and_port(authority).is_some() && authority == host
}

/// `authority` as a host name and its port, when it is nothing else: a
/// name of letters, digits, `-` and `.`, or an address in `[` `]`, and
/// after it nothing, or `:` and a port of one to five digits.
fn name_and_port(authority: &str) -> Option<(&str, Option<u16>)> {
    let name_end = if authority.starts_with('[') {
        authority.find(']')? + 1
    } else {
        authority.find(':').unwrap_or(authority.len())
    };
    let (name, rest) = authority.split_at(name_end);
    let name_ok = if let Some(inner) = name.strip_prefix('[') {
        inner.len() > 1
            && inner[..inner.len() - 1]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() || b == b':' || b == b'.')
    } else {
        !name.is_empty()
            && name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
    };
    let port = match rest.strip_prefix(':') {
        None if rest.is_empty() => None,
        Some(digits)
            if (1..=5).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            Some(digits.parse().ok()?)
        }
        _ => return None,
    };
    name_ok.then_some((name, port))
}
