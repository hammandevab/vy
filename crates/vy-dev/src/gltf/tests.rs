//! `vy-dev import` on glTF files the tests write themselves: a skinned
//! arm with a clip and an image, files of every kind it refuses, a part
//! too large for one model, and a `.gltf` with its buffer in a `data:`
//! address and no normals.

use super::*;
use serde_json::json;
use vy_sdk::asset::{Asset, Path as Moves, Trs};

/// The binary chunk of a test file and the views and accessors into it.
#[derive(Default)]
struct Bin {
    data: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    fn view(&mut self, bytes: &[u8]) -> usize {
        while !self.data.len().is_multiple_of(4) {
            self.data.push(0);
        }
        self.views.push(json!({
            "buffer": 0, "byteOffset": self.data.len(), "byteLength": bytes.len()
        }));
        self.data.extend_from_slice(bytes);
        self.views.len() - 1
    }

    fn accessor(
        &mut self,
        bytes: &[u8],
        component: u32,
        kind: &str,
        count: usize,
        normalized: bool,
    ) -> usize {
        let view = self.view(bytes);
        let mut a = json!({
            "bufferView": view, "componentType": component, "type": kind, "count": count
        });
        if normalized {
            a["normalized"] = json!(true);
        }
        self.accessors.push(a);
        self.accessors.len() - 1
    }

    fn floats(&mut self, v: &[f32], kind: &str, width: usize) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.accessor(&bytes, 5126, kind, v.len() / width, false)
    }

    fn u16s(&mut self, v: &[u16], kind: &str, width: usize) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.accessor(&bytes, 5123, kind, v.len() / width, false)
    }

    fn u32s(&mut self, v: &[u32]) -> usize {
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        self.accessor(&bytes, 5125, "SCALAR", v.len(), false)
    }

    fn u8s(&mut self, v: &[u8], kind: &str, width: usize) -> usize {
        self.accessor(v, 5121, kind, v.len() / width, false)
    }

    /// The document with its views, accessors and one buffer.
    fn into_glb(self, mut doc: Value) -> Vec<u8> {
        doc["bufferViews"] = json!(self.views);
        doc["accessors"] = json!(self.accessors);
        doc["buffers"] = json!([{ "byteLength": self.data.len() }]);
        doc["asset"] = json!({ "version": "2.0" });
        glb(&doc, &self.data)
    }
}

fn glb(doc: &Value, bin: &[u8]) -> Vec<u8> {
    let mut j = serde_json::to_vec(doc).unwrap();
    while !j.len().is_multiple_of(4) {
        j.push(b' ');
    }
    let mut b = bin.to_vec();
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    let total = 12 + 8 + j.len() + 8 + b.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(j.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&j);
    out.extend_from_slice(&(b.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942u32.to_le_bytes());
    out.extend_from_slice(&b);
    out
}

/// The signature and header of a PNG of `w` x `h`: what the importer
/// reads of one.
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
    p.extend_from_slice(&13u32.to_be_bytes());
    p.extend_from_slice(b"IHDR");
    p.extend_from_slice(&w.to_be_bytes());
    p.extend_from_slice(&h.to_be_bytes());
    p.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    p
}

fn none(_: &str) -> Result<Vec<u8>> {
    bail!("no files beside it")
}

