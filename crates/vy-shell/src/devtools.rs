//! Devtools (F12, SPEC-11.4.1): a panel the shell draws at the right of
//! the window, beside the page area (the page gets the narrower area; the
//! panel is chrome, SPEC-9.6.1). Five panes: "Display list" (the current
//! frame's ops with counts and bytes; selecting one outlines its rectangle
//! over the page), "Semantik" (the tree with roles, ids, text and the focus
//! mark), "Logg" (the page's log with level and frame number),
//! "Inspelning" (record the session of a tab process to a file and replay
//! one; the main process writes and reads the file, the tab process stays
//! locked down) and "Studio" (live reload of localhost pages, a link to
//! Studio, "Rensa cache", which empties the compilation cache, and "Rensa
//! sidans lagring", which removes what the page's origin has saved).
//!
//! Everything here turns what the shell has into lines of text; the shell
//! does what a line's [`Command`] says, and `chrome::draw_devtools` draws
//! the lines.

use crate::chrome::Rect;
use std::path::PathBuf;
use vy_render::TextEngine;
use vy_runtime::SemNode;

/// Width of the panel in logical pixels (less in a narrow window).
pub const PANEL_W: f32 = 440.0;
/// Height of the pane tabs at the panel's top.
pub const HEADER_H: f32 = 30.0;
/// Height of a line.
pub const LINE_H: f32 = 16.0;
/// Most lines a pane lists (a frame may have 65 536 ops).
pub const MAX_LINES: usize = 4000;
/// Where "Öppna Studio" goes: the m4/dev daemon serves Studio there.
pub const STUDIO_ADDRESS: &str = "vy://localhost:8081/";
/// How often live reload asks a localhost page's server whether the page
/// changed (a conditional GET, SPEC-7.3.2).
pub const LIVE_RELOAD_MS: i64 = 500;

/// A pane of the panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pane {
    /// The current frame's ops.
    DisplayList,
    /// The semantic tree.
    Semantic,
    /// The page's log.
    Log,
    /// Record and replay.
    Recording,
    /// Live reload and Studio.
    Studio,
    /// What the window's frames took.
    Pace,
}

impl Pane {
    /// The panes in tab order.
    pub const ALL: [Pane; 6] = [
        Pane::DisplayList,
        Pane::Semantic,
        Pane::Log,
        Pane::Recording,
        Pane::Studio,
        Pane::Pace,
    ];

    /// The tab's label.
    pub fn label(self) -> &'static str {
        match self {
            Pane::DisplayList => "Display list",
            Pane::Semantic => "Semantik",
            Pane::Log => "Logg",
            Pane::Recording => "Inspelning",
            Pane::Studio => "Studio",
            Pane::Pace => "Bildtid",
        }
    }
}

/// What a click on a line does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    /// Select (or unselect) op `n` of the frame: its outline over the page.
    SelectOp(usize),
    /// Record the active tab's session from a fresh load.
    StartRecording,
    /// Stop recording; the file is complete.
    StopRecording,
    /// Replay a recording in a new tab.
    Replay(PathBuf),
    /// Live reload of localhost pages on or off.
    ToggleLiveReload,
    /// Open Studio in a new tab.
    OpenStudio,
    /// Empty the compilation cache: every module compiles at its next
    /// load (SPEC-9.4.2).
    ClearCache,
    /// Remove what the active page's origin has saved (SPEC-5.2.9) and
    /// load the page again; the shell asks first.
    ClearStorage,
}

/// One line of a pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// What it says.
    pub text: String,
    /// Drawn stronger (a heading, the selected op, the focused node).
    pub strong: bool,
    /// What a click does, if anything.
    pub command: Option<Command>,
}

impl Line {
    /// A line of plain text.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            strong: false,
            command: None,
        }
    }

    /// A heading.
    pub fn strong(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            strong: true,
            command: None,
        }
    }

    /// A line a click acts on.
    pub fn button(text: impl Into<String>, command: Command) -> Self {
        Self {
            text: text.into(),
            strong: false,
            command: Some(command),
        }
    }
}

/// An op of the frame as the panel lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct OpInfo {
    /// The opcode's name (appendix C).
    pub name: &'static str,
    /// Its bytes in the list.
    pub bytes: usize,
    /// Its arguments, short.
    pub detail: String,
    /// The rectangle it covers, in page coordinates, when known without
    /// laying out text.
    pub rect: Option<Rect>,
}

