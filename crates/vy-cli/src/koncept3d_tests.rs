//! The facit of the 3D layer proposal (docs/3d-lager): two frames of Hopp's
//! first course, drawn by the rules of the proposal before anything of the
//! layer is built. The owner has seen them; they are what the layer is to
//! look like when it is built.

use std::fs;
use std::path::{Path, PathBuf};

use vy_render::RgbaImage;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The facit's frames and the digests they were committed with.
const FACIT: [(&str, &str); 2] = [
    (
        "hopp.png",
        "9bc9759921f0e0e8f5ecb95da5e0bdad683020e280062814258779081ebc2861",
    ),
    (
        "nara.png",
        "bf4dc1da1b029790c029c84b2ab81e1d88b1cb2139ca2528a20038ae59761492",
    ),
];

/// A frame looks like the facit when at most this share of its pixels
/// differ from it by more than [`LOOK_STEP`] of 255 in some channel: the
/// limit `tools/koncept3d/prov` judges a GPU by. Set before any GPU but
/// llvmpipe had drawn the scene; the owner reviews it with what the 3D test
/// reports from real GPUs. Coarse: the whole figure is under 0.5 % of
/// Hopp's frame.
const LOOK_LIMIT: f64 = 0.005;
const LOOK_STEP: u8 = 16;

/// The conformance goldens are drawn by Vy's reference in software
/// (SPEC-11.3.3), which is at 0.010 and 0.020 % of the facit; they are
/// held to the limit `koncept3d.yml` holds the reference to, a tenth of
/// [`LOOK_LIMIT`], so that a golden without the figure fails (granskning
/// 0036:2).
const GOLDEN_LIMIT: f64 = 0.0005;

/// The share of pixels of `a` and `b` that differ by more than `step` in
/// some colour channel; 1 when their sizes differ.
fn differ_by_more_than(a: &RgbaImage, b: &RgbaImage, step: u8) -> f64 {
    if (a.width, a.height) != (b.width, b.height) {
        return 1.0;
    }
    let over = a
        .data
        .chunks_exact(4)
        .zip(b.data.chunks_exact(4))
        .filter(|(p, q)| (0..3).any(|i| p[i].abs_diff(q[i]) > step))
        .count();
    over as f64 / f64::from(a.width * a.height).max(1.0)
}

fn facit(name: &str) -> RgbaImage {
    let path = root().join("docs/3d-lager/facit").join(name);
    RgbaImage::decode_png(&fs::read(&path).unwrap()).unwrap()
}

/// The facit is the one the owner saw: a frame of it cannot change unless
/// this test changes with it, which needs the owner's yes (CLAUDE.md).
#[test]
fn the_3d_facit_is_pinned() {
    for (name, want) in FACIT {
        let bytes = fs::read(root().join("docs/3d-lager/facit").join(name)).unwrap();
        let digest: String = vy_runtime::sha256(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            digest, want,
            "docs/3d-lager/facit/{name} is not the facit the owner saw"
        );
        let img = facit(name);
        assert_eq!((img.width, img.height), (1280, 800), "{name}");
    }
}

/// The measure the facit is held to tells a frame from itself, from a
/// frame a little off, and from the other view.
#[test]
fn the_look_of_a_frame_is_measured() {
    let (hopp, near) = (facit("hopp.png"), facit("nara.png"));
    assert_eq!(differ_by_more_than(&hopp, &hopp, LOOK_STEP), 0.0);
    let mut off = hopp.clone();
    // Every pixel a step off in red, and one in two hundred far off: alike
    // by the first, not by the second. One in two hundred is a GPU's limit
    // and ten times a golden's.
    for (i, px) in off.data.chunks_exact_mut(4).enumerate() {
        px[0] = if i % 200 == 0 {
            px[0] ^ 0x80
        } else {
            px[0].saturating_add(LOOK_STEP)
        };
    }
    let d = differ_by_more_than(&hopp, &off, LOOK_STEP);
    assert!((d - LOOK_LIMIT).abs() < 0.0005 && d > GOLDEN_LIMIT, "{d}");
    assert!(differ_by_more_than(&hopp, &near, LOOK_STEP) > 0.5);
}

/// The 3D layer is done when Hopp's first course drawn through it looks
/// like the facit: its two conformance cases have goldens, and each is
/// within [`GOLDEN_LIMIT`] of its facit. The cases draw the 3D layer alone,
/// as the facit is: the page's display list (Hopp's bars) is empty in them.
/// The conformance gate then holds the client to the goldens, which
/// `modules/hopp3d` draws with the keys F and N.
#[test]
fn the_3d_layer_draws_the_facit() {
    for (golden, name) in [
        ("hopp3d-1280x800@1.png", "hopp.png"),
        ("hopp3d-1280x800@1-nara.png", "nara.png"),
    ] {
        let path = root().join("conformance/golden").join(golden);
        let bytes = fs::read(&path)
            .unwrap_or_else(|e| panic!("{}: {e}; the 3D layer's case is missing", path.display()));
        let ours = RgbaImage::decode_png(&bytes).unwrap();
        let d = differ_by_more_than(&ours, &facit(name), LOOK_STEP);
        assert!(
            d <= GOLDEN_LIMIT,
            "{golden}: {:.3} % of pixels differ from docs/3d-lager/facit/{name} by more than \
             {LOOK_STEP} (at most {:.2} %)",
            d * 100.0,
            GOLDEN_LIMIT * 100.0
        );
    }
}
