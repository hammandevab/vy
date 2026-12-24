//! Review 0069 (docs/reviews/0069-vy-id-2b.md): what the reviewer tried
//! against the client with a window, through the shell's model without
//! a window: the same code the window calls, its tabs on threads, and a
//! wallet over an ID service in this process. The tests stand here and
//! not in `vy-shell` because that crate is near its size (SPEC-12.3.1)
//! and nothing here needs more of the shell than it shows anybody.
//!
//! A test that is ignored is red on the branch and names its finding;
//! it asks for the right behaviour, and turns green when the finding is
//! fixed. The others hold, and are the evidence for what the review
//! page says holds.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vy_abi::err::E_DENIED;
use vy_abi::{button, key};
use vy_id::client::Transport;
use vy_id::keep::Keep;
use vy_id::service::{Limits, Service};
use vy_manifest::{Draft, SigningKey};
use vy_shell::chrome::{draw_dialog, Ask, Rect, Styles};
use vy_shell::grants::GrantStore;
use vy_shell::headless::{headless_shell, settle};
use vy_shell::ipc::ToShell;
use vy_shell::page::LoadedPage;
use vy_shell::process::Inbound;
use vy_shell::shell::{Incoming, Shell, DIALOG_ARM_MS};

const TIMEOUT: Duration = Duration::from_secs(60);
/// The ID service's host in these tests.
const HOST: &str = "id.exempel.test";
/// 2026-12-10 in seconds since 1970.
const NOW: u64 = 1_796_860_800;
/// A password no other test types.
const PASSWORD: &str = "sju sjuka sjuksystrar";
const QUESTION: &[u8] = b"question-from-the-server";
/// The ground of the client's question (`chrome::DIALOG_BG`), as a pixel.
const QUESTION_GROUND: [u8; 4] = [0xFF, 0xF4, 0xD6, 0xFF];

/// An ID service in this process, and the hosts the wallet set out to
/// reach, in order.
#[derive(Clone)]
struct Net {
    service: Arc<Mutex<Service>>,
    reached: Arc<Mutex<Vec<String>>>,
}

struct Direct(Net);

impl Transport for Direct {
    fn post(&mut self, verb: &str, body: &[u8]) -> Result<(u16, Vec<u8>), String> {
        let mut service = self.0.service.lock().unwrap();
        let answer = service.reply(verb, body, NOW * 1000, None);
        Ok((answer.status, answer.body))
    }

    fn key_file(&mut self) -> Result<String, String> {
        Ok(self.0.service.lock().unwrap().key_file())
    }
}

