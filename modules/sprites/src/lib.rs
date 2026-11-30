//! Vy reference module 13 (`sprites`): `dl_sprite`, ABI 1.1 (SPEC appendix D).
//!
//! One sheet of twelve cells (`res/ark.png`, drawn by `res/generate.py`) put
//! on the page in parts: a cell in its four mirrorings, a cell hanging off
//! the window's edge, a cell enlarged, shrunk and stretched, every cell over
//! a dark band (two rows of the sheet are translucent), tiles laid edge to
//! edge, and the sheet under a rounded clip. The page is laid out for 800
//! logical pixels across and shrinks with a narrower window, so that there
//! every edge lands on a fraction of a pixel.
//!
//! The manifest says `"abi": "1.1"` (SPEC-4.3.4): a client without
//! `dl_sprite` shows the fallback instead.
#![no_std]

use vy_sdk::prelude::*;

/// The sheet: 64 × 48 pixels, four columns and three rows of 16 × 16.
const SHEET: ResourceId = ResourceId(1);
const CELL: u16 = 16;
const COLS: u16 = 4;
const CELLS: u16 = 12;

const MARGIN: f32 = 24.0;
/// The width the page is laid out for, inside its margins.
const DESIGN_W: f32 = 752.0;
/// Tiles in a row of the floor.
const TILES: u16 = 23;

const BG: Color = Color::rgb(0xF5, 0xF5, 0xF0);
const INK: Color = Color::rgb(0x1A, 0x1A, 0x2E);
const MUTED: Color = Color::rgb(0x5F, 0x5E, 0x5A);
const NIGHT: Color = Color::rgb(0x1A, 0x1A, 0x2E);

const TITLE: &str = "Sprites";
const LEAD: &str =
    "Ett ark med tolv rutor, ritat i delar: speglat, förstorat, förminskat och lagt som brickor.";
const SHEET_ALT: &str = "Arket: tolv rutor om 16 × 16 pixlar, var och en med en pil åt höger";
/// A mirroring, its name on the page and what the tree says of it.
const MIRRORS: [(Mirror, &str, &str); 4] = [
    (
        Mirror::None,
        "som den är",
        "Första rutan som den är: pilen pekar åt höger",
    ),
    (
        Mirror::X,
        "vågrätt",
        "Första rutan speglad vågrätt: pilen pekar åt vänster",
    ),
    (
        Mirror::Y,
        "lodrätt",
        "Första rutan speglad lodrätt: pricken är nere till vänster",
    ),
    (Mirror::Both, "båda", "Första rutan speglad åt båda hållen"),
];

struct Sprites {
    window: Window,
    title: StyleId,
    label: StyleId,
}

/// Cell `n` of the sheet, counted along its rows from 0.
fn cell(n: u16) -> Source {
    Source::cell(n % COLS, n / COLS, CELL, CELL)
}

impl Sprites {
    /// How much smaller than its design the page is drawn: 1 in a window of
    /// 800 logical pixels or more.
    fn shrink(&self) -> f32 {
        ((self.window.width - 2.0 * MARGIN) / DESIGN_W).clamp(0.25, 1.0)
    }
}

