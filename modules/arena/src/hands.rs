//! The player's own hands, and the weapons that are made for them: two arms
//! in gloves with every finger in joints, and a weapon whose slide, magazine
//! and trigger are joints of the same skeleton, so that hand and weapon are in
//! the same moment always. The project's own smithy makes them, and every
//! movement: how it is held, the shot, the loading and the raising.
//!
//! The rules say when and for how long: a movement is stretched to their
//! times, never the other way. Where the weapon is in the view, its kick and
//! its bob are `three::Three::held`'s, as for the weapons built of blocks.

use crate::three::image;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use arena_rules::weapons;
use core::cell::RefCell;
use vy_sdk::asset::Pose;
use vy_sdk::figure::Body;
use vy_sdk::load::ALL;
use vy_sdk::m3::{Matter, Relief};
use vy_sdk::prelude::*;
use vy_sdk::space::M34;
use vy_sdk::store::{Store, Ware};

/// A file of this module's, `k` after its first.
const fn file(k: u16) -> ResourceId {
    ResourceId(image::HANDS + k)
}

/// The arms: their shape, the gloves' image and the sleeves', each with what
/// it is made of.
const ARMS: ResourceId = file(0);
const GLOVES: [ResourceId; 2] = [file(1), file(2)];
const SLEEVES: [ResourceId; 2] = [file(3), file(4)];

/// A weapon made for the hands: which, what its movements are called, its
/// shape, its image and what that is made of.
struct Made {
    weapon: u8,
    name: &'static str,
    shape: ResourceId,
    image: [ResourceId; 2],
}

const fn made(weapon: u8, name: &'static str, first: u16) -> Made {
    Made {
        weapon,
        name,
        shape: file(first),
        image: [file(first + 1), file(first + 2)],
    }
}

static MADE: [Made; 3] = [
    made(weapons::PISTOL, "Pistol", 5),
    made(weapons::AUTO_RIFLE, "Karbin", 8),
    made(weapons::KNIFE, "Kniv", 11),
];

/// What the hands do now.
pub struct Does {
    /// The weapon in them, or none for what is held in the fist.
    pub weapon: Option<u8>,
    /// Milliseconds since its last shot.
    pub shot: i64,
    /// How far into loading it, 0 to 1.
    pub loading: Option<f32>,
    /// How far it has been raised, 0 to 1.
    pub raise: f32,
    pub rounds: u8,
    pub now: i64,
    /// Lit by its own flash.
    pub lit: bool,
    /// The colour of the shirt its bearer wears, as light.
    pub shirt: [f32; 3],
}

/// What is drawn of them this frame.
struct Held {
    at: M34,
    world: Vec<M34>,
    /// The weapon made for them, and where it is: in a trick it turns in the
    /// hand.
    made: Option<(usize, M34)>,
    lit: bool,
    shirt: [f32; 3],
}

/// The hands and the weapons, and what they do.
pub struct Hands {
    store: RefCell<Store>,
    held: RefCell<Option<Held>>,
    /// The movement they are in, and the pose they had when it began.
    was: RefCell<(usize, Option<Pose>)>,
    /// Whether the magazine was empty when its loading began.
    empty: core::cell::Cell<bool>,
}

/// What the sleeves' grey cloth is multiplied by to be of the colour `c`: a
/// worn cloth of that colour, never as bright as paint.
fn dyed(c: [f32; 3]) -> [f32; 3] {
    let grey = 0.3 * c[0] + 0.5 * c[1] + 0.2 * c[2];
    c.map(|v| (0.05 + 1.35 * (grey + 0.85 * (v - grey))).clamp(0.0, 1.5))
}

impl Hands {
    pub fn new() -> Self {
        let mut wares = vec![Ware::file("arms", ARMS, GLOVES[0], ALL)];
        wares.extend(
            MADE.iter()
                .map(|m| Ware::file(m.name, m.shape, m.image[0], ALL)),
        );
        Hands {
            store: RefCell::new(Store::new(&wares)),
            held: RefCell::new(None),
            was: RefCell::new((usize::MAX, None)),
            empty: core::cell::Cell::new(false),
        }
    }

    /// Some more of them; whether this took on anything.
    pub fn loads(&mut self) -> Result<bool, VyError> {
        let store = self.store.get_mut();
        Ok(!store.is_there() && store.frame(0)? > 0)
    }

    /// Whether they are there: until then the arms of the figures are drawn.
    pub fn ready(&self) -> bool {
        self.store.borrow().is_there()
    }

    /// Whether weapon `wid` is made for the hands, and is there.
    pub fn has(&self, wid: u8) -> bool {
        MADE.iter().any(|m| m.weapon == wid) && self.ready()
    }

    /// Whether weapon `wid` is loaded in the hands, in view.
    pub fn loads_in_view(&self, wid: u8) -> bool {
        self.has(wid) && weapons::get(wid).magazine > 0
    }

