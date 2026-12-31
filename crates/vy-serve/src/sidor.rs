//! The site's users' pages, each user on a host of their own under a zone
//! (`docs/bygg/README.md`, steg 1): `vy://<name>.<zone>/<page>`.
//!
//! A site that is an ID service and is given a zone (`--sidor-zone`) and a
//! directory (`--sidor-dir`) lets each account publish there. A user's
//! page never shares an origin with the site's own pages (SPEC-9.5.1): a
//! host under the zone is answered here and nowhere else, and serves only
//! the user's packages, their blobs, the user's signing key and the
//! zone's delegation of it (SPEC-7.4.9). Nothing of the site's (rooms,
//! the ID service, `/_vy/keep/`, Brev's relay, the web view, this
//! module's own interface) is reachable on such a host, and it takes no
//! `POST`.
//!
//! On the site's own host, under [`SIDOR_PREFIX`]:
//!
//! - `open`, with the version 1, a nonce of the site's ID service and an
//!   assertion over it (SPEC-G.2.4), opens a session for the page
//!   `publicera`: a ticket of [`TICKET`] random bytes and the account's
//!   state. `state`, `create`, `revoke`, `restart` and `remove` take the
//!   version and the ticket: the state again; a new publishing key, shown
//!   this once; a key taken back by its id; the signing key forgotten and
//!   every page removed; one page removed. `disconnect` removes an
//!   assistant by its id (`sidor/assistants.rs`, steg 3).
//! - `upload/<page>`, with the version, a publishing key ([`TOKEN`] bytes),
//!   the signing key (32 bytes) and a package, publishes the page.
//!   `unpublish/<page>`, with the version and a publishing key, removes
//!   it. These two are what `vy-dev publish` and `vy-dev unpublish` send.
//!
//! A publishing key is 32 random bytes, kept only as its SHA-256: who
//! holds it may change what the account's host serves, but only with
//! pages signed by the signing key the account registered with its first
//! upload. Changing that key takes `restart`, and so the account's Vy-ID.
//!
//! An account has one signing key, its own or the site's. A page built on
//! the site (`bygg.rs`) is published signed by a key the site keeps for
//! the account ([`MANAGED_KEY_FILE`], made with the first such page when
//! the account has no key yet); an account whose first page was its own
//! keeps its own key, and a page built on the site is signed with it on
//! the user's computer (`vy-dev publish --remote`). The first page
//! decides, as it does for an own key, and `restart` forgets either.
//!
//! Nothing of a body, a key or a ticket is ever logged.

use crate::registret::{How, Registret};
use crate::{
    accepts, etag_of, html, not_modified, Counted, Reply, CACHE_CONTROL_BLOB, CACHE_CONTROL_PAGE,
    CORP, CSP_HTML,
};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Read;
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub(crate) mod assistants;
pub(crate) use assistants::Unknown as AssistantUnknown;
pub use assistants::MAX_ASSISTANTS;

use vy_manifest::{
    delegation_line, dns_txt_delegation_zone_line, key_file, Hash, Manifest, Package, PackageError,
    PublicKey, SigningKey, MEDIA_MANIFEST, MEDIA_PACKAGE, WELL_KNOWN_DELEGATION_PATH,
};

/// Where the interface on the site's own host begins.
pub const SIDOR_PREFIX: &str = "/_vy/sidor/";
/// Where an upload begins: its body is read apart from the others
/// (`serve_one`).
pub const UPLOAD_PREFIX: &str = "/_vy/sidor/upload/";
/// What the text form of a publishing key starts with, so that one found
/// where it should not be is known for what it is.
pub const TOKEN_TEXT_PREFIX: &str = "vypk_";
/// The length of a publishing key.
pub const TOKEN: usize = 32;
/// The length of a session's ticket.
pub const TICKET: usize = 32;
/// The version of the bodies.
pub const VERSION: u8 = 1;
/// The largest package.
pub const MAX_PACKAGE: usize = 8 * 1024 * 1024;
/// The most a package may be unpacked. Eight megabytes of zeros packed are
/// a hundred gigabytes, and the server unpacks what anyone with an account
/// sends it, and again for whoever asks for the page.
pub const MAX_UNPACKED: u64 = 32 * 1024 * 1024;
/// What an upload's body starts with: the version, the publishing key and
/// the signing key.
pub const UPLOAD_HEAD: usize = 1 + TOKEN + 32;
/// The largest upload's body.
pub const MAX_UPLOAD_BODY: usize = UPLOAD_HEAD + MAX_PACKAGE;
/// The most pages an account has.
pub const MAX_PAGES: usize = 20;
/// The most bytes of packages an account has.
pub const MAX_ACCOUNT_BYTES: u64 = 32 * 1024 * 1024;
/// The most bytes of packages the whole zone has, unless told otherwise.
pub const DEFAULT_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// The most uploads of an account in an hour.
pub const UPLOADS_PER_HOUR: usize = 30;
/// The most uploads the server reads at once, once their keys are tried.
pub const UPLOADS_AT_ONCE: usize = 4;
/// The most uploads whose head (the version and the two keys) has not
/// arrived yet, in all and from one address.
pub const HEADS_AT_ONCE: usize = 16;
pub const HEADS_PER_ADDRESS: usize = 2;
/// How long the head of an upload may take to arrive.
pub const HEAD_TIMEOUT_MS: u64 = 10_000;
/// How long a read of the rest may wait for data.
pub const BODY_READ_TIMEOUT_MS: u64 = 30_000;
/// The room an upload leaves free on the volume, which the ID service and
/// Brev's relay share.
pub const MIN_FREE_BYTES: u64 = 512 * 1024 * 1024;
/// How long an upload's body may take to arrive.
pub const UPLOAD_DEADLINE_MS: u64 = 120_000;
/// The most publishing keys of an account.
pub const MAX_TOKENS: usize = 5;
/// How long a session's ticket lasts.
pub const TICKET_MS: u64 = 10 * 60 * 1000;
/// The most tickets at once, and of one account.
const TICKETS: usize = 10_000;
const TICKETS_PER_ACCOUNT: usize = 4;
/// The longest page name: a project's (`vy-dev new`).
pub const MAX_PAGE_NAME: usize = 64;
/// Names that cannot publish: the site's own, and what looks like it.
pub const RESERVED: [&str; 11] = [
    "www", "id", "api", "mail", "vy", "vyber", "sidor", "admin", "static", "cdn", "webb",
];
/// The bytes of users' packages held in memory to serve them.
const CACHE_BYTES: usize = 256 * 1024 * 1024;
/// The file of the zone's key in the directory.
pub const ZONE_KEY_FILE: &str = "zone.key";
/// Where users' pages are on the site itself, in a browser: `/~ada/spel`.
pub const IN_BROWSER: &str = "/~";
/// What visitors have reported, a line each, beside the accounts.
pub const REPORTS_FILE: &str = "reports.log";
/// The most reports an hour, the most characters of one, and the most bytes
/// that are kept of them; past that they are only in the server's log.
const REPORTS_PER_HOUR: usize = 600;
/// The most of them from one address, and of one page.
const REPORTS_PER_ADDRESS: usize = 5;
const REPORTS_PER_PAGE: usize = 20;
/// The file of reports before this one.
const REPORTS_OLD: &str = "reports.old.log";
const REPORT_CHARS: usize = 300;
const MAX_REPORTS_BYTES: u64 = 1024 * 1024;
/// The file of the key the site's connector for assistants signs its
/// clients' ids with (`mcp/oauth.rs`), in the directory.
pub const CONNECTOR_KEY_FILE: &str = "mcp.key";
/// The file, in an account's directory, of the signing key the site
/// keeps for the account when its pages are built and published on the
/// site: 32 bytes, readable by the server alone.
pub const MANAGED_KEY_FILE: &str = "managed.key";
/// What the site says to an account whose key is its own when a page
/// built on the site is to be published.
pub const OWN_KEY: &str = "this account signs its pages with a key of its own (publish.key): publish the build with `vy-dev publish --remote`, which signs it on your computer";
/// What the site says to an account whose key is the site's when a page
/// signed elsewhere is uploaded.
pub const SITES_KEY: &str = "the site signs this account's pages (they were built and published on the site): publish with `vy-dev publish --remote`, or start over on vy://<site>/publicera to sign with a key of your own";

/// The host a user publishes on: the account's name with `_` as `-` (a
/// name has `_` and no `-`, a host name `-` and no `_`, so the two are
/// one to one).
pub fn label_of(name: &str) -> String {
    name.replace('_', "-")
}

/// Whether the account `name` may publish: its host's label is none of
/// [`RESERVED`], and is a host name a browser shows as it is. A label
/// with `--` as its third and fourth characters is reserved (RFC 5891:
/// `xn--` is an internationalized name, shown as other letters), and one
/// ending with `-` is no host name: `xn__a`, `ab__c` and `ada_` cannot
/// publish (granskning 0147, fynd 9).
pub fn may_publish(name: &str) -> bool {
    let label = label_of(name);
    !RESERVED.contains(&label.as_str()) && label.get(2..4) != Some("--") && !label.ends_with('-')
}

