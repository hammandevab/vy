//! Bilaga K, ABI 1.8 (sealed text, docs/brev/bilaga-K-forslag.md, steg 2 in
//! docs/brev/README.md), against the conformance cases of the sealed page
//! `modules/brev`: `brev2-800x600@1-samtal` and `brev2-800x600@1-skriv`, run
//! headless as the suite runs them (SPEC-K.2.15). What is still ignored here
//! is the backlog: each moves to the crate that builds what it holds, and
//! loses its `#[ignore]`, as that part is built; none is taken away
//! (CLAUDE.md).

use crate::conformance::{self, Case, CasePackage};
use crate::{render_watching, RenderOutput, RenderRequest, ScriptedEvent, Step};
use std::path::{Path, PathBuf};
use vy_dl::Op;

/// Bosse's letter in the cases' queue: the text
/// `spec_j_2_10_the_brev_cases_hold_what_their_seed_makes` seals.
const BOSSE: &str = "Hej Ada! Det här är mitt första brev genom reläet.";
/// The page's accent, which it draws the focus in (`modules/brev`).
const ACCENT: u32 = 0x1F5C_4AFF;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn case(name: &str) -> Case {
    conformance::load_cases(&root())
        .unwrap()
        .into_iter()
        .find(|c| c.name == name)
        .unwrap()
}

/// A case run headless as the suite runs it, `watch` shown the instance
/// after every frame.
fn run(case: &Case, watch: &mut dyn FnMut(&vy_runtime::Runtime)) -> RenderOutput {
    let CasePackage {
        wasm,
        manifest,
        resources,
    } = conformance::load_case_package(&root(), case).unwrap();
    let net_origins = manifest
        .capabilities
        .net
        .as_ref()
        .map(|n| n.origins.clone())
        .unwrap_or_default();
    let persona = case
        .identity
        .as_ref()
        .map(conformance::CaseIdentity::persona)
        .transpose()
        .unwrap();
    let req = RenderRequest {
        wasm: &wasm,
        width: case.width,
        height: case.height,
        scale: case.scale,
        frames: case.frames,
        abi_minor: manifest.abi.minor,
        memory_max_pages: manifest.memory_max,
        capabilities: case.capabilities,
        resources: &resources,
        events: &case.events,
        fetch: &case.fetch,
        state: &case.state,
        net_origins: &net_origins,
        storage_quota_bytes: vy_runtime::DEFAULT_STORAGE_QUOTA_BYTES,
        clipboard: Some(&[]),
        identity: conformance::who(&manifest.capabilities, persona.as_ref()),
        messaging: conformance::letters(
            &manifest.capabilities,
            persona.as_ref(),
            case.messaging.as_ref(),
        ),
    };
    render_watching(&req, watch).unwrap()
}

/// Every text of a case: Bosse's letter and what the case types.
fn texts_of(case: &Case) -> Vec<String> {
    let mut texts = vec![BOSSE.to_string()];
    for step in &case.events {
        if let ScriptedEvent::TextInput(text) = &step.event {
            texts.push(text.clone());
        }
    }
    texts
}

/// Whether `needle` is anywhere in `hay`.
fn holds(hay: &[u8], needle: &[u8]) -> bool {
    let mut at = 0;
    while let Some(p) = hay[at..].iter().position(|b| *b == needle[0]) {
        let start = at + p;
        if hay[start..].starts_with(needle) {
            return true;
        }
        at = start + 1;
    }
    false
}

fn step(event: ScriptedEvent) -> Step {
    Step {
        event,
        after_frames: None,
    }
}

fn ops(out: &RenderOutput) -> Vec<Op> {
    vy_dl::decode(&out.display_list).unwrap()
}

