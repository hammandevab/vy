//! The 3D layer on the GPU (SPEC-D.7.7): the rules of SPEC-D.7 in two
//! shader programs, drawn into the page's framebuffer before the list's 2D
//! part is drawn over it. The reference in [`crate::scene3d`] decides what
//! is drawn: [`crate::scene3d::layer`] which meshes there are, and
//! [`crate::scene3d::charge`] how many of them fit in the frame's budget;
//! this module draws those, and nothing else.
//!
//! - The sun's shadow map is 2048 x 2048 32-bit depth, drawn from the
//!   meshes that cast, with both sides of every triangle, when something
//!   casts and something receives (SPEC-D.7.5).
//! - The frame is drawn 4 x multisampled with a depth buffer, both sides of
//!   every triangle, and resolved into the page (SPEC-D.7.2).
//! - Images and their smaller sizes are made as the reference makes them
//!   ([`crate::scene3d::Mips`]) and sampled trilinearly, repeated
//!   (SPEC-D.7.3).
//! - Light, the shadow map's 3 x 3 look-up and fog are SPEC-D.7.4–D.7.6, as
//!   the facit's shaders have them (`tools/koncept3d/shaders`), with the
//!   offset and margin of the reference.
//!
//! - A `BEND` (ABI 1.9) is bent in the vertex programs, the shadow map's
//!   and the pass before the layer's too: its joints' matrices are a row of
//!   a texture of 32-bit floats, three texels a joint, and its model's
//!   buffers have its joints and weights (SPEC-L.3.1).
//!
//! What the GPU does not draw as the reference does (the edges of a
//! triangle, a sample's colour rounded before the resolve, depth in 24 or
//! 32 bits) is within SPEC-11.3.3's tolerance; `vy-shell`'s GL tests hold
//! the GPU to it.

use std::collections::HashMap;

use vy_abi::m3;
use vy_glsl::{
    BEND, BLUR, COMPOSITE, DEPTHS_FRAGMENT, DEPTHS_VERTEX, DOWN, EDGES, FOCUS_APPLY, FOCUS_BLUR,
    FOCUS_COMMON, FOCUS_DOWN, FOCUS_FIRST, FRAGMENT, HOLES, IMAGE_ROWS, INK, INSTANCE, OCCLUSION,
    POST_VERTEX, SHADOW_CUT_FRAGMENT, SHADOW_FRAGMENT, SHADOW_VERTEX, SHAFTS, SHARPEN, SMOOTH,
    SURFACE, VERTEX, WIDEN, WIND,
};

use crate::gl::GlError;
use crate::gles::{self, Said};
use crate::scene3d::{self, Layer, Sun};
use crate::ImageCache;

const SIDE: i32 = m3::SHADOW_MAP_SIDE as i32;

/// Page frames a model or an image may go undrawn before its buffers are
/// let go. The frames are every page frame the window draws, with a layer
/// or without (granskning 0037, fynd 2).
const TTL_FRAMES: u64 = 600;

/// The attributes of every program that draws a model, in the order of
/// the locations its buffers have.
const ATTRIBUTES: [&str; 6] = [
    "in_pos",
    "in_norm",
    "in_uv",
    "in_col",
    "in_joints",
    "in_weights",
];

/// Floats of an instance in the instances' texture: three rows of the
/// matrix, three columns of the normal matrix and the tint. Six texels.
const INSTANCE_FLOATS: usize = 12 + 9 + 3;
/// The most rows of the instances' texture: a list's instances and its
/// other meshes, 128 a row.
const INSTANCE_ROWS: i32 = (m3::MAX_LIST_INSTANCES + m3::MAX_MESHES) as i32 / 128;
/// The texture unit it is read from, which no pass has for anything else.
const INSTANCES_UNIT: i32 = 10;

/// Texels a row of the joints' texture has: three for each of 256 joints
/// (SPEC-L.2.1). The joints of a frame's `BEND` lie one after the other
/// along the rows, so the texture has at most the 256 rows that the 65 536
/// joints of a list fill (SPEC-L.2.3), 3 MiB (granskning 0150, fynd 4).
const JOINT_TEXELS: i32 = 3 * m3::MAX_JOINTS as i32;
/// The most rows of the joints' texture.
const JOINT_ROWS: i32 = 3 * m3::MAX_LIST_JOINTS as i32 / JOINT_TEXELS;
/// The texture unit the joints' texture is read from.
const JOINTS_UNIT: i32 = 3;
/// SPEC-L.7.4: the unit a TOON's lines are read from when they are laid
/// into the layer, one of their own beside those of the layer's program.
const INK_UNIT: u32 = 8;
/// The texture unit of a MATTER's map in the layer's program (SPEC-L.19.1).
const MAP_UNIT: u32 = 4;
/// The texture unit of a MIRROR's image in the layer's program
/// (SPEC-L.23.2).
const MIRROR_UNIT: u32 = 5;
/// The texture unit of a FAR's shadow map in the layer's program
/// (SPEC-L.25.2).
const FAR_UNIT: u32 = 6;
/// The texture unit of a CLOUDS's image in the layer's program
/// (SPEC-L.31.2); the finishing passes, other programs, read the lines
/// there.
const CLOUDS_UNIT: u32 = 7;

/// A texture with a framebuffer that draws into it.
struct Target {
    tex: gles::Texture,
    fbo: gles::Framebuffer,
    w: i32,
    h: i32,
}

/// What the layer in linear light needs after the frame: the programs of
/// the glow and the curve, the resolved frame and the glow's sizes, each
/// blurred through a second texture of its size.
struct Post {
    down: gles::Program,
    blur: gles::Program,
    composite: gles::Program,
    /// ABI 1.9: the evened edges of a TOON's picture (SPEC-L.7.5), and the
    /// picture before them, in bytes, made the first time a layer has one.
    even: gles::Program,
    bytes: Option<Target>,
    vao: gles::VertexArray,
    /// The frame and its sizes, for a window of `size`.
    size: (u32, u32),
    hdr: Option<Target>,
    levels: Vec<[Target; 2]>,
    /// ABI 1.6: the programs and pictures of SPEC appendix I, made the
    /// first time a layer has them.
    shade: Option<Shading>,
}

/// The programs of SPEC appendix I and their pictures for a window of
/// `size`: the pass before the layer with its depth, the shadow in corners
/// before and after it is smoothed, the shafts, and the finished picture
/// before it is sharpened.
struct Shading {
    depths_program: gles::Program,
    occlusion: gles::Program,
    smooth: gles::Program,
    shafts: gles::Program,
    sharpen: gles::Program,
    /// ABI 1.9: the edges of a TOON's lines and their widening
    /// (SPEC-L.7.3).
    edges: gles::Program,
    widen: gles::Program,
    ink_program: gles::Program,
    /// ABI 1.9: the passes of a FOCUS's soft part (SPEC-L.9.2, SPEC-L.9.3).
    focus_first: gles::Program,
    focus_down: gles::Program,
    focus_blur: gles::Program,
    focus_apply: gles::Program,
    size: (u32, u32),
    depths: Option<(Target, gles::Renderbuffer)>,
    raw: Option<Target>,
    ao: Option<Target>,
    rays: Option<Target>,
    graded: Option<Target>,
    /// The lines: the edges, then widened along the rows into the second
    /// and along the columns back into the first.
    ink: Option<[Target; 2]>,
    /// A FOCUS's sizes of the soft part, each with a second texture to blur
    /// through, and the pixels moved towards it, in full floats.
    soft: Vec<[Target; 2]>,
    focused: Option<Target>,
}

/// How a drawn is drawn: a model's vertex array and its indices, or a
/// stretch of the frame's made vertices (SPEC-L.5.3), drawn in order.
#[derive(Clone, Copy)]
struct Draw {
    vao: gles::VertexArray,
    count: i32,
    /// The first made vertex; `None` for a model's indices.
    first: Option<i32>,
}

/// The passes that draw the layer's meshes: what the eye sees, what a
/// MIRROR does, and the sun's two maps.
const EYE: u8 = 8;
const NEAR_MAP: u8 = 4;
const MIRRORED: u8 = 2;
const FAR_MAP: u8 = 1;

/// What may be seen of a drawn: in which passes, how deep in the picture
/// its far side is, and which lights may reach it, one bit each.
#[derive(Clone, Copy, Debug)]
struct Seen {
    passes: u8,
    deep: f32,
    lights: u32,
}

/// Drawn that are drawn alike and in one call: those of one model with the
/// same image, gloss and flags, or one alone.
#[derive(Debug)]
struct Lot {
    /// The first of them.
    of: usize,
    /// Where they lie among the instances: the passes that see them, the
    /// first and how many, one stretch after the other.
    runs: Vec<(u8, i32, i32)>,
    /// How deep the nearest is that the eye sees, and the lights of all.
    deep: f32,
    lights: u32,
}

/// What the passes are told of a lot: its buffers, and of the drawn it is
/// of the texel its joints start at (or -1), its `WIND`, its `CUT`'s image
/// and edges, and its flags.
struct Ready {
    draw: Draw,
    row: i32,
    wind: Option<vy_dl::Wind>,
    cut: Option<(gles::Texture, scene3d::Holes)>,
    unlit: bool,
    unlined: bool,
    blend: Option<scene3d::Blend>,
    /// Its image, and its `MATTER` (SPEC-L.19.1) with the map.
    image: Option<gles::Texture>,
    matter: Option<(gles::Texture, f32)>,
}

impl Lot {
    /// Draws what `pass` sees of it, the instances from `first_at` on.
    unsafe fn draw(
        &self,
        gl: &dyn gles::Gl,
        draw: &Draw,
        pass: u8,
        first_at: Option<&gles::UniformLocation>,
    ) {
        gl.bind_vertex_array(Some(draw.vao));
        let mut runs = self.runs.iter().filter(|r| r.0 & pass != 0).peekable();
        while let Some(&(_, base, mut n)) = runs.next() {
            while let Some(r) = runs.next_if(|r| r.1 == base + n) {
                n += r.2;
            }
            gl.uniform_1_i32(first_at, base);
            match draw.first {
                Some(first) => gl.draw_arrays(gles::TRIANGLES, first, draw.count),
                None if n == 1 => {
                    gl.draw_elements(gles::TRIANGLES, draw.count, gles::UNSIGNED_SHORT, 0);
                }
                None => gl.draw_elements_instanced(
                    gles::TRIANGLES,
                    draw.count,
                    gles::UNSIGNED_SHORT,
                    0,
                    n,
                ),
            }
        }
    }

    fn seen(&self, pass: u8) -> bool {
        self.runs.iter().any(|r| r.0 & pass != 0)
    }
}

/// The lots of `drawn`, of which `seen` says what is seen, and the
/// instances' data, [`INSTANCE_FLOATS`] each. What is bent, made, seen
/// through or water is alone. What no pass sees has no instance.
///
/// The instances of a lot lie so that those a pass sees are in few
/// stretches, the eye's first, and within one the nearest first.
fn lots(drawn: &[scene3d::Drawn], seen: &[Seen]) -> (Vec<Lot>, Vec<f32>) {
    let plain = |d: &scene3d::Drawn| {
        d.made.is_none() && d.joints.is_none() && d.water.is_none() && d.blend.is_none()
    };
    let mut of: HashMap<(u32, u16, u32, u8), usize> = HashMap::new();
    let mut all: Vec<Vec<usize>> = Vec::new();
    let mut last = None;
    for (i, d) in drawn.iter().enumerate() {
        let m = &d.mesh;
        let key = (m.model, m.image, m.gloss.to_bits(), m.flags);
        let lot = match last {
            _ if !plain(d) => None,
            Some((k, lot)) if k == key => Some(lot),
            _ => of.get(&key).copied(),
        };
        match lot {
            Some(lot) => all[lot].push(i),
            None => {
                all.push(vec![i]);
                if plain(d) {
                    of.insert(key, all.len() - 1);
                }
            }
        }
        if plain(d) {
            last = Some((key, lot.unwrap_or(all.len() - 1)));
        }
    }
    let mut data = Vec::new();
    // The passes in an order where the next differs in one of them.
    let turn = |p: u8| {
        let p = p ^ EYE;
        let p = p ^ (p >> 1);
        p ^ (p >> 2)
    };
    let lots = all.into_iter().map(|mut all| {
        let first = all[0];
        all.retain(|&i| seen[i].passes != 0);
        all.sort_by(|&a, &b| {
            let (a, b) = (&seen[a], &seen[b]);
            (turn(a.passes).cmp(&turn(b.passes))).then(a.deep.total_cmp(&b.deep))
        });
        let mut lot = Lot {
            of: first,
            runs: Vec::new(),
            deep: f32::INFINITY,
            lights: 0,
        };
        for i in all {
            let (s, mesh) = (&seen[i], &drawn[i].mesh);
            match lot.runs.last_mut() {
                Some(r) if r.0 == s.passes => r.2 += 1,
                _ => {
                    let at = (data.len() / INSTANCE_FLOATS) as i32;
                    lot.runs.push((s.passes, at, 1));
                }
            }
            if s.passes & EYE != 0 {
                lot.deep = lot.deep.min(s.deep);
            }
            lot.lights |= s.lights;
            data.extend_from_slice(&mesh.matrix);
            data.extend_from_slice(&normal_cols(&mesh.matrix));
            data.extend_from_slice(&mesh.tint);
        }
        lot
    });
    (lots.collect(), data)
}

/// Half a space in the world, where `n · p + d` is not below 0, with `n` of
/// length 1.
type Half = [f32; 4];