/// Whether `name` is a page's name: `a`–`z`, `0`–`9`, `-` and `_`, 1 to
/// [`MAX_PAGE_NAME`] of them, starting with a letter or a digit, and not
/// `index`. Every name `vy-dev new` gives a project is one.
pub fn page_name_ok(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_PAGE_NAME
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && name != "index"
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

/// The text form of a publishing key.
pub fn token_text(token: &[u8; TOKEN]) -> String {
    format!("{TOKEN_TEXT_PREFIX}{}", vy_manifest::hex(token))
}

/// A publishing key from its text form (surrounding whitespace ignored).
pub fn parse_token_text(text: &str) -> Option<[u8; TOKEN]> {
    vy_manifest::from_hex::<TOKEN>(text.trim().strip_prefix(TOKEN_TEXT_PREFIX)?)
}

fn hash_of(token: &[u8]) -> [u8; 32] {
    Hash::of(token).0
}

fn text(status: u16, body: &str) -> Reply {
    Reply::new(
        status,
        format!("{body}\n").into_bytes(),
        "text/plain; charset=utf-8",
    )
    .header("Cache-Control", "no-store")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// A report: when it came, from which network, and the page it is of.
type Report = (u64, Option<IpAddr>, String);

/// A publishing key as the server keeps it.
#[derive(Clone, Debug)]
struct Token {
    hash: [u8; 32],
    /// Seconds since 1970.
    created: u64,
    used: u64,
}

struct Account {
    name: String,
    /// The signing key its pages must be signed with, once registered.
    key: Option<PublicKey>,
    tokens: Vec<Token>,
    /// The assistants it has connected (`assistants.rs`).
    assistants: Vec<assistants::Assistant>,
    /// Bytes of its packages.
    bytes: u64,
    /// When its last uploads began, for the hourly limit (not kept).
    uploads: VecDeque<u64>,
    uploading: bool,
    /// The ID service deleted the account while the site had it blocked:
    /// its pages are kept, hidden, until the owner removes them.
    deleted: bool,
}

struct Ticket {
    uid: [u8; 16],
    name: String,
    until: u64,
}

struct Inner {
    dir: PathBuf,
    zone_key: SigningKey,
    accounts: HashMap<[u8; 16], Account>,
    by_label: HashMap<String, [u8; 16]>,
    by_token: HashMap<[u8; 32], [u8; 16]>,
    /// The hashes of the assistants' tokens: the account and the
    /// assistant each is of (`assistants.rs`).
    by_assistant: HashMap<[u8; 32], ([u8; 16], [u8; 8])>,
    tickets: HashMap<[u8; TICKET], Ticket>,
    blocked: HashSet<String>,
    max_bytes: u64,
    bytes: u64,
    /// What an upload leaves free on the volume.
    min_free: u64,
    /// The reports of the last hour: when, from where and of which page.
    reports: VecDeque<Report>,
}

/// A user's package as it is served.
pub(crate) struct Loaded {
    modified: Option<SystemTime>,
    pub(crate) manifest: Manifest,
    /// Whether the web view runs it.
    pub(crate) fit: crate::Fit,
    identity: Hash,
    package: Arc<Vec<u8>>,
    package_etag: String,
    manifest_bytes: Arc<Vec<u8>>,
    manifest_etag: String,
    blobs: Vec<(Hash, String, Arc<Vec<u8>>)>,
    size: usize,
}

#[derive(Default)]
struct Cache {
    entries: HashMap<PathBuf, (Arc<Loaded>, u64)>,
    bytes: usize,
    stamp: u64,
}

/// Where a request's host lies with respect to the zone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ZoneHost {
    /// `<label>.<zone>`, a host a user may have.
    User(String),
    /// The zone itself or a name further down: nobody's.
    Other,
}

/// The site's users' pages, when the site has a zone for them.
pub(crate) struct Sidor {
    zone: OnceLock<String>,
    /// The site's origin (`https://www.vyber.se`), when it shows users'
    /// pages in a browser at [`IN_BROWSER`].
    shown_at: OnceLock<String>,
    /// Whether the zone is not in DNS: its hosts are names only, and no
    /// address under them is said to anybody.
    names_only: std::sync::atomic::AtomicBool,
    inner: Mutex<Option<Inner>>,
    cache: Mutex<Cache>,
    in_flight: AtomicUsize,
    /// Uploads whose head is on its way, in all and by address.
    pub(crate) heads: Mutex<HashMap<Option<IpAddr>, usize>>,
    /// [`HEAD_TIMEOUT_MS`], shorter in tests.
    head_timeout_ms: std::sync::atomic::AtomicU64,
    /// What pages there have ever been (`registret.rs`).
    pub(crate) registret: Registret,
    /// The accounts of the site's owner, who see it.
    owners: OnceLock<Vec<String>>,
}

/// The account a session or a publishing key stands for, at a moment;
/// what builds on the site are done for (`bygg.rs`), whatever proved who
/// it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Who {
    pub(crate) uid: [u8; 16],
    pub(crate) name: String,
}

/// Whose key an account's pages are signed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SigningKind {
    /// None yet: its first page decides.
    None,
    /// The site's, kept for the account ([`MANAGED_KEY_FILE`]).
    Site,
    /// Its own (`publish.key`).
    Own,
}

/// What an account has published ([`Sidor::listing`]).
#[derive(Clone, Debug)]
pub(crate) struct Listing {
    /// `<label>.<zone>`.
    pub(crate) host: String,
    pub(crate) key: SigningKind,
    pub(crate) blocked: bool,
    /// The account's name.
    pub(crate) who: String,
    pub(crate) pages: Vec<Listed>,
}

/// A page of an account.
#[derive(Clone, Debug)]
pub(crate) struct Listed {
    pub(crate) name: String,
    pub(crate) title: String,
    pub(crate) summary: String,
    pub(crate) size: u64,
    /// When it was published, in seconds since 1970.
    pub(crate) when: u64,
}

/// Seconds since 1970.
fn now_s() -> u64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    now.map_or(0, |d| d.as_secs())
}

impl Sidor {
    pub(crate) fn new() -> Sidor {
        Sidor {
            zone: OnceLock::new(),
            shown_at: OnceLock::new(),
            names_only: std::sync::atomic::AtomicBool::new(false),
            inner: Mutex::new(None),
            cache: Mutex::new(Cache::default()),
            in_flight: AtomicUsize::new(0),
            heads: Mutex::new(HashMap::new()),
            head_timeout_ms: std::sync::atomic::AtomicU64::new(HEAD_TIMEOUT_MS),
            registret: Registret::default(),
            owners: OnceLock::new(),
        }
    }

    fn inner(&self) -> MutexGuard<'_, Option<Inner>> {
        // A request that panicked with the lock held must not take every
        // later one with it.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn cache(&self) -> MutexGuard<'_, Cache> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Publish users' pages under `zone`, keeping them in `dir`: the
    /// accounts that have published, or why not. `blocked` are account
    /// names (or their hosts' labels) that may not publish and are not
    /// served; `removed` those whose pages and keys the owner removes now;
    /// `max_bytes` what the whole zone may hold.
    pub(crate) fn open(
        &self,
        dir: &Path,
        zone: &str,
        blocked: &[String],
        removed: &[String],
        max_bytes: u64,
    ) -> Result<usize, String> {
        let zone = zone.trim().trim_end_matches('.').to_ascii_lowercase();
        if vy_manifest::delegation_zone(&format!("x.{zone}")) != Some(zone.as_str())
            || !zone
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
        {
            return Err(format!(
                "{zone:?} is no zone: a DNS name of two labels or more"
            ));
        }
        let accounts_dir = dir.join("accounts");
        std::fs::create_dir_all(&accounts_dir)
            .map_err(|e| format!("{}: {e}", accounts_dir.display()))?;
        let zone_key = zone_key(dir)?;
        let mut inner = Inner {
            dir: dir.to_path_buf(),
            zone_key,
            accounts: HashMap::new(),
            by_label: HashMap::new(),
            by_token: HashMap::new(),
            by_assistant: HashMap::new(),
            tickets: HashMap::new(),
            blocked: blocked.iter().map(|n| n.trim().to_string()).collect(),
            max_bytes,
            bytes: 0,
            min_free: MIN_FREE_BYTES,
            reports: VecDeque::new(),
        };
        let removed: HashSet<String> = removed.iter().map(|n| n.trim().to_string()).collect();
        let entries =
            std::fs::read_dir(&accounts_dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let Some(uid) = entry
                .file_name()
                .to_str()
                .and_then(vy_manifest::from_hex::<16>)
            else {
                continue;
            };
            let Some(mut account) = read_account(&entry.path()) else {
                eprintln!(
                    "sidor: {} could not be read and is left out",
                    entry.path().display()
                );
                continue;
            };
            let label = label_of(&account.name);
            let named = |set: &HashSet<String>| set.contains(&account.name) || set.contains(&label);
            // A deleted account is kept only while the site blocks it, and
            // the owner removes what an account has by naming it.
            if account.deleted && (!named(&inner.blocked) || named(&removed)) {
                let _ = std::fs::remove_dir_all(entry.path());
                eprintln!("sidor: the deleted account {} is removed", account.name);
                continue;
            }
            if named(&removed) {
                let _ = std::fs::remove_dir_all(entry.path().join("pages"));
                let _ = std::fs::remove_file(entry.path().join(MANAGED_KEY_FILE));
                account.key = None;
                account.tokens.clear();
                account.assistants.clear();
                account.bytes = 0;
                let _ = write_account(dir, &uid, &account);
                let _ = std::fs::remove_file(entry.path().join("assistants"));
                eprintln!("sidor: the pages and keys of {} are removed", account.name);
            }
            inner.bytes += account.bytes;
            inner.by_label.insert(label_of(&account.name), uid);
            for t in &account.tokens {
                inner.by_token.insert(t.hash, uid);
            }
            inner.accounts.insert(uid, account);
            inner.index_assistants(uid);
        }
        let count = inner.accounts.len();
        self.registret.open(dir);
        let there: Vec<_> = inner
            .accounts
            .iter()
            .filter(|(_, a)| !a.deleted)
            .map(|(uid, a)| (*uid, a.name.clone()))
            .collect();
        // With no accounts at all it is rather the disk that fails.
        if !inner.accounts.is_empty() {
            let labels = there.iter().map(|(_, name)| label_of(name)).collect();
            self.registret.accounts(&labels);
        }
        *self.inner() = Some(inner);
        let _ = self.zone.set(zone);
        // What was published before there was a register.
        for (uid, name) in there {
            let Some(listing) = self.listing(&Who { uid, name }) else {
                continue;
            };
            let label = label_of(&listing.who);
            let mut there = Vec::new();
            for p in listing.pages {
                let at = format!("~{label}/{}", p.name);
                let said = (p.title.as_str(), listing.who.as_str());
                self.registret.saw(How::Published, &at, said, false, p.when);
                there.push(at);
            }
            let of = format!("~{label}/");
            self.registret.only(How::Published, &of, &there, now_s());
        }
        Ok(count)
    }

    /// The accounts of the site's owner, by their names: whole, for two
    /// names may have the same label.
    pub(crate) fn set_owners(&self, names: &[String]) {
        let _ = self.owners.set(names.to_vec());
    }

    /// Whether the site has an owner who sees the register.
    pub(crate) fn has_owner(&self) -> bool {
        self.owners.get().is_some_and(|o| !o.is_empty())
    }

    /// Whether the account `name` is the owner's.
    pub(crate) fn is_owner(&self, name: &str) -> bool {
        self.owners
            .get()
            .is_some_and(|o| o.iter().any(|n| n == name))
    }

    /// Show users' pages in a browser too, on the site itself at `origin`:
    /// `/~<label>/<page>`. `names_only` when the zone has no DNS, so that
    /// is the only place they are.
    pub(crate) fn show_at(&self, origin: String, names_only: bool) {
        self.names_only.store(names_only, Ordering::SeqCst);
        let _ = self.shown_at.set(origin);
    }

    /// Whether users' pages are shown in a browser on the site.
    pub(crate) fn is_shown(&self) -> bool {
        self.shown_at.get().is_some()
    }

    /// Where page `page` of the account whose host's label is `label` is
    /// opened: in a browser, in VyberWeb, or both, the one that works for
    /// most first. An empty `page` is the list of them.
    pub(crate) fn addresses(&self, label: &str, page: &str) -> Vec<String> {
        let shown = self
            .shown_at
            .get()
            .map(|o| format!("{o}{IN_BROWSER}{label}/{page}"));
        let zone = self
            .zone()
            .filter(|_| !self.names_only.load(Ordering::SeqCst));
        shown
            .into_iter()
            .chain(zone.map(|z| format!("vy://{label}.{z}/{page}")))
            .collect()
    }

