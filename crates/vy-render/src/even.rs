//! SPEC-L.7.5: the stairs along the edges of a picture in the style of a
//! `TOON`, evened out once its pixels are bytes. Every number is a whole
//! one, so that the shader's answer is the reference's to the byte.

/// How far a pixel looks for the end of the edge it lies on.
const FAR: i64 = 12;
/// The least difference in light that is an edge: about a twentieth of
/// white's.
const LEAST: i64 = 3200;

/// The picture `rgba`, `w` x `h`, with its edges evened.
pub(crate) fn evened(rgba: &mut [u8], w: usize, h: usize) {
    let was = rgba.to_vec();
    let light: Vec<i64> = was
        .chunks_exact(4)
        .map(|p| 77 * i64::from(p[0]) + 150 * i64::from(p[1]) + 29 * i64::from(p[2]))
        .collect();
    let index =
        |x: i64, y: i64| y.clamp(0, h as i64 - 1) as usize * w + x.clamp(0, w as i64 - 1) as usize;
    let at = |x: i64, y: i64| light[index(x, y)];
    for (i, out) in rgba.chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as i64, (i / w) as i64);
        let m = at(x, y);
        let (north, south) = (at(x, y - 1), at(x, y + 1));
        let (west, east) = (at(x - 1, y), at(x + 1, y));
        let high = m.max(north).max(south).max(west).max(east);
        let low = m.min(north).min(south).min(west).min(east);
        if high - low < LEAST.max(high / 8) {
            continue;
        }
        let (nw, ne) = (at(x - 1, y - 1), at(x + 1, y - 1));
        let (sw, se) = (at(x - 1, y + 1), at(x + 1, y + 1));
        let along_rows = (nw + sw - 2 * west).abs()
            + 2 * (north + south - 2 * m).abs()
            + (ne + se - 2 * east).abs();
        let along_columns = (nw + ne - 2 * north).abs()
            + 2 * (west + east - 2 * m).abs()
            + (sw + se - 2 * south).abs();
        let row = along_rows >= along_columns;
        let sides = if row { [north, south] } else { [west, east] };
        let most = sides.map(|q| (q - m).abs()).into_iter().max().unwrap_or(0);
        // So much of the other side, `much` of 2 * `long`: the most that
        // either side gives.
        let (mut much, mut long, mut other) = (0, 1, i);
        for (side, q) in [-1, 1].into_iter().zip(sides) {
            let differs = (q - m).abs();
            if differs == 0 || 2 * differs < most {
                continue;
            }
            let point = |along: i64, across: i64| {
                if row {
                    index(x + along, y + across)
                } else {
                    index(x + across, y + along)
                }
            };
            let at = |along: i64, across: i64| light[point(along, across)];
            // How far it is each way to the first pixel that is not on
            // the edge: one of the two sides ends there, or both.
            let ends = [-1, 1].map(|way| {
                let ended = |k: &i64| {
                    2 * (at(way * k, 0) - m).abs() >= differs
                        || 2 * (at(way * k, side) - q).abs() >= differs
                };
                (1..=FAR).find(ended).unwrap_or(FAR)
            });
            let near = if ends[0] <= ends[1] {
                -ends[0]
            } else {
                ends[1]
            };
            // It is a step only where it is this pixel's side that ends,
            // and goes on a pixel further away from the edge: else it is
            // the other side's step, or a corner, and stays.
            let other_side = |v: i64| (2 * v < m + q) != (m < q);
            if !other_side(at(near, 0))
                || !other_side(at(near, side))
                || other_side(at(near, -side))
            {
                continue;
            }
            // So many pixels lie on the edge, and the light between its
            // ends goes evenly from the one side's to the other's.
            let pixels = ends[0] + ends[1] - 1;
            let part = pixels + 1 - 2 * near.abs();
            if part * long > much * pixels {
                (much, long, other) = (part, pixels, point(0, side));
            }
        }
        if much == 0 {
            continue;
        }
        for (c, out) in out.iter_mut().enumerate().take(3) {
            let own = i64::from(was[4 * i + c]);
            let to = i64::from(was[4 * other + c]);
            *out = (own + ((to - own) * much + long).div_euclid(2 * long)) as u8;
        }
    }
}

