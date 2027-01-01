//! A place and one who walks in it: the page `vy_smith` begins with.
//!
//! What was forged is in `forged.rs`, which the smithy writes: do not change
//! it. Every figure there goes about by itself, each round a spot of its own.
//! The first is the one the eye is behind, and is steered when somebody takes a
//! key (W A S D, shift to hurry, the mouse or the arrows to look); the others
//! stop, turn to it and greet when it comes near. Without a place they are on a
//! bare floor. Change all of this file into the page you want.
#![cfg_attr(target_arch = "wasm32", no_std)]

extern crate alloc;

use alloc::vec;
use alloc::vec::Vec;

use vy_place::sky::Light;
use vy_place::Place;
use vy_sdk::acts::{key, Act, Acts};
use vy_sdk::event::{lock, pad};
use vy_sdk::figure::{Figure, Things};
use vy_sdk::follow::{Eye, Follow, Held};
use vy_sdk::load::ALL;
use vy_sdk::m3::{self, Grade, Matter, Mesh, Model, ModelId, Relief};
use vy_sdk::math::{atan2, cos, exp, sin, sqrt};
use vy_sdk::prelude::*;
use vy_sdk::sight::Sight;
use vy_sdk::space::{look, place, V3};
use vy_sdk::store::{Store, Ware};
use vy_sdk::walk::{Ask, Gait, Land, Solid, Walker, DT};
use vy_sdk::{key_down, pointer_lock};

mod forged;

/// What the page is called, and what it shows to one who does not see it.
const TITLE: &str = "En plats";
const ALT: &str = "Någon går omkring på en plats.";

const WAY: [usize; 4] = [0, 1, 2, 3];
const HURRY: usize = 4;
static ACTS: [Act; 5] = [
    Act::key("ahead", key::W),
    Act::key("left", key::A),
    Act::key("back", key::S),
    Act::key("right", key::D),
    Act::key("hurry", key::SHIFT).pad(pad::EAST),
];
/// The tangent of half of what the picture shows from top to bottom.
const HALF_TAN: f32 = 0.42;
/// How long nobody asks for anything before it goes about by itself.
const ALONE: f32 = 4.0;
/// How near the first has to come for the others to greet it, and how far it
/// has to go before they greet it again.
const NEAR: [f32; 2] = [3.5, 7.0];

/// Bare floor, for a page that has no place.
struct Floor;

impl Land for Floor {
    fn ground(&self, _: [f32; 2]) -> Option<f32> {
        Some(0.0)
    }
    fn water(&self, _: [f32; 2]) -> f32 {
        0.0
    }
    fn solids(&self, _: [f32; 2], _: f32, _: &mut dyn FnMut(&Solid)) {}
}

/// One who walks.
struct Walks {
    made: &'static forged::Figure,
    figure: Figure<'static>,
    held: Option<Things<'static>>,
    body: Walker,
    yaw: f32,
    /// How fast it goes, and how far it has gone: the legs go by that.
    speed: f32,
    gone: f32,
    /// Seconds in what it does when it stands.
    stood: f32,
    /// Where it keeps to by itself, which point it is on its way to, and for
    /// how long it has been.
    home: [f32; 2],
    to: usize,
    tried: f32,
    /// Seconds since it met the first, while that is near.
    met: Option<f32>,
}

impl Walks {
    /// A movement of its own, when it has one of that name.
    fn has(&self, name: &str) -> Option<(&'static str, f32, f32)> {
        self.made.moves.iter().copied().find(|m| m.0 == name)
    }

    /// How fast its own step brings it.
    fn fast(&self) -> f32 {
        self.has("Ga").map_or(1.2, |m| m.2 / m.1)
    }

    /// Turns to `yaw`, the short way round.
    fn turns(&mut self, yaw: f32, quick: f32) {
        let off = yaw - self.yaw;
        self.yaw += atan2(sin(off), cos(off)) * (1.0 - exp(-quick * DT));
    }

    /// A step of it, `go` metres a second.
    fn step(&mut self, place: Option<&Place>, go: [f32; 2]) {
        let was = self.body.at;
        let ask = Ask {
            go,
            ..Ask::default()
        };
        match place {
            Some(p) => {
                self.body.step(p.ground(), &Gait::HUMAN, &ask);
                self.body.at = p.ground().keeps(self.body.at);
            }
            None => {
                self.body.step(&Floor, &Gait::HUMAN, &ask);
            }
        }
        let way = [self.body.at[0] - was[0], self.body.at[1] - was[1]];
        let far = long(way);
        self.gone += far;
        self.speed += (far / DT - self.speed) * 0.2;
        if far > 0.2 * DT {
            self.turns(atan2(way[0], way[1]), 9.0);
        }
    }

