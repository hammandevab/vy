//! Tassar's own tests: every course can be finished by two and not by
//! one, the keys are a dog's each, and the page builds and draws its
//! world within what a frame may.

use super::*;
use crate::bot::{self, Do, Stage};
use crate::course::{Drive, Kind, Skin, Who, CHANNELS, COURSES};
use crate::three::{self, Three};
use crate::world::{Ground, Input as Keys, LEASH, TALL};
use std::println;
use vy_sdk::mock;

/// The world by itself.
struct Direct(World);

impl Direct {
    fn on(number: u8) -> Self {
        Direct(World::new(Rc::new(Course::build(number))))
    }
}

impl Stage for Direct {
    fn world(&self) -> &World {
        &self.0
    }

    fn frame(&mut self, keys: [Keys; 2], jump: [bool; 2]) {
        for (dog, pressed) in jump.into_iter().enumerate() {
            if pressed {
                self.0.press_jump(dog);
            }
        }
        self.0.advance(16, keys);
    }
}

/// A page in a window.
fn page(width: f32, height: f32) -> Page {
    mock::reset();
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

fn frame(p: &mut Page) {
    mock::run_frame(p, 16).unwrap();
    mock::with(|h| assert!(h.refusals.is_empty(), "{:?}", h.refusals));
}

/// The page, played with the keys of a keyboard.
struct Through(Page);

impl Stage for Through {
    fn world(&self) -> &World {
        &self.0.world
    }

    fn frame(&mut self, keys: [Keys; 2], jump: [bool; 2]) {
        let sets = [
            (KEY_D, KEY_A, KEY_W, KEY_S, key::SPACE),
            (key::RIGHT, key::LEFT, key::UP, key::DOWN, KEY_RIGHT_CTRL),
        ];
        let mut down = std::vec::Vec::new();
        for (k, (right, left, away, near, hop)) in keys.iter().zip(sets) {
            if k.x > 0.0 {
                down.push(right);
            }
            if k.x < 0.0 {
                down.push(left);
            }
            if k.z > 0.0 {
                down.push(away);
            }
            if k.z < 0.0 {
                down.push(near);
            }
            if k.hold {
                down.push(hop);
            }
        }
        mock::with(|h| h.keys_down = down);
        for (pressed, set) in jump.into_iter().zip(sets) {
            if pressed {
                press(&mut self.0, set.4);
            }
        }
        frame(&mut self.0);
    }
}

/// Every course can be finished by two who work together, without a
/// fall.
#[test]
fn every_course_can_be_finished_together() {
    for number in 1..=COURSES {
        let mut stage = Direct::on(number);
        if let Err(e) = bot::play(&mut stage, bot::way(number)) {
            panic!("course {number}: {e}");
        }
        let world = &stage.0;
        assert!(world.won, "course {number}: not at the kennel");
        assert_eq!(world.falls, 0, "course {number}");
        println!(
            "course {number}: {} s, {} of {} bones",
            world.time_ms / 1000,
            world.taken,
            world.bones.len()
        );
    }
}

/// No course can be finished by one: with the other left standing at
/// the start, a dog that follows the way of either gets nowhere near
/// the kennel, whichever of the two it is.
#[test]
fn no_course_can_be_finished_by_one() {
    for number in 1..=COURSES {
        for alone in 0..2 {
            let mut stage = Direct::on(number);
            // The way of both, with the other dog's steps left out and
            // this one doing its own and, where the way only says the
            // other's, those too.
            let way: std::vec::Vec<Do> = bot::way(number)
                .iter()
                .filter_map(|step| match *step {
                    Do::Go(_, x, z) => Some(Do::Go(alone, x, z)),
                    Do::Hop(_, x, z) => Some(Do::Hop(alone, x, z)),
                    Do::Leap(_, x, z, at) => Some(Do::Leap(alone, x, z, at)),
                    Do::Bound(_, x, z) => Some(Do::Bound(alone, x, z)),
                    Do::Both(kex, lakrits) => {
                        let (x, z) = if alone == 0 { kex } else { lakrits };
                        Some(Do::Go(alone, x, z))
                    }
                    Do::Wait(n) => Some(Do::Wait(n)),
                    Do::Await(..) => None,
                })
                .collect();
            let _ = bot::play(&mut stage, &way);
            let world = &stage.0;
            let goal = world.course.goal;
            let dog = world.dogs[alone].pos;
            assert!(!world.won, "course {number}: dog {alone} won alone");
            assert!(
                goal[2] - dog[2] > 20.0 || world.falls > 0,
                "course {number}: dog {alone} got to {dog:?} alone, the kennel is at {goal:?}"
            );
        }
    }
}

/// The same keys give the same game, to the bit.
#[test]
fn the_same_keys_give_the_same_game() {
    let run = || {
        let mut stage = Direct::on(2);
        bot::play(&mut stage, bot::way(2)).unwrap();
        let w = stage.0;
        (
            w.time_ms,
            w.dogs.map(|d| d.pos.map(f32::to_bits)),
            w.dogs.map(|d| d.face.to_bits()),
        )
    };
    assert_eq!(run(), run());
}

/// What the buttons do, in every course: a wire that wants a dog on
/// each of its buttons is not on with one; a wire that lingers goes off
/// when its time is out; and what a wire holds comes back.
#[test]
fn the_wires_do_what_they_say() {
    // The garden's pink wire wants both: one dog on a button, nothing.
    let mut stage = Direct::on(1);
    let pink = stage
        .0
        .course
        .plates
        .iter()
        .find(|p| stage.0.course.wires[usize::from(p.channel)].all)
        .copied()
        .expect("a wire that wants both");
    stage.0.dogs[0].pos = pink.at;
    for _ in 0..60 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    let chan = stage.0.chan[usize::from(pink.channel)];
    assert!(stage.0.pressed.iter().any(|p| *p) && !chan.on && !chan.latched);

    // The harbour's drawbridge wire lingers: on with a dog on its
    // button, still on a second after, off after two.
    let mut stage = Direct::on(2);
    let course = stage.0.course.clone();
    let (channel, wire) = course
        .wires
        .iter()
        .enumerate()
        .find(|(_, w)| w.linger_ms > 0)
        .expect("a wire that lingers");
    let plate = course
        .plates
        .iter()
        .find(|p| usize::from(p.channel) == channel)
        .unwrap();
    let bridge = course
        .movers
        .iter()
        .position(|m| m.drive == Drive::Hold(channel as u8))
        .unwrap();
    let home = stage.0.dogs[0].pos;
    stage.0.dogs[0].pos = plate.at;
    for _ in 0..150 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(stage.0.chan[channel].on && stage.0.movers[bridge].t >= 1.0);
    stage.0.dogs[0].pos = home;
    for _ in 0..60 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(stage.0.chan[channel].on, "it lingers {} ms", wire.linger_ms);
    assert!(stage.0.lingering(channel) > 0.0);
    for _ in 0..60 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(!stage.0.chan[channel].on);
    for _ in 0..150 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(stage.0.movers[bridge].t <= 0.0, "the bridge is back");
    assert!(CHANNELS >= course.wires.len());
}

/// A floor in a dog's colour carries that dog and not the other, who
/// comes down at the meeting place and has fallen once.
#[test]
fn a_floor_carries_only_its_dog() {
    for (who, fell) in [(Who::Kex, false), (Who::Lakrits, true)] {
        let mut stage = Direct::on(4);
        let course = stage.0.course.clone();
        let floor = course
            .blocks
            .iter()
            .find(|b| b.skin == Skin::Only(Who::Kex))
            .unwrap()
            .at;
        let mid = [
            0.5 * (floor.min[0] + floor.max[0]),
            floor.max[1] + 0.5,
            0.5 * (floor.min[2] + floor.max[2]),
        ];
        stage.0.dogs[who.index()].pos = mid;
        // The other one near, so that the leash is slack.
        stage.0.dogs[1 - who.index()].pos = [mid[0], 0.0, floor.min[2] - 2.0];
        for _ in 0..120 {
            stage.frame([Keys::default(); 2], [false; 2]);
        }
        let dog = stage.0.dogs[who.index()];
        assert_eq!(stage.0.falls > 0, fell, "{who:?}");
        if !fell {
            assert!(matches!(dog.ground, Ground::Block(_)) && dog.pos[1] == floor.max[1]);
        }
    }
}

/// A robot that runs sends the dog that touches it to the meeting place;
/// stopped by its wire it is something to stand on.
#[test]
fn a_robot_is_not_to_be_touched_until_it_is_stopped() {
    let mut stage = Direct::on(3);
    let course = stage.0.course.clone();
    let (k, robot) = course
        .movers
        .iter()
        .enumerate()
        .find(|(_, m)| m.kind == Kind::Robot && matches!(m.drive, Drive::Unless(_)))
        .unwrap();
    let Drive::Unless(channel) = robot.drive else {
        unreachable!()
    };
    let plate = course.plates.iter().find(|p| p.channel == channel).unwrap();
    // Lakrits on the button: the robots stop, and Kex stands on one.
    stage.0.dogs[1].pos = plate.at;
    for _ in 0..10 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(!stage.0.movers[k].live);
    let at = stage.0.movers[k].pos;
    stage.0.dogs[0].pos = [at[0] + 0.7, at[1] + 0.5, at[2] + 0.7];
    for _ in 0..30 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert_eq!(stage.0.dogs[0].ground, Ground::Mover(k as u16));
    assert_eq!(stage.0.falls, 0);
    // Lakrits steps off: the robot runs, and Kex is back at the start.
    stage.0.dogs[1].pos = course.spots[0];
    for _ in 0..30 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(stage.0.movers[k].live);
    assert_eq!(stage.0.falls, 1);
}

/// The two cannot go farther apart than the eye holds: one that runs
/// from the other is held at the leash's length.
#[test]
fn the_leash_holds_the_two_within_the_eye() {
    let mut stage = Direct::on(1);
    // Kex runs back along the lawn, Lakrits to the far hedge.
    for _ in 0..600 {
        let keys = [
            Keys {
                x: -1.0,
                z: -1.0,
                hold: false,
            },
            Keys {
                x: 1.0,
                z: 0.0,
                hold: false,
            },
        ];
        stage.frame(keys, [false; 2]);
    }
    let (a, b) = (stage.0.dogs[0].pos, stage.0.dogs[1].pos);
    let apart = ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    assert!(apart > LEASH - 0.5 && apart < LEASH + 0.2, "{apart}");
    assert_eq!(stage.0.falls, 0);
}

/// One dog stands on the other's head, and goes where it goes.
#[test]
fn a_dog_rides_on_the_others_head() {
    let mut stage = Direct::on(1);
    let under = stage.0.dogs[0].pos;
    stage.0.dogs[1].pos = [under[0], under[1] + TALL + 0.3, under[2]];
    for _ in 0..20 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert_eq!(stage.0.dogs[1].ground, Ground::Friend);
    for _ in 0..60 {
        let keys = [
            Keys {
                x: 1.0,
                z: 0.0,
                hold: false,
            },
            Keys::default(),
        ];
        stage.frame(keys, [false; 2]);
    }
    let (a, b) = (stage.0.dogs[0].pos, stage.0.dogs[1].pos);
    assert!(a[0] > under[0] + 3.0);
    assert_eq!(stage.0.dogs[1].ground, Ground::Friend);
    assert!((a[0] - b[0]).abs() < 1e-3 && (b[1] - a[1] - TALL).abs() < 1e-3);
}

/// W, A, S, D and Space are Kex's and nobody else's; the arrows and
/// right Ctrl are Lakrits's.
#[test]
fn the_keys_are_a_dog_each() {
    for (keys, hop, dog) in [
        ([KEY_W, KEY_D], key::SPACE, 0),
        ([key::UP, key::RIGHT], KEY_RIGHT_CTRL, 1),
    ] {
        let mut p = page(1280.0, 800.0);
        press(&mut p, key::ENTER);
        for _ in 0..20 {
            frame(&mut p);
        }
        let before = p.world.dogs.map(|d| d.pos);
        mock::with(|h| h.keys_down = keys.to_vec());
        assert!(!press(&mut p, hop) || p.phase == Phase::Running);
        let mut highest = 0.0f32;
        for _ in 0..30 {
            frame(&mut p);
            highest = highest.max(p.world.dogs[dog].pos[1]);
        }
        let after = p.world.dogs.map(|d| d.pos);
        let other = 1 - dog;
        assert!(after[dog][0] > before[dog][0] + 1.0 && after[dog][2] > before[dog][2] + 1.0);
        assert!(highest > 0.25, "dog {dog} jumped {highest}");
        assert_eq!(after[other], before[other], "dog {other} stood still");
    }
}

/// The garden played through the page with the keys of a keyboard: both
/// at the kennel, the card says so with the time, the bones and the
/// falls, and Enter goes on to the harbour.
#[test]
fn a_course_played_through_the_page_ends_on_its_card() {
    let mut p = page(1280.0, 800.0);
    press(&mut p, key::ENTER);
    assert_eq!(p.phase, Phase::Running);
    let mut stage = Through(p);
    bot::play(&mut stage, bot::way(1)).unwrap();
    let mut p = stage.0;
    mock::with(|h| h.keys_down.clear());
    for _ in 0..3 {
        frame(&mut p);
    }
    assert_eq!(p.phase, Phase::Cleared);
    assert!(p.best[0].is_some());
    let texts: std::vec::Vec<std::string::String> =
        mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect());
    assert!(texts.iter().any(|t| t == "Framme!"), "{texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("Trädgården på 0:") && t.ends_with("ben och 0 fall.")),
        "{texts:?}"
    );
    // Space and right Ctrl are still the jumps in the players' hands.
    press(&mut p, key::SPACE);
    press(&mut p, KEY_RIGHT_CTRL);
    assert_eq!(p.phase, Phase::Cleared);
    press(&mut p, key::ENTER);
    assert_eq!((p.phase, p.world.course.number), (Phase::Running, 2));
}