/// SPEC-K.2.13 (hotanalysen, punkt 1): after every frame of a case with
/// three letters and a compose box with a draft, no piece of eight bytes
/// of any of the texts or of the draft is in the module's memory. They
/// are in the client: in the tree it gives the system. (That no message
/// to a tab process carries one is the window's, in `vy-shell`.)
#[test]
fn spec_k_2_13_sealed_text_never_enters_module_memory() {
    let case = case("brev2-800x600@1-skriv");
    let texts = texts_of(&case);
    assert_eq!(texts.len(), 4, "three letters and a draft");
    // Every piece of eight bytes, eight apart: any run of fifteen bytes of
    // a text holds one of them. A piece the module carries itself, in its
    // own strings ("ett första brev från …"), tells nothing and is left out.
    let wasm = conformance::load_case_package(&root(), &case).unwrap().wasm;
    let all: Vec<&[u8]> = texts
        .iter()
        .flat_map(|t| t.as_bytes().chunks_exact(8))
        .collect();
    let pieces: Vec<&[u8]> = all.iter().copied().filter(|p| !holds(&wasm, p)).collect();
    assert!(
        pieces.len() + 4 >= all.len(),
        "{} of {}",
        pieces.len(),
        all.len()
    );
    let mut frames = 0;
    let mut found = Vec::new();
    let out = run(&case, &mut |rt| {
        frames += 1;
        let memory = rt.memory();
        assert!(!memory.is_empty());
        for piece in &pieces {
            if holds(memory, piece) {
                found.push((frames, String::from_utf8_lossy(piece).into_owned()));
            }
        }
    });
    assert!(found.is_empty(), "in the module's memory: {found:?}");
    assert!(frames > 10, "{frames} frames");
    for t in &texts {
        assert!(out.semantic_json.contains(t.as_str()), "{t}");
    }
}

/// SPEC-K.2.15: a case without a user answers sealed text with its
/// identity, answers and seed, and lays out with the reference's shaping:
/// the same case gives the same handles, heights and list, the same
/// pixels and the same tree, run after run. The handles are numbered in
/// the order the answers that bear them were laid: Bosse's letter 1, the
/// talk 2, Ada's letter 3 (SPEC-K.2.2).
#[test]
fn spec_k_2_15_a_case_answers_sealed_text() {
    let case = case("brev2-800x600@1-samtal");
    let a = run(&case, &mut |_| {});
    let b = run(&case, &mut |_| {});
    assert_eq!(a.display_list, b.display_list);
    assert_eq!(a.semantic_json, b.semantic_json);
    assert!(a.image.data == b.image.data, "the same pixels");
    let letters: Vec<(u32, f32, f32)> = ops(&a)
        .iter()
        .filter_map(|op| match op {
            Op::Letter(l) => Some((l.letter, l.w, l.h)),
            _ => None,
        })
        .collect();
    assert_eq!(letters.len(), 2, "{letters:?}");
    assert_eq!((letters[0].0, letters[1].0), (1, 3));
    assert!(letters.iter().all(|l| l.1 == 320.0 && l.2 >= 20.0));
    let composes: Vec<u32> = ops(&a)
        .iter()
        .filter_map(|op| match op {
            Op::Compose(c) => Some(c.talk),
            _ => None,
        })
        .collect();
    assert_eq!(composes, [2]);
}

/// SPEC-K.3.2, headless: what the user writes in the compose box is drawn
/// again without calling the page. The same case with and without the
/// draft runs as many frames, each as costly, and gives the page's list
/// byte for byte; only the client's pixels differ.
#[test]
fn spec_k_3_2_typing_does_not_change_the_pages_frame_times() {
    let typed = case("brev2-800x600@1-skriv");
    let mut untyped = typed.clone();
    let last = untyped.events.pop().unwrap();
    assert!(matches!(last.event, ScriptedEvent::TextInput(_)));
    let a = run(&typed, &mut |_| {});
    let b = run(&untyped, &mut |_| {});
    assert_eq!(a.frames_run, b.frames_run);
    assert_eq!(a.frame_stats, b.frame_stats);
    assert_eq!(a.display_list, b.display_list);
    assert!(a.image.data != b.image.data, "the draft is drawn");
}

