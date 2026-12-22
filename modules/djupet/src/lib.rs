//! Djupet: a boss fight to play. A swordsman against a giant crab on a
//! ship's deck, sunk in a hall of arches under the sea; when his blade has
//! struck enough he may call a whale. The first playable scene in the 3D
//! layer's studio graphics (`docs/3d-lager/studio/README.md`).
//!
//! - The fight's rules are in `sim.rs`, without a picture: the same steps
//!   give the same fight.
//! - The figures are drawn models with skeletons, brought in with `vy-dev
//!   import` (`res/FIGURER.md`) and bent by the client (ABI 1.9).
//! - The layer is drawn as a drawing, in water: teal fog, the sun broken
//!   into a net of light by the waves above (`CLOUDS`), kelp that sways
//!   (`WIND`), arches and kelp as `MANY` (SPEC bilaga L).
//! - The crab warns in red on the deck before each blow (`fx.rs`).
//!
//! It is played with the keyboard, or the keyboard and the mouse's
//! buttons, and asks for no capability. The time is the frames' own.
#![cfg_attr(not(test), no_std)]
#[cfg(test)]
extern crate std;

extern crate alloc;

mod figures;
mod fx;
mod sim;
mod sound;
mod synth;
mod ting;
mod world;

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::vec::Vec;
use figures::Figures;
use sim::{Ask, Fight, What};
use synth::Sounds;
use vy_sdk::figure::Figure;
use vy_sdk::key_down;
use vy_sdk::m3::{
    Air, Clouds, Cut, Far, Focus, Grade, Look, Matter, Rim, Scene, Shade, Toon, Wind,
};
use vy_sdk::math::{floor, sin};
use vy_sdk::prelude::*;
use vy_sdk::space::{chance, length, look, sub, TAU, V3};
use world::World;

/// The images, in the manifest's order (SPEC-4.5.1). Those of the ship and
/// its things are Däcket's.
pub(crate) const PLANKOR: ResourceId = ResourceId(1);
pub(crate) const TRA: ResourceId = ResourceId(2);
pub(crate) const STEN: ResourceId = ResourceId(3);
pub(crate) const GNISTA: ResourceId = ResourceId(4);
pub(crate) const BAND: ResourceId = ResourceId(5);
pub(crate) const KAMPE_BILD: ResourceId = ResourceId(6);
pub(crate) const TUNNA_BILD: ResourceId = ResourceId(7);
pub(crate) const LADA_BILD: ResourceId = ResourceId(8);
pub(crate) const LYKTA_BILD: ResourceId = ResourceId(9);
pub(crate) const REP_BILD: ResourceId = ResourceId(10);
pub(crate) const RODER_BILD: ResourceId = ResourceId(11);
pub(crate) const KANON_BILD: ResourceId = ResourceId(12);
pub(crate) const LYKTA_SKEN: ResourceId = ResourceId(13);
pub(crate) const VANT: ResourceId = ResourceId(14);
/// This page's own: the crab, the whale, the arch, the hall painted round
/// it all, the kelp and the net of light.
pub(crate) const KRABBA_BILD: ResourceId = ResourceId(15);
pub(crate) const VAL_BILD: ResourceId = ResourceId(16);
pub(crate) const VALV_BILD: ResourceId = ResourceId(17);
pub(crate) const HALL: ResourceId = ResourceId(18);
pub(crate) const TANG: ResourceId = ResourceId(19);
pub(crate) const LJUS: ResourceId = ResourceId(20);

const INK: Color = Color::rgb(0xEE, 0xF8, 0xF4);
const DIM: Color = Color::rgb(0xB4, 0xD2, 0xCE);
const SHADOW: Color = Color::rgba(0x04, 0x14, 0x1A, 0xB8);
const EMPTY: Color = Color::rgba(0x06, 0x1C, 0x24, 0xD0);
const LIFE: Color = Color::rgb(0xD9, 0x4A, 0x3A);
const BREATH: Color = Color::rgb(0xE8, 0xC2, 0x5A);
const CALL: Color = Color::rgb(0x46, 0xC8, 0xD8);
const BOSS: Color = Color::rgb(0xE2, 0x6A, 0x2C);

