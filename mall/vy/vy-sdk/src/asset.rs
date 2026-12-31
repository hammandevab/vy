//! Assets that `vy-dev import` makes from glTF 2.0 (a file from Blender or
//! another 3D program): parts to upload as models, a tree of nodes with a
//! rest pose, skins that bend parts by their joints, and clips that move
//! the nodes over time. The page takes the file with `include_bytes!` and
//! the images as resources in its manifest; nothing of it is in the client
//! (`docs/3d-lager/studio/README.md`).
//!
//! What a pose is happens here, in the page: [`Asset::sample`] reads a
//! clip at a time, [`Asset::world`] places every node, and
//! [`Asset::joints`] gives a skin's matrices, which a frame draws a skinned
//! part with. Everything is `f32` arithmetic in a fixed order, so the same
//! asset, clip and time give the same matrices on every machine (SPEC §2,
//! principle 5).
//!
//! The file, little-endian (`VYT1`):
//!
//! ```text
//! "VYT1", u16 images, u16 nodes, u16 skins, u16 parts, u16 clips
//! per image: u16 length, the PNG's file name in UTF-8
//! per node (parents before children): u16 parent (0xFFFF: none),
//!     u16 length, its name in UTF-8, t[3], r[4] (x, y, z, w), s[3]: f32
//! per skin: u16 joints, then per joint u16 node, inverse bind [12]: f32
//!     (3 x 4, row by row)
//! per part: u16 node, u16 skin (0xFFFF: none), u16 image (0xFFFF: none),
//!     tint[3], gloss: f32, u8 flags (bit 0: unlit), then the model as
//!     m3_model reads it (SPEC-D.5.1: u32 n, u32 k, n vertices of 36 bytes,
//!     k u16), and with a skin n times joints[4], weights[4]: u8, the
//!     weights summing to 255
//! per clip: u16 length, its name in UTF-8, f32 duration, u16 channels,
//!     then per channel u16 node, u8 path (0 translation, 1 rotation,
//!     2 scale), u8 step (1: no blending between keys), u32 keys,
//!     times[keys]: f32, values[keys x 3, or x 4 for a rotation]: f32
//! ```

use alloc::vec::Vec;

use crate::error::VyError;
use crate::frame::Frame;
use crate::m3::{self, Mesh, ModelId};

/// The four bytes an asset starts with.
pub const MAGIC: &[u8; 4] = b"VYT1";
/// "None" for a node's parent, a part's skin or a part's image.
pub const NONE: u16 = 0xFFFF;
/// Most joints a skin has: one byte names a joint in a vertex.
pub const MAX_JOINTS: usize = 256;

/// A 3 x 4 matrix, row by row, as `MESH` has it (SPEC-D.5.4).
pub type M34 = [f32; 12];

/// The matrix that changes nothing.
pub const IDENTITY: M34 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// A translation, a rotation (a quaternion `x, y, z, w`, need not be of
/// length 1) and a scale, applied scale first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trs {
    /// Translation.
    pub t: [f32; 3],
    /// Rotation, `x, y, z, w`.
    pub r: [f32; 4],
    /// Scale.
    pub s: [f32; 3],
}

impl Trs {
    /// Nothing moved.
    pub const REST: Trs = Trs {
        t: [0.0; 3],
        r: [0.0, 0.0, 0.0, 1.0],
        s: [1.0; 3],
    };

    /// As a 3 x 4 matrix: `T · R · S`. The rotation is divided by the
    /// square of the quaternion's length, so one that is not of length 1
    /// (a blend of two) is still a rotation, without a square root.
    pub fn matrix(&self) -> M34 {
        let [x, y, z, w] = self.r;
        let n = x * x + y * y + z * z + w * w;
        let k = if n > 0.0 { 2.0 / n } else { 0.0 };
        let (xx, yy, zz) = (x * x * k, y * y * k, z * z * k);
        let (xy, xz, yz) = (x * y * k, x * z * k, y * z * k);
        let (wx, wy, wz) = (w * x * k, w * y * k, w * z * k);
        let r = [
            [1.0 - (yy + zz), xy - wz, xz + wy],
            [xy + wz, 1.0 - (xx + zz), yz - wx],
            [xz - wy, yz + wx, 1.0 - (xx + yy)],
        ];
        let [sx, sy, sz] = self.s;
        [
            r[0][0] * sx,
            r[0][1] * sy,
            r[0][2] * sz,
            self.t[0],
            r[1][0] * sx,
            r[1][1] * sy,
            r[1][2] * sz,
            self.t[1],
            r[2][0] * sx,
            r[2][1] * sy,
            r[2][2] * sz,
            self.t[2],
        ]
    }