    /// Page `page` of the account whose host's label is `label`, for the
    /// web view: its manifest, whether the web view runs it, and the
    /// account's name. `None` when there is none, or it is taken down.
    pub(crate) fn for_view(&self, label: &str, page: &str) -> Option<(Arc<Loaded>, String)> {
        let (pages, name) = {
            let guard = self.inner();
            let inner = guard.as_ref()?;
            let uid = inner.by_label.get(label)?;
            let account = inner.accounts.get(uid)?;
            if inner.is_blocked(&account.name) {
                return None;
            }
            (pages_dir(&inner.dir, uid), account.name.clone())
        };
        let page = Some(page).filter(|p| page_name_ok(p))?;
        Some((self.load(&pages.join(format!("{page}.vyp")))?, name))
    }

    /// The text of page `page`, for a browser on the site itself: where it
    /// is opened, `why` the browser cannot run it, and where to report it.
    pub(crate) fn text_page(
        &self,
        label: &str,
        page: &str,
        loaded: &Loaded,
        name: &str,
        why: Option<&str>,
    ) -> String {
        let at = Where {
            host: &label_host(label, self.zone()),
            base: &format!("{IN_BROWSER}{label}"),
            addresses: match why {
                // The browser is no way to open it.
                Some(_) => self
                    .addresses(label, page)
                    .into_iter()
                    .filter(|a| a.starts_with("vy://"))
                    .collect(),
                None => self.addresses(label, page),
            },
        };
        let html = page_html(&at, name, loaded);
        let why = why.map_or(String::new(), |w| {
            format!(
                "<p>Sidan körs inte i webbläsaren: {}.</p>\n",
                html::escape(w)
            )
        });
        let form = format!(
            "{why}<form method=\"post\" action=\"{IN_BROWSER}{label}/{page}?anmal\">\n\
             <h2>Anmäl sidan</h2>\n<p><label for=\"varfor\">Vad är det för fel på den?</label></p>\n\
             <p><textarea id=\"varfor\" name=\"varfor\" rows=\"3\" cols=\"40\" maxlength=\"160\" required></textarea></p>\n\
             <p><button>Skicka till den som driver webbplatsen</button></p>\n</form>\n</main>",
            label = html::escape(label),
            page = html::escape(page),
        );
        html.replacen("</main>", &form, 1)
    }