/// Every course is built in a few frames, one after the other on the
/// same page, every one of its models is then drawn, and nothing the
/// page sends is refused.
#[test]
fn every_course_is_built_and_drawn() {
    let mut p = page(1280.0, 800.0);
    for number in 1..=COURSES {
        p.choose(number);
        let mut frames = 0;
        while !p.three.ready(&p.world.course) {
            frame(&mut p);
            frames += 1;
            assert!(frames < 40, "course {number}");
        }
        frame(&mut p);
        let course = Course::build(number);
        let models = Three::keys(&course)
            .into_iter()
            .filter(|k| three::make(*k, &course).vertices() > 0)
            .count();
        assert_eq!(p.three.count(), models, "course {number}");
        let meshes = mock::with(|h| {
            h.frame_ops()
                .iter()
                .filter(|o| matches!(o, mock::Op::Mesh { .. }))
                .count()
        });
        assert!(meshes > 40 && meshes < 400, "course {number}: {meshes}");
        println!(
            "course {number}: {models} models built in {frames} frames, {meshes} draws, {} triangles",
            p.three.triangles
        );
    }
}

/// No model is more than a frame may build: the page builds a few a
/// frame, and never stops in the middle of one (`three::Three::build`).
#[test]
fn no_model_is_more_than_a_frame_builds() {
    let mut most = (0, std::string::String::new());
    for number in 1..=COURSES {
        let course = Course::build(number);
        for key in Three::keys(&course) {
            let corners = three::make(key, &course).vertices();
            if corners > most.0 {
                most = (corners, std::format!("course {number}, {key:?}"));
            }
            assert!(
                corners <= 2_500,
                "course {number}: {key:?} has {corners} corners"
            );
        }
    }
    println!("the largest model: {} corners ({})", most.0, most.1);
}

