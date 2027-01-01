//! Rasterization: rectangles, paths, images, text shaping and glyph cache (SPEC §6).
//!
//! [`render`] is the reference: `vy-cli render`, the conformance suite and
//! the shell's headless screenshots use it. The window uses [`Renderer`],
//! which runs the same drawing code (`raster.rs`) over the regions that
//! changed and in bands on threads, and gives the reference's bytes for
//! every frame (SPEC-11.3.2). There is no GPU path (docs/notes/m5-gpu.md).
#![deny(missing_docs)]

#[cfg(test)]
mod air_tests;
pub mod bench;
#[cfg(test)]
mod clouds_tests;
#[cfg(any(feature = "gpu", test))]
mod counted;
#[cfg(test)]
mod counted_tests;
#[cfg(test)]
mod cut_tests;
mod even;
#[cfg(test)]
mod far_tests;
#[cfg(any(feature = "gpu", test))]
mod fill;
#[cfg(test)]
mod focus_tests;
#[cfg(feature = "gpu")]
pub mod gl;
#[cfg(feature = "gpu")]
mod gl3d;
#[cfg(feature = "gpu")]
pub use vy_gles as gles;
pub mod image;
pub use vy_pace::layer_time;
#[cfg(test)]
mod many_tests;
#[cfg(test)]
mod matter_tests;
#[cfg(test)]
mod mirror_tests;
pub mod model;
#[cfg(test)]
mod over_tests;
pub mod picture;
pub mod raster;
#[cfg(test)]
mod raster_reference;
pub mod renderer;
#[cfg(test)]
mod review_0078;
#[cfg(test)]
mod review_0080;
#[cfg(test)]
mod review_0081;
#[cfg(test)]
mod review_0084;
#[cfg(test)]
mod rim_tests;
#[cfg(any(feature = "gpu", test))]
mod rough;
#[cfg(test)]
mod rough_tests;
pub mod scene3d;
pub mod sealed;
#[cfg(test)]
mod sheer_tests;
#[cfg(test)]
mod skin_tests;
#[cfg(test)]
mod sparks_tests;
#[cfg(test)]
mod stage;
#[cfg(test)]
mod toon_tests;
#[cfg(test)]
mod water_tests;
#[cfg(test)]
mod wind_tests;

pub use cosmic_text::SwashImage;
pub use image::{diff_ratio, ImageCache, ImageError, Resource, RgbaImage, MAX_IMAGE_CACHE_BYTES};
pub use model::{Model, Models, Skin};
pub use raster::{
    layer_charge, raster_budget_units, render, render_limited, render_over, LayerFate,
    RasterReport, RenderError, Rendered, MASK_WEIGHT, OP_UNITS, PIPELINE_WEIGHT,
    RASTER_BUDGET_OVERDRAWS, RASTER_BUDGET_UNITS,
};
pub use renderer::{FrameInfo, RasterPath, Renderer};
pub use scene3d::Charge;
pub use text::{pack_x100, CacheStats, Size, TextEngine};
pub use vy_text as text;

#[cfg(test)]
mod tests {
    use super::*;
    use vy_abi::{err, font, limits, weight};
    use vy_dl::{DisplayList, Fit};

    /// Held by the tests that assert a wall-clock bound and by the
    /// CPU-heavy tests of this crate, so a timing never shares the machine
    /// with the comparisons of `raster.rs` (two CPUs in CI).
    pub(crate) static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

    pub(crate) fn serial() -> std::sync::MutexGuard<'static, ()> {
        SERIAL.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn sans(engine: &mut TextEngine, size: f32) -> u16 {
        engine
            .style(font::SANS, size, weight::NORMAL, 0x0000_00FF)
            .unwrap()
    }

    /// `render` with no image resources: the image alone.
    fn render(
        dl: &[u8],
        w: u32,
        h: u32,
        scale: f32,
        t: &mut TextEngine,
    ) -> Result<RgbaImage, RenderError> {
        render_full(dl, w, h, scale, t).map(|r| r.image)
    }

    /// `render` with no image resources: image and report.
    fn render_full(
        dl: &[u8],
        w: u32,
        h: u32,
        scale: f32,
        t: &mut TextEngine,
    ) -> Result<Rendered, RenderError> {
        raster::render(dl, w, h, scale, t, &ImageCache::from_bytes(Vec::new()))
    }

