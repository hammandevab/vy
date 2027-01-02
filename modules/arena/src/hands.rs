//! The player's own hands, and the weapons that are made for them: two arms
//! in gloves with every finger in joints, and a weapon whose slide, magazine
//! and trigger are joints of the same skeleton, so that hand and weapon are in
//! the same moment always. The project's own smithy makes them, and every
//! movement: how it is held, the shot, the loading and the raising.
//!
//! The rules say when and for how long: a movement is stretched to their
//! times, never the other way. Where the weapon is in the view, its kick and
//! its bob are `three::Three::held`'s, as for the weapons built of blocks.

use crate::math::{at as point, cross, dot, sub, unit as toward};
use crate::three::image;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use arena_rules::weapons;
use core::cell::RefCell;
use vy_sdk::asset::{Asset, Pose};
use vy_sdk::figure::Body;
use vy_sdk::load::ALL;
use vy_sdk::m3::{Matter, Relief};
use vy_sdk::prelude::*;
use vy_sdk::space::{M34, V3};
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

/// The image of weapon `wid`, if it is made for the hands, and what that is
/// made of.
pub fn painted(wid: u8) -> Option<[ResourceId; 2]> {
    MADE.iter().find(|m| m.weapon == wid).map(|m| m.image)
}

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
    /// Where the eye is, and which way it looks.
    pub eye: M34,
}

/// Where the elbows are before the eye, the left and the right: below the
/// view, and there whatever the hands do, so that no sleeve ends in it.
const ELBOWS: [(&str, V3); 2] = [("Left", [-0.22, -0.42, 0.2]), ("Right", [0.43, -0.39, 0.2])];
/// How long a forearm is, and how far short of the elbow it may end.
const FORE: f32 = 0.27;
const SHORT: f32 = 0.2;

/// Turns the forearms in `world`, the joints of what is placed at `at`, from
/// the wrists to the elbows.
fn elbows(asset: &Asset<'_>, world: &mut [M34], at: &M34, eye: &M34) {
    for (side, elbow) in ELBOWS {
        let of = |part: &str| asset.node(&format!("{side}{part}"));
        let (Some(fore), Some(hand)) = (of("Fore"), of("Hand")) else {
            continue;
        };
        let away = sub(point(eye, elbow), [at[3], at[7], at[11]]);
        let elbow: V3 = core::array::from_fn(|k| (0..3).map(|i| at[4 * i + k] * away[i]).sum());
        let m = &world[hand];
        let wrist = [m[3], m[7], m[11]];
        let way = sub(wrist, elbow);
        let far = libm::sqrtf(dot(way, way));
        let z = toward(way, [0.0, 0.0, 1.0]);
        // The shortest turn from the hand's own way: no sleeve spins when
        // the wrist is bent.
        let (up, ahead) = ([m[1], m[5], m[9]], [m[2], m[6], m[10]]);
        let share = dot(up, z) / (1.0 + dot(ahead, z)).max(0.05);
        let y: V3 = core::array::from_fn(|k| up[k] - share * (ahead[k] + z[k]));
        let y = toward(sub(y, z.map(|v| v * dot(y, z))), [0.0, 1.0, 0.0]);
        let x = cross(y, z);
        let long = ((far - SHORT) / FORE).clamp(1.0, 1.7);
        world[fore] = core::array::from_fn(|k| match (k / 4, k % 4) {
            (i, 0) => x[i],
            (i, 1) => y[i],
            (i, 2) => long * z[i],
            (i, _) => wrist[i] - long * FORE * z[i],
        });
    }
}

/// Where in a closed hand what it holds lies: under the palm, and ahead of
/// the wrist.
const GRIPPED: [f32; 2] = [0.032, 0.065];