/// [`evened`] as a pass over the finished picture, after `gl3d`'s
/// `IMAGE_ROWS`.
#[cfg(feature = "gpu")]
pub(crate) const EVEN: &str = r#"
uniform sampler2D u_src;
uniform ivec2 u_size;
out vec4 f_color;
ivec3 bytes(ivec2 p) {
    return ivec3(at(u_src, p) * 255.0 + 0.5);
}
int light(ivec2 p) {
    ivec3 c = bytes(p);
    return 77 * c.r + 150 * c.g + 29 * c.b;
}
void main() {
    ivec2 p = here(u_size);
    ivec3 own = bytes(p);
    f_color = vec4(vec3(own) / 255.0, 1.0);
    int m = 77 * own.r + 150 * own.g + 29 * own.b;
    int north = light(p + ivec2(0, -1));
    int south = light(p + ivec2(0, 1));
    int west = light(p + ivec2(-1, 0));
    int east = light(p + ivec2(1, 0));
    int high = max(m, max(max(north, south), max(west, east)));
    int low = min(m, min(min(north, south), min(west, east)));
    if (high - low < max(3200, high / 8)) {
        return;
    }
    int nw = light(p + ivec2(-1, -1));
    int ne = light(p + ivec2(1, -1));
    int sw = light(p + ivec2(-1, 1));
    int se = light(p + ivec2(1, 1));
    int along_rows = abs(nw + sw - 2 * west) + 2 * abs(north + south - 2 * m)
        + abs(ne + se - 2 * east);
    int along_columns = abs(nw + ne - 2 * north) + 2 * abs(west + east - 2 * m)
        + abs(sw + se - 2 * south);
    bool row = along_rows >= along_columns;
    ivec2 across = row ? ivec2(0, 1) : ivec2(1, 0);
    ivec2 along = row ? ivec2(1, 0) : ivec2(0, 1);
    ivec2 sides = row ? ivec2(north, south) : ivec2(west, east);
    int most = max(abs(sides.x - m), abs(sides.y - m));
    int much = 0;
    int size = 1;
    ivec2 other = p;
    for (int s = 0; s < 2; s++) {
        int q = s == 0 ? sides.x : sides.y;
        ivec2 to = s == 0 ? -across : across;
        int differs = abs(q - m);
        if (differs == 0 || 2 * differs < most) {
            continue;
        }
        ivec2 far = ivec2(12);
        for (int w = 0; w < 2; w++) {
            ivec2 way = w == 0 ? -along : along;
            for (int k = 1; k <= 12; k++) {
                ivec2 r = p + k * way;
                if (2 * abs(light(r) - m) >= differs || 2 * abs(light(r + to) - q) >= differs) {
                    if (w == 0) {
                        far.x = k;
                    } else {
                        far.y = k;
                    }
                    break;
                }
            }
        }
        ivec2 near = p + (far.x <= far.y ? -far.x : far.y) * along;
        ivec3 there = 2 * ivec3(light(near), light(near + to), light(near - to));
        bvec3 less = lessThan(there, ivec3(m + q));
        if (less.x == (m < q) || less.y == (m < q) || less.z != (m < q)) {
            continue;
        }
        int pixels = far.x + far.y - 1;
        int part = pixels + 1 - 2 * min(far.x, far.y);
        if (part * size > much * pixels) {
            much = part;
            size = pixels;
            other = p + to;
        }
    }
    if (much == 0) {
        return;
    }
    // Rounded down for what is below 0 too, as the reference's.
    ivec3 more = (bytes(other) - own) * much + size;
    ivec3 whole = more / (2 * size);
    whole -= ivec3(lessThan(more, whole * (2 * size)));
    f_color = vec4(vec3(own + whole) / 255.0, 1.0);
}
"#;

#[cfg(test)]
mod tests {
    use super::evened;

    /// `w` x `h` pixels of `f`'s grey.
    fn picture(w: usize, h: usize, f: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        (0..w * h)
            .flat_map(|i| {
                let v = f(i % w, i / w);
                [v, v, v, 255]
            })
            .collect()
    }

    fn grey(rgba: &[u8], w: usize, x: usize, y: usize) -> u8 {
        rgba[4 * (y * w + x)]
    }