/// The halves whose common part `rows` of the world must be in to be drawn:
/// `of` says each as so much of each row of it, and so much beside.
fn halves(rows: &[f32; 12], of: &[[f32; 4]]) -> Vec<Half> {
    let half = |k: &[f32; 4]| {
        let h: Half = core::array::from_fn(|c| {
            let beside = if c == 3 { k[3] } else { 0.0 };
            k[0] * rows[c] + k[1] * rows[4 + c] + k[2] * rows[8 + c] + beside
        });
        let long = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
        h.map(|v| v / long)
    };
    of.iter().map(half).collect()
}

/// What is not outside one of `halves`, of a ball: when the numbers cannot
/// say, it is there.
fn there(halves: &[Half], (mid, r): ([f32; 3], f32)) -> bool {
    halves.iter().all(|h| {
        let at = h[0] * mid[0] + h[1] * mid[1] + h[2] * mid[2];
        let slack = 1e-3 + 1e-5 * (at.abs() + h[3].abs() + r);
        // So that what is no number is there.
        let gone = at + h[3] < -(r + slack);
        !gone
    })
}

/// The pixels of a window, from the left and the top: the first and one past
/// the last.
type Pixels = [i32; 4];

/// The pixels of a MIRROR's image that the layer's WATER may read in a window
/// of `w` x `h`: round where its triangles land, and as far out as its waves
/// move it (SPEC-L.23.2). `None` when the eye sees no water.
fn mirrored(
    layer: &Layer,
    drawn: &[scene3d::Drawn],
    (w, h, scale): (u32, u32, f32),
) -> Option<(vy_dl::Mirror, Pixels)> {
    let (sc, m) = (layer.scene, layer.mirror.filter(|_| layer.look.is_some())?);
    let none = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    let (mut lo, mut hi) = none;
    for d in drawn.iter().filter(|d| d.water.is_some()) {
        let eye = |p: &[f32; 3]| scene3d::apply(&sc.view, scene3d::apply(&d.mesh.matrix, *p));
        let at: Vec<[f32; 3]> = d.model.positions.iter().map(eye).collect();
        for t in d.model.indices.chunks_exact(3) {
            let t = [t[0], t[1], t[2]].map(|i| at[usize::from(i)]);
            let (mut a, mut b) = none;
            let mut add = |e: [f32; 3]| {
                for (k, v) in scene3d::to_window(sc, scale, e).into_iter().enumerate() {
                    (a[k], b[k]) = (a[k].min(v), b[k].max(v));
                }
            };
            if t.iter().all(|e| e[2] >= sc.near && e[2] <= sc.far) {
                t.into_iter().for_each(&mut add);
            } else {
                let cut = scene3d::clip(t.to_vec(), |e| e[2], sc.near, sc.far, scene3d::lerp3);
                cut.into_iter().for_each(&mut add);
            }
            // One beside the window has no point that reads.
            let in_it = |k: usize, most: u32| b[k] >= -1.0 && a[k] <= f64::from(most) + 1.0;
            if in_it(0, w) && in_it(1, h) {
                for k in 0..2 {
                    (lo[k], hi[k]) = (lo[k].min(a[k]), hi[k].max(b[k]));
                }
            }
        }
    }
    let more = f64::from(m.ripple * scale) + 3.0;
    let side = |v: f64, most: u32| v.clamp(0.0, f64::from(most)) as i32;
    let it = [
        side(lo[0] - more, w),
        side(lo[1] - more, h),
        side(hi[0] + more, w),
        side(hi[1] + more, h),
    ];
    (it[0] < it[2] && it[1] < it[3]).then_some((m, it))
}

/// What may be seen of each of `drawn`, by the ball round it where it
/// stands: nothing outside what a pass draws changes a point of it.
fn seen(
    layer: &Layer,
    drawn: &[scene3d::Drawn],
    images: &ImageCache,
    (w, h, scale): (u32, u32, f32),
    mirror: Option<(vy_dl::Mirror, Pixels)>,
    maps: [Option<&Sun>; 2],
) -> Vec<Seen> {
    let sc = layer.scene;
    let (f, [cx, cy]) = (sc.focal, sc.centre);
    let window = |at: Pixels| {
        let [x0, y0, x1, y1] = at.map(|v| v as f32 / scale);
        [
            [f, 0.0, cx - x0, 0.0],
            [-f, 0.0, x1 - cx, 0.0],
            [0.0, -f, cy - y0, 0.0],
            [0.0, f, y1 - cy, 0.0],
            [0.0, 0.0, 1.0, -sc.near],
            [0.0, 0.0, -1.0, sc.far],
        ]
    };
    let whole = [0, 1, 2].map(|k| {
        let axis = |v: f32| {
            core::array::from_fn(|i| {
                if i == 3 {
                    1.0
                } else if i == k {
                    v
                } else {
                    0.0
                }
            })
        };
        [axis(1.0), axis(-1.0)]
    });
    let eye = halves(&sc.view, &window([0, 0, w as i32, h as i32]));
    let mirrored = mirror.map(|(m, at)| {
        let mut all = halves(&scene3d::mirror_view(&sc.view, m.height), &window(at));
        all.push([0.0, 1.0, 0.0, -m.height]);
        all
    });
    let map = |sun: &Sun| {
        let rows = core::array::from_fn(|i| sun.rows[i / 4][i % 4]);
        halves(&rows, whole.as_flattened())
    };
    let maps = maps.map(|sun| sun.map(map));
    let one = |d: &scene3d::Drawn| {
        let rough = d.source.and_then(|_| images.models.rough(d.mesh.model));
        let stand = crate::rough::Stand::new(&d.mesh.matrix, d.joints);
        let it = rough.and_then(|r| r.placed(0, &stand));
        let it = match layer.wind_for(d) {
            Some(wind) => it.map(|it| it.blown(d.mesh.matrix[7], &wind)),
            None => it,
        };
        // What has no measures may be anywhere.
        let ball = it.map_or(([0.0; 3], f32::INFINITY), |it| it.ball());
        let pass = |on: bool, halves: Option<&Vec<Half>>, bit: u8| match halves {
            Some(h) if on && there(h, ball) => bit,
            _ => 0,
        };
        let solid = d.water.is_none() && d.blend.is_none();
        let (mid, r) = ball;
        let near = |l: &vy_dl::Light| {
            let d = [0, 1, 2].map(|k| f64::from(l.at[k]) - f64::from(mid[k]));
            let far = f64::from(l.reach + r) * 1.001 + 1e-3;
            let gone = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] > far * far;
            !gone
        };
        Seen {
            passes: pass(true, Some(&eye), EYE)
                | pass(solid, mirrored.as_ref(), MIRRORED)
                | pass(d.casts(), maps[0].as_ref(), NEAR_MAP)
                | pass(d.casts(), maps[1].as_ref(), FAR_MAP),
            deep: scene3d::apply(&sc.view, mid)[2] + r,
            lights: (layer.lights.iter().enumerate())
                .map(|(i, l)| u32::from(near(l)) << i)
                .sum(),
        }
    };
    drawn.iter().map(one).collect()
}

/// `order`, which are lots, with what covers what is behind it drawn from
/// the front to the back, so that a pixel is coloured once and not for each
/// thing that stands in it: only what is whole, whose order says nothing,
/// and each side of `split`, where the lines are drawn, for itself. A lot
/// goes by its nearest.
fn from_the_front(
    order: &mut [usize],
    split: usize,
    drawn: &[scene3d::Drawn],
    lots: &[(Lot, Ready)],
) {
    let whole = |i: &usize| {
        let d = &drawn[lots[*i].0.of];
        d.blend.is_none() && d.water.is_none()
    };
    let (one, other) = order.split_at_mut(split.min(order.len()));
    for part in [one, other] {
        let n = part.iter().take_while(|i| whole(i)).count();
        part[..n].sort_by(|&a, &b| lots[a].0.deep.total_cmp(&lots[b].0.deep));
    }
}

/// What every program that draws a model is told of each: whether it is
/// bent, its `WIND` (SPEC-L.29.1) and its `CUT`'s edges (SPEC-L.21.1).
struct Common {
    first: Option<gles::UniformLocation>,
    bend: Said,
    wind: Said,
    cut: Said,
    edges: [Said; 3],
}

impl Common {
    /// Of program `p`, which is in use; its textures of joints and of
    /// instances are bound.
    unsafe fn new(gl: &dyn gles::Gl, p: gles::Program, joints: [Option<gles::Texture>; 2]) -> Self {
        let units = [("u_joints", JOINTS_UNIT), ("u_instances", INSTANCES_UNIT)];
        for ((name, unit), t) in units.into_iter().zip(joints) {
            gl.active_texture(gles::TEXTURE0 + unit as u32);
            gl.bind_texture(gles::TEXTURE_2D, t);
            gl.uniform_1_i32(gl.get_uniform_location(p, name).as_ref(), unit);
        }
        gl.active_texture(gles::TEXTURE0);
        let of = |name: &str| Said::of(gl, p, name);
        Common {
            first: gl.get_uniform_location(p, "u_first"),
            bend: of("u_bend"),
            wind: of("u_wind"),
            cut: of("u_cut"),
            edges: ["u_edges[0]", "u_edges[1]", "u_edges[2]"].map(of),
        }
    }

    unsafe fn say(&mut self, gl: &dyn gles::Gl, row: i32, wind: Option<vy_dl::Wind>) {
        self.bend.int(gl, row);
        let wind = wind.map_or([0.0; 4], |w| [w.x, w.z, w.phase, 1.0]);
        self.wind.four(gl, wind);
    }

    unsafe fn holes(&mut self, gl: &dyn gles::Gl, holes: Option<&scene3d::Holes>) {
        self.cut.int(gl, i32::from(holes.is_some()));
        if let Some(h) = holes {
            for (at, e) in self.edges.iter_mut().zip(h.edges.chunks(4)) {
                at.four(
                    gl,
                    core::array::from_fn(|i| e.get(i).copied().unwrap_or(0.0)),
                );
            }
        }
    }
}

/// A model's buffers: its vertices and indices, and with a skin its
/// joints and weights (SPEC-L.2.1).
struct GpuModel {
    vao: gles::VertexArray,
    buffers: Vec<gles::Buffer>,
    count: i32,
    used: u64,
}

/// The multisampled frame, of the page's size: bytes, or in linear light
/// half floats.
struct Msaa {
    fbo: gles::Framebuffer,
    buffers: [gles::Renderbuffer; 2],
    w: u32,
    h: u32,
    hdr: bool,
}

/// The 3D layer's programs, shadow map, frame and buffers, one per GL
/// context; made the first time a frame has a layer.
pub(crate) struct Gl3d {
    program: gles::Program,
    shadow_program: gles::Program,
    /// The same for what a CUT has made holes in (SPEC-L.21.2).
    shadow_cut_program: gles::Program,
    shadow_map: gles::Texture,
    shadow_fbo: gles::Framebuffer,
    msaa: Option<Msaa>,
    /// A MIRROR's image (SPEC-L.23.1): its own 4 x multisampled frame and
    /// the texture it is resolved into, made the first time a layer has
    /// one.
    mirror: Option<(Msaa, Target)>,
    /// The frame it was last drawn in, and the one of `far_map`.
    mirror_used: u64,
    /// A FAR's shadow map and its framebuffer (SPEC-L.25.1), made the
    /// first time a layer has one.
    far_map: Option<(gles::Texture, gles::Framebuffer)>,
    far_used: u64,
    /// By image cache and model id: ids are never given twice in a cache
    /// (SPEC-D.5.1), and every cache has an id of its own.
    models: HashMap<(u64, u32), GpuModel>,
    /// By image cache and resource id, with their smaller sizes, and
    /// whether it is read as sRGB (in linear light, SPEC-H.3.3).
    images: HashMap<(u64, u16, bool), (gles::Texture, u64)>,
    frame: u64,
    /// The `#version` and precision lines, for the programs made later.
    header: String,
    post: Option<Post>,
    /// The joints of a frame's `BEND`, one after the other, made the first
    /// time a frame has one, with the rows it has room for (SPEC-L.3.1).
    joints: Option<(gles::Texture, i32)>,
    /// The instances of a frame, a texture as the joints'.
    instances: Option<(gles::Texture, i32)>,
    /// The vertices the client makes of a frame's `SPARKS` and `TRAIL`, a
    /// vertex array and its buffer, made the first time a frame has one
    /// (SPEC-L.5.3).
    made: Option<(gles::VertexArray, gles::Buffer)>,
}

unsafe fn compile(
    gl: &dyn gles::Gl,
    header: &str,
    vertex: &str,
    fragment: &str,
    attributes: &[&str],
) -> Result<gles::Program, GlError> {
    let p = gl.create_program().map_err(GlError::Setup)?;
    let mut shaders = Vec::new();
    for (kind, src) in [
        (gles::VERTEX_SHADER, vertex),
        (gles::FRAGMENT_SHADER, fragment),
    ] {
        let sh = gl.create_shader(kind).map_err(GlError::Setup)?;
        gl.shader_source(sh, &format!("{header}{src}"));
        gl.compile_shader(sh);
        if !gl.get_shader_compile_status(sh) {
            return Err(GlError::Setup(format!(
                "3D layer shader: {}",
                gl.get_shader_info_log(sh)
            )));
        }
        gl.attach_shader(p, sh);
        shaders.push(sh);
    }
    for (i, name) in attributes.iter().enumerate() {
        gl.bind_attrib_location(p, i as u32, name);
    }
    gl.link_program(p);
    for sh in shaders {
        gl.detach_shader(p, sh);
        gl.delete_shader(sh);
    }
    if !gl.get_program_link_status(p) {
        return Err(GlError::Setup(format!(
            "3D layer link: {}",
            gl.get_program_info_log(p)
        )));
    }
    Ok(p)
}

