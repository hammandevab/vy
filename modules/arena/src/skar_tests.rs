//! Skärgården's dress and Fjället's held against the rules (Arena 36 and 37):
//! what is drawn hides whom the rules hide, and nobody else. Looks are drawn from one place where
//! someone may stand to another, as `rules/src/tests31.rs` does, and two
//! answers compared: the rules' own (`shot::clear`), and whether the look goes
//! through any triangle that the page draws.

use crate::skar;
use alloc::vec::Vec;
use arena_rules::geo::{M, STAND};
use arena_rules::maps::{look, Map, MAPS};
use arena_rules::shot::{self, V};
use std::path::{Path, PathBuf};
use vy_place::{Fine, Grown, Pack};
use vy_sdk::m3::RawModel;
use vy_sdk::mock;

type P3 = [f32; 3];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The package's files in the order of its manifest: the first has number 1.
fn files() -> Vec<PathBuf> {
    let draft = repo().join("conformance/manifests/arena.json");
    let text = std::fs::read_to_string(draft).unwrap();
    text.split("\"path\": \"")
        .skip(1)
        .map(|s| {
            repo()
                .join("conformance/manifests")
                .join(s.split('"').next().unwrap())
        })
        .collect()
}

/// The page's raw files, for a test that lets it read them.
pub fn hand_over() {
    static ALL: std::sync::OnceLock<Vec<(i32, Vec<u8>)>> = std::sync::OnceLock::new();
    let all = ALL.get_or_init(|| {
        files()
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                p.extension()
                    .is_some_and(|e| e == "bin" || e == "qoa" || e == "vyt")
            })
            .map(|(k, p)| (k as i32 + 1, std::fs::read(p).unwrap()))
            .collect()
    });
    mock::with(|h| h.files.extend(all.iter().cloned()));
}

/// The maps in their own dress: what each is called, the folder its own files
/// lie in, and the layers of `bygg.bin` nobody sees through (`vy_place`'s
/// `LAYERS`): the thickets, boards, timber, roofs, stone and what is plain; and
/// on the mountain the panes of a cabin that hangs there, and the snow.
struct Dress {
    name: &'static str,
    folder: &'static str,
    solid: &'static [usize],
}

const SEA: Dress = Dress {
    name: "Skärgården",
    folder: "skar",
    solid: &[0, 2, 3, 4, 5, 6],
};
const MOUNTAIN: Dress = Dress {
    name: "Fjället",
    folder: "fjall",
    solid: &[0, 2, 3, 4, 5, 6, 7, 11],
};

impl Dress {
    fn bytes_of(&self, name: &str) -> Vec<u8> {
        // (What it has in common with the other lies there.)
        let all = files();
        let of = |folder: &str| {
            all.iter().find(|p| {
                p.file_name().is_some_and(|n| n == name)
                    && p.parent().is_some_and(|p| p.ends_with(folder))
            })
        };
        // (And some of it is Kullen's.)
        let path = of(self.folder).or_else(|| of("skar")).or_else(|| of("res"));
        std::fs::read(path.unwrap()).unwrap()
    }

    fn map(&self) -> &'static Map {
        let k = (0..MAPS.len())
            .find(|&k| MAPS[k].name == self.name)
            .unwrap();
        assert!(skar::on(k));
        &MAPS[k]
    }
}

