//! Kullen: a small whole game on an island in the evening.
//!
//! It is the game template (`modules/kulle`) with a place, figures and a sea
//! of its own. A hill with a path, someone who walks, leaps, rolls and strikes, guards
//! that warn before they do, up to four in the same room, a pause, saving
//! and sound. It is small on purpose: change one thing at a time, and it
//! goes on working.
//!
//! | File | What it has |
//! | --- | --- |
//! | `rules/src/lib.rs` | the world and one step of it: the game itself |
//! | `rules/src/guards.rs` | what those who guard the beacon do |
//! | `rules/src/hill.rs` | the place: how high it is, where the sea begins and what stands there |
//! | `rules/src/tests.rs` | one who plays it without a picture |
//! | `room/` | the same rules on the server; nothing to change |
//! | `src/lib.rs` | here: keys in, a step, the eye, the picture, the menus |
//! | `src/world.rs` | what the hill looks like |
//! | `src/people.rs` | which pose each figure has |
//! | `src/crowd.rs` | the dearest frame there can be, for `tools/crowd_fuel.sh` |
//! | `src/fx.rs`, `src/sounds.rs` | sparks, light, and what is heard |
//! | `src/words.rs` | every word on the screen |
//! | `src/steg.rs` | how the figures' steps go, written by `vy-dev gait` |
#![cfg_attr(not(test), no_std)]

extern crate alloc;

mod crowd;
mod fx;
mod menu;
mod people;
mod sounds;
mod steg;
mod words;
mod world;

use alloc::string::String;
use alloc::vec::Vec;

use fx::Fx;
use menu::Menu;
use people::People;
use rules::{hill, Ask, Game, What, SEATS, SWORD as ARMS};
use sounds::Sounds;
use vy_place::sky::SkyImages;
use vy_place::{Around, Foot, Heard};
use vy_sdk::acts::{key, trigger, Act, Acts, Kept};
use vy_sdk::aim::{Aim, Mark};
use vy_sdk::beat;
use vy_sdk::event::{button, lock, pad};
use vy_sdk::fight;
use vy_sdk::follow::{Eye, Follow, Held, Veil};
use vy_sdk::keep::{Loaded, Saves, Shelf, Tells, Why};
use vy_sdk::load::ALL;
use vy_sdk::m3::{Grade, Scene, Shade};
use vy_sdk::math::cos;
use vy_sdk::math::sin;
use vy_sdk::prelude::*;
use vy_sdk::sight::Sight;
use vy_sdk::space::{add, look, unit, V3};
use vy_sdk::store::{Store, Ware};
use vy_sdk::table::{Seat, Table};
use vy_sdk::wire;
use vy_sdk::{key_down, now_ms, pointer_lock};
use world::{on, World};

/// The name the page has in its address, which is its crate's: its rooms and
/// what it keeps lie under it.
pub(crate) const PAGE: &str = env!("CARGO_PKG_NAME");

