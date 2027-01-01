//! What the smithy made, put into a page's files (`vy_smith`): the shapes and
//! the pictures under `res/`, their lines in `manifest.json`, and
//! `src/forged.rs`, which says to the page what each number is. An assistant
//! never sees a byte of them: it is given a draft, and builds on it.
//!
//! What has been forged for a page is kept in the page itself, in
//! `res/forged.json`, so that a second thing can be added to the first. That
//! file goes through the assistant's hands: everything in it is tried again
//! before it is used, and it is about nobody's page but theirs.

use serde_json::{json, Map, Value};
use vy_bygg::files::{path_refused, MANIFEST};

/// Where a page keeps what was forged for it.
pub const LIST: &str = "res/forged.json";
/// The source that names the numbers.
pub const SOURCE: &str = "src/forged.rs";
/// The page a draft begins from when there is none.
const STAGE: &str = include_str!("../../../vy-place/examples/stage/main.rs");
/// The most things forged for one page.
const MOST: usize = 12;
/// The ABI and the memory a page with a figure or a place needs.
const ABI_MINOR: u64 = 10;
const MEMORY: u64 = 512;

/// A file the smithy made.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// `res/<name>`.
    pub path: String,
    /// What it is to the thing: `bild`, `yta`, `form`…
    pub role: String,
    /// Its media type.
    pub mime: String,
    /// An image's width and height.
    pub size: Option<(u64, u64)>,
    /// Its bytes; empty for one that is in the page already.
    pub bytes: Vec<u8>,
}

/// A figure or a place.
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    /// A figure, or else a place.
    pub figure: bool,
    /// Its name in the recipe: a figure's is a-z and 0-9.
    pub name: String,
    /// Its files, in the order the page has them.
    pub files: Vec<Made>,
    /// A figure's movements: name, seconds, metres a round.
    pub moves: Vec<(String, f64, f64)>,
    /// The source of a swordsman's clips (`vy_sdk::moves::Clips`).
    pub clips: Option<String>,
}

fn word(s: &str, most: usize) -> bool {
    !s.is_empty() && s.len() <= most && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl Thing {
    /// Whether `n` is a figure's name: what a source can be written with.
    fn is_name(n: &str) -> bool {
        n.len() <= 24
            && n.starts_with(|c: char| c.is_ascii_lowercase())
            && n.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    }

    /// The thing in `v`, as the smithy answers it or as [`LIST`] keeps it;
    /// `bytes` when its files are to be there.
    pub fn read(v: &Value, bytes: bool) -> Option<Thing> {
        let mut thing = Self::sketched(v)?;
        let mut files = Vec::new();
        for f in v["filer"].as_array()? {
            let path = f["path"].as_str()?.to_string();
            let mime = f["mime"].as_str()?.to_string();
            let known = ["image/webp", "image/png", "application/octet-stream"];
            if path_refused(&path).is_some()
                || !path.starts_with("res/")
                || path == LIST
                || !known.contains(&mime.as_str())
                || files.iter().any(|m: &Made| m.path == path)
            {
                return None;
            }
            let size = match (f["w"].as_u64(), f["h"].as_u64()) {
                (Some(w @ 1..=4096), Some(h @ 1..=4096)) => Some((w, h)),
                (None, None) => None,
                _ => return None,
            };
            if size.is_some() != mime.starts_with("image/") {
                return None;
            }
            files.push(Made {
                path,
                role: f["roll"].as_str()?.to_string(),
                mime,
                size,
                bytes: match bytes {
                    true => vy_bygg::wire::from_base64(f["base64"].as_str()?)?,
                    false => Vec::new(),
                },
            });
        }
        let still = thing.figure && thing.moves.is_empty();
        if files.is_empty() || files.len() > 48 || still {
            return None;
        }
        thing.files = files;
        let whole = ["bild", "yta", "bild2", "yta2", "form"];
        (!thing.figure || whole.iter().all(|r| thing.of(r).is_some())).then_some(thing)
    }

    /// The thing in `v` without its files: what a sketch has.
    pub fn sketched(v: &Value) -> Option<Thing> {
        let figure = match v["slag"].as_str()? {
            "figur" => true,
            "plats" => false,
            _ => return None,
        };
        let name = v["namn"].as_str()?.to_string();
        if figure && !Self::is_name(&name)
            || name.chars().count() > 40
            || name.contains(char::is_control)
        {
            return None;
        }
        let mut moves = Vec::new();
        for m in v["rorelser"].as_array()? {
            let (name, long, way) = (m[0].as_str()?, m[1].as_f64()?, m[2].as_f64()?);
            let fine = |x: f64| x.is_finite() && (0.0..1000.0).contains(&x);
            if !word(name, 16) || !fine(long) || long < 0.01 || !fine(way) {
                return None;
            }
            moves.push((name.to_string(), long, way));
        }
        // A place has no movements, and a sketch of a figure need not say them.
        if moves.len() > 32 || !figure && !moves.is_empty() {
            return None;
        }
        Some(Thing {
            figure,
            name,
            files: Vec::new(),
            moves,
            clips: v["klipp"].as_str().map(str::to_string),
        })
    }

    fn of(&self, role: &str) -> Option<&str> {
        let f = self.files.iter().find(|f| f.role == role)?;
        Some(&f.path)
    }

    /// As [`LIST`] keeps it.
    fn kept(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|f| {
                let mut v = json!({"path": f.path, "roll": f.role, "mime": f.mime});
                if let Some((w, h)) = f.size {
                    (v["w"], v["h"]) = (w.into(), h.into());
                }
                v
            })
            .collect();
        let moves: Vec<Value> = self
            .moves
            .iter()
            .map(|(n, a, b)| json!([n, a, b]))
            .collect();
        let mut v = json!({
            "slag": if self.figure { "figur" } else { "plats" },
            "namn": self.name, "filer": files, "rorelser": moves,
        });
        if let Some(c) = &self.clips {
            v["klipp"] = c.clone().into();
        }
        v
    }

    /// Whether `other` is this same thing, forged again: a figure of the same
    /// name, or the page's place, of which there is one.
    fn same(&self, other: &Thing) -> bool {
        self.figure == other.figure && (!self.figure || self.name == other.name)
    }

    fn line(&self, k: usize) -> Value {
        let f = &self.files[k];
        let mut v = json!({"path": f.path, "mime": f.mime});
        if let Some((w, h)) = f.size {
            (v["w"], v["h"]) = (w.into(), h.into());
        }
        v
    }
}

