//! `vy-dev import`: a glTF 2.0 file (`.glb`, or `.gltf` with its buffers
//! beside it or in `data:` addresses) into an asset that `vy_sdk::asset`
//! reads, and its images as PNG files beside it
//! (`docs/3d-lager/studio/README.md`). Nothing of this is in the client
//! (SPEC §2, principle 3): a page takes the asset with `include_bytes!` and
//! the images as resources.
//!
//! Read: triangles with `POSITION`, `NORMAL`, `TEXCOORD_0`, `COLOR_0`,
//! `JOINTS_0` and `WEIGHTS_0`; materials' `baseColorFactor`,
//! `baseColorTexture`, `roughnessFactor` and `KHR_materials_unlit`; the
//! nodes of the scene with their translation, rotation and scale (or a
//! matrix, taken apart into them); skins; and animations of translation,
//! rotation and scale with `STEP` or `LINEAR` keys (`CUBICSPLINE` keeps
//! its values and blends them linearly, and says so).
//!
//! Refused, with the reason: anything but triangles, sparse accessors,
//! morph targets, a second set of joints (`JOINTS_1`), a skin of more than
//! 256 joints, images that are not PNG or not square with a side that is a
//! power of two of at most 1024 (SPEC-D.5.4), and any extension the file
//! requires. A part of more than 8 192 vertices is cut into parts of at
//! most that, so that a page can upload a large model one part a frame
//! within the frame's budget; a model may hold 65 536 (SPEC-D.5.1).
//!
//! The JSON is read with `serde_json`; the rest – the GLB container, the
//! accessors, base64 and the PNG header – is here.

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;

mod moves;
mod simplify;

/// Most vertices of a model (SPEC-D.5.1).
const MAX_VERTICES: usize = 65_536;
const _: () = assert!(PART_VERTICES <= MAX_VERTICES);
/// Most indices of a model (SPEC-D.5.1).
const MAX_INDICES: usize = 3_000_000;
/// Most vertices of a part the importer makes: a part of this size is at
/// most about half a megabyte, which a page uploads with `m3_skin` or
/// `m3_model` well inside one frame's budget (SPEC-9.3.4, 4 units of fuel
/// a byte against 8 000 000), so a page can upload a large model one part
/// a frame ([`vy_sdk::asset::Asset::upload_next`]).
const PART_VERTICES: usize = 8_192;
/// Most joints of a skin: a vertex names its joints with a byte.
const MAX_JOINTS: usize = 256;
/// The largest side of an image a `MESH` reads (SPEC-D.5.4).
const MAX_IMAGE_SIDE: u32 = 1024;
/// The most values an accessor may hold, `count` times its width: a part
/// of a million vertices, an index list of 3 000 000 and a clip of a
/// million keys all fit, and a file of a few hundred bytes cannot make the
/// importer reserve more than 2^24 numbers of each kind (granskning 0150,
/// fynd 2).
const MAX_ACCESSOR_VALUES: usize = 1 << 24;
/// The most bytes of an asset: what an instance holds of models at most
/// (SPEC-D.4.4), so a larger one could not be uploaded.
const MAX_ASSET_BYTES: usize = 64 << 20;
/// The most bytes of an image's PNG: a 1024 x 1024 one stored without
/// compression is about 4 MiB.
const MAX_PNG_BYTES: usize = 16 << 20;

/// What an import made.
#[derive(Clone, Debug, Default)]
pub struct Imported {
    /// The asset, `VYT1` (`vy_sdk::asset`).
    pub asset: Vec<u8>,
    /// The images: file name, PNG bytes and side in pixels.
    pub images: Vec<(String, Vec<u8>, u32)>,
    /// Parts, vertices, triangles, nodes, skins, joints and clips.
    pub summary: Summary,
    /// What was read differently from the file, one line each.
    pub notes: Vec<String>,
}

/// How much an asset holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    /// Parts (models).
    pub parts: usize,
    /// Vertices of all parts.
    pub vertices: usize,
    /// Triangles of all parts.
    pub triangles: usize,
    /// Nodes in the tree.
    pub nodes: usize,
    /// Skins.
    pub skins: usize,
    /// Joints of all skins.
    pub joints: usize,
    /// Clips.
    pub clips: usize,
}

/// Imports `path` into `out_dir`: `<stem>.vyt` and `<stem>-<i>.png`. Files
/// a `.gltf` names are read beside it.
pub fn import_file(path: &Path, out_dir: &Path) -> Result<Imported> {
    import_file_as(path, out_dir, &Ways::default())
}

/// How a file is imported.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ways<'a> {
    /// At most so many triangles in all, for a model seen far off or in a
    /// crowd ([`convert_to`]).
    pub triangles: Option<usize>,
    /// The asset is `<name>.vyt`: beside the whole one, with the same images.
    pub name: Option<&'a str>,
    /// An asset whose figure lends its clips to this one ([`lends`]).
    pub moves: Option<&'a Path>,
    /// Only these of them.
    pub clips: Option<&'a [&'a str]>,
}

/// `figure` with the clips of the asset `lender` besides its own, laid on
/// its joints by their names (`gltf/moves.rs`); `only` those that are named
/// there.
pub fn lends(figure: &mut Imported, lender: &[u8], only: Option<&[&str]>) -> Result<()> {
    let (asset, clips, notes) = moves::wears(&figure.asset, lender, only)?;
    (figure.asset, figure.summary.clips) = (asset, clips);
    figure.notes.extend(notes);
    Ok(())
}

/// [`import_file`] in the ways `ways`.
pub fn import_file_as(path: &Path, out_dir: &Path, ways: &Ways) -> Result<Imported> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow!("{} has no file name", path.display()))?
        .to_string();
    let dir = match path.parent() {
        Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let load = move |uri: &str| -> Result<Vec<u8>> {
        let p = beside(&dir, uri)?;
        std::fs::read(&p).with_context(|| format!("reading {}", p.display()))
    };
    let mut imported = convert_to(&bytes, &stem, &load, ways.triangles)?;
    if let Some(from) = ways.moves {
        let lender = std::fs::read(from).with_context(|| format!("reading {}", from.display()))?;
        lends(&mut imported, &lender, ways.clips)?;
    }
    std::fs::create_dir_all(out_dir)?;
    let asset = ways.name.unwrap_or(&stem);
    std::fs::write(out_dir.join(format!("{asset}.vyt")), &imported.asset)?;
    for (name, png, _) in &imported.images {
        std::fs::write(out_dir.join(name), png)?;
    }
    Ok(imported)
}

