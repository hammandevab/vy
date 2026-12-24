//! `PICTURE` (SPEC-L.34, SPEC-L.35): part of an image through the triangle
//! filter, in integers from its edges to its pixels.
//!
//! The filter runs here, on the CPU, whoever draws: the software path and
//! the GL path lay the same finished pixels over the page one to one, so
//! they cannot disagree about a texel. What is filtered is kept
//! ([`Pictures`]), as an interface draws the same pictures frame after
//! frame.

use crate::image::RgbaImage;
use crate::raster::Pixels;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// The weights of a pixel sum to two to this.
const SHIFT: u32 = 14;
/// The most source pixels the filter reaches from a pixel's centre.
const REACH: i64 = 4;
/// The most bytes of filtered pictures kept for one package. A picture is
/// at most the canvas (33 MB at 4K), and the one just asked for is kept
/// whatever its size, so this and one canvas is what a page can make its
/// client hold. Host policy, not ABI (SPEC-9.3.1).
pub const MAX_PICTURE_BYTES: usize = 64 << 20;
/// The most filtered pictures kept for one package, however small.
pub(crate) const MAX_PICTURES: usize = 4096;

/// Where a `PICTURE` lands: whole physical pixels (SPEC-L.35.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PicturePlace {
    /// Left edge on the canvas; may lie outside it.
    l: i64,
    /// Top edge.
    t: i64,
    /// Width in pixels, at least 1.
    w: i64,
    /// Height in pixels, at least 1.
    h: i64,
    /// The pixels it covers on the canvas, at least one.
    pub(crate) on: Pixels,
    /// The part of it that is filtered, counted from its own corner.
    part: [u32; 4],
}

/// The least a picture costs, however small: what a graphics card's driver
/// takes for a texture and a call, as pixels (granskning 0182).
pub(crate) const LEAST_UNITS: u64 = 4096;

impl PicturePlace {
    /// An edge in whole pixels, halves up; `None` where a `SPRITE`'s edge
    /// has none either (SPEC-D.3.4).
    fn whole(v: f32) -> Option<i64> {
        const FAR: f32 = vy_abi::sprite::MAX_EDGE;
        (v.is_finite() && v.abs() <= FAR).then(|| (f64::from(v) + 0.5).floor() as i64)
    }

    /// The destination `(x, y, w, h)` at scale `s` on a `cw` × `ch` canvas;
    /// `None` when no pixel of it is there.
    pub(crate) fn new(x: f32, y: f32, w: f32, h: f32, s: f32, cw: u32, ch: u32) -> Option<Self> {
        // In `f32` and in this order, as `SpritePlace` (SPEC-D.3.2).
        let (l, r) = (Self::whole(x * s)?, Self::whole((x + w) * s)?);
        let (t, b) = (Self::whole(y * s)?, Self::whole((y + h) * s)?);
        if r <= l || b <= t {
            return None;
        }
        let on = |edge: i64, side: u32| edge.clamp(0, i64::from(side)) as i32;
        let on = Pixels {
            x0: on(l, cw),
            y0: on(t, ch),
            x1: on(r, cw),
            y1: on(b, ch),
        };
        if on.x1 <= on.x0 || on.y1 <= on.y0 {
            return None;
        }
        let (w, h) = (r - l, b - t);
        // One that fits the canvas is filtered whole, also where it hangs
        // over the edge, so that one sliding in is filtered once. Of a
        // larger one only what shows is.
        let part = if w <= i64::from(cw) && h <= i64::from(ch) {
            [0, 0, w as u32, h as u32]
        } else {
            [
                (i64::from(on.x0) - l) as u32,
                (i64::from(on.y0) - t) as u32,
                (on.x1 - on.x0) as u32,
                (on.y1 - on.y0) as u32,
            ]
        };
        Some(Self {
            l,
            t,
            w,
            h,
            on,
            part,
        })
    }

    /// How many pixels are filtered for it.
    fn area(&self) -> u64 {
        u64::from(self.part[2]) * u64::from(self.part[3])
    }

    /// What the budget is charged for it, `weight` units being what a pixel
    /// of an `IMAGE` costs (SPEC-L.35.5): every pixel that is filtered,
    /// whether or not it was kept from a frame before, as many times as the
    /// picture is shrunk, up to the filter's reach. A pixel takes 4 to 13 ns
    /// to filter in its own size or enlarged and 67 at a quarter of it.
    ///
    /// And at least [`LEAST_UNITS`]: each new one is a texture of its own on
    /// the graphics card and a call of its own to draw it.
    pub(crate) fn units(&self, src: [u16; 4], weight: u64) -> u64 {
        let of = |s: u16, d: i64| {
            let (s, d) = (u64::from(s), d.unsigned_abs());
            (weight * s)
                .div_ceil(d)
                .clamp(weight, REACH as u64 * weight)
        };
        self.area()
            .saturating_mul(of(src[2], self.w).max(of(src[3], self.h)))
            .max(LEAST_UNITS)
    }

