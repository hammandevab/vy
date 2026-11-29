//! Filled polygons the GPU draws itself (`gl.rs`), with the reference's
//! own coverage.
//!
//! The reference fills a path with tiny-skia's anti-aliased scan
//! converter: every pixel row is four sub-rows, every edge is walked in
//! 16.16 fixed point at a quarter of a pixel, and a sub-row's span adds
//! sixteenths of a pixel to the pixels it touches. That is integer
//! arithmetic on a handful of numbers per edge, so a fragment shader can
//! do it for its own pixel and get the same byte, with no coverage
//! rasterized on the CPU and no texture of it uploaded.
//!
//! This module is the half of that which is not GLSL: [`polygon_edges`]
//! sets up the edges of a polygon as tiny-skia does (`LineEdge::new`, and
//! its line clipper when the polygon reaches outside the canvas) and says
//! whether the shader's rule holds for it, and [`coverage`] is the
//! shader's arithmetic, kept here so that it can be tested against
//! tiny-skia pixel by pixel. The GLSL in `gl.rs` is a transliteration of
//! [`coverage`]; the GL test compares the two paths' pixels.
//!
//! The rule: on every sub-row that crosses the polygon exactly two edges
//! are active, one up and one down, and the span is what lies between
//! them. A convex polygon is always so. Any other path (curves, strokes,
//! several contours, more than [`MAX_EDGES`] edges, a sub-row with four
//! crossings) keeps its coverage texture.

use vy_dl::PathCmd;

/// tiny-skia's supersampling: `1 << SHIFT` sub-rows a pixel row, and as
/// many steps across a pixel.
const SHIFT: i32 = 2;
/// Sub-rows (and steps) a pixel.
const SCALE: i32 = 1 << SHIFT;
/// The step within a pixel.
const MASK: i32 = SCALE - 1;

/// The most edges of one polygon the shader walks. A quadrilateral that
/// leaves the canvas on both sides has twelve: every line clipped is up
/// to three.
pub(crate) const MAX_EDGES: usize = 16;

/// The largest canvas side tiny-skia fills in one piece, and the largest
/// coordinate its anti-aliased filler takes before it falls back to the
/// aliased one (`rect_overflows_short_shift`).
pub(crate) const MAX_SIDE: u32 = 8191;

/// The largest coordinate of a polygon this module takes, in pixels.
/// tiny-skia shifts the rows of a path's bounds two bits up in an `i32`:
/// from 2^29 pixels the shift wraps and the reference draws nothing
/// (granskning 0026:4). A display list carries at most 2^24 logical
/// pixels, so this is a scale of eight away, and a polygon beyond it
/// keeps its coverage texture.
const MAX_COORDINATE: f32 = 134_217_728.0;

/// A line edge as tiny-skia walks it: active on the sub-rows
/// `first_y..=last_y`, at `x` (16.16, in quarters of a pixel) on the
/// first and `dx` further on each next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub(crate) x: i32,
    pub(crate) dx: i32,
    pub(crate) first_y: i32,
    pub(crate) last_y: i32,
    /// 1 for an edge that goes down the canvas, -1 for one that goes up.
    pub(crate) winding: i8,
}

impl Edge {
    /// The edge's x on sub-row `sy`, in quarters of a pixel, rounded as
    /// tiny-skia rounds it (`fdot16::round_to_i32`). The shader's
    /// arithmetic: it wraps as GLSL's does.
    fn at(&self, sy: i32) -> i32 {
        self.x
            .wrapping_add(self.dx.wrapping_mul(sy - self.first_y))
            .wrapping_add(0x8000)
            >> 16
    }
}

/// tiny-skia's `LineEdge::new` at the anti-aliased filler's shift.
/// `None` for a line that crosses no sub-row's centre.
fn line_edge(p0: (f32, f32), p1: (f32, f32)) -> Option<Edge> {
    let scale = (1 << (SHIFT + 6)) as f32;
    let mut x0 = (p0.0 * scale) as i32;
    let mut y0 = (p0.1 * scale) as i32;
    let mut x1 = (p1.0 * scale) as i32;
    let mut y1 = (p1.1 * scale) as i32;
    let mut winding = 1;
    if y0 > y1 {
        std::mem::swap(&mut x0, &mut x1);
        std::mem::swap(&mut y0, &mut y1);
        winding = -1;
    }
    let top = (y0 + 32) >> 6;
    let bottom = (y1 + 32) >> 6;
    if top == bottom {
        return None;
    }
    // `fdot6::div`: 16.16 of a quotient of 26.6.
    let (dx, dy) = (x1 - x0, y1 - y0);
    let slope = if i16::try_from(dx).is_ok() {
        (dx << 16) / dy
    } else {
        ((i64::from(dx) << 16) / i64::from(dy)).clamp(i64::from(i32::MIN), i64::from(i32::MAX))
            as i32
    };
    // From `y0` to the centre of the first sub-row.
    let to_centre = (top << 6) + 32 - y0;
    let x = x0 + ((i64::from(slope) * i64::from(to_centre)) >> 16) as i32;
    Some(Edge {
        x: ((x as u32) << 10) as i32,
        dx: slope,
        first_y: top,
        last_y: bottom - 1,
        winding,
    })
}