    /// `self` moved `w` (0–1) of the way to `other`: the translation and
    /// the scale linearly, the rotation by a linear blend along the
    /// shorter way, which [`Trs::matrix`] reads as a rotation.
    pub fn blend(&self, other: &Trs, w: f32) -> Trs {
        let lerp = |a: f32, b: f32| a + (b - a) * w;
        let d = self.r[0] * other.r[0]
            + self.r[1] * other.r[1]
            + self.r[2] * other.r[2]
            + self.r[3] * other.r[3];
        let sign = if d < 0.0 { -1.0 } else { 1.0 };
        Trs {
            t: core::array::from_fn(|i| lerp(self.t[i], other.t[i])),
            r: core::array::from_fn(|i| lerp(self.r[i], sign * other.r[i])),
            s: core::array::from_fn(|i| lerp(self.s[i], other.s[i])),
        }
    }
}

/// `a · b` for 3 x 4 matrices, as if each had the row `0 0 0 1` under it.
pub fn mul(a: &M34, b: &M34) -> M34 {
    let mut out = [0.0; 12];
    for r in 0..3 {
        for c in 0..4 {
            let mut v = a[4 * r] * b[c] + a[4 * r + 1] * b[4 + c] + a[4 * r + 2] * b[8 + c];
            if c == 3 {
                v += a[4 * r + 3];
            }
            out[4 * r + c] = v;
        }
    }
    out
}

/// A node of the asset's tree.
#[derive(Clone, Debug, PartialEq)]
pub struct Node<'a> {
    /// Its name in the 3D program ("hand.R"), or empty.
    pub name: &'a str,
    /// Its parent, always before it in [`Asset::nodes`].
    pub parent: Option<u16>,
    /// Where it is under its parent when nothing moves it.
    pub rest: Trs,
}

/// A skin: the nodes that are its joints, and for each the matrix from
/// the part's space to the joint's when the part was bound to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// The joints' nodes, in the order a vertex names them.
    pub joints: Vec<u16>,
    /// One for each joint.
    pub inverse_binds: Vec<M34>,
}

/// A part: a model with one image and one material, hung on a node or,
/// with a skin, bent by its joints.
#[derive(Clone, Debug, PartialEq)]
pub struct Part<'a> {
    /// The node it hangs on; a skinned part is placed by its joints alone.
    pub node: u16,
    /// Its skin.
    pub skin: Option<u16>,
    /// Its image, an index in [`Asset::images`].
    pub image: Option<u16>,
    /// Its colour (0–2 a channel, linear).
    pub tint: [f32; 3],
    /// Its gloss, 0–1.
    pub gloss: f32,
    /// Drawn without light (`KHR_materials_unlit`).
    pub unlit: bool,
    /// The bytes `m3_model` reads (SPEC-D.5.1).
    pub model: &'a [u8],
    /// With a skin, eight bytes a vertex: four joints, four weights.
    pub skin_bytes: Option<&'a [u8]>,
}

