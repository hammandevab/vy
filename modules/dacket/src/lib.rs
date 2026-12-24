//! Däcket: a ship's deck by a quay at sunset, where a swordsman and a mage
//! fight. The reference scene for the 3D layer's studio graphics
//! (`docs/3d-lager/studio/README.md`): each stage of that plan makes it
//! look more like what a studio makes, and its conformance cases show how
//! far.
//!
//! - The figures are drawn, and come as an artist's would, in glTF 2.0
//!   with a skeleton and clips (`res/FIGURER.md`), brought in with `vy-dev
//!   import`, posed here and bent by the client (`BEND`, ABI 1.9).
//! - The deck, the hull, the sail, the quay and the houses are painted
//!   images (`res/bilder.py`).
//! - The layer is drawn as a drawing (`TOON`, ABI 1.9, SPEC bilaga L.6):
//!   two tones of light, a violet shadow side, the sky's light made flat
//!   and lines of ink where the depth jumps or the surface folds.
//! - Under it, the 3D layer as it stands: the sun's soft shadows and
//!   shafts, the shadow in corners, linear light with a glow, point lights
//!   and glass that adds its light for the fire, the lanterns and the sun
//!   (SPEC bilaga D, H and I).
//! - Sparks, smoke, the fire's streak, the sword's arc and the lanterns'
//!   halos are `SPARKS` and `TRAIL`: the page says where each is, the
//!   client makes the squares and bands facing the eye (ABI 1.9, SPEC
//!   bilaga L.4).
//! - Over it, a bar of life and a bar of mana, as a game would have.
//!
//! It asks for nothing: no capability, no input. The time is the frames'
//! own, so a frame is the same in every run.
#![cfg_attr(not(test), no_std)]
#[cfg(test)]
extern crate std;

extern crate alloc;

mod fight;
mod geo;
mod ting;
mod world;

#[cfg(test)]
mod tests;

use fight::Fight;
use geo::*;
use vy_sdk::m3::{
    Air, Clouds, Cut, Far, Focus, Grade, Look, Matter, Mirror, Rim, Scene, Shade, Sheer, Toon,
};
use vy_sdk::prelude::*;
use world::World;

/// The images, in the manifest's order (SPEC-4.5.1).
pub(crate) const PLANKOR: ResourceId = ResourceId(1);
pub(crate) const SEGEL: ResourceId = ResourceId(2);
pub(crate) const TRA: ResourceId = ResourceId(3);
pub(crate) const STEN: ResourceId = ResourceId(4);
/// Four cells for sparks and smoke, and a band for trails (SPEC-L.4.1,
/// SPEC-L.4.2).
pub(crate) const GNISTA: ResourceId = ResourceId(5);
pub(crate) const BAND: ResourceId = ResourceId(6);
/// The figures' painted images, as `vy-dev import` wrote them.
pub(crate) const KAMPE_BILD: ResourceId = ResourceId(7);
pub(crate) const MAGIKER_BILD: ResourceId = ResourceId(8);
/// The quay's cobbles.
pub(crate) const KAJ: ResourceId = ResourceId(9);
/// The captain's, the sailor's and the pirate's images.
pub(crate) const KAPTEN_BILD: ResourceId = ResourceId(10);
pub(crate) const MATROS_BILD: ResourceId = ResourceId(11);
pub(crate) const PIRAT_BILD: ResourceId = ResourceId(12);
/// The painted sky, and two house fronts.
pub(crate) const HIMMEL: ResourceId = ResourceId(13);
pub(crate) const FASAD_KORSVIRKE: ResourceId = ResourceId(14);
pub(crate) const FASAD_TRA: ResourceId = ResourceId(15);
/// The things' images (`ting.rs`).
pub(crate) const TUNNA_BILD: ResourceId = ResourceId(16);
pub(crate) const LADA_BILD: ResourceId = ResourceId(17);
pub(crate) const LYKTA_BILD: ResourceId = ResourceId(18);
pub(crate) const REP_BILD: ResourceId = ResourceId(19);
pub(crate) const RODER_BILD: ResourceId = ResourceId(20);
pub(crate) const KANON_BILD: ResourceId = ResourceId(21);
pub(crate) const BAT_BILD: ResourceId = ResourceId(22);
pub(crate) const FYR_BILD: ResourceId = ResourceId(23);
/// The lanterns' map: where their glass glows (ABI 1.9, SPEC-L.18).
pub(crate) const LYKTA_SKEN: ResourceId = ResourceId(24);
/// The shrouds' net: a shroud and a ratline, a cut-out (ABI 1.9,
/// SPEC-L.20).
pub(crate) const VANT: ResourceId = ResourceId(25);
/// The clouds over the sun, drifting (ABI 1.9, SPEC-L.30).
pub(crate) const MOLN: ResourceId = ResourceId(26);