const TITLE: &str = "Djupet";
const BOSS_NAME: &str = "Skepparkrabban";
const ALT: &str = "En tecknad scen under vattnet: en svärdsman med röd mantel står på ett sjunket skeppsdäck mot en jättelik krabba med sliten skepparhatt. Runt däcket reser sig en gammal valvsal med tång, bubblor och solstrålar uppifrån.";
const KEYS: [(&str, &str); 4] = [
    ("WASD eller pilarna", "gå"),
    ("J eller vänster musknapp", "slå, två gånger för en kombo"),
    ("Mellanslag eller höger musknapp", "rulla undan"),
    ("E", "valen, när mätaren är full"),
];
const TIP: &str = "Det röda på däcket visar var nästa slag tar. Rulla genom vågen.";

/// USB HID keys.
const KEY_A: i32 = 4;
const KEY_D: i32 = 7;
const KEY_E: i32 = 8;
const KEY_J: i32 = 13;
const KEY_S: i32 = 22;
const KEY_W: i32 = 26;
const ENTER: i32 = 40;
const SPACE: i32 = 44;
const RIGHT: i32 = 79;
const LEFT: i32 = 80;
const DOWN: i32 = 81;
const UP: i32 = 82;

const ID_START: i32 = -1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    /// Before the fight: the two stand against each other.
    Waits,
    Fights,
    /// It is over, won or lost, for so many ms.
    Over(u32),
}

struct Page {
    window: Window,
    big: StyleId,
    title: StyleId,
    text: StyleId,
    small: StyleId,
    world: World,
    built: u32,
    whole: bool,
    read: Vec<Figure<'static>>,
    figures: Option<Figures>,
    fight: Fight,
    state: State,
    sounds: Sounds,
    /// The last thing that happened that has been heard.
    heard: u32,
    ready: bool,
    /// Strike, roll and call pressed since the last frame.
    pressed: [bool; 3],
    /// The button on the screen, while there is one.
    button: Option<Rect>,
    /// Ms since the scene was whole, for the water.
    ms: u32,
    /// How long the last won fight took.
    took: f32,
}

impl Page {
    /// Where the eye is and what it looks at: behind the swordsman, a
    /// little over his shoulder, towards the crab.
    fn eye(&self) -> (V3, V3) {
        let fight = &self.fight;
        let t = self.ms as f32 / 1000.0;
        let (h, b) = (fight.hero.at, fight.boss.at);
        let far = sim::len(sim::sub(b, h));
        let (yaw, back, up, share) = match self.state {
            // Slowly round them while they wait.
            State::Waits => (0.3 + 0.16 * sin(0.3 * t), 4.6, 1.75, 0.45),
            _ => (fight.eye, 5.2 + 0.16 * far, 3.05 + 0.05 * far, 0.38),
        };
        let a = sim::ahead(yaw);
        let right = [a[1], -a[0]];
        // A little to the side, so that he does not hide the crab.
        let mut p = [
            h[0] - back * a[0] + 0.55 * right[0],
            h[1] - back * a[1] + 0.55 * right[1],
        ];
        // Never into the arches.
        let l = sim::len(p);
        let most = 13.2;
        if l > most {
            p = [p[0] * most / l, p[1] * most / l];
        }
        let mut eye = [p[0], up, p[1]];
        let mut target = [
            mix(h[0], b[0], share),
            1.35 + 0.02 * far,
            mix(h[1], b[1], share),
        ];
        let shake = fight.shake();
        if shake > 0.0 {
            let k = (fight.time * 50.0) as u32;
            for j in 0..3 {
                let v = 0.16 * shake * (2.0 * chance(k, j as u32, 5) - 1.0);
                eye[j] += v;
                target[j] += 1.6 * v;
            }
        }
        (eye, target)
    }

    fn scene(&self, eye: V3, target: V3) -> Scene {
        let (w, h) = (self.window.width, self.window.height);
        Scene {
            view: look(eye, target),
            focal: 0.92 * h.max(1.0).min(w * 0.75),
            centre: [w / 2.0, h / 2.0],
            near: 0.2,
            far: 700.0,
            sun_dir: world::SUN,
            sun: [1.75, 1.95, 1.6],
            sky: [0.36, 0.6, 0.64],
            ground: [0.16, 0.32, 0.33],
            fog: [0.075, 0.36, 0.4],
            fog_start: 9.0,
            fog_full: 62.0,
            fog_most: 0.82,
            shadow_centre: [0.0, 1.0, 0.0],
            shadow_radius: 12.5,
            shadow_reach: 40.0,
            clear: [0.075, 0.36, 0.4],
        }
    }

