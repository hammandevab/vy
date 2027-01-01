//! The 3D layer in software (SPEC appendix D.7): the reference. A list
//! whose first op is a valid `SCENE` gets the layer drawn under it, in
//! the whole window, before its other ops (SPEC-D.4.1).
//!
//! Every quantity is an `f32`, as a GPU has it, except the edge functions
//! that decide which samples a triangle covers and the matrices of the
//! sun's shadow map, which are `f64`.
//!
//! The layer is charged against the frame's raster budget before it is
//! drawn (SPEC-D.4.1): [`charge`] says how many of its meshes fit, and
//! [`draw`] draws those. The work of drawing a mesh is bounded by what it
//! is charged: a triangle's box in the window, and in the shadow map.

use std::sync::Arc;

use vy_abi::m3;
use vy_dl::{
    Air, Bend, Clouds, Cut, Far, Focus, Grade, Light, Look, Matter, Mesh, Mirror, Op, Relief, Rim,
    Scene, Shade, Sheer, Sparks, Toon, Trail, Water, Wind,
};

use crate::raster::OP_UNITS;
use crate::{ImageCache, Model, RgbaImage};

/// Where a pixel's four samples are, from its upper left corner, as GL's
/// standard 4 x pattern lies in a window counted downwards (SPEC-D.7.2):
/// `vy_abi::m3::SAMPLES`, in pixels.
pub const SAMPLES: [(f32, f32); 4] = [sample(0), sample(1), sample(2), sample(3)];

const fn sample(i: usize) -> (f32, f32) {
    let (x, y) = m3::SAMPLES[i];
    (x as f32 / 16.0, y as f32 / 16.0)
}

const SHADOW: usize = m3::SHADOW_MAP_SIDE as usize;

/// What a `LOOK` costs a pixel of the window, for the glow and the curve
/// (SPEC-9.3.3).
pub const LOOK_UNITS_PER_PIXEL: u64 = 2;
/// Units a `SHADE` costs per pixel of the window besides its op, for the
/// shadow in corners, its smoothing and the shafts (SPEC-9.3.3, ABI 1.6).
pub const SHADE_UNITS_PER_PIXEL: u64 = 1;
/// Units a `MIRROR` costs per pixel of the window besides its op and what
/// is drawn in it: its image is a frame of the window's size, cleared and
/// resolved (SPEC-9.3.3, ABI 1.9).
pub const MIRROR_UNITS_PER_PIXEL: u64 = 1;
/// Units a `TOON` costs per pixel of the window besides its op, for its
/// evened edges, and as many again when it has lines
/// (SPEC-9.3.3, ABI 1.9).
pub const TOON_UNITS_PER_PIXEL: u64 = 1;
/// Units a `FOCUS` with `blur` over 0 costs per pixel of the window
/// besides its op, for its soft part (SPEC-9.3.3, ABI 1.9).
pub const FOCUS_UNITS_PER_PIXEL: u64 = 1;
/// A polygon of a lit `MESH` costs this part of its box more when the
/// layer has the pass before it (SPEC-9.3.3, SPEC-I.3.1): a sixteenth.
pub const DEPTHS_SHARE: u64 = 16;
/// In a layer with a `LOOK`, which a window draws only on a graphics card
/// (SPEC-11.3.4), a model's polygons cost this part of what their boxes
/// add up to (SPEC-9.3.3): an eighth.
pub const LOOK_BOX_SHARE: u64 = 8;

/// The most a sample's colour is in linear light, the largest half float
/// (SPEC-H.3.3): what the GPU's frame holds.
pub const LINEAR_MOST: f32 = 65_504.0;

/// At most `most` opcodes of a kind that says something of an image, and
/// one an image. The count comes first: it bounds the search, whatever a
/// list holds.
fn one_an_image<T>(ops: &[T], most: u32, image: impl Fn(&T) -> u16) -> bool {
    ops.len() <= most as usize
        && ops
            .iter()
            .enumerate()
            .all(|(i, a)| ops[i + 1..].iter().all(|b| image(a) != image(b)))
}

/// The layer of a list, as SPEC-D.4.2, D.4.3 and D.6.1 allow one, and
/// SPEC-H.2.1 to H.2.6 in ABI 1.5: its `SCENE`, the `MESH` right after it,
/// then its `LOOK`, its `LIGHT` and its `GLASS`, of which the `MESH` and
/// `GLASS` whose model and image the drawer has are drawn, in the list's
/// order. `None` when the list has no `SCENE`, or one that is not first or
/// not valid, or a 3D part out of order, or more `MESH` and `GLASS`,
/// triangles, vertices or `LIGHT` than allowed, or a `LOOK` or `LIGHT` with
/// a value out of range, or an op of the 3D part anywhere after it
/// (SPEC-D.6.3, SPEC-H.2.6). In ABI 1.9 a `BEND` stands after the `RELIEF`
/// and before the `GLASS`, counts as a `MESH`, and is held as the `MESH` it
/// would be with its model's vertices bent (SPEC-L.2.5, SPEC-L.3.1); and a
/// `SPARKS` or `TRAIL` stands among the `GLASS`, counts as a `MESH` of its
/// triangles and vertices, and is held as the `GLASS` it would be with the
/// model the client makes of it (SPEC-L.4.5, SPEC-L.5.3).
pub fn layer<'a>(ops: &'a [Op], images: &'a ImageCache) -> Option<Layer<'a>> {
    let Some(Op::Scene(scene)) = ops.first() else {
        return None;
    };
    if !scene.is_valid() {
        return None;
    }
    let stage = |op: &Op| match op {
        Op::Mesh(_) => Some(0),
        Op::Look(_) => Some(1),
        Op::Light(_) => Some(2),
        Op::Shade(_) => Some(3),
        Op::Grade(_) => Some(4),
        Op::Relief(_) => Some(5),
        Op::Toon(_) => Some(6),
        Op::Focus(_) => Some(7),
        Op::Rim(_) => Some(8),
        Op::Air(_) => Some(9),
        Op::Matter(_) => Some(10),
        Op::Cut(_) => Some(11),
        Op::Mirror(_) => Some(12),
        Op::Far(_) => Some(13),
        Op::Sheer(_) => Some(14),
        Op::Wind(_) => Some(15),
        Op::Clouds(_) => Some(16),
        Op::Bend(_) | Op::Many(_) => Some(17),
        Op::Water(_) => Some(18),
        Op::Glass(_) | Op::Sparks(_) | Op::Trail(_) => Some(19),
        _ => None,
    };
    let count = ops[1..].iter().take_while(|op| stage(op).is_some()).count();
    let part = &ops[1..1 + count];
    // One LOOK, SHADE and GRADE at most: two of a kind in a row are out of
    // order (SPEC-H.2.1, SPEC-I.2.1).
    let in_order = part.windows(2).all(|w| {
        stage(&w[0]) <= stage(&w[1])
            && !matches!(
                w,
                [Op::Look(_), Op::Look(_)]
                    | [Op::Shade(_), Op::Shade(_)]
                    | [Op::Grade(_), Op::Grade(_)]
                    | [Op::Toon(_), Op::Toon(_)]
                    | [Op::Focus(_), Op::Focus(_)]
                    | [Op::Air(_), Op::Air(_)]
                    | [Op::Mirror(_), Op::Mirror(_)]
                    | [Op::Far(_), Op::Far(_)]
            )
    });
    let (mut models, mut look, mut lights) = (0usize, None, Vec::new());
    let (mut shade, mut grade, mut reliefs) = (None, None, Vec::<Relief>::new());
    let mut toon: Option<Toon> = None;
    let mut focus: Option<Focus> = None;
    let mut rims: Vec<Rim> = Vec::new();
    let mut air: Option<Air> = None;
    let mut matters: Vec<Matter> = Vec::new();
    let mut cuts: Vec<Cut> = Vec::new();
    let (mut mirror, mut mirrors) = (None::<Mirror>, 0usize);
    let (mut far, mut fars) = (None::<Far>, 0usize);
    let mut sheers: Vec<Sheer> = Vec::new();
    let mut winds: Vec<Wind> = Vec::new();
    let (mut clouds, mut cloudses) = (None::<Clouds>, 0usize);
    let (mut bends, mut joints, mut joints_valid) = (0usize, 0usize, true);
    // SPEC-L.4.3, SPEC-L.4.5: the sparks of the list, and a count of each
    // SPARKS and TRAIL in range.
    let (mut sparks, mut counts_valid) = (0usize, true);
    // SPEC-L.14.1: at most 16 WATER, each a MESH.
    let mut waters = 0usize;
    // SPEC-L.16.1, SPEC-L.16.4: the instances of the list's MANY, and a
    // count of each in range.
    let (mut instances, mut many_valid) = (0usize, true);
    for op in part {
        match op {
            Op::Mesh(_) | Op::Glass(_) => models += 1,
            Op::Water(_) => {
                models += 1;
                waters += 1;
            }
            Op::Many(m) => {
                models += 1;
                instances += m.instances.len();
                many_valid &= (1..=m3::MAX_INSTANCES as usize).contains(&m.instances.len());
            }
            Op::Sparks(sp) => {
                models += 1;
                sparks += sp.sparks.len();
                counts_valid &= (1..=m3::MAX_SPARKS as usize).contains(&sp.sparks.len());
            }
            Op::Trail(t) => {
                models += 1;
                let (least, most) = m3::TRAIL_POINTS;
                counts_valid &= (least as usize..=most as usize).contains(&t.points.len());
            }
            Op::Bend(b) => {
                models += 1;
                bends += 1;
                joints += b.joints.len();
                joints_valid &= (1..=m3::MAX_JOINTS as usize).contains(&b.joints.len());
            }
            Op::Look(l) => look = Some(*l),
            Op::Light(l) => lights.push(*l),
            Op::Shade(sh) => shade = Some(*sh),
            Op::Grade(g) => grade = Some(*g),
            Op::Relief(r) => reliefs.push(*r),
            Op::Toon(t) => toon = Some(*t),
            Op::Focus(f) => focus = Some(*f),
            Op::Rim(r) => rims.push(*r),
            Op::Air(a) => air = Some(*a),
            Op::Matter(m) => matters.push(*m),
            Op::Cut(c) => cuts.push(*c),
            Op::Mirror(m) => {
                mirror = Some(*m);
                mirrors += 1;
            }
            Op::Far(f) => {
                far = Some(*f);
                fars += 1;
            }
            Op::Sheer(sh) => sheers.push(*sh),
            Op::Wind(wi) => winds.push(*wi),
            Op::Clouds(c) => {
                clouds = Some(*c);
                cloudses += 1;
            }
            _ => {}
        }
    }
    if !in_order
        || ops[1 + count..]
            .iter()
            .any(|op| matches!(op, Op::Scene(_)) || stage(op).is_some())
        || models > m3::MAX_MESHES as usize
        || lights.len() > m3::MAX_LIGHTS as usize
        || look.is_some_and(|l: Look| !l.values_valid())
        || lights.iter().any(|l| !l.values_valid())
        // SPEC-I.2.1, SPEC-I.2.6: SHADE, GRADE and RELIEF need a LOOK, at
        // most 64 RELIEF and one an image, and values in range.
        || (look.is_none() && (shade.is_some() || grade.is_some() || !reliefs.is_empty()))
        || !one_an_image(&reliefs, m3::MAX_RELIEFS, |r| r.image)
        || shade.is_some_and(|sh: Shade| !sh.values_valid())
        || grade.is_some_and(|g: Grade| !g.values_valid())
        // SPEC-L.6.1, SPEC-L.6.4: a TOON needs a LOOK, and values in range.
        || (look.is_none() && toon.is_some())
        || toon.is_some_and(|t: Toon| !t.values_valid())
        // SPEC-L.8.1, SPEC-L.8.4: a FOCUS needs a LOOK, and values in
        // range.
        || (look.is_none() && focus.is_some())
        || focus.is_some_and(|f: Focus| !f.values_valid())
        // SPEC-L.10.1, SPEC-L.10.4: RIM need a LOOK, at most 64 and one an
        // image, and values in range.
        || (look.is_none() && !rims.is_empty())
        || !one_an_image(&rims, m3::MAX_RIMS, |o| o.image)
        || rims.iter().any(|r| !r.values_valid())
        // SPEC-L.12.1, SPEC-L.12.4: an AIR needs a LOOK, and values in
        // range.
        || (look.is_none() && air.is_some())
        || air.is_some_and(|a: Air| !a.values_valid())
        // SPEC-L.18.1, SPEC-L.18.4: MATTER need a LOOK, at most 64 and one
        // an image, and values in range.
        || (look.is_none() && !matters.is_empty())
        || !one_an_image(&matters, m3::MAX_MATTERS, |o| o.image)
        || matters.iter().any(|m| !m.values_valid())
        // SPEC-L.20.1, SPEC-L.20.4: at most 64 CUT and one an image, and
        // values in range; no LOOK needed.
        || !one_an_image(&cuts, m3::MAX_CUTS, |o| o.image)
        || cuts.iter().any(|c| !c.values_valid())
        // SPEC-L.22.1, SPEC-L.22.4: one MIRROR at most, after a LOOK, and
        // values in range.
        || mirrors > 1
        || (look.is_none() && mirror.is_some())
        || mirror.is_some_and(|m: Mirror| !m.values_valid())
        // SPEC-L.24.1, SPEC-L.24.4: one FAR at most, values in range.
        || fars > 1
        || far.is_some_and(|f: Far| !f.values_valid())
        // SPEC-L.26.1, SPEC-L.26.4: SHEER need a LOOK, at most 64 and one
        // an image, and values in range.
        || (look.is_none() && !sheers.is_empty())
        || !one_an_image(&sheers, m3::MAX_SHEERS, |o| o.image)
        || sheers.iter().any(|sh| !sh.values_valid())
        // SPEC-L.28.1, SPEC-L.28.4: at most 64 WIND and one an image, and
        // values in range; no LOOK needed.
        || !one_an_image(&winds, m3::MAX_WINDS, |o| o.image)
        || winds.iter().any(|wi| !wi.values_valid())
        // SPEC-L.30.1, SPEC-L.30.4: one CLOUDS at most, values in range.
        || cloudses > 1
        || clouds.is_some_and(|c: Clouds| !c.values_valid())
        // SPEC-L.14.1, SPEC-L.14.4: WATER need a LOOK, at most 16.
        || (look.is_none() && waters > 0)
        || waters > m3::MAX_WATERS as usize
        // SPEC-L.16.4: at most 65 536 instances, each MANY of 1 to 4 096.
        || instances > m3::MAX_LIST_INSTANCES as usize
        || !many_valid
        // SPEC-L.2.3, SPEC-L.2.5: at most 1 024 BEND with 65 536 joints,
        // each of 1 to 256.
        || bends > m3::MAX_BENDS as usize
        || joints > m3::MAX_LIST_JOINTS as usize
        || !joints_valid
        // SPEC-L.4.5: at most 65 536 sparks, each SPARKS of 1 to 16 384
        // and each TRAIL of 2 to 256 points.
        || sparks > m3::MAX_LIST_SPARKS as usize
        || !counts_valid
    {
        return None;
    }
    // A RELIEF whose image is not there, or not square with a side a
    // power of two of at most 1024, or whose depth is out of range, does
    // not hold: its image's MESH are drawn without (SPEC-I.2.6).
    let relief_ops = reliefs.len();
    // SPEC-L.18.4: a MATTER whose image or map is not there, or whose map
    // is not square with a side a power of two of at most 1024, does not
    // hold; it is counted all the same (SPEC-9.3.3).
    let matter_ops = matters.len();
    // SPEC-L.20.4: a CUT whose image is not there holds for no MESH; it is
    // counted all the same (SPEC-9.3.3).
    let cut_ops = cuts.len();
    cuts.retain(|c| images.get(c.image).is_ok());
    let holes: Vec<Holes> = cuts
        .iter()
        .map(|c| match images.get(c.image) {
            // What a MESH may have on it (SPEC-D.5.4); no other is read.
            Ok(img)
                if img.width == img.height
                    && img.width.is_power_of_two()
                    && img.width <= m3::MAX_IMAGE_SIDE =>
            {
                images
                    .mips(c.image)
                    .map_or(Holes::same(c.edge), |t| t.holes(c.edge))
            }
            _ => Holes::same(c.edge),
        })
        .collect();
    // SPEC-L.26.4: and a SHEER whose image is not there.
    let sheer_ops = sheers.len();
    sheers.retain(|sh| images.get(sh.image).is_ok());
    // SPEC-L.28.4: and a WIND whose image is not there.
    let wind_ops = winds.len();
    winds.retain(|wi| images.get(wi.image).is_ok());
    // SPEC-L.30.4: a CLOUDS whose image is not there, or not square with a
    // side a power of two of at most 1024, does not hold; it is counted all
    // the same (SPEC-9.3.3).
    let clouds_op = clouds.is_some();
    let clouds = clouds.filter(|c| {
        images.get(c.image).is_ok_and(|img| {
            img.width == img.height
                && img.width.is_power_of_two()
                && img.width <= m3::MAX_IMAGE_SIDE
        })
    });
    matters.retain(|m| {
        images.get(m.image).is_ok()
            && images.get(m.map).is_ok_and(|img| {
                img.width == img.height
                    && img.width.is_power_of_two()
                    && img.width <= m3::MAX_IMAGE_SIDE
            })
    });
    reliefs.retain(|r| {
        r.values_valid()
            && images.get(r.image).is_ok_and(|img| {
                img.width == img.height
                    && img.width.is_power_of_two()
                    && img.width <= m3::MAX_IMAGE_SIDE
            })
    });
    let mut meshes = Vec::with_capacity(models);
    let (mut triangles, mut vertices) = (0u64, 0u64);
    for (at, op) in ops.iter().enumerate().take(count + 1).skip(1) {
        // A GLASS is drawn as a MESH that does not cast and is blended
        // (SPEC-H.3.2): its flags but `ADDITIVE` are a MESH's. A BEND is
        // drawn as its MESH, with the model's vertices bent (SPEC-L.3.1).
        // A SPARKS or TRAIL is drawn as a GLASS of the model the client
        // makes of it (SPEC-L.5.3), made below once the list is within its
        // limits.
        let made = match op {
            Op::Sparks(sp) => Some((Made::Sparks(sp), sp.counts(), sp.values_valid())),
            Op::Trail(t) => Some((Made::Trail(t), t.counts(), t.values_valid())),
            _ => None,
        };
        if let Some((made, (t, v), valid)) = made {
            triangles += t;
            vertices += v;
            let (image, tint, flags) = made.header();
            if !valid {
                continue;
            }
            let image = match image {
                0 => None,
                id => match images.get(id) {
                    Ok(img)
                        if img.width == img.height
                            && img.width.is_power_of_two()
                            && img.width <= m3::MAX_IMAGE_SIDE =>
                    {
                        Some(img)
                    }
                    _ => continue,
                },
            };
            meshes.push(Drawn {
                mesh: Mesh {
                    model: 0,
                    matrix: IDENTITY,
                    image: image.map_or(0, |_| made.header().0),
                    tint,
                    gloss: 0.0,
                    flags: m3::UNLIT as u8,
                },
                model: Arc::new(Model::empty()),
                source: None,
                joints: None,
                made: Some(made),
                alphas: Vec::new(),
                image,
                at,
                blend: Some(Blend {
                    opacity: 1.0,
                    additive: i32::from(flags) & m3::ADDITIVE != 0,
                }),
                water: None,
            });
            continue;
        }
        // SPEC-L.15.1: a WATER is drawn as a MESH that receives the
        // shadow and does not cast it, without an image.
        let water = match op {
            Op::Water(w) => Some(w),
            _ => None,
        };
        // SPEC-L.17.1: a MANY is drawn as a MESH for each instance; its
        // model counts once an instance (SPEC-L.16.1).
        if let Op::Many(m) = op {
            let Some(model) = images.models.get(m.model) else {
                continue;
            };
            let n = m.instances.len() as u64;
            triangles += model.triangles() * n;
            vertices += model.positions.len() as u64 * n;
            if !m.values_valid() {
                continue;
            }
            let image = match m.image {
                0 => None,
                id => match images.get(id) {
                    Ok(img)
                        if img.width == img.height
                            && img.width.is_power_of_two()
                            && img.width <= m3::MAX_IMAGE_SIDE =>
                    {
                        Some(img)
                    }
                    _ => continue,
                },
            };
            for i in 0..m.instances.len() {
                meshes.push(Drawn {
                    mesh: m.mesh(i),
                    model: Arc::clone(model),
                    source: Some(model),
                    joints: None,
                    made: None,
                    alphas: Vec::new(),
                    image,
                    at,
                    blend: None,
                    water: None,
                });
            }
            continue;
        }
        let (mesh, blend, bend) = match op {
            Op::Mesh(m) => (*m, None, None),
            Op::Water(w) => (
                Mesh {
                    model: w.model,
                    matrix: w.matrix,
                    image: 0,
                    tint: [1.0; 3],
                    gloss: 0.0,
                    flags: m3::RECEIVES as u8,
                },
                None,
                None,
            ),
            Op::Bend(b) => (b.mesh, None, Some(b)),
            Op::Glass(g) => (
                Mesh {
                    model: g.model,
                    matrix: g.matrix,
                    image: g.image,
                    tint: g.tint,
                    gloss: g.gloss,
                    flags: g.flags & (m3::UNLIT | m3::RECEIVES) as u8,
                },
                Some(Blend {
                    opacity: g.opacity,
                    additive: i32::from(g.flags) & m3::ADDITIVE != 0,
                }),
                None,
            ),
            _ => continue,
        };
        let Some(model) = images.models.get(mesh.model) else {
            continue;
        };
        triangles += model.triangles();
        vertices += model.positions.len() as u64;
        let valid = match op {
            Op::Glass(g) => g.values_valid(),
            Op::Water(w) => w.values_valid(),
            // SPEC-L.2.5: the model has a skin of as many joints.
            Op::Bend(b) => {
                b.values_valid()
                    && model
                        .skin
                        .as_ref()
                        .is_some_and(|s| s.joints as usize == b.joints.len())
            }
            _ => mesh.values_valid(),
        };
        if !valid {
            continue;
        }
        let image = match mesh.image {
            0 => None,
            id => match images.get(id) {
                Ok(img)
                    if img.width == img.height
                        && img.width.is_power_of_two()
                        && img.width <= m3::MAX_IMAGE_SIDE =>
                {
                    Some(img)
                }
                _ => continue,
            },
        };
        meshes.push(Drawn {
            mesh,
            model: Arc::clone(model),
            source: Some(model),
            joints: bend.map(|b: &Bend| &b.joints[..]),
            made: None,
            alphas: Vec::new(),
            image,
            at,
            blend,
            water,
        });
    }
    if triangles > m3::MAX_TRIANGLES || vertices > m3::MAX_LIST_VERTICES {
        return None;
    }
    // SPEC-L.3.1: a BEND is held with its living model; the budget bends
    // its positions where it counts them (`mesh_units`), and the reference
    // the whole model where it draws it (`draw`), only in a list within
    // the limits of SPEC-D.4.3 (granskning 0150, fynd 3). The vertices of
    // SPARKS and TRAIL are made here, only in such a list too
    // (SPEC-L.5.1, SPEC-L.5.2): the budget, the reference and the GPU all
    // draw them.
    let (right, up) = (
        [scene.view[0], scene.view[1], scene.view[2]],
        [scene.view[4], scene.view[5], scene.view[6]],
    );
    let eye = eye_in_world(&scene.view);
    for d in &mut meshes {
        match d.made {
            Some(Made::Sparks(sp)) => {
                let (model, alphas) = sparks_model(sp, right, up);
                (d.model, d.alphas) = (Arc::new(model), alphas);
            }
            Some(Made::Trail(t)) => {
                let (model, alphas) = trail_model(t, eye);
                (d.model, d.alphas) = (Arc::new(model), alphas);
            }
            None => {}
        }
    }
    Some(Layer {
        scene,
        meshes,
        images,
        look,
        lights,
        shade,
        grade,
        reliefs,
        relief_ops,
        toon,
        focus,
        rims,
        air,
        matters,
        matter_ops,
        cuts,
        holes,
        cut_ops,
        mirror,
        far,
        sheers,
        sheer_ops,
        winds,
        wind_ops,
        clouds,
        clouds_op,
    })
}

/// A list's layer: its scene, the meshes and glass that may be drawn, in
/// the list's order, and in ABI 1.5 its look and its lights.
pub struct Layer<'a> {
    pub(crate) scene: &'a Scene,
    pub(crate) meshes: Vec<Drawn<'a>>,
    /// Where the images' smaller sizes are kept.
    pub(crate) images: &'a ImageCache,
    /// The layer is drawn in linear light (SPEC-H.3.3).
    pub(crate) look: Option<Look>,
    /// Its point lights (SPEC-H.3.1).
    pub(crate) lights: Vec<Light>,
    /// How light falls, in ABI 1.6 (SPEC-I.3.1 to SPEC-I.3.7).
    pub(crate) shade: Option<Shade>,
    /// How the picture is finished (SPEC-I.3.8).
    pub(crate) grade: Option<Grade>,
    /// The images with a height in their alpha that hold (SPEC-I.2.6,
    /// SPEC-I.3.6).
    pub(crate) reliefs: Vec<Relief>,
    /// The list's `RELIEF`, those that hold and those that do not, for
    /// what they cost (SPEC-9.3.3).
    relief_ops: usize,
    /// The layer drawn as a drawing, in ABI 1.9 (SPEC-L.7).
    pub(crate) toon: Option<Toon>,
    /// The layer sharp at a distance, in ABI 1.9 (SPEC-L.9).
    pub(crate) focus: Option<Focus>,
    /// The images with a light edge in the sun's backlight, in ABI 1.9
    /// (SPEC-L.11).
    pub(crate) rims: Vec<Rim>,
    /// The fog thinned out with height, in ABI 1.9 (SPEC-L.13).
    pub(crate) air: Option<Air>,
    /// The images' maps of where they shine and glow, those that hold, in
    /// ABI 1.9 (SPEC-L.19).
    pub(crate) matters: Vec<Matter>,
    /// The list's `MATTER`, those that hold and those that do not, for
    /// what they cost (SPEC-9.3.3).
    matter_ops: usize,
    /// ABI 1.9: the `CUT` whose image is there (SPEC-L.20.4), and how many
    /// the list has.
    pub(crate) cuts: Vec<Cut>,
    /// Each of `cuts`' edges, one a size of its image.
    holes: Vec<Holes>,
    cut_ops: usize,
    /// ABI 1.9: the water's plane and ripple (SPEC-L.22).
    pub(crate) mirror: Option<Mirror>,
    /// ABI 1.9: the second shadow map (SPEC-L.24).
    pub(crate) far: Option<Far>,
    /// ABI 1.9: the `SHEER` whose image is there (SPEC-L.26.4), and how
    /// many the list has.
    pub(crate) sheers: Vec<Sheer>,
    sheer_ops: usize,
    /// ABI 1.9: the `WIND` whose image is there (SPEC-L.28.4), and how
    /// many the list has.
    pub(crate) winds: Vec<Wind>,
    wind_ops: usize,
    /// ABI 1.9: the `CLOUDS` if it holds (SPEC-L.30.4), and whether the
    /// list has one.
    pub(crate) clouds: Option<Clouds>,
    clouds_op: bool,
}

impl<'a> Layer<'a> {
    /// The image and the edge a drawn surface's holes are cut by: a
    /// `MESH`, `BEND` or instance with an image that has a `CUT`, and not
    /// a `WATER` or anything laid over (SPEC-L.21.1).
    pub(crate) fn cut_for(&self, d: &Drawn) -> Option<(Texels<'a>, Holes)> {
        if d.water.is_some() || d.blend.is_some() || d.image.is_none() {
            return None;
        }
        let i = self.cuts.iter().position(|c| c.image == d.mesh.image)?;
        Some((self.images.mips(d.mesh.image)?, self.holes[i]))
    }
}

impl Layer<'_> {
    /// The depth of the relief of image `image`, if it has one that holds
    /// (SPEC-I.3.6).
    pub(crate) fn relief_of(&self, image: u16) -> Option<f32> {
        if image == 0 {
            return None;
        }
        self.reliefs
            .iter()
            .find(|r| r.image == image)
            .map(|r| r.depth)
    }

    /// The `MATTER` of image `image`, if it has one that holds
    /// (SPEC-L.19.1).
    pub(crate) fn matter_of(&self, image: u16) -> Option<Matter> {
        if image == 0 {
            return None;
        }
        self.matters.iter().find(|m| m.image == image).copied()
    }

    /// The amount of image `image`'s `SHEER`, if it has one that holds
    /// (SPEC-L.27.1).
    pub(crate) fn sheer_of(&self, image: u16) -> Option<f32> {
        if image == 0 {
            return None;
        }
        self.sheers
            .iter()
            .find(|sh| sh.image == image)
            .map(|sh| sh.amount)
    }

    /// The `WIND` a drawn sways by: a `MESH` or an instance whose image
    /// has one that holds, and not a `BEND`, a `WATER` or anything laid
    /// over (SPEC-L.29.1).
    pub(crate) fn wind_for(&self, d: &Drawn) -> Option<Wind> {
        if d.joints.is_some() || d.water.is_some() || d.blend.is_some() || d.mesh.image == 0 {
            return None;
        }
        self.winds
            .iter()
            .find(|wi| wi.image == d.mesh.image)
            .copied()
    }

    /// The edge of image `image`'s `CUT`, if it has one that holds
    /// (SPEC-L.21.1).
    #[cfg(test)]
    pub(crate) fn cut_of(&self, image: u16) -> Option<f32> {
        if image == 0 {
            return None;
        }
        self.cuts.iter().find(|c| c.image == image).map(|c| c.edge)
    }

    /// The `RIM` of image `image`, if it has one (SPEC-L.11.1).
    pub(crate) fn rim_of(&self, image: u16) -> Option<Rim> {
        if image == 0 {
            return None;
        }
        self.rims.iter().find(|r| r.image == image).copied()
    }

    /// The pass before the layer is drawn (SPEC-I.3.1).
    pub(crate) fn needs_depths(&self) -> bool {
        self.shade.is_some_and(|sh| sh.needs_depths()) || self.inks() || self.focuses()
    }

    /// The layer has a `FOCUS` with `blur` over 0, which draws the pass
    /// before it (SPEC-L.9.1).
    pub(crate) fn focuses(&self) -> bool {
        self.look.is_some() && self.focus.is_some_and(|f| f.blur > 0.0)
    }

    /// The layer has a `TOON` with lines, which draw the pass before it
    /// (SPEC-L.7.3).
    pub(crate) fn inks(&self) -> bool {
        self.look.is_some() && self.toon.is_some_and(|t| t.ink > 0.0)
    }

    /// The `TOON` whose tones apply, with one or more (SPEC-L.7.1).
    pub(crate) fn tones(&self) -> Option<Toon> {
        self.toon.filter(|t| t.bands > 0 && self.look.is_some())
    }
}

/// The op a `SPARKS` or `TRAIL` drawn is made of (SPEC-L.5.3).
#[derive(Clone, Copy, Debug)]
pub(crate) enum Made<'a> {
    Sparks(&'a Sparks),
    Trail(&'a Trail),
}

impl Made<'_> {
    /// Its image, tint and flags.
    fn header(&self) -> (u16, [f32; 3], u8) {
        match self {
            Made::Sparks(sp) => (sp.image, sp.tint, sp.flags),
            Made::Trail(t) => (t.image, t.tint, t.flags),
        }
    }
}

#[cfg(test)]
thread_local! {
    /// The vertices this thread has made of `SPARKS` and `TRAIL`: for the
    /// test that a list past the limits makes none (SPEC-L.4.5).
    pub(crate) static MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The matrix that leaves a point where it is.
const IDENTITY: [f32; 12] = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];

/// The model a `SPARKS` makes, in the world, and its vertices' alpha
/// (SPEC-L.5.1): a square facing the eye for each spark, its corners
/// along `right` and `up`, the first two rows of the view.
pub(crate) fn sparks_model(sp: &Sparks, right: [f32; 3], up: [f32; 3]) -> (Model, Vec<u8>) {
    let n = sp.sparks.len();
    let cells = f32::from(sp.cells);
    let mut m = Model::with_capacity(4 * n, 6 * n);
    let mut alphas = Vec::with_capacity(4 * n);
    for (i, s) in sp.sparks.iter().enumerate() {
        let half = s.size / 2.0;
        let theta = std::f64::consts::TAU * f64::from(s.turn) / 65_536.0;
        let (sin, cos) = (theta.sin() as f32, theta.cos() as f32);
        let (col, row) = (f32::from(s.cell % sp.cells), f32::from(s.cell / sp.cells));
        for (dx, dy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let (a, b) = (dx * cos - dy * sin, dx * sin + dy * cos);
            m.positions.push(core::array::from_fn(|k| {
                s.at[k] + half * (a * right[k] + b * up[k])
            }));
            m.uvs.push([
                (col + (1.0 + dx) / 2.0) / cells,
                (row + (1.0 - dy) / 2.0) / cells,
            ]);
            m.colors.push([s.rgba[0], s.rgba[1], s.rgba[2]]);
            alphas.push(s.rgba[3]);
        }
        let k = (4 * i) as u16;
        m.indices
            .extend_from_slice(&[k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    m.normals = vec![[0.0; 3]; m.positions.len()];
    #[cfg(test)]
    MADE.with(|c| c.set(c.get() + m.positions.len() as u64));
    (m, alphas)
}

/// The model a `TRAIL` makes, in the world, and its vertices' alpha
/// (SPEC-L.5.2): two vertices at each point, across the band from the
/// way it runs and the way to the eye at `eye`.
pub(crate) fn trail_model(t: &Trail, eye: [f32; 3]) -> (Model, Vec<u8>) {
    let p = &t.points;
    let m_ = p.len();
    let mut m = Model::with_capacity(2 * m_, 6 * (m_ - 1));
    let mut alphas = Vec::with_capacity(2 * m_);
    let last = (m_ - 1) as f32;
    for i in 0..m_ {
        let (a, b) = (p[i.saturating_sub(1)].at, p[(i + 1).min(m_ - 1)].at);
        let d: [f32; 3] = core::array::from_fn(|k| b[k] - a[k]);
        let to_eye: [f32; 3] = core::array::from_fn(|k| eye[k] - p[i].at[k]);
        let e = norm3(cross3(d, to_eye));
        let half = p[i].width / 2.0;
        let u = i as f32 / last;
        for (sign, v) in [(1.0f32, 0.0f32), (-1.0, 1.0)] {
            m.positions
                .push(core::array::from_fn(|k| p[i].at[k] + sign * half * e[k]));
            m.uvs.push([u, v]);
            m.colors.push([p[i].rgba[0], p[i].rgba[1], p[i].rgba[2]]);
            alphas.push(p[i].rgba[3]);
        }
    }
    for i in 0..m_ - 1 {
        let (a, b) = ((2 * i) as u16, (2 * i + 1) as u16);
        let (a1, b1) = (a + 2, b + 2);
        m.indices.extend_from_slice(&[a, b, b1, a, b1, a1]);
    }
    m.normals = vec![[0.0; 3]; m.positions.len()];
    #[cfg(test)]
    MADE.with(|c| c.set(c.get() + m.positions.len() as u64));
    (m, alphas)
}

/// How a `GLASS` is laid over what is behind it (SPEC-H.3.2).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Blend {
    pub(crate) opacity: f32,
    pub(crate) additive: bool,
}

/// A `MESH`, `BEND`, `GLASS`, `SPARKS` or `TRAIL` the drawer has the
/// model and image of (SPEC-D.6.3, SPEC-H.2.6, SPEC-L.2.5, SPEC-L.4.5). A
/// `GLASS` is held as the `MESH` it would be, with how it is blended, a
/// `BEND` as its `MESH` with the model's vertices bent where it is counted
/// and drawn, and a `SPARKS` or `TRAIL` as the `GLASS` it would be with the
/// model the client makes.
#[derive(Clone)]
pub(crate) struct Drawn<'a> {
    pub(crate) mesh: Mesh,
    /// The model as it is drawn: the living one, in the reference's
    /// drawing a `BEND`'s with its vertices bent (SPEC-L.3.1), and for a
    /// `SPARKS` or `TRAIL` the one the client makes (SPEC-L.5.1,
    /// SPEC-L.5.2), in the world.
    pub(crate) model: Arc<Model>,
    /// The living model, as the page uploaded it: the GPU's buffers are
    /// its (`gl3d.rs`), and the reference bends it. `None` for a `SPARKS`
    /// or `TRAIL`, which has none.
    pub(crate) source: Option<&'a Arc<Model>>,
    /// For a `BEND`, its joints' matrices: the GPU bends the living model
    /// with them itself.
    pub(crate) joints: Option<&'a [[f32; 12]]>,
    /// For a `SPARKS` or `TRAIL`, the op it is made of.
    pub(crate) made: Option<Made<'a>>,
    /// For a `SPARKS` or `TRAIL`, each made vertex's alpha, a byte; empty
    /// for the others, whose vertices have none (SPEC-L.5.3).
    pub(crate) alphas: Vec<u8>,
    pub(crate) image: Option<&'a RgbaImage>,
    /// Its index in the list.
    at: usize,
    /// `None` for a `MESH`.
    pub(crate) blend: Option<Blend>,
    /// For a `WATER`, the op: its waves give the normal and its colour
    /// the surface's (SPEC-L.15).
    pub(crate) water: Option<&'a Water>,
}

impl Drawn<'_> {
    /// It is drawn into the shadow map (SPEC-D.7.5); a `GLASS` never is
    /// (SPEC-H.3.2).
    pub(crate) fn casts(&self) -> bool {
        let f = i32::from(self.mesh.flags);
        self.blend.is_none() && f & m3::UNLIT == 0 && f & m3::CASTS != 0
    }

    /// It looks the shadow map up.
    pub(crate) fn receives(&self) -> bool {
        let f = i32::from(self.mesh.flags);
        f & m3::UNLIT == 0 && f & m3::RECEIVES != 0
    }

    /// It has no lines of its own (SPEC-L.17.2).
    pub(crate) fn unlined(&self) -> bool {
        i32::from(self.mesh.flags) & m3::UNLINED != 0
    }
}

