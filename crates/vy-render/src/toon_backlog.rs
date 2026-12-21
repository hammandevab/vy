//! The backlog of SPEC appendix L.7 (ABI 1.9, ritstil) that is not built
//! yet: the reference draws a `TOON` (`toon_tests.rs`), the graphics
//! card's path does not, so a window with a GPU draws a drawn layer
//! without its tones and lines until it does (`cargo test --workspace --
//! --ignored`).

/// SPEC-L.7.1 to SPEC-L.7.4 on the GPU: `gl3d.rs` draws the tones, the
/// shadow side and the lines as the reference does, and the GL test in
/// vy-shell holds it to the reference's pictures.
#[test]
#[ignore = "backlog: vy-render gl3d.rs, vy-shell tests/gl"]
fn gl3d_draws_a_toon_as_the_reference() {}
