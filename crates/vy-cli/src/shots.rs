//! `vy-cli shots`: many pictures of a page, and what every frame cost, out of
//! one build of it.
//!
//! One who makes a page looks at it again and again: at noon and at night, on
//! a phone, in the middle of a fight. Each line of a list is such a picture:
//!
//! ```text
//! # name     window     what is done, in order
//! menu       1280x800   until:Spela
//! fight      1280x800   until:Spela tap:Spela down:W wait90 up:W click:640,400 wait20 shot wait60
//! phone      844x390@3  place=town hour=20 until:Spela tap:Spela wait120
//! ```
//!
//! What is done is words with a space between: see [`Do`]. A last `shot` is
//! taken if the line does not end with one. `key=value` is told to the page
//! before it starts, when it is built with vy-sdk's feature `shots`
//! (`vy_sdk::shots::said`). There is no window and no GPU, and the same line
//! gives the same picture, byte for byte.

use std::fmt::Write as _;
use std::path::Path;

use anyhow::{anyhow, bail, Context, Result};
use vy_abi::{button, event as kind};
use vy_manifest::Package;
use vy_render::{diff_ratio, RgbaImage};
use vy_runtime::{Options, Resource, Runtime, Storage};

use crate::conformance::EachFrame;

/// Something that is done to the page.
#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    /// `wait90`: so many frames.
    Wait(u32),
    /// `until:Spela`: frames until a node of the semantic tree says so, or
    /// has it in what it says; 3 000 at most.
    Until(String),
    /// `shot`: a picture.
    Shot,
    /// `down:W`, `up:W` and `press:W`, which is both with two frames between.
    Key(i32, Held),
    /// `move:x,y`, `click:x,y`, and `button2:x,y` for another button.
    Pointer(f32, f32, i32),
    /// `tap:Spela`: a click in the middle of the node that says so.
    Tap(String),
    /// `hold1` and `free1`: a button of the mouse, where it is.
    Button(i32, bool),
    /// `mouse:dx,dy`: a locked mouse moves so far.
    Mouse(f32, f32),
    /// `pad:A+LB`, `pad:left=0,-1`, `pad:`: what a gamepad says from now on.
    Pad(i32, [f32; 4]),
    /// `text:Åsa`: written.
    Text(String),
    /// `size:844x390@3`: another window.
    Size(u32, u32, f32),
    /// `again`: the page is shut and opened, with what it had kept.
    Again,
}

/// What is done to a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// It goes down.
    Down,
    /// It goes up.
    Up,
    /// Both.
    Press,
}

/// A line of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// What the pictures are called.
    pub name: String,
    /// The window: logical pixels, and physical ones to each.
    pub size: (u32, u32, f32),
    /// What the page is told before it starts.
    pub said: Vec<(String, String)>,
    /// What is done.
    pub does: Vec<Do>,
}

fn size(text: &str) -> Result<(u32, u32, f32)> {
    let (size, scale) = text.split_once('@').unwrap_or((text, "1"));
    let (w, h) = crate::parse_size(size)?;
    let scale: f32 = scale
        .parse()
        .map_err(|_| anyhow!("{scale:?} is no scale"))?;
    if !(0.5..=4.0).contains(&scale) || w > 4096 || h > 4096 {
        bail!("{text}: a window is at most 4096x4096, at a scale of 0.5 to 4");
    }
    Ok((w, h, scale))
}

fn two(text: &str) -> Result<(f32, f32)> {
    let read = |v: &str| v.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    text.split_once(',')
        .and_then(|(a, b)| Some((read(a)?, read(b)?)))
        .ok_or_else(|| anyhow!("{text:?} is not two numbers with a comma between"))
}

/// The key called `name`: a letter, a digit, a name, or `0x4F`.
fn key(name: &str) -> Result<i32> {
    let one = name.as_bytes();
    Ok(match (one, name.to_ascii_lowercase().as_str()) {
        ([c], _) if c.is_ascii_alphabetic() => i32::from(c.to_ascii_uppercase() - b'A') + 0x04,
        ([b'0'], _) => 0x27,
        ([c], _) if c.is_ascii_digit() => i32::from(c - b'1') + 0x1E,
        (_, "enter") => 0x28,
        (_, "escape" | "esc") => 0x29,
        (_, "tab") => 0x2B,
        (_, "space") => 0x2C,
        (_, "right") => 0x4F,
        (_, "left") => 0x50,
        (_, "down") => 0x51,
        (_, "up") => 0x52,
        (_, "ctrl") => 0xE0,
        (_, "shift") => 0xE1,
        (_, low) => low
            .strip_prefix("0x")
            .and_then(|hex| i32::from_str_radix(hex, 16).ok())
            .ok_or_else(|| {
                anyhow!("{name:?} is no key: a letter, a digit, enter, space, …, 0x4F")
            })?,
    })
}

