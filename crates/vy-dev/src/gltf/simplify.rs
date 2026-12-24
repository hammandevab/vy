//! Fewer triangles, for a model seen far off or in a crowd: `vy-dev import
//! --triangles N`.
//!
//! A vertex is moved to a neighbour's place, its triangles with it, and the
//! two between them are gone; first where the surface changes least
//! (Garland and Heckbert's quadric error). A vertex is only ever moved to
//! where another is, so every vertex left is one of the file's, with its
//! own normal, image coordinates, colour and weights: nothing is mixed.
//!
//! What a page needs of the result is held by which moves are allowed: a
//! seam in the image coordinates stays a seam (every copy of the vertex has
//! a copy at the other end to go to) and costs what it moves in the image,
//! so that no triangle reads the image beside its own piece of it; an open
//! edge stays where it is, no triangle turns over, and no two surfaces grow
//! together. Where the
//! joints' weights change, a move costs more, so that an elbow keeps the
//! vertices it bends at.

use std::collections::HashMap;

/// What a model's vertex has that the moves look at.
pub(super) struct Shape<'a> {
    pub(super) positions: &'a [[f32; 3]],
    /// The image coordinates.
    pub(super) uvs: &'a [[f32; 2]],
    /// Four joints and four weights each, or empty.
    pub(super) skin: &'a [[u8; 8]],
    pub(super) indices: &'a [u32],
}

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: V) -> f64 {
    dot(a, a).sqrt()
}

/// The sum of squared distances to planes, each `n · p + d` times its
/// weight: the ten numbers of a symmetric 4 x 4 matrix.
#[derive(Clone, Copy, Default)]
struct Quadric([f64; 10]);

impl Quadric {
    fn plane(n: V, d: f64, weight: f64) -> Self {
        let [a, b, c] = n;
        Quadric(
            [
                a * a,
                a * b,
                a * c,
                a * d,
                b * b,
                b * c,
                b * d,
                c * c,
                c * d,
                d * d,
            ]
            .map(|v| v * weight),
        )
    }

    fn add(&mut self, o: &Quadric) {
        for (a, b) in self.0.iter_mut().zip(o.0) {
            *a += b;
        }
    }

    fn at(&self, p: V) -> f64 {
        let q = &self.0;
        let [x, y, z] = p;
        (q[0] * x * x + q[4] * y * y + q[7] * z * z + q[9])
            + 2.0 * (q[1] * x * y + q[2] * x * z + q[3] * x)
            + 2.0 * (q[5] * y * z + q[6] * y + q[8] * z)
    }
}

/// A move of every copy of the vertex at place `from` to one at `to`.
struct Move {
    cost: f64,
    from: u32,
    to: u32,
    /// Which copy goes to which.
    copies: Vec<(u32, u32)>,
}

/// How much more an open edge, and a seam, resists than the surface.
const OPEN: f64 = 12.0;
const SEAM: f64 = 0.6;
/// How much more a seam's line moved in the image costs than the surface
/// moved as far.
const LINE: f64 = 8.0;
/// How much a whole change of joints costs, in squares of the way moved.
const BEND: f64 = 0.02;
/// A vertex with more triangles round it than this stays where it is, as
/// the middle of a lid does: to try each of its ways past all the others
/// takes sixteen times as long for twice as many.
const FAN: usize = 64;
/// A triangle's normal turns by at most this cosine in a move.
const TURN: f64 = 0.6;

/// The model's state while it is made smaller.
struct Mesh<'a> {
    shape: &'a Shape<'a>,
    /// Each vertex's place: copies along a seam share one.
    place: Vec<u32>,
    at: Vec<V>,
    /// The triangles left, by vertex.
    tris: Vec<[u32; 3]>,
    quadrics: Vec<Quadric>,
}

