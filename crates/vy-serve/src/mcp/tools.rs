//! The connector's tools (`docs/bygg/README.md`, steg 3), each for the
//! account of the token and nothing else: its own jobs, its own host.
//!
//! | Tool | Does | Only reads |
//! | --- | --- | --- |
//! | `vy_handbook` | the handbook (`docs/BYGGHANDBOK.md`), a part at a time | yes |
//! | `vy_new_page` | a new page's files (`vy_bygg::template`), or a game's (`game.rs`) | yes |
//! | `vy_build` | builds the files (steg 2) and waits, at most [`WAIT_S`]: the errors, the checks and the picture | no |
//! | `vy_preview` | a job again: waits for it, or draws it with another size, frames or grant | yes |
//! | `vy_publish` | publishes a built job as a page of the account | no |
//! | `vy_pages` | the account's host and pages | yes |
//! | `vy_unpublish` | removes a page | no |
//! | `vy_recipe_guide` | how a recipe for a figure or a place is written ([`crate::smedja`]) | yes |
//! | `vy_smith` | forges a recipe, and puts it in a draft to build from | no |
//!
//! The last two are there only when the site has a smithy.
//!
//! An answer is at most [`MAX_RESULT_CHARS`] of text, claude.ai's limit for
//! one, and a build's picture besides as an image.

use crate::sidor::{SigningKind, Who};
use crate::smedja::{Forged, Order, Outcome, Stage};
use crate::Site;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;
use vy_bygg::template::today;
use vy_bygg::wire::{Preview, Request};

/// The handbook, as `vy-dev handbook` makes it.
const HANDBOOK: &str = include_str!("../../../../docs/BYGGHANDBOK.md");
/// The most characters of text in one answer: claude.ai's limit for a tool
/// result, about 150 000.
pub const MAX_RESULT_CHARS: usize = 140_000;
/// The longest a call waits for a build: claude.ai waits 240 s for a
/// tool.
pub const WAIT_S: u64 = 200;

/// What the connector tells an assistant when it connects.
pub const INSTRUCTIONS: &str = "vyber.se builds and publishes Vy pages: WebAssembly modules written in Rust against vy-sdk, which draw themselves through a small host API, with no HTML, CSS or JavaScript, and open in an ordinary browser and in the VyberWeb client. Begin with vy_handbook (part 0 lists the parts; read parts 1 and 2 before you write code). vy_new_page gives a new page's files, or with game a whole small 3D game to change: a hill, a figure that runs, leaps, rolls, parries and strikes, and guards who warn before they do. Change the files, then vy_build them; after the first build send only the files you change, with from set to the job before: the answer has the compiler's errors, the ABI check, the frame budget and a picture of the page. Look at the picture, and fix what is wrong, before you vy_publish the job: the answer has the address to give the person, and anybody can open it. vy_pages lists the account's pages, and vy_unpublish removes one. For a game with rooms for several players, or one larger than 8 MB, the person needs a repository and a host of their own: https://github.com/hammandevab/vy/tree/main/mall-spel is the same game as a project, and its CLAUDE.md says how. Figures of one's own can come from an image service the person has, such as Higgsfield, but they need a computer with files, as Claude Code has: handbook part 13 says how, and vy-dev import --moves gives them every movement the game's hero has. In a chat alone the game has the template's two figures and what is made in code. You work on the account's own pages only, and nothing else of the person's.";

/// The same, for a site with a smithy: of figures it says this instead.
const SMITHY: &str = "Figures and places of one's own are forged on the site, from a recipe in words: read vy_recipe_guide (part 0, and then the part for what you are making), write the recipe, look at it with vy_smith and sketch: true, and then forge it: the answer has a draft with all the files in, and vy_build builds from it a page where the figure walks about in the place.";

/// [`INSTRUCTIONS`], and with a `smithy` what it can do.
pub fn instructions(smithy: bool) -> String {
    let (a, b) = ("Figures of one's own can", " You work on");
    match (INSTRUCTIONS.find(a), INSTRUCTIONS.rfind(b)) {
        (Some(from), Some(to)) if smithy && from < to => {
            format!("{}{SMITHY}{}", &INSTRUCTIONS[..from], &INSTRUCTIONS[to..])
        }
        _ => INSTRUCTIONS.into(),
    }
}

/// How a page uses what was forged: the last part of the recipe guide, which
/// is about Vy and not about recipes.
const FORGED_PAGE: &str = include_str!("smedja.md");

/// The handbook in parts: part 0 is what comes before the first part (how
/// to use it, how to work, and the list of the parts), and part `n` is
/// `# Del n`.
pub fn handbook_parts() -> Vec<(String, &'static str)> {
    let mut parts = Vec::new();
    let mut rest = HANDBOOK;
    let mut title = String::from("Bygghandbok för Vy");
    loop {
        match rest.find("\n# Del ") {
            Some(i) => {
                parts.push((title, rest[..i].trim()));
                rest = &rest[i + 1..];
                let line = rest.lines().next().unwrap_or("");
                title = line.trim_start_matches("# ").to_string();
            }
            None => {
                parts.push((title, rest.trim()));
                return parts;
            }
        }
    }
}

