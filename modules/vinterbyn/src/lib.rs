//! Vinterbyn: a village by a frozen lake, at night, to walk about in.
//!
//! Nothing of the place is written here. It is made from a recipe of one page
//! and drawn by [`vy_place::Place`]: the snow on the ground and on the roofs,
//! the moon, the stars and the northern lights, the houses with a light in
//! their windows, the smoke and the ice. What is here is the one who walks in
//! it, the eye behind him and the words on the screen.
#![no_std]

extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;
use alloc::{format, vec};

use vy_place::{Foot, Heard, Place};
use vy_sdk::acts::{key, trigger, Act, Acts, Words};
use vy_sdk::event::{button, lock, pad};
use vy_sdk::fight::{self, Arms, Fighter};
use vy_sdk::figure::{Figure, Things};
use vy_sdk::follow::{Eye, Follow, Held};
use vy_sdk::hud::{self, Caps, Side};
use vy_sdk::load::ALL;
use vy_sdk::m3::{Cut, Grade, Light, Matter, Relief, Scene, Shade};
use vy_sdk::math::{cos, sin, sqrt};
use vy_sdk::moves::{Moves, Stands};
use vy_sdk::prelude::*;
use vy_sdk::sight::Sight;
use vy_sdk::space::{look, V3};
use vy_sdk::store::{Store, Ware};
use vy_sdk::walk::{self, Gait, Walker};
use vy_sdk::{key_down, now_ms, pointer_lock};

/// The hero's files, in the manifest's order (SPEC-4.5.1), and where the
/// place's begin: the smithy says the number when it writes them there.
const HERO_IMAGE: ResourceId = ResourceId(1);
const HERO_MATTER: ResourceId = ResourceId(2);
const HERO_CLOTH: ResourceId = ResourceId(3);
const HERO_WEAVE: ResourceId = ResourceId(4);
const HERO: ResourceId = ResourceId(5);
const SWORD_IMAGE: ResourceId = ResourceId(6);
const SWORD_MATTER: ResourceId = ResourceId(7);
const SWORD: ResourceId = ResourceId(8);
const PLACE: ResourceId = ResourceId(9);
/// And those of what is heard there.
const HEARD: ResourceId = ResourceId(49);

static WARES: [Ware; 2] = [
    Ware::file("hero", HERO, HERO_IMAGE, ALL),
    Ware::file("svard", SWORD, SWORD_IMAGE, ALL),
];

/// How the hero steps, and his clips: Kullen's, whose figure he is.
#[path = "../../kullen/src/steg.rs"]
#[allow(dead_code)]
mod steg;

const WAY: [usize; 4] = [0, 1, 2, 3];
const ROLL: usize = 4;
const LEAP: usize = 5;
const HEW: usize = 6;
static ACTS: [Act; 7] = [
    Act::key("ahead", key::W),
    Act::key("left", key::A),
    Act::key("back", key::S),
    Act::key("right", key::D),
    // Pressed it is a roll, and held a rush.
    Act::key("roll", key::SHIFT).pad(pad::EAST | trigger::RIGHT),
    Act::key("leap", key::SPACE).pad(pad::SOUTH),
    Act::mouse("hew", button::PRIMARY).or(key::E).pad(pad::WEST),
];

/// How long a step of the rules is, seconds, and how many a picture may take.
const DT: f32 = 1.0 / 60.0;
const MOST_STEPS: usize = 6;
/// The tangent of half of what the picture shows from top to bottom.
const HALF_TAN: f32 = 0.447;
/// How long the words on how one walks stay, seconds.
const TELLS: f32 = 9.0;

const TITLE: &str = "Vinterbyn";
const ALT: &str = "En liten by vid en frusen sjö en vinternatt. Det lyser i fönstren, och norrsken står över taken. En vandrare står på stigen.";
/// The mouse's buttons as they are written on a key.
const KEYS: Words = Words {
    mouse: ["Vänsterklick", "Högerklick", "Mittklick", "Bakåt", "Framåt"],
    ..Words::SWEDISH
};

/// The one who walks here.
struct Hero {
    figure: Figure<'static>,
    sword: Things<'static>,
    moves: Moves,
    body: Walker,
    fight: Fighter,
}

struct Page {
    window: Window,
    acts: Acts<7>,
    store: Store,
    place: Place,
    heard: Heard,
    hero: Option<Hero>,
    cam: Follow,
    eye: Eye,
    /// Seconds since he stood there, and those no step has been taken for.
    now: f32,
    owed: f32,
    /// What has been pressed and no step has asked for yet.
    press: u8,
    locked: bool,
    big: StyleId,
    caps: Caps,
}