impl App for Sprites {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        Ok(Self {
            window,
            title: text_style(Font::Sans, 24.0, 600, INK)?,
            label: text_style(Font::Sans, 12.0, 400, MUTED)?,
        })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let k = self.shrink();
        let text_w = (w - 2.0 * MARGIN).max(0.0);
        let page = Rect::new(0.0, 0.0, w, h);
        f.rect(page, 0.0, BG)?;
        f.group(Role::Main, page, "", |f| {
            let title_h = text_measure(self.title, text_w, TITLE)?.h;
            f.text(MARGIN, 16.0, text_w, self.title, TITLE)?;
            f.sem.node(
                Role::Heading,
                Rect::new(MARGIN, 16.0, text_w, title_h),
                TITLE,
            )?;
            let lead_y = 16.0 + title_h + 4.0;
            let lead_h = text_measure(self.label, text_w, LEAD)?.h;
            f.text(MARGIN, lead_y, text_w, self.label, LEAD)?;
            f.sem
                .node(Role::Text, Rect::new(MARGIN, lead_y, text_w, lead_h), LEAD)?;
            let top = lead_y + lead_h + 12.0;
            // A rectangle of the design, shrunk with the page.
            let at = |x: f32, y: f32, bw: f32, bh: f32| {
                Rect::new(MARGIN + x * k, top + y * k, bw * k, bh * k)
            };

            // The whole sheet, three times its size. All of an image is
            // `dl_image`'s to draw; `dl_sprite` is for its parts.
            let whole = at(0.0, 0.0, 192.0, 144.0);
            f.image(whole, SHEET, Fit::Stretch)?;
            f.sem.node(Role::Image, whole, SHEET_ALT)?;

            // The first cell in its four mirrorings: the arrow points the
            // other way and the dot changes corner.
            for (i, (mirror, name, alt)) in MIRRORS.into_iter().enumerate() {
                let r = at(216.0 + 76.0 * i as f32, 0.0, 64.0, 64.0);
                f.sprite(r, SHEET, cell(0), mirror)?;
                f.sem.node(Role::Image, r, alt)?;
                // The names are in the tree either way; on the page only
                // where a shrunk page leaves room for them.
                if k >= 0.9 {
                    f.text(r.x, r.bottom() + 2.0, 0.0, self.label, name)?;
                }
            }

            // A cell that hangs off the window's right edge: what is
            // outside is not drawn and not paid for.
            let off = Rect::new(w - 40.0 * k, top, 96.0 * k, 96.0 * k);
            f.sprite(off, SHEET, cell(10), Mirror::None)?;

            // One cell at its own size, twice it, three and a half times,
            // half, and stretched each way; some on half pixels.
            for (x, y, bw, bh) in [
                (216.0, 92.0, 16.0, 16.0),
                (240.5, 92.0, 32.0, 32.0),
                (280.0, 88.5, 56.0, 56.0),
                (344.25, 92.0, 8.0, 8.0),
                (360.0, 92.0, 96.0, 32.0),
                (464.0, 88.0, 20.0, 52.0),
            ] {
                f.sprite(at(x, y, bw, bh), SHEET, cell(5), Mirror::None)?;
            }

            // Every cell over a dark band: the second and third row of the
            // sheet let it through.
            f.rect(at(0.0, 160.0, DESIGN_W, 44.0), 6.0, NIGHT)?;
            for n in 0..CELLS {
                let r = at(6.5 + 40.0 * f32::from(n), 166.0, 32.0, 32.0);
                f.sprite(r, SHEET, cell(n), Mirror::None)?;
            }

            // A floor of tiles, two rows edge to edge: each tile starts
            // where the one before ends, by the same sum, so the edge
            // between them is one number and there is no seam (SPEC-D.3.2).
            let tile = at(0.0, 216.0, 32.0, 32.0);
            let mut y = tile.y;
            for row in 0..2u16 {
                let mut x = tile.x;
                for col in 0..TILES {
                    let mirror = if (row + col) % 2 == 0 {
                        Mirror::None
                    } else {
                        Mirror::X
                    };
                    f.sprite(Rect::new(x, y, tile.w, tile.h), SHEET, cell(3), mirror)?;
                    x += tile.w;
                }
                y += tile.h;
            }

            // The sheet five times its size, upside down, under a rounded
            // clip.
            let frame = at(0.0, 292.0, 220.0, 96.0);
            f.clipped(frame, 18.0 * k, |f| {
                f.rect(frame, 0.0, NIGHT)?;
                f.sprite(
                    at(-30.0, 252.0, 320.0, 240.0),
                    SHEET,
                    Source {
                        x: 0,
                        y: 0,
                        w: 64,
                        h: 48,
                    },
                    Mirror::Y,
                )
            })?;

            // Every cell once more, two and a half times its size, every
            // other one turned to face the one before it.
            for n in 0..CELLS {
                let mirror = if n % 2 == 0 { Mirror::None } else { Mirror::X };
                let r = at(236.0 + 43.0 * f32::from(n), 320.0, 40.0, 40.0);
                f.sprite(r, SHEET, cell(n), mirror)?;
            }
            Ok(())
        })
    }

    fn event(&mut self, _event: Event<'_>) -> bool {
        false
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Sprites);