/// The file in `dir` that `uri` names, a relative address as glTF has
/// them: decoded first, then refused unless every part of it is a plain
/// name (no `..`, `.`, root or drive), it has no `\\`, `:` or NUL, and the
/// file it leads to, links followed, lies in `dir` (granskning 0150, fynd
/// 1).
fn beside(dir: &Path, uri: &str) -> Result<PathBuf> {
    let name = percent_decode(uri)?;
    let refused = || anyhow!("the file names {uri:?}: only files beside it are read");
    if name.is_empty() || name.contains(['\\', ':', '\0']) {
        return Err(refused());
    }
    let rel = Path::new(&name);
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(refused());
    }
    let base = dir
        .canonicalize()
        .with_context(|| format!("reading {}", dir.display()))?;
    let full = base
        .join(rel)
        .canonicalize()
        .with_context(|| format!("reading {}", base.join(rel).display()))?;
    if !full.starts_with(&base) {
        return Err(refused());
    }
    Ok(full)
}

/// An error when an asset, or its images together, would be `bytes` and
/// that is more than an instance can hold (granskning 0150, fynd 2).
fn too_large(bytes: usize) -> Result<()> {
    if bytes > MAX_ASSET_BYTES {
        bail!("the asset would be more than {MAX_ASSET_BYTES} bytes, which no page can hold");
    }
    Ok(())
}

fn percent_decode(s: &str) -> Result<String> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let hex = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .ok_or_else(|| anyhow!("a bad %-escape in {s:?}"))?;
            out.push(hex);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| anyhow!("{s:?} is not UTF-8"))
}

/// Base64 as `data:` addresses have it (RFC 4648, with padding).
fn base64(s: &str) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => bail!("not base64"),
        };
        acc = (acc << 6) | u32::from(v);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Ok(out)
}

/// The JSON and the binary chunk of a `.glb`, or the JSON of a `.gltf`.
fn container(bytes: &[u8]) -> Result<(Value, Option<Vec<u8>>)> {
    if bytes.len() >= 12 && &bytes[..4] == b"glTF" {
        let word = |at: usize| -> Result<u32> {
            Ok(u32::from_le_bytes(
                bytes
                    .get(at..at + 4)
                    .ok_or_else(|| anyhow!("the GLB ends too soon"))?
                    .try_into()
                    .unwrap(),
            ))
        };
        if word(4)? != 2 {
            bail!("GLB version {}: only glTF 2.0 is read", word(4)?);
        }
        let total = (word(8)? as usize).min(bytes.len());
        let (mut at, mut json, mut bin) = (12usize, None, None);
        while at + 8 <= total {
            let (len, kind) = (word(at)? as usize, word(at + 4)?);
            let data = (at + 8)
                .checked_add(len)
                .and_then(|end| bytes.get(at + 8..end))
                .ok_or_else(|| anyhow!("a GLB chunk past the file's end"))?;
            match kind {
                0x4E4F_534A if json.is_none() => {
                    json = Some(serde_json::from_slice(data).context("the GLB's JSON")?)
                }
                0x004E_4942 if bin.is_none() => bin = Some(data.to_vec()),
                _ => {}
            }
            at = at
                .checked_add(8 + len.div_ceil(4) * 4)
                .ok_or_else(|| anyhow!("a GLB chunk past the file's end"))?;
        }
        let json = json.ok_or_else(|| anyhow!("a GLB without JSON"))?;
        Ok((json, bin))
    } else {
        let json = serde_json::from_slice(bytes).context("not a GLB, nor glTF's JSON")?;
        Ok((json, None))
    }
}

fn get<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

fn num(v: &Value, key: &str) -> Option<usize> {
    v.get(key).and_then(Value::as_u64).map(|n| n as usize)
}

fn floats<const N: usize>(v: &Value, key: &str, default: [f32; N]) -> Result<[f32; N]> {
    let Some(a) = v.get(key) else {
        return Ok(default);
    };
    let a = a
        .as_array()
        .filter(|a| a.len() == N)
        .ok_or_else(|| anyhow!("{key} is not {N} numbers"))?;
    let mut out = [0.0; N];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x
            .as_f64()
            .filter(|f| f.is_finite())
            .ok_or_else(|| anyhow!("{key} is not {N} numbers"))? as f32;
    }
    Ok(out)
}

/// An accessor read as floats (integers turned into floats, normalised
/// ones divided as glTF says) or as integers.
struct Acc {
    count: usize,
    width: usize,
    floats: Vec<f32>,
    ints: Vec<u32>,
}

struct Doc<'a> {
    json: &'a Value,
    buffers: Vec<Vec<u8>>,
}