/// Text cut to `max` characters with an ellipsis.
fn short(s: &str, max: usize) -> String {
    let mut out: String = s.chars().take(max).collect();
    if s.chars().count() > max {
        out.push('…');
    }
    out.replace('\n', "⏎")
}

/// The ops of a display list (appendix C), in order; empty for a list
/// that does not decode.
pub fn ops(display_list: &[u8]) -> Vec<OpInfo> {
    let Ok(ops) = vy_dl::decode(display_list) else {
        return Vec::new();
    };
    ops.into_iter()
        .map(|op| match op {
            vy_dl::Op::Rect {
                x,
                y,
                w,
                h,
                radius,
                color,
            } => OpInfo {
                name: "RECT",
                bytes: 25,
                detail: format!("{x:.0},{y:.0} {w:.0}×{h:.0} r{radius:.0} #{color:08X}"),
                rect: Some(Rect::new(x, y, w, h)),
            },
            vy_dl::Op::Text {
                x,
                y,
                max_w,
                style_id,
                text,
            } => OpInfo {
                name: "TEXT",
                bytes: 17 + text.len(),
                detail: format!(
                    "{x:.0},{y:.0} w{max_w:.0} stil {style_id} «{}»",
                    short(&String::from_utf8_lossy(&text), 40)
                ),
                rect: None,
            },
            vy_dl::Op::Scene(sc) => OpInfo {
                name: "SCENE",
                bytes: vy_dl::SCENE_BYTES,
                detail: format!(
                    "fokal {:.0} dimma {:.0}–{:.0} skugga r{:.0}",
                    sc.focal, sc.fog_start, sc.fog_full, sc.shadow_radius
                ),
                rect: None,
            },
            vy_dl::Op::Mesh(m) => OpInfo {
                name: "MESH",
                bytes: vy_dl::MESH_BYTES,
                detail: format!(
                    "modell {} bild {} glans {:.2} flaggor {}",
                    m.model, m.image, m.gloss, m.flags
                ),
                rect: None,
            },
            vy_dl::Op::Look(l) => OpInfo {
                name: "LOOK",
                bytes: vy_dl::LOOK_BYTES,
                detail: format!(
                    "exponering {:.2} glöd {:.2} från {:.2} dis {:.2}",
                    l.exposure, l.bloom, l.bloom_from, l.haze
                ),
                rect: None,
            },
            vy_dl::Op::Light(l) => OpInfo {
                name: "LIGHT",
                bytes: vy_dl::LIGHT_BYTES,
                detail: format!(
                    "vid {:.1},{:.1},{:.1} färg {:.1},{:.1},{:.1} räckvidd {:.1}",
                    l.at[0], l.at[1], l.at[2], l.color[0], l.color[1], l.color[2], l.reach
                ),
                rect: None,
            },
            vy_dl::Op::Glass(g) => OpInfo {
                name: "GLASS",
                bytes: vy_dl::GLASS_BYTES,
                detail: format!(
                    "modell {} bild {} täcker {:.2} flaggor {}",
                    g.model, g.image, g.opacity, g.flags
                ),
                rect: None,
            },
            vy_dl::Op::Shade(sh) => OpInfo {
                name: "SHADE",
                bytes: vy_dl::SHADE_BYTES,
                detail: format!(
                    "vrår {:.2} m styrka {:.2} mjuk {} skarp {} strålar {:.2}",
                    sh.ao_radius, sh.ao_strength, sh.soft, sh.sharp, sh.shafts
                ),
                rect: None,
            },
            vy_dl::Op::Grade(gr) => OpInfo {
                name: "GRADE",
                bytes: vy_dl::GRADE_BYTES,
                detail: format!(
                    "mättnad {:.2} kontrast {:.2} värme {:.2} hörn {:.2} skärpa {:.2}",
                    gr.saturation, gr.contrast, gr.warmth, gr.vignette, gr.sharpen
                ),
                rect: None,
            },
            // Handles and boxes only: a list never has sealed text (SPEC-9.5.7).
            op @ (vy_dl::Op::Letter(_) | vy_dl::Op::Compose(_) | vy_dl::Op::Find(_)) => {
                let (name, bytes, n, [x, y, w, h]) = op.sealed_box().unwrap_or_default();
                OpInfo {
                    name,
                    bytes,
                    detail: format!("{x:.0},{y:.0} {w:.0}×{h:.0} handtag {n}"),
                    rect: Some(Rect::new(x, y, w, h)),
                }
            }
            vy_dl::Op::Bend(b) => OpInfo {
                name: "BEND",
                bytes: b.bytes(),
                detail: format!("modell {} {} leder", b.mesh.model, b.joints.len()),
                rect: None,
            },
            vy_dl::Op::Sparks(sp) => OpInfo {
                name: "SPARKS",
                bytes: sp.bytes(),
                detail: format!(
                    "{} gnistor bild {}{}",
                    sp.sparks.len(),
                    sp.image,
                    if i32::from(sp.flags) & vy_abi::m3::ADDITIVE != 0 {
                        " adderande"
                    } else {
                        ""
                    }
                ),
                rect: None,
            },
            vy_dl::Op::Trail(t) => OpInfo {
                name: "TRAIL",
                bytes: t.bytes(),
                detail: format!("{} punkter bild {}", t.points.len(), t.image),
                rect: None,
            },
            vy_dl::Op::Toon(t) => OpInfo {
                name: "TOON",
                bytes: vy_dl::TOON_BYTES,
                detail: format!(
                    "{} toner, linjer {:.1} px, kant {:.3}",
                    t.bands, t.ink, t.edge
                ),
                rect: None,
            },
            vy_dl::Op::Focus(f) => OpInfo {
                name: "FOCUS",
                bytes: vy_dl::FOCUS_BYTES,
                detail: format!(
                    "skarpt på {:.1}, mjukt {:.2}, storlek {}",
                    f.distance, f.blur, f.size
                ),
                rect: None,
            },
            vy_dl::Op::Sheer(s) => OpInfo {
                name: "SHEER",
                bytes: vy_dl::SHEER_BYTES,
                detail: format!("bild {}, genomsken {:.2}", s.image, s.amount),
                rect: None,
            },
            vy_dl::Op::Clouds(c) => OpInfo {
                name: "CLOUDS",
                bytes: vy_dl::CLOUDS_BYTES,
                detail: format!(
                    "bild {}, skala {:.1}, flyttad ({:.2}, {:.2}), styrka {:.2}",
                    c.image, c.scale, c.x, c.z, c.strength
                ),
                rect: None,
            },
            vy_dl::Op::Wind(w) => OpInfo {
                name: "WIND",
                bytes: vy_dl::WIND_BYTES,
                detail: format!(
                    "bild {}, vind ({:.2}, {:.2}), fas {:.2}",
                    w.image, w.x, w.z, w.phase
                ),
                rect: None,
            },
            vy_dl::Op::Far(f) => OpInfo {
                name: "FAR",
                bytes: vy_dl::FAR_BYTES,
                detail: format!(
                    "mitt ({:.1}, {:.1}, {:.1}), radie {:.1}, räckvidd {:.1}",
                    f.centre[0], f.centre[1], f.centre[2], f.radius, f.reach
                ),
                rect: None,
            },
            vy_dl::Op::Mirror(m) => OpInfo {
                name: "MIRROR",
                bytes: vy_dl::MIRROR_BYTES,
                detail: format!("plan {:.2}, krusning {:.1}", m.height, m.ripple),
                rect: None,
            },
            vy_dl::Op::Cut(c) => OpInfo {
                name: "CUT",
                bytes: vy_dl::CUT_BYTES,
                detail: format!("bild {}, kant {:.2}", c.image, c.edge),
                rect: None,
            },
            vy_dl::Op::Matter(m) => OpInfo {
                name: "MATTER",
                bytes: vy_dl::MATTER_BYTES,
                detail: format!("bild {}, karta {}, sken {:.1}", m.image, m.map, m.glow),
                rect: None,
            },
            vy_dl::Op::Many(m) => OpInfo {
                name: "MANY",
                bytes: vy_abi::m3::many_bytes(m.instances.len() as u32) as usize,
                detail: format!("modell {}, {} gånger", m.model, m.instances.len()),
                rect: None,
            },
            vy_dl::Op::Water(w) => OpInfo {
                name: "WATER",
                bytes: vy_dl::WATER_BYTES,
                detail: format!("modell {}, tid {:.2}", w.model, w.time),
                rect: None,
            },
            vy_dl::Op::Air(a) => OpInfo {
                name: "AIR",
                bytes: vy_dl::AIR_BYTES,
                detail: format!("dimma under {:.1}, tunnare var {:.1}", a.base, a.falloff),
                rect: None,
            },
            vy_dl::Op::Rim(r) => OpInfo {
                name: "RIM",
                bytes: vy_dl::RIM_BYTES,
                detail: format!("bild {}, styrka {:.2}, bredd {:.2}", r.image, r.strength, r.width),
                rect: None,
            },
            vy_dl::Op::Relief(r) => OpInfo {
                name: "RELIEF",
                bytes: vy_dl::RELIEF_BYTES,
                detail: format!("bild {} djup {:.3} m", r.image, r.depth),
                rect: None,
            },
            vy_dl::Op::Image {
                x,
                y,
                w,
                h,
                resource_id,
                fit,
            } => OpInfo {
                name: "IMAGE",
                bytes: 20,
                detail: format!("{x:.0},{y:.0} {w:.0}×{h:.0} resurs {resource_id} fit {fit}"),
                rect: Some(Rect::new(x, y, w, h)),
            },
            vy_dl::Op::Path {
                color,
                stroke_w,
                cmds,
            } => {
                let mut pts: Vec<(f32, f32)> = Vec::new();
                let mut words = 0usize;
                for c in &cmds {
                    words += 1;
                    match *c {
                        vy_dl::PathCmd::MoveTo(x, y) | vy_dl::PathCmd::LineTo(x, y) => {
                            pts.push((x, y))
                        }
                        vy_dl::PathCmd::QuadTo { ctrl, to } => {
                            // A quad is two commands on the wire (SPEC-C.1.2).
                            words += 1;
                            pts.push(ctrl);
                            pts.push(to);
                        }
                        vy_dl::PathCmd::Close => {}
                    }
                }
                let rect = bbox(&pts);
                OpInfo {
                    name: "PATH",
                    bytes: 11 + 9 * words,
                    detail: format!("{} kommandon, linje {stroke_w:.1} #{color:08X}", cmds.len()),
                    rect,
                }
            }
            vy_dl::Op::ClipPush { x, y, w, h, radius } => OpInfo {
                name: "CLIP_PUSH",
                bytes: 21,
                detail: format!("{x:.0},{y:.0} {w:.0}×{h:.0} r{radius:.0}"),
                rect: Some(Rect::new(x, y, w, h)),
            },
            vy_dl::Op::ClipPop => OpInfo {
                name: "CLIP_POP",
                bytes: 1,
                detail: String::new(),
                rect: None,
            },
            vy_dl::Op::Picture {
                x,
                y,
                w,
                h,
                resource_id,
                src: [sx, sy, sw, sh],
                tint,
            } => OpInfo {
                name: "PICTURE",
                bytes: vy_dl::PICTURE_BYTES,
                detail: format!(
                    "{x:.0},{y:.0} {w:.0}×{h:.0} resurs {resource_id} källa {sx},{sy} {sw}×{sh} #{tint:08x}"
                ),
                rect: Some(Rect::new(x, y, w, h)),
            },
            vy_dl::Op::Sprite {
                x,
                y,
                w,
                h,
                resource_id,
                src: [sx, sy, sw, sh],
                flags,
            } => OpInfo {
                name: "SPRITE",
                bytes: 28,
                detail: format!(
                    "{x:.0},{y:.0} {w:.0}×{h:.0} resurs {resource_id} källa {sx},{sy} {sw}×{sh} spegling {flags}"
                ),
                rect: Some(Rect::new(x, y, w, h)),
            },
        })
        .collect()
}