/// The images and files, in the manifest's order (SPEC-4.5.1).
pub(crate) const SPARK: ResourceId = ResourceId(1);
pub(crate) const HERO_IMAGE: ResourceId = ResourceId(2);
pub(crate) const GUARD_IMAGE: ResourceId = ResourceId(3);
pub(crate) const SWORD_IMAGE: ResourceId = ResourceId(4);
pub(crate) const MAUL_IMAGE: ResourceId = ResourceId(5);
pub(crate) const FIR: ResourceId = ResourceId(6);
pub(crate) const OAK: ResourceId = ResourceId(7);
pub(crate) const GOLD: ResourceId = ResourceId(8);
pub(crate) const ROWAN: ResourceId = ResourceId(9);
pub(crate) const STONE: ResourceId = ResourceId(10);
pub(crate) const CRAG: ResourceId = ResourceId(11);
pub(crate) const WALL: ResourceId = ResourceId(12);
pub(crate) const BEACON: ResourceId = ResourceId(13);
pub(crate) const GRASS: ResourceId = ResourceId(14);
pub(crate) const EARTH: ResourceId = ResourceId(15);
pub(crate) const HERO_MATTER: ResourceId = ResourceId(18);
pub(crate) const GUARD_MATTER: ResourceId = ResourceId(19);
pub(crate) const SWORD_MATTER: ResourceId = ResourceId(20);
pub(crate) const MAUL_MATTER: ResourceId = ResourceId(21);
pub(crate) const BEACON_MATTER: ResourceId = ResourceId(22);
pub(crate) const SHALLOWS: ResourceId = ResourceId(23);
pub(crate) const HERO: ResourceId = ResourceId(24);
pub(crate) const GUARD: ResourceId = ResourceId(25);
pub(crate) const SWORD: ResourceId = ResourceId(26);
pub(crate) const MAUL: ResourceId = ResourceId(27);
pub(crate) const STONES_FILE: ResourceId = ResourceId(29);
pub(crate) const BEACON_FILE: ResourceId = ResourceId(30);
/// The place: the sky in seven pictures, the ground, and what it is of.
pub(crate) const HEAVEN: SkyImages = SkyImages {
    bowl: [
        ResourceId(31),
        ResourceId(32),
        ResourceId(33),
        ResourceId(34),
        ResourceId(35),
        ResourceId(36),
        ResourceId(37),
    ],
    hills: ResourceId(45),
    clouds: [ResourceId(46), ResourceId(47), ResourceId(48)],
    glow: SPARK,
};
pub(crate) const SKY_FILE: ResourceId = ResourceId(49);
pub(crate) const SAND_MATTER: ResourceId = ResourceId(50);
pub(crate) const MARK_FILE: ResourceId = ResourceId(38);
pub(crate) const SAND: ResourceId = ResourceId(39);
pub(crate) const CLIFF: ResourceId = ResourceId(40);
/// What is low and grows: its picture, its forms, and where each stands.
pub(crate) const PLANTS: ResourceId = ResourceId(17);
pub(crate) const LOW_FILE: ResourceId = ResourceId(41);
pub(crate) const PLANTS_FILE: ResourceId = ResourceId(42);
pub(crate) const ROCKS_FILE: ResourceId = ResourceId(43);
/// The trees' forms; the pine's picture, beside the others'.
pub(crate) const WOOD_FILE: ResourceId = ResourceId(28);
pub(crate) const PINE: ResourceId = ResourceId(16);

/// The guard in a simpler form, for one who stands far away.
pub(crate) const GUARD_FAR: ResourceId = ResourceId(44);
/// What the figures wear: a picture of its own beside the one of their bodies.
pub(crate) const HERO_CLOTH: ResourceId = ResourceId(51);
pub(crate) const GUARD_CLOTH: ResourceId = ResourceId(52);
pub(crate) const HERO_WEAVE: ResourceId = ResourceId(53);
/// Where the light of his lantern is set, about the joint it hangs by: a
/// step ahead of the flame. A lamp casts no shadow, and one at his very hip
/// would shine through him on the folds of the cloak behind.
pub(crate) const LANTERN: [f32; 3] = [0.0, -0.10, 0.55];
pub(crate) const GUARD_WEAVE: ResourceId = ResourceId(54);
/// The hero in a simpler form, for the others who play when they are far away.
pub(crate) const HERO_FAR: ResourceId = ResourceId(55);
/// What is heard on the hill (`kullens` in the smithy's `platsljud.py`): two files.
pub(crate) const HEARD: ResourceId = ResourceId(56);

/// The bodies, and which places need them. This game has one place.
static WARES: [Ware; 7] = [
    Ware::file("hero", HERO, HERO_IMAGE, ALL),
    Ware::file("guard", GUARD, GUARD_IMAGE, ALL),
    Ware::file("svard", SWORD, SWORD_IMAGE, ALL),
    Ware::file("slagga", MAUL, MAUL_IMAGE, ALL),
    Ware::file("fyr", BEACON_FILE, BEACON, ALL),
    Ware::file("guard-far", GUARD_FAR, GUARD_IMAGE, ALL),
    Ware::file("hero-far", HERO_FAR, HERO_IMAGE, ALL),
];

