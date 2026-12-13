//! Granskning 0087 (PR #42, staden): Arena 18's town, Staden, as the
//! page draws it: the shadows cast only by the faces towards the sun
//! (`models::solids_by`), and the props sculpted in place of their
//! solids (`props`).
//!
//! Written by the reviewer of PR 42, who did not write the code. A test
//! marked `#[ignore = "granskning 0087, fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0087-staden.md`; the
//! others held on it, and hold what the review found to be right.

use crate::models::{self, Grid, Lay};
use crate::props::{self, shape};
use alloc::vec::Vec;
use arena_rules::maps::{look, prop, Map, MAPS};
use std::collections::HashMap;

type V = [f32; 3];
type Tri = [V; 3];

fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: V, b: V, k: f32) -> V {
    [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k]
}

fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(a: V) -> V {
    let l = libm::sqrtf(dot(a, a));
    [a[0] / l, a[1] / l, a[2] / l]
}

/// How far along `d` from `o` the ray meets `t`, if it does further
/// than a centimetre on (Möller and Trumbore).
fn meets(o: V, d: V, t: &Tri) -> Option<f32> {
    let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, e2);
    let det = dot(e1, p);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = sub(o, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e1);
    let v = dot(d, q) / det;
    let at = dot(e2, q) / det;
    ((0.0..=1.0).contains(&u) && v >= 0.0 && u + v <= 1.0 && at > 0.01).then_some(at)
}

/// The way to the sun of `map`'s theme, a unit long, in the page's frame.
fn sun_of(map: &Map) -> V {
    unit(crate::three::sun_of(map.theme))
}

/// Every triangle of a map's looks as the page builds them for its sun
/// (`models::solids_by`): whether it casts (the faces towards the sun)
/// and its normal; kept in squares of a metre of the plane across the
/// sun, by where they are seen from it.
struct Scene {
    sun: V,
    across: [V; 2],
    tris: Vec<(Tri, bool, V)>,
    squares: HashMap<(i32, i32), Vec<u32>>,
}

impl Scene {
    fn of(map: &Map) -> Scene {
        let sun = sun_of(map);
        let a = unit([sun[2], 0.0, -sun[0]]);
        let b = cross(sun, a);
        let mut scene = Scene {
            sun,
            across: [a, b],
            tris: Vec::new(),
            squares: HashMap::new(),
        };
        let grid = Grid::of(map.solids, map.props);
        for l in 0..look::LOOKS as u8 {
            let w = models::look_weights(map.solids, map.props, &grid, l);
            for part in 0..models::LOOK_PARTS as u8 {
                let ms = models::solids_by(
                    map.solids,
                    map.props,
                    &grid,
                    &w,
                    l,
                    part,
                    Lay::World { tile: 2.0 },
                    map.hx,
                    map.hy,
                    crate::three::sun_of(map.theme),
                );
                for (k, m) in ms.iter().enumerate() {
                    for t in m.indices.chunks(3) {
                        let tri: Tri = core::array::from_fn(|c| m.positions[usize::from(t[c])]);
                        let n = m.normals[usize::from(t[0])];
                        scene.add(tri, k == 0, n);
                    }
                }
            }
        }
        scene
    }

    fn key(&self, p: V) -> (i32, i32) {
        (
            libm::floorf(dot(p, self.across[0])) as i32,
            libm::floorf(dot(p, self.across[1])) as i32,
        )
    }

    fn add(&mut self, tri: Tri, casts: bool, n: V) {
        let i = self.tris.len() as u32;
        self.tris.push((tri, casts, n));
        let ks: Vec<(i32, i32)> = tri.iter().map(|&c| self.key(c)).collect();
        let (x0, x1) = (
            ks.iter().map(|k| k.0).min().unwrap(),
            ks.iter().map(|k| k.0).max().unwrap(),
        );
        let (y0, y1) = (
            ks.iter().map(|k| k.1).min().unwrap(),
            ks.iter().map(|k| k.1).max().unwrap(),
        );
        for x in x0..=x1 {
            for y in y0..=y1 {
                self.squares.entry((x, y)).or_default().push(i);
            }
        }
    }

    /// Whether `o` is in the shadow of any face, and of a face that
    /// casts.
    fn shade(&self, o: V) -> (bool, bool) {
        let Some(near) = self.squares.get(&self.key(o)) else {
            return (false, false);
        };
        let (mut any, mut casting) = (false, false);
        for &i in near {
            let (t, casts, _) = &self.tris[i as usize];
            let casts = *casts;
            if !casts && any {
                continue;
            }
            if meets(o, self.sun, t).is_some() {
                any = true;
                casting |= casts;
                if casting {
                    break;
                }
            }
        }
        (any, casting)
    }