fn schema_preview() -> Value {
    json!({
        "size": {"type": "string", "pattern": "^[0-9]+x[0-9]+$", "description": "the picture's logical size, <width>x<height>, 16x16 to 1920x1200; 800x600 when not given"},
        "frames": {"type": "integer", "minimum": 1, "maximum": Preview::MAX_FRAMES, "description": "frames run before the picture is taken; 30 when not given"},
        "grant": {"type": "array", "items": {"type": "string"}, "maxItems": 8, "description": "capabilities granted while it is drawn, by name; [\"ime\"] when not given"},
    })
}

/// The tools, in the order they are listed: with a `smithy`, its two last.
pub fn list(smithy: bool) -> Value {
    let mut all = own();
    if let (true, Some(all), Value::Array(two)) = (smithy, all.as_array_mut(), smiths()) {
        all.extend(two);
    }
    all
}

/// The smithy's tools.
fn smiths() -> Value {
    json!([
        {
            "name": "vy_recipe_guide",
            "title": "Read how a recipe is written",
            "description": "How to write a recipe for a figure (a person with a face, clothes, something in the hand and movements, or a deer) or a place (ground, water, a path, trees, stones, light), which vy_smith forges: no image service and no 3D program is needed. Part 0 (the default) says how to go about it and lists the parts and the finished recipes; the other parts are the handbook for figures, the one for places, and how a page uses what was forged. recipe gives the text of a finished recipe, to change into yours. Read part 0 and the part for what you are making before you write one.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "part": {"type": "integer", "minimum": 0, "description": "the part, 0 for the beginning and the lists"},
                    "recipe": {"type": "string", "maxLength": 40, "description": "the name of a finished recipe, instead of a part"},
                },
                "additionalProperties": false,
            },
            "annotations": {"title": "Read how a recipe is written", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "vy_smith",
            "title": "Forge a figure or a place from a recipe",
            "description": "Forge the recipe: a figure with its pictures, shape and movements, or a place with ground, trees, grass, water and light. With sketch: true only a picture of it in clay comes back, in seconds: do that until it is what it should be. Without it the thing is forged whole, which takes minutes, and put in a page's draft: the answer has the draft's id, to give vy_build as from, and a picture. from adds it to a page you have (a figure to a place's draft, or a figure forged again in its own stead); without from a new page is begun, where the figure walks about in the place. Where the recipe is wrong the answer says which line, and what to write instead. Waits at most 200 s; for one that is not done, call again with only forging. One at a time per account, 20 an hour, sketches counted.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "recipe": {"type": "string", "maxLength": crate::smedja::MAX_RECIPE, "description": "the whole recipe, as vy_recipe_guide says it is written"},
                    "sketch": {"type": "boolean", "description": "a picture only, in seconds, and no files"},
                    "from": {"type": "string", "pattern": "^([0-9a-f]{32}|game:[a-z][a-z0-9_-]{0,63})$", "description": "the page to put it in: a draft of vy_smith or a job of vy_build of the last half hour, or game:<name>"},
                    "page": {"type": "string", "pattern": "^[a-z][a-z0-9_-]{0,63}$", "description": "without from: the new page's name"},
                    "forging": {"type": "string", "pattern": "^[0-9a-f]{32}$", "description": "alone: a forging that was not done in time, to wait for again"},
                },
                "additionalProperties": false,
            },
            "annotations": {"title": "Forge a figure or a place from a recipe", "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
        },
    ])
}