    /// The way it goes by itself: from one point to the next round its home.
    fn by_itself(&mut self, place: Option<&Place>) -> [f32; 2] {
        let a = 1.9 * self.to as f32;
        let far = 2.5 + (self.to % 3) as f32;
        let mut to = [self.home[0] + far * sin(a), self.home[1] + far * cos(a)];
        if let Some(p) = place {
            to = p.ground().keeps(to);
        }
        let way = [to[0] - self.body.at[0], to[1] - self.body.at[1]];
        let left = long(way);
        self.tried += DT;
        // There, or it has tried for long enough: something is in the way.
        if left < 0.4 || self.tried > 9.0 {
            self.to += 1;
            self.tried = 0.0;
        }
        way.map(|v| v / left.max(0.01))
    }

    /// A step of one of the others, with the first at `first`.
    fn beside(&mut self, place: Option<&Place>, first: [f32; 2]) {
        let way = [first[0] - self.body.at[0], first[1] - self.body.at[1]];
        let far = long(way);
        if far > NEAR[1] {
            self.met = None;
        }
        if far < NEAR[0] || self.met.is_some_and(|t| t < 3.0) {
            self.met = Some(self.met.map_or(0.0, |t| t + DT));
            self.step(place, [0.0; 2]);
            return self.turns(atan2(way[0], way[1]), 4.0);
        }
        let fast = self.fast();
        let go = self.by_itself(place).map(|v| v * fast);
        self.step(place, go);
    }

    /// The pose for where it is: a step so long as the ground it covers.
    fn poses(&mut self, dt: f32, height: f32) -> Result<(), VyError> {
        let moves = self.made.moves;
        let walks = self
            .has("Ga")
            .or_else(|| moves.iter().copied().find(|m| m.2 > 0.0));
        let greets = self.met.zip(self.has("Halsa")).filter(|(t, m)| *t < m.1);
        let (clip, t) = match (walks.filter(|_| self.speed > 0.15), greets) {
            (Some((name, long, way)), _) => (name, self.gone / way % 1.0 * long),
            (None, Some((t, (name, _, _)))) => (name, t),
            (None, None) => {
                self.stood += dt;
                let stands = self.has("Star").or(moves.first().copied());
                let (name, long, _) = stands.ok_or(VyError::Resource)?;
                (name, self.stood % long)
            }
        };
        let pose = self.figure.clip(clip, t, None)?;
        let [x, z] = self.body.at;
        let at = place([x, height + self.body.y, z], self.yaw);
        self.figure.go(pose, 1.0 - exp(-10.0 * dt), at);
        Ok(())
    }

    fn fuel(&self) -> f32 {
        self.figure.fuel() + self.held.as_ref().map_or(0.0, Things::fuel)
    }
}

fn long(v: [f32; 2]) -> f32 {
    sqrt(v[0] * v[0] + v[1] * v[1])
}

struct Page {
    window: Window,
    acts: Acts<5>,
    store: Store,
    place: Option<Place>,
    floor: Option<ModelId>,
    /// The first is the one the eye is behind.
    who: Vec<Walks>,
    ready: bool,
    cam: Follow,
    eye: Eye,
    now: f32,
    owed: f32,
    /// Seconds since anything was asked for.
    alone: f32,
    locked: bool,
    big: StyleId,
}

impl Page {
    /// A little more of what is needed; true when all is there.
    fn loads(&mut self) -> Result<bool, VyError> {
        if self.ready {
            return Ok(true);
        }
        if self.store.frame(0)? > 0 || !self.store.is_there() {
            return Ok(false);
        }
        let from = match &mut self.place {
            Some(place) => {
                if !place.builds()? {
                    return Ok(false);
                }
                self.cam = Follow::new(place.ground().yaw());
                place.ground().start()
            }
            None => {
                let mut m = Model::new();
                vy_sdk::shapes::grid(&mut m, 12, 12, |u, v| {
                    let p = [40.0 * u - 20.0, 0.0, 40.0 * v - 20.0];
                    (p, [0.0, 1.0, 0.0], [u, v], [150, 146, 138])
                });
                self.floor = Some(m3::upload(&m.to_bytes())?);
                [0.0; 2]
            }
        };
        for (k, &made) in forged::FIGURES.iter().enumerate() {
            let body = self.store.body(made.name).ok_or(VyError::Resource)?;
            let held = made.held.and_then(|(name, _)| self.store.body(name));
            let held = held.map(|b| Things::of(b, vec![(place([0.0; 3], 0.0), [1.0; 3])]));
            let home = if k == 0 { from } else { self.spot(from, k) };
            self.who.push(Walks {
                made,
                figure: Figure::of(body.painted(&[made.image, made.image2])),
                held,
                body: Walker::new(home),
                yaw: self.cam.yaw,
                speed: 0.0,
                gone: 0.0,
                stood: 1.7 * k as f32,
                home,
                to: k,
                tried: 0.0,
                met: None,
            });
        }
        self.ready = true;
        Ok(false)
    }

