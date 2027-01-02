//! Skärgården and Fjället in their own dress (Arena 36 and 38): the places that
//! the recipes `recept/skargarden.toml` and `recept/fjallet.toml` of the
//! project's smithy grow out of the rules' own solids ([`vy_place`]). The other
//! maps are painted boxes; these are rock, thicket, water, snow and boards, and
//! what hides someone in the rules is what hides them here (`skar_tests`).

use crate::math::V3;
use crate::three::{image, Eye};
use alloc::boxed::Box;
use alloc::vec::Vec;
use arena_rules::maps::{MAPS, SEA_THEME, SNOW_THEME};
use vy_place::{Place, BUILT_FILES, FILES};
use vy_sdk::m3::{Grade, Light, Look, Matter, Scene, Shade};
use vy_sdk::prelude::*;
use vy_sdk::qoa::Qoa;
use vy_sdk::res;
use vy_sdk::sight::Sight;
use vy_sdk::snd::{self, SoundId};

/// How high the sea stands over the rules' floor, metres, and how high what
/// has been dropped in it floats: a hand's depth, in which the rules wade.
pub const WATER: f32 = 0.08;
const AFLOAT: f32 = WATER + 0.015;
/// How high over the rules' ground the snow's waves go, at the most.
const ON_SNOW: f32 = 0.045;
/// What a frame costs besides the place, the meshes and their triangles, over
/// what the place itself reckons with: the page's own work and what stands on
/// the screen; and a million more, kept for the smoke, the shots and the
/// figures that may come into view in the next frame.
const PAGE: f32 = 1_500_000.0;
/// What the place leaves besides that, for what is built beside it.
const KEPT: f32 = 400_000.0;
/// What is kept in the first frame, before the page knows who is in view: as
/// for ten.
const CROWD: f32 = 3_000_000.0;
/// What a mesh costs, and a triangle of it.
const MESH: f32 = 560.0;
const TRIANGLE: f32 = 8.0;

/// About what a frame costs that draws so many meshes, of so many triangles in
/// all, of the page's own.
pub fn own((meshes, triangles): (u64, u64)) -> f32 {
    PAGE + MESH * meshes as f32 + TRIANGLE * triangles as f32
}

/// Which of the places map `k` is, if it has a dress of its own.
fn which(k: usize) -> Option<usize> {
    match MAPS.get(k)?.theme {
        SEA_THEME => Some(SEA),
        SNOW_THEME => Some(SNOW),
        _ => None,
    }
}
const SEA: usize = 0;
const SNOW: usize = 1;

/// Whether map `k` has such a dress.
pub fn on(k: usize) -> bool {
    which(k).is_some()
}

/// Whether it is the one in the sea.
pub fn at_sea(k: usize) -> bool {
    which(k) == Some(SEA)
}

/// Fjället's files in the order a place has them: its own, and those that are
/// Skärgården's too.
/// How many of them are its own.
const OWN: u16 = 26;
static MOUNTAIN: [u16; (FILES + BUILT_FILES) as usize] = {
    const fn own(k: u16) -> u16 {
        image::FJALL + k
    }
    const fn shared(k: u16) -> u16 {
        image::SKAR + k
    }
    [
        own(0),
        own(1),
        shared(2),
        own(2),
        shared(4),
        own(3),
        own(4),
        own(5),
        shared(8),
        own(6),
        own(7),
        own(25),
        shared(12),
        shared(13),
        shared(14),
        shared(15),
        shared(16),
        shared(17),
        shared(18),
        own(8),
        own(9),
        own(10),
        own(11),
        own(12),
        own(13),
        own(14),
        own(15),
        own(16),
        own(17),
        own(18),
        own(19),
        shared(31),
        own(20),
        own(21),
        own(22),
        shared(FILES + 3),
        shared(FILES + 4),
        own(22),
        own(23),
        own(24),
    ]
};

/// The map that lies behind the start menu: the one in the sea.
pub fn behind() -> u8 {
    (0..MAPS.len()).find(|&k| at_sea(k)).unwrap_or(0) as u8
}

/// From where it is seen behind the menu, and what is looked at, metres; and
/// how long each view lasts, and how long it is going over into the next, ms.
const VIEWS: [(V3, V3); 4] = [
    // The flag on the island in the middle, from the water by the boathouse.
    ([-11.0, 2.1, -4.8], [0.0, 1.9, 1.5]),
    // The cottage.
    ([-16.3, 3.7, 8.6], [-27.0, 3.3, 3.9]),
    // The gate of rock over the sound.
    ([-30.0, 1.8, 16.0], [-15.0, 2.0, 16.0]),
    // From home.
    ([-36.0, 3.2, 0.0], [-20.0, 2.6, 0.0]),
];
const VIEW: i64 = 14_000;
const OVER: f32 = 900.0;
/// How far left of it the eye looks, radians: it is seen right of the games.
const BESIDE: f32 = 0.14;