    /// The canvas position of the first filtered pixel.
    pub(crate) fn origin(&self) -> (i32, i32) {
        (
            (self.l + i64::from(self.part[0])) as i32,
            (self.t + i64::from(self.part[1])) as i32,
        )
    }
}

/// The weights of one axis: for each pixel its first source pixel and how
/// many there are, and all the weights after each other.
struct Weights {
    spans: Vec<(usize, usize)>,
    weights: Vec<u32>,
    /// Where each pixel's weights begin.
    at: Vec<usize>,
}

impl Weights {
    /// Pixels `from..from + n` of a side `d` pixels long that shows `s`
    /// source pixels (SPEC-L.35.2).
    fn new(s: u32, d: i64, from: u32, n: u32) -> Self {
        let s = i64::from(s);
        let reach = 2 * d.max(s).min(REACH * d);
        let mut out = Self {
            spans: Vec::with_capacity(n as usize),
            weights: Vec::new(),
            at: Vec::with_capacity(n as usize),
        };
        let mut heavy: Vec<i64> = Vec::new();
        for i in 0..i64::from(n) {
            let centre = (2 * (i64::from(from) + i) + 1) * s;
            let heaviness = |j: i64| reach - ((2 * j + 1) * d - centre).abs();
            // The source pixels nearest either end of the reach, then in
            // until they weigh something.
            let end = |v: i64| (v.div_euclid(d) - 1).div_euclid(2);
            let mut first = end(centre - reach).clamp(0, s - 1);
            let mut last = (end(centre + reach) + 1).clamp(0, s - 1);
            while first < last && heaviness(first) <= 0 {
                first += 1;
            }
            while last > first && heaviness(last) <= 0 {
                last -= 1;
            }
            heavy.clear();
            heavy.extend((first..=last).map(|j| heaviness(j).max(0)));
            let sum: i64 = heavy.iter().sum::<i64>().max(1);
            out.spans.push((first as usize, heavy.len()));
            let at = out.weights.len();
            out.at.push(at);
            out.weights
                .extend(heavy.iter().map(|&t| ((t << SHIFT) / sum) as u32));
            let given: u32 = out.weights[at..].iter().sum();
            // The first of the heaviest gets what rounding left.
            let mut most = 0;
            for (k, &t) in heavy.iter().enumerate() {
                if t > heavy[most] {
                    most = k;
                }
            }
            out.weights[at + most] += (1 << SHIFT) - given;
        }
        out
    }

    fn of(&self, i: usize) -> (usize, &[u32]) {
        let (first, n) = self.spans[i];
        (first, &self.weights[self.at[i]..][..n])
    }
}

/// The source rectangle `src` of `img` at `place`, as premultiplied RGBA8:
/// the part of it that is filtered, row by row (SPEC-L.35.2,
/// SPEC-L.35.3). The rectangle lies within the image, as
/// `raster::Source::part` has checked.
fn filter(img: &RgbaImage, src: [u16; 4], place: &PicturePlace) -> Vec<u8> {
    let [sx, sy, sw, sh] = src.map(u32::from);
    let [x0, y0, w, h] = place.part;
    let stride = img.width as usize * 4;
    let line = |j: usize| -> &[u8] {
        &img.data[(sy as usize + j) * stride + sx as usize * 4..][..sw as usize * 4]
    };
    let mut out = Vec::with_capacity(w as usize * h as usize * 4);
    let finish = |v: u32| ((v + 127) / 255) as u8;
    if place.w == i64::from(sw) && place.h == i64::from(sh) {
        // Its own size: every weight is one whole source pixel.
        for j in y0..y0 + h {
            for q in line(j as usize)[x0 as usize * 4..][..w as usize * 4].chunks_exact(4) {
                let a = u32::from(q[3]);
                out.extend([
                    finish(u32::from(q[0]) * a),
                    finish(u32::from(q[1]) * a),
                    finish(u32::from(q[2]) * a),
                    q[3],
                ]);
            }
        }
        return out;
    }
    let across = Weights::new(sw, place.w, x0, w);
    let down = Weights::new(sh, place.h, y0, h);
    let half = 1u32 << (SHIFT - 1);
    let n = w as usize * 4;
    // The source rows across, kept while the pixels' rows still use them:
    // no pixel uses more than twice the reach and one.
    const KEPT: usize = 2 * REACH as usize + 1;
    let mut rows: [(usize, Vec<u32>); KEPT] = std::array::from_fn(|_| (usize::MAX, Vec::new()));
    let mut sums = vec![0u32; n];
    for i in 0..h as usize {
        let (first, weights) = down.of(i);
        sums.fill(half);
        for (k, &weight) in weights.iter().enumerate() {
            let j = first + k;
            let kept = &mut rows[j % KEPT];
            if kept.0 != j {
                kept.0 = j;
                kept.1.clear();
                let line = line(j);
                for i in 0..w as usize {
                    let (first, weights) = across.of(i);
                    let mut sum = [half; 4];
                    // Only the pixels the filter reaches are read, however
                    // wide the source is.
                    for (q, &weight) in line[first * 4..].chunks_exact(4).zip(weights) {
                        let a = u32::from(q[3]) * weight;
                        sum[0] += u32::from(q[0]) * a;
                        sum[1] += u32::from(q[1]) * a;
                        sum[2] += u32::from(q[2]) * a;
                        sum[3] += 255 * a;
                    }
                    kept.1.extend(sum.map(|s| s >> SHIFT));
                }
            }
            for (s, v) in sums.iter_mut().zip(&kept.1) {
                *s += v * weight;
            }
        }
        out.extend(sums.iter().map(|&s| finish(s >> SHIFT)));
    }
    out
}