fn pad(text: &str) -> Result<Do> {
    let (mut buttons, mut sticks) = (0, [0.0; 4]);
    for part in text.split('+').filter(|p| !p.is_empty()) {
        if let Some(way) = part.strip_prefix("left=") {
            (sticks[0], sticks[1]) = two(way)?;
        } else if let Some(way) = part.strip_prefix("right=") {
            (sticks[2], sticks[3]) = two(way)?;
        } else {
            use vy_abi::pad;
            buttons |= match part.to_ascii_uppercase().as_str() {
                "A" => pad::SOUTH,
                "B" => pad::EAST,
                "X" => pad::WEST,
                "Y" => pad::NORTH,
                "LB" => pad::LEFT_SHOULDER,
                "RB" => pad::RIGHT_SHOULDER,
                "START" => pad::START,
                "SELECT" => pad::SELECT,
                "UP" => pad::UP,
                "DOWN" => pad::DOWN,
                "LEFT" => pad::LEFT,
                "RIGHT" => pad::RIGHT,
                _ => bail!("{part:?} is no button of a gamepad"),
            };
        }
    }
    Ok(Do::Pad(buttons, sticks))
}

impl Do {
    fn read(word: &str) -> Result<Do> {
        // A text may have a space in it, written as an underscore.
        let text = |s: &str| s.replace('_', " ");
        match word {
            "shot" => return Ok(Do::Shot),
            "again" => return Ok(Do::Again),
            _ => {}
        }
        for (name, down) in [("hold", true), ("free", false)] {
            if let Some(n) = word.strip_prefix(name).and_then(|n| n.parse().ok()) {
                if (1..=5).contains(&n) {
                    return Ok(Do::Button(n, down));
                }
            }
        }
        if let Some(n) = word.strip_prefix("wait").and_then(|n| n.parse().ok()) {
            return Ok(Do::Wait(n));
        }
        let (what, of) = word
            .split_once(':')
            .ok_or_else(|| anyhow!("{word:?} is nothing one can do"))?;
        Ok(match what {
            "until" => Do::Until(text(of)),
            "tap" => Do::Tap(text(of)),
            "text" => Do::Text(text(of)),
            "down" => Do::Key(key(of)?, Held::Down),
            "up" => Do::Key(key(of)?, Held::Up),
            "press" => Do::Key(key(of)?, Held::Press),
            "move" => two(of).map(|(x, y)| Do::Pointer(x, y, 0))?,
            "click" => two(of).map(|(x, y)| Do::Pointer(x, y, 1))?,
            "mouse" => two(of).map(|(x, y)| Do::Mouse(x, y))?,
            "pad" => pad(of)?,
            "size" => size(of).map(|(w, h, s)| Do::Size(w, h, s))?,
            _ => match what.strip_prefix("button").and_then(|n| n.parse().ok()) {
                Some(n @ 1..=5) => two(of).map(|(x, y)| Do::Pointer(x, y, n))?,
                _ => bail!("{word:?} is nothing one can do"),
            },
        })
    }
}

/// The lines of a list: a name, a window, and what is done.
pub fn lines(text: &str) -> Result<Vec<Line>> {
    let mut out: Vec<Line> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let read = || -> Result<Line> {
            let mut words = line.split_whitespace();
            let (Some(name), Some(window)) = (words.next(), words.next()) else {
                bail!("a name and a window, WxH, come first");
            };
            if !name
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
                || name.starts_with('.')
            {
                bail!("{name:?}: a name is letters, digits, - and _");
            }
            let (mut said, mut does) = (Vec::new(), Vec::new());
            for word in words {
                match word.split_once('=') {
                    Some((key, value)) if !key.contains(':') => {
                        said.push((key.to_string(), value.replace('_', " ")));
                    }
                    _ => does.push(Do::read(word)?),
                }
            }
            if does.last() != Some(&Do::Shot) {
                does.push(Do::Shot);
            }
            Ok(Line {
                name: name.to_string(),
                size: size(window)?,
                said,
                does,
            })
        };
        let line = read().with_context(|| format!("line {}", n + 1))?;
        if out.iter().any(|l| l.name == line.name) {
            bail!("line {}: {} is there twice", n + 1, line.name);
        }
        out.push(line);
    }
    Ok(out)
}

