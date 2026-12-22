//! Ängen: a meadow to save. The swordsman and his bear against three thorn
//! hearts that wither the flowers round them: the third playable scene in
//! the 3D layer's studio graphics (`docs/3d-lager/studio/README.md`), and
//! the one with a wide world.
//!
//! - The rules are in `sim.rs`, without a picture: one heart at a time,
//!   shadows that guard it, thorns out of the ground, and a bear that
//!   fights on its own and comes when he calls.
//! - The meadow is `world.rs`: patches of grass and flowers drawn where the
//!   eye looks (`MANY`, SPEC bilaga L.16), swaying (`WIND`, L.28), without
//!   lines of their own (SPEC-L.17.2), under the clouds' shadows (L.30).
//! - Where a heart is beaten the meadow blooms again, out from it.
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
#[path = "../../djupet/src/synth.rs"]
mod synth;
mod world;

#[cfg(test)]
mod tests;

use alloc::format;
use alloc::vec::Vec;
use figures::Figures;
use sim::{Ask, Fight, What};
use synth::{Sounds, S};
use vy_sdk::figure::Figure;
use vy_sdk::key_down;
use vy_sdk::m3::{Air, Clouds, Far, Focus, Grade, Look, Rim, Scene, Shade, Toon, Wind};
use vy_sdk::math::{cos, exp, floor, sin};
use vy_sdk::prelude::*;
use vy_sdk::res;
use vy_sdk::space::{chance, look, turn, TAU, V3};
use world::{on, World};

/// The images, in the manifest's order (SPEC-4.5.1): Däcket's, Hamnen's
/// shadow, then this page's own.
pub(crate) const GNISTA: ResourceId = ResourceId(1);
pub(crate) const BAND: ResourceId = ResourceId(2);
pub(crate) const KAMPE_BILD: ResourceId = ResourceId(3);
pub(crate) const MOLN: ResourceId = ResourceId(4);
pub(crate) const SKUGGA_BILD: ResourceId = ResourceId(5);
pub(crate) const HIMMEL: ResourceId = ResourceId(6);
pub(crate) const MARK: ResourceId = ResourceId(7);
pub(crate) const STRA: ResourceId = ResourceId(8);
pub(crate) const TRAD_BILD: ResourceId = ResourceId(9);
pub(crate) const BJORN_BILD: ResourceId = ResourceId(10);
/// The figures and the trees, after the images: files of the package
/// (SPEC bilaga L.32), read one a frame.
const FILES: [ResourceId; 5] = [
    ResourceId(11),
    ResourceId(12),
    ResourceId(13),
    ResourceId(14),
    ResourceId(15),
];
/// Which is which of them.
const KAMPE: usize = 0;
const SKUGGA: usize = 1;
const BJORN: usize = 2;
pub(crate) const TRAD: usize = 3;
pub(crate) const TRAD_LANGT: usize = 4;

const INK: Color = Color::rgb(0xFB, 0xF2, 0xE4);
const DIM: Color = Color::rgb(0xDC, 0xE2, 0xC8);
const SHADOW: Color = Color::rgba(0x14, 0x20, 0x16, 0xB8);
const EMPTY: Color = Color::rgba(0x18, 0x24, 0x1A, 0xD0);
const LIFE: Color = Color::rgb(0xD9, 0x4A, 0x3A);
const BREATH: Color = Color::rgb(0xE8, 0xC2, 0x5A);
const CALL: Color = Color::rgb(0x7C, 0xC2, 0x4A);
const BOSS: Color = Color::rgb(0xC0, 0x4A, 0x9C);
const START: Color = Color::rgb(0x3E, 0x8A, 0x3A);