/// What a layer is charged against the raster budget (SPEC-9.3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Charge {
    /// The layer's first `meshes` meshes fit and are drawn.
    pub meshes: usize,
    /// Units charged for them and the `SCENE`.
    pub units: u64,
    /// The list index of the first `MESH` that did not fit, when one did
    /// not: it and everything after it in the list is not drawn.
    pub cut: Option<usize>,
}

/// Where a point in the eye lands in the window, in physical pixels
/// (SPEC-D.7.1).
pub(crate) fn to_window(sc: &Scene, scale: f32, e: [f32; 3]) -> [f64; 2] {
    [
        f64::from(scale * (sc.centre[0] + sc.focal * e[0] / e[2])),
        f64::from(scale * (sc.centre[1] - sc.focal * e[1] / e[2])),
    ]
}

/// Where a point in the sun's view lands in the shadow map, in texels
/// counted upwards from its lower edge (SPEC-D.7.5).
fn to_map(v: [f32; 3]) -> [f64; 2] {
    let side = SHADOW as f32;
    [
        f64::from((v[0] * 0.5 + 0.5) * side),
        f64::from((v[1] * 0.5 + 0.5) * side),
    ]
}

/// The pixels of the box round `p` in a `w` x `h` window (SPEC-9.3.3).
fn box_units(p: &[[f64; 2]], w: usize, h: usize) -> u64 {
    let (x0, x1, y0, y1) = bounds(p, w, h);
    (x1.saturating_sub(x0) as u64) * (y1.saturating_sub(y0) as u64)
}

pub(crate) fn lerp3(a: &[f32; 3], b: &[f32; 3], t: f32) -> [f32; 3] {
    core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// The units of the boxes round the polygons that clipping `tri` to
/// `lo ≤ z ≤ hi` gives, placed by `place` in a `w` x `h` raster.
fn tri_units(
    tri: [[f32; 3]; 3],
    lo: f32,
    hi: f32,
    place: impl Fn([f32; 3]) -> [f64; 2],
    w: usize,
    h: usize,
) -> u64 {
    if tri.iter().all(|v| v[2] >= lo && v[2] <= hi) {
        return box_units(&tri.map(&place), w, h);
    }
    let poly = clip(tri.to_vec(), |v| v[2], lo, hi, lerp3);
    if poly.len() < 3 {
        return 0;
    }
    let p: Vec<[f64; 2]> = poly.into_iter().map(place).collect();
    box_units(&p, w, h)
}

/// What `layer` is charged in a `w` x `h` window at scale `scale` with
/// `budget` units, and how many of its meshes fit (SPEC-D.4.1, by the
/// client's own measure, SPEC-9.3.3): per `MESH`
/// a unit per pixel of the box in the window round each polygon that
/// clipping one of its triangles gives, and when it casts a shadow a unit
/// per texel of the box round it in the shadow map, and [`OP_UNITS`] for
/// it as for any op. The meshes are taken in order while they fit.
///
/// What a mesh is charged does not depend on the others, so the meshes are
/// counted on several threads, and their sum taken in order after.
pub fn charge(layer: &Layer, w: u32, h: u32, scale: f32, budget: u64) -> Charge {
    let units = count_each(layer, w, h, scale);
    sum(layer, &units, w, h, budget)
}

/// What each mesh of `layer` is charged, for [`sum`].
pub(crate) fn count_each(layer: &Layer, w: u32, h: u32, scale: f32) -> Vec<u64> {
    let (w, h) = (w as usize, h as usize);
    let meshes = &layer.meshes;
    let mut units = vec![0u64; meshes.len()];
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .clamp(1, 8);
    // A few meshes are counted on this thread alone.
    let triangles: usize = meshes.iter().map(|d| d.model.indices.len() / 3).sum();
    let counting = Counting::new(layer, scale, w, h);
    let count = |d: &Drawn, s: &mut Scratch| counting.mesh(d, s);
    if threads == 1 || triangles < 50_000 {
        let mut scratch = Scratch::default();
        for (u, d) in units.iter_mut().zip(meshes) {
            *u = count(d, &mut scratch);
        }
    } else {
        // Chunks of about the same number of triangles each.
        let per = triangles.div_ceil(threads);
        let mut cuts = vec![0];
        let mut acc = 0;
        for (i, d) in meshes.iter().enumerate() {
            acc += d.model.indices.len() / 3;
            if acc >= per && i + 1 < meshes.len() {
                cuts.push(i + 1);
                acc = 0;
            }
        }
        cuts.push(meshes.len());
        std::thread::scope(|s| {
            let mut rest: &mut [u64] = &mut units;
            for pair in cuts.windows(2) {
                let (part, after) = rest.split_at_mut(pair[1] - pair[0]);
                rest = after;
                let chunk = &meshes[pair[0]..pair[1]];
                let count = &count;
                s.spawn(move || {
                    let mut scratch = Scratch::default();
                    for (u, d) in part.iter_mut().zip(chunk) {
                        *u = count(d, &mut scratch);
                    }
                });
            }
        });
    }
    units
}

/// The meshes of `layer` that fit in `budget` after what it costs besides
/// them, when each costs what `units` says (SPEC-D.4.1).
pub(crate) fn sum(layer: &Layer, units: &[u64], w: u32, h: u32, budget: u64) -> Charge {
    let meshes = &layer.meshes;
    let mut used = beside(layer, w as usize, h as usize);
    for (k, (d, &u)) in meshes.iter().zip(units).enumerate() {
        // The instances of a MANY after its first are of the same op: its
        // 64 units are counted once (SPEC-9.3.3, SPEC-L.16.5).
        let u = if k > 0 && meshes[k - 1].at == d.at {
            u - OP_UNITS
        } else {
            u
        };
        if used.saturating_add(u) > budget {
            return Charge {
                meshes: k,
                units: used,
                cut: Some(d.at),
            };
        }
        used += u;
    }
    Charge {
        meshes: meshes.len(),
        units: used,
        cut: None,
    }
}

/// [`charge`] for a window, which draws the layer on the GPU and asks only
/// whether it fits, with every mesh drawn and `spare` units over for what
/// lies on top. Each mesh is counted for the most a mesh of its model can
/// cost where it stands (`rough.rs`), and only the parts of it that may cost
/// the most triangle by triangle, one at a time, until all is known to fit. The units
/// are then what the layer costs at the most. `None` when it does not fit
/// or cannot be told so: what is charged and drawn is for [`charge`] to say.
#[cfg(any(feature = "gpu", test))]
pub(crate) fn charge_at_most(
    layer: &Layer,
    models: &crate::Models,
    w: u32,
    h: u32,
    scale: f32,
    budget: u64,
    spare: u64,
) -> Option<Charge> {
    let counting = Counting::new(layer, scale, w as usize, h as usize);
    let (mut used, parts) = most_of_each(&counting, models);
    let share = counting.share as f64;
    let fits = budget.saturating_sub(spare) as f64;
    if used > fits {
        // Of a layer near the budget most would be counted here, one part
        // at a time: then [`charge`] is the quicker.
        let all: usize = layer.meshes.iter().map(|d| d.model.indices.len() / 3).sum();
        let mut left = (all / GIVES_UP).max(LEAST_COUNTED);
        let mut parts = std::collections::BinaryHeap::from(parts);
        while let Some(Largest { most, mesh, part }) = parts.pop() {
            let d = &layer.meshes[mesh as usize];
            let stand = crate::rough::Stand::new(&d.mesh.matrix, d.joints);
            let rough = models.rough(d.mesh.model)?;
            let mut it = 0.0;
            match rough.halves(part) {
                Some((one, other)) => {
                    // A part or two triangles: about as much work.
                    left = left.checked_sub(2)?;
                    for part in [one, other] {
                        let most = counting.at_most(d, rough, part, &stand)?;
                        parts.push(Largest { most, mesh, part });
                        it += most;
                    }
                }
                None => {
                    let these = rough.triangles(part);
                    left = left.checked_sub(these.len())?;
                    it = counting.triangles(d, these) as f64;
                }
            }
            used += (it - most) / share;
            if used <= fits {
                break;
            }
        }
    }
    (used <= fits).then_some(Charge {
        meshes: layer.meshes.len(),
        units: used.ceil() as u64,
        cut: None,
    })
}

/// What a layer costs at the most, without a look at a triangle, and how
/// much of that the boxes of each of its meshes are (`rough.rs`).
#[cfg(any(feature = "gpu", test))]
pub(crate) fn most_of_each(counting: &Counting, models: &crate::Models) -> (f64, Vec<Largest>) {
    let layer = counting.layer;
    let mut scratch = Scratch::default();
    // Of a MANY the 64 units are counted once an instance here.
    let mut used = beside(layer, counting.w, counting.h) as f64;
    let mut parts = Vec::with_capacity(layer.meshes.len());
    for (k, d) in layer.meshes.iter().enumerate() {
        // What the client makes each frame has no measures.
        let rough = d.source.and_then(|_| models.rough(d.mesh.model));
        let stand = crate::rough::Stand::new(&d.mesh.matrix, d.joints);
        let all = rough.and_then(|r| counting.at_most(d, r, 0, &stand));
        used += match (rough, all) {
            (Some(r), Some(most)) => {
                parts.push(Largest {
                    most,
                    mesh: k as u32,
                    part: 0,
                });
                let bent = if d.joints.is_some() { r.vertices() } else { 0 };
                (OP_UNITS + bent) as f64 + most / counting.share as f64
            }
            _ => counting.mesh(d, &mut scratch) as f64,
        };
    }
    (used, parts)
}

/// [`charge_at_most`] gives up when it has counted one triangle in so many,
/// but never before so many.
#[cfg(any(feature = "gpu", test))]
const GIVES_UP: usize = 8;
#[cfg(any(feature = "gpu", test))]
const LEAST_COUNTED: usize = 4096;

/// A part of a mesh (`rough.rs`) and what it costs at the most, before the
/// share of a LOOK: the greater is the one that costs more.
#[cfg(any(feature = "gpu", test))]
pub(crate) struct Largest {
    pub(crate) most: f64,
    pub(crate) mesh: u32,
    part: u32,
}

#[cfg(any(feature = "gpu", test))]
impl Ord for Largest {
    fn cmp(&self, other: &Self) -> core::cmp::Ordering {
        self.most.total_cmp(&other.most)
    }
}

#[cfg(any(feature = "gpu", test))]
impl PartialOrd for Largest {
    fn partial_cmp(&self, other: &Self) -> Option<core::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(any(feature = "gpu", test))]
impl PartialEq for Largest {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

#[cfg(any(feature = "gpu", test))]
impl Eq for Largest {}

/// How the meshes of a layer are counted in a window (SPEC-9.3.3).
pub(crate) struct Counting<'a> {
    layer: &'a Layer<'a>,
    sun: Sun,
    /// ABI 1.9: what is drawn in a MIRROR's image costs its window's
    /// boxes there too (SPEC-9.3.3, SPEC-L.22.5).
    mirrored: Option<Scene>,
    /// And what casts a shadow costs its boxes in a FAR's map too
    /// (SPEC-9.3.3, SPEC-L.24.5).
    far: Option<Sun>,
    scale: f32,
    pub(crate) w: usize,
    pub(crate) h: usize,
    /// There is a pass before the layer.
    pre: bool,
    /// What the boxes are divided by.
    pub(crate) share: u64,
}

impl<'a> Counting<'a> {
    pub(crate) fn new(layer: &'a Layer<'a>, scale: f32, w: usize, h: usize) -> Self {
        let sc = layer.scene;
        Self {
            layer,
            sun: Sun::new(sc),
            mirrored: layer.mirror.map(|m| Scene {
                view: mirror_view(&sc.view, m.height),
                ..*sc
            }),
            far: layer.far.map(|f| Sun::new(&far_scene(sc, &f))),
            scale,
            w,
            h,
            pre: layer.needs_depths(),
            share: if layer.look.is_some() {
                LOOK_BOX_SHARE
            } else {
                1
            },
        }
    }

    /// What `d` costs.
    pub(crate) fn mesh(&self, d: &Drawn, scratch: &mut Scratch) -> u64 {
        mesh_units(
            d,
            self.layer.wind_for(d).as_ref(),
            self.layer.scene,
            self.mirrored.as_ref(),
            self.far.as_ref(),
            &self.sun,
            self.scale,
            self.w,
            self.h,
            &self.layer.lights,
            self.pre,
            scratch,
            self.share,
        )
    }

    /// What the triangles `of` of `d` cost, as [`mesh_units`] counts them,
    /// before the share of a LOOK is taken.
    #[cfg(any(feature = "gpu", test))]
    pub(crate) fn triangles(&self, d: &Drawn, of: &[u32]) -> u64 {
        let (sc, m, wind) = (self.layer.scene, &d.mesh.matrix, self.layer.wind_for(d));
        let unlit = i32::from(d.mesh.flags) & m3::UNLIT != 0;
        let lights = if unlit { &[][..] } else { &self.layer.lights };
        let pre = self.pre && !unlit && d.blend.is_none();
        let mirrored = self
            .mirrored
            .as_ref()
            .filter(|_| d.water.is_none() && d.blend.is_none());
        let corner = |i: usize| {
            let p = d.model.positions[i];
            let p = match (d.joints, &d.model.skin) {
                (Some(joints), Some(skin)) => apply(&blended(skin, i, joints), p),
                _ => p,
            };
            let q = apply(m, p);
            wind.map_or(q, |w| swung(q, m[7], &w))
        };
        let window = |sc: &Scene, t: [[f32; 3]; 3]| {
            tri_units(
                t.map(|q| apply(&sc.view, q)),
                sc.near,
                sc.far,
                |e| to_window(sc, self.scale, e),
                self.w,
                self.h,
            )
        };
        let map = |sun: &Sun, t: [[f32; 3]; 3]| {
            let t = t.map(|q| sun.apply(q));
            tri_units(t, -1.0, 1.0, to_map, SHADOW, SHADOW)
        };
        let mut boxes = 0u64;
        for &k in of {
            let i = 3 * k as usize;
            let t = [0, 1, 2].map(|c| corner(usize::from(d.model.indices[i + c])));
            let k = if lights.is_empty() {
                0
            } else {
                let (lo, hi) = bounds3(&t);
                reaching_box(lights, lo, hi, u32::MAX).count_ones()
            };
            boxes = boxes.saturating_add(window_cost(window(sc, t), k, pre, d.water.is_some()));
            if let Some(ms) = mirrored {
                boxes = boxes.saturating_add(window_cost(window(ms, t), k, false, false));
            }
            if d.casts() {
                boxes = boxes.saturating_add(map(&self.sun, t));
                if let Some(far) = &self.far {
                    boxes = boxes.saturating_add(map(far, t));
                }
            }
        }
        boxes
    }

    /// What the triangles in part `part` of `d`'s model cost at the most,
    /// as [`Counting::triangles`] counts them. `None` when the numbers do
    /// not say.
    #[cfg(any(feature = "gpu", test))]
    pub(crate) fn at_most(
        &self,
        d: &Drawn,
        rough: &crate::rough::Rough,
        part: u32,
        stand: &crate::rough::Stand,
    ) -> Option<f64> {
        let Some(mut it) = rough.placed(part, stand) else {
            return Some(0.0);
        };
        let wind = self.layer.wind_for(d);
        let lit = i32::from(d.mesh.flags) & m3::UNLIT == 0;
        let (sc, scale, w, h) = (self.layer.scene, self.scale, self.w, self.h);
        let pass = if self.pre && lit && d.blend.is_none() {
            1.0 / DEPTHS_SHARE as f64
        } else {
            0.0
        };
        let waves = if d.water.is_some() {
            m3::WAVE_UNITS_PER_PIXEL as f64
        } else {
            0.0
        };
        let mirrored = self
            .mirrored
            .as_ref()
            .filter(|_| d.water.is_none() && d.blend.is_none());
        if let Some(wind) = &wind {
            it = it.blown(d.mesh.matrix[7], wind);
        }
        let lights = if lit {
            it.reached(&self.layer.lights)
        } else {
            0
        };
        let k = f64::from(4 + lights) / 4.0;
        let mut boxes = (k + pass + waves) * it.window(sc, scale, w, h);
        if let Some(ms) = mirrored {
            boxes += k * it.window(ms, scale, w, h);
        }
        if d.casts() {
            boxes += it.map(&self.sun.rows, SHADOW);
            if let Some(far) = &self.far {
                boxes += it.map(&far.rows, SHADOW);
            }
        }
        boxes.is_finite().then_some(boxes)
    }
}

/// What a layer costs besides its meshes (SPEC-9.3.3), in a `w` x `h`
/// window.
fn beside(layer: &Layer, w: usize, h: usize) -> u64 {
    let lights = &layer.lights[..];
    // The `SCENE`, and with it its `LOOK`, with two units a pixel of the
    // window, and its `LIGHT` (SPEC-H.2.7).
    let mut used = OP_UNITS;
    if layer.look.is_some() {
        used = used.saturating_add(OP_UNITS + LOOK_UNITS_PER_PIXEL * (w * h) as u64);
    }
    used = used.saturating_add(OP_UNITS * lights.len() as u64);
    // And in ABI 1.6 its SHADE, with a unit a pixel, its GRADE and its
    // RELIEF (SPEC-I.2.7).
    if layer.shade.is_some() {
        used = used.saturating_add(OP_UNITS + SHADE_UNITS_PER_PIXEL * (w * h) as u64);
    }
    if layer.grade.is_some() {
        used = used.saturating_add(OP_UNITS);
    }
    used = used.saturating_add(OP_UNITS * layer.relief_ops as u64);
    // And in ABI 1.9 its TOON, with a unit a pixel for the evened edges
    // and another for the lines (SPEC-9.3.3, SPEC-L.6.5); the pass before
    // the layer they need is counted with the meshes, as for a SHADE.
    if layer.toon.is_some() {
        used = used.saturating_add(OP_UNITS + TOON_UNITS_PER_PIXEL * (w * h) as u64);
        if layer.inks() {
            used = used.saturating_add(TOON_UNITS_PER_PIXEL * (w * h) as u64);
        }
    }
    // And its RIM, an op each (SPEC-9.3.3, SPEC-L.10.5).
    used = used.saturating_add(OP_UNITS * layer.rims.len() as u64);
    // And its MATTER, an op each (SPEC-9.3.3, SPEC-L.18.5).
    used = used.saturating_add(OP_UNITS * layer.matter_ops as u64);
    used = used.saturating_add(OP_UNITS * layer.cut_ops as u64);
    // And its SHEER, an op each (SPEC-9.3.3, SPEC-L.26.5).
    used = used.saturating_add(OP_UNITS * layer.sheer_ops as u64);
    // And its WIND, an op each (SPEC-9.3.3, SPEC-L.28.5); the boxes are
    // counted where it has the vertices.
    used = used.saturating_add(OP_UNITS * layer.wind_ops as u64);
    // And its CLOUDS, an op (SPEC-9.3.3, SPEC-L.30.5).
    if layer.clouds_op {
        used = used.saturating_add(OP_UNITS);
    }
    // And its FAR, an op (SPEC-9.3.3, SPEC-L.24.5).
    if layer.far.is_some() {
        used = used.saturating_add(OP_UNITS);
    }
    // And its MIRROR, an op and a frame of its own (SPEC-9.3.3,
    // SPEC-L.22.5).
    if layer.mirror.is_some() {
        used = used.saturating_add(OP_UNITS + MIRROR_UNITS_PER_PIXEL * (w * h) as u64);
    }
    // And its AIR, an op (SPEC-9.3.3, SPEC-L.12.5).
    if layer.air.is_some() {
        used = used.saturating_add(OP_UNITS);
    }
    // And its FOCUS, with a unit a pixel for the soft part (SPEC-9.3.3,
    // SPEC-L.8.5); the pass is counted with the meshes, as for a TOON.
    if layer.focus.is_some() {
        used = used.saturating_add(OP_UNITS);
        if layer.focuses() {
            used = used.saturating_add(FOCUS_UNITS_PER_PIXEL * (w * h) as u64);
        }
    }
    used
}

/// What [`mesh_units`] keeps between meshes: the box of the pixels round
/// where each vertex lands in the window, when the eye sees it between
/// near and far, and of the texels in the shadow map, when the sun's view
/// holds it; [`OUTSIDE`] when it does not.
#[derive(Default)]
pub(crate) struct Scratch {
    win: Vec<[u32; 4]>,
    map: Vec<[u32; 4]>,
    /// As `win`, seen through a MIRROR, and as `map`, in a FAR's.
    mirrored: Vec<[u32; 4]>,
    far: Vec<[u32; 4]>,
    /// Where each vertex is in the world, for the lights (SPEC-9.3.3).
    world: Vec<[f32; 3]>,
    /// A `BEND`'s positions bent, which its boxes are counted from
    /// (SPEC-9.3.3, SPEC-L.3.1).
    bent: Vec<[f32; 3]>,
}

/// Which of `lights` reach the triangle with corners `tri` in the world,
/// one bit each in their order: those nearer the box about its corners,
/// with sides along the axes, than their reach (SPEC-9.3.3). One that
/// does not adds nothing to any point of it (SPEC-H.3.1: `w` is 0 at its
/// reach and beyond).
#[cfg(test)]
pub(crate) fn reaching(lights: &[Light], tri: [[f32; 3]; 3]) -> u32 {
    let (lo, hi) = bounds3(&tri);
    reaching_box(lights, lo, hi, u32::MAX)
}

/// The least and the most of `points` on each axis.
fn bounds3(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for p in points {
        for i in 0..3 {
            lo[i] = lo[i].min(p[i]);
            hi[i] = hi[i].max(p[i]);
        }
    }
    (lo, hi)
}

/// Which of `lights` among those in `among` (one bit each) are nearer
/// the box from `lo` to `hi` than their reach. A triangle's box lies in
/// its mesh's, so the lights that reach a triangle are among those that
/// reach its mesh (granskning 0080, fynd 2).
fn reaching_box(lights: &[Light], lo: [f32; 3], hi: [f32; 3], among: u32) -> u32 {
    let mut mask = 0;
    for (k, li) in lights.iter().enumerate() {
        if among & (1 << k) == 0 {
            continue;
        }
        let d2: f32 = (0..3)
            .map(|i| {
                let d = (lo[i] - li.at[i]).max(li.at[i] - hi[i]).max(0.0);
                d * d
            })
            .sum();
        if d2 < li.reach * li.reach {
            mask |= 1 << k;
        }
    }
    mask
}

/// A vertex that the eye or the sun does not hold: its triangles are
/// clipped.
const OUTSIDE: [u32; 4] = [u32::MAX; 4];

/// [`bounds`] of one point. The box of several points is the least of
/// their `x0` and `y0` and the most of their `x1` and `y1`: `floor`,
/// `ceil` and the clamp keep the order of what they are given. A window
/// and the map are far under `u32::MAX` on a side.
///
/// `floor` and `ceil` are worked out on integers here: on a CPU without
/// SSE 4.1 they are calls, four of them for every vertex, and the charge
/// is done for every frame. For a finite `v` the result is the same as
/// [`bounds`] gives.
fn point_bounds(p: [f64; 2], w: usize, h: usize) -> [u32; 4] {
    // `as` saturates; a value that far out is clamped to the edge anyway.
    let floor = |v: f64| {
        let i = v as i64;
        if i as f64 > v {
            i.saturating_sub(1)
        } else {
            i
        }
    };
    let ceil = |v: f64| {
        let i = v as i64;
        if (i as f64) < v {
            i.saturating_add(1)
        } else {
            i
        }
    };
    let clamp = |v: i64, n: usize| v.clamp(0, n as i64) as u32;
    [
        clamp(floor(p[0]), w),
        clamp(ceil(p[0]).saturating_add(1), w),
        clamp(floor(p[1]), h),
        clamp(ceil(p[1]).saturating_add(1), h),
    ]
}

/// The units of the box round three points' boxes: [`box_units`] of the
/// points.
fn boxes_units(a: [u32; 4], b: [u32; 4], c: [u32; 4]) -> u64 {
    let x0 = a[0].min(b[0]).min(c[0]);
    let x1 = a[1].max(b[1]).max(c[1]);
    let y0 = a[2].min(b[2]).min(c[2]);
    let y1 = a[3].max(b[3]).max(c[3]);
    u64::from(x1.saturating_sub(x0)) * u64::from(y1.saturating_sub(y0))
}

/// What a polygon with a box of `u` pixels in the window costs (SPEC-9.3.3):
/// (4 + `k`) / 4 of them with `k` lights that reach it, a sixteenth more
/// with a pass before the layer, and a `WATER`'s waves four units a pixel.
fn window_cost(u: u64, k: u32, pre: bool, water: bool) -> u64 {
    let pass = if pre { u / DEPTHS_SHARE } else { 0 };
    let waves = if water {
        u.saturating_mul(m3::WAVE_UNITS_PER_PIXEL)
    } else {
        0
    };
    (u.saturating_mul(4 + u64::from(k)) / 4)
        .saturating_add(pass)
        .saturating_add(waves)
}

/// What one `MESH` is charged (see [`charge`]). Each vertex is placed in
/// the window and the map once, with the box of pixels round it; a
/// triangle whose three vertices need no clipping takes the box round
/// those boxes, which is what [`tri_units`] gives it, and one that does is
/// clipped as [`tri_units`] clips it.
#[allow(clippy::too_many_arguments)]
fn mesh_units(
    d: &Drawn,
    wind: Option<&Wind>,
    sc: &Scene,
    mirror: Option<&Scene>,
    far: Option<&Sun>,
    sun: &Sun,
    scale: f32,
    w: usize,
    h: usize,
    lights: &[Light],
    depths: bool,
    s: &mut Scratch,
    share: u64,
) -> u64 {
    let mut units = OP_UNITS;
    // With the pass before the layer a polygon of a lit MESH costs a
    // sixteenth of its box more (SPEC-9.3.3, SPEC-I.3.1).
    let pre = depths && i32::from(d.mesh.flags) & m3::UNLIT == 0 && d.blend.is_none();
    // A polygon of a lit mesh costs (4 + k) / 4 of its box, with `k` the
    // lights that reach the triangle it is of (SPEC-9.3.3).
    let lit = i32::from(d.mesh.flags) & m3::UNLIT == 0 && !lights.is_empty();
    let casts = d.casts();
    // In a MIRROR's image: a MESH or BEND that is not a WATER (SPEC-L.23.1).
    let mirror = mirror.filter(|_| d.water.is_none() && d.blend.is_none());
    let m = &d.mesh.matrix;
    // A BEND is counted where it is bent, and costs a unit a vertex more:
    // the client bends each position to count its boxes (SPEC-9.3.3,
    // SPEC-L.3.1); its normals are not needed for that. A SPARKS or TRAIL
    // costs a unit a vertex more too: the client makes its vertices
    // (SPEC-L.5.3).
    let positions: &[[f32; 3]] = match d.joints {
        Some(joints) => {
            bent_positions(&d.model, joints, &mut s.bent);
            units += s.bent.len() as u64;
            &s.bent
        }
        None => &d.model.positions,
    };
    if d.made.is_some() {
        units += positions.len() as u64;
    }
    let far = far.filter(|_| casts);
    s.win.clear();
    s.map.clear();
    s.mirrored.clear();
    s.far.clear();
    s.world.clear();
    let in_window = |sc: &Scene, world: [f32; 3]| {
        let e = apply(&sc.view, world);
        if e[2] >= sc.near && e[2] <= sc.far {
            point_bounds(to_window(sc, scale, e), w, h)
        } else {
            OUTSIDE
        }
    };
    let in_map = |sun: &Sun, world: [f32; 3]| {
        let l = sun.apply(world);
        if l[2] >= -1.0 && l[2] <= 1.0 {
            point_bounds(to_map(l), SHADOW, SHADOW)
        } else {
            OUTSIDE
        }
    };
    // Where a vertex is drawn: with a WIND, where it has blown it. A page
    // could otherwise stand its triangles outside the window and have them
    // blown in for nothing (SPEC-9.3.3).
    let placed = |i: usize| {
        let q = apply(m, positions[i]);
        wind.map_or(q, |w| swung(q, m[7], w))
    };
    for i in 0..positions.len() {
        let world = placed(i);
        if lit {
            s.world.push(world);
        }
        s.win.push(in_window(sc, world));
        if casts {
            s.map.push(in_map(sun, world));
        }
        if let Some(ms) = mirror {
            s.mirrored.push(in_window(ms, world));
        }
        if let Some(fs) = far {
            s.far.push(in_map(fs, world));
        }
    }
    // The box of a triangle from those of its corners, or, when one of them
    // is not seen, of the polygons its clipping gives.
    let seen = |sc: &Scene, at: &[[u32; 4]], t: [usize; 3]| {
        let [pa, pb, pc] = t.map(|i| at[i]);
        if pa != OUTSIDE && pb != OUTSIDE && pc != OUTSIDE {
            return boxes_units(pa, pb, pc);
        }
        tri_units(
            t.map(|i| apply(&sc.view, placed(i))),
            sc.near,
            sc.far,
            |e| to_window(sc, scale, e),
            w,
            h,
        )
    };
    let mapped = |sun: &Sun, at: &[[u32; 4]], t: [usize; 3]| {
        let [pa, pb, pc] = t.map(|i| at[i]);
        if pa != OUTSIDE && pb != OUTSIDE && pc != OUTSIDE {
            return boxes_units(pa, pb, pc);
        }
        tri_units(
            t.map(|i| sun.apply(placed(i))),
            -1.0,
            1.0,
            to_map,
            SHADOW,
            SHADOW,
        )
    };
    // The lights that reach the mesh's box: a triangle's are among them.
    let near = if lit {
        let (lo, hi) = bounds3(&s.world);
        reaching_box(lights, lo, hi, u32::MAX)
    } else {
        0
    };
    // The polygons' boxes, in the window and in the shadow map, counted
    // apart: with a LOOK they cost a share of their sum.
    let mut boxes: u64 = 0;
    for t in d.model.indices.chunks_exact(3) {
        let t = [t[0] as usize, t[1] as usize, t[2] as usize];
        let [a, b, c] = t;
        let k = if near != 0 {
            let (lo, hi) = bounds3(&[s.world[a], s.world[b], s.world[c]]);
            reaching_box(lights, lo, hi, near).count_ones()
        } else {
            0
        };
        let water = d.water.is_some();
        boxes = boxes.saturating_add(window_cost(seen(sc, &s.win, t), k, pre, water));
        // SPEC-L.22.5: its box seen through the mirror, as in the window.
        if let Some(ms) = mirror {
            let u = seen(ms, &s.mirrored, t);
            boxes = boxes.saturating_add(window_cost(u, k, false, false));
        }
        // SPEC-L.24.5: its box in a FAR's map, as in the first.
        if let Some(fs) = far {
            boxes = boxes.saturating_add(mapped(fs, &s.far, t));
        }
        if casts {
            boxes = boxes.saturating_add(mapped(sun, &s.map, t));
        }
    }
    units.saturating_add(boxes / share)
}

/// An image's smaller sizes (SPEC-D.7.3), RGBA, each side a power of two
/// down to 1. The image itself is level 0 and is not copied, so that they
/// add a third of its bytes to the image cache (granskning 0037, fynd 3).
/// The alpha is made as the colour is: a `GLASS` reads it (SPEC-H.3.2).
pub(crate) struct Mips {
    /// Levels 1 and down: side and texels.
    pub(crate) smaller: Vec<(usize, Vec<[u8; 4]>)>,
    /// How many texels of the image's own size, and how many of the four
    /// places in each texel of the smaller ones, have each alpha: counted
    /// the first time a `CUT` asks (SPEC-L.21.1).
    alphas: std::sync::OnceLock<Vec<[u32; 256]>>,
}

/// How many sizes an image of the largest side has.
pub(crate) const SIZES: usize = m3::MAX_IMAGE_SIDE.ilog2() as usize + 1;

/// A `CUT`'s edge in each of its image's sizes, its own first
/// (SPEC-L.21.1): in a smaller one the alphas are means, and an edge that
/// leaves as large a part of it as of the image keeps a grating from
/// vanishing far away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Holes {
    pub(crate) edges: [f32; SIZES],
}

impl Holes {
    fn same(edge: f32) -> Self {
        Self {
            edges: [edge; SIZES],
        }
    }
}

impl Mips {
    pub(crate) fn new(img: &RgbaImage) -> Self {
        let mut smaller: Vec<(usize, Vec<[u8; 4]>)> = Vec::new();
        let mut s = img.width as usize;
        while s > 1 {
            let h = s / 2;
            let mut next = vec![[0u8; 4]; h * h];
            {
                // The size above: the image itself first.
                let at = |yy: usize, xx: usize, c: usize| -> u16 {
                    match smaller.last() {
                        Some((_, t)) => u16::from(t[yy * s + xx][c]),
                        None => u16::from(img.data[(yy * s + xx) * 4 + c]),
                    }
                };
                for y in 0..h {
                    for x in 0..h {
                        next[y * h + x] = core::array::from_fn(|c| {
                            let sum = at(2 * y, 2 * x, c)
                                + at(2 * y + 1, 2 * x, c)
                                + at(2 * y, 2 * x + 1, c)
                                + at(2 * y + 1, 2 * x + 1, c);
                            ((sum + 2) / 4) as u8
                        });
                    }
                }
            }
            smaller.push((h, next));
            s = h;
        }
        Mips {
            smaller,
            alphas: std::sync::OnceLock::new(),
        }
    }
}

/// A byte of sRGB as linear light (SPEC-H.3.3).
pub(crate) fn srgb_to_linear(b: u8) -> f32 {
    static TABLE: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        core::array::from_fn(|i| {
            let x = i as f64 / 255.0;
            (if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }) as f32
        })
    })[usize::from(b)]
}

/// An image with its smaller sizes, as the 3D layer samples it.
#[derive(Clone, Copy)]
pub(crate) struct Texels<'a> {
    pub(crate) base: &'a RgbaImage,
    pub(crate) mips: &'a Mips,
}