    /// A frame begins with nothing in hand.
    pub fn clear(&self) {
        *self.held.borrow_mut() = None;
    }

    /// The hands hold something at `at` and do what `does` says; with `own`
    /// the weapon is the one made for them, and is there.
    pub fn hold(&self, at: &M34, does: &Does, own: Option<&M34>) -> Result<(), VyError> {
        let Some(arms) = self.body("arms") else {
            return Ok(());
        };
        let asset = arms.asset();
        let k = MADE.iter().position(|m| Some(m.weapon) == does.weapon);
        let name: String = match does.weapon {
            None => "Granat".into(),
            // The axe is held as the knife is.
            Some(weapons::AXE) => MADE[2].name.into(),
            Some(w) => k.map_or_else(|| format!("V{w}"), |k| MADE[k].name.into()),
        };
        let of = |end: &str| {
            let named = |c: &str| c.strip_prefix(name.as_str()) == Some(end);
            asset.clips.iter().position(|c| named(c.name))
        };
        let long = |clip: usize| asset.clips[clip].duration;
        let hold = of("hall").ok_or(VyError::Resource)?;
        // Which movement, and how far into it. One that it has none of is
        // the hold.
        let shot = does.shot as f32 / 1000.0;
        if does.loading.is_none() {
            self.empty.set(does.rounds == 0);
        }
        let load = of(if self.empty.get() {
            "tomladda"
        } else {
            "ladda"
        });
        let moves = match (load, does.loading) {
            (Some(clip), Some(far)) => Some((clip, far * long(clip))),
            // Its slide stays back after the last of the rounds.
            (Some(clip), None) if does.rounds == 0 && does.raise >= 1.0 => Some((clip, 0.0)),
            _ if does.raise < 1.0 => of("fram").map(|c| (c, does.raise * long(c))),
            _ => of("skott")
                .filter(|c| (0.0..long(*c)).contains(&shot))
                .map(|c| (c, shot)),
        };
        let breath = does.now.rem_euclid(3_600_000) as f32 / 1000.0;
        let (clip, t) = moves.unwrap_or((hold, breath % long(hold)));
        let mut pose = asset.rest();
        asset.sample(clip, t, &mut pose);
        // From one movement to the next in a few frames, but into a shot, and
        // to another weapon, at once.
        let mut was = self.was.borrow_mut();
        if let (true, Some(before)) = (was.0 == hold && of("skott") != Some(clip), &was.1) {
            let mut soft = before.clone();
            soft.blend(&pose, 0.45);
            pose = soft;
        }
        *was = (hold, Some(pose.clone()));
        *self.held.borrow_mut() = Some(Held {
            at: *at,
            world: asset.world(&pose),
            made: k.zip(own.copied()),
            lit: does.lit,
            shirt: dyed(does.shirt),
        });
        Ok(())
    }

    fn body(&self, name: &str) -> Option<Body<'static>> {
        self.store.borrow().body(name)
    }

    /// The images drawn this frame, each with what it is made of.
    fn images(&self) -> Vec<[ResourceId; 2]> {
        match &*self.held.borrow() {
            Some(h) => [GLOVES, SLEEVES]
                .into_iter()
                .chain(h.made.map(|(k, _)| MADE[k].image))
                .collect(),
            None => Vec::new(),
        }
    }

    /// How deep their images are: before the first matter.
    pub fn reliefs(&self, f: &mut Frame) -> Result<(), VyError> {
        for (k, [image, _]) in self.images().into_iter().enumerate() {
            let depth = if k == 2 { 0.004 } else { 0.005 };
            f.relief(&Relief { image, depth })?;
        }
        Ok(())
    }

    /// What they are made of.
    pub fn matters(&self) -> Vec<Matter> {
        let one = |[image, map]: [ResourceId; 2]| Matter {
            image,
            map,
            glow: 1.0,
        };
        self.images().into_iter().map(one).collect()
    }

    /// The arms and the weapon in them, bent.
    pub fn bends(&self, f: &mut Frame) -> Result<(), VyError> {
        let held = self.held.borrow();
        let Some(h) = &*held else {
            return Ok(());
        };
        let Some(arms) = self.body("arms") else {
            return Ok(());
        };
        let flash = if h.lit { [1.25, 1.12, 1.0] } else { [1.0; 3] };
        // They cast nothing: the shadow is the figure's own.
        arms.painted(&[GLOVES[0], SLEEVES[0]])
            .bends_at(f, &h.at, &h.world, |k, mesh| {
                mesh.casts = false;
                mesh.tint = flash;
                if k > 0 {
                    mesh.tint = core::array::from_fn(|i| (flash[i] * h.shirt[i]).min(2.0));
                }
            })?;
        let Some((weapon, at)) = h
            .made
            .and_then(|(k, at)| Some((self.body(MADE[k].name)?, at)))
        else {
            return Ok(());
        };
        weapon.bends_at(f, &at, &h.world, |_, mesh| {
            mesh.casts = false;
            mesh.tint = flash;
        })
    }
}