/// What undoes `m`, which turns and moves and no more.
fn back(m: &M34) -> M34 {
    let t = [m[3], m[7], m[11]];
    core::array::from_fn(|i| {
        let (r, c) = (i / 4, i % 4);
        match c {
            3 => -(0..3).map(|k| m[4 * k + r] * t[k]).sum::<f32>(),
            _ => m[4 * c + r],
        }
    })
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

    /// Some more of them in a frame that draws for about `spent` fuel;
    /// whether this took on anything.
    pub fn loads(&mut self, spent: u32) -> Result<bool, VyError> {
        let store = self.store.get_mut();
        Ok(!store.is_there() && store.frame(spent)? > spent)
    }

    /// About what they cost to draw this frame.
    pub fn fuel(&self) -> f32 {
        let one = |name: &str| self.body(name).map_or(0.0, |b| b.fuel());
        match &*self.held.borrow() {
            Some(h) => one("arms") + h.made.map_or(0.0, |(k, _)| one(MADE[k].name)),
            None => 0.0,
        }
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
        let mut world = asset.world(&pose);
        elbows(asset, &mut world, at, &does.eye);
        *self.held.borrow_mut() = Some(Held {
            at: *at,
            world,
            made: k.zip(own.copied()),
            lit: does.lit,
            shirt: dyed(does.shirt),
        });
        Ok(())
    }

    /// Each hand closed round something: the left and the right, where what
    /// they hold runs through them, the way of the thumb along it, and the
    /// way the palm faces. For a bike's bar and a pair of poles.
    pub fn grips(&self, at: &[[V3; 3]; 2], eye: &M34, shirt: [f32; 3]) -> Result<(), VyError> {
        let Some(arms) = self.body("arms") else {
            return Ok(());
        };
        let asset = arms.asset();
        let named = |c: &vy_sdk::asset::Clip<'_>| c.name == "Knivhall";
        let clip = asset.clips.iter().position(named);
        let mut pose = asset.rest();
        asset.sample(clip.ok_or(VyError::Resource)?, 0.0, &mut pose);
        let closed = asset.world(&pose);
        let mut world = closed.clone();
        let fist = closed[asset.node("RightHand").ok_or(VyError::Resource)?];
        for (side, [point, thumb, palm]) in [-1.0f32, 1.0].into_iter().zip(at) {
            let t = toward(*thumb, [0.0, 1.0, 0.0]);
            let b = sub([0.0; 3], *palm);
            let b = toward(sub(b, t.map(|v| v * dot(b, t))), [0.0, 1.0, 0.0]);
            let k = cross(b, t).map(|v| v * side);
            let x = t.map(|v| v * -side);
            // The hand at rest has its back up and its knuckles ahead.
            let wrist: V3 =
                core::array::from_fn(|i| point[i] + GRIPPED[0] * b[i] - GRIPPED[1] * k[i]);
            let hand: M34 = core::array::from_fn(|i| [x, b, k, wrist][i % 4][i / 4]);
            for (n, node) in asset.nodes.iter().enumerate() {
                let (mine, part) = match node.name.strip_prefix("Right") {
                    Some(part) => (side > 0.0, part),
                    None => match node.name.strip_prefix("Left") {
                        Some(part) => (side < 0.0, part),
                        None => continue,
                    },
                };
                // The left hand is the right one mirrored.
                let Some(like) = asset.node(&format!("Right{part}")).filter(|_| mine) else {
                    continue;
                };
                let mut m = vy_sdk::asset::mul(&back(&fist), &closed[like]);
                if side < 0.0 {
                    for i in [1, 2, 3, 4, 8] {
                        m[i] = -m[i];
                    }
                }
                world[n] = vy_sdk::asset::mul(&hand, &m);
            }
        }
        let here = vy_sdk::asset::IDENTITY;
        elbows(asset, &mut world, &here, eye);
        *self.held.borrow_mut() = Some(Held {
            at: here,
            world,
            made: None,
            lit: false,
            shirt: dyed(shirt),
        });
        Ok(())
    }

    fn body(&self, name: &str) -> Option<Body<'static>> {
        self.store.borrow().body(name)
    }

    /// The images drawn this frame, each with what it is made of.
    pub fn images(&self) -> Vec<[ResourceId; 2]> {
        match &*self.held.borrow() {
            Some(h) => [GLOVES, SLEEVES]
                .into_iter()
                .chain(h.made.map(|(k, _)| MADE[k].image))
                .collect(),
            None => Vec::new(),
        }
    }

    /// Where what they hold is, and the weapon made for them: for a test.
    #[cfg(test)]
    pub fn held_at(&self) -> Option<(M34, Option<M34>)> {
        let held = self.held.borrow();
        held.as_ref().map(|h| (h.at, h.made.map(|(_, at)| at)))
    }

    /// How deep their images are: before the first matter.
    pub fn reliefs(&self, f: &mut Frame) -> Result<(), VyError> {
        for (k, [image, _]) in self.images().into_iter().enumerate() {
            let depth = if k == 2 { 0.006 } else { 0.005 };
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::string::ToString;
    use std::vec::Vec;

    const FILES: [(&str, &[u8]); 4] = [
        ("arms", include_bytes!("../res/hand/hander.vyt")),
        ("Pistol", include_bytes!("../res/hand/pistol.vyt")),
        ("Karbin", include_bytes!("../res/hand/karbin.vyt")),
        ("Kniv", include_bytes!("../res/hand/kniv.vyt")),
    ];

    fn arms() -> Asset<'static> {
        Asset::parse(FILES[0].1).expect("the arms")
    }

    /// The right forearm of hands that hold a knife in `frame`, the eye at
    /// the origin: where its elbow is and its wrist.
    pub(crate) fn right_forearm(frame: &M34) -> (V3, V3) {
        let arms = arms();
        let named = |c: &vy_sdk::asset::Clip<'_>| c.name == "Knivhall";
        let mut pose = arms.rest();
        arms.sample(arms.clips.iter().position(named).unwrap(), 0.0, &mut pose);
        let mut world = arms.world(&pose);
        elbows(&arms, &mut world, frame, &vy_sdk::m3::Mesh::IDENTITY);
        let of = |part: &str| {
            let m = &world[arms.node(part).unwrap()];
            point(frame, [m[3], m[7], m[11]])
        };
        (of("RightFore"), of("RightHand"))
    }

    /// The files lie in the page's list where the code says, after every
    /// other: the list is made by `tools/arena_cases.py`.
    #[test]
    fn the_files_are_where_the_code_says() {
        let list = include_str!("../../../conformance/manifests/arena.json");
        let paths: Vec<_> = list
            .split("\"path\": \"")
            .skip(1)
            .filter_map(|l| l.split('"').next())
            .collect();
        let is = |id: ResourceId, name: &str| {
            let path = paths[usize::from(id.0) - 1];
            assert!(
                path.ends_with(&format!("/hand/{name}")),
                "{} is {path}",
                id.0
            );
        };
        is(ARMS, "hander.vyt");
        is(GLOVES[0], "hander.webp");
        is(GLOVES[1], "hander-yta.webp");
        is(SLEEVES[0], "hander-tyg.webp");
        is(SLEEVES[1], "hander-tyg-yta.webp");
        for m in &MADE {
            let name = m.name.to_ascii_lowercase();
            is(m.shape, &format!("{name}.vyt"));
            is(m.image[0], &format!("{name}.webp"));
            is(m.image[1], &format!("{name}-yta.webp"));
        }
    }

    /// A weapon is drawn in the arms' pose: it has the same joints.
    #[test]
    fn the_weapons_have_the_joints_of_the_arms() {
        let of = |a: &Asset<'_>| -> Vec<_> { a.nodes.iter().map(|n| n.name.to_string()).collect() };
        for (name, bytes) in FILES {
            let asset = Asset::parse(bytes).expect(name);
            let (all, mine) = (of(&arms()), of(&asset));
            assert_eq!(all[..41], mine[..41], "{name}");
        }
    }

    /// There is a hold for everything one can have in hand, and a weapon made
    /// for the hands has each movement, as long as the rules say it takes.
    #[test]
    fn there_is_a_movement_for_all_the_rules_have() {
        let arms = arms();
        let long = |clip: &str| {
            let found = arms.clips.iter().find(|c| c.name == clip);
            found.unwrap_or_else(|| panic!("no {clip}")).duration
        };
        for w in 0..weapons::WEAPONS.len() as u8 {
            if matches!(w, weapons::AXE) || MADE.iter().any(|m| m.weapon == w) {
                continue;
            }
            assert!(long(&format!("V{w}hall")) > 0.0);
        }
        assert!(long("Granathall") > 0.0);
        for m in &MADE {
            let w = weapons::get(m.weapon);
            let is = |end: &str, ms: u16| {
                let d = long(&format!("{}{end}", m.name));
                assert!(
                    (d - f32::from(ms) / 1000.0).abs() < 0.02,
                    "{} {end} {d}",
                    m.name
                );
            };
            is("fram", w.draw);
            if w.magazine > 0 {
                is("skott", w.interval);
                is("ladda", w.reload);
                is("tomladda", w.reload);
            }
        }
    }

    /// The sleeves go to the elbows, which are below the view, wherever the
    /// hands are; a hand is where its movement has it.
    #[test]
    fn the_forearms_end_at_the_elbows() {
        let arms = arms();
        let eye = vy_sdk::m3::Mesh::IDENTITY;
        for (x, y, z, turn) in [
            (0.14, -0.16, 0.42, 0.0f32),
            (0.0, -0.1, 0.5, 1.2),
            (-0.1, 0.0, 0.4, -0.9),
        ] {
            let (s, c) = (libm::sinf(turn), libm::cosf(turn));
            let at = [c, 0.0, s, x, 0.0, 1.0, 0.0, y, -s, 0.0, c, z];
            let clip = arms
                .clips
                .iter()
                .position(|c| c.name == "Pistolhall")
                .unwrap();
            let mut pose = arms.rest();
            arms.sample(clip, 0.0, &mut pose);
            let was = arms.world(&pose);
            let mut world = was.clone();
            elbows(&arms, &mut world, &at, &eye);
            for (side, elbow) in ELBOWS {
                let (hand, fore) = (format!("{side}Hand"), format!("{side}Fore"));
                let (hand, fore) = (arms.node(&hand).unwrap(), arms.node(&fore).unwrap());
                assert_eq!(was[hand], world[hand]);
                let wrist = point(&at, [was[hand][3], was[hand][7], was[hand][11]]);
                let end = point(&at, [world[fore][3], world[fore][7], world[fore][11]]);
                let (arm, way) = (sub(end, wrist), sub(elbow, wrist));
                let along = dot(arm, way) / libm::sqrtf(dot(arm, arm) * dot(way, way));
                assert!(along > 0.9999, "{side} {along}");
                // Its end is out of the picture: below it, or behind the eye.
                let end = [0, 1, 2].map(|k| wrist[k] + 1.15 * arm[k]);
                assert!(
                    end[2] < 0.05 || end[1] / end[2] < -0.72,
                    "{side} ends at {end:?}"
                );
            }
        }
    }

    /// No sleeve spins about itself: seen from one frame to the next it turns
    /// round its own length no faster than an arm can, while its wrist is in
    /// view.
    #[test]
    fn no_sleeve_spins() {
        let arms = arms();
        let eye = vy_sdk::m3::Mesh::IDENTITY;
        let mut at = eye;
        (at[3], at[7], at[11]) = (0.14, -0.16, 0.42);
        for (k, clip) in arms.clips.iter().enumerate() {
            for side in ["Left", "Right"] {
                let of = |part: &str| arms.node(&format!("{side}{part}")).unwrap();
                let (fore, hand) = (of("Fore"), of("Hand"));
                let mut was: Option<(V3, V3)> = None;
                let mut most = (0.0f32, 0.0f32);
                for i in 0..(clip.duration * 60.0) as usize {
                    let t = i as f32 / 60.0;
                    let mut pose = arms.rest();
                    arms.sample(k, t, &mut pose);
                    let mut world = arms.world(&pose);
                    elbows(&arms, &mut world, &at, &eye);
                    let (f, h) = (&world[fore], &world[hand]);
                    let wrist = point(&at, [h[3], h[7], h[11]]);
                    let seen = wrist[2] > 0.05 && wrist[1] / wrist[2] > -0.62;
                    let (y, z) = (
                        toward([f[1], f[5], f[9]], [0.0; 3]),
                        toward([f[2], f[6], f[10]], [0.0; 3]),
                    );
                    if let Some((y0, z0)) = was.filter(|_| seen) {
                        // Where the sleeve's upper side would be had it only
                        // followed the arm.
                        let share = dot(y0, z) / (1.0 + dot(z0, z));
                        let kept: V3 = core::array::from_fn(|c| y0[c] - share * (z0[c] + z[c]));
                        let turned = libm::acosf(dot(kept, y).clamp(-1.0, 1.0)).to_degrees();
                        if turned > most.0 {
                            most = (turned, t);
                        }
                    }
                    was = Some((y, z));
                }
                std::println!("{} {side}: {:.0} at {:.2} s", clip.name, most.0, most.1);
                assert!(most.0 < 30.0, "{} {side} {most:?}", clip.name);
            }
        }
    }
}