impl Doc<'_> {
    /// How many numbers accessor `i` holds, read from its count and type
    /// without reading it.
    fn values(&self, i: usize) -> Result<usize> {
        let a = get(self.json, "accessors")
            .get(i)
            .ok_or_else(|| anyhow!("no accessor {i}"))?;
        let count = num(a, "count").ok_or_else(|| anyhow!("accessor {i} has no count"))?;
        let width = match a.get("type").and_then(Value::as_str) {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            Some("MAT4") => 16,
            t => bail!("accessor {i} is of type {t:?}"),
        };
        count
            .checked_mul(width)
            .filter(|&v| v <= MAX_ACCESSOR_VALUES)
            .ok_or_else(|| {
                anyhow!("accessor {i} holds {count} of {width}: more than {MAX_ACCESSOR_VALUES} numbers")
            })
    }

    fn accessor(&self, i: usize) -> Result<Acc> {
        let a = get(self.json, "accessors")
            .get(i)
            .ok_or_else(|| anyhow!("no accessor {i}"))?;
        if a.get("sparse").is_some() {
            bail!("accessor {i} is sparse: export without sparse accessors");
        }
        let count = num(a, "count").ok_or_else(|| anyhow!("accessor {i} has no count"))?;
        let width = match a.get("type").and_then(Value::as_str) {
            Some("SCALAR") => 1,
            Some("VEC2") => 2,
            Some("VEC3") => 3,
            Some("VEC4") => 4,
            Some("MAT4") => 16,
            t => bail!("accessor {i} is of type {t:?}"),
        };
        let kind = num(a, "componentType").unwrap_or(0);
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => bail!("accessor {i} has component type {kind}"),
        };
        let normalized = a.get("normalized").and_then(Value::as_bool) == Some(true);
        // Bounded before anything is reserved (granskning 0150, fynd 2).
        let values = self.values(i)?;
        let Some(view) = num(a, "bufferView") else {
            // No data: zeros (glTF 2.0, 3.6.2.1).
            return Ok(Acc {
                count,
                width,
                floats: vec![0.0; values],
                ints: vec![0; values],
            });
        };
        let v = get(self.json, "bufferViews")
            .get(view)
            .ok_or_else(|| anyhow!("no buffer view {view}"))?;
        let buffer = self
            .buffers
            .get(num(v, "buffer").unwrap_or(usize::MAX))
            .ok_or_else(|| anyhow!("buffer view {view} names no buffer"))?;
        let (vo, vl) = (
            num(v, "byteOffset").unwrap_or(0),
            num(v, "byteLength").unwrap_or(0),
        );
        let data = vo
            .checked_add(vl)
            .and_then(|end| buffer.get(vo..end))
            .ok_or_else(|| anyhow!("buffer view {view} lies outside its buffer"))?;
        // glTF 2.0, 3.6.2.4: a stride is at least an element and at most
        // 252 bytes; without one the elements lie packed.
        let stride = num(v, "byteStride").unwrap_or(size * width);
        if stride < size * width || stride > 252 {
            bail!("buffer view {view} has a byteStride of {stride}");
        }
        let start = num(a, "byteOffset").unwrap_or(0);
        if count > 0 {
            let end = stride
                .checked_mul(count - 1)
                .and_then(|e| e.checked_add(start))
                .and_then(|e| e.checked_add(size * width))
                .unwrap_or(usize::MAX);
            if end > data.len() {
                bail!("accessor {i} reads past its buffer view");
            }
        }
        // The accessor lies in its view, each element at least its size:
        // what it reserves is at most eight bytes for each byte of the
        // view.
        let mut acc = Acc {
            count,
            width,
            floats: Vec::with_capacity(values),
            ints: Vec::with_capacity(values),
        };
        for e in 0..count {
            for c in 0..width {
                let at = start + e * stride + c * size;
                let b = &data[at..at + size];
                let (f, n) = match kind {
                    5120 => {
                        let x = b[0] as i8;
                        let f = if normalized {
                            (f32::from(x) / 127.0).max(-1.0)
                        } else {
                            f32::from(x)
                        };
                        (f, x.max(0) as u32)
                    }
                    5121 => {
                        let x = b[0];
                        (
                            if normalized {
                                f32::from(x) / 255.0
                            } else {
                                f32::from(x)
                            },
                            u32::from(x),
                        )
                    }
                    5122 => {
                        let x = i16::from_le_bytes([b[0], b[1]]);
                        let f = if normalized {
                            (f32::from(x) / 32767.0).max(-1.0)
                        } else {
                            f32::from(x)
                        };
                        (f, x.max(0) as u32)
                    }
                    5123 => {
                        let x = u16::from_le_bytes([b[0], b[1]]);
                        (
                            if normalized {
                                f32::from(x) / 65535.0
                            } else {
                                f32::from(x)
                            },
                            u32::from(x),
                        )
                    }
                    5125 => {
                        let x = u32::from_le_bytes(b.try_into().unwrap());
                        (x as f32, x)
                    }
                    _ => {
                        let x = f32::from_le_bytes(b.try_into().unwrap());
                        if !x.is_finite() {
                            bail!("accessor {i} holds a number that is not finite");
                        }
                        (x, 0)
                    }
                };
                acc.floats.push(f);
                acc.ints.push(n);
            }
        }
        Ok(acc)
    }

    fn accessor_of(&self, attrs: &Value, name: &str, widths: &[usize]) -> Result<Option<Acc>> {
        match num(attrs, name) {
            None => Ok(None),
            Some(i) => {
                let a = self.accessor(i)?;
                if !widths.contains(&a.width) {
                    bail!("{name} has {} values a vertex", a.width);
                }
                Ok(Some(a))
            }
        }
    }
}

/// A part being made: a model's vertices and indices, with a skin.
#[derive(Clone, Default)]
struct Prim {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    colors: Vec<[u8; 3]>,
    skin: Vec<[u8; 8]>,
    indices: Vec<u32>,
}

impl Prim {
    fn push_from(&mut self, other: &Prim, v: usize) {
        self.positions.push(other.positions[v]);
        self.normals.push(other.normals[v]);
        self.uvs.push(other.uvs[v]);
        self.colors.push(other.colors[v]);
        if !other.skin.is_empty() {
            self.skin.push(other.skin[v]);
        }
    }

    /// With its share of `most` triangles, of `in_all` in the file.
    fn fewer(self, most: usize, in_all: usize, what: &str, notes: &mut Vec<String>) -> Prim {
        let had = self.indices.len() / 3;
        let share = (most.saturating_mul(had) / in_all.max(1)).max(4);
        if had <= share {
            return self;
        }
        let indices = simplify::simplify(
            &simplify::Shape {
                positions: &self.positions,
                uvs: &self.uvs,
                skin: &self.skin,
                indices: &self.indices,
            },
            share,
        );
        let left = indices.len() / 3;
        notes.push(if left > share {
            format!("{what}: {had} triangles made {left}, not the {share} asked for: its seams and open edges need them")
        } else {
            format!("{what}: {had} triangles made {left}")
        });
        let mut out = Prim::default();
        let mut map: HashMap<u32, u32> = HashMap::new();
        for v in indices {
            let i = *map.entry(v).or_insert_with(|| {
                out.push_from(&self, v as usize);
                (out.positions.len() - 1) as u32
            });
            out.indices.push(i);
        }
        out
    }