fn own() -> Value {
    let preview = schema_preview();
    json!([
        {
            "name": "vy_handbook",
            "title": "Read the Vy handbook",
            "description": "The handbook for building Vy pages and games, one part at a time. Part 0 (the default) says how to work and lists the parts; part 1 is the workflow, part 2 the SDK, parts 3-8 the frozen host ABI, part 9 multiplayer rooms, part 10 Vy-ID, part 11 a game from the ground up, part 12 everything a 3D scene can have, part 13 a 3D game from the first model, parts 14-18 the newer frozen ABI. Read parts 1 and 2 before writing a page.",
            "inputSchema": {
                "type": "object",
                "properties": {"part": {"type": "integer", "minimum": 0, "description": "the part, 0 for the beginning and the list of parts"}},
                "additionalProperties": false,
            },
            "annotations": {"title": "Read the Vy handbook", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "vy_new_page",
            "title": "Start a new Vy page",
            "description": "The files of a new page from the template: src/lib.rs (a page with a text field and a button, on vy-sdk) and manifest.json (the draft: name, summary, capabilities, fallback text). Change them and send them to vy_build. With game: true it is a whole small 3D game instead, a dozen source files and its figures: the answer lists them with what each is, and read gives the text of those you want to change. Nothing is made on the site.",
            "inputSchema": {
                "type": "object",
                "properties": {"name": {"type": "string", "pattern": "^[a-z][a-z0-9_-]{0,63}$", "description": "the page's name: a-z, 0-9, - and _, starting with a letter; also its address when it is published"},
                    "game": {"type": "boolean", "description": "a whole small 3D game to change, instead of a page with a text field and a button"},
                    "read": {"type": "array", "items": {"type": "string"}, "maxItems": 16, "description": "with game: the source files to give the text of, by path; without it the list of all of them"},
                },
                "required": ["name"],
                "additionalProperties": false,
            },
            "annotations": {"title": "Start a new Vy page", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "vy_build",
            "title": "Build a Vy page",
            "description": "Build a page's files on the site, against vy-sdk alone, check the module against the ABI and the draft and its frames against the 8 ms budget, and draw it. Waits for the build (at most 200 s) and answers with the job's id, the compiler's output, the checks and a picture of the page. One build at a time per account, 20 an hour. The files are the page's own: src/**/*.rs, manifest.json, the resources it names and data under res/; no Cargo.toml. With from only the files you have changed are sent: the others are those of an earlier job, or of the game template.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "files": {
                        "type": "object",
                        "description": "path to contents: text for src/*.rs and manifest.json, or {\"base64\": \"...\"} for an image or other bytes",
                        "additionalProperties": {"anyOf": [{"type": "string"}, {"type": "object", "properties": {"base64": {"type": "string"}}, "required": ["base64"], "additionalProperties": false}, {"type": "null"}]},
                    },
                    "from": {"type": "string", "pattern": "^([0-9a-f]{32}|game:[a-z][a-z0-9_-]{0,63})$", "description": "where the files that are not sent come from: the id of a job of the last half hour, or game:<name> for the game vy_new_page gives; a file sent as null is left out"},
                    "preview": {"type": "object", "properties": preview, "additionalProperties": false, "description": "how the picture is drawn"},
                },
                "required": ["files"],
                "additionalProperties": false,
            },
            "annotations": {"title": "Build a Vy page", "readOnlyHint": false, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
        },
        {
            "name": "vy_preview",
            "title": "Look at a built Vy page again",
            "description": "A job of vy_build again. Without size, frames or grant: waits for it (at most 200 s) and answers as vy_build did, for a job that was not done in time. With them: builds the same files again and draws the page that way, as a new job.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job": {"type": "string", "pattern": "^[0-9a-f]{32}$", "description": "the job's id, as vy_build gave it"},
                    "size": preview["size"],
                    "frames": preview["frames"],
                    "grant": preview["grant"],
                    "read": {"type": "array", "items": {"type": "string"}, "maxItems": 16, "description": "the text of these of its source files, by path, instead of a picture: for one who has lost it"},
                },
                "required": ["job"],
                "additionalProperties": false,
            },
            "annotations": {"title": "Look at a built Vy page again", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": false, "openWorldHint": false},
        },
        {
            "name": "vy_publish",
            "title": "Publish a Vy page",
            "description": "Publish a job that built and holds as a page of the account, signed with the key the site keeps for the account; a page of the same name is replaced. The answer has its address, which anyone can open in a browser: give it to the person. Look at the picture first.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "job": {"type": "string", "pattern": "^[0-9a-f]{32}$", "description": "the job's id, as vy_build gave it"},
                    "page": {"type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{0,63}$", "description": "the page's name in its address; not index"},
                },
                "required": ["job", "page"],
                "additionalProperties": false,
            },
            "annotations": {"title": "Publish a Vy page", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": true},
        },
        {
            "name": "vy_pages",
            "title": "List the account's Vy pages",
            "description": "The account's host and its published pages, with their addresses, and whose key signs them.",
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false},
            "annotations": {"title": "List the account's Vy pages", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "vy_unpublish",
            "title": "Remove a Vy page",
            "description": "Remove a published page of the account. Who has it open keeps what they have; nobody gets it again.",
            "inputSchema": {
                "type": "object",
                "properties": {"page": {"type": "string", "pattern": "^[a-z0-9][a-z0-9_-]{0,63}$", "description": "the page's name"}},
                "required": ["page"],
                "additionalProperties": false,
            },
            "annotations": {"title": "Remove a Vy page", "readOnlyHint": false, "destructiveHint": true, "idempotentHint": true, "openWorldHint": true},
        },
    ])
}

/// What a build begins from.
enum Base {
    Nothing,
    Game(String),
    Job(Arc<Request>),
}

impl Base {
    /// How many bytes its files are.
    fn length(&self) -> usize {
        match self {
            Base::Nothing => 0,
            Base::Game(_) => super::game::length(),
            Base::Job(r) => r.files.all().iter().map(|(_, b)| b.len()).sum(),
        }
    }

    fn files(self) -> Vec<(String, Vec<u8>)> {
        match self {
            Base::Nothing => Vec::new(),
            Base::Game(name) => super::game::files(&name, &today()),
            Base::Job(r) => {
                let all = r.files.all().into_iter();
                all.map(|(p, b)| (p.to_string(), b.to_vec())).collect()
            }
        }
    }
}

/// Whether `n` can be a page's name.
fn is_name(n: &str) -> bool {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_';
    n.len() <= 64 && n.starts_with(|c: char| c.is_ascii_lowercase()) && n.bytes().all(plain)
}

/// The game template: its files and what each is, or the text of those that
/// `read` names.
fn new_game(name: &str, read: Option<&Value>) -> Value {
    let all = super::game::files(name, &today());
    let mut map = serde_json::Map::new();
    let Some(read) = read.filter(|r| !r.is_null()) else {
        for (path, bytes) in &all {
            map.insert(path.clone(), super::game::about(path, bytes).into());
        }
        let answer = json!({
            "files": map,
            "next": format!(
                "Read the sources you want to change with read (src/rules.rs is the game itself, src/rules/hill.rs the place, src/rules/guards.rs the opponents, src/world.rs and src/people.rs how it looks, src/words.rs every word), change them, and vy_build with from: \"game:{name}\" and only the changed files: {{}} builds the game as it is. Then build with from set to the job before. A job is kept for half an hour and a published page has no sources: keep the text of what you have changed, and when a job is gone begin again from \"game:{name}\" with all of it. For a picture past the loading take preview {{\"size\": \"960x600\", \"frames\": 120}}: it shows the title. No key is pressed for a picture: to see the game itself set STARTS in src/lib.rs to true, which begins it at once, and back before you publish. The game's own tests do not come along, so play it through in your head: can it be won, and is every blow warned of? The two figures are the template's own; other shapes are made in code (vy_sdk::shapes). The handbook's parts 11 to 13 are about games: where they say modules/kulle/rules/src/, or rules/src/, it is src/rules.rs and src/rules/ here."
            ),
        });
        return said(
            &serde_json::to_string_pretty(&answer).unwrap_or_default(),
            false,
        );
    };
    texts(&all, read)
}