    /// Whether light comes to `o` that the faces away from the sun kept
    /// from it before: shaded by some face, by none that casts; and so
    /// a hair's breadth about it, so that no ray only grazes an edge.
    fn leaks(&self, o: V) -> bool {
        let [a, b] = self.across;
        [
            [0.0, 0.0],
            [0.004, 0.0],
            [-0.004, 0.0],
            [0.0, 0.004],
            [0.0, -0.004],
        ]
        .iter()
        .all(|&[u, v]| {
            let (any, casting) = self.shade(add(add(o, a, u), b, v));
            any && !casting
        })
    }

    /// Whether the way from `a` to `b` meets no face.
    fn clear(&self, a: V, b: V) -> bool {
        let d = sub(b, a);
        let len = libm::sqrtf(dot(d, d));
        let d = [d[0] / len, d[1] / len, d[2] / len];
        !self
            .tris
            .iter()
            .any(|(t, _, _)| meets(a, d, t).is_some_and(|at| at < len))
    }
}

/// The faces towards the sun shade all that the faces of the solids
/// shaded before (`models::solids_by`), on every map, wherever the sun
/// can be seen from: on the floor every half metre, and on every face
/// that looks towards the sun every half metre of it (the tops of the
/// height, the roofs, the floors of houses under a window, the walls,
/// the slopes of ramps), three centimetres off it as the client moves
/// a point off its face (SPEC-D.7.5). The author's test
/// (`the_faces_towards_the_sun_cast_every_shadow`) asks only the floor
/// and a metre over it, every metre and a half.
#[test]
fn review_0087_no_light_comes_in_where_a_face_away_from_the_sun_shaded() {
    for map in MAPS.iter() {
        let scene = Scene::of(map);
        let (hx, hy) = (models::metres(map.hx), models::metres(map.hy));
        let mut asked = 0usize;
        let mut odd: Vec<V> = Vec::new();
        let mut ask = |o: V, odd: &mut Vec<V>| {
            asked += 1;
            if scene.leaks(o) {
                odd.push(o);
            }
        };
        // The floor.
        let n = (2.0 * hx / 0.5) as i32;
        let m = (2.0 * hy / 0.5) as i32;
        for i in 0..n {
            for j in 0..m {
                let o = [
                    -hx + i as f32 * 0.5 + 0.2137,
                    0.03,
                    -hy + j as f32 * 0.5 + 0.1913,
                ];
                ask(o, &mut odd);
            }
        }
        // Every face towards the sun.
        for (t, _, nrm) in &scene.tris {
            let nrm = unit(*nrm);
            if dot(nrm, scene.sun) < 0.05 {
                continue;
            }
            let (e1, e2) = (sub(t[1], t[0]), sub(t[2], t[0]));
            let long = libm::sqrtf(
                dot(e1, e1)
                    .max(dot(e2, e2))
                    .max(dot(sub(e2, e1), sub(e2, e1))),
            );
            let k = (long / 0.5).ceil().clamp(1.0, 40.0) as usize;
            for a in 0..k {
                for b in 0..k - a {
                    let (u, v) = ((a as f32 + 0.31) / k as f32, (b as f32 + 0.29) / k as f32);
                    let p = add(add(t[0], e1, u), e2, v);
                    ask(add(p, nrm, 0.03), &mut odd);
                }
            }
        }
        std::eprintln!(
            "{}: {} triangles, {asked} points asked, {} lit through",
            map.name,
            scene.tris.len(),
            odd.len()
        );
        assert!(asked > 10_000, "{}: {asked}", map.name);
        // (The test can tell: were the faces away from the sun the ones
        // that cast, light would come through all over the floor.)
        if map.name == "Staden" {
            let mut flipped = Scene {
                sun: scene.sun,
                across: scene.across,
                tris: scene.tris.clone(),
                squares: scene.squares.clone(),
            };
            for t in &mut flipped.tris {
                t.1 = !t.1;
            }
            let through = (0..n / 4)
                .flat_map(|i| (0..m / 4).map(move |j| (i, j)))
                .filter(|&(i, j)| {
                    flipped.leaks([
                        -hx + i as f32 * 2.0 + 0.2137,
                        0.03,
                        -hy + j as f32 * 2.0 + 0.1913,
                    ])
                })
                .count();
            assert!(through > 100, "{through}");
        }
        // In the rules' frame, metres: x, y and how high.
        let shown: Vec<[f32; 3]> = odd.iter().take(6).map(|o| [o[0], o[2], o[1]]).collect();
        assert!(
            odd.is_empty(),
            "{}: {} of {asked} points lit through, as {shown:?}",
            map.name,
            odd.len()
        );
    }
}

