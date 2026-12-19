//! Sealed text (SPEC appendix K, ABI 1.8): what a sealed page never sees.
//!
//! The window's process keeps, for each instance of a sealed page, the
//! text behind every letter handle, the user's draft in every talk and
//! the user's search ([`Store`]); it lays the texts out in the client's
//! four fixed looks ([`Looks`], SPEC-K.2.4) and answers the page with
//! handles and heights only. Nothing here is ever written to disk or
//! handed to the tab process (SPEC-K.2.13, SPEC-9.5.7): a text is wiped
//! when it is let go.
//!
//! This crate is the small part that beslut 31 asks for
//! (docs/brev/bilaga-K-forslag.md): the store, the layout, the compose
//! box and the search. `vy-runtime` checks a page's calls and `vy-shell`
//! routes them here; the threat analysis is
//! `docs/reviews/hotanalys-forseglad-text.md`.

mod draft;
mod find;
mod instance;
mod looks;
mod store;

pub use draft::Draft;
pub use find::{Find, Hit};
pub use instance::{
    forward_line, payload, Account, Input, Instance, Typed, ART_FORWARD, FORWARD_NOES,
    MIN_SELECT_ALPHA,
};
pub use looks::{look_of, width_of, Looks};
pub use store::{Pair, Store, Talk};

use vy_abi::err;

/// Why a call about sealed text is refused, as the page is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not a handle of the instance, a width or look out of range, or a
    /// pair that was not measured: `E_ARG`.
    Arg,
    /// Over the instance's quota (SPEC-K.2.2), or a fifth pair for a
    /// letter (SPEC-K.2.4): `E_QUOTA`.
    Quota,
}

impl Refusal {
    /// The status code the page gets.
    pub fn code(self) -> i32 {
        match self {
            Refusal::Arg => err::E_ARG,
            Refusal::Quota => err::E_QUOTA,
        }
    }
}

#[cfg(test)]
mod review_0116;
#[cfg(test)]
mod review_0142;
#[cfg(test)]
mod tests;
