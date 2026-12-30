//! Frames after input keep the 8 ms budget (SPEC-5.3.3): pages driven on
//! `vy-runtime` with the text that broke it, and with stored data that
//! broke it. Neither the SDK's mock (it counts no fuel) nor
//! `vy-publish build` (it sends no events and presets no storage) sees a
//! frame like these.
//!
//! The runtime reports fuel for frames only. `vy_init` and `vy_event` have
//! the hard limit of eight budgets and no other, so what these tests can
//! say of them is that they were not aborted.

use std::fs;
use std::path::{Path, PathBuf};
use vy_abi::{button, event as kind, modifier, role};
use vy_manifest::Draft;
use vy_runtime::{
    Capabilities, CompileCache, Options, Resource, Runtime, SemNode, Storage, FRAME_BUDGET_FUEL,
};

/// USB HID usage ids of the keys the fields take (SPEC-A.2.1).
mod key {
    pub const A: i32 = 0x04;
    pub const BACKSPACE: i32 = 0x2A;
    pub const HOME: i32 = 0x4A;
    pub const END: i32 = 0x4D;
    pub const DOWN: i32 = 0x51;
    pub const UP: i32 = 0x52;
    pub const Z: i32 = 0x1D;
    pub const D: i32 = 0x07;
    pub const SPACE: i32 = 0x2C;
    pub const ONE: i32 = 0x1E;
    pub const RIGHT: i32 = 0x4F;
    pub const ENTER: i32 = 0x28;
}

/// The compiled code of the modules these tests start, by name. A test
/// here starts a page hundreds of times; compiling it once and handing the
/// code to every later load, as the client's main process does for its
/// tab processes (SPEC-13.1.4), keeps the tests about frames.
fn compiled(name: &str) -> Option<Vec<u8>> {
    CODE.lock().unwrap().get(name).cloned()
}

static CODE: std::sync::Mutex<std::collections::BTreeMap<String, Vec<u8>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

/// A reference module running as its conformance cases run it: the
/// draft's memory cap, every capability the draft requests granted, the
/// headless clock.
struct Page {
    /// The module, and after [`Page::on`] the data it was started on.
    name: String,
    rt: Runtime,
    /// The window, logical pixels at scale 1.
    size: (u32, u32),
    /// Fuel of the costliest frame so far, and what led to it.
    worst: (u64, String),
    /// The largest share of the rasterizer's budget a frame took, of
    /// those [`Page::raster`] looked at.
    raster_worst: f64,
}