/// The block vy-sdk's feature `shots` puts in a module, marker included.
const MARKER: &[u8] = b"VY-SHOTS-SAID ";
const BLOCK: usize = 512;

/// The module with what it is told written in.
fn told(module: &[u8], said: &[(String, String)]) -> Result<Vec<u8>> {
    let mut module = module.to_vec();
    if said.is_empty() {
        return Ok(module);
    }
    let at = module
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or_else(|| {
            anyhow!(
                "the page is not built to be told anything: {}=… takes vy-sdk's feature `shots`",
                said[0].0
            )
        })?;
    let text: Vec<String> = said.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let text = text.join("|");
    let room = BLOCK - MARKER.len();
    if text.len() > room || text.contains('\0') {
        bail!("a page is told {room} bytes at most");
    }
    let block = &mut module[at + MARKER.len()..at + BLOCK];
    block.fill(b' ');
    block[..text.len()].copy_from_slice(text.as_bytes());
    Ok(module)
}

/// A picture, and what stood in it.
#[derive(Debug)]
pub struct Shot {
    /// The picture.
    pub image: RgbaImage,
    /// What each node of the semantic tree says, in order.
    pub says: Vec<String>,
}

/// What came of a line.
#[derive(Debug)]
pub struct Ran {
    /// The pictures, in order.
    pub shots: Vec<Shot>,
    /// What each frame cost.
    pub frames: Vec<EachFrame>,
    /// What the page and the client logged.
    pub logs: Vec<String>,
}

/// A page that is run, with the time and what its player holds.
struct Playing {
    rt: Runtime,
    frames: Vec<EachFrame>,
    at: (f32, f32),
    buttons: i32,
    asks: bool,
}

const X100: f32 = 100.0;
/// The most frames `until` waits.
const UNTIL: u32 = 3_000;

impl Playing {
    fn event(&mut self, kind: i32, a: i32, b: i32, c: i32, d: i32) -> Result<()> {
        self.asks |= self
            .rt
            .event(kind, a, b, c, d)
            .map_err(|e| anyhow!("{e}"))?;
        Ok(())
    }

    /// A frame, when the page wants one: false when it stands still.
    fn frame(&mut self) -> Result<bool> {
        self.asks = false;
        if !self.rt.wants_frame() {
            return Ok(false);
        }
        self.rt.frame().map_err(|e| anyhow!("{e}"))?;
        self.frames.push(EachFrame::of(&self.rt));
        Ok(true)
    }

    fn node(&self, text: &str) -> Option<(f32, f32)> {
        let all = self.rt.semantic_tree();
        let found = all
            .iter()
            .find(|n| n.text == text)
            .or_else(|| all.iter().find(|n| n.text.contains(text)))?;
        Some((found.x + 0.5 * found.w, found.y + 0.5 * found.h))
    }

    fn press(&mut self, n: i32, down: bool) -> Result<()> {
        let bit = button::mask(n);
        let (kind, buttons) = if down {
            (kind::POINTER_DOWN, self.buttons | bit)
        } else {
            (kind::POINTER_UP, self.buttons & !bit)
        };
        self.buttons = buttons;
        let (x, y) = self.at;
        self.event(kind, (X100 * x) as i32, (X100 * y) as i32, n, 0)
    }