impl Page {
    /// A little more of what is needed; true when all is there.
    #[inline(never)]
    fn loads(&mut self) -> Result<bool, VyError> {
        if self.hero.is_some() {
            return Ok(true);
        }
        if self.store.frame(0)? > 0 || !self.store.is_there() || !self.place.builds()? {
            return Ok(false);
        }
        let (Some(body), Some(sword)) = (self.store.body("hero"), self.store.body("svard")) else {
            return Err(VyError::Resource);
        };
        let figure = Figure::of(body.painted(&[HERO_IMAGE, HERO_CLOTH]));
        let ground = self.place.ground();
        self.cam = Follow::new(ground.yaw());
        // There is much to see over the roofs.
        self.cam.pitch = -0.04;
        let mut fight = Fighter::new();
        fight.yaw = ground.yaw();
        self.hero = Some(Hero {
            moves: Moves::new(figure.asset(), &steg::BLADE, steg::HERO).ok_or(VyError::Resource)?,
            figure,
            sword: Things::of(sword, vec![(vy_sdk::space::place([0.0; 3], 0.0), [1.0; 3])]),
            body: Walker::new(ground.start()),
            fight,
        });
        // To make him is a frame's work: the next is the first with him.
        Ok(false)
    }

    /// He goes the way that is asked for, in even steps however often a
    /// picture comes.
    #[inline(never)]
    fn steps(&mut self, dt: f32) -> Result<(), VyError> {
        let Some(hero) = &mut self.hero else {
            return Ok(());
        };
        let ground = self.place.ground();
        let [right, ahead] = self.acts.way(WAY);
        let (s, c) = (sin(self.cam.yaw), cos(self.cam.yaw));
        for (act, bit) in [
            (ROLL, fight::ROLLS),
            (LEAP, fight::LEAPS),
            (HEW, fight::HEWS),
        ] {
            if self.acts.takes(act) {
                self.press |= bit;
            }
        }
        let mut go = [s * ahead + c * right, c * ahead - s * right];
        let long = sqrt(go[0] * go[0] + go[1] * go[1]);
        if long > 1.0 {
            go = go.map(|v| v / long);
        }
        self.owed = (self.owed + dt).min(MOST_STEPS as f32 * DT);
        while self.owed >= DT {
            self.owed -= DT;
            let ask = fight::Ask {
                go,
                press: core::mem::take(&mut self.press),
                hold: if self.acts.holds(ROLL) {
                    fight::RUSHES
                } else {
                    0
                },
                aim: None,
            };
            let footed = hero.body.footed(&Gait::HUMAN);
            let out = hero.fight.step(&Arms::SWORD, &ask, footed, DT);
            let ask = walk::Ask {
                go: out.go,
                leap: out.leap,
                ..walk::Ask::default()
            };
            hero.body.step(ground, &Gait::HUMAN, &ask);
            hero.body.at = ground.keeps(hero.body.at);
        }
        let stands = Stands {
            at: hero.body.at,
            y: hero.body.y,
            calm: true,
        };
        hero.moves.frame(
            &mut hero.figure,
            (&hero.fight, &Arms::SWORD),
            &stands,
            &|p| ground.height(p),
            (self.now, dt),
        )
    }

    /// The eye goes behind him, and what stands between them is taken away.
    #[inline(never)]
    fn looks(&mut self, dt: f32) {
        let Some(hero) = &self.hero else { return };
        self.cam.ways.side = 0.55 * self.narrow() * self.narrow();
        self.cam.turn(self.acts.looks(dt));
        // Without a mouse that is locked the arrows turn it.
        let held = |code| if key_down(code) { 1.0 } else { 0.0 };
        let turns = held(key::RIGHT) - held(key::LEFT);
        self.cam.turn([1.6 * dt * turns, 0.0]);
        let ([x, z], y) = (hero.body.at, hero.body.y);
        let y = y + self.place.height([x, z]);
        let place = &self.place;
        self.eye = self
            .cam
            .step(dt, &Held::man([x, y, z]), &|p| place.open(p, [x, y, z]));
        let figures = hero.figure.fuel() + hero.sword.fuel();
        self.place
            .frames(dt, (self.eye.at, [x, y + 1.15, z]), figures);
    }

    /// What is heard: the place, and his steps in it.
    fn sounds(&mut self) -> Result<(), VyError> {
        let Some(hero) = &self.hero else {
            return Ok(());
        };
        let [x, z] = hero.body.at;
        let at = [x, hero.body.y + self.place.height([x, z]), z];
        let hard = (hero.moves.speed() / 6.0).min(1.0);
        let down = hero.moves.fell().map(|_| Foot { at, hard });
        let lands = hero.moves.landed().map(|hard| Foot { at, hard });
        let feet: Vec<Foot> = down.into_iter().chain(lands).collect();
        let way = [0, 1, 2].map(|k| self.eye.target[k] - self.eye.at[k]);
        self.heard
            .frame(now_ms(), (self.eye.at, way), &self.place, &feet)
    }

