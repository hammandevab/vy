//! The 3D layer (SPEC appendix D.4–D.7), ABI 1.1: models a page uploads
//! once, and per frame a [`Scene`] and the [`Mesh`]es that draw them,
//! first in the list, under everything else the frame draws.
//!
//! A page that uses it says `"abi": "1.1"` in its manifest (SPEC-4.3.4).

use crate::error::{check, VyError};
use crate::raw;
use crate::ResourceId;
use alloc::vec::Vec;
use vy_abi::m3;

/// A living model's id (SPEC-D.5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId(pub(crate) u32);

impl ModelId {
    /// The id as the ABI has it.
    pub fn get(self) -> u32 {
        self.0
    }
}

/// A model as `m3_model` reads it (SPEC-D.5.1): vertices with a position,
/// a normal, an image coordinate and a colour, and three indices a
/// triangle. At most 65 536 vertices and 3 000 000 indices.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Model {
    /// Positions in the model's own space.
    pub positions: Vec<[f32; 3]>,
    /// Normals; the client normalises them.
    pub normals: Vec<[f32; 3]>,
    /// Image coordinates; the image repeats.
    pub uvs: Vec<[f32; 2]>,
    /// Colours, 8 bits a channel.
    pub colors: Vec<[u8; 3]>,
    /// Three a triangle; both sides are drawn.
    pub indices: Vec<u16>,
}

impl Model {
    /// An empty model.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a vertex and returns its index, or `None` past 65 536.
    pub fn vertex(
        &mut self,
        position: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        color: [u8; 3],
    ) -> Option<u16> {
        let i = u16::try_from(self.positions.len()).ok()?;
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.colors.push(color);
        Some(i)
    }

    /// Adds a triangle of three vertices already added.
    pub fn triangle(&mut self, a: u16, b: u16, c: u16) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Number of vertices.
    pub fn vertices(&self) -> usize {
        self.positions.len()
    }

    /// Number of triangles.
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// The bytes `m3_model` reads (SPEC-D.5.1), each vertex put together as
    /// the client has it and written whole. A page that builds much uses a
    /// [`RawModel`], where they lie so from the start.
    pub fn to_bytes(&self) -> Vec<u8> {
        let n = self.positions.len();
        let indices = as_laid(&self.indices);
        let mut out = Vec::with_capacity(8 + 36 * n + indices.len());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&(self.indices.len() as u32).to_le_bytes());
        for i in 0..n {
            let corner = Corner {
                at: self.positions[i],
                normal: self.normals[i],
                uv: self.uvs[i],
                color: self.colors[i],
                rest: 0,
            };
            out.extend_from_slice(as_laid(core::slice::from_ref(&corner)));
        }
        out.extend_from_slice(indices);
        out
    }
}

/// `m3_model`: uploads a model laid out as SPEC-D.5.1 says and returns
/// its id. The bytes are [`Model::to_bytes`], or what a page that builds
/// a large world writes itself without a [`Model`] in between. `Arg` for
/// what is not a model, `Quota` past 4 096 living models or 64 MiB
/// (SPEC-D.4.4). What it costs is the client's own (SPEC-D.4.5): Vy's
/// charges 4 fuel a byte (SPEC-9.3.4).
pub fn upload(bytes: &[u8]) -> Result<ModelId, VyError> {
    if bytes.len() > m3::MAX_MODEL_BYTES as usize {
        return Err(VyError::Arg);
    }
    // SAFETY: `bytes` is valid for its length.
    let id = unsafe { raw::m3_model(bytes.as_ptr(), bytes.len() as i32) };
    check(id)?;
    tally::adds(id as u32, bytes.len());
    Ok(ModelId(id as u32))
}

/// The bytes of all models this page has living now, as SPEC-D.4.4 counts
/// them, however they were uploaded through this SDK: 64 MiB is the most,
/// and past it [`upload`] is `Quota`.
pub fn held() -> usize {
    tally::held()
}

/// What [`held`] adds up. In a page a list of its own, since the host does
/// not say; natively the mock host's.
mod tally {
    #[cfg(target_arch = "wasm32")]
    mod own {
        use alloc::collections::BTreeMap;
        use core::cell::RefCell;

        struct Living(RefCell<(BTreeMap<u32, usize>, usize)>);
        // SAFETY: modules are single-threaded (SPEC-4.2.3).
        unsafe impl Sync for Living {}
        static LIVING: Living = Living(RefCell::new((BTreeMap::new(), 0)));

        pub fn adds(id: u32, bytes: usize) {
            let mut all = LIVING.0.borrow_mut();
            all.0.insert(id, bytes);
            all.1 += bytes;
        }

        pub fn drops(id: u32) {
            let mut all = LIVING.0.borrow_mut();
            let bytes = all.0.remove(&id).unwrap_or(0);
            all.1 -= bytes;
        }

        pub fn held() -> usize {
            LIVING.0.borrow().1
        }
    }
    #[cfg(target_arch = "wasm32")]
    pub use own::{adds, drops, held};

    #[cfg(not(target_arch = "wasm32"))]
    pub fn adds(_: u32, _: usize) {}
    #[cfg(not(target_arch = "wasm32"))]
    pub fn drops(_: u32) {}
    #[cfg(not(target_arch = "wasm32"))]
    pub fn held() -> usize {
        crate::mock::with(|h| h.models.values().map(|m| m.0 as usize).sum())
    }
}

/// `m3_drop`: the model is no longer living, and its id never is again
/// (SPEC-D.5.2).
pub fn drop_model(id: ModelId) -> Result<(), VyError> {
    // SAFETY: no pointers.
    check(unsafe { raw::m3_drop(id.0 as i32) })?;
    tally::drops(id.0);
    Ok(())
}

/// The scene of a frame (SPEC-D.6.1): the eye, the light, the fog and the
/// sun's shadow map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scene {
    /// World to eye, 3 x 4, row by row: the eye's x is right, y up and z
    /// along the line of sight.
    pub view: [f32; 12],
    /// Logical pixels a unit at distance 1 covers.
    pub focal: f32,
    /// Where the line of sight meets the window, in logical pixels.
    pub centre: [f32; 2],
    /// The eye sees from `near` to `far` along its line of sight. `near`
    /// is at least 2^-20 ([`vy_abi::m3::MIN_NEAR`]) and less than `far`
    /// (SPEC-D.6.1).
    pub near: f32,
    /// See `near`.
    pub far: f32,
    /// Towards the sun.
    pub sun_dir: [f32; 3],
    /// The sun's colour, 0–2 a channel.
    pub sun: [f32; 3],
    /// Light from above, 0–2.
    pub sky: [f32; 3],
    /// Light from below, 0–2.
    pub ground: [f32; 3],
    /// The fog's colour, 0–2.
    pub fog: [f32; 3],
    /// Where the fog starts along the line of sight.
    pub fog_start: f32,
    /// Where it is full.
    pub fog_full: f32,
    /// How much full is, 0–1.
    pub fog_most: f32,
    /// The middle of the area the sun's shadow map covers.
    pub shadow_centre: [f32; 3],
    /// Half its side.
    pub shadow_radius: f32,
    /// How far it reaches along the sun either way.
    pub shadow_reach: f32,
    /// What no triangle covers, 0–1.
    pub clear: [f32; 3],
}