/// What the player can do, and with what from the start.
pub(crate) const WAY: [usize; 4] = [0, 1, 2, 3];
pub(crate) const HEW: usize = 4;
pub(crate) const ROLL: usize = 5;
pub(crate) const LEAP: usize = 6;
pub(crate) const LOCK: usize = 7;
pub(crate) const HEAVY: usize = 8;
pub(crate) const BLOCK: usize = 9;
static ACTS: [Act; 10] = [
    Act::key("ahead", key::W),
    Act::key("left", key::A),
    Act::key("back", key::S),
    Act::key("right", key::D),
    Act::mouse("hew", button::PRIMARY).or(key::E).pad(pad::WEST),
    // Pressed it is a roll, and held a rush.
    Act::key("roll", key::SHIFT).pad(pad::EAST | trigger::RIGHT),
    Act::key("leap", key::SPACE).pad(pad::SOUTH),
    Act::key("lock", key::Q).pad(pad::RIGHT_STICK),
    Act::mouse("heavy", button::SECONDARY)
        .or(key::letter('R'))
        .pad(pad::NORTH),
    // F first: in a browser Ctrl and W close the page.
    Act::key("guard", key::letter('F'))
        .or(key::CTRL)
        .pad(pad::LEFT_SHOULDER | trigger::LEFT),
];

/// What is kept for the one who plays. When it changes: another number in
/// [`SAVES`], and a function that reads the form before.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Home {
    pub(crate) name: String,
    /// How many times the beacon has been lit, and the best time in steps.
    pub(crate) lit: u32,
    pub(crate) best: u32,
    /// Hundredths.
    pub(crate) sound: u8,
    pub(crate) music: u8,
    pub(crate) shakes: bool,
    pub(crate) keys: Vec<Kept>,
}
wire!(struct Home { name, lit, best, sound, music, shakes, keys });

impl Default for Home {
    fn default() -> Self {
        Home {
            name: String::new(),
            lit: 0,
            best: 0,
            sound: 80,
            music: 50,
            shakes: true,
            keys: Vec::new(),
        }
    }
}

pub(crate) const SAVES: Saves<Home> = Saves::new("home", 1, &[]);

/// What the page shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Shows {
    Title,
    Plays,
    Paused,
}

pub(crate) struct Page {
    pub(crate) window: Window,
    pub(crate) menu: Menu,
    pub(crate) table: Table<Game, SEATS>,
    pub(crate) home: Home,
    shelf: Shelf,
    pub(crate) shows: Shows,
    pub(crate) acts: Acts<10>,
    pub(crate) aim: Aim,
    store: Store,
    world: World,
    people: Option<People>,
    sounds: Sounds,
    /// What is heard of the hill itself, and the feet that came down in this
    /// frame.
    heard: Heard,
    feet: Vec<Foot>,
    whole: bool,
    fx: Fx,
    cam: Follow,
    veil: Veil,
    eye: Eye,
    /// What has been pressed and no step has asked for yet.
    press: u8,
    /// What is told of what is kept, and until when.
    pub(crate) said: (&'static str, f32),
    /// The one that lies under the account when both have gone on: the player
    /// is to say which.
    pub(crate) there: Option<Home>,
    /// Seconds since the page began; when the player was last struck, and last
    /// struck somebody, and how hard.
    now: f32,
    /// How long the picture before this one stood.
    pub(crate) dt: f32,
    struck: (f32, f32),
    bit: (f32, f32),
    locked: bool,
}

/// The tangent of half of what the picture shows from top to bottom
/// (`follow::Ways::half`, 0.42 radians).
const HALF_TAN: f32 = 0.447;

impl Page {
    /// A little more of the hill, the figures and the sounds; true when all
    /// is there. One thing a frame, so that none takes too long.
    #[inline(never)]
    fn loads(&mut self) -> Result<bool, VyError> {
        if self.whole {
            return Ok(true);
        }
        let spent = self.store.frame(0)?;
        if spent == 0
            && self.store.is_there()
            && self.world.builds(&self.store)?
            && self.sounds.makes()
        {
            self.people = People::of(&self.store);
            self.whole = self.people.is_some();
            // To make them is a frame's work: the next is the first with them.
        }
        Ok(false)
    }

