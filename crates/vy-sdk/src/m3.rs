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

    /// The bytes `m3_model` reads (SPEC-D.5.1).
    pub fn to_bytes(&self) -> Vec<u8> {
        let n = self.positions.len();
        let mut out = Vec::with_capacity(8 + 36 * n + 2 * self.indices.len());
        out.extend_from_slice(&(n as u32).to_le_bytes());
        out.extend_from_slice(&(self.indices.len() as u32).to_le_bytes());
        for i in 0..n {
            for v in self.positions[i]
                .iter()
                .chain(&self.normals[i])
                .chain(&self.uvs[i])
            {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&self.colors[i]);
            out.push(0);
        }
        for i in &self.indices {
            out.extend_from_slice(&i.to_le_bytes());
        }
        out
    }
}

/// `m3_model`: uploads `model` and returns its id. `Arg` for what is not
/// a model (SPEC-D.5.1), `Quota` past 4 096 living models or 64 MiB
/// (SPEC-D.4.4). Costs a fuel a byte (SPEC-D.4.5).
pub fn upload(model: &Model) -> Result<ModelId, VyError> {
    let bytes = model.to_bytes();
    if bytes.len() > m3::MAX_MODEL_BYTES as usize {
        return Err(VyError::Arg);
    }
    // SAFETY: `bytes` is valid for its length.
    let id = unsafe { raw::m3_model(bytes.as_ptr(), bytes.len() as i32) };
    check(id)?;
    Ok(ModelId(id as u32))
}

/// `m3_drop`: the model is no longer living, and its id never is again
/// (SPEC-D.5.2).
pub fn drop_model(id: ModelId) -> Result<(), VyError> {
    // SAFETY: no pointers.
    check(unsafe { raw::m3_drop(id.0 as i32) }).map(drop)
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
    /// The eye sees from `near` to `far` along its line of sight.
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

    fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(m3::MESH_ARG_BYTES as usize);
        for v in self.matrix {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.image.map_or(0, |r| i32::from(r.0)).to_le_bytes());
        for v in self.tint {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.gloss.to_le_bytes());
        let flags = (if self.unlit { m3::UNLIT } else { 0 })
            | (if self.casts { m3::CASTS } else { 0 })
            | (if self.receives { m3::RECEIVES } else { 0 });
        out.extend_from_slice(&flags.to_le_bytes());
        out
    }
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