/// Where the eye is and what it looks at: low behind the swordsman, over
/// his shoulder, along the deck towards the mage, the bow and the sun.
pub(crate) const EYE: V3 = [1.7, 2.3, -0.9];
pub(crate) const TARGET: V3 = [-0.6, 1.5, 9.0];

const INK: Color = Color::rgb(0xF4, 0xE9, 0xD8);
const SHADOW: Color = Color::rgba(0x10, 0x0C, 0x12, 0xB0);
/// Behind the title and the line under it: the sail is bright where the
/// sun comes through.
const VEIL: Color = Color::rgba(0x10, 0x0C, 0x12, 0x60);
const LIFE: Color = Color::rgb(0xC8, 0x3A, 0x2E);
const MANA: Color = Color::rgb(0x3E, 0x7C, 0xD8);
const EMPTY: Color = Color::rgba(0x20, 0x18, 0x1C, 0xC0);

const TITLE: &str = "Däcket";
const ALT: &str = "En tecknad bild av ett skeppsdäck vid en kaj i solnedgång, med tuschlinjer och platta toner, sedd snett bakifrån över svärdsmannens axel; kajen och himlen bakom är mjuka som genom en lins, och figurerna har en ljus kant i motljuset. En svärdsman med röd tunika står närmast; vid masten kastar en magiker i lila dräkt ett eldklot mot honom, med gnistor efter, och en pirat med ögonlapp anfaller från relingen. Vid fören ropar kaptenen vid rodret, och en matros halar i ett rep vid masten. Tunnor, lådor, rephögar, kanoner och lyktor på däck, och tunnor och lådor i grupper längs kajen; en fiskebåt i vattnet; korsvirkeshus och smala trähus på kajen, och en fyr i diset.";
const SUB: &str =
    "3D-lagret: tecknat, med figurer som böjs av sina skelett, gnistor, band, skärpedjup, kantljus, dis och vatten (ABI 1.9)";

struct Page {
    window: Window,
    title: StyleId,
    small: StyleId,
    world: World,
    /// The parts of the world built so far, one a frame.
    built: u32,
    /// The world is whole.
    whole: bool,
    /// The figures read so far, one a frame (`fight::FIGURES`).
    figures: alloc::vec::Vec<fight::Figure>,
    fight: Option<Fight>,
    /// Milliseconds since the scene was ready.
    ms: u32,
}

impl Page {
    /// The scene at time `t`: the camera, the sun low ahead, warm haze.
    fn scene(&self) -> Scene {
        let (w, h) = (self.window.width, self.window.height);
        Scene {
            view: look(EYE, TARGET),
            focal: 0.95 * h.max(1.0).min(w * 0.75),
            centre: [w / 2.0, h / 2.0],
            near: 0.2,
            far: 900.0,
            sun_dir: world::SUN,
            sun: [1.6, 1.42, 1.15],
            sky: [0.5, 0.46, 0.58],
            ground: [0.42, 0.3, 0.22],
            fog: [0.86, 0.56, 0.42],
            fog_start: 30.0,
            fog_full: 650.0,
            fog_most: 0.55,
            shadow_centre: [0.0, 1.0, 4.0],
            shadow_radius: 15.0,
            shadow_reach: 40.0,
            clear: [0.8, 0.55, 0.45],
        }
    }