    /// What a visitor says is wrong with a page, written down for whoever
    /// runs the site ([`REPORTS_FILE`]) and said in the server's log. So
    /// many an hour, and so much of each: nobody fills the volume or the
    /// log with them.
    ///
    /// The few an address may send in an hour, and the few there may be of
    /// one page, are far fewer than all of them: one visitor does not close
    /// the way for the others (granskning 0206, fynd 5).
    pub(crate) fn report(
        &self,
        label: &str,
        page: &str,
        why: &str,
        from: Option<IpAddr>,
        now: u64,
    ) -> Reply {
        if self.for_view(label, page).is_none() {
            return text(404, "no such page");
        }
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return text(404, "not found");
        };
        let (from, of) = (from.map(crate::mcp::network), format!("{label}/{page}"));
        inner.reports.retain(|(t, _, _)| t + 3_600_000 > now);
        let count = |f: &dyn Fn(&Report) -> bool| inner.reports.iter().filter(|r| f(r)).count();
        if count(&|r| r.2 == of) >= REPORTS_PER_PAGE {
            // Known already, and said in the log that many times.
            return text(200, "reported");
        }
        if inner.reports.len() >= REPORTS_PER_HOUR || count(&|r| r.1 == from) >= REPORTS_PER_ADDRESS
        {
            return text(429, "too many reports now: try again later");
        }
        inner.reports.push_back((now, from, of));
        let why: String = why
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .take(REPORT_CHARS)
            .collect();
        let line = format!("{} ~{label}/{page}: {}\n", now / 1000, why.trim());
        eprint!("sidor: REPORTED {line}");
        let path = inner.dir.join(REPORTS_FILE);
        // A full file is kept beside the next one, in place of the one before.
        if std::fs::metadata(&path).map_or(0, |m| m.len()) >= MAX_REPORTS_BYTES {
            let _ = std::fs::rename(&path, inner.dir.join(REPORTS_OLD));
        }
        use std::io::Write;
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(line.as_bytes()));
        text(200, "reported")
    }

    /// The key the connector for assistants signs its clients' ids with
    /// ([`CONNECTOR_KEY_FILE`]), made the first time.
    pub(crate) fn connector_secret(&self) -> Result<[u8; 32], String> {
        let dir = self
            .inner()
            .as_ref()
            .map(|i| i.dir.clone())
            .ok_or("users' pages are off")?;
        secret_at(&dir.join(CONNECTOR_KEY_FILE))
    }

    /// Why the account `name` may not publish now, when it may not: the
    /// site blocks it, or the name is the site's.
    pub(crate) fn refusal(&self, name: &str) -> Option<Reply> {
        let guard = self.inner();
        let inner = guard.as_ref()?;
        Self::refused(inner, name)
    }

    /// The host the account `name` publishes on: `<label>.<zone>`.
    pub(crate) fn host_for(&self, name: &str) -> Option<String> {
        Some(format!("{}.{}", label_of(name), self.zone()?))
    }

    /// The zone, once users' pages are on.
    pub(crate) fn zone(&self) -> Option<&str> {
        self.zone.get().map(String::as_str)
    }

    /// The TXT record the zone's owner publishes for the delegation
    /// (SPEC-7.4.9), as a zone-file line.
    pub(crate) fn dns_line(&self) -> Option<String> {
        let zone = self.zone()?;
        let inner = self.inner();
        let key = inner.as_ref()?.zone_key.public();
        Some(dns_txt_delegation_zone_line(zone, &key))
    }

    /// Where `host` (a request's `Host`, perhaps with a port) lies: `None`
    /// outside the zone, and always when there is none.
    pub(crate) fn zone_host(&self, host: Option<&str>) -> Option<ZoneHost> {
        let zone = self.zone()?;
        let host = host?.trim();
        let name = if host.starts_with('[') {
            return None;
        } else {
            host.split(':').next().unwrap_or(host)
        };
        let name = name.trim_end_matches('.').to_ascii_lowercase();
        if name == zone {
            return Some(ZoneHost::Other);
        }
        let label = name.strip_suffix(zone)?.strip_suffix('.')?;
        let ok = !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        Some(if ok {
            ZoneHost::User(label.to_string())
        } else {
            ZoneHost::Other
        })
    }

    /// Forget account `uid`: its pages, keys and sessions, as the ID
    /// service has deleted it. Its name stays taken there, so its host
    /// never goes to anybody else.
    ///
    /// An account the site has blocked keeps its pages, hidden (410), and
    /// loses its keys: they stay until the owner removes them
    /// (`VY_SIDOR_REMOVE`) or lifts the block.
    pub(crate) fn forget(&self, uid: [u8; 16]) {
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        inner.tickets.retain(|_, t| t.uid != uid);
        let blocked = inner
            .accounts
            .get(&uid)
            .is_some_and(|a| inner.is_blocked(&a.name));
        if blocked {
            let dir = inner.dir.clone();
            let Some(account) = inner.accounts.get_mut(&uid) else {
                return;
            };
            let gone: Vec<[u8; 32]> = account.tokens.drain(..).map(|t| t.hash).collect();
            account.key = None;
            account.deleted = true;
            let label = label_of(&account.name);
            account.assistants.clear();
            let _ = write_account(&dir, &uid, account);
            let _ = std::fs::remove_file(account_dir(&dir, &uid).join("assistants"));
            forget_managed(&dir, &uid);
            for h in gone {
                inner.by_token.remove(&h);
            }
            inner.unindex_assistants(&uid);
            drop(guard);
            self.registret.forgets(&label);
            return;
        }
        let mut forgets = None;
        if let Some(account) = inner.accounts.remove(&uid) {
            forgets = Some(label_of(&account.name));
            inner.by_label.remove(&label_of(&account.name));
            for t in &account.tokens {
                inner.by_token.remove(&t.hash);
            }
            inner.bytes = inner.bytes.saturating_sub(account.bytes);
        }
        inner.unindex_assistants(&uid);
        let gone = account_dir(&inner.dir, &uid);
        let _ = std::fs::remove_dir_all(&gone);
        drop(guard);
        // What the register says of it goes with it.
        if let Some(label) = forgets {
            self.registret.forgets(&label);
        }
        self.cache().forget_under(&gone);
    }

    /// Answer a request on a host in the zone, or under the account's place
    /// on the site itself, `base` (`/~ada`; empty on its own host): `path`
    /// is what follows it.
    pub(crate) fn serve_host(
        &self,
        host: ZoneHost,
        base: &str,
        method: &str,
        path: &str,
        accept: &str,
        if_none_match: Option<&str>,
    ) -> (Reply, Counted) {
        if method != "GET" && method != "HEAD" {
            return (
                text(405, "method not allowed").header("Allow", "GET, HEAD"),
                Counted::None,
            );
        }
        let not_found = || (text(404, "not found"), Counted::None);
        let ZoneHost::User(label) = host else {
            return not_found();
        };
        let zone = self.zone().unwrap_or_default().to_string();
        let (pages, key, name, zone_key) = {
            let guard = self.inner();
            let Some(inner) = guard.as_ref() else {
                return not_found();
            };
            let Some(account) = inner
                .by_label
                .get(&label)
                .and_then(|u| inner.accounts.get(u).map(|a| (pages_dir(&inner.dir, u), a)))
            else {
                return not_found();
            };
            let (pages, account) = account;
            if inner.is_blocked(&account.name) {
                return (
                    text(410, "the site has taken these pages down"),
                    Counted::None,
                );
            }
            (
                pages,
                account.key,
                account.name.clone(),
                inner.zone_key.clone(),
            )
        };
        let host = format!("{label}.{zone}");
        if path == crate::WELL_KNOWN_KEY_PATH {
            return match key {
                Some(k) => (
                    Reply::new(
                        200,
                        key_file(&[k]).into_bytes(),
                        "text/plain; charset=utf-8",
                    )
                    .header("Cache-Control", CACHE_CONTROL_PAGE)
                    .header("Cross-Origin-Resource-Policy", CORP),
                    Counted::Keys,
                ),
                None => not_found(),
            };
        }
        if path == WELL_KNOWN_DELEGATION_PATH {
            let Some(line) = key.and_then(|k| delegation_line(&zone_key, &host, &k)) else {
                return not_found();
            };
            let body =
                format!("# vy-delegation: {host}, by the zone {zone} (SPEC-7.4.9)\n{line}\n");
            return (
                Reply::new(200, body.into_bytes(), "text/plain; charset=utf-8")
                    .header("Cache-Control", CACHE_CONTROL_PAGE)
                    .header("Cross-Origin-Resource-Policy", CORP),
                Counted::Keys,
            );
        }
        if let Some(hex) = path.strip_prefix(crate::BLOB_PREFIX) {
            let Some(hash) = vy_manifest::from_hex::<32>(hex).map(Hash) else {
                return (text(400, "bad request"), Counted::None);
            };
            // The page that has it, by the pages' indexes; only that
            // one is unpacked.
            let found = self
                .page_names(&pages)
                .into_iter()
                .find(|p| {
                    self.index_of(&pages, p)
                        .is_some_and(|i| i.blobs.contains(&hash))
                })
                .and_then(|p| {
                    let l = self.load(&pages.join(format!("{p}.vyp")))?;
                    l.blobs
                        .iter()
                        .find(|(h, _, _)| *h == hash)
                        .map(|(_, m, b)| (m.clone(), Arc::clone(b)))
                });
            let Some((mime, bytes)) = found else {
                return not_found();
            };
            let etag = format!("\"{}\"", hash.hex());
            if if_none_match == Some(etag.as_str()) {
                return (not_modified(&etag), Counted::Blob);
            }
            return (
                Reply::new(200, bytes.as_ref().clone(), &mime)
                    // Somebody's file, on the site's own host: nothing but
                    // what it says it is, and nothing by itself.
                    .header("X-Content-Type-Options", "nosniff")
                    .header("Content-Security-Policy", "default-src 'none'; sandbox")
                    .header("ETag", &etag)
                    .header("Cache-Control", CACHE_CONTROL_BLOB)
                    .header("Cross-Origin-Resource-Policy", CORP),
                Counted::Blob,
            );
        }
        let wants_vy = accepts(accept, MEDIA_MANIFEST) || accepts(accept, MEDIA_PACKAGE);
        if path == "/" {
            if wants_vy {
                return not_found();
            }
            let listed: Vec<(String, PageIndex)> = self
                .page_names(&pages)
                .into_iter()
                .filter_map(|p| self.index_of(&pages, &p).map(|i| (p, i)))
                .collect();
            let at = Where {
                host: &host,
                base,
                addresses: self.addresses(&label, ""),
            };
            return html_reply(index_html(&at, &name, &listed));
        }
        let Some(page) = path.strip_prefix('/').filter(|p| page_name_ok(p)) else {
            return not_found();
        };
        let Some(loaded) = self.load(&pages.join(format!("{page}.vyp"))) else {
            return not_found();
        };
        let (kind, etag, body, media) = if accepts(accept, MEDIA_PACKAGE) {
            (
                Counted::Package,
                &loaded.package_etag,
                &loaded.package,
                MEDIA_PACKAGE,
            )
        } else if accepts(accept, MEDIA_MANIFEST) {
            (
                Counted::Manifest,
                &loaded.manifest_etag,
                &loaded.manifest_bytes,
                MEDIA_MANIFEST,
            )
        } else {
            let at = Where {
                host: &host,
                base,
                addresses: self.addresses(&label, page),
            };
            return html_reply(page_html(&at, &name, &loaded));
        };
        if if_none_match == Some(etag.as_str()) {
            return (not_modified(etag).header("Vary", "Accept"), kind);
        }
        (
            Reply::new(200, body.as_ref().clone(), media)
                .header("ETag", etag)
                .header("Cache-Control", CACHE_CONTROL_PAGE)
                .header("Cross-Origin-Resource-Policy", CORP)
                .header("Vary", "Accept"),
            kind,
        )
    }

    /// The index of `page` in `pages`; made from the package, once, for a
    /// page that has none.
    fn index_of(&self, pages: &Path, page: &str) -> Option<PageIndex> {
        if let Some(i) = read_index(pages, page) {
            return Some(i);
        }
        let bytes = std::fs::read(pages.join(format!("{page}.vyp"))).ok()?;
        let index = page_index(&Package::unpack_within(&bytes, MAX_UNPACKED).ok()?);
        let _ = write_index(pages, page, &index);
        Some(index)
    }

    /// The names of the pages in `pages`, in order.
    fn page_names(&self, pages: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(pages)
            .map(|d| {
                d.flatten()
                    .filter_map(|e| {
                        let n = e.file_name().into_string().ok()?;
                        let p = n.strip_suffix(".vyp")?;
                        page_name_ok(p).then(|| p.to_string())
                    })
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    /// The package at `path`, from memory when its file has not changed.
    fn load(&self, path: &Path) -> Option<Arc<Loaded>> {
        let modified = std::fs::metadata(path).ok()?.modified().ok();
        {
            let mut cache = self.cache();
            cache.stamp += 1;
            let stamp = cache.stamp;
            if let Some((l, used)) = cache.entries.get_mut(path) {
                if l.modified == modified {
                    *used = stamp;
                    return Some(Arc::clone(l));
                }
            }
        }
        let bytes = std::fs::read(path).ok()?;
        let package = Package::unpack_within(&bytes, MAX_UNPACKED).ok()?;
        let manifest_bytes = package.manifest.encode().ok()?;
        let fit = crate::webb::fit(
            &package.manifest,
            vy_manifest::module_imports(&package.module),
        );
        let mut blobs = vec![(
            package.manifest.module.hash,
            vy_manifest::MIME_WASM.to_string(),
            Arc::new(package.module),
        )];
        for (r, b) in package.manifest.resources.iter().zip(package.resources) {
            blobs.push((r.hash, r.mime.clone(), Arc::new(b)));
        }
        let size = bytes.len()
            + manifest_bytes.len()
            + blobs.iter().map(|(_, _, b)| b.len()).sum::<usize>();
        let loaded = Arc::new(Loaded {
            modified,
            fit,
            identity: package.manifest.identity(),
            manifest: package.manifest,
            package_etag: etag_of(&bytes),
            package: Arc::new(bytes),
            manifest_etag: etag_of(&manifest_bytes),
            manifest_bytes: Arc::new(manifest_bytes),
            blobs,
            size,
        });
        let mut cache = self.cache();
        cache.stamp += 1;
        let stamp = cache.stamp;
        if let Some((old, _)) = cache.entries.remove(path) {
            cache.bytes = cache.bytes.saturating_sub(old.size);
        }
        while cache.bytes + size > CACHE_BYTES && !cache.entries.is_empty() {
            let oldest = cache
                .entries
                .iter()
                .min_by_key(|(_, (_, used))| *used)
                .map(|(p, _)| p.clone());
            if let Some(p) = oldest {
                if let Some((l, _)) = cache.entries.remove(&p) {
                    cache.bytes = cache.bytes.saturating_sub(l.size);
                }
            }
        }
        if size <= CACHE_BYTES {
            cache.bytes += size;
            cache
                .entries
                .insert(path.to_path_buf(), (Arc::clone(&loaded), stamp));
        }
        Some(loaded)
    }

    /// Answer a request under [`SIDOR_PREFIX`] other than an upload:
    /// `rest` is the path after the prefix, `id` the site's ID service.
    pub(crate) fn reply(
        &self,
        method: &str,
        rest: &str,
        body: &[u8],
        from: Option<IpAddr>,
        id: &crate::id::Hosted,
    ) -> Reply {
        self.reply_at(method, rest, body, from, id, now_ms())
    }

    pub(crate) fn reply_at(
        &self,
        method: &str,
        rest: &str,
        body: &[u8],
        from: Option<IpAddr>,
        id: &crate::id::Hosted,
        now: u64,
    ) -> Reply {
        if self.inner().is_none() {
            return text(404, "not found");
        }
        if method != "POST" {
            return text(405, "method not allowed").header("Allow", "POST");
        }
        if body.first() != Some(&VERSION) {
            return text(400, "malformed");
        }
        let body = &body[1..];
        if let Some(page) = rest.strip_prefix("unpublish/") {
            return self.unpublish(page, body, now);
        }
        if rest.starts_with("upload/") {
            // Only through `serve_one`, which reads the body apart.
            return text(400, "an upload is sent as one");
        }
        if rest == "open" {
            return self.open_session(body, from, id, now);
        }
        // Whether the site takes users' pages, and under which zone: what
        // `publicera` asks before it asks who the user is.
        if rest == "on" {
            let zone = self.zone().unwrap_or_default();
            let mut out = vec![VERSION, zone.len() as u8];
            out.extend_from_slice(zone.as_bytes());
            return Reply::new(200, out, "application/octet-stream")
                .header("Cache-Control", "no-store");
        }
        let Some(ticket) = body
            .get(..TICKET)
            .and_then(|t| <[u8; TICKET]>::try_from(t).ok())
        else {
            return text(400, "malformed");
        };
        let args = &body[TICKET..];
        let who = {
            let guard = self.inner();
            let Some(t) = guard.as_ref().and_then(|i| i.tickets.get(&ticket)) else {
                return text(403, "no such session");
            };
            if t.until <= now {
                return text(403, "no such session");
            }
            Who {
                uid: t.uid,
                name: t.name.clone(),
            }
        };
        // A blocked account changes nothing here: what it published is
        // kept as it is until the owner decides (`VY_SIDOR_REMOVE`).
        if rest != "state" {
            let guard = self.inner();
            if guard.as_ref().is_some_and(|i| i.is_blocked(&who.name)) {
                return text(
                    403,
                    "the site has blocked this account: it can change nothing",
                );
            }
        }
        match rest {
            "state" => self.state_reply(&who, &[]),
            "create" => self.create(&who, now),
            "revoke" => self.revoke(&who, args),
            "restart" => self.restart(&who),
            "disconnect" => match <[u8; 8]>::try_from(args) {
                Ok(id) if self.assistant_remove(&who.uid, &id) => self.state_reply(&who, &[]),
                Ok(_) => text(404, "no such assistant"),
                Err(_) => text(400, "malformed"),
            },
            "remove" => match std::str::from_utf8(args) {
                Ok(page) if page_name_ok(page) => {
                    if self.remove_page(&who.uid, page) {
                        self.state_reply(&who, &[])
                    } else {
                        text(404, "no such page")
                    }
                }
                _ => text(400, "malformed"),
            },
            _ => text(404, "not found"),
        }
    }

    /// A session for the account an assertion is from, as the ID
    /// service's `check` says: it takes the nonce, once.
    fn open_session(
        &self,
        body: &[u8],
        from: Option<IpAddr>,
        id: &crate::id::Hosted,
        now: u64,
    ) -> Reply {
        // What a browser may do here is asked for at `/_vy/sidor/browser`,
        // which knows how long ago the person showed who they are
        // (granskning 0206, fynd 1).
        if body
            .get(vy_id::service::NONCE..)
            .is_some_and(|said| id.is_a_browsers(said))
        {
            return text(
                403,
                "a browser is no identity: publish from VyberWeb, or see /bygg",
            );
        }
        let (uid, name) = match id.who(body, from) {
            Ok(who) => who,
            Err(no) => return no,
        };
        let mut ticket = [0u8; TICKET];
        if getrandom::getrandom(&mut ticket).is_err() {
            return text(503, "no randomness");
        }
        {
            let mut guard = self.inner();
            let Some(inner) = guard.as_mut() else {
                return text(404, "not found");
            };
            let mut own: Vec<([u8; TICKET], u64)> = inner
                .tickets
                .iter()
                .filter(|(_, t)| t.uid == uid)
                .map(|(k, t)| (*k, t.until))
                .collect();
            own.sort_by_key(|&(_, until)| until);
            for (k, _) in own
                .iter()
                .take((own.len() + 1).saturating_sub(TICKETS_PER_ACCOUNT))
            {
                inner.tickets.remove(k);
            }
            if inner.tickets.len() >= TICKETS {
                inner.tickets.retain(|_, t| t.until > now);
            }
            if inner.tickets.len() >= TICKETS {
                let first = inner
                    .tickets
                    .iter()
                    .min_by_key(|(_, t)| t.until)
                    .map(|(k, _)| *k);
                if let Some(k) = first {
                    inner.tickets.remove(&k);
                }
            }
            inner.tickets.insert(
                ticket,
                Ticket {
                    uid,
                    name: name.clone(),
                    until: now + TICKET_MS,
                },
            );
        }
        self.state_reply(&Who { uid, name }, &ticket)
    }

    /// The version, `before`, and the account's state:
    ///
    /// - the host's label and the zone, each with its length in one byte;
    /// - a byte of flags: 1 the account is blocked, 2 its name is reserved,
    ///   4 its signing key is the site's ([`MANAGED_KEY_FILE`]);
    /// - 0, or 1 and the registered signing key (32 bytes);
    /// - the number of publishing keys, and for each its id (the first 8
    ///   bytes of its SHA-256), when it was made and last used (seconds,
    ///   8 bytes each, little-endian);
    /// - the number of pages, and for each its name with its length in one
    ///   byte first, its size (4 bytes) and when it was published (8);
    /// - the number of assistants (`assistants.rs`), and for each its id
    ///   (8 bytes), when it was approved and last used (8 bytes each), and
    ///   the host its tokens go to with its length in one byte first.
    fn state_reply(&self, who: &Who, before: &[u8]) -> Reply {
        let guard = self.inner();
        let Some(inner) = guard.as_ref() else {
            return text(404, "not found");
        };
        let label = label_of(&who.name);
        let zone = self.zone().unwrap_or_default();
        let mut out = vec![VERSION];
        out.extend_from_slice(before);
        out.push(label.len() as u8);
        out.extend_from_slice(label.as_bytes());
        out.push(zone.len() as u8);
        out.extend_from_slice(zone.as_bytes());
        let mut flags = 0u8;
        if inner.is_blocked(&who.name) {
            flags |= 1;
        }
        if !may_publish(&who.name) {
            flags |= 2;
        }
        let account = inner.accounts.get(&who.uid);
        if account
            .and_then(|a| a.key)
            .is_some_and(|k| is_managed(&inner.dir, &who.uid, &k))
        {
            flags |= 4;
        }
        out.push(flags);
        match account.and_then(|a| a.key) {
            Some(k) => {
                out.push(1);
                out.extend_from_slice(&k.to_bytes());
            }
            None => out.push(0),
        }
        let tokens = account.map(|a| a.tokens.as_slice()).unwrap_or_default();
        out.push(tokens.len() as u8);
        for t in tokens {
            out.extend_from_slice(&t.hash[..8]);
            out.extend_from_slice(&t.created.to_le_bytes());
            out.extend_from_slice(&t.used.to_le_bytes());
        }
        let pages = pages_dir(&inner.dir, &who.uid);
        drop(guard);
        let names = self.page_names(&pages);
        out.push(names.len() as u8);
        for name in names {
            let meta = std::fs::metadata(pages.join(format!("{name}.vyp"))).ok();
            let size = meta.as_ref().map_or(0, |m| m.len()) as u32;
            let when = meta
                .and_then(|m| m.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            out.push(name.len() as u8);
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&size.to_le_bytes());
            out.extend_from_slice(&when.to_le_bytes());
        }
        let assistants = self.assistants_of(&who.uid, now_ms());
        out.push(assistants.len() as u8);
        for a in assistants {
            out.extend_from_slice(&a.id);
            out.extend_from_slice(&a.created.to_le_bytes());
            out.extend_from_slice(&a.used.to_le_bytes());
            let client = &a.client.as_bytes()[..a.client.len().min(255)];
            out.push(client.len() as u8);
            out.extend_from_slice(client);
        }
        Reply::new(200, out, "application/octet-stream").header("Cache-Control", "no-store")
    }

    /// Why an account may not publish, when it may not.
    fn refused(inner: &Inner, name: &str) -> Option<Reply> {
        if inner.is_blocked(name) {
            return Some(text(403, "the site does not let this account publish"));
        }
        if !may_publish(name) {
            return Some(text(403, "this name cannot publish"));
        }
        None
    }

    /// A new publishing key for the account, shown this once.
    fn create(&self, who: &Who, now: u64) -> Reply {
        let mut token = [0u8; TOKEN];
        if getrandom::getrandom(&mut token).is_err() {
            return text(503, "no randomness");
        }
        {
            let mut guard = self.inner();
            let Some(inner) = guard.as_mut() else {
                return text(404, "not found");
            };
            if let Some(no) = Self::refused(inner, &who.name) {
                return no;
            }
            let dir = inner.dir.clone();
            let account = inner.accounts.entry(who.uid).or_insert_with(|| Account {
                name: who.name.clone(),
                key: None,
                tokens: Vec::new(),
                assistants: Vec::new(),
                bytes: 0,
                uploads: VecDeque::new(),
                uploading: false,
                deleted: false,
            });
            if account.tokens.len() >= MAX_TOKENS {
                return text(
                    409,
                    "the account has as many publishing keys as it may: take one back first",
                );
            }
            let hash = hash_of(&token);
            account.tokens.push(Token {
                hash,
                created: now / 1000,
                used: 0,
            });
            if write_account(&dir, &who.uid, account).is_err() {
                account.tokens.pop();
                return text(500, "could not keep the key");
            }
            inner.by_token.insert(hash, who.uid);
            inner.by_label.insert(label_of(&who.name), who.uid);
        }
        self.state_reply(who, &token)
    }

    /// Take back the publishing key whose id (8 bytes) is `args`.
    fn revoke(&self, who: &Who, args: &[u8]) -> Reply {
        let Ok(id) = <[u8; 8]>::try_from(args) else {
            return text(400, "malformed");
        };
        if !self.key_remove(&who.uid, &id) {
            return text(404, "no such key");
        }
        self.state_reply(who, &[])
    }

    /// The publishing keys of `uid`: each one's id, and when it was made and
    /// last used, in seconds since 1970.
    pub(crate) fn keys_of(&self, uid: &[u8; 16]) -> Vec<([u8; 8], u64, u64)> {
        let guard = self.inner();
        let account = guard.as_ref().and_then(|i| i.accounts.get(uid));
        account.map_or(Vec::new(), |a| {
            let id = |t: &Token| t.hash[..8].try_into().expect("8 of 32");
            a.tokens
                .iter()
                .map(|t| (id(t), t.created, t.used))
                .collect()
        })
    }

    /// Take back the publishing key `id` of `uid`: whether there was one.
    pub(crate) fn key_remove(&self, uid: &[u8; 16], id: &[u8; 8]) -> bool {
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return false;
        };
        let dir = inner.dir.clone();
        let Some(account) = inner.accounts.get_mut(uid) else {
            return false;
        };
        let Some(i) = account.tokens.iter().position(|t| t.hash[..8] == *id) else {
            return false;
        };
        let gone = account.tokens.remove(i);
        let _ = write_account(&dir, uid, account);
        inner.by_token.remove(&gone.hash);
        true
    }

    /// Forget the signing key, take back every publishing key, remove
    /// every assistant and every page: the next upload, with a publishing
    /// key made after this, registers a signing key again. Every key is
    /// taken back, so that one that was stolen (the reason to start over)
    /// never registers its own (granskning 0147, fynd 2).
    fn restart(&self, who: &Who) -> Reply {
        let pages = {
            let mut guard = self.inner();
            let Some(inner) = guard.as_mut() else {
                return text(404, "not found");
            };
            let dir = inner.dir.clone();
            if let Some(account) = inner.accounts.get_mut(&who.uid) {
                account.key = None;
                let gone: Vec<[u8; 32]> = account.tokens.drain(..).map(|t| t.hash).collect();
                let _ = write_account(&dir, &who.uid, account);
                for h in gone {
                    inner.by_token.remove(&h);
                }
            }
            // And every assistant: a page it published is gone, and so is
            // the key it was signed with.
            if let Some(account) = inner.accounts.get_mut(&who.uid) {
                if !account.assistants.is_empty() {
                    account.assistants.clear();
                    inner.keep_assistants(who.uid);
                }
            }
            forget_managed(&dir, &who.uid);
            pages_dir(&dir, &who.uid)
        };
        for name in self.page_names(&pages) {
            self.remove_page(&who.uid, &name);
        }
        self.state_reply(who, &[])
    }

    /// Remove page `name` of account `uid`; whether there was one.
    fn remove_page(&self, uid: &[u8; 16], name: &str) -> bool {
        let (path, label) = {
            let mut guard = self.inner();
            let Some(inner) = guard.as_mut() else {
                return false;
            };
            let label = inner.accounts.get(uid).map(|a| label_of(&a.name));
            let path = pages_dir(&inner.dir, uid).join(format!("{name}.vyp"));
            let Ok(meta) = std::fs::metadata(&path) else {
                return false;
            };
            if std::fs::remove_file(&path).is_err() {
                return false;
            }
            let _ = std::fs::remove_file(pages_dir(&inner.dir, uid).join(format!("{name}.idx")));
            inner.bytes = inner.bytes.saturating_sub(meta.len());
            if let Some(a) = inner.accounts.get_mut(uid) {
                a.bytes = a.bytes.saturating_sub(meta.len());
            }
            (path, label)
        };
        let mut cache = self.cache();
        if let Some((l, _)) = cache.entries.remove(&path) {
            cache.bytes = cache.bytes.saturating_sub(l.size);
        }
        drop(cache);
        if let Some(label) = label {
            self.registret.gone(&format!("~{label}/{name}"), now_s());
        }
        true
    }

    /// The account a publishing key stands for, marked used at `now`.
    fn by_token(&self, token: &[u8]) -> Result<Who, Reply> {
        let hash = hash_of(token);
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return Err(text(404, "not found"));
        };
        let refused = || text(403, "the publishing key is not known here");
        let Some(uid) = inner.by_token.get(&hash).copied() else {
            return Err(refused());
        };
        let Some(account) = inner.accounts.get(&uid) else {
            return Err(refused());
        };
        if let Some(no) = Self::refused(inner, &account.name) {
            return Err(no);
        }
        Ok(Who {
            uid,
            name: account.name.clone(),
        })
    }

    /// Mark the publishing key `token` of `uid` used at `now`: written
    /// when the minute it was last used is another.
    pub(crate) fn mark_used(&self, uid: &[u8; 16], token: &[u8], now: u64) {
        let hash = hash_of(token);
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return;
        };
        let dir = inner.dir.clone();
        let Some(account) = inner.accounts.get_mut(uid) else {
            return;
        };
        let Some(t) = account.tokens.iter_mut().find(|t| t.hash == hash) else {
            return;
        };
        // To the minute: a build is asked after many times a minute, and
        // each would write the account's files (granskning 0149, fynd 6).
        let seconds = now / 1000;
        if t.used / 60 == seconds / 60 {
            return;
        }
        t.used = seconds;
        let _ = write_account(&dir, uid, account);
    }

    /// The account whose publishing key `authorization` gives
    /// (`Bearer vypk_…`), marked used at `now`: what a build on the site
    /// is done for (`bygg.rs`).
    pub(crate) fn who_by_bearer(
        &self,
        authorization: Option<&str>,
        now: u64,
    ) -> Result<Who, Reply> {
        let asked = || {
            text(
                401,
                "a publishing key is needed: Authorization: Bearer vypk_… (made on vy://<site>/publicera)",
            )
            .header("WWW-Authenticate", "Bearer")
        };
        let token = authorization
            .and_then(|a| a.trim().strip_prefix("Bearer "))
            .and_then(parse_token_text)
            .ok_or_else(asked)?;
        let who = self.by_token(&token)?;
        self.mark_used(&who.uid, &token, now);
        Ok(who)
    }

    /// What the account `who` has published, for the connector's
    /// `vy_pages`: its host, whose its signing key is, and its pages.
    pub(crate) fn listing(&self, who: &Who) -> Option<Listing> {
        let guard = self.inner();
        let inner = guard.as_ref()?;
        let zone = self.zone()?.to_string();
        let account = inner.accounts.get(&who.uid);
        let key = match account.and_then(|a| a.key) {
            None => SigningKind::None,
            Some(k) if is_managed(&inner.dir, &who.uid, &k) => SigningKind::Site,
            Some(_) => SigningKind::Own,
        };
        let blocked = inner.is_blocked(&who.name);
        let pages_dir = pages_dir(&inner.dir, &who.uid);
        drop(guard);
        let pages = self
            .page_names(&pages_dir)
            .into_iter()
            .map(|name| {
                let meta = std::fs::metadata(pages_dir.join(format!("{name}.vyp"))).ok();
                let index = self.index_of(&pages_dir, &name).unwrap_or_default();
                Listed {
                    size: meta.as_ref().map_or(0, |m| m.len()),
                    when: meta
                        .and_then(|m| m.modified().ok())
                        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                        .map_or(0, |d| d.as_secs()),
                    title: index.name,
                    summary: index.summary,
                    name,
                }
            })
            .collect();
        Some(Listing {
            host: format!("{}.{zone}", label_of(&who.name)),
            key,
            blocked,
            who: who.name.clone(),
            pages,
        })
    }

    /// Remove page `page` of `who`, as `unpublish/<page>` does with a
    /// publishing key: for the connector's `vy_unpublish`.
    pub(crate) fn unpublish_for(&self, who: &Who, page: &str) -> Reply {
        {
            let guard = self.inner();
            let Some(inner) = guard.as_ref() else {
                return text(404, "not found");
            };
            if let Some(no) = Self::refused(inner, &who.name) {
                return no;
            }
        }
        if !page_name_ok(page) {
            return text(404, "no such page");
        }
        if self.remove_page(&who.uid, page) {
            text(200, "removed")
        } else {
            text(404, "no such page")
        }
    }

    /// Publish a page built on the site as `page` of `who`: the draft, the
    /// module and the resources made into a package signed with the
    /// account's managed key ([`MANAGED_KEY_FILE`]), made now when the
    /// account has no key; refused ([`OWN_KEY`]) for an account whose key
    /// is its own. The account's turn, hour and room as for an upload.
    pub(crate) fn publish_built(
        &self,
        who: &Who,
        page: &str,
        files: &vy_bygg::files::Files,
        module: Vec<u8>,
        now: u64,
    ) -> Reply {
        if !page_name_ok(page) {
            return text(
                400,
                "a page's name is a-z, 0-9, - and _, at most 64, starts with a letter or a digit, and is not index",
            );
        }
        // The site signs nothing on the build service's word (granskning
        // 0149, fynd 2): the module holds the ABI and the version its draft
        // declares, by the site's own check, before a key is made or used.
        let draft = files.draft();
        if let Some(why) = abi_refused(&module, &draft) {
            return text(422, &why);
        }
        let key = {
            let mut guard = self.inner();
            let Some(inner) = guard.as_mut() else {
                return text(404, "not found");
            };
            if let Some(no) = Self::refused(inner, &who.name) {
                return no;
            }
            let dir = inner.dir.clone();
            let Some(account) = inner.accounts.get_mut(&who.uid) else {
                return text(403, "the publishing key is not known here");
            };
            if account.uploading {
                return text(429, "an upload of this account is under way");
            }
            while account
                .uploads
                .front()
                .is_some_and(|&t| t + 3_600_000 <= now)
            {
                account.uploads.pop_front();
            }
            if account.uploads.len() >= UPLOADS_PER_HOUR {
                return text(429, "too many uploads this hour");
            }
            let managed = read_managed(&dir, &who.uid);
            let key = match (account.key, managed) {
                (Some(k), Some(m)) if m.public() == k => m,
                (Some(_), _) => return text(409, OWN_KEY),
                // Made for a page that was not published after all.
                (None, Some(m)) => m,
                (None, None) => match make_managed(&dir, &who.uid) {
                    Ok(m) => m,
                    Err(e) => {
                        eprintln!("sidor: no managed key for an account: {e}");
                        return text(500, "the site could not make a key for the account");
                    }
                },
            };
            account.uploads.push_back(now);
            account.uploading = true;
            key
        };
        let _turn = Uploading {
            sidor: self,
            uid: who.uid,
        };
        let resources = files.resource_inputs();
        let mut manifest = draft.finish(&module, &resources);
        manifest.sign(&key);
        let package = Package {
            manifest,
            module,
            resources: resources.into_iter().map(|r| r.bytes).collect(),
        };
        if let Some(problem) = package.validate().first() {
            return text(400, &format!("the package does not hold: {problem}"));
        }
        let bytes = match package.pack() {
            Ok(b) => b,
            Err(e) => return text(400, &format!("the package could not be made: {e}")),
        };
        if bytes.len() > MAX_PACKAGE {
            return text(
                413,
                &format!("a package is at most {} MiB", MAX_PACKAGE >> 20),
            );
        }
        let index = page_index(&package);
        self.keep(who, key.public(), true, page, &bytes, &index, None, now)
    }

    /// Keep `bytes`, a package that holds and is signed by `key`, as page
    /// `page` of `who`, registering `key` when the account has none: when
    /// the publishing key `token` still is one, it still fits, and `key`
    /// is the account's (for a managed key, the one the site still keeps).
    #[allow(clippy::too_many_arguments)]
    fn keep(
        &self,
        who: &Who,
        key: PublicKey,
        managed: bool,
        page: &str,
        bytes: &[u8],
        index: &PageIndex,
        token: Option<&[u8; TOKEN]>,
        now: u64,
    ) -> Reply {
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return text(404, "not found");
        };
        // Taken back while the package was on its way ("Börja om" takes
        // them all): it registers nothing and publishes nothing.
        if let Some(token) = token {
            if inner.by_token.get(&hash_of(token)) != Some(&who.uid) {
                return text(403, "the publishing key was taken back");
            }
        }
        if let Some(no) = self.room_for(inner, &who.uid, page, bytes.len() as u64) {
            return no;
        }
        let dir = inner.dir.clone();
        let zone_bytes = inner.bytes;
        let Some(account) = inner.accounts.get_mut(&who.uid) else {
            return text(403, "the publishing key is not known here");
        };
        if let Some(k) = account.key.filter(|k| *k != key) {
            if is_managed(&dir, &who.uid, &k) {
                return text(403, SITES_KEY);
            }
            return text(403, "the account's pages are signed with another key");
        }
        // Started over meanwhile: the key the page is signed with is gone.
        if managed && !is_managed(&dir, &who.uid, &key) {
            return text(409, "the account started over meanwhile: publish again");
        }
        let pages = pages_dir(&dir, &who.uid);
        let path = pages.join(format!("{page}.vyp"));
        let old = std::fs::metadata(&path).map_or(0, |m| m.len());
        let new = bytes.len() as u64;
        let tmp = pages.join(format!(".{page}.tmp"));
        let written = std::fs::create_dir_all(&pages)
            .and_then(|()| std::fs::write(&tmp, bytes))
            .and_then(|()| std::fs::rename(&tmp, &path))
            .and_then(|()| write_index(&pages, page, index));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
            return text(500, "could not keep the page");
        }
        account.bytes = account.bytes - old.min(account.bytes) + new;
        if account.key.is_none() {
            account.key = Some(key);
            let _ = write_account(&dir, &who.uid, account);
        }
        inner.bytes = zone_bytes - old.min(zone_bytes) + new;
        drop(guard);
        let label = label_of(&who.name);
        let at = format!("~{label}/{page}");
        let said = (index.name.as_str(), who.name.as_str());
        let built = crate::registret::built_at(&label, &index.name);
        self.registret.becomes(&built, &at);
        self.registret
            .saw(How::Published, &at, said, true, now / 1000);
        if let Some(token) = token {
            self.mark_used(&who.uid, token, now);
        }
        text(200, &self.addresses(&label_of(&who.name), page).join("\n"))
    }

    /// `unpublish/<page>`: the version is read, `body` is the key.
    fn unpublish(&self, page: &str, body: &[u8], now: u64) -> Reply {
        if !page_name_ok(page) {
            return text(404, "no such page");
        }
        let Some(token) = body.get(..TOKEN).filter(|_| body.len() == TOKEN) else {
            return text(400, "malformed");
        };
        let who = match self.by_token(token) {
            Ok(who) => who,
            Err(no) => return no,
        };
        self.mark_used(&who.uid, token, now);
        if self.remove_page(&who.uid, page) {
            text(200, "removed")
        } else {
            text(404, "no such page")
        }
    }

    /// One of the uploads the server reads at once, held until it is
    /// dropped; `None` when there are [`UPLOADS_AT_ONCE`] already.
    pub(crate) fn upload_begins(&self) -> Option<InFlight<'_>> {
        let slot = InFlight(self);
        (self.in_flight.fetch_add(1, Ordering::SeqCst) < UPLOADS_AT_ONCE).then_some(slot)
    }

    /// The upload's head may be read for a request from `from`: one of
    /// [`HEADS_AT_ONCE`] in all and [`HEADS_PER_ADDRESS`] from one
    /// address, held until it is dropped. A connection that sends no head
    /// holds no more than this, and never one of the [`UPLOADS_AT_ONCE`]
    /// (granskning 0147, fynd 4).
    pub(crate) fn head_begins(&self, from: Option<IpAddr>) -> Option<HeadSlot<'_>> {
        let mut heads = self.heads.lock().unwrap_or_else(|e| e.into_inner());
        let all: usize = heads.values().sum();
        let mine = heads.entry(from).or_insert(0);
        if all >= HEADS_AT_ONCE || *mine >= HEADS_PER_ADDRESS {
            return None;
        }
        *mine += 1;
        Some(HeadSlot { sidor: self, from })
    }

    /// How long the head of an upload may take ([`HEAD_TIMEOUT_MS`]).
    pub(crate) fn head_timeout(&self) -> std::time::Duration {
        std::time::Duration::from_millis(self.head_timeout_ms.load(Ordering::Relaxed))
    }

    #[cfg(test)]
    pub(crate) fn set_head_timeout_ms(&self, ms: u64) {
        self.head_timeout_ms.store(ms, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn cache_is_empty(&self) -> bool {
        self.cache().entries.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn set_min_free(&self, bytes: u64) {
        if let Some(i) = self.inner().as_mut() {
            i.min_free = bytes;
        }
    }

    /// `upload/<page>` whole, for the tests: the head from `body`, then
    /// the rest.
    /// `length` is the body's stated length, which the caller has held to
    /// [`MAX_UPLOAD_BODY`]. `serve_one` takes the steps apart, with a
    /// time limit for the head and one of the [`UPLOADS_AT_ONCE`] between
    /// them.
    #[cfg(test)]
    pub(crate) fn upload(&self, page: &str, length: usize, body: &mut dyn Read, now: u64) -> Reply {
        let mut head = [0u8; UPLOAD_HEAD];
        if length < UPLOAD_HEAD || body.read_exact(&mut head).is_err() {
            return text(400, "malformed");
        }
        match self.upload_begin(page, length, &head, now) {
            Ok(begun) => self.upload_finish(begun, body, now),
            Err(no) => no,
        }
    }

    /// Try what an upload's head says before any of its package is read:
    /// the page's name, the length, the publishing key, the signing key,
    /// the account's turn and hour, and whether a package of this length
    /// fits the account, the zone and the volume. The account's turn is
    /// held by what is returned.
    pub(crate) fn upload_begin(
        &self,
        page: &str,
        length: usize,
        head: &[u8; UPLOAD_HEAD],
        now: u64,
    ) -> Result<Begun<'_>, Reply> {
        if self.inner().is_none() {
            return Err(text(404, "not found"));
        }
        if !page_name_ok(page) {
            return Err(text(
                400,
                "a page's name is a-z, 0-9, - and _, at most 64, starts with a letter or a digit, and is not index",
            ));
        }
        if !(UPLOAD_HEAD..=MAX_UPLOAD_BODY).contains(&length) || head[0] != VERSION {
            return Err(text(400, "malformed"));
        }
        let mut token = [0u8; TOKEN];
        token.copy_from_slice(&head[1..1 + TOKEN]);
        let Ok(key) = PublicKey::from_bytes(&head[1 + TOKEN..].try_into().unwrap_or([0; 32]))
        else {
            return Err(text(400, "the signing key is not a key"));
        };
        let who = self.by_token(&token)?;
        let size = (length - UPLOAD_HEAD) as u64;
        let mut guard = self.inner();
        let Some(inner) = guard.as_mut() else {
            return Err(text(404, "not found"));
        };
        if let Some(no) = self.room_for(inner, &who.uid, page, size) {
            return Err(no);
        }
        let Some(account) = inner.accounts.get_mut(&who.uid) else {
            return Err(text(403, "the publishing key is not known here"));
        };
        if let Some(k) = account.key.filter(|k| *k != key) {
            if is_managed(&inner.dir, &who.uid, &k) {
                return Err(text(403, SITES_KEY));
            }
            return Err(text(
                403,
                "the account's pages are signed with another key: use that one, or start over on vy://<site>/publicera",
            ));
        }
        if account.uploading {
            return Err(text(429, "an upload of this account is under way"));
        }
        while account
            .uploads
            .front()
            .is_some_and(|&t| t + 3_600_000 <= now)
        {
            account.uploads.pop_front();
        }
        if account.uploads.len() >= UPLOADS_PER_HOUR {
            return Err(text(429, "too many uploads this hour"));
        }
        account.uploads.push_back(now);
        account.uploading = true;
        drop(guard);
        Ok(Begun {
            _turn: Uploading {
                sidor: self,
                uid: who.uid,
            },
            who,
            key,
            token,
            page: page.to_string(),
            size: length - UPLOAD_HEAD,
        })
    }

    /// Why a package of `size` bytes as page `page` of account `uid` does
    /// not fit: the account's pages and bytes, the zone, the volume.
    fn room_for(&self, inner: &Inner, uid: &[u8; 16], page: &str, size: u64) -> Option<Reply> {
        let pages = pages_dir(&inner.dir, uid);
        let old = std::fs::metadata(pages.join(format!("{page}.vyp"))).map_or(0, |m| m.len());
        let account = inner.accounts.get(uid)?.bytes;
        if old == 0 && self.page_names(&pages).len() >= MAX_PAGES {
            return Some(text(
                409,
                &format!("an account has at most {MAX_PAGES} pages"),
            ));
        }
        if account - old.min(account) + size > MAX_ACCOUNT_BYTES {
            return Some(text(
                413,
                &format!(
                    "an account has at most {} MiB of pages",
                    MAX_ACCOUNT_BYTES >> 20
                ),
            ));
        }
        if inner.bytes - old.min(inner.bytes) + size > inner.max_bytes {
            return Some(text(507, "the site has no room for more pages now"));
        }
        // What the volume has left, which the ID service and Brev's relay
        // share (granskning 0147, fynd 5). Where the system does not say,
        // the zone's own limit is all.
        if free_bytes(&inner.dir).is_some_and(|free| free < size.saturating_add(inner.min_free)) {
            return Some(text(507, "the site has no room for more pages now"));
        }
        None
    }

    /// Read the rest of an upload that [`Sidor::upload_begin`] let in, and
    /// publish the package: it must unpack, hold and be signed with the
    /// key, the publishing key must still be one, and it must still fit.
    pub(crate) fn upload_finish(&self, begun: Begun<'_>, body: &mut dyn Read, now: u64) -> Reply {
        let Begun {
            _turn,
            who,
            key,
            token,
            page,
            size,
        } = begun;
        let started = Instant::now();
        let mut bytes = Vec::with_capacity(size.min(1 << 20));
        let mut chunk = vec![0u8; 64 * 1024];
        while bytes.len() < size {
            if started.elapsed().as_millis() as u64 > UPLOAD_DEADLINE_MS {
                return text(408, "the package took too long to arrive");
            }
            let want = (size - bytes.len()).min(chunk.len());
            match body.read(&mut chunk[..want]) {
                Ok(0) | Err(_) => return text(400, "the body was cut short"),
                Ok(n) => bytes.extend_from_slice(&chunk[..n]),
            }
        }
        let package = match Package::unpack_within(&bytes, MAX_UNPACKED) {
            Ok(p) => p,
            Err(PackageError::TooLarge(most)) => {
                return text(
                    400,
                    &format!("a package is at most {} MiB unpacked", most >> 20),
                )
            }
            Err(e) => return text(400, &format!("not a package: {e}")),
        };
        if let Some(problem) = package.validate().first() {
            return text(400, &format!("the package does not hold: {problem}"));
        }
        if package.manifest.verify(&key).is_none() {
            return text(403, "the manifest is not signed by the signing key sent");
        }
        let index = page_index(&package);
        self.keep(&who, key, false, &page, &bytes, &index, Some(&token), now)
    }
}

/// An upload whose head held ([`Sidor::upload_begin`]): its account's turn
/// is held until it is finished or dropped.
pub(crate) struct Begun<'a> {
    _turn: Uploading<'a>,
    who: Who,
    key: PublicKey,
    token: [u8; TOKEN],
    page: String,
    size: usize,
}