impl Part<'_> {
    /// The ball round its corners at rest, in its node's space: what a
    /// [`Sight`](crate::sight::Sight) asks for.
    pub fn ball(&self) -> (crate::space::V3, f32) {
        crate::sight::ball(self.model)
    }

    /// Uploads it: with a skin as a model with a skin (`m3_skin`, ABI 1.9,
    /// SPEC-L.2.1) of `joints` joints, its skin's, without as a model
    /// (`m3_model`, SPEC-D.5.1).
    pub fn upload(&self, joints: usize) -> Result<ModelId, VyError> {
        match self.skin_bytes {
            Some(skin) => {
                let bytes = m3::skin_bytes(self.model, skin, joints as u32).ok_or(VyError::Arg)?;
                m3::upload_skin(&bytes)
            }
            None => m3::upload(self.model),
        }
    }

    /// The bytes it takes with the client when it is uploaded, the `len`
    /// SPEC-D.4.4 counts.
    pub fn bytes(&self) -> usize {
        // A skin has a word more in its head and eight bytes more a vertex.
        self.model.len() + self.skin_bytes.map_or(0, |s| s.len() + 4)
    }

    /// Its vertices.
    pub fn vertices(&self) -> usize {
        u32::from_le_bytes(self.model[..4].try_into().unwrap()) as usize
    }

    /// Its triangles.
    pub fn triangles(&self) -> usize {
        u32::from_le_bytes(self.model[4..8].try_into().unwrap()) as usize / 3
    }
}

/// What a channel moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    /// The translation.
    Translation,
    /// The rotation.
    Rotation,
    /// The scale.
    Scale,
}

/// A channel: one of a node's three moved by keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Channel<'a> {
    /// The node.
    pub node: u16,
    /// What of it.
    pub path: Path,
    /// Held at a key until the next, without a blend.
    pub step: bool,
    /// The keys' times, rising, `f32` a key.
    times: &'a [u8],
    /// Three `f32` a key, four for a rotation.
    values: &'a [u8],
}

fn f32_at(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
}

/// Whether every number in `b` is one. By its bits: all of a number's
/// exponent is set in those that are infinite or none, and then one more at
/// its foot goes over into the sign's place, which was cleared. Two numbers at
/// a time and eight a round: a figure has some hundred thousand of them, and
/// it is read in a frame.
fn finite(b: &[u8]) -> bool {
    const EXPONENT: u64 = 0x7F80_0000_7F80_0000;
    const FOOT: u64 = 0x0080_0000_0080_0000;
    const OVER: u64 = 0x8000_0000_8000_0000;
    let two = |b: &[u8; 8]| (u64::from_le_bytes(*b) & EXPONENT) + FOOT;
    let (rounds, rest) = b.as_chunks::<32>();
    let mut bad = 0;
    for r in rounds {
        // Written out: a page is built small, and there a loop of four stays
        // a loop.
        let r = r.as_chunks::<8>().0;
        bad |= two(&r[0]) | two(&r[1]) | two(&r[2]) | two(&r[3]);
    }
    for r in rest.as_chunks::<4>().0 {
        let v = u64::from(u32::from_le_bytes(*r));
        bad |= (v & EXPONENT) + (FOOT & 0xFFFF_FFFF);
    }
    bad & OVER == 0
}

#[cfg(all(test, not(target_arch = "wasm32")))]
impl<'a> Channel<'a> {
    /// One for a test, of bytes as they lie in a file.
    pub(crate) fn of(node: u16, path: Path, times: &'a [u8], values: &'a [u8]) -> Self {
        Channel {
            node,
            path,
            step: false,
            times,
            values,
        }
    }
}