    /// The layer at time `t` in seconds.
    fn layer(&self, f: &mut Frame, t: f32) -> Result<(), VyError> {
        let (world, Some(fight)) = (&self.world, &self.fight) else {
            return Ok(());
        };
        let scene = self.scene();
        f.scene(&scene)?;
        world.meshes(f, EYE)?;
        fight.meshes(f, t)?;
        f.look(&Look {
            exposure: 1.0,
            bloom: 0.32,
            bloom_from: 1.1,
            haze: 1.2,
        })?;
        for light in fight.lights(t).into_iter().chain(world.lights(t)).take(16) {
            f.light(&light)?;
        }
        f.shade(&Shade {
            ao_radius: 0.6,
            ao_strength: 0.75,
            soft: 2,
            sharp: 8,
            shafts: 0.55,
        })?;
        f.grade(&Grade {
            saturation: 0.98,
            contrast: 1.06,
            warmth: 0.06,
            vignette: 0.32,
            sharpen: 0.3,
        })?;
        // Drawn: two tones, a violet shadow side, the sky's light half
        // flat, and lines of ink (ABI 1.9, SPEC-L.6).
        f.toon(&Toon {
            bands: 2,
            soft: 0.04,
            shadow: [0.62, 0.55, 0.85],
            flat: 0.7,
            ink: 1.4,
            ink_rgb: [0.035, 0.025, 0.03],
            edge: 0.015,
            crease: 55.0,
        })?;
        // As through a lens: sharp where the fight is, the quay and the
        // sky behind soft (ABI 1.9, SPEC-L.8).
        f.focus(&Focus {
            distance: 5.0,
            sharp: 3.5,
            range: 14.0,
            blur: 1.0,
            size: 3,
        })?;
        // The figures outlined by the low sun behind them (ABI 1.9,
        // SPEC-L.10); the deck and the things are not. Faint: a bright one
        // showed as white dots outside the ink.
        for image in [
            KAMPE_BILD,
            MAGIKER_BILD,
            KAPTEN_BILD,
            MATROS_BILD,
            PIRAT_BILD,
        ] {
            f.rim(&Rim {
                image,
                strength: 0.2,
                width: 0.3,
            })?;
        }
        // The haze low over the water and the quay, the sky above it in
        // its colours (ABI 1.9, SPEC-L.12).
        f.air(&Air {
            base: 0.5,
            falloff: 10.0,
        })?;
        // The lanterns' glass glows in its own colour (SPEC-L.18).
        f.matter(&Matter {
            image: LYKTA_BILD,
            map: LYKTA_SKEN,
            glow: 4.0,
        })?;
        // The shrouds are ropes, not cloth: no surface where their net's
        // alpha is low, and no shadow (SPEC-L.20).
        f.cut(&Cut {
            image: VANT,
            edge: 0.5,
        })?;
        // The sea mirrors the ship, the boat, the quay and the town, moved
        // a little by its waves (SPEC-L.22): its plane is the swells'
        // middle.
        f.mirror(&Mirror {
            height: world::SEA_LEVEL,
            ripple: 6.0,
        })?;
        // The quay, the houses and the whole ship have shadows from a
        // second, larger map; the scene's is sharp round the deck
        // (SPEC-L.24).
        let (centre, radius, reach) = world::FAR_SHADOWS;
        f.far(&Far {
            centre,
            radius,
            reach,
        })?;
        // The sun stands ahead, behind the sail: the canvas glows warm
        // where it comes through, darker where the mast and the yards
        // shade it (SPEC-L.26).
        f.sheer(&Sheer {
            image: SEGEL,
            amount: 1.8,
        })?;
        // Clouds drift over the deck and the quay from the sea, their
        // shadows soft on what receives shadow (SPEC-L.30): the image moved
        // with the page's time, wrapped to its width.
        let drift = |speed: f32| {
            let d = t * speed;
            d - libm::floorf(d)
        };
        f.clouds(&Clouds {
            image: MOLN,
            scale: 22.0,
            x: drift(0.006),
            z: drift(0.011),
            strength: 0.5,
        })?;
        fight.bends(f, t)?;
        // The things, a part once with every place it stands (SPEC-L.16).
        world.many(f)?;
        // The sea as water, after the bent figures (ABI 1.9, SPEC-L.14).
        world.water(f, t)?;
        // The eye's right and up, for what faces it.
        let v = scene.view;
        let (right, up) = ([v[0], v[1], v[2]], [v[4], v[5], v[6]]);
        world.glass(f, EYE, right, up)?;
        fight.glass(f, t)?;
        Ok(())
    }

