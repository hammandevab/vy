//! The build pipeline of a page, in one step: `cargo build` for wasm32, the
//! ABI check `vy-cli check-abi` runs, the manifest draft against the module
//! and its resources (`vy_publish::build`), the 8 ms frame check
//! `vy-publish build` makes (SPEC-13.4.1, a warning here), and a signed
//! package written whole or not at all. Every stage writes to one log; a
//! failure stops the pipeline and is reported, never raised past it.

use crate::project::Project;
use crate::scaffold::lib_name;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;
use vy_manifest::{Package, SigningKey};

/// Most bytes of a build log that are kept; the head goes first, since the
/// errors come last.
pub const MAX_LOG_BYTES: usize = 64 * 1024;
/// The target pages are built for.
pub const WASM_TARGET: &str = "wasm32-unknown-unknown";

/// What one run of the pipeline produced.
#[derive(Debug)]
pub struct BuildOutcome {
    /// The log of every stage, most recent last, at most
    /// [`MAX_LOG_BYTES`].
    pub log: String,
    /// The package, written to the output path, when every stage passed.
    pub package: Option<Package>,
    /// The module cargo produced, when cargo got that far.
    pub wasm_path: Option<PathBuf>,
}

impl BuildOutcome {
    /// True when the package was written.
    pub fn ok(&self) -> bool {
        self.package.is_some()
    }

    /// The line that says why the build failed: the first `error` line of
    /// the log, else its last line.
    pub fn first_error(&self) -> Option<&str> {
        if self.ok() {
            return None;
        }
        self.log
            .lines()
            .find(|l| l.starts_with("error"))
            .or_else(|| self.log.lines().rev().find(|l| !l.trim().is_empty()))
    }
}

/// Cut `log` to its last [`MAX_LOG_BYTES`] bytes on a character boundary.
pub fn trim_log(log: &mut String) {
    if log.len() > MAX_LOG_BYTES {
        let mut cut = log.len() - MAX_LOG_BYTES;
        while !log.is_char_boundary(cut) {
            cut += 1;
        }
        log.replace_range(..cut, "[...]\n");
    }
}

/// The cargo to run: `CARGO` when this process was started by cargo (the
/// same toolchain), else `cargo` on `PATH` (`cargo.exe` on Windows).
pub fn cargo_program() -> PathBuf {
    std::env::var_os("CARGO")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("cargo"))
}

/// Run the pipeline for `project`, signing with `key` and writing the
/// package to `out`. `progress` gets every log line as it is written,
/// cargo's output included, so a caller can show a long first build.
pub fn build_project(
    project: &Project,
    key: &SigningKey,
    out: &Path,
    progress: &mut dyn FnMut(&str),
) -> BuildOutcome {
    let mut log = Log {
        text: String::new(),
        progress,
    };
    let started = Instant::now();
    let mut wasm_path = None;
    let package = match run(project, key, out, &mut log, &mut wasm_path) {
        Ok(p) => {
            log.line(&format!("ok: {:.1} s", started.elapsed().as_secs_f32()));
            Some(p)
        }
        Err(e) => {
            log.line(&format!("error: {e:#}"));
            None
        }
    };
    let mut text = log.text;
    trim_log(&mut text);
    BuildOutcome {
        log: text,
        package,
        wasm_path,
    }
}

struct Log<'a> {
    text: String,
    progress: &'a mut dyn FnMut(&str),
}

impl Log<'_> {
    fn line(&mut self, line: &str) {
        self.text.push_str(line);
        self.text.push('\n');
        (self.progress)(line);
        // Keep memory bounded even for a runaway cargo.
        if self.text.len() > 2 * MAX_LOG_BYTES {
            trim_log(&mut self.text);
        }
    }
}