/// tiny-skia's `line_clipper::clip` with nothing culled to the right:
/// the line from `src[0]` to `src[1]` cut to the rows of the canvas, and
/// what of it lies beside the canvas moved onto its nearest side. Up to
/// three lines, as `points[..n]` joined in order.
fn clip_line(src: [(f32, f32); 2], w: f32, h: f32, points: &mut [(f32, f32); 4]) -> usize {
    const NEARLY_ZERO: f32 = 1.0 / 4096.0;
    let pin = |v: f64, a: f64, b: f64| -> f64 {
        let (lo, hi) = if b < a { (b, a) } else { (a, b) };
        if v < lo {
            lo
        } else if v > hi {
            hi
        } else {
            v
        }
    };
    let at_row = |y: f32| -> f32 {
        let dy = src[1].1 - src[0].1;
        if dy.abs() <= NEARLY_ZERO {
            (src[0].0 + src[1].0) * 0.5
        } else {
            let (x0, y0) = (f64::from(src[0].0), f64::from(src[0].1));
            let (x1, y1) = (f64::from(src[1].0), f64::from(src[1].1));
            pin(x0 + (f64::from(y) - y0) * (x1 - x0) / (y1 - y0), x0, x1) as f32
        }
    };
    let (mut i0, mut i1) = if src[0].1 < src[1].1 { (0, 1) } else { (1, 0) };
    if src[i1].1 <= 0.0 || src[i0].1 >= h {
        return 0;
    }
    let mut tmp = src;
    if src[i0].1 < 0.0 {
        tmp[i0] = (at_row(0.0), 0.0);
    }
    if tmp[i1].1 > h {
        tmp[i1] = (at_row(h), h);
    }
    // Where the cut line meets the column `x`, within its own rows.
    let at_column = |tmp: &[(f32, f32); 2], x: f32| -> f32 {
        let dx = tmp[1].0 - tmp[0].0;
        let y = if dx.abs() <= NEARLY_ZERO {
            (tmp[0].1 + tmp[1].1) * 0.5
        } else {
            let (x0, y0) = (f64::from(tmp[0].0), f64::from(tmp[0].1));
            let (x1, y1) = (f64::from(tmp[1].0), f64::from(tmp[1].1));
            (y0 + (f64::from(x) - x0) * (y1 - y0) / (x1 - x0)) as f32
        };
        let (lo, hi) = if tmp[1].1 < tmp[0].1 {
            (tmp[1].1, tmp[0].1)
        } else {
            (tmp[0].1, tmp[1].1)
        };
        if y < lo {
            lo
        } else if y > hi {
            hi
        } else {
            y
        }
    };
    let mut reverse;
    if src[0].0 < src[1].0 {
        (i0, i1) = (0, 1);
        reverse = false;
    } else {
        (i0, i1) = (1, 0);
        reverse = true;
    }
    let mut result = [(0.0f32, 0.0f32); 4];
    let lines;
    if tmp[i1].0 <= 0.0 {
        result[0] = (0.0, tmp[0].1);
        result[1] = (0.0, tmp[1].1);
        reverse = false;
        lines = 1;
    } else if tmp[i0].0 >= w {
        result[0] = (w, tmp[0].1);
        result[1] = (w, tmp[1].1);
        reverse = false;
        lines = 1;
    } else {
        let mut n = 0;
        if tmp[i0].0 < 0.0 {
            result[n] = (0.0, tmp[i0].1);
            n += 1;
            result[n] = (0.0, at_column(&tmp, 0.0));
        } else {
            result[n] = tmp[i0];
        }
        n += 1;
        if tmp[i1].0 > w {
            result[n] = (w, at_column(&tmp, w));
            n += 1;
            result[n] = (w, tmp[i1].1);
        } else {
            result[n] = tmp[i1];
        }
        lines = n;
    }
    if reverse {
        for i in 0..=lines {
            points[lines - i] = result[i];
        }
    } else {
        points[..=lines].copy_from_slice(&result[..=lines]);
    }
    lines + 1
}

/// The points of a path that is one polygon: `MoveTo`, two or more
/// `LineTo`, and perhaps `Close` last. Anything else is `None`.
pub(crate) fn polygon_points(cmds: &[PathCmd], s: f32, out: &mut Vec<(f32, f32)>) -> bool {
    out.clear();
    let cmds = match cmds.split_last() {
        Some((PathCmd::Close, rest)) => rest,
        _ => cmds,
    };
    let Some((PathCmd::MoveTo(x, y), lines)) = cmds.split_first() else {
        return false;
    };
    if lines.len() < 2 {
        return false;
    }
    // The reference scales the path's points before it fills
    // (`Transform::map_points`: `x * sx + tx` with no translation).
    out.push((x * s + 0.0, y * s + 0.0));
    for c in lines {
        let PathCmd::LineTo(x, y) = *c else {
            return false;
        };
        out.push((x * s + 0.0, y * s + 0.0));
    }
    out.iter().all(|p| p.0.is_finite() && p.1.is_finite())
}