/// SPEC-K.4.1: while the node bound to the compose box has focus, keys
/// and text are the client's. Backspace four times and an exclamation
/// mark edit the draft in the client's box, the page is not called (its
/// list and frames are as before), and its tree has no draft.
#[test]
fn spec_k_4_1_the_compose_box_takes_the_keys() {
    let before = case("brev2-800x600@1-skriv");
    let mut edited = before.clone();
    for _ in 0..4 {
        edited.events.push(step(ScriptedEvent::KeyDown {
            code: 0x2A,
            modifiers: 0,
            repeat: false,
        }));
        edited.events.push(step(ScriptedEvent::KeyUp {
            code: 0x2A,
            modifiers: 0,
        }));
    }
    edited
        .events
        .push(step(ScriptedEvent::TextInput("!".to_string())));
    let a = run(&before, &mut |_| {});
    let b = run(&edited, &mut |_| {});
    assert_eq!(a.frames_run, b.frames_run);
    assert_eq!(a.display_list, b.display_list);
    assert!(b.semantic_json.contains("Ett utkast som bara Vy!"));
    for node in &b.semantic {
        assert!(!node.text.contains("utkast"), "{node:?}");
    }
}

/// SPEC-K.4.2: the page draws the focus around the client's box, as any
/// focus: in the case the composer has the focus, and the field's frame
/// is a rectangle of the accent, drawn before the box and around it.
#[test]
fn spec_k_4_2_the_page_draws_the_focus_ring() {
    let out = run(&case("brev2-800x600@1-skriv"), &mut |_| {});
    let ops = ops(&out);
    let at = ops
        .iter()
        .position(|op| matches!(op, Op::Compose(_)))
        .expect("the compose box");
    let Op::Compose(c) = &ops[at] else {
        unreachable!()
    };
    let ring = ops[..at].iter().rev().find_map(|op| match op {
        Op::Rect {
            x, y, w, h, color, ..
        } if *color == ACCENT => Some((*x, *y, *w, *h)),
        _ => None,
    });
    let (x, y, w, h) = ring.expect("a frame of the accent before the box");
    assert!(x < c.x && y < c.y && x + w > c.x + c.w && y + h > c.y + c.h);
}

/// SPEC-K.5.1, headless: the tree the client gives the system, which
/// `vy-cli --dump-semantic` writes, has each letter's text in the node
/// `sem_letter` bound and the draft in the compose box's node, each
/// marked sealed; the tree the page registered has none of them. (The
/// window's tree for AccessKit is `vy-shell`'s.)
#[test]
fn spec_k_5_1_the_exposed_tree_has_the_text_and_the_pages_tree_does_not() {
    let case = case("brev2-800x600@1-skriv");
    let out = run(&case, &mut |_| {});
    let texts = texts_of(&case);
    for (id, text) in [
        (-10000, &texts[0]),
        (-10001, &texts[1]),
        (-10002, &texts[2]),
        (-1003, &texts[3]),
    ] {
        let line = out
            .semantic_json
            .lines()
            .find(|l| l.contains(&format!("{{\"id\": {id},")))
            .unwrap_or_else(|| panic!("no node {id}"));
        assert!(line.contains(text.as_str()), "{line}");
        assert!(line.contains("\"sealed\": true"), "{line}");
    }
    for node in &out.semantic {
        for t in &texts {
            assert!(!node.text.contains(t.as_str()), "{node:?}");
        }
    }
}

/// SPEC-K.2.10: msg_forward needs a press and a yes in the client's row every time (vy-cli brev_shell_tests).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_2_10_forward_asks_in_the_clients_row_every_time() {
    unimplemented!("SPEC-K.2.10")
}

/// SPEC-K.4.3: the client draws a selection in a LETTER and copies it on Ctrl+C; the page never learns what is selected (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_k_4_3_a_selection_is_copied_by_the_client() {
    unimplemented!("SPEC-K.4.3")
}

/// SPEC-9.5.7: sealed text is per instance, never on disk and never in a devtools recording; sealed origins are kept beside the grants (vy-shell).
#[test]
#[ignore = "steg 2: bilaga K is being built"]
fn spec_9_5_7_sealed_text_is_never_on_disk() {
    unimplemented!("SPEC-9.5.7")
}