/// The text of those of `files` that `read` names.
fn texts(files: &[(String, Vec<u8>)], read: &Value) -> Value {
    let named: Option<Vec<&str>> = read
        .as_array()
        .and_then(|a| a.iter().map(Value::as_str).collect());
    let Some(named) = named.filter(|n| !n.is_empty()) else {
        return failed("read is a list of paths, as [\"src/rules.rs\"]");
    };
    let mut map = serde_json::Map::new();
    for path in named {
        let found = files.iter().find(|(p, _)| p == path);
        let Some(text) = found
            .filter(|_| vy_bygg::files::is_source(path) || path == vy_bygg::files::MANIFEST)
            .and_then(|(_, b)| std::str::from_utf8(b).ok())
        else {
            return failed(&format!("read: there is no text file {path:?}"));
        };
        map.insert(path.into(), text.into());
    }
    let out = serde_json::to_string_pretty(&json!({"files": map})).unwrap_or_default();
    let long = out.chars().count();
    if long > MAX_RESULT_CHARS {
        return failed(&format!(
            "read: that is {long} characters, and an answer has at most {MAX_RESULT_CHARS}: read fewer files at a time"
        ));
    }
    said(&out, false)
}

/// A tool's answer of text, cut to [`MAX_RESULT_CHARS`].
fn said(text: &str, error: bool) -> Value {
    let mut t = text.to_string();
    if t.chars().count() > MAX_RESULT_CHARS {
        t = t.chars().take(MAX_RESULT_CHARS).collect();
        t.push_str("\n[cut here: the answer is at most 140 000 characters]");
    }
    json!({"content": [{"type": "text", "text": t}], "isError": error})
}

fn failed(text: &str) -> Value {
    said(text, true)
}

/// `result` with the PNG `png` after its text.
fn pictured(mut result: Value, png: &[u8]) -> Value {
    if let Some(content) = result["content"].as_array_mut() {
        content.push(json!({
            "type": "image",
            "data": vy_bygg::wire::base64(png),
            "mimeType": "image/png",
        }));
    }
    result
}

/// What `vy_smith` says of what was forged.
fn forged_text(f: &Forged) -> String {
    let kind = if f.figure { "figure" } else { "place" };
    let mut out = String::new();
    match &f.draft {
        None => out.push_str(&format!(
            "sketch of the {kind} {}, in {:.0} s: the picture below, in clay. Look at it. Change the recipe until it is right, and then forge it without sketch.\n",
            f.name, f.seconds
        )),
        Some(d) => {
            let mb = |b: usize| b as f64 / 1_048_576.0;
            out.push_str(&format!(
                "draft: {}\nThe {kind} {} is forged, in {:.0} s, and is in the draft: {:.1} MB, and the page's files under res/ are {:.1} of at most 8 MB.\n",
                d.job, f.name, f.seconds, mb(d.bytes.0), mb(d.bytes.1)
            ));
            out.push_str(&format!(
                "Next: vy_build with from: \"{}\", files: {{}} and preview: {{\"size\": \"960x600\", \"frames\": 120}} builds the page as it is, or vy_smith with the same from puts one more thing in it. The draft is kept for half an hour. Its sources are read with vy_preview, job: the draft and read: [\"src/lib.rs\", \"src/forged.rs\"]; vy_smith writes src/forged.rs itself, so change nothing there. How a page uses it: the last part of vy_recipe_guide. Keep the recipe's text: it is what the thing can be made again from.\n",
                d.job
            ));
            for (path, a, b) in &d.moved {
                out.push_str(&format!(
                    "{path} was ResourceId({a}) and is ResourceId({b}) now: change it where the page names it.\n"
                ));
            }
        }
    }
    if !f.moves.is_empty() {
        out.push_str("Its movements, with seconds and metres a round:");
        for (name, long, way) in &f.moves {
            out.push_str(&format!(" {name} {long:.2} s"));
            if *way > 0.0 {
                out.push_str(&format!(" {way:.2} m"));
            }
            out.push(',');
        }
        out.pop();
        out.push('\n');
    }
    for n in &f.notes {
        out.push_str(&format!("Note: {n}\n"));
    }
    out
}

/// The text of a refusal of the site's.
fn reply_text(r: &crate::Reply) -> String {
    String::from_utf8_lossy(&r.body).trim().to_string()
}

/// `YYYY-MM-DD` of seconds since 1970.
fn day(secs: u64) -> String {
    vy_bygg::template::civil_date(secs / 86_400)
}

