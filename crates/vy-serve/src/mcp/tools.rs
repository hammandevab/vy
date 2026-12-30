//! The connector's tools (`docs/bygg/README.md`, steg 3), each for the
//! account of the token and nothing else: its own jobs, its own host.
//!
//! | Tool | Does | Only reads |
//! | --- | --- | --- |
//! | `vy_handbook` | the handbook (`docs/BYGGHANDBOK.md`), a part at a time | yes |
//! | `vy_new_page` | a new page's files (`vy_bygg::template`) | yes |
//! | `vy_build` | builds the files (steg 2) and waits, at most [`WAIT_S`]: the errors, the checks and the picture | no |
//! | `vy_preview` | a job again: waits for it, or draws it with another size, frames or grant | yes |
//! | `vy_publish` | publishes a built job as a page of the account | no |
//! | `vy_pages` | the account's host and pages | yes |
//! | `vy_unpublish` | removes a page | no |
//!
//! An answer is at most [`MAX_RESULT_CHARS`] of text, claude.ai's limit for
//! one, and a build's picture besides as an image.

use crate::sidor::{SigningKind, Who};
use crate::Site;
use serde_json::{json, Value};
use std::time::Duration;
use vy_bygg::wire::Request;

/// The handbook, as `vy-dev handbook` makes it.
const HANDBOOK: &str = include_str!("../../../../docs/BYGGHANDBOK.md");
/// The most characters of text in one answer: claude.ai's limit for a tool
/// result, about 150 000.
pub const MAX_RESULT_CHARS: usize = 140_000;
/// The longest a call waits for a build: claude.ai waits 240 s for a
/// tool.
pub const WAIT_S: u64 = 200;

/// What the connector tells an assistant when it connects.
pub const INSTRUCTIONS: &str = "vyber.se builds and publishes Vy pages: WebAssembly modules written in Rust against vy-sdk, which draw themselves through a small host API, with no HTML, CSS or JavaScript, and open in an ordinary browser and in the VyberWeb client. Begin with vy_handbook (part 0 lists the parts; read parts 1 and 2 before you write code). vy_new_page gives a new page's files; change src/lib.rs and manifest.json, then vy_build them: the answer has the compiler's errors, the ABI check, the frame budget and a picture of the page. Look at the picture, and fix what is wrong, before you vy_publish the job: the answer has the address to give the person, and anybody can open it. vy_pages lists the account's pages, and vy_unpublish removes one. You work on the account's own pages only, and nothing else of the person's.";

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
        "frames": {"type": "integer", "minimum": 1, "maximum": 120, "description": "frames run before the picture is taken; 30 when not given"},
        "grant": {"type": "array", "items": {"type": "string"}, "maxItems": 8, "description": "capabilities granted while it is drawn, by name; [\"ime\"] when not given"},
    })
}

/// The tools, in the order they are listed.
pub fn list() -> Value {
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
            "description": "The files of a new page from the template: src/lib.rs (a page with a text field and a button, on vy-sdk) and manifest.json (the draft: name, summary, capabilities, fallback text). Change them and send them to vy_build. Nothing is made on the site.",
            "inputSchema": {
                "type": "object",
                "properties": {"name": {"type": "string", "pattern": "^[a-z][a-z0-9_-]{0,63}$", "description": "the page's name: a-z, 0-9, - and _, starting with a letter; also its address when it is published"}},
                "required": ["name"],
                "additionalProperties": false,
            },
            "annotations": {"title": "Start a new Vy page", "readOnlyHint": true, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "vy_build",
            "title": "Build a Vy page",
            "description": "Build a page's files on the site, against vy-sdk alone, check the module against the ABI and the draft and its frames against the 8 ms budget, and draw it. Waits for the build (at most 200 s) and answers with the job's id, the compiler's output, the checks and a picture of the page. One build at a time per account, 20 an hour. The files are the page's own: src/**/*.rs, manifest.json, the resources it names and data under res/; no Cargo.toml.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "files": {
                        "type": "object",
                        "description": "path to contents: text for src/*.rs and manifest.json, or {\"base64\": \"...\"} for an image or other bytes",
                        "additionalProperties": {"anyOf": [{"type": "string"}, {"type": "object", "properties": {"base64": {"type": "string"}}, "required": ["base64"], "additionalProperties": false}]},
                    },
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
                let Some(page) = str_arg("name").filter(|n| {
                    n.len() <= 64
                        && n.bytes().next().is_some_and(|b| b.is_ascii_lowercase())
                        && n.bytes().all(|b| {
                            b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_'
                        })
                }) else {
                    return Some(failed(
                        "name is a-z, 0-9, - and _, at most 64, starting with a letter",
                    ));
                };
                let files = vy_bygg::template::page(page, &vy_bygg::template::today());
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
                let mut req = json!({"version": 1, "files": files});
                if let Some(p) = args.get("preview").filter(|p| !p.is_null()) {
                    req["preview"] = p.clone();
                }
                self.build_and_wait(who, &req, now)
            }
            "vy_preview" => {
                let Some(job) = str_arg("job") else {
                    return Some(failed("job is needed: the id vy_build gave"));
                };
                let changes: Vec<(&str, Value)> = ["size", "frames", "grant"]
                    .into_iter()
                    .filter_map(|k| args.get(k).filter(|v| !v.is_null()).map(|v| (k, v.clone())))
                    .collect();
                if changes.is_empty() {
                    return Some(self.job_result(who, job, now));
                }
                let look = match self.bygg.look(who, job, now) {
                    Ok(l) => l,
                    Err(no) => return Some(failed(&reply_text(&no))),
                };
                let mut req: Value =
                    serde_json::from_slice(&look.request.to_json()).unwrap_or_default();
                for (k, v) in changes {
                    req["preview"][k] = v;
                }
                self.build_and_wait(who, &req, now)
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
            _ => return None,
        })
    }

    /// Queue the build `req` (`vy_bygg::wire::Request`'s JSON) for `who`
    /// and answer as [`Site::job_result`] does. With the account's turn,
    /// as `/_vy/bygg/build` takes it: one build at a time, and each turn
    /// counted against the hour and the day whatever becomes of it.
    fn build_and_wait(&self, who: &Who, req: &Value, now: u64) -> Value {
        let body = serde_json::to_vec(req).unwrap_or_default();
        let turn = match self.bygg.take_turn(who, body.len(), now) {
            Ok(t) => t,
            Err(no) => return failed(&format!("not built ({}): {}", no.status, reply_text(&no))),
        };
        let request = match Request::from_json(&body) {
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
        let mut result = said(&out, !b.ok);
        if let Some(png) = &b.preview {
            if let Some(content) = result["content"].as_array_mut() {
                content.push(json!({
                    "type": "image",
                    "data": vy_bygg::wire::base64(png),
                    "mimeType": "image/png",
                }));
            }
        }
        result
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
        let tools = list();
        let names: Vec<&str> = tools
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap())
            .collect();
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
                "vy_handbook" | "vy_new_page" | "vy_preview" | "vy_pages"
            );
            assert_eq!(t["annotations"]["readOnlyHint"], read_only, "{}", t["name"]);
        }
        assert!(INSTRUCTIONS.len() < 2000);
    }
}