    /// A spot for the `k`th some metres ahead of `from`, now to the right and
    /// now to the left, in no trunk or stone.
    fn spot(&self, from: [f32; 2], k: usize) -> [f32; 2] {
        let free = |p: &[f32; 2]| match &self.place {
            Some(l) => {
                let y = l.height(*p);
                [0.3, 1.0]
                    .iter()
                    .all(|h| l.ground().open([p[0], y + h, p[1]]))
            }
            None => true,
        };
        let round = (0..12).map(|n| {
            let side = if k % 2 == 1 { 1.0 } else { -1.0 };
            let off = 0.3 * k.div_ceil(2) as f32 + 0.5 * n as f32;
            let a = self.cam.yaw + side * off;
            [from[0] + 5.0 * sin(a), from[1] + 5.0 * cos(a)]
        });
        let kept = round.map(|p| self.place.as_ref().map_or(p, |l| l.ground().keeps(p)));
        kept.clone().find(free).or(kept.last()).unwrap_or(from)
    }

    fn steps(&mut self, dt: f32) -> Result<(), VyError> {
        let [right, ahead] = self.acts.way(WAY);
        let (s, c) = (sin(self.cam.yaw), cos(self.cam.yaw));
        let go = [s * ahead + c * right, c * ahead - s * right];
        let far = long(go);
        self.alone = if far > 0.0 { 0.0 } else { self.alone + dt };
        let hurry = if self.acts.holds(HURRY) { 1.7 } else { 1.0 };
        let place = self.place.as_ref();
        self.owed = (self.owed + dt).min(6.0 * DT);
        while self.owed >= DT {
            self.owed -= DT;
            let Some((first, others)) = self.who.split_first_mut() else {
                return Ok(());
            };
            let go = match self.alone > ALONE {
                true => first.by_itself(place),
                false => go.map(|v| hurry * v / far.max(1.0)),
            };
            let fast = first.fast();
            first.step(place, go.map(|v| v * fast));
            for one in others {
                one.beside(place, first.body.at);
            }
        }
        for one in &mut self.who {
            let height = place.map_or(0.0, |p| p.height(one.body.at));
            one.poses(dt, height)?;
        }
        Ok(())
    }

    /// The eye goes behind it.
    fn looks(&mut self, dt: f32) {
        self.cam.turn(self.acts.looks(dt));
        let held = |code| if key_down(code) { 1.0 } else { 0.0 };
        let turns = held(key::RIGHT) - held(key::LEFT);
        self.cam.turn([1.6 * dt * turns, 0.0]);
        let at = self.at();
        let place = &self.place;
        let open = |p: V3| place.as_ref().is_none_or(|l| l.ground().open(p));
        self.eye = self.cam.step(dt, &Held::man(at), &open);
        let costs = self.who.iter().map(Walks::fuel).sum();
        if let Some(place) = &mut self.place {
            place.frames(dt, (self.eye.at, [at[0], at[1] + 1.15, at[2]]), costs);
        }
    }

    /// Where the first stands.
    fn at(&self) -> V3 {
        let at = self.who.first().map_or_else(
            || self.place.as_ref().map_or([0.0; 2], |p| p.ground().start()),
            |w| w.body.at,
        );
        let y = self.place.as_ref().map_or(0.0, |p| p.height(at));
        [at[0], y, at[1]]
    }

