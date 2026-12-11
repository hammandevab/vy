//! Review 0076 (docs/reviews/0076-frysning-1.4.md): the freeze of ABI
//! 1.4, appendix G read as it will be frozen against the code that
//! implements it, and the machinery that holds the freeze.
//!
//! A test that is ignored is red on the branch and names its finding; it
//! asks for the right behaviour, and turns green when the finding is
//! fixed. The others hold, and are the evidence for what the review page
//! says.

use std::fs;
use std::path::{Path, PathBuf};
use vy_abi::{err, event, key};
use vy_runtime::{ClockSource, IdGrant, LogSource, Options, Runtime};

use crate::conformance::CaseIdentity;
use crate::{render, Persona, RenderRequest, ScriptedEvent, Step, Who};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The one numbered sentence of appendix G with the id `id`.
fn sentence(id: &str) -> String {
    let spec = fs::read_to_string(root().join("SPEC.md")).unwrap();
    let head = format!("- **[{id}]** ");
    spec.lines()
        .find(|l| l.starts_with(&head))
        .unwrap_or_else(|| panic!("{id} is not in SPEC.md"))
        .to_string()
}

/// A page that asks for the mouse lock at every `POINTER_DOWN`, logs
/// "tab" for a `KEY_DOWN` of Tab and "key" for any other, and calls
/// `id_sign` with the 24 bytes at 16 at event 200, returning what it
/// returned.
fn lock_and_ask_page() -> Vec<u8> {
    wat::parse_str(
        r#"(module
            (import "vy" "log" (func $log (param i32 i32 i32) (result i32)))
            (import "vy" "id_sign" (func $sign (param i32 i32) (result i32)))
            (import "vy" "pointer_lock" (func $lock (param i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 16) "question-from-the-server")
            (data (i32.const 48) "tabkey")
            (func (export "vy_init") (param i32 i32 i32 f32) (result i32) i32.const 0)
            (func (export "vy_frame") (param i32) (result i32) i32.const 0)
            (func (export "vy_event") (param $k i32) (param $a i32) (param i32 i32 i32) (result i32)
                (if (i32.eq (local.get $k) (i32.const 200)) (then
                    (return (call $sign (i32.const 16) (i32.const 24)))))
                (if (i32.eq (local.get $k) (i32.const 2)) (then
                    (drop (call $lock (i32.const 1)))))
                (if (i32.eq (local.get $k) (i32.const 5)) (then
                    (if (i32.eq (local.get $a) (i32.const 0x2B))
                        (then (drop (call $log (i32.const 1) (i32.const 48) (i32.const 3))))
                        (else (drop (call $log (i32.const 1) (i32.const 51) (i32.const 3)))))))
                i32.const 0)
            (func (export "vy_resize") (param i32 i32 f32))
            (func (export "vy_suspend") (result i32) i32.const 0)
            (func (export "vy_alloc") (param i32) (result i32) i32.const 32768))"#,
    )
    .unwrap()
}