/// Esc stops the game and the world with it, Esc again goes on; R takes
/// both to the meeting place and is no fall.
#[test]
fn a_pause_stops_the_world_and_r_takes_both_back() {
    let mut p = page(1280.0, 800.0);
    press(&mut p, key::ENTER);
    mock::with(|h| h.keys_down = std::vec![KEY_W, key::UP]);
    for _ in 0..40 {
        frame(&mut p);
    }
    let ran = p.world.dogs.map(|d| d.pos);
    assert!(ran[0][2] > 4.0 && ran[1][2] > 4.0);
    press(&mut p, key::ESCAPE);
    assert_eq!(p.phase, Phase::Paused);
    frame(&mut p);
    mock::with(|h| h.frame_requests = 0);
    for _ in 0..10 {
        frame(&mut p);
    }
    assert_eq!(p.world.dogs.map(|d| d.pos), ran, "the world stands");
    assert_eq!(mock::with(|h| h.frame_requests), 0, "and asks for no frame");
    press(&mut p, key::ESCAPE);
    assert_eq!(p.phase, Phase::Running);
    mock::with(|h| h.keys_down.clear());
    press(&mut p, KEY_R);
    for _ in 0..80 {
        frame(&mut p);
    }
    let back = p.world.dogs.map(|d| d.pos);
    let start = p.world.course.spots[0];
    assert!(back.iter().all(|d| (d[2] - start[2]).abs() < 0.5));
    assert_eq!(p.world.falls, 0);
}