#[cfg(test)]
mod tests {
    extern crate std;

    use super::*;
    use std::vec::Vec;
    use vy_sdk::mock::{self, Op};

    /// The page's sprites in a window of `width` × `height`, drawn against
    /// a host that knows how large the sheet is.
    fn sprites(width: f32, height: f32) -> Vec<Op> {
        mock::reset();
        mock::with(|h| {
            h.image_sizes.insert(1, (64, 48));
        });
        let mut page = Sprites::init(
            Window {
                width,
                height,
                scale: 1.0,
            },
            1,
        )
        .unwrap();
        mock::run_frame(&mut page, 0).unwrap();
        mock::with(|h| {
            assert!(h.refusals.is_empty(), "{:?}", h.refusals);
            h.frame_ops()
                .iter()
                .filter(|op| matches!(op, Op::Sprite { .. }))
                .cloned()
                .collect()
        })
    }

    /// SPEC-D.2.2: every source rectangle the page names is on the sheet
    /// (the host refuses none), in a wide window and in a narrow one;
    /// every cell and every mirroring is on the page.
    #[test]
    fn every_cell_and_every_mirroring_is_drawn() {
        for (w, h) in [
            (800.0, 600.0),
            (400.0, 700.0),
            (1280.0, 800.0),
            (90.0, 90.0),
        ] {
            let ops = sprites(w, h);
            assert_eq!(ops.len(), 4 + 1 + 6 + 12 + 46 + 1 + 12, "{w} x {h}");
            for n in 0..CELLS {
                let src = cell(n);
                let want = [src.x, src.y, src.w, src.h].map(i32::from);
                assert!(
                    ops.iter()
                        .any(|op| matches!(op, Op::Sprite { src, .. } if *src == want)),
                    "cell {n} at {w} x {h}"
                );
            }
            for flags in 0..4 {
                assert!(
                    ops.iter()
                        .any(|op| matches!(op, Op::Sprite { flags: f, .. } if *f == flags)),
                    "mirroring {flags}"
                );
            }
            assert!(ops
                .iter()
                .all(|op| matches!(op, Op::Sprite { resource_id: 1, .. })));
        }
    }

    /// SPEC-D.3.2: the tiles of the floor share their edges: each starts
    /// at the very `x + w` of the one before it, and the second row at the
    /// `y + h` of the first, also where the page is shrunk and the numbers
    /// are fractions.
    #[test]
    fn the_floor_has_one_number_for_each_edge() {
        for width in [800.0, 400.0, 613.0] {
            let ops = sprites(width, 700.0);
            let floor: Vec<(f32, f32, f32, f32)> = ops
                .iter()
                .filter_map(|op| match op {
                    Op::Sprite {
                        x, y, w, h, src, ..
                    } if *src == [48, 0, 16, 16] => Some((*x, *y, *w, *h)),
                    _ => None,
                })
                .skip(1)
                .take(46)
                .collect();
            assert_eq!(floor.len(), 46, "{width}");
            for row in floor.chunks(usize::from(TILES)) {
                for pair in row.windows(2) {
                    assert_eq!(pair[1].0, pair[0].0 + pair[0].2, "{width}");
                    assert_eq!(pair[1].1, pair[0].1);
                }
            }
            assert_eq!(floor[23].1, floor[0].1 + floor[0].3, "{width}");
            assert_eq!(floor[23].0, floor[0].0);
        }
    }

    #[test]
    fn the_page_shrinks_with_a_narrow_window() {
        let page = |width| Sprites {
            window: Window {
                width,
                height: 600.0,
                scale: 1.0,
            },
            title: StyleId(1),
            label: StyleId(2),
        };
        assert_eq!(page(800.0).shrink(), 1.0);
        assert_eq!(page(1280.0).shrink(), 1.0);
        assert_eq!(page(424.0).shrink(), 0.5);
        assert_eq!(page(10.0).shrink(), 0.25);
    }
}