impl Scene {
    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(m3::SCENE_ARG_BYTES as usize);
        let mut put = |vs: &[f32]| {
            for v in vs {
                out.extend_from_slice(&v.to_le_bytes());
            }
        };
        put(&self.view);
        put(&[self.focal]);
        put(&self.centre);
        put(&[self.near, self.far]);
        put(&self.sun_dir);
        put(&self.sun);
        put(&self.sky);
        put(&self.ground);
        put(&self.fog);
        put(&[self.fog_start, self.fog_full, self.fog_most]);
        put(&self.shadow_centre);
        put(&[self.shadow_radius, self.shadow_reach]);
        put(&self.clear);
        out
    }
}

/// How a model is drawn (SPEC-D.5.4, SPEC-D.6.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mesh {
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// An image of the package, square with a side that is a power of two
    /// up to 1024, multiplied into the colour; `None` for none.
    pub image: Option<ResourceId>,
    /// Multiplies the colour, 0–2 a channel.
    pub tint: [f32; 3],
    /// 0–1.
    pub gloss: f32,
    /// Its colour as it is: no light, no shadow, but fog.
    pub unlit: bool,
    /// Casts a shadow.
    pub casts: bool,
    /// Receives shadows.
    pub receives: bool,
}

impl Mesh {
    /// The identity matrix: the model where it was built.
    pub const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

    /// A mesh that casts and receives shadows, without image or gloss.
    pub fn new(matrix: [f32; 12]) -> Self {
        Self {
            matrix,
            image: None,
            tint: [1.0; 3],
            gloss: 0.0,
            unlit: false,
            casts: true,
            receives: true,
        }
    }

    /// The 72 bytes `dl_mesh` reads, on the stack: a page draws hundreds
    /// a frame and counts its fuel.
    fn bytes(&self) -> [u8; m3::MESH_ARG_BYTES as usize] {
        let mut out = [0u8; m3::MESH_ARG_BYTES as usize];
        let flags = (if self.unlit { m3::UNLIT } else { 0 })
            | (if self.casts { m3::CASTS } else { 0 })
            | (if self.receives { m3::RECEIVES } else { 0 });
        let words: [[u8; 4]; 18] = [
            self.matrix[0].to_le_bytes(),
            self.matrix[1].to_le_bytes(),
            self.matrix[2].to_le_bytes(),
            self.matrix[3].to_le_bytes(),
            self.matrix[4].to_le_bytes(),
            self.matrix[5].to_le_bytes(),
            self.matrix[6].to_le_bytes(),
            self.matrix[7].to_le_bytes(),
            self.matrix[8].to_le_bytes(),
            self.matrix[9].to_le_bytes(),
            self.matrix[10].to_le_bytes(),
            self.matrix[11].to_le_bytes(),
            self.image.map_or(0, |r| i32::from(r.0)).to_le_bytes(),
            self.tint[0].to_le_bytes(),
            self.tint[1].to_le_bytes(),
            self.tint[2].to_le_bytes(),
            self.gloss.to_le_bytes(),
            flags.to_le_bytes(),
        ];
        for (d, w) in out.chunks_exact_mut(4).zip(words) {
            d.copy_from_slice(&w);
        }
        out
    }
}

/// `m3_skin`: uploads a model with a skin, laid out as SPEC-L.2.1 says
/// (`n`, `k`, `j`, vertices of 44 bytes with four joints and four weights
/// summing to 255, and the indices), and returns its id, from the same
/// count as [`upload`]. A [`Frame::bend`](crate::frame::Frame::bend) draws
/// it bent; a [`Mesh`] draws it at rest. `Arg` for what is not one,
/// `Quota` as for [`upload`]. ABI 1.9.
pub fn upload_skin(bytes: &[u8]) -> Result<ModelId, VyError> {
    if bytes.len() > m3::MAX_SKIN_BYTES as usize {
        return Err(VyError::Arg);
    }
    // SAFETY: `bytes` is valid for its length.
    let id = unsafe { raw::m3_skin(bytes.as_ptr(), bytes.len() as i32) };
    check(id)?;
    tally::adds(id as u32, bytes.len());
    Ok(ModelId(id as u32))
}

/// The bytes of a `T`, moved.
///
/// # Safety
///
/// `from` may be read and `to` written for the size of a `T`, a number.
#[inline(always)]
unsafe fn copies<T: Copy>(from: *const u8, to: *mut u8) {
    to.cast::<T>()
        .write_unaligned(from.cast::<T>().read_unaligned());
}

/// The bytes `m3_skin` reads (SPEC-L.2.1) from a model's (SPEC-D.5.1) and,
/// per vertex, four joints and four weights; `None` when they do not
/// fit together.
pub fn skin_bytes(model: &[u8], skin: &[u8], joints: u32) -> Option<Vec<u8>> {
    let word = |at: usize| Some(u32::from_le_bytes(model.get(at..at + 4)?.try_into().ok()?));
    let (n, k) = (word(0)? as usize, word(4)? as usize);
    // A model has at most 65 536 corners (SPEC-D.5.1): the sums below then hold
    // where a length is 32 bits too.
    if n > 1 << 16 || k > 1 << 24 {
        return None;
    }
    if model.len() != 8 + 36 * n + 2 * k || skin.len() != 8 * n {
        return None;
    }
    let mut out = Vec::with_capacity(12 + 44 * n + 2 * k);
    out.extend_from_slice(&model[..8]);
    out.extend_from_slice(&joints.to_le_bytes());
    let (corners, indices) = model[8..].split_at(36 * n);
    // Eight bytes at a time, written out: ten thousand vertices are read in
    // a frame, and a copy of 36 bytes is a call where a page is built small.
    // SAFETY: `n` corners of 36 bytes and `n` of 8 are read, as the lengths
    // above say, and there is room for `n` of 44; no alignment is needed.
    unsafe {
        let (mut corner, mut on) = (corners.as_ptr(), skin.as_ptr());
        let mut to = out.as_mut_ptr().add(out.len());
        for _ in 0..n {
            copies::<u64>(corner, to);
            copies::<u64>(corner.add(8), to.add(8));
            copies::<u64>(corner.add(16), to.add(16));
            copies::<u64>(corner.add(24), to.add(24));
            copies::<u32>(corner.add(32), to.add(32));
            copies::<u64>(on, to.add(36));
            (corner, on, to) = (corner.add(36), on.add(8), to.add(44));
        }
        out.set_len(out.len() + 44 * n);
    }
    out.extend_from_slice(indices);
    Some(out)
}

