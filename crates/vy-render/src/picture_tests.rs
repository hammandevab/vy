//! Tests of `PICTURE`'s rule (SPEC-L.34.4, SPEC-L.35): the filter against
//! the rule written out pixel by pixel, what it leaves untouched, its tint,
//! its lies and what it costs.

use super::*;
use crate::raster::tests::Gen;
use crate::raster::{self, OP_UNITS, PIPELINE_WEIGHT};
use crate::tests::serial;
use crate::{ImageCache, RasterPath, Renderer, TextEngine};
use vy_dl::DisplayList;

fn noise(g: &mut Gen, w: u32, h: u32) -> RgbaImage {
    let mut img = RgbaImage::new(w, h);
    for px in img.data.chunks_exact_mut(4) {
        let a = [0, 255, g.below(256) as u8][g.below(3) as usize];
        px.copy_from_slice(&[
            g.below(256) as u8,
            g.below(256) as u8,
            g.below(256) as u8,
            a,
        ]);
    }
    img
}

fn cache_of(img: RgbaImage) -> ImageCache {
    let mut cache = ImageCache::empty(1);
    assert!(cache.set_decoded(1, img));
    cache
}

/// SPEC-L.35.2 word for word, in 128 bits: the weights of pixel `i`.
fn weights(s: i128, d: i128, i: i128) -> Vec<i128> {
    let r = 2 * d.max(s).min(4 * d);
    let t: Vec<i128> = (0..s)
        .map(|j| (r - ((2 * j + 1) * d - (2 * i + 1) * s).abs()).max(0))
        .collect();
    let n: i128 = t.iter().sum();
    let mut w: Vec<i128> = t.iter().map(|t| t * 16384 / n).collect();
    let most = t.iter().max().unwrap();
    let first = t.iter().position(|t| t == most).unwrap();
    w[first] += 16384 - w.iter().sum::<i128>();
    w
}

/// SPEC-L.35.3 and SPEC-L.35.4 for one pixel.
fn pixel(img: &RgbaImage, src: [u16; 4], (dw, dh): (i128, i128), at: (i128, i128)) -> [u8; 4] {
    let (across, down) = (
        weights(i128::from(src[2]), dw, at.0),
        weights(i128::from(src[3]), dh, at.1),
    );
    let half = 1 << 13;
    std::array::from_fn(|c| {
        let v: i128 = down
            .iter()
            .enumerate()
            .map(|(k, wk)| {
                let sum: i128 = across
                    .iter()
                    .enumerate()
                    .map(|(j, wj)| {
                        let q = img
                            .pixel(u32::from(src[0]) + j as u32, u32::from(src[1]) + k as u32)
                            .unwrap();
                        let a = i128::from(q[3]);
                        wj * if c == 3 {
                            255 * a
                        } else {
                            i128::from(q[c]) * a
                        }
                    })
                    .sum();
                wk * ((sum + half) >> 14)
            })
            .sum();
        ((((v + half) >> 14) + 127) / 255) as u8
    })
}

fn one(x: f32, y: f32, w: f32, h: f32, src: [u16; 4], tint: u32) -> Vec<u8> {
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.picture(x, y, w, h, 1, src, tint).unwrap();
    dl.end().unwrap();
    dl.bytes().to_vec()
}

/// SPEC-L.35.1, SPEC-L.35.2, SPEC-L.35.3: every pixel of a picture is what
/// the rule gives, enlarged, shrunk, shrunk past the filter's reach, with a
/// source rectangle inside a sheet, hanging over the canvas and larger than
/// it, where only what shows is filtered.
#[test]
fn spec_l_35_2_the_filter_is_the_rule() {
    let _serial = serial();
    let mut g = Gen(0x5EED_1035);
    let mut parts = 0;
    for case in 0..160 {
        let (iw, ih) = (1 + g.below(60) as u32, 1 + g.below(60) as u32);
        let img = noise(&mut g, iw, ih);
        let sx = g.below(u64::from(iw)) as u16;
        let sy = g.below(u64::from(ih)) as u16;
        let src = [
            sx,
            sy,
            1 + g.below(u64::from(iw) - u64::from(sx)) as u16,
            1 + g.below(u64::from(ih) - u64::from(sy)) as u16,
        ];
        let (cw, ch) = (24u32, 20u32);
        let scale = [1.0f32, 1.25, 1.5, 2.0][case % 4];
        let (x, y) = (g.coord(20.0), g.coord(16.0));
        let (w, h) = match case % 5 {
            0 => (f32::from(src[2]) / scale, f32::from(src[3]) / scale),
            1 => (g.length(4.0), g.length(4.0)),
            2 => (g.length(90.0), g.length(90.0)),
            _ => (g.length(26.0), g.length(26.0)),
        };
        let Some(p) = PicturePlace::new(x, y, w, h, scale, cw, ch) else {
            continue;
        };
        let edge = |v: f32| (f64::from(v) + 0.5).floor() as i64;
        assert_eq!((p.l, p.t), (edge(x * scale), edge(y * scale)));
        assert_eq!(p.w, edge((x + w) * scale) - p.l);
        assert_eq!(p.h, edge((y + h) * scale) - p.t);
        parts += u32::from(p.part[2] < p.w as u32 || p.part[3] < p.h as u32);
        let got = filter(&img, src, &p);
        assert_eq!(got.len() as u64, 4 * p.area());
        for j in 0..p.part[3] {
            for i in 0..p.part[2] {
                let at = ((j * p.part[2] + i) * 4) as usize;
                let want = pixel(
                    &img,
                    src,
                    (i128::from(p.w), i128::from(p.h)),
                    (i128::from(p.part[0] + i), i128::from(p.part[1] + j)),
                );
                assert_eq!(
                    got[at..at + 4],
                    want,
                    "case {case}: ({i}, {j}) of {src:?} at {p:?}"
                );
                assert!(want[..3].iter().all(|c| *c <= want[3]), "premultiplied");
            }
        }
    }
    assert!(parts > 10, "{parts} larger than the canvas");
}