impl Site {
    /// Call tool `name` with `args` for `who`: its result, or `None` for a
    /// tool there is none of.
    pub(crate) fn tool(&self, who: &Who, name: &str, args: &Value, now: u64) -> Option<Value> {
        let str_arg = |k: &str| args.get(k).and_then(Value::as_str);
        Some(match name {
            "vy_handbook" => {
                let parts = handbook_parts();
                let part = match args.get("part") {
                    None | Some(Value::Null) => 0,
                    Some(v) => match v.as_u64() {
                        Some(n) if (n as usize) < parts.len() => n as usize,
                        _ => {
                            return Some(failed(&format!(
                                "part is a number, 0 to {}",
                                parts.len() - 1
                            )))
                        }
                    },
                };
                let (_, text) = &parts[part];
                if part == 0 {
                    // The beginning and the list of the parts, and how big
                    // each is, for an assistant that reads them in turn.
                    let mut out = String::from(*text);
                    out.push_str("\n\n---\nvy_handbook, part 1 to ");
                    out.push_str(&(parts.len() - 1).to_string());
                    out.push_str(":\n");
                    for (k, (title, t)) in parts.iter().enumerate().skip(1) {
                        out.push_str(&format!(
                            "- {k}: {title} ({} characters)\n",
                            t.chars().count()
                        ));
                    }
                    said(&out, false)
                } else {
                    said(text, false)
                }
            }
            "vy_new_page" => {
                let Some(page) = str_arg("name").filter(|n| is_name(n)) else {
                    return Some(failed(
                        "name is a-z, 0-9, - and _, at most 64, starting with a letter",
                    ));
                };
                match args.get("game") {
                    Some(Value::Bool(true)) => return Some(new_game(page, args.get("read"))),
                    None | Some(Value::Null | Value::Bool(false)) => {}
                    Some(_) => return Some(failed("game is true or false")),
                }
                if args.get("read").is_some_and(|r| !r.is_null()) {
                    return Some(failed("read is for a game: set game to true"));
                }
                let files = vy_bygg::template::page(page, &today());
                let mut map = serde_json::Map::new();
                for (path, text) in files {
                    map.insert(path.to_string(), Value::String(text));
                }
                let answer = json!({
                    "files": map,
                    "next": "Change the files to the page you want (src/lib.rs is the page, manifest.json its draft), and send them all to vy_build as \"files\".",
                });
                said(
                    &serde_json::to_string_pretty(&answer).unwrap_or_default(),
                    false,
                )
            }
            "vy_build" => {
                let Some(files) = args.get("files") else {
                    return Some(failed(
                        "files is needed: an object of the page's files by path",
                    ));
                };
                let Some(files) = files.as_object() else {
                    return Some(failed("files is an object of the page's files by path"));
                };
                let from = match args.get("from") {
                    None | Some(Value::Null) => None,
                    Some(Value::String(f)) => Some(f.as_str()),
                    Some(_) => return Some(failed("from is a job's id, or game:<name>")),
                };
                let preview = args.get("preview").filter(|p| !p.is_null());
                match self.base(who, from, now) {
                    Ok(base) => self.build_and_wait(who, base, (files, preview), now),
                    Err(why) => failed(&why),
                }
            }
            "vy_preview" => {
                let Some(job) = str_arg("job") else {
                    return Some(failed("job is needed: the id vy_build gave"));
                };
                let changes: Vec<(&str, Value)> = ["size", "frames", "grant"]
                    .into_iter()
                    .filter_map(|k| args.get(k).filter(|v| !v.is_null()).map(|v| (k, v.clone())))
                    .collect();
                let read = args.get("read").filter(|r| !r.is_null());
                if changes.is_empty() && read.is_none() {
                    return Some(self.job_result(who, job, now));
                }
                let look = match self.bygg.look(who, job, now) {
                    Ok(l) => l,
                    Err(no) => return Some(failed(&reply_text(&no))),
                };
                if let Some(read) = read {
                    let texts_of = |(p, b): (&str, &[u8])| (p.to_string(), b.to_vec());
                    let sources = look.request.files.all().into_iter();
                    let sources = sources.filter(|(p, _)| !p.starts_with("res/"));
                    return Some(texts(&sources.map(texts_of).collect::<Vec<_>>(), read));
                }
                let mut preview = look.request.preview.to_json();
                for (k, v) in changes {
                    preview[k] = v;
                }
                let base = Base::Job(look.request);
                let none = serde_json::Map::new();
                self.build_and_wait(who, base, (&none, Some(&preview)), now)
            }
            "vy_publish" => {
                let (Some(job), Some(page)) = (str_arg("job"), str_arg("page")) else {
                    return Some(failed("job and page are needed"));
                };
                let published = match self.bygg.built(who, job, now) {
                    Ok((request, module)) => {
                        self.sidor
                            .publish_built(who, page, &request.files, module, now)
                    }
                    Err(no) => no,
                };
                if published.status == 200 {
                    let all = reply_text(&published);
                    let (vy, web): (Vec<&str>, Vec<&str>) =
                        all.lines().partition(|a| a.starts_with("vy://"));
                    let mut text = String::new();
                    for a in &web {
                        text.push_str(&format!("published: {a}\nAnyone can open it there, in a browser on a computer or a telephone.\n"));
                    }
                    for a in &vy {
                        text.push_str(&match web.is_empty() {
                            true => format!("published: {a}\nIt opens in VyberWeb at that address; a browser that is sent to https://{} gets a page that says so.\n", a.trim_start_matches("vy://")),
                            false => format!("In the VyberWeb client: {a}\n"),
                        });
                    }
                    said(text.trim_end(), false)
                } else {
                    failed(&format!(
                        "not published ({}): {}",
                        published.status,
                        reply_text(&published)
                    ))
                }
            }
            "vy_pages" => {
                let Some(l) = self.sidor.listing(who) else {
                    return Some(failed("the site takes no users' pages now"));
                };
                let label = crate::sidor_label(&who.name);
                let pages: Vec<Value> = l
                    .pages
                    .iter()
                    .map(|p| {
                        json!({
                            "page": p.name,
                            "address": self.sidor.addresses(&label, &p.name).first(),
                            "addresses": self.sidor.addresses(&label, &p.name),
                            "title": p.title,
                            "summary": p.summary,
                            "bytes": p.size,
                            "published": day(p.when),
                        })
                    })
                    .collect();
                let signing = match l.key {
                    SigningKind::None => "none yet: the first page published decides",
                    SigningKind::Site => "the site's key for the account: vy_publish publishes",
                    SigningKind::Own => "the account's own key (publish.key): vy_publish cannot publish for it; publish from the person's computer with vy-dev publish --remote",
                };
                let answer = json!({
                    "host": l.host,
                    "address": self.sidor.addresses(&label, "").first(),
                    "signing": signing,
                    "blocked": l.blocked,
                    "pages": pages,
                    "limits": {"pages": crate::SIDOR_MAX_PAGES, "bytes": crate::SIDOR_MAX_ACCOUNT_BYTES},
                });
                said(
                    &serde_json::to_string_pretty(&answer).unwrap_or_default(),
                    false,
                )
            }
            "vy_unpublish" => {
                let Some(page) = str_arg("page") else {
                    return Some(failed("page is needed"));
                };
                let r = self.sidor.unpublish_for(who, page);
                if r.status == 200 {
                    let label = crate::sidor_label(&who.name);
                    let was = self.sidor.addresses(&label, page).join(", ");
                    said(&format!("removed: {was}"), false)
                } else {
                    failed(&format!("not removed ({}): {}", r.status, reply_text(&r)))
                }
            }
            "vy_recipe_guide" if self.smedja.on() => {
                self.recipe_guide(args.get("part"), args.get("recipe"))
            }
            "vy_smith" if self.smedja.on() => self.smith(who, args, now),
            _ => return None,
        })
    }