    fn does(&mut self, what: &Do) -> Result<()> {
        match what {
            Do::Wait(n) => {
                for _ in 0..*n {
                    if !self.frame()? {
                        break;
                    }
                }
            }
            Do::Until(text) => {
                let mut left = UNTIL;
                while self.node(text).is_none() {
                    if left == 0 || !self.frame()? {
                        bail!("nothing says {text:?} after {} frames", self.frames.len());
                    }
                    left -= 1;
                }
            }
            Do::Key(code, held) => {
                if *held != Held::Up {
                    self.event(kind::KEY_DOWN, *code, 0, 0, 0)?;
                }
                if *held == Held::Press {
                    self.does(&Do::Wait(2))?;
                }
                if *held != Held::Down {
                    self.event(kind::KEY_UP, *code, 0, 0, 0)?;
                }
            }
            Do::Pointer(x, y, n) => {
                self.at = (*x, *y);
                let to = [X100 * x, X100 * y].map(|v| v as i32);
                self.event(kind::POINTER_MOVE, to[0], to[1], self.buttons, 0)?;
                if *n > 0 {
                    self.press(*n, true)?;
                    self.does(&Do::Wait(2))?;
                    self.press(*n, false)?;
                }
            }
            Do::Tap(text) => {
                let (x, y) = self
                    .node(text)
                    .ok_or_else(|| anyhow!("nothing says {text:?} to press on"))?;
                self.does(&Do::Pointer(x, y, 1))?;
            }
            Do::Button(n, down) => self.press(*n, *down)?,
            Do::Mouse(dx, dy) => {
                let by = [X100 * dx, X100 * dy].map(|v| v as i32);
                self.event(kind::POINTER_DELTA, by[0], by[1], self.buttons, 0)?;
            }
            Do::Pad(buttons, [lx, ly, rx, ry]) => {
                let part = |v: f32| (v * vy_abi::pad::FULL as f32).round() as i32;
                let left = vy_abi::pad::stick(part(*lx), part(*ly));
                let right = vy_abi::pad::stick(part(*rx), part(*ry));
                self.event(kind::PAD, *buttons, left, right, 0)?;
            }
            Do::Text(text) => {
                self.asks |= self.rt.text_input(text).map_err(|e| anyhow!("{e}"))?;
            }
            Do::Size(w, h, scale) => {
                self.rt.resize(*w, *h, *scale).map_err(|e| anyhow!("{e}"))?;
                self.frame()?;
            }
            Do::Shot | Do::Again => unreachable!("taken by who runs it"),
        }
        if self.asks {
            self.frame()?;
        }
        Ok(())
    }
}

/// Runs one line of the list on the page in `package`.
pub fn run(package: &Package, line: &Line) -> Result<Ran> {
    let manifest = &package.manifest;
    let module = told(&package.module, &line.said)?;
    let resources: Vec<Resource> = package
        .resources
        .iter()
        .zip(&manifest.resources)
        .map(|(bytes, r)| Resource {
            bytes: bytes.clone(),
            pixels: Resource::declared(&r.mime, r.w, r.h),
        })
        .collect();
    // It gets all it asks for but who the player is: nobody is here.
    let names: Vec<&str> = manifest.capabilities.iter().map(|c| c.name()).collect();
    let (capabilities, _, _) = crate::grants(&names).map_err(|e| anyhow!("{e}"))?;
    let hash = vy_runtime::sha256(&module);
    let opens = |storage: Storage, (w, h, scale): (u32, u32, f32)| -> Result<Runtime> {
        let options = Options {
            abi_minor: manifest.abi.minor,
            memory_max_pages: manifest.memory_max,
            capabilities,
            resources: resources.clone(),
            storage,
            ..Options::default()
        };
        let mut rt = Runtime::load(&module, &hash, options).map_err(|e| anyhow!("{e}"))?;
        rt.init(w, h, scale).map_err(|e| anyhow!("{e}"))?;
        Ok(rt)
    };
    // What is said of the usual, a key that has no value yet, is not worth a
    // look.
    let logged = |rt: &Runtime| -> Vec<String> {
        rt.logs()
            .iter()
            .filter(|l| l.level != vy_abi::level::DEBUG)
            .map(|l| l.message.clone())
            .collect()
    };
    let (w, h, _) = line.size;
    let mut logs = Vec::new();
    let mut page = Playing {
        rt: opens(Storage::default(), line.size)?,
        frames: Vec::new(),
        at: (0.5 * w as f32, 0.5 * h as f32),
        buttons: 0,
        asks: false,
    };
    page.frame()?;
    let mut shots = Vec::new();
    let mut size = line.size;
    for what in &line.does {
        if let Do::Size(w, h, s) = what {
            size = (*w, *h, *s);
        }
        if *what == Do::Again {
            logs.append(&mut logged(&page.rt));
            let kept = page.rt.take_storage();
            page.rt = opens(kept, size)?;
            page.buttons = 0;
            page.frame()?;
            continue;
        }
        if *what != Do::Shot {
            page.does(what)?;
            continue;
        }
        let (w, h, scale) = size;
        let list = page.rt.display_list().to_vec();
        let (pw, ph) = crate::physical(w, h, scale);
        let (text, images) = page.rt.raster_parts();
        let drawn =
            vy_render::render(&list, pw, ph, scale, text, images).map_err(|e| anyhow!("{e}"))?;
        shots.push(Shot {
            image: drawn.image,
            says: page
                .rt
                .semantic_tree()
                .iter()
                .map(|n| n.text.clone())
                .filter(|t| !t.is_empty())
                .collect(),
        });
    }
    logs.append(&mut logged(&page.rt));
    Ok(Ran {
        shots,
        frames: page.frames,
        logs,
    })
}

