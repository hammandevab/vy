//! The example in `docs/3d-lager/MOTORN.md`: a whole picture with every
//! part of the 3D layer, in their order. The guide shows this function as
//! it stands here, and the mock, which refuses what the client refuses,
//! draws it.

use vy_sdk::m3::{
    self, Air, Clouds, Cut, Far, Focus, Glass, Grade, Instance, Light, Look, Many, Matter, Mesh,
    Mirror, ModelId, Relief, Rim, Scene, Shade, Sheer, Spark, Sparks, Toon, Trail, TrailPoint,
    Water, Wind,
};
use vy_sdk::prelude::*;
use vy_sdk::shapes;
use vy_sdk::space::{look, place, V3};

// guide: begin
const MARK: ResourceId = ResourceId(1);
const FIGUR: ResourceId = ResourceId(2);
const LYKTA: ResourceId = ResourceId(3);
const LYKTA_KARTA: ResourceId = ResourceId(4);
const LOV: ResourceId = ResourceId(5);
const MOLN: ResourceId = ResourceId(6);

/// Modellerna, uppladdade en gång: `shapes::…` eller `vy-dev import`, och `m3::upload`.
struct Modeller {
    mark: ModelId,
    lykta: ModelId,
    trad: ModelId,
    vatten: ModelId,
    ruta: ModelId,
}

/// En kväll vid vattnet. `t` är sidans egen tid i sekunder, `(w, h)` fönstret.
fn lager(f: &mut Frame, m: &Modeller, t: f32, (w, h): (f32, f32)) -> Result<(), VyError> {
    let hjalte: V3 = [0.0, 0.0, 0.0];
    let oga: V3 = [0.0, 2.6, -7.0];
    f.scene(&Scene {
        view: look(oga, [0.0, 1.2, 0.0]),
        focal: 0.95 * h,
        centre: [w / 2.0, h / 2.0],
        near: 0.2,
        far: 600.0,
        sun_dir: [-0.62, 0.42, 0.66],
        sun: [1.6, 1.3, 0.95],
        sky: [0.42, 0.5, 0.7],
        ground: [0.3, 0.27, 0.22],
        fog: [0.72, 0.62, 0.6],
        fog_start: 25.0,
        fog_full: 220.0,
        fog_most: 0.5,
        shadow_centre: hjalte,
        shadow_radius: 12.0,
        shadow_reach: 60.0,
        clear: [0.72, 0.62, 0.6],
    })?;
    // 1. Det som står stilla och är ensamt i sitt slag.
    let mut mark = Mesh::new(place([0.0; 3], 0.0));
    mark.image = Some(MARK);
    f.mesh(m.mark, &mark)?;

    // 2. Ljuset och bilden.
    f.look(&Look {
        exposure: 1.0,
        bloom: 0.3,
        bloom_from: 1.15,
        haze: 0.45,
    })?;
    f.light(&Light {
        at: [2.0, 2.4, 1.0],
        color: [9.0, 5.2, 2.2],
        reach: 7.0,
    })?;
    f.shade(&Shade {
        ao_radius: 0.6,
        ao_strength: 0.6,
        soft: 2,
        sharp: 8,
        shafts: 0.4,
    })?;
    f.grade(&Grade {
        saturation: 1.05,
        contrast: 1.04,
        warmth: 0.05,
        vignette: 0.25,
        sharpen: 0.15,
    })?;

    // 3. Vad bilderna är för material.
    f.relief(&Relief {
        image: MARK,
        depth: 0.03,
    })?;
    f.toon(&Toon {
        bands: 2,
        soft: 0.05,
        shadow: [0.62, 0.55, 0.85],
        flat: 0.6,
        ink: 1.2,
        ink_rgb: [0.03, 0.02, 0.03],
        edge: 0.015,
        crease: 55.0,
    })?;
    f.focus(&Focus {
        distance: 7.0,
        sharp: 9.0,
        range: 60.0,
        blur: 0.6,
        size: 2,
    })?;
    f.rim(&Rim {
        image: FIGUR,
        strength: 0.4,
        width: 0.4,
    })?;
    f.air(&Air {
        base: 1.0,
        falloff: 14.0,
    })?;
    f.matter(&Matter {
        image: LYKTA,
        map: LYKTA_KARTA,
        glow: 5.0,
    })?;
    f.cut(&Cut {
        image: LOV,
        edge: 0.4,
    })?;
    f.mirror(&Mirror {
        height: -0.4,
        ripple: 10.0,
    })?;
    f.far(&Far {
        centre: hjalte,
        radius: 60.0,
        reach: 120.0,
    })?;
    f.sheer(&Sheer {
        image: LOV,
        amount: 0.8,
    })?;
    f.wind(&Wind {
        image: LOV,
        x: 0.02,
        z: 0.01,
        phase: (0.9 * t) % core::f32::consts::TAU,
    })?;
    f.clouds(&Clouds {
        image: MOLN,
        scale: 44.0,
        x: (0.008 * t) % 1.0,
        z: (0.011 * t) % 1.0,
        strength: 0.4,
    })?;

    // 4. Figurerna (`Figure::bends`, `Crowd::draw`) och det som är många.
    let lyktor = [-6.0, 2.0, 10.0].map(|x| Instance {
        matrix: place([x, 0.0, 1.0], 0.0),
        tint: [1.0; 3],
    });
    let tradet = [Instance {
        matrix: place([5.0, 0.0, 6.0], 0.7),
        tint: [1.0, 0.95, 0.85],
    }];
    for (modell, bild, lined, instances) in [
        (m.lykta, LYKTA, true, &lyktor[..]),
        (m.trad, LOV, false, &tradet[..]),
    ] {
        f.many(
            modell,
            &Many {
                image: Some(bild),
                gloss: 0.1,
                unlit: false,
                casts: true,
                receives: true,
                lined,
                instances,
            },
        )?;
    }

    // 5. Vattnet, och sist det genomskinliga: glas, gnistor och band.
    f.water(
        m.vatten,
        &Water {
            matrix: place([0.0, -0.4, 14.0], 0.0),
            colour: [0.05, 0.12, 0.15],
            time: t,
            waves: [
                [0.3, 5.0, 0.05, 0.8],
                [1.4, 2.6, 0.03, 1.1],
                [2.5, 1.3, 0.015, 1.5],
                [0.0, 1.0, 0.0, 0.0],
            ],
        },
    )?;
    let mut ruta = Glass::new(place([2.0, 2.4, 1.0], 0.0), 0.35);
    ruta.tint = [1.0, 0.8, 0.5];
    f.glass(m.ruta, &ruta)?;
    let gnistor: Vec<Spark> = (0..12)
        .map(|k| {
            let k = k as f32;
            let upp = (0.7 * t + 0.13 * k) % 1.0;
            Spark {
                at: [2.0 + 0.04 * (k - 6.0), 2.6 + upp, 1.0],
                size: 0.05,
                rgba: [255, 190, 90, (255.0 * (1.0 - upp)) as u8],
                cell: 0,
                turn: 0,
            }
        })
        .collect();
    f.sparks(&Sparks::glowing([3.0, 2.0, 1.0]), &gnistor)?;
    f.trail(
        &Trail {
            image: None,
            tint: [2.0, 2.0, 2.4],
            additive: true,
        },
        &[
            TrailPoint {
                at: [-0.6, 1.0, 0.6],
                width: 0.02,
                rgba: [255, 255, 255, 0],
            },
            TrailPoint {
                at: [0.7, 1.5, 0.8],
                width: 0.3,
                rgba: [255, 255, 255, 200],
            },
        ],
    )?;
    Ok(())
}
// guide: end