/// An arm of two joints, the root at the origin and the elbow at y = 1:
/// four vertices at y = 0 on the root, two at y = 1 shared half and half,
/// four at y = 2 on the elbow. A clip "Bend" turns the elbow 90 degrees
/// about z over a second. One image, 2 x 2.
fn arm(image: &[u8]) -> Vec<u8> {
    let mut b = Bin::default();
    let mut pos = Vec::new();
    let mut joints = Vec::new();
    let mut weights = Vec::new();
    for (y, w) in [(0.0, [1.0, 0.0]), (2.0, [0.0, 1.0])] {
        for (x, z) in [(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)] {
            pos.extend_from_slice(&[x, y, z]);
            joints.extend_from_slice(&[0u16, 1, 0, 0]);
            weights.extend_from_slice(&[w[0], w[1], 0.0, 0.0]);
        }
    }
    for x in [-0.1, 0.1] {
        pos.extend_from_slice(&[x, 1.0, 0.0]);
        joints.extend_from_slice(&[0u16, 1, 0, 0]);
        weights.extend_from_slice(&[0.5, 0.5, 0.0, 0.0]);
    }
    let normals: Vec<f32> = (0..10).flat_map(|_| [0.0, 0.0, 1.0]).collect();
    let uvs: Vec<f32> = (0..10).flat_map(|i| [i as f32 / 10.0, 0.5]).collect();
    let indices: Vec<u16> = vec![0, 1, 8, 1, 9, 8, 8, 9, 5, 8, 5, 4, 2, 3, 6, 3, 7, 6];
    let p = b.floats(&pos, "VEC3", 3);
    let n = b.floats(&normals, "VEC3", 3);
    let t = b.floats(&uvs, "VEC2", 2);
    let j = b.u16s(&joints, "VEC4", 4);
    let w = b.floats(&weights, "VEC4", 4);
    let i = b.u16s(&indices, "SCALAR", 1);
    #[rustfmt::skip]
    let ib = b.floats(&[
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 1.0,
    ], "MAT4", 16);
    let times = b.floats(&[0.0, 1.0], "SCALAR", 1);
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let turns = b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, s, s], "VEC4", 4);
    let img = b.view(image);
    b.into_glb(json!({
        "scene": 0,
        "scenes": [{ "nodes": [0, 2] }],
        "nodes": [
            { "name": "root", "children": [1] },
            { "name": "elbow", "translation": [0.0, 1.0, 0.0] },
            { "name": "arm", "mesh": 0, "skin": 0 }
        ],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": p, "NORMAL": n, "TEXCOORD_0": t, "JOINTS_0": j, "WEIGHTS_0": w },
            "indices": i, "material": 0
        }]}],
        "materials": [{ "pbrMetallicRoughness": {
            "baseColorFactor": [0.5, 0.25, 1.0, 1.0], "roughnessFactor": 0.25,
            "baseColorTexture": { "index": 0 }
        }}],
        "textures": [{ "source": 0 }],
        "images": [{ "bufferView": img, "mimeType": "image/png" }],
        "skins": [{ "joints": [0, 1], "inverseBindMatrices": ib }],
        "animations": [{ "name": "Bend", "samplers": [
            { "input": times, "output": turns, "interpolation": "LINEAR" }
        ], "channels": [{ "sampler": 0, "target": { "node": 1, "path": "rotation" } }] }]
    }))
}

fn apply(m: &[f32; 12], p: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|r| {
        m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
    })
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-5)
}

/// The arm reads into one skinned part with its material and image, two
/// joints and the clip, and the SDK bends its end about the elbow as the
/// clip has it: the elbow turned 90 degrees after a second, 45 after half.
#[test]
fn import_reads_a_skinned_arm_with_its_clip_and_image() {
    let out = convert(&arm(&png(2, 2)), "arm", &none).unwrap();
    assert_eq!(
        out.summary,
        Summary {
            parts: 1,
            vertices: 10,
            triangles: 6,
            nodes: 3,
            skins: 1,
            joints: 2,
            clips: 1
        }
    );
    assert!(out.notes.is_empty(), "{:?}", out.notes);
    assert_eq!(out.images.len(), 1);
    assert_eq!(
        (out.images[0].0.as_str(), out.images[0].2),
        ("arm-0.png", 2)
    );
    let a = Asset::parse(&out.asset).unwrap();
    assert_eq!(a.images, ["arm-0.png"]);
    assert_eq!(
        a.nodes
            .iter()
            .map(|n| (n.name, n.parent))
            .collect::<Vec<_>>(),
        [("root", None), ("elbow", Some(0)), ("arm", None)]
    );
    let part = &a.parts[0];
    assert_eq!((part.skin, part.image, part.node), (Some(0), Some(0), 2));
    assert_eq!(
        (part.tint, part.gloss, part.unlit),
        ([0.5, 0.25, 1.0], 0.75, false)
    );
    assert_eq!((part.vertices(), part.triangles()), (10, 6));
    // The model is m3_model's (SPEC-D.5.1): 8 + 36 n + 2 k bytes.
    assert_eq!(part.model.len(), 8 + 36 * 10 + 2 * 18);
    let skin = part.skin_bytes.unwrap();
    assert_eq!(&skin[..8], &[0, 0, 0, 0, 255, 0, 0, 0]);
    assert_eq!(&skin[4 * 8..5 * 8], &[0, 1, 0, 0, 0, 255, 0, 0]);
    // Half and half: 128 and 127, the first of equal remainders first.
    assert_eq!(&skin[8 * 8..9 * 8], &[0, 1, 0, 0, 128, 127, 0, 0]);
    let clip = a.clip("Bend").unwrap();
    assert_eq!(a.clips[clip].duration, 1.0);
    assert_eq!(a.clips[clip].channels[0].path, Moves::Rotation);
    let end = [0.0, 2.0, 0.0];
    let bent = |t: f32| {
        let mut pose = a.rest();
        a.sample(clip, t, &mut pose);
        let joints = a.joints(0, &a.world(&pose));
        apply(&joints[1], end)
    };
    assert!(near(bent(0.0), end));
    assert!(near(bent(1.0), [-1.0, 1.0, 0.0]), "{:?}", bent(1.0));
    let s = std::f32::consts::FRAC_1_SQRT_2;
    assert!(near(bent(0.5), [-s, 1.0 + s, 0.0]), "{:?}", bent(0.5));
    // Held after the last key.
    assert!(near(bent(3.0), [-1.0, 1.0, 0.0]));
    // Blending the rest into the bent pose halfway is the clip's half.
    let mut rest = a.rest();
    let mut end_pose = a.rest();
    a.sample(clip, 1.0, &mut end_pose);
    rest.blend(&end_pose, 0.5);
    let j = a.joints(0, &a.world(&rest));
    assert!(near(apply(&j[1], end), [-s, 1.0 + s, 0.0]));
}