fn run(
    project: &Project,
    key: &SigningKey,
    out: &Path,
    log: &mut Log<'_>,
    wasm_path: &mut Option<PathBuf>,
) -> Result<Package> {
    // 0. The SDK, where a copy of the project came without it.
    if crate::kit::is_there(project)? {
        log.line("the SDK was missing: vy/ is written, as this vy-dev has it");
    }

    // 1. cargo.
    let wasm = cargo_wasm(project, &["--release"], &lib_name(&project.name), log)?;
    *wasm_path = Some(wasm.clone());

    // 2. The ABI check, the same code as `vy-cli check-abi`.
    let module = std::fs::read(&wasm).with_context(|| format!("reading {}", wasm.display()))?;
    log.line(&format!(
        "$ vy-cli check-abi {}   ({} bytes)",
        wasm.display(),
        module.len()
    ));
    let report = vy_runtime::check_abi_bytes(&module).map_err(|e| anyhow!("check-abi: {e}"))?;
    for line in report.to_string().lines() {
        log.line(line);
    }
    if !report.ok() {
        bail!("check-abi found {} problem(s)", report.problems.len());
    }

    // 3. The draft against the module and its resources, signed.
    log.line("$ vy-publish build --manifest manifest.json");
    let draft = project.draft()?;
    if let Err(why) = held_to_draft(report, draft.abi) {
        log.line(&format!("error: {why}"));
        bail!("{why}");
    }
    if let Err(why) = vy_publish::asks_its_server(&draft, &module) {
        log.line(&format!("error: {why}"));
        bail!("{why}");
    }
    let resources = vy_publish::load_resources(&project.manifest_path(), &draft, &[])
        .map_err(|e| anyhow!("{e}"))?;
    let package = vy_publish::build(&draft, module, resources, key).map_err(|e| anyhow!("{e}"))?;

    // 4. The 8 ms frame check `vy-publish build` makes (SPEC-13.4.1).
    frame_check(&package, log);

    // 5. The room module, when the page has rooms: it is what the server
    //    runs, and it is to lie beside the package.
    let room = room_module(project, log)?;

    // 6. The package, written whole or not at all, and the room.
    let bytes = package.pack().map_err(|e| anyhow!("packing: {e}"))?;
    write_atomically(out, &bytes)?;
    let beside = room_beside(out);
    match room {
        Some(room) => write_atomically(&beside, &room)?,
        // One from before is not a room of this page.
        None => drop(std::fs::remove_file(&beside)),
    }
    log.line(&format!(
        "package: {} bytes, {} resources, identity {}",
        bytes.len(),
        package.resources.len(),
        package.identity()
    ));
    Ok(package)
}

/// Whether the Rust at `sysroot` can build a page.
fn has_wasm(sysroot: &Path) -> bool {
    sysroot.join("lib/rustlib").join(WASM_TARGET).is_dir()
}

/// Sees to it that the Rust the project is built with has the target pages
/// are built for, which a new installation has not: `rustup` fetches it,
/// once. Without that the first build stops at "can't find crate for
/// `core`", which says nothing to who has not seen it before.
fn wasm_is_there(project: &Project, log: &mut Log<'_>) -> Result<()> {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let asked = Command::new(rustc)
        .args(["--print", "sysroot"])
        .current_dir(&project.dir)
        .output();
    let Ok(asked) = asked else {
        bail!("there is no Rust here (no rustc on PATH). Install it from https://rustup.rs, open a new terminal and build again; or let the site build the page: vy-dev build --remote");
    };
    let sysroot = PathBuf::from(String::from_utf8_lossy(&asked.stdout).trim());
    if !asked.status.success() || has_wasm(&sysroot) {
        // What is wrong with it cargo says better.
        return Ok(());
    }
    log.line(&format!(
        "$ rustup target add {WASM_TARGET}   (once: Rust lacks the target pages are built for)"
    ));
    let added = Command::new("rustup")
        .args(["target", "add", WASM_TARGET])
        .current_dir(&project.dir)
        .stdin(Stdio::null())
        .output();
    match added {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => {
            for line in String::from_utf8_lossy(&o.stderr).lines() {
                log.line(line);
            }
            bail!("rustup could not add {WASM_TARGET}; run `rustup target add {WASM_TARGET}` yourself and build again")
        }
        Err(_) => bail!(
            "this Rust has no {WASM_TARGET} and there is no rustup to add it with: install Rust from https://rustup.rs"
        ),
    }
}