/// One of the uploads whose head may be read at once, given back when it
/// is dropped ([`Sidor::head_begins`]).
pub(crate) struct HeadSlot<'a> {
    sidor: &'a Sidor,
    from: Option<IpAddr>,
}

impl Drop for HeadSlot<'_> {
    fn drop(&mut self) {
        let mut heads = self.sidor.heads.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(n) = heads.get_mut(&self.from) {
            *n = n.saturating_sub(1);
            if *n == 0 {
                heads.remove(&self.from);
            }
        }
    }
}

/// The room left on the file system that holds `dir`, where the system
/// says.
#[cfg(unix)]
fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: `path` is a NUL-terminated string and `stat` room for one
    // `statvfs`, which the call fills when it returns 0.
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: filled, as the call returned 0.
    let stat = unsafe { stat.assume_init() };
    #[allow(clippy::unnecessary_cast)]
    Some((stat.f_bavail as u64).saturating_mul(stat.f_frsize as u64))
}

/// The room left on the volume that holds `dir`, for this process (a
/// quota counts), where the system says.
#[cfg(windows)]
fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `path` is a NUL-terminated wide string; the call writes one
    // u64 to `free` and nothing for the two it is given no room for.
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(free)
}

#[cfg(not(any(unix, windows)))]
fn free_bytes(_dir: &Path) -> Option<u64> {
    None
}