    /// The picture, in the order a list has it: what is solid, the look, what
    /// it is made of, what bends, what there is many of, and the water last.
    fn picture(&self, f: &mut Frame) -> Result<(), VyError> {
        let size = (self.window.width, self.window.height);
        let at = self.at();
        let bare = Light::default();
        let light = self.place.as_ref().map_or(&bare, |p| p.light());
        let focal = 0.5 * size.1 / HALF_TAN / self.eye.wide;
        let view = look(self.eye.at, self.eye.target);
        let scene = light.scene(view, focal, size, [at[0], at[1] + 1.0, at[2]]);
        f.scene(&scene)?;
        let sight = Sight::new(&scene, size);
        if let Some(place) = &self.place {
            place.meshes(f, &sight)?;
        }
        if let Some(floor) = self.floor {
            f.mesh(floor, &Mesh::new(place([0.0; 3], 0.0)))?;
        }
        for who in &self.who {
            if let Some(held) = &who.held {
                held.meshes_at(f, &grip(&who.figure))?;
            }
        }
        f.look(&light.look())?;
        f.shade(&light.shade())?;
        f.grade(&Grade {
            saturation: 0.96,
            contrast: 1.05,
            warmth: 0.03,
            vignette: 0.2,
            sharpen: 0.12,
        })?;
        // What the figures are made of: how deep their pictures are, and then
        // how they shine. Every relief comes before the first matter.
        let mut own = Vec::new();
        let mut made = |image, map| {
            own.push(Matter {
                image,
                map,
                glow: 1.0,
            });
        };
        for who in &self.who {
            let m = who.made;
            for image in [m.image, m.image2] {
                f.relief(&Relief {
                    image,
                    depth: 0.022,
                })?;
            }
            made(m.image, m.matter);
            made(m.image2, m.matter2);
            if let Some((_, [image, map, _])) = m.held {
                f.relief(&Relief {
                    image,
                    depth: 0.012,
                })?;
                made(image, map);
            }
        }
        match &self.place {
            Some(place) => place.matters(f, self.now, &own)?,
            None => own.iter().try_for_each(|m| f.matter(m))?,
        }
        for who in &self.who {
            who.figure.bends(f, [1.0; 3])?;
        }
        let Some(place) = &self.place else {
            return Ok(());
        };
        // A list has room for so much: the last of the grass can be left out.
        match place.many(f, &sight, self.eye.at) {
            Err(VyError::DlFull) => {}
            other => other?,
        }
        place.waters(f, &sight, self.now)
    }

    /// While it is made: how much of it is there.
    fn curtain(&self, f: &mut Frame) -> Result<(), VyError> {
        let (w, h) = (self.window.width, self.window.height);
        f.rect(Rect::new(0.0, 0.0, w, h), 0.0, Color::rgb(0x23, 0x2B, 0x25))?;
        let size = text_measure(self.big, w - 32.0, TITLE)?;
        let r = Rect::new(0.5 * (w - size.w), 0.36 * h, size.w, size.h);
        f.text(r.x, r.y, w - 32.0, self.big, TITLE)?;
        f.sem.node(Role::Heading, r, TITLE)?;
        let of = self.place.as_ref().map_or(1.0, Place::share);
        let share = (0.4 * self.store.share() + 0.6 * of).clamp(0.02, 1.0);
        let wide = (0.5 * w).min(320.0);
        let bar = Rect::new(0.5 * (w - wide), 0.36 * h + 76.0, share * wide, 6.0);
        f.rect(bar, 3.0, Color::rgb(0xEC, 0xE4, 0xD0))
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
        let mut wares = Vec::new();
        for made in forged::FIGURES {
            wares.push(Ware::file(made.name, made.file, made.image, ALL));
            if let Some((name, [image, _, file])) = made.held {
                wares.push(Ware::file(name, file, image, ALL));
            }
        }
        Ok(Page {
            window,
            acts: Acts::new(&ACTS),
            store: Store::new(&wares),
            place: forged::PLACE.map(Place::new),
            floor: None,
            who: Vec::new(),
            ready: false,
            cam: Follow::new(0.0),
            eye: Eye {
                at: [0.0, 9.0, -20.0],
                target: [0.0, 6.0, 0.0],
                wide: 1.0,
                far: 9.0,
            },
            now: 0.0,
            owed: 0.0,
            // It is on its way when the page opens.
            alone: ALONE,
            locked: false,
            big: text_style(Font::Sans, 44.0, 700, Color::rgb(0xEC, 0xE4, 0xD0))?,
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
        self.steps(dt)?;
        self.looks(dt);
        self.picture(f)?;
        let all = Rect::new(0.0, 0.0, self.window.width, self.window.height);
        f.sem.node(Role::Image, all, ALT)?;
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
            Event::PointerDown { .. } if !self.locked && !self.acts.by_pad() => {
                // Where there is no mouse to lock the page goes on without it.
                let _ = pointer_lock(true);
            }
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

#[cfg(not(target_arch = "wasm32"))]
fn main() {}
