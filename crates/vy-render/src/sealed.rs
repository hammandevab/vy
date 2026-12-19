//! Sealed text as whoever draws a page's list gets it (SPEC appendix K).
//!
//! A `LETTER`, `COMPOSE` or `FIND` in a list holds handles and a box, never
//! text. The window's process (`vy-sealed`) lays the text out and
//! rasterizes it in the client's own fixed looks when a letter is measured
//! or a box changes, outside the page's frame, and puts the glyphs here,
//! beside the page's images (SPEC-K.3.4). Drawing such an op is then a
//! blit of glyphs it already has, clipped to its box: it costs the budget
//! what a `RECT` with the same box costs, whatever the text is. An op
//! without pixels here, at another scale, or a `LETTER` whose height is
//! not the one measured, draws nothing (SPEC-K.3.1).

use cosmic_text::SwashImage;
use std::collections::HashMap;
use std::sync::Arc;
use vy_dl::{Compose, Find, Letter};

/// Glyphs placed in a box, and what is marked under them.
#[derive(Clone, Default)]
pub struct Drawn {
    /// Each glyph's bitmap and its top left relative to the box's top
    /// left, in physical pixels: made once, shared by every frame.
    pub glyphs: Arc<[(i32, i32, SwashImage)]>,
    /// Rectangles drawn before the glyphs, relative to the box's top left
    /// in physical pixels (left, top, right, bottom), and their colour:
    /// search hits and the caret. The user's selection is the window's,
    /// over the page (SPEC-K.4.3).
    pub marks: Vec<([i32; 4], u32)>,
}

/// The sealed text a page's lists may draw, at one scale.
#[derive(Clone, Default)]
pub struct Sealed {
    /// The scale the pixels were made at; at another nothing is drawn.
    pub scale: f32,
    /// Each letter by its handle, its width and its look: the height it
    /// was measured to, in logical pixels, and its glyphs.
    pub letters: HashMap<(u32, u32, u8), (f32, Drawn)>,
    /// The compose box, for the op it was drawn for.
    pub compose: Option<(Compose, Drawn)>,
    /// The search box, for the op it was drawn for.
    pub find: Option<(Find, Drawn)>,
}

impl Sealed {
    fn at(&self, scale: f32) -> bool {
        self.scale.to_bits() == scale.to_bits()
    }

    /// The pixels of `l` at `scale`: only for a handle, width and look the
    /// client measured, and only at the height it measured (SPEC-K.3.1).
    pub fn letter(&self, l: &Letter, scale: f32) -> Option<&Drawn> {
        if !self.at(scale) || l.look > 3 || !l.w.is_finite() || l.w < 0.0 {
            return None;
        }
        let (height, drawn) = self.letters.get(&(l.letter, l.w as u32, l.look))?;
        ((height - l.h).abs() < 0.01 && l.w.fract() == 0.0).then_some(drawn)
    }

    /// The pixels of the compose box `c`, when they were drawn for it.
    pub fn compose(&self, c: &Compose, scale: f32) -> Option<&Drawn> {
        self.compose
            .as_ref()
            .filter(|(op, _)| self.at(scale) && op == c)
            .map(|(_, d)| d)
    }