/// SPEC-L.35.2: a picture in its own size on whole pixels is the pixels a
/// `SPRITE` draws; one colour stays that colour at every size; and a
/// checkerboard shrunk to half is even, where `SPRITE` takes every other.
#[test]
fn spec_l_35_2_what_the_filter_leaves_as_it_is() {
    let _serial = serial();
    let mut g = Gen(0x5EED_2035);
    let mut t = TextEngine::new();
    let cache = cache_of(noise(&mut g, 40, 30));
    let src = [3, 5, 32, 20];
    let mut dl = DisplayList::new();
    dl.begin().unwrap();
    dl.sprite(4.0, 2.0, 32.0, 20.0, 1, src, 0).unwrap();
    dl.end().unwrap();
    let sprite = raster::render(dl.bytes(), 48, 32, 1.0, &mut t, &cache).unwrap();
    let list = one(4.0, 2.0, 32.0, 20.0, src, u32::MAX);
    let picture = raster::render(&list, 48, 32, 1.0, &mut t, &cache).unwrap();
    assert!(sprite.image == picture.image);

    let mut flat = RgbaImage::new(50, 50);
    for px in flat.data.chunks_exact_mut(4) {
        px.copy_from_slice(&[201, 77, 13, 255]);
    }
    for d in [1.0f32, 3.0, 7.0, 12.0, 49.0, 50.0, 51.0, 200.0] {
        let p = PicturePlace::new(0.0, 0.0, d, d, 1.0, 256, 256).unwrap();
        for px in filter(&flat, [0, 0, 50, 50], &p).chunks_exact(4) {
            assert_eq!(px, [201, 77, 13, 255], "{d}");
        }
    }

    let mut board = RgbaImage::new(64, 64);
    for (i, px) in board.data.chunks_exact_mut(4).enumerate() {
        let on = (i % 64 + i / 64) % 2 == 0;
        px.copy_from_slice(&if on { [255; 4] } else { [0, 0, 0, 255] });
    }
    let p = PicturePlace::new(0.0, 0.0, 32.0, 32.0, 1.0, 64, 64).unwrap();
    let half = filter(&board, [0, 0, 64, 64], &p);
    let (least, most) =
        (half.chunks_exact(4)).fold((255, 0), |(l, m), q| (q[0].min(l), q[0].max(m)));
    assert!(
        (124..=131).contains(&least) && (124..=131).contains(&most),
        "{least} {most}"
    );
}