/// The importer writes the asset and the images beside it, under the
/// file's name, and a `.gltf` reads its buffer from a file beside it.
#[test]
fn import_file_writes_the_asset_and_its_images() {
    let dir = std::env::temp_dir().join(format!("vy-gltf-{}", std::process::id()));
    let out = dir.join("res");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("arm.glb"), arm(&png(4, 4))).unwrap();
    let got = import_file(&dir.join("arm.glb"), &out).unwrap();
    assert_eq!(std::fs::read(out.join("arm.vyt")).unwrap(), got.asset);
    assert_eq!(std::fs::read(out.join("arm-0.png")).unwrap(), png(4, 4));
    // The same as a .gltf with its buffer in a file beside it.
    let glb = arm(&png(4, 4));
    let (mut doc, bin) = container(&glb).unwrap();
    doc["buffers"][0]["uri"] = json!("arm%20data.bin");
    std::fs::write(dir.join("arm data.bin"), bin.unwrap()).unwrap();
    std::fs::write(dir.join("two.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    let two = import_file(&dir.join("two.gltf"), &out).unwrap();
    assert_eq!(two.summary, got.summary);
    assert_eq!(Asset::parse(&two.asset).unwrap().images, ["two-0.png"]);
    assert_eq!(std::fs::read(out.join("two-0.png")).unwrap(), png(4, 4));
    // A name that leaves the file's folder is not read.
    doc["buffers"][0]["uri"] = json!("../secret.bin");
    std::fs::write(dir.join("out.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
    let e = import_file(&dir.join("out.gltf"), &out).unwrap_err();
    assert!(format!("{e:#}").contains("only files beside it"), "{e:#}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One file for each thing the importer does not read, each refused with
/// what to do about it.
#[test]
fn import_refuses_what_it_does_not_read_and_says_why() {
    let base = arm(&png(2, 2));
    let (doc, bin) = container(&base).unwrap();
    let bin = bin.unwrap();
    let with = |change: &dyn Fn(&mut Value)| {
        let mut d = doc.clone();
        change(&mut d);
        let e = convert(&glb(&d, &bin), "arm", &none)
            .map(|_| ())
            .unwrap_err();
        format!("{e:#}")
    };
    fn prim(d: &mut Value) -> &mut Value {
        &mut d["meshes"][0]["primitives"][0]
    }
    type Change = Box<dyn Fn(&mut Value)>;
    let cases: Vec<(&str, Change)> = vec![
        ("not triangles", Box::new(|d| prim(d)["mode"] = json!(1))),
        (
            "morph targets",
            Box::new(|d| prim(d)["targets"] = json!([{ "POSITION": 0 }])),
        ),
        (
            "JOINTS_1",
            Box::new(|d| prim(d)["attributes"]["JOINTS_1"] = json!(3)),
        ),
        (
            "sparse",
            Box::new(|d| d["accessors"][0]["sparse"] = json!({ "count": 1 })),
        ),
        (
            "requires the extension",
            Box::new(|d| d["extensionsRequired"] = json!(["KHR_draco_mesh_compression"])),
        ),
        (
            "not PNG",
            Box::new(|d| d["images"][0]["bufferView"] = json!(0)),
        ),
        (
            "only 2.0",
            Box::new(|d| d["asset"]["version"] = json!("1.0")),
        ),
        (
            "past its buffer view",
            Box::new(|d| d["accessors"][0]["count"] = json!(11)),
        ),
        (
            "joint 1 of a skin of 1",
            Box::new(|d| d["skins"][0] = json!({ "joints": [0] })),
        ),
        (
            "not in the scene",
            Box::new(|d| d["skins"][0]["joints"] = json!([0, 7])),
        ),
    ];
    for (want, change) in &cases {
        let got = with(change.as_ref());
        assert!(got.contains(want), "{want}: {got}");
    }
    // An image that is not square, or not a power of two, or too large.
    for (w, h) in [(2, 4), (3, 3), (2048, 2048)] {
        let e = format!("{:#}", convert(&arm(&png(w, h)), "arm", &none).unwrap_err());
        assert!(e.contains("power of two of at most 1024"), "{w} x {h}: {e}");
    }
    // A skin of 257 joints.
    let mut d = doc.clone();
    d["skins"][0]["joints"] = json!((0..257).map(|i| i % 2).collect::<Vec<_>>());
    let e = convert(&glb(&d, &bin), "arm", &none)
        .unwrap_err()
        .to_string();
    assert!(e.contains("257 joints"), "{e}");
}

/// A part of 70 000 vertices is cut into parts of at most 8 192, which a
/// page uploads one a frame, all its triangles kept; and a `.gltf` with its buffer in a `data:` address
/// and no normals gets each triangle flat.
#[test]
fn import_cuts_large_parts_and_reads_data_addresses() {
    let mut b = Bin::default();
    let n = 70_000u32;
    let pos: Vec<f32> = (0..n)
        .flat_map(|i| [i as f32, (i % 7) as f32, 0.0])
        .collect();
    let normals: Vec<f32> = (0..n).flat_map(|_| [0.0, 0.0, 1.0]).collect();
    let indices: Vec<u32> = (0..n - 2).flat_map(|i| [i, i + 1, i + 2]).collect();
    let p = b.floats(&pos, "VEC3", 3);
    let nn = b.floats(&normals, "VEC3", 3);
    let i = b.u32s(&indices);
    let file = b.into_glb(json!({
        "nodes": [{ "mesh": 0 }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": p, "NORMAL": nn }, "indices": i }] }]
    }));
    let out = convert(&file, "big", &none).unwrap();
    // A strip: the first part takes 8 190 triangles on 8 192 vertices, and
    // each part after it starts its vertices anew: 69 998 triangles in 9.
    assert_eq!(out.summary.parts, 9);
    assert_eq!(out.summary.triangles, (n - 2) as usize);
    let a = Asset::parse(&out.asset).unwrap();
    assert!(a.parts.iter().all(|p| p.vertices() <= 8_192));
    assert_eq!(a.parts[0].vertices(), 8_192);
    assert!(out.notes.iter().any(|n| n.contains("cut into 9 parts")));

    // A triangle in a data: address, without normals or a material.
    let mut b = Bin::default();
    b.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], "VEC3", 3);
    b.u8s(&[255, 0, 0, 0, 255, 0, 0, 0, 255], "VEC3", 3);
    b.accessors[1]["normalized"] = json!(true);
    let mut encoded = String::new();
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    for chunk in b.data.chunks(3) {
        let v = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..4 {
            if k <= chunk.len() {
                encoded.push(ALPHABET[(v >> (18 - 6 * k)) as usize & 63] as char);
            } else {
                encoded.push('=');
            }
        }
    }
    let doc = json!({
        "asset": { "version": "2.0" },
        "buffers": [{ "byteLength": b.data.len(), "uri": format!("data:application/octet-stream;base64,{encoded}") }],
        "bufferViews": b.views,
        "accessors": b.accessors,
        "nodes": [{ "mesh": 0, "translation": [0.0, 2.0, 0.0] }],
        "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "COLOR_0": 1 } }] }]
    });
    let out = convert(&serde_json::to_vec(&doc).unwrap(), "tri", &none).unwrap();
    let a = Asset::parse(&out.asset).unwrap();
    assert_eq!(a.nodes[0].rest.t, [0.0, 2.0, 0.0]);
    let m = a.parts[0].model;
    let f = |at: usize| f32::from_le_bytes(m[at..at + 4].try_into().unwrap());
    // Each vertex has the face's normal (0, -1, 0) for this winding, and
    // its colour in sRGB bytes.
    assert_eq!([f(8 + 12), f(8 + 16), f(8 + 20)], [0.0, -1.0, 0.0]);
    assert_eq!(&m[8 + 32..8 + 36], &[255, 0, 0, 0]);
    assert!(out.notes.iter().any(|n| n.contains("flat")));
}

/// A node's matrix is taken apart into the translation, rotation and
/// scale that make it again, and four weights always sum to 255.
#[test]
fn import_takes_matrices_apart_and_rounds_weights_to_255() {
    let trs = Trs {
        t: [1.0, -2.0, 3.0],
        r: [0.0, 0.382_683_43, 0.0, 0.923_879_5],
        s: [2.0, 3.0, 0.5],
    };
    let m = trs.matrix();
    let mut cols = [0.0f32; 16];
    for c in 0..4 {
        for r in 0..3 {
            cols[4 * c + r] = m[4 * r + c];
        }
    }
    cols[15] = 1.0;
    let (t, r, s) = decompose(&cols).unwrap();
    let back = Trs { t, r, s }.matrix();
    assert!(
        back.iter().zip(&m).all(|(a, b)| (a - b).abs() < 1e-5),
        "{back:?}"
    );
    let mut shear = cols;
    shear[4] = 0.5;
    assert!(decompose(&shear).is_none());
    for w in [
        [1.0, 0.0, 0.0, 0.0],
        [0.3333, 0.3333, 0.3334, 0.0],
        [0.1, 0.2, 0.3, 0.4],
        [0.0, 0.0, 0.0, 0.0],
        [2.0, 2.0, 0.0, 0.0],
    ] {
        let b = weight_bytes(w);
        assert_eq!(b.iter().map(|&x| u32::from(x)).sum::<u32>(), 255, "{w:?}");
    }
    assert_eq!(weight_bytes([0.25, 0.25, 0.25, 0.25]), [64, 64, 64, 63]);
    assert_eq!(srgb_byte(0.5), 188);
    assert_eq!(srgb_byte(1.0), 255);
}

/// Däcket's figures (`modules/dacket`) are exactly what `vy-dev import`
/// makes of their glTF files, assets and images alike: the page carries no
/// asset its pipeline does not make again (`modules/dacket/res/FIGURER.md`).
#[test]
fn dackets_figures_are_what_the_import_makes() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules/dacket/res");
    let figures = [
        ("svardsman", "Hugg"),
        ("magiker", "Kast"),
        ("kapten", "Ropa"),
        ("matros", "Dra"),
        ("pirat", "Anfall"),
    ];
    for (name, clip) in figures {
        let glb = std::fs::read(res.join(format!("{name}.glb"))).unwrap();
        let made = convert(&glb, name, &none).unwrap();
        let kept = std::fs::read(res.join(format!("{name}.vyt"))).unwrap();
        assert!(
            made.asset == kept,
            "{name}.vyt is not what vy-dev import makes of {name}.glb"
        );
        assert!(
            made.notes.iter().all(|n| n.contains("cut into")),
            "{:?}",
            made.notes
        );
        assert_eq!(made.images.len(), 1, "{name}: one painted image");
        assert_eq!(made.images[0].0, format!("{name}-0.png"));
        let image = std::fs::read(res.join(format!("{name}-0.png"))).unwrap();
        assert!(
            made.images[0].1 == image,
            "{name}-0.png is not the image vy-dev import writes of {name}.glb"
        );
        let a = Asset::parse(&kept).unwrap();
        assert_eq!(a.skins[0].joints.len(), 24);
        assert!(a.clip(clip).is_some());
        assert!(a.parts.iter().all(|p| p.vertices() <= 8_192));
    }
}

/// Däcket's things (`modules/dacket/src/ting.rs`) are what `vy-dev import`
/// makes of their glTF files too: each a model without a skin or a clip,
/// with one painted image (`modules/dacket/res/FIGURER.md`).
#[test]
fn dackets_things_are_what_the_import_makes() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules/dacket/res");
    for name in [
        "tunna", "lada", "lykta", "rep", "roder", "kanon", "bat", "fyr",
    ] {
        let glb = std::fs::read(res.join(format!("{name}.glb"))).unwrap();
        let made = convert(&glb, name, &none).unwrap();
        let kept = std::fs::read(res.join(format!("{name}.vyt"))).unwrap();
        assert!(
            made.asset == kept,
            "{name}.vyt is not what vy-dev import makes of {name}.glb"
        );
        assert!(
            made.notes.iter().all(|n| n.contains("cut into")),
            "{:?}",
            made.notes
        );
        assert_eq!(made.images.len(), 1, "{name}: one painted image");
        assert_eq!(made.images[0].0, format!("{name}-0.png"));
        let image = std::fs::read(res.join(format!("{name}-0.png"))).unwrap();
        assert!(made.images[0].1 == image, "{name}-0.png");
        assert_eq!(made.images[0].2, 512, "{name}: 512 x 512");
        let a = Asset::parse(&kept).unwrap();
        assert!(a.skins.is_empty() && a.clips.is_empty(), "{name}");
        assert!(a
            .parts
            .iter()
            .all(|p| p.vertices() <= 8_192 && p.skin.is_none()));
    }
}

/// Djupet's figures (`modules/djupet/src/figures.rs`) and its arch are what
/// `vy-dev import` makes of their glTF files, with the joints and the clips
/// the page poses them by. The swordsman is Däcket's with more clips: his
/// image is byte for byte Däcket's, and the page's manifest names that one
/// (`modules/djupet/res/FIGURER.md`).
#[test]
fn djupets_figures_are_what_the_import_makes() {
    let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules");
    let res = modules.join("djupet/res");
    let swordsman: &[&str] = &[
        "Hugg", "Vakt", "Spring", "Rulla", "Traff", "Faller", "Hugg2",
    ];
    for (name, joints, clips) in [
        ("svardsman", 24, swordsman),
        ("krabba", 23, &[]),
        ("val", 7, &[]),
        ("valv", 0, &[]),
    ] {
        let glb = std::fs::read(res.join(format!("{name}.glb"))).unwrap();
        let made = convert(&glb, name, &none).unwrap();
        let kept = std::fs::read(res.join(format!("{name}.vyt"))).unwrap();
        assert!(
            made.asset == kept,
            "{name}.vyt is not what vy-dev import makes of {name}.glb"
        );
        assert!(
            made.notes.iter().all(|n| n.contains("cut into")),
            "{:?}",
            made.notes
        );
        assert_eq!(made.images.len(), 1, "{name}: one painted image");
        let of = if name == "svardsman" {
            modules.join("dacket/res")
        } else {
            res.clone()
        };
        let image = std::fs::read(of.join(&made.images[0].0)).unwrap();
        assert!(made.images[0].1 == image, "{name}-0.png");
        let a = Asset::parse(&kept).unwrap();
        let has: usize = a.skins.iter().map(|s| s.joints.len()).sum();
        assert_eq!(has, joints, "{name}: its joints");
        let named: Vec<&str> = a.clips.iter().map(|c| c.name).collect();
        assert_eq!(named, clips, "{name}: its clips");
        assert!(a.parts.iter().all(|p| p.vertices() <= 8_192));
    }
}

/// The far ring's arch in Djupet is what `vy-dev import --triangles 5000
/// --name valv-langt` makes of the same file: at most as many triangles,
/// every vertex one of the whole arch's, and the same image.
#[test]
fn djupets_far_arch_is_what_the_import_makes() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules/djupet/res");
    let glb = std::fs::read(res.join("valv.glb")).unwrap();
    let whole = convert(&glb, "valv", &none).unwrap();
    let far = convert_to(&glb, "valv", &none, Some(5_000)).unwrap();
    assert!(far.asset == std::fs::read(res.join("valv-langt.vyt")).unwrap());
    assert_eq!(
        (whole.summary.triangles, far.summary.triangles),
        (14_000, 5_000)
    );
    assert!(far.images == whole.images);
    assert!(
        far.notes[0].ends_with("14000 triangles made 5000"),
        "{:?}",
        far.notes
    );
    let vertices = |bytes: &[u8]| -> Vec<Vec<u8>> {
        let mut v: Vec<Vec<u8>> = Asset::parse(bytes)
            .unwrap()
            .parts
            .iter()
            .flat_map(|p| p.model[8..8 + 36 * p.vertices()].chunks_exact(36))
            .map(<[u8]>::to_vec)
            .collect();
        v.sort_unstable();
        v
    };
    let all = vertices(&whole.asset);
    assert!(vertices(&far.asset)
        .iter()
        .all(|v| all.binary_search(v).is_ok()));
}

/// Hamnen's crowd, stall and airship are what `vy-dev import --triangles`
/// makes of their files at the size a full quay leaves room for
/// (`modules/hamnen/res/FIGURER.md`), the shadow with its joints and clips.
#[test]
fn hamnens_figures_are_what_the_import_makes() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules/hamnen/res");
    let shadow: &[&str] = &["Hugg", "Spring", "Vakt", "Traff", "Faller"];
    for (name, most, clips) in [
        ("skugga", 2_500, shadow),
        ("stand", 5_000, &[]),
        ("luftskepp", 8_000, &[]),
    ] {
        let glb = std::fs::read(res.join(format!("{name}.glb"))).unwrap();
        let made = convert_to(&glb, name, &none, Some(most)).unwrap();
        let kept = std::fs::read(res.join(format!("{name}.vyt"))).unwrap();
        assert!(made.asset == kept, "{name}.vyt");
        assert!(made.summary.triangles <= most, "{name}");
        assert_eq!(made.images.len(), 1, "{name}: one painted image");
        let image = std::fs::read(res.join(&made.images[0].0)).unwrap();
        assert!(made.images[0].1 == image, "{name}-0.png");
        let a = Asset::parse(&kept).unwrap();
        let named: Vec<&str> = a.clips.iter().map(|c| c.name).collect();
        assert_eq!(named, clips, "{name}: its clips");
        assert_eq!(a.skins.len(), usize::from(!clips.is_empty()), "{name}");
    }
}