    /// What the player asks of the rules now. A press is in one ask alone.
    fn ask(&mut self) -> Ask {
        if self.shows != Shows::Plays {
            self.press = 0;
            return Ask::default();
        }
        let [right, ahead] = self.acts.way(WAY);
        let (s, c) = (sin(self.cam.yaw), cos(self.cam.yaw));
        // A picture may come more often than a step: what is pressed waits.
        for (act, bit) in [
            (HEW, fight::HEWS),
            (ROLL, fight::ROLLS),
            (LEAP, fight::LEAPS),
        ] {
            if self.acts.takes(act) {
                self.press |= bit;
            }
        }
        let press = self.press;
        let go = [s * ahead + c * right, c * ahead - s * right];
        if press & fight::HEWS != 0 || self.acts.holds(HEAVY) {
            // Without a mouse a blow goes to the one that is meant.
            let (at, marks) = (self.stands(), self.marks());
            self.aim.strikes(at, go, &marks);
        }
        let mut hold = 0;
        for (act, bit) in [
            (BLOCK, fight::GUARDS),
            (HEAVY, fight::HEAVY),
            (ROLL, fight::RUSHES),
        ] {
            if self.acts.holds(act) {
                hold |= bit;
            }
        }
        let on = self.aim.on() as u8;
        Ask {
            hold,
            on,
            ..Ask::to(go, press)
        }
    }

    /// Where the player stands.
    fn stands(&self) -> [f32; 2] {
        self.table.world().heroes[self.table.me()].body.at
    }

    /// The guards that have seen somebody: those the eye can be on.
    pub(crate) fn marks(&self) -> Vec<Mark> {
        let me = self.table.me();
        (1..)
            .zip(&crowd::drawn(self.table.world()).guards)
            .filter(|(_, g)| {
                matches!(
                    g.does,
                    rules::Does::Hunts
                        | rules::Does::Hews
                        | rules::Does::Hurts
                        | rules::Does::Reels
                )
            })
            .map(|(id, g)| Mark {
                busy: g.does == rules::Does::Hews && g.hunts(me),
                ..Mark::man(id, g.body.at)
            })
            .collect()
    }

    /// The rules go on, and what came of it is heard, seen and kept.
    #[inline(never)]
    fn steps(&mut self, dt: f32) -> Result<(), VyError> {
        let (mut ask, mut asked) = (self.ask(), false);
        self.table.frame(dt, false, |_| {
            let now = ask;
            (ask.press, asked) = (0, true);
            now
        });
        if asked {
            self.press = 0;
        }
        for h in self.table.news() {
            self.sounds.hears(&h);
            let mine = usize::from(h.who) == self.table.me();
            match h.what {
                What::Hurt if mine => self.struck = (self.now, 1.0),
                What::Bites if mine => {
                    self.struck = (self.now, 0.35);
                    // The last of a row and a heavy one are felt the most.
                    let me = &self.table.world().heroes[self.table.me()].fight;
                    let hard = if me.does == fight::Does::Heavy
                        || me.n > 0 && usize::from(me.n) + 1 == ARMS.quick.len()
                    {
                        1.0
                    } else {
                        0.6
                    };
                    self.bit = (self.now, hard);
                    self.aim.bites();
                }
                What::Parries if mine => self.bit = (self.now, 1.0),
                What::Bears if mine => self.struck = (self.now, 0.5),
                What::Slams if mine => {
                    self.struck = (self.now, 0.6);
                    self.bit = (self.now, 1.0);
                }
                // It was the blow just before that did it.
                What::Beaten if self.bit.0 == self.now => self.bit.1 = 1.0,
                What::Rises if mine => self.cam.leaps(),
                What::Lit => {
                    self.home.lit += 1;
                    let took = self.table.world().took();
                    if self.home.best == 0 || took < self.home.best {
                        self.home.best = took;
                    }
                    self.keeps();
                }
                _ => {}
            }
        }
        let Some(people) = &mut self.people else {
            return Ok(());
        };
        let (rules, me) = (crowd::drawn(self.table.world()), self.table.me());
        vy_sdk::span!("poses");
        people.pose(&rules, me, dt)?;
        vy_sdk::span!("sparks and steps");
        self.fx.frame(&rules, people, self.now);
        self.feet.extend(people.fell().iter().map(|foot| Foot {
            at: foot.at,
            hard: if foot.who == me { 0.6 } else { 0.4 },
        }));
        Ok(())
    }