    fn layer(&self, f: &mut Frame) -> Result<(), VyError> {
        let Some(figures) = &self.figures else {
            return Ok(());
        };
        let t = self.ms as f32 / 1000.0;
        let (eye, target) = self.eye();
        let scene = self.scene(eye, target);
        let world = &self.world;
        f.scene(&scene)?;
        world.meshes(f, eye)?;
        figures.meshes(f)?;
        f.look(&Look {
            exposure: 1.0,
            bloom: 0.38,
            bloom_from: 1.05,
            haze: 0.9,
        })?;
        for light in fx::lights(&self.fight, figures)
            .into_iter()
            .chain(world.lights(t))
            .take(16)
        {
            f.light(&light)?;
        }
        f.shade(&Shade {
            ao_radius: 0.6,
            ao_strength: 0.75,
            soft: 2,
            sharp: 8,
            shafts: 0.35,
        })?;
        f.grade(&Grade {
            saturation: 1.05,
            contrast: 1.08,
            warmth: 0.0,
            vignette: 0.36,
            sharpen: 0.3,
        })?;
        f.toon(&Toon {
            bands: 2,
            soft: 0.05,
            shadow: [0.42, 0.62, 0.86],
            flat: 0.65,
            ink: 1.4,
            ink_rgb: [0.012, 0.04, 0.05],
            edge: 0.015,
            crease: 55.0,
        })?;
        let to_crab = length(sub(
            [self.fight.boss.at[0], 1.5, self.fight.boss.at[1]],
            eye,
        ));
        f.focus(&Focus {
            distance: 0.5 * (to_crab + 5.0),
            sharp: 0.5 * (to_crab - 5.0).max(0.0) + 3.0,
            range: 16.0,
            blur: 0.7,
            size: 3,
        })?;
        for image in [KAMPE_BILD, KRABBA_BILD, VAL_BILD] {
            f.rim(&Rim {
                image,
                strength: 0.2,
                width: 0.3,
            })?;
        }
        f.air(&Air {
            base: -1.0,
            falloff: 9.0,
        })?;
        f.matter(&Matter {
            image: LYKTA_BILD,
            map: LYKTA_SKEN,
            glow: 5.0,
        })?;
        for image in [VANT, TANG] {
            f.cut(&Cut { image, edge: 0.5 })?;
        }
        // The arches shade the hall's floor from a second map.
        f.far(&Far {
            centre: [0.0, 0.0, 4.0],
            radius: 34.0,
            reach: 60.0,
        })?;
        f.wind(&Wind {
            image: TANG,
            x: 0.2,
            z: 0.11,
            phase: (0.9 * t) % TAU,
        })?;
        // The waves far above break the sun into a net that wanders.
        let drift = |speed: f32| {
            let d = t * speed;
            d - floor(d)
        };
        f.clouds(&Clouds {
            image: LJUS,
            scale: 6.5,
            x: drift(0.033),
            z: drift(0.021),
            strength: 0.72,
        })?;
        figures.bends(f, &self.fight)?;
        world.many(f)?;
        let v = scene.view;
        world.glass(f, t, eye, [v[0], v[1], v[2]])?;
        fx::glass(f, world, &self.fight, figures)
    }

    /// Begins the fight, or begins it again.
    fn begin(&mut self) {
        self.fight = Fight::new();
        self.state = State::Fights;
        self.pressed = [false; 3];
        self.heard = 0;
        if let Some(f) = &mut self.figures {
            f.afresh();
        }
    }

    /// What the keys ask for now.
    fn ask(&mut self) -> Ask {
        let held = |a: i32, b: i32| {
            if key_down(a) || key_down(b) {
                1.0
            } else {
                0.0
            }
        };
        let [strike, roll, call] = core::mem::take(&mut self.pressed);
        Ask {
            go: [
                held(KEY_D, RIGHT) - held(KEY_A, LEFT),
                held(KEY_W, UP) - held(KEY_S, DOWN),
            ],
            strike,
            roll,
            call,
        }
    }

