//! What the tests of the 3D layer have in common: a scene to change a
//! little, a look with nothing in it, and the picture a list becomes.

use vy_dl::{Look, Mesh, Scene};

use crate::{ImageCache, Model, TextEngine};

pub(crate) const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The eye at the origin looking along +z, 32 x 32 pixels at focal 32, the
/// sun from behind it and no fog. A test's own scene says what differs.
pub(crate) fn stage() -> Scene {
    Scene {
        view: IDENTITY,
        focal: 32.0,
        centre: [16.0, 16.0],
        near: 0.5,
        far: 100.0,
        sun_dir: [0.3, 0.4, -1.0],
        sun: [0.8, 0.8, 0.8],
        sky: [0.3, 0.3, 0.35],
        ground: [0.2, 0.15, 0.1],
        fog: [0.0, 0.0, 0.0],
        fog_start: 50.0,
        fog_full: 60.0,
        fog_most: 0.0,
        shadow_centre: [0.0, 0.0, 8.0],
        shadow_radius: 10.0,
        shadow_reach: 20.0,
        clear: [0.0, 0.0, 0.0],
    }
}

/// Nothing in it.
pub(crate) fn look() -> Look {
    Look {
        exposure: 1.0,
        bloom: 0.0,
        bloom_from: 1.0,
        haze: 0.0,
    }
}

/// The pixels of a list drawn in 32 x 32.
pub(crate) fn picture(bytes: &[u8], images: &ImageCache) -> Vec<u8> {
    crate::raster::render(bytes, 32, 32, 1.0, &mut TextEngine::new(), images)
        .unwrap()
        .image
        .data
}

/// Model 1 where it was made, plain.
pub(crate) fn mesh() -> Mesh {
    Mesh {
        model: 1,
        matrix: IDENTITY,
        image: 0,
        tint: [1.0; 3],
        gloss: 0.0,
        flags: 0,
    }
}

/// The colour of one of them.
pub(crate) fn pixel(p: &[u8], x: usize, y: usize) -> [u8; 3] {
    let at = 4 * (y * 32 + x);
    [p[at], p[at + 1], p[at + 2]]
}

/// A cache with these models and no pictures.
pub(crate) fn models(models: Vec<Model>) -> ImageCache {
    let mut images = ImageCache::empty(0);
    for m in models {
        images.models.add(m).unwrap();
    }
    images
}

/// A square facing the eye at depth `z`, `half` out from the middle each way.
pub(crate) fn facing(half: f32, z: f32, rgb: [u8; 3]) -> Model {
    Model {
        positions: vec![
            [-half, -half, z],
            [half, -half, z],
            [half, half, z],
            [-half, half, z],
        ],
        normals: vec![[0.0, 0.0, -1.0]; 4],
        uvs: vec![[0.0, 0.0]; 4],
        colors: vec![rgb; 4],
        indices: vec![0, 1, 2, 0, 2, 3],
        len: 8 + 36 * 4 + 2 * 6,
        skin: None,
    }
}