/// `cargo build` for wasm32 with `args`, its output in the log; the module
/// of the crate whose library is `lib`.
fn cargo_wasm(project: &Project, args: &[&str], lib: &str, log: &mut Log<'_>) -> Result<PathBuf> {
    wasm_is_there(project, log)?;
    // Diagnostics and progress are rendered on stderr (the log); stdout
    // carries the JSON messages that name the artifact, so the module is
    // found wherever the target directory is.
    log.line(&format!(
        "$ cargo build {} --target {WASM_TARGET}   ({})",
        args.join(" "),
        project.dir.display()
    ));
    let mut command = Command::new(cargo_program());
    command
        .arg("build")
        .args(args)
        .args([
            "--target",
            WASM_TARGET,
            "--message-format=json-render-diagnostics",
        ])
        .current_dir(&project.dir)
        .env("CARGO_TERM_COLOR", "never")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = &project.target_dir {
        command.env("CARGO_TARGET_DIR", dir);
    }
    let mut child = command
        .spawn()
        .context("starting cargo (is Rust installed and cargo on PATH?)")?;
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    let artifacts = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str::<Value>(&line).ok())
            .collect::<Vec<Value>>()
    });
    for line in BufReader::new(stderr).lines().map_while(Result::ok) {
        log.line(&line);
    }
    let status = child.wait().context("waiting for cargo")?;
    let messages = artifacts.join().unwrap_or_default();
    if !status.success() {
        bail!("cargo build failed ({status})");
    }
    find_wasm(&messages, lib).ok_or_else(|| {
        anyhow!("cargo built no .wasm (is crate-type = [\"cdylib\"] in Cargo.toml?)")
    })
}

/// Where the room module of the package `out` lies: `game.room.wasm` beside
/// `game.vyp`, as `vy-serve` and `vy-dev host` look for it.
pub fn room_beside(out: &Path) -> PathBuf {
    out.with_extension(vy_serve::ROOM_EXTENSION)
}

/// The project's room module, built and tried as a server takes it in;
/// `None` for a page without rooms.
fn room_module(project: &Project, log: &mut Log<'_>) -> Result<Option<Vec<u8>>> {
    let Some(cargo) = project.room() else {
        return Ok(None);
    };
    let text =
        std::fs::read_to_string(&cargo).with_context(|| format!("reading {}", cargo.display()))?;
    let name = crate::project::package_name(&text)
        .ok_or_else(|| anyhow!("{}: no [package] name", cargo.display()))?;
    // On a server speed is what counts, and a project can have a profile for
    // it: in the room's own Cargo.toml, or in the page's, whose workspace the
    // room is then of.
    let page = std::fs::read_to_string(project.dir.join("Cargo.toml")).unwrap_or_default();
    let has = |toml: &str, table: &str| toml.lines().any(|l| l.trim() == table);
    let own = has(&text, "[workspace]");
    let profile = if has(&text, "[profile.room]") || !own && has(&page, "[profile.room]") {
        "--profile=room"
    } else {
        "--release"
    };
    let args = [profile, "--manifest-path", "room/Cargo.toml"];
    let wasm = cargo_wasm(project, &args, &lib_name(&name), log)?;
    let module = std::fs::read(&wasm).with_context(|| format!("reading {}", wasm.display()))?;
    vy_serve::check_room(&project.name, &module).map_err(|why| anyhow!("room: {why}"))?;
    log.line(&format!("room: {} bytes", module.len()));
    Ok(Some(module))
}

/// What `manifest.json` says of the ABI against the module and this tool
/// (SPEC-4.3.3, SPEC-4.3.4): `Err`, with what to write in the manifest,
/// when the module imports what a later minor version added than the
/// draft declares, and when the draft declares a minor version this
/// `vy-dev` does not have. A client refuses such a page, and so does
/// `vy-publish build`; the dev build fails rather than serve a package
/// nothing shows.
pub fn held_to_draft(
    mut report: vy_runtime::AbiReport,
    declared: vy_manifest::AbiVersion,
) -> std::result::Result<(), String> {
    let own = vy_manifest::AbiVersion::CURRENT;
    if declared.major != own.major {
        // The manifest's own check says so (SPEC-4.3.1).
        return Ok(());
    }
    if !declared.runs_on(own) {
        return Err(format!(
            "manifest.json says \"abi\": \"{declared}\", and this vy-dev has ABI {own}: a newer \
             vy-dev builds the page (SPEC-4.3.3)"
        ));
    }
    let needed = report.abi_minor_needed();
    report.problems.clear();
    report.newer_than(declared.minor);
    if report.problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{}: write \"abi\": \"{}.{needed}\" in manifest.json. A client without that version \
         shows the page's fallback.",
        report.problems.join("; "),
        own.major
    ))
}

