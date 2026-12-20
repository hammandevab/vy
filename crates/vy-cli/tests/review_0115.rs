//! Granskning 0115 (docs/reviews/0115-vyber-se.md): the public site on
//! www.vyber.se, the Windows test build's start files and the note
//! docs/notes/vyber-se.md. The tests here are the reviewer's. A test that
//! is ignored is red on the branch and names its finding; the others hold
//! and show what the review page says of the code.

use std::path::{Path, PathBuf};
use vy_id::brev::{Mailbox, OP_PUBLISH};
use vy_id::client::{self, Identity, Transport};
use vy_manifest::{Draft, Grant, SigningKey};
use vy_render::TextEngine;
use vy_serve::{Config, Reply, RequestInfo, Site, BREV_PREFIX};
use vy_shell::chrome::{draw_dialog, Ask, Styles};

/// The site's name since the commit.
const NEW: &str = "www.vyber.se";
/// Railway's name for the same service, the site's name before.
const OLD: &str = "vy-production-d83b.up.railway.app";
const PASSWORD: &str = "en lång fras om älgar";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn read(path: &str) -> String {
    let path = root().join(path);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// A text with every run of white space one space: a phrase found across
/// a line break.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What a start file sets with `set "NAME=value"`.
fn set(cmd: &str, name: &str) -> Option<String> {
    let prefix = format!("set \"{name}=");
    cmd.lines()
        .map(str::trim_end)
        .find_map(|l| l.strip_prefix(prefix.as_str()))
        .map(|v| v.trim_end_matches('"').to_string())
}

/// The hosts of the `vy://` addresses a start file opens.
fn opened(cmd: &str) -> Vec<String> {
    cmd.lines()
        .filter(|l| l.contains("VyberWeb.exe\""))
        .filter_map(|l| l.split_once("vy://"))
        .map(|(_, rest)| rest.split('/').next().unwrap().to_string())
        .collect()
}

/// Every file under `dir`, recursively.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// Uppdraget, fråga 1. Every start file that opens a page from the public
/// server opens it at www.vyber.se and fills in the same host as the ID
/// service; and no start file, workflow, server file or document outside
/// the build agent's notes and the review pages names Railway's host.
#[test]
fn review_0115_the_start_files_and_documents_name_the_new_host() {
    let mut remote = 0;
    for path in {
        let mut all = Vec::new();
        files(&root().join("tools/windows_prov"), &mut all);
        all
    } {
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains(OLD), "{name}");
        if !name.ends_with(".cmd") {
            continue;
        }
        for host in opened(&text) {
            if host.starts_with("127.0.0.1") || host.starts_with("localhost") {
                continue;
            }
            remote += 1;
            assert_eq!(host, NEW, "{name}");
            assert_eq!(set(&text, "VY_ID_SERVICE").as_deref(), Some(NEW), "{name}");
        }
    }
    assert_eq!(remote, 4, "Arena, Tassar and Brev twice");
    let mut checked = vec![
        root().join("README.md"),
        root().join("Dockerfile"),
        root().join("railway.toml"),
    ];
    files(&root().join(".github/workflows"), &mut checked);
    let mut docs = Vec::new();
    files(&root().join("docs"), &mut docs);
    checked.extend(docs.into_iter().filter(|p| {
        !p.starts_with(root().join("docs/notes")) && !p.starts_with(root().join("docs/reviews"))
    }));
    for path in checked {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!text.contains(OLD), "{}", path.display());
    }
}

/// Fynd 1. Three documents still say how the public server is reached
/// as if it were Railway's address: README.md (from the Railway address
/// Vy asks first), docs/multiplayer/README.md ("Det viktigaste att veta
/// först": the same, and a domain of the owner's as a way not yet taken)
/// and docs/EXEMPEL.md (Arena: "som den publika Railway-adressen").
#[test]
fn review_0115_no_document_calls_railways_address_the_public_one() {
    for path in ["README.md", "docs/multiplayer/README.md", "docs/EXEMPEL.md"] {
        let text = flat(&read(path));
        assert!(
            !text.contains("publika Railway-adress"),
            "{path} calls Railway's address the public one"
        );
    }
}

/// A client's way to a site's ID service, through its router.
struct Direct<'a>(&'a Site);

fn request(method: &str, url: &str, body: Vec<u8>) -> RequestInfo {
    RequestInfo {
        method: method.into(),
        url: url.into(),
        accept: Some("*/*".into()),
        if_none_match: None,
        host: None,
        body,
        from: None,
    }
}