/// What lies in the page's memory as the ABI reads it: numbers of four
/// bytes and colours, without a gap between them.
///
/// # Safety
///
/// The type is `repr(C)` or an array, has no padding and holds nothing but
/// `f32`, `u16` and `u8`.
unsafe trait Laid: Copy {}

// SAFETY: twelve numbers.
unsafe impl Laid for [f32; 12] {}
// SAFETY: 60 bytes, a matrix and a tint: `rows_lie_as_the_abi_reads_them`.
unsafe impl Laid for Instance {}
// SAFETY: 20 bytes, a place, a width and a colour: the same test.
unsafe impl Laid for TrailPoint {}
// SAFETY: 36 bytes, with the last one a field of its own: the same test.
unsafe impl Laid for Corner {}
// SAFETY: a number.
unsafe impl Laid for u16 {}

/// The bytes of `rows` as they lie. A page counts its fuel, and this costs
/// it next to none, where a row written number by number costs more than
/// what it took to work out.
fn as_laid<T: Laid>(rows: &[T]) -> &[u8] {
    const _: () = assert!(cfg!(target_endian = "little"), "the ABI is little-endian");
    // SAFETY: `Laid` has no padding, so every byte is initialised, and a
    // byte needs no alignment; the length is what the slice covers.
    unsafe { core::slice::from_raw_parts(rows.as_ptr().cast::<u8>(), core::mem::size_of_val(rows)) }
}

/// A corner of a model as the client reads it (SPEC-D.5.1): 36 bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
struct Corner {
    at: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [u8; 3],
    /// Always 0.
    rest: u8,
}

/// A [`Model`] whose corners lie as the client reads them from the start.
///
/// For what a page builds itself and much of: ground, walls, a wood of the
/// same few trees laid out as one model. A [`Model`] keeps five lists and
/// writes all of them again in [`Model::to_bytes`]; this one is copied as
/// it is. The bytes are the same, one by one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RawModel {
    corners: Vec<Corner>,
    indices: Vec<u16>,
}

impl RawModel {
    /// An empty one with room for so much: a list that grows is copied each
    /// time it does.
    pub fn with_room(vertices: usize, triangles: usize) -> Self {
        Self {
            corners: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(3 * triangles),
        }
    }

    /// Adds a vertex and returns its index, or `None` past 65 536.
    pub fn vertex(
        &mut self,
        position: [f32; 3],
        normal: [f32; 3],
        uv: [f32; 2],
        color: [u8; 3],
    ) -> Option<u16> {
        let i = u16::try_from(self.corners.len()).ok()?;
        self.corners.push(Corner {
            at: position,
            normal,
            uv,
            color,
            rest: 0,
        });
        Some(i)
    }

    /// Adds a triangle of three vertices already added.
    pub fn triangle(&mut self, a: u16, b: u16, c: u16) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Adds all of `model` where `matrix` puts it (3 x 4, row by row, as a
    /// [`Mesh`]'s), its colours times `tint`. Normals go with the matrix's
    /// turning part, which is right for one that turns, moves and scales
    /// all ways alike. False, and nothing is added, when there would be
    /// more than 65 536 vertices.
    pub fn add(&mut self, model: &RawModel, matrix: &[f32; 12], tint: [f32; 3]) -> bool {
        let first = self.corners.len();
        if first + model.corners.len() > m3::MAX_VERTICES as usize {
            return false;
        }
        let m = matrix;
        self.corners.extend(model.corners.iter().map(|c| {
            let ([x, y, z], [a, b, d]) = (c.at, c.normal);
            Corner {
                at: core::array::from_fn(|k| {
                    m[4 * k] * x + m[4 * k + 1] * y + m[4 * k + 2] * z + m[4 * k + 3]
                }),
                normal: core::array::from_fn(|k| {
                    m[4 * k] * a + m[4 * k + 1] * b + m[4 * k + 2] * d
                }),
                // A cast to u8 stops at 0 and 255.
                color: core::array::from_fn(|k| (f32::from(c.color[k]) * tint[k] + 0.5) as u8),
                ..*c
            }
        }));
        self.indices.extend(
            model
                .indices
                .iter()
                .map(|i| (first + usize::from(*i)) as u16),
        );
        true
    }

    /// Number of vertices.
    pub fn vertices(&self) -> usize {
        self.corners.len()
    }

    /// Number of triangles.
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    /// The bytes `m3_model` reads (SPEC-D.5.1), for [`upload`].
    pub fn to_bytes(&self) -> Vec<u8> {
        let (corners, indices) = (as_laid(&self.corners), as_laid(&self.indices));
        let mut out = Vec::with_capacity(8 + corners.len() + indices.len());
        out.extend_from_slice(&(self.corners.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.indices.len() as u32).to_le_bytes());
        out.extend_from_slice(corners);
        out.extend_from_slice(indices);
        out
    }
}

/// The bytes of `N / 4` numbers. What a frame has thousands of is written a
/// row at a time: number by number cost a crowd's frame more than its poses
/// did.
fn row<const N: usize>(v: &[f32]) -> [u8; N] {
    let mut out = [0u8; N];
    for (to, v) in out.chunks_exact_mut(4).zip(v) {
        to.copy_from_slice(&v.to_le_bytes());
    }
    out
}

/// `dl_bend` with `mesh`'s bytes and the joints' matrices (SPEC-L.2.2).
pub(crate) fn bend(model: ModelId, mesh: &Mesh, joints: &[[f32; 12]]) -> Result<(), VyError> {
    if joints.is_empty() || joints.len() > m3::MAX_JOINTS as usize {
        return Err(VyError::Arg);
    }
    let mut b = Vec::with_capacity(m3::bend_arg_bytes(joints.len() as u32) as usize);
    b.extend_from_slice(&mesh.bytes());
    b.extend_from_slice(as_laid(joints));
    // SAFETY: `b` holds the 72 + 48 · joints bytes `dl_bend` reads.
    check(unsafe { raw::dl_bend(model.0 as i32, b.as_ptr(), joints.len() as i32) }).map(drop)
}

/// A spark (SPEC-L.4.1): a square facing the eye, `size` on a side, at
/// `at` (SPEC-L.5.1). Where the sparks are and how they move is the page's
/// to work out, each frame; with randomness from a seed of its own if it
/// wants any, so that a frame is the same list every time. ABI 1.9.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spark {
    /// Its middle in the world.
    pub at: [f32; 3],
    /// The side of its square, in the world's units, 0 or more.
    pub size: f32,
    /// Its colour, as a vertex's, and its alpha: how much it covers, or
    /// with `additive` how much of its light it adds.
    pub rgba: [u8; 4],
    /// Its cell of the image, counted along the rows of [`Sparks::cells`]
    /// cells a side.
    pub cell: u8,
    /// How far it is turned, in 65 536ths of a turn anticlockwise as the
    /// eye sees it.
    pub turn: u16,
}