impl Page {
    fn load(name: &'static str, width: u32, height: u32) -> Self {
        Self::load_with(name, width, height, Storage::new())
            .unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    /// The page started on `storage`, as a visit after an earlier one that
    /// saved it (SPEC-5.2.9); `Err` when `vy_init` fails or is aborted.
    fn load_with(
        name: &'static str,
        width: u32,
        height: u32,
        storage: Storage,
    ) -> Result<Self, String> {
        let root = root();
        let path = root.join(format!("target/wasm/{name}.wasm"));
        let wasm = fs::read(&path)
            .unwrap_or_else(|e| panic!("{}: {e}\nrun tools/build_modules.sh", path.display()));
        let drafts = root.join("conformance/manifests");
        let draft = fs::read_to_string(drafts.join(format!("{name}.json"))).unwrap();
        let draft = Draft::from_json(&draft).unwrap();
        // The package's resources in the draft's order (SPEC-4.5.1), with
        // the sizes it gives them (SPEC-8.1.2): the sprite sheets of
        // `hoppsprite`.
        let resources = draft
            .resources
            .iter()
            .map(|r| Resource {
                bytes: fs::read(drafts.join(&r.path))
                    .unwrap_or_else(|e| panic!("{name}: {}: {e}", r.path)),
                pixels: Resource::declared(vy_manifest::mime_for_path(&r.path), r.w, r.h),
            })
            .collect();
        let granted = vy_abi::cap::NAMES
            .into_iter()
            .filter(|n| draft.capabilities.requests(n));
        let options = Options {
            abi_minor: draft.abi.minor,
            memory_max_pages: draft.memory_max,
            resources,
            capabilities: Capabilities::from_names(granted).unwrap(),
            clipboard: Some(Vec::new()),
            storage_quota_bytes: draft
                .capabilities
                .storage
                .as_ref()
                .map_or(vy_runtime::DEFAULT_STORAGE_QUOTA_BYTES, |s| {
                    u64::from(s.quota_kb) * 1024
                }),
            storage,
            compile_cache: CompileCache::Host {
                code: compiled(name),
            },
            ..Options::default()
        };
        let mut rt = Runtime::load(&wasm, &vy_runtime::sha256(&wasm), options).unwrap();
        if let Some(code) = rt.take_code() {
            CODE.lock().unwrap().insert(name.to_string(), code);
        }
        rt.init(width, height, 1.0)
            .map_err(|e| format!("vy_init at {width} x {height}: {e}"))?;
        let mut page = Self {
            name: name.to_string(),
            rt,
            size: (width, height),
            worst: (0, String::new()),
            raster_worst: 0.0,
        };
        page.frames("init");
        Ok(page)
    }

    /// The same page, named in every failure with what it was started on.
    fn on(mut self, case: &str) -> Self {
        self.name = format!("{} on {case}", self.name);
        self
    }

    /// Run the frames the page asks for (at most eight: some pages
    /// animate) and hold each to the budget; how many ran.
    fn frames(&mut self, after: &str) -> u32 {
        let mut ran = 0;
        while ran < 8 && self.one_frame(after) {
            ran += 1;
        }
        ran
    }

    /// Run one frame, if the page asks for one, and hold it to the
    /// budget; true when one ran.
    fn one_frame(&mut self, after: &str) -> bool {
        if !self.rt.wants_frame() {
            return false;
        }
        self.rt
            .frame()
            .unwrap_or_else(|e| panic!("{}: the frame after {after}: {e}", self.name));
        let fuel = self.rt.last_frame().fuel;
        if fuel > self.worst.0 {
            self.worst = (fuel, after.to_string());
        }
        assert!(
            fuel <= FRAME_BUDGET_FUEL,
            "{}: the frame after {after} used {fuel} fuel, over the budget of {FRAME_BUDGET_FUEL} (SPEC-5.3.3)",
            self.name
        );
        assert!(
            !self.rt.is_suspended(),
            "{}: suspended after {after}",
            self.name
        );
        true
    }

    fn event(&mut self, what: &str, kind: i32, a: i32, b: i32, c: i32, d: i32) {
        self.rt
            .event(kind, a, b, c, d)
            .unwrap_or_else(|e| panic!("{}: {what}: {e}", self.name));
        self.frames(what);
    }

    /// A primary click at (`x`, `y`), logical pixels.
    fn click(&mut self, x: f32, y: f32) {
        let (a, b) = ((x * 100.0).round() as i32, (y * 100.0).round() as i32);
        let what = format!("a press at {x}, {y}");
        self.event(&what, kind::POINTER_DOWN, a, b, button::PRIMARY, 0);
        self.event(&what, kind::POINTER_UP, a, b, button::PRIMARY, 0);
    }

    fn key(&mut self, code: i32, modifiers: i32) {
        let what = format!("key {code:#x} with modifiers {modifiers}");
        self.event(&what, kind::KEY_DOWN, code, modifiers, 0, 0);
        self.event(&what, kind::KEY_UP, code, modifiers, 0, 0);
    }

    fn text(&mut self, text: &str) {
        let what = format!("text_input of {} bytes", text.len());
        self.rt
            .text_input(text)
            .unwrap_or_else(|e| panic!("{}: {what}: {e}", self.name));
        self.frames(&what);
    }

    fn resize(&mut self, width: u32, height: u32) {
        let what = format!("a resize to {width} x {height}");
        self.rt
            .resize(width, height, 1.0)
            .unwrap_or_else(|e| panic!("{}: {what}: {e}", self.name));
        self.size = (width, height);
        self.frames(&what);
    }

    /// Rasterize the last frame as the client does and hold it to the
    /// rasterizer's budget, the other half of SPEC-5.3.3; the share of
    /// the budget it took.
    fn raster(&mut self, after: &str) -> f64 {
        let list = self.rt.display_list().to_vec();
        let (width, height) = self.size;
        let (text, images) = self.rt.raster_parts();
        let report = vy_render::render(&list, width, height, 1.0, text, images)
            .unwrap_or_else(|e| panic!("{}: the image after {after}: {e}", self.name))
            .report;
        assert!(
            !report.truncated,
            "{}: rasterizing the frame after {after} stopped at its budget of {} units (SPEC-5.3.3)",
            self.name,
            report.budget
        );
        let share = report.units as f64 / report.budget as f64;
        self.raster_worst = self.raster_worst.max(share);
        share
    }

    /// The largest `textbox` node of the last frame.
    fn largest_textbox(&self) -> SemNode {
        self.rt
            .semantic_tree()
            .iter()
            .filter(|n| n.role == role::TEXTBOX)
            .max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)))
            .unwrap_or_else(|| panic!("{}: no textbox node", self.name))
            .clone()
    }

    /// Click in the middle of the largest text field, which gives it the
    /// host's focus (SPEC-10.3.1).
    fn focus_largest_textbox(&mut self) -> i32 {
        let n = self.largest_textbox();
        self.click(n.x + n.w / 2.0, n.y + n.h / 2.0);
        assert_eq!(
            self.rt.focus(),
            Some(n.id),
            "{}: the field has focus",
            self.name
        );
        n.id
    }

    fn textbox(&self, id: i32) -> SemNode {
        self.rt
            .semantic_tree()
            .iter()
            .find(|n| n.id == id)
            .unwrap_or_else(|| panic!("{}: node {id} is gone", self.name))
            .clone()
    }

    /// Print the costliest frame (`cargo test -- --nocapture` shows it).
    fn report(&self, case: &str) {
        eprintln!(
            "{} {case}: costliest frame {} fuel ({:.2} ms), after {}",
            self.name,
            self.worst.0,
            self.worst.0 as f64 / vy_runtime::FUEL_PER_MS as f64,
            self.worst.1
        );
    }
}

/// Paste `text` into the largest text field of `widgets` (the multi-line
/// one), then resize twice, press and drag in the field and move the caret
/// through it: every frame within the budget.
fn widgets_with(text: &str, case: &str) {
    let mut page = Page::load("widgets", 800, 600);
    let id = page.focus_largest_textbox();
    page.text(text);
    let shown = page.textbox(id);
    assert_eq!(shown.text, text, "the field took the text");
    page.resize(1280, 800);
    page.resize(400, 700);
    // A press in the field finds the caret's line and offset, a drag
    // selects, and the keys move through the wrapped lines.
    let n = page.largest_textbox();
    page.click(n.x + n.w / 2.0, n.y + n.h / 2.0);
    let (x, y) = (
        ((n.x + n.w / 2.0) * 100.0) as i32,
        ((n.y + 30.0) * 100.0) as i32,
    );
    page.event("a press", kind::POINTER_DOWN, x, y, button::PRIMARY, 0);
    page.event(
        "a drag",
        kind::POINTER_MOVE,
        x + 4000,
        y + 4000,
        button::mask(button::PRIMARY),
        0,
    );
    page.event(
        "a release",
        kind::POINTER_UP,
        x + 4000,
        y + 4000,
        button::PRIMARY,
        0,
    );
    for code in [key::UP, key::DOWN, key::HOME, key::END] {
        page.key(code, 0);
    }
    page.key(key::HOME, modifier::CTRL);
    page.key(key::END, modifier::CTRL);
    page.text("!");
    page.key(key::BACKSPACE, 0);
    page.resize(800, 600);
    page.report(case);
}

/// SPEC-5.3.3, SPEC-6.4.3 (granskning 0010:1): a word of 4 096 bytes
/// without a space, pasted into a multi-line `ui::TextBox`, wraps within
/// the frame budget, also after the window changed size. Breaking it used
/// to measure the whole rest of the word for every line: 63.9 M fuel for
/// the frame after the paste.
#[test]
fn spec_5_3_3_long_word_in_a_multiline_field_keeps_the_budget() {
    widgets_with(&"W".repeat(4096), "4 096 x W");
}

/// SPEC-5.3.3, SPEC-6.4.3 (granskning 0010:1): the same for 1 024
/// characters of four bytes each (13.0 M before).
#[test]
fn spec_5_3_3_long_word_of_four_byte_characters_keeps_the_budget() {
    let text = "\u{10348}".repeat(1024);
    assert_eq!(text.len(), 4096);
    widgets_with(&text, "1 024 four-byte characters");
}