impl Net {
    fn new() -> Net {
        let mut n = 1u64;
        let random: vy_id::service::Random = Box::new(move |out: &mut [u8]| {
            for chunk in out.chunks_mut(8) {
                n = n
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                chunk.copy_from_slice(&n.to_le_bytes()[..chunk.len()]);
            }
        });
        let limits = Limits {
            kdf: vy_id::Kdf::LEAST,
            ..Limits::default()
        };
        Net {
            service: Arc::new(Mutex::new(Service::in_memory(
                HOST, &[7u8; 32], limits, random,
            ))),
            reached: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn connect(&self) -> vy_shell::identity::Connect {
        let net = self.clone();
        Box::new(move |host| {
            net.reached.lock().unwrap().push(host.to_string());
            Box::new(Direct(net.clone()))
        })
    }

    fn key(&self) -> [u8; 32] {
        self.service.lock().unwrap().public_key()
    }
}

/// A page that says what it is told, each line a letter and bytes in
/// hexadecimal: `m` the place of a `POINTER_MOVE`, `l` a
/// `POINTER_LEAVE`, `k` the code of a `KEY_DOWN`, `u` that of a
/// `KEY_UP`, `t` the text of a `TEXT_INPUT`, `c` the `a` and `b` of a
/// `CAPABILITY`, `a` the `a` and
/// `b` of an `ID_SIGNED` and `v` its assertion. At every `POINTER_DOWN`
/// it asks for an assertion over [`QUESTION`] and says `s` and what
/// `id_sign` returned. It paints the top of its area in the colour of
/// the client's question.
fn telling_wasm() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (import "vy" "dl_begin" (func $dl_begin (result i32)))
            (import "vy" "dl_end" (func $dl_end (result i32)))
            (import "vy" "dl_rect" (func $dl_rect (param f32 f32 f32 f32 f32 i32) (result i32)))
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (memory (export "memory") 2)
            (data (i32.const 16) "question-from-the-server")
            (data (i32.const 64) "0123456789abcdef")
            (func $say (param $tag i32) (param $src i32) (param $len i32)
                (local $i i32) (local $b i32) (local $at i32)
                (i32.store8 (i32.const 2048) (local.get $tag))
                (block (loop
                    (br_if 1 (i32.ge_u (local.get $i) (local.get $len)))
                    (local.set $b (i32.load8_u (i32.add (local.get $src) (local.get $i))))
                    (local.set $at (i32.add (i32.const 2049) (i32.shl (local.get $i) (i32.const 1))))
                    (i32.store8 (local.get $at) (i32.load8_u
                        (i32.add (i32.const 64) (i32.shr_u (local.get $b) (i32.const 4)))))
                    (i32.store8 (i32.add (local.get $at) (i32.const 1)) (i32.load8_u
                        (i32.add (i32.const 64) (i32.and (local.get $b) (i32.const 15)))))
                    (local.set $i (i32.add (local.get $i) (i32.const 1)))
                    (br 0)))
                (drop (call $log (i32.const 1) (i32.const 2048)
                    (i32.add (i32.const 1) (i32.shl (local.get $len) (i32.const 1))))))
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32)
                (drop (call $dl_begin))
                (drop (call $dl_rect (f32.const 0) (f32.const 0) (f32.const 4000) (f32.const 40)
                    (f32.const 0) (i32.const 0xFFF4D6FF)))
                (drop (call $dl_end))
                i32.const 0)
            (func (export "vy_event") (param $k i32) (param $a i32) (param $b i32) (param $c i32)
                (param $d i32) (result i32)
                (i32.store (i32.const 1000) (local.get $a))
                (i32.store (i32.const 1004) (local.get $b))
                (if (i32.eq (local.get $k) (i32.const 1)) (then
                    (call $say (i32.const 109) (i32.const 1000) (i32.const 8))))
                (if (i32.eq (local.get $k) (i32.const 9)) (then
                    (call $say (i32.const 108) (i32.const 1000) (i32.const 0))))
                (if (i32.eq (local.get $k) (i32.const 5)) (then
                    (call $say (i32.const 107) (i32.const 1000) (i32.const 1))))
                (if (i32.eq (local.get $k) (i32.const 6)) (then
                    (call $say (i32.const 117) (i32.const 1000) (i32.const 1))))
                (if (i32.eq (local.get $k) (i32.const 7)) (then
                    (call $say (i32.const 116) (local.get $a) (local.get $b))))
                (if (i32.eq (local.get $k) (i32.const 32)) (then
                    (call $say (i32.const 99) (i32.const 1000) (i32.const 8))))
                (if (i32.eq (local.get $k) (i32.const 21)) (then
                    (call $say (i32.const 97) (i32.const 1000) (i32.const 8))
                    (if (i32.eqz (local.get $b)) (then
                        (call $say (i32.const 118) (local.get $c) (local.get $d))))))
                (if (i32.eq (local.get $k) (i32.const 2)) (then
                    (i32.store (i32.const 1000) (call $sign (i32.const 16) (i32.const 24)))
                    (call $say (i32.const 115) (i32.const 1000) (i32.const 4))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 65536))"#,
    )
    .unwrap()
}