impl Mesh<'_> {
    fn corners(&self, t: [u32; 3]) -> [u32; 3] {
        t.map(|v| self.place[v as usize])
    }

    /// Each place's triangles.
    fn around(&self) -> Vec<Vec<u32>> {
        let mut out = vec![Vec::new(); self.at.len()];
        for (i, t) in self.tris.iter().enumerate() {
            for p in self.corners(*t) {
                out[p as usize].push(i as u32);
            }
        }
        out
    }

    /// How far apart the weights of two vertices are: 0 the same joints
    /// alike, 2 no joint in common.
    fn apart(&self, a: u32, b: u32) -> f64 {
        let Some((a, b)) = self
            .shape
            .skin
            .get(a as usize)
            .zip(self.shape.skin.get(b as usize))
        else {
            return 0.0;
        };
        let weight = |s: &[u8; 8], joint: u8| -> i32 {
            (0..4)
                .filter(|&k| s[k] == joint)
                .map(|k| i32::from(s[4 + k]))
                .sum()
        };
        let mut joints: Vec<u8> = a[..4].iter().chain(&b[..4]).copied().collect();
        joints.sort_unstable();
        joints.dedup();
        let sum: i32 = joints
            .iter()
            .map(|&j| (weight(a, j) - weight(b, j)).abs())
            .sum();
        f64::from(sum) / 255.0
    }

    /// What it costs the image that copy `a`, on the edge of its piece of
    /// the image, goes to `b`: how far the edge's line moves there, in the
    /// model's own measure, over the surface round `a`. 0 inside a piece.
    fn line(&self, a: u32, b: u32, fan: &[u32]) -> f64 {
        let uv = |v: u32| self.shape.uvs[v as usize].map(f64::from);
        let mut ends: Vec<(u32, u32)> = Vec::new();
        let (mut area, mut flat) = (0.0, 0.0);
        for &t in fan {
            let t = self.tris[t as usize];
            if !t.contains(&a) {
                continue;
            }
            for v in t.into_iter().filter(|&v| v != a) {
                match ends.iter_mut().find(|e| e.0 == v) {
                    Some(e) => e.1 += 1,
                    None => ends.push((v, 1)),
                }
            }
            let [p, q, r] = self.corners(t).map(|k| self.at[k as usize]);
            area += length(cross(sub(q, p), sub(r, p)));
            let [p, q, r] = t.map(uv);
            flat += ((q[0] - p[0]) * (r[1] - p[1]) - (r[0] - p[0]) * (q[1] - p[1])).abs();
        }
        if flat <= 0.0 {
            return 0.0;
        }
        let (p, q) = (uv(a), uv(b));
        ends.iter()
            .filter(|e| e.1 == 1 && e.0 != b)
            .map(|e| {
                // From `a` to the line between its two neighbours on it.
                let x = uv(e.0);
                let (d, w) = ([q[0] - x[0], q[1] - x[1]], [p[0] - x[0], p[1] - x[1]]);
                let l = d[0] * d[0] + d[1] * d[1];
                let k = if l > 0.0 {
                    ((d[0] * w[0] + d[1] * w[1]) / l).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let off = [w[0] - k * d[0], w[1] - k * d[1]];
                0.5 * area * (area / flat) * (off[0] * off[0] + off[1] * off[1])
            })
            .sum()
    }

    /// The move of the vertex at `from` to `to`, when it may be made.
    fn moving(&self, from: u32, to: u32, around: &[Vec<u32>]) -> Option<Move> {
        let fan = &around[from as usize];
        // Which copy goes to which: along the triangles that have both.
        let mut copies: Vec<(u32, u32)> = Vec::new();
        let mut shared = 0;
        for &t in fan {
            let t = self.tris[t as usize];
            let places = self.corners(t);
            let Some(k) = places.iter().position(|&p| p == to) else {
                continue;
            };
            let i = places.iter().position(|&p| p == from)?;
            shared += 1;
            match copies.iter().find(|c| c.0 == t[i]) {
                Some(c) if c.1 != t[k] => return None,
                Some(_) => {}
                None => copies.push((t[i], t[k])),
            }
        }
        // Every copy that stays in a triangle has one to go to; the edges
        // from here and how many triangles each has, for the open ones.
        let mut edges: Vec<(u32, u32)> = Vec::new();
        for &t in fan {
            let t = self.tris[t as usize];
            let places = self.corners(t);
            let i = places.iter().position(|&p| p == from)?;
            if !copies.iter().any(|c| c.0 == t[i]) {
                return None;
            }
            for &p in places.iter().filter(|&&p| p != from) {
                match edges.iter_mut().find(|e| e.0 == p) {
                    Some(e) => e.1 += 1,
                    None => edges.push((p, 1)),
                }
            }
        }
        // More than two triangles at an edge: left as it is. A vertex at an
        // open edge moves only along it.
        if edges.iter().any(|e| e.1 > 2) || shared == 0 {
            return None;
        }
        if edges.iter().any(|e| e.1 == 1) && shared != 1 {
            return None;
        }
        // The two have no neighbour in common but the shared triangles'
        // own: else two surfaces would grow together.
        let mut theirs: Vec<u32> = around[to as usize]
            .iter()
            .flat_map(|&t| self.corners(self.tris[t as usize]))
            .filter(|&p| p != to && p != from)
            .collect();
        theirs.sort_unstable();
        theirs.dedup();
        let common = edges
            .iter()
            .filter(|e| theirs.binary_search(&e.0).is_ok())
            .count();
        if common != shared {
            return None;
        }
        // No triangle that stays turns over, or lies down flat.
        let (p, q) = (self.at[from as usize], self.at[to as usize]);
        for &t in fan {
            let places = self.corners(self.tris[t as usize]);
            if places.contains(&to) {
                continue;
            }
            let [a, b, c] = places.map(|k| self.at[k as usize]);
            let [a2, b2, c2] = places.map(|k| if k == from { q } else { self.at[k as usize] });
            let (n, m) = (cross(sub(b, a), sub(c, a)), cross(sub(b2, a2), sub(c2, a2)));
            if dot(n, m) <= TURN * length(n) * length(m) {
                return None;
            }
        }
        let mut both = self.quadrics[from as usize];
        both.add(&self.quadrics[to as usize]);
        let way = dot(sub(q, p), sub(q, p));
        let bend = copies
            .iter()
            .map(|&(a, b)| self.apart(a, b))
            .fold(0.0, f64::max);
        let line: f64 = copies
            .iter()
            .map(|&(a, b)| LINE * self.line(a, b, fan))
            .sum();
        Some(Move {
            // Among moves that change nothing, as on a flat floor, the
            // short ones first.
            cost: both.at(q).max(0.0) + way * way * (BEND * bend + 1e-9) + line,
            from,
            to,
            copies,
        })
    }

    /// The best moves, each away from the others', at most `most`
    /// triangles' worth; false when there is none.
    fn pass(&mut self, most: usize) -> bool {
        let around = self.around();
        let mut moves = Vec::new();
        for (from, fan) in around.iter().enumerate() {
            if fan.len() > FAN {
                continue;
            }
            let from = from as u32;
            let mut to: Vec<u32> = fan
                .iter()
                .flat_map(|&t| self.corners(self.tris[t as usize]))
                .filter(|&p| p != from)
                .collect();
            to.sort_unstable();
            to.dedup();
            // Each vertex's own best.
            let best = to
                .into_iter()
                .filter_map(|to| self.moving(from, to, &around))
                .min_by(|a, b| a.cost.total_cmp(&b.cost));
            moves.extend(best);
        }
        moves.sort_by(|a, b| a.cost.total_cmp(&b.cost).then(a.from.cmp(&b.from)));
        // Only the cheapest of them in one pass: what is left is counted
        // anew before the dearer ones are taken.
        let take = (moves.len() / 6).max(1);
        let mut touched = vec![false; self.at.len()];
        let mut goes: Vec<u32> = (0..self.place.len() as u32).collect();
        let (mut gone, mut made) = (0, false);
        for m in moves.into_iter().take(take) {
            if gone >= most {
                break;
            }
            let ring = |p: u32| {
                around[p as usize]
                    .iter()
                    .flat_map(|&t| self.corners(self.tris[t as usize]))
            };
            if ring(m.from).chain(ring(m.to)).any(|p| touched[p as usize]) {
                continue;
            }
            let near: Vec<u32> = ring(m.from).chain(ring(m.to)).collect();
            for p in near {
                touched[p as usize] = true;
            }
            gone += around[m.from as usize]
                .iter()
                .filter(|&&t| self.corners(self.tris[t as usize]).contains(&m.to))
                .count();
            let q = self.quadrics[m.from as usize];
            self.quadrics[m.to as usize].add(&q);
            for (a, b) in m.copies {
                goes[a as usize] = b;
            }
            made = true;
        }
        for t in &mut self.tris {
            *t = t.map(|v| goes[v as usize]);
        }
        let place = &self.place;
        self.tris.retain(|t| {
            let [a, b, c] = t.map(|v| place[v as usize]);
            a != b && b != c && a != c
        });
        made
    }
}