/// How a frame's sparks are drawn (SPEC-L.4.1): an image cut into
/// `cells` x `cells` cells, a tint, and whether their light is added.
/// ABI 1.9.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sparks {
    /// An image of the package, as for a [`Glass`]; its alpha is read too.
    /// `None`: each spark a square of its colour.
    pub image: Option<ResourceId>,
    /// Multiplies the colour, 0–64 a channel: brighter than white glows.
    pub tint: [f32; 3],
    /// The image's cells along a side, 1–16.
    pub cells: u8,
    /// Their light is added to what is behind them, as fire's.
    pub additive: bool,
}

impl Sparks {
    /// Squares of their colour, adding their light.
    pub fn glowing(tint: [f32; 3]) -> Self {
        Self {
            image: None,
            tint,
            cells: 1,
            additive: true,
        }
    }
}

/// A point of a trail (SPEC-L.4.2). ABI 1.9.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct TrailPoint {
    /// Where it is in the world.
    pub at: [f32; 3],
    /// How wide the band is there, in the world's units, 0 or more.
    pub width: f32,
    /// Its colour, as a vertex's, and its alpha.
    pub rgba: [u8; 4],
}

/// How a trail is drawn (SPEC-L.4.2): an image along it, `u` from its
/// first point to its last and `v` across, a tint, and whether its light
/// is added. ABI 1.9.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trail {
    /// An image of the package, as for a [`Glass`]; `None` for none.
    pub image: Option<ResourceId>,
    /// Multiplies the colour, 0–64 a channel.
    pub tint: [f32; 3],
    /// Its light is added to what is behind it.
    pub additive: bool,
}

fn flags(additive: bool) -> i32 {
    if additive {
        m3::ADDITIVE
    } else {
        0
    }
}

/// `dl_sparks` with `look`'s header and `sparks` (SPEC-L.4.1).
pub(crate) fn sparks(look: &Sparks, sparks: &[Spark]) -> Result<(), VyError> {
    if sparks.is_empty() || sparks.len() > m3::MAX_SPARKS as usize {
        return Err(VyError::Arg);
    }
    let mut b = Vec::with_capacity(m3::sparks_arg_bytes(sparks.len() as u32) as usize);
    b.extend_from_slice(&look.image.map_or(0, |r| i32::from(r.0)).to_le_bytes());
    for v in look.tint {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&i32::from(look.cells).to_le_bytes());
    b.extend_from_slice(&flags(look.additive).to_le_bytes());
    for s in sparks {
        let [x, y, z] = s.at;
        let mut one = row::<24>(&[x, y, z, s.size]);
        one[16..20].copy_from_slice(&s.rgba);
        one[20] = s.cell;
        one[22..].copy_from_slice(&s.turn.to_le_bytes());
        b.extend_from_slice(&one);
    }
    // SAFETY: `b` holds the 24 + 24 · count bytes `dl_sparks` reads.
    check(unsafe { raw::dl_sparks(b.as_ptr(), sparks.len() as i32) }).map(drop)
}

/// `dl_trail` with `look`'s header and `points` (SPEC-L.4.2).
pub(crate) fn trail(look: &Trail, points: &[TrailPoint]) -> Result<(), VyError> {
    let (least, most) = m3::TRAIL_POINTS;
    if !(least as usize..=most as usize).contains(&points.len()) {
        return Err(VyError::Arg);
    }
    let mut b = Vec::with_capacity(m3::trail_arg_bytes(points.len() as u32) as usize);
    b.extend_from_slice(&look.image.map_or(0, |r| i32::from(r.0)).to_le_bytes());
    for v in look.tint {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&flags(look.additive).to_le_bytes());
    b.extend_from_slice(as_laid(points));
    // SAFETY: `b` holds the 20 + 20 · count bytes `dl_trail` reads.
    check(unsafe { raw::dl_trail(b.as_ptr(), points.len() as i32) }).map(drop)
}

/// `dl_scene` with `scene`'s bytes (SPEC-D.5.3).
pub(crate) fn scene(scene: &Scene) -> Result<(), VyError> {
    let b = scene.bytes();
    // SAFETY: `b` holds the 172 bytes `dl_scene` reads.
    check(unsafe { raw::dl_scene(b.as_ptr()) }).map(drop)
}

/// `dl_mesh` with `mesh`'s bytes (SPEC-D.5.4).
pub(crate) fn mesh(model: ModelId, mesh: &Mesh) -> Result<(), VyError> {
    let b = mesh.bytes();
    // SAFETY: `b` holds the 72 bytes `dl_mesh` reads.
    check(unsafe { raw::dl_mesh(model.0 as i32, b.as_ptr()) }).map(drop)
}

/// The layer drawn in linear light (SPEC-H.2.2, SPEC-H.3.3 to H.3.5),
/// ABI 1.5: the colours of images and vertices are sRGB, glossy surfaces
/// shine with the sky, the fog shines towards the sun, and the picture
/// gets an exposure, a glow round what is brighter than `bloom_from` and a
/// filmic curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// What the light is multiplied by, 2^-20 to 64.
    pub exposure: f32,
    /// How much glow, 0–1; 0 for none.
    pub bloom: f32,
    /// What glows: light above this, 0–64.
    pub bloom_from: f32,
    /// How much the fog shines towards the sun, 0–4.
    pub haze: f32,
}