/// SPEC-5.3.3, SPEC-6.4.3 (granskning 0010:1, 0013): `skriv` takes 6 000
/// bytes; one unbroken word of that length in its editor, in the split
/// view, in the narrow view's editor and in its preview, at every size.
#[test]
fn spec_5_3_3_long_word_in_skriv_keeps_the_budget() {
    let mut page = Page::load("skriv", 800, 600);
    let id = page.focus_largest_textbox();
    page.key(key::A, modifier::CTRL);
    let word = "W".repeat(6000);
    page.text(&word);
    assert_eq!(
        page.textbox(id).text.len(),
        4096,
        "the node holds 4 KB of it"
    );
    page.resize(1280, 800);
    // Below 720 px the editor and the preview are behind tabs.
    page.resize(400, 700);
    page.key(key::HOME, modifier::CTRL);
    page.text("x");
    let tabs: Vec<SemNode> = page
        .rt
        .semantic_tree()
        .iter()
        .filter(|n| n.role == role::TAB)
        .cloned()
        .collect();
    assert_eq!(tabs.len(), 2, "Skriv and Läs");
    page.click(tabs[1].x + tabs[1].w / 2.0, tabs[1].y + tabs[1].h / 2.0);
    page.resize(360, 640);
    page.click(tabs[0].x + tabs[0].w / 2.0, tabs[0].y + tabs[0].h / 2.0);
    page.resize(800, 600);
    page.report("6 000 x W");
}

/// A storage holding `value` under `key`: what an earlier visit saved.
fn stored(key: &str, value: &[u8]) -> Storage {
    Storage::from([(key.as_bytes().to_vec(), value.to_vec())])
}

