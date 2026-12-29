//! The 2D part of a list over nothing ([`crate::render_over`]): what whoever
//! draws the 3D layer some other way lays over it. Over white it is the
//! picture the reference draws, it holds nothing of the 3D layer, and it is
//! see-through where the list draws nothing.

use vy_dl::{DisplayList, PathCmd};

use crate::stage::{facing, mesh, models, stage};
use crate::{layer_charge, render, render_over, ImageCache, TextEngine};

const W: u32 = 96;
const H: u32 = 64;

/// Fills, a path, a clip and text, solid and see-through, over each other.
fn flat(dl: &mut DisplayList) {
    dl.rect(4.0, 4.0, 40.0, 24.0, 6.0, 0xC040_20FF).unwrap();
    dl.rect(20.5, 12.25, 50.0, 30.0, 0.0, 0x2080_F080).unwrap();
    dl.clip_push(10.0, 10.0, 60.0, 40.0, 8.0).unwrap();
    let triangle = [
        PathCmd::MoveTo(12.0, 50.0),
        PathCmd::LineTo(60.0, 44.0),
        PathCmd::LineTo(30.0, 11.0),
        PathCmd::Close,
    ];
    dl.path(0x10C0_4060, 0.0, &triangle).unwrap();
    dl.clip_pop().unwrap();
    dl.text(8.0, 30.0, 80.0, 0, "Vy över".as_bytes()).unwrap();
}

#[test]
fn over_white_it_is_the_picture_the_reference_draws() {
    let mut dl = DisplayList::default();
    dl.begin().unwrap();
    flat(&mut dl);
    dl.end().unwrap();
    let images = ImageCache::empty(0);
    for scale in [1.0, 1.5] {
        let (w, h) = ((W as f32 * scale) as u32, (H as f32 * scale) as u32);
        let mut text = TextEngine::new();
        let whole = render(dl.bytes(), w, h, scale, &mut text, &images).unwrap();
        let over = render_over(dl.bytes(), w, h, scale, &mut text, &images, None).unwrap();
        assert_eq!(over.report, whole.report);
        let (mut clear, mut solid) = (0, 0);
        for (o, r) in over
            .image
            .data
            .chunks_exact(4)
            .zip(whole.image.data.chunks_exact(4))
        {
            let a = i32::from(o[3]);
            clear += usize::from(a == 0);
            solid += usize::from(a == 255);
            for c in 0..3 {
                assert!(o[c] <= o[3], "not premultiplied: {o:?}");
                let laid = i32::from(o[c]) + 255 - a;
                // Each op rounds, and there are five over each other.
                assert!(
                    (laid - i32::from(r[c])).abs() <= 5,
                    "{o:?} over white, {r:?}"
                );
            }
        }
        assert!(clear > 1000 && solid > 300, "{clear} clear, {solid} solid");
    }
}

#[test]
fn nothing_of_the_3d_layer_is_in_it() {
    let model = facing(4.0, 8.0, [200, 30, 30]);
    let (triangles, corners) = (model.triangles(), model.positions.len() as u64);
    let images = models(vec![model]);
    let list = |with_flat: bool| {
        let mut dl = DisplayList::default();
        dl.begin().unwrap();
        dl.scene(&stage()).unwrap();
        dl.mesh(&mesh(), triangles, corners).unwrap();
        if with_flat {
            flat(&mut dl);
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    };
    let mut text = TextEngine::new();
    let bare = render_over(&list(false), W, H, 1.0, &mut text, &images, None).unwrap();
    assert!(bare.image.data.iter().all(|b| *b == 0));

    // With the layer or without it, the same 2D part.
    let mut dl = DisplayList::default();
    dl.begin().unwrap();
    flat(&mut dl);
    dl.end().unwrap();
    let alone = render_over(dl.bytes(), W, H, 1.0, &mut text, &images, None).unwrap();
    let with = render_over(&list(true), W, H, 1.0, &mut text, &images, None).unwrap();
    assert!(alone.image.data == with.image.data);
    assert!(!with.report.truncated);
}

/// The layer is charged before what lies over it, as the reference charges it
/// (SPEC-D.4.1): the same report, whether the layer fits or not, and whether
/// its charge is given or not.
#[test]
fn the_layer_is_charged_first() {
    let model = facing(4.0, 8.0, [200, 30, 30]);
    let (triangles, corners) = (model.triangles(), model.positions.len() as u64);
    let images = models(vec![model]);
    let mut text = TextEngine::new();
    let mut cut = 0;
    let (w, h) = (W * 8, H * 8);
    for meshes in [0, 1, 476, 480, 600] {
        let mut dl = DisplayList::default();
        dl.begin().unwrap();
        dl.scene(&stage()).unwrap();
        for _ in 0..meshes {
            dl.mesh(&mesh(), triangles, corners).unwrap();
        }
        flat(&mut dl);
        dl.end().unwrap();
        let whole = render(dl.bytes(), w, h, 8.0, &mut text, &images).unwrap();
        let charge = layer_charge(dl.bytes(), w, h, 8.0, &images).unwrap();
        assert!(charge.is_some());
        let counted = render_over(dl.bytes(), w, h, 8.0, &mut text, &images, None).unwrap();
        assert_eq!(counted.report, whole.report, "{meshes} meshes");
        let given = render_over(dl.bytes(), w, h, 8.0, &mut text, &images, charge).unwrap();
        assert_eq!(given.report.truncated, whole.report.truncated);
        assert_eq!(given.report.ops_done, whole.report.ops_done);
        assert!(given.image.data == counted.image.data);
        cut += usize::from(whole.report.truncated);
    }
    assert!((1..5).contains(&cut), "{cut} of the lists were cut short");
}