impl Look {
    fn bytes(&self) -> [u8; m3::LOOK_ARG_BYTES as usize] {
        let mut out = [0u8; m3::LOOK_ARG_BYTES as usize];
        for (d, v) in
            out.chunks_exact_mut(4)
                .zip([self.exposure, self.bloom, self.bloom_from, self.haze])
        {
            d.copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

/// A point light (SPEC-H.2.3, SPEC-H.3.1), ABI 1.5: fire, a muzzle's flash,
/// a blast. It casts no shadow. At most 16 a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// Where it is in the world.
    pub at: [f32; 3],
    /// Its colour, 0–64 a channel: brighter than white near it.
    pub color: [f32; 3],
    /// How far it reaches; past that it lights nothing.
    pub reach: f32,
}

impl Light {
    fn bytes(&self) -> [u8; m3::LIGHT_ARG_BYTES as usize] {
        let mut out = [0u8; m3::LIGHT_ARG_BYTES as usize];
        let v = [
            self.at[0],
            self.at[1],
            self.at[2],
            self.color[0],
            self.color[1],
            self.color[2],
            self.reach,
        ];
        for (d, v) in out.chunks_exact_mut(4).zip(v) {
            d.copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

/// A model drawn see-through or adding its light (SPEC-H.2.4, SPEC-H.3.2),
/// ABI 1.5: smoke, glass, fire, a flash. Drawn after every mesh, in order,
/// over what is behind it and not over what is in front of it; it hides
/// nothing behind it and casts no shadow. Draw the far ones first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glass {
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// An image of the package, as for a [`Mesh`]; its alpha is read too.
    pub image: Option<ResourceId>,
    /// Multiplies the colour, 0–64 a channel: brighter than white glows.
    pub tint: [f32; 3],
    /// 0–1.
    pub gloss: f32,
    /// How much it covers what is behind it, 0–1, times the image's alpha.
    pub opacity: f32,
    /// Its colour as it is: no light, no shadow, but fog.
    pub unlit: bool,
    /// Its light is added to what is behind it, as fire and a flash's.
    pub additive: bool,
    /// Receives shadows.
    pub receives: bool,
}

impl Glass {
    /// An unlit glass laid over what is behind it at `opacity`.
    pub fn new(matrix: [f32; 12], opacity: f32) -> Self {
        Self {
            matrix,
            image: None,
            tint: [1.0; 3],
            gloss: 0.0,
            opacity,
            unlit: true,
            additive: false,
            receives: false,
        }
    }

    fn bytes(&self) -> [u8; m3::GLASS_ARG_BYTES as usize] {
        let mut out = [0u8; m3::GLASS_ARG_BYTES as usize];
        let flags = (if self.unlit { m3::UNLIT } else { 0 })
            | (if self.additive { m3::ADDITIVE } else { 0 })
            | (if self.receives { m3::RECEIVES } else { 0 });
        let mut words = [[0u8; 4]; 19];
        for (w, v) in words.iter_mut().zip(self.matrix) {
            *w = v.to_le_bytes();
        }
        words[12] = self.image.map_or(0, |r| i32::from(r.0)).to_le_bytes();
        words[13] = self.tint[0].to_le_bytes();
        words[14] = self.tint[1].to_le_bytes();
        words[15] = self.tint[2].to_le_bytes();
        words[16] = self.gloss.to_le_bytes();
        words[17] = self.opacity.to_le_bytes();
        words[18] = flags.to_le_bytes();
        for (d, w) in out.chunks_exact_mut(4).zip(words) {
            d.copy_from_slice(&w);
        }
        out
    }
}

/// `dl_look` with `look`'s bytes (SPEC-H.2.2).
pub(crate) fn look(look: &Look) -> Result<(), VyError> {
    let b = look.bytes();
    // SAFETY: `b` holds the 16 bytes `dl_look` reads.
    check(unsafe { raw::dl_look(b.as_ptr()) }).map(drop)
}

/// `dl_light` with `light`'s bytes (SPEC-H.2.3).
pub(crate) fn light(light: &Light) -> Result<(), VyError> {
    let b = light.bytes();
    // SAFETY: `b` holds the 28 bytes `dl_light` reads.
    check(unsafe { raw::dl_light(b.as_ptr()) }).map(drop)
}

/// `dl_glass` with `glass`'s bytes (SPEC-H.2.4).
pub(crate) fn glass(model: ModelId, glass: &Glass) -> Result<(), VyError> {
    let b = glass.bytes();
    // SAFETY: `b` holds the 76 bytes `dl_glass` reads.
    check(unsafe { raw::dl_glass(model.0 as i32, b.as_ptr()) }).map(drop)
}

/// A model drawn as water (SPEC-L.14, SPEC-L.15), ABI 1.9: four waves at
/// the page's `time` give each point a normal, and the surface mirrors
/// the sky by how slanting it is seen and the sun as a glitter. No vertex
/// moves, and the client has no clock: the same time draws the same
/// water. The water lies in the world's plane with `y` up. It needs a
/// [`Look`] and stands after the bent models.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// The water's own colour, linear, 0–4 a channel.
    pub colour: [f32; 3],
    /// The page's time for the waves, in seconds or as it likes.
    pub time: f32,
    /// Four waves: `[angle, length, height, speed]`, the angle in radians
    /// in the world's `x`–`z` plane; a height of 0 is none.
    pub waves: [[f32; 4]; 4],
}

impl Water {
    fn bytes(&self) -> [u8; m3::WATER_ARG_BYTES as usize] {
        let mut out = [0u8; m3::WATER_ARG_BYTES as usize];
        let values = self
            .matrix
            .iter()
            .chain(&self.colour)
            .chain([&self.time])
            .chain(self.waves.iter().flatten());
        for (d, v) in out.chunks_exact_mut(4).zip(values) {
            d.copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

/// An image's map (SPEC-L.18, SPEC-L.19), ABI 1.9: a second image of the
/// package, read where the first is, whose red multiplies the meshes'
/// gloss, whose green makes them metal (their shine in their own colour,
/// SPEC-L.19.2) and whose blue makes them glow in their own colour, `glow`
/// strong: steel in a leather belt, a lantern's panes, runes in a stone.
/// It needs a [`Look`]; one an image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Matter {
    /// The image whose meshes have the map.
    pub image: ResourceId,
    /// The map, square with a side a power of two up to 1024.
    pub map: ResourceId,
    /// 0–64: how strongly the map's blue glows.
    pub glow: f32,
}

/// An image's cut-out (SPEC-L.20, SPEC-L.21), ABI 1.9: where the image's
/// alpha is below `edge` the meshes with it are not there, in the picture,
/// the pass before the layer and the shadow map: a leaf on a flat square,
/// a sail with a torn edge, rope, hair, a fence. One an image; it needs
/// no [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// The image whose meshes have holes.
    pub image: ResourceId,
    /// 0.01–1: the least alpha where a surface is there.
    pub edge: f32,
}

/// `dl_cut` with `cut`'s image and edge (SPEC-L.20.2).
pub(crate) fn cut(cut: &Cut) -> Result<(), VyError> {
    // SAFETY: `dl_cut` reads no memory.
    check(unsafe { raw::dl_cut(i32::from(cut.image.0), cut.edge) }).map(drop)
}

/// The water's mirror (SPEC-L.22, SPEC-L.23), ABI 1.9: the layer's meshes
/// seen through the plane `y = height` are drawn first, and every
/// [`Water`] reads that picture where it mirrors, moved by its waves
/// `ripple` pixels at most: a ship at the quay, the houses, the
/// lighthouse. One a frame; it needs a [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mirror {
    /// The water's plane, its y in the world.
    pub height: f32,
    /// 0–64: how far the waves move what the water mirrors.
    pub ripple: f32,
}

/// `dl_mirror` with `mirror`'s numbers (SPEC-L.22.2).
pub(crate) fn mirror(mirror: &Mirror) -> Result<(), VyError> {
    // SAFETY: `dl_mirror` reads no memory.
    check(unsafe { raw::dl_mirror(mirror.height, mirror.ripple) }).map(drop)
}

/// A second shadow map (SPEC-L.24, SPEC-L.25), ABI 1.9: larger and
/// coarser than the [`Scene`]'s, round `centre`, `radius` across and
/// `reach` along the sun, for what the first does not reach: the houses,
/// the quay and the lighthouse far from the figures' sharp shadows. One a
/// frame; it needs no [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Far {
    /// Its middle in the world.
    pub centre: [f32; 3],
    /// How far it reaches across the sun.
    pub radius: f32,
    /// How far it reaches along the sun.
    pub reach: f32,
}

/// `dl_far` with `far`'s numbers (SPEC-L.24.2).
pub(crate) fn far(far: &Far) -> Result<(), VyError> {
    let [x, y, z] = far.centre;
    // SAFETY: `dl_far` reads no memory.
    check(unsafe { raw::dl_far(x, y, z, far.radius, far.reach) }).map(drop)
}

/// An image's translucency (SPEC-L.26, SPEC-L.27), ABI 1.9: the meshes
/// with it take the sun's light on their backs too, `amount` strong: a sail
/// against a low sun, leaves, ears. One an image; it needs a [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheer {
    /// The image whose meshes are translucent.
    pub image: ResourceId,
    /// 0–4: how much of the sun comes through.
    pub amount: f32,
}

/// `dl_sheer` with `sheer`'s image and amount (SPEC-L.26.2).
pub(crate) fn sheer(sheer: &Sheer) -> Result<(), VyError> {
    // SAFETY: `dl_sheer` reads no memory.
    check(unsafe { raw::dl_sheer(i32::from(sheer.image.0), sheer.amount) }).map(drop)
}

/// The wind (SPEC-L.28, SPEC-L.29), ABI 1.9: the vertices of the meshes
/// with an image sway, more the higher they stand over their matrix's
/// translation, in waves along the wind: grass, leaves, a sail, a flag. One
/// an image; it needs no [`Look`]. A bent model does not sway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    /// The image whose meshes sway.
    pub image: ResourceId,
    /// −1–1: the sway along x for each unit of height, at full strength.
    pub x: f32,
    /// −1–1: the sway along z for each unit of height, at full strength.
    pub z: f32,
    /// 0–2π: where in its swing the wind is; the page turns it with its
    /// time, the client keeps no clock.
    pub phase: f32,
}