/// SPEC-L.35.4: the tint multiplies the colour and the alpha, white leaves
/// the picture alone, and what comes out is premultiplied for every colour,
/// alpha and tint.
#[test]
fn spec_l_35_4_the_tint_multiplies() {
    let _serial = serial();
    let mut t = TextEngine::new();
    let mut img = RgbaImage::new(1, 1);
    img.data.copy_from_slice(&[200, 100, 40, 255]);
    let cache = cache_of(img);
    let draw = |t: &mut TextEngine, tint: u32| {
        let list = one(0.0, 0.0, 4.0, 4.0, [0, 0, 1, 1], tint);
        let out = raster::render(&list, 4, 4, 1.0, t, &cache).unwrap();
        out.image.pixel(2, 2).unwrap()
    };
    assert_eq!(draw(&mut t, 0xFFFF_FFFF), [200, 100, 40, 255]);
    assert_eq!(draw(&mut t, 0x8080_80FF), [100, 50, 20, 255]);
    assert_eq!(draw(&mut t, 0xFF00_00FF), [200, 0, 0, 255]);
    // On the white page: half of it and half of the picture.
    assert_eq!(draw(&mut t, 0xFFFF_FF80), [227, 177, 147, 255]);
    assert_eq!(draw(&mut t, 0xFFFF_FF00), [255; 4]);
    for tint in [0u32, 0x0102_0304, 0xFFFF_FFFF, 0xFF80_01FE, 0xFFFF_FF01] {
        let tint = Tint::new(tint);
        for a in 0..=255u8 {
            for c in [0, a / 2, a] {
                let q = tint.over(&[c, c, c, a]);
                assert!(q[..3].iter().all(|v| *v <= q[3]), "{q:?}");
                if tint.0 == [255; 4] {
                    assert_eq!(q, [c, c, c, a]);
                }
            }
        }
    }
}

/// SPEC-L.34.4: a picture whose image is not there or whose source is not
/// within it, or with a number no destination has, draws nothing and costs
/// its place in the list; the op after it is drawn.
#[test]
fn spec_l_34_4_a_picture_the_list_lies_about_draws_nothing() {
    let _serial = serial();
    let mut t = TextEngine::new();
    let mut g = Gen(0x5EED_4034);
    let cache = cache_of(noise(&mut g, 13, 11));
    let all = [0u16, 0, 13, 11];
    let at = [3.0f32, 3.0, 40.0, 30.0];
    let list = |lies: &[(u16, [f32; 4], [u16; 4])]| {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        for &(id, [x, y, w, h], src) in lies {
            dl.picture(x, y, w, h, id, src, u32::MAX).unwrap();
        }
        dl.rect(40.0, 20.0, 20.0, 20.0, 0.0, 0xAA00_00FF).unwrap();
        dl.end().unwrap();
        dl.bytes().to_vec()
    };
    let lies = [
        (1, at, [0, 0, 14, 11]),
        (1, at, [0, 0, 13, 12]),
        (1, at, [1, 0, 13, 11]),
        (1, at, [13, 0, 1, 1]),
        (1, at, [0, 0, 0, 11]),
        (1, at, [0, 0, 13, 0]),
        (1, at, [u16::MAX; 4]),
        (0, at, all),
        (2, at, all),
        (u16::MAX, at, all),
        (1, [f32::NAN, 0.0, 9.0, 9.0], all),
        (1, [0.0, 0.0, f32::INFINITY, 9.0], all),
        (1, [0.0, 0.0, 2.0e7, 9.0], all),
        (1, [0.0, 0.0, 0.0, 9.0], all),
        (1, [9.0, 0.0, -9.0, 9.0], all),
        (1, [0.2, 0.0, 0.2, 9.0], all),
        (1, [-50.0, 0.0, 20.0, 9.0], all),
    ];
    let without = raster::render(&list(&[]), 60, 40, 1.0, &mut t, &cache).unwrap();
    let with = raster::render(&list(&lies), 60, 40, 1.0, &mut t, &cache).unwrap();
    assert!(with.image == without.image);
    assert_eq!(
        with.report.units,
        without.report.units + lies.len() as u64 * OP_UNITS
    );
    assert_eq!(cache.pictures.counts().0, 0, "nothing was filtered");
    for lie in lies {
        let one = raster::render(&list(&[lie]), 60, 40, 1.0, &mut t, &cache).unwrap();
        assert!(one.image == without.image, "{lie:?}");
    }
    let honest = raster::render(&list(&[(1, at, all)]), 60, 40, 1.0, &mut t, &cache).unwrap();
    assert!(honest.image != without.image);
    // The largest numbers a list may hold: cut to the canvas.
    let huge = (1, [-8.0e6f32, -8.0e6, 1.6e7, 1.6e7], all);
    let huge = raster::render(&list(&[huge]), 60, 40, 4.0, &mut t, &cache).unwrap();
    assert!(huge.image != without.image);
    assert_eq!(cache.pictures.counts().1 % 4, 0);
}