    /// Keeps what is to be kept. Without the leave to, the game goes on.
    pub(crate) fn keeps(&mut self) {
        self.home.keys = self.acts.kept();
        if SAVES.save(&self.home) == Err(VyError::Quota) {
            self.says(words::NO_ROOM);
        }
    }

    fn says(&mut self, what: &'static str) {
        self.said = (what, self.now + 8.0);
    }

    /// The player wants it kept under their Vy-ID as well. The client may ask
    /// who they are, so it is only done after a press.
    pub(crate) fn shelves(&mut self) {
        self.shelf.begins(&SAVES);
    }

    pub(crate) fn is_shelved(&self) -> bool {
        self.shelf.is_open()
    }

    /// The player has said which of the two goes on.
    pub(crate) fn chooses_home(&mut self, here: bool) {
        self.there = None;
        self.shelf.chooses(here);
    }

    /// What is kept under the account comes and goes, and what came of it is
    /// told.
    fn keeps_there(&mut self, dt_ms: i32) {
        let ms = dt_ms.max(0) as u32;
        match self.shelf.frame(&SAVES, &mut self.home, ms) {
            None => {}
            Some(Tells::Took) => {
                self.acts.takes_up(&self.home.keys);
                self.menu.sets(&self.home);
                self.tunes();
                self.says(words::TOOK);
            }
            Some(Tells::Two { there }) => self.there = Some(there),
            Some(Tells::Not(why)) => self.says(match why {
                Why::NoId => words::NO_ID,
                Why::NoShelf => words::NO_SHELF,
                Why::Newer => words::NEWER,
                Why::TooLarge => words::TOO_LARGE,
            }),
        }
    }