/// The telling page at `vy://<authority>/`, signed with a test key and
/// verified: trusted, and its manifest asks for `identity`.
fn page_at(authority: &str) -> LoadedPage {
    let wasm = telling_wasm();
    let draft = Draft::from_json(
        r#"{"abi": "1.4", "name": "Frågar", "summary": "s", "lang": "sv", "memory_max": 32,
            "published": "2026-12-10", "capabilities": {"identity": {}}}"#,
    )
    .unwrap();
    let mut manifest = draft.finish(&wasm, &[]);
    let key = SigningKey::from_seed(&[3; 32]);
    manifest.sign(&key);
    let trust = manifest.verify(&key.public()).expect("signed by the key");
    let verdicts = manifest.capabilities.default_grants(Some(&trust), |_| true);
    LoadedPage {
        display: format!("vy://{authority}/"),
        origin: Some(format!("vy://{authority}")),
        sha256: manifest.module.hash.0,
        manifest: Some(manifest),
        wasm,
        resources: Vec::new(),
        trusted: true,
        restriction: None,
        unconfirmed: None,
        verdicts,
        is_localhost: false,
        net_class: vy_proto::NetClass::Public,
    }
}

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("vy-review-0069-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Handle what comes in until `done`, ticking the tabs as a window does.
fn until(shell: &mut Shell, what: &str, done: impl Fn(&Shell) -> bool) {
    let deadline = Instant::now() + TIMEOUT;
    while !done(shell) {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        if shell.wants_tick() && !shell.tick_pending() {
            shell.tick();
        }
        if let Ok(m) = shell.inbox().recv_timeout(Duration::from_millis(10)) {
            shell.handle(m);
        }
    }
    shell.drain();
}

/// A request goes to the main process and its answer back to the page,
/// whose log comes back after: a few rounds.
fn pump(shell: &mut Shell) {
    for _ in 0..4 {
        settle(shell, 1, TIMEOUT).unwrap();
        shell.drain();
        std::thread::sleep(Duration::from_millis(15));
        shell.drain();
    }
}

/// A headless shell that holds an identity, as a window's does: its
/// wallet over `net`, kept under `dir`.
fn shell_over(net: &Net, dir: &Path) -> Shell {
    let mut shell = headless_shell(None, 800.0, 600.0, 1.0).unwrap();
    shell.start_wallet(
        Keep::at(dir.join("identity")),
        net.connect(),
        Box::new(|| NOW),
    );
    until(&mut shell, "the wallet to say who is kept", |s| {
        s.wallet_known()
    });
    shell.set_focused(true);
    shell
}

fn click_at(shell: &mut Shell, r: Rect) {
    shell.pointer_move(r.x + r.w / 2.0, r.y + r.h / 2.0);
    shell.pointer_button(button::PRIMARY, true);
    shell.pointer_button(button::PRIMARY, false);
}

/// A press in the page, away from anything the shell lays over it.
fn press_in_page(shell: &mut Shell) {
    let page = shell.layout().page;
    click_at(
        shell,
        Rect::new(page.x + 40.0, page.bottom() - 40.0, 0.0, 0.0),
    );
    pump(shell);
}

/// Type `text` as a keyboard does: a key down, its text, the key up.
fn type_text(shell: &mut Shell, text: &str) {
    for c in text.chars() {
        shell.key(0x04, true, 0, false);
        shell.text_input(&c.to_string());
        shell.key(0x04, false, 0, false);
    }
}

/// Make the account `name` through the panel, as a user does.
fn register(shell: &mut Shell, name: &str) {
    shell.toggle_panel();
    shell.frame();
    let parts = shell.layout().panel_parts;
    click_at(shell, parts.fields[0]);
    shell.key(vy_shell::shell::hid::A, true, vy_abi::modifier::CTRL, false);
    shell.text_input(HOST);
    shell.key(key::TAB, true, 0, false);
    shell.text_input(name);
    shell.key(key::TAB, true, 0, false);
    shell.text_input(PASSWORD);
    click_at(shell, parts.register);
    until(shell, "the new account", |s| s.who().is_some());
}

/// What the page of `tab` has said since `seen`, without the moves of
/// the pointer and without the log's own prefix.
fn said(shell: &Shell, tab: u32, seen: &mut usize) -> Vec<String> {
    let lines: Vec<String> = shell
        .tab_logs(tab)
        .iter()
        .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
        .filter(|l| !l.starts_with('m') && !l.starts_with('l'))
        .collect();
    let new = lines[(*seen).min(lines.len())..].to_vec();
    *seen = lines.len();
    new
}

/// [`said`], once the page has said a line that begins with `tag`.
fn said_with(shell: &mut Shell, tab: u32, seen: &mut usize, tag: char) -> Vec<String> {
    let from = *seen;
    until(shell, "the page to be told", |s| {
        let mut at = from;
        said(s, tab, &mut at).iter().any(|l| l.starts_with(tag))
    });
    pump(shell);
    said(shell, tab, seen)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}

fn returned(code: i32) -> String {
    format!("s{}", hex(&code.to_le_bytes()))
}

fn two(tag: char, a: i32, b: i32) -> String {
    format!("{tag}{}{}", hex(&a.to_le_bytes()), hex(&b.to_le_bytes()))
}

/// Answer the question shown, after it has been up long enough.
fn answer(shell: &mut Shell, allow: bool) {
    shell.advance_clock(DIALOG_ARM_MS);
    shell.frame();
    let layout = shell.layout().clone();
    let r = if allow { layout.allow } else { layout.deny };
    click_at(shell, r.expect("a question is shown"));
    pump(shell);
}

fn show(shell: &mut Shell, tab: u32) {
    for _ in 0..8 {
        if shell.active_tab() == Some(tab) {
            return;
        }
        shell.switch_tab(true);
    }
    panic!("tab {tab} is not there");
}

/// What a tab process says to the main process, as one that has been
/// taken over would: a request the page's runtime never made.
fn forge(shell: &mut Shell, tab: u32, generation: u64, id: i32, challenge: &[u8]) {
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::IdRequest {
            id,
            challenge: challenge.to_vec(),
        }),
    ));
    pump(shell);
}