/// SPEC-L.35.5: a picture costs the pixels that are filtered for it, times
/// what an `IMAGE`'s cost and how many times it is shrunk, at most four,
/// the first time and the tenth; whatever a page draws, what is kept stays
/// within its limits.
#[test]
fn spec_l_35_5_what_a_picture_costs_and_keeps() {
    let _serial = serial();
    let mut t = TextEngine::new();
    let mut g = Gen(0x5EED_5035);
    let cache = cache_of(noise(&mut g, 64, 64));
    let units = |t: &mut TextEngine, x: f32, w: f32, h: f32, side: u16| {
        let list = one(x, 0.0, w, h, [0, 0, side, side], u32::MAX);
        let out = raster::render(&list, 100, 50, 1.0, t, &cache).unwrap();
        out.report.units - OP_UNITS
    };
    let pixels = |t: &mut TextEngine, x: f32, w: f32, h: f32, side: u16| {
        units(t, x, w, h, side) / PIPELINE_WEIGHT
    };
    for _ in 0..10 {
        assert_eq!(pixels(&mut t, 0.0, 30.0, 20.0, 20), 600);
    }
    assert_eq!(cache.pictures.counts(), (1, 600 * 4), "filtered once");
    // As the height is shrunk, 20 pixels: in sixteenths, rounded up.
    for (side, each) in [(19, 16), (20, 16), (21, 17), (30, 24), (40, 32), (64, 52)] {
        assert_eq!(units(&mut t, 0.0, 30.0, 20.0, side), 600 * each, "{side}");
    }
    assert_eq!(
        pixels(&mut t, 0.0, 10.0, 8.0, 64),
        80 * 4,
        "shrunk by eight"
    );
    // However small, it is a texture and a call.
    assert_eq!(units(&mut t, 0.0, 2.0, 2.0, 64), LEAST_UNITS);
    // Half off the canvas it is filtered whole, once wherever it slides;
    // larger than the canvas, only what shows is.
    let before = cache.pictures.counts().0;
    assert_eq!(pixels(&mut t, 80.0, 40.0, 20.0, 20), 800);
    assert_eq!(pixels(&mut t, 70.0, 40.0, 20.0, 20), 800);
    assert_eq!(cache.pictures.counts().0, before + 1);
    assert_eq!(pixels(&mut t, -30.0, 160.0, 20.0, 20), 2000);

    // Many small ones: the count is bounded. Many large: the bytes are.
    let img = cache.get(1).unwrap();
    for i in 0..2 * MAX_PICTURES as u16 {
        let p = PicturePlace::new(0.0, 0.0, 1.0, 1.0, 1.0, 64, 64).unwrap();
        let src = [i % 64, i / 64 % 64, 1, 1 + i / 4096];
        if src[1] + src[3] <= 64 {
            cache.pictures.get(1, img, src, &p);
        }
    }
    let kept = cache.pictures.0.lock().unwrap().at.len();
    assert!(kept <= MAX_PICTURES && kept > MAX_PICTURES / 4, "{kept}");
    for i in 0..12 {
        let side = 1200.0 + i as f32;
        let p = PicturePlace::new(0.0, 0.0, side, side, 1.0, 4096, 4096).unwrap();
        let got = cache.pictures.get(1, img, [0, 0, 64, 64], &p);
        assert_eq!(got.data.len() as u64, 4 * p.area());
        let again = cache.pictures.get(1, img, [0, 0, 64, 64], &p);
        assert_eq!(got.id, again.id, "the one just drawn is kept");
        assert!(cache.pictures.counts().1 <= MAX_PICTURE_BYTES);
    }
}

/// SPEC-L.35.4: under clips, over what is there already and a frame at a
/// time, the renderer that repaints what changed gives the reference's
/// bytes; a new tint or a new source rectangle is a change.
#[test]
fn spec_l_35_4_a_kept_frame_is_a_fresh_one() {
    let _serial = serial();
    let mut t = TextEngine::new();
    let mut g = Gen(0x5EED_6035);
    let cache = cache_of(noise(&mut g, 40, 40));
    let mut r = Renderer::new(RasterPath::Fast);
    let (mut src, mut tint, mut x) = ([0u16, 0, 20, 20], u32::MAX, 10.0f32);
    for frame in 0..40 {
        match frame % 4 {
            1 => tint = g.color(),
            2 => src[0] = g.below(20) as u16,
            3 => x += g.coord(6.0) - 3.0,
            _ => {}
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 80.0, 60.0, 0.0, 0x2244_66FF).unwrap();
        dl.clip_push(8.0, 6.0, 50.0, 40.0, if frame % 8 < 4 { 9.0 } else { 0.0 })
            .unwrap();
        dl.picture(x, 4.0, 33.0, 47.0, 1, src, tint).unwrap();
        dl.clip_pop().unwrap();
        dl.end().unwrap();
        for scale in [1.0, 1.5] {
            let (w, h) = ((80.0 * scale) as u32, (60.0 * scale) as u32);
            let want = raster::render(dl.bytes(), w, h, scale, &mut t, &cache).unwrap();
            r.render(dl.bytes(), w, h, scale, &mut t, &cache).unwrap();
            assert!(*r.image() == want.image, "frame {frame} at x{scale}");
        }
    }
}