impl Texels<'_> {
    /// SPEC-L.21.1: what a `CUT` with `edge` is in each size: the middle
    /// between two alphas that follow each other among the size's, chosen
    /// so that the part of it that is over it is as near as can be to the
    /// part of the image's own texels at `edge` or over, and never nothing
    /// when that is not. A smaller size is looked at in four places in each texel, as it
    /// is read, between it and its neighbours: a rope two texels wide is
    /// neither one nor three.
    pub(crate) fn holes(&self, edge: f32) -> Holes {
        let counts = self.mips.alphas.get_or_init(|| {
            (0..self.levels())
                .map(|l| {
                    let mut n = [0u32; 256];
                    let side = self.side(l);
                    let a = |x: usize, y: usize| u32::from(self.texel(l, y * side + x)[3]);
                    for y in 0..side {
                        for x in 0..side {
                            let p = a(x, y);
                            if l == 0 {
                                n[p as usize] += 1;
                                continue;
                            }
                            for yy in [(y + 1) % side, (y + side - 1) % side] {
                                for xx in [(x + 1) % side, (x + side - 1) % side] {
                                    let v = 9 * p + 3 * a(xx, y) + 3 * a(x, yy) + a(xx, yy);
                                    n[((v + 8) / 16) as usize] += 1;
                                }
                            }
                        }
                    }
                    n
                })
                .collect()
        });
        let mut holes = Holes::same(edge);
        let of = |n: &[u32; 256]| n.iter().map(|&c| u64::from(c)).sum::<u64>();
        let own: u64 = (0..256)
            .filter(|&b| b as f32 / 255.0 >= edge)
            .map(|b| u64::from(counts[0][b]))
            .sum();
        if own == 0 {
            return holes;
        }
        let all = of(&counts[0]);
        for (n, e) in counts.iter().zip(&mut holes.edges).skip(1) {
            let size = of(n);
            let mut over = 0u64;
            // The largest of the nearest: what is not kept grows with it.
            let nearest = (1..256usize)
                .rev()
                .filter(|&b| n[b] > 0)
                .map(|b| {
                    over += u64::from(n[b]);
                    ((over * all).abs_diff(own * size), b)
                })
                .reduce(|a, b| if b.0 < a.0 { b } else { a });
            if let Some((_, b)) = nearest {
                let below = (0..b).rev().find(|&b| n[b] > 0).unwrap_or(0);
                *e = (b + below) as f32 / 510.0;
            }
        }
        // Past the smallest there is nothing: as in the smallest.
        let last = holes.edges[counts.len() - 1];
        holes.edges[counts.len()..].fill(last);
        holes
    }

    /// The edge at level of detail `lambda`, between its two sizes' as the
    /// alpha read there is between theirs (SPEC-L.21.1).
    fn edge(&self, holes: &Holes, lambda: f32) -> f32 {
        self.trilinear(lambda, |l| [holes.edges[l]])[0]
    }

    /// How many sizes there are, the image's own included.
    pub(crate) fn levels(&self) -> usize {
        1 + self.mips.smaller.len()
    }

    /// The side of size `level`.
    pub(crate) fn side(&self, level: usize) -> usize {
        match level {
            0 => self.base.width as usize,
            l => self.mips.smaller[l - 1].0,
        }
    }

    /// Texel `i` of size `level`, row by row, with its alpha.
    pub(crate) fn texel(&self, level: usize, i: usize) -> [u8; 4] {
        match level {
            0 => {
                let p = &self.base.data[i * 4..i * 4 + 4];
                [p[0], p[1], p[2], p[3]]
            }
            l => self.mips.smaller[l - 1].1[i],
        }
    }

    /// The four texels round `(u, v)` in size `level`, each as `get`
    /// makes it, and the weights between them.
    fn quad<T>(
        &self,
        level: usize,
        u: f32,
        v: f32,
        get: impl Fn([u8; 4]) -> T,
    ) -> ([T; 4], f32, f32) {
        let side = self.side(level);
        let n = side as i64;
        let (x, y) = (u * side as f32 - 0.5, v * side as f32 - 0.5);
        let (fx, fy) = (x.floor(), y.floor());
        let (ax, ay) = (x - fx, y - fy);
        // Wrapped first, so that a neighbour of a huge coordinate does not
        // overflow (review 0034, finding 8).
        let (x0, y0) = ((fx as i64).rem_euclid(n), (fy as i64).rem_euclid(n));
        let at = |xx: i64, yy: i64| {
            get(self.texel(level, (yy.rem_euclid(n) * n + xx.rem_euclid(n)) as usize))
        };
        (
            [
                at(x0, y0),
                at(x0 + 1, y0),
                at(x0, y0 + 1),
                at(x0 + 1, y0 + 1),
            ],
            ax,
            ay,
        )
    }

    fn bilinear(&self, level: usize, u: f32, v: f32) -> [f32; 3] {
        let ([a, b, c, d], ax, ay) = self.quad(level, u, v, |t| {
            [f32::from(t[0]), f32::from(t[1]), f32::from(t[2])]
        });
        core::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * ax;
            let bottom = c[i] + (d[i] - c[i]) * ax;
            (top + (bottom - top) * ay) / 255.0
        })
    }

    /// The colour and alpha, the colour as linear light when `linear`
    /// (SPEC-H.3.2, SPEC-H.3.3): each texel's bytes made numbers first, then
    /// weighed. Without `linear` the colour is [`Texels::bilinear`]'s.
    fn bilinear4(&self, level: usize, u: f32, v: f32, linear: bool) -> [f32; 4] {
        let ([a, b, c, d], ax, ay) = self.quad(level, u, v, |t| {
            if linear {
                [
                    srgb_to_linear(t[0]),
                    srgb_to_linear(t[1]),
                    srgb_to_linear(t[2]),
                    f32::from(t[3]) / 255.0,
                ]
            } else {
                [
                    f32::from(t[0]),
                    f32::from(t[1]),
                    f32::from(t[2]),
                    f32::from(t[3]),
                ]
            }
        });
        core::array::from_fn(|i| {
            let top = a[i] + (b[i] - a[i]) * ax;
            let bottom = c[i] + (d[i] - c[i]) * ax;
            let v = top + (bottom - top) * ay;
            if linear {
                v
            } else {
                v / 255.0
            }
        })
    }

    /// Trilinear, repeated, at level of detail `lambda` (SPEC-D.7.3).
    fn sample(&self, u: f32, v: f32, lambda: f32) -> [f32; 3] {
        self.trilinear(lambda, |l| self.bilinear(l, u, v))
    }

    /// [`Texels::sample`] with the alpha, linear or not (SPEC-H.3.2,
    /// SPEC-H.3.3).
    pub(crate) fn sample4(&self, u: f32, v: f32, lambda: f32, linear: bool) -> [f32; 4] {
        self.trilinear(lambda, |l| self.bilinear4(l, u, v, linear))
    }

    fn trilinear<const N: usize>(&self, lambda: f32, at: impl Fn(usize) -> [f32; N]) -> [f32; N] {
        let top = (self.levels() - 1) as f32;
        if lambda <= 0.0 || !lambda.is_finite() && lambda < 0.0 {
            return at(0);
        }
        let lambda = lambda.min(top);
        let d1 = lambda.floor();
        if d1 >= top {
            return at(top as usize);
        }
        let t = lambda - d1;
        let (a, b) = (at(d1 as usize), at(d1 as usize + 1));
        core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
    }
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 0.0 {
        [v[0] / l, v[1] / l, v[2] / l]
    } else {
        v
    }
}

/// `l` of SPEC-D.7.4: `sun_dir` normed. SPEC-D.6.1 lets `sun_dir` be any
/// vector but zero, also one so short that its squared length is nothing
/// in an `f32`; such a one is first made longer by a power of two, which
/// changes no bit of its direction (granskning 0045, fynd 11). A vector of
/// ordinary length is normed as before, bit for bit.
pub(crate) fn sun_direction(d: [f32; 3]) -> [f32; 3] {
    // 2^-40 and 2^100: the squares of what is left are well inside an f32.
    const SHORT: f32 = 1.0 / 1_099_511_627_776.0;
    const LONGER: f32 = 1_267_650_600_228_229_401_496_703_205_376.0;
    let most = d[0].abs().max(d[1].abs()).max(d[2].abs());
    if most < SHORT {
        norm3(d.map(|v| v * LONGER))
    } else {
        norm3(d)
    }
}

fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// `m · (p, 1)` for a 3 x 4 matrix, row by row.
pub(crate) fn apply(m: &[f32; 12], p: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|r| {
        m[4 * r] * p[0] + m[4 * r + 1] * p[1] + m[4 * r + 2] * p[2] + m[4 * r + 3]
    })
}

/// The cofactor matrix of the upper 3 x 3 of `m`, negated when its
/// determinant is negative: its inverse transpose times the determinant's
/// magnitude, which is defined for every matrix (SPEC-D.7.4). The normal is
/// normalised after it, so only its direction matters.
pub(crate) fn normal_matrix(m: &[f32; 12]) -> [[f32; 3]; 3] {
    let a = |r: usize, c: usize| f64::from(m[4 * r + c]);
    let cof = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let det = a(0, 0) * cof(0, 0) + a(0, 1) * cof(0, 1) + a(0, 2) * cof(0, 2);
    let sign = if det < 0.0 { -1.0 } else { 1.0 };
    core::array::from_fn(|r| core::array::from_fn(|c| (sign * cof(r, c)) as f32))
}

/// Vertex `i`'s matrix `B`, its joints' weighted (SPEC-L.3.1).
fn blended(skin: &crate::model::Skin, i: usize, joints: &[[f32; 12]]) -> [f32; 12] {
    let mut b = [0.0f32; 12];
    for (&a, &w) in skin.of[i].iter().zip(&skin.weights[i]) {
        if w == 0 {
            continue;
        }
        let (w, j) = (f32::from(w) / 255.0, &joints[usize::from(a)]);
        for (bk, jk) in b.iter_mut().zip(j) {
            *bk += w * jk;
        }
    }
    b
}

/// The positions of `model` bent by `joints` into `out` (SPEC-L.3.1): what
/// the budget counts a `BEND`'s boxes from, without its normals and the
/// rest of its model.
pub(crate) fn bent_positions(model: &Model, joints: &[[f32; 12]], out: &mut Vec<[f32; 3]>) {
    let skin = model.skin.as_ref().expect("a BEND's model has a skin");
    out.clear();
    out.extend(
        model
            .positions
            .iter()
            .enumerate()
            .map(|(i, &p)| apply(&blended(skin, i, joints), p)),
    );
}

/// `model` with its vertices bent by `joints` (SPEC-L.3.1): each vertex's
/// matrix `B` is the sum of its joints' matrices times their weights over
/// 255, its position `B · (p, 1)` and its normal `B`'s normal matrix
/// ([`normal_matrix`]) times `n`, divided by its length ([`unit_bounded`]).
/// The image coordinates, colours and triangles are the model's. The model
/// has a skin whose every joint is below `joints.len()` ([`layer`] has
/// checked).
pub(crate) fn bent(model: &Model, joints: &[[f32; 12]]) -> Model {
    let skin = model.skin.as_ref().expect("a BEND's model has a skin");
    let mut out = Model {
        positions: Vec::with_capacity(model.positions.len()),
        normals: Vec::with_capacity(model.normals.len()),
        uvs: model.uvs.clone(),
        colors: model.colors.clone(),
        indices: model.indices.clone(),
        len: model.len,
        skin: None,
    };
    for (i, (&p, &n)) in model.positions.iter().zip(&model.normals).enumerate() {
        let b = blended(skin, i, joints);
        out.positions.push(apply(&b, p));
        let nm = normal_matrix(&b);
        out.normals.push(unit_bounded(core::array::from_fn(|r| {
            nm[r][0] * n[0] + nm[r][1] * n[1] + nm[r][2] * n[2]
        })));
    }
    out
}

/// The share of the sun the clouds `c` of image `t` let through at `p`,
/// with the sun towards `l` (SPEC-L.31.1, SPEC-L.31.2): `p` along the sun
/// onto `y = 0`, in the image's widths, the image read repeated and
/// bilinearly in its own size.
pub(crate) fn cloud_factor(c: &Clouds, t: &Texels, l: [f32; 3], p: [f32; 3]) -> f32 {
    let ly = l[1].max(1.0 / 16.0);
    let u = (p[0] - l[0] * p[1] / ly) / c.scale + c.x;
    let v = (p[2] - l[2] * p[1] / ly) / c.scale + c.z;
    let rgb = t.bilinear(0, u, v);
    let m = (rgb[0] + rgb[1] + rgb[2]) / 3.0;
    1.0 - c.strength * (1.0 - m)
}

/// How far a `WIND` has swung a vertex `a` along the wind, 0–1
/// (SPEC-L.29.1).
pub(crate) fn sway(phase: f32, a: f32) -> f32 {
    0.5 + 0.35 * (phase - 0.8 * a).sin() + 0.15 * (3.0 * phase - 2.3 * a + 1.7).sin()
}

/// Where `wind` has the vertex that stands at `q` in the world, of a mesh
/// whose matrix's translation is at height `foot` (SPEC-L.29.1).
fn swung(mut q: [f32; 3], foot: f32, wind: &Wind) -> [f32; 3] {
    let len = (wind.x * wind.x + wind.z * wind.z).sqrt();
    let h = q[1] - foot;
    if h > 0.0 && len > 0.0 {
        let s = sway(wind.phase, (wind.x * q[0] + wind.z * q[2]) / len);
        q[0] += wind.x * (h * s);
        q[2] += wind.z * (h * s);
    }
    q
}

/// `model` placed in the world by `m`, with the vertices `wind` sways
/// moved (SPEC-L.29.1): a vertex at `p` in the world, `h` above the
/// matrix's translation, goes to `p + (x, 0, z) · h · s` when `h > 0` and
/// the wind is not still. The normals are turned into the world by `m`'s
/// normal matrix ([`normal_matrix`]) and divided by their length
/// ([`unit_bounded`]), as the drawing would; drawn with the identity, it is
/// the model with `m`, its vertices swayed.
pub(crate) fn swayed(model: &Model, m: &[f32; 12], wind: &Wind) -> Model {
    let positions = model
        .positions
        .iter()
        .map(|&p| swung(apply(m, p), m[7], wind))
        .collect();
    let nm = normal_matrix(m);
    let normals = model
        .normals
        .iter()
        .map(|&n| {
            unit_bounded(core::array::from_fn(|r| {
                nm[r][0] * n[0] + nm[r][1] * n[1] + nm[r][2] * n[2]
            }))
        })
        .collect();
    Model {
        positions,
        normals,
        uvs: model.uvs.clone(),
        colors: model.colors.clone(),
        indices: model.indices.clone(),
        len: model.len,
        skin: None,
    }
}

/// `v` divided by its length, 0 when that is 0 (SPEC-L.3.1, SPEC-D.7.4):
/// first by its largest magnitude, so that no square in the length can
/// overflow however large `v` is (granskning 0150, fynd 5). A `v` that is
/// not finite, which the limits of SPEC-L.2.2 do not let a bent normal
/// be, is 0 too.
pub(crate) fn unit_bounded(v: [f32; 3]) -> [f32; 3] {
    let big = v[0].abs().max(v[1].abs()).max(v[2].abs());
    if !(big > 0.0 && big.is_finite()) {
        return [0.0; 3];
    }
    let w = v.map(|x| x / big);
    let l = (w[0] * w[0] + w[1] * w[1] + w[2] * w[2]).sqrt();
    w.map(|x| x / l)
}

/// The eye in the world: -R^T t of the view matrix `v` (SPEC-D.7.4).
/// SPEC-L.25.1: the scene whose shadow map is a `FAR`'s: `sc` with the
/// map's middle, radius and reach in place of its own.
pub(crate) fn far_scene(sc: &Scene, f: &Far) -> Scene {
    Scene {
        shadow_centre: f.centre,
        shadow_radius: f.radius,
        shadow_reach: f.reach,
        ..*sc
    }
}

/// SPEC-L.23.1: `view · S`, where `S` takes `(x, y, z)` to
/// `(x, 2 · height − y, z)`: the eye seeing the world in the water's
/// plane. Each row's y is turned, and its move takes `2 · height` of it.
pub(crate) fn mirror_view(v: &[f32; 12], height: f32) -> [f32; 12] {
    let mut m = *v;
    for row in 0..3 {
        m[4 * row + 3] += 2.0 * height * v[4 * row + 1];
        m[4 * row + 1] = -v[4 * row + 1];
    }
    m
}

pub(crate) fn eye_in_world(v: &[f32; 12]) -> [f32; 3] {
    let r = |i: usize, j: usize| f64::from(v[4 * i + j]);
    let t = [f64::from(v[3]), f64::from(v[7]), f64::from(v[11])];
    core::array::from_fn(|j| (-(r(0, j) * t[0] + r(1, j) * t[1] + r(2, j) * t[2])) as f32)
}

/// How far along the normal a point is moved before the shadow map is
/// looked up, for a shadow area of `radius` (SPEC-D.7.5): 2.8 times the
/// radius over the map's side, which is 1.4 of the map's texels, since
/// the map is two radii wide.
pub(crate) fn shadow_offset(radius: f32) -> f32 {
    m3::SHADOW_OFFSET * radius / SHADOW as f32
}

/// The margin a point may be behind the shadow map's depth and still be
/// lit (SPEC-D.7.5): `shadow_reach` / 1000 in the world, which is half of
/// a thousandth of the map's depth, since the map is two reaches deep.
pub(crate) const SHADOW_MARGIN: f32 = 1.0 / m3::SHADOW_MARGIN_DIVISOR / 2.0;

/// The sun's view (SPEC-D.7.5): world to the shadow map's [-1, 1]^3.
pub(crate) struct Sun {
    pub(crate) rows: [[f32; 4]; 3],
}

impl Sun {
    pub(crate) fn new(scene: &Scene) -> Self {
        let l = scene.sun_dir.map(f64::from);
        let len = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        let fwd = [-l[0] / len, -l[1] / len, -l[2] / len];
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [
                a[1] * b[2] - a[2] * b[1],
                a[2] * b[0] - a[0] * b[2],
                a[0] * b[1] - a[1] * b[0],
            ]
        };
        let mut right = cross(fwd, [0.0, 1.0, 0.0]);
        let rl = (right[0] * right[0] + right[1] * right[1] + right[2] * right[2]).sqrt();
        if rl > 0.0 {
            right = right.map(|v| v / rl);
        } else {
            // The sun straight above or below: any right will do.
            right = [1.0, 0.0, 0.0];
        }
        let up = cross(right, fwd);
        let c = scene.shadow_centre.map(f64::from);
        let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
        let row = |v: [f64; 3], s: f64| {
            [
                (v[0] / s) as f32,
                (v[1] / s) as f32,
                (v[2] / s) as f32,
                (-dot(v, c) / s) as f32,
            ]
        };
        let (r, reach) = (
            f64::from(scene.shadow_radius),
            f64::from(scene.shadow_reach),
        );
        Sun {
            rows: [row(right, r), row(up, r), row(fwd, reach)],
        }
    }

    fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        core::array::from_fn(|i| {
            let r = &self.rows[i];
            r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3]
        })
    }
}

/// A clipped vertex: its position in the window and what is interpolated.
#[derive(Clone, Copy)]
struct Vtx {
    /// The eye's position of it, before projection.
    eye: [f32; 3],
    world: [f32; 3],
    normal: [f32; 3],
    uv: [f32; 2],
    color: [f32; 3],
    /// A made vertex's alpha, 1 for the others (SPEC-L.5.3).
    alpha: f32,
}

fn lerp_vtx(a: &Vtx, b: &Vtx, t: f32) -> Vtx {
    let l3 = |x: [f32; 3], y: [f32; 3]| core::array::from_fn(|i| x[i] + (y[i] - x[i]) * t);
    Vtx {
        eye: l3(a.eye, b.eye),
        world: l3(a.world, b.world),
        normal: l3(a.normal, b.normal),
        uv: [
            a.uv[0] + (b.uv[0] - a.uv[0]) * t,
            a.uv[1] + (b.uv[1] - a.uv[1]) * t,
        ],
        color: l3(a.color, b.color),
        alpha: a.alpha + (b.alpha - a.alpha) * t,
    }
}

/// Clips a polygon to `lo ≤ key(v) ≤ hi` (Sutherland–Hodgman).
pub(crate) fn clip<T: Copy>(
    poly: Vec<T>,
    key: impl Fn(&T) -> f32,
    lo: f32,
    hi: f32,
    lerp: impl Fn(&T, &T, f32) -> T,
) -> Vec<T> {
    let mut poly = poly;
    for (bound, keep_above) in [(lo, true), (hi, false)] {
        if poly.is_empty() {
            break;
        }
        let inside = |v: &T| {
            if keep_above {
                key(v) >= bound
            } else {
                key(v) <= bound
            }
        };
        let mut out = Vec::with_capacity(poly.len() + 2);
        for i in 0..poly.len() {
            let (a, b) = (&poly[i], &poly[(i + 1) % poly.len()]);
            let (ia, ib) = (inside(a), inside(b));
            if ia {
                out.push(*a);
            }
            if ia != ib {
                let t = (bound - key(a)) / (key(b) - key(a));
                out.push(lerp(a, b, t));
            }
        }
        poly = out;
    }
    poly
}

/// Edge function setup of a triangle in the window: the samples it covers
/// by the top-left rule (SPEC-D.7.2), in `f64`.
struct Edges {
    e: [[f64; 3]; 3],
    /// Whether a sample exactly on edge `i` is covered.
    on: [bool; 3],
}

impl Edges {
    fn new(p: [[f64; 2]; 3]) -> Option<Self> {
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area == 0.0 || !area.is_finite() {
            return None;
        }
        let s = area.signum();
        let mut e = [[0.0; 3]; 3];
        let mut on = [false; 3];
        for i in 0..3 {
            let (a, b) = (p[(i + 1) % 3], p[(i + 2) % 3]);
            // E(x, y) = s · ((b - a) × (q - a)), positive inside.
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            e[i] = [-dy * s, dx * s, (dy * a[0] - dx * a[1]) * s];
            // In a window counted downwards: a top edge is level with the
            // inside below it, a left edge has the inside to its right.
            let (ex, ey) = (e[i][0], e[i][1]);
            on[i] = (ey > 0.0 && ex == 0.0) || ex > 0.0;
        }
        Some(Edges { e, on })
    }

    fn covers(&self, x: f64, y: f64) -> bool {
        (0..3).all(|i| {
            let v = self.e[i][0] * x + self.e[i][1] * y + self.e[i][2];
            v > 0.0 || (v == 0.0 && self.on[i])
        })
    }
}

/// The shadow map: the nearest depth per texel, `[0, 1]` along the sun.
struct ShadowMap {
    depth: Vec<f32>,
}

impl ShadowMap {
    /// The map of `meshes`, the layer's meshes that are drawn, with the
    /// holes of `cuts`' `CUT` (SPEC-L.21.2).
    fn draw(meshes: &[Drawn], sun: &Sun, cuts: Option<&Layer>) -> Self {
        let mut map = ShadowMap {
            depth: vec![1.0; SHADOW * SHADOW],
        };
        for d in meshes.iter().filter(|d| d.casts()) {
            let (mesh, model) = (d.mesh, &d.model);
            let cut = cuts.and_then(|l| l.cut_for(d));
            // Each vertex in the map, and its place in the image.
            let light: Vec<[f32; 5]> = model
                .positions
                .iter()
                .zip(&model.uvs)
                .map(|(&p, uv)| {
                    let q = sun.apply(apply(&mesh.matrix, p));
                    [q[0], q[1], q[2], uv[0], uv[1]]
                })
                .collect();
            for t in model.indices.chunks_exact(3) {
                let poly = vec![
                    light[t[0] as usize],
                    light[t[1] as usize],
                    light[t[2] as usize],
                ];
                let poly = clip(
                    poly,
                    |v| v[2],
                    -1.0,
                    1.0,
                    |a, b, t| core::array::from_fn(|i| a[i] + (b[i] - a[i]) * t),
                );
                for k in 1..poly.len().saturating_sub(1) {
                    let tri = [poly[0], poly[k], poly[k + 1]];
                    // The map counts rows upwards from y = -1, as GL does.
                    let win: [[f64; 2]; 3] = tri.map(|v| to_map([v[0], v[1], v[2]]));
                    let Some(edges) = Edges::new(win) else {
                        continue;
                    };
                    let depth = tri.map(|v| v[2] * 0.5 + 0.5);
                    let (x0, x1, y0, y1) = bounds(&win, SHADOW, SHADOW);
                    let plane = Plane::new(&win, depth);
                    // The map is seen straight along the sun: the image's
                    // place is linear over the triangle in it.
                    let uv = cut.map(|_| {
                        [
                            Plane::new(&win, tri.map(|v| v[3])),
                            Plane::new(&win, tri.map(|v| v[4])),
                        ]
                    });
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (sx, sy) = (x as f64 + 0.5, y as f64 + 0.5);
                            if !edges.covers(sx, sy) {
                                continue;
                            }
                            let d = plane.at(sx, sy);
                            let slot = &mut map.depth[y * SHADOW + x];
                            if d >= *slot {
                                continue;
                            }
                            // SPEC-L.21.2: the alpha of the image's own
                            // size, read bilinearly.
                            if let (Some((tex, holes)), Some([pu, pv])) = (cut, &uv) {
                                let alpha =
                                    tex.bilinear4(0, pu.at(sx, sy), pv.at(sx, sy), false)[3];
                                if alpha < holes.edges[0] {
                                    continue;
                                }
                            }
                            *slot = d;
                        }
                    }
                }
            }
        }
        map
    }

    /// SPEC-D.7.5: the share of the 3 x 3 texels round `s` that are not
    /// nearer the sun than it, less the margin.
    fn lit(&self, s: [f32; 3], margin: f32) -> f32 {
        if !(0.0..=1.0).contains(&s[0])
            || !(0.0..=1.0).contains(&s[1])
            || !(0.0..=1.0).contains(&s[2])
        {
            return 1.0;
        }
        let side = SHADOW as i64;
        let (x, y) = (
            (s[0] * SHADOW as f32).floor() as i64,
            (s[1] * SHADOW as f32).floor() as i64,
        );
        // The 3 x 3 texels round the point's own.
        let reach = i64::from(m3::SHADOW_TAPS) / 2;
        let mut lit = 0.0;
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let (qx, qy) = ((x + dx).clamp(0, side - 1), (y + dy).clamp(0, side - 1));
                if s[2] - margin <= self.depth[(qy * side + qx) as usize] {
                    lit += 1.0;
                }
            }
        }
        lit / (m3::SHADOW_TAPS * m3::SHADOW_TAPS) as f32
    }
}

/// The pixels a triangle's box covers in a window of `w` x `h`: columns
/// `x0..x1`, rows `y0..y1`.
fn bounds(p: &[[f64; 2]], w: usize, h: usize) -> (usize, usize, usize, usize) {
    let min = |i: usize| p.iter().map(|v| v[i]).fold(f64::INFINITY, f64::min);
    let max = |i: usize| p.iter().map(|v| v[i]).fold(f64::NEG_INFINITY, f64::max);
    let clamp = |v: f64, n: usize| v.clamp(0.0, n as f64) as usize;
    (
        clamp(min(0).floor(), w),
        clamp(max(0).ceil() + 1.0, w),
        clamp(min(1).floor(), h),
        clamp(max(1).ceil() + 1.0, h),
    )
}

/// A quantity that is affine in the window: `a·x + b·y + c`.
#[derive(Clone, Copy)]
struct Plane {
    a: f32,
    b: f32,
    c: f32,
}

impl Plane {
    fn new(p: &[[f64; 2]; 3], v: [f32; 3]) -> Self {
        let (x0, y0) = (p[0][0], p[0][1]);
        let (x1, y1) = (p[1][0] - x0, p[1][1] - y0);
        let (x2, y2) = (p[2][0] - x0, p[2][1] - y0);
        let det = x1 * y2 - x2 * y1;
        let (d1, d2) = (f64::from(v[1] - v[0]), f64::from(v[2] - v[0]));
        let a = (d1 * y2 - d2 * y1) / det;
        let b = (x1 * d2 - x2 * d1) / det;
        let c = f64::from(v[0]) - a * x0 - b * y0;
        Plane {
            a: a as f32,
            b: b as f32,
            c: c as f32,
        }
    }

    fn at(&self, x: f64, y: f64) -> f32 {
        (f64::from(self.a) * x + f64::from(self.b) * y + f64::from(self.c)) as f32
    }
}

/// The layer's area as a window without a GPU leaves it out (SPEC-D.7.8,
/// SPEC-11.3.4): `clear`, each channel `⌊c · 255 + ½⌋`, and nothing else.
/// Also with a `LOOK`: no light, glow or curve is made for a layer that is
/// not drawn.
pub fn left_out(layer: &Layer, w: u32, h: u32) -> Vec<u8> {
    let clear = layer
        .scene
        .clear
        .map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    let mut out = vec![255u8; w as usize * h as usize * 4];
    for o in out.chunks_exact_mut(4) {
        o[..3].copy_from_slice(&clear);
    }
    out
}