    /// The eye: behind the one who plays, or round the hill before that.
    #[inline(never)]
    fn looks(&mut self, dt: f32) {
        let me = self.table.me();
        let place = self.people.as_ref().and_then(|p| p.place(me));
        if self.shows == Shows::Title || place.is_none() {
            // From the sea, with the whole island and the evening behind it.
            let a = 2.62 + 0.30 * sin(0.05 * self.now);
            let at = [52.0 * sin(a), 5.6, 52.0 * cos(a)];
            // The island beside the title, and not behind it.
            let left = if self.aside() { 11.0 } else { 0.0 };
            self.eye = Eye {
                at,
                target: [left * cos(a), 4.6, -left * sin(a)],
                wide: 1.0,
                far: 9.0,
            };
            return;
        }
        let at = place.unwrap_or_default();
        // Nearer the middle where the window is narrow.
        let narrow = self.narrow();
        self.cam.ways.side = 0.55 * narrow * narrow;
        let (here, marks) = (self.stands(), self.marks());
        if self.shows == Shows::Plays {
            if self.acts.takes(LOCK) {
                self.aim.locks(here, self.cam.yaw, &marks);
            }
            let itself = self.acts.by_pad();
            self.aim.frame(dt, itself, here, self.cam.yaw, &marks);
        }
        let by = self.acts.looks(dt);
        self.cam.turn(self.aim.looks(by, here, &marks));
        self.aim.turns(dt, &mut self.cam, here, &marks);
        // Without a mouse that is locked the arrows turn it.
        let held = |code| if key_down(code) { 1.0 } else { 0.0 };
        let turns = held(key::RIGHT) - held(key::LEFT);
        self.cam.turn([2.4 * dt * turns, 0.0]);
        #[cfg(feature = "crowd")]
        self.cam.turn([crowd::TURN, 0.0]);
        let hero = &self.table.world().heroes[me];
        let mut held = Held::man(on(at, hero.body.y));
        // The nearest who hunts him is to be in the picture as well.
        let near = self
            .table
            .world()
            .guards
            .iter()
            .filter(|g| matches!(g.does, rules::Does::Hunts | rules::Does::Hews))
            .map(|g| (rules::far(at, g.body.at), g.body.at))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        held.foe = near.filter(|n| n.0 < 7.0).map(|n| (on(n.1, 0.0), 1.9));
        self.eye = self.cam.step(dt, &held, &hill::open);
        let chest = on(at, 1.15);
        self.world.veils(&mut self.veil, dt, self.eye.at, chest);
        if self.home.shakes {
            let (at, hard) = self.struck;
            let [x, y] = beat::shake(self.now - at, hard);
            self.eye.target = add(self.eye.target, [0.14 * x, 0.14 * y, 0.0]);
            let (at, hard) = self.bit;
            self.eye = self.eye.jolted(beat::jolt(self.now - at, hard));
        }
    }

    /// A window higher than it is wide shows more up and down, or he would not
    /// have room in it: how much closer things are drawn, 1 in a wide one.
    fn narrow(&self) -> f32 {
        (1.15 * self.window.width / self.window.height.max(1.0)).clamp(0.55, 1.0)
    }

    fn scene(&self) -> Scene {
        let (w, h) = (self.window.width, self.window.height);
        let middle = match self.people.as_ref().and_then(|p| p.place(self.table.me())) {
            Some(at) if self.shows != Shows::Title => on(at, 1.0),
            _ => on([0.0; 2], 0.0),
        };
        let focal = 0.5 * h / HALF_TAN * self.narrow() / self.eye.wide;
        let view = look(self.eye.at, self.eye.target);
        self.world.light().scene(view, focal, (w, h), middle)
    }

    #[inline(never)]
    fn picture(&mut self, f: &mut Frame, dt: f32) -> Result<(), VyError> {
        let Some(people) = &self.people else {
            return Ok(());
        };
        let rules = &crowd::drawn(self.table.world());
        f.scene(&self.scene())?;
        let sight = Sight::new(&self.scene(), (self.window.width, self.window.height));
        self.world.meshes(f, &sight)?;
        people.meshes(f, self.eye.at, &sight)?;
        f.look(&self.world.light().look())?;
        let lights = self.fx.lights(rules, people, self.eye.at, self.now);
        for light in lights.into_iter().take(8) {
            f.light(&light)?;
        }
        f.shade(&Shade {
            ao_radius: 0.6,
            ao_strength: 0.6,
            soft: 2,
            sharp: 8,
            shafts: 0.0,
        })?;
        f.grade(&Grade {
            saturation: 0.97,
            contrast: 1.06,
            warmth: 0.08,
            vignette: 0.22,
            sharpen: 0.12,
        })?;
        self.world.matters(f, self.now)?;
        // The figures first: a list has room for so much, and the last of the
        // grass is what can be left out.
        vy_sdk::span!("figures");
        people.bends(f, rules, self.eye.at, &sight)?;
        match self.world.many(
            f,
            &sight,
            &self.veil,
            (self.eye.at, self.eye.target),
            (dt, people.fuel(self.eye.at, &sight)),
        ) {
            Err(VyError::DlFull) => {}
            other => other?,
        }
        self.world.waters(f, self.now)?;
        self.fx.draws(f, rules, &self.world, self.now)
    }