fn word(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn number(b: &[u8], at: usize) -> f32 {
    f32::from_bits(word(b, at))
}

fn short(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

/// The triangles of a model as the files have it: corners of sixteen bytes in
/// the box it says.
fn packed(b: &[u8], out: &mut Vec<[P3; 3]>) {
    let (n, k) = (word(b, 0) as usize, word(b, 4) as usize);
    let at = |i: usize| -> P3 {
        [0, 1, 2].map(|c| {
            number(b, 8 + 4 * c)
                + number(b, 20 + 4 * c) * f32::from(short(b, 48 + 16 * i + 2 * c)) / 65_535.0
        })
    };
    let first = 48 + 16 * n;
    for t in 0..k / 3 {
        out.push([0, 1, 2].map(|c| at(usize::from(short(b, first + 6 * t + 2 * c)))));
    }
}

/// And of one as the client has it.
fn whole(b: &[u8], m: &[f32; 12], out: &mut Vec<[P3; 3]>) {
    let (n, k) = (word(b, 0) as usize, word(b, 4) as usize);
    let at = |i: usize| -> P3 {
        let p = [0, 1, 2].map(|c| number(b, 8 + 36 * i + 4 * c));
        [0, 4, 8].map(|r| m[r] * p[0] + m[r + 1] * p[1] + m[r + 2] * p[2] + m[r + 3])
    };
    for t in 0..k / 3 {
        out.push([0, 1, 2].map(|c| at(usize::from(short(b, 8 + 36 * n + 6 * t + 2 * c)))));
    }
}

/// Triangles in squares of half a metre, so that a look tries few of them.
struct Drawn {
    all: Vec<[P3; 3]>,
    squares: Vec<Vec<u32>>,
}

const SIDE: f32 = 0.5;
const ACROSS: usize = 260;

impl Drawn {
    fn new(all: Vec<[P3; 3]>) -> Self {
        let mut squares = alloc::vec![Vec::new(); ACROSS * ACROSS];
        let cell = |v: f32| ((v / SIDE) as i32 + ACROSS as i32 / 2).clamp(0, ACROSS as i32 - 1);
        for (k, t) in all.iter().enumerate() {
            let (lo, hi) = ([0, 2].map(|c| t[0][c].min(t[1][c]).min(t[2][c]) - 0.01), {
                [0, 2].map(|c| t[0][c].max(t[1][c]).max(t[2][c]) + 0.01)
            });
            for z in cell(lo[1] - SIDE)..=cell(hi[1] + SIDE) {
                for x in cell(lo[0] - SIDE)..=cell(hi[0] + SIDE) {
                    squares[z as usize * ACROSS + x as usize].push(k as u32);
                }
            }
        }
        Drawn { all, squares }
    }

    /// Whether the look from `a` to `b` is free, and if not, what stops it
    /// first, as a share of the way.
    fn stops(&self, a: P3, b: P3) -> Option<f32> {
        let d = sub(b, a);
        let steps = (d[0].hypot(d[2]) / (0.5 * SIDE)).ceil().max(1.0) as usize;
        let (mut last, mut first) = (usize::MAX, f32::MAX);
        for k in 0..=steps {
            let s = k as f32 / steps as f32;
            let cell = |v: f32| {
                ((v / SIDE) as i32 + ACROSS as i32 / 2).clamp(0, ACROSS as i32 - 1) as usize
            };
            let c = cell(a[2] + s * d[2]) * ACROSS + cell(a[0] + s * d[0]);
            if c == last {
                continue;
            }
            last = c;
            for &t in &self.squares[c] {
                if let Some(at) = meets(a, d, &self.all[t as usize]) {
                    first = first.min(at);
                }
            }
            if first < s {
                break;
            }
        }
        (first < 1.0).then_some(first)
    }
}

fn sub(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: P3, b: P3) -> P3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: P3, b: P3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Where along `a + s d`, `s` from 0 to 1, triangle `t` is met from either side.
fn meets(a: P3, d: P3, t: &[P3; 3]) -> Option<f32> {
    let (e, f) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let p = cross(d, f);
    let det = dot(e, p);
    if det.abs() < 1e-9 {
        return None;
    }
    let s = sub(a, t[0]);
    let u = dot(s, p) / det;
    let q = cross(s, e);
    let v = dot(d, q) / det;
    let at = dot(f, q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && at > 0.0 && at < 1.0).then_some(at)
}

/// What is solid: the rock, the sea's bottom and what is built.
fn solid(d: &Dress) -> Vec<[P3; 3]> {
    let mut out = Vec::new();
    for (name, layers) in [("mark.bin", &[0, 1, 2, 3, 4][..]), ("bygg.bin", d.solid)] {
        let pack = Pack::new(d.bytes_of(name));
        for (layer, b) in (0..pack.len()).filter_map(|k| pack.get(k)) {
            if layers.contains(&layer) {
                packed(b, &mut out);
            }
        }
    }
    out
}

/// What grows out of it: the shoots that stand before the thickets, as wide as
/// they are at most, and the pines.
fn leafy(d: &Dress) -> Vec<[P3; 3]> {
    let mut out = Vec::new();
    let pack = Pack::new(d.bytes_of("bygg.bin"));
    for (_, b) in (0..pack.len()).filter_map(|k| pack.get(k)) {
        if word(b, 0) != 0xFFFF_0002 {
            continue;
        }
        for s in b[32..32 + 14 * word(b, 4) as usize].chunks_exact(14) {
            let p = [0, 1, 2].map(|c| {
                number(b, 8 + 4 * c) + number(b, 20 + 4 * c) * f32::from(short(s, 2 * c)) / 65_535.0
            });
            let (x, z) = (f32::from(s[6] as i8) / 127.0, f32::from(s[7] as i8) / 127.0);
            let out_ = [x, 1.0 - x.abs() - z.abs(), z];
            // Weed that lies on the water hides nobody.
            if out_[1] > 0.9 {
                continue;
            }
            let high = f32::from(s[9]) / 200.0;
            let turn = core::f32::consts::PI * f32::from(s[8] as i8) / 127.0;
            // A card as wide as it is high, out of the wall as `Shoots` has it; and
            // one that is turned, along the wall.
            let n = (out_[0] * out_[0] + out_[2] * out_[2]).sqrt().max(1e-3);
            let (o, side) = (
                [out_[0] / n, 0.0, out_[2] / n],
                [out_[2] / n, 0.0, -out_[0] / n],
            );
            let at = |a: f32, u: f32| {
                [0, 1, 2].map(|c| {
                    // (Out from the wall, up it or down.)
                    let up = 0.36 * o[c] * turn.cos().abs() + [0.0, 0.9, 0.0][c] * turn.cos();
                    let up = up + side[c] * turn.sin();
                    let across = side[c] * turn.cos() - [0.0, 0.9, 0.0][c] * turn.sin();
                    p[c] + 0.5 * high * a * across + high * u * up
                })
            };
            out.push([at(-1.0, 0.0), at(1.0, 0.0), at(-1.0, 1.0)]);
            out.push([at(1.0, 0.0), at(1.0, 1.0), at(-1.0, 1.0)]);
        }
    }
    // The trees where they stand (`Place::stands`).
    let ground = d.bytes_of("plats.bin");
    let place = trees(&ground);
    let pack = Pack::new(d.bytes_of("trad.bin"));
    let forms: Vec<(usize, Vec<u8>)> = (0..pack.len())
        .filter_map(|k| pack.get(k))
        .map(|(sort, b)| {
            let tree = Grown::read(b).unwrap();
            let mut m: RawModel = tree.room(Fine::Near, vy_place::PARTS);
            tree.wood(&mut m, Fine::Near);
            tree.leaves(&mut m, Fine::Near, None);
            (sort, m.to_bytes())
        })
        .collect();
    for (form, m) in place {
        let of: Vec<&(usize, Vec<u8>)> = forms.iter().filter(|f| f.0 == form / 2).collect();
        whole(&of[form % 2].1, &m, &mut out);
    }
    out
}

/// The trees of `plats.bin`: which, and where.
fn trees(bytes: &[u8]) -> Vec<(usize, [f32; 12])> {
    let ground = ground_of(bytes);
    let at = ground.1;
    let half = ground.0.half();
    let many = word(bytes, at) as usize;
    bytes[at + 4..at + 4 + 16 * many]
        .chunks_exact(16)
        .filter(|b| b[0] == 1)
        .map(|b| {
            let along = |k: usize| f32::from(short(b, k)) * (2.0 * half / 65_535.0) - half;
            let (x, z) = (along(4), along(6));
            let y = ground.0.height([x, z]) + 0.001 * f32::from(i16::from_le_bytes([b[8], b[9]]));
            let (s, c) = (core::f32::consts::TAU * f32::from(b[2]) / 256.0).sin_cos();
            let [a, h, d] = [b[10], b[11], b[12]].map(|v| f32::from(v) / 60.0);
            let m = [c * a, 0.0, s * d, x, 0.0, h, 0.0, y, -s * a, 0.0, c * d, z];
            (usize::from(b[1]), m)
        })
        .collect()
}

fn ground_of(bytes: &[u8]) -> (vy_place::Ground, usize) {
    let g = vy_place::Ground::read(bytes).unwrap();
    let at = g.bytes();
    (g, at)
}

/// Where someone may stand, as `places` in the rules' `tests31` finds them.
fn places(d: &Dress, step: i32) -> Vec<V> {
    let map = d.map();
    // On the mountain they stand on three levels, and in a tower; but nobody on
    // the firs, on a roof, or on what the cable car hangs on.
    let high = if d.name == SEA.name { 3 * M } else { 13 * M };
    let bare: &[u8] = if d.name == SEA.name {
        &[look::FALU, look::ROOF]
    } else {
        &[
            look::FALU,
            look::ROOF,
            look::FIRS,
            look::STEEL,
            look::CABLE,
            look::GONDOLA,
        ]
    };
    let g = map.ground();
    let mut out = Vec::new();
    for i in 0..2 * map.hx / step {
        for j in 0..2 * map.hy / step {
            let p = (-map.hx + step / 2 + i * step, -map.hy + step / 2 + j * step);
            let mut tops: Vec<i32> = Vec::new();
            for z in (0..=high / M).map(|m| m * M) {
                let top = g.support(p, z);
                // (Nor with a foot on its edge, on the mountain.)
                let e = if d.name == SEA.name { 0 } else { M / 2 };
                let wall = map.solids.iter().any(|s| {
                    s.z1 == top
                        && bare.contains(&s.look)
                        && (s.x0 - e..s.x1 + e).contains(&p.0)
                        && (s.y0 - e..s.y1 + e).contains(&p.1)
                });
                if top <= high && !wall && !tops.contains(&top) && g.fits(p, top, STAND) {
                    tops.push(top);
                }
            }
            out.extend(
                tops.iter()
                    .map(|&t| (i64::from(p.0), i64::from(p.1), i64::from(t))),
            );
        }
    }
    out
}

/// A point of the rules as the page has it.
fn seen(v: V) -> P3 {
    [v.0, v.2, v.1].map(|u| u as f32 / M as f32)
}

/// Looks from eye to eye and from eye to chest between places up to sixty
/// metres apart, with `jump` more under the one who looks.
fn looks(d: &Dress, many: usize, jump: i64) -> Vec<(V, V)> {
    let all = places(d, M / 2 + M / 8);
    let mut seed = 20_270_101u64;
    let mut next = |n: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % n
    };
    let mut out = Vec::new();
    while out.len() < many {
        let (a, b) = (all[next(all.len())], all[next(all.len())]);
        let (dx, dy) = ((a.0 - b.0) / i64::from(M), (a.1 - b.1) / i64::from(M));
        // Near ones oftener than far ones, as in play.
        let far = dx * dx + dy * dy;
        if !(1..3_600).contains(&far) || far > 400 && next(4) > 0 {
            continue;
        }
        let up = if next(2) == 0 {
            shot::EYE
        } else {
            i64::from(M) * 9 / 10
        };
        out.push(((a.0, a.1, a.2 + shot::EYE + jump), (b.0, b.1, b.2 + up)));
    }
    out
}

/// The looks whose two answers differ by more than an edge of `slack` metres:
/// none moved so much to a side, up or down has the rules' answer become the
/// drawn one.
fn differ(d: &Dress, drawn: &Drawn, looks: &[(V, V)], slack: f32) -> [Vec<(P3, P3, f32)>; 2] {
    let g = d.map().ground();
    let mut out = [Vec::new(), Vec::new()];
    for &(a, b) in looks {
        let free = shot::clear(&g, a, b);
        let stop = drawn.stops(seen(a), seen(b));
        if free == stop.is_none() {
            continue;
        }
        // (A length of the cable is a box in the rules, as high as the cable rises
        // along it, and has always been drawn as the cable.)
        if stop.is_none() && only_cable(d, a, b) {
            continue;
        }
        let d = [(b.0 - a.0) as f64, (b.1 - a.1) as f64];
        let n = d[0].hypot(d[1]).max(1.0);
        // Each of its ends moved up to so much, one way or the other: a look may pass
        // between two cairns that stand in line and brush them both, and only
        // turned a little is it clear of them.
        let by = f64::from(slack) * f64::from(M);
        let to = |v: V, k: i32, by: f64| {
            let (s, c) = (f64::from(k) * core::f64::consts::TAU / 16.0).sin_cos();
            let side = [-d[1] / n * c * by, d[0] / n * c * by];
            (
                v.0 + side[0] as i64,
                v.1 + side[1] as i64,
                v.2 + (s * by) as i64,
            )
        };
        let edge = (0..16).any(|k| {
            (0..25).any(|m| {
                let [p, q] = [m / 5, m % 5].map(|v| by * (0.5 * f64::from(v) - 1.0));
                shot::clear(&g, to(a, k, p), to(b, k, q)) != free
            })
        });
        if !edge {
            out[usize::from(free)].push((seen(a), seen(b), stop.unwrap_or(-1.0)));
        }
    }
    out
}

/// Whether nothing but the cable car's cable is between `a` and `b`.
fn only_cable(d: &Dress, a: V, b: V) -> bool {
    let way = ((b.0 - a.0) as i32, (b.1 - a.1) as i32, (b.2 - a.2) as i32);
    d.map().solids.iter().all(|s| {
        s.look == look::CABLE
            || shot::ray_box_through(a, way, s).is_none_or(|(i, _)| {
                let p = i.at((0, 0, 0), way);
                let long = |v: (f64, f64, f64)| (v.0 * v.0 + v.1 * v.1 + v.2 * v.2).sqrt();
                let all = long((way.0.into(), way.1.into(), way.2.into()));
                long((p.0 as f64, p.1 as f64, p.2 as f64)) >= all
            })
    })
}

fn show(of: &Dress, what: &str, all: &[(P3, P3, f32)]) {
    std::println!("{what}: {}", all.len());
    for (a, b, s) in all.iter().take(12) {
        let at = [0, 1, 2].map(|c| a[c] + s * (b[c] - a[c]));
        let turned = |p: &P3| (p[0], p[2], p[1]);
        let (o, e): ((f32, f32, f32), (f32, f32, f32)) = (turned(a), turned(b));
        let u = |v: f32| (f64::from(v) * f64::from(M)) as i64;
        let d = (
            u(e.0 - o.0) as i32,
            u(e.1 - o.1) as i32,
            u(e.2 - o.2) as i32,
        );
        let first = of
            .map()
            .solids
            .iter()
            .filter_map(|s| {
                let (i, j) = shot::ray_box_through((u(o.0), u(o.1), u(o.2)), d, s)?;
                let (i, j) = (i.at((0, 0, 0), d), j.at((0, 0, 0), d));
                let len = |v: V| (v.0 as f64).hypot(v.1 as f64) / f64::from(M);
                (len(i) < f64::from(d.0).hypot(f64::from(d.1)) / f64::from(M)).then(|| {
                    let c = |v: i32| f64::from(v) / f64::from(M);
                    std::format!(
                        "look {} x {:.1}..{:.1} z {:.1}..{:.1} up {:.2}..{:.2}, {:.2} m of it",
                        s.look,
                        c(s.x0),
                        c(s.x1),
                        c(s.y0),
                        c(s.y1),
                        c(s.z0),
                        c(s.z1),
                        len(j) - len(i)
                    )
                })
            })
            .collect::<Vec<_>>();
        std::println!("  from {a:.2?} to {b:.2?}, at {at:.2?}: {first:?}");
    }
}

/// What is drawn solid hides whom the rules hide, and nobody they do not, but
/// for twelve centimetres at an edge.
fn hides_whom_the_rules_hide(d: &Dress) {
    let drawn = Drawn::new(solid(d));
    for jump in [0, i64::from(M)] {
        let all = looks(d, 60_000, jump);
        let g = d.map().ground();
        let free = all.iter().filter(|l| shot::clear(&g, l.0, l.1)).count();
        let [open, shut] = differ(d, &drawn, &all, 0.12);
        std::println!("{} looks, {free} free", all.len());
        show(d, "drawn open where the rules are shut", &open);
        show(d, "drawn shut where the rules are open", &shut);
        assert!(free > 2_000);
        assert!(open.is_empty() && shut.is_empty());
    }
}

#[test]
fn what_is_drawn_hides_whom_the_rules_hide() {
    hides_whom_the_rules_hide(&SEA);
}

#[test]
fn what_is_drawn_hides_whom_the_rules_hide_on_the_mountain() {
    hides_whom_the_rules_hide(&MOUNTAIN);
}

/// And what grows, the shoots and the pines, hides nobody the rules show: none
/// of it stands out more than two decimetres from a thicket, or lower than a
/// head in a jump.
fn grows_and_hides_nobody(d: &Dress) {
    let drawn = Drawn::new(leafy(d));
    for jump in [0, i64::from(M)] {
        let [_, shut] = differ(d, &drawn, &looks(d, 60_000, jump), 0.2);
        show(d, "leaves before someone the rules show", &shut);
        assert!(shut.is_empty());
    }
}

#[test]
fn what_grows_hides_nobody() {
    grows_and_hides_nobody(&SEA);
}

#[test]
fn what_grows_hides_nobody_on_the_mountain() {
    grows_and_hides_nobody(&MOUNTAIN);
}

/// What grows on the rock reaches no higher than a shin: nobody lies hidden in
/// it, ducked or not.
#[test]
fn what_grows_on_the_ground_is_low() {
    const SORTS: usize = 11;
    let pack = Pack::new(SEA.bytes_of("orter.bin"));
    let forms = pack.len() / SORTS;
    let high: Vec<f32> = (0..pack.len())
        .filter_map(|k| pack.get(k))
        .map(|(_, b)| number(b, 12) + number(b, 24))
        .collect();
    let b = SEA.bytes_of("vaxter.bin");
    let across = word(&b, 0) as usize;
    let mut most = 0.0f32;
    for p in b[4 + 2 * across * across..].chunks_exact(11) {
        let size = f32::from(p[6]) / 100.0;
        let tall = (0..forms).map(|f| high[usize::from(p[0]) * forms + f]);
        most = most.max(size * tall.fold(0.0, f32::max) + f32::from(p[10]) / 200.0);
    }
    std::println!("{forms} forms of each sort, the highest {most:.2} m");
    assert!(most > 0.05 && most < 0.35, "{most:.2} m");
}
