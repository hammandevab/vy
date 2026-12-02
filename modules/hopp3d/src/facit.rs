//! The facit's frame as the script assembled it (`tools/koncept3d/modeller.py`,
//! `build`): every draw, its model, matrix and material, in the script's
//! order. Only the tests use it, to pin what the page's models add up to
//! against the facit's numbers.

use alloc::vec::Vec;
use libm::{cos, sin};

use crate::models::*;

/// A platform as the script reads it from the world.
pub struct SlabIn {
    pub kind: u8, // 0 ground, 1 goal, 2 mover, 3 spring
    pub check: bool,
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub keel: f64,
}

pub struct IsleIn {
    pub x: f64,
    pub top: f64,
    pub z: f64,
    pub w: f64,
    pub d: f64,
    pub near: bool,
}

pub struct TreeIn {
    pub at: [f64; 3],
    pub size: f64,
    pub bloom: bool,
}

pub struct CloudIn {
    pub at: [f64; 3],
    pub size: f64,
    pub seed: u64,
}

pub struct WorldIn {
    pub slabs: Vec<SlabIn>,
    pub coins: Vec<[f64; 3]>,
    pub isles: Vec<IsleIn>,
    pub trees: Vec<TreeIn>,
    pub clouds: Vec<CloudIn>,
    pub goal: usize,
    pub eye: [f64; 3],
    pub clock: f64,
    /// Where the figure stands, and how far it has turned about its foot.
    pub figure: [f64; 3],
    pub turn: f64,
}

/// How a draw's model is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Material {
    pub image: Option<u16>,
    pub tint: [f32; 3],
    pub gloss: f32,
    pub unlit: bool,
    pub casts: bool,
    pub receives: bool,
}

use crate::three::{ARROWS, BARK as BARK_IMG, GRASS, LEAVES, ROCK};

fn mat(image: Option<u16>, gloss: f32) -> Material {
    Material {
        image,
        tint: [1.0; 3],
        gloss,
        unlit: false,
        casts: true,
        receives: true,
    }
}

/// One draw of the frame: a model of at most 65 536 vertices, its matrix
/// and material; `figure` for the figure's parts, which turn about its foot.
pub struct Draw {
    pub name: alloc::string::String,
    pub model: Mesh,
    pub matrix: [f32; 12],
    pub material: Material,
    pub figure: bool,
}

pub const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The script's `draw`: a mesh in chunks of at most 65 536 vertices.
fn push_draw(
    out: &mut Vec<Draw>,
    name: &str,
    mesh: Mesh,
    material: Material,
    matrix: [f32; 12],
    figure: bool,
) {
    use alloc::format;
    let mut chunk = Mesh::default();
    let mut n = 0usize;
    let mut k = 0usize;
    let mut chunks = Vec::new();
    for part in mesh.parts {
        if n + part.p.len() > 65536 {
            chunks.push(core::mem::take(&mut chunk));
            n = 0;
            k += 1;
        }
        n += part.p.len();
        chunk.parts.push(part);
    }
    if n > 0 {
        chunks.push(chunk);
    }
    let many = k > 0;
    for (i, c) in chunks.into_iter().enumerate() {
        let name = if many {
            format!("{name} ({})", i + 1)
        } else {
            alloc::string::String::from(name)
        };
        out.push(Draw {
            name,
            model: c,
            matrix,
            material,
            figure,
        });
    }
}