impl Transport for Direct<'_> {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let r = self.0.reply(&request(
            "POST",
            &format!("{}{verb}", vy_id::PREFIX),
            body.to_vec(),
        ));
        Ok((r.status, r.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        let r = self.0.reply(&request("GET", vy_id::WELL_KNOWN, Vec::new()));
        String::from_utf8(r.body).map_err(|e| e.to_string())
    }
}

fn now_s() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// The site as the image starts it: an ID service with Brev's relay,
/// signing as `host`, with its accounts in `id`.
fn site(dir: &Path, id: &Path, host: &str) -> Site {
    let config = Config {
        host_name: Some(host.into()),
        brev_relay: true,
        ..Config::local(dir)
    };
    let site = Site::open(&config).unwrap();
    site.open_id(id).unwrap();
    site
}

fn relay(site: &Site, verb: &str, body: &[u8]) -> Reply {
    site.reply(&request(
        "POST",
        &format!("{BREV_PREFIX}{verb}"),
        [&[1u8][..], body].concat(),
    ))
}

/// Register `who`'s device for the relay at `vy://<host>`: the status.
fn register_device(site: &Site, who: &Identity, host: &str) -> u16 {
    let nonce = relay(site, "nonce", &[]);
    assert_eq!(nonce.status, 200);
    let challenge = nonce.body[1..].to_vec();
    let publication = Mailbox::new(who)
        .device(
            who,
            &format!("vy://{host}"),
            OP_PUBLISH,
            &challenge,
            now_s(),
        )
        .unwrap();
    relay(site, "device", &[&challenge[..], &publication].concat()).status
}

/// Whether the ID service's `check` takes `who`'s assertion for a page
/// of the site at `vy://<host>`: the status.
fn check(site: &Site, who: &Identity, host: &str) -> u16 {
    let (status, body) = Direct(site).post("nonce", &[1]).unwrap();
    assert_eq!(status, 200);
    let nonce = &body[1..1 + vy_id::service::NONCE];
    let assertion = who.assert(&format!("vy://{host}"), nonce).unwrap();
    let (status, _) = Direct(site)
        .post("check", &[&[1u8][..], nonce, &assertion].concat())
        .unwrap();
    status
}

/// Uppdraget, fråga 2 och 4. The site started again with a new name, on
/// the same directory, as Railway restarts it with `VY_HOST_NAME`:
///
/// - the account is there, and the same name and password open it under
///   the new name, with the same account number, which is what the page's
///   storage on the server is kept by (`keep/<sida>/<kontonummer>`);
/// - a client that asks for the service by the old name is refused (the
///   key file names the new one), and an identity from before is not
///   taken by `check`, so a logged-in user logs out and in again;
/// - Brev's devices registered under the old name are not read at the
///   start: the account has no device for whoever writes to it, until it
///   registers a new one, and the old device's directory stays on the
///   volume.
#[test]
fn review_0115_a_new_name_keeps_the_accounts_and_drops_brevs_devices() {
    let base = std::env::temp_dir().join(format!("vy-review-0115-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (dir, id) = (base.join("site"), base.join("id"));
    std::fs::create_dir_all(&dir).unwrap();

    let before = site(&dir, &id, OLD);
    let old = client::register(&mut Direct(&before), OLD, "anna", PASSWORD, now_s()).unwrap();
    assert_eq!(register_device(&before, &old, OLD), 200);
    assert_eq!(relay(&before, "keys", b"anna").status, 200);
    let key_before = before.id_key();
    drop(before);

    let after = site(&dir, &id, NEW);
    assert_eq!(after.id_key(), key_before, "the service's key is kept");
    assert!(client::login(&mut Direct(&after), OLD, "anna", PASSWORD, now_s()).is_err());
    let new = client::login(&mut Direct(&after), NEW, "anna", PASSWORD, now_s()).unwrap();
    assert_eq!(new.who().uid, old.who().uid, "the same account");
    assert_eq!(new.issuer(), NEW);
    assert_eq!(check(&after, &old, NEW), 403, "the identity from before");
    assert_eq!(check(&after, &new, NEW), 200);

    // Brev: nothing of the device from before is read.
    assert_eq!(relay(&after, "keys", b"anna").status, 404);
    let devices: Vec<_> = std::fs::read_dir(id.join("brev"))
        .unwrap()
        .flatten()
        .filter(|e| e.path().join("device").is_file())
        .collect();
    assert_eq!(devices.len(), 1, "the old device stays on the volume");
    // The old identity cannot register one, the new one can.
    assert_ne!(register_device(&after, &old, NEW), 200);
    assert_eq!(register_device(&after, &new, NEW), 200);
    assert_eq!(relay(&after, "keys", b"anna").status, 200);
    drop(after);
    let _ = std::fs::remove_dir_all(&base);
}

/// Fynd 2. The note says what happens to the accounts, and not to what
/// hangs on the old name: Brev's devices and their queues (left unread at
/// the first start under the new name, the letters waiting in them never
/// delivered, a new "Anslut till Brev" for each person), and Arena's
/// settings in the client, which are kept per origin and stay with the
/// Railway name (docs/identitet/README.md, "Det en sida sparar").
#[test]
fn review_0115_the_note_says_what_stays_behind_with_the_old_name() {
    let note = flat(&read("docs/notes/vyber-se.md"));
    assert!(note.contains("Anslut till Brev"), "Brev's devices");
    assert!(note.contains("inställning"), "Arena's settings");
}

/// The pages whose module carries the origin block that `vy-publish build
/// --origin` fills in: the pages that talk to their own server.
fn fitted() -> Vec<String> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root().join("modules")).unwrap().flatten() {
        let lib = entry.path().join("src/lib.rs");
        if std::fs::read_to_string(&lib).is_ok_and(|t| t.contains("b\"VY-SITE-ORIGIN ")) {
            out.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    out.sort();
    out
}

/// Fynd 3. The note's line on `VY_SITE_ORIGIN` names the pages that have
/// a server of their own (Arena, Brev and, since docs/bygg/README.md,
/// Publicera: Tassar has none, and asks for no capability), and says that
/// the variable is the build's: the
/// Dockerfile takes it as an argument of the build, so it holds from the
/// next build, not from a restart.
#[test]
fn review_0115_the_note_says_which_pages_the_origin_is_for() {
    assert_eq!(fitted(), ["arena", "brev", "koppla", "publicera"]);
    let note = read("docs/notes/vyber-se.md");
    let (_, line) = note.split_once("`VY_SITE_ORIGIN=").unwrap();
    let line = line.split("\n- ").next().unwrap();
    let line = flat(line.split("\n\n").next().unwrap());
    for entry in std::fs::read_dir(root().join("modules")).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let shown = name[..1].to_uppercase() + &name[1..];
        let named = line
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| word == shown);
        assert!(
            !named || fitted().contains(&name),
            "the note says {shown} reaches its server"
        );
    }
    assert!(line.contains("bygg"), "a variable of the build: {line}");
}