    /// `vy_recipe_guide`: a part of the smithy's guide, or a finished recipe.
    fn recipe_guide(&self, part: Option<&Value>, recipe: Option<&Value>) -> Value {
        let guide = match self.smedja.guide() {
            Ok(g) => g,
            Err(why) => return failed(&why),
        };
        let text = |v: &Value, k: &str| v[k].as_str().unwrap_or_default().to_string();
        let none = Vec::new();
        let recipes = guide["recept"].as_array().unwrap_or(&none);
        if let Some(name) = recipe.filter(|r| !r.is_null()) {
            let found = recipes.iter().find(|r| r["namn"] == *name);
            return match found {
                Some(r) => said(&text(r, "text"), false),
                None => {
                    let names: Vec<String> = recipes.iter().map(|r| text(r, "namn")).collect();
                    failed(&format!("the finished recipes are {}", names.join(", ")))
                }
            };
        }
        let mut parts: Vec<(String, String)> = guide["delar"]
            .as_array()
            .unwrap_or(&none)
            .iter()
            .map(|d| (text(d, "titel"), text(d, "text")))
            .collect();
        let title = FORGED_PAGE.lines().next().unwrap_or_default();
        parts.push((title.trim_start_matches("# ").into(), FORGED_PAGE.into()));
        let last = parts.len() - 1;
        let k = match part {
            None | Some(Value::Null) => 0,
            Some(v) => match v.as_u64() {
                Some(n) if n as usize <= last => n as usize,
                _ => return failed(&format!("part is a number, 0 to {last}")),
            },
        };
        let mut out = parts[k].1.trim().to_string();
        if k == 0 {
            out.push_str(&format!("\n\n---\nvy_recipe_guide, part 1 to {last}:\n"));
            for (k, (title, t)) in parts.iter().enumerate().skip(1) {
                out.push_str(&format!(
                    "- {k}: {title} ({} characters)\n",
                    t.chars().count()
                ));
            }
            out.push_str("\nThe finished recipes (vy_recipe_guide with recipe):\n");
            for r in recipes {
                let (name, about) = (text(r, "namn"), text(r, "om"));
                out.push_str(&format!("- {name} ({}): {about}\n", text(r, "slag")));
            }
        }
        said(&out, false)
    }