/// Draws the first `meshes` meshes and glass of a list's layer, those that
/// fit in the budget ([`charge`]), into `w` x `h` physical pixels at scale
/// `scale`: opaque RGBA, the canvas the list's other ops are drawn on.
/// Nothing but the canvas is made when nothing is drawn in a layer without
/// a `LOOK`, and no shadow map when none casts or none receives a shadow,
/// which would change nothing.
///
/// Without a `LOOK` a sample's colour is kept in 8 bits (SPEC-D.7.2); with
/// one it is kept as a number, and the pixels get the glow and the curve
/// after (SPEC-H.3.3 to SPEC-H.3.5).
pub fn draw(layer: &Layer, w: u32, h: u32, scale: f32, meshes: usize) -> Vec<u8> {
    let look = layer.look;
    let drawn = &layer.meshes[..meshes.min(layer.meshes.len())];
    // SPEC-L.3.1: the reference draws a BEND as its MESH with the model's
    // vertices bent, bent here where it draws them; the GPU bends its own.
    // SPEC-L.29: and what a WIND sways, in the world, swayed here.
    let with_bent: Vec<Drawn>;
    let drawn: &[Drawn] = if drawn
        .iter()
        .any(|d| d.joints.is_some() || layer.wind_for(d).is_some())
    {
        with_bent = drawn
            .iter()
            .map(|d| match (d.joints, d.source, layer.wind_for(d)) {
                (Some(joints), Some(source), _) => Drawn {
                    model: Arc::new(bent(source, joints)),
                    ..d.clone()
                },
                (None, _, Some(wind)) => Drawn {
                    model: Arc::new(swayed(&d.model, &d.mesh.matrix, &wind)),
                    mesh: Mesh {
                        matrix: IDENTITY,
                        ..d.mesh
                    },
                    ..d.clone()
                },
                _ => d.clone(),
            })
            .collect();
        &with_bent
    } else {
        drawn
    };
    if drawn.is_empty() && look.is_none() {
        return left_out(layer, w, h);
    }
    let (w, h) = (w as usize, h as usize);
    let sc = layer.scene;
    let clear = sc.clear.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    // The samples' colours and depths, in buffers kept between frames:
    // fresh ones of a 4K window cost more than drawing a small scene
    // (granskning 0035, fynd 5). In linear light the colours are numbers.
    let (mut colour, mut depth) = SAMPLE_BUFFERS.with(|b| std::mem::take(&mut *b.borrow_mut()));
    let mut light: Vec<[f32; 3]> = Vec::new();
    colour.clear();
    if look.is_some() {
        light.resize(w * h * 4, sc.clear);
    } else {
        colour.resize(w * h * 4, clear);
    }
    depth.clear();
    depth.resize(w * h * 4, f32::INFINITY);
    let sun = Sun::new(sc);
    // SPEC-L.31: the CLOUDS that holds, with its image.
    let clouded = layer
        .clouds
        .and_then(|c| layer.images.mips(c.image).map(|t| (c, t)));
    let shadows = (drawn.iter().any(|d| d.casts()) && drawn.iter().any(|d| d.receives()))
        .then(|| ShadowMap::draw(drawn, &sun, Some(layer)));
    let l = sun_direction(sc.sun_dir);
    let (near, far) = (sc.near, sc.far);
    let za = (far + near) / (far - near);
    let zb = -2.0 * far * near / (far - near);
    // ABI 1.6: the pass before the layer, the shadow in corners and the
    // shafts it gives, soft shadows and sharp images (SPEC appendix I).
    let shade = layer.shade.filter(|_| look.is_some());
    let depths = layer
        .needs_depths()
        .then(|| Depths::draw(drawn, sc, w, h, scale, Some(layer)));
    let ao = match (shade, &depths) {
        (Some(sh), Some(dp)) if sh.ao_strength > 0.0 => {
            Some(occlusion(dp, sc, w, h, scale, sh.ao_radius, sh.ao_strength))
        }
        _ => None,
    };
    let shafted = match (shade, &depths) {
        (Some(sh), Some(dp)) if sh.shafts > 0.0 => shafts(dp, sc, w, h, scale),
        _ => None,
    };
    // ABI 1.9: the lines of a TOON, from the same pass (SPEC-L.7.3).
    let inked = match (layer.toon.filter(|_| layer.inks()), &depths) {
        (Some(t), Some(dp)) => Some(ink_lines(dp, &t, w, h, scale)),
        _ => None,
    };
    // ABI 1.9: how soft each pixel is, from the same pass (SPEC-L.9.1).
    let blurred = match (layer.focus.filter(|_| layer.focuses()), &depths) {
        (Some(f), Some(dp)) => Some((softness(dp, &f, sc.far), f.size)),
        _ => None,
    };
    let tones = layer.tones();
    let flat = layer
        .toon
        .filter(|_| look.is_some())
        .map_or(0.0, |t| t.flat);
    drop(depths);
    let soft = shade.map_or(0, |sh| i64::from(sh.soft));
    let sharp = shade.map_or(1, |sh| sh.sharp);
    // ABI 1.9: a FAR's map, where the first does not reach, with its own
    // move along the normal (SPEC-L.25.1, SPEC-L.25.2).
    let far_map = match (layer.far, &shadows) {
        (Some(f), Some(_)) => {
            let far_sun = Sun::new(&far_scene(sc, &f));
            let map = ShadowMap::draw(drawn, &far_sun, Some(layer));
            let off = if soft > 0 {
                (1.4 + 1.4 * soft as f32) * f.radius / SHADOW as f32
            } else {
                shadow_offset(f.radius)
            };
            Some((map, far_sun, off))
        }
        _ => None,
    };
    let offset = if soft > 0 {
        (1.4 + 1.4 * soft as f32) * sc.shadow_radius / SHADOW as f32
    } else {
        shadow_offset(sc.shadow_radius)
    };
    let margin = SHADOW_MARGIN;
    let linear = look.is_some();
    // ABI 1.9: with a MIRROR the layer's meshes are drawn first seen
    // through the water's plane, into samples of their own, and the
    // picture's WATER reads that image (SPEC-L.23.1, SPEC-L.23.2).
    let mirror_op = layer.mirror.filter(|_| linear);
    let mirrored: Option<Scene> = mirror_op.map(|m| Scene {
        view: mirror_view(&sc.view, m.height),
        ..*sc
    });
    let ao_picture = ao;
    let (mut mirror_samples, mut mirror_depths) = (Vec::new(), Vec::new());
    let mut mirror_image: Option<Vec<([f32; 3], f32)>> = None;
    for in_mirror in [true, false] {
        let sc: &Scene = match (in_mirror, &mirrored) {
            (true, Some(m)) => m,
            (true, None) => continue,
            (false, _) => sc,
        };
        let v = &sc.view;
        let eye_world = eye_in_world(v);
        // The shadow in corners is the picture's, 1 in the mirror.
        let ao = if in_mirror { None } else { ao_picture.as_ref() };
        let clip_y = if in_mirror {
            mirror_op.map(|m| m.height)
        } else {
            None
        };
        // The mirror's samples, in linear light (it needs a LOOK), while
        // the picture's wait.
        if in_mirror {
            let mut fresh = vec![[0.0f32; 3]; w * h * 4];
            std::mem::swap(&mut light, &mut fresh);
            mirror_samples = fresh;
            let mut fresh = vec![f32::INFINITY; w * h * 4];
            std::mem::swap(&mut depth, &mut fresh);
            mirror_depths = fresh;
        }
        // SPEC-L.7.4: with lines, what is lit first, then the lines, then
        // the unlit and what is seen through.
        let lines = inked.as_ref().zip(layer.toon).filter(|_| !in_mirror);
        let (order, inks_at) = drawing_order(drawn, lines.is_some());
        for (turn, d) in order
            .iter()
            .map(|&i| Some(&drawn[i]))
            .chain([None])
            .enumerate()
        {
            if let Some((on, t)) = lines.filter(|_| turn == inks_at) {
                // What the exposure and the shafts will make of it is taken
                // out beforehand: a line that nothing covers is its ink.
                let exposure = look.map_or(1.0, |l| l.exposure);
                let sigma = shade.map_or(0.0, |sh| sh.shafts);
                for (px, &inv) in on.iter().enumerate().filter(|(_, &inv)| inv > 0.0) {
                    let z = za + zb * inv;
                    let ray = shafted.as_ref().map_or(0.0, |r| r[px]);
                    let ink: [f32; 3] = core::array::from_fn(|c| {
                        let shaft = exposure * sigma * sc.sun[c] * ray;
                        if exposure > 0.0 {
                            (t.ink_rgb[c] - shaft) / exposure
                        } else {
                            0.0
                        }
                    });
                    for s in 4 * px..4 * px + 4 {
                        light[s] = ink;
                        depth[s] = depth[s].min(z);
                    }
                }
            }
            let Some(d) = d else { break };
            // Water and what is laid over are not in the mirror (SPEC-L.23.1).
            if in_mirror && (d.water.is_some() || d.blend.is_some()) {
                continue;
            }
            let (mesh, model) = (d.mesh, &d.model);
            // The image's smaller sizes, made the first time it is drawn and
            // kept with it (SPEC-D.7.3).
            let tex: Option<Texels<'_>> = d.image.and(layer.images.mips(mesh.image));
            let flags = i32::from(mesh.flags);
            let unlit = flags & m3::UNLIT != 0;
            let receives = flags & m3::RECEIVES != 0;
            // A lit MESH whose image has a relief (SPEC-I.3.6).
            let relief = if unlit || d.blend.is_some() {
                None
            } else {
                layer.relief_of(mesh.image).filter(|_| tex.is_some())
            };
            // ABI 1.9: a MATTER's map and its glow (SPEC-L.19.1), not on glass.
            let matter = if unlit || d.blend.is_some() {
                None
            } else {
                layer
                    .matter_of(mesh.image)
                    .filter(|_| tex.is_some())
                    .and_then(|m| layer.images.mips(m.map).map(|t| (t, m.glow)))
            };
            // ABI 1.9: and an edge in the backlight (SPEC-L.11.1), not on glass,
            // and not for an image that is not there (SPEC-L.10.4).
            let rim = if unlit || d.blend.is_some() {
                None
            } else {
                layer.rim_of(mesh.image).filter(|_| tex.is_some())
            };
            // ABI 1.9: and the sun through its back (SPEC-L.27.1), not on
            // glass or water.
            let sheer = if unlit || d.blend.is_some() || d.water.is_some() {
                None
            } else {
                layer.sheer_of(mesh.image).filter(|_| tex.is_some())
            };
            // ABI 1.9: where the image's alpha is below a CUT's edge the
            // surface is not there (SPEC-L.21.1).
            let cut = layer.cut_for(d);
            let nm = normal_matrix(&mesh.matrix);
            // A vertex's colour as a number: its bytes, or in linear light
            // the light they say in sRGB (SPEC-H.3.3).
            let byte = |c: u8| {
                if linear {
                    srgb_to_linear(c)
                } else {
                    f32::from(c) / 255.0
                }
            };
            let verts: Vec<Vtx> = (0..model.positions.len())
                .map(|i| {
                    let world = apply(&mesh.matrix, model.positions[i]);
                    let n = model.normals[i];
                    Vtx {
                        eye: apply(v, world),
                        world,
                        normal: core::array::from_fn(|r| {
                            nm[r][0] * n[0] + nm[r][1] * n[1] + nm[r][2] * n[2]
                        }),
                        uv: model.uvs[i],
                        color: model.colors[i].map(byte),
                        alpha: d.alphas.get(i).map_or(1.0, |&a| f32::from(a) / 255.0),
                    }
                })
                .collect();
            // SPEC-L.5.3: the made vertices' alpha, interpolated as their
            // colour; the others have none.
            let made_alpha = !d.alphas.is_empty();
            let side = tex.map_or(1.0, |t| t.side(0) as f32);
            // The lights that reach the mesh's box, and every light: a pixel
            // whose centre may lie outside its triangle is lit by all of them
            // (granskning 0080, fynd 1).
            let every = (1u32 << layer.lights.len()) - 1;
            let mesh_near = if unlit || layer.lights.is_empty() {
                0
            } else {
                let corners: Vec<[f32; 3]> = verts.iter().map(|v| v.world).collect();
                let (lo, hi) = bounds3(&corners);
                reaching_box(&layer.lights, lo, hi, every)
            };
            for t in model.indices.chunks_exact(3) {
                let poly = vec![
                    verts[t[0] as usize],
                    verts[t[1] as usize],
                    verts[t[2] as usize],
                ];
                // The lights that reach the triangle: the others add nothing
                // to a point of it (SPEC-H.3.1, SPEC-9.3.3).
                let reached = if mesh_near == 0 {
                    0
                } else {
                    let (lo, hi) = bounds3(&[poly[0].world, poly[1].world, poly[2].world]);
                    reaching_box(&layer.lights, lo, hi, mesh_near)
                };
                let poly = clip(poly, |v| v.eye[2], near, far, lerp_vtx);
                for k in 1..poly.len().saturating_sub(1) {
                    let tri = [poly[0], poly[k], poly[k + 1]];
                    let win: [[f64; 2]; 3] = tri.map(|p| to_window(sc, scale, p.eye));
                    let Some(edges) = Edges::new(win) else {
                        continue;
                    };
                    let (x0, x1, y0, y1) = bounds(&win, w, h);
                    if x0 >= x1 || y0 >= y1 {
                        continue;
                    }
                    let inv_w = tri.map(|p| 1.0 / p.eye[2]);
                    let zp = Plane::new(&win, tri.map(|p| (za * p.eye[2] + zb) / p.eye[2]));
                    let wp = Plane::new(&win, inv_w);
                    let over = |f: &dyn Fn(&Vtx) -> f32| {
                        Plane::new(
                            &win,
                            [
                                f(&tri[0]) * inv_w[0],
                                f(&tri[1]) * inv_w[1],
                                f(&tri[2]) * inv_w[2],
                            ],
                        )
                    };
                    let world: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.world[i]));
                    let normal: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.normal[i]));
                    let color: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.color[i]));
                    let uv: [Plane; 2] = core::array::from_fn(|i| over(&|p| p.uv[i]));
                    let vertex_alpha = made_alpha.then(|| over(&|p| p.alpha));
                    let ez = over(&|p| p.eye[2]);
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let mut wins = [false; 4];
                            let mut covered = 0;
                            let base = (y * w + x) * 4;
                            for (s, &(ox, oy)) in SAMPLES.iter().enumerate() {
                                let (sx, sy) = (x as f64 + f64::from(ox), y as f64 + f64::from(oy));
                                if edges.covers(sx, sy) {
                                    covered += 1;
                                    let z = zp.at(sx, sy);
                                    if z < depth[base + s] {
                                        wins[s] = true;
                                    }
                                }
                            }
                            if !wins.iter().any(|&b| b) {
                                continue;
                            }
                            let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                            let iw = wp.at(cx, cy);
                            let get = |p: &Plane| p.at(cx, cy) / iw;
                            // The colour and, for a GLASS, the image's alpha
                            // (SPEC-H.3.2).
                            let mut alpha = 1.0f32;
                            // The level of detail it was read at.
                            let mut lambda = 0.0f32;
                            // d(a/w ÷ 1/w): the derivative of a perspective
                            // interpolant at the centre, along x or y.
                            let deriv = |p: &Plane, dx: bool| {
                                let (pa, wa) = if dx { (p.a, wp.a) } else { (p.b, wp.b) };
                                (pa * iw - p.at(cx, cy) * wa) / (iw * iw)
                            };
                            // For the relief: the image's slope, and the
                            // derivatives of u and v (SPEC-I.3.6).
                            let mut bumps: Option<([f32; 2], [f32; 2], [f32; 2])> = None;
                            let base_rgb = {
                                let c: [f32; 3] = core::array::from_fn(|i| get(&color[i]));
                                let t = match tex {
                                    Some(m) => {
                                        let (u, vv) = (get(&uv[0]), get(&uv[1]));
                                        let du = [deriv(&uv[0], true), deriv(&uv[0], false)];
                                        let dv = [deriv(&uv[1], true), deriv(&uv[1], false)];
                                        let (dudx, dvdx) = (du[0] * side, dv[0] * side);
                                        let (dudy, dvdy) = (du[1] * side, dv[1] * side);
                                        let rho = (dudx * dudx + dvdx * dvdx)
                                            .sqrt()
                                            .max((dudy * dudy + dvdy * dvdy).sqrt());
                                        if relief.is_some() {
                                            bumps = Some((m.slope(u, vv, rho.log2()), du, dv));
                                        }
                                        if sharp >= 2 {
                                            // SPEC-I.3.5: read along the way it
                                            // is drawn out.
                                            let (s, l) = read_sharp(
                                                u,
                                                vv,
                                                [du[0], dv[0]],
                                                [du[1], dv[1]],
                                                side,
                                                sharp,
                                                |a, b, l| m.sample4(a, b, l, linear),
                                            );
                                            alpha = s[3];
                                            lambda = l;
                                            [s[0], s[1], s[2]]
                                        } else if d.blend.is_none() && !linear && cut.is_none() {
                                            m.sample(u, vv, rho.log2())
                                        } else {
                                            lambda = rho.log2();
                                            let s = m.sample4(u, vv, lambda, linear);
                                            alpha = s[3];
                                            [s[0], s[1], s[2]]
                                        }
                                    }
                                    None => [1.0; 3],
                                };
                                [
                                    c[0] * t[0] * mesh.tint[0],
                                    c[1] * t[1] * mesh.tint[1],
                                    c[2] * t[2] * mesh.tint[2],
                                ]
                            };
                            // SPEC-L.21.1: no sample gets the colour or the
                            // depth where the image's alpha is below the edge.
                            if cut.is_some_and(|(tex, holes)| alpha < tex.edge(&holes, lambda)) {
                                continue;
                            }
                            let pos: [f32; 3] = core::array::from_fn(|i| get(&world[i]));
                            // SPEC-L.23.1: in the mirror only what stands
                            // above the water's plane.
                            if clip_y.is_some_and(|y| pos[1] < y) {
                                continue;
                            }
                            let vdir = norm3([
                                eye_world[0] - pos[0],
                                eye_world[1] - pos[1],
                                eye_world[2] - pos[2],
                            ]);
                            // ABI 1.9: the map, read where the image is, with
                            // its own side (SPEC-L.19.1): its red the gloss.
                            let mapped: Option<([f32; 4], f32)> =
                                matter.as_ref().map(|(m, glow)| {
                                    let (u, vv) = (get(&uv[0]), get(&uv[1]));
                                    let ms = m.side(0) as f32;
                                    let (dux, duy) =
                                        (deriv(&uv[0], true) * ms, deriv(&uv[0], false) * ms);
                                    let (dvx, dvy) =
                                        (deriv(&uv[1], true) * ms, deriv(&uv[1], false) * ms);
                                    let rho = (dux * dux + dvx * dvx)
                                        .sqrt()
                                        .max((duy * duy + dvy * dvy).sqrt());
                                    (m.sample4(u, vv, rho.log2(), linear), *glow)
                                });
                            let gloss = mesh.gloss * mapped.map_or(1.0, |(k, _)| k[0]);
                            let mut c = if unlit {
                                base_rgb
                            } else {
                                let mut geo = norm3(core::array::from_fn(|i| get(&normal[i])));
                                // A BEND is lit on the side the eye sees
                                // (SPEC-L.3.2).
                                let away = dot3(geo, vdir);
                                if d.joints.is_some() && away < 0.0 {
                                    geo = core::array::from_fn(|i| geo[i] - 2.0 * away * vdir[i]);
                                }
                                // The relief's normal, in place of the
                                // surface's but for the shadow's offset
                                // (SPEC-I.3.6).
                                let n = match (relief, bumps) {
                                    (Some(depth), Some((slope, du, dv))) => {
                                        let px: [f32; 3] =
                                            core::array::from_fn(|i| deriv(&world[i], true));
                                        let py: [f32; 3] =
                                            core::array::from_fn(|i| deriv(&world[i], false));
                                        relief_normal(geo, depth, slope, px, py, du, dv)
                                    }
                                    _ => geo,
                                };
                                let hv = norm3([l[0] + vdir[0], l[1] + vdir[1], l[2] + vdir[2]]);
                                let nl = dot3(n, l);
                                // The sun's share at the point moved
                                // along the normal, or against it for the
                                // light through the back (SPEC-L.27.1).
                                let shade_at = |side: f32| {
                                    // SPEC-L.31.1: the clouds over the sun
                                    // at the point, for what receives.
                                    let k = match (&clouded, receives) {
                                        (Some((c, t)), true) => cloud_factor(c, t, l, pos),
                                        _ => 1.0,
                                    };
                                    k * if let (true, Some(shadows)) = (receives, &shadows) {
                                        // The share lit in a map, or none
                                        // when the point is outside it.
                                        let lit_in = |map: &ShadowMap, sun: &Sun, off: f32| {
                                            let off = side * off;
                                            let p = [
                                                pos[0] + geo[0] * off,
                                                pos[1] + geo[1] * off,
                                                pos[2] + geo[2] * off,
                                            ];
                                            let q = sun.apply(p).map(|v| v * 0.5 + 0.5);
                                            q.iter().all(|v| (0.0..=1.0).contains(v)).then(|| {
                                                if soft > 0 {
                                                    soft_lit(&map.depth, q, margin, soft)
                                                } else {
                                                    map.lit(q, margin)
                                                }
                                            })
                                        };
                                        lit_in(shadows, &sun, offset)
                                            .or_else(|| {
                                                far_map
                                                    .as_ref()
                                                    .and_then(|(m, fs, o)| lit_in(m, fs, *o))
                                            })
                                            .unwrap_or(1.0)
                                    } else {
                                        1.0
                                    }
                                };
                                let s = if nl > 0.0 { shade_at(1.0) } else { 0.0 };
                                // The shadow in corners darkens a MESH's
                                // light from the sky (SPEC-I.3.3).
                                let corner = match (&ao, d.blend) {
                                    (Some(a), None) => a[y * w + x],
                                    _ => 1.0,
                                };
                                // ABI 1.9: a TOON flattens the light from the
                                // sky, and with tones gives the sun's light in
                                // steps and the shadow side its colour (SPEC-L.7.1,
                                // SPEC-L.7.2); glass is drawn as before.
                                let drawing = d.blend.is_none();
                                let tone = tones.filter(|_| drawing);
                                let f = if drawing { flat } else { 0.0 };
                                let up = (0.5 + 0.5 * (1.0 - f) * n[1]) * corner;
                                let down = (0.5 - 0.5 * (1.0 - f) * n[1]) * corner;
                                let sunlit = match tone {
                                    Some(t) => toned(nl.max(0.0) * s, &t),
                                    None => nl.max(0.0) * s,
                                };
                                // ABI 1.9: a MATTER's metal: the colour lit by
                                // the sun, the sky and the lights is less, and
                                // the gloss has it (SPEC-L.19.2).
                                let metal = mapped.map_or(0.0, |(k, _)| k[1]);
                                let lit_rgb = base_rgb.map(|b| b * (1.0 - metal));
                                let shine_rgb = base_rgb.map(|b| 1.0 - metal + metal * b);
                                let mut c: [f32; 3] = core::array::from_fn(|i| {
                                    let shadow = match tone {
                                        Some(t) => t.shadow[i] + (1.0 - t.shadow[i]) * sunlit,
                                        None => 1.0,
                                    };
                                    lit_rgb[i]
                                        * ((sc.sky[i] * up + sc.ground[i] * down) * shadow
                                            + sc.sun[i] * sunlit)
                                });
                                let exponent = m3::GLOSS_EXPONENT.0 + m3::GLOSS_EXPONENT.1 * gloss;
                                if nl > 0.0 {
                                    let shine = dot3(n, hv).max(0.0).powf(exponent);
                                    let shine = match tone {
                                        Some(_) => hard(shine),
                                        None => shine,
                                    };
                                    let spec = gloss * shine * s;
                                    for i in 0..3 {
                                        c[i] += sc.sun[i] * spec * shine_rgb[i];
                                    }
                                }
                                // The point lights (SPEC-H.3.1).
                                // With all four samples on the triangle its
                                // centre is on it, and only the lights that
                                // reach it can light it; with fewer the centre
                                // may lie outside it (SPEC-D.7.2), and every
                                // light is tried.
                                let here = if covered == 4 { reached } else { every };
                                for (k, li) in layer.lights.iter().enumerate() {
                                    if here & (1 << k) != 0 {
                                        lit_by(
                                            &mut c,
                                            li,
                                            pos,
                                            n,
                                            vdir,
                                            lit_rgb,
                                            shine_rgb.map(|k| gloss * k),
                                            exponent,
                                            tone.as_ref(),
                                        );
                                    }
                                }
                                // ABI 1.9: the sun through the back of a
                                // MESH whose image has a SHEER (SPEC-L.27.1).
                                if let Some(amount) = sheer {
                                    let back = (-dot3(n, l)).max(0.0);
                                    if back > 0.0 {
                                        let through = amount * shade_at(-1.0) * back;
                                        for ((ci, sun), b) in c.iter_mut().zip(sc.sun).zip(base_rgb)
                                        {
                                            *ci += through * sun * b;
                                        }
                                    }
                                }
                                // ABI 1.9: the edge in the sun's backlight
                                // of a MESH whose image has a RIM (SPEC-L.11.1).
                                if let Some(rim) = rim {
                                    let r = ((rim.width - dot3(n, vdir).abs()) / rim.width)
                                        .clamp(0.0, 1.0);
                                    let back = (-dot3(vdir, l)).max(0.0);
                                    for (ci, sun) in c.iter_mut().zip(sc.sun) {
                                        *ci += rim.strength * sun * r * r * back;
                                    }
                                }
                                // The sky in what shines (SPEC-H.3.3).
                                if linear {
                                    let nv = dot3(n, vdir);
                                    let r: [f32; 3] =
                                        core::array::from_fn(|i| 2.0 * nv * n[i] - vdir[i]);
                                    let f = 0.04
                                        + (gloss - 0.04).max(0.0) * (1.0 - nv.max(0.0)).powi(5);
                                    for (i, ci) in c.iter_mut().enumerate() {
                                        *ci += shine_rgb[i]
                                            * gloss
                                            * f
                                            * corner
                                            * (sc.sky[i] * (0.5 + 0.5 * r[1])
                                                + sc.ground[i] * (0.5 - 0.5 * r[1]));
                                    }
                                }
                                // ABI 1.9: what the map's blue says glows, in
                                // the point's own colour (SPEC-L.19.1).
                                if let Some((k, glow)) = mapped {
                                    for (ci, b) in c.iter_mut().zip(base_rgb) {
                                        *ci += glow * k[2] * b;
                                    }
                                }
                                // ABI 1.9: a WATER's colour instead (SPEC-L.15.2,
                                // SPEC-L.15.3).
                                match d.water {
                                    Some(wt) => water_colour(wt, pos, vdir, l, s, sc, |n| {
                                        let (img, m) = (mirror_image.as_ref()?, mirror_op?);
                                        // SPEC-L.23.2: its pixel moved by the
                                        // waves, held to the window.
                                        let at = |p: usize, d: f32, side: usize| {
                                            ((p as f32 + 0.5 + m.ripple * scale * d).floor() as i64)
                                                .clamp(0, side as i64 - 1)
                                                as usize
                                        };
                                        Some(img[at(y, n[2], h) * w + at(x, n[0], w)])
                                    }),
                                    None => c,
                                }
                            };
                            let dz = get(&ez);
                            let t = ((dz - sc.fog_start) / (sc.fog_full - sc.fog_start))
                                .clamp(0.0, 1.0)
                                * sc.fog_most;
                            // ABI 1.9: an AIR thins it out above its base
                            // (SPEC-L.13.1).
                            let t = match layer.air {
                                Some(a) => t * (-(pos[1] - a.base).max(0.0) / a.falloff).exp(),
                                None => t,
                            };
                            // The fog shines towards the sun (SPEC-H.3.3).
                            let fog: [f32; 3] = match look {
                                Some(lk) => {
                                    let towards = (-dot3(vdir, l)).max(0.0).powi(8) * lk.haze;
                                    core::array::from_fn(|i| sc.fog[i] + sc.sun[i] * towards)
                                }
                                None => sc.fog,
                            };
                            let additive = d.blend.is_some_and(|b| b.additive);
                            if !additive {
                                for (ci, fog) in c.iter_mut().zip(fog) {
                                    *ci += (fog - *ci) * t;
                                }
                            }
                            match d.blend {
                                None => {
                                    let store = |s: usize, colour: &mut Vec<[u8; 3]>, light: &mut Vec<[f32; 3]>| {
                                    if linear {
                                        light[base + s] = c.map(|v| v.clamp(0.0, LINEAR_MOST));
                                    } else {
                                        colour[base + s] =
                                            c.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                                    }
                                };
                                    for s in 0..4 {
                                        if wins[s] {
                                            // The depth again: `wins` was decided
                                            // before shading, and nothing else
                                            // wrote in between.
                                            let (ox, oy) = SAMPLES[s];
                                            depth[base + s] = zp.at(
                                                x as f64 + f64::from(ox),
                                                y as f64 + f64::from(oy),
                                            );
                                            store(s, &mut colour, &mut light);
                                        }
                                    }
                                }
                                Some(b) => {
                                    // SPEC-H.3.2: laid over the sample, its
                                    // depth left as it is.
                                    // `c` as SPEC-D.7.6 holds it, to 0–1, or
                                    // in linear light to 0–65 504 (H.3.3).
                                    let a = match &vertex_alpha {
                                        Some(va) => get(va) * alpha,
                                        None => b.opacity * alpha,
                                    };
                                    let most = if linear { LINEAR_MOST } else { 1.0 };
                                    let c = c.map(|v| v.clamp(0.0, most));
                                    let over = |k: [f32; 3]| -> [f32; 3] {
                                        core::array::from_fn(|i| {
                                            if additive {
                                                k[i] + c[i] * a * (1.0 - t)
                                            } else {
                                                c[i] * a + k[i] * (1.0 - a)
                                            }
                                        })
                                    };
                                    for s in 0..4 {
                                        if !wins[s] {
                                            continue;
                                        }
                                        if linear {
                                            light[base + s] = over(light[base + s])
                                                .map(|v| v.clamp(0.0, LINEAR_MOST));
                                        } else {
                                            let k = colour[base + s].map(|v| f32::from(v) / 255.0);
                                            colour[base + s] = over(k)
                                                .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        if in_mirror {
            // Each pixel: the sum of the colours of the samples a triangle
            // got over 4, and how many got one over 4 (SPEC-L.23.1).
            mirror_image = Some(
                (0..w * h)
                    .map(|px| {
                        let got: Vec<usize> =
                            (0..4).filter(|&s| depth[px * 4 + s].is_finite()).collect();
                        let sum: [f32; 3] = core::array::from_fn(|c| {
                            got.iter().map(|&s| light[px * 4 + s][c]).sum::<f32>() / 4.0
                        });
                        (sum, got.len() as f32 / 4.0)
                    })
                    .collect(),
            );
            std::mem::swap(&mut light, &mut mirror_samples);
            std::mem::swap(&mut depth, &mut mirror_depths);
        }
    }
    let mut out = vec![255u8; w * h * 4];
    match look {
        None => {
            for (px, o) in out.chunks_exact_mut(4).enumerate() {
                for c in 0..3 {
                    let sum: u16 = (0..4).map(|s| u16::from(colour[px * 4 + s][c])).sum();
                    o[c] = ((sum + 2) / 4) as u8;
                }
            }
        }
        Some(lk) => {
            // SPEC-H.3.3: the pixel is the exposure times the mean of its
            // samples; then the glow and the curve.
            // And in ABI 1.6 the sun's shafts, before the glow (SPEC-I.3.7).
            let sigma = shade.map_or(0.0, |sh| sh.shafts);
            let pixels: Vec<[f32; 3]> = (0..w * h)
                .map(|px| {
                    core::array::from_fn(|c| {
                        let sum: f32 = (0..4).map(|s| light[px * 4 + s][c]).sum();
                        let shaft = shafted
                            .as_ref()
                            .map_or(0.0, |r| lk.exposure * sigma * sc.sun[c] * r[px]);
                        lk.exposure * sum / 4.0 + shaft
                    })
                })
                .collect();
            // And the soft part of a FOCUS, before the glow, which is
            // made of it (SPEC-L.9.2 to SPEC-L.9.4).
            let pixels = match &blurred {
                Some((t, size)) => focused(&pixels, t, *size, w, h),
                None => pixels,
            };
            let glow = (lk.bloom > 0.0).then(|| bloom(&pixels, w, h, lk.bloom_from));
            let q = |px: usize| -> [f32; 3] {
                core::array::from_fn(|c| match &glow {
                    Some(g) => pixels[px][c] + lk.bloom * g[px][c],
                    None => pixels[px][c],
                })
            };
            // The picture's colour and edges (SPEC-I.3.8), or the curve
            // alone.
            match &layer.grade {
                Some(g) => {
                    let done: Vec<[f32; 3]> = (0..w * h)
                        .map(|px| finished(q(px), g, px % w, px / w, w, h))
                        .collect();
                    for (o, rgb) in out
                        .chunks_exact_mut(4)
                        .zip(sharpened(&done, g.sharpen, w, h))
                    {
                        o[..3].copy_from_slice(&rgb);
                    }
                }
                None => {
                    for (px, o) in out.chunks_exact_mut(4).enumerate() {
                        o[..3].copy_from_slice(&q(px).map(tone));
                    }
                }
            }
            if layer.toon.is_some() {
                crate::even::evened(&mut out, w, h);
            }
        }
    }
    if w * h <= KEEP_SAMPLES_UP_TO {
        SAMPLE_BUFFERS.with(|b| *b.borrow_mut() = (colour, depth));
    }
    out
}

/// What point light `li` adds to colour `c` at `pos` with normal `n`,
/// `vdir` towards the eye, `base` the colour lit and `gloss` and
/// `exponent` the highlight's (SPEC-H.3.1).
#[allow(clippy::too_many_arguments)]
fn lit_by(
    c: &mut [f32; 3],
    li: &Light,
    pos: [f32; 3],
    n: [f32; 3],
    vdir: [f32; 3],
    base: [f32; 3],
    gloss: [f32; 3],
    exponent: f32,
    tone: Option<&Toon>,
) {
    let to = [li.at[0] - pos[0], li.at[1] - pos[1], li.at[2] - pos[2]];
    let d = dot3(to, to).sqrt();
    let near = (1.0 - (d / li.reach).powi(4)).max(0.0);
    let weight = near * near / (1.0 + d * d);
    if weight <= 0.0 {
        return;
    }
    let l = norm3(to);
    let nl = dot3(n, l);
    if nl <= 0.0 {
        return;
    }
    let h = norm3([l[0] + vdir[0], l[1] + vdir[1], l[2] + vdir[2]]);
    let shine = dot3(n, h).max(0.0).powf(exponent);
    // ABI 1.9: a light's light in tones and its gloss hard (SPEC-L.7.1).
    let (nl, shine) = match tone {
        Some(t) => (toned(nl, t), hard(shine)),
        None => (nl, shine),
    };
    for i in 0..3 {
        c[i] += li.color[i] * weight * (base[i] * nl + gloss[i] * shine);
    }
}

/// `T(x)` of SPEC-L.7.1: light `x` in 0–1 in `bands` tones, each step
/// `soft · bands` wide in `u`.
pub(crate) fn toned(x: f32, t: &Toon) -> f32 {
    let k = f32::from(t.bands);
    let h = t.soft * k;
    let u = k * x.clamp(0.0, 1.0) + 0.5;
    let j = u.floor();
    let f = u - j;
    let w = if h > 0.0 {
        ((f - 1.0 + h) / h).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((j + w) / k).min(1.0)
}

/// The gloss of a drawing: all where it is at least a half, else none
/// (SPEC-L.7.1).
pub(crate) fn hard(shine: f32) -> f32 {
    if shine >= 0.5 {
        1.0
    } else {
        0.0
    }
}

/// In which order a layer's drawn are drawn, and before which of them its
/// lines are (SPEC-L.7.4): the list's, or with `lines` what is lit first,
/// then the lines, then the unlit, then what is seen through.
pub(crate) fn drawing_order(drawn: &[Drawn], lines: bool) -> (Vec<usize>, usize) {
    let mut order: Vec<usize> = (0..drawn.len()).collect();
    if !lines {
        return (order, usize::MAX);
    }
    let rank = |i: usize| -> u8 {
        let d = &drawn[i];
        if d.water.is_some() || d.blend.is_some() {
            2
        } else {
            u8::from(i32::from(d.mesh.flags) & m3::UNLIT != 0)
        }
    };
    // In the list's order within each.
    order.sort_by_key(|&i| rank(i));
    let lit = order.iter().filter(|&&i| rank(i) == 0).count();
    (order, lit)
}

/// The pixels on a line (SPEC-L.7.3): the edges of the pass before the
/// layer, where the depth jumps or the surface folds, widened to `W`
/// pixels, in two passes, rows then columns. Each is 1 over the depth of
/// the nearest of the edges that make it one (SPEC-L.7.4), and 0 where
/// there is no line.
pub(crate) fn ink_lines(dp: &Depths, t: &Toon, w: usize, h: usize, scale: f32) -> Vec<f32> {
    let cos = if t.crease > 0.0 {
        Some(t.crease.to_radians().cos())
    } else {
        None
    };
    let mut edge = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = y * w + x;
            let z = dp.z[p];
            if !z.is_finite() || dp.unlined[p] {
                continue;
            }
            let np = norm3(dp.n[p]);
            // Each neighbour in the window, and the pixel on the other side.
            let (left, right) = ((x > 0).then(|| p - 1), (x + 1 < w).then(|| p + 1));
            let (over, under) = ((y > 0).then(|| p - w), (y + 1 < h).then(|| p + w));
            let on = [(left, right), (right, left), (over, under), (under, over)]
                .into_iter()
                .any(|(q, o)| {
                    let Some(q) = q else {
                        return false;
                    };
                    let zq = dp.z[q];
                    if !zq.is_finite() {
                        return true;
                    }
                    // Along a plane 1/z is straight in the window: where the
                    // surface through `o` and here goes on to is no edge.
                    // With no `o` in the window none is seen; without a
                    // surface there this is an edge already.
                    let e = o.map_or(0.0, |o| (1.0 / z).min(2.0 / z - 1.0 / dp.z[o]));
                    zq * e > 1.0 + t.edge
                        || cos.is_some_and(|c| {
                            zq >= z * (1.0 - t.edge) && dot3(np, norm3(dp.n[q])) < c
                        })
                });
            if on {
                edge[p] = 1.0 / z;
            }
        }
    }
    let width = ((t.ink * scale + 0.5).floor() as usize).max(1);
    let (a, b) = ((width - 1) / 2, width / 2);
    // Rows: (x, y) when an edge (x', y) has x − b ≤ x' ≤ x + a.
    let mut rows = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let from = x.saturating_sub(b);
            let to = (x + a).min(w - 1);
            rows[y * w + x] = (from..=to).fold(0.0, |a, xx| a.max(edge[y * w + xx]));
        }
    }
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let from = y.saturating_sub(b);
            let to = (y + a).min(h - 1);
            out[y * w + x] = (from..=to).fold(0.0, |a, yy| a.max(rows[yy * w + x]));
        }
    }
    out
}

/// The glow of `pixels` (SPEC-H.3.4): the light above `from`, made five
/// times smaller, each size blurred, and their mean read back at every
/// pixel.
pub(crate) fn bloom(pixels: &[[f32; 3]], w: usize, h: usize, from: f32) -> Vec<[f32; 3]> {
    let mut level: Vec<[f32; 3]> = pixels
        .iter()
        .map(|p| p.map(|v| (v - from).max(0.0)))
        .collect();
    let (mut lw, mut lh) = (w, h);
    let mut sizes: Vec<(Vec<[f32; 3]>, usize, usize)> = Vec::new();
    for _ in 0..m3::BLOOM_LEVELS {
        let (nw, nh) = (lw.div_ceil(2), lh.div_ceil(2));
        let at = |x: usize, y: usize| level[y.min(lh - 1) * lw + x.min(lw - 1)];
        let smaller: Vec<[f32; 3]> = (0..nw * nh)
            .map(|i| {
                let (x, y) = (i % nw, i / nw);
                let (a, b, c, d) = (
                    at(2 * x, 2 * y),
                    at(2 * x + 1, 2 * y),
                    at(2 * x, 2 * y + 1),
                    at(2 * x + 1, 2 * y + 1),
                );
                core::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) / 4.0)
            })
            .collect();
        level = smaller;
        lw = nw;
        lh = nh;
        sizes.push((blur(&level, lw, lh), lw, lh));
    }
    let mut out = vec![[0.0f32; 3]; w * h];
    for (k, (img, lw, lh)) in sizes.iter().enumerate() {
        let scale = (1u32 << (k + 1)) as f32;
        for y in 0..h {
            let fy = ((y as f32 + 0.5) / scale - 0.5).clamp(0.0, (*lh - 1) as f32);
            let y0 = fy.floor() as usize;
            let (y1, ay) = ((y0 + 1).min(lh - 1), fy - y0 as f32);
            for x in 0..w {
                let fx = ((x as f32 + 0.5) / scale - 0.5).clamp(0.0, (*lw - 1) as f32);
                let x0 = fx.floor() as usize;
                let (x1, ax) = ((x0 + 1).min(lw - 1), fx - x0 as f32);
                let p = |xx: usize, yy: usize| img[yy * lw + xx];
                let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
                let o = &mut out[y * w + x];
                for i in 0..3 {
                    let top = a[i] + (b[i] - a[i]) * ax;
                    let bottom = c[i] + (d[i] - c[i]) * ax;
                    o[i] += (top + (bottom - top) * ay) / m3::BLOOM_LEVELS as f32;
                }
            }
        }
    }
    out
}

/// One size of the glow blurred with (1, 4, 6, 4, 1) / 16 along its rows
/// and then its columns, an index outside replaced by the nearest
/// (SPEC-H.3.4).
fn blur<const N: usize>(img: &[[f32; N]], w: usize, h: usize) -> Vec<[f32; N]> {
    let taps = m3::BLOOM_TAPS.map(|t| t as f32 / 16.0);
    let pass = |src: &[[f32; N]], along_x: bool| -> Vec<[f32; N]> {
        (0..w * h)
            .map(|i| {
                let (x, y) = ((i % w) as i64, (i / w) as i64);
                let mut o = [0.0f32; N];
                for (k, t) in taps.iter().enumerate() {
                    let off = k as i64 - 2;
                    let (xx, yy) = if along_x {
                        ((x + off).clamp(0, w as i64 - 1), y)
                    } else {
                        (x, (y + off).clamp(0, h as i64 - 1))
                    };
                    let p = src[(yy as usize) * w + xx as usize];
                    for c in 0..N {
                        o[c] += p[c] * t;
                    }
                }
                o
            })
            .collect()
    };
    let rows = pass(img, true);
    pass(&rows, false)
}

/// SPEC-L.15.2: how far a wave has gone at `time`, as an angle within one
/// turn. Taken in `f64`: in a graphics card's `f32` a time or a speed a
/// page may give, some million of them, leaves nothing of the angle.
pub(crate) fn wave_phase(length: f32, speed: f32, time: f32) -> f32 {
    let turns = f64::from(speed) * f64::from(time) / f64::from(length);
    ((turns - turns.floor()) * core::f64::consts::TAU) as f32
}

/// SPEC-L.15.2: the waves' normal at `p` in the world, up being `y`.
pub(crate) fn wave_normal(wt: &Water, p: [f32; 3]) -> [f32; 3] {
    let mut g = [0.0f32; 2];
    for &[angle, length, height, speed] in &wt.waves {
        if height > 0.0 {
            let k = 2.0 * core::f32::consts::PI / length;
            let d = [angle.cos(), angle.sin()];
            let theta = k * (d[0] * p[0] + d[1] * p[2]) - wave_phase(length, speed, wt.time);
            let a = height * k * theta.cos();
            g[0] += a * d[0];
            g[1] += a * d[1];
        }
    }
    norm3([-g[0], 1.0, -g[1]])
}

