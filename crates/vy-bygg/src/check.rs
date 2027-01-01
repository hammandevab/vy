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
use vy_bygg::wire::MAX_PREVIEW_BYTES;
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
        let drawn = (|| -> Result<Vec<String>, String> {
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
            let path = Path::new(out).join("preview.png");
            let drawn = vy_cli::render_to_files(module_path, &path, &settings)
                .map_err(|e| format!("{e:#}"))?;
            let costs: Vec<u64> = drawn.frame_stats.iter().map(|f| f.fuel).collect();
            let mut said: Vec<String> = costs_said(&costs).into_iter().collect();
            let mut image = drawn.image;
            let whole = (image.width, image.height);
            // Grass and leaves hardly pack: a picture that is too large to
            // send is sent in fewer colours, and if that is not enough
            // smaller, and not left out.
            let mut coarse = false;
            loop {
                let long = std::fs::metadata(&path).map_err(|e| e.to_string())?.len();
                if long <= MAX_PREVIEW_BYTES as u64 {
                    break;
                }
                if coarse {
                    let by = (0.9 * MAX_PREVIEW_BYTES as f64 / long as f64).sqrt();
                    let small = |v: u32| ((f64::from(v) * by) as u32).max(1);
                    let (w, h) = (small(image.width), small(image.height));
                    let was = (image.width as usize, image.height as usize);
                    image.data = smaller(&image.data, was, (w as usize, h as usize));
                    (image.width, image.height) = (w, h);
                } else {
                    image
                        .data
                        .iter_mut()
                        .for_each(|v| *v = (*v & !3) | (*v >> 6));
                    coarse = true;
                }
                let png = image.encode_png().map_err(|e| e.to_string())?;
                std::fs::write(&path, png).map_err(|e| e.to_string())?;
            }
            if (image.width, image.height) != whole {
                said.push(format!(
                    "picture: too large to send whole, and shown at {}x{}",
                    image.width, image.height
                ));
            }
            Ok(said)
        })();
        for line in drawn.unwrap_or_else(|e| vec![format!("picture: {e}")]) {
            frames_said.push('\n');
            frames_said.push_str(&line);
        }
    }
    verdict["frames"] = frames_said.into();
    say(&verdict)
}

/// What the frames before the picture cost, when there were any: a page that
/// loads first and then draws costs the most long after the few frames the
/// draft is tried with.
fn costs_said(costs: &[u64]) -> Option<String> {
    let (at, worst) = costs.iter().enumerate().max_by_key(|(_, c)| **c)?;
    let (ms, budget) = (vy_runtime::FUEL_PER_MS, vy_runtime::FRAME_BUDGET_FUEL);
    let over = costs.iter().filter(|c| **c > budget).count();
    let all = costs.len();
    let (at, cost) = (at + 1, *worst as f64 / ms as f64);
    Some(match over {
        0 => format!("picture: of its {all} frames the costliest, number {at}, used {cost:.1} ms of logical time ({worst} fuel)"),
        _ => format!(
            "warning: {over} of the picture's {all} frames used more than the {} ms budget, the costliest, number {at}, {cost:.1} ms ({worst} fuel): the page stutters, and is paused when two in a row do",
            budget / ms
        ),
    })
}

/// Which of `from` pixels in a row pixel `k` of `to` covers, and how much of
/// each.
fn covers(k: usize, from: usize, to: usize) -> impl Iterator<Item = (usize, f32)> {
    let step = from as f32 / to as f32;
    let (a, b) = (k as f32 * step, (k + 1) as f32 * step);
    (a as usize..from.min(b.ceil() as usize)).map(move |i| {
        let part = b.min((i + 1) as f32) - a.max(i as f32);
        (i, part.max(0.0) / step)
    })
}

/// The RGBA picture `data` of `w` by `h` pixels at `to`, each pixel the mean
/// of what it covers.
fn smaller(data: &[u8], (w, h): (usize, usize), to: (usize, usize)) -> Vec<u8> {
    let mut out = Vec::with_capacity(to.0 * to.1 * 4);
    for y in 0..to.1 {
        for x in 0..to.0 {
            let mut sum = [0.0f32; 4];
            for (j, tall) in covers(y, h, to.1) {
                for (i, wide) in covers(x, w, to.0) {
                    for (s, v) in sum.iter_mut().zip(&data[(j * w + i) * 4..]) {
                        *s += tall * wide * f32::from(*v);
                    }
                }
            }
            out.extend(sum.map(|s| (s + 0.5) as u8));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A smaller picture has the mean of what each pixel covers, all of it.
    #[test]
    fn a_picture_is_made_smaller() {
        let rgba = |v: &[u8]| -> Vec<u8> { v.iter().flat_map(|v| [*v, *v, *v, 255]).collect() };
        let data = rgba(&[0, 100, 200, 100, 8, 8, 8, 8]);
        assert_eq!(smaller(&data, (4, 2), (2, 1)), rgba(&[29, 79]));
        assert_eq!(smaller(&data, (4, 2), (4, 2)), data);
        let grey = rgba(&[77; 7 * 5]);
        assert_eq!(smaller(&grey, (7, 5), (3, 4)), rgba(&[77; 12]));
    }

    /// The costliest frame is said, and that it is over the budget.
    #[test]
    fn the_costs_are_said() {
        assert_eq!(costs_said(&[]), None);
        let fine = costs_said(&[1_000_000, 7_100_000, 2]).unwrap();
        assert!(fine.contains("number 2, used 7.1 ms"), "{fine}");
        let over = costs_said(&[9_000_000, 9_500_000, 2]).unwrap();
        assert!(over.starts_with("warning: 2 of the picture's 3"), "{over}");
    }
}