    /// A frame of the scene: the fight a step on, its figures posed, its
    /// sounds played.
    fn step(&mut self, dt_ms: i32) -> Result<(), VyError> {
        let ms = dt_ms.clamp(0, 50);
        self.ms = self.ms.saturating_add(ms as u32);
        let dt = ms as f32 / 1000.0;
        match self.state {
            State::Waits => self.fight.time += dt,
            State::Fights => {
                let ask = self.ask();
                self.fight.step(dt, &ask);
                if self.fight.won() || self.fight.lost() {
                    self.took = self.fight.time;
                    self.state = State::Over(0);
                }
            }
            State::Over(since) => {
                self.fight.step(dt, &Ask::default());
                self.state = State::Over(since.saturating_add(ms as u32));
            }
        }
        if let Some(figures) = &mut self.figures {
            figures.pose(&self.fight, dt)?;
        }
        self.heard = sound::hear(&self.sounds, &self.fight, self.heard);
        self.sounds
            .music(dt, self.state == State::Fights, self.fight.boss.angry);
        Ok(())
    }

    /// A bar with its name to the left of it; `share` 0–1 of it full.
    fn bar(
        &self,
        f: &mut Frame,
        r: Rect,
        name: &str,
        share: f32,
        fill: Color,
    ) -> Result<(), VyError> {
        let share = share.clamp(0.0, 1.0);
        let size = f.text(r.x, r.y + 0.5 * (r.h - 16.0), 90.0, self.small, name)?;
        let bar = Rect::new(r.x + 62.0, r.y, r.w - 62.0, r.h);
        f.rect(bar, 0.5 * r.h, EMPTY)?;
        if share > 0.0 {
            let w = ((bar.w - 4.0) * share).max(r.h - 4.0);
            f.rect(
                Rect::new(bar.x + 2.0, bar.y + 2.0, w, r.h - 4.0),
                0.5 * r.h - 2.0,
                fill,
            )?;
        }
        let whole = Rect::new(r.x, r.y, r.w, r.h.max(size.h));
        f.sem.node(
            Role::Progress,
            whole,
            &format!("{name}: {} procent", (100.0 * share + 0.5) as i32),
        )?;
        Ok(())
    }

    /// Text with its middle at `x`, at most `wide`; where it is.
    fn middle(
        &self,
        f: &mut Frame,
        (x, y): (f32, f32),
        wide: f32,
        style: StyleId,
        text: &str,
    ) -> Result<Rect, VyError> {
        let size = text_measure(style, wide, text)?;
        let r = Rect::new(x - 0.5 * size.w, y, size.w, size.h);
        f.text(r.x, r.y, wide, style, text)?;
        Ok(r)
    }

