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

/// Every course is built, one after the other on the same page, and its
/// first frame at the highest level draws at most the game's share
/// ([`three::DRAW_FUEL`]), with every model within the limits of a list
/// and an instance (SPEC-D.4.3, SPEC-D.4.4). The models of the course
/// before are let go, each once: `run` holds that the host refused
/// nothing, and the host holds as many as the page does.
#[test]
fn every_course_is_built_and_drawn_within_the_limits() {
    let mut p = page(1280.0, 800.0);
    for number in 1..=crate::course::COURSES {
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
        let living = mock::with(|h| h.models.len());
        assert!(living < 4_096, "course {number}: {living} models");
        assert_eq!(living, p.three.living(), "course {number}");
        std::println!(
            "course {number}: {frames} frames, {} models, {} triangles in {meshes} meshes, {} left out",
            p.three.count(),
            p.three.drawn,
            p.three.dropped
        );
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

/// A photo is a still of the first course: the arrows, Space, Enter and a
/// click do nothing under it, so that no course or run is drawn whole,
/// with nothing left out (granskning 0036:1). F and N change it, and Esc
/// goes back to the course that was chosen.
#[test]
fn a_photo_takes_only_esc_f_and_n() {
    let mut p = page(1280.0, 800.0);
    press(&mut p, key::RIGHT);
    press(&mut p, key::RIGHT);
    assert_eq!(p.pick, 3);
    assert!(press(&mut p, KEY_F));
    for code in [key::RIGHT, key::LEFT, key::SPACE, key::ENTER, KEY_1] {
        assert!(!press(&mut p, code), "key {code:#x}");
    }
    let click = Event::PointerDown {
        x: 640.0,
        y: 400.0,
        button: button::PRIMARY,
        modifiers: Modifiers::default(),
    };
    assert!(!p.event(click));
    assert_eq!(
        (p.photo, p.phase, p.pick, p.world.course.number),
        (Some(Photo::Hopp), Phase::Ready, 3, 1)
    );
    assert!(press(&mut p, KEY_N));
    assert_eq!(p.photo, Some(Photo::Near));
    assert!(press(&mut p, key::ESCAPE));
    assert_eq!(
        (p.photo, p.phase, p.world.course.number),
        (None, Phase::Ready, 3)
    );
}

/// Built in the game, the trees and the rock under the islands far off
/// are plainer than the facit's, and the sea and the far clouds too: on
/// the first course the whole of the facit's view fits what a game frame
/// draws. A photo is built as the facit, model for model
/// (`the_photo_draws_the_facits_triangles`).
#[test]
fn far_off_the_game_builds_plainer() {
    let far_trees = |p: &Page| {
        p.three
            .census()
            .iter()
            .filter(|c| c.0 == "At from 4 rank 3")
            .map(|c| c.1)
            .sum::<u32>()
    };
    let mut p = page(1280.0, 800.0);
    run(&mut p, 5_000);
    assert!(p.three.ready());
    let game = far_trees(&p);
    press(&mut p, KEY_F);
    run(&mut p, 5_000);
    assert!(p.three.ready());
    let photo = far_trees(&p);
    assert!(
        game > 0 && game * 5 < photo,
        "the far trees: {game} triangles in the game, {photo} in the photo"
    );
    let photo_parts = p.three.plain_parts();
    press(&mut p, key::ESCAPE);
    run(&mut p, 5_000);
    assert!(p.three.ready());
    let game_parts = p.three.plain_parts();
    let (sea, rock, trees) = (
        (game_parts.0, photo_parts.0),
        (game_parts.1, photo_parts.1),
        (game_parts.2, photo_parts.2),
    );
    assert!(
        sea.0 > 0 && sea.0 * 10 <= sea.1 * 7,
        "the sea: {} triangles in the game, {} in the photo",
        sea.0,
        sea.1
    );
    assert!(
        rock.0 > 0 && rock.0 * 10 <= rock.1 * 7,
        "the rock far off: {} triangles in the game, {} in the photo",
        rock.0,
        rock.1
    );
    assert!(trees.0 * 5 < trees.1, "the trees far off: {trees:?}");
    for (ahead, sub) in three::game_cloud_details([0.0, 3.0, -8.0]) {
        assert_eq!(sub, usize::from(ahead < 60.0), "a cloud {ahead} ahead");
    }
}

/// The world is drawn while it is built, the figure's platform first, and
/// the run may start before it is whole: it starts once what is near is
/// built, the rest is built as it runs, and no frame of the run that
/// builds goes past what the page reckons a frame that builds may run.
/// While it is built and when it grows to its whole share, what is near
/// the figure stays drawn and no frame draws a hundred thousand
/// triangles more than the frame before.
#[test]
fn the_world_comes_in_from_the_figure_and_the_run_starts_before_it_is_whole() {
    let mut p = page(1280.0, 800.0);
    for _ in 0..12 {
        mock::run_frame(&mut p, 16).unwrap();
    }
    let meshes = mock::with(|h| {
        h.frame_ops()
            .iter()
            .filter(|o| matches!(o, mock::Op::Mesh { .. }))
            .count()
    });
    assert!(!p.three.ready() && meshes > 0 && p.three.drawn > 0);
    let first_rows = p.three.done().into_iter().find(|t| t.starts_with("Rows"));
    assert!(
        first_rows.as_deref().is_some_and(|t| t.contains("Slab(0)")),
        "the figure's platform first: {first_rows:?}"
    );
    press(&mut p, key::SPACE);
    let (mut started, mut whole, mut last) = (None, None, p.three.drawn);
    for n in 0..3_000u32 {
        let playable = p.three.playable();
        mock::run_frame(&mut p, 16).unwrap();
        mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
        if !playable && p.three.playable() {
            // What the game waits for is all that is near, and it is done
            // first: the first so many tasks done are those.
            let near = three::Three::near_tasks(&p.world.course);
            let mut first = p.three.done();
            first.truncate(near.len());
            first.sort();
            assert_eq!(first, near, "frame {n}: what is near first");
        }
        if started.is_none() && p.world.clock_ms > 0 {
            started = Some(n);
        }
        if started.is_some() && !p.three.ready() {
            assert!(
                u64::from(p.meter.cost) <= BUILD_FRAME,
                "frame {n}: {} reckoned",
                p.meter.cost
            );
        }
        assert!(
            p.three.drawn <= last + 100_000,
            "frame {n}: {} triangles after {last}",
            p.three.drawn
        );
        last = p.three.drawn;
        if p.three.settled() {
            whole = Some(n);
            break;
        }
    }
    let (started, whole) = (started.expect("the run started"), whole.expect("built"));
    assert!(
        started < 300 && started < whole,
        "the run started at frame {started}, the world was whole at {whole}"
    );
    assert!(p.three.overshoot.is_empty(), "{:?}", p.three.overshoot);
}

/// The first course goes between the game and a photo without being built
/// all over: only what is built at another detail is (the sea, and the
/// rock and the trees far off), so F shows the facit's frame and Esc the
/// course again within some tens of frames.
#[test]
fn the_photo_and_the_game_share_what_they_can() {
    let mut p = page(1280.0, 800.0);
    run(&mut p, 5_000);
    assert!(p.three.ready());
    press(&mut p, KEY_F);
    let frames = run(&mut p, 5_000);
    assert!(p.three.ready() && frames < 150, "F took {frames} frames");
    assert_eq!(p.three.drawn, 755_415);
    press(&mut p, key::ESCAPE);
    let mut n = 0;
    while !p.three.playable() && n < 200 {
        mock::run_frame(&mut p, 16).unwrap();
        n += 1;
    }
    assert!(n < 60, "Esc took {n} frames to the course");
    run(&mut p, 5_000);
    assert!(p.three.settled());
}

/// No step left once the run may start is so dear that a frame of the
/// run that draws only what leaves it room could not take it, on any
/// course with all its models: the build of the run cannot stand still.
#[test]
fn no_step_of_the_run_is_too_dear_for_a_frame() {
    let mut p = page(1280.0, 800.0);
    for number in 1..=crate::course::COURSES {
        p.choose(number);
        run(&mut p, 5_000);
        let dearest = p.three.dearest_after_near(&p.world.course);
        let left = BUILD_FRAME - FRAME_BASE - LOOK_FUEL * p.three.count() as u64;
        assert!(
            dearest + STALL_MARGIN + 500_000 <= left,
            "course {number}: a step of {dearest} with {left} left"
        );
    }
}

/// No step of building any course costs more than it is reckoned to
/// before it runs, so that a frame of the run, which builds only what it
/// reckons fits, keeps within what it has left.
#[test]
fn no_step_costs_more_than_it_is_reckoned() {
    let mut p = page(1280.0, 800.0);
    for number in 1..=crate::course::COURSES {
        p.choose(number);
        run(&mut p, 5_000);
        assert!(p.three.ready(), "course {number}");
        assert!(
            p.three.overshoot.is_empty(),
            "course {number}: {:?}",
            p.three.overshoot
        );
    }
}

/// Every course, started at once and run, is built whole while it runs,
/// within a few hundred frames: no step is left that never fits what a
/// frame of the run has left.
#[test]
fn every_course_started_at_once_is_built_while_it_runs() {
    for number in 1..=crate::course::COURSES {
        let mut p = page(1280.0, 800.0);
        p.choose(number);
        press(&mut p, key::SPACE);
        mock::with(|h| h.keys_down.push(key::UP));
        let mut frames = 0;
        while !p.three.ready() && frames < 2_000 {
            if p.phase != Phase::Running {
                // Fallen and over, or cleared: on again.
                press(&mut p, key::ENTER);
                press(&mut p, key::SPACE);
            }
            mock::run_frame(&mut p, 16).unwrap();
            frames += 1;
        }
        mock::with(|h| h.keys_down.clear());
        assert!(
            p.three.ready(),
            "course {number}: not whole after {frames} frames"
        );
    }
}
