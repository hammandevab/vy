//! The cases of the 3D layer in ABI 1.6 and 1.9 (SPEC appendix I and L)
//! that `vy-shell`'s GL test (`crates/vy-shell/tests/gl.rs`) draws on the
//! GPU and holds to the reference within SPEC-11.3.3's tolerance: each a
//! display list and the images and models it draws with, and [`motor2`],
//! which draws them with the GL context the test gives it and compares.
//!
//! They live in a crate of their own so that `vy-shell` with `SPEC.md`
//! stays within SPEC-12.3.1's tokens per working unit.

use vy_render::ImageCache;

/// A case: its name, its display list's bytes and its images and models.
pub type Case = (&'static str, Vec<u8>, ImageCache);

pub mod fjarran;
pub mod genomsken;
pub mod gnistor;
pub mod hud;
pub mod kantljus;
pub mod listor;
pub mod ljus;
pub mod luft;
pub mod manga;
pub mod material;
pub mod moln;
pub mod motor2;
pub mod ritstil;
pub mod skarpedjup;
pub mod spegel;
pub mod urklipp;
pub mod vatten;
pub mod vind;