    /// `vy_smith`: a recipe queued and waited for, or one waited for again.
    fn smith(&self, who: &Who, args: &Value, now: u64) -> Value {
        let given = |k: &str| args.get(k).filter(|v| !v.is_null());
        if let Some(f) = given("forging") {
            let alone = ["recipe", "sketch", "from", "page"];
            return match f.as_str() {
                Some(id) if alone.iter().all(|k| given(k).is_none()) => self.forging(who, id, now),
                Some(_) => failed("forging comes alone: it waits for one that is begun"),
                None => failed("forging is the id vy_smith gave"),
            };
        }
        let Some(recipe) = given("recipe").and_then(Value::as_str) else {
            return failed("recipe is needed: its whole text (vy_recipe_guide says how)");
        };
        let sketch = match given("sketch") {
            None => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => return failed("sketch is true or false"),
        };
        let text = |k: &str| match given(k) {
            None => Ok(None),
            Some(Value::String(s)) => Ok(Some(s.as_str())),
            Some(_) => Err(failed(&format!("{k} is text"))),
        };
        let (from, page) = match (text("from"), text("page")) {
            (Ok(f), Ok(p)) => (f, p),
            (Err(no), _) | (_, Err(no)) => return no,
        };
        if from.is_some() && page.is_some() {
            return failed("page names a new page: with from there is one already");
        }
        let page = match page.unwrap_or("plats") {
            p if is_name(p) => p,
            _ => return failed("page is a-z, 0-9, - and _, at most 64, starting with a letter"),
        };
        // A sketch goes into no page: what it is from is not looked for.
        let page = match (sketch, from) {
            (true, _) => None,
            (false, None) => {
                let files = super::forged::stage(page, &today());
                match Request::over(files, &serde_json::Map::new(), None) {
                    Ok(r) => Some(Arc::new(r)),
                    Err(why) => return failed(&why),
                }
            }
            (false, from) => match self.base(who, from, now) {
                Ok(Base::Job(r)) => Some(r),
                Ok(other) => match Request::over(other.files(), &serde_json::Map::new(), None) {
                    Ok(r) => Some(Arc::new(r)),
                    Err(why) => return failed(&why),
                },
                Err(why) => return failed(&why),
            },
        };
        let recipe = recipe.to_string();
        match self.smedja.order(who, Order { recipe, page }, now) {
            Ok(id) => self.forging(who, &id, now),
            Err(why) => failed(&format!("not forged: {why}")),
        }
    }

    /// Wait for the forging `id` of `who`, at most [`WAIT_S`], and say what
    /// came of it.
    fn forging(&self, who: &Who, id: &str, now: u64) -> Value {
        let wait = Duration::from_secs(WAIT_S);
        let stage = match self.smedja.wait(who, id, wait, now) {
            Ok(s) => s,
            Err(why) => return failed(&why),
        };
        let again = format!("Not done after {WAIT_S} s: call vy_smith with only forging, \"{id}\", to wait for it again. A whole figure takes about five minutes.");
        let done = match stage {
            Stage::Waiting(k) => {
                return said(
                    &format!("forging: {id}\nstate: waiting ({k} before it)\n{again}"),
                    false,
                )
            }
            Stage::Forging => {
                return said(&format!("forging: {id}\nstate: forging\n{again}"), false)
            }
            Stage::Done(o) => o,
        };
        match &*done {
            Outcome::Failed(why) => failed(&format!("not forged: {why}")),
            Outcome::Refused(faults) => {
                let mut out = String::from("The recipe does not hold:\n");
                for (line, what, instead) in faults {
                    match line {
                        Some(n) => out.push_str(&format!("- line {n}: {what}\n")),
                        None => out.push_str(&format!("- {what}\n")),
                    }
                    if !instead.is_empty() {
                        out.push_str(&format!("  instead: {instead}\n"));
                    }
                }
                out.push_str("Change it and call vy_smith again.");
                failed(&out)
            }
            Outcome::Forged(f) => pictured(said(&forged_text(f), false), &f.picture),
        }
    }

    /// What a build begins from: a job of the account's own, or
    /// `game:<name>`. Nothing is copied yet.
    fn base(&self, who: &Who, from: Option<&str>, now: u64) -> Result<Base, String> {
        let Some(from) = from else {
            return Ok(Base::Nothing);
        };
        match from.strip_prefix("game:") {
            Some(name) if is_name(name) => Ok(Base::Game(name.to_string())),
            Some(_) => Err("from is game:<name>, with the page's name".into()),
            None => match self.bygg.look(who, from, now) {
                Ok(l) => Ok(Base::Job(l.request)),
                Err(no) => Err(format!(
                    "from: {}. A job is kept for half an hour. Begin again from \"game:<name>\" if it was a game, with every file you have changed; or send all the files",
                    reply_text(&no)
                )),
            },
        }
    }

    /// Queue the build of the files `sent` over `base` for `who`, and answer
    /// as [`Site::job_result`] does. With the account's turn, as
    /// `/_vy/bygg/build` takes it: one build at a time, and each turn counted
    /// against the hour and the day whatever becomes of it. The turn comes
    /// first, with room for all of it: nothing is copied for one who has none.
    fn build_and_wait(
        &self,
        who: &Who,
        base: Base,
        (sent, preview): (&serde_json::Map<String, Value>, Option<&Value>),
        now: u64,
    ) -> Value {
        let file = |v: &Value| {
            v.as_str()
                .or_else(|| v["base64"].as_str())
                .map_or(0, str::len)
        };
        let length = base.length() + sent.values().map(file).sum::<usize>();
        if length > vy_bygg::wire::MAX_REQUEST_BYTES {
            return failed(&format!(
                "the files are {length} bytes; at most {} MiB",
                vy_bygg::wire::MAX_REQUEST_BYTES >> 20
            ));
        }
        let turn = match self.bygg.take_turn(who, length, now) {
            Ok(t) => t,
            Err(no) => return failed(&format!("not built ({}): {}", no.status, reply_text(&no))),
        };
        let request = match Request::over(base.files(), sent, preview) {
            Ok(r) => r,
            Err(why) => return failed(&format!("the files do not hold: {why}")),
        };
        self.notes_build(who, &request, now);
        match self.bygg.queue_turn(turn, request) {
            Ok((job, _)) => self.job_result(who, &job, now),
            Err(no) => failed(&format!("not built ({}): {}", no.status, reply_text(&no))),
        }
    }