/// Fynd 1. SPEC-G.2.2 says what a press is: "ett `POINTER_DOWN` eller ett
/// `KEY_DOWN` som inte är en upprepning, levererat till instansen som den
/// händelsen: Tab, som värden konsumerar (SPEC-10.3.1), är inget tryck".
/// Under the mouse lock the host does not consume Tab: it is delivered to
/// the page as `KEY_DOWN` (SPEC-E.2.6). By the first half of the sentence
/// that is a press; by the second it is not. The runtime, and the
/// window process in `Shell::send_page_event`, say it is not. This test
/// holds what the code does today; the text has to say the same, or the
/// code has to change, before the sentence is frozen.
#[test]
fn review_0076_a_tab_under_the_lock_reaches_the_page_and_is_no_press() {
    let wasm = lock_and_ask_page();
    let options = Options {
        identity: IdGrant::Ask,
        clock: ClockSource::External,
        ..Options::default()
    };
    let mut rt = Runtime::load(&wasm, &vy_runtime::sha256(&wasm), options).unwrap();
    rt.set_clock_ms(1);
    rt.init(640, 480, 1.0).unwrap();
    let ask = |rt: &mut Runtime| {
        rt.event(200, 0, 0, 0, 0).unwrap();
        rt.last_event_result()
    };
    let module_logs = |rt: &Runtime| -> Vec<String> {
        rt.logs()
            .iter()
            .filter(|l| l.source == LogSource::Module)
            .map(|l| l.message.clone())
            .collect()
    };

    // A click locks the mouse, as a game does.
    rt.event(event::POINTER_DOWN, 10, 10, 1, 0).unwrap();
    assert_eq!(rt.take_lock_requests(), [true]);
    rt.event(event::POINTER_LOCK, 1, 0, 0, 0).unwrap();
    assert!(rt.locked());

    // Two seconds on, the click is no press any more.
    rt.set_clock_ms(2_001);
    assert_eq!(ask(&mut rt), err::E_GESTURE);

    // Tab, under the lock: the page is given it as KEY_DOWN (SPEC-E.2.6)...
    rt.set_clock_ms(2_002);
    rt.event(event::KEY_DOWN, key::TAB, 0, 0, 0).unwrap();
    assert_eq!(
        module_logs(&rt),
        ["tab"],
        "delivered to the page as KEY_DOWN"
    );
    // ...and it is no press for identity.
    assert_eq!(ask(&mut rt), err::E_GESTURE, "a Tab the page got");
    assert!(rt.take_id_requests().is_empty());

    // Any other key under the lock is one.
    rt.event(event::KEY_DOWN, 0x04, 0, 0, 0).unwrap();
    assert_eq!(module_logs(&rt), ["tab", "key"]);
    assert_eq!(ask(&mut rt), 1, "the A that followed it");
}

/// The case of `conformance/cases.toml` named `intyg-800x600@1-ja`, with
/// its certificate at level `level`.
fn ada(level: u8) -> Persona {
    let case = CaseIdentity {
        name: "ada".into(),
        account: vy_id::from_hex("0123456789abcdef0123456789abcdef").unwrap(),
        key: [0x11; 32],
        service: "id.exempel.test".into(),
        service_key: [0x22; 32],
        issued: 1_800_000_000,
        expires: 1_800_086_400,
        level: 1,
        origin: "vy://exempel.test".into(),
        yes: true,
    };
    let persona = case.persona().unwrap();
    if level == vy_id::level::PASSWORD {
        return persona;
    }
    let mut said = persona.identity.who();
    said.level = level;
    let identity = vy_id::client::Identity::told(said, case.key, &case.service_key).unwrap();
    Persona {
        identity,
        origin: case.origin,
        yes: true,
    }
}