fn bbox(pts: &[(f32, f32)]) -> Option<Rect> {
    let finite: Vec<_> = pts
        .iter()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect();
    let (first, rest) = finite.split_first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
    for (x, y) in rest {
        x0 = x0.min(*x);
        y0 = y0.min(*y);
        x1 = x1.max(*x);
        y1 = y1.max(*y);
    }
    Some(Rect::new(x0, y0, x1 - x0, y1 - y0))
}

/// The rectangle of op `n`, laying out a `TEXT` op with the page's own
/// styles when that is what it is.
pub fn op_rect(display_list: &[u8], n: usize, text: &mut TextEngine) -> Option<Rect> {
    let op = vy_dl::decode(display_list).ok()?.into_iter().nth(n)?;
    match op {
        vy_dl::Op::Text {
            x,
            y,
            max_w,
            style_id,
            text: bytes,
        } => {
            let size = text
                .measure(style_id, max_w, &String::from_utf8_lossy(&bytes))
                .ok()?;
            Some(Rect::new(x, y, size.w, size.h))
        }
        _ => ops(display_list).into_iter().nth(n).and_then(|o| o.rect),
    }
}

/// The "Display list" pane: totals, counts and bytes per opcode, then
/// every op (up to [`MAX_LINES`]), the selected one strong.
pub fn display_list_lines(display_list: &[u8], selected: Option<usize>) -> Vec<Line> {
    let ops = ops(display_list);
    let mut out = vec![Line::strong(format!(
        "{} opkoder, {} byte",
        ops.len(),
        display_list.len()
    ))];
    let mut kinds: Vec<(&str, usize, usize)> = Vec::new();
    for o in &ops {
        match kinds.iter_mut().find(|k| k.0 == o.name) {
            Some(k) => {
                k.1 += 1;
                k.2 += o.bytes;
            }
            None => kinds.push((o.name, 1, o.bytes)),
        }
    }
    for (name, n, bytes) in kinds {
        out.push(Line::plain(format!("  {name}: {n} st, {bytes} byte")));
    }
    out.push(Line::plain(""));
    for (i, o) in ops.iter().enumerate().take(MAX_LINES) {
        let mut line = Line::button(
            format!("#{i} {} {} ({} B)", o.name, o.detail, o.bytes),
            Command::SelectOp(i),
        );
        line.strong = Some(i) == selected;
        out.push(line);
    }
    if ops.len() > MAX_LINES {
        out.push(Line::plain(format!("… {} till", ops.len() - MAX_LINES)));
    }
    out
}