const TITLE: &str = "Ängen";
const HEARTS_NAME: &str = "Taggrötter";
const ALT: &str = "En tecknad scen på en blomsteräng i morgonljus: en svärdsman med röd mantel och en stor brun björn med mossa på axlarna springer genom högt gräs fullt av prästkragar, vallmo och lupiner. Framför dem reser sig ett hjärta av mörka taggar som gjort ängen omkring sig vissen, med skuggvarelser runt om. Bortom dem ligger skogsklädda kullar, ett jättelikt gammalt träd och berg i dis.";
const KEYS: [(&str, &str); 4] = [
    ("WASD eller pilarna", "gå"),
    ("J eller vänster musknapp", "slå, om och om igen"),
    ("Mellanslag eller höger musknapp", "rulla undan"),
    ("E", "björnen, när mätaren är full"),
];
const TIP: &str =
    "Hugg ned de tre taggrötterna, så blommar ängen igen. Rött på marken: flytta dig.";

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
    /// What has been read of `FILES`.
    files: Vec<&'static [u8]>,
    world: World,
    built: u32,
    whole: bool,
    hero: Option<Figure<'static>>,
    bear: Option<Figure<'static>>,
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
    /// The way the eye looks over the ground.
    yaw: f32,
}

impl Page {
    /// Where the eye is and what it looks at: behind him and a little to
    /// the left, low enough to have the flowers in the picture.
    fn eye(&self) -> (V3, V3) {
        let fight = &self.fight;
        let h = fight.hero.at;
        let t = self.ms as f32 / 1000.0;
        // Before the fight it comes close, from the side.
        let (back, side, up, yaw) = match self.state {
            State::Waits => (4.7, -0.9, 1.5, self.yaw + 0.1 * sin(0.3 * t)),
            _ => (6.6, 0.5, 2.9, self.yaw),
        };
        let (fx, fz) = (sin(yaw), cos(yaw));
        let p = |ahead: f32, right: f32| {
            [
                h[0] + fx * ahead + fz * right,
                h[1] + fz * ahead - fx * right,
            ]
        };
        let mut eye = on(p(-back, side), up);
        let mut target = on(p(5.0, 0.6 * side), 1.25);
        let shake = fight.shake();
        if shake > 0.0 {
            let k = (fight.time * 50.0) as u32;
            for j in 0..3 {
                let v = 0.13 * shake * (2.0 * chance(k, j as u32, 5) - 1.0);
                eye[j] += v;
                target[j] += 1.6 * v;
            }
        }
        (eye, target)
    }

    /// The eye turns towards the heart he is after, slowly enough to run
    /// by, and stays where it is when there is none.
    fn turn_eye(&mut self, dt: f32) {
        let fight = &self.fight;
        let Some(g) = fight.goal() else {
            return;
        };
        let to = sim::sub(fight.hearts[g].at, fight.hero.at);
        let far = sim::len(to);
        if far > 1.0 {
            let off = turn(self.yaw, sim::yaw_of(to));
            let most = (1.7 * (far / 5.0).min(1.0)) * dt;
            self.yaw += (off * (1.0 - exp(-2.6 * dt))).clamp(-most, most);
        }
    }