/// Ängen's bear and its trees are what `vy-dev import --triangles` makes of
/// their files (`modules/angen/res/FIGURER.md`): the bear with its joints
/// and clips, and the far wood's tree as few triangles as its seams allow.
#[test]
fn angens_figures_are_what_the_import_makes() {
    let res = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../modules/angen/res");
    let bear: &[&str] = &["Rusar", "Vakt", "Spring", "Hugg"];
    for (file, name, asked, has, clips) in [
        ("bjorn", "bjorn", 7_000, 7_000, bear),
        ("trad", "trad", 2_400, 2_400, &[]),
        ("trad", "trad-langt", 900, 1_184, &[]),
    ] {
        let glb = std::fs::read(res.join(format!("{file}.glb"))).unwrap();
        let made = convert_to(&glb, file, &none, Some(asked)).unwrap();
        let kept = std::fs::read(res.join(format!("{name}.vyt"))).unwrap();
        assert!(made.asset == kept, "{name}.vyt");
        assert_eq!(made.summary.triangles, has, "{name}");
        let image = std::fs::read(res.join(&made.images[0].0)).unwrap();
        assert!(made.images[0].1 == image, "{file}-0.png");
        let a = Asset::parse(&kept).unwrap();
        let named: Vec<&str> = a.clips.iter().map(|c| c.name).collect();
        assert_eq!(named, clips, "{name}: its clips");
    }
}