    /// The pixels of the search box `f`, when they were drawn for it.
    pub fn find(&self, f: &Find, scale: f32) -> Option<&Drawn> {
        self.find
            .as_ref()
            .filter(|(op, _)| self.at(scale) && op == f)
            .map(|(_, d)| d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{render, ImageCache, TextEngine};
    use vy_dl::{DisplayList, Op};

    const INK: u32 = 0x1020_30FF;

    /// Glyphs of `text` as the window's process would make them.
    fn glyphs(text: &str) -> Drawn {
        let mut engine = TextEngine::new();
        let style = engine.style(vy_abi::font::UI, 16.0, 400, 0xFF).unwrap();
        let mut glyphs = Vec::new();
        engine
            .rasterize(style, (0.0, 0.0), 192.0, 1.0, text, |g| {
                glyphs.push((g.x, g.y, g.image.clone()));
            })
            .unwrap();
        Drawn {
            glyphs: glyphs.into(),
            marks: Vec::new(),
        }
    }

    fn letter(handle: u32, h: f32) -> Letter {
        Letter {
            x: 8.0,
            y: 8.0,
            w: 192.0,
            h,
            letter: handle,
            look: 1,
            color: INK,
            flags: 0,
        }
    }

    fn list(ops: &[Op]) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        for op in ops {
            match op {
                Op::Letter(l) => dl.letter(l).unwrap(),
                Op::Compose(c) => dl.compose(c).unwrap(),
                Op::Find(f) => dl.find(f).unwrap(),
                Op::Rect {
                    x,
                    y,
                    w,
                    h,
                    radius,
                    color,
                } => dl.rect(*x, *y, *w, *h, *radius, *color).unwrap(),
                _ => unreachable!(),
            }
        }
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    fn cache(text: &str) -> ImageCache {
        let mut images = ImageCache::empty(0);
        images.sealed.scale = 1.0;
        images
            .sealed
            .letters
            .insert((1, 192, 1), (40.0, glyphs(text)));
        images
    }

    fn inked(list: &[u8], images: &ImageCache) -> usize {
        let r = render(list, 220, 80, 1.0, &mut TextEngine::new(), images).unwrap();
        r.image.data.chunks_exact(4).filter(|p| p[0] < 200).count()
    }

    /// SPEC-K.3.1: a `LETTER` draws the client's own glyphs for its handle,
    /// width and look at the height the client measured; one whose handle
    /// is not the instance's, whose pair is not measured, whose look is
    /// out of range or whose `h` is another draws nothing. The list holds
    /// no text, and nothing in it is laid out here.
    #[test]
    fn spec_k_3_1_a_letter_the_list_lies_about_draws_nothing() {
        let images = cache("Hej Bo, ses i morgon?");
        assert!(inked(&list(&[Op::Letter(letter(1, 40.0))]), &images) > 50);
        let lies = [
            letter(2, 40.0),
            Letter {
                w: 256.0,
                ..letter(1, 40.0)
            },
            Letter {
                look: 2,
                ..letter(1, 40.0)
            },
            Letter {
                look: 9,
                ..letter(1, 40.0)
            },
            letter(1, 60.0),
        ];
        for lie in lies {
            assert_eq!(inked(&list(&[Op::Letter(lie)]), &images), 0, "{lie:?}");
        }
        // At another scale than the pixels were made at, nothing either.
        let r = render(
            &list(&[Op::Letter(letter(1, 40.0))]),
            440,
            160,
            2.0,
            &mut TextEngine::new(),
            &images,
        )
        .unwrap();
        assert!(r.image.data.chunks_exact(4).all(|p| p[0] >= 200));
    }

    /// SPEC-K.3.3: `FIND` draws what the window's process drew for that op
    /// (the query, the count), clipped to its box, and nothing for an op
    /// it was not drawn for; `COMPOSE` the same.
    #[test]
    fn spec_k_3_3_the_find_box_draws_the_query_and_the_count() {
        let find = Find {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 30.0,
            node: 4,
            look: 1,
            color: INK,
        };
        let mut images = ImageCache::empty(0);
        images.sealed.scale = 1.0;
        let mut drawn = glyphs("ord   2 / 5");
        // A mark reaching out of the box is cut to it.
        drawn.marks.push(([0, 0, 400, 2], INK));
        images.sealed.find = Some((find, drawn));
        let r = render(
            &list(&[Op::Find(find)]),
            220,
            80,
            1.0,
            &mut TextEngine::new(),
            &images,
        )
        .unwrap();
        let ink = |x: u32, y: u32| r.image.pixel(x, y).unwrap()[0] < 200;
        assert!(ink(0, 0) && ink(199, 1) && !ink(205, 1));
        assert!((0..80).all(|y| (200..220).all(|x| !ink(x, y))));
        let other = Find { node: 5, ..find };
        assert_eq!(inked(&list(&[Op::Find(other)]), &images), 0);
        let compose = Compose {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 30.0,
            talk: 2,
            node: 4,
            look: 1,
            color: INK,
            max: 280,
        };
        images.sealed.compose = Some((compose, glyphs("Hej")));
        assert!(inked(&list(&[Op::Compose(compose)]), &images) > 10);
        let wider = Compose {
            w: 300.0,
            ..compose
        };
        assert_eq!(inked(&list(&[Op::Compose(wider)]), &images), 0);
    }

    /// SPEC-K.3.4: a `LETTER` costs the budget what a `RECT` with the same
    /// box and colour costs, and two texts of the same height cost the
    /// same: the list and the report do not depend on the text.
    #[test]
    fn spec_k_3_4_a_letter_costs_the_page_by_its_box() {
        let l = letter(1, 40.0);
        let rect = Op::Rect {
            x: l.x,
            y: l.y,
            w: l.w,
            h: l.h,
            radius: 0.0,
            color: INK,
        };
        let units = |ops: &[Op], images: &ImageCache| {
            render(&list(ops), 220, 80, 1.0, &mut TextEngine::new(), images)
                .unwrap()
                .report
                .units
        };
        let short = cache("ja");
        let long = cache("Ett längre brev, med fler glyfer i, men lika högt.");
        let a = units(&[Op::Letter(l)], &short);
        assert_eq!(a, units(&[Op::Letter(l)], &long));
        assert_eq!(a, units(&[rect], &short));
        assert_eq!(a, units(&[Op::Letter(l)], &ImageCache::empty(0)));
    }
}
