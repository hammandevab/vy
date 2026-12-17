//! The native half of W0's question 2: the same drawing code, built with
//! the same release profile for this machine instead of wasm32, timed on
//! the same display lists the browser drew.
//!
//! `cargo run --release --example raster -- <dir> [runs]` reads the
//! `<case>.dl`, `<case>.styles` and `<case>.size` files `test/browser.mjs`
//! wrote, and prints one JSON line per case with the median and the
//! fastest draw in milliseconds, then the same for SPEC-13.2.1's frame
//! (`vy_render::bench::frame_2000` at 1280 × 800).

use std::time::Instant;
use vy_render::{ImageCache, TextEngine};

fn times(runs: usize, mut f: impl FnMut()) -> (f64, f64) {
    f();
    let mut ms: Vec<f64> = (0..runs)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    ms.sort_by(f64::total_cmp);
    (ms[ms.len() / 2], ms[0])
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dir = std::path::Path::new(args.get(1).expect("usage: raster <dir> [runs]"));
    let runs: usize = args.get(2).map_or(50, |r| r.parse().expect("runs"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".dl").map(str::to_string))
        .collect();
    names.sort();
    for name in names {
        let list = std::fs::read(dir.join(format!("{name}.dl"))).expect("dl");
        let styles = std::fs::read(dir.join(format!("{name}.styles"))).expect("styles");
        let size = std::fs::read_to_string(dir.join(format!("{name}.size"))).expect("size");
        let v: Vec<f32> = size
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let (w, h, scale) = (v[0] as u32, v[1] as u32, v[2]);
        let mut text = TextEngine::new();
        for s in styles.chunks_exact(16) {
            let word = |i: usize| [s[i], s[i + 1], s[i + 2], s[i + 3]];
            let font = i32::from_le_bytes(word(0));
            let size = f32::from_le_bytes(word(4));
            let weight = u32::from_le_bytes(word(8)) as i32;
            let color = u32::from_le_bytes(word(12));
            text.style(font, size, weight, color).expect("style");
        }
        let images = ImageCache::from_bytes(Vec::new());
        let (median, best) = times(runs, || {
            vy_render::render(&list, w, h, scale, &mut text, &images).expect("render");
        });
        println!(
            "{{\"case\":\"{name}\",\"native_median_ms\":{median:.3},\"native_best_ms\":{best:.3}}}"
        );
    }
    let mut text = TextEngine::new();
    let frame = vy_render::bench::frame_2000(&mut text, 1280.0, 800.0);
    let (median, best) = times(runs, || {
        vy_render::render(&frame.list, 1280, 800, 1.0, &mut text, &frame.images).expect("render");
    });
    println!(
        "{{\"case\":\"ops-2000\",\"native_median_ms\":{median:.3},\"native_best_ms\":{best:.3}}}"
    );
}