/// Run the publish-time frame check (`vy_publish::try_frames`,
/// SPEC-13.4.1) and log its verdict. A frame over the 8 ms budget, or a
/// module the check cannot run, is a warning and not a failure: the dev
/// build is served on loopback only and the page must keep running while
/// it is fixed, but `vy-publish build` refuses such a module, so the agent
/// in Studio is told now.
fn frame_check(package: &Package, log: &mut Log<'_>) {
    let ms = |fuel: u64| fuel as f64 / vy_runtime::FUEL_PER_MS as f64;
    let budget_ms = vy_runtime::FRAME_BUDGET_FUEL / vy_runtime::FUEL_PER_MS;
    log.line(&format!(
        "$ vy-publish build: frame check, {budget_ms} ms per frame (SPEC-13.4.1)"
    ));
    match vy_publish::try_frames(package) {
        Ok((costs, said)) => {
            for line in said {
                log.line(&format!(
                    "warning: a frame was drawn only in part: {line} (what comes after the first \
                     error in a frame is not drawn)"
                ));
            }
            let worst = costs.iter().map(|c| c.fuel).max().unwrap_or(0);
            log.line(&format!(
                "frames: {} run headless, the costliest {:.1} ms of logical time ({worst} fuel)",
                costs.len(),
                ms(worst)
            ));
            room_left(package, &costs, log);
        }
        Err(vy_publish::BuildError::OverBudget { frame, fuel, .. }) => {
            log.line(&format!(
                "warning: {frame} used {:.1} ms of logical time ({fuel} fuel), over the \
                 {budget_ms} ms frame budget (SPEC-13.4.1); served here, but vy-publish build \
                 refuses it without --allow-slow",
                ms(fuel)
            ));
            room_left(package, &[], log);
        }
        Err(e) => log.line(&format!(
            "warning: the frame check (SPEC-13.4.1) could not run the module: {e}"
        )),
    }
}

/// How near the page is to each limit a client holds it to, and a warning
/// for each it is about to pass: a page over one stops working the day it
/// gets there, and says nothing before.
fn room_left(package: &Package, costs: &[vy_publish::FrameCost], log: &mut Log<'_>) {
    for line in vy_publish::room_said(&vy_publish::room_left(package, costs)) {
        log.line(&line);
    }
}

/// Write `bytes` to `path` through a temporary file next to it and a
/// rename, so a reader sees the old file or the new one.
pub fn write_atomically(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    std::fs::write(&tmp, bytes).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("renaming to {}", path.display()))
}