/// The page the example is a part of.
struct Page {
    models: Modeller,
    t: f32,
}

fn upload() -> Result<ModelId, VyError> {
    let mut model = m3::Model::new();
    shapes::cuboid(&mut model, [0.0; 3], [1.0; 3], [255; 3], 1.0);
    m3::upload(&model.to_bytes())
}

impl App for Page {
    fn init(_: Window, _: i32) -> Result<Self, VyError> {
        Ok(Page {
            models: Modeller {
                mark: upload()?,
                lykta: upload()?,
                trad: upload()?,
                vatten: upload()?,
                ruta: upload()?,
            },
            t: 0.0,
        })
    }

    fn frame(&mut self, f: &mut Frame, _: i32) -> Result<(), VyError> {
        lager(f, &self.models, self.t, (1280.0, 720.0))
    }

    fn event(&mut self, _: Event<'_>) -> bool {
        false
    }

    fn resize(&mut self, _: Window) {}
}

/// The guide shows the code above as it stands.
#[test]
fn the_guide_shows_the_example_that_is_tested() {
    let source = include_str!("motorn.rs");
    let shown = source
        .split_once("// guide: begin\n")
        .and_then(|(_, rest)| rest.split_once("// guide: end\n"))
        .map(|(shown, _)| shown.trim())
        .unwrap();
    let guide = include_str!("../../../docs/3d-lager/MOTORN.md");
    assert!(
        guide.contains(&format!("```rust\n{shown}\n```")),
        "docs/3d-lager/MOTORN.md does not show crates/vy-sdk/tests/motorn.rs as it is"
    );
    let mut at = 0;
    for name in PARTS {
        let row = format!("\n| `{name}` |");
        let here = guide.find(&row).unwrap_or_else(|| panic!("no row {name}"));
        assert!(here > at, "{name} is not in its place");
        at = here;
    }
}

/// Every part of the layer, by its name in the SDK, in the order they
/// may come in.
const PARTS: [&str; 24] = [
    "scene", "mesh", "look", "light", "shade", "grade", "relief", "toon", "focus", "rim", "air",
    "matter", "cut", "mirror", "far", "sheer", "wind", "clouds", "bend", "many", "water", "glass",
    "sparks", "trail",
];

/// The host takes the example's whole layer, at any time.
#[test]
fn the_example_is_drawn() {
    vy_sdk::mock::reset();
    let window = Window {
        width: 1280.0,
        height: 720.0,
        scale: 1.0,
    };
    let mut page = Page::init(window, 10).unwrap();
    for t in [0.0, 0.4, 97.3, 5000.0] {
        page.t = t;
        // The scene, 1 mesh, 16 that say how it is drawn, 2 of many, the
        // water, the glass, the sparks and the trail.
        assert_eq!(vy_sdk::mock::run_frame(&mut page, 16), Ok(24), "{t}");
    }
}