/// The "Bildtid" pane: what the window's last frames took, as the shell
/// has it from [`crate::pace::Meter`], the heading strong. A pane of its
/// own because its text changes once a second: beside the ops of a page
/// that moves the panel would be drawn again in every frame, and the
/// numbers would be the panel's own cost (granskning 0025:1).
pub fn pace_lines(lines: &[String]) -> Vec<Line> {
    let Some((heading, rest)) = lines.split_first() else {
        return vec![
            Line::strong("Bildtid i fönstret"),
            Line::plain("Fönstret har inte visat någon bild ännu."),
        ];
    };
    let mut out = vec![Line::strong(heading.clone())];
    out.extend(rest.iter().map(Line::plain));
    out
}

/// The "Semantik" pane: the tree indented by nesting (a node under its
/// parent when the parent comes earlier, as the accessibility tree has
/// it), with role, id, text and the focus mark.
pub fn tree_lines(sem: &[SemNode], focus: Option<i32>) -> Vec<Line> {
    if sem.is_empty() {
        return vec![Line::plain("Inget semantiskt träd (otillgänglig).")];
    }
    let mut depth: Vec<usize> = Vec::with_capacity(sem.len());
    let mut out = vec![Line::strong(format!("{} noder", sem.len()))];
    for (i, n) in sem.iter().enumerate().take(MAX_LINES) {
        let parent = sem[..i]
            .iter()
            .position(|p| n.parent_id != 0 && p.id == n.parent_id);
        let d = parent.map_or(0, |p| depth[p] + 1).min(12);
        depth.push(d);
        let focused = focus == Some(n.id);
        let mut line = Line::plain(format!(
            "{}{}{} #{}{}",
            "  ".repeat(d),
            if focused { "▶ " } else { "" },
            vy_abi::role::name(n.role).unwrap_or("?"),
            n.id,
            if n.text.is_empty() {
                String::new()
            } else {
                format!(" «{}»", short(&n.text, 48))
            }
        ));
        line.strong = focused;
        out.push(line);
    }
    out
}