/// The edges of the filled polygon `points` (canvas pixels) on a canvas
/// of `canvas` pixels, as tiny-skia's anti-aliased filler sets them up,
/// appended to `out`: how many. `Some(0)` when the reference draws
/// nothing of the polygon (none of it on the canvas, no width or no
/// height, fewer than two edges that cross a sub-row). `None`, with
/// `out` as it was, when the shader's rule does not hold for the polygon
/// or the reference would not fill it this way; the caller then draws it
/// from a coverage texture.
pub(crate) fn polygon_edges(
    points: &[(f32, f32)],
    canvas: (u32, u32),
    out: &mut Vec<Edge>,
) -> Option<usize> {
    let (w, h) = canvas;
    if points.len() < 3 || w == 0 || h == 0 || w > MAX_SIDE || h > MAX_SIDE {
        return None;
    }
    let mut b = (points[0].0, points[0].1, points[0].0, points[0].1);
    for p in points {
        // Not finite, or further out than the reference's own
        // arithmetic holds: not this module's.
        if !(p.0.abs() <= MAX_COORDINATE && p.1.abs() <= MAX_COORDINATE) {
            return None;
        }
        b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
    }
    if !(b.2 - b.0).is_finite() || !(b.3 - b.1).is_finite() {
        return None;
    }
    // A path with no width or no height is not filled at all.
    const NEARLY_ZERO: f32 = 1.0 / 4096.0;
    if b.2 - b.0 <= NEARLY_ZERO || b.3 - b.1 <= NEARLY_ZERO {
        return Some(0);
    }
    // The bounds in whole pixels, as `Rect::round_out` gives them
    // (saturating), and what of them is on the canvas.
    let left = b.0.floor() as i32;
    let top = b.1.floor() as i32;
    let right = (b.2.ceil() as i32).max(left.saturating_add(1));
    let bottom = (b.3.ceil() as i32).max(top.saturating_add(1));
    let (wi, hi) = (w as i32, h as i32);
    let sect = (left.max(0), top.max(0), right.min(wi), bottom.min(hi));
    if sect.0 >= sect.2 || sect.1 >= sect.3 {
        return Some(0);
    }
    let contained = left >= 0 && top >= 0 && right <= wi && bottom <= hi;
    let from = out.len();
    let push = |out: &mut Vec<Edge>, p0: (f32, f32), p1: (f32, f32)| {
        if let Some(e) = line_edge(p0, p1) {
            out.push(e);
        }
    };
    for i in 0..points.len() {
        let (p0, p1) = (points[i], points[(i + 1) % points.len()]);
        if contained {
            push(out, p0, p1);
        } else {
            let mut cut = [(0.0f32, 0.0f32); 4];
            let n = clip_line([p0, p1], w as f32, h as f32, &mut cut);
            for k in 1..n {
                push(out, cut[k - 1], cut[k]);
            }
        }
    }
    let n = out.len() - from;
    // With fewer than two edges tiny-skia has nothing to walk.
    if n < 2 {
        out.truncate(from);
        return Some(0);
    }
    if rule_holds(&out[from..], sect) {
        Some(n)
    } else {
        out.truncate(from);
        None
    }
}

/// Whether the shader's rule holds for `edges`: few enough, all within
/// the rows and columns `sect` of the canvas the reference walks, and on
/// every sub-row either none active or two of opposite winding.
fn rule_holds(edges: &[Edge], sect: (i32, i32, i32, i32)) -> bool {
    if edges.len() > MAX_EDGES {
        return false;
    }
    let (x_lo, x_hi) = (sect.0 << SHIFT, sect.2 << SHIFT);
    let (y_lo, y_hi) = (sect.1 << SHIFT, sect.3 << SHIFT);
    let mut cuts = [0i32; 2 * MAX_EDGES];
    for (i, e) in edges.iter().enumerate() {
        if e.first_y < y_lo || e.last_y >= y_hi || e.last_y < e.first_y {
            return false;
        }
        // The edge's x is linear in the sub-row: its ends bound it.
        for sy in [e.first_y, e.last_y] {
            let exact = i64::from(e.x) + i64::from(e.dx) * i64::from(sy - e.first_y);
            if i32::try_from(exact + 0x8000).is_err() {
                return false;
            }
            let x = e.at(sy);
            if x < x_lo || x > x_hi {
                return false;
            }
        }
        cuts[2 * i] = e.first_y;
        cuts[2 * i + 1] = e.last_y + 1;
    }
    let cuts = &mut cuts[..2 * edges.len()];
    cuts.sort_unstable();
    for pair in cuts.windows(2) {
        if pair[0] == pair[1] {
            continue;
        }
        // The same edges are active on every sub-row from one cut to
        // the next.
        let sy = pair[0];
        let (mut active, mut winding) = (0, 0);
        for e in edges {
            if e.first_y <= sy && sy <= e.last_y {
                active += 1;
                winding += i32::from(e.winding);
            }
        }
        if !(active == 0 || (active == 2 && winding == 0)) {
            return false;
        }
    }
    true
}