/// A page's files with a thing forged for it.
pub struct Drafted {
    /// All of them.
    pub files: Vec<(String, Vec<u8>)>,
    /// The resources of the page's own that have another number than before:
    /// path, before and now.
    pub moved: Vec<(String, usize, usize)>,
}

type Files = Vec<(String, Vec<u8>)>;

fn text<'a>(files: &'a Files, path: &str) -> Option<&'a str> {
    let f = files.iter().find(|(p, _)| p == path)?;
    std::str::from_utf8(&f.1).ok()
}

fn put(files: &mut Files, path: &str, bytes: Vec<u8>) {
    match files.iter_mut().find(|(p, _)| p == path) {
        Some(f) => f.1 = bytes,
        None => files.push((path.to_string(), bytes)),
    }
}

/// A new page called `name` for what is forged first: the stage, which draws
/// whatever there is.
pub fn stage(name: &str, date: &str) -> Files {
    let source = STAGE
        .split("\n#[cfg(not(target_arch = \"wasm32\"))]\nfn main()")
        .next()
        .unwrap_or(STAGE);
    let title = vy_bygg::template::display_name(name);
    let manifest = json!({
        "abi": format!("1.{ABI_MINOR}"),
        "name": title,
        "summary": "En plats att gå omkring på.",
        "lang": "sv",
        "memory_max": MEMORY,
        "published": date,
        "capabilities": {},
        "resources": [],
        "fallback": format!("# {title}\n\nEn plats att gå omkring på, ritad av grafikkortet. Den öppnas i en Vy-klient eller i en webbläsare."),
    });
    let manifest = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    vec![
        ("src/lib.rs".into(), source.as_bytes().to_vec()),
        (MANIFEST.into(), manifest.into_bytes()),
    ]
}

/// The things forged for the page of `files` before.
fn listed(files: &Files) -> Result<Vec<Thing>, String> {
    let Some(b) = files.iter().find(|(p, _)| p == LIST) else {
        return Ok(Vec::new());
    };
    let bad = || format!("{LIST} is not as vy_smith wrote it: begin from the draft it gave");
    let v: Value = serde_json::from_slice(&b.1).map_err(|_| bad())?;
    let all = v.as_array().filter(|a| a.len() <= MOST).ok_or_else(bad)?;
    let read = |v| Thing::read(v, false).ok_or_else(bad);
    all.iter().map(read).collect()
}

