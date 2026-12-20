//! The backlog of SPEC appendix L.4 and L.5 (ABI 1.9, gnistor och band):
//! one ignored test for each sentence, until the part is built and its
//! test moves to the crate that holds it (`cargo test --workspace --
//! --ignored`).

/// SPEC-L.4.1: `dl_sparks` and its order of refusals.
#[test]
#[ignore = "backlog: vy-abi, vy-runtime"]
fn spec_l_4_1_backlog() {}

/// SPEC-L.4.2: `dl_trail` and its order of refusals.
#[test]
#[ignore = "backlog: vy-runtime"]
fn spec_l_4_2_backlog() {}

/// SPEC-L.4.3: where `SPARKS` and `TRAIL` stand in the 3D part, and their
/// limits.
#[test]
#[ignore = "backlog: vy-dl"]
fn spec_l_4_3_backlog() {}

/// SPEC-L.4.4: `SPARKS` and `TRAIL` on the wire.
#[test]
#[ignore = "backlog: vy-dl"]
fn spec_l_4_4_backlog() {}

/// SPEC-L.4.5: the drawer does not trust a `SPARKS` or a `TRAIL`.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_4_5_backlog() {}

/// SPEC-L.4.6: `SPARKS` and `TRAIL` against the raster budget, with the
/// `GLASS`.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_4_6_backlog() {}

/// SPEC-L.5.1: a spark is a square facing the eye.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_5_1_backlog() {}

/// SPEC-L.5.2: a trail is a band facing the eye.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_5_2_backlog() {}

/// SPEC-L.5.3: `SPARKS` and `TRAIL` are drawn as `GLASS`, with the
/// vertices' alpha.
#[test]
#[ignore = "backlog: vy-render scene3d.rs, gl3d.rs"]
fn spec_l_5_3_backlog() {}