/// Fynd 2. SPEC-G.2.8 lists what a case may say of the identity ("kontots
/// namn och nummer, identitetens nyckel, certifikatets tider, tjänstens
/// värd och nyckel") and promises that the same case gives the same
/// assertion, byte for byte. The certificate in every assertion also has
/// a level (SPEC-G.2.4), which the list leaves out: `vy-cli` puts 1 there
/// (`CaseIdentity::persona`), and the case format has no word for it. Two
/// clients that both follow the appendix can give different assertions
/// for the same case, and Intyg, the reference page, shows the level: the
/// golden tree of `intyg-800x600@1-ja` holds "namn och lösenord", which a
/// client that chose another level fails.
///
/// Rättat (byggagenten, `spec: bilaga G efter granskning 0076`): the
/// sentence names the level, 1 when a case says none, and the case format
/// has `level`. The test now holds that.
#[test]
fn review_0076_the_level_is_in_the_assertion_and_a_case_says_it() {
    // The text and the case format name the level.
    let g_2_8 = sentence("SPEC-G.2.8");
    assert!(
        g_2_8.contains("certifikatets tider och nivå, 1 när fallet inte anger någon"),
        "{g_2_8}"
    );
    let cases = fs::read_to_string(root().join("conformance/cases.toml")).unwrap();
    let format: String = cases
        .lines()
        .skip_while(|l| !l.starts_with("# `identity = {"))
        .take_while(|l| l.starts_with('#'))
        .collect();
    assert!(format.contains("`level`"), "{format}");

    // The assertion has it: the same case at another level is other bytes.
    let one = ada(vy_id::level::PASSWORD);
    let two = ada(2);
    let question = b"question-from-the-server";
    let a1 = one.identity.assert(&one.origin, question).unwrap();
    let a2 = two.identity.assert(&two.origin, question).unwrap();
    assert_eq!((a1.len(), &a1[..4]), (a2.len(), &b"VYA1"[..]));
    assert_ne!(a1, a2, "the level is signed into the assertion");

    // And the reference page shows it.
    let path = root().join("target/wasm/intyg.wasm");
    let wasm = fs::read(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (tools/build_modules.sh intyg)", path.display()));
    let tree = |persona: &Persona| -> String {
        let events: Vec<Step> = vec![Step::from(ScriptedEvent::PointerDown {
            x: 140.0,
            y: 187.0,
            button: 1,
            modifiers: 0,
        })];
        let mut req = RenderRequest::new(&wasm, 800, 600);
        req.frames = 2;
        req.events = &events;
        req.identity = Who::Is(persona);
        render(&req).unwrap().semantic_json
    };
    let golden = fs::read_to_string(root().join("conformance/semantic/intyg-ja.json")).unwrap();
    assert!(golden.contains("Styrkt med: namn och lösenord"));
    assert!(tree(&one).contains("Styrkt med: namn och lösenord"));
    assert!(tree(&two).contains("Styrkt med: nivå 2"));
}

/// Fynd 3. The public server is built from `main` (Railway deploys every
/// push, `.github/workflows/ci.yml`, job `server`), and
/// `tools/publish_site.sh` puts on it the pages of every ABI it counts as
/// released. The branch counts 1.4 as released "since v0.7.0", but the
/// workspace is still 0.6.1: no client with 1.4 is out, and a 0.6 client
/// reads Intyg's manifest, which asks for `identity`, as invalid
/// (SPEC-4.3.3: a capability it does not know), so not even the page's
/// fallback is shown. With 1.3 the freeze and `release: v0.6.0` came in
/// the same pull request. Green once the site's ABIs have had their
/// release in this tree, as after the `release: v0.7.0` commit.
#[test]
fn review_0076_the_site_holds_only_what_a_release_in_this_tree_has() {
    let version = |text: &str| -> (u32, u32, u32) {
        let mut parts = text.split('.').map(|p| p.parse::<u32>().unwrap());
        (
            parts.next().unwrap(),
            parts.next().unwrap(),
            parts.next().unwrap(),
        )
    };
    let cargo = fs::read_to_string(root().join("Cargo.toml")).unwrap();
    let workspace = cargo
        .lines()
        .skip_while(|l| l.trim() != "[workspace.package]")
        .find_map(|l| l.strip_prefix("version = \""))
        .and_then(|v| v.strip_suffix('"'))
        .expect("[workspace.package] version");
    let script = fs::read_to_string(root().join("tools/publish_site.sh")).unwrap();
    let released = script
        .lines()
        .find_map(|l| l.strip_prefix("released=\""))
        .and_then(|l| l.strip_suffix('"'))
        .expect("the script's released ABIs");
    let spec = fs::read_to_string(root().join("SPEC.md")).unwrap();
    let status = spec.lines().find(|l| l.starts_with("Version ")).unwrap();
    for abi in released.split_whitespace().filter(|a| *a != "1.0") {
        let frozen = format!("ABI {abi} fryst sedan v");
        let since = status
            .split(&frozen)
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or_else(|| panic!("the status line does not say when {abi} was frozen"));
        assert!(
            version(since) <= version(workspace),
            "the site publishes pages for ABI {abi}, which comes with v{since}, but the \
             workspace is {workspace}: no client with it is released"
        );
    }
}
