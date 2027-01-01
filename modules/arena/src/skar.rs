//! Skärgården in its own dress (Arena 36): the place that the recipe
//! `recept/skargarden.toml` of the vy2 repository grows out of the rules' own
//! solids ([`vy_place`]). The other maps are painted boxes; this one is rock,
//! thicket, water and red boards, and what hides someone in the rules is what
//! hides them here (`skar_tests`).

use crate::math::V3;
use crate::three::{image, Eye};
use arena_rules::maps::{MAPS, SEA_THEME};
use vy_place::Place;
use vy_sdk::m3::{Grade, Look, Matter, Scene, Shade};
use vy_sdk::prelude::*;
use vy_sdk::sight::Sight;

/// How high the sea stands over the rules' floor, metres, and how high what
/// has been dropped in it floats: a hand's depth, in which the rules wade.
pub const WATER: f32 = 0.08;
const AFLOAT: f32 = WATER + 0.015;
/// What a frame costs besides the place, the meshes and their triangles, over
/// what the place itself reckons with: the page's own work and what stands on
/// the screen; and a million more, kept for the smoke, the shots and the
/// figures that may come into view in the next frame.
const PAGE: f32 = 1_500_000.0;
/// What a mesh costs, and a triangle of it.
const MESH: f32 = 560.0;
const TRIANGLE: f32 = 8.0;

/// About what a frame costs that draws so many meshes, of so many triangles in
/// all, of the page's own.
pub fn own((meshes, triangles): (u64, u64)) -> f32 {
    PAGE + MESH * meshes as f32 + TRIANGLE * triangles as f32
}

/// Whether map `k` has this dress.
pub fn on(k: usize) -> bool {
    MAPS.get(k).is_some_and(|m| m.theme == SEA_THEME)
}

/// The place, and how much of it is there.
pub struct Skar {
    place: Place,
    done: bool,
}

impl Skar {
    pub fn new() -> Self {
        Skar {
            place: Place::new(ResourceId(image::SKAR)),
            done: false,
        }
    }

    /// Some more of it; true when all of it is there.
    pub fn builds(&mut self) -> Result<bool, VyError> {
        self.done = self.done || self.place.builds()?;
        Ok(self.done)
    }

    /// A frame of `dt` seconds begins, seen from `eye`; the one before drew
    /// `meshes` of the page's own, of `triangles` in all.
    pub fn frames(&mut self, dt: f32, eye: V3, drawn: (u64, u64)) {
        let own = own(drawn);
        self.place.frames(dt, (eye, eye), own);
    }

    /// Towards the sun, and the light of the sun, the sky, the ground and the
    /// air far off, as light.
    pub fn light(&self) -> [V3; 5] {
        let l = self.place.light();
        [l.sun_at, l.sun, l.sky, l.ground, l.fog]
    }

    /// Where the haze begins, where it is full and how much of it there is.
    pub fn haze(&self) -> [f32; 3] {
        let h = self.place.light().haze;
        [h[0], h[1], h[2]]
    }

    fn sight(scene: &Scene, eye: &Eye) -> Sight {
        Sight::new(scene, (2.0 * eye.centre[0], 2.0 * eye.centre[1]))
    }

    /// The sky, the ground and what is built: first after the scene.
    pub fn meshes(&self, f: &mut Frame, scene: &Scene, eye: &Eye) -> Result<(), VyError> {
        self.place.meshes(f, &Self::sight(scene, eye))
    }

    /// How the picture is made of the light, darker behind the menu.
    pub fn look(&self, dusk: f32) -> Look {
        let mut look = self.place.light().look();
        look.exposure *= 1.0 - 0.45 * dusk;
        look
    }

    /// How light falls.
    pub fn shade(&self) -> Shade {
        self.place.light().shade()
    }

    /// How the picture is finished: sharp, and clear out to its corners.
    pub fn grade(&self) -> Grade {
        Grade {
            saturation: 1.02,
            contrast: 1.04,
            warmth: 0.04,
            vignette: 0.1,
            sharpen: 0.25,
        }
    }

    /// After the lists' settings: what things are made of, with what `own`
    /// says of the page's.
    pub fn matters(&self, f: &mut Frame, now: i64, own: &[Matter]) -> Result<(), VyError> {
        let now = now.rem_euclid(3_600_000) as f32 / 1000.0;
        self.place.matters(f, now, own)
    }

    /// The trees and what grows, and the water.
    pub fn grows(&self, f: &mut Frame, scene: &Scene, eye: &Eye, now: i64) -> Result<(), VyError> {
        let sight = Self::sight(scene, eye);
        let now = now.rem_euclid(3_600_000) as f32 / 1000.0;
        self.place.many(f, &sight, eye.at)?;
        self.place.waters(f, &sight, now)
    }
}

/// Where something that lies at `at` on map `k` is drawn: in the sea it floats.
pub fn lies(k: usize, mut at: V3) -> V3 {
    if on(k) {
        at[1] = at[1].max(AFLOAT);
    }
    at
}
