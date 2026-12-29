//! `vy-cli`: headless tools for the Vy client.
//!
//! M0 shipped `check-abi`; M1 added `render` and `conformance`; M3 adds `bench`
//! and `--tab` (this binary as a tab process of the headless shell).

use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!(
        "usage:\n  \
         vy-cli check-abi <module.wasm>\n  \
         vy-cli render <file.wasm> --out <png> --size WxH [--scale S] [--frames MAX] [--grant cap,..]\n           \
         [--resource <file> [--resource-size WxH]].. [--dump-semantic <json>]\n  \
         vy-cli conformance [--update] [--stats] [--frames <jsonl>] [--root <dir>] [case-prefix..]   (--stats: what each case's frames cost, SPEC-12.2.4;\n  \
         \x20   --frames: a line of JSON for every frame: fuel, living models, memory, and each part marked with vy_sdk::span!;\n  \
         \x20   under <dir>: conformance/cases.toml, conformance/manifests/<module>.json, target/wasm/<module>.wasm)\n  \
         vy-cli shots <page.vyp> <list.txt> [--out <dir>] [--frames] [--against <dir>] [--only <name>]   (many pictures and every\n  \
         \x20   frame's cost out of one build: a line for each, `name 1280x800 until:Play tap:Play down:W wait90`, docs/3d-lager/SPEL.md)\n  \
         vy-cli weigh <jsonl> --out <weights.rs>   (what each job of a page's loader costs, from --frames, docs/SDK.md)\n  \
         vy-cli sound <case> [--headphones] [--out <wav>] [--root <dir>]   (what a conformance case sounds like, mixed as the client does, SPEC-11.3.6)\n  \
         vy-cli abi-dump [1.1|1.2|1.3|1.4] (the frozen ABI 1.0 listing, docs/ABI-1.0.md; with 1.1 to 1.4 what it adds)\n  \
         vy-cli bench [--runs N] [--only <row-prefix>] [--json] [--compare <baseline.json>] [--root <dir>]   (SPEC §13, headless; --compare: SPEC-12.2.3)\n  \
         {}   (an account at an ID service, docs/identitet/README.md)",
        vy_cli::id::USAGE
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // As a tab process of the headless shell (conformance's shell cases
    // and bench start this executable with `--tab`).
    if args.first().map(String::as_str) == Some("--tab") {
        // The same OS sandbox as vy-shell's tab processes (SPEC-9.1.3).
        let report = vy_shell::sandbox::lockdown(vy_shell::sandbox::Mode::from_env());
        for w in &report.warnings {
            eprintln!("vy-cli --tab: sandbox not applied: {w}");
        }
        return match vy_shell::tab::main() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("vy-cli --tab: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let result = match args.first().map(String::as_str) {
        Some("check-abi") => check_abi(&args[1..]),
        Some("render") => render(&args[1..]),
        Some("conformance") => conformance(&args[1..]),
        Some("sound") => sound(&args[1..]),
        Some("weigh") => weigh(&args[1..]),
        Some("abi-dump") => {
            match args.get(1).map(String::as_str) {
                None | Some("1.0") => print!("{}", vy_cli::abi_doc::abi_listing()),
                Some("1.1") => print!("{}", vy_cli::abi_doc::abi_1_1_listing()),
                Some("1.2") => print!("{}", vy_cli::abi_doc::abi_1_2_listing()),
                Some("1.3") => print!("{}", vy_cli::abi_doc::abi_1_3_listing()),
                Some("1.4") => print!("{}", vy_cli::abi_doc::abi_1_4_listing()),
                Some("1.5") => print!("{}", vy_cli::abi_doc::abi_1_5_listing()),
                Some("1.6") => print!("{}", vy_cli::abi_doc::abi_1_6_listing()),
                Some("1.7") => print!("{}", vy_cli::abi_doc::abi_1_7_listing()),
                Some("1.8") => print!("{}", vy_cli::abi_doc::abi_1_8_listing()),
                Some("1.9") => print!("{}", vy_cli::abi_doc::abi_1_9_listing()),
                Some("1.10") => print!("{}", vy_cli::abi_doc::abi_1_10_listing()),
                Some(_) => return usage(),
            }
            return ExitCode::SUCCESS;
        }
        Some("shots") => shots(&args[1..]),
        Some("bench") => bench(&args[1..]),
        Some("id") => vy_cli::id::run(
            &args[1..],
            &mut vy_cli::id::password_from_env_or_stdin,
            &mut std::io::stdout(),
        )
        .map(|()| ExitCode::SUCCESS),
        _ => return usage(),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// Minimal `--flag value` parsing: positionals and a map of flags.
struct Args {
    positional: Vec<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse(args: &[String], value_flags: &[&str], bool_flags: &[&str]) -> Result<Self> {
        let mut positional = Vec::new();
        let mut flags = Vec::new();
        let mut it = args.iter();
        while let Some(a) = it.next() {
            if let Some(name) = a.strip_prefix("--") {
                if value_flags.contains(&name) {
                    let v = it.next().ok_or_else(|| anyhow!("--{name} needs a value"))?;
                    flags.push((name.to_string(), Some(v.clone())));
                } else if bool_flags.contains(&name) {
                    flags.push((name.to_string(), None));
                } else {
                    bail!("unknown flag --{name}");
                }
            } else {
                positional.push(a.clone());
            }
        }
        Ok(Self { positional, flags })
    }

    fn value(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.as_deref())
    }

    fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }
}

/// `vy-cli shots`: the pictures of a list (`vy_cli::shots`).
fn shots(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["out", "against", "only"], &["frames"])?;
    let [page, list] = a.positional.as_slice() else {
        return Ok(usage());
    };
    let bytes = std::fs::read(page).with_context(|| format!("read {page}"))?;
    let package = vy_manifest::Package::unpack(&bytes).map_err(|e| anyhow!("{page}: {e}"))?;
    let text = std::fs::read_to_string(list).with_context(|| format!("read {list}"))?;
    let mut lines = vy_cli::shots::lines(&text).with_context(|| list.clone())?;
    if let Some(only) = a.value("only") {
        lines.retain(|l| l.name.starts_with(only));
        if lines.is_empty() {
            bail!("no line of {list} is called {only}");
        }
    }
    let out = Path::new(a.value("out").unwrap_or("shots"));
    let against = a.value("against").map(Path::new);
    let (said, all) = vy_cli::shots::write(&package, &lines, out, a.has("frames"), against)?;
    for line in said {
        println!("{line}");
    }
    println!("{} line(s), in {}", lines.len(), out.display());
    Ok(if all {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn check_abi(args: &[String]) -> Result<ExitCode> {
    let Some(path) = args.first() else {
        return Ok(usage());
    };
    let checked = vy_cli::check_abi(path)?;
    let b = &checked.report.branches;
    // What the client counts before it compiles (SPEC-9.3.9), and its
    // limits; a module over one is refused here as the client refuses it.
    let most = if b.most == 0 {
        "none in any function".to_string()
    } else {
        format!("{} in function {} at most", b.most, b.function)
    };
    println!(
        "branches (SPEC-9.3.9): {most}, {} squared, {} in all; this client's limits {}, {} and {}",
        b.squared,
        b.total,
        vy_runtime::compile_limit::MAX_FUNCTION_BRANCHES,
        vy_runtime::compile_limit::MAX_MODULE_BRANCHES_SQUARED,
        vy_runtime::compile_limit::MAX_MODULE_BRANCHES
    );
    let largest = vy_runtime::compile_limit::largest(b, &std::fs::read(path)?);
    if !largest.is_empty() {
        println!("most branches: {}", largest.join(", "));
    }
    let report = checked.report.to_string();
    match &checked.compiles {
        Ok(()) => print!("{report}"),
        // The ABI may hold and the client still refuse: its last line says
        // both. Or the ABI does not hold either: its problems, and then the
        // client's own refusal. The client's error follows word for word.
        Err(e) => {
            let text = report.trim_end();
            match text.strip_suffix(": OK") {
                Some(head) => {
                    println!("{head}: OK, but this client refuses to compile the module:")
                }
                None => println!("{text}\nThis client also refuses to compile the module:"),
            }
            println!("{e}");
        }
    }
    Ok(if checked.report.ok() && checked.compiles.is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn render(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(
        args,
        &[
            "out",
            "size",
            "scale",
            "frames",
            "grant",
            "dump-semantic",
            "resource",
            "resource-size",
        ],
        &[],
    )?;
    let (Some(module), Some(out), Some(size)) =
        (a.positional.first(), a.value("out"), a.value("size"))
    else {
        return Ok(usage());
    };
    let (width, height) = vy_cli::parse_size(size)?;
    let scale: f32 = a.value("scale").unwrap_or("1").parse()?;
    let frames: u32 = a.value("frames").unwrap_or("1").parse()?;
    let names: Vec<&str> = a
        .value("grant")
        .map(|v| {
            v.split(',')
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let (capabilities, identity, messaging) = vy_cli::grants(&names)
        .map_err(|n| anyhow!("--grant: unknown capability {n:?} (SPEC-8.2.1)"))?;
    // `--resource <file>` in order gives resource ids 1, 2, .. (SPEC-4.5.1);
    // `--resource-size WxH` states the manifest's size for the one before it
    // (SPEC-8.1.2).
    let mut resources: Vec<vy_cli::Resource> = Vec::new();
    for (name, value) in &a.flags {
        let value = value.as_deref().unwrap_or_default();
        match name.as_str() {
            "resource" => {
                let bytes =
                    std::fs::read(value).with_context(|| format!("reading resource {value}"))?;
                // Raw data by its extension, as a draft has it (SPEC-4.1.5).
                resources.push(vy_cli::Resource {
                    bytes,
                    pixels: vy_cli::Resource::declared(
                        vy_manifest::mime_for_path(value),
                        None,
                        None,
                    ),
                });
            }
            "resource-size" => {
                let last = resources
                    .last_mut()
                    .ok_or_else(|| anyhow!("--resource-size must follow a --resource"))?;
                last.pixels = Some(vy_cli::parse_size(value)?);
            }
            _ => {}
        }
    }
    let settings = vy_cli::FileRender {
        width,
        height,
        scale,
        frames,
        capabilities,
        identity,
        messaging,
        resources,
        dump_semantic: a.value("dump-semantic").map(PathBuf::from),
    };
    let output = vy_cli::render_to_files(module, Path::new(out), &settings)?;
    for log in &output.logs {
        eprintln!("[{:?} {}] {}", log.source, log.level, log.message);
    }
    println!(
        "{out}: {}x{} px, {} display list bytes, {} of at most {frames} frame(s) run, {} raster units{}",
        output.image.width,
        output.image.height,
        output.display_list.len(),
        output.frames_run,
        output.raster.units,
        if output.raster.truncated {
            format!(
                " (budget exhausted after {} ops, SPEC-5.3.3)",
                output.raster.ops_done
            )
        } else {
            String::new()
        }
    );
    Ok(ExitCode::SUCCESS)
}

/// `vy-cli sound`: a case heard without a sound device, and measured.
fn sound(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["out", "root"], &["headphones"])?;
    let Some(case) = a.positional.first() else {
        return Ok(usage());
    };
    let listening = if a.has("headphones") {
        vy_shell::audio::Listening::Headphones
    } else {
        vy_shell::audio::Listening::Speakers
    };
    let heard = vy_cli::conformance::hear_case(&find_root(a.value("root"))?, case, listening)?;
    if let Some(out) = a.value("out") {
        std::fs::write(out, vy_shell::audio::measure::wav(&heard.pcm))
            .with_context(|| out.to_string())?;
    }
    let of = |v: Option<f64>, unit: &str| v.map_or("-".into(), |v| format!("{v:.1} {unit}"));
    let l = vy_shell::audio::measure::measure(&heard.pcm);
    println!(
        "{case}: {:.1} s; {} sounds of {} bytes, {} lists, {} plays, {} at once at most\n\
         loudness {}, its loudest 0.4 s {}, true peak {}",
        heard.pcm.len() as f64 / 2.0 / f64::from(vy_shell::audio::RATE),
        heard.sounds,
        heard.bytes,
        heard.lists,
        heard.plays,
        heard.at_once,
        of(l.whole, "LUFS"),
        of(l.most, "LUFS"),
        of(l.peak, "dBTP"),
    );
    Ok(ExitCode::SUCCESS)
}

fn bench(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["runs", "only", "root", "compare"], &["json"])?;
    let runs: usize = a
        .value("runs")
        .map(str::parse)
        .transpose()?
        .unwrap_or(vy_cli::bench::DEFAULT_RUNS);
    if runs == 0 {
        bail!("--runs must be at least 1");
    }
    let root = find_root(a.value("root"))?;
    let selection = vy_cli::bench::Selection {
        runs,
        only: a.value("only"),
    };
    if cfg!(debug_assertions) && !a.has("json") {
        println!("(debug-bygge: talen är inte budgetens; kör med --release för SPEC §13)");
    }
    let baseline = a
        .value("compare")
        .map(|p| -> Result<vy_cli::bench::Report> {
            let text = std::fs::read_to_string(p).with_context(|| p.to_string())?;
            vy_cli::bench::Report::from_json(&text)
        })
        .transpose()?;
    let rows = vy_cli::bench::run(&root, &selection)?;
    let report = vy_cli::bench::Report::new(runs, rows);
    if a.has("json") {
        print!("{}", report.to_json());
    } else {
        print!("{}", vy_cli::bench::table(&report.rows));
    }
    if let Some(baseline) = baseline {
        let regressions = vy_cli::bench::compare(&baseline, &report)?;
        for r in &regressions {
            eprintln!("regression: {r}");
        }
        if !regressions.is_empty() {
            return Ok(ExitCode::from(1));
        }
        eprintln!("no regression against the baseline (SPEC-12.2.3)");
    }
    Ok(ExitCode::SUCCESS)
}

/// Repository root: `--root`, else the first ancestor of the working directory
/// holding `conformance/cases.toml`.
fn find_root(explicit: Option<&str>) -> Result<PathBuf> {
    if let Some(r) = explicit {
        return Ok(PathBuf::from(r));
    }
    let mut dir = std::env::current_dir()?;
    loop {
        if dir.join(vy_cli::conformance::CASES_FILE).is_file() {
            return Ok(dir);
        }
        if !dir.pop() {
            bail!(
                "{} not found in the working directory or its parents; pass --root",
                vy_cli::conformance::CASES_FILE
            );
        }
    }
}

fn weigh(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["out"], &[])?;
    let (Some(from), Some(to)) = (a.positional.first(), a.value("out")) else {
        return Ok(usage());
    };
    let frames = std::fs::read_to_string(from).with_context(|| format!("reading {from}"))?;
    let weights = vy_cli::weigh::weights(&frames)?;
    std::fs::write(to, vy_cli::weigh::table(&weights)).with_context(|| format!("writing {to}"))?;
    println!("{} job(s) weighed, written to {to}", weights.len());
    Ok(ExitCode::SUCCESS)
}

fn conformance(args: &[String]) -> Result<ExitCode> {
    let a = Args::parse(args, &["root", "frames"], &["update", "stats"])?;
    let root = find_root(a.value("root"))?;
    let results = vy_cli::conformance::run(&root, a.has("update"), &a.positional)?;
    let stats = a.has("stats");
    let mut failed = 0;
    for r in &results {
        let diff = r
            .diff
            .map(|d| format!("{:.3} %", d * 100.0))
            .unwrap_or_else(|| "-".into());
        let sem = match r.semantic_ok {
            Some(true) => " semantic ok",
            Some(false) => " semantic DIFFERS",
            None => "",
        };
        let sound = match r.sound_ok {
            Some(true) => " sound ok",
            Some(false) => " sound DIFFERS",
            None => "",
        };
        match &r.problem {
            None => println!("ok    {:<24} diff {diff}{sem}{sound}", r.name),
            Some(p) => {
                failed += 1;
                println!("FAIL  {:<24} {p}", r.name);
            }
        }
        if stats {
            match &r.stats {
                Some(s) => println!("      {s}"),
                None => println!("      not measured (a shell case, or it did not run)"),
            }
        }
    }
    if stats {
        // The costliest frame of the run, against the budget every frame
        // is held to (SPEC-12.2.4).
        let worst = results
            .iter()
            .filter_map(|r| r.stats.as_ref().map(|s| (s.worst.1, s.worst.0, &r.name)))
            .max();
        if let Some((fuel, frame, name)) = worst {
            println!(
                "costliest frame: {name} frame {frame}, {fuel} fuel of {} ({:.0} %)",
                vy_runtime::FRAME_BUDGET_FUEL,
                fuel as f64 * 100.0 / vy_runtime::FRAME_BUDGET_FUEL as f64
            );
        }
    }
    if let Some(to) = a.value("frames") {
        // A line a frame, also of a case that failed: that is when one
        // wants to see them.
        let mut lines = String::new();
        for r in &results {
            for (k, frame) in r.stats.iter().flat_map(|s| &s.each).enumerate() {
                lines.push_str(&frame.line(&r.name, k + 1));
                lines.push('\n');
            }
        }
        std::fs::write(to, &lines).with_context(|| format!("writing {to}"))?;
        println!("{} frame(s) written to {to}", lines.lines().count());
    }
    if a.has("update") {
        // A case that failed wrote nothing (granskning 0018:3).
        println!("{} golden image(s) written", results.len() - failed);
    }
    Ok(if failed == 0 {
        ExitCode::SUCCESS
    } else {
        println!(
            "{failed} of {} case(s) failed (SPEC-12.2.2, SPEC-12.2.4)",
            results.len()
        );
        ExitCode::FAILURE
    })
}