    /// Goes into the game: alone, or in a room.
    pub(crate) fn begins(&mut self, code: Option<&str>) {
        let name = self.home.name.clone();
        match code {
            None => {
                let seed = (1000.0 * self.now) as u64;
                self.table.alone(seed, name.as_bytes());
            }
            Some(code) => {
                if self.table.joins(code, name.as_bytes()).is_err() {
                    // `seat` says why.
                    return;
                }
            }
        }
        self.cam = Follow::new(0.0);
        self.aim = Aim::new();
        self.shows = Shows::Plays;
        self.acts.rests();
        self.keeps();
        self.locks();
    }

    /// Asks for the mouse. Where there is none to lock the page goes on
    /// without it.
    pub(crate) fn locks(&mut self) {
        if !self.locked && !self.acts.by_pad() {
            let _ = pointer_lock(true);
        }
    }

    pub(crate) fn pauses(&mut self) {
        self.shows = Shows::Paused;
        self.acts.rests();
        if self.locked {
            let _ = pointer_lock(false);
        }
    }

    pub(crate) fn goes_on(&mut self) {
        self.shows = Shows::Plays;
        self.acts.rests();
        self.locks();
    }

    pub(crate) fn leaves(&mut self) {
        self.table.leaves();
        self.table.alone(1, self.home.name.as_bytes());
        self.shows = Shows::Title;
        self.keeps();
    }

    /// The strengths of the buses, as the player has set them.
    pub(crate) fn tunes(&mut self) {
        let part = |v: u8| f32::from(v) / 100.0;
        let desk = &mut self.sounds.desk;
        desk.set_bus(sounds::WORLD, part(self.home.sound));
        desk.set_bus(sounds::MUSIC, part(self.home.music));
    }

    /// Where a place in the world is in the window, and how far off; `None`
    /// behind the eye.
    pub(crate) fn seen(&self, p: V3) -> Option<(f32, f32, f32)> {
        let scene = self.scene();
        let v = vy_sdk::space::apply(&scene.view, p);
        (v[2] > 0.3).then(|| {
            let k = scene.focal / v[2];
            (scene.centre[0] + k * v[0], scene.centre[1] - k * v[1], v[2])
        })
    }

    pub(crate) fn people(&self) -> Option<&People> {
        self.people.as_ref()
    }

    /// How much there is of what the page needs, 0 to 1.
    pub(crate) fn share(&self) -> f32 {
        0.7 * self.store.share() + 0.3 * self.world.share()
    }
}

impl App for Page {
    fn init(window: Window, _: i32) -> Result<Self, VyError> {
        let (mut home, how) = SAVES.load();
        // One that was laid aside by an older page goes on when more had been
        // done in it.
        if let Some(on) = SAVES.takes_up(&home, |a, b| a.lit > b.lit) {
            home = on;
        }
        let mut acts = Acts::new(&ACTS);
        acts.takes_up(&home.keys);
        let mut page = Page {
            window,
            menu: Menu::new(&home)?,
            table: Table::new(PAGE),
            shelf: Shelf::new(PAGE),
            home,
            shows: Shows::Title,
            acts,
            aim: Aim::new(),
            store: Store::new(&WARES),
            world: World::default(),
            people: None,
            sounds: Sounds::new(),
            heard: Heard::new(HEARD),
            feet: Vec::new(),
            whole: false,
            fx: Fx::default(),
            cam: Follow::new(0.0),
            veil: Veil::default(),
            eye: Eye {
                at: [0.0, 9.0, -20.0],
                target: [0.0, 6.0, 0.0],
                wide: 1.0,
                far: 9.0,
            },
            press: 0,
            said: ("", 0.0),
            there: None,
            now: 0.0,
            dt: 0.0,
            struck: (-9.0, 0.0),
            bit: (-9.0, 0.0),
            locked: false,
        };
        page.table.alone(1, page.home.name.as_bytes());
        page.tunes();
        match how {
            // Nothing is lost: a page that can read it finds it again.
            Loaded::LaidAside(_) => page.says(words::ASIDE),
            Loaded::Stays => page.says(words::NO_ROOM),
            Loaded::Found | Loaded::New => {}
        }
        // One who has kept their game under Vy-ID before finds it here again,
        // without being asked anything.
        if page.shelf.has_been(&SAVES) {
            page.shelf.begins(&SAVES);
        }
        Ok(page)
    }

