//! The backlog of SPEC appendix L.6 and L.7 (ABI 1.9, ritstil): one
//! ignored test for each sentence, until the part is built and its test
//! moves to the crate that holds it (`cargo test --workspace --
//! --ignored`).

/// SPEC-L.6.1: where `TOON` stands in the 3D part, at most one, after a
/// `LOOK`.
#[test]
#[ignore = "backlog: vy-dl, vy-runtime"]
fn spec_l_6_1_backlog() {}

/// SPEC-L.6.2: `dl_toon` and its order of refusals.
#[test]
#[ignore = "backlog: vy-abi, vy-runtime"]
fn spec_l_6_2_backlog() {}

/// SPEC-L.6.3: `TOON` on the wire.
#[test]
#[ignore = "backlog: vy-dl"]
fn spec_l_6_3_backlog() {}

/// SPEC-L.6.4: the drawer does not trust a `TOON`.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_6_4_backlog() {}

/// SPEC-L.6.5: a `TOON` counts against the raster budget with the scene.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_6_5_backlog() {}

/// SPEC-L.7.1: the light falls in `bands` tones, the gloss is hard.
#[test]
#[ignore = "backlog: vy-render scene3d.rs, gl3d.rs"]
fn spec_l_7_1_backlog() {}

/// SPEC-L.7.2: the shadow side's colour and the flattened sky.
#[test]
#[ignore = "backlog: vy-render scene3d.rs, gl3d.rs"]
fn spec_l_7_2_backlog() {}

/// SPEC-L.7.3: the edges from the pre-pass and the lines' width.
#[test]
#[ignore = "backlog: vy-render scene3d.rs, gl3d.rs"]
fn spec_l_7_3_backlog() {}

/// SPEC-L.7.4: a line is ink in the picture's light, before the glow.
#[test]
#[ignore = "backlog: vy-render scene3d.rs, gl3d.rs"]
fn spec_l_7_4_backlog() {}