/// Granskning 0150, fynd 1: a file's addresses are decoded before they are
/// checked, and none leads out of its folder: not `..` written plainly or
/// %-encoded, not an absolute path, a drive, a `\` or a share, not a NUL,
/// and not a link inside the folder to a file outside it. A file in a
/// folder below it is read.
#[test]
fn import_reads_only_files_in_its_own_folder() {
    let dir = std::env::temp_dir().join(format!("vy-gltf-out-{}", std::process::id()));
    let model = dir.join("model");
    let out = dir.join("res");
    std::fs::create_dir_all(model.join("sub")).unwrap();
    let glb = arm(&png(4, 4));
    let (mut doc, bin) = container(&glb).unwrap();
    let bin = bin.unwrap();
    // The secret is the buffer itself, so that reading it would succeed.
    std::fs::write(dir.join("secret.bin"), &bin).unwrap();
    std::fs::write(model.join("sub").join("arm data.bin"), &bin).unwrap();
    let secret = dir.join("secret.bin").canonicalize().unwrap();
    let encoded: String = secret
        .to_str()
        .unwrap()
        .chars()
        .map(|c| {
            if c == '/' {
                "%2F".to_string()
            } else {
                c.to_string()
            }
        })
        .collect();
    let mut import = |uri: &str| {
        doc["buffers"][0]["uri"] = json!(uri);
        std::fs::write(model.join("m.gltf"), serde_json::to_vec(&doc).unwrap()).unwrap();
        import_file(&model.join("m.gltf"), &out)
    };
    for uri in [
        "../secret.bin",
        "%2E%2E/secret.bin",
        "%2e%2e%2fsecret.bin",
        "sub/../../secret.bin",
        "sub/%2E%2E/%2E%2E/secret.bin",
        "./sub/arm%20data.bin",
        encoded.as_str(),
        secret.to_str().unwrap(),
        "C:/secret.bin",
        "C%3A%2Fsecret.bin",
        r"\\host\share\secret.bin",
        "%5C%5Chost%5Cshare%5Csecret.bin",
        r"sub\..\..\secret.bin",
        "secret.bin%00",
        "",
    ] {
        let e = import(uri).expect_err(uri);
        assert!(
            format!("{e:#}").contains("only files beside it"),
            "{uri}: {e:#}"
        );
    }
    // A link in the folder to the file outside it.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret, model.join("link.bin")).unwrap();
        let e = import("link.bin").expect_err("a link out");
        assert!(format!("{e:#}").contains("only files beside it"), "{e:#}");
    }
    let got = import("sub/arm%20data.bin").unwrap();
    assert_eq!(got.summary.parts, 1);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Granskning 0150, fynd 2: files of a few hundred bytes that ask for