impl Channel<'_> {
    /// Number of keys.
    pub fn keys(&self) -> usize {
        self.times.len() / 4
    }

    /// Key `k`: its time, and its value as [`Channel::at`] gives it.
    pub fn key(&self, k: usize) -> (f32, [f32; 4]) {
        let w = self.width();
        let mut v = [0.0, 0.0, 0.0, 1.0];
        for (i, v) in v.iter_mut().enumerate().take(w) {
            *v = f32_at(self.values, k * w + i);
        }
        (f32_at(self.times, k), v)
    }

    fn width(&self) -> usize {
        match self.path {
            Path::Rotation => 4,
            _ => 3,
        }
    }

    /// Its value at time `t`: the first key's before it, the last's after
    /// it, and between two keys a blend of them (or the earlier for a
    /// step).
    pub fn at(&self, t: f32) -> [f32; 4] {
        let n = self.keys();
        let w = self.width();
        let value = |k: usize| -> [f32; 4] {
            let mut v = [0.0, 0.0, 0.0, 1.0];
            let key = &self.values[4 * k * w..][..4 * w];
            for (x, b) in v.iter_mut().zip(key.as_chunks::<4>().0) {
                *x = f32::from_le_bytes(*b);
            }
            v
        };
        if n == 0 {
            return [0.0, 0.0, 0.0, 1.0];
        }
        if t <= f32_at(self.times, 0) {
            return value(0);
        }
        if t >= f32_at(self.times, n - 1) {
            return value(n - 1);
        }
        // The last key at or before t: where it would be were they as far
        // apart as each other, which they most often are, or else sought.
        let (from, to) = (f32_at(self.times, 0), f32_at(self.times, n - 1));
        let near = ((t - from) / (to - from) * (n - 1) as f32) as usize;
        let (mut lo, mut hi) = (0, n - 1);
        for k in near.saturating_sub(1)..(near + 2).min(n) {
            if f32_at(self.times, k) <= t {
                lo = lo.max(k);
            } else {
                hi = hi.min(k);
            }
        }
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if f32_at(self.times, mid) <= t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let (a, b) = (value(lo), value(hi));
        if self.step {
            return a;
        }
        let (t0, t1) = (f32_at(self.times, lo), f32_at(self.times, hi));
        let u = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
        let mut sign = 1.0;
        if self.path == Path::Rotation {
            let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3];
            if d < 0.0 {
                sign = -1.0;
            }
        }
        core::array::from_fn(|i| a[i] + (sign * b[i] - a[i]) * u)
    }
}

/// A clip: channels over a time.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip<'a> {
    /// Its name in the 3D program ("Walk"), or `clip<i>`.
    pub name: &'a str,
    /// Its last key's time, in seconds.
    pub duration: f32,
    /// What it moves.
    pub channels: Vec<Channel<'a>>,
}

/// Where each node is under its parent at a moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    /// One a node, in [`Asset::nodes`]'s order.
    pub local: Vec<Trs>,
}

impl Pose {
    /// `self` moved `w` (0–1) of the way to `other`, node by node: for
    /// going from one clip into another.
    pub fn blend(&mut self, other: &Pose, w: f32) {
        for (a, b) in self.local.iter_mut().zip(&other.local) {
            *a = a.blend(b, w);
        }
    }
}

/// An asset read from its bytes, which it borrows.
#[derive(Clone, Debug, PartialEq)]
pub struct Asset<'a> {
    /// The images' file names, next to the asset; the page names each in
    /// its manifest and maps them to resource ids.
    pub images: Vec<&'a str>,
    /// The tree.
    pub nodes: Vec<Node<'a>>,
    /// The skins.
    pub skins: Vec<Skin>,
    /// The parts.
    pub parts: Vec<Part<'a>>,
    /// The clips.
    pub clips: Vec<Clip<'a>>,
}

/// Why bytes are not an asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetError(pub &'static str);

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], AssetError> {
        let end = self
            .at
            .checked_add(n)
            .filter(|&e| e <= self.b.len())
            .ok_or(AssetError("the asset ends too soon"))?;
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, AssetError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, AssetError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, AssetError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn f32(&mut self) -> Result<f32, AssetError> {
        let v = f32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if v.is_finite() {
            Ok(v)
        } else {
            Err(AssetError("a number that is not finite"))
        }
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], AssetError> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        Ok(out)
    }

    fn name(&mut self) -> Result<&'a str, AssetError> {
        let n = self.u16()? as usize;
        core::str::from_utf8(self.take(n)?).map_err(|_| AssetError("a name that is not UTF-8"))
    }
}

fn index(v: u16, len: usize, what: &'static str) -> Result<Option<u16>, AssetError> {
    match v {
        NONE => Ok(None),
        i if (i as usize) < len => Ok(Some(i)),
        _ => Err(AssetError(what)),
    }
}