/// The eye behind the menu at `now`: each of the views in turn, going slowly
/// sideways, and how dark it is, darkest when one goes over into the next.
pub fn looks(now: i64) -> (Eye, f32) {
    let now = now.max(0);
    let (from, to) = VIEWS[(now / VIEW) as usize % VIEWS.len()];
    let t = (now % VIEW) as f32;
    let most = VIEW as f32;
    let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let far = libm::sqrtf(way[0] * way[0] + way[2] * way[2]).max(0.1);
    let aside = 0.5 * (t / most - 0.5) / far;
    let at = [from[0] + way[2] * aside, from[1], from[2] - way[0] * aside];
    let edge = (t.min(most - t) / OVER).min(1.0);
    let eye = Eye {
        at,
        yaw: libm::atan2f(to[0] - at[0], to[2] - at[2]) - BESIDE + 0.07 * (t / most - 0.5),
        pitch: libm::atan2f(way[1], far),
        focal: 1.0,
        centre: [0.0; 2],
    };
    (eye, 1.0 - 0.75 * edge)
}

/// The places, which of them is played on, and whether each is there.
pub struct Skar {
    places: [Place; 2],
    done: [bool; 2],
    /// Their files have come.
    here: [bool; 2],
    at: usize,
}

impl Skar {
    pub fn new() -> Self {
        Skar {
            places: [
                Place::new(ResourceId(image::SKAR)),
                Place::listed(&MOUNTAIN),
            ],
            done: [false; 2],
            here: [false; 2],
            at: SEA,
        }
    }

    /// Some more of map `k`'s; true when all of it is there.
    pub fn builds(&mut self, k: usize) -> Result<bool, VyError> {
        let Some(k) = which(k) else { return Ok(true) };
        // (Some files come when the page has already begun, SPEC-M.4.1.)
        if !self.here[k] {
            let first = if k == 0 { image::SKAR } else { image::FJALL };
            let all = first..first + if k == 0 { FILES + BUILT_FILES } else { OWN };
            self.here[k] = res::all_ready(all.map(ResourceId))?;
            if !self.here[k] {
                return Ok(false);
            }
        }
        self.done[k] = self.done[k] || self.places[k].builds()?;
        Ok(self.done[k])
    }

    fn place(&self) -> &Place {
        &self.places[self.at]
    }

    /// A frame of `dt` seconds on map `k` begins, seen from `eye`; the one before
    /// drew so many meshes of the page's own, of so many triangles in all, and
    /// what is made in this one takes `more`.
    pub fn frames(&mut self, k: usize, dt: f32, eye: V3, (drawn, more): ((u64, u64), f32)) {
        let Some(k) = which(k) else { return };
        self.at = k;
        let crowd = if drawn.1 == 0 { CROWD } else { 0.0 };
        let own = own(drawn) + KEPT + crowd + more;
        self.places[k].frames(dt, (eye, eye), own);
    }

    /// About what a frame on map `k` takes that draws so much of the page's own:
    /// what is loaded beside it has the rest.
    pub fn taken(&self, k: usize, drawn: (u64, u64)) -> u32 {
        let place = which(k).map_or(0.0, |k| self.places[k].cost());
        (own(drawn) + place) as u32
    }

    /// Towards the sun, and the light of the sun, the sky, the ground and the
    /// air far off, as light.
    pub fn light(&self) -> [V3; 5] {
        let l = self.place().light();
        [l.sun_at, l.sun, l.sky, l.ground, l.fog]
    }

    /// Where the haze begins, where it is full and how much of it there is.
    pub fn haze(&self) -> [f32; 3] {
        let h = self.place().light().haze;
        [h[0], h[1], h[2]]
    }

    fn sight(scene: &Scene, eye: &Eye) -> Sight {
        Sight::new(scene, (2.0 * eye.centre[0], 2.0 * eye.centre[1]))
    }

    /// The sky, the ground and what is built: first after the scene.
    pub fn meshes(&self, f: &mut Frame, scene: &Scene, eye: &Eye) -> Result<(), VyError> {
        self.place().meshes(f, &Self::sight(scene, eye))
    }

    /// How the picture is made of the light, darker behind the menu.
    pub fn look(&self, dusk: f32) -> Look {
        let mut look = self.place().light().look();
        look.exposure *= 1.0 - 0.45 * dusk;
        look
    }

    /// The lanterns indoors.
    pub fn lamps(&self) -> &[Light] {
        self.place().lamps()
    }

    /// How light falls.
    pub fn shade(&self) -> Shade {
        self.place().light().shade()
    }

    /// How the picture is finished: sharp, clear out to its corners, and with
    /// less between light and dark than an eye would have, so that one who
    /// stands in the shade is seen.
    pub fn grade(&self) -> Grade {
        // (On the snow there is light enough, and no more colour than there is.)
        if self.at == SNOW {
            return Grade {
                saturation: 1.04,
                contrast: 0.97,
                warmth: 0.02,
                vignette: 0.1,
                sharpen: 0.25,
            };
        }
        Grade {
            saturation: 1.10,
            contrast: 0.90,
            warmth: 0.04,
            vignette: 0.1,
            sharpen: 0.25,
        }
    }