/// A picture filtered to the size it is drawn at.
#[derive(Debug)]
pub(crate) struct Filtered {
    /// Unique in the process: what the GL path keys its texture on.
    #[cfg_attr(not(any(test, feature = "gpu")), allow(dead_code))]
    pub(crate) id: u64,
    /// Width in pixels.
    pub(crate) w: u32,
    /// Height in pixels.
    #[cfg_attr(not(feature = "gpu"), allow(dead_code))]
    pub(crate) h: u32,
    /// `w * h * 4` bytes, premultiplied.
    pub(crate) data: Vec<u8>,
}

/// A tint, ready to lay over a filtered pixel (SPEC-L.35.4).
#[derive(Clone, Copy)]
pub(crate) struct Tint([u32; 4]);

impl Tint {
    /// `0xRRGGBBAA`.
    pub(crate) fn new(rgba: u32) -> Self {
        let [r, g, b, a] = rgba.to_be_bytes().map(u32::from);
        let times = |c: u32| (c * a + 127) / 255;
        Self([times(r), times(g), times(b), a])
    }

    /// The premultiplied pixel `q` in this colour.
    #[inline]
    pub(crate) fn over(&self, q: &[u8]) -> [u8; 4] {
        std::array::from_fn(|i| ((u32::from(q[i]) * self.0[i] + 127) / 255) as u8)
    }
}

/// What tells one filtered picture from another: the resource, the source
/// rectangle, the size and the part.
type Key = (u16, [u16; 4], i64, i64, [u32; 4]);

#[derive(Default)]
struct Kept {
    /// Each with when it was last asked for.
    at: HashMap<Key, (Arc<Filtered>, u64)>,
    bytes: usize,
    asked: u64,
    made: u32,
}

impl Kept {
    /// Past a limit, let go of the half that was asked for longest ago,
    /// and again until both hold: a page that keeps asking for new ones
    /// pays for a look through them once in many. The one asked for `now`
    /// stays.
    fn make_room(&mut self, now: u64) {
        while (self.bytes > MAX_PICTURE_BYTES || self.at.len() > MAX_PICTURES) && self.at.len() > 1
        {
            let mut asked: Vec<u64> = self.at.values().map(|v| v.1).collect();
            asked.sort_unstable();
            let until = asked[(asked.len() - 1) / 2];
            let mut bytes = 0;
            self.at.retain(|_, (picture, asked)| {
                let stays = *asked > until || *asked == now;
                bytes += if stays { picture.data.len() } else { 0 };
                stays
            });
            self.bytes = bytes;
        }
    }
}

/// The filtered pictures of one package's images.
#[derive(Default)]
pub(crate) struct Pictures(Mutex<Kept>);

impl Pictures {
    /// The rectangle `src` of `img`, resource `id`, as it is drawn at
    /// `place`: filtered now, or kept from before. An image never changes
    /// behind its id ([`crate::ImageCache::id`]).
    pub(crate) fn get(
        &self,
        id: u16,
        img: &RgbaImage,
        src: [u16; 4],
        place: &PicturePlace,
    ) -> Arc<Filtered> {
        let mut kept = self.0.lock().unwrap_or_else(|e| e.into_inner());
        kept.asked += 1;
        let now = kept.asked;
        let key = (id, src, place.w, place.h, place.part);
        if let Some((there, asked)) = kept.at.get_mut(&key) {
            *asked = now;
            return Arc::clone(there);
        }
        let new = Arc::new(Filtered {
            id: crate::image::next_generation(),
            w: place.part[2],
            h: place.part[3],
            data: filter(img, src, place),
        });
        kept.made += 1;
        kept.bytes += new.data.len();
        kept.at.insert(key, (Arc::clone(&new), now));
        kept.make_room(now);
        new
    }

    /// How many pictures have been filtered, and the bytes kept.
    #[cfg(test)]
    pub(crate) fn counts(&self) -> (u32, usize) {
        let kept = self.0.lock().unwrap();
        (kept.made, kept.bytes)
    }
}

#[cfg(test)]
#[path = "picture_tests.rs"]
mod tests;