impl<'a> Asset<'a> {
    /// Reads an asset, checking every index against what it names; the
    /// models themselves the client checks when they are uploaded.
    pub fn parse(bytes: &'a [u8]) -> Result<Self, AssetError> {
        let mut r = Reader { b: bytes, at: 0 };
        if r.take(4)? != MAGIC {
            return Err(AssetError("not an asset (VYT1)"));
        }
        let (images, nodes, skins, parts, clips) =
            (r.u16()?, r.u16()?, r.u16()?, r.u16()?, r.u16()?);
        let mut a = Asset {
            images: Vec::with_capacity(images as usize),
            nodes: Vec::with_capacity(nodes as usize),
            skins: Vec::with_capacity(skins as usize),
            parts: Vec::with_capacity(parts as usize),
            clips: Vec::with_capacity(clips as usize),
        };
        for _ in 0..images {
            a.images.push(r.name()?);
        }
        for i in 0..nodes as usize {
            let parent = index(r.u16()?, i, "a parent after its child")?;
            let name = r.name()?;
            let (t, q, s) = (r.floats::<3>()?, r.floats::<4>()?, r.floats::<3>()?);
            a.nodes.push(Node {
                name,
                parent,
                rest: Trs { t, r: q, s },
            });
        }
        for _ in 0..skins {
            let n = r.u16()? as usize;
            if n == 0 || n > MAX_JOINTS {
                return Err(AssetError("a skin with no joints or more than 256"));
            }
            let mut skin = Skin {
                joints: Vec::with_capacity(n),
                inverse_binds: Vec::with_capacity(n),
            };
            for _ in 0..n {
                let node = index(r.u16()?, a.nodes.len(), "a joint that is no node")?
                    .ok_or(AssetError("a joint that is no node"))?;
                skin.joints.push(node);
                skin.inverse_binds.push(r.floats::<12>()?);
            }
            a.skins.push(skin);
        }
        for _ in 0..parts {
            let node = index(r.u16()?, a.nodes.len(), "a part on no node")?
                .ok_or(AssetError("a part on no node"))?;
            let skin = index(r.u16()?, a.skins.len(), "a part with no such skin")?;
            let image = index(r.u16()?, a.images.len(), "a part with no such image")?;
            let tint = r.floats::<3>()?;
            let gloss = r.f32()?;
            let unlit = r.u8()? & 1 != 0;
            let start = r.at;
            let n = r.u32()? as usize;
            let k = r.u32()? as usize;
            r.take(n.checked_mul(36).ok_or(AssetError("too many vertices"))?)?;
            r.take(k.checked_mul(2).ok_or(AssetError("too many indices"))?)?;
            let model = &bytes[start..r.at];
            let skin_bytes = match skin {
                Some(s) => {
                    let b = r.take(8 * n)?;
                    let joints = a.skins[s as usize].joints.len() as u32;
                    // Eight bytes at a time and one answer for all: a
                    // figure has ten thousand of them, and it is read in a
                    // frame.
                    let mut wrong = false;
                    for v in b.as_chunks::<8>().0 {
                        let v = u64::from_le_bytes(*v);
                        let (j, w) = (v as u32, (v >> 32) as u32);
                        let two = (w & 0x00FF_00FF) + (w >> 8 & 0x00FF_00FF);
                        wrong |= (two & 0xFFFF) + (two >> 16) != 255;
                        // Written out: a page is built small, and there a
                        // loop of four stays a loop.
                        wrong |= (j & 0xFF) >= joints;
                        wrong |= (j >> 8 & 0xFF) >= joints;
                        wrong |= (j >> 16 & 0xFF) >= joints;
                        wrong |= (j >> 24) >= joints;
                    }
                    if wrong {
                        return Err(AssetError(
                            "a vertex whose weights do not sum to 255 or whose joint is not the skin's",
                        ));
                    }
                    Some(b)
                }
                None => None,
            };
            a.parts.push(Part {
                node,
                skin,
                image,
                tint,
                gloss,
                unlit,
                model,
                skin_bytes,
            });
        }
        for _ in 0..clips {
            let name = r.name()?;
            let duration = r.f32()?;
            let n = r.u16()?;
            let mut clip = Clip {
                name,
                duration,
                channels: Vec::with_capacity(n as usize),
            };
            for _ in 0..n {
                let node = index(r.u16()?, a.nodes.len(), "a channel on no node")?
                    .ok_or(AssetError("a channel on no node"))?;
                let path = match r.u8()? {
                    0 => Path::Translation,
                    1 => Path::Rotation,
                    2 => Path::Scale,
                    _ => return Err(AssetError("a channel that moves nothing known")),
                };
                let step = r.u8()? != 0;
                let keys = r.u32()? as usize;
                let width = if path == Path::Rotation { 4 } else { 3 };
                let times = r.take(keys.checked_mul(4).ok_or(AssetError("too many keys"))?)?;
                let values = r.take(
                    keys.checked_mul(4 * width)
                        .ok_or(AssetError("too many keys"))?,
                )?;
                if !finite(times) || !finite(values) {
                    return Err(AssetError("a number that is not finite"));
                }
                let mut last = f32::NEG_INFINITY;
                let mut falls = false;
                for b in times.as_chunks::<4>().0 {
                    let t = f32::from_le_bytes(*b);
                    falls |= t < last;
                    last = t;
                }
                if falls {
                    return Err(AssetError("a channel whose times do not rise"));
                }
                clip.channels.push(Channel {
                    node,
                    path,
                    step,
                    times,
                    values,
                });
            }
            a.clips.push(clip);
        }
        if r.at != bytes.len() {
            return Err(AssetError("bytes after the asset"));
        }
        Ok(a)
    }