    /// After the lists' settings: what things are made of, with what `own`
    /// says of the page's.
    pub fn matters(&self, f: &mut Frame, now: i64, own: &[Matter]) -> Result<(), VyError> {
        let now = now.rem_euclid(3_600_000) as f32 / 1000.0;
        self.place().matters(f, now, own)
    }

    /// The trees and what grows, and the water.
    pub fn grows(&self, f: &mut Frame, scene: &Scene, eye: &Eye, now: i64) -> Result<(), VyError> {
        let sight = Self::sight(scene, eye);
        let now = now.rem_euclid(3_600_000) as f32 / 1000.0;
        self.place().many(f, &sight, eye.at)?;
        self.place().waters(f, &sight, now)
    }
}

/// Where something that lies at `at` on map `k` is drawn: in the sea it floats,
/// and on the mountain it lies on the snow, which goes up and down a little over
/// the rules' ground.
pub fn lies(k: usize, mut at: V3) -> V3 {
    match which(k) {
        Some(SEA) => at[1] = at[1].max(AFLOAT),
        Some(_) => at[1] += ON_SNOW,
        None => (),
    }
    at
}

/// The files of what is heard, after the place's: the gulls and the swell, as
/// `res/make_skar_sounds.py` makes them.
const GULLS: u16 = image::SKAR + FILES + BUILT_FILES;
const SWELL: u16 = GULLS + 1;
/// How many cries the gulls' file holds, and how long after one swell the next
/// begins, over its end, ms.
const CRIES: usize = 3;
const SWELLS: i64 = 5_600;
/// How loud they are, in thousandths: under a step at ten metres.
const CRY: f32 = 105.0;
const ROLL: f32 = 60.0;
/// The time between one cry and the next: at least this, and as much more by
/// chance, ms.
const CALM: i64 = 5_000;

/// The gulls far up and the swell against the rock.
#[derive(Default)]
pub struct Airs {
    making: Option<(Qoa<'static>, Vec<i16>)>,
    cries: [Option<SoundId>; CRIES],
    swell: Option<SoundId>,
    /// How many of the files are done with.
    files: usize,
    next: [i64; 2],
    salt: u32,
}

impl Airs {
    /// A little of the making, one frame of QOA; false when all is made.
    pub fn work(&mut self) -> bool {
        let Some((qoa, pcm)) = &mut self.making else {
            let Some(&id) = [GULLS, SWELL].get(self.files) else {
                return false;
            };
            // Read once, and kept for as long as the page is open.
            let file = res::read(ResourceId(id)).ok();
            let file = file.and_then(|b| Qoa::open(Box::leak(b.into_boxed_slice())));
            match file {
                Some(qoa) => self.making = Some((qoa, Vec::new())),
                None => self.files += 1,
            }
            return true;
        };
        if qoa.frame(pcm) && qoa.left() > 0 {
            return true;
        }
        let rate = qoa.rate();
        if self.files == 0 {
            let each = (pcm.len() / CRIES).max(1);
            for (id, part) in self.cries.iter_mut().zip(pcm.chunks_exact(each)) {
                *id = snd::sample(part, rate).ok();
            }
        } else {
            self.swell = snd::sample(pcm, rate).ok();
        }
        self.making = None;
        self.files += 1;
        true
    }

    /// What is to be heard at `now` by one who looks `yaw`, at `volume`:
    /// when each that began is over is put in `voices`.
    #[inline(never)]
    pub fn play(&mut self, now: i64, yaw: f32, volume: f32, voices: &mut Vec<i64>) {
        // (After a while away they begin again, and do not catch up.)
        for next in &mut self.next {
            if now > *next + SWELLS {
                *next = now + CALM / 4;
            }
        }
        if let Some(id) = self.swell.filter(|_| now >= self.next[0]) {
            self.next[0] = now + SWELLS;
            let k = (ROLL * volume) as i32;
            if k > 0 && snd::play_thousandths(id, k, k, 1_000).is_ok() {
                voices.push(now + 6_420);
            }
        }
        if now < self.next[1] {
            return;
        }
        self.salt = self
            .salt
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        let chance = |k: u32| (self.salt >> (8 * k + 3) & 0xFF) as f32 / 255.0;
        self.next[1] = now + CALM + (12_000.0 * chance(0)) as i64;
        let Some(id) = self.cries[(self.salt >> 29) as usize % CRIES] else {
            return;
        };
        // Somewhere about, nearer or farther.
        let side = libm::sinf(core::f32::consts::TAU * chance(1) - yaw);
        let strong = CRY * volume * (0.4 + 0.6 * chance(2));
        let [left, right] = [1.0 - 0.6 * side, 1.0 + 0.6 * side].map(|k| (strong * k) as i32);
        let pitch = 920 + (160.0 * chance(0)) as i32;
        if left.max(right) > 0 && snd::play_thousandths(id, left, right, pitch).is_ok() {
            voices.push(now + 1_780);
        }
    }
}