/// `thing` put into the page of `files`: its files, their lines in the
/// manifest, [`LIST`] and [`SOURCE`]. Forged again it takes its own place, and
/// something new comes last, so that the numbers of what was there stay.
pub fn add(mut files: Files, thing: Thing) -> Result<Drafted, String> {
    let mut things = listed(&files)?;
    let was = things.iter().position(|t| t.same(&thing));
    let old = was.map(|k| things[k].clone());
    let mine = |path: &str| {
        old.as_ref()
            .is_some_and(|o| o.files.iter().any(|f| f.path == path))
    };
    for f in &thing.files {
        if files.iter().any(|(p, _)| *p == f.path) && !mine(&f.path) {
            return Err(format!(
                "{}: the page has a file of that name already: give the figure another name in the recipe",
                f.path
            ));
        }
    }
    let manifest = text(&files, MANIFEST).ok_or("the page has no manifest.json")?;
    let mut manifest: Value =
        serde_json::from_str(manifest).map_err(|e| format!("{MANIFEST} is not JSON: {e}"))?;
    let page = manifest
        .as_object_mut()
        .ok_or_else(|| format!("{MANIFEST} is an object"))?;
    let lines = page
        .entry("resources")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .ok_or_else(|| format!("{MANIFEST}: \"resources\" is a list"))?;
    let paths = |l: &[Value]| -> Vec<String> {
        let of = |v: &Value| v["path"].as_str().unwrap_or_default().to_string();
        l.iter().map(of).collect()
    };
    let before = paths(lines);
    let at = before.iter().position(|p| mine(p)).unwrap_or(lines.len());
    lines.retain(|v| !v["path"].as_str().is_some_and(mine));
    let at = at.min(lines.len());
    lines.splice(at..at, (0..thing.files.len()).map(|k| thing.line(k)));
    let now = paths(lines);
    if let Some(old) = &old {
        files.retain(|(p, _)| !old.files.iter().any(|f| f.path == *p));
    }
    for f in &thing.files {
        put(&mut files, &f.path, f.bytes.clone());
    }
    match was {
        Some(k) => things[k] = thing,
        None if things.len() >= MOST => {
            return Err(format!("a page has at most {MOST} things forged for it"))
        }
        None => things.push(thing),
    }
    needs(page);
    let number = |path: &str| now.iter().position(|p| p == path).map(|k| k + 1);
    let source = source(&things, &number)?;
    let kept: Vec<Value> = things.iter().map(Thing::kept).collect();
    let json = |v: &Value| serde_json::to_vec_pretty(v).unwrap_or_default();
    put(&mut files, MANIFEST, json(&manifest));
    put(&mut files, LIST, json(&kept.into()));
    put(&mut files, SOURCE, source.into_bytes());
    let forged = |p: &str| things.iter().any(|t| t.files.iter().any(|f| f.path == p));
    let moved = before
        .iter()
        .enumerate()
        .filter(|(_, p)| !forged(p))
        .filter_map(|(k, p)| Some((p.clone(), k + 1, number(p)?)))
        .filter(|(_, a, b)| a != b)
        .collect();
    Ok(Drafted { files, moved })
}

/// The manifest asks for at least the ABI and the memory it takes.
fn needs(page: &mut Map<String, Value>) {
    let minor = |v: &Value| {
        let v = v.as_str()?.strip_prefix("1.")?;
        v.parse::<u64>().ok()
    };
    if page
        .get("abi")
        .and_then(minor)
        .is_none_or(|m| m < ABI_MINOR)
    {
        page.insert("abi".into(), format!("1.{ABI_MINOR}").into());
    }
    if page
        .get("memory_max")
        .and_then(Value::as_u64)
        .is_none_or(|m| m < MEMORY)
    {
        page.insert("memory_max".into(), MEMORY.into());
    }
}