/// `dl_wind` with `wind`'s image and numbers (SPEC-L.28.2).
pub(crate) fn wind(wind: &Wind) -> Result<(), VyError> {
    // SAFETY: `dl_wind` reads no memory.
    check(unsafe { raw::dl_wind(i32::from(wind.image.0), wind.x, wind.z, wind.phase) }).map(drop)
}

/// The clouds' shadow (SPEC-L.30, SPEC-L.31), ABI 1.9: an image laid over
/// the sun's light, along the sun onto the ground, so that what receives
/// shadow has less sun where the image is dark: clouds drifting over a
/// meadow, light dappled under leaves. One a list; it needs no [`Look`].
/// The image is square, its side a power of two of at most 1024; light
/// where the sun comes through, dark where it does not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Clouds {
    /// The image of the clouds.
    pub image: ResourceId,
    /// 2^-20–2^20: the world's units the image spans, before it repeats.
    pub scale: f32,
    /// 0–1: how far the image is moved along x, in its widths; the page
    /// moves it with its time to let the clouds drift.
    pub x: f32,
    /// 0–1: how far the image is moved along z, in its widths.
    pub z: f32,
    /// 0–1: how much of the sun the darkest of the image takes.
    pub strength: f32,
}

/// `dl_clouds` with `clouds`' image and numbers (SPEC-L.30.2).
pub(crate) fn clouds(clouds: &Clouds) -> Result<(), VyError> {
    let Clouds {
        image,
        scale,
        x,
        z,
        strength,
    } = *clouds;
    // SAFETY: `dl_clouds` reads no memory.
    check(unsafe { raw::dl_clouds(i32::from(image.0), scale, x, z, strength) }).map(drop)
}

/// `dl_matter` with `matter`'s bytes (SPEC-L.18.2).
pub(crate) fn matter(matter: &Matter) -> Result<(), VyError> {
    let mut b = [0u8; m3::MATTER_ARG_BYTES as usize];
    b[..4].copy_from_slice(&i32::from(matter.image.0).to_le_bytes());
    b[4..8].copy_from_slice(&i32::from(matter.map.0).to_le_bytes());
    b[8..].copy_from_slice(&matter.glow.to_le_bytes());
    // SAFETY: `b` holds the 12 bytes `dl_matter` reads.
    check(unsafe { raw::dl_matter(b.as_ptr()) }).map(drop)
}

/// One instance of a [`Many`]: where it stands and its tint.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct Instance {
    /// Model to world, 3 x 4, row by row.
    pub matrix: [f32; 12],
    /// Multiplies the colour, 0–2 a channel.
    pub tint: [f32; 3],
}

