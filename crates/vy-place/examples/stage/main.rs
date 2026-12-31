//! A place and one who walks in it: the page `vy_smith` begins with.
//!
//! What was forged is in `forged.rs`, which the smithy writes: do not change
//! it. The first figure there walks: by itself, round where it began, until
//! somebody takes a key (W A S D, shift to hurry, the mouse or the arrows to
//! look). Without a place it is on a bare floor. Change all of this file into
//! the page you want.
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
}

impl Walks {
    /// A step of it, `go` metres a second.
    fn step(&mut self, land: &impl Land, go: [f32; 2]) {
        let was = self.body.at;
        let ask = Ask {
            go,
            ..Ask::default()
        };
        self.body.step(land, &Gait::HUMAN, &ask);
        let way = [self.body.at[0] - was[0], self.body.at[1] - was[1]];
        let far = sqrt(way[0] * way[0] + way[1] * way[1]);
        self.gone += far;
        self.speed += (far / DT - self.speed) * 0.2;
        if far > 0.2 * DT {
            // It turns the way it goes, the short way round.
            let off = atan2(way[0], way[1]) - self.yaw;
            self.yaw += atan2(sin(off), cos(off)) * (1.0 - exp(-9.0 * DT));
        }
    }

    /// The pose for where it is: a step so long as the ground it covers.
    fn poses(&mut self, dt: f32, height: f32) -> Result<(), VyError> {
        let moves = self.made.moves;
        let of = |name: &str| moves.iter().find(|m| m.0 == name);
        let walks = of("Ga").or_else(|| moves.iter().find(|m| m.2 > 0.0));
        let (clip, t) = match walks.filter(|_| self.speed > 0.15) {
            Some(&(name, long, way)) => (name, self.gone / way % 1.0 * long),
            None => {
                self.stood += dt;
                let &(name, long, _) = of("Star").or(moves.first()).ok_or(VyError::Resource)?;
                (name, self.stood % long)
            }
        };
        let pose = self.figure.clip(clip, t, None)?;
        let [x, z] = self.body.at;
        let at = place([x, height + self.body.y, z], self.yaw);
        self.figure.go(pose, 1.0 - exp(-10.0 * dt), at);
        Ok(())
    }
}

struct Page {
    window: Window,
    acts: Acts<5>,
    store: Store,
    place: Option<Place>,
    floor: Option<ModelId>,
    who: Option<Walks>,
    ready: bool,
    cam: Follow,
    eye: Eye,
    now: f32,
    owed: f32,
    /// Seconds since anything was asked for, and where it goes by itself.
    alone: f32,
    to: usize,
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
        if let Some(&made) = forged::FIGURES.first() {
            let body = self.store.body(made.name).ok_or(VyError::Resource)?;
            let held = self.store.body("held").map(|b| {
                let one = vec![(place([0.0; 3], 0.0), [1.0; 3])];
                Things::of(b, one)
            });
            self.who = Some(Walks {
                made,
                figure: Figure::of(body.painted(&[made.image, made.image2])),
                held,
                body: Walker::new(from),
                yaw: self.cam.yaw,
                speed: 0.0,
                gone: 0.0,
                stood: 0.0,
            });
        }
        self.ready = true;
        Ok(false)
    }

    /// Where it goes by itself: from one point to the next, round where it
    /// began.
    fn by_itself(&mut self, at: [f32; 2]) -> [f32; 2] {
        let middle = self.place.as_ref().map_or([0.0; 2], |p| p.ground().start());
        let a = 1.9 * self.to as f32;
        let far = 2.5 + (self.to % 3) as f32;
        let mut to = [middle[0] + far * sin(a), middle[1] + far * cos(a)];
        if let Some(p) = &self.place {
            to = p.ground().keeps(to);
        }
        let way = [to[0] - at[0], to[1] - at[1]];
        let left = sqrt(way[0] * way[0] + way[1] * way[1]);
        // There, or it has tried for long enough: something is in the way.
        if left < 0.4 || self.alone > ALONE + 9.0 {
            self.to += 1;
            self.alone = ALONE;
        }
        [way[0] / left.max(0.01), way[1] / left.max(0.01)]
    }

    fn steps(&mut self, dt: f32) -> Result<(), VyError> {
        let [right, ahead] = self.acts.way(WAY);
        let (s, c) = (sin(self.cam.yaw), cos(self.cam.yaw));
        let mut go = [s * ahead + c * right, c * ahead - s * right];
        let long = sqrt(go[0] * go[0] + go[1] * go[1]);
        if long > 0.0 {
            self.alone = 0.0;
            go = go.map(|v| v / long.max(1.0));
        } else {
            self.alone += dt;
        }
        let at = self.who.as_ref().map_or([0.0; 2], |w| w.body.at);
        if self.alone > ALONE {
            go = self.by_itself(at);
        }
        let hurry = if self.acts.holds(HURRY) { 1.7 } else { 1.0 };
        let Some(who) = &mut self.who else {
            return Ok(());
        };
        // As fast as its own step brings it.
        let walks = who.made.moves.iter().find(|m| m.0 == "Ga");
        let fast = hurry * walks.map_or(1.2, |m| m.2 / m.1);
        self.owed = (self.owed + dt).min(6.0 * DT);
        while self.owed >= DT {
            self.owed -= DT;
            let go = go.map(|v| v * fast);
            match &self.place {
                Some(p) => {
                    who.step(p.ground(), go);
                    who.body.at = p.ground().keeps(who.body.at);
                }
                None => who.step(&Floor, go),
            }
        }
        let height = self.place.as_ref().map_or(0.0, |p| p.height(who.body.at));
        who.poses(dt, height)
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
        let costs = self.who.as_ref().map_or(0.0, |w| {
            w.figure.fuel() + w.held.as_ref().map_or(0.0, Things::fuel)
        });
        if let Some(place) = &mut self.place {
            place.frames(dt, (self.eye.at, [at[0], at[1] + 1.15, at[2]]), costs);
        }
    }

    /// Where the one who walks stands.
    fn at(&self) -> V3 {
        let at = self.who.as_ref().map_or_else(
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
        if let Some(who) = &self.who {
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
        // What the figure is made of: how deep its pictures are, and then how
        // they shine. Every relief comes before the first matter.
        let mut own = Vec::new();
        let mut made = |image, map| {
            own.push(Matter {
                image,
                map,
                glow: 1.0,
            });
        };
        if let Some(who) = &self.who {
            let m = who.made;
            for image in [m.image, m.image2] {
                f.relief(&Relief {
                    image,
                    depth: 0.022,
                })?;
            }
            made(m.image, m.matter);
            made(m.image2, m.matter2);
            if let Some([image, map, _]) = m.held {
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
        if let Some(who) = &self.who {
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
        place.waters(f, self.now)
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
        if let Some(made) = forged::FIGURES.first() {
            wares.push(Ware::file(made.name, made.file, made.image, ALL));
            if let Some([image, _, file]) = made.held {
                wares.push(Ware::file("held", file, image, ALL));
            }
        }
        Ok(Page {
            window,
            acts: Acts::new(&ACTS),
            store: Store::new(&wares),
            place: forged::PLACE.map(Place::new),
            floor: None,
            who: None,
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
            to: 0,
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
