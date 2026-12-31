//! What a game's rules are made of, the same to the bit in a page and in
//! its room on the server (docs/multiplayer/README.md).
//!
//! The rules of a game for several players run twice: in the room, where
//! they are the truth, and ahead of it in each page, so that a key is seen
//! at once. The two stay one world only when every step comes to the same
//! bits on both sides. Nothing here calls a host, asks a clock or draws a
//! lot of its own, and the sines and roots are worked out and not the
//! machine's.
//!
//! - [`math`]: the numbers, for `no_std`.
//! - [`walk`]: a body that walks, slides, leaps and falls on a ground given
//!   as heights.
//! - [`ways`]: which way to go round what stands between.
//! - [`beat`]: the time of a blow: its warning, its bite and its weight.
//! - [`fight`]: blows in a row, a guard that parries, a roll, a rush and the
//!   breath they cost.
//! - [`lazy`]: what is worked out once.
//! - [`trial`]: someone who plays the rules without a picture, for tests.
//! - [`wire`]: how a world is written as bytes and read again, without a
//!   field that can be forgotten.
//! - [`room`]: the room itself, a page's mirror of it, and
//!   [`room!`](crate::room!) for the module the server runs.
//!
//! A page reaches all of it through `vy_sdk`, which hands it on. A crate of
//! rules, which the room module is built from too, depends on this one.
#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]

extern crate alloc;

pub mod beat;
pub mod fight;
pub mod lazy;
pub mod math;
pub mod place;
pub mod room;
pub mod trial;
pub mod walk;
pub mod ways;
pub mod wire;