/// The "Logg" pane: the page's log lines with the frame each came in.
pub fn log_lines(logs: &[(u64, String)]) -> Vec<Line> {
    if logs.is_empty() {
        return vec![Line::plain("Inga loggrader.")];
    }
    logs.iter()
        .rev()
        .take(MAX_LINES)
        .rev()
        .map(|(frame, l)| Line::plain(format!("frame {frame} {l}")))
        .collect()
}

/// The "Inspelning" pane.
pub fn recording_lines(
    recording: Option<&std::path::Path>,
    can_record: bool,
    recordings: &[(PathBuf, u64)],
    status: &str,
) -> Vec<Line> {
    let mut out = vec![Line::strong("Inspelning av flikens session (SPEC-11.4.1)")];
    match (recording, can_record) {
        (Some(p), _) => out.push(Line::button(
            format!("■ Stoppa inspelningen ({})", file_name(p)),
            Command::StopRecording,
        )),
        (None, true) => out.push(Line::button(
            "● Spela in från en ny laddning av sidan",
            Command::StartRecording,
        )),
        (None, false) => out.push(Line::plain(
            "Inspelning kräver en sida i en egen flikprocess.",
        )),
    }
    if !status.is_empty() {
        out.push(Line::plain(status));
    }
    out.push(Line::plain(""));
    out.push(Line::strong("Spela upp"));
    if recordings.is_empty() {
        out.push(Line::plain("Inga inspelningar ännu."));
    }
    for (p, size) in recordings {
        out.push(Line::button(
            format!("▶ {} ({size} byte)", file_name(p)),
            Command::Replay(p.clone()),
        ));
    }
    out
}