    fn scene(&self, eye: V3, target: V3) -> Scene {
        let (w, h) = (self.window.width, self.window.height);
        let hero = self.fight.hero.at;
        Scene {
            view: look(eye, target),
            focal: 0.95 * h.max(1.0).min(w * 0.75),
            centre: [w / 2.0, h / 2.0],
            near: 0.2,
            far: 900.0,
            sun_dir: world::SUN,
            sun: [1.62, 1.5, 1.2],
            sky: [0.5, 0.62, 0.78],
            ground: [0.34, 0.42, 0.24],
            fog: [0.55, 0.76, 0.9],
            fog_start: 30.0,
            fog_full: 210.0,
            fog_most: 0.36,
            shadow_centre: on(hero, 1.0),
            shadow_radius: 13.0,
            shadow_reach: 60.0,
            clear: [0.6, 0.78, 0.9],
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
        world.meshes(f, eye, &self.fight)?;
        figures.meshes(f)?;
        f.look(&Look {
            exposure: 1.0,
            bloom: 0.3,
            bloom_from: 1.15,
            haze: 0.45,
        })?;
        for light in fx::lights(&self.fight).into_iter().take(16) {
            f.light(&light)?;
        }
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
            warmth: 0.03,
            vignette: 0.26,
            sharpen: 0.15,
        })?;
        f.toon(&Toon {
            bands: 2,
            soft: 0.05,
            shadow: [0.62, 0.66, 0.9],
            flat: 0.66,
            ink: 1.4,
            ink_rgb: [0.03, 0.018, 0.03],
            edge: 0.015,
            crease: 55.0,
        })?;
        f.focus(&Focus {
            distance: 10.0,
            sharp: 12.0,
            range: 90.0,
            blur: 0.55,
            size: 2,
        })?;
        for image in [KAMPE_BILD, BJORN_BILD] {
            f.rim(&Rim {
                image,
                strength: 0.3,
                width: 0.4,
            })?;
        }
        f.air(&Air {
            base: 1.0,
            falloff: 14.0,
        })?;
        f.far(&Far {
            centre: on(self.fight.hero.at, 2.0),
            radius: 46.0,
            reach: 120.0,
        })?;
        let drift = |speed: f32| {
            let d = t * speed;
            d - floor(d)
        };
        // The grass in long waves, the leaves barely.
        for (image, x, z, pace) in [(STRA, 0.42, 0.24, 1.9), (TRAD_BILD, 0.012, 0.007, 0.9)] {
            f.wind(&Wind {
                image,
                x,
                z,
                phase: (pace * t) % TAU,
            })?;
        }
        f.clouds(&Clouds {
            image: MOLN,
            scale: 44.0,
            x: drift(0.008),
            z: drift(0.011),
            strength: 0.5,
        })?;
        figures.bends(f)?;
        let spread = 0.5 * self.window.width / scene.focal;
        let yaw = sim::yaw_of([target[0] - eye[0], target[2] - eye[2]]);
        world.many(f, (eye, yaw, spread), &self.fight)?;
        world.glass(f, &self.fight)?;
        fx::glass(f, world, &self.fight, figures)
    }

    /// Plays what has happened since the last frame.
    fn hear(&mut self) {
        let hero = self.fight.hero.at;
        for h in &self.fight.happened {
            if h.n <= self.heard {
                continue;
            }
            self.heard = h.n;
            let side = (h.at[0] - hero[0]) / 9.0;
            let p = 0.92 + 0.16 * chance(h.n, 9, 9);
            let (s, loud, pitch) = match h.what {
                What::Swing => (S::Swing, 0.45, p),
                What::Cut => (S::Cut, 0.5, p),
                What::Claw => (S::Swing, 0.55, 0.6 * p),
                What::Hurt => (S::Hurt, 0.8, p),
                What::Fell => (S::Whale, 0.7, 0.5),
                What::Roll => (S::Swing, 0.3, 0.55 * p),
                What::Beaten => (S::Surf, 0.3, 2.2 * p),
                What::Wakes => (S::Roar, 0.6, 0.8),
                What::Thorns => (S::Slam, 0.6, 1.5 * p),
                What::Chop => (S::Cut, 0.6, 0.6 * p),
                What::Blooms => (S::Bubble, 1.0, 0.45),
                What::Slap => (S::Swing, 0.7, 0.42 * p),
                What::Rush => (S::Roar, 0.9, 1.25),
                What::Won => (S::Whale, 0.8, 1.5),
            };
            self.sounds.play(s, loud, side, pitch);
            if h.what == What::Blooms {
                self.sounds.play(S::Surf, 0.8, 0.0, 1.3);
                self.sounds.play(S::Slam, 0.5, 0.0, 0.8);
            }
        }
    }

    /// Begins the fight, or begins it again.
    fn begin(&mut self) {
        self.fight = Fight::new();
        self.yaw = 0.0;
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
        // To the right and away as the eye sees it.
        let right = held(KEY_D, RIGHT) - held(KEY_A, LEFT);
        let away = held(KEY_W, UP) - held(KEY_S, DOWN);
        let (fx, fz) = (sin(self.yaw), cos(self.yaw));
        Ask {
            go: [fx * away + fz * right, fz * away - fx * right],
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
            State::Waits => self.fight.rest(dt),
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
        self.turn_eye(dt);
        if let Some(figures) = &mut self.figures {
            figures.pose(&self.fight, dt)?;
        }
        self.hear();
        self.sounds
            .music(dt, self.state == State::Fights, self.fight.left() == 1);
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
        // The hearts that are left, above, and what the one he is after has.
        let left = fight.left();
        let wide = (0.4 * w).clamp(220.0, 480.0);
        let x = 0.5 * (w - wide);
        let head = match left {
            0 => format!("{HEARTS_NAME}: alla borta"),
            _ => format!("{HEARTS_NAME}: {left} kvar"),
        };
        let name = text_measure(self.text, wide, &head)?;
        f.rect(
            Rect::new(x - 12.0, 12.0, wide + 24.0, name.h + 28.0),
            10.0,
            SHADOW,
        )?;
        let r = self.middle(f, (0.5 * w, 16.0), wide, self.text, &head)?;
        f.sem.node(Role::Heading, r, &head)?;
        let bar = Rect::new(x, 20.0 + name.h, wide, 12.0);
        let share = fight
            .goal()
            .map_or(0.0, |g| fight.hearts[g].life / sim::HEART_LIFE);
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
        // His own, below to the left.
        let (x, y) = (24.0, h - 92.0);
        f.rect(Rect::new(x - 10.0, y - 10.0, 318.0, 84.0), 10.0, SHADOW)?;
        let hero = &fight.hero;
        for (row, (name, share, fill)) in [
            ("Liv", hero.life / sim::HERO_LIFE, LIFE),
            ("Ork", hero.breath / 100.0, BREATH),
            ("Björn", hero.call / 100.0, CALL),
        ]
        .into_iter()
        .enumerate()
        {
            let r = Rect::new(x, y + 24.0 * row as f32, 296.0, 14.0);
            self.bar(f, r, name, share, fill)?;
        }
        if hero.call >= 100.0 && self.state == State::Fights {
            let text = "Tryck E – björnen rusar";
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
        f.rect(b, 21.0, START)?;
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
                    "Solen går upp …",
                )?;
                f.sem.node(Role::Text, r, "Solen går upp …")?;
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
                            "Ängen blommar igen efter {}:{:02}, med {} liv kvar.",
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

impl App for Page {
    fn init(window: Window, _abi_minor: i32) -> Result<Self, VyError> {
        Ok(Page {
            window,
            big: text_style(Font::Sans, 34.0, 700, INK)?,
            title: text_style(Font::Sans, 24.0, 700, INK)?,
            text: text_style(Font::Sans, 17.0, 700, INK)?,
            small: text_style(Font::Sans, 13.0, 400, DIM)?,
            files: Vec::with_capacity(FILES.len()),
            world: World::new(),
            built: 0,
            whole: false,
            hero: None,
            bear: None,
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
            yaw: 0.0,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        request_frame();
        // The files one a frame, the world a part a frame, then a figure
        // taken apart a frame, a part uploaded a frame, a sound made a
        // frame, each frame within its budget (SPEC-5.3.3); then the scene.
        if let Some(&id) = FILES.get(self.files.len()) {
            self.files.push(res::read(id)?.leak());
        } else if !self.whole {
            self.whole = self.world.step(self.built, &self.files)?;
            self.built += 1;
        } else if self.figures.is_none() {
            match (self.hero.take(), self.bear.take()) {
                (None, _) => self.hero = Some(Figures::hero(self.files[KAMPE])?),
                (hero, None) => {
                    let bear = Figures::bear(self.files[BJORN])?;
                    (self.hero, self.bear) = (hero, Some(bear));
                }
                (Some(hero), Some(bear)) => {
                    self.figures = Some(Figures::new(hero, bear, self.files[SKUGGA])?);
                }
            }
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