    /// The bars and the title over the layer.
    fn hud(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let page = Rect::new(0.0, 0.0, w, h);
        f.group(Role::Main, page, "", |f| {
            f.sem.node(Role::Image, page, ALT)?;
            let (top, under) = (
                text_measure(self.title, w - 48.0, TITLE)?,
                text_measure(self.small, w - 48.0, SUB)?,
            );
            let plate = Rect::new(
                14.0,
                10.0,
                top.w.max(under.w) + 20.0,
                8.0 + top.h + 2.0 + under.h + 8.0,
            );
            f.rect(plate, 8.0, VEIL)?;
            let size = f.text(24.0, 18.0, w - 48.0, self.title, TITLE)?;
            f.sem
                .node(Role::Heading, Rect::new(24.0, 18.0, size.w, size.h), TITLE)?;
            let y = 18.0 + size.h + 2.0;
            let sub = f.text(24.0, y, w - 48.0, self.small, SUB)?;
            f.sem
                .node(Role::Text, Rect::new(24.0, y, sub.w, sub.h), SUB)?;
            // Life and mana, bottom left.
            let (x, y) = (24.0, h - 58.0);
            f.rect(Rect::new(x - 6.0, y - 6.0, 272.0, 44.0), 8.0, SHADOW)?;
            for (row, (fill, share)) in [(LIFE, 0.72), (MANA, 0.45)].into_iter().enumerate() {
                let r = Rect::new(x, y + 18.0 * row as f32, 260.0, 12.0);
                f.rect(r, 6.0, EMPTY)?;
                f.rect(Rect::new(r.x, r.y, r.w * share, r.h), 6.0, fill)?;
            }
            Ok(())
        })
    }
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        Ok(Page {
            window,
            title: text_style(Font::Sans, 26.0, 700, INK)?,
            small: text_style(Font::Sans, 13.0, 400, INK)?,
            world: World::new(),
            built: 0,
            whole: false,
            figures: alloc::vec::Vec::new(),
            fight: None,
            ms: 0,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        request_frame();
        // The world a part a frame (the ship, the sea, the town, the sky,
        // the things read), then a figure read a frame, then the figures'
        // parts and the things' parts uploaded one a frame, each frame
        // within its budget (SPEC-5.3.3); then the scene, its time from
        // then.
        if !self.whole {
            self.whole = self.world.step(self.built)?;
            self.built += 1;
        } else if self.fight.is_none() && self.figures.len() + 1 < fight::FIGURES {
            self.figures.push(fight::Figure::read(self.figures.len())?);
        } else if self.fight.is_none() {
            let ball = self.world.ball().ok_or(VyError::Arg)?;
            let mut figures = core::mem::take(&mut self.figures);
            figures.push(fight::Figure::read(figures.len())?);
            self.fight = Some(Fight::build(ball, figures)?);
        } else if self.fight.as_mut().map_or(Ok(false), Fight::upload_step)?
            || self.world.upload_step()?
        {
            // A part uploaded: the scene waits for the rest.
        } else {
            self.ms = self.ms.saturating_add(dt_ms.clamp(0, 50) as u32);
            self.layer(f, self.ms as f32 / 1000.0)?;
        }
        self.hud(f)
    }

    fn event(&mut self, _event: Event<'_>) -> bool {
        false
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);