    /// Also at its corners: a square is as square as it was.
    #[test]
    fn spec_l_7_5_a_straight_edge_is_as_it_was() {
        for f in [
            (|x, _| if x < 7 { 20 } else { 220 }) as fn(usize, usize) -> u8,
            |_, y| if y < 5 { 220 } else { 20 },
            |_, y| if y == 5 { 20 } else { 220 },
            |x, y| (3 * x + 2 * y) as u8,
            |x, y| {
                if (4..15).contains(&x) && (3..12).contains(&y) {
                    20
                } else {
                    220
                }
            },
            |x, y| {
                if (4..15).contains(&x) && (3..12).contains(&y) {
                    220
                } else {
                    20
                }
            },
        ] {
            let was = picture(24, 16, f);
            let mut got = was.clone();
            evened(&mut got, 24, 16);
            assert!(got == was);
        }
    }

    /// An edge that falls a row every sixth column: each row's last
    /// pixels take on the other side's colour, the nearer the step the
    /// more, and the light along it falls evenly.
    #[test]
    fn spec_l_7_5_a_stair_is_evened() {
        let (w, h) = (36, 16);
        let edge = |x: usize| 5 + x / 6;
        let was = picture(w, h, |x, y| if y < edge(x) { 20 } else { 220 });
        let mut got = was.clone();
        evened(&mut got, w, h);
        // Column by column, how much light there is.
        let sum = |p: &[u8], x: usize| -> i64 { (0..h).map(|y| i64::from(grey(p, w, x, y))).sum() };
        for x in 8..27 {
            let step = sum(&got, x) - sum(&got, x + 1);
            assert!((32..=35).contains(&step), "column {x}: {step}");
        }
        // At the step the two are nearly half of each.
        let (above, below) = (grey(&got, w, 11, 6), grey(&got, w, 12, 6));
        assert!(above < 220 && below > 20, "{above} {below}");
        assert!((i32::from(above) - i32::from(below)).abs() < 60);
        // Away from the edge nothing has changed, and the alpha never.
        assert_eq!(grey(&got, w, 11, 9), 220);
        assert!(got.chunks_exact(4).all(|p| p[3] == 255));
    }

    /// A line one pixel wide is evened both where it falls and where it
    /// rises, and is as dark in all as it was, but for its steps.
    #[test]
    fn spec_l_7_5_a_thin_line_is_evened_both_ways() {
        let (w, h) = (36, 20);
        for up in [false, true] {
            let row = |x: usize| if up { 12 - x / 6 } else { 5 + x / 6 };
            let mut got = picture(w, h, |x, y| if y == row(x) { 20 } else { 220 });
            evened(&mut got, w, h);
            for x in [11usize, 12, 17, 18] {
                let v = grey(&got, w, x, row(x));
                assert!((80..=140).contains(&v), "up {up}, column {x}: {v}");
            }
            for x in [9usize, 14, 15, 20] {
                assert!(grey(&got, w, x, row(x)) < 60, "up {up}, column {x}");
            }
        }
    }

    /// An edge along the columns is evened as one along the rows: a picture
    /// turned over its diagonal gives the same turned.
    #[test]
    fn spec_l_7_5_columns_are_evened_as_rows() {
        let n = 36;
        for f in [
            (|x, y| if y < 5 + x / 6 { 20 } else { 220 }) as fn(usize, usize) -> u8,
            |x, y| if y == 12 - x / 6 { 20 } else { 220 },
            |x, y| if y > 20 - x / 9 { 60 } else { 190 },
        ] {
            let mut rows = picture(n, n, f);
            let mut columns = picture(n, n, |x, y| f(y, x));
            let was = columns.clone();
            evened(&mut rows, n, n);
            evened(&mut columns, n, n);
            assert!(columns != was);
            for (x, y) in (0..n).flat_map(|x| (0..n).map(move |y| (x, y))) {
                assert_eq!(grey(&columns, n, x, y), grey(&rows, n, y, x), "{x} {y}");
            }
        }
    }

    /// A faint edge and one in the dark are no edges, and a pixel outside
    /// is the nearest in the window.
    #[test]
    fn spec_l_7_5_only_what_is_seen_as_an_edge_is_evened() {
        let faint = picture(24, 12, |x, y| if y < 4 + x / 5 { 200 } else { 212 });
        let mut got = faint.clone();
        evened(&mut got, 24, 12);
        assert!(got == faint);
        let corner = picture(1, 1, |_, _| 90);
        let mut got = corner.clone();
        evened(&mut got, 1, 1);
        assert!(got == corner);
    }
}