/// SPEC-L.15.3: a WATER's colour at `p`, seen along `v` (towards the eye),
/// with the sun towards `l` and its factor `s` there.
pub(crate) fn water_colour(
    wt: &Water,
    p: [f32; 3],
    v: [f32; 3],
    l: [f32; 3],
    s: f32,
    sc: &Scene,
    seen: impl Fn([f32; 3]) -> Option<([f32; 3], f32)>,
) -> [f32; 3] {
    let n = wave_normal(wt, p);
    // SPEC-L.23.2: with a MIRROR, what it shows where the waves point,
    // over the sky where it shows nothing.
    let mirrored = seen(n);
    let nv = dot3(n, v);
    let r: [f32; 3] = core::array::from_fn(|i| 2.0 * nv * n[i] - v[i]);
    let f = 0.02 + 0.98 * (1.0 - nv.max(0.0)).powi(5);
    let glint = 8.0 * s * dot3(r, l).max(0.0).powi(256);
    let high = l[1].max(0.0);
    core::array::from_fn(|i| {
        let sky = sc.sky[i] * (0.5 + 0.5 * r[1]) + sc.ground[i] * (0.5 - 0.5 * r[1]);
        let mirror = match mirrored {
            Some((p, a)) => p[i] + (1.0 - a) * sky,
            None => sky,
        };
        let body = wt.colour[i] * (0.5 * (sc.sky[i] + sc.ground[i]) + sc.sun[i] * s * high);
        body * (1.0 - f) + f * mirror + sc.sun[i] * glint
    })
}

/// SPEC-L.9.1: how soft each pixel is, `blur · clamp((|d − distance| −
/// sharp) / range, 0, 1)`, with `d` the pass's depth where the pixel has
/// a surface and the scene's `far` where it has none.
pub(crate) fn softness(dp: &Depths, f: &Focus, far: f32) -> Vec<f32> {
    dp.z.iter()
        .map(|&z| {
            let d = if z.is_finite() { z } else { far };
            f.blur * (((d - f.distance).abs() - f.sharp) / f.range).clamp(0.0, 1.0)
        })
        .collect()
}

/// SPEC-L.9.2, SPEC-L.9.3: the pixels made soft by `t`: each pixel's
/// colour times `t` and `t` itself halved `size` times as the glow's sizes
/// are, the last blurred as they are, read bilinearly, and the pixel moved
/// by `t` towards the colour over the weight, where the weight is over 0.
pub(crate) fn focused(
    pixels: &[[f32; 3]],
    t: &[f32],
    size: u8,
    w: usize,
    h: usize,
) -> Vec<[f32; 3]> {
    let mut level: Vec<[f32; 4]> = pixels
        .iter()
        .zip(t)
        .map(|(p, &t)| [t * p[0], t * p[1], t * p[2], t])
        .collect();
    let (mut lw, mut lh) = (w, h);
    for _ in 0..size {
        let (nw, nh) = (lw.div_ceil(2), lh.div_ceil(2));
        let at = |x: usize, y: usize| level[y.min(lh - 1) * lw + x.min(lw - 1)];
        level = (0..nw * nh)
            .map(|i| {
                let (x, y) = (i % nw, i / nw);
                let (a, b, c, d) = (
                    at(2 * x, 2 * y),
                    at(2 * x + 1, 2 * y),
                    at(2 * x, 2 * y + 1),
                    at(2 * x + 1, 2 * y + 1),
                );
                core::array::from_fn(|k| (a[k] + b[k] + c[k] + d[k]) / 4.0)
            })
            .collect();
        lw = nw;
        lh = nh;
    }
    let level = blur(&level, lw, lh);
    let scale = (1u32 << size) as f32;
    let mut out = Vec::with_capacity(w * h);
    for y in 0..h {
        let fy = ((y as f32 + 0.5) / scale - 0.5).clamp(0.0, (lh - 1) as f32);
        let y0 = fy.floor() as usize;
        let (y1, ay) = ((y0 + 1).min(lh - 1), fy - y0 as f32);
        for x in 0..w {
            let fx = ((x as f32 + 0.5) / scale - 0.5).clamp(0.0, (lw - 1) as f32);
            let x0 = fx.floor() as usize;
            let (x1, ax) = ((x0 + 1).min(lw - 1), fx - x0 as f32);
            let p = |xx: usize, yy: usize| level[yy * lw + xx];
            let (a, b, c, d) = (p(x0, y0), p(x1, y0), p(x0, y1), p(x1, y1));
            let read: [f32; 4] = core::array::from_fn(|i| {
                let top = a[i] + (b[i] - a[i]) * ax;
                let bottom = c[i] + (d[i] - c[i]) * ax;
                top + (bottom - top) * ay
            });
            let (px, k) = (pixels[y * w + x], t[y * w + x]);
            out.push(if read[3] > 0.0 {
                core::array::from_fn(|i| px[i] + k * (read[i] / read[3] - px[i]))
            } else {
                px
            });
        }
    }
    out
}

// ---- ABI 1.6 (SPEC appendix I) ----

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `R · v` for `view = [R | t]`: a direction of the world in the eye.
fn to_eye_dir(view: &[f32; 12], v: [f32; 3]) -> [f32; 3] {
    core::array::from_fn(|r| view[4 * r] * v[0] + view[4 * r + 1] * v[1] + view[4 * r + 2] * v[2])
}

/// The point in the eye of pixel `(x, y)`'s centre at depth `z`
/// (SPEC-I.3.1).
fn eye_point(sc: &Scene, scale: f32, x: usize, y: usize, z: f32) -> [f32; 3] {
    let px = (x as f32 + 0.5) / scale;
    let py = (y as f32 + 0.5) / scale;
    [
        (px - sc.centre[0]) * z / sc.focal,
        (sc.centre[1] - py) * z / sc.focal,
        z,
    ]
}

/// What the pass before the layer keeps of each pixel (SPEC-I.3.1): the
/// depth `e.z` of its surface, infinite for none, and the surface's normal
/// in the eye, turned towards it.
pub(crate) struct Depths {
    pub(crate) z: Vec<f32>,
    pub(crate) n: Vec<[f32; 3]>,
    /// The surface is a `MANY`'s without lines (SPEC-L.17.2).
    pub(crate) unlined: Vec<bool>,
}

impl Depths {
    /// The pass: every lit `MESH` of `drawn`, one sample at each pixel's
    /// centre, the nearest by the depth of SPEC-D.7.2 and the first of
    /// equals, with the holes of `cuts`' `CUT` (SPEC-L.21.2).
    pub(crate) fn draw(
        drawn: &[Drawn],
        sc: &Scene,
        w: usize,
        h: usize,
        scale: f32,
        cuts: Option<&Layer>,
    ) -> Self {
        let mut z = vec![f32::INFINITY; w * h];
        let mut n = vec![[0.0f32; 3]; w * h];
        let mut unlined = vec![false; w * h];
        let mut gl = vec![f32::INFINITY; w * h];
        let v = &sc.view;
        let (near, far) = (sc.near, sc.far);
        let za = (far + near) / (far - near);
        let zb = -2.0 * far * near / (far - near);
        for d in drawn {
            if d.blend.is_some() || i32::from(d.mesh.flags) & m3::UNLIT != 0 {
                continue;
            }
            let (mesh, model) = (d.mesh, &d.model);
            let cut = cuts.and_then(|l| l.cut_for(d));
            let without = d.unlined();
            let nm = normal_matrix(&mesh.matrix);
            let verts: Vec<Vtx> = (0..model.positions.len())
                .map(|i| {
                    let world = apply(&mesh.matrix, model.positions[i]);
                    let nn = model.normals[i];
                    Vtx {
                        eye: apply(v, world),
                        world,
                        normal: core::array::from_fn(|r| {
                            nm[r][0] * nn[0] + nm[r][1] * nn[1] + nm[r][2] * nn[2]
                        }),
                        uv: model.uvs[i],
                        color: [0.0; 3],
                        alpha: 1.0,
                    }
                })
                .collect();
            for t in model.indices.chunks_exact(3) {
                let poly = vec![
                    verts[t[0] as usize],
                    verts[t[1] as usize],
                    verts[t[2] as usize],
                ];
                let poly = clip(poly, |v| v.eye[2], near, far, lerp_vtx);
                for k in 1..poly.len().saturating_sub(1) {
                    let tri = [poly[0], poly[k], poly[k + 1]];
                    let win: [[f64; 2]; 3] = tri.map(|p| to_window(sc, scale, p.eye));
                    let Some(edges) = Edges::new(win) else {
                        continue;
                    };
                    let (x0, x1, y0, y1) = bounds(&win, w, h);
                    if x0 >= x1 || y0 >= y1 {
                        continue;
                    }
                    let inv_w = tri.map(|p| 1.0 / p.eye[2]);
                    let zp = Plane::new(&win, tri.map(|p| (za * p.eye[2] + zb) / p.eye[2]));
                    let wp = Plane::new(&win, inv_w);
                    let over = |f: &dyn Fn(&Vtx) -> f32| {
                        Plane::new(
                            &win,
                            [
                                f(&tri[0]) * inv_w[0],
                                f(&tri[1]) * inv_w[1],
                                f(&tri[2]) * inv_w[2],
                            ],
                        )
                    };
                    let normal: [Plane; 3] = core::array::from_fn(|i| over(&|p| p.normal[i]));
                    let ez = over(&|p| p.eye[2]);
                    let uv: Option<[Plane; 2]> =
                        cut.map(|_| core::array::from_fn(|i| over(&|p| p.uv[i])));
                    for y in y0..y1 {
                        for x in x0..x1 {
                            let (cx, cy) = (x as f64 + 0.5, y as f64 + 0.5);
                            if !edges.covers(cx, cy) {
                                continue;
                            }
                            let depth = zp.at(cx, cy);
                            let px = y * w + x;
                            if depth >= gl[px] {
                                continue;
                            }
                            let iw = wp.at(cx, cy);
                            let get = |p: &Plane| p.at(cx, cy) / iw;
                            // SPEC-L.21.2: the alpha read as SPEC-D.7.3
                            // reads the image, without `sharp`.
                            if let (Some((tex, holes)), Some([pu, pv])) = (cut, &uv) {
                                let side = tex.side(0) as f32;
                                let deriv = |p: &Plane, dx: bool| {
                                    let (pa, wa) = if dx { (p.a, wp.a) } else { (p.b, wp.b) };
                                    (pa * iw - p.at(cx, cy) * wa) / (iw * iw)
                                };
                                let (dux, duy) = (deriv(pu, true) * side, deriv(pu, false) * side);
                                let (dvx, dvy) = (deriv(pv, true) * side, deriv(pv, false) * side);
                                let rho = (dux * dux + dvx * dvx)
                                    .sqrt()
                                    .max((duy * duy + dvy * dvy).sqrt());
                                let lambda = rho.log2();
                                let alpha = tex.sample4(get(pu), get(pv), lambda, false)[3];
                                if alpha < tex.edge(&holes, lambda) {
                                    continue;
                                }
                            }
                            gl[px] = depth;
                            let zz = get(&ez);
                            let nw = norm3(core::array::from_fn(|i| get(&normal[i])));
                            let mut ne = norm3(to_eye_dir(v, nw));
                            if dot3(ne, eye_point(sc, scale, x, y, zz)) > 0.0 {
                                ne = ne.map(|c| -c);
                            }
                            z[px] = zz;
                            n[px] = ne;
                            unlined[px] = without;
                        }
                    }
                }
            }
        }
        Depths { z, n, unlined }
    }
}

/// The direction towards the sun in the eye, normalized (SPEC-I.3.7).
pub(crate) fn sun_in_eye(sc: &Scene) -> [f32; 3] {
    norm3(to_eye_dir(&sc.view, sc.sun_dir))
}

/// The shadow in corners of every pixel, smoothed (SPEC-I.3.2,
/// SPEC-I.3.3): 1 where nothing darkens it.
pub(crate) fn occlusion(
    d: &Depths,
    sc: &Scene,
    w: usize,
    h: usize,
    scale: f32,
    radius: f32,
    strength: f32,
) -> Vec<f32> {
    // The 16 points round a pixel, in the frame of its normal.
    let kernel: [[f32; 3]; 16] = core::array::from_fn(|i| {
        let q = (i as f32 + 0.5) / 16.0;
        let a = 2.399_963 * i as f32;
        let k = (((5 * i) % 16) as f32 + 0.5) / 16.0;
        let l = 0.1 + 0.9 * k * k;
        [
            q.sqrt() * a.cos() * l,
            q.sqrt() * a.sin() * l,
            (1.0 - q).sqrt() * l,
        ]
    });
    let turns: [(f32, f32); 16] = core::array::from_fn(|r| {
        let phi = core::f32::consts::TAU * r as f32 / 16.0;
        (phi.cos(), phi.sin())
    });
    let mut raw = vec![1.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let px = y * w + x;
            let z = d.z[px];
            if !z.is_finite() {
                continue;
            }
            let p = eye_point(sc, scale, x, y, z);
            let nn = d.n[px];
            // Near the eye in its own scale (SPEC-I.3.2).
            let radius = radius.min(z / 4.0);
            let axis = if nn[1].abs() < 0.9 {
                [0.0, 1.0, 0.0]
            } else {
                [1.0, 0.0, 0.0]
            };
            let t = norm3(cross3(axis, nn));
            let b = cross3(nn, t);
            let r = usize::from(m3::AO_TURNS[4 * (y % 4) + (x % 4)]);
            let (c, sn) = turns[r];
            let t2: [f32; 3] = core::array::from_fn(|i| t[i] * c + b[i] * sn);
            let b2 = cross3(nn, t2);
            let mut hidden = 0u32;
            for k in &kernel {
                let at: [f32; 3] = core::array::from_fn(|i| {
                    p[i] + radius * (k[0] * t2[i] + k[1] * b2[i] + k[2] * nn[i])
                });
                if at[2] < sc.near {
                    continue;
                }
                let sx = scale * (sc.centre[0] + sc.focal * at[0] / at[2]);
                let sy = scale * (sc.centre[1] - sc.focal * at[1] / at[2]);
                if !(sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < h as f32) {
                    continue;
                }
                let zz = d.z[sy.floor() as usize * w + sx.floor() as usize];
                if zz.is_finite() && at[2] - zz > radius / 50.0 && z - zz < radius {
                    hidden += 1;
                }
            }
            raw[px] = 1.0 - strength * hidden as f32 / 16.0;
        }
    }
    smooth(&raw, &d.z, w, h)
}

/// The shadow in corners `raw` smoothed over 4 x 4 pixels of about the
/// same depth `z` (SPEC-I.3.3); 1 where there is no surface.
pub(crate) fn smooth(raw: &[f32], depth: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![1.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let px = y * w + x;
            let z = depth[px];
            if !z.is_finite() {
                continue;
            }
            let (mut sum, mut count) = (0.0f32, 0u32);
            for j in -1i64..=2 {
                for i in -1i64..=2 {
                    let (xx, yy) = (x as i64 + i, y as i64 + j);
                    if xx < 0 || yy < 0 || xx >= w as i64 || yy >= h as i64 {
                        continue;
                    }
                    let q = yy as usize * w + xx as usize;
                    let zz = depth[q];
                    if zz.is_finite() && (zz - z).abs() <= z / 16.0 {
                        sum += raw[q];
                        count += 1;
                    }
                }
            }
            out[px] = sum / count.max(1) as f32;
        }
    }
    out
}

/// The sun's shafts of every pixel, before the exposure, `σ` and the sun's
/// colour (SPEC-I.3.7): `None` when the sun is not in front of the eye.
pub(crate) fn shafts(d: &Depths, sc: &Scene, w: usize, h: usize, scale: f32) -> Option<Vec<f32>> {
    let l = sun_in_eye(sc);
    if l[2] <= 0.0 {
        return None;
    }
    let q = [
        scale * (sc.centre[0] + sc.focal * l[0] / l[2]),
        scale * (sc.centre[1] - sc.focal * l[1] / l[2]),
    ];
    let mask: Vec<f32> = (0..w * h)
        .map(|px| {
            if d.z[px].is_finite() {
                return 0.0;
            }
            let (x, y) = (px % w, px / w);
            let v = norm3([
                ((x as f32 + 0.5) / scale - sc.centre[0]) / sc.focal,
                (sc.centre[1] - (y as f32 + 0.5) / scale) / sc.focal,
                1.0,
            ]);
            dot3(v, l).max(0.0).powi(128)
        })
        .collect();
    let weights: [f32; 32] = core::array::from_fn(|i| 0.96f32.powi(i as i32));
    let mut out = vec![0.0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let mut sum = 0.0;
            for (i, wt) in weights.iter().enumerate() {
                let t = i as f32 / 40.0;
                let (sx, sy) = (cx + (q[0] - cx) * t, cy + (q[1] - cy) * t);
                if sx >= 0.0 && sy >= 0.0 && sx < w as f32 && sy < h as f32 {
                    sum += wt * mask[sy.floor() as usize * w + sx.floor() as usize];
                }
            }
            out[y * w + x] = sum / 32.0;
        }
    }
    Some(out)
}

/// An image read at up to `most` points along the way it is drawn out
/// (SPEC-I.3.5): `dx` and `dy` are the derivatives of `(u, v)` along the
/// window's x and y, `side` the image's, and `read` reads it once at a
/// point and a level of detail, which is returned with the colour.
fn read_sharp<const N: usize>(
    u: f32,
    v: f32,
    dx: [f32; 2],
    dy: [f32; 2],
    side: f32,
    most: u8,
    read: impl Fn(f32, f32, f32) -> [f32; N],
) -> ([f32; N], f32) {
    let rx = (dx[0] * dx[0] + dx[1] * dx[1]).sqrt() * side;
    let ry = (dy[0] * dy[0] + dy[1] * dy[1]).sqrt() * side;
    let (big, small) = (rx.max(ry), rx.min(ry));
    let k = if big <= 0.0 {
        1
    } else if small <= 0.0 {
        u32::from(most)
    } else {
        ((big / small).ceil() as u32).clamp(1, u32::from(most))
    };
    let lambda = (big / k as f32).log2();
    let along = if rx >= ry { dx } else { dy };
    let mut sum = [0.0f32; N];
    for j in 0..k {
        let f = (j as f32 + 0.5) / k as f32 - 0.5;
        let c = read(u + f * along[0], v + f * along[1], lambda);
        for (s, c) in sum.iter_mut().zip(c) {
            *s += c;
        }
    }
    (sum.map(|s| s / k as f32), lambda)
}

impl Texels<'_> {
    /// The height, the alpha as a number, bilinear in size `level`
    /// (SPEC-I.3.6).
    fn height(&self, level: usize, u: f32, v: f32) -> f32 {
        let ([a, b, c, d], ax, ay) = self.quad(level, u, v, |t| f32::from(t[3]) / 255.0);
        let top = a + (b - a) * ax;
        let bottom = c + (d - c) * ax;
        top + (bottom - top) * ay
    }

    /// How the height rises along `u` and `v`, at level of detail
    /// `lambda` (SPEC-I.3.6).
    fn slope(&self, u: f32, v: f32, lambda: f32) -> [f32; 2] {
        self.trilinear(lambda, |l| {
            let side = self.side(l) as f32;
            let step = 1.0 / side;
            [
                (self.height(l, u + step, v) - self.height(l, u - step, v)) * side / 2.0,
                (self.height(l, u, v + step) - self.height(l, u, v - step)) * side / 2.0,
            ]
        })
    }
}

/// The normal `n` of a surface with relief `depth` deep (SPEC-I.3.6):
/// `slope` is how its height rises along `u` and `v`, `px` and `py` the
/// derivatives of its point in the world along the window's x and y, and
/// `du` and `dv` those of `u` and `v` (each along x, then y).
fn relief_normal(
    n: [f32; 3],
    depth: f32,
    slope: [f32; 2],
    px: [f32; 3],
    py: [f32; 3],
    du: [f32; 2],
    dv: [f32; 2],
) -> [f32; 3] {
    let r1 = cross3(py, n);
    let r2 = cross3(n, px);
    let det = dot3(px, r1);
    if det == 0.0 || !det.is_finite() {
        return n;
    }
    let gu: [f32; 3] = core::array::from_fn(|i| (du[0] * r1[i] + du[1] * r2[i]) / det);
    let gv: [f32; 3] = core::array::from_fn(|i| (dv[0] * r1[i] + dv[1] * r2[i]) / det);
    norm3(core::array::from_fn(|i| {
        n[i] - depth * (slope[0] * gu[i] + slope[1] * gv[i])
    }))
}

/// The share of the `(2k + 1)²` texels round the point's own that are lit,
/// weighed by `(k + 1 − |i|)·(k + 1 − |j|)` (SPEC-I.3.4).
fn soft_lit(map: &[f32], s: [f32; 3], margin: f32, k: i64) -> f32 {
    if !(0.0..=1.0).contains(&s[0]) || !(0.0..=1.0).contains(&s[1]) || !(0.0..=1.0).contains(&s[2])
    {
        return 1.0;
    }
    let side = SHADOW as i64;
    let (x, y) = (
        (s[0] * SHADOW as f32).floor() as i64,
        (s[1] * SHADOW as f32).floor() as i64,
    );
    let (mut lit, mut all) = (0i64, 0i64);
    for dy in -k..=k {
        for dx in -k..=k {
            let weight = (k + 1 - dx.abs()) * (k + 1 - dy.abs());
            all += weight;
            let (qx, qy) = ((x + dx).clamp(0, side - 1), (y + dy).clamp(0, side - 1));
            if s[2] - margin <= map[(qy * side + qx) as usize] {
                lit += weight;
            }
        }
    }
    lit as f32 / all as f32
}

/// The tone curve's `y` (SPEC-H.3.5), before it is sRGB.
fn curve(x: f32) -> f32 {
    let x = x.max(0.0);
    (x * (2.51 * x + 0.03) / (x * (2.43 * x + 0.59) + 0.14)).clamp(0.0, 1.0)
}

/// `y` as sRGB (SPEC-H.3.5).
fn encode(y: f32) -> f32 {
    if y <= 0.003_130_8 {
        12.92 * y
    } else {
        1.055 * y.powf(1.0 / 2.4) - 0.055
    }
}

/// A pixel of `q` with its colour finished by `g` (SPEC-I.3.8), before it
/// is sharpened, held to 0–1 and rounded: `(x, y)` in a window of
/// `w` x `h`.
pub(crate) fn finished(q: [f32; 3], g: &Grade, x: usize, y: usize, w: usize, h: usize) -> [f32; 3] {
    let mut c = q.map(curve);
    c[0] *= 1.0 + 0.1 * g.warmth;
    c[2] *= 1.0 - 0.1 * g.warmth;
    let lum = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
    let (dx, dy) = (x as f32 + 0.5 - hw, y as f32 + 0.5 - hh);
    let corner = 1.0 - g.vignette * (dx * dx + dy * dy) / (hw * hw + hh * hh);
    c.map(|v| {
        let v = (lum + g.saturation * (v - lum)).clamp(0.0, 1.0);
        (0.5 + g.contrast * (encode(v) - 0.5)) * corner
    })
}

/// The picture of the finished pixels `s` sharpened by `sharpen`, each
/// against the mean of the four next to it (a neighbour outside the
/// window is the nearest pixel in it), held to 0–1 and rounded
/// (SPEC-I.3.8).
pub(crate) fn sharpened(s: &[[f32; 3]], sharpen: f32, w: usize, h: usize) -> Vec<[u8; 3]> {
    let at = |x: i64, y: i64| {
        s[(y.clamp(0, h as i64 - 1) as usize) * w + x.clamp(0, w as i64 - 1) as usize]
    };
    (0..w * h)
        .map(|px| {
            let (x, y) = ((px % w) as i64, (px / w) as i64);
            let (l, r, u, d) = (at(x - 1, y), at(x + 1, y), at(x, y - 1), at(x, y + 1));
            core::array::from_fn(|c| {
                let me = s[px][c];
                let v = me + sharpen * (me - (l[c] + r[c] + u[c] + d[c]) / 4.0);
                (v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8
            })
        })
        .collect()
}

/// One pixel of `q` finished by `g` without sharpening (SPEC-I.3.8).
#[cfg(test)]
pub(crate) fn graded(q: [f32; 3], g: &Grade, x: usize, y: usize, w: usize, h: usize) -> [u8; 3] {
    finished(q, g, x, y, w, h).map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5).floor() as u8)
}