    /// PNG of a `w` × `h` image whose pixel `(x, y)` is `f(x, y)`.
    fn png(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut img = RgbaImage::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                img.data[i..i + 4].copy_from_slice(&f(x, y));
            }
        }
        img.encode_png().unwrap()
    }

    /// SPEC-5.2.4, SPEC-6.4.3: text wraps at max_w and the height grows as the width shrinks;
    /// dl_text reports that height times 100.
    #[test]
    fn spec_6_4_3_text_wrap_and_height() {
        let mut t = TextEngine::new();
        let s = sans(&mut t, 16.0);
        let line = 16.0 * text::LINE_HEIGHT_FACTOR;
        let txt = "Den här sidan är en WebAssembly-modul som ritar sig själv.";
        let wide = t.measure(s, 10_000.0, txt).unwrap();
        assert_eq!(wide.h, line, "one line when nothing wraps");
        assert!(wide.w > 100.0);
        let narrow = t.measure(s, 120.0, txt).unwrap();
        assert!(narrow.h > wide.h, "{narrow:?} vs {wide:?}");
        assert!(narrow.w <= 120.0, "wrapped width {}", narrow.w);
        assert_eq!(narrow.h % line, 0.0, "height is whole lines");
        // Packed measurement: width in the high 32 bits, height in the low,
        // as both `dl_text` and `text_measure` return it (SPEC-5.2.4, SPEC-5.2.5).
        let packed = pack_x100(narrow.w, narrow.h);
        assert_eq!(
            (packed & 0xFFFF_FFFF) as i32,
            (narrow.h * 100.0).round() as i32
        );
        assert_eq!((packed >> 32) as i32, (narrow.w * 100.0).round() as i32);
        assert_eq!(t.measure(99, 100.0, txt), Err(err::E_STYLE));
        // `max_w <= 0` means no wrapping at all (SPEC-6.4.3).
        for w in [0.0, -1.0, -1e9] {
            assert_eq!(t.measure(s, w, txt).unwrap(), wide, "max_w {w}");
        }
    }

    /// SPEC-5.2.5, SPEC-5.2.4: each packed half is at most 2³¹ − 1, so a
    /// 21 million pixel wide line is still a non-negative `i64` and never
    /// mistaken for a status code; negative and non-finite inputs pack as 0.
    #[test]
    fn spec_5_2_5_packed_halves_fit_i32() {
        let wide = pack_x100(21_474_840.0, 1.0);
        assert_eq!(
            wide >> 32,
            2_147_483_647,
            "21.5 million px clamps to 2^31 - 1"
        );
        assert_eq!(wide & 0xFFFF_FFFF, 100);
        assert!(wide >= 0);
        let over = pack_x100(1e12, 1e12);
        assert_eq!(over >> 32, i64::from(i32::MAX));
        assert_eq!(over & 0xFFFF_FFFF, i64::from(i32::MAX));
        assert!(over >= 0, "clamped halves never set the sign bit");
        assert_eq!(pack_x100(-5.0, f32::NAN), 0);
        assert_eq!(pack_x100(1.234, 5.678), (123 << 32) | 568);
    }

    /// SPEC-6.3.1: scale 2 gives twice the physical pixels and the same logical layout.
    #[test]
    fn spec_6_3_1_dpi_scaling() {
        let mut t = TextEngine::new();
        let s = sans(&mut t, 20.0);
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 100.0, 50.0, 0.0, 0xFF00_00FF).unwrap();
        dl.rect(10.0, 10.0, 20.0, 20.0, 4.0, 0x0000_FFFF).unwrap();
        dl.text(10.0, 30.0, 80.0, s, b"Vy").unwrap();
        dl.end().unwrap();
        let one = render(dl.bytes(), 100, 50, 1.0, &mut t).unwrap();
        let two = render(dl.bytes(), 200, 100, 2.0, &mut t).unwrap();
        assert_eq!((one.width, one.height), (100, 50));
        assert_eq!((two.width, two.height), (200, 100));
        // The blue square covers logical (10..30, 10..30): physical 2x at scale 2.
        assert_eq!(one.pixel(15, 15).unwrap(), [0, 0, 255, 255]);
        assert_eq!(two.pixel(30, 30).unwrap(), [0, 0, 255, 255]);
        assert_eq!(two.pixel(59, 40).unwrap(), [0, 0, 255, 255]);
        assert_eq!(two.pixel(40, 59).unwrap(), [0, 0, 255, 255]);
        assert_eq!(two.pixel(70, 70).unwrap(), [255, 0, 0, 255]);
        assert_eq!(one.pixel(35, 15).unwrap(), [255, 0, 0, 255]);
        // Measurements are logical and independent of scale.
        let m = t.measure(s, 80.0, "Vy").unwrap();
        assert_eq!(m.h, 25.0);
    }

    /// SPEC-6.4.1: a TEXT op carries UTF-8 bytes, never glyph ids; shaping is the host's job.
    #[test]
    fn spec_6_4_1_host_shaping() {
        let mut t = TextEngine::new();
        let s = sans(&mut t, 16.0);
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.text(0.0, 0.0, 200.0, s, "Hej från Vy – ﬁ".as_bytes())
            .unwrap();
        dl.end().unwrap();
        let ops = vy_dl::decode(dl.bytes()).unwrap();
        let vy_dl::Op::Text { text, .. } = &ops[0] else {
            panic!("expected TEXT");
        };
        assert_eq!(std::str::from_utf8(text).unwrap(), "Hej från Vy – ﬁ");
        // The host produces pixels from those bytes; the module never sees glyphs.
        let img = render(dl.bytes(), 200, 30, 1.0, &mut t).unwrap();
        let dark = img
            .data
            .chunks_exact(4)
            .filter(|p| p[0] < 128 && p[3] == 255)
            .count();
        assert!(dark > 50, "text was rasterized ({dark} dark pixels)");
    }

    /// SPEC-6.4.2, SPEC-5.2.5: resource ids −1 sans, −2 serif, −3 mono,
    /// −4 ui, −5 emoji are the built-in roles (`vy_abi::font`); anything
    /// else is E_RESOURCE; a bad size is E_ARG.
    #[test]
    fn spec_6_4_2_builtin_font_roles() {
        let mut t = TextEngine::new();
        for id in font::MIN..=font::SANS {
            assert!(font::name(id).is_some(), "{id} is a role");
            let sid = t.style(id, 16.0, weight::NORMAL, 0).unwrap();
            assert!(sid > 0, "role {id}");
            assert!(t.measure(sid, 100.0, "abc").unwrap().w > 0.0, "role {id}");
        }
        assert_eq!(t.style(-6, 16.0, 400, 0), Err(err::E_RESOURCE));
        assert_eq!(t.style(0, 16.0, 400, 0), Err(err::E_RESOURCE));
        assert_eq!(t.style(-1, 0.0, 400, 0), Err(err::E_ARG));
        assert_eq!(t.style(-1, f32::NAN, 400, 0), Err(err::E_ARG));
        // Serif and mono are distinct faces: the same string measures differently.
        let sans = t.style(font::SANS, 16.0, 400, 0).unwrap();
        let serif = t.style(font::SERIF, 16.0, 400, 0).unwrap();
        let mono = t.style(font::MONO, 16.0, 400, 0).unwrap();
        let w = |t: &mut TextEngine, s| t.measure(s, 1000.0, "iiii mmmm").unwrap().w;
        let (a, b, c) = (w(&mut t, sans), w(&mut t, serif), w(&mut t, mono));
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(b, c);
        // `ui` and `emoji` are the sans faces in 1.0.
        let ui = t.style(font::UI, 16.0, 400, 0).unwrap();
        let emoji = t.style(font::EMOJI, 16.0, 400, 0).unwrap();
        assert_eq!(w(&mut t, ui), a);
        assert_eq!(w(&mut t, emoji), a);
    }

    /// SPEC-5.2.5: `weight` is 1..=1000; a value outside is clamped, never
    /// refused, and the text is drawn with the bundled face nearest the
    /// weight, the heavier on a tie: sans 1–549 is DejaVu Sans, 550–1000
    /// DejaVu Sans Bold; serif and mono have one face for every weight.
    #[test]
    fn spec_5_2_5_weight_clamps_to_nearest_face() {
        let mut t = TextEngine::new();
        let txt = "Hamburgefonstiv";
        let width = |t: &mut TextEngine, role, w| {
            let s = t.style(role, 16.0, w, 0).unwrap();
            t.measure(s, 0.0, txt).unwrap().w
        };
        let book = width(&mut t, font::SANS, weight::NORMAL);
        let bold = width(&mut t, font::SANS, weight::BOLD);
        assert!(bold > book, "bold is wider: {bold} vs {book}");
        for w in [i32::MIN, -1, 0, 1, 100, 300, 400, 500, 549] {
            assert_eq!(width(&mut t, font::SANS, w), book, "weight {w}");
            assert_eq!(text::face_weight(font::SANS, w), Some(400));
        }
        for w in [550, 551, 600, 700, 900, 1000, 1001, i32::MAX] {
            assert_eq!(width(&mut t, font::SANS, w), bold, "weight {w}");
            assert_eq!(text::face_weight(font::SANS, w), Some(700));
        }
        // The style remembers the clamped request and the face it got.
        let s = t.style(font::SANS, 16.0, 5000, 0).unwrap();
        let style = t.get_style(s).unwrap();
        assert_eq!((style.weight, style.face_weight), (1000, 700));
        let s = t.style(font::UI, 16.0, 0, 0).unwrap();
        assert_eq!(t.get_style(s).unwrap().weight, 1);
        assert_eq!(t.get_style(s).unwrap().face_weight, 400);
        // Serif and mono never borrow a bold face from another family.
        for role in [font::SERIF, font::MONO] {
            let one = width(&mut t, role, 400);
            for w in [1, 600, 700, 1000] {
                assert_eq!(width(&mut t, role, w), one, "role {role} weight {w}");
                assert_eq!(text::face_weight(role, w), Some(400));
            }
            assert_ne!(one, bold, "not DejaVu Sans Bold");
        }
        assert_eq!(text::face_weight(0, 400), None);
    }

    /// SPEC-6.1.3, SPEC-6.1.4: later ops paint over earlier ones and clipping limits drawing.
    #[test]
    fn spec_6_1_3_paint_order_and_clip() {
        let mut t = TextEngine::new();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 40.0, 40.0, 0.0, 0xFF00_00FF).unwrap();
        dl.clip_push(0.0, 0.0, 20.0, 40.0, 0.0).unwrap();
        dl.rect(0.0, 0.0, 40.0, 40.0, 0.0, 0x00FF_00FF).unwrap();
        dl.clip_pop().unwrap();
        dl.path(
            0x0000_FFFF,
            2.0,
            &[
                vy_dl::PathCmd::MoveTo(0.0, 35.0),
                vy_dl::PathCmd::LineTo(40.0, 35.0),
            ],
        )
        .unwrap();
        dl.end().unwrap();
        let img = render(dl.bytes(), 40, 40, 1.0, &mut t).unwrap();
        assert_eq!(
            img.pixel(5, 5).unwrap(),
            [0, 255, 0, 255],
            "inside clip: green over red"
        );
        assert_eq!(
            img.pixel(30, 5).unwrap(),
            [255, 0, 0, 255],
            "outside clip: red stays"
        );
        assert_eq!(img.pixel(30, 35).unwrap(), [0, 0, 255, 255], "line on top");
    }

    /// SPEC-5.2.3, SPEC-C.1.1, SPEC-6.1.4: a `CLIP_PUSH` with a radius clips
    /// to a rounded rectangle: the corners stay untouched and the middle is
    /// painted; a radius of 0 is the plain rectangle of before, byte for
    /// byte; nested rounded and plain clips intersect; the radius scales
    /// with the DPI (SPEC-6.3.1).
    #[test]
    fn spec_5_2_3_rounded_clip() {
        let mut t = TextEngine::new();
        let list = |radius: f32| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.clip_push(10.0, 10.0, 40.0, 40.0, radius).unwrap();
            dl.rect(0.0, 0.0, 60.0, 60.0, 0.0, 0xFF00_00FF).unwrap();
            dl.clip_pop().unwrap();
            dl.end().unwrap();
            dl.bytes().to_vec()
        };
        let white = [255, 255, 255, 255];
        let red = [255, 0, 0, 255];
        let round = render(&list(12.0), 60, 60, 1.0, &mut t).unwrap();
        assert_eq!(round.pixel(10, 10).unwrap(), white, "corner is clipped");
        assert_eq!(round.pixel(49, 49).unwrap(), white, "every corner");
        assert_eq!(round.pixel(30, 30).unwrap(), red, "the middle is painted");
        assert_eq!(
            round.pixel(30, 10).unwrap(),
            red,
            "the straight edge is kept"
        );
        assert_eq!(round.pixel(5, 30).unwrap(), white, "outside the rectangle");
        let partial = (10..16)
            .flat_map(|x| (10..16).map(move |y| (x, y)))
            .map(|(x, y)| round.pixel(x, y).unwrap())
            .any(|p| p[1] > 0 && p[1] < 255);
        assert!(partial, "the arc is anti-aliased");

        let square = render(&list(0.0), 60, 60, 1.0, &mut t).unwrap();
        assert_eq!(
            square.pixel(10, 10).unwrap(),
            red,
            "radius 0 keeps the corner"
        );
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.clip_push(10.0, 10.0, 40.0, 40.0, 0.0).unwrap();
        dl.rect(0.0, 0.0, 60.0, 60.0, 0.0, 0xFF00_00FF).unwrap();
        dl.clip_pop().unwrap();
        dl.end().unwrap();
        assert_eq!(render(dl.bytes(), 60, 60, 1.0, &mut t).unwrap(), square);

        // Nested: a rounded clip inside a plain one keeps both limits.
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.clip_push(0.0, 0.0, 30.0, 60.0, 0.0).unwrap();
        dl.clip_push(10.0, 10.0, 40.0, 40.0, 12.0).unwrap();
        dl.rect(0.0, 0.0, 60.0, 60.0, 0.0, 0xFF00_00FF).unwrap();
        dl.clip_pop().unwrap();
        dl.clip_pop().unwrap();
        dl.end().unwrap();
        let nested = render(dl.bytes(), 60, 60, 1.0, &mut t).unwrap();
        assert_eq!(nested.pixel(20, 30).unwrap(), red);
        assert_eq!(
            nested.pixel(40, 30).unwrap(),
            white,
            "cut by the outer clip"
        );
        assert_eq!(
            nested.pixel(10, 10).unwrap(),
            white,
            "and by the rounded one"
        );

        // DPI: at scale 2 the corner clipped away is twice as large.
        let big = render(&list(12.0), 120, 120, 2.0, &mut t).unwrap();
        assert_eq!(big.pixel(22, 22).unwrap(), white);
        assert_eq!(big.pixel(60, 60).unwrap(), red);
    }

    /// SPEC-C.1.2: paths fill (stroke_w 0) and stroke; images draw something.
    #[test]
    fn spec_c_1_2_path_fill_and_stroke() {
        use vy_dl::PathCmd;
        let mut t = TextEngine::new();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        let tri = [
            PathCmd::MoveTo(0.0, 0.0),
            PathCmd::LineTo(40.0, 0.0),
            PathCmd::LineTo(0.0, 40.0),
            PathCmd::Close,
        ];
        dl.path(0x0000_00FF, 0.0, &tri).unwrap();
        dl.path(
            0xFF00_00FF,
            2.0,
            &[PathCmd::MoveTo(0.0, 39.0), PathCmd::LineTo(40.0, 39.0)],
        )
        .unwrap();
        dl.image(80.0, 80.0, 10.0, 10.0, 1, Fit::Contain).unwrap();
        dl.end().unwrap();
        let img = render(dl.bytes(), 100, 100, 1.0, &mut t).unwrap();
        assert_eq!(img.pixel(5, 5).unwrap(), [0, 0, 0, 255], "filled triangle");
        assert_eq!(
            img.pixel(35, 35).unwrap(),
            [255, 255, 255, 255],
            "outside triangle"
        );
        assert_eq!(img.pixel(30, 39).unwrap(), [255, 0, 0, 255], "stroked line");
        assert_eq!(
            img.pixel(85, 85).unwrap(),
            [128, 128, 128, 255],
            "image placeholder when the resource is not decoded"
        );
    }

    /// A test file, and the same picture as the format's own library has it.
    macro_rules! webp_and_png {
        ($name:literal) => {
            (
                $name,
                include_bytes!(concat!("../testdata/", $name, ".webp")).as_slice(),
                include_bytes!(concat!("../testdata/", $name, ".png")).as_slice(),
            )
        };
    }

    /// SPEC-6.5.1: an image resource is decoded at its first use and cached
    /// for the package; a side above 8192 px is refused from the header alone;
    /// bytes that are not a PNG, id 0 (SPEC-4.5.1) and unknown ids are
    /// `E_RESOURCE`; the refusal is cached as well.
    #[test]
    fn spec_6_5_1_image_decode_limits() {
        let max = limits::MAX_IMAGE_SIDE_PX;
        let small = png(2, 1, |x, _| {
            if x == 0 {
                [255, 0, 0, 255]
            } else {
                [0, 0, 255, 255]
            }
        });
        let wide = png(max, 1, |_, _| [0, 255, 0, 255]);
        let too_wide = png(max + 1, 1, |_, _| [0, 255, 0, 255]);
        let too_tall = png(1, max + 1, |_, _| [0, 255, 0, 255]);
        let garbage = b"RIFF....WEBPVP8 ".to_vec();
        let mut cache =
            ImageCache::from_bytes(vec![small, wide, too_wide, too_tall, garbage.clone()]);
        assert_eq!(cache.resource_count(), 5);
        assert_eq!(cache.decodes(), 0, "nothing decoded before first use");
        assert_eq!(
            cache.get(1),
            Err(ImageError::Unknown),
            "lazy: not yet decoded"
        );

        let img = cache.decode(1).unwrap();
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.pixel(1, 0).unwrap(), [0, 0, 255, 255]);
        assert_eq!(cache.decodes(), 1);
        cache.decode(1).unwrap();
        assert_eq!(cache.decodes(), 1, "second use is a cache hit");
        assert_eq!(cache.ensure(1), 0, "a cache hit reads no resource bytes");
        assert_eq!(cache.decoded_bytes(), 8);

        assert_eq!(cache.decode(2).unwrap().width, max, "8192 is allowed");
        assert_eq!(
            cache.decode(3),
            Err(ImageError::TooLarge {
                width: max + 1,
                height: 1,
                max_side: max
            })
        );
        assert_eq!(
            cache.decode(4),
            Err(ImageError::TooLarge {
                width: 1,
                height: max + 1,
                max_side: max
            })
        );
        assert_eq!(
            cache.decoded_bytes(),
            8 + max as usize * 4,
            "refused images hold no pixels"
        );
        assert!(matches!(cache.decode(5), Err(ImageError::Decode(_))));
        let decodes = cache.decodes();
        assert!(matches!(cache.decode(5), Err(ImageError::Decode(_))));
        assert_eq!(cache.decodes(), decodes, "a failure is cached too");
        assert_eq!(
            cache.decode(0),
            Err(ImageError::Unknown),
            "id 0 is the module"
        );
        assert_eq!(cache.decode(6), Err(ImageError::Unknown));
        assert_eq!(cache.decode(u16::MAX), Err(ImageError::Unknown));

        // Every refusal is one ABI code: E_RESOURCE.
        for e in [
            ImageError::Unknown,
            ImageError::TooLarge {
                width: 1,
                height: 1,
                max_side: 1,
            },
            ImageError::Decode(String::new()),
            ImageError::CacheFull,
        ] {
            assert_eq!(e.code(), err::E_RESOURCE);
        }

        // The decoded cache is bounded (SPEC-9.3.1): with a full cache a new
        // decode is refused and nothing is held for it.
        let one = png(1, 1, |_, _| [1, 2, 3, 4]);
        let mut cache = ImageCache::from_bytes(vec![one.clone(), one]);
        cache.decoded_bytes = MAX_IMAGE_CACHE_BYTES - 4;
        cache.decode(1).unwrap();
        assert_eq!(cache.decode(2), Err(ImageError::CacheFull));
        assert_eq!(cache.decoded_bytes(), MAX_IMAGE_CACHE_BYTES);
    }

    /// SPEC-9.3.11: what no frame has drawn for the longest gives up its room
    /// to what this one draws, and is decoded again when it is drawn;
    /// nothing this frame has drawn is let go, and an image without room is
    /// tried again in the next.
    #[test]
    fn spec_9_3_11_an_image_that_is_not_drawn_gives_up_its_room() {
        let pixel = |c: u8| Resource {
            bytes: png(1, 1, |_, _| [c, 2, 3, 4]),
            pixels: Some((1, 1)),
        };
        let mut cache = ImageCache::new((1..=4).map(pixel).collect());
        cache.hold_at_most(8);
        cache.begin_frame();
        cache.decode(1).unwrap();
        cache.decode(2).unwrap();
        // One frame draws three: the third has no room, and is not decoded.
        assert_eq!(cache.decode(3), Err(ImageError::CacheFull));
        assert_eq!((cache.decodes(), cache.decoded_bytes()), (2, 8));
        assert!(cache.take_dropped().is_empty());
        // The next draws 1 and 3: 2 goes.
        cache.begin_frame();
        cache.decode(1).unwrap();
        let before = cache.generation();
        assert_eq!(cache.decode(3).unwrap().data[0], 3);
        assert_ne!(cache.generation(), before);
        assert_eq!(cache.get(2), Err(ImageError::Unknown));
        assert_eq!(cache.take_dropped(), [2]);
        assert!(cache.take_dropped().is_empty());
        // Then only 3, and then 2 and 4: 1 goes before 3, 2 comes back as it
        // was, and never more than the limit is held.
        cache.begin_frame();
        cache.decode(3).unwrap();
        cache.begin_frame();
        assert_eq!(cache.decode(2).unwrap().data, [2, 2, 3, 4]);
        assert_eq!(cache.take_dropped(), [1]);
        cache.decode(4).unwrap();
        assert_eq!(cache.take_dropped(), [3]);
        assert_eq!(cache.decoded_bytes(), 8);
    }

    /// SPEC-9.3.11, review 0196: decoding is not charged, so a page that has
    /// the same images decoded over and over does it at a pace: a cache's
    /// worth in 120 frames. The first time of each is not counted.
    #[test]
    fn spec_9_3_11_what_is_decoded_again_has_a_pace() {
        let pixel = |c: u8| Resource {
            bytes: png(1, 1, |_, _| [c, 2, 3, 4]),
            pixels: Some((1, 1)),
        };
        let mut cache = ImageCache::new((1..=3).map(pixel).collect());
        cache.hold_at_most(8);
        let mut drawn = 0;
        for frame in 0..240u16 {
            cache.begin_frame();
            // One of three in turn, with room for two: decoded each time.
            drawn += u32::from(cache.decode(frame % 3 + 1).is_ok());
        }
        assert_eq!(cache.decodes(), 3 + 2 + 2);
        // Those refused were let be, and what was held went on being drawn.
        assert!(drawn > 150, "{drawn}");
        for _ in 0..120 {
            cache.begin_frame();
        }
        for id in 1..=3 {
            cache.begin_frame();
            assert!(cache.decode(id).is_ok(), "{id}: after a while again");
        }
    }

    /// SPEC-9.3.11: whoever holds a copy lets go of its own when told, but
    /// has it for what is shown until the next frame; its room is free at
    /// once, and no more than as much again is held like that.
    #[test]
    fn spec_9_3_11_a_copy_keeps_what_is_shown_until_the_next_frame() {
        let one = |c: u8| RgbaImage {
            width: 1,
            height: 1,
            data: vec![c, 0, 0, 255],
        };
        let mut copy = ImageCache::empty(4);
        copy.hold_at_most(4);
        assert!(copy.set_decoded(2, one(2)));
        assert!(!copy.set_decoded(4, one(4)), "no room");
        assert!(!copy.set_decoded(2, one(9)), "held already");
        copy.let_go(2);
        copy.let_go(2);
        copy.let_go(0);
        copy.let_go(99);
        assert_eq!(copy.get(2).unwrap().data[0], 2, "still shown");
        assert!(copy.set_decoded(4, one(4)));
        assert_eq!(copy.decoded_bytes(), 4);
        // More than a cache's worth waiting to go: the next goes at once.
        copy.let_go(4);
        assert_eq!(copy.get(4), Err(ImageError::Unknown));
        assert_eq!(copy.decoded_bytes(), 0);
        copy.begin_frame();
        assert_eq!(copy.get(2), Err(ImageError::Unknown));
        // One that is to go and comes again before the frame is the new one.
        assert!(copy.set_decoded(2, one(5)));
        copy.let_go(2);
        assert!(copy.set_decoded(2, one(6)));
        copy.begin_frame();
        assert_eq!(copy.get(2).unwrap().data[0], 6);
        assert_eq!(copy.decoded_bytes(), 4);
    }

    /// SPEC-6.5.1, SPEC-12.2.2: `decode_png`, which reads goldens back, checks
    /// the declared size against the canvas limit before it allocates, like
    /// the resource path checks SPEC-6.5.1's. A 33-byte file whose header
    /// claims 65535 x 65535 px would otherwise ask for 16 GB and abort the
    /// process (found by fuzzing in review 0002).
    #[test]
    fn spec_6_5_1_decode_png_header_checked_before_alloc() {
        fn crc32(data: &[u8]) -> u32 {
            let mut crc = 0xFFFF_FFFFu32;
            for &b in data {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        0xEDB8_8320 ^ (crc >> 1)
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        /// A real 1 x 1 PNG whose IHDR is rewritten to claim `w` x `h`.
        fn claiming(w: u32, h: u32) -> Vec<u8> {
            let mut bytes = png(1, 1, |_, _| [0, 0, 0, 255]);
            bytes[16..20].copy_from_slice(&w.to_be_bytes());
            bytes[20..24].copy_from_slice(&h.to_be_bytes());
            let crc = crc32(&bytes[12..29]);
            bytes[29..33].copy_from_slice(&crc.to_be_bytes());
            bytes
        }
        let max = raster::MAX_CANVAS_SIDE_PX;
        for (w, h) in [
            (u16::MAX as u32, u16::MAX as u32),
            (max + 1, 1),
            (1, max + 1),
            (u32::MAX, 1),
        ] {
            let err = RgbaImage::decode_png(&claiming(w, h)).unwrap_err();
            assert!(
                err.to_string().contains(&format!("exceeds {max} px")),
                "{w}x{h}: {err}"
            );
        }
        // At the limit the header passes and the refusal comes from the
        // missing pixel data instead: the check is on the header alone.
        let err = RgbaImage::decode_png(&claiming(max, 1)).unwrap_err();
        assert!(!err.to_string().contains("exceeds"), "{err}");
        // Honest sizes decode as before, up to the canvas limit.
        let wide = png(max, 1, |_, _| [1, 2, 3, 4]);
        assert_eq!(RgbaImage::decode_png(&wide).unwrap().width, max);
    }

    /// SPEC-4.1.5, SPEC-6.5.1: a WebP resource is drawn as a PNG is. Each
    /// kind gives what the format's own library gives for the same file
    /// (`testdata/*.png`, by libwebp 1.6.0): lossless and lossy, with and
    /// without alpha, to the last bit, for the same file is to look the same
    /// in every client (SPEC-11.3.1).
    #[test]
    fn spec_4_1_5_webp_decodes_as_its_own_library_does() {
        for (name, webp, png) in [
            webp_and_png!("lossless"),
            webp_and_png!("lossless-alpha"),
            webp_and_png!("lossy"),
            webp_and_png!("lossy-alpha"),
        ] {
            let is = RgbaImage::decode_webp(webp).unwrap();
            let own = RgbaImage::decode_png(png).unwrap();
            assert_eq!((is.width, is.height), (37, 23), "{name}");
            let far = is.data.iter().zip(&own.data).map(|(a, b)| a.abs_diff(*b));
            assert_eq!(far.max(), Some(0), "{name}");

            let mut cache = ImageCache::new(vec![Resource::with_size(webp.to_vec(), 37, 23)]);
            assert_eq!(cache.decode(1).unwrap(), &is, "{name} as a resource");
            let mut wrong = ImageCache::new(vec![Resource::with_size(webp.to_vec(), 23, 37)]);
            let said = wrong.decode(1).unwrap_err();
            assert!(matches!(said, ImageError::SizeMismatch { .. }), "{said}");
        }
    }

    /// SPEC-6.5.1, SPEC-9.3.1: what a WebP's header says is checked before
    /// anything is made room for, and a file that is animated, or that has a
    /// frame of another size than the image, is refused.
    #[test]
    fn spec_6_5_1_webp_is_refused_by_its_header() {
        let refused = |bytes: &[u8]| {
            let mut cache = ImageCache::from_bytes(vec![bytes.to_vec()]);
            let e = cache.decode(1).unwrap_err();
            assert_eq!(cache.decoded_bytes(), 0);
            e
        };
        let lossy: &[u8] = include_bytes!("../testdata/lossy.webp");
        // 14 bits a side, at 26 and 28: 16383 is above the 8192 of a resource.
        let mut large = lossy.to_vec();
        large[26..30].copy_from_slice(&[0xff, 0x3f, 0xff, 0x3f]);
        assert!(matches!(
            refused(&large),
            ImageError::TooLarge {
                width: 16383,
                height: 16383,
                ..
            }
        ));
        // The same frame in an image that says it is 37 x 23: at the frame's
        // size the decoder would ask for 400 MB first.
        let alpha: &[u8] = include_bytes!("../testdata/lossy-alpha.webp");
        let at = alpha.windows(4).position(|w| w == b"VP8 ").unwrap();
        let mut two = alpha.to_vec();
        two[at + 14..at + 18].copy_from_slice(&[0xff, 0x3f, 0xff, 0x3f]);
        let said = refused(&two).to_string();
        assert!(said.contains("not of the image's size"), "{said}");

        let said = refused(include_bytes!("../testdata/animated.webp")).to_string();
        assert!(said.contains("animated"), "{said}");
        // Cut short in its header it is refused. Further in a lossy one may
        // be drawn as far as it goes; it never panics or changes its size.
        for cut in 0..lossy.len() {
            match RgbaImage::decode_webp(&lossy[..cut]) {
                Ok(img) => assert!(cut > 30 && (img.width, img.height) == (37, 23), "{cut}"),
                Err(e) => assert!(matches!(e, ImageError::Decode(_)), "{cut}: {e}"),
            }
        }
    }

    /// SPEC-9.3.1: a WebP larger than its picture can be is refused before it
    /// is decoded. A lossless one says itself how many tables of codes it
    /// has: a valid file of 1 x 1 pixels and 16 MB made the decoder take a
    /// gigabyte (granskning 0200, fynd 4).
    #[test]
    fn spec_9_3_1_a_webp_is_not_larger_than_its_picture() {
        let with = |more: usize| {
            let mut file = include_bytes!("../testdata/lossless.webp").to_vec();
            file.extend_from_slice(b"JUNK");
            file.extend_from_slice(&(more as u32).to_le_bytes());
            file.resize(file.len() + more, 0);
            let all = file.len() as u32 - 8;
            file[4..8].copy_from_slice(&all.to_le_bytes());
            RgbaImage::decode_webp(&file)
        };
        assert_eq!(with(100 * 1024).unwrap().width, 37, "a camera's notes");
        let said = with(300 * 1024).unwrap_err().to_string();
        assert!(said.contains("larger than its picture can be"), "{said}");
    }

    /// SPEC-5.2.3, SPEC-C.1.1: `fit` 0 covers the rectangle and crops, 1 fits
    /// inside and letterboxes, 2 stretches; the image draws through the clip
    /// stack and scales with the DPI (SPEC-6.3.1); the same bytes give the
    /// same pixels twice (SPEC-2.1.5).
    #[test]
    fn spec_5_2_3_image_fit_modes() {
        let red = [255, 0, 0, 255];
        let blue = [0, 0, 255, 255];
        let white = [255, 255, 255, 255];
        // 2 x 1: red | blue
        let two = png(2, 1, |x, _| if x == 0 { red } else { blue });
        let mut cache = ImageCache::from_bytes(vec![two]);
        cache.decode(1).unwrap();
        let mut t = TextEngine::new();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        // cover into 2x2 at (0,0): scaled 4x2, centred, cropped to columns 1..3 of the image
        dl.image(0.0, 0.0, 2.0, 2.0, 1, Fit::Cover).unwrap();
        // contain into 2x2 at (4,0): scaled 2x1, centred vertically
        dl.image(4.0, 0.0, 2.0, 2.0, 1, Fit::Contain).unwrap();
        // stretch into 4x2 at (8,0)
        dl.image(8.0, 0.0, 4.0, 2.0, 1, Fit::Stretch).unwrap();
        // clipped: only the left pixel column of a stretch survives
        dl.clip_push(14.0, 0.0, 1.0, 2.0, 0.0).unwrap();
        dl.image(14.0, 0.0, 4.0, 2.0, 1, Fit::Stretch).unwrap();
        dl.clip_pop().unwrap();
        dl.end().unwrap();
        let img = raster::render(dl.bytes(), 20, 2, 1.0, &mut t, &cache)
            .unwrap()
            .image;
        let px = |x, y| img.pixel(x, y).unwrap();
        // cover: both rows filled, left half red, right half blue
        assert_eq!(
            [px(0, 0), px(1, 0), px(0, 1), px(1, 1)],
            [red, blue, red, blue]
        );
        // contain: top row image, bottom row untouched
        assert_eq!(
            [px(4, 0), px(5, 0), px(4, 1), px(5, 1)],
            [red, blue, white, white]
        );
        // stretch: two columns per source pixel
        assert_eq!(
            [px(8, 0), px(9, 0), px(10, 0), px(11, 0), px(11, 1)],
            [red, red, blue, blue, blue]
        );
        assert_eq!(px(12, 0), white, "nothing outside the rectangle");
        assert_eq!([px(14, 0), px(15, 0)], [red, white], "clipped");
        assert_eq!(px(19, 1), white);

        // DPI: the same list at scale 2 covers twice the physical pixels.
        let big = raster::render(dl.bytes(), 40, 4, 2.0, &mut t, &cache)
            .unwrap()
            .image;
        assert_eq!(big.pixel(0, 0).unwrap(), red);
        assert_eq!(big.pixel(3, 3).unwrap(), blue);
        assert_eq!(big.pixel(9, 0).unwrap(), white, "letterbox scales too");
        assert_eq!(big.pixel(9, 1).unwrap(), red);
        assert_eq!(big.pixel(9, 2).unwrap(), red);
        assert_eq!(big.pixel(9, 3).unwrap(), white);
        assert_eq!(
            raster::render(dl.bytes(), 20, 2, 1.0, &mut t, &cache)
                .unwrap()
                .image,
            img
        );

        // An unknown fit value on the wire draws nothing; a resource that was
        // refused draws the placeholder, like one never decoded.
        let mut cache = ImageCache::from_bytes(vec![b"not a png".to_vec()]);
        assert!(cache.decode(1).is_err());
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.image(0.0, 0.0, 2.0, 2.0, 1, Fit::Cover).unwrap();
        dl.end().unwrap();
        let mut bytes = dl.bytes().to_vec();
        let img = raster::render(&bytes, 4, 2, 1.0, &mut t, &cache)
            .unwrap()
            .image;
        assert_eq!(img.pixel(0, 0).unwrap(), [128, 128, 128, 255]);
        let fit_at = bytes.len() - 2;
        assert_eq!(bytes[fit_at], 0);
        bytes[fit_at] = 3;
        let mut good = ImageCache::from_bytes(vec![png(1, 1, |_, _| red)]);
        good.decode(1).unwrap();
        let img = raster::render(&bytes, 4, 2, 1.0, &mut t, &good)
            .unwrap()
            .image;
        assert_eq!(img.pixel(0, 0).unwrap(), white);
    }

    /// SPEC-6.1.1, SPEC-6.4.1: the host rasterizes whatever the module describes;
    /// text containing a bidi paragraph separator next to a right-to-left run
    /// must lay out, not crash the shaper (found by fuzzing in the M1 review).
    #[test]
    fn spec_6_4_1_paragraph_separators_do_not_crash() {
        let mut t = TextEngine::new();
        let s = sans(&mut t, 16.0);
        for sep in ['\u{1C}', '\u{1D}', '\u{1E}', '\u{85}', '\u{2029}'] {
            let txt = format!("a{sep}\u{5D0}\u{639}");
            let m = t.measure(s, 100.0, &txt).unwrap();
            assert_eq!(
                m.h,
                2.0 * 16.0 * text::LINE_HEIGHT_FACTOR,
                "{sep:?} is a line break"
            );
            // The caret after the separator sits at the start of the second line,
            // whatever the separator's UTF-8 length (byte offsets are the module's).
            let ltr = format!("a{sep}b");
            let after = 1 + sep.len_utf8();
            assert_eq!(t.caret(s, &ltr, after).unwrap(), (0.0, 20.0), "{sep:?}");
            assert_eq!(t.caret(s, &ltr, 1).unwrap().1, 0.0, "{sep:?}");
            assert!(t.caret(s, &ltr, after + 1).unwrap().0 > 0.0, "{sep:?}");
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.text(0.0, 0.0, 100.0, s, txt.as_bytes()).unwrap();
            dl.end().unwrap();
            render(dl.bytes(), 100, 50, 1.0, &mut t).unwrap();
        }
    }

    /// SPEC-6.4.1, SPEC-5.2.5: right-to-left text laid out without wrapping
    /// (`max_w <= 0`, and every `text_caret`) stays within its own width
    /// instead of starting at the right edge of an unbounded buffer (found by
    /// fuzzing in the M1 review).
    #[test]
    fn spec_6_4_1_rtl_unwrapped_stays_in_bounds() {
        let mut t = TextEngine::new();
        let s = sans(&mut t, 16.0);
        let rtl = "\u{5E9}\u{5DC}\u{5D5}\u{5DD} \u{639}\u{627}\u{644}\u{645}";
        let m = t.measure(s, 0.0, rtl).unwrap();
        assert!(m.w > 10.0 && m.w < 200.0, "{m:?}");
        // A huge or non-finite wrap width is the same as no wrapping.
        for w in [1e30, f32::INFINITY, f32::NAN, text::MAX_COORD_PX * 2.0] {
            assert_eq!(t.measure(s, w, rtl).unwrap(), m, "max_w {w}");
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.text(2.0, 2.0, w, s, rtl.as_bytes()).unwrap();
            dl.end().unwrap();
            render(dl.bytes(), 200, 30, 1.0, &mut t).unwrap();
        }
        for off in [0, 2, rtl.len()] {
            let (x, y) = t.caret(s, rtl, off).unwrap();
            assert!(x >= 0.0 && x <= m.w + 1.0, "caret x {x} outside 0..{}", m.w);
            assert_eq!(y, 0.0);
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.text(2.0, 2.0, 0.0, s, rtl.as_bytes()).unwrap();
        dl.end().unwrap();
        let img = render(dl.bytes(), 200, 30, 1.0, &mut t).unwrap();
        let dark = img
            .data
            .chunks_exact(4)
            .filter(|p| p[0] < 128 && p[3] == 255)
            .count();
        assert!(
            dark > 50,
            "unwrapped RTL text was drawn on the canvas ({dark})"
        );
    }

    /// SPEC-6.1.1, SPEC-6.3.1: coordinates are logical pixels; a non-finite or
    /// absurdly large value in any op is skipped instead of overflowing the
    /// rasterizer, and a bad clip rectangle clips everything but keeps the
    /// stack balanced (found by fuzzing in the M1 review).
    #[test]
    fn spec_6_3_1_bad_coordinates_are_skipped() {
        use vy_dl::PathCmd;
        let mut t = TextEngine::new();
        let s = sans(&mut t, 16.0);
        for v in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1e30,
            -1e30,
            f32::MAX,
        ] {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(v, 0.0, 10.0, 10.0, 0.0, 0xFF).unwrap();
            dl.rect(0.0, 0.0, 10.0, 10.0, v, 0xFF).unwrap();
            dl.text(v, 0.0, 100.0, s, b"hej").unwrap();
            dl.text(0.0, v, 100.0, s, b"hej").unwrap();
            dl.image(v, v, v, v, 1, vy_dl::Fit::Cover).unwrap();
            dl.path(
                0xFF,
                0.0,
                &[
                    PathCmd::MoveTo(0.0, 0.0),
                    PathCmd::LineTo(v, 10.0),
                    PathCmd::Close,
                ],
            )
            .unwrap();
            dl.path(
                0xFF,
                v,
                &[
                    PathCmd::MoveTo(0.0, 0.0),
                    PathCmd::QuadTo {
                        ctrl: (v, 5.0),
                        to: (10.0, 10.0),
                    },
                ],
            )
            .unwrap();
            dl.clip_push(v, 0.0, 10.0, 10.0, 0.0).unwrap();
            dl.rect(0.0, 0.0, 40.0, 40.0, 0.0, 0xFF00_00FF).unwrap();
            dl.clip_pop().unwrap();
            dl.rect(0.0, 0.0, 10.0, 10.0, 0.0, 0x0000_FFFF).unwrap();
            dl.end().unwrap();
            let img = render(dl.bytes(), 40, 40, 1.0, &mut t).unwrap();
            assert_eq!(img.pixel(5, 5).unwrap(), [0, 0, 255, 255], "{v}");
            assert_eq!(
                img.pixel(30, 30).unwrap(),
                [255, 255, 255, 255],
                "{v}: red rect was clipped away by the bad clip"
            );
        }
        // The largest accepted magnitude, at the largest CLI scale, still renders.
        let m = raster::MAX_MAGNITUDE;
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(-m, -m, 2.0 * m, 2.0 * m, m, 0xFF).unwrap();
        dl.path(0xFF, m, &[PathCmd::MoveTo(-m, m), PathCmd::LineTo(m, -m)])
            .unwrap();
        dl.clip_push(-m, -m, 2.0 * m, 2.0 * m, 0.0).unwrap();
        dl.text(m, -m, m, s, b"hej").unwrap();
        dl.clip_pop().unwrap();
        dl.end().unwrap();
        render(dl.bytes(), 64, 64, 8.0, &mut t).unwrap();
    }

    /// SPEC-11.3.1: PNG round-trips losslessly and encodes identically.
    #[test]
    fn spec_11_3_1_png_roundtrip() {
        let mut img = RgbaImage::new(3, 2);
        img.data[0..4].copy_from_slice(&[1, 2, 3, 4]);
        img.data[20..24].copy_from_slice(&[250, 251, 252, 253]);
        let a = img.encode_png().unwrap();
        let b = img.encode_png().unwrap();
        assert_eq!(a, b);
        assert_eq!(RgbaImage::decode_png(&a).unwrap(), img);
        let mut other = img.clone();
        other.data[0] = 9;
        assert!((diff_ratio(&img, &other) - 1.0 / 6.0).abs() < 1e-9);
        assert_eq!(diff_ratio(&img, &img), 0.0);
    }

    /// SPEC-13.2.1: 2 000 ops rasterize in <= 2 ms on the reference machine,
    /// P95 over 100 runs (SPEC §13): the frame of `bench::frame_2000`, in
    /// the reference pages' proportions, at 1280 × 800 with a warm text
    /// engine, the same bytes `vy-cli bench` times as `raster.ops-2000`,
    /// drawn whole the way the window draws it: [`Renderer::render_full`],
    /// in as many bands as the machine has threads (at most four), without
    /// the damage tracking, which would make a repeated frame free. A
    /// release-mode budget: a debug build only reports.
    #[test]
    #[ignore = "M5: no GPU path fits SPEC-12.3.1 (spec question 66). The window's software path in release, 2 bands on a 2-vCPU Xeon @ 2.1 GHz VM at load 1.6-2.3: P50 10.8-11.5 ms, P95 11.9-16.9 ms (the reference at the same time 19.5 / 21.6-23.9 ms); its 4-band critical path is 68 M of the reference's 230 M instructions, about 4.4 ms on four such cores; docs/notes/m5-gpu.md"]
    fn spec_13_2_1_raster_budget() {
        if cfg!(debug_assertions) {
            eprintln!("SPEC-13.2.1 is a release-mode budget; run with --release");
            return;
        }
        let _serial = serial();
        let mut t = TextEngine::new();
        let frame = crate::bench::frame_2000(&mut t, 1280.0, 800.0);
        let mut r = Renderer::new(RasterPath::Fast);
        let mut samples: Vec<_> = (0..100)
            .map(|_| {
                let start = std::time::Instant::now();
                let report = r.render_full(&frame.list, 1280, 800, 1.0, &mut t, &frame.images);
                let took = start.elapsed();
                assert!(!report.unwrap().truncated);
                took
            })
            .collect();
        samples.sort();
        let p95 = samples[94];
        eprintln!(
            "SPEC-13.2.1: 2 000 ops in {p95:?} (P95, P50 {:?}), {} bands",
            samples[49],
            r.info().bands
        );
        assert!(
            p95 <= std::time::Duration::from_millis(2),
            "P95 {p95:?} over the 2 ms budget"
        );
    }

    /// A list of `clips` nested rounded (or plain, radius 0) full-canvas
    /// clips, `rects` full-canvas rectangles, and the pops.
    fn pathological(clips: u32, rects: u32, radius: f32, w: f32, h: f32) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        for i in 0..clips {
            let inset = i as f32;
            dl.clip_push(inset, inset, w - 2.0 * inset, h - 2.0 * inset, radius)
                .unwrap();
        }
        for i in 0..rects {
            dl.rect(0.0, 0.0, w, h, 0.0, 0x1000_00FF + (i % 7) * 0x0010_0000)
                .unwrap();
        }
        for _ in 0..clips {
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// SPEC-5.3.3, SPEC-9.3.1: the rasterizer's work is bounded by the
    /// frame budget. Ops are charged by the pixels they touch; when the
    /// budget runs out the remaining ops are not drawn and the report says
    /// where it stopped. Here: 63 full-canvas translucent fills fit, the
    /// 64th does not, and a rectangle after them never reaches the canvas.
    #[test]
    fn spec_5_3_3_raster_budget_truncates_the_list() {
        let mut t = TextEngine::new();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 128.0, 256.0, 0.0, 0xFF00_00FF).unwrap();
        for _ in 0..70 {
            dl.rect(0.0, 0.0, 256.0, 256.0, 0.0, 0x0000_FF80).unwrap();
        }
        dl.rect(200.0, 200.0, 56.0, 56.0, 0.0, 0x00FF_00FF).unwrap();
        dl.end().unwrap();
        let r = render_full(dl.bytes(), 256, 256, 1.0, &mut t).unwrap();
        let img = r.image;
        let report = r.report;
        assert!(report.truncated, "{report:?}");
        assert_eq!(report.budget, raster_budget_units(256, 256));
        assert_eq!(
            report.budget, RASTER_BUDGET_UNITS,
            "a small canvas has the floor"
        );
        // One opaque half-canvas fill at weight 1, then translucent
        // full-canvas fills at the pipeline weight, each with the per-op cost.
        let blue = 64 + 256 * 256 * raster::PIPELINE_WEIGHT;
        let fitted = (report.budget - (64 + 128 * 256)) / blue;
        assert_eq!(fitted, 63);
        assert_eq!(report.ops_done, 1 + fitted as usize);
        assert!(report.units <= report.budget);
        assert!(report.units > report.budget - blue, "{report:?}");
        let corner = img.pixel(230, 230).unwrap();
        assert!(
            corner[1] < 20 && corner[2] > 200,
            "the green rectangle was never drawn: {corner:?}"
        );
        assert!(img.pixel(10, 10).unwrap()[2] > 200, "the blue layers were");
        assert!(img.pixel(10, 10).unwrap()[0] < 10, "and over the red");

        // A list that fits is reported whole.
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 256.0, 256.0, 0.0, 0x00FF_00FF).unwrap();
        dl.end().unwrap();
        let r = render_full(dl.bytes(), 256, 256, 1.0, &mut t).unwrap();
        assert!(!r.report.truncated);
        assert_eq!(r.report.ops_done, 1);
        assert_eq!(r.report.units, 64 + 256 * 256);
        assert_eq!(r.image.pixel(230, 230).unwrap(), [0, 255, 0, 255]);
    }

    /// SPEC-5.3.3, SPEC-6.1.4: a clip level keeps its own mask and the
    /// parent's comes back on pop; a plain clip inside a rounded one, and a
    /// rounded one inside a plain one, both cut to the intersection; the
    /// pixels match a list that pushes the same shapes afresh.
    #[test]
    fn spec_6_1_4_clip_levels_restore_on_pop() {
        let mut t = TextEngine::new();
        let white = [255, 255, 255, 255];
        let red = [255, 0, 0, 255];
        let blue = [0, 0, 255, 255];
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.clip_push(0.0, 0.0, 50.0, 100.0, 0.0).unwrap(); // left half
        dl.clip_push(20.0, 20.0, 60.0, 60.0, 15.0).unwrap(); // rounded, overlapping the edge
        dl.rect(0.0, 0.0, 100.0, 100.0, 0.0, 0xFF00_00FF).unwrap();
        dl.clip_pop().unwrap();
        dl.rect(0.0, 90.0, 100.0, 10.0, 0.0, 0x0000_FFFF).unwrap(); // only the plain clip now
        dl.clip_push(40.0, 0.0, 60.0, 20.0, 3.0).unwrap(); // rounded again, another shape
        dl.rect(0.0, 0.0, 100.0, 100.0, 0.0, 0x0000_FFFF).unwrap();
        dl.clip_pop().unwrap();
        dl.clip_pop().unwrap();
        dl.rect(90.0, 0.0, 10.0, 10.0, 0.0, 0xFF00_00FF).unwrap(); // unclipped
        dl.end().unwrap();
        let img = render(dl.bytes(), 100, 100, 1.0, &mut t).unwrap();
        let px = |x, y| img.pixel(x, y).unwrap();
        assert_eq!(px(30, 50), red, "inside both clips");
        assert_eq!(px(60, 50), white, "cut by the plain parent");
        assert_eq!(px(21, 21), white, "cut by the rounded corner");
        assert_eq!(px(10, 50), white, "outside the rounded shape");
        assert_eq!(px(10, 95), blue, "the parent alone after the pop");
        assert_eq!(px(60, 95), white, "and still cuts at 50");
        assert_eq!(
            px(45, 10),
            blue,
            "the second rounded clip, inside the parent"
        );
        assert_eq!(px(55, 10), white, "cut by the parent at 50");
        assert_eq!(px(95, 5), red, "nothing clips after the last pop");
        assert_eq!(px(45, 85), white, "between the clips nothing drew");
        assert_eq!(
            px(10, 10),
            white,
            "inside the parent, outside both rounded clips"
        );

        // The same picture when each clip is its own push from the root.
        let mut again = DisplayList::new();
        again.begin().unwrap();
        again.clip_push(0.0, 0.0, 50.0, 100.0, 0.0).unwrap();
        again.clip_push(20.0, 20.0, 60.0, 60.0, 15.0).unwrap();
        again
            .rect(0.0, 0.0, 100.0, 100.0, 0.0, 0xFF00_00FF)
            .unwrap();
        again.clip_pop().unwrap();
        again.clip_pop().unwrap();
        again.clip_push(0.0, 0.0, 50.0, 100.0, 0.0).unwrap();
        again
            .rect(0.0, 90.0, 100.0, 10.0, 0.0, 0x0000_FFFF)
            .unwrap();
        again.clip_pop().unwrap();
        again.clip_push(0.0, 0.0, 50.0, 100.0, 0.0).unwrap();
        again.clip_push(40.0, 0.0, 60.0, 20.0, 3.0).unwrap();
        again
            .rect(0.0, 0.0, 100.0, 100.0, 0.0, 0x0000_FFFF)
            .unwrap();
        again.clip_pop().unwrap();
        again.clip_pop().unwrap();
        again.rect(90.0, 0.0, 10.0, 10.0, 0.0, 0xFF00_00FF).unwrap();
        again.end().unwrap();
        assert_eq!(render(again.bytes(), 100, 100, 1.0, &mut t).unwrap(), img);
    }

    /// A wall-clock bound on work the budget already bounds: asserted in a
    /// release build (the CI bench job, as SPEC §13 measures), reported in a
    /// debug build, where the time on a shared two-CPU machine says more
    /// about its load than about the rasterizer.
    fn time_bound(took: std::time::Duration, bound: std::time::Duration, what: &str) {
        if cfg!(debug_assertions) {
            eprintln!("{what} took {took:?} (debug build; {bound:?} is asserted in release)");
        } else {
            assert!(took < bound, "{what} took {took:?} (SPEC-5.3.3)");
        }
    }

    /// SPEC-5.3.3, SPEC-9.3.1: the pathological frame of review 0003 — 65 000
    /// full-screen rectangles at 1280 × 800, 16 s of rasterization — is cut
    /// off by the budget after 65 of them, and in a release build finishes
    /// in well under two seconds. The bound is loose on purpose.
    #[test]
    fn spec_5_3_3_bench_65000_fullscreen_rects() {
        let _serial = serial();
        let mut t = TextEngine::new();
        let bytes = pathological(0, 65_000, 0.0, 1280.0, 800.0);
        let start = std::time::Instant::now();
        let r = render_full(&bytes, 1280, 800, 1.0, &mut t).unwrap();
        let took = start.elapsed();
        assert!(r.report.truncated);
        let fits = r.report.budget / (raster::OP_UNITS + 1280 * 800);
        assert_eq!(fits, 65);
        assert_eq!(r.report.ops_done, fits as usize, "{:?}", r.report);
        time_bound(
            took,
            std::time::Duration::from_secs(2),
            "65 000 full-screen rects",
        );
    }

    /// SPEC-5.3.3, SPEC-6.1.4: 32 nested rounded full-screen clips (the
    /// deepest stack 1.0 allows) with 2 000 full-screen rectangles under
    /// them — 312 s in review 0003 with 65 000 rectangles, when every push
    /// rebuilt the whole mask — is stopped by the budget once the masks
    /// alone have used it up (each level's mask is built once over its own
    /// bounds), and in a release build stays under a second.
    #[test]
    fn spec_5_3_3_bench_32_rounded_clips_2000_rects() {
        let _serial = serial();
        let mut t = TextEngine::new();
        let bytes = pathological(32, 2_000, 8.0, 1280.0, 800.0);
        let start = std::time::Instant::now();
        let r = render_full(&bytes, 1280, 800, 1.0, &mut t).unwrap();
        let took = start.elapsed();
        assert!(r.report.truncated, "{:?}", r.report);
        assert!(
            r.report.ops_done >= 32,
            "the pushes themselves cost nothing"
        );
        time_bound(
            took,
            std::time::Duration::from_secs(1),
            "32 rounded clips + 2 000 rects",
        );
        // Two thousand small rounded cards, each pushed, drawn and popped,
        // are an ordinary page and fit the budget with room to spare.
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        for i in 0..2_000 {
            let (x, y) = ((i % 40) as f32 * 32.0, (i / 40) as f32 * 16.0);
            dl.clip_push(x, y, 30.0, 14.0, 4.0).unwrap();
            dl.rect(x - 5.0, y - 5.0, 40.0, 24.0, 0.0, 0x3366_99FF)
                .unwrap();
            dl.clip_pop().unwrap();
        }
        dl.end().unwrap();
        let start = std::time::Instant::now();
        let r = render_full(dl.bytes(), 1280, 800, 1.0, &mut t).unwrap();
        let took = start.elapsed();
        assert!(!r.report.truncated, "{:?}", r.report);
        assert!(r.report.units < r.report.budget / 2, "{:?}", r.report);
        time_bound(
            took,
            std::time::Duration::from_secs(2),
            "2 000 rounded cards",
        );
    }

    /// A picture where no pixel is like its neighbours and every kind of
    /// alpha occurs, so that a sprite reading one texel off shows.
    fn sheet(w: u32, h: u32) -> RgbaImage {
        let mut img = RgbaImage::new(w, h);
        for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            let a = [255u8, 255, 0, 128, 1, 254, 77][i % 7];
            p.copy_from_slice(&[(x * 17 + 3) as u8, (y * 23 + 5) as u8, (i * 91) as u8, a]);
        }
        img
    }

    /// The source rectangle `src` of `img` as an image of its own, mirrored
    /// as `flags` say: what SPEC-D.3.2 and SPEC-D.3.3 define a sprite by.
    fn source_alone(img: &RgbaImage, src: [u16; 4], flags: u8) -> RgbaImage {
        let [sx, sy, sw, sh] = src.map(u32::from);
        let mut out = RgbaImage::new(sw, sh);
        for y in 0..sh {
            for x in 0..sw {
                let from_x = sx + if flags & 1 != 0 { sw - 1 - x } else { x };
                let from_y = sy + if flags & 2 != 0 { sh - 1 - y } else { y };
                let i = ((from_y * img.width + from_x) * 4) as usize;
                let o = ((y * sw + x) * 4) as usize;
                out.data[o..o + 4].copy_from_slice(&img.data[i..i + 4]);
            }
        }
        out
    }

    /// A cache whose resource 1 is `img`, decoded.
    fn cache_of(img: RgbaImage) -> ImageCache {
        let mut cache = ImageCache::empty(1);
        assert!(cache.set_decoded(1, img));
        cache
    }

    /// One drawing in a random setting: a destination that may be at any
    /// fraction, tiny, larger than the canvas or partly off it, over a
    /// backdrop, sometimes under a plain or a rounded clip.
    struct Setting {
        size: (u32, u32),
        scale: f32,
        dest: [f32; 4],
        clip: Option<[f32; 5]>,
        back: u32,
    }

    impl Setting {
        fn random(g: &mut crate::raster::tests::Gen) -> Self {
            let scale = [1.0, 1.5, 2.0, 0.75][g.below(4) as usize];
            let size = (40 + g.below(40) as u32, 30 + g.below(30) as u32);
            let (lw, lh) = (size.0 as f32 / scale, size.1 as f32 / scale);
            let dest = [
                g.coord(lw),
                g.coord(lh),
                g.length(lw * 1.5),
                g.length(lh * 1.5),
            ];
            let clip = match g.below(4) {
                0 => Some([g.coord(lw), g.coord(lh), g.length(lw), g.length(lh), 0.0]),
                1 => Some([
                    g.coord(lw),
                    g.coord(lh),
                    g.length(lw),
                    g.length(lh),
                    g.length(9.0),
                ]),
                _ => None,
            };
            Setting {
                size,
                scale,
                dest,
                clip,
                back: g.color(),
            }
        }

        /// The list: backdrop, clip, whatever `draw` adds at the
        /// destination, pop.
        fn list(&self, draw: impl Fn(&mut DisplayList, [f32; 4])) -> Vec<u8> {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            let (lw, lh) = (
                self.size.0 as f32 / self.scale,
                self.size.1 as f32 / self.scale,
            );
            dl.rect(0.0, 0.0, lw, lh / 2.0, 0.0, self.back).unwrap();
            if let Some([x, y, w, h, r]) = self.clip {
                dl.clip_push(x, y, w, h, r).unwrap();
            }
            draw(&mut dl, self.dest);
            if self.clip.is_some() {
                dl.clip_pop().unwrap();
            }
            dl.end().unwrap();
            dl.bytes().to_vec()
        }

        fn render(&self, list: &[u8], t: &mut TextEngine, images: &ImageCache) -> Rendered {
            raster::render(list, self.size.0, self.size.1, self.scale, t, images).unwrap()
        }
    }

    /// A random source rectangle of a `w` x `h` image.
    fn random_source(g: &mut crate::raster::tests::Gen, w: u16, h: u16) -> [u16; 4] {
        let (sx, sy) = (g.below(u64::from(w)) as u16, g.below(u64::from(h)) as u16);
        let sw = 1 + g.below(u64::from(w - sx)) as u16;
        let sh = 1 + g.below(u64::from(h - sy)) as u16;
        [sx, sy, sw, sh]
    }

    /// A sheet whose every pixel is opaque and says where it is: column in
    /// red and the low bits of blue, row in green and the high bits.
    fn addressed(w: u32, h: u32) -> RgbaImage {
        assert!(w <= 4096 * 2 && h <= 4096);
        let mut img = RgbaImage::new(w, h);
        for (i, p) in img.data.chunks_exact_mut(4).enumerate() {
            let (x, y) = (i as u32 % w, i as u32 / w);
            p.copy_from_slice(&[x as u8, y as u8, ((x >> 8) | (y >> 8) << 5) as u8, 255]);
        }
        img
    }

    /// SPEC-D.3.2 computed as it is written, in 128 bits and with the
    /// rounding spelled another way than the renderer spells it: the
    /// edges of `dest` at scale `s` in sixteenths, and for a pixel the
    /// index (column or row) of the source rectangle it takes, `None`
    /// when its centre is not within the edges.
    fn rule_edges(from: f32, len: f32, s: f32) -> (i128, i128) {
        // floor(16 v + 1/2) = floor((floor(32 v) + 1) / 2).
        let sixteenths = |v: f32| ((f64::from(v) * 32.0).floor() as i128 + 1).div_euclid(2);
        (sixteenths(from * s), sixteenths((from + len) * s))
    }

    fn rule_index(p: u32, (near, far): (i128, i128), n: u16) -> Option<u16> {
        let centre = 16 * i128::from(p) + 8;
        (near <= centre && centre < far)
            .then(|| ((centre - near) * i128::from(n)).div_euclid(far - near) as u16)
    }

    /// SPEC-D.3.2: a SPRITE draws the pixels the rule gives and takes each
    /// from the source pixel the rule gives, in integers: edges rounded to
    /// sixteenths of a physical pixel, a pixel drawn when its centre lies
    /// within them, column `sx + floor((16 px + 8 - L) sw / (R - L))` and
    /// the row likewise. Every pixel of the canvas against a model that
    /// computes the rule as written, for random sources (far into a large
    /// sheet too), destinations and scales; the raster budget is charged
    /// for the pixels the rule gives; no pixel outside the source
    /// rectangle changes the result. This is the reference
    /// (`raster::render`); the window's path and the M3 rasterizer, which
    /// computes the rule on its own, are held to it byte for byte by the
    /// random lists of `renderer.rs` and `raster.rs`, under clips and
    /// with translucent sources.
    #[test]
    fn spec_d_3_2_a_sprite_takes_the_pixels_the_rule_says() {
        let _serial = serial();
        let mut t = TextEngine::new();
        let mut g = crate::raster::tests::Gen(0x5EED_0D32);
        let sheets = [addressed(13, 11), addressed(5003, 7), addressed(3, 2500)];
        let caches = sheets.clone().map(cache_of);
        let mut drawn = 0;
        for case in 0..900 {
            let which = case % 3;
            let (sheet, cache) = (&sheets[which], &caches[which]);
            let scale = [1.0, 1.25, 1.5, 1.75, 2.0, 0.75, 3.0, 1.1][g.below(8) as usize];
            let (cw, ch) = (40 + g.below(40) as u32, 30 + g.below(30) as u32);
            let (lw, lh) = (cw as f32 / scale, ch as f32 / scale);
            let src = random_source(&mut g, sheet.width as u16, sheet.height as u16);
            // Whole pixels, halves, quarters and anything, now and then
            // far larger than the canvas.
            let stretch = if g.below(6) == 0 { 40.0 } else { 1.5 };
            let (x, y) = (g.coord(lw), g.coord(lh));
            let (w, h) = (g.length(lw * stretch), g.length(lh * stretch));
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.sprite(x, y, w, h, 1, src, 0).unwrap();
            dl.end().unwrap();
            let got = raster::render(dl.bytes(), cw, ch, scale, &mut t, cache).unwrap();

            let (across, down) = (rule_edges(x, w, scale), rule_edges(y, h, scale));
            let mut covered = 0u64;
            for py in 0..ch {
                for px in 0..cw {
                    let want = match (rule_index(px, across, src[2]), rule_index(py, down, src[3]))
                    {
                        (Some(i), Some(j)) => {
                            covered += 1;
                            assert!(i < src[2] && j < src[3]);
                            sheet
                                .pixel(u32::from(src[0] + i), u32::from(src[1] + j))
                                .unwrap()
                        }
                        _ => [255; 4],
                    };
                    assert_eq!(
                        got.image.pixel(px, py).unwrap(),
                        want,
                        "case {case}: pixel ({px}, {py}) of {src:?} over ({x}, {y}, {w}, {h}) x{scale}"
                    );
                }
            }
            assert_eq!(
                got.report.units,
                OP_UNITS + covered * PIPELINE_WEIGHT,
                "case {case}: {covered} pixels"
            );
            drawn += u32::from(covered > 0);

            // Every pixel outside the source rectangle turned inside out.
            if which == 0 {
                let mut other = sheet.clone();
                for (i, px) in other.data.chunks_exact_mut(4).enumerate() {
                    let (x, y) = ((i % 13) as u16, (i / 13) as u16);
                    let inside =
                        x >= src[0] && x < src[0] + src[2] && y >= src[1] && y < src[1] + src[3];
                    if !inside {
                        px.iter_mut().for_each(|b| *b = !*b);
                    }
                }
                let again = raster::render(dl.bytes(), cw, ch, scale, &mut t, &cache_of(other));
                assert!(
                    again.unwrap().image == got.image,
                    "case {case}: {src:?} read a pixel outside its source"
                );
            }
        }
        assert!(drawn > 450, "only {drawn} of 900 sprites showed");
    }

    /// SPEC-D.3.2: the edge between two tiles is one number. Tiles laid
    /// side by side, each at the `x + w` of the one before, cover every
    /// pixel from the first tile's left edge to the last one's right edge
    /// exactly once, at any position, width and scale: no seam where the
    /// page shows through and no pixel drawn twice. Down a column too.
    #[test]
    fn spec_d_3_2_tiles_meet_without_seam_or_overlap() {
        let _serial = serial();
        let mut t = TextEngine::new();
        // One translucent pixel: twice over white is darker than once.
        let mut one = RgbaImage::new(1, 1);
        one.data.copy_from_slice(&[0, 0, 0, 128]);
        let cache = cache_of(one);
        let mut g = crate::raster::tests::Gen(0x5EED_711E);
        let mut seams_possible = 0;
        for case in 0..400 {
            let scale = [1.0, 1.25, 1.5, 1.75, 2.0, 1.1, 2.2, 0.9][g.below(8) as usize];
            let tile = [16.0, 8.0, 12.3, 7.77, 3.1, 20.5, 1.0, 0.7][g.below(8) as usize];
            let start = g.coord(20.0) + [0.0, 0.5, 0.3, 0.123][g.below(4) as usize];
            let (cw, ch) = (220u32, 6u32);
            let down = case % 2 == 1;
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            let mut at = start;
            let mut edges = Vec::new();
            for _ in 0..24 {
                edges.push(rule_edges(at, tile, scale));
                if down {
                    dl.sprite(0.0, at, 6.0, tile, 1, [0, 0, 1, 1], 0).unwrap();
                } else {
                    dl.sprite(at, 0.0, tile, 6.0, 1, [0, 0, 1, 1], 0).unwrap();
                }
                at += tile;
            }
            dl.end().unwrap();
            let (w, h) = if down { (ch, cw) } else { (cw, ch) };
            let img = raster::render(dl.bytes(), w, h, scale, &mut t, &cache)
                .unwrap()
                .image;
            // The rule says the same of the edges: each tile ends where
            // the next begins.
            for pair in edges.windows(2) {
                assert_eq!(
                    pair[0].1, pair[1].0,
                    "case {case}: {tile} at {start} x{scale}"
                );
            }
            let (first, last) = (edges[0].0, edges[23].1);
            let once = [127, 127, 127, 255];
            for p in 0..cw {
                let centre = 16 * i128::from(p) + 8;
                let want = if first <= centre && centre < last {
                    once
                } else {
                    [255; 4]
                };
                let got = if down {
                    img.pixel(2, p).unwrap()
                } else {
                    img.pixel(p, 2).unwrap()
                };
                assert_eq!(
                    got, want,
                    "case {case}: pixel {p} of tiles {tile} wide from {start} x{scale}"
                );
            }
            // A scale and a width that put edges at fractions of a pixel:
            // where a seam would be if the edges were two numbers.
            seams_possible += u32::from(edges.iter().any(|e| e.0.rem_euclid(16) != 0));
        }
        assert!(seams_possible > 200, "{seams_possible}");
    }

    /// SPEC-D.3.3: a mirrored SPRITE takes the source rectangle's columns
    /// (bit 0) or rows (bit 1) in reverse order and draws the same pixels
    /// of the destination: byte for byte what an unmirrored one draws of
    /// a picture that is the source rectangle turned, for the three
    /// mirrorings, under clips and with a translucent source; a
    /// destination with `w <= 0` or `h <= 0` draws nothing in any of them,
    /// so the flags are the only way to mirror.
    #[test]
    fn spec_d_3_3_a_mirrored_sprite_reads_its_source_backwards() {
        let _serial = serial();
        let mut t = TextEngine::new();
        // By hand first: red | blue over green | grey, two pixels each way.
        let (red, blue) = ([255, 0, 0, 255], [0, 0, 255, 255]);
        let (green, grey) = ([0, 255, 0, 255], [9, 9, 9, 255]);
        let mut four = RgbaImage::new(2, 2);
        for (p, c) in four.data.chunks_exact_mut(4).zip([red, blue, green, grey]) {
            p.copy_from_slice(&c);
        }
        let four = cache_of(four);
        for (flags, want) in [
            (0u8, [red, blue, green, grey]),
            (1, [blue, red, grey, green]),
            (2, [green, grey, red, blue]),
            (3, [grey, green, blue, red]),
        ] {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.sprite(0.0, 0.0, 4.0, 4.0, 1, [0, 0, 2, 2], flags)
                .unwrap();
            dl.end().unwrap();
            let img = raster::render(dl.bytes(), 4, 4, 1.0, &mut t, &four)
                .unwrap()
                .image;
            let px = |x, y| img.pixel(x, y).unwrap();
            assert_eq!(
                [px(0, 0), px(3, 0), px(0, 3), px(3, 3)],
                want,
                "flags {flags}"
            );
            assert_eq!(
                [px(1, 1), px(2, 1), px(1, 2), px(2, 2)],
                want,
                "flags {flags}"
            );
        }

        let picture = sheet(13, 11);
        let whole = cache_of(picture.clone());
        let none = ImageCache::empty(1);
        let mut g = crate::raster::tests::Gen(0x5EED_0D33);
        let mut differs = 0;
        for case in 0..450 {
            let at = Setting::random(&mut g);
            let src = random_source(&mut g, 13, 11);
            let flags = 1 + (case % 3) as u8;
            let mirrored =
                at.list(|dl, [x, y, w, h]| dl.sprite(x, y, w, h, 1, src, flags).unwrap());
            let plain = at.list(|dl, [x, y, w, h]| {
                dl.sprite(x, y, w, h, 1, [0, 0, src[2], src[3]], 0).unwrap();
            });
            let unmirrored = at.list(|dl, [x, y, w, h]| dl.sprite(x, y, w, h, 1, src, 0).unwrap());
            let turned = cache_of(source_alone(&picture, src, flags));
            let a = at.render(&mirrored, &mut t, &whole);
            let b = at.render(&plain, &mut t, &turned);
            assert_eq!(a.report, b.report, "case {case}");
            assert!(
                a.image == b.image,
                "case {case}: {src:?} flags {flags} at {:?} x{}",
                at.dest,
                at.scale
            );
            // The same pixels of the destination, whatever is in them: the
            // cost is that of the unmirrored one.
            let c = at.render(&unmirrored, &mut t, &whole);
            assert_eq!(a.report, c.report, "case {case}");
            differs += u32::from(a.image != c.image);

            // No width or no height, whatever the flags: nothing.
            let (w, h) = [
                (0.0, 5.0),
                (-7.5, 5.0),
                (5.0, 0.0),
                (5.0, -3.0),
                (-2.0, -2.0),
            ][case % 5];
            let empty = at.list(|dl, [x, y, _, _]| {
                dl.sprite(x, y, w, h, 1, src, (case % 4) as u8).unwrap();
            });
            let shown = at.render(&empty, &mut t, &whole);
            let blank = at.render(&empty, &mut t, &none);
            assert!(
                shown.image == blank.image && shown.report == blank.report,
                "case {case}: a {w} x {h} sprite drew something"
            );
        }
        assert!(differs > 100, "mirroring changed {differs} of 450 pictures");
    }

    /// SPEC-D.3.4: a SPRITE in a list that did not come through
    /// `dl_sprite` changes no pixel, costs no more than its place in the
    /// list, and does not bring the renderer down: a source rectangle that
    /// is empty or reaches outside the image by one pixel or by all a
    /// `u16` holds, every unknown flag bit, an id with no image, id 0, and
    /// an image that is not decoded or failed to decode. (That it reads no
    /// pixel is what the bounds checks of a debug build would say if it
    /// did; the drawn result cannot show it.)
    #[test]
    fn spec_d_3_4_a_sprite_the_list_lies_about_draws_nothing() {
        let _serial = serial();
        let mut t = TextEngine::new();
        let picture = sheet(13, 11);
        let whole = cache_of(picture.clone());
        let mut lies: Vec<(u16, [u16; 4], u8)> = vec![
            (1, [0, 0, 14, 11], 0),
            (1, [0, 0, 13, 12], 0),
            (1, [1, 0, 13, 11], 0),
            (1, [0, 1, 13, 11], 0),
            (1, [13, 0, 1, 1], 0),
            (1, [0, 11, 1, 1], 0),
            (1, [0, 0, 0, 11], 0),
            (1, [0, 0, 13, 0], 0),
            (1, [0, 0, 0, 0], 3),
            (1, [u16::MAX, 0, 1, 1], 0),
            (1, [0, u16::MAX, 1, 1], 0),
            (1, [1, 1, u16::MAX, 1], 1),
            (1, [1, 1, 1, u16::MAX], 2),
            (1, [u16::MAX; 4], 0xFF),
            (0, [0, 0, 13, 11], 0),
            (2, [0, 0, 13, 11], 0),
            (u16::MAX, [0, 0, 1, 1], 0),
        ];
        for bit in 2..8 {
            lies.push((1, [0, 0, 13, 11], 1 << bit));
            lies.push((1, [2, 3, 4, 5], (1 << bit) | 3));
        }
        let list = |sprites: &[(u16, [u16; 4], u8)]| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 30.0, 40.0, 0.0, 0x2244_66C0).unwrap();
            dl.clip_push(4.0, 4.0, 50.0, 30.0, 6.0).unwrap();
            for (k, &(id, src, flags)) in sprites.iter().enumerate() {
                dl.sprite(k as f32 * 1.5, 3.25, 40.0, 30.0, id, src, flags)
                    .unwrap();
            }
            dl.clip_pop().unwrap();
            dl.rect(40.0, 20.0, 20.0, 20.0, 0.0, 0xAA00_00FF).unwrap();
            dl.end().unwrap();
            dl.bytes().to_vec()
        };
        for scale in [1.0, 1.5] {
            let (w, h) = ((60.0 * scale) as u32, (40.0 * scale) as u32);
            let without = raster::render(&list(&[]), w, h, scale, &mut t, &whole).unwrap();
            let with = raster::render(&list(&lies), w, h, scale, &mut t, &whole).unwrap();
            assert!(with.image == without.image, "a lie was drawn at x{scale}");
            assert!(!with.report.truncated);
            assert_eq!(with.report.ops_done, without.report.ops_done + lies.len());
            assert_eq!(
                with.report.units,
                without.report.units + lies.len() as u64 * OP_UNITS,
                "a sprite that draws nothing costs its place in the list and no pixels"
            );
            // One at a time too, so that no lie hides behind another.
            for lie in &lies {
                let one = raster::render(&list(&[*lie]), w, h, scale, &mut t, &whole).unwrap();
                assert!(one.image == without.image, "{lie:?} at x{scale}");
            }
            // The same honest sprite does draw, so the comparison means something.
            let honest =
                raster::render(&list(&[(1, [2, 3, 4, 5], 3)]), w, h, scale, &mut t, &whole);
            assert!(honest.unwrap().image != without.image);
        }

        // An image that is in the package but not decoded, one that failed
        // to decode, and no image at all behind the id: nothing either, and
        // no placeholder as IMAGE has.
        let honest = list(&[(1, [0, 0, 13, 11], 0), (1, [2, 3, 4, 5], 1)]);
        let without = raster::render(&list(&[]), 60, 40, 1.0, &mut t, &whole).unwrap();
        let undecoded = ImageCache::from_bytes(vec![picture.encode_png().unwrap()]);
        let mut failed = ImageCache::from_bytes(vec![b"not a png".to_vec()]);
        assert!(failed.decode(1).is_err());
        for (what, cache) in [
            ("undecoded", &undecoded),
            ("failed", &failed),
            ("empty", &ImageCache::empty(1)),
            ("no resources", &ImageCache::from_bytes(Vec::new())),
        ] {
            let got = raster::render(&honest, 60, 40, 1.0, &mut t, cache).unwrap();
            assert!(got.image == without.image, "{what}");
            assert_eq!(
                got.report.units,
                without.report.units + 2 * OP_UNITS,
                "{what}"
            );
        }
    }

    /// SPEC-5.3.3: a SPRITE is charged to the raster budget for the part
    /// of its destination that is on the canvas, as an IMAGE is, whatever
    /// the size of its source; drawing stops where the same IMAGEs would
    /// stop it; a destination with a coordinate that is not finite, or
    /// beyond the 2^24 every op is held to, draws nothing, and an enormous
    /// one within that is cut to the canvas before anything is drawn.
    #[test]
    fn sprites_are_charged_for_what_shows() {
        let _serial = serial();
        let mut t = TextEngine::new();
        let small = cache_of(sheet(8, 8));
        let large = cache_of(sheet(1024, 1024));
        let list = |ops: &dyn Fn(&mut DisplayList)| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            ops(&mut dl);
            dl.end().unwrap();
            dl.bytes().to_vec()
        };
        let render = |bytes: &[u8], t: &mut TextEngine, images: &ImageCache| {
            raster::render(bytes, 256, 256, 1.0, t, images).unwrap()
        };

        // One sprite: its place in the list and 16 units a pixel on the
        // canvas, whether the source is 8 x 8 or 1024 x 1024, a corner of
        // it or all of it.
        let pixel = PIPELINE_WEIGHT;
        for (x, y, w, h, on_canvas) in [
            (0.0, 0.0, 256.0, 256.0, 256 * 256),
            (10.0, 20.0, 30.0, 40.0, 30 * 40),
            (-100.0, -50.0, 200.0, 100.0, 100 * 50),
            (200.0, 200.0, 500.0, 500.0, 56 * 56),
            (-1000.0, -1000.0, 5000.0, 5000.0, 256 * 256),
            (0.0, 0.0, 1.0e7, 1.0e7, 256 * 256),
            (-1.0e7, -1.0e7, 1.6e7, 1.6e7, 256 * 256),
            (300.0, 10.0, 20.0, 20.0, 0),
            (10.0, -40.0, 20.0, 20.0, 0),
        ] {
            let mut units = Vec::new();
            for (cache, src) in [
                (&small, [0, 0, 8, 8]),
                (&small, [3, 3, 1, 1]),
                (&large, [0, 0, 1024, 1024]),
                (&large, [1000, 1000, 24, 24]),
            ] {
                let bytes = list(&|dl| dl.sprite(x, y, w, h, 1, src, 1).unwrap());
                let r = render(&bytes, &mut t, cache).report;
                assert!(!r.truncated);
                units.push(r.units);
            }
            assert_eq!(
                units,
                [OP_UNITS + on_canvas * pixel; 4],
                "{w} x {h} at ({x}, {y})"
            );
        }

        // A clip does not make a sprite cheaper, as it does not an image:
        // the same units as the IMAGE of the same destination.
        let clipped = |sprite: bool| {
            list(&|dl| {
                dl.clip_push(100.0, 100.0, 10.0, 10.0, 0.0).unwrap();
                if sprite {
                    dl.sprite(0.0, 0.0, 256.0, 256.0, 1, [0, 0, 8, 8], 0)
                        .unwrap();
                } else {
                    dl.image(0.0, 0.0, 256.0, 256.0, 1, Fit::Stretch).unwrap();
                }
                dl.clip_pop().unwrap();
            })
        };
        assert_eq!(
            render(&clipped(true), &mut t, &small).report,
            render(&clipped(false), &mut t, &small).report
        );

        // Full-canvas sprites until the budget ends: as many as images,
        // and the rectangle after them is never drawn.
        let many = |sprite: bool| {
            list(&|dl| {
                for _ in 0..80 {
                    if sprite {
                        dl.sprite(0.0, 0.0, 256.0, 256.0, 1, [1, 1, 6, 6], 2)
                            .unwrap();
                    } else {
                        dl.image(0.0, 0.0, 256.0, 256.0, 1, Fit::Stretch).unwrap();
                    }
                }
                dl.rect(200.0, 200.0, 56.0, 56.0, 0.0, 0x00FF_00FF).unwrap();
            })
        };
        let sprites = render(&many(true), &mut t, &small);
        let images = render(&many(false), &mut t, &small);
        assert_eq!(sprites.report, images.report);
        assert!(sprites.report.truncated);
        let each = OP_UNITS + 256 * 256 * pixel;
        assert_eq!(sprites.report.budget, RASTER_BUDGET_UNITS);
        assert_eq!(sprites.report.ops_done as u64, RASTER_BUDGET_UNITS / each);
        assert_eq!(sprites.report.ops_done, 63);
        assert_ne!(sprites.image.pixel(230, 230).unwrap(), [0, 255, 0, 255]);

        // Not a rectangle at all: skipped like any op with such
        // coordinates, at the cost of its place in the list.
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 3.0e38, 1.0e9] {
            for k in 0..4 {
                let mut d = [10.0, 10.0, 50.0, 50.0];
                d[k] = bad;
                let bytes = list(&|dl| {
                    dl.sprite(d[0], d[1], d[2], d[3], 1, [0, 0, 8, 8], 0)
                        .unwrap();
                });
                let r = render(&bytes, &mut t, &small);
                assert_eq!(r.report.units, OP_UNITS, "{d:?}");
                assert!(r.image.data.iter().all(|&b| b == 255), "{d:?}");
            }
        }
    }
}
