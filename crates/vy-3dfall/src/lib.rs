//! The cases of the 3D layer in ABI 1.9 (SPEC appendix L) that
//! `vy-shell`'s GL test (`crates/vy-shell/tests/gl.rs`, through its
//! `motor2::run`) draws on the GPU and holds to the reference within
//! SPEC-11.3.3's tolerance: each a display list and the images and models
//! it draws with. They are lists and data only; nothing here draws.
//!
//! They live in a crate of their own so that `vy-shell` with `SPEC.md`
//! stays within SPEC-12.3.1's tokens per working unit.

use vy_render::ImageCache;

/// A case: its name, its display list's bytes and its images and models.
pub type Case = (&'static str, Vec<u8>, ImageCache);

pub mod gnistor;
pub mod hud;
pub mod kantljus;
pub mod luft;
pub mod manga;
pub mod material;
pub mod ritstil;
pub mod skarpedjup;
pub mod spegel;
pub mod urklipp;
pub mod vatten;