    /// Wait for the job `job` of `who`, at most [`WAIT_S`], and say what
    /// came of it: the checks and the compiler's output, and the picture.
    fn job_result(&self, who: &Who, job: &str, now: u64) -> Value {
        let done = self.bygg.wait(who, job, Duration::from_secs(WAIT_S));
        let look = match self.bygg.look(who, job, now) {
            Ok(l) => l,
            Err(no) => return failed(&reply_text(&no)),
        };
        if look.state == "draft" {
            return said(
                &format!("job: {job}\nstate: draft\nNobody has built it: vy_build with from: \"{job}\" does, and vy_preview with read gives the text of its sources."),
                false,
            );
        }
        let Some(b) = look.built.filter(|_| done) else {
            return said(
                &format!(
                    "job: {job}\nstate: {}{}\nNot done after {WAIT_S} s: call vy_preview with this job to wait for it again.",
                    look.state,
                    if look.state == "queued" {
                        format!(" ({} before it)", look.queue)
                    } else {
                        String::new()
                    }
                ),
                false,
            );
        };
        let p = &look.request.preview;
        let mut out = format!(
            "job: {job}\nstate: {}\n{}\nbuilt against vy-sdk {} in {:.1} s\n",
            look.state,
            if b.ok {
                "It holds: vy_publish publishes this job, once the picture is what it should be."
            } else {
                "It does not hold: fix what the output says and vy_build again."
            },
            b.sdk,
            b.seconds,
        );
        if let Some(m) = &b.module {
            out.push_str(&format!(
                "module: {} bytes, sha256 {}\n",
                m.len(),
                vy_manifest::Hash::of(m).hex()
            ));
        }
        if !b.abi.is_empty() {
            out.push_str(&format!("\nABI check:\n{}\n", b.abi.trim_end()));
        }
        if !b.frames.is_empty() {
            out.push_str(&format!(
                "\nThe draft and the frames against the 8 ms budget:\n{}\n",
                b.frames.trim_end()
            ));
        }
        out.push_str(&format!(
            "\nThe compiler's output:\n{}\n",
            if b.log.trim().is_empty() {
                "(nothing)"
            } else {
                b.log.trim_end()
            }
        ));
        match &b.preview {
            Some(_) => out.push_str(&format!(
                "\nThe picture below: {}x{} after at most {} frames, granted {}.\n",
                p.width,
                p.height,
                p.frames,
                if p.grant.is_empty() {
                    "nothing".to_string()
                } else {
                    p.grant.join(", ")
                }
            )),
            None => out.push_str("\nNo picture: the page could not be drawn.\n"),
        }
        let result = said(&out, !b.ok);
        match &b.preview {
            Some(png) => pictured(result, png),
            None => result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each part of the handbook fits in one answer, and together they
    /// are the whole handbook.
    #[test]
    fn the_handbook_comes_in_parts_that_fit() {
        let parts = handbook_parts();
        assert!(parts.len() >= 12, "{}", parts.len());
        for (k, (title, text)) in parts.iter().enumerate() {
            assert!(
                text.chars().count() < MAX_RESULT_CHARS,
                "part {k} ({title}) is {} characters",
                text.chars().count()
            );
            if k > 0 {
                assert!(title.starts_with(&format!("Del {k}: ")), "{title}");
                assert!(text.starts_with(&format!("# Del {k}: ")), "{k}");
            }
        }
        let total: usize = parts.iter().map(|(_, t)| t.len()).sum();
        assert!(total + 200 > HANDBOOK.trim().len() - parts.len() * 4);
    }

    /// The tools are listed in one order, each with a schema and the hints
    /// the plan gives it: the ones that change nothing say so.
    #[test]
    fn the_tools_and_their_hints() {
        let tools = list(true);
        let mut names: Vec<&str> = tools
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
        // The smithy's come last, and only with a smithy.
        assert_eq!(names.split_off(7), ["vy_recipe_guide", "vy_smith"]);
        assert_eq!(list(false).as_array().unwrap().len(), 7);
        assert_eq!(
            names,
            [
                "vy_handbook",
                "vy_new_page",
                "vy_build",
                "vy_preview",
                "vy_publish",
                "vy_pages",
                "vy_unpublish"
            ]
        );
        for t in tools.as_array().unwrap() {
            assert_eq!(t["inputSchema"]["type"], "object");
            let read_only = matches!(
                t["name"].as_str().unwrap(),
                "vy_handbook" | "vy_new_page" | "vy_preview" | "vy_pages" | "vy_recipe_guide"
            );
            assert_eq!(t["annotations"]["readOnlyHint"], read_only, "{}", t["name"]);
        }
        assert!(INSTRUCTIONS.len() < 2000);
        assert_eq!(instructions(false), INSTRUCTIONS);
        let with = instructions(true);
        assert!(with.len() < 2000 && with.contains("vy_smith") && !with.contains("Higgsfield"));
        assert!(with.ends_with("nothing else of the person's."));
    }
}