/// The coverage of pixel (`px`, `py`) by the polygon of `edges`, 0 to
/// 255, as tiny-skia's anti-aliased filler leaves it: the arithmetic of
/// `SuperBlitter::blit_h` for the one span of each of the pixel row's
/// sub-rows. The fragment shader in `gl.rs` is this function.
pub(crate) fn coverage(edges: &[Edge], px: i32, py: i32) -> u8 {
    let mut alpha = 0;
    for k in 0..SCALE {
        let sy = py * SCALE + k;
        let (mut start, mut stop) = (i32::MAX, i32::MIN);
        for e in edges {
            if e.first_y <= sy && sy <= e.last_y {
                let x = e.at(sy);
                start = start.min(x);
                stop = stop.max(x);
            }
        }
        if stop <= start {
            continue;
        }
        // A whole pixel of a sub-row is 64, of the last 63: 255 in all.
        let whole = (1 << (8 - SHIFT)) - (((sy & MASK) + 1) >> SHIFT);
        let (fb, fe) = (start & MASK, stop & MASK);
        let (first, last) = (start >> SHIFT, stop >> SHIFT);
        let part = |steps: i32| steps << (8 - 2 * SHIFT);
        alpha += if first == last {
            if px == first {
                part(fe - fb)
            } else {
                0
            }
        } else if px == first {
            if fb == 0 {
                whole
            } else {
                part(SCALE - fb)
            }
        } else if px > first && px < last {
            whole
        } else if px == last {
            part(fe)
        } else {
            0
        };
    }
    alpha.clamp(0, 255) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::{FillRule, Mask, PathBuilder, Transform};

    /// A small deterministic generator (xorshift64*).
    struct Gen(u64);

    impl Gen {
        fn next(&mut self) -> u64 {
            self.0 ^= self.0 >> 12;
            self.0 ^= self.0 << 25;
            self.0 ^= self.0 >> 27;
            self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
        }

        fn unit(&mut self) -> f32 {
            (self.next() >> 40) as f32 / (1u64 << 24) as f32
        }

        fn between(&mut self, lo: f32, hi: f32) -> f32 {
            lo + (hi - lo) * self.unit()
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    /// The reference's coverage of the polygon on a canvas of `w` × `h`:
    /// tiny-skia's anti-aliased fill of the same points, as
    /// `Pixmap::fill_path` and `Mask::fill_path` both do it.
    fn reference(points: &[(f32, f32)], w: u32, h: u32) -> Vec<u8> {
        let mut mask = Mask::new(w, h).unwrap();
        let mut pb = PathBuilder::new();
        pb.move_to(points[0].0, points[0].1);
        for p in &points[1..] {
            pb.line_to(p.0, p.1);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
        }
        mask.data().to_vec()
    }

    /// Compare [`coverage`] with the reference over the whole canvas.
    /// `Ok(Some(n))` when the polygon was taken with `n` edges and every
    /// pixel is the same (with no edges: the reference drew nothing),
    /// `Ok(None)` when it was refused.
    fn same(points: &[(f32, f32)], w: u32, h: u32) -> Result<Option<usize>, String> {
        let before = Edge {
            x: 7,
            dx: 7,
            first_y: 7,
            last_y: 7,
            winding: 1,
        };
        let mut edges = vec![before];
        let taken = polygon_edges(points, (w, h), &mut edges);
        if edges[0] != before || edges.len() != 1 + taken.unwrap_or(0) {
            return Err(format!(
                "{taken:?}, and {} edges after the one there was",
                edges.len() - 1
            ));
        }
        let Some(n) = taken else {
            return Ok(None);
        };
        let edges = &edges[1..];
        let want = reference(points, w, h);
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                let got = coverage(edges, x, y);
                let r = want[(y * w as i32 + x) as usize];
                if got != r {
                    return Err(format!(
                        "pixel ({x}, {y}): {got}, the reference has {r}; {points:?} on {w}x{h}, edges {edges:?}"
                    ));
                }
            }
        }
        Ok(Some(n))
    }

    /// A convex polygon: points on an ellipse in order of angle.
    fn convex(g: &mut Gen, cx: f32, cy: f32, rx: f32, ry: f32, n: usize) -> Vec<(f32, f32)> {
        let mut angles: Vec<f32> = (0..n)
            .map(|_| g.between(0.0, std::f32::consts::TAU))
            .collect();
        angles.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if g.below(2) == 0 {
            angles.reverse();
        }
        angles
            .iter()
            .map(|a| (cx + rx * a.cos(), cy + ry * a.sin()))
            .collect()
    }

    /// Convex polygons wholly on the canvas: every one is taken, and
    /// every pixel is the reference's byte.
    #[test]
    fn convex_polygons_on_the_canvas_are_the_references_bytes() {
        let _serial = crate::tests::serial();
        let mut g = Gen(0x9E37_79B9_7F4A_7C15);
        let (w, h) = (96, 80);
        for case in 0..4000 {
            let n = 3 + g.below(6) as usize;
            let (rx, ry) = (g.between(0.3, 44.0), g.between(0.3, 36.0));
            let cx = g.between(rx + 0.5, w as f32 - rx - 0.5);
            let cy = g.between(ry + 0.5, h as f32 - ry - 0.5);
            let mut points = convex(&mut g, cx, cy, rx, ry, n);
            // Every other case on quarter pixels, where sub-rows and
            // steps fall on the points themselves.
            if case % 2 == 1 {
                for p in &mut points {
                    *p = ((p.0 * 4.0).round() / 4.0, (p.1 * 4.0).round() / 4.0);
                }
            }
            // Every one is the shader's, with all its edges but those
            // that cross no sub-row.
            match same(&points, w, h) {
                Ok(Some(n)) if n <= points.len() => {}
                Ok(other) => panic!("case {case}: {other:?} for {points:?}"),
                Err(e) => panic!("case {case}: {e}"),
            }
        }
    }

    /// Convex polygons that reach outside the canvas, on any side and on
    /// several: the reference clips their lines, and so does this. None
    /// is refused, and one with nothing on the canvas has no edges.
    #[test]
    fn convex_polygons_across_the_canvas_edge_are_the_references_bytes() {
        let _serial = crate::tests::serial();
        let mut g = Gen(0xD1B5_4A32_D192_ED03);
        let (w, h) = (72, 60);
        let (mut drawn, mut nothing) = (0, 0);
        for case in 0..4000 {
            // Five lines at most: clipped they are fifteen edges.
            let n = 3 + g.below(3) as usize;
            let (rx, ry) = (g.between(2.0, 120.0), g.between(2.0, 100.0));
            let cx = g.between(-40.0, w as f32 + 40.0);
            let cy = g.between(-40.0, h as f32 + 40.0);
            let mut points = convex(&mut g, cx, cy, rx, ry, n);
            if case % 3 == 1 {
                for p in &mut points {
                    *p = (p.0.round(), p.1.round());
                }
            }
            match same(&points, w, h) {
                Ok(Some(0)) => nothing += 1,
                Ok(Some(_)) => drawn += 1,
                Ok(None) => panic!("case {case} refused: {points:?}"),
                Err(e) => panic!("case {case}: {e}"),
            }
        }
        assert!(
            drawn > 2500 && nothing > 500,
            "{drawn} drawn, {nothing} nothing"
        );
    }

    /// Any polygon at all, convex or not, crossing itself or not: taken
    /// only when the rule holds, and then the reference's bytes.
    #[test]
    fn any_polygon_is_refused_or_the_references_bytes() {
        let _serial = crate::tests::serial();
        let mut g = Gen(0x94D0_49BB_1331_11EB);
        let (w, h) = (64, 48);
        let (mut taken, mut refused) = (0, 0);
        for case in 0..6000 {
            let n = 3 + g.below(5) as usize;
            let reach = if case % 2 == 0 { 0.0 } else { 30.0 };
            let points: Vec<(f32, f32)> = (0..n)
                .map(|_| {
                    (
                        g.between(-reach, w as f32 + reach),
                        g.between(-reach, h as f32 + reach),
                    )
                })
                .collect();
            match same(&points, w, h) {
                Ok(Some(_)) => taken += 1,
                Ok(None) => refused += 1,
                Err(e) => panic!("case {case}: {e}"),
            }
        }
        // Every triangle is convex, so a good share is taken.
        assert!(
            taken > 1500 && refused > 500,
            "{taken} taken, {refused} refused"
        );
    }

    /// The shapes a page draws most: rectangles on and off whole pixels,
    /// slivers thinner than a pixel, and polygons far larger than the
    /// canvas.
    #[test]
    fn rectangles_slivers_and_giants_are_the_references_bytes() {
        let _serial = crate::tests::serial();
        let mut g = Gen(0x2545_F491_4F6C_DD1D);
        let (w, h) = (80, 64);
        for case in 0..1500 {
            let points = match case % 5 {
                // A rectangle on whole pixels, perhaps past the canvas.
                0 => {
                    let (x0, y0) = (
                        g.between(-20.0, 70.0).round(),
                        g.between(-20.0, 50.0).round(),
                    );
                    let (x1, y1) = (
                        x0 + g.between(1.0, 60.0).round(),
                        y0 + g.between(1.0, 60.0).round(),
                    );
                    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                }
                // A rectangle anywhere.
                1 => {
                    let (x0, y0) = (g.between(-20.0, 70.0), g.between(-20.0, 50.0));
                    let (x1, y1) = (x0 + g.between(0.01, 60.0), y0 + g.between(0.01, 60.0));
                    vec![(x0, y0), (x0, y1), (x1, y1), (x1, y0)]
                }
                // A sliver.
                2 => {
                    let a = (g.between(0.0, 80.0), g.between(0.0, 64.0));
                    let b = (g.between(0.0, 80.0), g.between(0.0, 64.0));
                    let t = g.between(0.01, 0.9);
                    vec![a, b, (b.0 + t, b.1 + t), (a.0 + t, a.1 + t)]
                }
                // A giant: the canvas is a speck inside or beside it.
                3 => {
                    let big = g.between(1.0e3, 2.0e6);
                    let (cx, cy) = (g.between(-big, big), g.between(-big, big));
                    vec![
                        (cx - big, cy - big * 0.7),
                        (cx + big * 0.9, cy - big),
                        (cx + big, cy + big * 0.8),
                        (cx - big * 0.6, cy + big),
                    ]
                }
                // A triangle with a point on the canvas's own corner.
                _ => vec![
                    (0.0, 0.0),
                    (g.between(1.0, 200.0), g.between(-50.0, 200.0)),
                    (g.between(-50.0, 200.0), g.between(1.0, 200.0)),
                ],
            };
            if let Err(e) = same(&points, w, h) {
                panic!("case {case}: {e}");
            }
        }
    }

    /// The points handed to [`polygon_edges`] are the reference's own:
    /// it scales a path's points before it fills, and `polygon_points`
    /// scales the same way, bit for bit.
    #[test]
    fn the_points_are_scaled_as_the_reference_scales_them() {
        let mut g = Gen(0xBF58_476D_1CE4_E5B9);
        let mut out = Vec::new();
        for _ in 0..2000 {
            let s = [1.0, 1.25, 1.5, 1.75, 2.0, 3.0, 1.1][g.below(7) as usize];
            let pts: Vec<(f32, f32)> = (0..4)
                .map(|_| (g.between(-500.0, 3000.0), g.between(-500.0, 3000.0)))
                .collect();
            let mut cmds = vec![PathCmd::MoveTo(pts[0].0, pts[0].1)];
            cmds.extend(pts[1..].iter().map(|p| PathCmd::LineTo(p.0, p.1)));
            cmds.push(PathCmd::Close);
            assert!(polygon_points(&cmds, s, &mut out));
            let mut pb = PathBuilder::new();
            pb.move_to(pts[0].0, pts[0].1);
            for p in &pts[1..] {
                pb.line_to(p.0, p.1);
            }
            pb.close();
            let path = pb
                .finish()
                .unwrap()
                .transform(Transform::from_scale(s, s))
                .unwrap();
            let theirs: Vec<(u32, u32)> = path
                .points()
                .iter()
                .map(|p| (p.x.to_bits(), p.y.to_bits()))
                .collect();
            let ours: Vec<(u32, u32)> =
                out.iter().map(|p| (p.0.to_bits(), p.1.to_bits())).collect();
            assert_eq!(ours, theirs, "scale {s}");
        }
    }

    /// What is a polygon and what is not.
    #[test]
    fn only_one_contour_of_lines_is_a_polygon() {
        use PathCmd::{Close, LineTo, MoveTo, QuadTo};
        let mut out = vec![(9.0, 9.0)];
        let tri = [MoveTo(1.0, 2.0), LineTo(5.0, 2.0), LineTo(3.0, 6.0)];
        assert!(polygon_points(&tri, 2.0, &mut out));
        assert_eq!(out, [(2.0, 4.0), (10.0, 4.0), (6.0, 12.0)]);
        let closed = [tri[0], tri[1], tri[2], Close];
        assert!(polygon_points(&closed, 1.0, &mut out));
        assert_eq!(out.len(), 3);
        for not in [
            &[][..],
            &[Close],
            &[MoveTo(1.0, 2.0), LineTo(5.0, 2.0)],
            &[MoveTo(1.0, 2.0), LineTo(5.0, 2.0), Close],
            &[LineTo(1.0, 2.0), LineTo(5.0, 2.0), LineTo(3.0, 6.0)],
            &[tri[0], tri[1], tri[2], Close, Close],
            &[tri[0], tri[1], tri[2], Close, MoveTo(0.0, 0.0)],
            &[tri[0], tri[1], MoveTo(0.0, 0.0), tri[2]],
            &[
                tri[0],
                tri[1],
                QuadTo {
                    ctrl: (4.0, 4.0),
                    to: (3.0, 6.0),
                },
            ],
            &[tri[0], tri[1], LineTo(f32::NAN, 6.0)],
            &[tri[0], tri[1], LineTo(f32::INFINITY, 6.0)],
        ] {
            assert!(!polygon_points(not, 1.0, &mut out), "{not:?}");
        }
    }

    /// A canvas tiny-skia does not fill in one piece is not taken, nor a
    /// polygon with more edges than the shader walks.
    #[test]
    fn what_the_shader_cannot_walk_is_refused() {
        let tri = [(1.0, 1.0), (30.0, 2.0), (12.0, 28.0)];
        let mut edges = Vec::new();
        assert_eq!(polygon_edges(&tri, (40, 40), &mut edges), Some(3));
        assert_eq!(edges.len(), 3);
        for canvas in [(0, 40), (40, 0), (8192, 40), (40, 8192)] {
            assert_eq!(polygon_edges(&tri, canvas, &mut edges), None, "{canvas:?}");
        }
        assert_eq!(polygon_edges(&tri, (8191, 8191), &mut edges), Some(3));
        // Two points are a line, not a polygon.
        assert_eq!(polygon_edges(&tri[..2], (40, 40), &mut edges), None);
        assert_eq!(edges.len(), 6);
        // A convex polygon of twenty sides.
        let many: Vec<(f32, f32)> = (0..20)
            .map(|i| {
                let a = i as f32 / 20.0 * std::f32::consts::TAU;
                (50.0 + 40.0 * a.cos(), 50.0 + 40.0 * a.sin())
            })
            .collect();
        let before = edges.len();
        assert_eq!(polygon_edges(&many, (100, 100), &mut edges), None);
        assert_eq!(edges.len(), before);
        assert_eq!(same(&many, 100, 100), Ok(None));
        // And of sixteen: taken.
        let sixteen: Vec<(f32, f32)> = (0..16)
            .map(|i| {
                let a = (i as f32 + 0.3) / 16.0 * std::f32::consts::TAU;
                (50.0 + 40.0 * a.cos(), 50.0 + 43.0 * a.sin())
            })
            .collect();
        assert_eq!(same(&sixteen, 100, 100), Ok(Some(16)));
        // And of seventeen: not.
        let seventeen: Vec<(f32, f32)> = (0..17)
            .map(|i| {
                let a = (i as f32 + 0.3) / 17.0 * std::f32::consts::TAU;
                (50.0 + 40.0 * a.cos(), 50.0 + 43.0 * a.sin())
            })
            .collect();
        assert_eq!(same(&seventeen, 100, 100), Ok(None));
        assert_eq!(MAX_EDGES, 16);
    }

    /// Edges so flat that their slope does not fit the 16.16 number
    /// tiny-skia keeps it in and is clamped (`fdot16::div`): a line that
    /// crosses one sub-row's centre within a few 1/256 of a pixel while
    /// it runs hundreds of pixels across (granskning 0026:5).
    #[test]
    fn edges_too_flat_for_their_slope_are_the_references_bytes() {
        let _serial = crate::tests::serial();
        let mut g = Gen(0x4847_0026_0008_4242);
        let (mut clamped, mut taken) = (0, 0);
        for case in 0..3000 {
            let (w, h) = [(600u32, 6u32), (2000, 5), (300, 3), (1024, 2)][case % 4];
            let (wf, hf) = (w as f32, h as f32);
            let centre =
                g.below(u64::from(h)) as f32 + [0.125f32, 0.375, 0.625, 0.875][case / 4 % 4];
            let near = |g: &mut Gen| {
                [
                    0.0f32,
                    1.0 / 256.0,
                    2.0 / 256.0,
                    3.0 / 256.0,
                    1.0 / 512.0,
                    5.0 / 256.0,
                ][g.below(6) as usize]
            };
            let a = (g.between(-0.2 * wf, 1.2 * wf), centre - near(&mut g));
            let b = (g.between(-0.2 * wf, 1.2 * wf), centre + near(&mut g));
            let side = if g.below(2) == 0 { -1.0 } else { 1.0 };
            let c = (
                g.between(-0.2 * wf, 1.2 * wf),
                centre + side * g.between(0.2, hf),
            );
            let points = [a, b, c];
            let mut edges = Vec::new();
            let n = polygon_edges(&points, (w, h), &mut edges);
            if edges.iter().any(|e| e.dx == i32::MAX || e.dx == i32::MIN) {
                clamped += 1;
                taken += usize::from(n.is_some_and(|n| n > 0));
            }
            match same(&points, w, h) {
                // A triangle is convex: never refused.
                Ok(Some(_)) => {}
                Ok(None) => panic!("case {case} refused: {points:?} on {w}x{h}"),
                Err(e) => panic!("case {case}: {e}"),
            }
        }
        assert!(
            clamped > 50 && taken > 50,
            "{clamped} with a clamped slope, {taken} taken"
        );
    }

    /// The whole chain: a display list of one black polygon on the white
    /// canvas, drawn by the reference at a scale. Every pixel is 255 less
    /// the coverage this module computes from the same list: what the
    /// shader fills with is what `vy_render::render` fills with, not
    /// only what tiny-skia's mask holds (granskning 0026).
    #[test]
    fn the_reference_renderer_draws_the_models_coverage() {
        use vy_dl::DisplayList;
        let _serial = crate::tests::serial();
        let mut g = Gen(0x6000_0026_0007_7777);
        let mut text = crate::TextEngine::new();
        let images = crate::ImageCache::empty(0);
        let (mut drawn, mut points, mut edges) = (0, Vec::new(), Vec::new());
        for case in 0..600 {
            let (w, h) = [(48u32, 40u32), (33, 57), (96, 24)][case % 3];
            let scale = [1.0f32, 1.25, 1.5, 2.0, 3.0, 0.75][case / 3 % 6];
            let (lw, lh) = (w as f32 / scale, h as f32 / scale);
            let n = 3 + g.below(4) as usize;
            let reach = if case % 2 == 0 { 0.0 } else { 0.6 };
            let (rx, ry) = (g.between(0.5, lw * 0.8), g.between(0.5, lh * 0.8));
            let logical = convex(
                &mut g,
                g_between(lw, reach, case as u64),
                g_between(lh, reach, case as u64 + 7),
                rx,
                ry,
                n,
            );
            let mut cmds = vec![PathCmd::MoveTo(logical[0].0, logical[0].1)];
            cmds.extend(logical[1..].iter().map(|p| PathCmd::LineTo(p.0, p.1)));
            if case % 4 < 2 {
                cmds.push(PathCmd::Close);
            }
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.path(0x0000_00FF, 0.0, &cmds).unwrap();
            dl.end().unwrap();
            let got = crate::render(dl.bytes(), w, h, scale, &mut text, &images).unwrap();
            assert!(polygon_points(&cmds, scale, &mut points));
            edges.clear();
            let taken = polygon_edges(&points, (w, h), &mut edges)
                .unwrap_or_else(|| panic!("case {case} refused: {points:?}"));
            drawn += usize::from(taken > 0);
            for y in 0..h {
                for x in 0..w {
                    let at = ((y * w + x) * 4) as usize;
                    let want = 255 - coverage(&edges, x as i32, y as i32);
                    assert!(
                        got.image.data[at..at + 4] == [want, want, want, 255],
                        "case {case}, pixel ({x}, {y}): {:?}, not {want}; {cmds:?} on {w}x{h}@{scale}",
                        &got.image.data[at..at + 4]
                    );
                }
            }
        }
        assert!(drawn > 400, "{drawn} drawn");
    }

    /// Where a polygon's centre goes along a side of `len`: on it, or up
    /// to `reach` of it outside.
    fn g_between(len: f32, reach: f32, salt: u64) -> f32 {
        let mut g = Gen(0x9E37_79B9_7F4A_7C15 ^ salt.wrapping_mul(0x2545_F491_4F6C_DD1D));
        g.between(-reach * len, (1.0 + reach) * len)
    }

    /// From 2^27 pixels out a polygon is not taken: at 2^29 the
    /// reference's own arithmetic wraps and it draws nothing of a
    /// polygon that covers the canvas (granskning 0026:4).
    #[test]
    fn a_polygon_beyond_the_references_arithmetic_is_refused() {
        let over = |x: f32, y: f32| [(-50.0f32, -5.0f32), (90.0, -5.0), (x, y)];
        // Up to the limit: taken, and the reference's bytes.
        for far in [1.0e6f32, 16_777_216.0, 134_217_728.0] {
            assert!(
                matches!(same(&over(20.0, far), 16, 16), Ok(Some(n)) if n > 0),
                "{far}"
            );
            assert!(
                matches!(same(&over(-far, 30.0), 16, 16), Ok(Some(n)) if n > 0),
                "{far}"
            );
        }
        let mut edges = Vec::new();
        for far in [
            134_217_744.0f32,
            536_870_912.0,
            1.0e9,
            3.0e38,
            f32::INFINITY,
            f32::NAN,
        ] {
            for p in [
                over(20.0, far),
                over(far, 20.0),
                over(20.0, -far),
                over(-far, 20.0),
            ] {
                assert_eq!(polygon_edges(&p, (16, 16), &mut edges), None, "{p:?}");
                assert!(edges.is_empty());
            }
        }
        // What the limit keeps out: at 2^29 the reference draws nothing
        // where the edges say the canvas is covered.
        let wrapped = reference(&over(20.0, 536_870_912.0), 16, 16);
        assert!(wrapped.iter().all(|a| *a == 0));
        assert!(reference(&over(20.0, 134_217_728.0), 16, 16)
            .iter()
            .all(|a| *a == 255));
    }

    /// A polygon the reference draws nothing of has no edges: wholly off
    /// the canvas, without width or height, or with a corner that pokes
    /// in by less than the first sub-row's centre.
    #[test]
    fn what_the_reference_does_not_draw_has_no_edges() {
        for nothing in [
            // Off the canvas on each side.
            vec![(-30.0, 5.0), (-2.0, 9.0), (-12.0, 30.0)],
            vec![(45.0, 5.0), (90.0, 9.0), (60.0, 30.0)],
            vec![(5.0, -30.0), (30.0, -2.5), (12.0, -9.0)],
            vec![(5.0, 41.0), (30.0, 90.0), (12.0, 60.0)],
            // A line, flat and upright, and a point.
            vec![(5.0, 5.0), (30.0, 5.0), (12.0, 5.0)],
            vec![(5.0, 5.0), (5.0, 30.0), (5.0, 12.0)],
            vec![(5.0, 5.0), (5.0, 5.0), (5.0, 5.0)],
            // The lowest corner 0.03 of a pixel onto the first row
            // (what `hopp` sends when a face leaves the top).
            vec![(7.2, -3.7), (3.6, 0.03), (0.03, -3.7), (3.6, -7.4)],
        ] {
            assert_eq!(same(&nothing, 40, 40), Ok(Some(0)), "{nothing:?}");
        }
    }
}
