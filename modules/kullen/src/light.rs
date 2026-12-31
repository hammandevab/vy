//! The light of the place, counted from its sky by `smide/himmel.py` (vy2): what the sun, the sky, the ground and the haze give.
use vy_sdk::space::V3;

pub(crate) const SUN_AT: V3 = [-0.954, 0.284, -0.100];
pub(crate) const SUN: V3 = [2.000, 1.205, 0.777];
pub(crate) const SKY: V3 = [0.180, 0.156, 0.224];
pub(crate) const GROUND: V3 = [0.194, 0.115, 0.067];
pub(crate) const FOG: V3 = [0.271, 0.184, 0.117];
/// How bright the pictures of the sky are shown, and how the whole is exposed.
pub(crate) const BOWL: f32 = 1.090;
pub(crate) const EXPOSURE: f32 = 2.201;