/// Every draw of a frame of the world `w`, in the script's order.
pub fn build(pal: &Palette, w: &WorldIn) -> Vec<Draw> {
    use alloc::format;
    let mut out = Vec::new();
    let feet: Vec<Foot> = w
        .trees
        .iter()
        .map(|t| (t.at[0], t.at[1], t.at[2], t.size))
        .collect();
    let (mut tops, mut sides, mut rocks, mut blades) = (
        Mesh::default(),
        Mesh::default(),
        Mesh::default(),
        Mesh::default(),
    );
    for (i, s) in w.slabs.iter().enumerate() {
        let (mn, mx) = (s.min, s.max);
        let (cx, cz) = ((mn[0] + mx[0]) / 2.0, (mn[2] + mx[2]) / 2.0);
        let (wd, dp) = (mx[0] - mn[0], mx[2] - mn[2]);
        match s.kind {
            0 | 1 => {
                let (t, sd, rk) = island(
                    pal,
                    &feet,
                    cx,
                    cz,
                    wd,
                    dp,
                    mx[1],
                    mx[1] - mn[1],
                    s.keel,
                    100 + i as i64,
                    true,
                );
                tops.extend(t);
                sides.extend(sd);
                rocks.extend(rk);
                blades.extend(grass(
                    pal,
                    cx,
                    cz,
                    wd,
                    dp,
                    mx[1],
                    if i == 0 { 500.0 } else { 160.0 },
                    200 + i as i64,
                ));
            }
            2 => {
                let (body, topm, flame) = mover(mn, mx);
                push_draw(
                    &mut out,
                    &format!("platform {i}"),
                    body,
                    mat(None, 0.35),
                    IDENTITY,
                    false,
                );
                push_draw(
                    &mut out,
                    &format!("platform {i} top"),
                    topm,
                    mat(Some(ARROWS), 0.2),
                    IDENTITY,
                    false,
                );
                let mut f = mat(None, 0.0);
                f.unlit = true;
                f.casts = false;
                push_draw(&mut out, &format!("flame {i}"), flame, f, IDENTITY, false);
            }
            _ => push_draw(
                &mut out,
                &format!("spring {i}"),
                spring(mn, mx),
                mat(None, 0.4),
                IDENTITY,
                false,
            ),
        }
    }
    for (n, isle) in w.isles.iter().enumerate() {
        let keel = keel_depth(isle.w, isle.d);
        let (t, sd, rk) = island(
            pal,
            &feet,
            isle.x,
            isle.z,
            isle.w,
            isle.d,
            isle.top,
            ISLE_THICK,
            keel,
            300 + n as i64,
            isle.near,
        );
        tops.extend(t);
        sides.extend(sd);
        rocks.extend(rk);
        if isle.near {
            blades.extend(grass(
                pal,
                isle.x,
                isle.z,
                isle.w,
                isle.d,
                isle.top,
                45.0,
                400 + n as i64,
            ));
        }
    }
    push_draw(
        &mut out,
        "island tops",
        tops,
        mat(Some(GRASS), 0.04),
        IDENTITY,
        false,
    );
    push_draw(
        &mut out,
        "island sides",
        sides,
        mat(Some(ROCK), 0.08),
        IDENTITY,
        false,
    );
    push_draw(
        &mut out,
        "rocks",
        rocks,
        mat(Some(ROCK), 0.1),
        IDENTITY,
        false,
    );
    push_draw(
        &mut out,
        "grass and flowers",
        blades,
        mat(None, 0.0),
        IDENTITY,
        false,
    );
    for (n, t) in w.trees.iter().enumerate() {
        let (trunk, crown) = tree(pal, t.size, t.bloom, 500 + n as i64);
        let a = f3(t.at);
        let m = [
            1.0, 0.0, 0.0, a[0], 0.0, 1.0, 0.0, a[1], 0.0, 0.0, 1.0, a[2],
        ];
        push_draw(
            &mut out,
            &format!("tree {n} trunk"),
            trunk,
            mat(Some(BARK_IMG), 0.05),
            m,
            false,
        );
        push_draw(
            &mut out,
            &format!("tree {n} crown"),
            crown,
            mat(Some(LEAVES), 0.12),
            m,
            false,
        );
    }
    let (parts, glow) = robot();
    let (c, s) = (cos(w.turn) as f32, sin(w.turn) as f32);
    let p = f3(w.figure);
    let fig = [c, 0.0, s, p[0], 0.0, 1.0, 0.0, p[1], -s, 0.0, c, p[2]];
    for (name, m) in parts {
        let g = match name {
            "head" => 0.45,
            "visor" => 0.9,
            "body" | "arm_l" | "arm_r" => 0.5,
            "belt" | "foot_l" | "foot_r" => 0.3,
            "pack" | "antenna" => 0.4,
            _ => 0.3,
        };
        push_draw(
            &mut out,
            &format!("figure: {name}"),
            m,
            mat(None, g),
            fig,
            true,
        );
    }
    for (name, m) in glow {
        let mut g = mat(None, 0.0);
        g.unlit = true;
        g.casts = false;
        push_draw(&mut out, &format!("figure: {name}"), m, g, fig, true);
    }
    for (n, c) in w.coins.iter().enumerate() {
        let mut g = mat(None, 0.85);
        g.tint = [1.25; 3];
        push_draw(
            &mut out,
            &format!("coin {n}"),
            coin(*c, 0.45 * sin(n as f64 * 1.7)),
            g,
            IDENTITY,
            false,
        );
    }
    for (i, s) in w.slabs.iter().enumerate() {
        if s.check {
            let foot = [s.min[0] + 0.5, s.max[1], s.max[2] - 0.5];
            let (pole, cloth) = flag(foot, i == 0, w.clock);
            push_draw(
                &mut out,
                &format!("flag {i} pole"),
                pole,
                mat(None, 0.3),
                IDENTITY,
                false,
            );
            push_draw(
                &mut out,
                &format!("flag {i} cloth"),
                cloth,
                mat(None, 0.1),
                IDENTITY,
                false,
            );
        }
    }
    let g = &w.slabs[w.goal];
    let (steps, gem) = beacon(g.min, g.max, w.clock);
    push_draw(&mut out, "beacon", steps, mat(None, 0.2), IDENTITY, false);
    push_draw(&mut out, "beacon gem", gem, mat(None, 0.9), IDENTITY, false);
    let mut clouds = Mesh::default();
    for c in &w.clouds {
        let dz = c.at[2] - w.eye[2];
        clouds.extend(cloud(
            pal,
            c.at,
            c.size,
            c.seed,
            if dz < 45.0 { 2 } else { 1 },
        ));
    }
    let mut cm = mat(None, 0.0);
    cm.receives = false;
    push_draw(&mut out, "clouds", clouds, cm, IDENTITY, false);
    let mut sm = mat(None, 0.55);
    sm.casts = false;
    sm.receives = false;
    push_draw(&mut out, "sea", sea(pal, w.eye), sm, IDENTITY, false);
    let mut sk = mat(None, 0.0);
    sk.unlit = true;
    sk.casts = false;
    push_draw(
        &mut out,
        "sky",
        sky_dome(pal, w.eye, 0.62),
        sk,
        IDENTITY,
        false,
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::course::{Course, Kind};
    use crate::three;
    use crate::world::{Input, World};
    use alloc::format;
    use alloc::rc::Rc;

    fn d(x: f32) -> f64 {
        format!("{x}").parse().unwrap()
    }

    fn d3(p: [f32; 3]) -> [f64; 3] {
        p.map(d)
    }

    /// The facit's world: the first course 37 frames of 16 ms after the
    /// start, as `tools/koncept3d/dump.rs` wrote it.
    fn facit_world() -> WorldIn {
        let mut world = World::new(Rc::new(Course::first()));
        for _ in 0..37 {
            world.advance(
                16,
                Input {
                    x: 0.0,
                    z: 0.0,
                    hold: false,
                },
            );
        }
        let course = &world.course;
        let clock = world.clock_ms;
        let eye = three::Eye::hopp(world.cam, 1280.0, 800.0).at;
        let slabs = course
            .slabs
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let b = course.box_of(i, clock);
                let under = match s.kind {
                    Kind::Ground | Kind::Goal => 0.55 + 0.7 * s.w.min(s.d),
                    Kind::Mover => 1.25,
                    Kind::Spring => 0.0,
                };
                SlabIn {
                    kind: match s.kind {
                        Kind::Ground => 0,
                        Kind::Goal => 1,
                        Kind::Mover => 2,
                        Kind::Spring => 3,
                    },
                    check: s.check,
                    min: d3(b.min),
                    max: d3(b.max),
                    keel: d(b.min[1] - (b.min[1] - under)),
                }
            })
            .collect();
        let isles = course
            .isles
            .iter()
            .enumerate()
            .map(|(n, i)| IsleIn {
                x: d(i.x),
                top: d(i.top),
                z: d(i.z),
                w: d(i.w),
                d: d(i.d),
                near: n < course.near_isles,
            })
            .collect();
        let trees = course
            .trees
            .iter()
            .map(|t| TreeIn {
                at: d3(t.at),
                size: d(t.size),
                bloom: t.bloom,
            })
            .collect();
        let clouds = three::facit_clouds(clock, eye)
            .into_iter()
            .map(|(at, size, seed)| CloudIn {
                at: d3(at),
                size: d(size),
                seed: u64::from(seed),
            })
            .collect();
        WorldIn {
            slabs,
            coins: course.coins.iter().map(|p| d3(*p)).collect(),
            isles,
            trees,
            clouds,
            goal: course.goal,
            eye: d3(eye),
            clock: f64::from(clock),
            figure: d3(world.pos),
            turn: 0.0,
        }
    }

    /// The facit's frame as the page's models add it up: 106 draws of
    /// 507 153 vertices and 755 415 triangles (`docs/3d-lager/README.md`).
    /// [`the_models_are_the_scripts`] compares the models themselves with
    /// the script's, vertex for vertex; this pins what they add up to.
    #[test]
    fn the_facits_frame_adds_up() {
        let pal = three::palette(&crate::look::LOOKS[0]);
        let draws = build(&pal, &facit_world());
        let vertices: usize = draws.iter().map(|d| d.model.vertices()).sum();
        let triangles: usize = draws
            .iter()
            .map(|d| d.model.parts.iter().map(|p| p.i.len()).sum::<usize>())
            .sum();
        assert_eq!((draws.len(), vertices, triangles), (106, 507_153, 755_415));
        // Its parts as the script named and drew them: fourteen of the
        // figure, posed by one matrix; four glowing; three images.
        let figure: Vec<&Draw> = draws.iter().filter(|d| d.figure).collect();
        assert_eq!(figure.len(), 14);
        assert!(figure
            .iter()
            .all(|d| d.name.starts_with("figure: ") && d.matrix == figure[0].matrix));
        assert_eq!(figure.iter().filter(|d| d.material.unlit).count(), 4);
        let images: Vec<u16> = draws.iter().filter_map(|d| d.material.image).collect();
        assert!(images.contains(&GRASS) && images.contains(&ROCK) && images.contains(&ARROWS));
    }

    /// The page's models of the facit's frame are the script's, draw for
    /// draw and vertex for vertex: the same names, sizes, matrices,
    /// materials, indices and colours, positions and image coordinates
    /// within 10⁻⁵ of their size, normals within 10⁻⁴. These are the models
    /// as [`build`] assembles them whole; the page builds the same ones in
    /// pieces, and `the_photo_draws_the_facits_triangles` holds what those
    /// add up to. The script's frame is `scen.bin`, which
    /// `tools/koncept3d/scen.py` writes with numpy:
    ///
    /// ```sh
    /// python3 tools/koncept3d/scen.py /tmp/scen.bin
    /// cd modules/hopp3d && VY_SCEN=/tmp/scen.bin cargo test -- --ignored
    /// ```
    #[test]
    #[ignore = "needs scen.bin from tools/koncept3d/scen.py in VY_SCEN"]
    fn the_models_are_the_scripts() {
        let path = std::env::var("VY_SCEN").expect("VY_SCEN: the path of scen.bin");
        let bin = std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(&bin[..8], b"VY3DSCEN");
        let mut at = 12;
        let mut take = |n: usize| {
            at += n;
            &bin[at - n..at]
        };
        // Size, camera, two eyes, light, fog, shadow area, clear and foot.
        take(4 * (2 + 3 + 2 * 6 + 18 + 7 + 3));
        let u32_of = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
        let f32_of = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
        for _ in 0..u32_of(take(4)) {
            let n = usize::from(take(1)[0]);
            take(n);
            let side = u32_of(take(4)) as usize;
            take(side * side * 3);
        }
        let pal = three::palette(&crate::look::LOOKS[0]);
        let draws = build(&pal, &facit_world());
        assert_eq!(u32_of(take(4)) as usize, draws.len());
        let mut worst = [0.0f32; 3];
        for (k, dr) in draws.iter().enumerate() {
            let n = usize::from(u16::from_le_bytes(take(2).try_into().unwrap()));
            let name = std::str::from_utf8(take(n)).unwrap().to_string();
            assert_eq!(name, dr.name, "draw {k}");
            let (nv, ni) = (u32_of(take(4)) as usize, u32_of(take(4)) as usize);
            let matrix: Vec<f32> = take(48).chunks_exact(4).map(f32_of).collect();
            assert_eq!(matrix, dr.matrix, "{name}: matrix");
            let image = i32::from_le_bytes(take(4).try_into().unwrap());
            let tint: Vec<f32> = take(12).chunks_exact(4).map(f32_of).collect();
            let gloss = f32_of(take(4));
            let flags = u32_of(take(4));
            let m = dr.material;
            let ours = u32::from(m.unlit)
                | u32::from(m.casts) << 1
                | u32::from(m.receives) << 2
                | u32::from(dr.figure) << 3;
            assert_eq!(
                (image, tint.as_slice(), gloss, flags),
                (
                    m.image.map_or(-1, |i| i32::from(i) - 1),
                    &m.tint[..],
                    m.gloss,
                    ours
                ),
                "{name}: material"
            );
            let theirs: Vec<f32> = take(nv * 48).chunks_exact(4).map(f32_of).collect();
            let indices: Vec<u32> = take(ni * 4).chunks_exact(4).map(u32_of).collect();
            let (mut vertices, mut ours_i) = (Vec::new(), Vec::new());
            for part in &dr.model.parts {
                let base = vertices.len() as u32;
                for v in 0..part.p.len() {
                    let c = part.c[v].map(|x| f32::from(colour_byte(x)));
                    let (p, nn, uv) = (part.p[v], part.n[v], part.uv[v]);
                    vertices.push([
                        p[0], p[1], p[2], nn[0], nn[1], nn[2], uv[0], uv[1], c[0], c[1], c[2],
                    ]);
                }
                ours_i.extend(part.i.iter().flatten().map(|i| i + base));
            }
            assert_eq!((vertices.len(), ours_i.len()), (nv, ni), "{name}: size");
            assert!(ours_i == indices, "{name}: indices");
            for (v, a) in theirs.chunks_exact(12).enumerate() {
                let b = &vertices[v];
                for c in 0..3 {
                    let pos = (a[c] - b[c]).abs() / a[c].abs().max(1.0);
                    let normal = (a[3 + c] - b[3 + c]).abs();
                    let colour = ((a[8 + c] * 255.0).round() - b[8 + c]).abs();
                    worst[0] = worst[0].max(pos);
                    worst[1] = worst[1].max(normal);
                    assert!(
                        pos <= 1e-5 && normal <= 1e-4 && colour == 0.0,
                        "{name}: vertex {v}: {a:?} against {b:?}"
                    );
                }
                for c in 0..2 {
                    let uv = (a[6 + c] - b[6 + c]).abs() / a[6 + c].abs().max(1.0);
                    worst[2] = worst[2].max(uv);
                    assert!(uv <= 1e-5, "{name}: vertex {v}: image coordinates");
                }
            }
        }
        assert_eq!(at, bin.len(), "nothing after the draws");
        std::println!(
            "{} draws; at most {:.1e} in position, {:.1e} in normal, {:.1e} in image coordinates",
            draws.len(),
            worst[0],
            worst[1],
            worst[2]
        );
    }
}