/// Uppdraget, fråga 5. `VY_SITE_ORIGIN` is read by the build alone (an
/// argument of the Dockerfile's build stage, used by tools/publish_site.sh)
/// and `VY_HOST_NAME` by the server when it starts: a restart without a
/// build gives the new name to the links and the ID service and leaves
/// the pages signed for the old origin.
#[test]
fn review_0115_the_origin_is_the_builds_and_the_host_name_the_servers() {
    let docker = read("Dockerfile");
    let (build, image) = docker.split_once("\nFROM scratch").unwrap();
    assert!(build.contains("\nARG VY_SITE_ORIGIN="));
    assert!(build.contains("VY_SITE_ORIGIN=\"$origin\""));
    assert!(!image.contains("VY_SITE_ORIGIN"));
    let serve = read("crates/vy-serve/src/main.rs");
    assert!(!serve.contains("VY_SITE_ORIGIN"));
    assert!(serve.contains("env(\"VY_HOST_NAME\")"));
}

/// A manifest's verdict on each capability it requests.
type Verdicts = Vec<(&'static str, Grant)>;

/// A manifest of `draft` that asks `net` for `origin`, signed: its
/// verdicts with the publisher confirmed in DNS (full mode, SPEC-7.4.5)
/// and with no record (SPEC-7.4.7), for a page whose own origin is
/// `https://<host>`.
fn verdicts(draft: &str, origin: &str, host: &str) -> (Verdicts, Verdicts) {
    let draft = Draft::from_json(&read(draft)).unwrap();
    let mut manifest = draft.finish(b"\0asm\x01\0\0\0", &[]);
    manifest.capabilities.net.as_mut().unwrap().origins = vec![origin.to_string()];
    let key = SigningKey::from_seed(&[7; 32]);
    manifest.sign(&key);
    let trust = manifest.verify(&key.public()).unwrap();
    let own = format!("https://{host}");
    let requests = &manifest.capabilities;
    let is_own = |n: &vy_manifest::NetRequest| n.origins.iter().all(|o| *o == own);
    (
        requests.default_grants(Some(&trust), is_own),
        requests.unconfirmed_grants(&trust, is_own),
    )
}

fn grant(verdicts: &[(&'static str, Grant)], name: &str) -> Grant {
    verdicts.iter().find(|(n, _)| *n == name).unwrap().1
}

/// Uppdraget, fråga 3. With the record in DNS the client does not ask
/// about `net` to the page's own server (SPEC-8.2.3), and without it it
/// does (SPEC-7.4.7): "Frågar VyberWeb om sidan får kontakta sin egen
/// server: svara Tillåt" is true either way. `identity` and `messaging`
/// are asked about either way. A page fetched from Railway's name and
/// signed for www.vyber.se gets no `net` at all: that host has no record
/// and the origin is not its own.
#[test]
fn review_0115_the_question_about_net_comes_only_without_the_record() {
    let site = format!("https://{NEW}");
    let (full, unconfirmed) = verdicts("conformance/manifests/arena.json", &site, NEW);
    assert_eq!(grant(&full, "net"), Grant::Auto);
    assert_eq!(grant(&unconfirmed, "net"), Grant::Ask);
    assert_eq!(grant(&full, "identity"), Grant::Ask);
    assert_eq!(grant(&unconfirmed, "identity"), Grant::Ask);
    let (full, unconfirmed) = verdicts("conformance/manifests/brev.json", &site, NEW);
    assert_eq!(grant(&full, "net"), Grant::Auto);
    assert_eq!(grant(&unconfirmed, "net"), Grant::Ask);
    assert_eq!(grant(&full, "messaging"), Grant::Ask);
    assert_eq!(grant(&unconfirmed, "messaging"), Grant::Ask);
    let (_, from_railway) = verdicts("conformance/manifests/arena.json", &site, OLD);
    assert_eq!(grant(&from_railway, "net"), Grant::Denied);
}

/// Fynd 4. With the record the first visit pins the key (SPEC-7.4.5):
/// from then on a new key gives restricted mode without any question,
/// since SPEC-7.4.7 leaves out an origin with a pinned key, and a record
/// that does not match the key file gives restricted mode without a
/// question from the first visit. Under Railway's name a new key gave a
/// new question. The note says only that the record would stop matching.
#[test]
fn review_0115_the_note_says_that_the_key_is_pinned() {
    let spec = read("SPEC.md");
    let pinned = spec
        .lines()
        .find(|l| l.starts_with("- **[SPEC-7.4.7]**"))
        .unwrap();
    assert!(pinned.contains("En origin med pinnad nyckel (SPEC-7.4.4) omfattas inte."));
    let note = flat(&read("docs/notes/vyber-se.md"));
    assert!(
        note.contains("pinn"),
        "the note does not say the key is pinned"
    );
}

/// The question about Brev, in the window the client opens with, as
/// granskning 0114 (fynd 4) holds it: whole for names of up to twelve
/// characters, for `host` as site and ID service.
fn brev_question_is_whole(host: &str) {
    let mut text = TextEngine::new();
    let styles = Styles::register(&mut text);
    for (n, sealed) in (1..=12).flat_map(|n| [(n, true), (n, false)]) {
        let name = "a".repeat(n);
        let ask = Ask::Messaging {
            host,
            name: &name,
            service: host,
            unconfirmed: true,
            sealed,
        };
        let (_, what) = ask.row_lines();
        let (list, _, _) = draw_dialog(&mut text, &styles, &ask, 1024.0);
        let shown: Vec<String> = vy_dl::decode(&list)
            .unwrap()
            .iter()
            .filter_map(|op| match op {
                vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
                _ => None,
            })
            .collect();
        assert_eq!(shown[1], what[0], "{host}: a name of {n} characters");
    }
}

/// The commit changed granskning 0114's test for the question about Brev
/// from Railway's host to www.vyber.se. The question is whole for both,
/// so the change was not needed for the test to hold.
#[test]
fn review_0115_the_brev_question_is_whole_for_both_names() {
    assert!(read("crates/vy-shell/src/window.rs").contains("LogicalSize::new(1024.0, 720.0)"));
    brev_question_is_whole(NEW);
    brev_question_is_whole(OLD);
}

/// Fynd 5. Granskning 0114's test asks with the longest name the public
/// server has had, which is still one the site answers to: the commit
/// made it ask with a name 21 characters shorter.
#[test]
fn review_0115_review_0114s_test_asks_with_the_longer_name() {
    let test = read("crates/vy-cli/tests/review_0114.rs");
    let (_, body) = test
        .split_once("fn review_0114_the_brev_question_is_whole_for_the_names_it_was_whole_for")
        .unwrap();
    assert!(body.split("\n}\n").next().unwrap().contains(OLD));
}
