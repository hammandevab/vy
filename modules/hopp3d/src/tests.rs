//! Hopp 3D's own tests: the photo is the facit, the world is built within
//! the budget's share, the game plays.

use super::*;
use vy_sdk::mock;

/// A page in a window, with storage granted and nothing kept.
fn page(width: f32, height: f32) -> Page {
    mock::reset();
    mock::with(|h| h.caps.storage = true);
    Page::init(
        Window {
            width,
            height,
            scale: 1.0,
        },
        1,
    )
    .unwrap()
}

fn press(p: &mut Page, code: i32) -> bool {
    p.event(Event::KeyDown {
        code,
        modifiers: Modifiers::default(),
        repeat: false,
    })
}

/// Frames until the page asks for no more, at most `most`: how many.
fn run(p: &mut Page, most: u32) -> u32 {
    for n in 0..most {
        mock::with(|h| h.frame_requests = 0);
        mock::run_frame(p, 16).unwrap();
        mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
        if mock::with(|h| h.frame_requests) == 0 {
            return n + 1;
        }
    }
    most
}

/// The photo of Hopp's view, with nothing left out, is the facit's frame:
/// 106 draws there, 755 415 triangles (`docs/3d-lager/README.md`).
#[test]
fn the_photo_draws_the_facits_triangles() {
    let mut p = page(1280.0, 800.0);
    press(&mut p, KEY_F);
    let frames = run(&mut p, 3_000);
    assert!(p.three.ready(), "built in {frames} frames");
    for c in p.three.census() {
        std::println!("{c:?}");
    }
    assert_eq!(p.three.drawn, 755_415);
    std::println!("built and drawn in {frames} frames");
}

/// Every course is built, and its first frame at the highest level draws
/// at most the game's share ([`three::DRAW_FUEL`]), with every model
/// within the limits of a list and an instance (SPEC-D.4.3, SPEC-D.4.4).
#[test]
fn every_course_is_built_and_drawn_within_the_limits() {
    for number in 1..=crate::course::COURSES {
        let mut p = page(1280.0, 800.0);
        p.choose(number);
        let frames = run(&mut p, 5_000);
        assert!(p.three.ready(), "course {number}: built in {frames} frames");
        let meshes = mock::with(|h| {
            h.frame_ops()
                .iter()
                .filter(|o| matches!(o, mock::Op::Mesh { .. }))
                .count()
        });
        let fuel = 8 * u64::from(p.three.drawn) + three::MESH_FUEL * meshes as u64;
        assert!(
            p.three.drawn > 100_000 && fuel <= three::DRAW_FUEL,
            "course {number}: {} triangles in {meshes} meshes",
            p.three.drawn
        );
        std::println!(
            "course {number}: {frames} frames, {} models, {} triangles in {meshes} meshes, {} left out",
            p.three.count(),
            p.three.drawn,
            p.three.dropped
        );
        let living = mock::with(|h| h.models.len());
        assert!(living < 4_096, "course {number}: {living} models");
    }
}

/// A run: the figure starts on the first course, runs away from the eye
/// and jumps; the world moves and the figure's parts follow it.
#[test]
fn the_game_runs_in_3d() {
    let mut p = page(800.0, 600.0);
    run(&mut p, 5_000);
    assert!(p.three.ready());
    press(&mut p, key::SPACE);
    mock::with(|h| h.keys_down.push(key::UP));
    for _ in 0..60 {
        mock::run_frame(&mut p, 16).unwrap();
    }
    assert!(p.world.pos[2] > 1.0, "the figure ran: {:?}", p.world.pos);
    assert!(p.three.drawn > 0);
    mock::with(|h| h.keys_down.clear());
}

/// A photo is a still: two frames of it write the same display list,
/// mesh for mesh and byte for byte (SPEC §2, principle 5).
#[test]
fn the_photo_draws_the_same_twice() {
    let mut p = page(1280.0, 800.0);
    press(&mut p, KEY_N);
    run(&mut p, 3_000);
    assert!(p.three.ready());
    mock::run_frame(&mut p, 16).unwrap();
    let first = mock::with(|h| h.frame_ops().to_vec());
    mock::run_frame(&mut p, 16).unwrap();
    let second = mock::with(|h| h.frame_ops().to_vec());
    assert!(
        first
            .iter()
            .filter(|o| matches!(o, mock::Op::Mesh { .. }))
            .count()
            > 50
    );
    assert_eq!(first, second);
}