    /// Cut into parts of at most 8 192 vertices ([`PART_VERTICES`], well
    /// under the 65 536 of a model) and 3 000 000 indices, triangles in
    /// their order.
    fn split(self) -> Vec<Prim> {
        if self.positions.len() <= PART_VERTICES && self.indices.len() <= MAX_INDICES {
            return vec![self];
        }
        let mut out = Vec::new();
        let mut cur = Prim::default();
        let mut map: HashMap<u32, u32> = HashMap::new();
        for t in self.indices.chunks_exact(3) {
            let new = t.iter().filter(|v| !map.contains_key(v)).count();
            if cur.positions.len() + new > PART_VERTICES || cur.indices.len() + 3 > MAX_INDICES {
                out.push(std::mem::take(&mut cur));
                map.clear();
            }
            for &v in t {
                let i = *map.entry(v).or_insert_with(|| {
                    cur.push_from(&self, v as usize);
                    (cur.positions.len() - 1) as u32
                });
                cur.indices.push(i);
            }
        }
        if !cur.indices.is_empty() {
            out.push(cur);
        }
        out
    }
}

/// A linear channel into an sRGB byte, as a page's vertex colour is read
/// in linear light (SPEC-H.3.3).
fn srgb_byte(c: f32) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0 + 0.5).floor() as u8
}

/// Four weights into bytes that sum to 255: each rounded down, and what is
/// left given one at a time to the largest remainders, the first of equal
/// ones first. All zero gives the first joint all of it.
fn weight_bytes(w: [f32; 4]) -> [u8; 4] {
    let w = w.map(|x| x.max(0.0));
    let sum: f32 = w.iter().sum();
    if sum <= 0.0 {
        return [255, 0, 0, 0];
    }
    let scaled = w.map(|x| x / sum * 255.0);
    let mut out = scaled.map(|x| x.floor() as u8);
    let mut left = 255 - out.iter().map(|&b| u32::from(b)).sum::<u32>();
    let mut order = [0usize, 1, 2, 3];
    order.sort_by(|&a, &b| {
        let (ra, rb) = (scaled[a] - scaled[a].floor(), scaled[b] - scaled[b].floor());
        rb.total_cmp(&ra).then(a.cmp(&b))
    });
    for &i in order.iter().cycle() {
        if left == 0 {
            break;
        }
        out[i] += 1;
        left -= 1;
    }
    out
}

/// A glTF node's matrix (column by column) taken apart into translation,
/// rotation and scale; `None` when it shears.
fn decompose(m: &[f32; 16]) -> Option<([f32; 3], [f32; 4], [f32; 3])> {
    let col = |c: usize| [m[4 * c], m[4 * c + 1], m[4 * c + 2]];
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let (c0, c1, c2) = (col(0), col(1), col(2));
    let det = c0[0] * (c1[1] * c2[2] - c1[2] * c2[1]) - c1[0] * (c0[1] * c2[2] - c0[2] * c2[1])
        + c2[0] * (c0[1] * c1[2] - c0[2] * c1[1]);
    let mut s = [len(c0), len(c1), len(c2)];
    if s.contains(&0.0) {
        return None;
    }
    if det < 0.0 {
        s[0] = -s[0];
    }
    let r = [
        c0.map(|v| v / s[0]),
        c1.map(|v| v / s[1]),
        c2.map(|v| v / s[2]),
    ];
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if dot(r[0], r[1]).abs() > 1e-3 || dot(r[0], r[2]).abs() > 1e-3 || dot(r[1], r[2]).abs() > 1e-3
    {
        return None;
    }
    // Rows of R are a[i][j] = r[j][i].
    let a = |i: usize, j: usize| r[j][i];
    let tr = a(0, 0) + a(1, 1) + a(2, 2);
    let q = if tr > 0.0 {
        let k = 0.5 / (tr + 1.0).sqrt();
        [
            (a(2, 1) - a(1, 2)) * k,
            (a(0, 2) - a(2, 0)) * k,
            (a(1, 0) - a(0, 1)) * k,
            0.25 / k,
        ]
    } else if a(0, 0) > a(1, 1) && a(0, 0) > a(2, 2) {
        let k = 2.0 * (1.0 + a(0, 0) - a(1, 1) - a(2, 2)).sqrt();
        [
            0.25 * k,
            (a(0, 1) + a(1, 0)) / k,
            (a(0, 2) + a(2, 0)) / k,
            (a(2, 1) - a(1, 2)) / k,
        ]
    } else if a(1, 1) > a(2, 2) {
        let k = 2.0 * (1.0 + a(1, 1) - a(0, 0) - a(2, 2)).sqrt();
        [
            (a(0, 1) + a(1, 0)) / k,
            0.25 * k,
            (a(1, 2) + a(2, 1)) / k,
            (a(0, 2) - a(2, 0)) / k,
        ]
    } else {
        let k = 2.0 * (1.0 + a(2, 2) - a(0, 0) - a(1, 1)).sqrt();
        [
            (a(0, 2) + a(2, 0)) / k,
            (a(1, 2) + a(2, 1)) / k,
            0.25 * k,
            (a(1, 0) - a(0, 1)) / k,
        ]
    };
    Some(([m[12], m[13], m[14]], q, s))
}