    /// A window higher than it is wide shows more up and down, or he would not
    /// have room in it: how much closer things are drawn, 1 in a wide one.
    fn narrow(&self) -> f32 {
        (1.15 * self.window.width / self.window.height.max(1.0)).clamp(0.55, 1.0)
    }

    fn scene(&self, middle: V3) -> Scene {
        let (w, h) = (self.window.width, self.window.height);
        let focal = 0.5 * h / HALF_TAN * self.narrow() / self.eye.wide;
        let view = look(self.eye.at, self.eye.target);
        self.place.light().scene(view, focal, (w, h), middle)
    }

    /// The picture, in the order a list has it: what is solid, the look, what
    /// it is made of, what there is many of, and last what is seen through.
    #[inline(never)]
    fn picture(&self, f: &mut Frame) -> Result<(), VyError> {
        let Some(hero) = &self.hero else {
            return Ok(());
        };
        let [x, z] = hero.body.at;
        let scene = self.scene([x, self.place.height([x, z]) + 1.0, z]);
        f.scene(&scene)?;
        let sight = Sight::new(&scene, (self.window.width, self.window.height));
        // What stands by the ice is seen in it too.
        let sight = match self.place.mirror() {
            Some(height) => sight.mirrored(height),
            None => sight,
        };
        self.place.meshes(f, &sight)?;
        vy_sdk::span!("picture");
        hero.sword.meshes_at(f, &grip(&hero.figure))?;
        f.look(&self.place.light().look())?;
        // The lantern at his hip: a little of its light falls on his cloak.
        let p = hero.figure.point("lykta0_0", [0.0, -0.147, 0.0]);
        let d = [self.eye.at[0] - p[0], self.eye.at[2] - p[2]];
        let off = sqrt(d[0] * d[0] + d[1] * d[1]).max(0.1);
        f.light(&Light {
            at: [
                p[0] + 0.45 * d[0] / off,
                p[1] + 0.25,
                p[2] + 0.45 * d[1] / off,
            ],
            color: [0.62, 0.36, 0.15],
            reach: 3.2,
        })?;
        self.place.lights(f, self.eye.at)?;
        f.shade(&Shade {
            ao_radius: 0.6,
            ao_strength: 0.6,
            soft: 2,
            sharp: 8,
            shafts: self.place.light().shafts,
        })?;
        f.grade(&Grade {
            saturation: 0.95,
            contrast: 1.06,
            warmth: 0.05,
            vignette: 0.22,
            sharpen: 0.12,
        })?;
        for (image, depth) in [
            (HERO_IMAGE, 0.012),
            (HERO_CLOTH, 0.012),
            (SWORD_IMAGE, 0.004),
        ] {
            f.relief(&Relief { image, depth })?;
        }
        let made = |image, map| Matter {
            image,
            map,
            glow: 1.0,
        };
        let own = [
            made(HERO_IMAGE, HERO_MATTER),
            made(HERO_CLOTH, HERO_WEAVE),
            made(SWORD_IMAGE, SWORD_MATTER),
        ];
        // His hair and beard are cards with strands.
        let hair = Cut {
            image: HERO_IMAGE,
            edge: 0.22,
        };
        self.place.matters_cut(f, self.now, &own, &[hair])?;
        // He first: a list has room for so much, and the last of the grass is
        // what can be left out.
        vy_sdk::span!("figures");
        hero.figure.bends(f, [1.0; 3])?;
        match self.place.many(f, &sight, self.eye.at) {
            Err(VyError::DlFull) => {}
            other => other?,
        }
        self.place.waters(f, &sight, self.now)
    }

    /// While it is made: how much of it is there.
    fn curtain(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        f.rect(Rect::new(0.0, 0.0, w, h), 0.0, Color::rgb(0x14, 0x1B, 0x2A))?;
        self.middle(f, 0.36 * h, self.big, TITLE, Role::Heading)?;
        let wide = (0.5 * w).min(320.0);
        let bar = Rect::new(0.5 * (w - wide), 0.36 * h + 76.0, wide, 6.0);
        f.rect(bar, 3.0, Color::rgb(0x33, 0x40, 0x58))?;
        let share = (0.4 * self.store.share() + 0.6 * self.place.share()).clamp(0.02, 1.0);
        f.rect(
            Rect::new(bar.x, bar.y, share * wide, bar.h),
            3.0,
            Color::rgb(0xE8, 0xEC, 0xF4),
        )?;
        let said = format!("Det snöar i byn: {} procent", (100.0 * share) as i32);
        f.sem.node(Role::Progress, bar, &said)?;
        Ok(())
    }

