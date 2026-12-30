//! Vy reference module 16 (`lagret`): the 3D layer of ABI 1.9 (SPEC appendix
//! L) in one small scene, with the steps no other page of the suite draws: a
//! bay with a buoy, a sail and a ball of four stuffs, and in one list
//! `FOCUS`, `RIM`, `AIR`, `MATTER`, `CUT`, `MIRROR`, `SHEER`, `WIND`,
//! `CLOUDS` and `WATER`. It stands still: its time is the frame's number.
//!
//! The manifest says `"abi": "1.9"` (SPEC-4.3.4): a client without the
//! steps shows the fallback instead.
#![no_std]

use vy_sdk::m3::{
    self, Air, Clouds, Cut, Focus, Look, Matter, Mesh, Mirror, Model, ModelId, Rim, Scene, Shade,
    Sheer, Water, Wind,
};
use vy_sdk::prelude::*;
use vy_sdk::shapes::{ball, grid, lathe};
use vy_sdk::space::{look, place, unit};

const GROUND: ResourceId = ResourceId(1);
const CLOTH: ResourceId = ResourceId(2);
const STUFF: ResourceId = ResourceId(3);
const SKY: ResourceId = ResourceId(4);
const BALL: ResourceId = ResourceId(5);

/// How high the water stands.
const SEA: f32 = 0.0;
const TITLE: &str = "3D-lagret";
const LEAD: &str =
    "Vatten som speglar, vind i duken, molnens skuggor, dis, kantljus, skärpa och fyra sorters yta.";
const ALT: &str =
    "En vik: en boj, ett segel och en kula av metall, sten och glöd vid blankt vatten";

struct Layer {
    window: Window,
    title: StyleId,
    lead: StyleId,
    shore: ModelId,
    sea: ModelId,
    buoy: ModelId,
    sail: ModelId,
    ball: ModelId,
}

/// A flat grid `side` across, its picture laid `times` over it, its height
/// by `up`.
fn flat(side: f32, times: f32, up: impl Fn(f32, f32) -> f32) -> Result<ModelId, VyError> {
    let mut m = Model::new();
    grid(&mut m, 24, 24, |u, v| {
        let (x, z) = (side * (u - 0.5), side * (v - 0.5));
        (
            [x, up(x, z), z],
            [0.0, 1.0, 0.0],
            [u * times, v * times],
            [255; 3],
        )
    });
    m3::upload(&m.to_bytes())
}

impl Layer {
    fn scene(&self) -> Scene {
        let (w, h) = (self.window.width, self.window.height);
        Scene {
            view: look([0.6, 1.9, 6.4], [0.0, 0.75, 0.0]),
            focal: h / 0.8,
            centre: [0.5 * w, 0.5 * h],
            near: 0.1,
            far: 60.0,
            sun_dir: unit([-0.35, 0.42, -0.84]),
            sun: [2.0, 1.6, 1.2],
            sky: [0.42, 0.50, 0.66],
            ground: [0.20, 0.17, 0.14],
            fog: [0.60, 0.56, 0.58],
            fog_start: 6.0,
            fog_full: 26.0,
            fog_most: 0.9,
            shadow_centre: [0.0, 0.5, 0.0],
            shadow_radius: 5.0,
            shadow_reach: 16.0,
            clear: [0.60, 0.56, 0.58],
        }
    }
}