/// The curve (SPEC-H.3.5): a channel of linear light to its 8-bit sRGB
/// byte.
pub(crate) fn tone(x: f32) -> u8 {
    (encode(curve(x)) * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8
}

/// The largest window, in pixels, whose sample buffers [`draw`] keeps for
/// the next frame: 1920 x 1200, 64 MB on the thread. A larger one has
/// them made every frame and let go after it, so that one frame of a 4K
/// window does not leave 230 MB on a thread that may never draw a layer
/// again (granskning 0037, fynd 3).
pub(crate) const KEEP_SAMPLES_UP_TO: usize = 1920 * 1200;

thread_local! {
    /// [`draw`]'s buffers of the samples, kept for the next frame on this
    /// thread, up to [`KEEP_SAMPLES_UP_TO`].
    static SAMPLE_BUFFERS: std::cell::RefCell<(Vec<[u8; 3]>, Vec<f32>)> =
        const { std::cell::RefCell::new((Vec::new(), Vec::new())) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Model, TextEngine};

    /// The charge's box of a point, worked out on integers, is
    /// [`bounds`]'s: at integers and halves, just off them, far out on
    /// both sides and at the window's edges.
    #[test]
    fn spec_9_3_3_a_points_box_is_the_bounds_of_it() {
        let mut values = vec![
            0.0,
            -0.0,
            0.5,
            -0.5,
            1e-300,
            -1e-300,
            4_095.999_999_999,
            4_096.0,
            4_096.000_000_001,
            1e12,
            -1e12,
            1e19,
            -1e19,
            1e300,
            -1e300,
        ];
        let mut x = 0.123_456_789f64;
        for _ in 0..2000 {
            x = (x * 7919.0 + 0.618_033_988_7).fract();
            values.push((x - 0.5) * 3000.0);
            values.push(((x - 0.5) * 3000.0).round());
            values.push(((x - 0.5) * 3000.0).round() + f64::EPSILON * 1024.0);
        }
        for &a in &values {
            for &b in values.iter().step_by(37) {
                for (w, h) in [(1280, 800), (SHADOW, SHADOW), (1, 1)] {
                    let (x0, x1, y0, y1) = bounds(&[[a, b]], w, h);
                    assert_eq!(
                        point_bounds([a, b], w, h),
                        [x0 as u32, x1 as u32, y0 as u32, y1 as u32],
                        "{a} {b} in {w} x {h}"
                    );
                }
            }
        }
    }
    use vy_dl::DisplayList;

    /// A quad of two triangles from four corners, one colour, normal `n`.
    fn quad(corners: [[f32; 3]; 4], n: [f32; 3], rgb: [u8; 3]) -> Model {
        Model {
            positions: corners.to_vec(),
            normals: vec![n; 4],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![rgb; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            len: 8 + 4 * 36 + 12,
            skin: None,
        }
    }

    /// An eye at the origin looking along +z, 32 x 32 pixels, focal 32:
    /// the window spans x and y from -0.5 to 0.5 at distance 1. Grey sky
    /// and ground, a white sun from behind the eye, no fog.
    fn scene() -> Scene {
        Scene {
            view: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            focal: 32.0,
            centre: [16.0, 16.0],
            near: 0.5,
            far: 100.0,
            sun_dir: [0.0, 0.0, -1.0],
            sun: [0.5, 0.5, 0.5],
            sky: [0.25, 0.25, 0.25],
            ground: [0.25, 0.25, 0.25],
            fog: [0.0, 0.0, 1.0],
            fog_start: 50.0,
            fog_full: 60.0,
            fog_most: 0.0,
            shadow_centre: [0.0, 0.0, 5.0],
            shadow_radius: 10.0,
            shadow_reach: 20.0,
            clear: [0.0, 0.0, 0.0],
        }
    }

    fn mesh(model: u32, flags: i32) -> Mesh {
        Mesh {
            model,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            flags: flags as u8,
        }
    }

    /// The reference's picture of `scene` with `models` drawn by `meshes`,
    /// then `after` (2D ops) on top.
    fn draw_list(
        scene: &Scene,
        models: Vec<Model>,
        meshes: &[Mesh],
        after: impl Fn(&mut DisplayList),
    ) -> RgbaImage {
        let mut images = ImageCache::empty(0);
        for m in models {
            images.models.add(m).unwrap();
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(scene).unwrap();
        for m in meshes {
            dl.mesh(m, 2, 4).unwrap();
        }
        after(&mut dl);
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
    }

    /// A wall facing the eye at distance `z`, covering the window.
    fn wall(z: f32, rgb: [u8; 3]) -> Model {
        quad(
            [
                [-9.0, -9.0, z],
                [9.0, -9.0, z],
                [9.0, 9.0, z],
                [-9.0, 9.0, z],
            ],
            [0.0, 0.0, -1.0],
            rgb,
        )
    }

    /// SPEC-D.7.4: a white wall facing a sun behind the eye is lit by sky
    /// and ground half each and the sun fully: 0.25 + 0.5 = 0.75; unlit,
    /// it is its own colour.
    #[test]
    fn spec_d_7_4_light_is_the_rule() {
        let lit = draw_list(
            &scene(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::RECEIVES)],
            |_| {},
        );
        assert_eq!(lit.pixel(16, 16), Some([191, 191, 191, 255]));
        let unlit = draw_list(
            &scene(),
            vec![wall(5.0, [200, 100, 50])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(unlit.pixel(3, 29), Some([200, 100, 50, 255]));
        // Glossy, the sun's highlight adds where the half vector meets the
        // normal: at the window's middle n·h = 1 and it adds sun · gloss.
        let mut glossy = mesh(1, 0);
        glossy.gloss = 0.5;
        let g = draw_list(&scene(), vec![wall(5.0, [128; 3])], &[glossy], |_| {});
        // At the centre of pixel (16, 16) the wall is at (1/64, -1/64) · 5:
        // n·h is a little under 1, to the power 8 + 60.
        let p = [5.0 / 64.0, -5.0 / 64.0, 5.0f64];
        let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt();
        let v = p.map(|c| -c / len);
        let hl = (v[0] * v[0] + v[1] * v[1] + (v[2] - 1.0) * (v[2] - 1.0)).sqrt();
        let nh = -(v[2] - 1.0) / hl;
        let want = (128.0 / 255.0 * 0.75 + 0.5 * 0.5 * nh.powi(68)) * 255.0;
        assert_eq!(want.round(), 159.0, "{want}");
        let got = f64::from(g.pixel(16, 16).unwrap()[0]);
        assert!((got - want).abs() <= 0.5 + 1e-3, "{got} {want}");
    }

    /// SPEC-D.7.6: the fog by distance along the line of sight.
    #[test]
    fn spec_d_7_6_fog_by_distance() {
        let mut sc = scene();
        sc.fog_start = 0.0;
        sc.fog_full = 10.0;
        sc.fog_most = 0.5;
        let img = draw_list(
            &sc,
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        // t = 5/10 · 0.5 = 0.25 of blue over white: (0.75, 0.75, 1).
        assert_eq!(img.pixel(16, 16), Some([191, 191, 255, 255]));
    }

    /// SPEC-D.7.1: a triangle behind the eye draws nothing, one beyond
    /// `far` nothing, one through the near plane what is in front of it;
    /// nothing is divided by zero.
    #[test]
    fn spec_d_7_1_triangles_are_clipped_before_they_are_projected() {
        let behind = draw_list(
            &scene(),
            vec![wall(-5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        assert!(behind.data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        let beyond = draw_list(
            &scene(),
            vec![wall(200.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        assert!(beyond.data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
        // A floor from behind the eye to far ahead, below it: through the
        // eye's plane z = 0, where a division would blow up.
        let floor = quad(
            [
                [-50.0, -1.0, -50.0],
                [50.0, -1.0, -50.0],
                [50.0, -1.0, 50.0],
                [-50.0, -1.0, 50.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let img = draw_list(&scene(), vec![floor], &[mesh(1, m3::UNLIT)], |_| {});
        assert_eq!(
            img.pixel(16, 31),
            Some([255, 255, 255, 255]),
            "the floor below"
        );
        assert_eq!(img.pixel(16, 0), Some([0, 0, 0, 255]), "the sky above");
    }

    /// SPEC-D.7.2: an edge across a pixel covers the samples on its side:
    /// a wall whose left edge lies 0.3 into column 20 covers three of its
    /// four samples (at 6, 14 and 10 sixteenths), and the pixel is the
    /// mean, rounded.
    #[test]
    fn spec_d_7_2_four_samples_a_pixel() {
        // x = 20.3 in the window is 4.3/32 at distance 1: at z = 5, 0.671875.
        let x = 4.3 / 32.0 * 5.0;
        let right = quad(
            [
                [x, -9.0, 5.0],
                [9.0, -9.0, 5.0],
                [9.0, 9.0, 5.0],
                [x, 9.0, 5.0],
            ],
            [0.0, 0.0, -1.0],
            [255; 3],
        );
        let img = draw_list(&scene(), vec![right], &[mesh(1, m3::UNLIT)], |_| {});
        assert_eq!(
            img.pixel(20, 16),
            Some([191, 191, 191, 255]),
            "(3 · 255 + 0 + 2) / 4"
        );
        assert_eq!(img.pixel(19, 16), Some([0, 0, 0, 255]));
        assert_eq!(img.pixel(21, 16), Some([255, 255, 255, 255]));
        // The nearer of two walls wins, whichever comes first.
        let near_first = draw_list(
            &scene(),
            vec![wall(5.0, [255, 0, 0]), wall(7.0, [0, 255, 0])],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        let far_first = draw_list(
            &scene(),
            vec![wall(7.0, [0, 255, 0]), wall(5.0, [255, 0, 0])],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(near_first.pixel(16, 16), Some([255, 0, 0, 255]));
        assert_eq!(far_first, near_first);
    }

    /// SPEC-D.7.3: each smaller size is the rounded mean of 2 x 2.
    #[test]
    fn spec_d_7_3_smaller_sizes_are_rounded_means() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                0, 10, 255, 255, 1, 11, 255, 255, 2, 12, 255, 255, 3, 12, 254, 255,
            ],
        };
        let smaller = Mips::new(&img);
        let mips = Texels {
            base: &img,
            mips: &smaller,
        };
        assert_eq!(mips.levels(), 2);
        // (0+1+2+3+2)/4 = 2, (10+11+12+12+2)/4 = 11, (255·3+254+2)/4 = 255.
        // The alpha is made the same way: (255·4 + 2)/4 = 255.
        assert_eq!(smaller.smaller, vec![(1, vec![[2, 11, 255, 255]])]);
        // Magnified, level 0; minified past the last level, the last.
        assert_eq!(mips.sample(0.25, 0.25, -1.0), [0.0, 10.0 / 255.0, 1.0]);
        assert_eq!(mips.sample(0.5, 0.5, 5.0), [2.0 / 255.0, 11.0 / 255.0, 1.0]);
    }

    /// SPEC-D.7.5: a lid between the sun and a floor shades the floor
    /// beside it, where the slanting sun throws its shadow; not a floor
    /// that does not receive shadows, and an unlit lid casts none.
    #[test]
    fn spec_d_7_5_the_sun_casts_shadows() {
        let mut sc = scene();
        // The sun up and to the right: a lid 2 above the floor throws its
        // shadow 2 to the left of it.
        sc.sun_dir = [1.0, 1.0, 0.0];
        // The eye 10 above the floor, looking straight down, x to the right
        // and z up the window.
        sc.view = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 10.0];
        let floor = quad(
            [
                [-9.0, 0.0, -9.0],
                [9.0, 0.0, -9.0],
                [9.0, 0.0, 9.0],
                [-9.0, 0.0, 9.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let lid = quad(
            [
                [-1.0, 2.0, -1.0],
                [1.0, 2.0, -1.0],
                [1.0, 2.0, 1.0],
                [-1.0, 2.0, 1.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let both = |floor_flags: i32, lid_flags: i32| {
            draw_list(
                &sc,
                vec![floor.clone(), lid.clone()],
                &[mesh(1, floor_flags), mesh(2, lid_flags)],
                |_| {},
            )
        };
        // Lit, the floor is sky + sun · cos 45°: 0.25 + 0.5 · 0.7071 →
        // 154; in shadow, the sky alone: 64. Column 9 is 2 to the left.
        let shaded = both(m3::RECEIVES, m3::CASTS);
        assert_eq!(
            shaded.pixel(2, 16),
            Some([154, 154, 154, 255]),
            "the floor far from the lid"
        );
        assert_eq!(
            shaded.pixel(9, 16),
            Some([64, 64, 64, 255]),
            "in the lid's shadow"
        );
        assert_eq!(
            shaded.pixel(16, 16),
            Some([154, 154, 154, 255]),
            "the lid, lit itself"
        );
        let ignored = both(0, m3::CASTS);
        assert_eq!(
            ignored.pixel(9, 16),
            Some([154, 154, 154, 255]),
            "a floor that receives none"
        );
        let unlit = both(m3::RECEIVES, m3::CASTS | m3::UNLIT);
        assert_eq!(
            unlit.pixel(9, 16),
            Some([154, 154, 154, 255]),
            "an unlit lid casts none"
        );
        let no_cast = both(m3::RECEIVES, 0);
        assert_eq!(
            no_cast.pixel(9, 16),
            Some([154, 154, 154, 255]),
            "a lid that casts none"
        );
    }

    /// SPEC-D.4.1: the list's 2D ops are drawn over the layer.
    #[test]
    fn spec_d_4_1_the_list_is_drawn_over_the_layer() {
        let img = draw_list(
            &scene(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |dl| {
                dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0xFF00_00FF).unwrap();
            },
        );
        assert_eq!(img.pixel(2, 2), Some([255, 0, 0, 255]));
        assert_eq!(img.pixel(20, 20), Some([255, 255, 255, 255]));
    }

    /// SPEC-D.6.3: whoever draws trusts no list: no layer for a `SCENE`
    /// that is not valid or a `MESH` after a 2D op; a `MESH` whose model
    /// is missing draws nothing and the rest does.
    #[test]
    fn spec_d_6_3_the_drawer_trusts_no_list() {
        let white_canvas = |img: &RgbaImage| img.data.iter().all(|&b| b == 255);
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255, 0, 0])).unwrap();
        let render = |bytes: &[u8]| {
            crate::raster::render(bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        // A list as a forged tab could send it, byte by byte.
        let list = |ops: &[Vec<u8>]| {
            let mut b: Vec<u8> = ops.concat();
            b.push(vy_abi::op::END);
            b
        };
        let scene_op = |s: &Scene| {
            let mut b = vec![vy_abi::op::SCENE];
            for v in s.values() {
                b.extend_from_slice(&v.to_le_bytes());
            }
            b
        };
        let mesh_op = |m: &Mesh| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.scene(&scene()).unwrap();
            dl.mesh(m, 1, 3).unwrap();
            dl.bytes()[vy_dl::SCENE_BYTES..].to_vec()
        };
        let rect = {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0xFFFF_FFFF).unwrap();
            dl.bytes().to_vec()
        };
        let good = render(&list(&[scene_op(&scene()), mesh_op(&mesh(1, m3::UNLIT))]));
        assert_eq!(good.pixel(16, 16), Some([255, 0, 0, 255]));
        let mut bad = scene();
        bad.focal = -1.0;
        assert!(white_canvas(&render(&list(&[
            scene_op(&bad),
            mesh_op(&mesh(1, m3::UNLIT))
        ]))));
        assert!(white_canvas(&render(&list(&[
            scene_op(&scene()),
            rect.clone(),
            mesh_op(&mesh(1, m3::UNLIT))
        ]))));
        assert!(white_canvas(&render(&list(&[
            rect.clone(),
            scene_op(&scene())
        ]))));
        let missing = render(&list(&[
            scene_op(&scene()),
            mesh_op(&mesh(9, m3::UNLIT)),
            mesh_op(&mesh(1, m3::UNLIT)),
        ]));
        assert_eq!(
            missing, good,
            "the missing model draws nothing, the next draws"
        );
        let mut flags = mesh(1, m3::UNLIT);
        flags.flags = 8;
        let unknown = render(&list(&[scene_op(&scene()), mesh_op(&flags)]));
        assert_eq!(
            unknown.pixel(16, 16),
            Some([0, 0, 0, 255]),
            "an unknown flag: not drawn"
        );
    }

    /// The bytes of a list of `scene` and `meshes`, then `after`, as
    /// `dl_scene` and `dl_mesh` write them.
    fn list_of(scene: &Scene, meshes: &[Mesh], after: impl Fn(&mut DisplayList)) -> Vec<u8> {
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(scene).unwrap();
        for m in meshes {
            dl.mesh(m, 2, 4).unwrap();
        }
        after(&mut dl);
        dl.end().unwrap();
        dl.bytes().to_vec()
    }

    /// SPEC-D.4.1: the accounting pass of the fast and GL paths starts
    /// where the layer's charge left off and gives every op of the list a
    /// footprint, the layer's none: an op after the layer is found at its
    /// own index (`GlRaster::build` reads them so), and the report is the
    /// reference's.
    #[test]
    fn spec_d_4_1_the_dry_pass_follows_the_layer() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let list = list_of(&scene(), &[mesh(1, m3::UNLIT), mesh(1, 0)], |dl| {
            dl.rect(2.0, 2.0, 4.0, 4.0, 0.0, 0xFF00_00FF).unwrap();
        });
        let ops = vy_dl::decode(&list).unwrap();
        let lay = layer(&ops, &images).unwrap();
        let budget = crate::raster::raster_budget_units(32, 32);
        let charged = charge(&lay, 32, 32, 1.0, budget);
        let text = vec![None; ops.len()];
        let (report, footprints) =
            crate::raster::dry_pass(&ops, 32, 32, 1.0, &text, &[], &images, charged.units).unwrap();
        assert_eq!(footprints.len(), ops.len());
        assert!(footprints[..3].iter().all(Option::is_none));
        assert!(footprints[3].is_some(), "the rect has its own footprint");
        let mut t = TextEngine::new();
        let want = crate::raster::render(&list, 32, 32, 1.0, &mut t, &images).unwrap();
        assert_eq!(report, want.report);
    }

    /// A model of the triangles `indices` over `positions`, white, facing
    /// the eye, with image coordinates `uvs`.
    fn model(positions: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u16>) -> Model {
        let n = positions.len();
        Model {
            normals: vec![[0.0, 0.0, -1.0]; n],
            colors: vec![[255; 3]; n],
            len: (8 + 36 * n + 2 * indices.len()) as u64,
            skin: None,
            positions,
            uvs,
            indices,
        }
    }

    /// SPEC-9.3.3: a mesh costs the pixels of its triangles' boxes in the
    /// window, and when it casts a shadow their texels in the shadow map,
    /// besides its op; a mesh that does not fit is not drawn.
    #[test]
    fn spec_9_3_3_the_layer_is_charged_by_its_boxes() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let charged = |flags: i32, budget: u64| {
            let bytes = list_of(&scene(), &[mesh(1, flags)], |_| {});
            let ops = vy_dl::decode(&bytes).unwrap();
            charge(&layer(&ops, &images).unwrap(), 32, 32, 1.0, budget)
        };
        // Both triangles reach past the 32 x 32 window: each box is all of it.
        let plain = charged(m3::UNLIT, u64::MAX);
        assert_eq!(
            plain,
            Charge {
                meshes: 1,
                units: 2 * OP_UNITS + 2 * 32 * 32,
                cut: None
            }
        );
        // Casting, each box in the shadow map too: the wall's ±9 in a map of
        // ±10 round its middle is texels 102 to 1946, 1 845 a side.
        let casting = charged(m3::CASTS, u64::MAX);
        assert_eq!(casting.units, plain.units + 2 * 1845 * 1845);
        // An unlit mesh casts nothing, whatever its flags say.
        assert_eq!(charged(m3::UNLIT | m3::CASTS, u64::MAX), plain);
        // A budget one unit short: the mesh does not fit and nothing is drawn.
        assert_eq!(
            charged(m3::UNLIT, plain.units - 1),
            Charge {
                meshes: 0,
                units: OP_UNITS,
                cut: Some(1)
            }
        );
    }

    /// SPEC-9.3.3: in a list with a `LOOK`, which a window draws only on a
    /// graphics card, a model's polygons cost an eighth of what their
    /// boxes add up to, in the window and in the shadow map; its op and
    /// the `LOOK`'s units a pixel cost as they do without.
    #[test]
    fn spec_9_3_3_with_a_look_a_models_boxes_cost_an_eighth() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let charged = |flags: i32, look: bool| {
            let bytes = list_of(&scene(), &[mesh(1, flags)], |dl| {
                if look {
                    dl.look(&Look {
                        exposure: 1.0,
                        bloom: 0.0,
                        bloom_from: 1.0,
                        haze: 1.0,
                    })
                    .unwrap();
                }
            });
            let ops = vy_dl::decode(&bytes).unwrap();
            charge(&layer(&ops, &images).unwrap(), 32, 32, 1.0, u64::MAX).units
        };
        // An eighth, as SPEC-9.3.3 says: the number, not what the code holds.
        assert_eq!(LOOK_BOX_SHARE, 8);
        let look = OP_UNITS + LOOK_UNITS_PER_PIXEL * 32 * 32;
        // Two boxes of the whole 32 x 32 window.
        let window = 2 * 32 * 32;
        assert_eq!(charged(m3::UNLIT, false), 2 * OP_UNITS + window);
        assert_eq!(
            charged(m3::UNLIT, true),
            2 * OP_UNITS + look + window / LOOK_BOX_SHARE
        );
        // Casting, the boxes in the shadow map are in the sum too: the
        // eighth is of the sum, not of each box.
        let map = 2 * 1845 * 1845;
        assert_eq!(charged(m3::CASTS, false), 2 * OP_UNITS + window + map);
        assert_eq!(
            charged(m3::CASTS, true),
            2 * OP_UNITS + look + (window + map) / LOOK_BOX_SHARE
        );
    }

    /// SPEC-9.3.3, SPEC-D.7.1: a triangle that reaches behind `near` is
    /// charged the box round the polygon clipping leaves of it (review
    /// 0035, finding 3): here the corners (37.3, 16), (48, 16), (16, -16)
    /// and (16, -5.3), whose box in the 32 x 32 window is columns 16 to 31
    /// and rows 0 to 16.
    #[test]
    fn spec_9_3_3_a_clipped_triangle_is_charged_its_polygon() {
        let mut images = ImageCache::empty(0);
        let tri = model(
            vec![[0.0, 0.0, 0.25], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]],
            vec![[0.0; 2]; 3],
            vec![0, 1, 2],
        );
        images.models.add(tri).unwrap();
        let bytes = list_of(&scene(), &[mesh(1, m3::UNLIT)], |_| {});
        let ops = vy_dl::decode(&bytes).unwrap();
        let c = charge(&layer(&ops, &images).unwrap(), 32, 32, 1.0, u64::MAX);
        assert_eq!(c.units, 2 * OP_UNITS + 16 * 17);
    }

    /// SPEC-D.4.1: the meshes that fit are drawn; the first that does not,
    /// everything after it and the list's 2D ops are not, and the frame is
    /// reported as over its budget.
    #[test]
    fn spec_d_4_1_what_does_not_fit_is_cut_and_reported() {
        // Twelve casting walls, each nearer than the one before and in a
        // colour of its own, then a white rect over the window. A wall costs
        // its op, 2 · 1 024 pixels and 2 · 1 845² texels; the budget of a
        // 32 x 32 window, 64 Mi units, holds nine.
        let mut images = ImageCache::empty(0);
        for k in 0..12u8 {
            let rgb = [k * 20, 0, 255 - k * 20];
            images
                .models
                .add(wall(9.0 - 0.5 * f32::from(k), rgb))
                .unwrap();
        }
        let meshes: Vec<Mesh> = (1..=12).map(|id| mesh(id, m3::CASTS)).collect();
        let bytes = list_of(&scene(), &meshes, |dl| {
            dl.rect(0.0, 0.0, 32.0, 32.0, 0.0, 0xFFFF_FFFF).unwrap();
        });
        let each = OP_UNITS + 2 * 32 * 32 + 2 * 1845 * 1845;
        let budget = crate::raster_budget_units(32, 32);
        assert_eq!((budget - OP_UNITS) / each, 9);
        let out =
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images).unwrap();
        assert!(out.report.truncated);
        assert_eq!(out.report.ops_done, 10, "the tenth MESH, op 10, is cut");
        assert_eq!(out.report.units, OP_UNITS + 9 * each);
        // The ninth wall is the nearest drawn, lit by sky, ground and sun
        // (0.75 of its colour); neither the tenth nor the rect is drawn.
        assert_eq!(out.image.pixel(16, 16), Some([120, 0, 71, 255]));
    }

    /// SPEC-D.7.8, SPEC-D.4.1: a layer that is left out is left out as if
    /// it had been drawn. When its meshes do not fit the budget the list
    /// is cut at the same op, drawn or not: a window that leaves the layer
    /// out shows the clear colour and nothing of the list's 2D part, and
    /// reports what headless rendering reports (granskning 0045, U1).
    #[test]
    fn spec_d_7_8_a_layer_past_the_budget_is_cut_the_same_when_left_out() {
        // The twelve walls and the rect of the test above, over blue.
        let mut images = ImageCache::empty(0);
        for k in 0..12u8 {
            let rgb = [k * 20, 0, 255 - k * 20];
            images
                .models
                .add(wall(9.0 - 0.5 * f32::from(k), rgb))
                .unwrap();
        }
        let meshes: Vec<Mesh> = (1..=12).map(|id| mesh(id, m3::CASTS)).collect();
        let mut sc = scene();
        sc.clear = [0.0, 0.0, 1.0];
        let bytes = list_of(&sc, &meshes, |dl| {
            dl.rect(0.0, 0.0, 32.0, 32.0, 0.0, 0xFFFF_FFFF).unwrap();
        });
        let drawn =
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images).unwrap();
        assert!(drawn.report.truncated);
        assert_eq!(drawn.report.ops_done, 10, "the tenth MESH is cut");
        // The limit of a window of these pixels.
        let (left, fate) = crate::raster::render_limited(
            &bytes,
            32,
            32,
            1.0,
            &mut TextEngine::new(),
            &images,
            Some(32 * 32),
        )
        .unwrap();
        assert_eq!(fate, crate::LayerFate::LeftOut);
        assert_eq!(left.report, drawn.report, "the same report");
        assert!(
            left.image
                .data
                .chunks_exact(4)
                .all(|p| p == [0, 0, 255, 255]),
            "the clear colour all over: no wall, and no rect after the cut"
        );
    }

    /// SPEC-D.4.1, SPEC-9.3.3, review 0034 finding 2: a million triangles that each
    /// cover the whole window cost hours in the reference without the
    /// budget. Their first mesh alone is a thousand boxes of 1280 x 800,
    /// more than the budget holds, so the layer draws nothing and the
    /// frame is done at once.
    #[test]
    fn spec_d_4_1_a_million_triangles_over_the_window_draw_nothing() {
        let big = model(
            vec![
                [-1.0e4, -1.0e4, 5.0],
                [1.0e4, -1.0e4, 5.0],
                [0.0, 1.0e4, 5.0],
            ],
            vec![[0.0; 2]; 3],
            (0..1000).flat_map(|_| [0u16, 1, 2]).collect(),
        );
        let mut images = ImageCache::empty(0);
        images.models.add(big).unwrap();
        let mut sc = scene();
        sc.focal = 800.0;
        sc.centre = [640.0, 400.0];
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&sc).unwrap();
        for _ in 0..1000 {
            dl.mesh(&mesh(1, m3::UNLIT), 1000, 4).unwrap();
        }
        dl.end().unwrap();
        let out =
            crate::raster::render(dl.bytes(), 1280, 800, 1.0, &mut TextEngine::new(), &images)
                .unwrap();
        assert!(out.report.truncated);
        assert_eq!((out.report.ops_done, out.report.units), (1, OP_UNITS));
        assert!(out.image.data.chunks_exact(4).all(|p| p == [0, 0, 0, 255]));
    }

    /// SPEC-D.4.3, SPEC-D.6.3: a list past the limits gets no layer, even
    /// when a forged tab writes it byte by byte.
    #[test]
    fn spec_d_4_3_a_list_past_the_limits_gets_no_layer() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        let mesh_op = list_of(&scene(), &[mesh(1, m3::UNLIT)], |_| {})
            [vy_dl::SCENE_BYTES..vy_dl::SCENE_BYTES + vy_dl::MESH_BYTES]
            .to_vec();
        let forged = |meshes: usize| {
            let mut b = list_of(&scene(), &[], |_| {});
            b.pop();
            for _ in 0..meshes {
                b.extend_from_slice(&mesh_op);
            }
            b.push(vy_abi::op::END);
            b
        };
        let ops = vy_dl::decode(&forged(m3::MAX_MESHES as usize)).unwrap();
        assert!(layer(&ops, &images).is_some());
        let ops = vy_dl::decode(&forged(m3::MAX_MESHES as usize + 1)).unwrap();
        assert!(layer(&ops, &images).is_none(), "4 097 MESH");
        let mut images = ImageCache::empty(0);
        let tris = model(
            vec![[0.0, 0.0, 5.0], [1.0, 0.0, 5.0], [0.0, 1.0, 5.0]],
            vec![[0.0; 2]; 3],
            (0..1000).flat_map(|_| [0u16, 1, 2]).collect(),
        );
        images.models.add(tris).unwrap();
        let ops = vy_dl::decode(&forged(1000)).unwrap();
        assert!(layer(&ops, &images).is_some());
        let ops = vy_dl::decode(&forged(1001)).unwrap();
        assert!(layer(&ops, &images).is_none(), "1 001 000 triangles");
        // A model of one triangle and 62 500 vertices: 16 of them are a
        // million vertices, 17 too many.
        let mut images = ImageCache::empty(0);
        let n = 62_500;
        let wide = model(
            (0..n).map(|i| [i as f32 * 1e-4, 0.0, 5.0]).collect(),
            vec![[0.0; 2]; n],
            vec![0, 1, 2],
        );
        images.models.add(wide).unwrap();
        let ops = vy_dl::decode(&forged(16)).unwrap();
        assert!(layer(&ops, &images).is_some());
        let ops = vy_dl::decode(&forged(17)).unwrap();
        assert!(layer(&ops, &images).is_none(), "1 062 500 vertices");
    }

    /// SPEC-D.7.2: GL's depth, and at the same depth the triangle drawn
    /// first keeps the sample; each sample is rounded before the mean.
    #[test]
    fn spec_d_7_2_a_tie_keeps_the_first_and_samples_are_rounded() {
        let tie = draw_list(
            &scene(),
            vec![wall(5.0, [255, 0, 0]), wall(5.0, [0, 255, 0])],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(tie.pixel(16, 16), Some([255, 0, 0, 255]));
        // An edge along 2x + y = 1.25 from pixel (16, 16)'s corner covers one
        // of its samples, the one at (2, 6) sixteenths; D3D's pattern, the
        // same mirrored, would cover two. One white sample of four on black:
        // (255 + 2) / 4 = 64.
        let sliver = model(
            vec![
                [0.625 / 32.0, 0.0, 1.0],
                [0.0, -1.25 / 32.0, 1.0],
                [-1.25, 1.25, 1.0],
            ],
            vec![[0.0; 2]; 3],
            vec![0, 1, 2],
        );
        let img = draw_list(&scene(), vec![sliver], &[mesh(1, m3::UNLIT)], |_| {});
        assert_eq!(img.pixel(16, 16), Some([64, 64, 64, 255]));
    }

    /// SPEC-D.7.3: λ from the derivatives. A quad 8 pixels wide that
    /// repeats a 2 x 2 image 8 times has ρ = 2, λ = 1: the 1 x 1 size, the
    /// rounded mean of the four texels. The quad lies a quarter pixel off,
    /// so that pixel (16, 16)'s middle is a texel's middle and λ = 0 would
    /// give that texel's red (review 0035, finding 3).
    #[test]
    fn spec_d_7_3_lambda_picks_the_smaller_size() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        };
        let quad_of = |repeat: f32| {
            // Window columns and rows 12.25 to 20.25; u and v grow right
            // and down, so the middle of pixel (16, 16) is at (4.25, 4.25)
            // for 8 repeats: texel (8.0, 8.0) after the half-texel shift.
            let (lo, hi) = (-3.75 / 32.0, 4.25 / 32.0);
            model(
                vec![
                    [lo, -lo, 1.0],
                    [hi, -lo, 1.0],
                    [hi, -hi, 1.0],
                    [lo, -hi, 1.0],
                ],
                vec![[0.0, 0.0], [repeat, 0.0], [repeat, repeat], [0.0, repeat]],
                vec![0, 1, 2, 0, 2, 3],
            )
        };
        let drawn = |repeat: f32| {
            let mut images = ImageCache::empty(2);
            assert!(images.set_decoded(1, img.clone()));
            images.models.add(quad_of(repeat)).unwrap();
            let mut m = mesh(1, m3::UNLIT);
            m.image = 1;
            let bytes = list_of(&scene(), &[m], |_| {});
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        assert_eq!(drawn(8.0).pixel(16, 16), Some([128, 128, 128, 255]));
        assert_ne!(drawn(1.0).pixel(16, 16), Some([128, 128, 128, 255]));
    }

    /// SPEC-D.7.3: which way the picture lies. A 32 x 32 image over the
    /// 32 x 32 window, one point a pixel: `(u, v) = (0, 0)` is the upper
    /// left corner of the image's upper left point, `u` grows to the right
    /// and `v` downwards, and a point's middle is at its half, so pixel
    /// `(i, j)` is exactly point `(i, j)`. The image's alpha is not read;
    /// and with no image the mesh is its own colour, as under a white one.
    #[test]
    fn spec_d_7_3_the_picture_lies_from_its_upper_left_and_has_no_alpha() {
        let mut data = Vec::new();
        for j in 0..32u32 {
            for i in 0..32u32 {
                // Red by the column, green by the row, and an alpha that
                // would show if it were read.
                data.extend([(i * 8) as u8, (j * 8) as u8, 77, ((i + j) * 4) as u8]);
            }
        }
        let img = RgbaImage {
            width: 32,
            height: 32,
            data,
        };
        // The window's corners at distance 1, upper left first.
        let over = model(
            vec![
                [-0.5, 0.5, 1.0],
                [0.5, 0.5, 1.0],
                [0.5, -0.5, 1.0],
                [-0.5, -0.5, 1.0],
            ],
            vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            vec![0, 1, 2, 0, 2, 3],
        );
        let drawn = |image: u16| {
            let mut images = ImageCache::empty(2);
            assert!(images.set_decoded(1, img.clone()));
            images.models.add(over.clone()).unwrap();
            let mut m = mesh(1, m3::UNLIT);
            m.image = image;
            let bytes = list_of(&scene(), &[m], |_| {});
            crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        let with = drawn(1);
        for (i, j) in [(0u32, 0u32), (31, 0), (0, 31), (31, 31), (5, 20), (20, 5)] {
            assert_eq!(
                with.pixel(i, j),
                Some([(i * 8) as u8, (j * 8) as u8, 77, 255]),
                "pixel ({i}, {j}) is not point ({i}, {j}) of the image"
            );
        }
        assert_eq!(
            drawn(0).pixel(5, 20),
            Some([255, 255, 255, 255]),
            "a mesh without an image is not its own colour"
        );
    }

    /// SPEC-D.7.4: the sky lights what faces up and the ground what faces
    /// down, half each what faces the horizon. With the sun dark, a white
    /// floor is the sky's colour, a white ceiling the ground's, and a
    /// white wall the mean of the two.
    #[test]
    fn spec_d_7_4_the_sky_is_above_and_the_ground_below() {
        let mut sc = scene();
        sc.sun = [0.0; 3];
        sc.sky = [0.6, 0.4, 0.2];
        sc.ground = [0.12, 0.32, 0.52];
        // A floor one below the eye and a ceiling one above, from 2 to 8
        // ahead, and a wall across at 9.
        let level = |y: f32, n: [f32; 3]| {
            quad(
                [[-9.0, y, 2.0], [9.0, y, 2.0], [9.0, y, 8.0], [-9.0, y, 8.0]],
                n,
                [255; 3],
            )
        };
        let img = draw_list(
            &sc,
            vec![
                level(-1.0, [0.0, 1.0, 0.0]),
                level(1.0, [0.0, -1.0, 0.0]),
                wall(9.0, [255; 3]),
            ],
            &[mesh(1, 0), mesh(2, 0), mesh(3, 0)],
            |_| {},
        );
        // A row 8.5 pixels under the middle sees the floor at 32 / 8.5 =
        // 3.8 ahead, and the same over it the ceiling; the middle the wall.
        assert_eq!(
            img.pixel(16, 24),
            Some([153, 102, 51, 255]),
            "a floor is lit by the sky alone"
        );
        assert_eq!(
            img.pixel(16, 7),
            Some([31, 82, 133, 255]),
            "a ceiling is lit by the ground alone"
        );
        assert_eq!(
            img.pixel(16, 16),
            Some([92, 92, 92, 255]),
            "a wall is lit by half of each"
        );
        // And in between by the height of the normal as it is, not by a
        // step or a curve: a wall whose normal leans three in five up is
        // lit 0.8 by the sky and 0.2 by the ground, and one that leans
        // as much down the other way round.
        for (ny, want) in [(0.6, [129, 98, 67, 255]), (-0.6, [55, 86, 116, 255])] {
            let leaning = quad(
                [
                    [-9.0, -9.0, 9.0],
                    [9.0, -9.0, 9.0],
                    [9.0, 9.0, 9.0],
                    [-9.0, 9.0, 9.0],
                ],
                [0.0, ny, -0.8],
                [255; 3],
            );
            let img = draw_list(&sc, vec![leaning], &[mesh(1, 0)], |_| {});
            assert_eq!(img.pixel(16, 16), Some(want), "a normal {ny} up");
        }
    }

    /// SPEC-D.7.4: `l` is `sun_dir` normed, however short it is. A sun
    /// direction too short for its squared length to be anything in an
    /// `f32` lights the floor as the same direction of length one does,
    /// to the byte; and so do a long one and a slanted one (granskning
    /// 0045, fynd 11).
    #[test]
    fn spec_d_7_4_a_short_sun_is_still_a_direction() {
        let floor = quad(
            [
                [-9.0, -1.0, 2.0],
                [9.0, -1.0, 2.0],
                [9.0, -1.0, 8.0],
                [-9.0, -1.0, 8.0],
            ],
            [0.0, 1.0, 0.0],
            [200, 150, 100],
        );
        let lit_by = |sun_dir: [f32; 3]| {
            let mut sc = scene();
            sc.sun_dir = sun_dir;
            let mut m = mesh(1, 0);
            m.gloss = 0.5;
            draw_list(&sc, vec![floor.clone()], &[m], |_| {})
        };
        for (unit, same) in [
            (
                [0.0, 1.0, 0.0],
                vec![[0.0, 1e-30, 0.0], [0.0, 1e-40, 0.0], [0.0, 1e6, 0.0]],
            ),
            (
                [0.6, 0.8, 0.0],
                vec![[3e-31, 4e-31, 0.0], [3e-40, 4e-40, 0.0], [3e5, 4e5, 0.0]],
            ),
        ] {
            let want = lit_by(unit);
            assert_ne!(
                want.pixel(16, 24),
                lit_by([0.0, -1.0, 0.0]).pixel(16, 24),
                "the sun lights the floor"
            );
            for d in same {
                let got = lit_by(d);
                let off = got
                    .data
                    .iter()
                    .zip(&want.data)
                    .map(|(a, b)| a.abs_diff(*b))
                    .max();
                assert!(
                    off <= Some(1),
                    "sun_dir {d:?} is off by {off:?} from {unit:?}"
                );
            }
        }
        // A direction of ordinary length is normed as it always was.
        for d in [[0.0f32, 0.0, -1.0], [0.3, 0.8, 0.5], [-2.0, 7.0, 0.25]] {
            assert_eq!(sun_direction(d), norm3(d));
        }
        assert_eq!(sun_direction([0.0, 1e-40, 0.0]), [0.0, 1.0, 0.0]);
        assert_eq!(sun_direction([0.0, 0.0, -1e-30]), [0.0, 0.0, -1.0]);
    }

    /// SPEC-D.7.3: `ρ` is the greatest of the two lengths, not the least.
    /// A 4 x 4 image of black and white columns drawn just under four of
    /// its points to a pixel across and one to a pixel down has λ = log2
    /// 3.875 = 1.95, its 2 x 2 and 1 x 1 sizes, which are both grey all
    /// over; by the lesser length it would be read as it is, in black
    /// and white, at a place in the image that drifts from pixel to
    /// pixel.
    #[test]
    fn spec_d_7_3_the_size_follows_the_greater_stretch() {
        let img = RgbaImage {
            width: 4,
            height: 4,
            data: (0..16)
                .flat_map(|i| if i % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] })
                .collect(),
        };
        // First u goes 31 times round the image over the 32 pixels
        // across and v a quarter round for every pixel down: the greater
        // length is the one along the window's x. Then the other way
        // round, u a quarter round for every pixel across and v 31 times
        // round over the 32 pixels down: the greater is the one along y,
        // and by the one along x alone the columns would be read as they
        // are (granskning 0045, U6).
        for (name, uvs) in [
            ("across", [[0.0, 0.0], [31.0, 0.0], [31.0, 8.0], [0.0, 8.0]]),
            ("down", [[0.0, 0.0], [8.0, 0.0], [8.0, 31.0], [0.0, 31.0]]),
        ] {
            let over = model(
                vec![
                    [-0.5, 0.5, 1.0],
                    [0.5, 0.5, 1.0],
                    [0.5, -0.5, 1.0],
                    [-0.5, -0.5, 1.0],
                ],
                uvs.to_vec(),
                vec![0, 1, 2, 0, 2, 3],
            );
            let mut images = ImageCache::empty(2);
            assert!(images.set_decoded(1, img.clone()));
            images.models.add(over).unwrap();
            let mut m = mesh(1, m3::UNLIT);
            m.image = 1;
            let bytes = list_of(&scene(), &[m], |_| {});
            let drawn = crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image;
            for x in 0..32 {
                assert_eq!(
                    drawn.pixel(x, 16),
                    Some([128, 128, 128, 255]),
                    "stretched {name}: pixel {x} of row 16 is not of the image's smaller sizes"
                );
            }
        }
    }

    /// SPEC-D.7.2, SPEC-D.7.5: the numbers of the rules are the ones of
    /// `vy_abi::m3`, which the listing of ABI 1.1 holds, and they come
    /// out as the rules have them: the four samples, a point moved 2.8
    /// radii over the map's side, and a margin of a thousandth of the
    /// reach, which is half a thousandth of the map's depth.
    #[test]
    fn spec_d_7_5_the_numbers_are_the_abis() {
        assert_eq!(
            SAMPLES,
            [
                (6.0 / 16.0, 14.0 / 16.0),
                (14.0 / 16.0, 10.0 / 16.0),
                (2.0 / 16.0, 6.0 / 16.0),
                (10.0 / 16.0, 2.0 / 16.0),
            ]
        );
        assert_eq!(SHADOW, 2048);
        assert_eq!(shadow_offset(2048.0), 2.8);
        assert_eq!(shadow_offset(10.0), 2.8 * 10.0 / 2048.0);
        assert_eq!(SHADOW_MARGIN, 0.0005);
    }

    /// SPEC-D.7.4: where the eye is. The highlight is taken halfway
    /// between the sun and the direction from the point to the eye, and
    /// the eye is at -Rᵀ·t of `view` = [R | t]: for a view that turns the
    /// world a quarter and doubles it, that is not where the lines of
    /// sight meet, and the rule is the formula. The wall faces a sun
    /// behind the eye; twelve pixels right of the middle the highlight is
    /// what the formula gives, far from what the meeting point would.
    #[test]
    fn spec_d_7_4_the_eye_is_where_the_formula_says() {
        let mut sc = scene();
        // e = 2·R·p + t, with R turning world x into the line of sight
        // and world z into the eye's left, and t four ahead.
        sc.view = [0.0, 0.0, -2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 2.0, 0.0, 0.0, 4.0];
        sc.sun_dir = [-1.0, 0.0, 0.0];
        // A wall across world x = 0.5, at 5 along the line of sight.
        let across = quad(
            [
                [0.5, -9.0, 9.0],
                [0.5, -9.0, -9.0],
                [0.5, 9.0, -9.0],
                [0.5, 9.0, 9.0],
            ],
            [-1.0, 0.0, 0.0],
            [128; 3],
        );
        let mut glossy = mesh(1, 0);
        glossy.gloss = 1.0;
        let img = draw_list(&sc, vec![across], &[glossy], |_| {});
        // The middle of pixel (28, 16): 12.5 right and half a pixel down.
        let e = [5.0 * 12.5 / 32.0, -5.0 * 0.5 / 32.0, 5.0f64];
        let p = [(e[2] - 4.0) / 2.0, e[1] / 2.0, -e[0] / 2.0];
        let colour = |eye: [f64; 3]| {
            let v = [eye[0] - p[0], eye[1] - p[1], eye[2] - p[2]];
            let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            let h = [v[0] / len - 1.0, v[1] / len, v[2] / len];
            let hl = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt();
            let nh = -h[0] / hl;
            (128.0 / 255.0 * 0.75 + 0.5 * nh.powi(128)) * 255.0
        };
        // -Rᵀ·t with R the view's first three columns: (-8, 0, 0). The
        // lines of sight meet at (-2, 0, 0).
        let (want, meeting) = (colour([-8.0, 0.0, 0.0]), colour([-2.0, 0.0, 0.0]));
        assert!((want - meeting).abs() > 50.0, "{want} {meeting}");
        let got = f64::from(img.pixel(28, 16).unwrap()[0]);
        assert!(
            (got - want).abs() <= 1.0,
            "the highlight is {got}; the eye at -Rᵀ·t gives {want}, the meeting point {meeting}"
        );
    }

    /// SPEC-D.7.6: the fog is by depth along the line of sight, not by
    /// distance from the eye. A wall across at 5 is at the same depth in
    /// every pixel, and with fog from 0 to 10 it is half fog everywhere:
    /// in the corner, where it is 5.8 from the eye, as in the middle.
    #[test]
    fn spec_d_7_6_fog_is_by_depth_not_by_distance() {
        let mut sc = scene();
        sc.fog_start = 0.0;
        sc.fog_full = 10.0;
        sc.fog_most = 1.0;
        let img = draw_list(
            &sc,
            vec![wall(5.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            |_| {},
        );
        for at in [(16, 16), (1, 1), (30, 2), (2, 30)] {
            assert_eq!(
                img.pixel(at.0, at.1),
                Some([128, 128, 255, 255]),
                "the fog at {at:?}"
            );
        }
    }

    /// SPEC-D.7.3: between two sizes the picture is blended by what is
    /// left of λ. A 2 x 2 image drawn at one and a half points a pixel
    /// has λ = log2 1.5 = 0.585: 0.415 of the image itself and 0.585 of
    /// its 1 x 1 size, the grey mean of its four points. The middle of
    /// pixel (16, 16) is the middle of the white point, and that of
    /// (17, 16) halfway between the blue and the white.
    #[test]
    fn spec_d_7_3_two_sizes_are_blended_by_the_rest_of_lambda() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        };
        // u · 2 = 1.5 · x + 0.75 over the window's 32 columns, v likewise.
        let (lo, hi) = (0.375, (1.5 * 32.0 + 0.75) / 2.0);
        let over = model(
            vec![
                [-0.5, 0.5, 1.0],
                [0.5, 0.5, 1.0],
                [0.5, -0.5, 1.0],
                [-0.5, -0.5, 1.0],
            ],
            vec![[lo, lo], [hi, lo], [hi, hi], [lo, hi]],
            vec![0, 1, 2, 0, 2, 3],
        );
        let mut images = ImageCache::empty(2);
        assert!(images.set_decoded(1, img));
        images.models.add(over).unwrap();
        let mut m = mesh(1, m3::UNLIT);
        m.image = 1;
        let bytes = list_of(&scene(), &[m], |_| {});
        let drawn = crate::raster::render(&bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image;
        let rest = 1.5f64.log2();
        let blend = |own: f64| (own + (128.0 - own) * rest).round() as u8;
        assert_eq!((blend(255.0), blend(127.5)), (181, 128));
        assert_eq!(
            drawn.pixel(16, 16),
            Some([181, 181, 181, 255]),
            "the white point, and 0.585 of the grey size"
        );
        assert_eq!(
            drawn.pixel(17, 16),
            Some([128, 128, 181, 255]),
            "between the blue and the white point, and 0.585 of the grey size"
        );
    }

    /// SPEC-D.7.5: the two numbers of the shadow. A point is moved 2.8
    /// radii over the map's side along its normal before it is looked up, and is
    /// lit when it is at most `shadow_reach` / 1000 behind what the map
    /// holds. Under a sun straight above, a floor that casts and receives
    /// is not in its own shadow, and a sheet just over it shades it only
    /// from higher up than the two together: with a radius of 10 and a
    /// reach of 20 that is 0.0137 + 0.02, with 40 and 2 it is 0.0547 +
    /// 0.002. The eye is under the floor and sees its underside, which is
    /// lit as its normal says.
    #[test]
    fn spec_d_7_5_the_offset_and_the_margin_of_the_shadow() {
        let level = |y: f32| {
            quad(
                [[-9.0, y, 2.0], [9.0, y, 2.0], [9.0, y, 8.0], [-9.0, y, 8.0]],
                [0.0, 1.0, 0.0],
                [255; 3],
            )
        };
        let floor_under = |radius: f32, reach: f32, over: f32| {
            let mut sc = scene();
            sc.sun_dir = [0.0, 1.0, 0.0];
            sc.shadow_centre = [0.0, 1.0, 5.0];
            sc.shadow_radius = radius;
            sc.shadow_reach = reach;
            let img = draw_list(
                &sc,
                vec![level(1.0), level(1.0 + over)],
                &[mesh(1, m3::CASTS | m3::RECEIVES), mesh(2, m3::CASTS)],
                |_| {},
            );
            img.pixel(16, 7).unwrap()
        };
        // Sky on what faces up, and the sun: 0.25 + 0.5; without it 0.25.
        let (lit, shaded) = ([191, 191, 191, 255], [64, 64, 64, 255]);
        for (radius, reach, under, past) in [(10.0, 20.0, 0.031, 0.036), (40.0, 2.0, 0.054, 0.059)]
        {
            let at = 2.8 * radius / 2048.0 + reach / 1000.0;
            assert!(under < at && at < past, "{at}");
            assert_eq!(
                floor_under(radius, reach, under),
                lit,
                "radius {radius}, reach {reach}: a sheet {under} over the floor shades it"
            );
            assert_eq!(
                floor_under(radius, reach, past),
                shaded,
                "radius {radius}, reach {reach}: a sheet {past} over the floor does not shade it"
            );
        }
    }

    /// SPEC-D.7.4: the normal goes through the cofactor matrix. A wall
    /// flattened to its plane by a matrix of determinant 0 is lit as the
    /// wall is, not black; and a plane stretched along x gets the normal
    /// of the inverse transpose.
    #[test]
    fn spec_d_7_4_the_normal_goes_through_the_cofactors() {
        let mut flat = mesh(1, 0);
        flat.matrix = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 5.0];
        let img = draw_list(&scene(), vec![wall(0.0, [255; 3])], &[flat], |_| {});
        assert_eq!(img.pixel(16, 16), Some([191, 191, 191, 255]));
        // The plane x + z = 2.5, normal (-1, 0, -1), stretched twice along
        // x: x/2 + z = 2.5, whose normal is (-1, 0, -2) normalised. Lit by
        // the sun behind the eye: 0.25 + 0.5 · 2/√5 = 0.6972 → 178. The
        // stretch itself would give 121, and no transform 154.
        let mut slant = quad(
            [
                [-5.0, -9.0, 7.5],
                [5.0, -9.0, -2.5],
                [5.0, 9.0, -2.5],
                [-5.0, 9.0, 7.5],
            ],
            [-1.0, 0.0, -1.0],
            [255; 3],
        );
        slant.len = 8 + 4 * 36 + 12;
        let mut wide = mesh(1, 0);
        wide.matrix = [2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let img = draw_list(&scene(), vec![slant], &[wide], |_| {});
        assert_eq!(img.pixel(16, 16), Some([178, 178, 178, 255]));
        // Mirrored along x the determinant is negative: the cofactors turn
        // the normal away from the sun and the sign turns it back, so the
        // wall is lit as before (191), not by the sky alone (64).
        let mut mirrored = mesh(1, 0);
        mirrored.matrix = [-1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        let img = draw_list(&scene(), vec![wall(5.0, [255; 3])], &[mirrored], |_| {});
        assert_eq!(img.pixel(16, 16), Some([191, 191, 191, 255]));
    }

    /// SPEC-D.7.5: with the sun straight above the map's right is the
    /// world's x, and a lid throws its shadow straight down.
    #[test]
    fn spec_d_7_5_a_sun_straight_above_casts_straight_down() {
        let mut sc = scene();
        sc.sun_dir = [0.0, 1.0, 0.0];
        // The eye 10 above the floor, looking straight down (as in
        // `spec_d_7_5_the_sun_casts_shadows`).
        sc.view = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 10.0];
        let floor = quad(
            [
                [-9.0, 0.0, -9.0],
                [9.0, 0.0, -9.0],
                [9.0, 0.0, 9.0],
                [-9.0, 0.0, 9.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        // A lid 2 above the floor from x = 3 to 5: in the window from column
        // 28 on, its shadow on the floor from column 25.6 on.
        let lid = quad(
            [
                [3.0, 2.0, -1.0],
                [5.0, 2.0, -1.0],
                [5.0, 2.0, 1.0],
                [3.0, 2.0, 1.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let img = draw_list(
            &sc,
            vec![floor, lid],
            &[mesh(1, m3::RECEIVES), mesh(2, m3::CASTS)],
            |_| {},
        );
        // Lit, sky and sun: 0.75 → 191; in the shadow, the sky alone: 64.
        assert_eq!(img.pixel(22, 16), Some([191, 191, 191, 255]));
        assert_eq!(img.pixel(26, 16), Some([64, 64, 64, 255]));
    }

    /// SPEC-D.7.2: a sample's depth is GL's, the eye's depth through the
    /// projection interpolated across the window, which keeps a slanted
    /// wall's true distance at every sample. A floor going from 1 to 99
    /// away is, under the middle of the window, at about 2 (where 1/z is
    /// halfway), not 50 (where z is): it hides a wall at 30 there.
    #[test]
    fn spec_d_7_2_depth_is_the_projections_not_linear() {
        // The slanted floor: across the window from the left edge at z = 1
        // to the right edge at z = 99, filling it top to bottom.
        let left = 16.0 / 32.0;
        let slanted = quad(
            [
                [-left, -9.0, 1.0],
                [99.0 * left, -9.0 * 99.0, 99.0],
                [99.0 * left, 9.0 * 99.0, 99.0],
                [-left, 9.0, 1.0],
            ],
            [0.0, 0.0, -1.0],
            [255, 0, 0],
        );
        // The middle column: 1/z halfway between 1 and 1/99 is z = 1.98.
        let img = draw_list(
            &scene(),
            vec![wall(30.0, [0, 255, 0]), slanted],
            &[mesh(1, m3::UNLIT), mesh(2, m3::UNLIT)],
            |_| {},
        );
        assert_eq!(img.pixel(16, 16), Some([255, 0, 0, 255]));
    }

    /// SPEC-D.7.5: the shadow map holds a caster's depth in the texels
    /// whose centres it covers, and in no other. With the sun straight
    /// above and a shadow area of 1 024 a world unit is a texel: texel
    /// 1 024 has its centre at x = 0.5.
    #[test]
    fn spec_d_7_5_a_texel_is_taken_at_its_centre() {
        let mut sc = scene();
        sc.sun_dir = [0.0, 1.0, 0.0];
        sc.shadow_centre = [0.0; 3];
        sc.shadow_radius = 1024.0;
        let sun = Sun::new(&sc);
        let strip = |x0: f32, x1: f32| {
            Arc::new(quad(
                [
                    [x0, 1.0, -0.9],
                    [x1, 1.0, -0.9],
                    [x1, 1.0, -0.1],
                    [x0, 1.0, -0.1],
                ],
                [0.0, 1.0, 0.0],
                [255; 3],
            ))
        };
        let m = mesh(1, m3::CASTS);
        let written = |model: &Arc<Model>| {
            let d = Drawn {
                mesh: m,
                model: Arc::clone(model),
                source: Some(model),
                joints: None,
                made: None,
                alphas: Vec::new(),
                image: None,
                at: 1,
                blend: None,
                water: None,
            };
            let map = ShadowMap::draw(&[d], &sun, None);
            let lit: Vec<usize> = (0..map.depth.len())
                .filter(|&i| map.depth[i] < 1.0)
                .collect();
            lit.iter()
                .map(|&i| (i % SHADOW, i / SHADOW))
                .collect::<Vec<_>>()
        };
        // Over the centre of texel (1 024, 1 024): that texel alone.
        assert_eq!(written(&strip(0.4, 0.6)), vec![(1024, 1024)]);
        // Beside it, over no centre: nothing.
        assert_eq!(written(&strip(0.6, 0.9)), vec![]);
    }

    /// SPEC-D.7.5: `S` is the share of the 3 x 3 texels round the point's
    /// texel that are not nearer the sun, a neighbour outside the map
    /// taken from the nearest texel in it.
    #[test]
    fn spec_d_7_5_a_share_of_nine_texels() {
        let at = |x: usize, y: usize| {
            [
                (x as f32 + 0.5) / SHADOW as f32,
                (y as f32 + 0.5) / SHADOW as f32,
                0.5,
            ]
        };
        let mut map = ShadowMap {
            depth: vec![1.0; SHADOW * SHADOW],
        };
        for y in 0..SHADOW {
            map.depth[y * SHADOW + 1024] = 0.0;
        }
        assert_eq!(map.lit(at(1023, 500), 0.0005), 6.0 / 9.0);
        assert_eq!(map.lit(at(1000, 500), 0.0005), 1.0);
        let mut map = ShadowMap {
            depth: vec![1.0; SHADOW * SHADOW],
        };
        map.depth[0] = 0.0;
        // Four of the nine neighbours of texel (0, 0) are it.
        assert_eq!(map.lit(at(0, 0), 0.0005), 5.0 / 9.0);
    }

    /// Review 0034, finding 8: an image coordinate far out, or not a
    /// number, wraps without overflowing.
    #[test]
    fn a_huge_image_coordinate_wraps() {
        let img = RgbaImage {
            width: 2,
            height: 2,
            data: vec![9; 16],
        };
        let smaller = Mips::new(&img);
        let mips = Texels {
            base: &img,
            mips: &smaller,
        };
        assert_eq!(mips.sample(1.0e30, -1.0e30, 0.0), [9.0 / 255.0; 3]);
        // Not a number gives not a number, which is drawn black; what
        // matters is that it does not panic in a debug build.
        for (u, v) in [
            (f32::NAN, 0.5),
            (f32::INFINITY, 0.0),
            (0.5, f32::NEG_INFINITY),
        ] {
            let _ = mips.sample(u, v, 0.0);
        }
    }

    /// SPEC-D.7.2: each sample is rounded before the four are averaged.
    /// A wall whose unlit colour is 100.6 covers two samples of pixel
    /// (20, 16), the edge at window x 20.5: rounded first, (101 + 101 + 2)
    /// / 4 = 51; the mean of the values rounded would be 50 (granskning
    /// 0037, fynd 5).
    #[test]
    fn spec_d_7_2_each_sample_is_rounded_before_the_mean() {
        let x = 4.5 / 32.0;
        let half = quad(
            [
                [x, -9.0, 1.0],
                [9.0, -9.0, 1.0],
                [9.0, 9.0, 1.0],
                [x, 9.0, 1.0],
            ],
            [0.0, 0.0, -1.0],
            [255; 3],
        );
        let mut m = mesh(1, m3::UNLIT);
        m.tint = [100.6 / 255.0; 3];
        let img = draw_list(&scene(), vec![half], &[m], |_| {});
        assert_eq!(img.pixel(22, 16), Some([101, 101, 101, 255]), "whole");
        assert_eq!(img.pixel(18, 16), Some([0, 0, 0, 255]), "outside");
        assert_eq!(img.pixel(20, 16), Some([51, 51, 51, 255]), "two of four");
    }

    /// SPEC-11.3.4: a window without a GPU draws a layer charged no more
    /// units than it has pixels and leaves a heavier one out. SPEC-D.7.8,
    /// what the appendix lets it do and what a page then sees: the
    /// layer's area is the clear colour, the list's 2D part is drawn over
    /// it, and the report is the one with the layer drawn. Headless
    /// rendering draws every layer.
    #[test]
    fn spec_11_3_4_a_window_without_a_gpu_leaves_a_heavy_layer_out() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255, 0, 0])).unwrap();
        let mut sc = scene();
        sc.clear = [0.0, 0.0, 1.0];
        let list = list_of(&sc, &[mesh(1, m3::UNLIT)], |dl| {
            dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0x00FF_00FF).unwrap();
        });
        let ops = vy_dl::decode(&list).unwrap();
        let units = charge(
            &layer(&ops, &images).unwrap(),
            32,
            32,
            1.0,
            crate::raster::raster_budget_units(32, 32),
        )
        .units;
        assert!(units > 32 * 32, "a wall over the window is heavy: {units}");
        let mut text = TextEngine::new();
        let drawn = crate::raster::render(&list, 32, 32, 1.0, &mut text, &images).unwrap();
        assert_eq!(drawn.image.pixel(20, 20), Some([255, 0, 0, 255]));
        let limited = |limit| {
            crate::raster::render_limited(
                &list,
                32,
                32,
                1.0,
                &mut TextEngine::new(),
                &images,
                limit,
            )
            .unwrap()
        };
        // Light enough: drawn, the same picture.
        let (r, fate) = limited(Some(units));
        assert_eq!(fate, crate::LayerFate::Drawn);
        assert_eq!((r.image, r.report), (drawn.image.clone(), drawn.report));
        // One unit too heavy: left out, the 2D part drawn, the same report.
        let (r, fate) = limited(Some(units - 1));
        assert_eq!(fate, crate::LayerFate::LeftOut);
        assert_eq!(r.report, drawn.report);
        assert_eq!(r.image.pixel(20, 20), Some([0, 0, 255, 255]), "clear");
        assert_eq!(r.image.pixel(2, 2), Some([0, 255, 0, 255]), "the 2D part");
        // The renderer of a window: its pixels are the limit, on both
        // paths; headless, the layer is drawn.
        for path in [crate::RasterPath::Reference, crate::RasterPath::Fast] {
            let mut renderer = crate::Renderer::new(path);
            renderer
                .render(&list, 32, 32, 1.0, &mut text, &images)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::Drawn);
            assert_eq!(renderer.image().pixel(20, 20), Some([255, 0, 0, 255]));
            renderer.set_light_layers_only(true);
            let report = renderer
                .render(&list, 32, 32, 1.0, &mut text, &images)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::LeftOut, "{path:?}");
            assert_eq!(report, drawn.report);
            assert_eq!(renderer.image().pixel(20, 20), Some([0, 0, 255, 255]));
        }
        // A small quad in the middle is light: drawn in the window too.
        let mut small = ImageCache::empty(0);
        let e = 2.0 / 32.0;
        small
            .models
            .add(quad(
                [[-e, -e, 1.0], [e, -e, 1.0], [e, e, 1.0], [-e, e, 1.0]],
                [0.0, 0.0, -1.0],
                [255, 0, 0],
            ))
            .unwrap();
        let light = list_of(&sc, &[mesh(1, m3::UNLIT)], |_| {});
        let mut renderer = crate::Renderer::new(crate::RasterPath::Fast);
        renderer.set_light_layers_only(true);
        renderer
            .render(&light, 32, 32, 1.0, &mut text, &small)
            .unwrap();
        assert_eq!(renderer.info().layer, crate::LayerFate::Drawn);
        assert!(renderer.report().units <= 32 * 32);
        assert_eq!(renderer.image().pixel(16, 16), Some([255, 0, 0, 255]));
        // A list without a layer, and one whose SCENE breaks SPEC-D.6.1,
        // which nobody draws (SPEC-D.6.3): no layer, drawn or left out.
        let flat = {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0x00FF_00FF).unwrap();
            dl.end().unwrap();
            dl.bytes().to_vec()
        };
        let mut broken = light.clone();
        // focal, the 13th value after the opcode, made 0.
        broken[1 + 4 * 12..1 + 4 * 13].copy_from_slice(&0.0f32.to_le_bytes());
        for list in [&flat, &broken] {
            renderer
                .render(list, 32, 32, 1.0, &mut text, &small)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::None);
        }
    }

    /// SPEC-11.3.4, SPEC-9.3.3: a `LOOK` costs two units a pixel, more
    /// than a window has pixels, so a layer in linear light needs a GPU in
    /// a window. Left out it is `clear` as it stands, with no light, glow
    /// or curve made for it (granskning 0078, fynd 4); the 2D
    /// part and the report are as when it is drawn.
    #[test]
    fn spec_11_3_4_a_layer_with_a_look_needs_a_gpu_in_a_window() {
        let mut small = ImageCache::empty(0);
        let e = 2.0 / 32.0;
        small
            .models
            .add(quad(
                [[-e, -e, 1.0], [e, -e, 1.0], [e, e, 1.0], [-e, e, 1.0]],
                [0.0, 0.0, -1.0],
                [255, 0, 0],
            ))
            .unwrap();
        let mut sc = scene();
        sc.clear = [0.2, 0.5, 1.0];
        let look = Look {
            bloom: 0.5,
            bloom_from: 0.5,
            ..no_look()
        };
        let list = list_of(&sc, &[mesh(1, m3::UNLIT)], |dl| {
            dl.look(&look).unwrap();
            dl.rect(0.0, 0.0, 8.0, 8.0, 0.0, 0x00FF_00FF).unwrap();
        });
        let mut text = TextEngine::new();
        let drawn = crate::raster::render(&list, 32, 32, 1.0, &mut text, &small).unwrap();
        assert!(drawn.report.units > 32 * 32, "{:?}", drawn.report);
        let clear = Some([51, 128, 255, 255]);
        assert_ne!(drawn.image.pixel(30, 30), clear, "drawn: through the curve");
        for path in [crate::RasterPath::Reference, crate::RasterPath::Fast] {
            let mut renderer = crate::Renderer::new(path);
            renderer.set_light_layers_only(true);
            let report = renderer
                .render(&list, 32, 32, 1.0, &mut text, &small)
                .unwrap();
            assert_eq!(renderer.info().layer, crate::LayerFate::LeftOut, "{path:?}");
            assert_eq!(report, drawn.report);
            assert_eq!(renderer.image().pixel(30, 30), clear, "{path:?}");
            assert_eq!(renderer.image().pixel(16, 16), clear, "{path:?}");
            assert_eq!(renderer.image().pixel(2, 2), Some([0, 255, 0, 255]));
        }
    }

    // ---- ABI 1.5: light, glass and the layer in linear light ----

    fn glass(model: u32, opacity: f32, flags: i32) -> vy_dl::Glass {
        vy_dl::Glass {
            model,
            matrix: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            image: 0,
            tint: [1.0; 3],
            gloss: 0.0,
            opacity,
            flags: flags as u8,
        }
    }

    fn no_look() -> Look {
        Look {
            exposure: 1.0,
            bloom: 0.0,
            bloom_from: 1.0,
            haze: 0.0,
        }
    }

    /// The reference's picture of `scene` with `models`: `meshes`, then
    /// `look`, `lights` and `glass`, in a 32 x 32 window.
    fn draw_h(
        scene: &Scene,
        models: Vec<Model>,
        meshes: &[Mesh],
        look: Option<Look>,
        lights: &[Light],
        glass: &[vy_dl::Glass],
    ) -> RgbaImage {
        let mut images = ImageCache::empty(0);
        for m in models {
            images.models.add(m).unwrap();
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(scene).unwrap();
        for m in meshes {
            dl.mesh(m, 2, 4).unwrap();
        }
        if let Some(l) = look {
            dl.look(&l).unwrap();
        }
        for l in lights {
            dl.light(l).unwrap();
        }
        for g in glass {
            dl.glass(g, 2, 4).unwrap();
        }
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image
    }

    fn dark() -> Scene {
        let mut sc = scene();
        sc.sun = [0.0; 3];
        sc.sky = [0.0; 3];
        sc.ground = [0.0; 3];
        sc
    }

    /// SPEC-H.3.1: in the dark, a white wall is lit by a light before it,
    /// `color · w · max(0, n·l)` with `w = max(0, 1 − (d / reach)^4)^2 /
    /// (1 + d^2)`: at the middle about 0.49 of white; it fades towards the
    /// edges, nothing reaches past `reach`, and an unlit wall is not lit.
    #[test]
    fn spec_h_3_1_a_light_lights_what_is_near_it() {
        let li = Light {
            at: [0.0, 0.0, 4.0],
            color: [1.0, 1.0, 1.0],
            reach: 3.0,
        };
        let lit = draw_h(
            &dark(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, 0)],
            None,
            &[li],
            &[],
        );
        let centre = lit.pixel(16, 16).unwrap()[0];
        // d is a little over 1 in the pixel's middle: w just under 0.488.
        assert!((122..=125).contains(&centre), "{centre}");
        assert!(lit.pixel(1, 1).unwrap()[0] < centre);
        let far = Light { reach: 0.9, ..li };
        let none = draw_h(
            &dark(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, 0)],
            None,
            &[far],
            &[],
        );
        assert_eq!(none.pixel(16, 16), Some([0, 0, 0, 255]));
        let unlit = draw_h(
            &dark(),
            vec![wall(5.0, [100; 3])],
            &[mesh(1, m3::UNLIT)],
            None,
            &[li],
            &[],
        );
        assert_eq!(unlit.pixel(16, 16), Some([100, 100, 100, 255]));
        // Behind the wall it lights nothing of the side the eye sees.
        let behind = Light {
            at: [0.0, 0.0, 6.0],
            ..li
        };
        let back = draw_h(
            &dark(),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, 0)],
            None,
            &[behind],
            &[],
        );
        assert_eq!(back.pixel(16, 16), Some([0, 0, 0, 255]));
    }

    /// SPEC-H.3.1: a light's weight is never more than 1, and a light at
    /// the point adds nothing (its direction has no length).
    #[test]
    fn spec_h_3_1_a_light_s_weight_is_at_most_one() {
        let li = Light {
            at: [0.0, 0.0, 0.0],
            color: [64.0; 3],
            reach: 1_048_576.0,
        };
        let mut c = [0.0f32; 3];
        lit_by(
            &mut c,
            &li,
            [0.0; 3],
            [0.0, 0.0, -1.0],
            [0.0, 0.0, -1.0],
            [1.0; 3],
            [1.0; 3],
            128.0,
            None,
        );
        assert_eq!(c, [0.0; 3]);
        for k in 0..2000 {
            let d = k as f32 * 0.01 + 1e-6;
            let mut c = [0.0f32; 3];
            let li = Light {
                at: [0.0, 0.0, -d],
                color: [1.0; 3],
                reach: 5.0,
            };
            lit_by(
                &mut c,
                &li,
                [0.0; 3],
                [0.0, 0.0, -1.0],
                [0.0, 0.0, -1.0],
                [1.0; 3],
                [0.0; 3],
                8.0,
                None,
            );
            assert!(c[0] <= 1.0 && c[0] >= 0.0, "{d}: {c:?}");
            if d >= 5.0 {
                assert_eq!(c[0], 0.0, "{d}");
            }
        }
    }

    /// SPEC-H.3.2: glass is laid over what is behind it: half of white
    /// over red, light added over red, nothing over what is nearer than it,
    /// and two panes each over the other, since glass leaves the depth.
    #[test]
    fn spec_h_3_2_glass_lies_over_what_is_behind_it() {
        let red = || wall(5.0, [255, 0, 0]);
        let pane = |z: f32, rgb: [u8; 3]| wall(z, rgb);
        let half = draw_h(
            &dark(),
            vec![red(), pane(3.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            None,
            &[],
            &[glass(2, 0.5, m3::UNLIT)],
        );
        assert_eq!(half.pixel(16, 16), Some([255, 128, 128, 255]));
        let added = draw_h(
            &dark(),
            vec![red(), pane(3.0, [0, 128, 0])],
            &[mesh(1, m3::UNLIT)],
            None,
            &[],
            &[glass(2, 1.0, m3::UNLIT | m3::ADDITIVE)],
        );
        assert_eq!(added.pixel(16, 16), Some([255, 128, 0, 255]));
        let hidden = draw_h(
            &dark(),
            vec![red(), pane(7.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            None,
            &[],
            &[glass(2, 0.5, m3::UNLIT)],
        );
        assert_eq!(hidden.pixel(16, 16), Some([255, 0, 0, 255]));
        // Two panes of half white over black, the nearer laid first: each
        // goes over the other, the sample rounded to 8 bits between.
        let two = draw_h(
            &dark(),
            vec![wall(5.0, [0; 3]), pane(3.0, [255; 3]), pane(4.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            None,
            &[],
            &[glass(2, 0.5, m3::UNLIT), glass(3, 0.5, m3::UNLIT)],
        );
        let first = (0.5f32 * 255.0).round() / 255.0;
        let second = ((0.5 + first * 0.5) * 255.0).round() as u8;
        assert_eq!(two.pixel(16, 16), Some([second, second, second, 255]));
        // Without a LOOK the colour is held to 0-1 before it is laid
        // (SPEC-D.7.6): a pane four times white at half is half white.
        let mut bright = glass(2, 0.5, m3::UNLIT);
        bright.tint = [4.0; 3];
        let held = draw_h(
            &dark(),
            vec![wall(5.0, [0; 3]), pane(3.0, [255; 3])],
            &[mesh(1, m3::UNLIT)],
            None,
            &[],
            &[bright],
        );
        assert_eq!(held.pixel(16, 16), Some([128, 128, 128, 255]));
        // A pane in the image's alpha: a white image a quarter opaque, at
        // full opacity, over black is a quarter white.
        let mut images = ImageCache::empty(2);
        assert!(images.set_decoded(
            1,
            RgbaImage {
                width: 2,
                height: 2,
                data: [255, 255, 255, 64].repeat(4),
            }
        ));
        images.models.add(wall(5.0, [0; 3])).unwrap();
        images.models.add(pane(3.0, [255; 3])).unwrap();
        let mut quarter = glass(2, 1.0, m3::UNLIT);
        quarter.image = 1;
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&dark()).unwrap();
        dl.mesh(&mesh(1, m3::UNLIT), 2, 4).unwrap();
        dl.glass(&quarter, 2, 4).unwrap();
        dl.end().unwrap();
        let drawn = crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &images)
            .unwrap()
            .image;
        assert_eq!(drawn.pixel(16, 16), Some([64, 64, 64, 255]));
    }

    /// SPEC-H.3.3: in linear light a sample holds at most 65 504, the
    /// largest half float and what the GPU's frame holds, also when glass
    /// adds to it (granskning 0078, fynd 3). 2048 panes of 64 add 131 072;
    /// the pixel is 65 504 through the exposure.
    #[test]
    fn spec_h_3_3_a_sample_holds_at_most_a_half_float() {
        let n = 2048u16;
        let mut stack = wall(3.0, [255; 3]);
        let one = stack.clone();
        for k in 1..n {
            stack.positions.extend(&one.positions);
            stack.normals.extend(&one.normals);
            stack.uvs.extend(&one.uvs);
            stack.colors.extend(&one.colors);
            stack.indices.extend(one.indices.iter().map(|i| i + 4 * k));
        }
        stack.len = 8 + u64::from(n) * (4 * 36 + 12);
        let mut pane = glass(2, 1.0, m3::UNLIT | m3::ADDITIVE);
        pane.tint = [64.0; 3];
        let exposure = 1.0 / 65_536.0;
        let look = Look {
            exposure,
            ..no_look()
        };
        let drawn = draw_h(
            &dark(),
            vec![wall(5.0, [0; 3]), stack],
            &[mesh(1, m3::UNLIT)],
            Some(look),
            &[],
            &[pane],
        );
        let want = tone(LINEAR_MOST * exposure);
        assert_ne!(want, tone(131_072.0 * exposure));
        assert_eq!(drawn.pixel(16, 16), Some([want, want, want, 255]));
    }

    /// SPEC-H.3.3, SPEC-H.3.5: with a `LOOK` the colours are sRGB read as
    /// linear light, and the pixel goes through the curve: an unlit wall
    /// of 128 is the curve of 128's light, not 128.
    #[test]
    fn spec_h_3_3_a_look_draws_in_linear_light() {
        let wall128 = draw_h(
            &dark(),
            vec![wall(5.0, [128; 3])],
            &[mesh(1, m3::UNLIT)],
            Some(no_look()),
            &[],
            &[],
        );
        let want = tone(srgb_to_linear(128));
        assert_eq!(wall128.pixel(16, 16), Some([want, want, want, 255]));
        assert_ne!(want, 128);
        // Twice the exposure is the curve of twice the light.
        let brighter = draw_h(
            &dark(),
            vec![wall(5.0, [128; 3])],
            &[mesh(1, m3::UNLIT)],
            Some(Look {
                exposure: 2.0,
                ..no_look()
            }),
            &[],
            &[],
        );
        let want2 = tone(2.0 * srgb_to_linear(128));
        assert_eq!(brighter.pixel(16, 16), Some([want2, want2, want2, 255]));
        // The clear colour goes through the curve too.
        let mut sc = dark();
        sc.clear = [0.5, 0.0, 0.0];
        let empty = draw_h(&sc, vec![], &[], Some(no_look()), &[], &[]);
        assert_eq!(empty.pixel(3, 3), Some([tone(0.5), 0, 0, 255]));
        // The fog shines towards the sun: a wall fully in fog, the sun
        // straight ahead.
        let mut sc = dark();
        sc.sun_dir = [0.0, 0.0, 1.0];
        sc.sun = [1.0, 1.0, 1.0];
        sc.fog = [0.1, 0.1, 0.1];
        sc.fog_start = 0.0;
        sc.fog_full = 1.0;
        sc.fog_most = 1.0;
        let hazy = draw_h(
            &sc,
            vec![wall(5.0, [0; 3])],
            &[mesh(1, m3::UNLIT)],
            Some(Look {
                haze: 0.5,
                ..no_look()
            }),
            &[],
            &[],
        );
        let p = hazy.pixel(16, 16).unwrap()[0];
        assert!(p > tone(0.1), "{p}");
        // A glossy wall in the sky's light shines more in linear light.
        let mut sc = dark();
        sc.sky = [1.0; 3];
        sc.ground = [1.0; 3];
        let mut glossy = mesh(1, 0);
        glossy.gloss = 1.0;
        let flat = draw_h(
            &sc,
            vec![wall(5.0, [0; 3])],
            &[glossy],
            Some(no_look()),
            &[],
            &[],
        );
        assert!(flat.pixel(16, 16).unwrap()[0] > 0, "the sky in it");
    }

    /// SPEC-H.3.3: the sky shines in a surface as much as it shines: a
    /// glossy floor seen at a flat angle mirrors the sky, a matte one
    /// (gloss 0,04) only as much as straight on.
    #[test]
    fn spec_h_3_3_the_sky_shines_as_the_surface_shines() {
        let mut sc = dark();
        sc.sky = [1.0; 3];
        // A floor under the eye, seen at a flat angle down the window.
        let floor = quad(
            [
                [-20.0, -1.0, 1.0],
                [20.0, -1.0, 1.0],
                [20.0, -1.0, 80.0],
                [-20.0, -1.0, 80.0],
            ],
            [0.0, 1.0, 0.0],
            [0; 3],
        );
        let draw = |gloss: f32| {
            let mut m = mesh(1, 0);
            m.gloss = gloss;
            draw_h(&sc, vec![floor.clone()], &[m], Some(no_look()), &[], &[])
                .pixel(16, 17)
                .unwrap()[0]
        };
        let (matte, glossy) = (draw(0.04), draw(1.0));
        assert!(matte <= tone(0.04 * 0.04 * 1.0) + 1, "{matte}");
        assert!(glossy > 4 * matte.max(1), "{glossy} {matte}");
    }

    /// SPEC-H.3.4: the glow spreads what is brighter than `bloom_from` to
    /// the pixels round it, and without glow they stay dark.
    #[test]
    fn spec_h_3_4_the_glow_spreads_what_is_bright() {
        let spot = quad(
            [
                [-0.2, -0.2, 2.0],
                [0.2, -0.2, 2.0],
                [0.2, 0.2, 2.0],
                [-0.2, 0.2, 2.0],
            ],
            [0.0, 0.0, -1.0],
            [255; 3],
        );
        let mut bright = mesh(1, m3::UNLIT);
        bright.tint = [2.0; 3];
        let glow = Look {
            bloom: 1.0,
            bloom_from: 1.0,
            ..no_look()
        };
        let with = draw_h(&dark(), vec![spot.clone()], &[bright], Some(glow), &[], &[]);
        let without = draw_h(&dark(), vec![spot], &[bright], Some(no_look()), &[], &[]);
        // The spot covers 12.8 pixels across the middle; four pixels
        // beside it nothing is drawn.
        assert_eq!(without.pixel(16, 4), Some([0, 0, 0, 255]));
        assert!(with.pixel(16, 4).unwrap()[0] > 0);
        assert!(with.pixel(16, 16).unwrap()[0] >= without.pixel(16, 16).unwrap()[0]);
    }

    /// SPEC-H.3.5: the curve ends in 8 bits: black is 0, anything very
    /// bright 255, and it never falls as the light grows.
    #[test]
    fn spec_h_3_5_the_curve_ends_in_eight_bits() {
        assert_eq!(tone(0.0), 0);
        assert_eq!(tone(-1.0), 0);
        assert_eq!(tone(f32::NAN), 0);
        assert_eq!(tone(1e9), 255);
        let mut last = 0;
        for k in 0..10_000 {
            let t = tone(k as f32 / 1000.0);
            assert!(t >= last, "{k}");
            last = t;
        }
        assert_eq!(srgb_to_linear(0), 0.0);
        assert_eq!(srgb_to_linear(255), 1.0);
    }

    /// SPEC-H.2.6: the drawer trusts no list. Out of order, too many or
    /// out of range, the layer is not drawn; a GLASS whose model is not
    /// there is not drawn, and the rest is.
    #[test]
    fn spec_h_2_6_the_drawer_trusts_no_list() {
        let white_canvas = |img: &RgbaImage| img.data.iter().all(|&b| b == 255);
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255, 0, 0])).unwrap();
        images.models.add(wall(3.0, [255; 3])).unwrap();
        let render = |bytes: &[u8]| {
            crate::raster::render(bytes, 32, 32, 1.0, &mut TextEngine::new(), &images)
                .unwrap()
                .image
        };
        let mut sc_dl = DisplayList::new();
        sc_dl.begin().unwrap();
        sc_dl.scene(&scene()).unwrap();
        let scene_op = sc_dl.bytes().to_vec();
        // Each op's bytes, cut from a list that has a SCENE before it.
        let op_of = |f: &dyn Fn(&mut DisplayList)| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.scene(&scene()).unwrap();
            f(&mut dl);
            dl.bytes()[vy_dl::SCENE_BYTES..].to_vec()
        };
        let mesh_op = op_of(&|dl| dl.mesh(&mesh(1, m3::UNLIT), 2, 4).unwrap());
        let look_op = op_of(&|dl| dl.look(&no_look()).unwrap());
        let li = Light {
            at: [0.0; 3],
            color: [1.0; 3],
            reach: 1.0,
        };
        let light_op = op_of(&|dl| dl.light(&li).unwrap());
        let glass_op =
            |model: u32| op_of(&|dl| dl.glass(&glass(model, 0.5, m3::UNLIT), 2, 4).unwrap());
        let list = |ops: &[Vec<u8>]| {
            let mut b = scene_op.clone();
            for o in ops {
                b.extend_from_slice(o);
            }
            b.push(vy_abi::op::END);
            b
        };
        let good = render(&list(&[mesh_op.clone(), light_op.clone(), glass_op(2)]));
        assert_eq!(good.pixel(16, 16), Some([255, 128, 128, 255]));
        for (i, ops) in [
            vec![look_op.clone(), mesh_op.clone()],
            vec![light_op.clone(), look_op.clone()],
            vec![look_op.clone(), look_op.clone()],
            vec![glass_op(2), light_op.clone()],
            vec![glass_op(2), mesh_op.clone()],
            vec![mesh_op.clone(); 1]
                .into_iter()
                .chain(core::iter::repeat_n(light_op.clone(), 17))
                .collect(),
        ]
        .iter()
        .enumerate()
        {
            assert!(white_canvas(&render(&list(ops))), "list {i}");
        }
        // A LOOK or LIGHT out of range, written as a forged tab would.
        let mut bad_look = look_op.clone();
        bad_look[1..5].copy_from_slice(&0.0f32.to_le_bytes());
        assert!(white_canvas(&render(&list(&[mesh_op.clone(), bad_look]))));
        let mut bad_light = light_op.clone();
        bad_light[25..29].copy_from_slice(&0.0f32.to_le_bytes());
        assert!(white_canvas(&render(&list(&[mesh_op.clone(), bad_light]))));
        // An op of the 3D part after a RECT.
        let mut b = list(std::slice::from_ref(&mesh_op));
        b.pop();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.rect(0.0, 0.0, 1.0, 1.0, 0.0, 0).unwrap();
        b.extend_from_slice(dl.bytes());
        b.extend_from_slice(&glass_op(2));
        b.push(vy_abi::op::END);
        assert!(white_canvas(&render(&b)));
        // A GLASS whose model is not there, or whose opacity is out of
        // range, is not drawn; the rest is.
        let missing = render(&list(&[mesh_op.clone(), glass_op(9)]));
        assert_eq!(missing.pixel(16, 16), Some([255, 0, 0, 255]));
        let mut bad_glass = glass_op(2);
        bad_glass[71..75].copy_from_slice(&1.5f32.to_le_bytes());
        let bad = render(&list(&[mesh_op.clone(), bad_glass]));
        assert_eq!(bad.pixel(16, 16), Some([255, 0, 0, 255]));
    }

    /// SPEC-H.2.7, SPEC-9.3.3: a GLASS is charged as a MESH that does not
    /// cast, after the MESH; the LOOK and the LIGHT with the SCENE. What
    /// does not fit is cut where it stands in the list.
    #[test]
    fn spec_h_2_7_glass_is_charged_and_cut_like_mesh() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255, 0, 0])).unwrap();
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        dl.scene(&scene()).unwrap();
        dl.mesh(&mesh(1, m3::UNLIT), 2, 4).unwrap();
        dl.look(&no_look()).unwrap();
        for g in 0..3 {
            dl.glass(&glass(1, 0.5 + 0.1 * g as f32, m3::UNLIT), 2, 4)
                .unwrap();
        }
        dl.end().unwrap();
        let ops = vy_dl::decode(dl.bytes()).unwrap();
        let lay = layer(&ops, &images).unwrap();
        // With the LOOK each costs an eighth of its boxes (SPEC-9.3.3).
        let each = OP_UNITS + 2 * 32 * 32 / LOOK_BOX_SHARE;
        let head = OP_UNITS + OP_UNITS + LOOK_UNITS_PER_PIXEL * 32 * 32;
        let all = charge(&lay, 32, 32, 1.0, u64::MAX);
        assert_eq!(
            all,
            Charge {
                meshes: 4,
                units: head + 4 * each,
                cut: None
            }
        );
        let two = charge(&lay, 32, 32, 1.0, head + 3 * each - 1);
        // The MESH and the first GLASS fit; the second GLASS, op 4, does not.
        assert_eq!(
            two,
            Charge {
                meshes: 2,
                units: head + 2 * each,
                cut: Some(4)
            }
        );
    }

    /// SPEC-9.3.3: a polygon of a lit mesh costs `(4 + k) / 4` of its box
    /// with `k` the lights that reach its triangle, nearer the box about
    /// its corners than their reach; an unlit mesh's polygons cost their
    /// box. A light that reaches nothing costs only its op (granskning
    /// 0079, fynd 1).
    #[test]
    fn spec_9_3_3_lights_raise_what_a_lit_pixel_costs() {
        let mut images = ImageCache::empty(0);
        images.models.add(wall(5.0, [255; 3])).unwrap();
        // The wall lies at z = 5, from -9 to 9 in x and y.
        let units = |flags: i32, near: usize, far: usize| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.scene(&scene()).unwrap();
            dl.mesh(&mesh(1, flags), 2, 4).unwrap();
            for k in 0..near + far {
                // Half a metre before the wall, or a metre and a half
                // before it with a reach of one and a half: just short.
                let (z, reach) = if k < near { (4.5, 1.0) } else { (3.5, 1.5) };
                dl.light(&Light {
                    at: [0.0, 0.0, z],
                    color: [1.0; 3],
                    reach,
                })
                .unwrap();
            }
            dl.end().unwrap();
            let ops = vy_dl::decode(dl.bytes()).unwrap();
            let lay = layer(&ops, &images).unwrap();
            charge(&lay, 32, 32, 1.0, u64::MAX).units
        };
        let boxes = 2 * 32 * 32;
        assert_eq!(units(0, 0, 0), 2 * OP_UNITS + boxes);
        assert_eq!(units(0, 4, 0), 2 * OP_UNITS + 4 * OP_UNITS + 2 * boxes);
        assert_eq!(units(0, 16, 0), 2 * OP_UNITS + 16 * OP_UNITS + 5 * boxes);
        assert_eq!(
            units(m3::UNLIT, 16, 0),
            2 * OP_UNITS + 16 * OP_UNITS + boxes
        );
        // Out of reach: the op, and nothing of the wall.
        assert_eq!(units(0, 0, 4), 2 * OP_UNITS + 4 * OP_UNITS + boxes);
        assert_eq!(units(0, 4, 12), 2 * OP_UNITS + 16 * OP_UNITS + 2 * boxes);
        // The box is the triangle's: a light beside a corner of it, out
        // of reach of the rest, reaches it.
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let at = |at: [f32; 3], reach: f32| Light {
            at,
            color: [1.0; 3],
            reach,
        };
        assert_eq!(
            reaching(
                &[
                    at([1.5, 1.5, 0.0], 0.8),
                    at([1.5, 1.5, 0.0], 0.7),
                    at([0.5, 0.5, -2.0], 2.0),
                    at([0.5, 0.5, -2.0], 2.1),
                ],
                tri
            ),
            0b1001
        );
        // The triangle's box, not the mesh's: of two triangles, one left
        // and one right of the middle, a light by one makes only that one
        // dearer, and what the two such lights add is what one by both
        // adds.
        let mut two = ImageCache::empty(0);
        let half = |x0: f32, x1: f32| [[x0, -4.0, 5.0], [x1, -4.0, 5.0], [x0, 4.0, 5.0]];
        let (l, r) = (half(-9.0, -1.0), half(9.0, 1.0));
        two.models
            .add(Model {
                positions: [l, r].concat(),
                normals: vec![[0.0, 0.0, -1.0]; 6],
                uvs: vec![[0.0; 2]; 6],
                colors: vec![[255; 3]; 6],
                indices: vec![0, 1, 2, 3, 5, 4],
                len: 8 + 6 * 36 + 12,
                skin: None,
            })
            .unwrap();
        let with = |lights: &[Light]| {
            let mut dl = DisplayList::new();
            dl.begin().unwrap();
            dl.scene(&scene()).unwrap();
            dl.mesh(&mesh(1, 0), 2, 4).unwrap();
            for l in lights {
                dl.light(l).unwrap();
            }
            dl.end().unwrap();
            let ops = vy_dl::decode(dl.bytes()).unwrap();
            charge(&layer(&ops, &two).unwrap(), 32, 32, 1.0, u64::MAX).units
                - lights.len() as u64 * OP_UNITS
        };
        let none = with(&[]);
        let left = with(&[at([-5.0, 0.0, 4.5], 1.0)]);
        let right = with(&[at([5.0, 0.0, 4.5], 1.0)]);
        let both = with(&[at([0.0, 0.0, 4.5], 1.5)]);
        assert!(left > none && right > none, "{left} {right} {none}");
        assert!(left < both && right < both, "{left} {right} {both}");
        assert_eq!((left - none) + (right - none), both - none);
    }

    // ---- ABI 1.6 (appendix I) ----

    fn shade_of(ao: f32, soft: u8, sharp: u8, shafts: f32) -> Shade {
        Shade {
            ao_radius: 1.0,
            ao_strength: ao,
            soft,
            sharp,
            shafts,
        }
    }

    /// A floor at `y`, from `z0` to `z1`, facing up.
    fn floor(y: f32, z0: f32, z1: f32, rgb: [u8; 3]) -> Model {
        quad(
            [[-9.0, y, z0], [9.0, y, z0], [9.0, y, z1], [-9.0, y, z1]],
            [0.0, 1.0, 0.0],
            rgb,
        )
    }

    /// The reference's picture with the ops of `ops` after the `SCENE`,
    /// in a 32 x 32 window, and the layer it made.
    fn draw_ops(models: Vec<Model>, images: Vec<RgbaImage>, ops: Vec<Op>) -> RgbaImage {
        let mut cache = ImageCache::empty(images.len());
        for m in models {
            cache.models.add(m).unwrap();
        }
        for (i, img) in images.into_iter().enumerate() {
            assert!(cache.set_decoded(i as u16 + 1, img));
        }
        let mut dl = DisplayList::new();
        dl.begin().unwrap();
        for op in &ops {
            match op {
                Op::Scene(sc) => dl.scene(sc).unwrap(),
                Op::Mesh(m) => dl.mesh(m, 2, 4).unwrap(),
                Op::Look(l) => dl.look(l).unwrap(),
                Op::Light(l) => dl.light(l).unwrap(),
                Op::Shade(sh) => dl.shade(sh).unwrap(),
                Op::Grade(g) => dl.grade(g).unwrap(),
                Op::Relief(r) => dl.relief(r).unwrap(),
                Op::Glass(g) => dl.glass(g, 2, 4).unwrap(),
                other => panic!("{other:?}"),
            }
        }
        dl.end().unwrap();
        crate::raster::render(dl.bytes(), 32, 32, 1.0, &mut TextEngine::new(), &cache)
            .unwrap()
            .image
    }

    /// The pass before the layer of `ops` with `models`.
    fn depths_of(models: Vec<Model>, ops: &[Op]) -> Depths {
        let mut cache = ImageCache::empty(0);
        for m in models {
            cache.models.add(m).unwrap();
        }
        let layer = layer(ops, &cache).unwrap();
        Depths::draw(&layer.meshes, layer.scene, 32, 32, 1.0, Some(&layer))
    }

    /// SPEC-I.3.1: the pass keeps, at each pixel's centre, the nearest lit
    /// MESH's depth and its normal in the eye, turned towards the eye; an
    /// unlit MESH and a GLASS are not in it, and where nothing is there is
    /// no surface.
    #[test]
    fn spec_i_3_1_the_pass_keeps_the_nearest_surface_at_each_centre() {
        let small = quad(
            [
                [-0.3, -0.3, 3.0],
                [0.3, -0.3, 3.0],
                [0.3, 0.3, 3.0],
                [-0.3, 0.3, 3.0],
            ],
            // Facing away from the eye: turned towards it in the pass.
            [0.0, 0.0, 1.0],
            [255; 3],
        );
        let ops = [
            Op::Scene(scene()),
            Op::Mesh(mesh(1, 0)),
            Op::Mesh(mesh(2, 0)),
            Op::Mesh(mesh(3, m3::UNLIT)),
            Op::Look(no_look()),
            Op::Glass(glass(3, 0.5, 0)),
        ];
        let near_unlit = quad(
            [
                [-9.0, -9.0, 1.0],
                [9.0, -9.0, 1.0],
                [9.0, 9.0, 1.0],
                [-9.0, 9.0, 1.0],
            ],
            [0.0, 0.0, -1.0],
            [255; 3],
        );
        let d = depths_of(vec![wall(5.0, [255; 3]), small, near_unlit], &ops);
        let at = |x: usize, y: usize| (d.z[y * 32 + x], d.n[y * 32 + x]);
        let (z, n) = at(16, 16);
        assert!((z - 3.0).abs() < 1e-5, "{z}");
        assert_eq!(n, [0.0, 0.0, -1.0]);
        let (z, n) = at(1, 1);
        assert!((z - 5.0).abs() < 1e-5, "{z}");
        assert_eq!(n, [0.0, 0.0, -1.0]);
        // Nothing lit at all: no surface anywhere.
        let ops = [
            Op::Scene(scene()),
            Op::Mesh(mesh(1, m3::UNLIT)),
            Op::Look(no_look()),
        ];
        let d = depths_of(vec![wall(5.0, [255; 3])], &ops);
        assert!(d.z.iter().all(|z| z.is_infinite()));
    }

    /// SPEC-I.3.2, SPEC-I.3.3: a wall alone has no corner: every point
    /// round it lies before it, and the picture is the one without a
    /// SHADE. Where a floor meets it the sky's light is less, near the
    /// corner most, on the wall and on the floor; the sun's is not.
    #[test]
    fn spec_i_3_2_corners_are_darker() {
        let mut sc = scene();
        sc.sun = [0.0; 3];
        sc.sky = [0.6; 3];
        sc.ground = [0.6; 3];
        let look = no_look();
        let with = |shade: Option<Shade>, models: Vec<Model>, meshes: &[Mesh]| {
            let mut ops = vec![Op::Scene(sc)];
            ops.extend(meshes.iter().map(|m| Op::Mesh(*m)));
            ops.push(Op::Look(look));
            ops.extend(shade.map(Op::Shade));
            draw_ops(models, Vec::new(), ops)
        };
        let alone = with(None, vec![wall(5.0, [255; 3])], &[mesh(1, 0)]);
        let shaded = with(
            Some(shade_of(1.0, 0, 1, 0.0)),
            vec![wall(5.0, [255; 3])],
            &[mesh(1, 0)],
        );
        assert_eq!(alone.data, shaded.data, "a flat wall has no corner");
        let corner = || vec![wall(5.0, [255; 3]), floor(-1.0, 1.0, 5.0, [255; 3])];
        let meshes = [mesh(1, 0), mesh(2, 0)];
        let open = with(None, corner(), &meshes);
        let dark = with(Some(shade_of(1.0, 0, 1, 0.0)), corner(), &meshes);
        // The corner's line lies at row 16 + 32 / 5 = 22.4.
        let lum = |img: &RgbaImage, y: u32| img.pixel(16, y).unwrap()[0];
        assert!(lum(&dark, 21) < lum(&open, 21), "the wall at the corner");
        assert!(lum(&dark, 23) < lum(&open, 23), "the floor at the corner");
        assert!(lum(&dark, 21) < lum(&dark, 12), "darker nearer the corner");
        assert_eq!(lum(&dark, 4), lum(&open, 4), "far from it nothing");
        // Strength 0: no shadow in corners.
        let none = with(Some(shade_of(0.0, 0, 1, 0.0)), corner(), &meshes);
        assert_eq!(none.data, open.data);
    }

    /// SPEC-I.3.3: the shadow in corners is the mean of the 4 x 4 pixels
    /// from one before to two after, of those with about the same depth.
    #[test]
    fn spec_i_3_3_the_shadow_in_corners_is_smoothed() {
        let (w, h) = (8, 8);
        let mut raw = vec![1.0f32; w * h];
        let mut z = vec![5.0f32; w * h];
        raw[3 * w + 3] = 0.0;
        let a = smooth(&raw, &z, w, h);
        // Every pixel whose 4 x 4 holds (3, 3): x and y from 1 to 4.
        for y in 0..h {
            for x in 0..w {
                let near = (1..=4).contains(&x) && (1..=4).contains(&y);
                let want = if near { 15.0 / 16.0 } else { 1.0 };
                assert!(
                    (a[y * w + x] - want).abs() < 1e-6,
                    "{x} {y} {}",
                    a[y * w + x]
                );
            }
        }
        // A neighbour more than a sixteenth of the depth away is not
        // counted, nor one without a surface.
        z[3 * w + 3] = 6.0;
        let a = smooth(&raw, &z, w, h);
        assert_eq!(a[3 * w + 4], 1.0);
        assert_eq!(a[3 * w + 3], 0.0, "itself alone");
        z[3 * w + 3] = f32::INFINITY;
        let a = smooth(&raw, &z, w, h);
        assert_eq!((a[3 * w + 3], a[3 * w + 4]), (1.0, 1.0));
    }

    /// SPEC-I.3.4: with `soft` k the shadow is the share of the
    /// (2k + 1)² texels round the point's, weighed by (k + 1 − |i|)·(k + 1 − |j|).
    #[test]
    fn spec_i_3_4_soft_shadows_weigh_the_texels() {
        let side = SHADOW;
        // Everything to the right of column 1000 is nearer the sun.
        let map: Vec<f32> = (0..side * side)
            .map(|i| if i % side > 1000 { 0.0 } else { 1.0 })
            .collect();
        let at = [1000.5 / side as f32, 0.5, 0.5];
        // k = 1: columns -1, 0 of weights 1, 2 of 1 + 2 + 1.
        assert!((soft_lit(&map, at, 0.0, 1) - 0.75).abs() < 1e-6);
        // k = 2: 1 + 2 + 3 of 9.
        assert!((soft_lit(&map, at, 0.0, 2) - 6.0 / 9.0).abs() < 1e-6);
        // k = 4: 1 + 2 + 3 + 4 + 5 of 25.
        assert!((soft_lit(&map, at, 0.0, 4) - 15.0 / 25.0).abs() < 1e-6);
        // Outside the map, lit.
        assert_eq!(soft_lit(&map, [1.5, 0.5, 0.5], 0.0, 2), 1.0);
        // The point moves further along its normal the softer the shadow:
        // (1.4 + 1.4 k) of a texel of the map's 2 · shadow_r.
        let sc = scene();
        for k in 1..=4i64 {
            let want = (1.4 + 1.4 * k as f32) * sc.shadow_radius / SHADOW as f32;
            assert!(want >= shadow_offset(sc.shadow_radius) - 1e-6);
        }
        // In a picture: a floor in the shadow's edge of a wall above it is
        // softer, more grey levels between lit and dark.
        let mut sc = scene();
        sc.view = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 6.0];
        sc.sun_dir = [0.3, 1.0, 0.0];
        sc.shadow_centre = [0.0; 3];
        // Texels of a fifth of a metre, about a pixel on the ground.
        sc.shadow_radius = 200.0;
        let blocker = quad(
            [
                [0.0, 1.0, -9.0],
                [9.0, 1.0, -9.0],
                [9.0, 1.0, 9.0],
                [0.0, 1.0, 9.0],
            ],
            [0.0, 1.0, 0.0],
            [255; 3],
        );
        let ground = floor(0.0, -9.0, 9.0, [255; 3]);
        let levels = |soft: u8| {
            let ops = vec![
                Op::Scene(sc),
                Op::Mesh(mesh(1, m3::CASTS)),
                Op::Mesh(mesh(2, m3::RECEIVES)),
                Op::Look(no_look()),
                Op::Shade(shade_of(0.0, soft, 1, 0.0)),
            ];
            let img = draw_ops(vec![blocker.clone(), ground.clone()], Vec::new(), ops);
            let mut seen: Vec<u8> = (0..32).map(|x| img.pixel(x, 16).unwrap()[0]).collect();
            seen.sort_unstable();
            seen.dedup();
            seen.len()
        };
        assert!(levels(4) > levels(0), "{} {}", levels(4), levels(0));
    }

    /// SPEC-I.3.5: an image is read K = min(⌈ρ+ / ρ−⌉, M) times along the
    /// derivative that is longer, at λ = log2(ρ+ / K), and the reads are
    /// averaged.
    #[test]
    fn spec_i_3_5_sharp_images_are_read_along_their_stretch() {
        use std::cell::RefCell;
        let seen = RefCell::new(Vec::new());
        let read = |u: f32, v: f32, l: f32| {
            seen.borrow_mut().push((u, v, l));
            [u]
        };
        // ρx = 1, ρy = 8 in an image 32 across: 8 reads along y, λ 0.
        let (got, _) = read_sharp(
            0.5,
            0.5,
            [1.0 / 32.0, 0.0],
            [0.0, 8.0 / 32.0],
            32.0,
            16,
            read,
        );
        let reads = seen.take();
        assert_eq!(reads.len(), 8);
        for (j, (u, v, l)) in reads.iter().enumerate() {
            assert_eq!(*u, 0.5);
            let f = (j as f32 + 0.5) / 8.0 - 0.5;
            assert!((v - (0.5 + f * 0.25)).abs() < 1e-6);
            assert!(l.abs() < 1e-6);
        }
        assert!((got[0] - 0.5).abs() < 1e-6);
        // At most M: 4 reads, λ = log2(8 / 4) = 1.
        read_sharp(
            0.5,
            0.5,
            [1.0 / 32.0, 0.0],
            [0.0, 8.0 / 32.0],
            32.0,
            4,
            read,
        );
        let reads = seen.take();
        assert_eq!(reads.len(), 4);
        assert!(reads.iter().all(|r| (r.2 - 1.0).abs() < 1e-6));
        // Not drawn out: one read; no derivative at all: one, λ −∞.
        read_sharp(
            0.5,
            0.5,
            [2.0 / 32.0, 0.0],
            [0.0, 2.0 / 32.0],
            32.0,
            16,
            read,
        );
        assert_eq!(seen.take().len(), 1);
        read_sharp(0.5, 0.5, [0.0, 0.0], [0.0, 0.0], 32.0, 16, read);
        assert_eq!(seen.take().len(), 1);
        // One of them 0: M reads.
        read_sharp(0.5, 0.5, [0.0, 0.0], [0.0, 1.0 / 32.0], 32.0, 6, read);
        assert_eq!(seen.take().len(), 6);
    }

    /// An image of `side` x `side` of colour `rgb` whose alpha is `height`.
    fn heights(side: u32, rgb: [u8; 3], height: impl Fn(u32, u32) -> u8) -> RgbaImage {
        let mut img = RgbaImage::new(side, side);
        for y in 0..side {
            for x in 0..side {
                let i = ((y * side + x) * 4) as usize;
                img.data[i..i + 3].copy_from_slice(&rgb);
                img.data[i + 3] = height(x, y);
            }
        }
        img
    }

    /// SPEC-I.3.6: the normal of a surface with relief is
    /// normerad(n − d · (h_u · g_u + h_v · g_v)): on a surface where u runs
    /// along x, a height rising along u tilts it back along x; the shadow
    /// keeps the surface's own. A height read from the alpha: a ramp gives
    /// its slope.
    #[test]
    fn spec_i_3_6_relief_turns_the_normal() {
        let n = relief_normal(
            [0.0, 0.0, 1.0],
            0.1,
            [1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
        );
        let want = norm3([-0.1, 0.0, 1.0]);
        for i in 0..3 {
            assert!((n[i] - want[i]).abs() < 1e-6, "{n:?}");
        }
        // No way along the surface: the normal as it is.
        let flat = relief_normal(
            [0.0, 0.0, 1.0],
            0.1,
            [1.0, 1.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
        );
        assert_eq!(flat, [0.0, 0.0, 1.0]);
        // A height that rises 4 a texel along u in an image 16 across.
        let img = heights(16, [255; 3], |x, _| (x * 4) as u8);
        let mips = Mips::new(&img);
        let t = Texels {
            base: &img,
            mips: &mips,
        };
        let s = t.slope(0.5, 0.5, 0.0);
        assert!((s[0] - 4.0 * 16.0 / 255.0).abs() < 1e-4, "{s:?}");
        assert!(s[1].abs() < 1e-6, "{s:?}");
        // In a picture: a wall with bumps under a sun from the side is not
        // one colour; without its RELIEF, or with one that does not hold,
        // it is.
        let mut sc = scene();
        sc.sun_dir = [1.0, 0.0, -0.3];
        // Stripes along u, raised and sunk.
        let bumps = heights(16, [200; 3], |x, _| if (x / 4) % 2 == 0 { 255 } else { 0 });
        let picture = |relief: Option<Relief>| {
            let mut m = mesh(1, 0);
            m.image = 1;
            let mut ops = vec![Op::Scene(sc), Op::Mesh(m), Op::Look(no_look())];
            ops.extend(relief.map(Op::Relief));
            draw_ops(vec![wall(5.0, [255; 3])], vec![bumps.clone()], ops)
        };
        let colours = |img: &RgbaImage| {
            let mut c: Vec<u8> = (0..32).map(|x| img.pixel(x, 16).unwrap()[0]).collect();
            c.sort_unstable();
            c.dedup();
            c.len()
        };
        let flat = picture(None);
        let bumped = picture(Some(Relief {
            image: 1,
            depth: 0.05,
        }));
        eprintln!(
            "flat {:?}",
            (0..32)
                .map(|x| flat.pixel(x, 16).unwrap()[0])
                .collect::<Vec<_>>()
        );
        eprintln!(
            "bump {:?}",
            (0..32)
                .map(|x| bumped.pixel(x, 16).unwrap()[0])
                .collect::<Vec<_>>()
        );
        eprintln!(
            "bumpcol {:?}",
            (0..32)
                .map(|y| bumped.pixel(16, y).unwrap()[0])
                .collect::<Vec<_>>()
        );
        assert!(
            colours(&bumped) > colours(&flat),
            "{} {}",
            colours(&bumped),
            colours(&flat)
        );
        // Image 1 without a relief in the list, as one that does not
        // hold (SPEC-I.2.6), is drawn flat: the same picture.
        assert_eq!(
            picture(None).data,
            flat.data,
            "drawn alike without and with a RELIEF that is not there"
        );
    }

    /// SPEC-I.3.7: the shafts: with no surface anywhere and the sun right
    /// ahead, the middle pixel gets Σ 0.96^i / 32 of the sun; with the sun
    /// behind the eye nothing; a surface over the sun's point hides it.
    #[test]
    fn spec_i_3_7_shafts_come_from_the_sun() {
        let mut sc = scene();
        sc.sun_dir = [0.0, 0.0, 1.0];
        let empty = Depths {
            z: vec![f32::INFINITY; 32 * 32],
            n: vec![[0.0; 3]; 32 * 32],
            unlined: vec![false; 32 * 32],
        };
        let r = shafts(&empty, &sc, 32, 32, 1.0).unwrap();
        let v = norm3([0.5 / 32.0, -0.5 / 32.0, 1.0])[2].powi(128);
        let want: f32 = (0..32).map(|i| 0.96f32.powi(i)).sum::<f32>() * v / 32.0;
        assert!((r[16 * 32 + 16] - want).abs() < 1e-4, "{}", r[16 * 32 + 16]);
        assert!(r[0] < r[16 * 32 + 16]);
        sc.sun_dir = [0.0, 0.0, -1.0];
        assert!(shafts(&empty, &sc, 32, 32, 1.0).is_none());
        sc.sun_dir = [0.0, 0.0, 1.0];
        let covered = Depths {
            z: vec![5.0; 32 * 32],
            n: vec![[0.0, 0.0, -1.0]; 32 * 32],
            unlined: vec![false; 32 * 32],
        };
        let r = shafts(&covered, &sc, 32, 32, 1.0).unwrap();
        assert!(r.iter().all(|&x| x == 0.0));
    }

    /// SPEC-I.3.8: the picture's colour: with saturation 1, contrast 1,
    /// warmth 0 and no vignette the curve alone; saturation 0 is grey;
    /// warmth makes red more and blue less; the vignette darkens the
    /// corners and not the middle.
    #[test]
    fn spec_i_3_8_the_picture_is_finished() {
        let plain = Grade {
            saturation: 1.0,
            contrast: 1.0,
            warmth: 0.0,
            vignette: 0.0,
            sharpen: 0.0,
        };
        for q in [[0.0, 0.1, 0.2], [0.5, 1.0, 4.0], [100.0, 0.02, 0.7]] {
            assert_eq!(graded(q, &plain, 3, 3, 32, 32), q.map(tone));
        }
        let grey = Grade {
            saturation: 0.0,
            ..plain
        };
        let g = graded([0.8, 0.2, 0.1], &grey, 3, 3, 32, 32);
        assert!(g[0] == g[1] && g[1] == g[2], "{g:?}");
        let warm = Grade {
            warmth: 1.0,
            ..plain
        };
        let w = graded([0.3; 3], &warm, 3, 3, 32, 32);
        let p = graded([0.3; 3], &plain, 3, 3, 32, 32);
        assert!(w[0] > p[0] && w[2] < p[2] && w[1] == p[1], "{w:?} {p:?}");
        let dark = Grade {
            vignette: 1.0,
            ..plain
        };
        assert!(graded([0.5; 3], &dark, 0, 0, 32, 32)[0] < p[0] + 40);
        assert!(
            graded([0.5; 3], &dark, 0, 0, 32, 32)[0] < graded([0.5; 3], &plain, 0, 0, 32, 32)[0]
        );
        let middle = graded([0.5; 3], &dark, 16, 16, 32, 32)[0];
        let unmoved = graded([0.5; 3], &plain, 16, 16, 32, 32)[0];
        assert!(unmoved - middle <= 1, "{middle} {unmoved}");
        let hard = Grade {
            contrast: 2.0,
            ..plain
        };
        assert!(
            graded([0.05; 3], &hard, 3, 3, 32, 32)[0] < graded([0.05; 3], &plain, 3, 3, 32, 32)[0]
        );
        assert!(
            graded([2.0; 3], &hard, 3, 3, 32, 32)[0] > graded([2.0; 3], &plain, 3, 3, 32, 32)[0]
        );
        // Sharpening: a pixel brighter than the four next to it is made
        // brighter by `sharpen` times the difference to their mean; a flat
        // picture stays as it is.
        let mut field = vec![[0.5f32; 3]; 9];
        field[4] = [0.7; 3];
        let crisp = sharpened(&field, 1.0, 3, 3);
        assert_eq!(crisp[4], [(0.9f32 * 255.0 + 0.5).floor() as u8; 3]);
        assert_eq!(crisp[1], [(0.45f32 * 255.0 + 0.5).floor() as u8; 3]);
        let flat = sharpened(&[[0.25f32; 3]; 9], 1.0, 3, 3);
        assert!(flat.iter().all(|p| *p == [64; 3]));
    }

    /// SPEC-I.2.6: the opcodes that say something of an image are counted
    /// before their images are compared, pair by pair: a list with a
    /// million of them is refused at once.
    #[test]
    fn spec_i_2_6_too_many_are_refused_before_they_are_compared() {
        assert!(!one_an_image(&[0u16; 65], 64, |_| panic!("compared")));
        assert!(one_an_image(&[1u16, 2, 3], 64, |i| *i));
        assert!(!one_an_image(&[1u16, 2, 1], 64, |i| *i));
    }

    /// SPEC-I.2.6, SPEC-I.2.1: the one who draws trusts no list: no layer
    /// when a SHADE, GRADE or RELIEF comes without a LOOK, out of order,
    /// twice or with a value out of range, or when a RELIEF names an image
    /// twice; a RELIEF whose image is not there does not hold, and the
    /// layer is drawn without it.
    #[test]
    fn spec_i_2_6_the_drawer_trusts_no_list() {
        let mut cache = ImageCache::empty(2);
        cache.models.add(wall(5.0, [255; 3])).unwrap();
        assert!(cache.set_decoded(1, heights(16, [255; 3], |_, _| 9)));
        let mut wide = RgbaImage::new(16, 8);
        wide.data.fill(255);
        assert!(cache.set_decoded(2, wide));
        let relief = |image| Op::Relief(Relief { image, depth: 0.01 });
        let base = || {
            vec![
                Op::Scene(scene()),
                Op::Mesh(mesh(1, 0)),
                Op::Look(no_look()),
            ]
        };
        let shade = Op::Shade(shade_of(0.5, 1, 4, 0.5));
        let grade = Op::Grade(Grade {
            saturation: 1.0,
            contrast: 1.0,
            warmth: 0.0,
            vignette: 0.0,
            sharpen: 0.0,
        });
        let has = |ops: Vec<Op>| layer(&ops, &cache).is_some();
        let mut ok = base();
        ok.extend([shade.clone(), grade.clone(), relief(1)]);
        assert!(has(ok));
        for (i, bad) in [
            vec![Op::Scene(scene()), Op::Mesh(mesh(1, 0)), shade.clone()],
            vec![Op::Scene(scene()), grade.clone()],
            vec![Op::Scene(scene()), relief(1)],
            [base(), vec![grade.clone(), shade.clone()]].concat(),
            [base(), vec![relief(1), grade.clone()]].concat(),
            [base(), vec![shade.clone(), shade.clone()]].concat(),
            [base(), vec![grade.clone(), grade.clone()]].concat(),
            [base(), vec![relief(1), relief(1)]].concat(),
            [base(), vec![Op::Glass(glass(1, 0.5, 0)), shade.clone()]].concat(),
            [
                base(),
                vec![
                    shade.clone(),
                    Op::Light(Light {
                        at: [0.0; 3],
                        color: [1.0; 3],
                        reach: 1.0,
                    }),
                ],
            ]
            .concat(),
            [
                base(),
                vec![Op::Shade(Shade {
                    sharp: 0,
                    ..shade_of(0.5, 1, 4, 0.5)
                })],
            ]
            .concat(),
            [
                base(),
                vec![Op::Shade(Shade {
                    ao_radius: 20.0,
                    ..shade_of(0.5, 1, 4, 0.5)
                })],
            ]
            .concat(),
            [
                base(),
                vec![Op::Grade(Grade {
                    contrast: 0.1,
                    saturation: 1.0,
                    warmth: 0.0,
                    vignette: 0.0,
                    sharpen: 0.0,
                })],
            ]
            .concat(),
            [base(), vec![Op::Mesh(mesh(1, 0))], vec![shade.clone()]].concat(),
        ]
        .into_iter()
        .enumerate()
        {
            // The last but one: a MESH after the LOOK is out of order.
            assert!(!has(bad), "list {i}");
        }
        let too_many: Vec<Op> = [base(), (1..=65).map(relief).collect()].concat();
        assert!(!has(too_many));
        // Images 2 (not square) and 99 (not there), and a depth out of
        // range: they do not hold, and the layer is drawn.
        let mut some = base();
        some.extend([relief(1), relief(2), relief(99)]);
        let l = layer(&some, &cache).unwrap();
        assert_eq!(l.relief_of(1), Some(0.01));
        assert_eq!(
            (l.relief_of(2), l.relief_of(99), l.relief_of(0)),
            (None, None, None)
        );
        let mut deep = base();
        deep.push(Op::Relief(Relief {
            image: 1,
            depth: 2.0,
        }));
        assert_eq!(layer(&deep, &cache).unwrap().relief_of(1), None);
    }

    /// SPEC-9.3.3, SPEC-I.2.7: a SHADE costs its op and a unit a pixel of
    /// the window, a GRADE and each RELIEF their op; with the shadow in
    /// corners or the shafts on, a lit MESH's polygon costs a sixteenth of
    /// its box more, and an unlit one nothing more.
    #[test]
    fn spec_i_2_7_shade_grade_and_relief_are_charged() {
        let mut cache = ImageCache::empty(1);
        cache.models.add(wall(5.0, [255; 3])).unwrap();
        assert!(cache.set_decoded(1, heights(16, [255; 3], |_, _| 9)));
        let cost = |flags: i32, extra: Vec<Op>| {
            let mut ops = vec![
                Op::Scene(scene()),
                Op::Mesh(mesh(1, flags)),
                Op::Look(no_look()),
            ];
            ops.extend(extra);
            charge(&layer(&ops, &cache).unwrap(), 32, 32, 1.0, u64::MAX).units
        };
        let plain = cost(0, Vec::new());
        let px = 32 * 32;
        let grade = Op::Grade(Grade {
            saturation: 1.0,
            contrast: 1.0,
            warmth: 0.0,
            vignette: 0.0,
            sharpen: 0.0,
        });
        let relief = Op::Relief(Relief {
            image: 1,
            depth: 0.01,
        });
        assert_eq!(cost(0, vec![grade.clone()]), plain + OP_UNITS);
        assert_eq!(cost(0, vec![relief.clone()]), plain + OP_UNITS);
        // No pass: soft and sharp alone.
        assert_eq!(
            cost(0, vec![Op::Shade(shade_of(0.0, 2, 8, 0.0))]),
            plain + OP_UNITS + SHADE_UNITS_PER_PIXEL * px
        );
        // With the pass: both triangles' boxes are the whole window, and
        // with the LOOK the mesh's polygons cost an eighth (SPEC-9.3.3).
        let pass = 2 * px / DEPTHS_SHARE / LOOK_BOX_SHARE;
        assert_eq!(
            cost(0, vec![Op::Shade(shade_of(0.5, 0, 1, 0.0))]),
            plain + OP_UNITS + SHADE_UNITS_PER_PIXEL * px + pass
        );
        assert_eq!(
            cost(0, vec![Op::Shade(shade_of(0.0, 0, 1, 0.5))]),
            plain + OP_UNITS + SHADE_UNITS_PER_PIXEL * px + pass
        );
        let unlit = cost(m3::UNLIT, Vec::new());
        assert_eq!(
            cost(m3::UNLIT, vec![Op::Shade(shade_of(0.5, 0, 1, 0.0))]),
            unlit + OP_UNITS + SHADE_UNITS_PER_PIXEL * px
        );
    }
}