/// The side of a PNG that a `MESH` can read (SPEC-D.5.4), from its header.
fn png_side(png: &[u8]) -> Result<u32> {
    const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if png.len() < 24 || &png[..8] != SIGNATURE || &png[12..16] != b"IHDR" {
        bail!("an image that is not PNG: export the textures as PNG");
    }
    let w = u32::from_be_bytes(png[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(png[20..24].try_into().unwrap());
    if w != h || !w.is_power_of_two() || w > MAX_IMAGE_SIDE {
        bail!(
            "an image of {w} x {h}: a model's image is square with a side that is a power of two of at most {MAX_IMAGE_SIDE} (SPEC-D.5.4)"
        );
    }
    Ok(w)
}

struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }
    fn u16(&mut self, v: u16) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn name(&mut self, s: &str) -> Result<()> {
        let n = u16::try_from(s.len()).map_err(|_| anyhow!("a name longer than 65 535 bytes"))?;
        self.u16(n);
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

fn index16(i: usize, what: &str) -> Result<u16> {
    u16::try_from(i)
        .ok()
        .filter(|&i| i != vy_sdk::asset::NONE)
        .ok_or_else(|| anyhow!("more {what} than an asset holds (65 534)"))
}

struct Material {
    tint: [f32; 3],
    gloss: f32,
    unlit: bool,
    image: Option<usize>,
}

/// Converts a glTF 2.0 file's bytes; `load` reads a file it names beside
/// it. `stem` names the images (`<stem>-<i>.png`).
pub fn convert(
    bytes: &[u8],
    stem: &str,
    load: &dyn Fn(&str) -> Result<Vec<u8>>,
) -> Result<Imported> {
    convert_to(bytes, stem, load, None)
}

/// [`convert`] with at most `triangles` triangles in all, each mesh its
/// share of them (`gltf/simplify.rs`). Every vertex left is one of the
/// file's; a mesh that cannot be brought down that far keeps what it needs,
/// and a note says so.
pub fn convert_to(
    bytes: &[u8],
    stem: &str,
    load: &dyn Fn(&str) -> Result<Vec<u8>>,
    triangles: Option<usize>,
) -> Result<Imported> {
    let (json, bin) = container(bytes)?;
    let asset_version = json
        .get("asset")
        .and_then(|a| a.get("version"))
        .and_then(Value::as_str);
    if asset_version.map(|v| v.split('.').next()) != Some(Some("2")) {
        bail!("glTF version {asset_version:?}: only 2.0 is read");
    }
    if let Some(req) = get(&json, "extensionsRequired").first() {
        bail!("the file requires the extension {req}, which is not read");
    }
    let mut notes = Vec::new();
    let mut buffers = Vec::new();
    for (i, b) in get(&json, "buffers").iter().enumerate() {
        let data = match b.get("uri").and_then(Value::as_str) {
            None if i == 0 => bin.clone().ok_or_else(|| anyhow!("buffer 0 has no data"))?,
            None => bail!("buffer {i} has no data"),
            Some(uri) if uri.starts_with("data:") => {
                let (_, data) = uri
                    .split_once(";base64,")
                    .ok_or_else(|| anyhow!("buffer {i}: a data address that is not base64"))?;
                base64(data)?
            }
            Some(uri) => load(uri)?,
        };
        let len = num(b, "byteLength").unwrap_or(data.len());
        if data.len() < len {
            bail!("buffer {i} is shorter than its byteLength");
        }
        buffers.push(data);
    }
    let doc = Doc {
        json: &json,
        buffers,
    };

    // The nodes of the scene, parents before children.
    let all = get(&json, "nodes");
    let roots: Vec<usize> = match json
        .get("scene")
        .and_then(Value::as_u64)
        .or_else(|| (!get(&json, "scenes").is_empty()).then_some(0))
    {
        Some(s) => get(
            get(&json, "scenes").get(s as usize).unwrap_or(&Value::Null),
            "nodes",
        )
        .iter()
        .filter_map(|n| n.as_u64().map(|n| n as usize))
        .collect(),
        None => {
            let children: Vec<usize> = all
                .iter()
                .flat_map(|n| get(n, "children"))
                .filter_map(|c| c.as_u64().map(|c| c as usize))
                .collect();
            (0..all.len()).filter(|i| !children.contains(i)).collect()
        }
    };
    let mut order: Vec<(usize, Option<usize>)> = Vec::new();
    let mut ours: HashMap<usize, usize> = HashMap::new();
    let mut stack: Vec<(usize, Option<usize>)> = roots.iter().rev().map(|&r| (r, None)).collect();
    while let Some((n, parent)) = stack.pop() {
        if n >= all.len() || ours.contains_key(&n) {
            bail!("node {n} is not a node of a tree");
        }
        ours.insert(n, order.len());
        order.push((n, parent));
        let me = order.len() - 1;
        for c in get(&all[n], "children").iter().rev() {
            let c = c
                .as_u64()
                .ok_or_else(|| anyhow!("node {n} has a child that is no node"))?;
            stack.push((c as usize, Some(me)));
        }
    }

    let mut w = Writer(Vec::new());
    let mut summary = Summary {
        nodes: order.len(),
        ..Summary::default()
    };

    // Images, as the materials use them.
    let mut images: Vec<(String, Vec<u8>, u32)> = Vec::new();
    let mut image_of: HashMap<usize, usize> = HashMap::new();
    let mut materials = Vec::new();
    for (mi, m) in get(&json, "materials").iter().enumerate() {
        let pbr = m.get("pbrMetallicRoughness").unwrap_or(&Value::Null);
        let base = floats::<4>(pbr, "baseColorFactor", [1.0; 4])?;
        let rough = pbr
            .get("roughnessFactor")
            .and_then(Value::as_f64)
            .unwrap_or(1.0) as f32;
        let image = match pbr.get("baseColorTexture").and_then(|t| num(t, "index")) {
            None => None,
            Some(t) => {
                let src = get(&json, "textures")
                    .get(t)
                    .and_then(|t| num(t, "source"))
                    .ok_or_else(|| anyhow!("material {mi}: texture {t} has no PNG source"))?;
                if let Some(&i) = image_of.get(&src) {
                    Some(i)
                } else {
                    let img = get(&json, "images")
                        .get(src)
                        .ok_or_else(|| anyhow!("no image {src}"))?;
                    let png = match (
                        num(img, "bufferView"),
                        img.get("uri").and_then(Value::as_str),
                    ) {
                        (Some(v), _) => {
                            let v = get(&json, "bufferViews")
                                .get(v)
                                .ok_or_else(|| anyhow!("image {src}: no buffer view {v}"))?;
                            let b = doc
                                .buffers
                                .get(num(v, "buffer").unwrap_or(usize::MAX))
                                .ok_or_else(|| anyhow!("image {src}: no buffer"))?;
                            let (o, l) = (
                                num(v, "byteOffset").unwrap_or(0),
                                num(v, "byteLength").unwrap_or(0),
                            );
                            o.checked_add(l)
                                .and_then(|end| b.get(o..end))
                                .ok_or_else(|| anyhow!("image {src} lies outside its buffer"))?
                                .to_vec()
                        }
                        (None, Some(uri)) if uri.starts_with("data:") => {
                            let (_, d) = uri.split_once(";base64,").ok_or_else(|| {
                                anyhow!("image {src}: a data address that is not base64")
                            })?;
                            base64(d)?
                        }
                        (None, Some(uri)) => load(uri)?,
                        _ => bail!("image {src} has no data"),
                    };
                    if png.len() > MAX_PNG_BYTES {
                        bail!(
                            "image {src} is {} bytes: at most {MAX_PNG_BYTES}",
                            png.len()
                        );
                    }
                    too_large(images.iter().map(|i| i.1.len()).sum::<usize>() + png.len())?;
                    let side = png_side(&png).with_context(|| format!("image {src}"))?;
                    let i = images.len();
                    images.push((format!("{stem}-{i}.png"), png, side));
                    image_of.insert(src, i);
                    Some(i)
                }
            }
        };
        let unlit = m
            .get("extensions")
            .and_then(|e| e.get("KHR_materials_unlit"))
            .is_some();
        materials.push(Material {
            tint: [base[0], base[1], base[2]].map(|c| c.clamp(0.0, 2.0)),
            gloss: (1.0 - rough).clamp(0.0, 1.0),
            unlit,
            image,
        });
    }

    w.0.extend_from_slice(vy_sdk::asset::MAGIC);
    let counts_at = w.0.len();
    for _ in 0..5 {
        w.u16(0);
    }
    for (name, _, _) in &images {
        w.name(name)?;
    }
    for &(n, parent) in &order {
        let node = &all[n];
        w.u16(match parent {
            Some(p) => index16(p, "nodes")?,
            None => vy_sdk::asset::NONE,
        });
        w.name(node.get("name").and_then(Value::as_str).unwrap_or(""))?;
        let (t, r, s) = if node.get("matrix").is_some() {
            let m = floats::<16>(node, "matrix", [0.0; 16])?;
            decompose(&m).ok_or_else(|| anyhow!("node {n}: a matrix that shears or is flat"))?
        } else {
            (
                floats::<3>(node, "translation", [0.0; 3])?,
                floats::<4>(node, "rotation", [0.0, 0.0, 0.0, 1.0])?,
                floats::<3>(node, "scale", [1.0; 3])?,
            )
        };
        for v in t.iter().chain(&r).chain(&s) {
            w.f32(*v);
        }
    }

    // Skins.
    let skins = get(&json, "skins");
    let mut rows = Vec::new();
    for (si, s) in skins.iter().enumerate() {
        let joints = get(s, "joints");
        if joints.is_empty() || joints.len() > MAX_JOINTS {
            bail!(
                "skin {si} has {} joints: a skin has 1 to {MAX_JOINTS}",
                joints.len()
            );
        }
        let ib = match num(s, "inverseBindMatrices") {
            Some(a) => {
                let a = doc.accessor(a)?;
                if a.width != 16 || a.count != joints.len() {
                    bail!("skin {si}: its inverse binds are not one MAT4 a joint");
                }
                a.floats
            }
            None => (0..joints.len())
                .flat_map(|_| {
                    [
                        1.0, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.,
                    ]
                })
                .collect(),
        };
        w.u16(joints.len() as u16);
        let begin = w.0.len();
        for (j, node) in joints.iter().enumerate() {
            let node = node.as_u64().map(|n| n as usize).unwrap_or(usize::MAX);
            let ours = ours
                .get(&node)
                .ok_or_else(|| anyhow!("skin {si}: joint {j} is not in the scene"))?;
            w.u16(index16(*ours, "nodes")?);
            let m = &ib[16 * j..16 * j + 16];
            // Column by column into a 3 x 4, row by row.
            for r in 0..3 {
                for c in 0..4 {
                    w.f32(m[4 * c + r]);
                }
            }
        }
        summary.joints += joints.len();
        rows.push(w.0[begin..].to_vec());
    }
    summary.skins = skins.len();
    // The parts' own skins come here when the parts have been read.
    let skins_end = w.0.len();
    let mut own = Vec::new();
    let mut owned = 0;

    // The triangles the file draws, for each mesh's share of a budget.
    let in_all: usize = order
        .iter()
        .filter_map(|&(n, _)| get(&json, "meshes").get(num(&all[n], "mesh")?))
        .flat_map(|mesh| get(mesh, "primitives"))
        .filter_map(|p| {
            let corners = num(p, "indices")
                .or_else(|| p.get("attributes").and_then(|a| num(a, "POSITION")))?;
            num(get(&json, "accessors").get(corners)?, "count")
        })
        .fold(0usize, |sum, n| sum.saturating_add(n / 3));

    // Parts: each primitive of each node's mesh, in the tree's order.
    let mut parts = 0usize;
    for (ours_index, &(n, _)) in order.iter().enumerate() {
        let node = &all[n];
        let Some(mi) = num(node, "mesh") else {
            continue;
        };
        let skin = num(node, "skin");
        if let Some(s) = skin {
            if s >= skins.len() {
                bail!("node {n} names skin {s}, which is not there");
            }
        }
        let joints = skin.map_or(0, |s| get(&skins[s], "joints").len());
        let mesh = get(&json, "meshes")
            .get(mi)
            .ok_or_else(|| anyhow!("node {n} names mesh {mi}, which is not there"))?;
        for (pi, p) in get(mesh, "primitives").iter().enumerate() {
            let at = || format!("mesh {mi} primitive {pi}");
            if num(p, "mode").unwrap_or(4) != 4 {
                bail!(
                    "{}: not triangles (mode {}): triangulate before export",
                    at(),
                    num(p, "mode").unwrap_or(4)
                );
            }
            if !get(p, "targets").is_empty() {
                bail!(
                    "{}: morph targets are not read: apply the shape keys before export",
                    at()
                );
            }
            let attrs = p.get("attributes").unwrap_or(&Value::Null);
            if attrs.get("JOINTS_1").is_some() {
                bail!(
                    "{}: more than four joints a vertex (JOINTS_1): limit the weights to four",
                    at()
                );
            }
            let pos = doc
                .accessor_of(attrs, "POSITION", &[3])?
                .ok_or_else(|| anyhow!("{}: no POSITION", at()))?;
            let count = pos.count;
            let norm = doc.accessor_of(attrs, "NORMAL", &[3])?;
            let uv = doc.accessor_of(attrs, "TEXCOORD_0", &[2])?;
            let col = doc.accessor_of(attrs, "COLOR_0", &[3, 4])?;
            let jo = doc.accessor_of(attrs, "JOINTS_0", &[4])?;
            let we = doc.accessor_of(attrs, "WEIGHTS_0", &[4])?;
            for (name, a) in [
                ("NORMAL", &norm),
                ("TEXCOORD_0", &uv),
                ("COLOR_0", &col),
                ("JOINTS_0", &jo),
                ("WEIGHTS_0", &we),
            ] {
                if a.as_ref().is_some_and(|a| a.count != count) {
                    bail!("{}: {name} has another count than POSITION", at());
                }
            }
            let skinned = skin.is_some() && jo.is_some() && we.is_some();
            if skin.is_some() && !skinned {
                notes.push(format!(
                    "{}: on a skinned node without JOINTS_0 and WEIGHTS_0: drawn unbent",
                    at()
                ));
            }
            let mut prim = Prim::default();
            for v in 0..count {
                prim.positions.push([
                    pos.floats[3 * v],
                    pos.floats[3 * v + 1],
                    pos.floats[3 * v + 2],
                ]);
                prim.normals.push(match &norm {
                    Some(a) => [a.floats[3 * v], a.floats[3 * v + 1], a.floats[3 * v + 2]],
                    None => [0.0; 3],
                });
                prim.uvs.push(match &uv {
                    Some(a) => [a.floats[2 * v], a.floats[2 * v + 1]],
                    None => [0.0; 2],
                });
                prim.colors.push(match &col {
                    Some(a) => {
                        let at = a.width * v;
                        [
                            srgb_byte(a.floats[at]),
                            srgb_byte(a.floats[at + 1]),
                            srgb_byte(a.floats[at + 2]),
                        ]
                    }
                    None => [255; 3],
                });
                if skinned {
                    let (j, wt) = (jo.as_ref().unwrap(), we.as_ref().unwrap());
                    let weights = weight_bytes(core::array::from_fn(|i| wt.floats[4 * v + i]));
                    let mut b = [0u8; 8];
                    for i in 0..4 {
                        if weights[i] > 0 {
                            let joint = j.ints[4 * v + i] as usize;
                            if joint >= joints {
                                bail!(
                                    "{}: vertex {v} names joint {joint} of a skin of {joints}",
                                    at()
                                );
                            }
                            b[i] = joint as u8;
                        }
                        b[4 + i] = weights[i];
                    }
                    prim.skin.push(b);
                }
            }
            prim.indices = match num(p, "indices") {
                Some(i) => {
                    let a = doc.accessor(i)?;
                    if a.width != 1 {
                        bail!("{}: indices that are not scalars", at());
                    }
                    a.ints
                }
                None => (0..count as u32).collect(),
            };
            if prim.indices.is_empty() || !prim.indices.len().is_multiple_of(3) {
                bail!(
                    "{}: {} indices are not whole triangles",
                    at(),
                    prim.indices.len()
                );
            }
            if let Some(&bad) = prim.indices.iter().find(|&&i| i as usize >= count) {
                bail!("{}: index {bad} past its {count} vertices", at());
            }
            if norm.is_none() {
                // glTF 2.0: flat normals. Every triangle gets its own
                // three vertices with its face's normal.
                let mut flat = Prim::default();
                for t in prim.indices.chunks_exact(3) {
                    let [a, b, c] = [t[0], t[1], t[2]].map(|i| prim.positions[i as usize]);
                    let (u, v) = (
                        [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
                        [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
                    );
                    let n = [
                        u[1] * v[2] - u[2] * v[1],
                        u[2] * v[0] - u[0] * v[2],
                        u[0] * v[1] - u[1] * v[0],
                    ];
                    for &i in t {
                        flat.push_from(&prim, i as usize);
                        *flat.normals.last_mut().unwrap() = n;
                        flat.indices.push(flat.indices.len() as u32);
                    }
                }
                notes.push(format!("{}: no normals: each triangle drawn flat", at()));
                prim = flat;
            }
            let material = match num(p, "material") {
                Some(m) => materials
                    .get(m)
                    .ok_or_else(|| anyhow!("{}: no material {m}", at()))?,
                None => &Material {
                    tint: [1.0; 3],
                    gloss: 0.0,
                    unlit: false,
                    image: None,
                },
            };
            if let Some(most) = triangles {
                prim = prim.fewer(most, in_all, &at(), &mut notes);
            }
            let count = prim.positions.len();
            let pieces = prim.split();
            if pieces.len() > 1 {
                notes.push(format!(
                    "{}: {count} vertices, cut into {} parts",
                    at(),
                    pieces.len()
                ));
            }
            for mut piece in pieces {
                w.u16(index16(ours_index, "nodes")?);
                w.u16(match (skinned, skin) {
                    (true, Some(s)) => match own_joints(&mut piece.skin, &rows[s]) {
                        Some(skin) => {
                            own.extend(skin);
                            owned += 1;
                            index16(skins.len() + owned - 1, "skins")?
                        }
                        None => index16(s, "skins")?,
                    },
                    _ => vy_sdk::asset::NONE,
                });
                w.u16(match material.image {
                    Some(i) => index16(i, "images")?,
                    None => vy_sdk::asset::NONE,
                });
                for v in material.tint {
                    w.f32(v);
                }
                w.f32(material.gloss);
                w.u8(u8::from(material.unlit));
                let (vn, k) = (piece.positions.len(), piece.indices.len());
                w.u32(vn as u32);
                w.u32(k as u32);
                for v in 0..vn {
                    for x in piece.positions[v]
                        .iter()
                        .chain(&piece.normals[v])
                        .chain(&piece.uvs[v])
                    {
                        w.f32(*x);
                    }
                    w.0.extend_from_slice(&piece.colors[v]);
                    w.u8(0);
                }
                for &i in &piece.indices {
                    w.u16(i as u16);
                }
                if skinned {
                    for s in &piece.skin {
                        w.0.extend_from_slice(s);
                    }
                }
                parts += 1;
                summary.vertices += vn;
                summary.triangles += k / 3;
                too_large(w.0.len())?;
            }
        }
    }
    summary.parts = parts;

    // Clips. What the clips will hold is counted before each channel is
    // read, so that a small file cannot make the importer keep more than
    // an asset can be (granskning 0150, fynd 2). The count is the
    // channel's accessors as they stand, an upper bound on what is kept.
    let mut clips = 0usize;
    let mut kept = w.0.len();
    for (ai, anim) in get(&json, "animations").iter().enumerate() {
        let samplers = get(anim, "samplers");
        let mut channels = Vec::new();
        let mut duration = 0.0f32;
        for (ci, ch) in get(anim, "channels").iter().enumerate() {
            let target = ch.get("target").unwrap_or(&Value::Null);
            let path = match target.get("path").and_then(Value::as_str) {
                Some("translation") => 0u8,
                Some("rotation") => 1,
                Some("scale") => 2,
                p => {
                    notes.push(format!("animation {ai} channel {ci}: {p:?} is not read"));
                    continue;
                }
            };
            let Some(node) = num(target, "node").and_then(|n| ours.get(&n).copied()) else {
                notes.push(format!("animation {ai} channel {ci}: no node of the scene"));
                continue;
            };
            let s = num(ch, "sampler")
                .and_then(|s| samplers.get(s))
                .ok_or_else(|| anyhow!("animation {ai} channel {ci}: no sampler"))?;
            let interp = s
                .get("interpolation")
                .and_then(Value::as_str)
                .unwrap_or("LINEAR");
            let (input, output) = (
                num(s, "input").unwrap_or(usize::MAX),
                num(s, "output").unwrap_or(usize::MAX),
            );
            kept = doc
                .values(input)?
                .checked_add(doc.values(output)?)
                .and_then(|v| v.checked_mul(4))
                .and_then(|b| b.checked_add(kept))
                .unwrap_or(usize::MAX);
            if kept > MAX_ASSET_BYTES {
                bail!(
                    "animation {ai} channel {ci}: the asset would be more than {MAX_ASSET_BYTES} bytes, which no page can hold"
                );
            }
            let times = doc.accessor(input)?;
            let values = doc.accessor(output)?;
            let width = if path == 1 { 4 } else { 3 };
            if times.width != 1 || values.width != width {
                bail!("animation {ai} channel {ci}: keys of the wrong shape");
            }
            let keys = times.count;
            let (step, vals): (bool, Vec<f32>) = match interp {
                "STEP" | "LINEAR" if values.count == keys => (interp == "STEP", values.floats),
                "CUBICSPLINE" if values.count == 3 * keys => {
                    notes.push(format!(
                        "animation {ai} channel {ci}: CUBICSPLINE read as LINEAR between its values"
                    ));
                    let vals = (0..keys)
                        .flat_map(|k| {
                            values.floats[(3 * k + 1) * width..(3 * k + 2) * width].to_vec()
                        })
                        .collect();
                    (false, vals)
                }
                _ => bail!(
                    "animation {ai} channel {ci}: {interp} with {} values for {keys} keys",
                    values.count
                ),
            };
            if (1..keys).any(|i| times.floats[i] < times.floats[i - 1]) {
                bail!("animation {ai} channel {ci}: times that do not rise");
            }
            if let Some(&last) = times.floats.last() {
                duration = duration.max(last);
            }
            channels.push((node, path, step, times.floats, vals));
        }
        let name = anim
            .get("name")
            .and_then(Value::as_str)
            .map_or_else(|| format!("clip{ai}"), str::to_string);
        w.name(&name)?;
        w.f32(duration);
        w.u16(
            u16::try_from(channels.len())
                .map_err(|_| anyhow!("animation {ai}: too many channels"))?,
        );
        for (node, path, step, times, vals) in channels {
            w.u16(index16(node, "nodes")?);
            w.u8(path);
            w.u8(u8::from(step));
            w.u32(times.len() as u32);
            for t in times {
                w.f32(t);
            }
            for v in vals {
                w.f32(v);
            }
            too_large(w.0.len())?;
        }
        clips += 1;
    }
    summary.clips = clips;

    w.0.splice(skins_end..skins_end, own);
    let counts = [images.len(), order.len(), skins.len() + owned, parts, clips];
    for (i, (c, what)) in counts
        .iter()
        .zip(["images", "nodes", "skins", "parts", "clips"])
        .enumerate()
    {
        let c = index16(*c, what)?;
        w.0[counts_at + 2 * i..counts_at + 2 * i + 2].copy_from_slice(&c.to_le_bytes());
    }
    // What the page will read: the importer's output is read back with the
    // SDK's own reader before it is written.
    vy_sdk::asset::Asset::parse(&w.0)
        .map_err(|e| anyhow!("the asset made does not read back: {}", e.0))?;
    Ok(Imported {
        asset: w.0,
        images,
        summary,
        notes,
    })
}

/// A skin with no more joints than the vertices in `corners` hang on, and the
/// vertices numbered after it; `None` when they hang on all of `rows`, the
/// skin they had. A page sends each part's joints in every frame, and pays for
/// each: a head has no use for the feet's. The skin of the file stays where it
/// was, for what is measured against all of it (`Figure::worn`).
fn own_joints(corners: &mut [[u8; 8]], rows: &[u8]) -> Option<Vec<u8>> {
    /// A joint in the file: its node, and its inverse bind.
    const ROW: usize = 2 + 48;
    let mut used = [false; 256];
    for c in corners.iter() {
        for k in 0..4 {
            used[usize::from(c[k])] |= c[4 + k] > 0;
        }
    }
    let used: Vec<usize> = (0..rows.len() / ROW).filter(|&j| used[j]).collect();
    if used.is_empty() || used.len() == rows.len() / ROW {
        return None;
    }
    let mut to = [0u8; 256];
    let mut skin = (used.len() as u16).to_le_bytes().to_vec();
    for (k, &j) in used.iter().enumerate() {
        to[j] = k as u8;
        skin.extend_from_slice(&rows[ROW * j..ROW * (j + 1)]);
    }
    // One that weighs nothing is the first: it has to be one there is.
    for c in corners {
        for j in &mut c[..4] {
            *j = to[usize::from(*j)];
        }
    }
    Some(skin)
}

#[cfg(test)]
mod tests;
