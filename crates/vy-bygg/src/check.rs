//! `vy-bygg check`: what the service runs in the sandbox after cargo, as a
//! child of its own: the ABI check (`vy-cli check-abi`), the draft against
//! the module and its resources and the frames against the 8 ms budget
//! (`vy-publish build`, SPEC-13.4.1), and the picture (`vy-cli render`).
//! The module runs only in `vy-runtime`, with its budget and memory cap,
//! as in the client, and this process has nothing to give it.
//!
//! The verdict is written, as JSON, to `verdict.json` in the out directory
//! (`builder::VERDICT`): never mixed with what the check prints.

use std::path::Path;
use std::process::ExitCode;
use vy_manifest::{Draft, SigningKey};

/// A key everyone may know: the package made here is a check and is never
/// published, the site signs what it publishes itself.
const THROWAWAY_SEED: [u8; 32] = [0x42; 32];

/// `check <page dir> <module> <out dir> [--size WxH] [--frames N] [--grant a,b]`
pub fn main(args: &[String]) -> ExitCode {
    let (Some(page), Some(module_path), Some(out)) = (args.first(), args.get(1), args.get(2))
    else {
        eprintln!("usage: vy-bygg check <page dir> <module.wasm> <out dir> [--size WxH] [--frames N] [--grant a,b]");
        return ExitCode::from(2);
    };
    let flag = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    let (width, height) = flag("--size")
        .and_then(|s| s.split_once('x'))
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .unwrap_or((800u32, 600u32));
    let frames: u32 = flag("--frames").and_then(|f| f.parse().ok()).unwrap_or(1);
    let grant: Vec<&str> = flag("--grant")
        .map(|g| g.split(',').filter(|n| !n.is_empty()).collect())
        .unwrap_or_default();

    let mut verdict = serde_json::json!({
        "abi_ok": false, "abi": "", "draft_ok": false, "frames": "",
    });
    let verdict_file = Path::new(out).join("verdict.json");
    let say = |v: &serde_json::Value| match std::fs::write(&verdict_file, v.to_string()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("the verdict could not be written: {e}");
            ExitCode::FAILURE
        }
    };
    let module = match std::fs::read(module_path) {
        Ok(m) => m,
        Err(e) => {
            verdict["abi"] = format!("the module could not be read: {e}").into();
            return say(&verdict);
        }
    };
    // 1. The ABI, as `vy-cli check-abi`.
    match vy_runtime::check_abi_bytes(&module) {
        Ok(report) => {
            verdict["abi_ok"] = report.ok().into();
            verdict["abi"] = report.to_string().trim_end().to_string().into();
        }
        Err(e) => {
            verdict["abi"] = format!("check-abi: {e}").into();
            return say(&verdict);
        }
    }
    // 2. The draft against the module and its resources, and the frames,
    //    as `vy-publish build`.
    let page = Path::new(page);
    let draft = match std::fs::read_to_string(page.join("manifest.json"))
        .map_err(|e| e.to_string())
        .and_then(|t| Draft::from_json(&t).map_err(|e| e.to_string()))
    {
        Ok(d) => d,
        Err(e) => {
            verdict["frames"] = format!("error: manifest.json: {e}").into();
            return say(&verdict);
        }
    };
    let resources = match draft.load_resources(page) {
        Ok(r) => r,
        Err(e) => {
            verdict["frames"] = format!("error: a resource: {e}").into();
            return say(&verdict);
        }
    };
    let key = SigningKey::from_seed(&THROWAWAY_SEED);
    let ms = |fuel: u64| fuel as f64 / vy_runtime::FUEL_PER_MS as f64;
    let budget_ms = vy_runtime::FRAME_BUDGET_FUEL / vy_runtime::FUEL_PER_MS;
    let built = vy_publish::asks_its_server(&draft, &module).and_then(|()| {
        vy_publish::build(&draft, module.clone(), resources.clone(), &key)
            .map_err(|e| format!("manifest.json does not hold with the module: {e}"))
    });
    let mut frames_said = match built {
        Err(why) => format!("error: {why}"),
        Ok(package) => match vy_publish::try_frames(&package) {
            Ok((costs, said)) => {
                verdict["draft_ok"] = true.into();
                let worst = costs.iter().map(|c| c.fuel).max().unwrap_or(0);
                let mut lines = format!(
                    "frames: {} run headless, the costliest {:.1} ms of logical time ({worst} fuel), within the {budget_ms} ms budget (SPEC-13.4.1)",
                    costs.len(),
                    ms(worst)
                );
                for line in said {
                    lines.push_str(&format!(
                        "\nwarning: a frame was drawn only in part: {line}"
                    ));
                }
                for line in vy_publish::room_said(&vy_publish::room_left(&package, &costs)) {
                    lines.push('\n');
                    lines.push_str(&line);
                }
                lines
            }
            Err(vy_publish::BuildError::OverBudget { frame, fuel, .. }) => {
                verdict["draft_ok"] = true.into();
                format!(
                        "warning: {frame} used {:.1} ms of logical time ({fuel} fuel), over the {budget_ms} ms frame budget (SPEC-13.4.1): the page stutters on a slow computer",
                        ms(fuel)
                    )
            }
            Err(e) => format!("error: {e}"),
        },
    };
    // 3. The picture, as `vy-cli render`, when the module holds the ABI.
    if verdict["abi_ok"] == true {
        let drawn = (|| -> Result<(), String> {
            let (capabilities, identity, messaging) = vy_cli::grants(&grant)
                .map_err(|n| format!("--grant: unknown capability {n:?} (SPEC-8.2.1)"))?;
            let resources = draft
                .resources
                .iter()
                .zip(resources)
                .map(|(r, input)| vy_cli::Resource {
                    bytes: input.bytes,
                    pixels: vy_cli::Resource::declared(&input.mime, r.w, r.h),
                })
                .collect();
            let settings = vy_cli::FileRender {
                width,
                height,
                scale: 1.0,
                frames,
                capabilities,
                identity,
                messaging,
                resources,
                dump_semantic: None,
            };
            vy_cli::render_to_files(module_path, &Path::new(out).join("preview.png"), &settings)
                .map(|_| ())
                .map_err(|e| format!("{e:#}"))
        })();
        if let Err(e) = drawn {
            frames_said.push_str(&format!("\npicture: {e}"));
        }
    }
    verdict["frames"] = frames_said.into();
    say(&verdict)
}