/// Runs every line, some at a time, and writes `<name>.png` (`<name>-2.png`
/// for the second of a line), `<name>.txt` with what stood in them and, when
/// `frames`, `<name>.jsonl` with a line for each frame. Compared with what
/// `against` has of the same names, if it is given. What to say, a line each,
/// and whether all of them went.
pub fn write(
    package: &Package,
    list: &[Line],
    out: &Path,
    frames: bool,
    against: Option<&Path>,
) -> Result<(Vec<String>, bool)> {
    std::fs::create_dir_all(out).with_context(|| format!("create {}", out.display()))?;
    let next = std::sync::atomic::AtomicUsize::new(0);
    let said = std::sync::Mutex::new(vec![None; list.len()]);
    // A picture takes a few hundred megabytes while it is drawn.
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get().min(4));
    std::thread::scope(|s| {
        for _ in 0..hands {
            s.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(line) = list.get(k) else { return };
                let came = one(package, line, out, frames, against);
                let came = match came {
                    Ok(text) => (text, true),
                    Err(e) => (format!("FAIL  {:16} {e:#}", line.name), false),
                };
                said.lock().unwrap()[k] = Some(came);
            });
        }
    });
    let said = said.into_inner().unwrap();
    let all = said.iter().flatten().all(|s| s.1);
    Ok((said.into_iter().flatten().map(|s| s.0).collect(), all))
}

fn one(
    package: &Package,
    line: &Line,
    out: &Path,
    frames: bool,
    against: Option<&Path>,
) -> Result<String> {
    let ran = run(package, line)?;
    let of = |k: usize| match k {
        0 => format!("{}.png", line.name),
        k => format!("{}-{}.png", line.name, k + 1),
    };
    let (mut stood, mut differs) = (String::new(), Vec::new());
    for (k, shot) in ran.shots.iter().enumerate() {
        let png = shot.image.encode_png()?;
        std::fs::write(out.join(of(k)), &png)?;
        let _ = writeln!(stood, "{}\n  {}", of(k), shot.says.join("\n  "));
        if let Some(before) = against.map(|d| d.join(of(k))).filter(|p| p.is_file()) {
            let was = RgbaImage::decode_png(&std::fs::read(&before)?)?;
            differs.push(
                if (was.width, was.height) == (shot.image.width, shot.image.height) {
                    format!("{:.2} %", 100.0 * diff_ratio(&was, &shot.image))
                } else {
                    "another size".to_string()
                },
            );
        }
    }
    for log in &ran.logs {
        let _ = writeln!(stood, "log: {log}");
    }
    std::fs::write(out.join(format!("{}.txt", line.name)), stood)?;
    if frames {
        let mut all = String::new();
        for (n, f) in ran.frames.iter().enumerate() {
            let _ = writeln!(all, "{}", f.line(&line.name, n + 1));
        }
        std::fs::write(out.join(format!("{}.jsonl", line.name)), all)?;
    }
    let budget = vy_runtime::FRAME_BUDGET_FUEL;
    let most = ran.frames.iter().map(|f| f.fuel).enumerate();
    let (worst, fuel) = most.max_by_key(|f| f.1).unwrap_or((0, 0));
    let over = ran.frames.iter().filter(|f| f.fuel > budget).count();
    let last = ran.frames.last();
    let mut said = format!(
        "{}  {:16} {:4} frames  costliest {:4.1} M ({:3} %, frame {})  last {:4.1} M  models {:4.1} MiB",
        if over > 0 { "OVER" } else { "ok  " },
        line.name,
        ran.frames.len(),
        fuel as f64 / 1e6,
        100 * fuel / budget,
        worst + 1,
        last.map_or(0.0, |f| f.fuel as f64 / 1e6),
        last.map_or(0.0, |f| f.model_bytes as f64 / f64::from(1 << 20)),
    );
    if over > 0 {
        let _ = write!(said, "  {over} over what a frame has");
    }
    if !differs.is_empty() {
        let _ = write!(said, "  differs {}", differs.join(", "));
    }
    if !ran.logs.is_empty() {
        let _ = write!(said, "  {} logged, see {}.txt", ran.logs.len(), line.name);
    }
    Ok(said)
}

#[cfg(test)]
mod tests;