impl App for Layer {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        const PALE: Color = Color::rgb(0xF5, 0xF5, 0xF0);
        let mut buoy = Model::new();
        let rings = [
            (-0.3, 0.0, [200, 60, 40]),
            (0.0, 0.42, [200, 60, 40]),
            (0.35, 0.36, [240, 235, 220]),
            (1.1, 0.07, [200, 60, 40]),
            (1.25, 0.0, [250, 220, 120]),
        ];
        lathe(&mut buoy, [0.0; 3], &rings, 20, 0.0);
        let mut sail = Model::new();
        grid(&mut sail, 10, 14, |u, v| {
            let y = 1.9 * (1.0 - v);
            ([1.3 * (u - 0.5), y, 0.0], [0.0, 0.0, 1.0], [u, v], [255; 3])
        });
        let mut round = Model::new();
        ball(&mut round, 16, 24, [225, 200, 170]);
        Ok(Layer {
            window,
            title: text_style(Font::Sans, 20.0, 600, PALE)?,
            lead: text_style(Font::Sans, 13.0, 400, PALE)?,
            shore: flat(16.0, 8.0, |x, z| if z > 0.4 * x { 0.25 } else { -0.9 })?,
            sea: flat(40.0, 1.0, |_, _| 0.0)?,
            buoy: m3::upload(&buoy.to_bytes())?,
            sail: m3::upload(&sail.to_bytes())?,
            ball: m3::upload(&round.to_bytes())?,
        })
    }

    fn frame(&mut self, f: &mut Frame, _dt_ms: i32) -> Result<(), VyError> {
        f.scene(&self.scene())?;
        let mut shore = Mesh::new(place([0.0; 3], 0.0));
        shore.image = Some(GROUND);
        f.mesh(self.shore, &shore)?;
        f.mesh(self.buoy, &Mesh::new(place([1.5, SEA, -1.6], 0.0)))?;
        let mut sail = Mesh::new(place([-1.5, 0.3, 0.2], 0.35));
        sail.image = Some(CLOTH);
        f.mesh(self.sail, &sail)?;
        let mut round = place([0.35, 0.8, 1.0], 0.6);
        for row in 0..3 {
            for column in 0..3 {
                round[4 * row + column] *= 0.55;
            }
        }
        let mut round = Mesh::new(round);
        round.image = Some(BALL);
        f.mesh(self.ball, &round)?;

        f.look(&Look {
            exposure: 1.1,
            bloom: 0.3,
            bloom_from: 1.1,
            haze: 0.25,
        })?;
        f.shade(&Shade {
            ao_radius: 0.5,
            ao_strength: 0.6,
            soft: 2,
            sharp: 8,
            shafts: 0.0,
        })?;
        f.focus(&Focus {
            distance: 6.0,
            sharp: 1.6,
            range: 8.0,
            blur: 0.6,
            size: 2,
        })?;
        f.rim(&Rim {
            image: CLOTH,
            strength: 1.5,
            width: 0.35,
        })?;
        f.air(&Air {
            base: 0.0,
            falloff: 2.5,
        })?;
        f.matter(&Matter {
            image: BALL,
            map: STUFF,
            glow: 2.0,
        })?;
        f.cut(&Cut {
            image: CLOTH,
            edge: 0.5,
        })?;
        f.mirror(&Mirror {
            height: SEA,
            ripple: 10.0,
        })?;
        f.sheer(&Sheer {
            image: CLOTH,
            amount: 1.5,
        })?;
        f.wind(&Wind {
            image: CLOTH,
            x: 0.10,
            z: 0.16,
            phase: 1.2,
        })?;
        f.clouds(&Clouds {
            image: SKY,
            scale: 9.0,
            x: 0.2,
            z: 0.4,
            strength: 0.7,
        })?;
        f.water(
            self.sea,
            &Water {
                matrix: place([0.0, SEA, 0.0], 0.0),
                colour: [0.03, 0.09, 0.12],
                time: 1.7,
                waves: [
                    [0.3, 2.6, 0.035, 0.9],
                    [1.4, 1.5, 0.020, 1.2],
                    [2.5, 0.8, 0.012, 1.6],
                    [4.0, 0.45, 0.006, 2.1],
                ],
            },
        )?;

        let (w, h) = (self.window.width, self.window.height);
        let text_w = (w - 48.0).max(0.0);
        let lead_h = text_measure(self.lead, text_w, LEAD)?.h;
        let top = 42.0 + lead_h + 14.0;
        f.rect(
            Rect::new(0.0, 0.0, w, top),
            0.0,
            Color::rgba(0x14, 0x18, 0x22, 0xB0),
        )?;
        f.text(24.0, 14.0, text_w, self.title, TITLE)?;
        f.sem
            .node(Role::Heading, Rect::new(24.0, 14.0, text_w, 28.0), TITLE)?;
        f.text(24.0, 42.0, text_w, self.lead, LEAD)?;
        f.sem
            .node(Role::Text, Rect::new(24.0, 42.0, text_w, lead_h), LEAD)?;
        f.sem
            .node(Role::Image, Rect::new(0.0, top, w, h - top), ALT)?;
        Ok(())
    }

    fn event(&mut self, _event: Event<'_>) -> bool {
        false
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Layer);
