//! `--reference`: the scene drawn by Vy's own reference in software
//! (`vy_render`, SPEC-D.7.7), as a page would hand it over: models
//! uploaded, images in the package, and a list with a `SCENE` and `MESH`.

use crate::scene::{Scene, FIGURE};

/// The list and the page's images and models for view `view` (0: Hopp's
/// camera, 1: the close view), at `width` x `height` physical pixels.
pub fn draw(scene: &Scene, view: usize, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut images = vy_render::ImageCache::empty(scene.images.len());
    for (i, img) in scene.images.iter().enumerate() {
        let data = img
            .rgb
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        let rgba = vy_render::RgbaImage {
            width: img.side,
            height: img.side,
            data,
        };
        images.set_decoded(i as u16 + 1, rgba);
    }
    let mut dl = vy_dl::DisplayList::new();
    dl.begin().map_err(|e| format!("dl_begin: {e}"))?;
    let cam = scene.cameras[view];
    let (sin, cos) = (cam.tilt[0], cam.tilt[1]);
    let (ys, yc) = (cam.yaw.sin(), cam.yaw.cos());
    // tilt · yaw, and the translation -R · eye, as `layer::view_matrix`.
    let r = [
        [yc, 0.0, -ys],
        [sin * ys, cos, sin * yc],
        [cos * ys, -sin, cos * yc],
    ];
    let mut view_m = [0.0f32; 12];
    for i in 0..3 {
        view_m[4 * i..4 * i + 3].copy_from_slice(&r[i]);
        view_m[4 * i + 3] = -(0..3).map(|k| r[i][k] * cam.eye[k]).sum::<f32>();
    }
    let k = height as f32 / scene.size.1 as f32;
    let sc = vy_dl::Scene {
        view: view_m,
        focal: scene.focal * k,
        centre: [scene.centre[0] * k, scene.centre[1] * k],
        near: 0.3,
        far: 900.0,
        sun_dir: scene.sun_dir,
        sun: scene.sun,
        sky: scene.sky,
        ground: scene.ground,
        fog: scene.fog_colour,
        fog_start: scene.fog[0],
        fog_full: scene.fog[1],
        fog_most: scene.fog[2],
        shadow_centre: scene.shadow_centre,
        shadow_radius: scene.shadow_radius,
        shadow_reach: 80.0,
        clear: scene.clear,
    };
    if !sc.is_valid() {
        return Err("the scene is not valid by SPEC-D.6.1".into());
    }
    dl.scene(&sc).map_err(|e| format!("dl_scene: {e}"))?;
    for d in &scene.draws {
        let n = d.vertices.len() / 12;
        let v = |i: usize, j: usize| d.vertices[12 * i + j];
        let model = vy_render::Model {
            positions: (0..n).map(|i| [v(i, 0), v(i, 1), v(i, 2)]).collect(),
            normals: (0..n).map(|i| [v(i, 3), v(i, 4), v(i, 5)]).collect(),
            uvs: (0..n).map(|i| [v(i, 6), v(i, 7)]).collect(),
            colors: (0..n)
                .map(|i| [8, 9, 10].map(|j| (v(i, j) * 255.0).round() as u8))
                .collect(),
            indices: d.indices.iter().map(|&i| i as u16).collect(),
            len: (8 + 36 * n + 2 * d.indices.len()) as u64,
            skin: None,
        };
        let triangles = model.triangles();
        // Through the format, so that the model is one m3_model would take.
        let model =
            vy_render::Model::parse(&model.to_bytes()).map_err(|e| format!("{}: {e}", d.name))?;
        let id = images
            .models
            .add(model)
            .map_err(|e| format!("{}: {e}", d.name))?;
        let mut matrix = d.matrix;
        if d.flags & FIGURE != 0 {
            let turn = if view == 1 { std::f32::consts::PI } else { 0.0 };
            let (s, c) = (turn.sin(), turn.cos());
            let p = scene.figure;
            matrix = [c, 0.0, s, p[0], 0.0, 1.0, 0.0, p[1], -s, 0.0, c, p[2]];
        }
        let mesh = vy_dl::Mesh {
            model: id,
            matrix,
            image: d.image.map_or(0, |i| i as u16 + 1),
            tint: d.tint,
            gloss: d.gloss,
            flags: d.flags as u8 & vy_abi::m3::KNOWN as u8,
        };
        if !mesh.values_valid() {
            return Err(format!("{}: not valid by SPEC-D.5.4", d.name));
        }
        dl.mesh(&mesh, triangles, n as u64)
            .map_err(|e| format!("dl_mesh {}: {e}", d.name))?;
    }
    dl.end().map_err(|e| format!("dl_end: {e}"))?;
    let mut text = vy_render::TextEngine::new();
    let drawn = vy_render::raster::render(dl.bytes(), width, height, 1.0, &mut text, &images)
        .map_err(|e| format!("render: {e:?}"))?;
    // The layer is charged against the frame's raster budget (SPEC-D.4.1):
    // the facit fits, with room for a page's 2D ops over it.
    if drawn.report.truncated {
        return Err(format!(
            "the layer took more than the raster budget: {} of {} units",
            drawn.report.units, drawn.report.budget
        ));
    }
    Ok(drawn
        .image
        .data
        .chunks_exact(4)
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect())
}