    fn fight_hud(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let fight = &self.fight;
        // Struck: the edge of sight goes red for a moment.
        let hurt = fight
            .happened
            .iter()
            .filter(|h| h.what == What::Hurt)
            .map(|h| 1.0 - (fight.time - h.when) / 0.35)
            .fold(0.0, f32::max);
        if hurt > 0.0 {
            let a = (84.0 * hurt) as u8;
            f.rect(
                Rect::new(0.0, 0.0, w, h),
                0.0,
                Color::rgba(0xC0, 0x18, 0x10, a),
            )?;
        }
        // The crab's life, above.
        let wide = (0.5 * w).clamp(220.0, 640.0);
        let x = 0.5 * (w - wide);
        let name = text_measure(self.text, wide, BOSS_NAME)?;
        f.rect(
            Rect::new(x - 12.0, 12.0, wide + 24.0, name.h + 28.0),
            10.0,
            SHADOW,
        )?;
        let r = self.middle(f, (0.5 * w, 16.0), wide, self.text, BOSS_NAME)?;
        f.sem.node(Role::Heading, r, BOSS_NAME)?;
        let bar = Rect::new(x, 20.0 + name.h, wide, 12.0);
        let share = (fight.boss.life / sim::BOSS_LIFE).clamp(0.0, 1.0);
        f.rect(bar, 6.0, EMPTY)?;
        if share > 0.0 {
            f.rect(
                Rect::new(
                    bar.x + 2.0,
                    bar.y + 2.0,
                    ((bar.w - 4.0) * share).max(8.0),
                    8.0,
                ),
                4.0,
                BOSS,
            )?;
        }
        f.sem.node(
            Role::Progress,
            bar,
            &format!("{BOSS_NAME}s liv: {} procent", (100.0 * share + 0.5) as i32),
        )?;
        // His own, below to the left.
        let (x, y) = (24.0, h - 92.0);
        f.rect(Rect::new(x - 10.0, y - 10.0, 318.0, 84.0), 10.0, SHADOW)?;
        let hero = &fight.hero;
        for (row, (name, share, fill)) in [
            ("Liv", hero.life / sim::HERO_LIFE, LIFE),
            ("Ork", hero.breath / 100.0, BREATH),
            ("Valen", hero.call / 100.0, CALL),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::new(x, y + 24.0 * row as f32, 296.0, 14.0);
            self.bar(f, r, name, share, fill)?;
        }
        if hero.call >= 100.0 && fight.whale.is_none() && self.state == State::Fights {
            let text = "Tryck E – valen hör dig";
            let size = text_measure(self.text, w, text)?;
            let r = Rect::new(0.5 * (w - size.w), h - 128.0, size.w, size.h);
            f.rect(
                Rect::new(r.x - 14.0, r.y - 7.0, r.w + 28.0, r.h + 14.0),
                0.5 * (r.h + 14.0),
                SHADOW,
            )?;
            f.text(r.x, r.y, w, self.text, text)?;
            f.sem.node(Role::Text, r, text)?;
        }
        Ok(())
    }

    /// A panel with a heading, lines and a button: at the left side of a
    /// wide window when it has lines, else below in the middle.
    fn panel(
        &mut self,
        f: &mut Frame,
        head: &str,
        lines: &[(&str, &str)],
        tip: &str,
        button: &str,
    ) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let aside = w >= 1000.0 && !lines.is_empty();
        let wide = (w - 32.0).min(if aside { 470.0 } else { 560.0 });
        let inner = wide - 48.0;
        let top = text_measure(self.big, inner, head)?;
        let tip_size = text_measure(self.small, inner, tip)?;
        // A line is as tall as its two texts need where the window is narrow.
        let (keys, does) = (0.52 * inner, 0.46 * inner);
        let mut rows = Vec::with_capacity(lines.len());
        for (key, what) in lines {
            let left = text_measure(self.small, keys, key)?;
            let right = text_measure(self.small, does, what)?;
            rows.push((left.h.max(right.h) + 7.0).max(24.0));
        }
        let high =
            22.0 + top.h + 10.0 + rows.iter().sum::<f32>() + 8.0 + tip_size.h + 16.0 + 42.0 + 20.0;
        let (x, y) = if aside {
            (40.0, 0.5 * (h - high))
        } else {
            (0.5 * (w - wide), (h - high - 28.0).max(8.0))
        };
        let mid = x + 0.5 * wide;
        f.rect(Rect::new(x, y, wide, high), 16.0, SHADOW)?;
        let mut at = y + 22.0;
        let r = self.middle(f, (mid, at), inner, self.big, head)?;
        f.sem.node(Role::Heading, r, head)?;
        at += top.h + 10.0;
        for ((key, what), row) in lines.iter().zip(&rows) {
            let left = f.text(x + 24.0, at, keys, self.small, key)?;
            let right = f.text(x + 24.0 + 0.54 * inner, at, does, self.small, what)?;
            f.sem.node(
                Role::Text,
                Rect::new(x + 24.0, at, inner, left.h.max(right.h)),
                &format!("{key}: {what}"),
            )?;
            at += *row;
        }
        at += 8.0;
        let r = self.middle(f, (mid, at), inner, self.small, tip)?;
        f.sem.node(Role::Text, r, tip)?;
        at += tip_size.h + 16.0;
        let size = text_measure(self.text, inner, button)?;
        let b = Rect::new(mid - 0.5 * size.w - 28.0, at, size.w + 56.0, 42.0);
        f.rect(b, 21.0, BOSS)?;
        f.text(
            b.x + 28.0,
            at + 0.5 * (42.0 - size.h),
            inner,
            self.text,
            button,
        )?;
        f.sem.node_with_id(ID_START, Role::Button, b, button)?;
        self.button = Some(b);
        Ok(())
    }

    fn hud(&mut self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let page = Rect::new(0.0, 0.0, w, h);
        self.button = None;
        f.group(Role::Main, page, "", |f| {
            f.sem.node(Role::Image, page, ALT)?;
            if !self.ready {
                let r = self.middle(
                    f,
                    (0.5 * w, 0.45 * h),
                    w - 32.0,
                    self.title,
                    "Vattnet stiger …",
                )?;
                f.sem.node(Role::Text, r, "Vattnet stiger …")?;
                return Ok(());
            }
            match self.state {
                State::Waits => self.panel(f, TITLE, &KEYS, TIP, "Börja (Enter)"),
                State::Fights => self.fight_hud(f),
                State::Over(ms) => {
                    self.fight_hud(f)?;
                    if ms < 2200 {
                        return Ok(());
                    }
                    if self.fight.won() {
                        let s = self.took as u32;
                        let tip = format!(
                            "{BOSS_NAME} är besegrad på {}:{:02}, med {} liv kvar.",
                            s / 60,
                            s % 60,
                            self.fight.hero.life as u32
                        );
                        self.panel(f, "Du vann", &[], &tip, "En gång till (Enter)")
                    } else {
                        self.panel(f, "Du föll", &[], TIP, "Försök igen (Enter)")
                    }
                }
            }
        })
    }

    /// Enter or the button: begins, when there is something to begin.
    fn start(&mut self) -> bool {
        let may = self.ready
            && match self.state {
                State::Waits => true,
                State::Fights => false,
                State::Over(ms) => ms >= 2200,
            };
        if may {
            self.begin();
        }
        may
    }
}