/// The triangles of shape `k` of `res/ting.vyp`, put where `matrix`
/// puts them (`props::places`).
fn shape_tris(k: usize, matrix: Option<&[f32; 12]>) -> Vec<Tri> {
    let b = props::prop_bytes(k);
    let nv = u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize;
    let f = |at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let at: Vec<V> = (0..nv)
        .map(|i| {
            let p = [f(8 + 36 * i), f(12 + 36 * i), f(16 + 36 * i)];
            match matrix {
                None => p,
                Some(m) => [
                    m[0] * p[0] + m[1] * p[1] + m[2] * p[2] + m[3],
                    m[4] * p[0] + m[5] * p[1] + m[6] * p[2] + m[7],
                    m[8] * p[0] + m[9] * p[1] + m[10] * p[2] + m[11],
                ],
            }
        })
        .collect();
    b[8 + 36 * nv..]
        .chunks_exact(6)
        .map(|t| {
            let i = |k: usize| usize::from(u16::from_le_bytes([t[k], t[k + 1]]));
            [at[i(0)], at[i(2)], at[i(4)]]
        })
        .collect()
}

/// The page draws no prop wholly behind the eye (`Three::draw`, "nothing
/// of one wholly behind the eye"), and a prop that is not drawn casts
/// no shadow (SPEC-D.4.1: the shadow map is drawn by the meshes that
/// are). With the sun at the player's back (Staden's is 34 degrees up),
/// a tree's shadow reaches eight metres from it: a player who walks away
/// from the sun past a tree sees its shadow on the street before him go
/// as the tree's middle passes `props::reach` behind the eye. The test
/// stands an eye 1.6 m up, level, its back to the sun, just far enough
/// past each prop that the page leaves it out, in the open (nothing of
/// the looks between the eye and the place), and asks whether a place
/// on the floor in view (more than 2.3 m ahead: the eye sees 37 degrees
/// down) is in the prop's shadow and in no look's.
#[test]
fn review_0087_a_prop_behind_the_eye_still_casts_its_shadow_where_it_is_seen() {
    let map = MAPS.iter().find(|m| m.name == "Staden").unwrap();
    let scene = Scene::of(map);
    let sun = scene.sun;
    let ahead = unit([-sun[0], 0.0, -sun[2]]);
    let ground = map.ground();
    let mut lost = Vec::new();
    let mut at = Vec::new();
    for p in map.props {
        let (mid, r) = props::reach(map, p, sun);
        // The eye: the prop's middle just beyond `r` behind it.
        let foot = add([mid[0], 0.0, mid[2]], ahead, r + 0.05);
        let fz = mid[1]
            - match p.kind {
                prop::TREE => 2.75,
                prop::BUS => 1.6,
                prop::VAN => 1.4,
                prop::CAR => 0.8,
                _ => 0.65,
            };
        let eye = [foot[0], fz + 1.6, foot[2]];
        // (Where a figure can stand: on the ground of the prop.)
        let m = arena_rules::geo::M as f32;
        let q = ((foot[0] * m) as i32, (foot[2] * m) as i32);
        let z = (fz * m) as i32;
        if !ground.fits(q, z, arena_rules::geo::STAND) || ground.support(q, z) != z.max(0) {
            continue;
        }
        // Still left out by the page: its middle more than `r` behind.
        assert!(dot(sub(mid, eye), ahead) < -r);
        props::places(map, p, &mut at);
        let mut tris = Vec::new();
        for &(k, _) in props::shapes_of(p) {
            for mx in &at {
                tris.extend(shape_tris(k, Some(mx)));
            }
        }
        let mut far = 0.0f32;
        for step in 0..60 {
            let d = 2.4 + 0.1 * step as f32;
            let o = add([eye[0], fz + 0.03, eye[2]], ahead, d);
            let shaded = tris.iter().any(|t| meets(o, sun, t).is_some());
            if shaded && !scene.shade(o).0 && scene.clear(eye, o) {
                far = d;
            }
        }
        if far > 0.0 {
            lost.push((p.kind, [mid[0], mid[2]], far));
        }
    }
    assert!(
        lost.is_empty(),
        "{} props left out while their shadow is seen up to this far ahead (kind, where, m): {:?}",
        lost.len(),
        &lost[..lost.len().min(6)]
    );
}

/// The top of shape `k` (in its own frame) over (`x`, `z`): where a line
/// straight down first meets it, if it does.
fn top_of(tris: &[Tri], x: f32, z: f32) -> Option<f32> {
    tris.iter()
        .filter_map(|t| meets([x, 5.0, z], [0.0, -1.0, 0.0], t))
        .reduce(f32::min)
        .map(|at| 5.0 - at)
}

