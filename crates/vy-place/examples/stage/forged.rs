//! What the smithy has made for this page: `vy_smith` writes this file anew
//! each time, so change nothing here. The numbers are the files' places in
//! `manifest.json`.
#![allow(dead_code)]

use vy_sdk::ResourceId;

/// A figure's files, and its movements: name, seconds, and metres a round (0
/// where it stands).
pub struct Figure {
    pub name: &'static str,
    /// Its two pictures (a body and what it wears, or a body and a head), and
    /// what each is made of.
    pub image: ResourceId,
    pub matter: ResourceId,
    pub image2: ResourceId,
    pub matter2: ResourceId,
    pub file: ResourceId,
    /// A simpler shape for when it is far off, drawn with `bends_as`.
    pub far: Option<ResourceId>,
    /// What it holds: a name for it, its picture, what that is made of, and
    /// its shape.
    pub held: Option<(&'static str, [ResourceId; 3])>,
    pub moves: &'static [(&'static str, f32, f32)],
}

/// The place, for `Place::new`.
pub const PLACE: Option<ResourceId> = Some(ResourceId(1));

/// `kolerska`
pub static KOLERSKA: Figure = Figure {
    name: "kolerska",
    image: ResourceId(33),
    matter: ResourceId(34),
    image2: ResourceId(35),
    matter2: ResourceId(36),
    file: ResourceId(37),
    far: Some(ResourceId(38)),
    held: Some((
        "kolerska-haller",
        [ResourceId(39), ResourceId(40), ResourceId(41)],
    )),
    moves: &[("Star", 6.8, 0.0), ("Ga", 1.3, 1.09)],
};

/// All of them, in the order they were made.
pub static FIGURES: &[&Figure] = &[&KOLERSKA];
