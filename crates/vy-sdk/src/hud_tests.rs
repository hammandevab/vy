//! What lies over a game's picture, against the mock host.

use super::*;
use crate::mock::{self, Op};
use crate::{text_style, Font};

fn drawn(draw: impl FnOnce(&mut Frame) -> Result<(), VyError>) -> (Vec<Op>, Vec<mock::SemNode>) {
    let mut f = Frame::begin();
    draw(&mut f).unwrap();
    f.end().unwrap();
    mock::with(|h| (h.frame_ops().to_vec(), h.sem.clone()))
}

fn rects(ops: &[Op]) -> Vec<(f32, f32, f32, f32, u32)> {
    let one = |op: &Op| match *op {
        Op::Rect {
            x, y, w, h, color, ..
        } => Some((x, y, w, h, color)),
        _ => None,
    };
    ops.iter().filter_map(one).collect()
}

#[test]
fn what_was_lost_stands_a_while_and_then_goes() {
    let mut g = Gauge::default();
    g.goes(0.8, 0.016);
    assert_eq!((g.is(), g.trail()), (0.8, 0.8), "there at once at first");
    g.goes(0.3, 0.016);
    assert_eq!((g.is(), g.trail()), (0.3, 0.8), "it drops at once");
    for _ in 0..30 {
        g.goes(0.3, 0.016);
    }
    assert_eq!(
        g.trail(),
        0.8,
        "and what was lost is seen for half a second"
    );
    for _ in 0..70 {
        g.goes(0.3, 0.016);
    }
    assert_eq!(g.trail(), 0.3, "then it goes");
    g.goes(1.0, 0.1);
    assert!(g.is() > 0.3 && g.is() < 0.6, "what is won comes gently");
    g.goes(f32::NAN, 0.1);
    assert_eq!(g.is(), 0.0, "a number that is none is nothing");
}

#[test]
fn spec_10_1_1_a_gauge_says_how_full_it_is() {
    mock::reset();
    let mut g = Gauge::default();
    g.goes(0.5, 0.016);
    let (ops, sem) = drawn(|f| {
        g.draw(
            f,
            Rect::new(10.0, 10.0, 200.0, 10.0),
            Color::rgb(200, 0, 0),
            "Liv",
        )
    });
    assert!(rects(&ops).iter().any(|r| r.2 == 100.0), "half of 200");
    assert_eq!(sem.last().unwrap().text, "Liv: 50 procent");
}

#[test]
fn a_shade_is_whole_at_its_edge_and_ends_in_nothing_with_no_gap() {
    mock::reset();
    let dark = Color::rgba(1, 2, 3, 200);
    for scale in [1.0, 1.25, 1.5, 2.0, 0.0] {
        let whole = Rect::new(0.0, 0.0, 640.0, 100.0);
        let (ops, _) = drawn(|f| shade(f, whole, Side::Left, dark, scale));
        let all = rects(&ops);
        assert!(all.len() > 40 && all.len() < 160, "{} steps", all.len());
        assert!(all[0].4 & 0xFF > 190 && all[all.len() - 1].4 & 0xFF < 4);
        for two in all.windows(2) {
            assert!((two[0].0 + two[0].2 - two[1].0).abs() < 1.0e-2, "{two:?}");
            assert!(two[0].4 & 0xFF >= two[1].4 & 0xFF, "thinner and thinner");
        }
        let px = all[1].0 * if scale > 0.0 { scale } else { 1.0 };
        assert!((px - px.round()).abs() < 1.0e-3, "each ends on a pixel");
    }
    let (ops, _) = drawn(|f| shade(f, Rect::default(), Side::Top, dark, 1.0));
    assert!(rects(&ops).is_empty(), "nothing over nothing");
}

#[test]
fn keys_break_where_the_window_ends_and_measure_as_they_draw() {
    mock::reset();
    let style = text_style(Font::Sans, 16.0, 400, Color::rgb(1, 1, 1)).unwrap();
    let caps = Caps {
        key: style,
        does: style,
        centred: false,
    };
    let all = ["W", "Mellanslag", "Q", "F"].map(|k| (String::from(k), "Gör"));
    let at = |wide: f32, draws: bool| {
        let mut high = 0.0;
        let (ops, sem) = drawn(|f| {
            high = keys(f, Rect::new(8.0, 8.0, wide, 0.0), &caps, &all, draws)?;
            Ok(())
        });
        (high, rects(&ops), sem)
    };
    let (one, _, sem) = at(2000.0, true);
    assert_eq!((one, sem.len()), (30.0, 4), "one row, and all of them said");
    assert_eq!(sem[1].text, "Gör: Mellanslag");
    let (three, drawn, _) = at(230.0, true);
    assert!(three > one, "a narrow window has more rows");
    assert!(drawn.iter().all(|r| r.0 + r.2 <= 8.0 + 230.0));
    let (measured, none, _) = at(230.0, false);
    assert_eq!((measured, none.len()), (three, 0));
    let (least, ..) = at(1.0, true);
    assert_eq!(least, 4.0 * 30.0, "one in each row at the least");
}