/// A model drawn many times (SPEC-L.16, SPEC-L.17), ABI 1.9: barrels on a
/// quay, people in a square, trees in a wood. Every instance is drawn as
/// a [`Mesh`] with its own matrix and tint and this image, gloss and
/// flags, and is counted with the model's triangles and vertices.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Many<'a> {
    /// An image of the package, as for a [`Mesh`]; `None` for none.
    pub image: Option<ResourceId>,
    /// 0–1.
    pub gloss: f32,
    /// Their colour as it is: no light, no shadow, but fog.
    pub unlit: bool,
    /// They cast shadows.
    pub casts: bool,
    /// They receive shadows.
    pub receives: bool,
    /// They have lines of their own under a [`Toon`]; false for grass and
    /// leaves, where a line round each blade is a black scribble. What
    /// stands before them has its line all the same.
    pub lined: bool,
    /// 1 to 4 096 instances.
    pub instances: &'a [Instance],
}

/// `dl_many` with `many`'s bytes (SPEC-L.16.2).
pub(crate) fn many(model: ModelId, many: &Many) -> Result<(), VyError> {
    let n = many.instances.len();
    if n == 0 || n > m3::MAX_INSTANCES as usize {
        return Err(VyError::Arg);
    }
    let flags = (if many.unlit { m3::UNLIT } else { 0 })
        | (if many.casts { m3::CASTS } else { 0 })
        | (if many.receives { m3::RECEIVES } else { 0 })
        | (if many.lined { 0 } else { m3::UNLINED });
    let image = many.image.map_or(0, |id| i32::from(id.0));
    let mut b = Vec::with_capacity(m3::many_arg_bytes(n as u32) as usize);
    b.extend_from_slice(&image.to_le_bytes());
    b.extend_from_slice(&many.gloss.to_le_bytes());
    b.extend_from_slice(&flags.to_le_bytes());
    b.extend_from_slice(as_laid(many.instances));
    // SAFETY: `b` holds the 12 + 60 · count bytes `dl_many` reads.
    check(unsafe { raw::dl_many(model.0 as i32, b.as_ptr(), n as i32) }).map(drop)
}

/// `dl_water` with `water`'s bytes (SPEC-L.14.2).
pub(crate) fn water(model: ModelId, water: &Water) -> Result<(), VyError> {
    let b = water.bytes();
    // SAFETY: `b` holds the 128 bytes `dl_water` reads.
    check(unsafe { raw::dl_water(model.0 as i32, b.as_ptr()) }).map(drop)
}

/// How light falls in the layer (SPEC-I.2.2, SPEC-I.3.1 to SPEC-I.3.7),
/// ABI 1.6. It needs a [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shade {
    /// How far round a point other surfaces darken it, in the world's
    /// units, 2^-20 to 16.
    pub ao_radius: f32,
    /// How dark corners, creases and the ground under things get, 0–1; 0
    /// for none.
    pub ao_strength: f32,
    /// How soft the sun's shadow is, 0–4; 0 as in 1.5.
    pub soft: u8,
    /// How many points an image seen at a slant is read at, 1–16; 1 as in
    /// 1.5. The ground ahead stays sharp to the horizon.
    pub sharp: u8,
    /// How strong the sun's shafts past what stands in its way are, 0–4;
    /// 0 for none.
    pub shafts: f32,
}

impl Shade {
    fn bytes(&self) -> [u8; m3::SHADE_ARG_BYTES as usize] {
        let mut out = [0u8; m3::SHADE_ARG_BYTES as usize];
        let words = [
            self.ao_radius.to_le_bytes(),
            self.ao_strength.to_le_bytes(),
            i32::from(self.soft).to_le_bytes(),
            i32::from(self.sharp).to_le_bytes(),
            self.shafts.to_le_bytes(),
        ];
        for (d, w) in out.chunks_exact_mut(4).zip(words) {
            d.copy_from_slice(&w);
        }
        out
    }
}

/// How the picture is finished after the curve (SPEC-I.2.3, SPEC-I.3.8),
/// ABI 1.6. It needs a [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    /// 0–2: 0 grey, 1 as it is, 2 twice as colourful.
    pub saturation: f32,
    /// 0.5–2: 1 as it is.
    pub contrast: f32,
    /// −1 to 1: above 0 warmer, below 0 colder.
    pub warmth: f32,
    /// 0–1: how much darker the corners are.
    pub vignette: f32,
    /// 0–1: how much crisper edges are.
    pub sharpen: f32,
}

impl Grade {
    fn bytes(&self) -> [u8; m3::GRADE_ARG_BYTES as usize] {
        let mut out = [0u8; m3::GRADE_ARG_BYTES as usize];
        let v = [
            self.saturation,
            self.contrast,
            self.warmth,
            self.vignette,
            self.sharpen,
        ];
        for (d, v) in out.chunks_exact_mut(4).zip(v) {
            d.copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

/// The layer drawn as a drawing (SPEC-L.6.2, SPEC-L.7), ABI 1.9: the
/// sun's and the lights' light in a few tones, the shadow side in its own
/// colour, the sky's light the same over a body, and ink lines where a
/// shape ends against what is behind it or a surface folds. The stairs
/// along the picture's edges are evened (SPEC-L.7.5). It needs a [`Look`],
/// and stands after the reliefs and before the bent models.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Toon {
    /// 0–4 tones; 0 leaves the light as it is.
    pub bands: u8,
    /// 0–0.25: how soft the step between two tones is.
    pub soft: f32,
    /// 0–2 a channel, linear: the shadow side's colour.
    pub shadow: [f32; 3],
    /// 0–1: how much the sky's light is the same up and down a body.
    pub flat: f32,
    /// 0–4 logical pixels: the lines' width; 0 draws none.
    pub ink: f32,
    /// 0–1 a channel, linear: the lines' colour.
    pub ink_rgb: [f32; 3],
    /// 0.001–1: a jump in depth, as a part of the depth, that makes a line.
    pub edge: f32,
    /// 0–180 degrees: a fold of the surface that makes a line; 0 none.
    pub crease: f32,
}

impl Toon {
    fn bytes(&self) -> [u8; m3::TOON_ARG_BYTES as usize] {
        let mut out = [0u8; m3::TOON_ARG_BYTES as usize];
        out[..4].copy_from_slice(&i32::from(self.bands).to_le_bytes());
        let v = [
            self.soft,
            self.shadow[0],
            self.shadow[1],
            self.shadow[2],
            self.flat,
            self.ink,
            self.ink_rgb[0],
            self.ink_rgb[1],
            self.ink_rgb[2],
            self.edge,
            self.crease,
        ];
        for (d, v) in out[4..].chunks_exact_mut(4).zip(v) {
            d.copy_from_slice(&v.to_le_bytes());
        }
        out
    }
}

/// The layer as through a camera's lens (SPEC-L.8, SPEC-L.9), ABI 1.9:
/// sharp at `distance` from the eye, as far as `sharp` before and behind
/// it, then softer over `range` until it is `blur` soft. What is far
/// behind becomes a background and what is close a blur over it. Where
/// the sky is, the distance is the scene's `far`. It needs a [`Look`], and
/// stands after the drawing style and before the bent models.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    /// 0–1 000 000: the depth from the eye, in the world's units, that is
    /// sharp.
    pub distance: f32,
    /// 0–1 000 000: how far before and behind `distance` it stays sharp.
    pub sharp: f32,
    /// 0.001–1 000 000: how far past that it takes to be as soft as it gets.
    pub range: f32,
    /// 0–1: how soft it gets; 0 draws the layer as without.
    pub blur: f32,
    /// 1–4: how wide the soft part spreads, about `2^size` pixels.
    pub size: u8,
}

impl Focus {
    fn bytes(&self) -> [u8; m3::FOCUS_ARG_BYTES as usize] {
        let mut out = [0u8; m3::FOCUS_ARG_BYTES as usize];
        for (d, v) in
            out[..16]
                .chunks_exact_mut(4)
                .zip([self.distance, self.sharp, self.range, self.blur])
        {
            d.copy_from_slice(&v.to_le_bytes());
        }
        out[16..].copy_from_slice(&i32::from(self.size).to_le_bytes());
        out
    }
}

/// A light edge on the lit meshes with an image, where they turn away from
/// the eye with the sun behind them (SPEC-L.10, SPEC-L.11), ABI 1.9: the
/// backlight that outlines a figure against a low sun. It is given by
/// image, so that a page gives it to its figures and not to the ground,
/// which is also seen at a slant far off. It needs a [`Look`]. One an
/// image, at most 64 a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rim {
    /// The image whose meshes have the edge.
    pub image: ResourceId,
    /// 0–16: how bright the edge is, times the sun.
    pub strength: f32,
    /// 0.01–1: how far in from the outline it reaches, as `n·v`.
    pub width: f32,
}