/// What the index of a page says: its name and summary, and the hashes of
/// its module and resources. Kept beside the package (`<page>.idx`) so that
/// a list of the pages or a blob that is not there costs no unpacking
/// (granskning 0147, fynd 10).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PageIndex {
    name: String,
    summary: String,
    blobs: Vec<Hash>,
}

fn page_index(package: &Package) -> PageIndex {
    let mut blobs = vec![package.manifest.module.hash];
    blobs.extend(package.manifest.resources.iter().map(|r| r.hash));
    PageIndex {
        name: package.manifest.name.clone(),
        summary: package.manifest.summary.clone(),
        blobs,
    }
}

/// Write the index of `page` in `pages`: a line `name`, `summary` (each as
/// hex of its UTF-8) and one `blob` per hash.
fn write_index(pages: &Path, page: &str, index: &PageIndex) -> std::io::Result<()> {
    let mut text = format!(
        "name {}\nsummary {}\n",
        vy_manifest::hex(index.name.as_bytes()),
        vy_manifest::hex(index.summary.as_bytes())
    );
    for b in &index.blobs {
        text.push_str(&format!("blob {}\n", b.hex()));
    }
    let tmp = pages.join(format!(".{page}.idx.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, pages.join(format!("{page}.idx")))
}

fn read_index(pages: &Path, page: &str) -> Option<PageIndex> {
    let text = std::fs::read_to_string(pages.join(format!("{page}.idx"))).ok()?;
    let from_hex = |h: &str| -> Option<String> {
        let bytes: Option<Vec<u8>> = (0..h.len())
            .step_by(2)
            .map(|i| h.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok()))
            .collect();
        String::from_utf8(bytes?).ok()
    };
    let mut index = PageIndex::default();
    for line in text.lines() {
        match line.split_once(' ')? {
            ("name", h) => index.name = from_hex(h)?,
            ("summary", h) => index.summary = from_hex(h)?,
            ("blob", h) => index.blobs.push(Hash(vy_manifest::from_hex::<32>(h)?)),
            _ => return None,
        }
    }
    Some(index)
}

impl Inner {
    /// Whether the site has blocked the account `name`, named in
    /// `VY_SIDOR_BLOCKED` by its name or by its host's label.
    fn is_blocked(&self, name: &str) -> bool {
        self.blocked.contains(name) || self.blocked.contains(&label_of(name))
    }
}

/// An upload of the account under way: the account may begin another
/// when it is dropped, whatever became of this one.
struct Uploading<'a> {
    sidor: &'a Sidor,
    uid: [u8; 16],
}