    /// Which key does what, with the keys the player has.
    fn tells(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        let sign = |k: usize| self.acts.sign(k).map_or(String::new(), |s| s.name(&KEYS));
        let mut all = if self.acts.by_pad() {
            vec![
                (String::from("Vänster spak"), "Gå"),
                (String::from("Höger spak"), "Se dig om"),
            ]
        } else {
            vec![
                (WAY.map(sign).concat(), "Gå"),
                (String::from("Mus"), "Se dig om"),
            ]
        };
        all.push((format!("Håll {}", sign(ROLL)), "Rusa"));
        all.push((sign(LEAP), "Hoppa"));
        let room = Rect::new(24.0, 0.0, w - 48.0, 0.0);
        let high = hud::keys(f, room, &self.caps, &all, false)?;
        let shade = Rect::new(0.0, h - high - 76.0, w, high + 76.0);
        let dark = Color::rgba(0x07, 0x0B, 0x16, 0xC0);
        hud::shade(f, shade, Side::Bottom, dark, self.window.scale)?;
        let room = Rect::new(24.0, h - high - 24.0, w - 48.0, 0.0);
        hud::keys(f, room, &self.caps, &all, true)?;
        Ok(())
    }

    fn middle(
        &self,
        f: &mut Frame,
        y: f32,
        style: StyleId,
        text: &str,
        role: Role,
    ) -> Result<(), VyError> {
        let w = self.window.width;
        let wide = (w - 32.0).clamp(80.0, 720.0);
        let size = text_measure(style, wide, text)?;
        let r = Rect::new(0.5 * (w - size.w), y, size.w, size.h);
        f.text(r.x, r.y, wide, style, text)?;
        f.sem.node(role, r, text)?;
        Ok(())
    }

    fn locks(&mut self) {
        if !self.locked && !self.acts.by_pad() {
            // Where there is no mouse to lock the page goes on without it.
            let _ = pointer_lock(true);
        }
    }
}

/// Where the hand's grip is, and which way its own ways point.
fn grip(figure: &Figure<'_>) -> vy_sdk::space::M34 {
    let p = |v: V3| figure.point("grepp", v);
    let o = p([0.0; 3]);
    let ways = [p([1.0, 0.0, 0.0]), p([0.0, 1.0, 0.0]), p([0.0, 0.0, 1.0])];
    core::array::from_fn(|i| ways.get(i % 4).map_or(o[i / 4], |w| w[i / 4] - o[i / 4]))
}

impl App for Page {
    fn init(window: Window, _: i32) -> Result<Self, VyError> {
        let ink = Color::rgb(0xE8, 0xEC, 0xF4);
        Ok(Page {
            window,
            acts: Acts::new(&ACTS),
            store: Store::new(&WARES),
            place: Place::new(PLACE),
            heard: Heard::new(HEARD),
            hero: None,
            cam: Follow::new(0.0),
            eye: Eye {
                at: [0.0, 9.0, -20.0],
                target: [0.0, 6.0, 0.0],
                wide: 1.0,
                far: 9.0,
            },
            now: 0.0,
            owed: 0.0,
            press: 0,
            locked: false,
            caps: Caps {
                key: text_style(Font::Sans, 13.0, 700, ink)?,
                does: text_style(Font::Sans, 15.0, 400, ink)?,
                centred: true,
            },
            big: text_style(Font::Sans, 44.0, 700, ink)?,
        })
    }

    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        // Something always moves here: there is always another frame.
        request_frame();
        if !self.loads()? {
            return self.curtain(f);
        }
        let dt = dt_ms.clamp(0, 100) as f32 / 1000.0;
        self.now += dt;
        vy_sdk::span!("rules");
        self.steps(dt)?;
        vy_sdk::span!("the eye");
        self.looks(dt);
        vy_sdk::span!("what is heard");
        self.sounds()?;
        vy_sdk::span!("picture");
        self.picture(f)?;
        vy_sdk::span!("on the screen");
        let (w, h) = (self.window.width, self.window.height);
        f.sem.node(Role::Image, Rect::new(0.0, 0.0, w, h), ALT)?;
        if self.now < TELLS {
            self.tells(f)?;
        }
        Ok(())
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        match event {
            Event::PointerLock { locked, why } => {
                self.locked = locked;
                if !locked && why == lock::BY_USER {
                    self.acts.rests();
                }
            }
            Event::PointerDown { .. } if !self.locked => self.locks(),
            _ => {}
        }
        self.acts.event(&event);
        true
    }

    fn resize(&mut self, window: Window) {
        self.window = window;
    }
}

vy_sdk::export!(Page);