/// [`SOURCE`]: what each number is.
fn source(things: &[Thing], number: &dyn Fn(&str) -> Option<usize>) -> Result<String, String> {
    let id = |path: Option<&str>| -> Result<String, String> {
        let path = path.ok_or("a figure lacks a file")?;
        let n = number(path).ok_or_else(|| format!("{path} is not in {MANIFEST}"))?;
        Ok(format!("ResourceId({n})"))
    };
    let swords = things.iter().any(|t| t.clips.is_some());
    let mut out = String::from(HEAD);
    if swords {
        out = out.replace(
            "use vy_sdk::ResourceId;\n",
            "use vy_sdk::moves::{Clips, Cut, Steps};\nuse vy_sdk::ResourceId;\n",
        );
    }
    let place = match things.iter().find(|t| !t.figure) {
        Some(p) => {
            let first = id(p.files.first().map(|f| f.path.as_str()))?;
            let run = p
                .files
                .windows(2)
                .all(|w| number(&w[0].path).map(|n| n + 1) == number(&w[1].path));
            if !run {
                return Err(format!("{MANIFEST}: the place's files are to lie one after the other, as vy_smith put them"));
            }
            format!("Some({first})")
        }
        None => "None".into(),
    };
    out.push_str(&format!(
        "\n/// The place, for `Place::new`.\npub const PLACE: Option<ResourceId> = {place};\n"
    ));
    let mut names = Vec::new();
    for t in things.iter().filter(|t| t.figure) {
        let upper = t.name.to_ascii_uppercase();
        let some = |r: &str| match t.of(r) {
            Some(p) => id(Some(p)).map(|n| format!("Some({n})")),
            None => Ok("None".to_string()),
        };
        let held = match t.of("sakens form") {
            Some(f) => format!(
                "Some((\"{}-haller\", [{}, {}, {}]))",
                t.name,
                id(t.of("sakens bild"))?,
                id(t.of("sakens yta"))?,
                id(Some(f))?
            ),
            None => "None".into(),
        };
        let mut moves = String::new();
        for (n, long, way) in &t.moves {
            moves.push_str(&format!("        (\"{n}\", {long:?}, {way:?}),\n"));
        }
        out.push_str(&format!(
            "\n/// `{}`\npub static {upper}: Figure = Figure {{\n    name: \"{}\",\n    image: {},\n    matter: {},\n    image2: {},\n    matter2: {},\n    file: {},\n    far: {},\n    held: {held},\n    moves: &[\n{moves}    ],\n}};\n",
            t.name,
            t.name,
            id(t.of("bild"))?,
            id(t.of("yta"))?,
            id(t.of("bild2"))?,
            id(t.of("yta2"))?,
            id(t.of("form"))?,
            some("långt")?,
        ));
        if let Some(clips) = &t.clips {
            let of = |n: &str| t.moves.iter().find(|m| m.0 == n);
            if let (Some(a), Some(b), Some(c)) = (of("Ga"), of("Spring"), of("Rusa")) {
                out.push_str(&format!(
                    "\n/// Its gaits and its clips, for `Moves::new` (`vy_sdk::moves`).\npub const {upper}_STEPS: Steps = Steps {{\n    walk: [{:?}, {:?}],\n    run: [{:?}, {:?}],\n    rush: [{:?}, {:?}],\n}};\n\n{}\n",
                    a.2, a.1, b.2, b.1, c.2, c.1,
                    clips.trim().replacen("pub static BLADE:", &format!("pub static {upper}_CLIPS:"), 1)
                ));
            }
        }
        names.push(format!("&{upper}"));
    }
    out.push_str(&format!(
        "\n/// All of them, in the order they were made.\npub static FIGURES: &[&Figure] = &[{}];\n",
        names.join(", ")
    ));
    Ok(out)
}