/// `shape`'s triangles with at most `target` of them, or as few as the
/// moves allowed can bring them to: indices of the same vertices.
pub(super) fn simplify(shape: &Shape, target: usize) -> Vec<u32> {
    // The places: copies of a vertex at exactly the same point.
    let mut place = Vec::with_capacity(shape.positions.len());
    let mut at: Vec<V> = Vec::new();
    let mut known: HashMap<[u32; 3], u32> = HashMap::new();
    for p in shape.positions {
        // -0 and 0 are the same point.
        let key = p.map(|v| (v + 0.0).to_bits());
        place.push(*known.entry(key).or_insert_with(|| {
            at.push(p.map(f64::from));
            (at.len() - 1) as u32
        }));
    }
    let tris: Vec<[u32; 3]> = shape
        .indices
        .chunks_exact(3)
        .map(|t| [t[0], t[1], t[2]])
        .filter(|t| {
            let [a, b, c] = t.map(|v| place[v as usize]);
            a != b && b != c && a != c
        })
        .collect();
    let mut mesh = Mesh {
        quadrics: vec![Quadric::default(); at.len()],
        shape,
        place,
        at,
        tris,
    };
    // Each triangle's plane at its corners, as heavy as it is large; and at
    // an edge that is open or a seam a plane standing on it, so that it
    // keeps its line.
    let mut edges: HashMap<(u32, u32), Vec<(u32, u32)>> = HashMap::new();
    for t in &mesh.tris {
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (t[i], t[j]);
            let (p, q) = (mesh.place[a as usize], mesh.place[b as usize]);
            let (key, copy) = if p < q {
                ((p, q), (a, b))
            } else {
                ((q, p), (b, a))
            };
            edges.entry(key).or_default().push(copy);
        }
    }
    for t in &mesh.tris {
        let places = t.map(|v| mesh.place[v as usize]);
        let [a, b, c] = places.map(|p| mesh.at[p as usize]);
        let n = cross(sub(b, a), sub(c, a));
        let long = length(n);
        if long <= 0.0 {
            continue;
        }
        let n = n.map(|v| v / long);
        let flat = Quadric::plane(n, -dot(n, a), 0.5 * long);
        for p in places {
            mesh.quadrics[p as usize].add(&flat);
        }
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let (p, q) = (places[i], places[j]);
            let copies = &edges[&(p.min(q), p.max(q))];
            let weight = match copies.as_slice() {
                [_] => OPEN,
                [x, y] if x != y => SEAM,
                _ => continue,
            };
            let (from, to) = (mesh.at[p as usize], mesh.at[q as usize]);
            let way = sub(to, from);
            let side = cross(way, n);
            let l = length(side);
            if l <= 0.0 {
                continue;
            }
            let side = side.map(|v| v / l);
            let stands = Quadric::plane(side, -dot(side, from), weight * dot(way, way));
            for p in [p, q] {
                mesh.quadrics[p as usize].add(&stands);
            }
        }
    }
    while mesh.tris.len() > target {
        if !mesh.pass(mesh.tris.len() - target) {
            break;
        }
    }
    mesh.tris.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball of `n` by `2 n`, its image's edges meeting in a seam: the
    /// first and the last column are copies of each other.
    fn ball(n: u32) -> (Vec<[f32; 3]>, Vec<u32>) {
        let (rows, cols) = (n, 2 * n);
        let mut p = Vec::new();
        for r in 0..=rows {
            for c in 0..=cols {
                let el = std::f32::consts::PI * r as f32 / rows as f32;
                // The last column at the first's angle, to the bit; and the
                // poles one point.
                let az = std::f32::consts::TAU * (c % cols) as f32 / cols as f32;
                let s = if r == 0 || r == rows { 0.0 } else { el.sin() };
                p.push([s * az.cos(), el.cos(), s * az.sin()]);
            }
        }
        let mut ix = Vec::new();
        for r in 0..rows {
            for c in 0..cols {
                let a = r * (cols + 1) + c;
                let b = a + cols + 1;
                ix.extend([a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        (p, ix)
    }

    /// Image coordinates that follow the numbering: a column's and a row's.
    fn uvs(count: usize, cols: u32) -> Vec<[f32; 2]> {
        (0..count as u32)
            .map(|v| [(v % cols) as f32 / 64.0, (v / cols) as f32 / 64.0])
            .collect()
    }

    /// How many triangles each edge between two places has.
    fn edges(p: &[[f32; 3]], ix: &[u32]) -> HashMap<([u32; 3], [u32; 3]), u32> {
        let mut out = HashMap::new();
        for t in ix.chunks_exact(3) {
            for (i, j) in [(0, 1), (1, 2), (2, 0)] {
                let at = |v: u32| p[v as usize].map(|x| (x + 0.0).to_bits());
                let (a, b) = (at(t[i]), at(t[j]));
                *out.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        out
    }

    fn normal(p: &[[f32; 3]], t: &[u32]) -> (V, V) {
        let [a, b, c] = [t[0], t[1], t[2]].map(|v| p[v as usize].map(f64::from));
        (
            cross(sub(b, a), sub(c, a)),
            [0, 1, 2].map(|k| (a[k] + b[k] + c[k]) / 3.0),
        )
    }

    /// A ball becomes a coarser ball: at most as many triangles as asked
    /// for, still closed, near the ball everywhere, all but a hundredth of
    /// it facing out as the ball does, and no triangle facing in. The same file gives the same model.
    #[test]
    fn a_ball_stays_a_ball() {
        let (p, ix) = ball(24);
        let shape = Shape {
            positions: &p,
            uvs: &uvs(p.len(), 49),
            skin: &[],
            indices: &ix,
        };
        let few = simplify(&shape, 400);
        assert!(few.len() / 3 <= 400, "{}", few.len() / 3);
        assert!(few.len() / 3 > 300);
        assert!(edges(&p, &few).values().all(|&n| n == 2), "closed");
        let (mut all, mut askew) = (0.0, 0.0);
        for t in few.chunks_exact(3) {
            let (n, mid) = normal(&p, t);
            assert!(length(mid) > 0.93, "{}", length(mid));
            let outward = dot(n, mid) / (length(n) * length(mid));
            all += length(n);
            if outward.abs() < 0.9 {
                askew += length(n);
            }
        }
        assert!(askew < 0.01 * all, "{askew} of {all}");
        let way = |ix: &[u32]| {
            let (n, mid) = normal(&p, &ix[..3]);
            dot(n, mid) > 0.0
        };
        let first = ix
            .chunks_exact(3)
            .find(|t| length(normal(&p, t).0) > 0.0)
            .unwrap();
        for t in few.chunks_exact(3) {
            assert_eq!(way(t), way(first), "none turned over");
        }
        assert_eq!(few, simplify(&shape, 400));
    }

    /// The seam stays one: no triangle has a vertex of each side of it that
    /// are far apart in the image.
    /// A lid of a thousand triangles round one middle is done at once: the
    /// middle stays, and the rim is made coarser as any other line is.
    #[test]
    fn a_lid_does_not_take_all_day() {
        let n = 1024u32;
        let mut p = vec![[0.0f32; 3]];
        p.extend((0..n).map(|i| {
            let a = std::f32::consts::TAU * i as f32 / n as f32;
            [a.cos(), 0.0, a.sin()]
        }));
        let ix: Vec<u32> = (0..n).flat_map(|i| [0, 1 + (i + 1) % n, 1 + i]).collect();
        let shape = Shape {
            positions: &p,
            uvs: &p.iter().map(|q| [q[0], q[2]]).collect::<Vec<_>>(),
            skin: &[],
            indices: &ix,
        };
        let started = std::time::Instant::now();
        let few = simplify(&shape, 100);
        assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
        assert!(few.len() / 3 <= 100, "{}", few.len() / 3);
        assert!(few.contains(&0), "the middle stays");
    }

    #[test]
    fn a_seam_stays_a_seam() {
        let (p, ix) = ball(16);
        let cols = 33;
        let few = simplify(
            &Shape {
                positions: &p,
                uvs: &uvs(p.len(), cols),
                skin: &[],
                indices: &ix,
            },
            200,
        );
        for t in few.chunks_exact(3) {
            // The poles' copies are at every column.
            let u: Vec<u32> = t
                .iter()
                .filter(|&&v| v / cols != 0 && v / cols != 16)
                .map(|v| v % cols)
                .collect();
            let wide = u.iter().max().unwrap() - u.iter().min().unwrap();
            assert!(wide <= 16, "{t:?}: {wide} columns wide");
        }
    }

    /// A flat sheet needs two triangles; its corners and its size are what
    /// they were.
    #[test]
    fn a_sheet_keeps_its_corners() {
        let n = 12u32;
        let mut p = Vec::new();
        for y in 0..=n {
            for x in 0..=n {
                p.push([x as f32, 0.0, y as f32]);
            }
        }
        let mut ix = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let a = y * (n + 1) + x;
                ix.extend([a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2]);
            }
        }
        let few = simplify(
            &Shape {
                positions: &p,
                uvs: &uvs(p.len(), n + 1),
                skin: &[],
                indices: &ix,
            },
            2,
        );
        let area: f64 = few
            .chunks_exact(3)
            .map(|t| 0.5 * length(normal(&p, t).0))
            .sum();
        assert!((area - 144.0).abs() < 1e-6, "{area}");
        assert!(few.len() / 3 <= 8, "{} triangles", few.len() / 3);
        for corner in [0, n, n * (n + 1), (n + 1) * (n + 1) - 1] {
            assert!(few.contains(&corner), "{corner}");
        }
    }

    /// A round bar bent at its middle: its two halves lose more of their
    /// vertices than the ring they meet at.
    #[test]
    fn a_bend_keeps_its_vertices() {
        let (around, along) = (16u32, 33u32);
        let (mut p, mut skin) = (Vec::new(), Vec::new());
        for y in 0..along {
            for a in 0..around {
                let t = std::f32::consts::TAU * a as f32 / around as f32;
                p.push([t.cos(), 0.25 * y as f32, t.sin()]);
                let w = match y.cmp(&16) {
                    std::cmp::Ordering::Less => 0,
                    std::cmp::Ordering::Equal => 127,
                    std::cmp::Ordering::Greater => 255,
                };
                skin.push([0, 1, 0, 0, 255 - w, w, 0, 0]);
            }
        }
        let mut ix = Vec::new();
        for y in 0..along - 1 {
            for a in 0..around {
                let b = (a + 1) % around;
                let (a, b) = (y * around + a, y * around + b);
                ix.extend([a, a + around, b, b, a + around, b + around]);
            }
        }
        let few = simplify(
            &Shape {
                positions: &p,
                uvs: &uvs(p.len(), around),
                skin: &skin,
                indices: &ix,
            },
            300,
        );
        assert!(few.len() / 3 <= 300);
        let left = |row: u32| {
            let mut v: Vec<u32> = few.iter().copied().filter(|v| v / around == row).collect();
            v.sort_unstable();
            v.dedup();
            v.len()
        };
        let middle = left(16);
        let halves: usize = (4..14).chain(19..29).map(left).sum();
        assert!(
            middle * 20 > halves * 2,
            "{middle} in the middle, {halves} in twenty rows beside it"
        );
    }
}