/// A car's solids are a body 4.2 by 1.8 m to 0.9 m up, which a figure
/// jumps onto, and a cabin to 1.4 m (`Free::car`; read from the first
/// car along x of Staden, since the cabin is in two steps); its
/// shape is drawn over them (`make_props.py`: "within a few centimetres
/// of it where a figure touches (the body of a car ...)"). The bonnet is
/// sculpted sloping down to the front: a figure standing on the front
/// of a car stands on the rules' 0.9 m in the air over it. And the
/// windscreen is raked: over the bonnet's back the rules' cabin stands
/// to 1.4 m where only air is drawn, and stops a figure and a shot
/// there. Asked a fifth of a metre in from the body's sides and ends,
/// where a figure's feet are.
#[test]
fn review_0087_a_car_s_shape_is_as_high_as_its_solids_where_one_stands_on_it() {
    let tris: Vec<Tri> = [shape::CAR_PAINT, shape::CAR_REST]
        .iter()
        .flat_map(|&k| shape_tris(k, None))
        .collect();
    // The car's solids about its middle, in metres over its ground.
    let map = MAPS.iter().find(|m| m.name == "Staden").unwrap();
    let car = map
        .props
        .iter()
        .find(|p| p.kind == prop::CAR && p.along_x)
        .unwrap();
    let first = usize::from(car.first);
    let of = &map.solids[first..first + usize::from(car.solids)];
    let m = crate::models::metres;
    let mid = (
        m(of.iter().map(|s| s.x0).min().unwrap() + of.iter().map(|s| s.x1).max().unwrap()) / 2.0,
        m(of.iter().map(|s| s.y0).min().unwrap() + of.iter().map(|s| s.y1).max().unwrap()) / 2.0,
        m(of.iter().map(|s| s.z0).min().unwrap()),
    );
    let top = |x: f32, z: f32| {
        of.iter()
            .filter(|s| {
                (m(s.x0) - mid.0..=m(s.x1) - mid.0).contains(&x)
                    && (m(s.y0) - mid.1..=m(s.y1) - mid.1).contains(&z)
            })
            .map(|s| m(s.z1) - mid.2)
            .fold(0.0f32, f32::max)
    };
    let (mut body, mut cabin) = ((0.0f32, [0.0f32; 2]), (0.0f32, [0.0f32; 2]));
    for i in 0..=38 {
        for j in 0..=14 {
            let (x, z) = (-1.9 + 0.1 * i as f32, -0.7 + 0.1 * j as f32);
            let drawn = top_of(&tris, x, z).unwrap_or(0.0);
            let rules = top(x, z);
            let in_cabin = rules > 0.95;
            let gap = rules - drawn;
            let worst = if in_cabin { &mut cabin } else { &mut body };
            if gap > worst.0 {
                *worst = (gap, [x, z]);
            }
        }
    }
    assert!(
        body.0 <= 0.06 && cabin.0 <= 0.06,
        "the rules' body over the drawn one by {:.2} m at {:?}, the cabin by {:.2} m at {:?}",
        body.0,
        body.1,
        cabin.0,
        cabin.1
    );
}

/// The faces of the looks the page leaves out for a prop's solids
/// (`props::hidden`) are none that another solid needs to be closed: a
/// solid that a prop's solid stood against is drawn whole where it
/// stood (`Grid::of` leaves the prop's solids out), so that no hole
/// opens under a car or a tree, on the height either; and no face of
/// the looks is drawn inside a prop's box where its shape would cover
/// it.
#[test]
fn review_0087_no_face_is_left_open_where_a_prop_stood() {
    let map = MAPS.iter().find(|m| m.name == "Staden").unwrap();
    let scene = Scene::of(map);
    for p in map.props {
        let first = usize::from(p.first);
        for s in &map.solids[first..first + usize::from(p.solids)] {
            // Straight down from over the middle of each of the prop's
            // solids, and just beside it: the first face met is a top
            // (the ground of the prop) or the floor.
            let (x, y) = (
                models::metres((s.x0 + s.x1) / 2),
                models::metres((s.y0 + s.y1) / 2),
            );
            let down = [0.0, -1.0, 0.0];
            let o = [x + 0.0123, 20.0, y + 0.0177];
            let first_met = scene
                .tris
                .iter()
                .filter_map(|(t, _, n)| meets(o, down, t).map(|at| (at, *n)))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, n)) = first_met {
                assert!(n[1] > 0.5, "{p:?}: a face {n:?} over its ground");
            }
        }
    }
}