/// billions of numbers, or name ranges past their buffers, are refused
/// before anything is reserved, and nothing overflows.
#[test]
fn import_refuses_hostile_sizes_before_it_reserves() {
    let doc = |accessor: Value, extra: &dyn Fn(&mut Value)| {
        let mut d = json!({
            "asset": {"version": "2.0"},
            "nodes": [{"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "accessors": [accessor],
            "buffers": [{"byteLength": 16, "uri": "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAA=="}],
            "bufferViews": [{"buffer": 0, "byteOffset": 0, "byteLength": 16}],
        });
        extra(&mut d);
        serde_json::to_vec(&d).unwrap()
    };
    let refused = |bytes: Vec<u8>, says: &str| {
        assert!(bytes.len() < 1000);
        let e = convert(&bytes, "x", &none).expect_err(says);
        assert!(format!("{e:#}").contains(says), "{says}: {e:#}");
    };
    let none_view = |count: u64| json!({"componentType": 5126, "type": "VEC3", "count": count});
    // 3 · 10^8, 2^40 and 6.1 · 10^18 vertices without a view: no reservation.
    for count in [300_000_000u64, 1 << 40, 6_100_000_000_000_000_000] {
        refused(doc(none_view(count), &|_| {}), "more than 16777216 numbers");
    }
    // Within the cap but past the view's 16 bytes.
    refused(
        doc(
            json!({"bufferView": 0, "componentType": 5126, "type": "VEC3", "count": 5_000_000}),
            &|_| {},
        ),
        "reads past its buffer view",
    );
    // A stride of 0 would let any count read the same 12 bytes.
    refused(
        doc(
            json!({"bufferView": 0, "componentType": 5126, "type": "VEC3", "count": 5_000_000}),
            &|d| d["bufferViews"][0]["byteStride"] = json!(0),
        ),
        "byteStride of 0",
    );
    // A view whose end does not fit in a number.
    refused(
        doc(
            json!({"bufferView": 0, "componentType": 5126, "type": "VEC3", "count": 1}),
            &|d| d["bufferViews"][0]["byteOffset"] = json!(u64::MAX),
        ),
        "lies outside its buffer",
    );
    // An image's view likewise.
    refused(
        doc(none_view(3), &|d| {
            d["bufferViews"][0]["byteOffset"] = json!(u64::MAX - 4);
            d["images"] = json!([{"bufferView": 0, "mimeType": "image/png"}]);
            d["textures"] = json!([{"source": 0}]);
            d["materials"] = json!([{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}}]);
        }),
        "image 0 lies outside its buffer",
    );
    // A GLB whose chunk says it is 4 GiB long.
    let mut glb = glb(&json!({"asset": {"version": "2.0"}}), &[0; 8]);
    let at = glb.len() - 16;
    glb[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
    let e = convert(&glb, "x", &none).unwrap_err();
    assert!(format!("{e:#}").contains("past the file's end"), "{e:#}");
    // Many channels on one accessor without a view: each would keep 16 MB
    // of keys, so the clips are refused at the fifth channel, before it
    // is read, and not after all of them are held (granskning 0150, fynd 2).
    for channels in [40usize, 400] {
        let n = 1_000_000u64;
        let bytes = doc(none_view(3), &|d| {
            d["accessors"] = json!([
                {"componentType": 5126, "type": "VEC3", "count": 3},
                {"componentType": 5126, "type": "SCALAR", "count": n},
                {"componentType": 5126, "type": "VEC3", "count": n},
            ]);
            d["scenes"] = json!([{"nodes": [0]}]);
            d["scene"] = json!(0);
            let channel = json!({"sampler": 0, "target": {"node": 0, "path": "translation"}});
            d["animations"] = json!([{
                "samplers": [{"input": 1, "output": 2}],
                "channels": vec![channel; channels],
            }]);
        });
        assert!(bytes.len() < 1000 + 80 * channels);
        let e = convert(&bytes, "x", &none).expect_err("many channels");
        let said = format!("{e:#}");
        assert!(
            said.contains("animation 0 channel 4: the asset would be more than"),
            "{channels} channels: {said}"
        );
    }
    // The whole asset: no more than a page can hold.
    assert!(too_large(64 << 20).is_ok());
    assert!(too_large((64 << 20) + 1).is_err());
}