    /// The first node named `name`.
    pub fn node(&self, name: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.name == name)
    }

    /// The first clip named `name`.
    pub fn clip(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|c| c.name == name)
    }

    /// Every node at rest.
    pub fn rest(&self) -> Pose {
        Pose {
            local: self.nodes.iter().map(|n| n.rest).collect(),
        }
    }

    /// Moves `pose` as clip `clip` has it at `t` seconds (held before its
    /// first key and after its last): the nodes it moves, and only those.
    pub fn sample(&self, clip: usize, t: f32, pose: &mut Pose) {
        for ch in &self.clips[clip].channels {
            let v = ch.at(t);
            let local = &mut pose.local[ch.node as usize];
            match ch.path {
                Path::Translation => local.t = [v[0], v[1], v[2]],
                Path::Rotation => local.r = v,
                Path::Scale => local.s = [v[0], v[1], v[2]],
            }
        }
    }

    /// Where the clip `clip` has node `node` at `t`, in its parent's space:
    /// where it rests if the clip does not move it.
    pub(crate) fn place_at(&self, clip: usize, node: usize, t: f32) -> [f32; 3] {
        let moves = |c: &&Channel| c.node as usize == node && matches!(c.path, Path::Translation);
        match self.clips[clip].channels.iter().rfind(moves) {
            Some(c) => {
                let v = c.at(t);
                [v[0], v[1], v[2]]
            }
            None => self.nodes[node].rest.t,
        }
    }

    /// Where every node is in the asset's own space for `pose`: its
    /// parent's matrix times its own.
    pub fn world(&self, pose: &Pose) -> Vec<M34> {
        let mut out: Vec<M34> = Vec::with_capacity(self.nodes.len());
        for (node, local) in self.nodes.iter().zip(&pose.local) {
            let m = local.matrix();
            out.push(match node.parent {
                Some(p) => mul(&out[p as usize], &m),
                None => m,
            });
        }
        out
    }

    /// Uploads every part, in order: their ids, for [`Asset::meshes`] and
    /// [`Asset::bends`]. A large asset is better uploaded a part a frame
    /// with [`Asset::upload_next`], since every byte uploaded counts against
    /// the frame's budget (SPEC-9.3.4).
    pub fn upload(&self) -> Result<Vec<ModelId>, VyError> {
        self.parts
            .iter()
            .map(|p| p.upload(p.skin.map_or(0, |s| self.skins[s as usize].joints.len())))
            .collect()
    }

    /// Uploads the next part not in `ids` and adds its id; true while parts
    /// are left. Called once a frame until it is false, it uploads a large
    /// asset within each frame's budget: `vy-dev import` makes parts of at
    /// most 8 192 vertices, about half a megabyte.
    pub fn upload_next(&self, ids: &mut Vec<ModelId>) -> Result<bool, VyError> {
        let Some(p) = self.parts.get(ids.len()) else {
            return Ok(false);
        };
        ids.push(p.upload(p.skin.map_or(0, |s| self.skins[s as usize].joints.len()))?);
        Ok(ids.len() < self.parts.len())
    }

    /// Draws the parts without a skin, each at its node in `world`
    /// ([`Asset::world`]) placed by `at` (the asset's space to the
    /// world's), with the [`Mesh`] `mesh` gives it with that matrix. A
    /// frame lays its meshes first (SPEC-D.4.2).
    pub fn meshes(
        &self,
        f: &mut Frame,
        ids: &[ModelId],
        at: &M34,
        world: &[M34],
        mesh: impl Fn(usize, &Part<'_>, M34) -> Mesh,
    ) -> Result<(), VyError> {
        for (i, (part, &id)) in self.parts.iter().zip(ids).enumerate() {
            if part.skin.is_none() {
                let m = mul(at, &world[part.node as usize]);
                f.mesh(id, &mesh(i, part, m))?;
            }
        }
        Ok(())
    }

    /// Draws the parts with a skin bent by their joints for the nodes at
    /// `world`, placed by `at`, with the [`Mesh`] `mesh` gives each with
    /// that matrix (SPEC-L.3.1). A frame lays its bends after its meshes,
    /// look, lights, shade, grade and reliefs (SPEC-L.2.3). ABI 1.9.
    pub fn bends(
        &self,
        f: &mut Frame,
        ids: &[ModelId],
        at: &M34,
        world: &[M34],
        mesh: impl Fn(usize, &Part<'_>, M34) -> Mesh,
    ) -> Result<(), VyError> {
        for (i, (part, &id)) in self.parts.iter().zip(ids).enumerate() {
            if let Some(skin) = part.skin {
                let joints = self.joints(skin as usize, world);
                f.bend(id, &mesh(i, part, *at), &joints)?;
            }
        }
        Ok(())
    }

    /// Skin `skin`'s joint matrices for the nodes placed at `world`
    /// ([`Asset::world`]): each joint's node times its inverse bind, which
    /// takes a vertex of the part from where it was bound to where the
    /// joint has it.
    pub fn joints(&self, skin: usize, world: &[M34]) -> Vec<M34> {
        let s = &self.skins[skin];
        s.joints
            .iter()
            .zip(&s.inverse_binds)
            .map(|(&j, ib)| mul(&world[j as usize], ib))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Wherever it stands among others, one that is no number is found, and
    /// the largest and the smallest that are numbers are none of them.
    #[test]
    fn one_that_is_no_number_is_found_wherever_it_is() {
        let most = [f32::MAX, f32::MIN, -0.0, f32::MIN_POSITIVE, 1.0e-45, 1.5];
        let row = |n: usize| (0..n).map(|k| most[k % most.len()]).collect::<Vec<f32>>();
        let bytes = |v: &[f32]| v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
        for n in 0..21 {
            assert!(finite(&bytes(&row(n))), "{n}");
            for k in 0..n {
                for no in [f32::NAN, -f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
                    let mut v = row(n);
                    v[k] = no;
                    assert!(!finite(&bytes(&v)), "{no} at {k} of {n}");
                }
            }
        }
    }

    /// A quarter turn about y takes x to −z, the scale applies first and
    /// the translation last, and a quaternion twice as long is the same
    /// turn.
    #[test]
    fn a_trs_is_translation_rotation_scale() {
        let s = core::f32::consts::FRAC_1_SQRT_2;
        let trs = Trs {
            t: [1.0, 2.0, 3.0],
            r: [0.0, s, 0.0, s],
            s: [2.0, 1.0, 1.0],
        };
        let m = trs.matrix();
        let p = [1.0, 0.0, 0.0];
        let at: [f32; 3] = core::array::from_fn(|r| {
            m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
        });
        assert!(
            at.iter()
                .zip([1.0, 2.0, 1.0])
                .all(|(a, b)| (a - b).abs() < 1e-6),
            "{at:?}"
        );
        let twice = Trs {
            r: [0.0, 2.0 * s, 0.0, 2.0 * s],
            ..trs
        };
        assert!(twice
            .matrix()
            .iter()
            .zip(&m)
            .all(|(a, b)| (a - b).abs() < 1e-6));
        assert_eq!(mul(&IDENTITY, &m), m);
        assert_eq!(mul(&m, &IDENTITY), m);
    }

    /// `upload_next` uploads one part a call, in order, and says when the
    /// last is up; `upload` and it give the same ids for the same parts.
    #[test]
    fn upload_next_uploads_one_part_a_call() {
        let mut b = vec![];
        b.extend_from_slice(MAGIC);
        for c in [0u16, 1, 0, 3, 0] {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b.extend_from_slice(&NONE.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.push(b'n');
        for v in [0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for _ in 0..3 {
            for v in [0u16, NONE, NONE] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            for v in [1.0f32, 1.0, 1.0, 0.5] {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b.push(0);
            b.extend_from_slice(&3u32.to_le_bytes());
            b.extend_from_slice(&3u32.to_le_bytes());
            b.extend_from_slice(&[0; 3 * 36]);
            for i in [0u16, 1, 2] {
                b.extend_from_slice(&i.to_le_bytes());
            }
        }
        let a = Asset::parse(&b).unwrap();
        crate::mock::reset();
        let mut ids = Vec::new();
        assert!(a.upload_next(&mut ids).unwrap());
        assert_eq!(ids.len(), 1);
        assert!(a.upload_next(&mut ids).unwrap());
        assert!(!a.upload_next(&mut ids).unwrap());
        assert_eq!(ids.len(), 3);
        assert!(!a.upload_next(&mut ids).unwrap());
        assert_eq!(ids.len(), 3);
        crate::mock::reset();
        let all = a.upload().unwrap();
        assert_eq!(all, ids);
    }

    /// The smallest asset, one node and one triangle, reads; and every
    /// broken one is refused rather than read wrongly.
    #[test]
    fn an_asset_is_read_whole_or_not_at_all() {
        let mut b = vec![];
        b.extend_from_slice(MAGIC);
        for c in [0u16, 1, 0, 1, 0] {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b.extend_from_slice(&NONE.to_le_bytes());
        b.extend_from_slice(&1u16.to_le_bytes());
        b.push(b'n');
        for v in [0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        // The part: node 0, no skin, no image, tint, gloss, flags.
        for v in [0u16, NONE, NONE] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for v in [1.0f32, 1.0, 1.0, 0.5] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.push(0);
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(&3u32.to_le_bytes());
        b.extend_from_slice(&[0; 3 * 36]);
        for i in [0u16, 1, 2] {
            b.extend_from_slice(&i.to_le_bytes());
        }
        let a = Asset::parse(&b).unwrap();
        assert_eq!(
            (
                a.nodes[0].name,
                a.parts[0].vertices(),
                a.parts[0].triangles()
            ),
            ("n", 3, 1)
        );
        assert_eq!(a.parts[0].model.len(), 8 + 3 * 36 + 6);
        assert_eq!(a.world(&a.rest()), vec![IDENTITY]);
        let mut wrong = b.clone();
        wrong[0] = b'X';
        assert!(Asset::parse(&wrong).is_err());
        assert!(Asset::parse(&b[..b.len() - 1]).is_err());
        let mut longer = b.clone();
        longer.push(0);
        assert!(Asset::parse(&longer).is_err());
        // The part on node 1, which is not there.
        let mut no_node = b.clone();
        let part = 4 + 10 + 2 + 3 + 40;
        no_node[part] = 1;
        assert!(Asset::parse(&no_node).is_err());
        // A rest pose that is not finite.
        let mut nan = b.clone();
        nan[4 + 10 + 2 + 3..4 + 10 + 2 + 3 + 4].copy_from_slice(&f32::NAN.to_le_bytes());
        assert!(Asset::parse(&nan).is_err());
    }
}