/// SPEC-G.2.5, SPEC-G.2.3: a tab process that has been taken over gets
/// nothing by saying more than a page can. While the user is asked, a
/// second request and fifty after it are refused and change nothing:
/// the question stays one, and the yes that follows is answered with an
/// assertion for the first request, over its challenge and for the
/// origin the shell fetched the page from, for the message has no
/// origin in it to say another. A request with the number of a process
/// the tab has left is dropped. What waits goes with its page: a tab
/// that goes elsewhere or is closed while the wallet makes its
/// assertion, or while the user is asked, leaves no question and gets
/// no answer.
#[test]
fn review_0069_a_tab_process_gets_nothing_by_asking_twice_or_leaving() {
    let dir = scratch("twice");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let generation = shell.tab_generation(tab);
    let denied = |shell: &Shell| {
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.starts_with("[host] id_sign") && l.contains("E_DENIED"))
            .count()
    };
    let mut seen = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    let question = shell.question().expect("the user is asked");
    for id in 2..53 {
        forge(&mut shell, tab, generation, id, b"another question");
    }
    assert_eq!(denied(&shell), 51, "each is refused");
    assert_eq!(shell.question().as_deref(), Some(question.as_str()));
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    answer(&mut shell, true);
    let lines = said_with(&mut shell, tab, &mut seen, 'v');
    assert_eq!(lines[..2], [two('c', 7, 1), two('a', 1, 0)], "{lines:?}");
    let assertion = unhex(lines[2].strip_prefix('v').unwrap());
    let key = net.key();
    let trusted = [vy_id::Issuer { host: HOST, key }];
    let holds = |origin: &str, challenge: &[u8]| {
        vy_id::verify_assertion(&assertion, origin, challenge, NOW, &trusted).is_ok()
    };
    assert!(holds("vy://spel.example", QUESTION));
    assert!(!holds("vy://spel.example", b"another question"));
    assert!(!holds("vy://annan.example", QUESTION));
    assert_eq!(shell.question(), None, "and nothing more is asked");

    // From a process the tab has left: not this page's to say.
    let before = shell.tab_logs(tab).len();
    forge(&mut shell, tab, generation + 1, 60, QUESTION);
    forge(&mut shell, tab, generation.wrapping_sub(1), 61, QUESTION);
    assert_eq!(shell.tab_logs(tab).len(), before);

    // The wallet is given a job, and the tab goes elsewhere before the
    // answer is handled: the answer is nobody's.
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Message(ToShell::IdRequest {
            id: 62,
            challenge: QUESTION.to_vec(),
        }),
    ));
    shell.navigate("vy://annan.example/");
    pump(&mut shell);
    assert_ne!(shell.tab_generation(tab), generation);
    assert_eq!(shell.tab_badges(tab), [] as [(&str, bool); 0]);
    assert_eq!(shell.question(), None);

    // A tab that is closed while the user is asked.
    let other = shell.open_tab_loaded(page_at("tredje.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("tredje.example")));
    shell.close_tab(other);
    pump(&mut shell);
    assert_eq!(shell.question(), None);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.6, SPEC-G.2.5: the badge gives nothing itself, with
/// somebody logged in and with nobody, and the question it raises is
/// armed as any: not answered by the click that raised it or one right
/// after, and a second click on the badge is no second question and no
/// answer. A no given there is kept and tells the page nothing, for the
/// page had nothing and waited for nothing.
#[test]
fn review_0069_the_badge_asks_and_its_question_is_armed() {
    let dir = scratch("badge");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    // With nobody logged in: the question is whether to log in, and a
    // no there is kept as any no.
    let first = shell.open_tab_loaded(page_at("annan.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.frame();
    let badge = shell.layout().badges[0].1;
    click_at(&mut shell, badge);
    pump(&mut shell);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("annan.example") && q.contains("inte inloggad")));
    shell.frame();
    assert!(shell.layout().panel.is_none(), "no login opens by itself");
    answer(&mut shell, false);
    let mut seen_first = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, first, &mut seen_first), [returned(E_DENIED)]);
    assert_eq!(shell.tab_badges(first), [("identity", false)]);

    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.frame();
    let badge = shell.layout().badges[0].1;
    click_at(&mut shell, badge);
    pump(&mut shell);
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    let question = shell.question().expect("the badge puts the question");
    assert!(question.contains("spel.example") && question.contains("ada"));
    shell.frame();
    let allow = shell.layout().allow.unwrap();
    click_at(&mut shell, allow);
    click_at(&mut shell, badge);
    pump(&mut shell);
    assert_eq!(shell.question().as_deref(), Some(question.as_str()));
    assert_eq!(shell.tab_badges(tab), [("identity", false)]);
    answer(&mut shell, false);
    assert_eq!(shell.question(), None);
    let mut seen = 0;
    assert_eq!(said(&shell, tab, &mut seen), [] as [String; 0]);
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(E_DENIED)]);
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.6, SPEC-9.5.1: what the store of answers makes of a file
/// somebody wrote by hand. A yes about `identity` holds only with the
/// number of an account after it, and then for that account alone; a
/// line with a field too many, a no that names an account, and an
/// account's number after another capability are no lines at all. A no
/// is anybody's. Nothing in the file gives `identity` to a page at its
/// load.
#[test]
fn review_0069_a_file_of_answers_written_by_hand_gives_nothing_it_should_not() {
    let dir = scratch("hand");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("grants.txt");
    let (ada, bea) = ([0xADu8; 16], [0xBEu8; 16]);
    let ada_hex = "AD".repeat(16);
    let text = [
        "vy://a.example\tidentity\tallow".to_string(),
        "vy://b.example\tidentity\tallow\tada".to_string(),
        format!("vy://c.example\tidentity\tallow\t{ada_hex}\textra"),
        format!("vy://d.example\tidentity\tdeny\t{ada_hex}"),
        format!("vy://e.example\tclipboard\tallow\t{ada_hex}"),
        format!("vy://f.example\tidentity\tallow\t{ada_hex}"),
        "vy://g.example\tidentity\tdeny".to_string(),
        format!("vy://h.example\tidentity\tallow\t{}", "ad".repeat(17)),
        "vy://i.example\tidentity\tyes\t".to_string(),
    ]
    .join("\n");
    std::fs::write(&path, text).unwrap();
    let store = GrantStore::open(&path);
    for scope in ["a", "b", "c", "d", "h", "i"] {
        let scope = format!("vy://{scope}.example");
        for who in [Some(&ada), Some(&bea), None] {
            assert_eq!(store.identity(&scope, who), None, "{scope}");
        }
    }
    assert_eq!(store.decision("vy://e.example", "clipboard"), None);
    assert_eq!(store.identity("vy://f.example", Some(&ada)), Some(true));
    assert_eq!(store.identity("vy://f.example", Some(&bea)), None);
    assert_eq!(store.identity("vy://f.example", None), None);
    for who in [Some(&ada), Some(&bea), None] {
        assert_eq!(store.identity("vy://g.example", who), Some(false));
    }
    let verdicts = [("identity", vy_manifest::Grant::Ask)];
    for scope in ["f", "g"] {
        let at_load = store.resolve(&format!("vy://{scope}.example"), &verdicts);
        assert!(!at_load[0].granted && !at_load[0].ask);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 1. SPEC-G.2.5: "Ett lösenord skrivs aldrig i en sidas yta."
/// The login form lies over the page and takes the keys while one of
/// its fields has them. A click in the form that is not on a field (on
/// the word "Lösenord" above its field, say) takes the keys from the
/// form and the form stays open: what the user types next, looking at
/// the client's own form, goes to the page, key by key and as text.
#[test]
fn review_0069_nothing_typed_reaches_a_page_while_the_login_form_is_open() {
    let dir = scratch("typed");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.toggle_panel();
    shell.frame();
    let password = shell.layout().panel_parts.fields[2];
    click_at(&mut shell, password);
    type_text(&mut shell, "sju sjuka");
    // The word above the field, inside the form.
    click_at(
        &mut shell,
        Rect::new(password.x + 4.0, password.y - 10.0, 2.0, 2.0),
    );
    shell.frame();
    assert!(shell.layout().panel.is_some(), "the form is still open");
    type_text(&mut shell, " sjuksystrar");
    pump(&mut shell);
    let mut seen = 0;
    let told = said(&shell, tab, &mut seen);
    assert_eq!(
        told,
        [] as [String; 0],
        "the page was given keys and the text {:?}",
        told.iter()
            .filter_map(|l| l.strip_prefix('t'))
            .map(|t| String::from_utf8_lossy(&unhex(t)).into_owned())
            .collect::<String>()
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 2. The same, by the author's decision (the test
/// `spec_g_2_5_what_is_typed_in_the_panel_never_reaches_a_page` holds
/// it): a press in the page gives the page the keys back, and the form
/// stays open with what was typed in it. The form covers a corner of
/// the page; the page draws the rest, and may draw there what looks
/// like more of the form. One press there, and the rest of the
/// password is the page's.
#[test]
fn review_0069_a_press_in_the_page_does_not_leave_the_form_open_and_deaf() {
    let dir = scratch("deaf");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.toggle_panel();
    shell.frame();
    let password = shell.layout().panel_parts.fields[2];
    click_at(&mut shell, password);
    type_text(&mut shell, "sju sjuka");
    press_in_page(&mut shell);
    let mut seen = 0;
    said(&shell, tab, &mut seen);
    type_text(&mut shell, " sjuksystrar");
    pump(&mut shell);
    shell.frame();
    let open = shell.layout().panel.is_some();
    let told = said(&shell, tab, &mut seen);
    assert!(
        !open || told.is_empty(),
        "the form is open and the page was given {told:?}"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 3. SPEC-G.2.6: while a page has `identity` the client shows
/// it among what the page has been given, and the page is told with
/// `CAPABILITY` when it is granted and when it is taken back; the client,
/// not the page, shows it for each of them (granskning 0076, fynd 4). A yes is
/// the origin's, and only the tab where it was given is told and shows
/// it. Another tab of the origin that was open already gets its
/// assertions from then on, at a press and with no question, while its
/// badge says that the page has nothing; and when the yes is taken back
/// in one tab, the other's badge goes on saying that it has it.
#[test]
fn review_0069_every_tab_of_the_origin_is_told_and_shows_what_it_has() {
    let dir = scratch("tabs");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    register(&mut shell, "ada");
    let first = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let second = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let (mut seen_first, mut seen_second) = (0, 0);
    show(&mut shell, first);
    press_in_page(&mut shell);
    answer(&mut shell, true);
    said_with(&mut shell, first, &mut seen_first, 'v');
    assert_eq!(shell.tab_badges(first), [("identity", true)]);

    // The other tab: its page gets an assertion at its next press, and
    // nobody is asked.
    show(&mut shell, second);
    press_in_page(&mut shell);
    let lines = said_with(&mut shell, second, &mut seen_second, 'a');
    assert_eq!(shell.question(), None);
    let got = lines.iter().any(|l| l.starts_with('v'));
    let told = lines.contains(&two('c', 7, 1));
    let shown = shell.tab_badges(second) == [("identity", true)];
    assert!(
        got == told && got == shown,
        "the page got an assertion: {got}; was told CAPABILITY 7: {told}; its badge says so: {shown}"
    );

    // Taken back in the first tab: the second has it no more, is told
    // and shows it.
    show(&mut shell, first);
    shell.frame();
    let badge = shell.layout().badges[0].1;
    click_at(&mut shell, badge);
    pump(&mut shell);
    assert_eq!(shell.tab_badges(first), [("identity", false)]);
    assert_eq!(shell.tab_badges(second), [("identity", false)]);
    assert!(said(&shell, second, &mut seen_second).contains(&two('c', 7, 0)));
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 4. The login form opens with the ID service filled in: the
/// one used last in this run, else the host of the page that is shown,
/// whatever page that is and whether it asked or not. The user who
/// opens the form from the client's own button and types a name and a
/// password has sent a login to the site in front of them: the
/// password's key is worked out at the cost that site names, and the
/// site is handed a signature made with it, which is what it takes to
/// try passwords against at leisure.
#[test]
fn review_0069_the_login_form_names_no_service_the_user_did_not_choose() {
    let dir = scratch("service");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    // The client's own button; the page has asked for nothing.
    shell.toggle_panel();
    shell.frame();
    assert!(shell.layout().panel.is_some());
    shell.text_input("ada");
    shell.key(key::TAB, true, 0, false);
    shell.text_input(PASSWORD);
    shell.key(key::ENTER, true, 0, false);
    until(&mut shell, "the form to say something", |s| {
        s.panel_note().is_none_or(|n| !n.is_empty())
    });
    pump(&mut shell);
    let reached = net.reached.lock().unwrap().clone();
    assert_eq!(
        reached,
        [] as [String; 0],
        "a login went to a service the user never named"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 5. SPEC-G.2.1: the question shows which site asks. The
/// wordings that name the site are the two longest; a site with a long
/// name gets the third, which does not, and the address field, which is
/// to say it instead, draws the address from its start and cuts what
/// does not fit: the end of the name, which is the part that says whose
/// the site is.
#[test]
fn review_0069_the_question_says_who_asks_whatever_the_length_of_its_name() {
    let dir = scratch("long");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    register(&mut shell, "ada");
    let host = format!("spel.example.{}.annan.test", "a".repeat(56));
    assert!(host.len() < 100, "a name a quarter as long as one may be");
    shell.open_tab_loaded(page_at(&host));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    assert!(shell.question().is_some());
    shell.frame();
    let layout = shell.layout().clone();

    let mut text = vy_render::TextEngine::new();
    let styles = Styles::register(&mut text);
    let ask = Ask::Identity {
        host: &host,
        name: "ada",
        service: HOST,
        unconfirmed: false,
    };
    let (list, _, _) = draw_dialog(&mut text, &styles, &ask, layout.dialog.unwrap().w);
    let asked = vy_dl::decode(&list)
        .unwrap()
        .iter()
        .find_map(|op| match op {
            vy_dl::Op::Text { text, .. } => Some(String::from_utf8_lossy(text).into_owned()),
            _ => None,
        })
        .unwrap();
    // What of the address has room in the field, were nothing else in it.
    let address = format!("vy://{host}/");
    let fits = (1..=address.len())
        .rev()
        .find(|n| {
            text.measure(styles.address(), 0.0, &address[..*n])
                .is_ok_and(|m| m.w <= layout.address.w)
        })
        .unwrap_or(0);
    assert!(
        asked.contains("annan.test") || address[..fits].contains("annan.test"),
        "the question reads {asked:?} and the address field shows at most {:?}",
        &address[..fits]
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 6. SPEC-G.2.1: a page that has not been told yes sees the
/// same of somebody with an identity and of somebody without. The
/// client's panel lies over the page, and the page is told when the
/// pointer leaves its area for it and where it comes back. The panel is
/// 268 pixels high with the login form and 122 with who is logged in: a
/// page that watches its pointer while the user looks at the panel
/// learns which, and nobody has been asked anything.
#[test]
fn review_0069_the_panel_tells_a_page_nothing_of_who_is_logged_in() {
    let seen_by_the_page = |logged_in: bool| {
        let dir = scratch(if logged_in { "seen-in" } else { "seen-out" });
        let net = Net::new();
        let mut shell = shell_over(&net, &dir);
        if logged_in {
            register(&mut shell, "ada");
        }
        let tab = shell.open_tab_loaded(page_at("spel.example"));
        settle(&mut shell, 1, TIMEOUT).unwrap();
        shell.toggle_panel();
        shell.frame();
        let layout = shell.layout().clone();
        let panel = layout.panel.expect("the panel");
        // Down through where the panel lies, and on below it.
        let mut y = layout.page.y + 4.0;
        while y < layout.page.y + 400.0 {
            shell.pointer_move(panel.x + 20.0, y);
            y += 8.0;
        }
        pump(&mut shell);
        let moves: Vec<String> = shell
            .tab_logs(tab)
            .iter()
            .filter_map(|l| l.strip_prefix("[module info] ").map(str::to_string))
            .filter(|l| l.starts_with('m') || l.starts_with('l'))
            .collect();
        shell.shutdown();
        let _ = std::fs::remove_dir_all(&dir);
        moves
    };
    // Changed by the author after review 0070 (finding 9): the panel
    // lies over the shell's own rows and no longer over the page, so the
    // pointer never leaves the page for it. The test held that it did.
    let (nobody, somebody) = (seen_by_the_page(false), seen_by_the_page(true));
    assert!(!nobody.is_empty(), "the page sees the pointer move");
    assert!(
        nobody == somebody,
        "with nobody logged in the page saw {} moves of the pointer, with somebody {}",
        nobody.len(),
        somebody.len()
    );
}

/// Finding 12. SPEC-G.2.5: every key is the form's while one of its
/// fields has the keys, "the releases too: nothing of a password
/// reaches a page" (`Shell::key`). When the form closes with a key
/// still down (Escape pressed a moment before the last letter is let
/// up, or the button pressed with the pointer), that key's release goes
/// to the page: the code of the last key of what was typed, to a page
/// that never saw it go down.
#[test]
fn review_0069_a_key_let_up_after_the_form_closed_is_not_the_pages() {
    let dir = scratch("up");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    shell.toggle_panel();
    shell.frame();
    let password = shell.layout().panel_parts.fields[2];
    click_at(&mut shell, password);
    type_text(&mut shell, "sju sjuka sjuksystra");
    // The last letter goes down, Escape closes the form, the letter
    // comes up.
    shell.key(0x15, true, 0, false);
    shell.text_input("r");
    shell.key(key::ESCAPE, true, 0, false);
    shell.frame();
    assert!(shell.layout().panel.is_none(), "the form is closed");
    shell.key(0x15, false, 0, false);
    shell.key(key::ESCAPE, false, 0, false);
    pump(&mut shell);
    let mut seen = 0;
    let told = said(&shell, tab, &mut seen);
    assert!(
        !told.contains(&"u15".to_string()),
        "the page was told of the key that came up: {told:?}"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 13. SPEC-G.2.3: what waits goes with its page. A page that
/// is left or loaded again takes its question with it; a page whose
/// process is gone (it crashed, or was made to) does not: the client
/// goes on asking whether the site may know who the user is, over a
/// page that is no longer there, and keeps the answer.
#[test]
fn review_0069_no_question_outlives_the_page_that_asked() {
    let dir = scratch("gone");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    assert!(shell.question().is_some());
    let generation = shell.tab_generation(tab);
    shell.handle(Incoming::Tab(
        tab,
        generation,
        Inbound::Gone { error: None },
    ));
    shell.drain();
    assert!(shell.tab_status(tab).starts_with("gone"));
    assert_eq!(shell.question(), None, "asked for a page that is gone");
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 14. SPEC-G.2.6: at the badge the user can change a no that
/// was kept, "och klienten ställer då frågan igen", and SPEC-G.2.1: the
/// question can be answered "med att användaren loggar in och sedan får
/// frågan". With nobody logged in the badge asks whether to log in; the
/// user logs in, and the question about the page never comes: the no
/// that was kept answers in its place, and the badge has to be clicked
/// a second time.
#[test]
fn review_0069_a_login_from_the_badge_over_a_no_is_followed_by_the_question() {
    let dir = scratch("badge-login");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    press_in_page(&mut shell);
    answer(&mut shell, false);
    let mut seen = 0;
    assert_eq!(
        said(&shell, tab, &mut seen),
        [returned(1), two('a', 1, E_DENIED)]
    );
    // The user thinks again: the badge, "Logga in", and an account.
    shell.frame();
    let badge = shell.layout().badges[0].1;
    click_at(&mut shell, badge);
    pump(&mut shell);
    assert!(shell
        .question()
        .is_some_and(|q| q.contains("inte inloggad")));
    answer(&mut shell, true);
    shell.frame();
    let parts = shell.layout().panel_parts;
    click_at(&mut shell, parts.fields[0]);
    shell.key(vy_shell::shell::hid::A, true, vy_abi::modifier::CTRL, false);
    shell.text_input(HOST);
    shell.key(key::TAB, true, 0, false);
    shell.text_input("ada");
    shell.key(key::TAB, true, 0, false);
    shell.text_input(PASSWORD);
    click_at(&mut shell, parts.register);
    until(&mut shell, "the new account", |s| s.who().is_some());
    pump(&mut shell);
    let question = shell.question();
    assert!(
        question
            .as_deref()
            .is_some_and(|q| q.contains("spel.example") && q.contains("ada")),
        "logged in from the question the badge raised, and then asked: {question:?}"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Finding 10. SPEC-G.2.5 puts the question "i klientens egen yta
/// (SPEC-9.6.1), som sidan inte kan rita över", and the guide says it
/// stands "under adressfältet, där en sida inte kan rita". The question
/// lies over the top of the page's own area and so does the login form:
/// a page cannot draw over them while they are there, and can draw the
/// same thing in the same place when they are not. Here the page paints
/// the question's ground where the question stands, and nothing is
/// asked.
#[test]
fn review_0069_where_the_question_stands_is_not_the_pages_to_paint() {
    let dir = scratch("paint");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    pump(&mut shell);
    assert_eq!(shell.question(), None, "nothing is asked");
    let before = shell.frame().clone();
    // Where the question stands when one is asked.
    press_in_page(&mut shell);
    shell.frame();
    let dialog = shell.layout().dialog.expect("the question");
    let painted = before
        .pixel(
            (dialog.x + dialog.w / 2.0) as u32,
            (dialog.y + dialog.h / 2.0) as u32,
        )
        .unwrap();
    assert_ne!(
        painted, QUESTION_GROUND,
        "the page painted the ground of the client's question where the question stands"
    );
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// SPEC-G.2.5 (granskning 0076, fynd 4): the main process counts a
/// page's requests itself and answers `E_DENIED` to the one that is over
/// 30 in a minute, whatever the tab process says; a minute later the
/// page may ask again.
#[test]
fn review_0076_the_main_process_denies_the_thirty_first_in_a_minute() {
    let dir = scratch("thirty");
    let net = Net::new();
    let mut shell = shell_over(&net, &dir);
    register(&mut shell, "ada");
    let tab = shell.open_tab_loaded(page_at("spel.example"));
    settle(&mut shell, 1, TIMEOUT).unwrap();
    let generation = shell.tab_generation(tab);
    let mut seen = 0;
    press_in_page(&mut shell);
    assert_eq!(said(&shell, tab, &mut seen), [returned(1)]);
    answer(&mut shell, true);
    let by_main = |shell: &Shell| {
        shell
            .tab_logs(tab)
            .iter()
            .filter(|l| l.contains("decided by the main process"))
            .count()
    };
    // The first was one; with the yes given the rest are signed, one
    // after the other.
    for id in 2..=30 {
        forge(&mut shell, tab, generation, id, QUESTION);
    }
    assert_eq!(by_main(&shell), 0, "thirty in a minute are the page's");
    forge(&mut shell, tab, generation, 31, QUESTION);
    assert_eq!(by_main(&shell), 1, "the thirty-first is denied");
    shell.advance_clock(60_000);
    forge(&mut shell, tab, generation, 32, QUESTION);
    assert_eq!(by_main(&shell), 1, "a minute later the page may ask");
    shell.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