impl Drop for Uploading<'_> {
    fn drop(&mut self) {
        if let Some(a) = self
            .sidor
            .inner()
            .as_mut()
            .and_then(|i| i.accounts.get_mut(&self.uid))
        {
            a.uploading = false;
        }
    }
}

/// One of the uploads the server reads at once ([`Sidor::upload_begins`]),
/// given back when it is dropped.
pub(crate) struct InFlight<'a>(&'a Sidor);

impl Drop for InFlight<'_> {
    fn drop(&mut self) {
        self.0.in_flight.fetch_sub(1, Ordering::SeqCst);
    }
}

impl Cache {
    fn forget_under(&mut self, dir: &Path) {
        let gone: Vec<PathBuf> = self
            .entries
            .keys()
            .filter(|p| p.starts_with(dir))
            .cloned()
            .collect();
        for p in gone {
            if let Some((l, _)) = self.entries.remove(&p) {
                self.bytes = self.bytes.saturating_sub(l.size);
            }
        }
    }
}

fn account_dir(dir: &Path, uid: &[u8; 16]) -> PathBuf {
    dir.join("accounts").join(vy_manifest::hex(uid))
}

fn pages_dir(dir: &Path, uid: &[u8; 16]) -> PathBuf {
    account_dir(dir, uid).join("pages")
}