    /// Its parts are functions of their own in the module too, not only here:
    /// what is called from one place the compiler lays in that place, and a
    /// client takes no function with more than 4 096 branches. So the large
    /// ones say `#[inline(never)]`.
    fn frame(&mut self, f: &mut Frame, dt_ms: i32) -> Result<(), VyError> {
        let dt = dt_ms.clamp(0, 100) as f32 / 1000.0;
        self.now += dt;
        self.dt = dt;
        // It is a game: there is always another frame.
        request_frame();
        vy_sdk::span!("loading");
        if !self.loads()? {
            return self.curtain(f);
        }
        vy_sdk::span!("rules");
        self.sounds.desk.frame(now_ms());
        // Alone a pause is a pause. In a room the others go on.
        let stands = self.shows == Shows::Paused && self.table.seat() == Seat::Alone;
        if !stands {
            self.steps(dt)?;
        }
        if let Seat::Lost(_) = self.table.seat() {
            // Back to the title, which says why.
            if self.shows != Shows::Title {
                self.pauses();
                self.shows = Shows::Title;
            }
        }
        self.keeps_there(dt_ms);
        vy_sdk::span!("the eye");
        self.looks(dt);
        let way = unit(vy_sdk::space::sub(self.eye.target, self.eye.at));
        let rules = self.table.world();
        let burns = if rules.lit > 0 { 0.9 } else { 0.0 };
        self.sounds.frame((self.eye.at, way), burns);
        // The sea, the wind and the birds, and steps that sound of what is
        // under them.
        let around = Around {
            roof: false,
            wind: 0.8,
        };
        let (desk, feet) = (&mut self.sounds.desk, core::mem::take(&mut self.feet));
        self.heard
            .plays(desk, now_ms(), (self.eye.at, way), around, &feet);
        self.picture(f, dt)?;
        vy_sdk::span!("on the screen");
        self.sounds.send();
        self.over(f)
    }

    fn event(&mut self, event: Event<'_>) -> bool {
        if self.table.event(&event) || self.shelf.event(&SAVES, &event) {
            return true;
        }
        if let Event::PointerLock { locked, why } = event {
            self.locked = locked;
            // Escape lets go of the mouse, and that is how one pauses.
            if !locked && why == lock::BY_USER && self.shows == Shows::Plays {
                self.pauses();
            }
        }
        if let Event::Pad(p) = event {
            // Start is the menus' whatever is shown.
            let start = p.down(pad::START);
            if start && !self.menu.start {
                match self.shows {
                    Shows::Title => self.begins(None),
                    Shows::Plays => self.pauses(),
                    Shows::Paused => self.goes_on(),
                }
            }
            self.menu.start = start;
        }
        if !self.whole {
            // The curtain has nothing to press.
            return false;
        }
        if self.shows != Shows::Plays || self.done() {
            self.acts.event(&event);
            return self.chooses(event);
        }
        match event {
            Event::KeyDown {
                code: key::ESCAPE, ..
            } => self.pauses(),
            // A press in the game takes the mouse again.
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

impl Page {
    /// Whether it is over: the beacon has burnt for a while.
    pub(crate) fn done(&self) -> bool {
        let w = self.table.world();
        w.lit > 0 && w.step.saturating_sub(w.lit) > 150
    }

    /// Whether the player lies on the ground.
    pub(crate) fn lies(&self) -> bool {
        !self.table.world().heroes[self.table.me()].fight.up()
    }
}

vy_sdk::export!(Page);