/// The "Studio" pane: live reload, the way to Studio, the client's
/// compilation cache with the way to empty it (`code_cache`: the client
/// keeps one in this run), and the way to clear the storage of the
/// active page's origin (`origin`; a local file has none and nothing
/// saved). `note` is what the last action here did.
pub fn studio_lines(
    live_reload: bool,
    code_cache: bool,
    origin: Option<&str>,
    note: &str,
) -> Vec<Line> {
    let mut out = vec![
        Line::strong("Studio"),
        Line::button(
            format!(
                "[{}] Live-omladdning (localhost)",
                if live_reload { "x" } else { " " }
            ),
            Command::ToggleLiveReload,
        ),
        Line::plain(format!(
            "    frågar servern var {LIVE_RELOAD_MS} ms (villkorlig GET) och laddar om vid ändring"
        )),
        Line::button(
            format!("Öppna Studio ({STUDIO_ADDRESS})"),
            Command::OpenStudio,
        ),
        Line::plain(""),
        Line::strong("Cache"),
    ];
    if code_cache {
        out.push(Line::button(
            "Rensa cache (kompilerad kod)",
            Command::ClearCache,
        ));
        out.push(Line::plain(
            "    tar bort sparad maskinkod för moduler; sidor kompileras om vid nästa laddning",
        ));
    } else {
        out.push(Line::plain("Ingen kompileringscache i den här körningen."));
    }
    out.push(Line::plain(""));
    out.push(Line::strong("Lagring"));
    match origin {
        Some(origin) => {
            out.push(Line::button(
                format!("Rensa sidans lagring ({origin})"),
                Command::ClearStorage,
            ));
            out.push(Line::plain(
                "    tar bort allt sidan har sparat hos klienten och laddar om den; frågar först",
            ));
        }
        None => out.push(Line::plain(
            "Sidan har ingen lagring att rensa (ingen vy://-adress).",
        )),
    }
    if !note.is_empty() {
        out.push(Line::plain(note));
    }
    out
}

fn file_name(p: &std::path::Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| p.display().to_string())
}

