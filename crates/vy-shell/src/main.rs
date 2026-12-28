//! `vy-shell`: the windowed client, its tab processes and its headless
//! screenshot mode.
//!
//! ```text
//! vy-shell [<vy-address | file.vyp | file.wasm>]          open a window
//! vy-shell --open <vy://address>                          a link somewhere on the computer
//! vy-shell --screenshot <png> --size WxH [--scale S] [--manifest <draft.json>] <address or file>
//! vy-shell --tab                                          a tab process (started by the shell)
//! vy-shell --tab --sandbox-probe                          lock down, try file/socket/process, report
//! ```
//!
//! A release build on Windows is a GUI program (no console window on a
//! double-click); its tab processes talk over pipes, which need no console.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  \
         vy-shell [<vy://address | page.vyp | module.wasm>]\n  \
         vy-shell --screenshot <out.png> --size WxH [--scale S] [--manifest <draft.json>] <address or file>\n  \
         \x20   (the page's first frame: no input is sent, and its storage starts empty)\n  \
         vy-shell --tab [--sandbox-probe]   (started by the shell itself)"
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--tab") {
        let probe = match &args[1..] {
            [] => false,
            [flag] if flag == "--sandbox-probe" => true,
            _ => return usage(),
        };
        // The OS sandbox (SPEC-9.1.3) before anything from the shell is
        // read, for every tab: a recording or a replay is the main
        // process's (`process::spawn_process`), so no tab opens a file.
        // The probe tries to read and start this executable: the same
        // image every self-spawn names (`process::self_exe`).
        let exe = vy_shell::process::self_exe().unwrap_or_default();
        let report = vy_shell::sandbox::lockdown(vy_shell::sandbox::Mode::from_env());
        if probe {
            let attempts = vy_shell::sandbox::probe(&exe);
            print!("{}", vy_shell::sandbox::probe_text(&report, &attempts));
            return if attempts.iter().all(|a| a.outcome.is_err()) {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        for w in &report.warnings {
            eprintln!("vy-shell --tab: sandbox not applied: {w}");
        }
        return match vy_shell::tab::main() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("vy-shell --tab: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.first().map(String::as_str) == Some("--open") {
        // What is no address opens the window all the same, on its first
        // page: somebody pressed a link and waits for something.
        let linked = vy_shell::page::Source::linked(&args[1..]);
        return shown(linked.into_iter().collect());
    }
    if args.iter().any(|a| a == "--screenshot") {
        return match screenshot(&args) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("vy-shell --screenshot: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if args.iter().any(|a| a.starts_with("--")) {
        return usage();
    }
    let mut sources = Vec::new();
    for a in &args {
        match vy_shell::page::Source::parse(a) {
            Ok(s) => sources.push(s),
            Err(e) => {
                eprintln!("vy-shell: {e}");
                return ExitCode::from(2);
            }
        }
    }
    shown(sources)
}

fn shown(sources: Vec<vy_shell::page::Source>) -> ExitCode {
    match window(sources) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("vy-shell: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "window")]
fn window(sources: Vec<vy_shell::page::Source>) -> Result<(), String> {
    vy_shell::window::run(sources)
}

#[cfg(not(feature = "window"))]
fn window(_sources: Vec<vy_shell::page::Source>) -> Result<(), String> {
    Err("built without the window feature; use --screenshot".into())
}

/// `--screenshot <png> --size WxH [--scale S] [--ticks N] [--manifest <draft>] <source>`.
fn screenshot(args: &[String]) -> Result<(), String> {
    let mut out = None;
    let mut size = None;
    let mut scale = 1.0f32;
    let mut ticks = 1u32;
    let mut manifest = None;
    let mut source = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| -> Result<String, String> {
            it.next()
                .cloned()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match a.as_str() {
            "--screenshot" => out = Some(PathBuf::from(value("--screenshot")?)),
            "--size" => {
                let v = value("--size")?;
                let (w, h) = v
                    .split_once('x')
                    .ok_or_else(|| format!("--size must be WxH, got {v:?}"))?;
                let w: u32 = w.parse().map_err(|_| format!("bad width in {v:?}"))?;
                let h: u32 = h.parse().map_err(|_| format!("bad height in {v:?}"))?;
                size = Some((w, h));
            }
            "--scale" => {
                scale = value("--scale")?
                    .parse()
                    .map_err(|_| "--scale must be a number".to_string())?;
            }
            "--ticks" => {
                ticks = value("--ticks")?
                    .parse()
                    .map_err(|_| "--ticks must be a number".to_string())?;
            }
            "--manifest" => manifest = Some(PathBuf::from(value("--manifest")?)),
            other if other.starts_with("--") => return Err(format!("unknown flag {other}")),
            other => source = Some(other.to_string()),
        }
    }
    let (Some(out), Some((w, h)), Some(source)) = (out, size, source) else {
        return Err("--screenshot <png> --size WxH <address or file> are required".into());
    };
    if !(scale.is_finite() && scale > 0.0 && scale <= 8.0) {
        return Err("--scale must be in (0, 8]".into());
    }
    let mut source = vy_shell::page::Source::parse(&source)?;
    if let (vy_shell::page::Source::File { draft, .. }, Some(m)) = (&mut source, manifest) {
        *draft = Some(m);
    }
    let options = vy_shell::headless::Options {
        width: w as f32,
        height: h as f32,
        scale,
        max_ticks: ticks.max(1),
        exe: Some(vy_shell::process::self_exe().map_err(|e| e.to_string())?),
        timeout: std::time::Duration::from_secs(60),
    };
    let image = vy_shell::headless::screenshot(source, &options)?;
    let png = image.encode_png().map_err(|e| e.to_string())?;
    std::fs::write(&out, png).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("{}: {}x{} px", out.display(), image.width, image.height);
    Ok(())
}
