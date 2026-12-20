//! The backlog of SPEC appendix L (ABI 1.9, hud och leder): one ignored
//! test for each sentence, until the part is built and its test moves to
//! the crate that holds it (`cargo test --workspace -- --ignored`).

/// SPEC-L.1.1: a 1.9 client answers 109 and minor 9, and only adds.
#[test]
#[ignore = "backlog: vy-abi"]
fn spec_l_1_1_backlog() {}

/// SPEC-L.1.2: ABI 1.9 freezes with the first client released with it.
#[test]
#[ignore = "backlog: vy-cli, the status line"]
fn spec_l_1_2_backlog() {}

/// SPEC-L.2.1: `m3_skin`, its format and its order of refusals.
#[test]
#[ignore = "backlog: vy-render model.rs, vy-runtime"]
fn spec_l_2_1_backlog() {}

/// SPEC-L.2.2: `dl_bend` and its order of refusals.
#[test]
#[ignore = "backlog: vy-runtime"]
fn spec_l_2_2_backlog() {}

/// SPEC-L.2.3: where `BEND` stands in the 3D part, and its limits.
#[test]
#[ignore = "backlog: vy-dl"]
fn spec_l_2_3_backlog() {}

/// SPEC-L.2.4: `BEND` on the wire.
#[test]
#[ignore = "backlog: vy-dl"]
fn spec_l_2_4_backlog() {}

/// SPEC-L.2.5: the drawer does not trust a `BEND`.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_2_5_backlog() {}

/// SPEC-L.2.6: a `BEND` against the raster budget, after the `MESH`.
#[test]
#[ignore = "backlog: vy-render scene3d.rs"]
fn spec_l_2_6_backlog() {}

/// SPEC-L.3.1: a `BEND` is its `MESH` with the model's vertices bent.
#[test]
#[ignore = "backlog: vy-render scene3d.rs, gl3d.rs"]
fn spec_l_3_1_backlog() {}