/// The recordings in `dir`, newest first (at most ten), with sizes.
pub fn list_recordings(dir: &std::path::Path) -> Vec<(PathBuf, u64)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = entries
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "vyrec"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.len(), m.modified().ok()?))
        })
        .collect();
    files.sort_by(|a, b| b.2.cmp(&a.2).then(b.0.cmp(&a.0)));
    files.into_iter().take(10).map(|(p, s, _)| (p, s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<u8> {
        let mut dl = vy_dl::DisplayList::new();
        dl.begin().unwrap();
        dl.rect(1.0, 2.0, 30.0, 40.0, 0.0, 0xFF0000FF).unwrap();
        dl.clip_push(0.0, 0.0, 100.0, 100.0, 4.0).unwrap();
        dl.text(5.0, 6.0, 0.0, 1, "Hej".as_bytes()).unwrap();
        dl.clip_pop().unwrap();
        dl.rect(9.0, 9.0, 1.0, 1.0, 0.0, 0x00FF00FF).unwrap();
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// SPEC-11.4.1, SPEC-C.1.1: the "Display list" pane lists the frame's
    /// ops in order with their bytes per appendix C, counts per opcode and
    /// the total; a line selects its op, whose rectangle is known (a text
    /// op's from the page's own text engine).
    #[test]
    fn spec_11_4_1_display_list_pane() {
        let bytes = list();
        let o = ops(&bytes);
        let names: Vec<&str> = o.iter().map(|o| o.name).collect();
        assert_eq!(names, ["RECT", "CLIP_PUSH", "TEXT", "CLIP_POP", "RECT"]);
        assert_eq!(
            o.iter().map(|o| o.bytes).sum::<usize>() + 1,
            bytes.len(),
            "every byte but END"
        );
        let lines = display_list_lines(&bytes, Some(2));
        assert_eq!(lines[0].text, format!("5 opkoder, {} byte", bytes.len()));
        assert!(lines.iter().any(|l| l.text == "  RECT: 2 st, 50 byte"));
        let text_line = lines
            .iter()
            .find(|l| l.command == Some(Command::SelectOp(2)))
            .unwrap();
        assert!(text_line.strong && text_line.text.contains("«Hej»"));
        assert_eq!(o[0].rect, Some(Rect::new(1.0, 2.0, 30.0, 40.0)));
        let mut engine = TextEngine::new();
        engine
            .style(vy_abi::font::SANS, 16.0, vy_abi::weight::NORMAL, 0x000000FF)
            .unwrap();
        let r = op_rect(&bytes, 2, &mut engine).unwrap();
        assert_eq!((r.x, r.y), (5.0, 6.0));
        assert!(r.w > 10.0 && r.h > 10.0);
        assert_eq!(op_rect(&bytes, 99, &mut engine), None);
        assert!(display_list_lines(b"garbage", None)[0]
            .text
            .starts_with("0 opkoder"));
    }

    /// SPEC-11.4.1, SPEC-10.1.1: the "Semantik" pane shows the tree with
    /// nesting, roles, ids, text and the focus mark; "Logg" carries the
    /// frame number; "Inspelning" and "Studio" offer their commands.
    #[test]
    fn spec_11_4_1_tree_log_recording_studio_panes() {
        let n = |id, parent_id, role_id, text: &str| SemNode {
            id,
            parent_id,
            role: role_id,
            x: 0.0,
            y: 0.0,
            w: 1.0,
            h: 1.0,
            text: text.into(),
        };
        let sem = vec![
            n(1, 0, vy_abi::role::MAIN, ""),
            n(2, 1, vy_abi::role::HEADING, "Rubrik"),
            n(3, 1, vy_abi::role::TEXTBOX, "Anna"),
        ];
        let lines = tree_lines(&sem, Some(3));
        assert_eq!(lines[0].text, "3 noder");
        assert_eq!(lines[1].text, "main #1");
        assert_eq!(lines[2].text, "  heading #2 «Rubrik»");
        assert_eq!(lines[3].text, "  ▶ textbox #3 «Anna»");
        assert!(lines[3].strong);
        assert!(tree_lines(&[], None)[0].text.contains("otillgänglig"));
        let logs = log_lines(&[(4, "[module info] hej".into())]);
        assert_eq!(logs[0].text, "frame 4 [module info] hej");
        let rec = recording_lines(None, true, &[(PathBuf::from("/x/a.vyrec"), 10)], "");
        assert!(rec
            .iter()
            .any(|l| l.command == Some(Command::StartRecording)));
        assert!(rec
            .iter()
            .any(|l| l.command == Some(Command::Replay(PathBuf::from("/x/a.vyrec")))));
        let rec = recording_lines(Some(std::path::Path::new("/x/b.vyrec")), true, &[], "");
        assert!(rec
            .iter()
            .any(|l| l.command == Some(Command::StopRecording)));
        assert!(recording_lines(None, false, &[], "")
            .iter()
            .all(|l| l.command.is_none()));
        let studio = studio_lines(true, true, Some("vy://docs.example"), "Rensat.");
        assert!(studio[1].text.starts_with("[x] Live-omladdning"));
        assert!(studio
            .iter()
            .any(|l| l.command == Some(Command::OpenStudio)));
        let clear = studio
            .iter()
            .find(|l| l.command == Some(Command::ClearCache))
            .expect("Rensa cache");
        assert!(clear.text.starts_with("Rensa cache"));
        assert_eq!(studio.last().unwrap().text, "Rensat.");
        let storage = studio
            .iter()
            .find(|l| l.command == Some(Command::ClearStorage))
            .expect("Rensa sidans lagring");
        assert_eq!(storage.text, "Rensa sidans lagring (vy://docs.example)");
        assert!(studio_lines(false, false, None, "").iter().all(|l| {
            l.command != Some(Command::ClearCache) && l.command != Some(Command::ClearStorage)
        }));
    }
}