/// The `.wasm` of the `cdylib` named `lib` among cargo's JSON messages,
/// else of any `cdylib`.
pub fn find_wasm(messages: &[Value], lib: &str) -> Option<PathBuf> {
    let wasm_of = |m: &Value| -> Option<PathBuf> {
        if m["reason"] != "compiler-artifact" {
            return None;
        }
        let kinds = m["target"]["kind"].as_array()?;
        if !kinds.iter().any(|k| k == "cdylib") {
            return None;
        }
        m["filenames"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .find(|f| f.ends_with(".wasm"))
            .map(PathBuf::from)
    };
    messages
        .iter()
        .filter(|m| m["target"]["name"] == lib)
        .find_map(wasm_of)
        .or_else(|| messages.iter().find_map(wasm_of))
}

/// The summary line of a log for a person: what the outcome was, with the
/// reason when it failed.
pub fn summary(outcome: &BuildOutcome) -> String {
    let mut s = String::new();
    match outcome.first_error() {
        None => {
            let _ = write!(s, "bygget gick igenom");
        }
        Some(e) => {
            let _ = write!(s, "bygget misslyckades: {e}");
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_rust_without_the_target_is_told_from_one_with_it() {
        let dir = std::env::temp_dir().join(format!("vy-dev-sysroot-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("lib/rustlib/x86_64-unknown-linux-gnu")).unwrap();
        assert!(!has_wasm(&dir));
        std::fs::create_dir_all(dir.join("lib/rustlib").join(WASM_TARGET)).unwrap();
        assert!(has_wasm(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn log_keeps_the_tail() {
        let mut log = "x".repeat(MAX_LOG_BYTES + 10);
        log.push_str("end");
        trim_log(&mut log);
        assert!(log.starts_with("[...]\n"));
        assert!(log.ends_with("end"));
        assert!(log.len() <= MAX_LOG_BYTES + 6);
        let mut short = String::from("short");
        trim_log(&mut short);
        assert_eq!(short, "short");
        let mut multibyte = "å".repeat(MAX_LOG_BYTES);
        trim_log(&mut multibyte);
        assert!(multibyte.starts_with("[...]\n"));
    }

    #[test]
    fn finds_the_module_among_cargo_messages() {
        let messages = vec![
            json!({"reason": "compiler-artifact", "target": {"name": "vy_sdk", "kind": ["lib"]},
                   "filenames": ["/t/libvy_sdk.rlib"]}),
            json!({"reason": "compiler-artifact", "target": {"name": "other", "kind": ["cdylib"]},
                   "filenames": ["/t/other.wasm"]}),
            json!({"reason": "compiler-artifact", "target": {"name": "min_sida", "kind": ["cdylib"]},
                   "filenames": ["/t/min_sida.d", "/t/min_sida.wasm"]}),
            json!({"reason": "build-finished", "success": true}),
        ];
        assert_eq!(
            find_wasm(&messages, "min_sida"),
            Some(PathBuf::from("/t/min_sida.wasm"))
        );
        assert_eq!(
            find_wasm(&messages, "nope"),
            Some(PathBuf::from("/t/other.wasm"))
        );
        assert_eq!(find_wasm(&messages[..1], "vy_sdk"), None);
    }

    #[test]
    fn writes_atomically() {
        let dir = std::env::temp_dir().join(format!("vy-dev-atomic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("a/b.vyp");
        write_atomically(&path, b"one").unwrap();
        write_atomically(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(dir.join("a")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-4.3.4, SPEC-4.3.3: the build holds the module to the version
    /// `manifest.json` declares. A module that imports `dl_sprite` under a
    /// draft that says 1.0 fails the build, and the error names the
    /// import, both versions and what to write; under 1.1 it builds; a
    /// module of 1.0 imports builds under either; and a draft that
    /// declares a minor version this tool does not have fails too. The
    /// same for each later minor version, the sound list of 1.10 the last.
    #[test]
    fn spec_4_3_4_the_dev_build_holds_the_module_to_its_draft() {
        use vy_manifest::AbiVersion;
        let report = |imports: &[&str]| vy_runtime::AbiReport {
            imports: imports.iter().map(|s| s.to_string()).collect(),
            ..vy_runtime::AbiReport::default()
        };
        let v = |minor| AbiVersion { major: 1, minor };
        let own = AbiVersion::CURRENT;
        assert_eq!(own, v(10), "ABI 1.10 is what this test was written for");
        let sprite = ["dl_begin", "dl_sprite", "dl_end"];
        let plain = ["dl_begin", "dl_image", "dl_end"];

        let why = held_to_draft(report(&sprite), v(0)).unwrap_err();
        assert_eq!(
            why,
            "import vy::dl_sprite is ABI 1.1 but the manifest declares 1.0 (SPEC-4.3.4): \
             write \"abi\": \"1.1\" in manifest.json. A client without that version shows \
             the page's fallback."
        );
        assert_eq!(held_to_draft(report(&sprite), v(1)), Ok(()));
        assert_eq!(held_to_draft(report(&plain), v(0)), Ok(()));
        assert_eq!(held_to_draft(report(&plain), v(1)), Ok(()));
        // And the mouse lock of 1.2 under a draft that says 1.1.
        let lock = ["dl_begin", "pointer_lock", "dl_end"];
        let why = held_to_draft(report(&lock), v(1)).unwrap_err();
        assert!(
            why.starts_with("import vy::pointer_lock is ABI 1.2 but the manifest declares 1.1"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&lock), v(2)), Ok(()));
        // And sound of 1.3 under a draft that says 1.2.
        let sound = ["dl_begin", "snd_sample", "snd_play", "dl_end"];
        let why = held_to_draft(report(&sound), v(2)).unwrap_err();
        assert!(
            why.starts_with("import vy::snd_sample is ABI 1.3 but the manifest declares 1.2"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&sound), v(3)), Ok(()));
        // And identity of 1.4 under a draft that says 1.3.
        let identity = ["dl_begin", "id_sign", "dl_end"];
        let why = held_to_draft(report(&identity), v(3)).unwrap_err();
        assert!(
            why.starts_with("import vy::id_sign is ABI 1.4 but the manifest declares 1.3"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&identity), v(4)), Ok(()));
        // And light and glass of 1.5 under a draft that says 1.4.
        let glass = ["dl_begin", "dl_glass", "dl_end"];
        let why = held_to_draft(report(&glass), v(4)).unwrap_err();
        assert!(
            why.starts_with("import vy::dl_glass is ABI 1.5 but the manifest declares 1.4"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&glass), v(5)), Ok(()));
        // And how light falls of 1.6 under a draft that says 1.5.
        let shade = ["dl_begin", "dl_shade", "dl_relief", "dl_end"];
        let why = held_to_draft(report(&shade), v(5)).unwrap_err();
        assert!(
            why.starts_with("import vy::dl_shade is ABI 1.6 but the manifest declares 1.5"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&shade), v(6)), Ok(()));
        // And Brev of 1.7 under a draft that says 1.6.
        let brev = ["dl_begin", "msg_device", "msg_seal", "msg_open", "dl_end"];
        let why = held_to_draft(report(&brev), v(6)).unwrap_err();
        assert!(
            why.starts_with("import vy::msg_device is ABI 1.7 but the manifest declares 1.6"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&brev), v(7)), Ok(()));
        // And sealed text of 1.8 under a draft that says 1.7.
        let sealed = ["dl_begin", "msg_hold", "dl_letter", "dl_end"];
        let why = held_to_draft(report(&sealed), v(7)).unwrap_err();
        assert!(
            why.starts_with("import vy::msg_hold is ABI 1.8 but the manifest declares 1.7"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&sealed), v(8)), Ok(()));
        // And skin and joints of 1.9 under a draft that says 1.8.
        let bend = ["dl_begin", "m3_skin", "dl_bend", "dl_end"];
        let why = held_to_draft(report(&bend), v(8)).unwrap_err();
        assert!(
            why.starts_with("import vy::m3_skin is ABI 1.9 but the manifest declares 1.8"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&bend), v(9)), Ok(()));
        // And the sound list of 1.10 under a draft that says 1.9.
        let list = ["dl_begin", "snd_open", "snd_scene", "dl_end"];
        let why = held_to_draft(report(&list), v(9)).unwrap_err();
        assert!(
            why.starts_with("import vy::snd_open is ABI 1.10 but the manifest declares 1.9"),
            "{why}"
        );
        assert_eq!(held_to_draft(report(&list), v(10)), Ok(()));
        // A problem the ABI check already had is not this check's.
        let mut broken = report(&plain);
        broken
            .problems
            .push("unknown import vy::nothing (SPEC-5.2)".into());
        assert_eq!(held_to_draft(broken, v(0)), Ok(()));

        let newer = held_to_draft(report(&plain), v(own.minor + 1)).unwrap_err();
        assert!(
            newer.contains("\"abi\": \"1.11\"") && newer.contains("this vy-dev has ABI 1.10"),
            "{newer}"
        );
        assert!(newer.contains("SPEC-4.3.3"), "{newer}");
        // Another major is the manifest check's to refuse (SPEC-4.3.1).
        let two = AbiVersion { major: 2, minor: 0 };
        assert_eq!(held_to_draft(report(&sprite), two), Ok(()));
    }
}