impl Rim {
    fn bytes(&self) -> [u8; m3::RIM_ARG_BYTES as usize] {
        let mut out = [0u8; m3::RIM_ARG_BYTES as usize];
        out[..4].copy_from_slice(&i32::from(self.image.0).to_le_bytes());
        out[4..8].copy_from_slice(&self.strength.to_le_bytes());
        out[8..].copy_from_slice(&self.width.to_le_bytes());
        out
    }
}

/// The fog and the haze towards the sun thinned out with height (SPEC-L.12,
/// SPEC-L.13), ABI 1.9: as thick as the scene says below `base` and
/// thinner by `1/e` for each `falloff` above it, so that the haze lies low
/// over water and quay and the sky above it keeps its colours. It needs a
/// [`Look`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// −1 048 576 to 1 048 576: the height in the world below which the
    /// fog is as thick as the scene says.
    pub base: f32,
    /// 0.001–1 048 576: how far up it takes to thin by `1/e`.
    pub falloff: f32,
}

impl Air {
    fn bytes(&self) -> [u8; m3::AIR_ARG_BYTES as usize] {
        let mut out = [0u8; m3::AIR_ARG_BYTES as usize];
        out[..4].copy_from_slice(&self.base.to_le_bytes());
        out[4..].copy_from_slice(&self.falloff.to_le_bytes());
        out
    }
}

/// An image of the package with a height in its alpha (SPEC-I.2.4,
/// SPEC-I.3.6), ABI 1.6: every lit mesh with the image is drawn with
/// normals that follow it, so that joints, cracks and grain catch and lose
/// the light. It needs a [`Look`]. One an image, at most 64 a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Relief {
    /// The image.
    pub image: ResourceId,
    /// How deep its height is, in the world's units, 2^-20 to 1.
    pub depth: f32,
}

impl Relief {
    fn bytes(&self) -> [u8; m3::RELIEF_ARG_BYTES as usize] {
        let mut out = [0u8; m3::RELIEF_ARG_BYTES as usize];
        out[..4].copy_from_slice(&i32::from(self.image.0).to_le_bytes());
        out[4..].copy_from_slice(&self.depth.to_le_bytes());
        out
    }
}

/// `dl_shade` with `shade`'s bytes (SPEC-I.2.2).
pub(crate) fn shade(shade: &Shade) -> Result<(), VyError> {
    let b = shade.bytes();
    // SAFETY: `b` holds the 20 bytes `dl_shade` reads.
    check(unsafe { raw::dl_shade(b.as_ptr()) }).map(drop)
}

/// `dl_grade` with `grade`'s bytes (SPEC-I.2.3).
pub(crate) fn grade(grade: &Grade) -> Result<(), VyError> {
    let b = grade.bytes();
    // SAFETY: `b` holds the 20 bytes `dl_grade` reads.
    check(unsafe { raw::dl_grade(b.as_ptr()) }).map(drop)
}

/// `dl_toon` with `toon`'s bytes (SPEC-L.6.2).
pub(crate) fn toon(toon: &Toon) -> Result<(), VyError> {
    let b = toon.bytes();
    // SAFETY: `b` holds the 48 bytes `dl_toon` reads.
    check(unsafe { raw::dl_toon(b.as_ptr()) }).map(drop)
}

/// `dl_focus` with `focus`'s bytes (SPEC-L.8.2).
pub(crate) fn focus(focus: &Focus) -> Result<(), VyError> {
    let b = focus.bytes();
    // SAFETY: `b` holds the 20 bytes `dl_focus` reads.
    check(unsafe { raw::dl_focus(b.as_ptr()) }).map(drop)
}

/// `dl_rim` with `rim`'s bytes (SPEC-L.10.2).
pub(crate) fn rim(rim: &Rim) -> Result<(), VyError> {
    let b = rim.bytes();
    // SAFETY: `b` holds the 12 bytes `dl_rim` reads.
    check(unsafe { raw::dl_rim(b.as_ptr()) }).map(drop)
}

/// `dl_air` with `air`'s bytes (SPEC-L.12.2).
pub(crate) fn air(air: &Air) -> Result<(), VyError> {
    let b = air.bytes();
    // SAFETY: `b` holds the 8 bytes `dl_air` reads.
    check(unsafe { raw::dl_air(b.as_ptr()) }).map(drop)
}

/// `dl_relief` with `relief`'s bytes (SPEC-I.2.4).
pub(crate) fn relief(relief: &Relief) -> Result<(), VyError> {
    let b = relief.bytes();
    // SAFETY: `b` holds the 8 bytes `dl_relief` reads.
    check(unsafe { raw::dl_relief(b.as_ptr()) }).map(drop)
}