/// The normal matrix of `m` (SPEC-D.7.4) as GL's 3 x 3, column by column.
fn normal_cols(m: &[f32; 12]) -> [f32; 9] {
    let nm = scene3d::normal_matrix(m);
    let mut cols = [0.0f32; 9];
    for c in 0..3 {
        for r in 0..3 {
            cols[c * 3 + r] = nm[r][c];
        }
    }
    cols
}

/// A row-major 3 x 4 matrix as GL's 4 x 4, column by column.
fn mat4(m: &[f32; 12]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for c in 0..4 {
        for r in 0..3 {
            out[c * 4 + r] = m[4 * r + c];
        }
    }
    out[15] = 1.0;
    out
}

/// Eye to clip in a `w` x `h` physical window: the focal length and centre
/// of the `SCENE` at `scale` (SPEC-D.7.1), depth from near to far.
fn projection(sc: &vy_dl::Scene, w: u32, h: u32, scale: f32) -> [f32; 16] {
    let (w, h) = (w as f32, h as f32);
    let (f, cx, cy) = (sc.focal * scale, sc.centre[0] * scale, sc.centre[1] * scale);
    let (n, fa) = (sc.near, sc.far);
    let rows = [
        [2.0 * f / w, 0.0, 2.0 * cx / w - 1.0, 0.0],
        [0.0, 2.0 * f / h, 1.0 - 2.0 * cy / h, 0.0],
        [0.0, 0.0, (fa + n) / (fa - n), -2.0 * fa * n / (fa - n)],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let mut out = [0.0; 16];
    for (c, col) in out.chunks_exact_mut(4).enumerate() {
        for (r, v) in col.iter_mut().enumerate() {
            *v = rows[r][c];
        }
    }
    out
}

/// The sun's view as GL's 4 x 4 (SPEC-D.7.5).
fn light(sun: &Sun) -> [f32; 16] {
    let mut m = [0.0; 12];
    for (r, row) in sun.rows.iter().enumerate() {
        m[4 * r..4 * r + 4].copy_from_slice(row);
    }
    mat4(&m)
}

impl Gl3d {
    /// The programs and the shadow map; `header` is the pipeline's
    /// `#version` and precision lines.
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    pub(crate) unsafe fn new(gl: &dyn gles::Gl, header: &str) -> Result<Self, GlError> {
        let program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{VERTEX}"),
            &format!("{HOLES}{FRAGMENT}"),
            &ATTRIBUTES,
        )?;
        let shadow_program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{SHADOW_VERTEX}"),
            SHADOW_FRAGMENT,
            &ATTRIBUTES,
        )?;
        let shadow_cut_program = compile(
            gl,
            header,
            &format!("{BEND}{INSTANCE}{WIND}{SHADOW_VERTEX}"),
            SHADOW_CUT_FRAGMENT,
            &ATTRIBUTES,
        )?;
        let (shadow_map, shadow_fbo) = Self::new_shadow_map(gl)?;
        Ok(Self {
            program,
            shadow_program,
            shadow_cut_program,
            shadow_map,
            shadow_fbo,
            msaa: None,
            mirror: None,
            mirror_used: 0,
            far_map: None,
            far_used: 0,
            models: HashMap::new(),
            images: HashMap::new(),
            frame: 0,
            header: header.to_string(),
            post: None,
            joints: None,
            instances: None,
            made: None,
        })
    }

    /// A texture of `w` x `h` floats with a framebuffer into it, read a
    /// texel at a time: half floats for the frame, which the multisampled
    /// one is resolved into and must match, and full ones for the glow's
    /// sizes, which the exposure may take past what a half float holds
    /// (granskning 0078, fynd 3).
    unsafe fn target(gl: &dyn gles::Gl, w: i32, h: i32, full: bool) -> Result<Target, GlError> {
        if full {
            Self::target_of(gl, w, h, gles::RGBA32F, gles::RGBA, gles::FLOAT)
        } else {
            Self::target_of(gl, w, h, gles::RGBA16F, gles::RGBA, gles::HALF_FLOAT)
        }
    }

    /// A texture of `w` x `h` of `format` with a framebuffer into it, read
    /// a texel at a time.
    unsafe fn target_of(
        gl: &dyn gles::Gl,
        w: i32,
        h: i32,
        format: u32,
        channels: u32,
        kind: u32,
    ) -> Result<Target, GlError> {
        let tex = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(tex));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            format as i32,
            w,
            h,
            0,
            channels,
            kind,
            gles::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            (gles::TEXTURE_MIN_FILTER, gles::NEAREST),
            (gles::TEXTURE_MAG_FILTER, gles::NEAREST),
            (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
            (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer().map_err(GlError::Draw)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            gles::FRAMEBUFFER,
            gles::COLOR_ATTACHMENT0,
            gles::TEXTURE_2D,
            Some(tex),
            0,
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        if status != gles::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(tex);
            return Err(GlError::Unsupported("a framebuffer of floats"));
        }
        Ok(Target { tex, fbo, w, h })
    }

    unsafe fn drop_msaa(gl: &dyn gles::Gl, m: Msaa) {
        gl.delete_framebuffer(m.fbo);
        for b in m.buffers {
            gl.delete_renderbuffer(b);
        }
    }

    unsafe fn drop_target(gl: &dyn gles::Gl, t: Target) {
        gl.delete_framebuffer(t.fbo);
        gl.delete_texture(t.tex);
    }

    /// The passes after the layer in linear light, with the frame and the
    /// glow's sizes for a `w` x `h` window, made the first time and when the
    /// window changes.
    unsafe fn ensure_post(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        if self.post.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{src}");
            let header = self.header.clone();
            let down = compile(gl, &header, POST_VERTEX, &shared(DOWN), &[])?;
            let blur = compile(gl, &header, POST_VERTEX, &shared(BLUR), &[])?;
            let composite = compile(gl, &header, POST_VERTEX, &shared(COMPOSITE), &[])?;
            let even = compile(gl, &header, POST_VERTEX, &shared(vy_glsl::EVEN), &[])?;
            let vao = gl.create_vertex_array().map_err(GlError::Setup)?;
            self.post = Some(Post {
                down,
                blur,
                composite,
                even,
                bytes: None,
                vao,
                size: (0, 0),
                hdr: None,
                levels: Vec::new(),
                shade: None,
            });
        }
        let post = self.post.as_mut().expect("made above");
        if post.size == (w, h) && post.hdr.is_some() {
            return Ok(());
        }
        for t in [post.hdr.take(), post.bytes.take()].into_iter().flatten() {
            Self::drop_target(gl, t);
        }
        for [a, b] in post.levels.drain(..) {
            Self::drop_target(gl, a);
            Self::drop_target(gl, b);
        }
        post.size = (w, h);
        post.hdr = Some(Self::target(gl, w as i32, h as i32, false)?);
        let (mut lw, mut lh) = (w as i32, h as i32);
        for _ in 0..m3::BLOOM_LEVELS {
            lw = (lw + 1) / 2;
            lh = (lh + 1) / 2;
            post.levels.push([
                Self::target(gl, lw, lh, true)?,
                Self::target(gl, lw, lh, true)?,
            ]);
        }
        Ok(())
    }

    /// The programs and pictures of SPEC appendix I for a `w` x `h`
    /// window, made the first time and when the window changes; after
    /// [`Gl3d::ensure_post`].
    unsafe fn ensure_shading(&mut self, gl: &dyn gles::Gl, w: u32, h: u32) -> Result<(), GlError> {
        let header = self.header.clone();
        let post = self.post.as_mut().expect("made before");
        if post.shade.is_none() {
            let shared = |src: &str| format!("{IMAGE_ROWS}{SURFACE}{src}");
            let depths_program = compile(
                gl,
                &header,
                &format!("{BEND}{INSTANCE}{WIND}{DEPTHS_VERTEX}"),
                &format!("{HOLES}{DEPTHS_FRAGMENT}"),
                &ATTRIBUTES,
            )?;
            let occlusion = compile(gl, &header, POST_VERTEX, &shared(OCCLUSION), &[])?;
            let smooth = compile(gl, &header, POST_VERTEX, &shared(SMOOTH), &[])?;
            let shafts = compile(gl, &header, POST_VERTEX, &shared(SHAFTS), &[])?;
            let edges = compile(gl, &header, POST_VERTEX, &shared(EDGES), &[])?;
            let widen = compile(
                gl,
                &header,
                POST_VERTEX,
                &format!("{IMAGE_ROWS}{WIDEN}"),
                &[],
            )?;
            let ink_program =
                compile(gl, &header, POST_VERTEX, &format!("{IMAGE_ROWS}{INK}"), &[])?;
            let sharpen = compile(
                gl,
                &header,
                POST_VERTEX,
                &format!("{IMAGE_ROWS}{SHARPEN}"),
                &[],
            )?;
            let focused = |src: &str| format!("{IMAGE_ROWS}{SURFACE}{FOCUS_COMMON}{src}");
            let focus_first = compile(gl, &header, POST_VERTEX, &focused(FOCUS_FIRST), &[])?;
            let focus_down = compile(gl, &header, POST_VERTEX, &focused(FOCUS_DOWN), &[])?;
            let focus_blur = compile(gl, &header, POST_VERTEX, &focused(FOCUS_BLUR), &[])?;
            let focus_apply = compile(gl, &header, POST_VERTEX, &focused(FOCUS_APPLY), &[])?;
            post.shade = Some(Shading {
                depths_program,
                occlusion,
                smooth,
                shafts,
                sharpen,
                edges,
                widen,
                ink_program,
                focus_first,
                focus_down,
                focus_blur,
                focus_apply,
                size: (0, 0),
                depths: None,
                raw: None,
                ao: None,
                rays: None,
                graded: None,
                ink: None,
                soft: Vec::new(),
                focused: None,
            });
        }
        let sh = post.shade.as_mut().expect("made above");
        if sh.size == (w, h) && sh.depths.is_some() {
            return Ok(());
        }
        Self::drop_shading_pictures(gl, sh);
        let (wi, hi) = (w as i32, h as i32);
        // The pass's depth and normal in full floats, with a depth buffer.
        let depths = Self::target(gl, wi, hi, true)?;
        let rb = gl.create_renderbuffer().map_err(GlError::Draw)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(rb));
        gl.renderbuffer_storage(gles::RENDERBUFFER, gles::DEPTH_COMPONENT24, wi, hi);
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(depths.fbo));
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::RENDERBUFFER,
            Some(rb),
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.bind_renderbuffer(gles::RENDERBUFFER, None);
        sh.depths = Some((depths, rb));
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Unsupported("a framebuffer of floats with depth"));
        }
        let one = |gl: &dyn gles::Gl| {
            Self::target_of(gl, wi, hi, gles::R16F, gles::RED, gles::HALF_FLOAT)
        };
        sh.raw = Some(one(gl)?);
        sh.ao = Some(one(gl)?);
        sh.rays = Some(one(gl)?);
        // In full floats: 1 over a depth, compared with the layer's own.
        let near =
            |gl: &dyn gles::Gl| Self::target_of(gl, wi, hi, gles::R32F, gles::RED, gles::FLOAT);
        sh.ink = Some([near(gl)?, near(gl)?]);
        sh.graded = Some(Self::target(gl, wi, hi, false)?);
        let (mut lw, mut lh) = (wi, hi);
        for _ in 0..m3::FOCUS_SIZES.1 {
            lw = (lw + 1) / 2;
            lh = (lh + 1) / 2;
            sh.soft.push([
                Self::target(gl, lw, lh, true)?,
                Self::target(gl, lw, lh, true)?,
            ]);
        }
        sh.focused = Some(Self::target(gl, wi, hi, true)?);
        sh.size = (w, h);
        Ok(())
    }

    unsafe fn drop_shading_pictures(gl: &dyn gles::Gl, sh: &mut Shading) {
        if let Some((t, rb)) = sh.depths.take() {
            Self::drop_target(gl, t);
            gl.delete_renderbuffer(rb);
        }
        let [first, second] = sh
            .ink
            .take()
            .map_or([None, None], |[a, b]| [Some(a), Some(b)]);
        for [a, b] in sh.soft.drain(..) {
            Self::drop_target(gl, a);
            Self::drop_target(gl, b);
        }
        for t in [
            sh.raw.take(),
            sh.ao.take(),
            sh.rays.take(),
            sh.graded.take(),
            sh.focused.take(),
            first,
            second,
        ]
        .into_iter()
        .flatten()
        {
            Self::drop_target(gl, t);
        }
        sh.size = (0, 0);
    }

    /// SPEC-I.3.1 to SPEC-I.3.3 and SPEC-I.3.7: the pass before the layer,
    /// then the shadow in corners and the shafts it gives, and in ABI 1.9 a
    /// TOON's lines (SPEC-L.7.3). Whether each was made: (corners, shafts,
    /// lines).
    #[allow(clippy::too_many_arguments)]
    unsafe fn shade_passes(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        scale: f32,
        layer: &Layer,
        lots: &[(Lot, Ready)],
        textures: [Option<gles::Texture>; 2],
        shade: &vy_dl::Shade,
        toon: Option<&vy_dl::Toon>,
    ) -> Result<(bool, bool, bool), GlError> {
        self.ensure_post(gl, w, h)?;
        self.ensure_shading(gl, w, h)?;
        let sc = layer.scene;
        let post = self.post.as_ref().expect("made above");
        let sh = post.shade.as_ref().expect("made above");
        let (depths, _) = sh.depths.as_ref().expect("made above");
        // SPEC-I.3.1: the pass, one sample at each pixel's centre.
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(depths.fbo));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.disable(gles::BLEND);
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        gl.clear_color(0.0, 0.0, 0.0, 0.0);
        gl.clear_depth_f32(1.0);
        gl.clear(gles::COLOR_BUFFER_BIT | gles::DEPTH_BUFFER_BIT);
        let p = sh.depths_program;
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&sc.view));
        gl.uniform_matrix_4_f32_slice(at("u_proj").as_ref(), false, &projection(sc, w, h, scale));
        // SPEC-L.3.1: a BEND bent here too.
        let mut common = Common::new(gl, p, textures);
        // SPEC-L.21.2: a CUT's holes in the pass. Nothing on unit 0 until
        // a CUT binds its image: the pass's own texture, which it draws
        // into, may lie there from the frame before, and WebGL 2 refuses a
        // draw that could read what it writes (INVALID_OPERATION).
        gl.uniform_1_i32(at("u_tex").as_ref(), 0);
        gl.bind_texture(gles::TEXTURE_2D, None);
        let mut unlined = Said::of(gl, p, "u_unlined");
        for (lot, it) in lots {
            if it.unlit || it.blend.is_some() || !lot.seen(EYE) {
                continue;
            }
            common.say(gl, it.row, it.wind);
            common.holes(gl, it.cut.as_ref().map(|(_, holes)| holes));
            unlined.int(gl, i32::from(it.unlined));
            if let Some((t, _)) = &it.cut {
                gl.bind_texture(gles::TEXTURE_2D, Some(*t));
            }
            lot.draw(gl, &it.draw, EYE, common.first.as_ref());
        }
        gl.bind_vertex_array(None);
        gl.disable(gles::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        let screen = |p: gles::Program, into: &Target| {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_f32(at("u_scale").as_ref(), scale);
            gl.uniform_1_f32(at("u_focal").as_ref(), sc.focal);
            gl.uniform_2_f32(at("u_centre").as_ref(), sc.centre[0], sc.centre[1]);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(depths.tex));
            gl.uniform_1_i32(at("u_depths").as_ref(), 0);
        };
        let corners = shade.ao_strength > 0.0;
        if corners {
            let (raw, ao) = (
                sh.raw.as_ref().expect("made"),
                sh.ao.as_ref().expect("made"),
            );
            let p = sh.occlusion;
            screen(p, raw);
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_1_f32(at("u_near").as_ref(), sc.near);
            gl.uniform_1_f32(at("u_radius").as_ref(), shade.ao_radius);
            gl.uniform_1_f32(at("u_strength").as_ref(), shade.ao_strength);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
            let p = sh.smooth;
            screen(p, ao);
            gl.active_texture(gles::TEXTURE1);
            gl.bind_texture(gles::TEXTURE_2D, Some(raw.tex));
            gl.uniform_1_i32(gl.get_uniform_location(p, "u_raw").as_ref(), 1);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        // SPEC-I.3.7: the shafts, when the sun is in front of the eye.
        let l = scene3d::sun_in_eye(sc);
        let rays = shade.shafts > 0.0 && l[2] > 0.0;
        if rays {
            let p = sh.shafts;
            screen(p, sh.rays.as_ref().expect("made"));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_3_f32(at("u_l").as_ref(), l[0], l[1], l[2]);
            gl.uniform_2_f32(
                at("u_q").as_ref(),
                scale * (sc.centre[0] + sc.focal * l[0] / l[2]),
                scale * (sc.centre[1] - sc.focal * l[1] / l[2]),
            );
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        // SPEC-L.7.3: the edges, widened to W pixels along the rows and
        // then the columns.
        let toon = toon.filter(|t| t.ink > 0.0);
        if let Some(t) = toon {
            let [first, second] = sh.ink.as_ref().expect("made");
            let p = sh.edges;
            screen(p, first);
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_1_f32(at("u_edge").as_ref(), t.edge);
            gl.uniform_1_i32(at("u_creases").as_ref(), i32::from(t.crease > 0.0));
            gl.uniform_1_f32(at("u_cos").as_ref(), t.crease.to_radians().cos());
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
            let width = ((t.ink * scale + 0.5).floor() as i32).max(1);
            let p = sh.widen;
            for (from, into, step) in [(first, second, (1, 0)), (second, first, (0, 1))] {
                gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
                gl.viewport(0, 0, into.w, into.h);
                gl.use_program(Some(p));
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
                gl.uniform_2_i32(at("u_step").as_ref(), step.0, step.1);
                gl.uniform_1_i32(at("u_a").as_ref(), (width - 1) / 2);
                gl.uniform_1_i32(at("u_b").as_ref(), width / 2);
                gl.active_texture(gles::TEXTURE0);
                gl.bind_texture(gles::TEXTURE_2D, Some(from.tex));
                gl.uniform_1_i32(at("u_src").as_ref(), 0);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
            }
        }
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok((corners, rays, toon.is_some()))
    }

    /// SPEC-L.7.4: the lines of the pass before the layer into the frame
    /// that is bound: every sample of a pixel on one its colour, and the
    /// lesser of its depth and the line's.
    /// `shaft` is what the shafts' picture will be multiplied by, 0 without.
    unsafe fn lay_lines(
        &self,
        gl: &dyn gles::Gl,
        sc: &vy_dl::Scene,
        rgb: [f32; 3],
        exposure: f32,
        shaft: Option<[f32; 3]>,
    ) {
        let Some(post) = &self.post else { return };
        let Some(sh) = &post.shade else { return };
        let Some([on, _]) = &sh.ink else { return };
        let p = sh.ink_program;
        gl.use_program(Some(p));
        gl.bind_vertex_array(Some(post.vao));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.active_texture(gles::TEXTURE0 + INK_UNIT);
        gl.bind_texture(gles::TEXTURE_2D, Some(on.tex));
        gl.uniform_1_i32(at("u_ink").as_ref(), INK_UNIT as i32);
        gl.active_texture(gles::TEXTURE0);
        gl.uniform_3_f32(at("u_ink_rgb").as_ref(), rgb[0], rgb[1], rgb[2]);
        gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
        let (rays, k) = match (shaft, &sh.rays) {
            (Some(k), Some(r)) => (r.tex, k),
            _ => (on.tex, [0.0; 3]),
        };
        gl.uniform_3_f32(at("u_shaft").as_ref(), k[0], k[1], k[2]);
        gl.active_texture(gles::TEXTURE0 + INK_UNIT + 1);
        gl.bind_texture(gles::TEXTURE_2D, Some(rays));
        gl.uniform_1_i32(at("u_shafts").as_ref(), INK_UNIT as i32 + 1);
        gl.active_texture(gles::TEXTURE0);
        let (n, f) = (sc.near, sc.far);
        gl.uniform_2_f32(
            at("u_depth").as_ref(),
            (f + n) / (f - n),
            -2.0 * f * n / (f - n),
        );
        gl.disable(gles::BLEND);
        // The colour whatever stands there, and then the depth where the
        // line is the nearer.
        gl.depth_mask(false);
        gl.depth_func(gles::ALWAYS);
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
        gl.depth_mask(true);
        gl.depth_func(gles::LESS);
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
    }

    /// SPEC-H.3.3 to SPEC-H.3.5: the multisampled frame in linear light
    /// resolved, its glow made, and the curve drawn into `target`.
    #[allow(clippy::too_many_arguments)]
    unsafe fn finish_linear(
        &mut self,
        gl: &dyn gles::Gl,
        msaa: gles::Framebuffer,
        target: gles::Framebuffer,
        w: u32,
        h: u32,
        look: &vy_dl::Look,
        shafts: Option<[f32; 3]>,
        grade: Option<&vy_dl::Grade>,
        focus: Option<(vy_dl::Focus, f32)>,
        toon: bool,
    ) -> Result<(), GlError> {
        self.ensure_post(gl, w, h)?;
        if toon {
            let post = self.post.as_mut().expect("made above");
            if post.bytes.is_none() {
                let (w, h) = (w as i32, h as i32);
                let (format, kind) = (gles::RGBA8, gles::UNSIGNED_BYTE);
                post.bytes = Some(Self::target_of(gl, w, h, format, gles::RGBA, kind)?);
            }
        }
        if grade.is_some() {
            self.ensure_shading(gl, w, h)?;
        }
        let post = self.post.as_ref().expect("made above");
        let hdr = post.hdr.as_ref().expect("made above");
        // The finished picture goes by the evened edges (SPEC-L.7.5).
        let bytes = post.bytes.as_ref().filter(|_| toon);
        let page = bytes.map_or(target, |b| b.fbo);
        // SPEC-I.3.7: the shafts' picture and what it is multiplied by, or
        // the frame itself and 0.
        let rays = post.shade.as_ref().and_then(|sh| sh.rays.as_ref());
        let (rays_tex, shaft) = match (shafts, rays) {
            (Some(k), Some(r)) => (r.tex, k),
            _ => (hdr.tex, [0.0; 3]),
        };
        // The samples' mean: GL's resolve of the half floats.
        gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(hdr.fbo));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            gles::COLOR_BUFFER_BIT,
            gles::NEAREST,
        );
        gl.disable(gles::BLEND);
        gl.disable(gles::DEPTH_TEST);
        gl.bind_vertex_array(Some(post.vao));
        gl.active_texture(gles::TEXTURE0);
        let pass = |program: gles::Program, into: &Target| {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(into.fbo));
            gl.viewport(0, 0, into.w, into.h);
            gl.use_program(Some(program));
            let at = |name: &str| gl.get_uniform_location(program, name);
            gl.uniform_2_i32(at("u_size").as_ref(), into.w, into.h);
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
        };
        // ABI 1.9: a FOCUS's soft part, and the pixels moved towards it
        // with the shafts and the lines in them (SPEC-L.9.2, SPEC-L.9.3);
        // the glow and the curve read those as they are (SPEC-L.9.4).
        let shading = post.shade.as_ref();
        let focused = match (focus, shading) {
            (Some((f, far)), Some(sh)) if f.blur > 0.0 && sh.focused.is_some() => {
                let depths = &sh.depths.as_ref().expect("made with the shading").0;
                let into_focused = sh.focused.as_ref().expect("checked above");
                let n = usize::from(f.size).clamp(1, sh.soft.len());
                let setup = |p: gles::Program, into: &Target, level: Option<gles::Texture>| {
                    pass(p, into);
                    let at = |name: &str| gl.get_uniform_location(p, name);
                    gl.uniform_1_f32(at("u_exposure").as_ref(), look.exposure);
                    gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
                    gl.uniform_4_f32(at("u_focus").as_ref(), f.distance, f.sharp, f.range, f.blur);
                    gl.uniform_1_f32(at("u_far").as_ref(), far);
                    gl.active_texture(gles::TEXTURE0 + 5);
                    gl.bind_texture(gles::TEXTURE_2D, Some(depths.tex));
                    gl.uniform_1_i32(at("u_depths").as_ref(), 5);
                    gl.active_texture(gles::TEXTURE6);
                    gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
                    gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
                    gl.active_texture(gles::TEXTURE1);
                    gl.bind_texture(gles::TEXTURE_2D, level);
                    gl.uniform_1_i32(at("u_level").as_ref(), 1);
                    gl.active_texture(gles::TEXTURE0);
                    gl.bind_texture(gles::TEXTURE_2D, Some(hdr.tex));
                };
                // The sizes, each half the one before ...
                setup(sh.focus_first, &sh.soft[0][0], None);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                for k in 1..n {
                    setup(sh.focus_down, &sh.soft[k][0], Some(sh.soft[k - 1][0].tex));
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
                // ... the last blurred along the rows into its second
                // texture and along the columns back ...
                let [down, across] = &sh.soft[n - 1];
                for (from, into, step) in [(down, across, (1, 0)), (across, down, (0, 1))] {
                    setup(sh.focus_blur, into, Some(from.tex));
                    let at = |name: &str| gl.get_uniform_location(sh.focus_blur, name);
                    gl.uniform_2_i32(at("u_step").as_ref(), step.0, step.1);
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
                // ... and read bilinearly at each pixel.
                setup(sh.focus_apply, into_focused, Some(down.tex));
                let at = |name: &str| gl.get_uniform_location(sh.focus_apply, name);
                gl.uniform_1_f32(at("u_div").as_ref(), (1u32 << n) as f32);
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                Some(into_focused.tex)
            }
            _ => None,
        };
        // What the glow and the curve read: the frame times the exposure
        // with the shafts, or the moved pixels as they are.
        let (from, exposure, shaft) = match focused {
            Some(tex) => (tex, 1.0, [0.0; 3]),
            None => (hdr.tex, look.exposure, shaft),
        };
        if look.bloom > 0.0 {
            // The sizes, each half the one before (SPEC-H.3.4) ...
            let mut src = from;
            for (k, [down, _]) in post.levels.iter().enumerate() {
                let p = post.down;
                pass(p, down);
                let at = |name: &str| gl.get_uniform_location(p, name);
                gl.uniform_1_i32(at("u_first").as_ref(), i32::from(k == 0));
                gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
                gl.uniform_1_f32(at("u_from").as_ref(), look.bloom_from);
                gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
                gl.active_texture(gles::TEXTURE6);
                gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
                gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
                gl.active_texture(gles::TEXTURE0);
                gl.bind_texture(gles::TEXTURE_2D, Some(src));
                gl.draw_arrays(gles::TRIANGLES, 0, 3);
                src = down.tex;
            }
            // ... then each blurred: along the rows into its second
            // texture, and along the columns back into its first.
            let b = post.blur;
            for [down, across] in &post.levels {
                for (from, into, step) in [(down, across, (1, 0)), (across, down, (0, 1))] {
                    pass(b, into);
                    gl.uniform_2_i32(
                        gl.get_uniform_location(b, "u_step").as_ref(),
                        step.0,
                        step.1,
                    );
                    gl.bind_texture(gles::TEXTURE_2D, Some(from.tex));
                    gl.draw_arrays(gles::TRIANGLES, 0, 3);
                }
            }
        }
        let p = post.composite;
        // With a GRADE the finished picture is sharpened after (SPEC-I.3.8).
        let graded = grade.and_then(|_| post.shade.as_ref().and_then(|sh| sh.graded.as_ref()));
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(graded.map_or(page, |g| g.fbo)));
        gl.viewport(0, 0, w as i32, h as i32);
        gl.use_program(Some(p));
        let at = |name: &str| gl.get_uniform_location(p, name);
        gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
        gl.uniform_1_f32(at("u_exposure").as_ref(), exposure);
        gl.uniform_1_f32(at("u_bloom").as_ref(), look.bloom);
        gl.uniform_3_f32(at("u_shaft").as_ref(), shaft[0], shaft[1], shaft[2]);
        gl.active_texture(gles::TEXTURE6);
        gl.bind_texture(gles::TEXTURE_2D, Some(rays_tex));
        gl.uniform_1_i32(at("u_shafts").as_ref(), 6);
        let g = grade.copied().unwrap_or(vy_dl::Grade {
            saturation: 1.0,
            contrast: 1.0,
            warmth: 0.0,
            vignette: 0.0,
            sharpen: 0.0,
        });
        gl.uniform_1_i32(at("u_grade").as_ref(), i32::from(graded.is_some()));
        gl.uniform_1_f32(at("u_saturation").as_ref(), g.saturation);
        gl.uniform_1_f32(at("u_contrast").as_ref(), g.contrast);
        gl.uniform_1_f32(at("u_warmth").as_ref(), g.warmth);
        gl.uniform_1_f32(at("u_vignette").as_ref(), g.vignette);
        gl.active_texture(gles::TEXTURE0);
        gl.bind_texture(gles::TEXTURE_2D, Some(from));
        gl.uniform_1_i32(at("u_hdr").as_ref(), 0);
        for (k, [down, _]) in post.levels.iter().enumerate() {
            gl.active_texture(gles::TEXTURE1 + k as u32);
            gl.bind_texture(gles::TEXTURE_2D, Some(down.tex));
            gl.uniform_1_i32(at(&format!("u_level[{k}]")).as_ref(), 1 + k as i32);
        }
        gl.draw_arrays(gles::TRIANGLES, 0, 3);
        if let (Some(src), Some(sh)) = (graded, post.shade.as_ref()) {
            // SPEC-I.3.8: sharpened, held to 0-1, into the page.
            let p = sh.sharpen;
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(page));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
            gl.uniform_1_f32(at("u_sharpen").as_ref(), g.sharpen);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(src.tex));
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        if let Some(b) = bytes {
            let p = post.even;
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(target));
            gl.viewport(0, 0, w as i32, h as i32);
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            gl.uniform_2_i32(at("u_size").as_ref(), w as i32, h as i32);
            gl.active_texture(gles::TEXTURE0);
            gl.bind_texture(gles::TEXTURE_2D, Some(b.tex));
            gl.uniform_1_i32(at("u_src").as_ref(), 0);
            gl.draw_arrays(gles::TRIANGLES, 0, 3);
        }
        gl.active_texture(gles::TEXTURE0);
        gl.bind_vertex_array(None);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        Ok(())
    }

    /// A shadow map of `SIDE` x `SIDE` depths with its framebuffer
    /// (SPEC-D.7.5, SPEC-L.25.1).
    unsafe fn new_shadow_map(
        gl: &dyn gles::Gl,
    ) -> Result<(gles::Texture, gles::Framebuffer), GlError> {
        let shadow_map = gl.create_texture().map_err(GlError::Setup)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(shadow_map));
        gl.tex_image_2d(
            gles::TEXTURE_2D,
            0,
            gles::DEPTH_COMPONENT32F as i32,
            SIDE,
            SIDE,
            0,
            gles::DEPTH_COMPONENT,
            gles::FLOAT,
            gles::PixelUnpackData::Slice(None),
        );
        for (k, v) in [
            // Compared where it is read, and the comparisons blended.
            (gles::TEXTURE_MIN_FILTER, gles::LINEAR),
            (gles::TEXTURE_MAG_FILTER, gles::LINEAR),
            (gles::TEXTURE_COMPARE_MODE, gles::COMPARE_REF_TO_TEXTURE),
            (gles::TEXTURE_COMPARE_FUNC, gles::LEQUAL),
            (gles::TEXTURE_WRAP_S, gles::CLAMP_TO_EDGE),
            (gles::TEXTURE_WRAP_T, gles::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        // Not left where it was made: a mesh with no image binds nothing, and
        // WebGL 2 refuses a draw whose ordinary sampler has a texture that
        // compares on its unit, used or not (INVALID_OPERATION), where
        // desktop GL draws.
        gl.bind_texture(gles::TEXTURE_2D, None);
        let shadow_fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(shadow_fbo));
        gl.framebuffer_texture_2d(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::TEXTURE_2D,
            Some(shadow_map),
            0,
        );
        gl.draw_buffers(&[gles::NONE]);
        gl.read_buffer(gles::NONE);
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        if status != gles::FRAMEBUFFER_COMPLETE {
            return Err(GlError::Setup(format!(
                "the shadow map's framebuffer 0x{status:04X}"
            )));
        }
        Ok((shadow_map, shadow_fbo))
    }

    unsafe fn ensure_msaa(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<gles::Framebuffer, GlError> {
        if let Some(m) = self
            .msaa
            .as_ref()
            .filter(|m| (m.w, m.h, m.hdr) == (w, h, hdr))
        {
            return Ok(m.fbo);
        }
        if let Some(m) = self.msaa.take() {
            Self::drop_msaa(gl, m);
        }
        let (m, status) = Self::new_msaa(gl, w, h, hdr)?;
        let fbo = m.fbo;
        self.msaa = Some(m);
        if status != gles::FRAMEBUFFER_COMPLETE {
            if hdr {
                // A context that cannot draw half floats draws the layers
                // without a LOOK; the CPU draws those with one.
                return Err(GlError::Unsupported("a multisampled frame of half floats"));
            }
            return Err(GlError::Setup(format!(
                "no 4 x multisampled framebuffer: 0x{status:04X}"
            )));
        }
        Ok(fbo)
    }

    /// A MIRROR's frame and the texture it is resolved into, `w` x `h`,
    /// in half floats (SPEC-L.23.1): the frame's framebuffer and the
    /// texture's.
    unsafe fn ensure_mirror(
        &mut self,
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
    ) -> Result<(gles::Framebuffer, gles::Framebuffer, gles::Texture), GlError> {
        if let Some((m, t)) = self.mirror.as_ref().filter(|(m, _)| (m.w, m.h) == (w, h)) {
            return Ok((m.fbo, t.fbo, t.tex));
        }
        if let Some((m, t)) = self.mirror.take() {
            Self::drop_msaa(gl, m);
            Self::drop_target(gl, t);
        }
        let (m, status) = Self::new_msaa(gl, w, h, true)?;
        if status != gles::FRAMEBUFFER_COMPLETE {
            Self::drop_msaa(gl, m);
            return Err(GlError::Unsupported("a multisampled frame of half floats"));
        }
        let t = Self::target(gl, w as i32, h as i32, false)?;
        let out = (m.fbo, t.fbo, t.tex);
        self.mirror = Some((m, t));
        Ok(out)
    }

    /// A 4 x multisampled frame of `w` x `h`, of half floats when `hdr`,
    /// with its depth, and what GL says of its framebuffer.
    unsafe fn new_msaa(
        gl: &dyn gles::Gl,
        w: u32,
        h: u32,
        hdr: bool,
    ) -> Result<(Msaa, u32), GlError> {
        let color = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(color));
        let format = if hdr { gles::RGBA16F } else { gles::RGBA8 };
        gl.renderbuffer_storage_multisample(gles::RENDERBUFFER, 4, format, w as i32, h as i32);
        let depth = gl.create_renderbuffer().map_err(GlError::Setup)?;
        gl.bind_renderbuffer(gles::RENDERBUFFER, Some(depth));
        gl.renderbuffer_storage_multisample(
            gles::RENDERBUFFER,
            4,
            gles::DEPTH_COMPONENT24,
            w as i32,
            h as i32,
        );
        let fbo = gl.create_framebuffer().map_err(GlError::Setup)?;
        gl.bind_framebuffer(gles::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::COLOR_ATTACHMENT0,
            gles::RENDERBUFFER,
            Some(color),
        );
        gl.framebuffer_renderbuffer(
            gles::FRAMEBUFFER,
            gles::DEPTH_ATTACHMENT,
            gles::RENDERBUFFER,
            Some(depth),
        );
        let status = gl.check_framebuffer_status(gles::FRAMEBUFFER);
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        gl.bind_renderbuffer(gles::RENDERBUFFER, None);
        Ok((
            Msaa {
                fbo,
                buffers: [color, depth],
                w,
                h,
                hdr,
            },
            status,
        ))
    }

    /// The buffers of model `id` of `images`, made the first time it is
    /// drawn.
    unsafe fn model(
        &mut self,
        gl: &dyn gles::Gl,
        cache: u64,
        id: u32,
        model: &crate::Model,
    ) -> Result<(gles::VertexArray, i32), GlError> {
        let frame = self.frame;
        if let Some(g) = self.models.get_mut(&(cache, id)) {
            g.used = frame;
            return Ok((g.vao, g.count));
        }
        // A model with a skin too: its joints and weights go in a buffer
        // of their own below.
        let bytes = model.plain_bytes();
        let n = model.positions.len();
        let header = m3::MODEL_HEADER_BYTES as usize;
        let vertex = m3::VERTEX_BYTES as usize;
        let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
        gl.bind_vertex_array(Some(vao));
        let vbo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(
            gles::ARRAY_BUFFER,
            &bytes[header..header + vertex * n],
            gles::STATIC_DRAW,
        );
        let ibo = gl.create_buffer().map_err(GlError::Draw)?;
        gl.bind_buffer(gles::ELEMENT_ARRAY_BUFFER, Some(ibo));
        gl.buffer_data_u8_slice(
            gles::ELEMENT_ARRAY_BUFFER,
            &bytes[header + vertex * n..],
            gles::STATIC_DRAW,
        );
        let stride = vertex as i32;
        for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_f32(i as u32, size, gles::FLOAT, false, stride, offset);
        }
        // The colour: three bytes over 255 (SPEC-D.5.1).
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_f32(3, 3, gles::UNSIGNED_BYTE, true, stride, 32);
        let mut buffers = vec![vbo, ibo];
        // A skin's joints as floats and weights over 255 (SPEC-L.2.1).
        if let Some(skin) = &model.skin {
            let bytes: Vec<u8> = skin
                .of
                .iter()
                .zip(&skin.weights)
                .flat_map(|(a, b)| a.iter().chain(b).copied())
                .collect();
            let sbo = gl.create_buffer().map_err(GlError::Draw)?;
            gl.bind_buffer(gles::ARRAY_BUFFER, Some(sbo));
            gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STATIC_DRAW);
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 4, gles::UNSIGNED_BYTE, false, 8, 0);
            gl.enable_vertex_attrib_array(5);
            gl.vertex_attrib_pointer_f32(5, 4, gles::UNSIGNED_BYTE, true, 8, 4);
            buffers.push(sbo);
        }
        gl.bind_vertex_array(None);
        let count = model.indices.len() as i32;
        self.models.insert(
            (cache, id),
            GpuModel {
                vao,
                buffers,
                count,
                used: frame,
            },
        );
        Ok((vao, count))
    }

    /// The vertices of `drawn`'s `SPARKS` and `TRAIL`, as the reference
    /// makes them (SPEC-L.5.1, SPEC-L.5.2), each triangle's three in order
    /// in one buffer for the frame, a model's 36 bytes a vertex with its
    /// alpha in the fourth colour byte (SPEC-L.5.3). Each made drawn is
    /// given its stretch, and everything else `None`.
    unsafe fn made(
        &mut self,
        gl: &dyn gles::Gl,
        drawn: &[scene3d::Drawn],
    ) -> Result<Vec<Option<Draw>>, GlError> {
        if drawn.iter().all(|d| d.made.is_none()) {
            return Ok(vec![None; drawn.len()]);
        }
        let (vao, vbo) = match self.made {
            Some(m) => m,
            None => {
                let vao = gl.create_vertex_array().map_err(GlError::Draw)?;
                let vbo = gl.create_buffer().map_err(GlError::Draw)?;
                gl.bind_vertex_array(Some(vao));
                gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
                let stride = m3::VERTEX_BYTES as i32;
                for (i, (size, offset)) in [(3, 0), (3, 12), (2, 24)].into_iter().enumerate() {
                    gl.enable_vertex_attrib_array(i as u32);
                    gl.vertex_attrib_pointer_f32(
                        i as u32,
                        size,
                        gles::FLOAT,
                        false,
                        stride,
                        offset,
                    );
                }
                gl.enable_vertex_attrib_array(3);
                gl.vertex_attrib_pointer_f32(3, 4, gles::UNSIGNED_BYTE, true, stride, 32);
                gl.bind_vertex_array(None);
                self.made = Some((vao, vbo));
                (vao, vbo)
            }
        };
        let mut bytes: Vec<u8> = Vec::new();
        let mut out = Vec::with_capacity(drawn.len());
        let mut first = 0i32;
        for d in drawn {
            if d.made.is_none() {
                out.push(None);
                continue;
            }
            let m = &d.model;
            for &i in &m.indices {
                let i = usize::from(i);
                for v in m.positions[i].iter().chain(&m.normals[i]).chain(&m.uvs[i]) {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
                bytes.extend_from_slice(&m.colors[i]);
                bytes.push(d.alphas[i]);
            }
            let count = m.indices.len() as i32;
            out.push(Some(Draw {
                vao,
                count,
                first: Some(first),
            }));
            first += count;
        }
        gl.bind_buffer(gles::ARRAY_BUFFER, Some(vbo));
        gl.buffer_data_u8_slice(gles::ARRAY_BUFFER, &bytes, gles::STREAM_DRAW);
        gl.bind_buffer(gles::ARRAY_BUFFER, None);
        Ok(out)
    }

    /// The joints of `drawn`'s `BEND` in a texture of 32-bit floats, bound
    /// to [`JOINTS_UNIT`], one after the other along the rows in their order
    /// and three texels a joint, the rows of its 3 x 4 matrix (SPEC-L.3.1).
    /// Each `BEND` is given the texel its first joint starts at, and
    /// everything else -1. The texture is made the first time, with a row
    /// of zeros when the frame has no `BEND`: the programs
    /// sample it, and no other texture may stand in, since the shadow map
    /// would be read where it is drawn (WebGL refuses such a loop).
    unsafe fn joints(
        &mut self,
        gl: &dyn gles::Gl,
        drawn: &[scene3d::Drawn],
    ) -> Result<Vec<i32>, GlError> {
        let mut rows = Vec::with_capacity(drawn.len());
        let mut data: Vec<f32> = Vec::new();
        for d in drawn {
            match d.joints {
                Some(joints) => {
                    // Its first texel, four floats each.
                    rows.push((data.len() / 4) as i32);
                    data.extend(joints.iter().flatten());
                }
                None => rows.push(-1),
            }
        }
        if data.is_empty() && self.joints.is_some() {
            return Ok(rows);
        }
        gles::floats(
            gl,
            &mut self.joints,
            JOINTS_UNIT,
            data,
            JOINT_TEXELS,
            JOINT_ROWS,
        )
        .map_err(GlError::Draw)?;
        Ok(rows)
    }

    /// The texture of resource `id`, with the smaller sizes the reference
    /// makes and keeps with the image (SPEC-D.7.3).
    unsafe fn image(
        &mut self,
        gl: &dyn gles::Gl,
        images: &ImageCache,
        id: u16,
        srgb: bool,
    ) -> Result<gles::Texture, GlError> {
        let cache = images.id();
        let frame = self.frame;
        if let Some((t, used)) = self.images.get_mut(&(cache, id, srgb)) {
            *used = frame;
            return Ok(*t);
        }
        let Some(mips) = images.mips(id) else {
            return Err(GlError::Unsupported("an image that is not decoded"));
        };
        let t = gl.create_texture().map_err(GlError::Draw)?;
        gl.bind_texture(gles::TEXTURE_2D, Some(t));
        gl.pixel_store_i32(gles::UNPACK_ALIGNMENT, 1);
        gl.pixel_store_i32(gles::UNPACK_ROW_LENGTH, 0);
        // Every size RGBA, as the image itself is kept: a texture's sizes
        // share one format. A `MESH` takes the colour, a `GLASS` the alpha
        // too (SPEC-H.3.2).
        for level in 0..mips.levels() {
            let side = mips.side(level);
            let rgba: Vec<u8>;
            let data = match level {
                0 => &mips.base.data[..],
                l => {
                    rgba = mips.mips.smaller[l - 1]
                        .1
                        .iter()
                        .flatten()
                        .copied()
                        .collect();
                    &rgba[..]
                }
            };
            gl.tex_image_2d(
                gles::TEXTURE_2D,
                level as i32,
                if srgb {
                    gles::SRGB8_ALPHA8
                } else {
                    gles::RGBA8
                } as i32,
                side as i32,
                side as i32,
                0,
                gles::RGBA,
                gles::UNSIGNED_BYTE,
                gles::PixelUnpackData::Slice(Some(data)),
            );
        }
        for (k, v) in [
            (gles::TEXTURE_MIN_FILTER, gles::LINEAR_MIPMAP_LINEAR),
            (gles::TEXTURE_MAG_FILTER, gles::LINEAR),
            (gles::TEXTURE_WRAP_S, gles::REPEAT),
            (gles::TEXTURE_WRAP_T, gles::REPEAT),
        ] {
            gl.tex_parameter_i32(gles::TEXTURE_2D, k, v as i32);
        }
        gl.tex_parameter_i32(
            gles::TEXTURE_2D,
            gles::TEXTURE_MAX_LEVEL,
            (mips.levels() - 1) as i32,
        );
        self.images.insert((cache, id, srgb), (t, frame));
        Ok(t)
    }

    /// Draws the first `meshes` meshes of `layer` into `target` (the
    /// page's framebuffer, `w` x `h` physical pixels at `scale`), the whole
    /// of it, before the list's 2D part.
    ///
    /// # Safety
    /// `gl` must be current on this thread, and `target` a framebuffer of
    /// that size.
    #[allow(clippy::too_many_arguments)]
    pub(crate) unsafe fn draw(
        &mut self,
        gl: &dyn gles::Gl,
        target: gles::Framebuffer,
        w: u32,
        h: u32,
        scale: f32,
        layer: &Layer,
        meshes: usize,
        images: &ImageCache,
    ) -> Result<(), GlError> {
        let cache = images.id();
        let sc = layer.scene;
        let drawn = &layer.meshes[..meshes.min(layer.meshes.len())];
        let linear = layer.look.is_some();
        let msaa = self.ensure_msaa(gl, w, h, linear)?;
        let sun = Sun::new(sc);
        let light = light(&sun);
        let shadows = drawn.iter().any(|d| d.casts()) && drawn.iter().any(|d| d.receives());
        gl.disable(gles::SCISSOR_TEST);
        gl.disable(gles::BLEND);
        gl.disable(gles::CULL_FACE);
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        // SPEC-L.5.3: the vertices of the frame's SPARKS and TRAIL, as the
        // reference makes them, in one buffer.
        let made = self.made(gl, drawn)?;
        // SPEC-L.3.1: the joints of the frame's BEND, one after the other.
        let rows = self.joints(gl, drawn)?;
        // SPEC-D.7.5: the sun's shadow map; and a FAR's, where the first
        // does not reach (SPEC-L.25.1).
        let far = layer
            .far
            .filter(|_| shadows)
            .map(|f| (f, Sun::new(&scene3d::far_scene(sc, &f))));
        // What is drawn alike in one call, of what each pass sees.
        let maps = [shadows.then_some(&sun), far.as_ref().map(|f| &f.1)];
        // With a MIRROR its image, of what the eye's water may read.
        let pool = mirrored(layer, drawn, (w, h, scale));
        let seen = seen(layer, drawn, images, (w, h, scale), pool, maps);
        let (lots, data) = lots(drawn, &seen);
        gles::floats(
            gl,
            &mut self.instances,
            INSTANCES_UNIT,
            data,
            JOINT_TEXELS,
            INSTANCE_ROWS,
        )
        .map_err(GlError::Draw)?;
        let textures = [self.joints, self.instances].map(|t| t.map(|(t, _)| t));
        let mut ready = Vec::with_capacity(lots.len());
        for lot in lots {
            let d = &drawn[lot.of];
            let draw = match (d.source, made[lot.of]) {
                (Some(source), _) => {
                    let (vao, count) = self.model(gl, cache, d.mesh.model, source)?;
                    Draw {
                        vao,
                        count,
                        first: None,
                    }
                }
                (None, Some(draw)) => draw,
                (None, None) => unreachable!("a drawn without a model is made"),
            };
            // SPEC-L.21: the image and the edge of a CUT, the texture the
            // layer's program reads too.
            let cut = match layer.cut_for(d) {
                Some((_, holes)) => Some((self.image(gl, images, d.mesh.image, linear)?, holes)),
                None => None,
            };
            let unlit = i32::from(d.mesh.flags) & m3::UNLIT != 0;
            let image = match d.image {
                Some(_) => Some(self.image(gl, images, d.mesh.image, linear)?),
                None => None,
            };
            // SPEC-L.19.1: a lit MESH whose image has a MATTER, its map.
            let matter = layer
                .matter_of(d.mesh.image)
                .filter(|_| d.blend.is_none() && !unlit && image.is_some());
            let matter = match matter {
                Some(m) => Some((self.image(gl, images, m.map, linear)?, m.glow)),
                None => None,
            };
            let it = Ready {
                draw,
                row: rows[lot.of],
                wind: layer.wind_for(d),
                cut,
                unlit,
                unlined: d.unlined(),
                blend: d.blend,
                image,
                matter,
            };
            ready.push((lot, it));
        }
        let lots = ready;
        let far = far.map(|(f, fs)| (f, self::light(&fs)));
        if far.is_some() {
            self.far_used = self.frame;
        }
        let far_map = match far {
            Some(_) => Some(match self.far_map {
                Some(m) => m,
                None => {
                    let m = Self::new_shadow_map(gl)?;
                    self.far_map = Some(m);
                    m
                }
            }),
            None => None,
        };
        let mut maps = vec![(self.shadow_fbo, light, NEAR_MAP)];
        if let (Some((_, fl)), Some((_, fbo))) = (far, far_map) {
            maps.push((fbo, fl, FAR_MAP));
        }
        for (map_fbo, map_light, pass) in maps.into_iter().filter(|_| shadows) {
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(map_fbo));
            gl.viewport(0, 0, SIDE, SIDE);
            gl.clear_depth_f32(1.0);
            gl.clear(gles::DEPTH_BUFFER_BIT);
            // What is whole first, and then what a CUT has made holes in
            // (SPEC-L.21.2): which is drawn first is nothing to a map.
            for (p, holes) in [
                (self.shadow_program, false),
                (self.shadow_cut_program, true),
            ] {
                let its = |(lot, it): &&(Lot, Ready)| it.cut.is_some() == holes && lot.seen(pass);
                let mut its = lots.iter().filter(its).peekable();
                if its.peek().is_none() {
                    continue;
                }
                gl.use_program(Some(p));
                gl.uniform_matrix_4_f32_slice(
                    gl.get_uniform_location(p, "u_light").as_ref(),
                    false,
                    &map_light,
                );
                let mut common = Common::new(gl, p, textures);
                let mut cut_at = Said::of(gl, p, "u_cut");
                gl.uniform_1_i32(gl.get_uniform_location(p, "u_tex").as_ref(), 0);
                for (lot, it) in its {
                    common.say(gl, it.row, it.wind);
                    if let Some((t, holes)) = &it.cut {
                        cut_at.float(gl, holes.edges[0]);
                        gl.bind_texture(gles::TEXTURE_2D, Some(*t));
                    }
                    lot.draw(gl, &it.draw, pass, common.first.as_ref());
                }
            }
        }
        // ABI 1.6: the pass before the layer, the shadow in corners and the
        // shafts (SPEC-I.3.1 to SPEC-I.3.3, SPEC-I.3.7).
        // In ABI 1.9 a TOON with lines draws the pass too (SPEC-L.7.3).
        let shade = layer.shade.filter(|_| linear);
        let (corners, rays, lines) = if linear && layer.needs_depths() {
            let none = vy_dl::Shade {
                ao_radius: 0.0,
                ao_strength: 0.0,
                soft: 0,
                sharp: 1,
                shafts: 0.0,
            };
            let sh = shade.unwrap_or(none);
            let toon = layer.toon.filter(|_| layer.inks());
            self.shade_passes(gl, w, h, scale, layer, &lots, textures, &sh, toon.as_ref())?
        } else {
            (false, false, false)
        };
        // SPEC-I.3.7: what the shafts' picture is multiplied by.
        let shafts = |look: Option<vy_dl::Look>| {
            let sh = shade.filter(|_| rays)?;
            let e = look?.exposure;
            Some(sc.sun.map(|c| e * sh.shafts * c))
        };
        gl.enable(gles::DEPTH_TEST);
        gl.depth_func(gles::LESS);
        gl.depth_mask(true);
        // The frame, 4 x multisampled; with a MIRROR its image first, in a
        // frame of its own cleared to nothing (SPEC-L.23.1).
        let mirror_op = pool.map(|(m, _)| m);
        let mirror_frame = match mirror_op {
            Some(_) => {
                self.mirror_used = self.frame;
                Some(self.ensure_mirror(gl, w, h)?)
            }
            None => None,
        };
        for in_mirror in [true, false] {
            let (frame, mirror_view) = match (in_mirror, mirror_op, mirror_frame) {
                (true, Some(m), Some((f, _, _))) => {
                    (f, Some(scene3d::mirror_view(&sc.view, m.height)))
                }
                (true, _, _) => continue,
                (false, _, _) => (msaa, None),
            };
            let view = mirror_view.unwrap_or(sc.view);
            gl.bind_framebuffer(gles::FRAMEBUFFER, Some(frame));
            gl.viewport(0, 0, w as i32, h as i32);
            let clear = sc.clear.map(|c| c.clamp(0.0, 1.0));
            if in_mirror {
                gl.clear_color(0.0, 0.0, 0.0, 0.0);
            } else {
                gl.clear_color(clear[0], clear[1], clear[2], 1.0);
            }
            gl.clear_depth_f32(1.0);
            gl.depth_mask(true);
            gl.clear(gles::COLOR_BUFFER_BIT | gles::DEPTH_BUFFER_BIT);
            if let Some((_, [x0, y0, x1, y1])) = pool.filter(|_| in_mirror) {
                gl.enable(gles::SCISSOR_TEST);
                gl.scissor(x0, h as i32 - y1, x1 - x0, y1 - y0);
            }
            let p = self.program;
            gl.use_program(Some(p));
            let at = |name: &str| gl.get_uniform_location(p, name);
            let v3 =
                |name: &str, v: [f32; 3]| gl.uniform_3_f32(at(name).as_ref(), v[0], v[1], v[2]);
            let f1 = |name: &str, v: f32| gl.uniform_1_f32(at(name).as_ref(), v);
            gl.uniform_matrix_4_f32_slice(at("u_view").as_ref(), false, &mat4(&view));
            gl.uniform_matrix_4_f32_slice(
                at("u_proj").as_ref(),
                false,
                &projection(sc, w, h, scale),
            );
            gl.uniform_matrix_4_f32_slice(at("u_light").as_ref(), false, &light);
            v3("u_sun_dir", scene3d::sun_direction(sc.sun_dir));
            v3("u_sun", sc.sun);
            v3("u_sky", sc.sky);
            v3("u_ground", sc.ground);
            v3("u_eye", scene3d::eye_in_world(&view));
            // SPEC-L.23.1: the mirror's pass keeps what stands above the plane;
            // SPEC-L.23.2: the picture's water reads its image.
            gl.uniform_1_i32(at("u_clip").as_ref(), i32::from(in_mirror));
            f1("u_clip_y", mirror_op.map_or(0.0, |m| m.height));
            let mirrored = mirror_frame.filter(|_| !in_mirror).map(|(_, _, t)| t);
            gl.uniform_1_i32(at("u_has_mirror").as_ref(), i32::from(mirrored.is_some()));
            f1("u_ripple", mirror_op.map_or(0.0, |m| m.ripple * scale));
            gl.uniform_2_i32(at("u_mirror_size").as_ref(), w as i32, h as i32);
            gl.uniform_1_i32(at("u_mirror").as_ref(), MIRROR_UNIT as i32);
            gl.active_texture(gles::TEXTURE0 + MIRROR_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, mirrored);
            gl.active_texture(gles::TEXTURE0);
            v3("u_fog", sc.fog);
            f1("u_fog_start", sc.fog_start);
            f1("u_fog_full", sc.fog_full);
            f1("u_fog_most", sc.fog_most);
            // SPEC-L.13.1: the AIR of a layer in linear light.
            let air = layer.air.filter(|_| layer.look.is_some());
            f1("u_air_base", air.map_or(0.0, |a| a.base));
            f1("u_air_falloff", air.map_or(0.0, |a| a.falloff));
            // ABI 1.9: the tones of a TOON (SPEC-L.7.1, SPEC-L.7.2).
            let toon = layer.toon.filter(|_| linear);
            gl.uniform_1_i32(
                at("u_bands").as_ref(),
                toon.map_or(0, |t| i32::from(t.bands)),
            );
            f1("u_toon_soft", toon.map_or(0.0, |t| t.soft));
            v3("u_toon_shadow", toon.map_or([1.0; 3], |t| t.shadow));
            f1("u_toon_flat", toon.map_or(0.0, |t| t.flat));
            // SPEC-I.3.4: soft shadows move the point further along the normal.
            let soft = shade.map_or(0, |sh| i32::from(sh.soft));
            f1(
                "u_offset",
                if soft > 0 {
                    (1.4 + 1.4 * soft as f32) * sc.shadow_radius / SIDE as f32
                } else {
                    scene3d::shadow_offset(sc.shadow_radius)
                },
            );
            gl.uniform_1_i32(at("u_soft").as_ref(), soft);
            gl.uniform_1_i32(
                at("u_sharp").as_ref(),
                shade.map_or(1, |sh| i32::from(sh.sharp)),
            );
            f1("u_margin", scene3d::SHADOW_MARGIN);
            gl.uniform_1_i32(at("u_shadows").as_ref(), i32::from(shadows));
            // ABI 1.5: linear light, the haze and the point lights (SPEC
            // appendix H).
            gl.uniform_1_i32(at("u_linear").as_ref(), i32::from(linear));
            f1("u_haze", layer.look.map_or(0.0, |l| l.haze));
            let lights = &layer.lights[..layer.lights.len().min(m3::MAX_LIGHTS as usize)];
            gl.uniform_1_i32(at("u_lights").as_ref(), lights.len() as i32);
            if !lights.is_empty() {
                let flat = |f: &dyn Fn(&vy_dl::Light) -> [f32; 3]| -> Vec<f32> {
                    lights.iter().flat_map(f).collect()
                };
                gl.uniform_3_f32_slice(at("u_light_at[0]").as_ref(), &flat(&|l| l.at));
                gl.uniform_3_f32_slice(at("u_light_color[0]").as_ref(), &flat(&|l| l.color));
                let reach: Vec<f32> = lights.iter().map(|l| l.reach).collect();
                gl.uniform_1_f32_slice(at("u_light_reach[0]").as_ref(), &reach);
            }
            gl.active_texture(gles::TEXTURE1);
            gl.bind_texture(gles::TEXTURE_2D, Some(self.shadow_map));
            gl.uniform_1_i32(at("u_shadow").as_ref(), 1);
            // SPEC-L.25.2: a FAR's map, where the first does not reach.
            gl.uniform_1_i32(at("u_far").as_ref(), i32::from(far_map.is_some()));
            gl.uniform_1_i32(at("u_shadow_far").as_ref(), FAR_UNIT as i32);
            gl.active_texture(gles::TEXTURE0 + FAR_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, far_map.map(|(t, _)| t));
            gl.active_texture(gles::TEXTURE0);
            if let Some((f, fl)) = far {
                gl.uniform_matrix_4_f32_slice(at("u_light_far").as_ref(), false, &fl);
                f1(
                    "u_offset_far",
                    if soft > 0 {
                        (1.4 + 1.4 * soft as f32) * f.radius / SIDE as f32
                    } else {
                        scene3d::shadow_offset(f.radius)
                    },
                );
            }
            gl.uniform_1_i32(at("u_tex").as_ref(), 0);
            // SPEC-I.3.3: the smoothed shadow in corners, read at the pixel.
            let ao_tex = self
                .post
                .as_ref()
                .and_then(|p| p.shade.as_ref())
                .and_then(|sh| sh.ao.as_ref())
                .filter(|_| corners && !in_mirror)
                .map(|t| t.tex);
            gl.uniform_1_i32(at("u_has_ao").as_ref(), i32::from(ao_tex.is_some()));
            gl.active_texture(gles::TEXTURE2);
            gl.bind_texture(gles::TEXTURE_2D, ao_tex);
            gl.uniform_1_i32(at("u_ao").as_ref(), 2);
            gl.active_texture(gles::TEXTURE0);
            let said = |name: &str| Said::of(gl, p, name);
            let mut relief_is = said("u_relief");
            let (mut rim_is, mut rim_width) = (said("u_rim"), said("u_rim_width"));
            let mut sheer_is = said("u_sheer");
            let mut turned = said("u_turned");
            let mut reached = said("u_reached");
            let (mut has_map, mut glow) = (said("u_has_map"), said("u_glow"));
            gl.uniform_1_i32(at("u_map").as_ref(), MAP_UNIT as i32);
            // SPEC-L.31: a CLOUDS's image, its bytes as numbers; nothing on
            // its unit without one.
            let clouds = match layer.clouds {
                Some(c) => Some((c, self.image(gl, images, c.image, false)?)),
                None => None,
            };
            gl.uniform_1_i32(at("u_has_clouds").as_ref(), i32::from(clouds.is_some()));
            gl.uniform_1_i32(at("u_clouds").as_ref(), CLOUDS_UNIT as i32);
            if let Some((c, _)) = clouds {
                gl.uniform_4_f32(at("u_cloud").as_ref(), c.scale, c.x, c.z, c.strength);
            }
            gl.active_texture(gles::TEXTURE0 + CLOUDS_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, clouds.map(|(_, t)| t));
            gl.active_texture(gles::TEXTURE0);
            // Nothing on the map's unit until a MATTER binds its map: the 2D
            // path leaves its integer edge table there, and WebGL 2 refuses a
            // draw whose float sampler reads an integer texture, used or not
            // (INVALID_OPERATION), where desktop GL draws.
            gl.active_texture(gles::TEXTURE0 + MAP_UNIT);
            gl.bind_texture(gles::TEXTURE_2D, None);
            gl.active_texture(gles::TEXTURE0);
            let (mut water, water_colour_at) = (said("u_water"), at("u_water_colour"));
            let waves_at: [_; 4] = core::array::from_fn(|i| at(&format!("u_waves[{i}]")));
            let mut gloss = said("u_gloss");
            let (mut unlit, mut receive) = (said("u_unlit"), said("u_receive"));
            let mut has_tex = said("u_has_tex");
            let (mut blend, mut opacity) = (said("u_blend"), said("u_opacity"));
            let mut vertex_alpha = said("u_vertex_alpha");
            let mut common = Common::new(gl, p, textures);
            // What lies on the image's and the map's units, and how what is
            // drawn is blended.
            let (mut tex, mut map) = (None, None);
            let mut blends = None;
            // SPEC-L.7.4: with lines, what is lit first, then the lines, then
            // the unlit and what is seen through.
            let inks = layer.toon.filter(|_| lines && !in_mirror);
            let (order, inks_at) = scene3d::drawing_order(drawn, inks.is_some());
            let mut of = vec![None; drawn.len()];
            for (k, (lot, _)) in lots.iter().enumerate() {
                of[lot.of] = Some(k);
            }
            let split = order.len().min(inks_at);
            let inks_at = order[..split].iter().filter(|&&i| of[i].is_some()).count();
            let mut order: Vec<usize> = order.into_iter().filter_map(|i| of[i]).collect();
            from_the_front(&mut order, inks_at, drawn, &lots);
            let pass = if in_mirror { MIRRORED } else { EYE };
            for (turn, i) in order.into_iter().map(Some).chain([None]).enumerate() {
                if let Some(t) = inks.filter(|_| turn == inks_at) {
                    let shaft = shafts(layer.look);
                    let exposure = layer.look.map_or(1.0, |l| l.exposure);
                    self.lay_lines(gl, sc, t.ink_rgb, exposure, shaft);
                    gl.use_program(Some(p));
                    blends = None;
                }
                let Some(i) = i else { break };
                let (lot, it) = &lots[i];
                let d = &drawn[lot.of];
                // Water and what is laid over are not in the mirror
                // (SPEC-L.23.1), and never seen there.
                if !lot.seen(pass) {
                    continue;
                }
                common.say(gl, it.row, it.wind);
                vertex_alpha.int(gl, i32::from(d.made.is_some()));
                // SPEC-L.21.1: a CUT's edge.
                common.holes(gl, it.cut.as_ref().map(|(_, holes)| holes));
                let mesh = d.mesh;
                turned.int(gl, i32::from(d.joints.is_some()));
                reached.int(gl, lot.lights as i32);
                // SPEC-H.3.2: a GLASS is laid over the samples, premultiplied,
                // and leaves their depth.
                let how = d.blend.map(|b| b.additive);
                if blends != Some(how) {
                    blends = Some(how);
                    gl.depth_mask(how.is_none());
                    match how {
                        None => gl.disable(gles::BLEND),
                        Some(additive) => {
                            gl.enable(gles::BLEND);
                            let under = if additive {
                                gles::ONE
                            } else {
                                gles::ONE_MINUS_SRC_ALPHA
                            };
                            gl.blend_func(gles::ONE, under);
                        }
                    }
                }
                blend.int(gl, how.map_or(0, |additive| 1 + i32::from(additive)));
                opacity.float(gl, d.blend.map_or(1.0, |b| b.opacity));
                gloss.float(gl, mesh.gloss);
                unlit.int(gl, i32::from(it.unlit));
                receive.int(gl, i32::from(d.receives()));
                has_tex.int(gl, i32::from(it.image.is_some()));
                // SPEC-I.3.6: a lit MESH whose image has a relief.
                let lit = d.blend.is_none() && !it.unlit;
                let relief = layer.relief_of(mesh.image).filter(|_| lit);
                relief_is.float(gl, relief.unwrap_or(0.0));
                // SPEC-L.11.1: a lit MESH whose image has a RIM.
                let lit = lit && it.image.is_some();
                let rim = layer.rim_of(mesh.image).filter(|_| lit);
                rim_is.float(gl, rim.map_or(0.0, |r| r.strength));
                rim_width.float(gl, rim.map_or(1.0, |r| r.width));
                // SPEC-L.27.1: a lit MESH whose image has a SHEER.
                let sheer = layer.sheer_of(mesh.image);
                let sheer = sheer.filter(|_| lit && d.water.is_none());
                sheer_is.float(gl, sheer.unwrap_or(0.0));
                // SPEC-L.15: a WATER's colour, time and waves.
                water.int(gl, i32::from(d.water.is_some()));
                if let Some(wt) = d.water {
                    let c = wt.colour;
                    gl.uniform_3_f32(water_colour_at.as_ref(), c[0], c[1], c[2]);
                    for (w, at) in wt.waves.iter().zip(&waves_at) {
                        let gone = scene3d::wave_phase(w[1], w[3], wt.time);
                        let k = core::f32::consts::TAU / w[1];
                        let way = [k * w[0].cos(), k * w[0].sin()];
                        gl.uniform_4_f32(at.as_ref(), way[0], way[1], w[2], gone);
                    }
                }
                // SPEC-L.19.1: its MATTER, and the image itself.
                has_map.int(gl, i32::from(it.matter.is_some()));
                glow.float(gl, it.matter.map_or(0.0, |m| m.1));
                let t = it.matter.map(|m| m.0);
                if t.is_some() && map != t {
                    map = t;
                    gl.active_texture(gles::TEXTURE0 + MAP_UNIT);
                    gl.bind_texture(gles::TEXTURE_2D, t);
                    gl.active_texture(gles::TEXTURE0);
                }
                if it.image.is_some() && tex != it.image {
                    tex = it.image;
                    gl.bind_texture(gles::TEXTURE_2D, tex);
                }
                lot.draw(gl, &it.draw, pass, common.first.as_ref());
            }
            if let (true, Some((f, resolved, _))) = (in_mirror, mirror_frame) {
                gl.disable(gles::SCISSOR_TEST);
                // Each pixel the mean of its samples: the colours they got over
                // 4, and how many got one over 4 (SPEC-L.23.1).
                gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(f));
                gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(resolved));
                gl.blit_framebuffer(
                    0,
                    0,
                    w as i32,
                    h as i32,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    gles::COLOR_BUFFER_BIT,
                    gles::NEAREST,
                );
                gl.bind_framebuffer(gles::FRAMEBUFFER, None);
            }
        }
        gl.bind_vertex_array(None);
        gl.disable(gles::DEPTH_TEST);
        gl.disable(gles::BLEND);
        gl.depth_mask(true);
        if let Some(look) = layer.look {
            // The shafts, the glow, the curve and the picture's colour,
            // into the page.
            let shafts = shafts(Some(look));
            // ABI 1.9: the soft part of a FOCUS, from the same pass
            // (SPEC-L.9).
            let focus = layer.focus.filter(|_| layer.focuses()).map(|f| (f, sc.far));
            self.finish_linear(
                gl,
                msaa,
                target,
                w,
                h,
                &look,
                shafts,
                layer.grade.as_ref(),
                focus,
                layer.toon.is_some(),
            )?;
            self.let_go(gl, cache, images);
            return Ok(());
        }
        // The resolve, into the page.
        gl.bind_framebuffer(gles::READ_FRAMEBUFFER, Some(msaa));
        gl.bind_framebuffer(gles::DRAW_FRAMEBUFFER, Some(target));
        gl.blit_framebuffer(
            0,
            0,
            w as i32,
            h as i32,
            0,
            0,
            w as i32,
            h as i32,
            gles::COLOR_BUFFER_BIT,
            gles::NEAREST,
        );
        gl.bind_framebuffer(gles::FRAMEBUFFER, None);
        self.let_go(gl, cache, images);
        Ok(())
    }

    /// Lets go of the buffers of models no longer living in `images`, and of
    /// the textures of the images it has let go (SPEC-9.3.11).
    unsafe fn let_go(&mut self, gl: &dyn gles::Gl, cache: u64, images: &ImageCache) {
        let gone: Vec<(u64, u32)> = self
            .models
            .keys()
            .filter(|(c, id)| *c == cache && images.models.get(*id).is_none())
            .copied()
            .collect();
        for k in gone {
            self.drop_model(gl, k);
        }
        self.images.retain(|(c, id, _), (t, _)| {
            let held = *c != cache || images.get(*id).is_ok();
            if !held {
                gl.delete_texture(*t);
            }
            held
        });
    }

    unsafe fn drop_model(&mut self, gl: &dyn gles::Gl, k: (u64, u32)) {
        if let Some(g) = self.models.remove(&k) {
            gl.delete_vertex_array(g.vao);
            for b in g.buffers {
                gl.delete_buffer(b);
            }
        }
    }

    /// A page frame was drawn, over a layer or not (`layer`). Models and
    /// images not drawn for [`TTL_FRAMES`] of them are let go, whichever
    /// page they are of, and the multisampled frame as soon as a frame has
    /// no layer: a window that has left a 3D page keeps only the programs
    /// and the shadow map (granskning 0037, fynd 2).
    ///
    /// # Safety
    /// `gl` must be current on this thread.
    pub(crate) unsafe fn page_drawn(&mut self, gl: &dyn gles::Gl, layer: bool) {
        self.frame += 1;
        if !layer {
            for (t, _) in [self.joints.take(), self.instances.take()]
                .into_iter()
                .flatten()
            {
                gl.delete_texture(t);
            }
            if let Some((vao, vbo)) = self.made.take() {
                gl.delete_vertex_array(vao);
                gl.delete_buffer(vbo);
            }
            if let Some(m) = self.msaa.take() {
                Self::drop_msaa(gl, m);
            }
            if let Some(post) = self.post.as_mut() {
                for t in [post.hdr.take(), post.bytes.take()].into_iter().flatten() {
                    Self::drop_target(gl, t);
                }
                for [a, b] in post.levels.drain(..) {
                    Self::drop_target(gl, a);
                    Self::drop_target(gl, b);
                }
                post.size = (0, 0);
                if let Some(sh) = post.shade.as_mut() {
                    Self::drop_shading_pictures(gl, sh);
                }
            }
        }
        let frame = self.frame;
        // A MIRROR's frame is as large as the window's and FAR's map as the
        // first: kept while layers have them, and a while after.
        if !layer || frame - self.mirror_used > TTL_FRAMES {
            if let Some((m, t)) = self.mirror.take() {
                Self::drop_msaa(gl, m);
                Self::drop_target(gl, t);
            }
        }
        if !layer || frame - self.far_used > TTL_FRAMES {
            if let Some((t, f)) = self.far_map.take() {
                gl.delete_framebuffer(f);
                gl.delete_texture(t);
            }
        }
        let stale: Vec<(u64, u32)> = self
            .models
            .iter()
            .filter(|(_, g)| frame - g.used > TTL_FRAMES)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            self.drop_model(gl, k);
        }
        let stale: Vec<(u64, u16, bool)> = self
            .images
            .iter()
            .filter(|(_, (_, used))| frame - used > TTL_FRAMES)
            .map(|(k, _)| *k)
            .collect();
        for k in stale {
            if let Some((t, _)) = self.images.remove(&k) {
                gl.delete_texture(t);
            }
        }
    }

    /// How many models and images have buffers, and whether the
    /// multisampled frame is held: for the tests.
    pub(crate) fn held(&self) -> (usize, usize, bool) {
        (self.models.len(), self.images.len(), self.msaa.is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-L.17.1: a `MANY`'s instances are each a `MESH`; the GPU draws what
    /// is of one model and drawn alike in one call, each with its matrix,
    /// normal matrix and tint from a texture, and nothing that a pass does not
    /// see. A `MESH` beside them that shines more is drawn alone.
    #[test]
    fn spec_l_17_1_a_manys_instances_are_drawn_in_one_call() {
        use vy_dl::{Many, Mesh, Op, Scene};
        let mut images = crate::ImageCache::empty(0);
        let model = crate::Model {
            positions: vec![[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
            normals: vec![[0.0, 0.0, -1.0]; 3],
            uvs: vec![[0.0, 0.0]; 3],
            colors: vec![[255; 3]; 3],
            len: 8 + 36 * 3 + 2 * 3,
            skin: None,
            indices: vec![0, 1, 2],
        };
        images.models.add(model).unwrap();
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let at = |x: f32| [1.0, 0.0, 0.0, x, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let many = |n: usize| {
            Op::Many(Many {
                model: 1,
                image: 0,
                gloss: 0.0,
                flags: 6,
                instances: (0..n).map(|k| (at(k as f32), [1.0, 0.5, 0.25])).collect(),
            })
        };
        let scene = Scene {
            view: id,
            focal: 32.0,
            centre: [16.0, 16.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.0, 1.0, 0.0],
            sun: [1.0; 3],
            sky: [0.5; 3],
            ground: [0.5; 3],
            fog: [0.0; 3],
            fog_start: 50.0,
            fog_full: 60.0,
            fog_most: 0.0,
            shadow_centre: [0.0; 3],
            shadow_radius: 10.0,
            shadow_reach: 20.0,
            clear: [0.0; 3],
        };
        let mesh = |gloss: f32| {
            Op::Mesh(Mesh {
                model: 1,
                matrix: id,
                image: 0,
                tint: [1.0; 3],
                gloss,
                flags: 6,
            })
        };
        let ops = [Op::Scene(scene), mesh(0.0), mesh(0.5), many(3), many(1)];
        let layer = scene3d::layer(&ops, &images).unwrap();
        let still = Seen {
            passes: EYE,
            deep: 0.0,
            lights: 0,
        };
        let of = |seen: &[Seen]| {
            let (lots, data) = lots(&layer.meshes, seen);
            let runs = lots.into_iter().map(|l| (l.of, l.runs)).collect::<Vec<_>>();
            (runs, data)
        };
        let (runs, data) = of(&[still; 6]);
        assert_eq!(runs, [(0, vec![(EYE, 0, 5)]), (1, vec![(EYE, 5, 1)])]);
        assert_eq!(data.len(), 6 * INSTANCE_FLOATS);
        // The second of the MANY's three: its matrix's rows, its normal
        // matrix's columns and its tint.
        let third = &data[2 * INSTANCE_FLOATS..3 * INSTANCE_FLOATS];
        assert_eq!(&third[..12], &at(1.0));
        assert_eq!(&third[12..21], &normal_cols(&at(1.0)));
        assert_eq!(&third[21..], &[1.0, 0.5, 0.25]);
        assert!(INSTANCE.contains(&format!("INSTANCE_ROW = {};", JOINT_TEXELS / 6)));
        // Those of them each pass sees lie together, the eye's nearest first;
        // what none sees is not there.
        let see = |passes, deep| Seen {
            passes,
            deep,
            ..still
        };
        let both = EYE | NEAR_MAP;
        let seen = [
            see(NEAR_MAP, 1.0),
            see(0, 1.0),
            see(both, 3.0),
            see(EYE, 4.0),
            see(both, 2.0),
            see(0, 0.0),
        ];
        let (runs, data) = of(&seen);
        let its = vec![(EYE, 0, 1), (both, 1, 2), (NEAR_MAP, 3, 1)];
        assert_eq!(runs, [(0, its), (1, vec![])]);
        assert_eq!(data[INSTANCE_FLOATS + 3], 2.0);
    }

    /// What is outside what is drawn is left out, and never what may touch
    /// it: a ball is there until all of it is behind one of the sides.
    #[test]
    fn what_no_pass_can_see_is_left_out() {
        let id = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        // From -1 to 1 along x, and along z from 2 on, twice as large there.
        let all = halves(
            &id,
            &[
                [1.0, 0.0, 0.0, 1.0],
                [-1.0, 0.0, 0.0, 1.0],
                [0.0, 0.0, 2.0, -4.0],
            ],
        );
        assert!(there(&all, ([1.9, 50.0, 3.0], 1.0)));
        assert!(!there(&all, ([2.1, 50.0, 3.0], 1.0)));
        assert!(!there(&all, ([-2.1, 0.0, 3.0], 1.0)));
        assert!(there(&all, ([0.0, 0.0, 1.1], 1.0)));
        assert!(!there(&all, ([0.0, 0.0, 0.9], 1.0)));
        assert!(there(&all, ([f32::NAN, 0.0, 0.0], 1.0)));
    }

    /// SPEC-D.7.4, SPEC-D.7.5: the numbers of the frozen rules that the
    /// graphics card's program holds itself, and is not handed, are the
    /// ones of `vy_abi::m3`: the exponent of the highlight, and the 3 x 3
    /// texels of the shadow and their ninth. (The offset and the margin
    /// are handed to it, from the reference's own; the four samples are
    /// GL's, and `vy-shell`'s GL tests hold the picture to the
    /// reference's.)
    #[test]
    fn spec_d_7_5_the_program_has_the_numbers_of_the_rules() {
        let (base, by_gloss) = m3::GLOSS_EXPONENT;
        assert!(
            FRAGMENT.contains(&format!("{base:.1} + {by_gloss:.1} * gloss")),
            "the exponent of the highlight"
        );
        // Three texels a side, the first two as one reading between them
        // that counts twice, and the third for itself.
        let reach = (m3::SHADOW_TAPS / 2) as f32;
        let (pair, last) = (reach - 0.5, reach);
        assert!(
            FRAGMENT.contains(&format!("vec4(at - {pair:.1}, at + {last:.1})")),
            "the texels round the point"
        );
        let texels = (m3::SHADOW_TAPS * m3::SHADOW_TAPS) as f32;
        assert!(FRAGMENT.contains(&format!(
            "+ textureLod(map, vec3(q.zw, z), 0.0)) / {texels:.1};"
        )));
        assert_eq!(SIDE, 2048);
    }

    /// Granskning 0150, fynd 4: the programs read the joints' texture
    /// with the width it is made with, and the 65 536 joints of a list
    /// fill at most its 256 rows of 768 texels, 3 MiB.
    #[test]
    fn spec_l_3_1_the_joints_lie_packed_in_their_texture() {
        assert!(BEND.contains(&format!("const int JOINT_TEXELS = {JOINT_TEXELS};")));
        assert_eq!((JOINT_TEXELS, JOINT_ROWS), (768, 256));
        assert_eq!(
            JOINT_TEXELS as u32 * JOINT_ROWS as u32,
            3 * m3::MAX_LIST_JOINTS
        );
        assert_eq!(JOINT_TEXELS as usize * JOINT_ROWS as usize * 16, 3 << 20);
    }
}