/// What [`SOURCE`] begins with: the example's own, up to its place.
const HEAD: &str = {
    const ALL: &str = include_str!("../../../vy-place/examples/stage/forged.rs");
    const MARK: &[u8] = b"\n/// The place, for `Place::new`.";
    let b = ALL.as_bytes();
    let mut at = 0;
    loop {
        let mut k = 0;
        while k < MARK.len() && b[at + k] == MARK[k] {
            k += 1;
        }
        if k == MARK.len() {
            break;
        }
        at += 1;
    }
    ALL.split_at(at).0
};

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A file as the smithy answers it, with `n` bytes.
    fn file(path: &str, role: &str, n: usize) -> Value {
        let mut v = json!({
            "path": path, "roll": role, "mime": "application/octet-stream",
            "base64": vy_bygg::wire::base64(&vec![7u8; n]),
        });
        if path.ends_with(".webp") {
            (v["mime"], v["w"], v["h"]) = ("image/webp".into(), 64.into(), 32.into());
        }
        v
    }

    /// A figure as the smithy answers it; with something in its hand or not.
    pub(crate) fn a_figure(name: &str, held: bool) -> Value {
        let p = |end: &str| format!("res/{name}{end}");
        let mut files = vec![
            file(&p(".webp"), "bild", 9),
            file(&p("-yta.webp"), "yta", 9),
            file(&p("-tyg.webp"), "bild2", 9),
            file(&p("-tyg-yta.webp"), "yta2", 9),
            file(&p(".vyt"), "form", 9),
            file(&p("-mellan.vyt"), "långt", 9),
        ];
        if held {
            files.push(file(&p("-haller.webp"), "sakens bild", 9));
            files.push(file(&p("-haller-yta.webp"), "sakens yta", 9));
            files.push(file(&p("-haller.vyt"), "sakens form", 9));
        }
        json!({
            "version": 1, "ok": true, "slag": "figur", "namn": name, "sekunder": 1.0,
            "filer": files, "obs": [],
            "rorelser": [["Star", 6.8, 0.0], ["Ga", 1.3, 1.09]],
        })
    }

    /// A place as the smithy answers it: files that lie in a row.
    pub(crate) fn a_place() -> Value {
        let mut files = vec![file("res/plats.bin", "plats", 9)];
        files.extend((1..32).map(|k| file(&format!("res/p{k}.webp"), "plats", 9)));
        json!({
            "version": 1, "ok": true, "slag": "plats", "namn": "Hällmarken", "sekunder": 1.0,
            "filer": files, "obs": [], "rorelser": [],
        })
    }

    fn thing(v: &Value) -> Thing {
        Thing::read(v, true).expect("it holds")
    }

    fn source_of(d: &Drafted) -> &str {
        text(&d.files, SOURCE).unwrap()
    }

    fn lines_of(d: &Drafted) -> Vec<String> {
        let v: Value = serde_json::from_str(text(&d.files, MANIFEST).unwrap()).unwrap();
        let of = |l: &Value| l["path"].as_str().unwrap().to_string();
        v["resources"].as_array().unwrap().iter().map(of).collect()
    }

    /// A place and then a figure on a new page: every file is there and in
    /// the manifest, the page's files hold, and the source is the example's
    /// own, which the workspace compiles.
    #[test]
    fn a_place_and_a_figure_are_put_in_a_new_page() {
        let d = add(stage("en-sida", "2027-01-01"), thing(&a_place())).unwrap();
        assert!(source_of(&d).contains("PLACE: Option<ResourceId> = Some(ResourceId(1));"));
        assert!(source_of(&d).contains("FIGURES: &[&Figure] = &[];"));
        let d = add(d.files, thing(&a_figure("kolerska", true))).unwrap();
        assert!(d.moved.is_empty());
        let lines = lines_of(&d);
        assert_eq!(lines.len(), 41);
        assert_eq!(
            (lines[0].as_str(), lines[32].as_str()),
            ("res/plats.bin", "res/kolerska.webp")
        );
        let plain = |s: &str| {
            let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
            s.replace(",)", ")").replace(",]", "]")
        };
        assert_eq!(
            plain(source_of(&d)),
            plain(include_str!("../../../vy-place/examples/stage/forged.rs"))
        );
        let lib = text(&d.files, "src/lib.rs").unwrap();
        assert!(lib.contains("mod forged;") && !lib.contains("fn main()"));
        let none = Map::new();
        let request = vy_bygg::wire::Request::over(d.files, &none, None).unwrap();
        assert_eq!(request.files.draft().name, "En sida");
    }

    /// Forged again a thing takes its own place. What is the page's own stays,
    /// and where it has another number that is said.
    #[test]
    fn forged_again_it_takes_its_own_place() {
        let d = add(stage("x", "2027-01-01"), thing(&a_figure("ada", true))).unwrap();
        let mut files = d.files;
        // The page's own picture, last.
        let mut v: Value = serde_json::from_str(text(&files, MANIFEST).unwrap()).unwrap();
        let own = json!({"path": "res/egen.webp", "mime": "image/webp", "w": 1, "h": 1});
        v["resources"].as_array_mut().unwrap().push(own);
        put(&mut files, MANIFEST, v.to_string().into_bytes());
        put(&mut files, "res/egen.webp", b"egen".to_vec());
        put(&mut files, "src/lib.rs", b"// mine".to_vec());
        let d = add(files, thing(&a_figure("bo", false))).unwrap();
        assert!(d.moved.is_empty());
        let d = add(d.files, thing(&a_figure("ada", false))).unwrap();
        assert_eq!(d.moved, [("res/egen.webp".to_string(), 10, 7)]);
        assert_eq!(lines_of(&d).len(), 6 + 1 + 6);
        assert!(!d.files.iter().any(|(p, _)| p == "res/ada-haller.vyt"));
        assert_eq!(text(&d.files, "src/lib.rs"), Some("// mine"));
        let s = source_of(&d);
        assert!(s.contains("&[&ADA, &BO]"), "{s}");
        assert!(s.contains("held: None"));
        // A page's own file is never written over.
        let taken = add(d.files, thing(&a_figure("egen", false))).err().unwrap();
        assert!(taken.contains("res/egen.webp") && taken.contains("another name"));
    }

    /// The threat analysis, test 4: what the smithy or the page's own list
    /// says is written into a source, so nothing but plain names and finite
    /// numbers gets there, and no path outside `res/`.
    #[test]
    fn what_does_not_hold_is_never_written() {
        let bad = |f: &dyn Fn(&mut Value)| {
            let mut v = a_figure("ada", true);
            f(&mut v);
            assert_eq!(Thing::read(&v, true), None, "{v}");
        };
        for name in ["", "Ada", "1a", "a\"b", "a b", "../a", "å", &"a".repeat(25)] {
            bad(&|v| v["namn"] = name.into());
        }
        for path in [
            "res/../src/lib.rs",
            "src/lib.rs",
            "/etc/passwd",
            "res/forged.json",
            "manifest.json",
            "res/ada-yta.webp",
        ] {
            bad(&|v| v["filer"][0]["path"] = path.into());
        }
        bad(&|v| v["filer"][0]["mime"] = "text/html".into());
        bad(&|v| v["filer"][0]["w"] = 0.into());
        bad(&|v| v["filer"][0]["w"] = 5000.into());
        bad(&|v| v["filer"][4]["w"] = 5.into());
        bad(&|v| v["filer"][0]["base64"] = "%".into());
        bad(&|v| v["filer"][4]["roll"] = "annat".into());
        bad(&|v| v["filer"] = json!([]));
        bad(&|v| v["rorelser"] = json!([]));
        bad(&|v| v["rorelser"][0][0] = "a\", 0.0, 0.0)]; //".into());
        bad(&|v| v["rorelser"][0][1] = 0.into());
        bad(&|v| v["rorelser"][0][1] = (-1).into());
        bad(&|v| v["rorelser"][0][2] = 1e300.into());
        bad(&|v| v["rorelser"][0][2] = Value::Null);
        bad(&|v| v["slag"] = "annat".into());
        // The page's own list, which has been in the assistant's hands.
        let d = add(stage("x", "2027-01-01"), thing(&a_figure("ada", true))).unwrap();
        for list in ["{}", "[1]", "nej", r#"[{"slag":"figur","namn":"A;"}]"#] {
            let mut files = d.files.clone();
            put(&mut files, LIST, list.into());
            let why = add(files, thing(&a_place())).err().unwrap();
            assert!(why.contains(LIST), "{why}");
        }
        // And its manifest.
        for manifest in ["nej", "[]", r#"{"resources": 4}"#] {
            let mut files = d.files.clone();
            put(&mut files, MANIFEST, manifest.into());
            assert!(add(files, thing(&a_place())).is_err(), "{manifest}");
        }
    }

    /// A page has one place, its files in a row, and not without end.
    #[test]
    fn a_page_has_one_place_and_so_many_figures() {
        let mut files = stage("x", "2027-01-01");
        for k in 0..MOST {
            files = add(files, thing(&a_figure(&format!("f{k}"), false)))
                .unwrap()
                .files;
        }
        let why = add(files, thing(&a_place())).err().unwrap();
        assert!(why.contains("at most 12"), "{why}");
        let d = add(stage("x", "2027-01-01"), thing(&a_place())).unwrap();
        let mut v: Value = serde_json::from_str(text(&d.files, MANIFEST).unwrap()).unwrap();
        v["resources"].as_array_mut().unwrap().swap(0, 5);
        let mut files = d.files;
        put(&mut files, MANIFEST, v.to_string().into_bytes());
        let why = add(files, thing(&a_figure("ada", false))).err().unwrap();
        assert!(why.contains("one after the other"), "{why}");
    }

    /// The ABI and the memory are raised to what it takes, and never lowered.
    #[test]
    fn the_manifest_asks_for_enough() {
        let of = |abi: &str, memory: u64| {
            let mut v = json!({"abi": abi, "memory_max": memory});
            needs(v.as_object_mut().unwrap());
            (
                v["abi"].as_str().unwrap().to_string(),
                v["memory_max"].as_u64().unwrap(),
            )
        };
        assert_eq!(of("1.1", 64), ("1.10".into(), 512));
        assert_eq!(of("1.12", 1024), ("1.12".into(), 1024));
    }
}