/// xorshift64*, as the headless host's `random`: the same blobs in every
/// run.
fn next(state: &mut u64) -> u64 {
    *state ^= *state >> 12;
    *state ^= *state << 25;
    *state ^= *state >> 27;
    state.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Texts within `skriv`'s 6 000 bytes that are as bad as Markdown gets for
/// a parser, a layout or a tree: one construct over and over, openers
/// that never close, and mixes of all the markup there is.
fn hostile_markdown() -> Vec<(String, String)> {
    let fill = |unit: &str| unit.repeat(6000 / unit.len());
    let mut texts: Vec<(String, String)> = [
        "W",
        "[",
        "]",
        "(",
        "[a](",
        "[a]",
        "[a](b)",
        "[a](b) ",
        "[[a](b)",
        "`",
        "`a",
        "`a` ",
        "*",
        "*a",
        "*a* ",
        "**",
        "**a",
        "**a** ",
        "***a*** ",
        "_",
        "_a",
        "_a_ ",
        "a_",
        "\\[",
        "\\",
        "a ",
        "å ",
        "\u{10348}",
        "\n",
        "a\n\n",
        "- a\n",
        "  - a\n",
        "1. a\n",
        "# a\n",
        "### \n",
        "---\n",
        "> a\n",
        ">\n",
        "```\n",
        "```\na\n```\n",
        "a\n```\n",
        "*a _b `c [d](e) **f\n",
        "- [a](b) `c` **d** *e*\n",
    ]
    .iter()
    .map(|unit| (format!("{unit:?} repeated"), fill(unit)))
    .collect();
    texts.push(("5 999 x [ and one ]".into(), "[".repeat(5999) + "]"));
    texts.push((
        "[ x 2 000, ]( x 1 000, no )".into(),
        "[".repeat(2000) + &"](".repeat(1000) + &"a".repeat(2000),
    ));
    texts.push((
        "one link with a 5 990-byte target".into(),
        format!("[a]({})", "b".repeat(5990)),
    ));
    texts.push((
        "one link with a 5 990-byte text".into(),
        format!("[{}](b)", "a".repeat(5990)),
    ));
    // Every piece of markup there is, in a fixed pseudo-random order.
    let alphabet: Vec<&str> = vec![
        "[", "]", "(", ")", "*", "**", "_", "`", "\\", "\n", "\n\n", "- ", "  - ", "1. ", "# ",
        "> ", "```\n", "---\n", " ", "a", "ord", "å", "W",
    ];
    let mut seed = 0x5EED_5EED_0000_0001u64;
    for n in 0..12 {
        let mut text = String::new();
        while text.len() < 5990 {
            text.push_str(alphabet[(next(&mut seed) % alphabet.len() as u64) as usize]);
        }
        texts.push((format!("mixed markup {n}"), text));
    }
    texts
}

/// Open `skriv` on `text` as its stored note at `width` × `height` and use
/// it: the narrow view's two tabs, Tab through the first links, the wheel
/// over the preview, a resize, a character typed first in the note (the
/// text is parsed, wrapped and saved again) and a reload on what that
/// saved.
fn skriv_on(case: &str, text: &[u8], width: u32, height: u32) -> (u64, String) {
    let fail = |e: String| -> Page { panic!("skriv on {case}: {e}") };
    let mut page = Page::load_with("skriv", width, height, stored("skriv", text))
        .unwrap_or_else(fail)
        .on(case);
    let tabs: Vec<SemNode> = page
        .rt
        .semantic_tree()
        .iter()
        .filter(|n| n.role == role::TAB)
        .cloned()
        .collect();
    for tab in tabs.iter().rev() {
        page.click(tab.x + tab.w / 2.0, tab.y + tab.h / 2.0);
    }
    for _ in 0..4 {
        page.key(vy_abi::key::TAB, 0);
    }
    let (x, y) = ((width as i32 - 60) * 100, (height as i32 / 2) * 100);
    page.event("a pointer move", kind::POINTER_MOVE, x, y, 0, 0);
    page.event("the wheel", kind::SCROLL, 0, 40_000, 0, 0);
    page.resize(width + 123, height - 77);
    if let Some(editor) = page
        .rt
        .semantic_tree()
        .iter()
        .find(|n| n.role == role::TEXTBOX)
        .cloned()
    {
        page.click(editor.x + editor.w / 2.0, editor.y + editor.h / 2.0);
        page.key(key::HOME, modifier::CTRL);
        page.key(key::BACKSPACE, 0);
        page.text("x");
    }
    // What the page saved now is what the next visit starts on.
    let saved = page.rt.take_storage();
    let mut again = Page::load_with("skriv", width, height, saved)
        .unwrap_or_else(fail)
        .on(case);
    again.resize(width, height + 50);
    if again.worst.0 > page.worst.0 {
        again.worst
    } else {
        page.worst
    }
}

/// SPEC-5.3.3, SPEC-5.2.9 (granskning 0013:1): `skriv` saves the note in
/// the event, before the frame that shows it, so a text it cannot show
/// within the budget stopped it at every reload. Whatever 6 000 bytes it
/// holds, the page starts on them and keeps every frame within the
/// budget, in the split view and behind the tabs: (a) a word without a
/// space (49.3 M and an aborted frame before, the SDK's wrapping), (b)
/// `[` after `[` (aborted: the parser looked for a `]` to the end of the
/// text for each), and every other construct of the Markdown it reads,
/// repeated to the limit.
#[test]
fn spec_5_3_3_skriv_starts_on_any_text_it_saved() {
    let mut worst = (0, String::new());
    for (case, text) in hostile_markdown() {
        for (width, height) in [(1024, 720), (400, 700)] {
            let (fuel, after) = skriv_on(&case, text.as_bytes(), width, height);
            if fuel > worst.0 {
                worst = (fuel, format!("{case} at {width} x {height}, after {after}"));
            }
        }
    }
    eprintln!(
        "skriv on hostile notes: costliest frame {} fuel, {}",
        worst.0, worst.1
    );
    // More than the editor takes, and bytes that are no text at all: the
    // page cuts the one and starts on its sample for the other.
    let long = "ord [a](b) ".repeat(1489);
    assert_eq!(long.len(), 16_379, "what the quota of 16 KB holds");
    skriv_on("16 KB of words and links", long.as_bytes(), 1024, 720);
    let mut seed = 0xC0FF_EE00_0000_0001u64;
    for n in 0..20 {
        let len = (next(&mut seed) % 16_000) as usize;
        let blob: Vec<u8> = (0..len).map(|_| next(&mut seed) as u8).collect();
        skriv_on(&format!("random bytes {n}"), &blob, 800, 600);
    }
    skriv_on("an empty note", b"", 800, 600);
}

impl Page {
    /// True when the last frame's tree has a node with this text.
    fn shows(&self, text: &str) -> bool {
        self.rt.semantic_tree().iter().any(|n| n.text == text)
    }
}

// A page must never be able to stop itself with data it saved (granskning
// 0013, the rule from its findings 1 and 2). What a page reads back from
// `state_get` is whatever an earlier version of it, or a bug in it, put
// there: every example page is started here on values it never meant to
// save, and must start, keep every frame within the budget, and start
// again on what it saved meanwhile.

/// `count` values a page did not save, each at most `max` bytes: random
/// bytes; random bytes after `head` (the page's format byte), so that its
/// decoder gets past the first check; and small numbers after `head`,
/// which read as plausible counts and lengths.
fn random_blobs(seed: u64, count: usize, max: usize, head: &[u8]) -> Vec<Vec<u8>> {
    let mut state = seed;
    (0..count)
        .map(|n| {
            let len = (next(&mut state) % (max as u64 + 1)) as usize;
            let mut blob: Vec<u8> = (0..len)
                .map(|_| {
                    let byte = next(&mut state) as u8;
                    if n % 3 == 2 {
                        byte % 7
                    } else {
                        byte
                    }
                })
                .collect();
            if n % 3 != 0 {
                for (b, h) in blob.iter_mut().zip(head) {
                    *b = *h;
                }
            }
            blob
        })
        .collect()
}

/// `blob` cut short: at every length below 24 and at every `step`th
/// after that, as a write that did not finish would leave it.
fn truncations(blob: &[u8], step: usize) -> Vec<Vec<u8>> {
    (0..blob.len())
        .filter(|len| *len < 24 || len % step == 0)
        .map(|len| blob[..len].to_vec())
        .collect()
}

/// The largest value a page with this draft can have saved under `key`:
/// the quota less the key (SPEC-9.3.2).
fn quota_of(name: &str, key: &str) -> usize {
    let draft =
        fs::read_to_string(root().join(format!("conformance/manifests/{name}.json"))).unwrap();
    let draft = Draft::from_json(&draft).unwrap();
    let kb = draft
        .capabilities
        .storage
        .unwrap_or_else(|| panic!("{name} requests storage"))
        .quota_kb;
    kb as usize * 1024 - key.len()
}

impl Page {
    /// Use the page as someone who knows nothing about it does: Tab to
    /// something and press Enter, type a letter, Enter again, press and
    /// drag across the middle, turn the wheel, undo. What that changes,
    /// the page saves.
    fn poke(&mut self) {
        let (w, h) = (self.size.0 as i32 * 100, self.size.1 as i32 * 100);
        for _ in 0..3 {
            self.key(vy_abi::key::TAB, 0);
        }
        self.key(vy_abi::key::ENTER, 0);
        self.text("x");
        self.key(vy_abi::key::ENTER, 0);
        let (x, y) = (w * 45 / 100, h * 55 / 100);
        self.event("a press", kind::POINTER_DOWN, x, y, button::PRIMARY, 0);
        for step in 1..=6 {
            self.event(
                "a drag",
                kind::POINTER_MOVE,
                x + step * w / 40,
                y + step * h / 50,
                button::mask(button::PRIMARY),
                0,
            );
        }
        let (x, y) = (x + 6 * w / 40, y + 6 * h / 50);
        self.event("a release", kind::POINTER_UP, x, y, button::PRIMARY, 0);
        self.event("the wheel", kind::SCROLL, 0, 30_000, 0, 0);
        self.key(key::Z, modifier::CTRL);
    }
}

/// A visit to `name` that starts on `value` under `key`: `vy_init` and
/// the frames it asks for, a narrow window, some use, a wide window, and
/// a second visit on what the page saved meanwhile. With `look`, the
/// frame at each size is rasterized as well and held to that budget.
/// The costliest frame, what led to it, and the largest share of the
/// raster budget.
fn visit(
    name: &'static str,
    key: &str,
    case: &str,
    value: &[u8],
    look: bool,
) -> (u64, String, f64) {
    let fail = |e: String| -> Page { panic!("{name} on {case}: {e}") };
    let (width, height) = (1024, 720);
    let mut page = Page::load_with(name, width, height, stored(key, value))
        .unwrap_or_else(fail)
        .on(case);
    if look {
        page.raster("the stored value");
    }
    page.resize(400, 700);
    if look {
        page.raster("a resize");
    }
    page.poke();
    page.resize(1600, 1000);
    if look {
        page.raster("some use");
    }
    let saved = page.rt.take_storage();
    let mut again = Page::load_with(name, width, height, saved)
        .unwrap_or_else(fail)
        .on(case);
    again.poke();
    if look {
        again.raster("the second visit");
    }
    let raster = page.raster_worst.max(again.raster_worst);
    let (fuel, after) = if again.worst.0 > page.worst.0 {
        again.worst
    } else {
        page.worst
    };
    (fuel, after, raster)
}

/// Visit `name` on each of `values`; the costliest frame of them all.
fn visits(name: &'static str, key: &str, values: &[(String, Vec<u8>)], look: bool) {
    let quota = quota_of(name, key);
    let mut worst = (0, String::new());
    let mut raster_worst = (0.0, String::new());
    for (case, value) in values {
        assert!(value.len() <= quota, "{name} on {case}: within the quota");
        let (fuel, after, raster) = visit(name, key, case, value, look);
        if fuel > worst.0 {
            worst = (fuel, format!("{case}, after {after}"));
        }
        if raster > raster_worst.0 {
            raster_worst = (raster, case.clone());
        }
    }
    eprintln!(
        "{name} on {} stored values: costliest frame {} fuel, {}; most of the raster budget {:.0} % ({})",
        values.len(),
        worst.0,
        worst.1,
        raster_worst.0 * 100.0,
        raster_worst.1
    );
}

/// Random values and cuts of `whole` (a value the page could have
/// saved), named.
fn unmeant(
    seed: u64,
    max: usize,
    head: &[u8],
    whole: &[u8],
    step: usize,
) -> Vec<(String, Vec<u8>)> {
    let random = random_blobs(seed, 300, max, head)
        .into_iter()
        .enumerate()
        .map(|(n, blob)| (format!("random value {n} ({} bytes)", blob.len()), blob));
    let cut = truncations(whole, step)
        .into_iter()
        .map(|blob| (format!("a value cut at {} bytes", blob.len()), blob));
    random.chain(cut).collect()
}

/// SPEC-5.3.3, SPEC-5.2.9 (granskning 0013): `block` starts on any stored
/// value: 300 random ones (four bytes are a best score, anything else is
/// none), every score with one bit set, and a value of the whole quota.
#[test]
fn spec_5_3_3_block_starts_on_any_stored_value() {
    let quota = quota_of("block", "block");
    let mut values: Vec<(String, Vec<u8>)> = vec![
        ("the highest score there is".into(), vec![0xFF; 4]),
        ("an empty value".into(), Vec::new()),
        ("three bytes".into(), vec![1, 2, 3]),
        ("five bytes".into(), vec![1, 2, 3, 4, 5]),
        ("a quota of 0xFF".into(), vec![0xFF; quota]),
    ];
    for bit in 0..32 {
        values.push((
            format!("a best score of 2^{bit}"),
            (1u32 << bit).to_le_bytes().to_vec(),
        ));
    }
    visits("block", "block", &values, true);
    let mut seed = 0xB10C_0000_0000_0001u64;
    values = random_blobs(seed, 150, quota, &[])
        .into_iter()
        .enumerate()
        .map(|(n, blob)| (format!("random value {n} ({} bytes)", blob.len()), blob))
        .collect();
    for n in 0..150 {
        let score = next(&mut seed) as u32;
        values.push((
            format!("random score {n} ({score})"),
            score.to_le_bytes().to_vec(),
        ));
    }
    visits("block", "block", &values, false);
}

/// SPEC-5.3.3, SPEC-5.2.9: `hopp` starts on any stored value. Thirty
/// bytes that begin with its version and hold five runs, the best first,
/// each ended on a course there is, are its list; anything else is
/// none: the highest scores there are, a
/// list cut at every length, another version, runs out of order, a value
/// of the whole quota, 120 random values and 40 random lists (a visit to
/// this page is a frame of a whole world, so they are fewer than the
/// other pages get).
#[test]
fn spec_5_3_3_hopp_starts_on_any_stored_value() {
    let quota = quota_of("hopp", "hopp");
    let list = |runs: [(u32, u8); 5], cleared: u32| {
        let mut bytes = vec![1u8];
        for (score, course) in runs {
            bytes.extend(score.to_le_bytes());
            bytes.push(course);
        }
        bytes.extend(cleared.to_le_bytes());
        bytes
    };
    let full = list([(u32::MAX, 24); 5], u32::MAX);
    let mut values: Vec<(String, Vec<u8>)> = vec![
        ("the highest scores there are".into(), full.clone()),
        ("an empty value".into(), Vec::new()),
        ("a quota of 0xFF".into(), vec![0xFF; quota]),
        ("another version".into(), {
            let mut other = full.clone();
            other[0] = 2;
            other
        }),
        (
            "runs out of order".into(),
            list([(1, 1), (2, 2), (3, 3), (4, 4), (5, 5)], 0),
        ),
        (
            "a run on a course there is not".into(),
            list([(900, 255), (800, 1), (0, 0), (0, 0), (0, 0)], 0),
        ),
        ("a byte too many".into(), {
            let mut long = full.clone();
            long.push(0);
            long
        }),
    ];
    for cut in 1..full.len() {
        values.push((format!("a list cut at {cut} bytes"), full[..cut].to_vec()));
    }
    visits("hopp", "hopp", &values, true);
    let mut seed = 0x4077_0000_0000_0001u64;
    values = random_blobs(seed, 120, quota, &[])
        .into_iter()
        .enumerate()
        .map(|(n, blob)| (format!("random value {n} ({} bytes)", blob.len()), blob))
        .collect();
    for n in 0..40 {
        let mut scores = [0u32; 5].map(|_| next(&mut seed) as u32);
        scores.sort_unstable_by(|a, b| b.cmp(a));
        let runs = scores.map(|score| (score, next(&mut seed) as u8));
        values.push((
            format!("random list {n}"),
            list(runs, next(&mut seed) as u32),
        ));
    }
    visits("hopp", "hopp", &values, false);

    // The list of the highest scores is one the page reads; one a byte
    // short is not, nor one with its runs out of order.
    let says = |value: &[u8], start: &str| {
        let page = Page::load_with("hopp", 1280, 800, stored("hopp", value)).unwrap();
        let said = page
            .rt
            .semantic_tree()
            .iter()
            .any(|n| n.text.starts_with(start));
        said
    };
    assert!(says(&full, "Topplista: 4 294 967 295 (bana 24) · "));
    assert!(says(&full, "Bana 1 av 24, Ängarna, klarad."));
    assert!(says(
        &list([(900, 255), (800, 1), (0, 0), (0, 0), (0, 0)], 0),
        "Topplistan är tom."
    ));
    assert!(says(&full[..29], "Topplistan är tom."));
    assert!(says(
        &list([(1, 1), (2, 2), (3, 3), (4, 4), (5, 5)], 0),
        "Topplistan är tom."
    ));
}

/// SPEC-5.3.3, SPEC-5.2.9 (granskning 0013): `skriv` on values that are
/// not the texts of `spec_5_3_3_skriv_starts_on_any_text_it_saved`: 300
/// random ones, texts cut inside a character, and the whole quota of the
/// constructs that cost it the most.
#[test]
fn spec_5_3_3_skriv_starts_on_any_stored_value() {
    let quota = quota_of("skriv", "skriv");
    let fill = |unit: &str| unit.repeat(quota / unit.len()).into_bytes();
    let text = "# Rubrik\n\nEtt stycke med **fet**, *betonad* och `kod` text och \
                [en länk](vy://x).\n\n- å\n  - \u{10348}\n\n```\nkod\n```\n"
        .repeat(160);
    let mut values: Vec<(String, Vec<u8>)> = vec![
        ("a quota of line breaks".into(), fill("\n")),
        ("a quota of [".into(), fill("[")),
        ("a quota of links".into(), fill("[a](b)")),
        ("a quota of W".into(), fill("W")),
        ("a quota of four-byte characters".into(), fill("\u{10348}")),
        ("a quota of paragraphs".into(), fill("a\n\n")),
        ("a quota of zeros".into(), vec![0; quota]),
        ("a quota of 0xFF".into(), vec![0xFF; quota]),
        (
            "a quota of text".into(),
            text.as_bytes()[..quota.min(text.len())].to_vec(),
        ),
    ];
    visits("skriv", "skriv", &values, true);
    // Cuts of a text fall inside its two- and four-byte characters.
    values = unmeant(
        0x5C81_0000_0000_0001,
        8000,
        b"# ",
        &text.as_bytes()[..6000],
        61,
    );
    assert!(values.len() > 400);
    visits("skriv", "skriv", &values, false);
}

/// SPEC-5.3.3, SPEC-12.2.4: `hopp` through a long run. The game asks for a
/// frame after every frame, so its cost is every frame's: 700 frames and
/// more on its first course at its highest level of graphics in each of
/// seven windows, from a strip 100 high to a screen on its side, at its
/// lowest and its middle level, and on three of the courses it builds
/// from their numbers, the ones that cost the most, with a jump at
/// every sixteenth, the figure running away and at times to the side,
/// off the edge and back from the flag until the last heart is gone and
/// the run starts again, keep the budget, and the rasterizer keeps its
/// own.
///
/// The page says in its line at the bottom about how much of the budget
/// its frame took, which it cannot see and so reckons from what it sent
/// (`modules/hopp/src/gfx.rs`); on that reckoning it draws plainly before
/// a frame costs too much. Here every frame's line is held against what
/// the runtime charged for that frame: never more than four hundredths
/// of the budget under, which is the side the cap leans on, and never
/// more than five over.
#[test]
fn spec_5_3_3_hopp_keeps_the_budget_through_a_run() {
    hopp_keeps_the_budget_through_a_run("hopp");
}

fn hopp_keeps_the_budget_through_a_run(name: &'static str) {
    // The highest level also in windows that are low and wide, where the
    // eye sees the most sea and the most of the world at once (granskning
    // 0021:1), and in one standing on its side.
    // A course, a level of graphics, and the windows it is run in.
    type Runs = (u32, i32, &'static [(u32, u32)]);
    let runs: [Runs; 11] = [
        (
            1,
            5,
            &[
                (800, 600),
                (1920, 1080),
                (3440, 1440),
                (1080, 1920),
                (1920, 100),
                (3440, 200),
                (7680, 400),
            ],
        ),
        (1, 3, &[(1280, 800)]),
        (1, 1, &[(1280, 800)]),
        // The courses built from their numbers have more islands in
        // sight, and foes: the three that cost the most at the highest
        // level, and the one that costs the most at the lowest.
        (3, 5, &[(1280, 800), (3440, 1440)]),
        (16, 5, &[(1280, 800), (3440, 1440)]),
        (19, 5, &[(1280, 800), (3440, 1440)]),
        (23, 1, &[(1280, 800)]),
        // The page's reckoning was fitted to the runs above. These it
        // has not seen: other courses, other levels, other windows.
        (8, 5, &[(1920, 1080)]),
        (12, 2, &[(1280, 800)]),
        (24, 4, &[(1280, 800), (2560, 1080)]),
        // Where the reckoning is furthest over: the second level in a
        // strip, where what is drawn is mostly clouds (granskning 0022:9),
        // and the smallest page the client's window gives.
        (24, 2, &[(2560, 100), (320, 196)]),
    ];
    for (course, level, sizes) in runs {
        for &(width, height) in sizes {
            let mut page = Page::load(name, width, height).on("a run");
            let (mut frames, mut under, mut over, mut sum) = (0, 0.0f64, 0.0f64, 0.0f64);
            // An event, then the frames that follow it, one at a time:
            // what the page reckons each cost, in hundredths of the
            // budget, against what it did cost.
            let mut go = |page: &mut Page, what: &str, kind: i32, code: i32, most: u32| {
                page.rt
                    .event(kind, code, 0, 0, 0)
                    .unwrap_or_else(|e| panic!("{}: {what}: {e}", page.name));
                for _ in 0..most {
                    if !page.one_frame(what) {
                        break;
                    }
                    frames += 1;
                    // The tree has the line also where a window is so low
                    // that a card covers the place where it is drawn.
                    let said = page
                        .rt
                        .semantic_tree()
                        .iter()
                        .find_map(|n| {
                            let (line, share) = n.text.split_once(" · budget ≈ ")?;
                            line.starts_with("Grafik ").then_some(())?;
                            share.strip_suffix(" %")?.parse::<f64>().ok()
                        })
                        .expect("the line at the bottom");
                    let cost = page.rt.last_frame().fuel as f64 * 100.0 / FRAME_BUDGET_FUEL as f64;
                    under = under.max(cost - said);
                    over = over.max(said - cost);
                    sum += cost - said;
                }
            };
            go(
                &mut page,
                "the level",
                kind::KEY_DOWN,
                key::ONE + level - 1,
                1,
            );
            go(
                &mut page,
                "the level",
                kind::KEY_UP,
                key::ONE + level - 1,
                0,
            );
            for _ in 1..course {
                go(&mut page, "the course", kind::KEY_DOWN, key::RIGHT, 1);
                go(&mut page, "the course", kind::KEY_UP, key::RIGHT, 0);
            }
            let card = format!("Bana {course} av 24, ");
            assert!(
                page.rt
                    .semantic_tree()
                    .iter()
                    .any(|n| n.text.starts_with(&card)),
                "the course that was chosen"
            );
            go(&mut page, "the start", kind::KEY_DOWN, key::SPACE, 1);
            go(&mut page, "the start", kind::KEY_UP, key::SPACE, 0);
            go(&mut page, "running away", kind::KEY_DOWN, key::UP, 0);
            let mut runs = 1;
            for round in 0..50 {
                // The last heart is gone: back to the card, and off again.
                if page.shows("Till start") {
                    go(&mut page, "to the start", kind::KEY_DOWN, key::ENTER, 1);
                    go(&mut page, "to the start", kind::KEY_UP, key::ENTER, 0);
                    go(&mut page, "the start", kind::KEY_DOWN, key::SPACE, 1);
                    go(&mut page, "the start", kind::KEY_UP, key::SPACE, 0);
                    runs += 1;
                }
                if round % 20 == 10 {
                    go(&mut page, "to the side", kind::KEY_DOWN, key::D, 0);
                } else if round % 20 == 13 {
                    go(&mut page, "straight again", kind::KEY_UP, key::D, 0);
                }
                go(&mut page, "a jump", kind::KEY_DOWN, key::SPACE, 8);
                go(&mut page, "the key let go", kind::KEY_UP, key::SPACE, 8);
                if round % 15 == 0 {
                    page.raster("some of the run");
                }
            }
            assert!(frames >= 700, "the game ran: {frames} frames");
            // On the first course the figure runs off the edge until the
            // last heart is gone; on the others it may stand against an
            // island instead.
            assert!(
                course > 1 || runs >= 2,
                "the last heart was lost and the run started again"
            );
            assert!(
                page.shows(&format!("Grafik {level}")),
                "the level it was set to is the level it kept"
            );
            page.raster("the run");
            page.report(&format!(
                "on course {course} at level {level} in {width} x {height}"
            ));
            eprintln!(
                "  the page's reckoning over {frames} frames: at most {under:.1} hundredths under, {over:.1} over, {:.1} under on average; raster at most {:.0} %",
                sum / f64::from(frames),
                page.raster_worst * 100.0
            );
            assert!(under <= 4.0 && over <= 5.0, "{under} under, {over} over");
        }
    }
}

/// SPEC-5.3.3, SPEC-12.2.4, SPEC-D.4.1: `hopp3d`, Hopp drawn through the
/// 3D layer, through runs on the courses with the most models, with foes,
/// in a wide window, a full screen and a strip: it builds a course over
/// some hundred frames within a share of the budget, and then draws as
/// much as fits in its share ([`DRAW_FUEL`] in `modules/hopp3d`), and a
/// new cloud or a flag's cloth on top. Every frame keeps the budget, the
/// rasterizer keeps its own in the middle of the run and at its end, and
/// once the course is built the page's
/// reckoning in its line (which it makes from what it drew and counted,
/// measured) is never more than ten hundredths of the budget under what
/// the runtime charged, nor eight over.
#[test]
fn spec_5_3_3_hopp3d_keeps_the_budget_through_a_run() {
    let runs: [(u32, u32, u32); 4] = [
        // The most models of any course, wide: the most to look through
        // and the most in view.
        (24, 3440, 1440),
        // Foes, which are built a part at a time.
        (16, 1280, 800),
        (22, 1920, 1080),
        // A strip, where most of what is seen is far.
        (1, 1920, 100),
    ];
    for (course, width, height) in runs {
        let mut page = Page::load("hopp3d", width, height).on("a run");
        let (mut frames, mut drawn, mut under, mut over) = (0u32, 0u32, 0.0f64, 0.0f64);
        let mut go = |page: &mut Page, what: &str, kind: i32, code: i32, most: u32| {
            page.rt
                .event(kind, code, 0, 0, 0)
                .unwrap_or_else(|e| panic!("{}: {what}: {e}", page.name));
            for _ in 0..most {
                if !page.one_frame(what) {
                    break;
                }
                frames += 1;
                let line = page
                    .rt
                    .semantic_tree()
                    .iter()
                    .find(|n| n.text.starts_with("Grafik ") && n.text.contains(" · budget ≈ "))
                    .map(|n| n.text.clone())
                    .expect("the line at the bottom");
                // Only a frame that drew the world: a building frame says
                // so, and draws no triangles.
                let triangles = line
                    .split(" · ")
                    .find_map(|p| p.strip_suffix(" tusen trianglar")?.parse::<u32>().ok())
                    .unwrap_or(0);
                if line.contains(" · bygger ") || triangles == 0 {
                    continue;
                }
                let said = line
                    .split_once(" · budget ≈ ")
                    .and_then(|(_, s)| s.strip_suffix(" %"))
                    .and_then(|s| s.parse::<f64>().ok())
                    .expect("the page's reckoning");
                let cost = page.rt.last_frame().fuel as f64 * 100.0 / FRAME_BUDGET_FUEL as f64;
                under = under.max(cost - said);
                over = over.max(said - cost);
                drawn += 1;
            }
        };
        for _ in 1..course {
            go(&mut page, "the course", kind::KEY_DOWN, key::RIGHT, 1);
            go(&mut page, "the course", kind::KEY_UP, key::RIGHT, 0);
        }
        // The course is built: the page asks for no more frames.
        let mut building = 0;
        while building < 2_000 && page.one_frame("building") {
            building += 1;
        }
        let card = format!("Bana {course} av 24, ");
        assert!(
            page.rt
                .semantic_tree()
                .iter()
                .any(|n| n.text.starts_with(&card)),
            "the course that was chosen"
        );
        assert!(
            !page.rt.wants_frame(),
            "built within 2 000 frames: {building}"
        );
        go(&mut page, "the start", kind::KEY_DOWN, key::SPACE, 1);
        go(&mut page, "the start", kind::KEY_UP, key::SPACE, 0);
        go(&mut page, "running away", kind::KEY_DOWN, key::UP, 0);
        for round in 0..20 {
            if page.shows("Till start") {
                go(&mut page, "to the start", kind::KEY_DOWN, key::ENTER, 1);
                go(&mut page, "to the start", kind::KEY_UP, key::ENTER, 0);
                go(&mut page, "the start", kind::KEY_DOWN, key::SPACE, 1);
                go(&mut page, "the start", kind::KEY_UP, key::SPACE, 0);
            }
            if round % 10 == 5 {
                go(&mut page, "to the side", kind::KEY_DOWN, key::D, 0);
            } else if round % 10 == 8 {
                go(&mut page, "straight again", kind::KEY_UP, key::D, 0);
            }
            go(&mut page, "a jump", kind::KEY_DOWN, key::SPACE, 8);
            go(&mut page, "the key let go", kind::KEY_UP, key::SPACE, 8);
            if round == 10 {
                page.raster("some of the run");
            }
        }
        assert!(
            drawn >= 250,
            "the game ran: {drawn} frames drawn of {frames}"
        );
        page.raster("the run");
        page.report(&format!("on course {course} in {width} x {height}"));
        eprintln!(
            "  the page's reckoning over {drawn} frames drawn: at most {under:.1} hundredths under, {over:.1} over; raster {:.0} %",
            page.raster_worst * 100.0
        );
        assert!(under <= 10.0 && over <= 8.0, "{under} under, {over} over");
    }
}

/// SPEC-5.3.3: `hopp3d` started at once. The page draws a course while
/// it builds it, the near first, and the run starts once what is near the
/// figure is built; the rest is built as the game runs, within what each
/// frame leaves (`BUILD_FRAME` in `modules/hopp3d`). On the course with
/// the most models, one with foes and the first, in a wide window and a
/// usual one, every frame from the first keeps the budget, the run starts
/// before the course is whole, and it is whole before long. The figure
/// that falls once too often goes on again at once, so that the frames
/// that build are the run's: at most one in twenty is at rest behind a
/// card (granskning 0039:4).
#[test]
fn spec_5_3_3_hopp3d_builds_as_it_runs_within_the_budget() {
    for (course, width, height) in [(24, 3440, 1440), (16, 1280, 800), (1, 1280, 800)] {
        let mut page = Page::load("hopp3d", width, height).on("a start at once");
        let go = |page: &mut Page, what: &str, kind: i32, code: i32| {
            page.rt
                .event(kind, code, 0, 0, 0)
                .unwrap_or_else(|e| panic!("{}: {what}: {e}", page.name));
        };
        for _ in 1..course {
            go(&mut page, "the course", kind::KEY_DOWN, key::RIGHT);
            go(&mut page, "the course", kind::KEY_UP, key::RIGHT);
        }
        go(&mut page, "the start", kind::KEY_DOWN, key::SPACE);
        go(&mut page, "the start", kind::KEY_UP, key::SPACE);
        go(&mut page, "running away", kind::KEY_DOWN, key::UP);
        let line = |page: &Page| {
            page.rt
                .semantic_tree()
                .iter()
                .find(|n| n.text.starts_with("Grafik ") && n.text.contains(" · budget ≈ "))
                .map(|n| n.text.clone())
                .unwrap_or_default()
        };
        // A card in the tree: the run is over, the course is cleared or
        // the game is paused, and the frame is not one of the run.
        let card = |page: &Page| {
            page.rt.semantic_tree().iter().any(|n| {
                n.text == "Enter går till start."
                    || n.text == "Enter går vidare."
                    || n.text == "Esc eller Enter fortsätter."
            })
        };
        let (mut started, mut whole) = (None, None);
        let (mut built_running, mut built_resting, mut again) = (0u32, 0u32, 0u32);
        for n in 0..2_000u32 {
            if n % 40 == 39 {
                go(&mut page, "a jump", kind::KEY_DOWN, key::SPACE);
            } else if n % 40 == 0 {
                go(&mut page, "the key let go", kind::KEY_UP, key::SPACE);
            }
            assert!(page.one_frame("a frame of the start"), "frame {n}");
            let l = line(&page);
            if started.is_none() && l.contains(" bilder/s") {
                started = Some(n);
            }
            if !l.contains(" · bygger ") && started.is_some() {
                whole = Some(n);
                break;
            }
            if started.is_none() {
                continue;
            }
            if card(&page) {
                // Fallen once too often, or at the beacon: on again at
                // once, so that the course is built while it is run.
                built_resting += 1;
                again += 1;
                for code in [key::ENTER, key::SPACE] {
                    go(&mut page, "on again", kind::KEY_DOWN, code);
                    go(&mut page, "on again", kind::KEY_UP, code);
                }
            } else {
                built_running += 1;
            }
        }
        let started = started.expect("the run started");
        let whole = whole.expect("the course was built");
        eprintln!(
            "  course {course} in {width} x {height}: the run started at frame {started}, the course whole at {whole}, {built_running} frames built running and {built_resting} at rest ({again} times on again); the dearest frame {:.1} % of the budget",
            page.worst.0 as f64 * 100.0 / FRAME_BUDGET_FUEL as f64
        );
        assert!(
            started < 300 && started < whole && whole < 1_500,
            "{started}, {whole}"
        );
        assert!(
            built_resting * 20 <= built_running,
            "{built_running} frames built running, {built_resting} at rest"
        );
    }
}