fn mix(a: f32, b: f32, u: f32) -> f32 {
    a + (b - a) * u
}

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        Ok(Page {
            window,
            big: text_style(Font::Sans, 34.0, 700, INK)?,
            title: text_style(Font::Sans, 24.0, 700, INK)?,
            text: text_style(Font::Sans, 17.0, 700, INK)?,
            small: text_style(Font::Sans, 13.0, 400, DIM)?,
            world: World::new(),
            built: 0,
            whole: false,
            read: Vec::new(),
            figures: None,
            fight: Fight::new(),
            state: State::Waits,
            sounds: Sounds::new(),
            heard: 0,
            ready: false,
            pressed: [false; 3],
            button: None,
            ms: 0,
            took: 0.0,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        request_frame();
        // The world a part a frame, then a figure read a frame, a part
        // uploaded a frame, a sound made a frame, each frame within its
        // budget (SPEC-5.3.3); then the scene.
        if !self.whole {
            self.whole = self.world.step(self.built)?;
            self.built += 1;
        } else if self.read.len() < 3 && self.figures.is_none() {
            self.read.push(Figures::read(self.read.len() as u32)?);
        } else if self.figures.is_none() {
            let read = core::mem::take(&mut self.read);
            self.figures = Some(Figures::new(read)?);
        } else if self
            .figures
            .as_mut()
            .map_or(Ok(false), Figures::upload_step)?
            || self.world.upload_step()?
            || self.sounds.make_next()
        {
            // The scene waits for the rest.
        } else {
            self.ready = true;
            self.step(dt_ms)?;
            self.layer(f)?;
        }
        self.hud(f)
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::KeyDown {
                code,
                repeat: false,
                ..
            } => match code {
                ENTER => return self.start(),
                KEY_J => self.pressed[0] = true,
                SPACE if self.state == State::Fights => self.pressed[1] = true,
                SPACE => return self.start(),
                KEY_E => self.pressed[2] = true,
                _ => return matches!(code, LEFT | RIGHT | UP | DOWN),
            },
            Event::PointerDown { x, y, button, .. } => {
                if self.state == State::Fights {
                    match button {
                        1 => self.pressed[0] = true,
                        2 => self.pressed[1] = true,
                        _ => return false,
                    }
                } else if self
                    .button
                    .is_some_and(|b| x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h)
                {
                    return self.start();
                } else {
                    return false;
                }
            }
            _ => return false,
        }
        true
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);