/// Why `module` cannot be signed for `draft`, when it cannot: not
/// WebAssembly, against the ABI (`vy-cli check-abi`, SPEC §4.2 and §5), or
/// importing what a later minor version added than the draft declares
/// (SPEC-4.3.4). The module is parsed, never run.
fn abi_refused(module: &[u8], draft: &vy_manifest::Draft) -> Option<String> {
    let mut report = match vy_runtime::check_abi_bytes(module) {
        Ok(r) => r,
        Err(e) => return Some(format!("the build's module is not WebAssembly: {e}")),
    };
    if draft.abi.major == vy_manifest::AbiVersion::CURRENT.major {
        report.newer_than(draft.abi.minor);
    }
    (!report.ok()).then(|| {
        format!(
            "the build's module does not hold the ABI, and the site signs nothing that does not: {}",
            report.problems.join("; ")
        )
    })
}

/// The signing key the site keeps for account `uid`, when it keeps one.
fn read_managed(dir: &Path, uid: &[u8; 16]) -> Option<SigningKey> {
    let bytes = std::fs::read(account_dir(dir, uid).join(MANAGED_KEY_FILE)).ok()?;
    let seed = <[u8; 32]>::try_from(bytes.as_slice()).ok()?;
    Some(SigningKey::from_seed(&seed))
}

/// Whether `key` is the signing key the site keeps for account `uid`.
fn is_managed(dir: &Path, uid: &[u8; 16], key: &PublicKey) -> bool {
    read_managed(dir, uid).is_some_and(|m| m.public() == *key)
}

/// Make the signing key the site keeps for account `uid`: 32 random bytes,
/// readable by the server alone, never written anywhere else.
fn make_managed(dir: &Path, uid: &[u8; 16]) -> Result<SigningKey, String> {
    let mut seed = [0u8; 32];
    getrandom::getrandom(&mut seed).map_err(|e| format!("no randomness: {e}"))?;
    let account = account_dir(dir, uid);
    std::fs::create_dir_all(&account).map_err(|e| e.to_string())?;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let path = account.join(MANAGED_KEY_FILE);
    let mut file = options.open(&path).map_err(|e| e.to_string())?;
    std::io::Write::write_all(&mut file, &seed)
        .and_then(|()| file.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(SigningKey::from_seed(&seed))
}

/// Forget the signing key the site keeps for account `uid`.
fn forget_managed(dir: &Path, uid: &[u8; 16]) {
    let _ = std::fs::remove_file(account_dir(dir, uid).join(MANAGED_KEY_FILE));
}

/// The zone's key in `dir`, made the first time (readable by the server
/// alone, where the system has such a thing).
fn zone_key(dir: &Path) -> Result<SigningKey, String> {
    secret_at(&dir.join(ZONE_KEY_FILE)).map(|seed| SigningKey::from_seed(&seed))
}

/// 32 secret bytes kept in the file `path`, made the first time: random,
/// readable by the server alone where the system has such a thing, and
/// written nowhere else.
fn secret_at(path: &Path) -> Result<[u8; 32], String> {
    match std::fs::read(path) {
        Ok(bytes) => <[u8; 32]>::try_from(bytes.as_slice())
            .map_err(|_| format!("{}: not a key of 32 bytes", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let mut seed = [0u8; 32];
            getrandom::getrandom(&mut seed).map_err(|e| format!("no randomness: {e}"))?;
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options
                .open(path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            std::io::Write::write_all(&mut file, &seed)
                .and_then(|()| file.sync_all())
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(seed)
        }
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// An account as its directory has it: `account` with its name and its
/// signing key, `tokens` with a line per publishing key, and its pages.
fn read_account(dir: &Path) -> Option<Account> {
    let text = std::fs::read_to_string(dir.join("account")).ok()?;
    let mut name = None;
    let mut key = None;
    let mut deleted = false;
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("name", n)) if vy_id::name_ok(n) => name = Some(n.to_string()),
            Some(("key", k)) => key = Some(k.parse::<PublicKey>().ok()?),
            None if line == "deleted" => deleted = true,
            _ => {}
        }
    }
    let tokens = std::fs::read_to_string(dir.join("tokens"))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(' ');
            let hash = vy_manifest::from_hex::<32>(parts.next()?)?;
            let created = parts.next()?.parse().ok()?;
            let used = parts.next()?.parse().ok()?;
            Some(Token {
                hash,
                created,
                used,
            })
        })
        .collect();
    let bytes = std::fs::read_dir(dir.join("pages"))
        .map(|d| {
            d.flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".vyp"))
                .filter_map(|e| e.metadata().ok())
                .map(|m| m.len())
                .sum()
        })
        .unwrap_or(0);
    Some(Account {
        name: name?,
        key,
        tokens,
        assistants: assistants::read(dir),
        bytes,
        uploads: VecDeque::new(),
        uploading: false,
        deleted,
    })
}

/// Write an account's two files, each whole in place of what was.
fn write_account(dir: &Path, uid: &[u8; 16], account: &Account) -> std::io::Result<()> {
    let dir = account_dir(dir, uid);
    std::fs::create_dir_all(&dir)?;
    let mut text = format!("name {}\n", account.name);
    if let Some(k) = account.key {
        text.push_str(&format!("key {k}\n"));
    }
    if account.deleted {
        text.push_str("deleted\n");
    }
    let tmp = dir.join("account.tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, dir.join("account"))?;
    let mut tokens = String::new();
    for t in &account.tokens {
        tokens.push_str(&format!(
            "{} {} {}\n",
            vy_manifest::hex(&t.hash),
            t.created,
            t.used
        ));
    }
    let tmp = dir.join("tokens.tmp");
    std::fs::write(&tmp, tokens)?;
    std::fs::rename(&tmp, dir.join("tokens"))
}

fn html_reply(body: String) -> (Reply, Counted) {
    (
        Reply::new(200, body.into_bytes(), "text/html; charset=utf-8")
            .header("Cache-Control", CACHE_CONTROL_PAGE)
            .header("Content-Security-Policy", CSP_HTML)
            .header("Vary", "Accept"),
        Counted::Html,
    )
}

/// The host of the account whose label is `label`.
fn label_host(label: &str, zone: Option<&str>) -> String {
    format!("{label}.{}", zone.unwrap_or_default())
}

/// What whoever reported a page is told.
pub(crate) fn reported() -> String {
    "<!DOCTYPE html>\n<html lang=\"sv\">\n<head>\n<meta charset=\"utf-8\">\n\
     <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>Tack</title>\n\
     <style>body{font:16px/1.5 system-ui,sans-serif;max-width:42rem;margin:2rem auto;padding:0 1rem;color:#1a1a2e}</style>\n\
     </head>\n<body>\n<main>\n<h1>Tack</h1>\n<p>Den som driver webbplatsen har fått din anmälan.</p>\n\
     <p><a href=\"/\">Till webbplatsen</a></p>\n</main>\n</body>\n</html>\n"
        .into()
}

/// Where a user's HTML page is shown: the account's host, what its links
/// begin with, and where the page (or the list) is opened.
struct Where<'a> {
    host: &'a str,
    base: &'a str,
    addresses: Vec<String>,
}

impl Where<'_> {
    /// A line for each place it is opened.
    fn lines(&self) -> String {
        let one = |a: &String| {
            let a = html::escape(a);
            let what = if a.starts_with("vy://") {
                "Öppna i VyberWeb"
            } else {
                "Öppna i webbläsaren"
            };
            format!("<p>{what}: <a href=\"{a}\">{a}</a></p>\n")
        };
        self.addresses.iter().map(one).collect()
    }
}

/// The frame of a user's HTML page: no script, nothing of the site's look
/// that could be taken for the site's own, and who published it.
fn user_document(lang: &str, title: &str, host: &str, name: &str, body: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>{title}</title>\n\
         <style>body{{font:16px/1.5 system-ui,sans-serif;max-width:42rem;margin:2rem auto;padding:0 1rem;color:#1a1a2e}}\
         .who{{color:#5f5e5a;font-size:.9rem;border-bottom:1px solid #ddd;padding-bottom:.5rem}}</style>\n\
         </head>\n<body>\n<p class=\"who\">Publicerad av {name} på {host}. Webbplatsen har inte granskat sidan.</p>\n\
         {body}</body>\n</html>\n",
        lang = html::escape(lang),
        title = html::escape(title),
        name = html::escape(name),
        host = html::escape(host),
    )
}

fn page_html(at: &Where<'_>, name: &str, loaded: &Loaded) -> String {
    let m = &loaded.manifest;
    let mut body = format!(
        "<main>\n<h1>{}</h1>\n<p>{}</p>\n",
        html::escape(&m.name),
        html::escape(&m.summary)
    );
    if let Some(fallback) = &m.fallback {
        body.push_str(&html::markdown(fallback));
    }
    body.push_str(&format!(
        "{}<p>Paket: {}</p>\n<p><a href=\"{}/\">Alla sidor av {}</a></p>\n</main>\n",
        at.lines(),
        loaded.identity,
        html::escape(at.base),
        html::escape(name),
    ));
    user_document(&m.lang, &m.name, at.host, name, &body)
}

fn index_html(at: &Where<'_>, name: &str, pages: &[(String, PageIndex)]) -> String {
    let mut body = format!("<main>\n<h1>Sidor av {}</h1>\n", html::escape(name));
    if pages.is_empty() {
        body.push_str("<p>Här finns inga sidor än.</p>\n");
    } else {
        body.push_str("<ul>\n");
        for (page, i) in pages {
            body.push_str(&format!(
                "<li><a href=\"{b}/{p}\">{}</a>: {}</li>\n",
                html::escape(&i.name),
                html::escape(&i.summary),
                b = html::escape(at.base),
                p = html::escape(page),
            ));
        }
        body.push_str("</ul>\n");
    }
    body.push_str("</main>\n");
    user_document("sv", &format!("Sidor av {name}"), at.host, name, &body)
}
