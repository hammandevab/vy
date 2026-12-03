//! Tassar's own tests: every course can be finished by two and not by
//! one, the keys are a dog's each, and the page builds and draws its
//! world within what a frame may.

use super::*;
use crate::bot::{self, Do, Stage};
use crate::course::{Block, Drive, Kind, MobKind, Skin, Who, CHANNELS, COURSES};
use crate::math::{add, Aabb, V3};
use crate::three::{self, Three};
use crate::world::{mob_size, Ground, Input as Keys, Mood, BOSS_TALL, LEASH, STUN_MS, TALL};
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

/// The page, played with the keys of a keyboard. What goes down and up
/// is written down with the frame it came before.
struct Through {
    page: Page,
    frames: u32,
    held: std::vec::Vec<i32>,
    log: std::vec::Vec<(u32, bool, i32)>,
}

impl Through {
    /// The page on course `number`, built and started.
    fn on(number: u8) -> Self {
        let mut page = page(1280.0, 800.0);
        page.choose(number);
        while !page.three.ready(&page.world.course) {
            frame(&mut page);
        }
        press(&mut page, key::ENTER);
        assert_eq!(page.phase, Phase::Running);
        Through {
            page,
            frames: 0,
            held: std::vec::Vec::new(),
            log: std::vec::Vec::new(),
        }
    }

    /// What was pressed, as lines of `frame d|u code`, and how many
    /// frames it took: the keys let go at the end.
    fn written(mut self) -> std::string::String {
        for code in core::mem::take(&mut self.held) {
            self.log.push((self.frames, false, code));
        }
        let mut out = std::string::String::new();
        for (at, down, code) in &self.log {
            out.push_str(&std::format!(
                "{at} {} {code}\n",
                if *down { 'd' } else { 'u' }
            ));
        }
        out.push_str(&std::format!("end {}\n", self.frames));
        out
    }
}

impl Stage for Through {
    fn world(&self) -> &World {
        &self.page.world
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
        for code in &self.held {
            if !down.contains(code) {
                self.log.push((self.frames, false, *code));
            }
        }
        for code in &down {
            // A jump key that goes down again while it is held is a
            // press of its own.
            let hop = sets.iter().zip(jump).any(|(s, j)| j && s.4 == *code);
            if !self.held.contains(code) || hop {
                self.log.push((self.frames, true, *code));
            }
        }
        mock::with(|h| h.keys_down = down.clone());
        for (pressed, set) in jump.into_iter().zip(sets) {
            if pressed {
                assert!(down.contains(&set.4), "a jump is held");
                press(&mut self.page, set.4);
            }
        }
        self.held = down;
        frame(&mut self.page);
        self.frames += 1;
    }
}

/// The courses a test goes through: all of them, or the one `TASSAR_ONLY`
/// names while a course is being built.
fn courses() -> std::vec::Vec<u8> {
    match std::env::var("TASSAR_ONLY")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        Some(only) => std::vec![only],
        None => (1..=COURSES).collect(),
    }
}

/// Every course can be finished by two who work together, without a
/// fall.
#[test]
fn every_course_can_be_finished_together() {
    for number in courses() {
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

/// A dog alone on a bare course of two blocks, a `gap` between them and
/// the second `ledge` higher: it runs at the second and jumps, from
/// every place a jump may be made from. True when one of the jumps took
/// it there.
fn alone(gap: f32, ledge: f32) -> bool {
    let block = |z: (f32, f32), top: f32| Block {
        at: Aabb {
            min: [-3.0, -1.0, z.0],
            max: [3.0, top, z.1],
        },
        skin: Skin::Stone,
    };
    let blocks = std::vec![block((-12.0, 0.0), 0.0), block((gap, gap + 12.0), ledge)];
    (0..48).any(|n| {
        let from = -1.9 + 0.06 * n as f32;
        let course = Course::bare(blocks.clone(), [0.0, 0.0, -6.0]);
        let mut stage = Direct(World::new(Rc::new(course)));
        let mut jumped = false;
        for _ in 0..200 {
            let now = !jumped && stage.0.dogs[0].pos[2] >= from;
            jumped |= now;
            let run = Keys {
                x: 0.0,
                z: 1.0,
                hold: true,
            };
            stage.frame([run, Keys::default()], [now, false]);
        }
        let dog = stage.0.dogs[0];
        stage.0.falls == 0 && dog.grounded() && dog.pos[2] > gap && dog.pos[1] == ledge
    })
}

/// The largest of `from`..`to` that `can` do, to within a hundredth.
fn most(mut from: f32, mut to: f32, can: impl Fn(f32) -> bool) -> f32 {
    assert!(can(from) && !can(to));
    while to - from > 0.01 {
        let mid = 0.5 * (from + to);
        if can(mid) {
            from = mid;
        } else {
            to = mid;
        }
    }
    from
}

/// What two must do together is more than one can do alone, measured in
/// the game: a dog by itself jumps a gap of about 4.5 and gets up a
/// ledge of about 2, and every bridge that a button holds out, every
/// floor that carries only one, and every lift is for more than that.
#[test]
fn what_two_do_together_one_cannot_do_alone() {
    let gap = most(2.0, 8.0, |g| alone(g, 0.0));
    let ledge = most(1.0, 4.0, |h| alone(0.0, h));
    println!("alone, a dog jumps a gap of {gap:.2} and gets up a ledge of {ledge:.2}");
    assert!((4.2..4.9).contains(&gap), "{gap}");
    assert!((1.9..2.1).contains(&ledge), "{ledge}");
    for number in courses() {
        let course = Course::build(number);
        for block in &course.blocks {
            if let Skin::Only(_) = block.skin {
                let long =
                    (block.at.max[0] - block.at.min[0]).max(block.at.max[2] - block.at.min[2]);
                assert!(
                    long > gap + 0.5,
                    "course {number}: a floor for one, {long} long"
                );
            }
        }
        for m in &course.movers {
            let way: std::vec::Vec<f32> = (0..3).map(|k| (m.b[k] - m.a[k]).abs()).collect();
            match m.kind {
                // A bridge over a gap comes out by its own length; one
                // that comes out less is a step.
                Kind::Bridge if way[0].max(way[2]) >= 4.0 => {
                    let long = if way[2] >= way[0] {
                        m.size[2]
                    } else {
                        m.size[0]
                    };
                    assert!(long > gap + 0.5, "course {number}: a bridge {long} long");
                }
                Kind::Lift => {
                    let up = way[1] + m.size[1];
                    assert!(up > ledge + 0.3, "course {number}: a lift up {up}");
                }
                Kind::Thrower => {
                    assert!(way[1] + 2.0 > ledge + 0.3, "course {number}: a thrower");
                }
                _ => {}
            }
        }
    }
}

/// Nothing a button moves is out before its button is held, on any
/// course; and in the garden a dog by itself gets over the stream and
/// no farther: the pond takes it.
#[test]
fn nothing_is_out_before_its_button_is_held() {
    for number in courses() {
        let mut stage = Direct::on(number);
        for _ in 0..200 {
            stage.frame([Keys::default(); 2], [false; 2]);
        }
        let course = stage.0.course.clone();
        for (m, s) in course.movers.iter().zip(&stage.0.movers) {
            if matches!(m.drive, Drive::Hold(_) | Drive::Latch(_)) {
                assert_eq!(s.t, 0.0, "course {number}: {m:?}");
            }
        }
    }
    let mut stage = Direct::on(1);
    let way = [
        Do::Leap(0, -1.0, 12.5, 8.3),
        Do::Go(0, 0.0, 15.0),
        Do::Go(0, 0.0, 27.0),
    ];
    let got = bot::play(&mut stage, &way);
    assert!(got.is_err() && stage.0.falls == 1, "{got:?}");
}

/// The harbour's raft comes back too fast for the one who sent it to
/// catch it on its way and get over alone: whenever it leaves the
/// button and wherever it jumps from the raft, it ends in the sea.
#[test]
fn the_raft_is_not_caught_by_the_one_who_sent_it() {
    for wait in [0, 4, 8, 16, 30, 60] {
        for from in [11.6, 12.2, 12.8, 13.4, 14.0] {
            let mut stage = Direct::on(2);
            let way = [
                Do::Go(0, 2.8, 7.5),
                Do::Wait(170),
                Do::Go(0, 1.2, 7.5),
                Do::Wait(wait),
                Do::Leap(0, 0.0, from - 0.2, 9.7),
                Do::Leap(0, 0.0, 20.5, from),
            ];
            let _ = bot::play(&mut stage, &way);
            let dog = stage.0.dogs[0];
            assert!(
                dog.pos[2] < 19.0,
                "waiting {wait} and jumping at {from}, Kex got over alone: {:?}",
                dog.pos
            );
        }
    }
}

/// The kennel wants both, and so does a meeting place; one on the
/// other's head is there with the one who stands.
#[test]
fn the_kennel_and_the_meeting_places_want_both() {
    let mut stage = Direct::on(1);
    let goal = stage.0.course.goal;
    stage.0.dogs[0].pos = goal;
    for _ in 0..40 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert!(!stage.0.won, "one dog at the kennel is not enough");
    stage.0.dogs[1].pos = [goal[0], goal[1] + TALL + 0.2, goal[2]];
    for _ in 0..40 {
        if stage.0.won {
            break;
        }
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert_eq!(stage.0.dogs[1].ground, Ground::Friend);
    assert!(stage.0.won, "two are, one on the other's head");

    let mut stage = Direct::on(4);
    let spot = stage.0.course.spots[1];
    stage.0.dogs[0].pos = spot;
    stage.0.dogs[1].pos = [spot[0] + 3.5, spot[1], spot[2] + 1.0];
    for _ in 0..40 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert_eq!(stage.0.spot, 0, "one dog at a meeting place is not enough");
    stage.0.dogs[1].pos = [spot[0], spot[1] + TALL + 0.2, spot[2]];
    for _ in 0..40 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert_eq!(stage.0.spot, 1);
}

/// A lift that comes down on a dog stops on its head and waits there:
/// the dog is neither thrown aside nor sent to the meeting place.
#[test]
fn what_comes_down_waits_on_a_dogs_head() {
    let mut stage = Direct::on(1);
    let course = stage.0.course.clone();
    let (k, lift) = course
        .movers
        .iter()
        .enumerate()
        .find(|(_, m)| m.kind == Kind::Lift)
        .unwrap();
    let Drive::Hold(channel) = lift.drive else {
        unreachable!()
    };
    let plate = course.plates.iter().find(|p| p.channel == channel).unwrap();
    stage.0.dogs[1].pos = plate.at;
    for _ in 0..120 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    assert_eq!(stage.0.movers[k].t, 1.0, "the lift is up");
    // Kex goes in under it, and Lakrits leaves the button.
    let under = [lift.a[0] + 1.0, lift.a[1], lift.a[2] + 1.0];
    stage.0.dogs[0].pos = under;
    stage.0.dogs[1].pos = add(plate.at, [3.0, 0.0, 0.0]);
    for _ in 0..120 {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    let dog = stage.0.dogs[0];
    let slab = stage.0.movers[k];
    assert_eq!(stage.0.falls, 0);
    assert_eq!((dog.pos[0], dog.pos[2]), (under[0], under[2]), "not moved");
    assert!(
        (slab.pos[1] - (under[1] + TALL)).abs() < 0.05,
        "it rests on the head: {slab:?}"
    );
    // Kex walks out, and it comes down.
    for _ in 0..120 {
        let keys = [
            Keys {
                x: -1.0,
                z: 0.0,
                hold: false,
            },
            Keys::default(),
        ];
        stage.frame(keys, [false; 2]);
    }
    assert_eq!(stage.0.movers[k].t, 0.0);
    assert_eq!(stage.0.falls, 0);
}

/// A segment from `a` to `b` goes through the box.
fn crosses(a: V3, b: V3, bx: &Aabb) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..3 {
        let d = b[k] - a[k];
        if d.abs() < 1e-9 {
            if a[k] <= bx.min[k] || a[k] >= bx.max[k] {
                return false;
            }
            continue;
        }
        let (u, v) = ((bx.min[k] - a[k]) / d, (bx.max[k] - a[k]) / d);
        t0 = t0.max(u.min(v));
        t1 = t1.min(u.max(v));
        if t0 >= t1 {
            return false;
        }
    }
    true
}

/// Where the eye is with the two at `a` and `b`.
fn eye_on(world: &mut World, a: V3, b: V3) -> V3 {
    world.dogs[0].pos = a;
    world.dogs[1].pos = b;
    let mut three = Three::new();
    three.follow(world, 0, true, false);
    three.eye(1280.0, 800.0).at
}

/// Every button is seen from the eye when it is needed: with one dog on
/// it and the other beside it, on another button of the same wire, or
/// at a meeting place within the leash. No block is between the eye and
/// the button, or the dog that stands on it.
#[test]
fn every_button_is_seen_when_it_is_needed() {
    for number in courses() {
        let course = Rc::new(Course::build(number));
        let mut world = World::new(course.clone());
        for plate in &course.plates {
            let mut others = std::vec![add(plate.at, [1.2, 0.0, 0.0])];
            others.extend(
                course
                    .plates
                    .iter()
                    .filter(|p| p.channel == plate.channel && p.at != plate.at)
                    .map(|p| p.at),
            );
            others.extend(course.spots.iter().copied());
            for other in others {
                let (dx, dz) = (other[0] - plate.at[0], other[2] - plate.at[2]);
                if (dx * dx + dz * dz).sqrt() > LEASH {
                    continue;
                }
                let eye = eye_on(&mut world, plate.at, other);
                for up in [0.12, 1.2] {
                    let to = add(plate.at, [0.0, up, 0.0]);
                    let hidden = course.blocks.iter().find(|b| crosses(eye, to, &b.at));
                    assert!(
                        hidden.is_none(),
                        "course {number}: the button at {:?} is hidden by {hidden:?} with the other dog at {other:?}",
                        plate.at
                    );
                }
            }
        }
    }
}

/// Nowhere a dog can stand is a pit that hides it: on every block of
/// every course, a pace apart, a dog that stands there and does not
/// fall is seen by the eye, or is behind something no more than a head
/// taller than itself, as behind a sofa.
#[test]
fn nowhere_to_stand_is_a_hidden_pit() {
    for number in courses() {
        let course = Rc::new(Course::build(number));
        let mut world = World::new(course.clone());
        let mut stood = 0;
        for ground in &course.blocks {
            let top = ground.at.max[1];
            let mut x = ground.at.min[0] + 0.5;
            while x < ground.at.max[0] {
                let mut z = ground.at.min[2] + 0.5;
                while z < ground.at.max[2] {
                    let pos = [x, top, z];
                    z += 1.0;
                    let body = Aabb {
                        min: [pos[0] - 0.34, pos[1] + 0.01, pos[2] - 0.34],
                        max: [pos[0] + 0.34, pos[1] + TALL, pos[2] + 0.34],
                    };
                    // Inside something else, or where it falls.
                    if course.blocks.iter().any(|b| body.overlaps(&b.at))
                        || course.zones.iter().any(|zone| body.overlaps(&zone.at))
                        || top < course.floor
                    {
                        continue;
                    }
                    stood += 1;
                    let eye = eye_on(&mut world, pos, pos);
                    let head = add(pos, [0.0, 1.2, 0.0]);
                    if let Some(before) = course.blocks.iter().find(|b| crosses(eye, head, &b.at)) {
                        assert!(
                            before.at.max[1] - top <= 2.35,
                            "course {number}: a dog at {pos:?} is hidden behind {before:?}"
                        );
                    }
                }
                x += 1.0;
            }
        }
        assert!(stood > 300, "course {number}: {stood} places");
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
/// right Ctrl are Lakrits's. Each key moves its dog its own way and
/// leaves the other standing, and no other key moves or lifts either.
#[test]
fn the_keys_are_a_dog_each() {
    let after = |keys: &[i32], hop: Option<i32>| {
        let mut p = page(1280.0, 800.0);
        press(&mut p, key::ENTER);
        for _ in 0..30 {
            frame(&mut p);
        }
        let before = p.world.dogs.map(|d| d.pos);
        mock::with(|h| h.keys_down = keys.to_vec());
        if let Some(hop) = hop {
            mock::with(|h| h.keys_down.push(hop));
            press(&mut p, hop);
        }
        let mut high = [0.0f32; 2];
        for _ in 0..20 {
            frame(&mut p);
            for (high, dog) in high.iter_mut().zip(&p.world.dogs) {
                *high = high.max(dog.pos[1]);
            }
        }
        assert_eq!(p.phase, Phase::Running);
        let now = p.world.dogs.map(|d| d.pos);
        let moved: [[f32; 2]; 2] =
            core::array::from_fn(|d| [now[d][0] - before[d][0], now[d][2] - before[d][2]]);
        (moved, high)
    };
    let still = [0.0f32; 2];
    for (dog, keys, hop) in [
        (0, [KEY_D, KEY_A, KEY_W, KEY_S], key::SPACE),
        (
            1,
            [key::RIGHT, key::LEFT, key::UP, key::DOWN],
            KEY_RIGHT_CTRL,
        ),
    ] {
        let other = 1 - dog;
        for (code, way) in
            keys.into_iter()
                .zip([[1.0f32, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]])
        {
            let (moved, high) = after(&[code], None);
            let along = moved[dog][0] * way[0] + moved[dog][1] * way[1];
            let across = moved[dog][0] * way[1] + moved[dog][1] * way[0];
            assert!(along > 1.0 && across == 0.0, "key {code:#x}: {moved:?}");
            assert_eq!(moved[other], still, "key {code:#x} moved the other dog");
            assert_eq!(high, [0.0; 2], "key {code:#x} lifted a dog");
        }
        let (moved, high) = after(&[], Some(hop));
        assert!(
            high[dog] > 0.5 && high[other] == 0.0,
            "key {hop:#x}: {high:?}"
        );
        assert_eq!(moved, [still; 2]);
    }
    // Left Ctrl, right Shift, Q and the number pad's 0 are nobody's.
    for code in [0xE0, 0xE5, 0x14, 0x62] {
        let (moved, high) = after(&[code], Some(code));
        assert_eq!((moved, high), ([still; 2], [0.0; 2]), "key {code:#x}");
    }
}

/// Every course played through the page with the keys of a keyboard:
/// both at the kennel, and the card says so with the time, the bones and
/// the falls. What was pressed, frame by frame, is the file in `ways/`,
/// which `vy-cli`'s budget test plays to the built module: the game that
/// is published is finished by the same keys, on another machine (wasm)
/// than the one that wrote them down.
/// `TASSAR_RECORD=1 cargo test` writes the files anew.
#[test]
fn every_course_played_through_the_page_ends_on_its_card() {
    for number in courses() {
        let mut stage = Through::on(number);
        if let Err(e) = bot::play(&mut stage, bot::way(number)) {
            panic!("course {number}: {e}");
        }
        mock::with(|h| h.keys_down.clear());
        frame(&mut stage.page);
        assert_eq!(stage.page.phase, Phase::Cleared, "course {number}");
        assert!(stage.page.best[usize::from(number - 1)].is_some());
        let texts: std::vec::Vec<std::string::String> =
            mock::with(|h| h.sem.iter().map(|n| n.text.clone()).collect());
        assert!(texts.iter().any(|t| t == "Framme!"), "{texts:?}");
        let name = stage.page.world.course.name;
        assert!(
            texts
                .iter()
                .any(|t| t.starts_with(&std::format!("{name} på "))
                    && t.ends_with("ben och 0 fall.")),
            "{texts:?}"
        );
        if number == 1 {
            // Space and right Ctrl are still the jumps in the players'
            // hands: they do nothing on the card, and Enter goes on.
            let p = &mut stage.page;
            press(p, key::SPACE);
            press(p, KEY_RIGHT_CTRL);
            assert_eq!(p.phase, Phase::Cleared);
            press(p, key::ENTER);
            assert_eq!((p.phase, p.world.course.number), (Phase::Running, 2));
        }
        let written = stage.written();
        let path = std::format!("{}/ways/{number}.txt", env!("CARGO_MANIFEST_DIR"));
        if std::env::var("TASSAR_RECORD").is_ok() {
            std::fs::write(&path, &written).unwrap();
        }
        let kept = std::fs::read_to_string(&path).unwrap_or_default();
        assert!(
            kept == written,
            "{path} is not what the players press now: TASSAR_RECORD=1 cargo test"
        );
    }
}

/// Every course is built in a few frames, one after the other on the
/// same page, every one of its models is then drawn, and nothing the
/// page sends is refused.
#[test]
fn every_course_is_built_and_drawn() {
    let mut p = page(1280.0, 800.0);
    for number in courses() {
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
    for number in courses() {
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
    // A frame that builds goes on until it has built CORNERS_A_FRAME, so
    // at most one corner less than that and a whole model more; at the
    // 1 500 fuel a corner that the dearest frames cost, measured in the
    // module as it is built, that is within a frame's 8 million
    // (SPEC-5.3.3).
    const { assert!((three::CORNERS_A_FRAME + three::MODEL_MOST) * 1_500 < 8_000_000) };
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

/// Dog `dog` put at `pos` in the air, and both standing still.
fn put(stage: &mut Direct, dog: usize, pos: V3) {
    let d = &mut stage.0.dogs[dog];
    d.pos = pos;
    d.vel = [0.0; 3];
    d.ground = Ground::Air;
}

fn stand(stage: &mut Direct, frames: u32) {
    for _ in 0..frames {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
}

/// Dog `dog` runs along +z from where it is and jumps once it has
/// passed `from`, the key held, for `frames` frames.
fn run_and_jump(stage: &mut Direct, dog: usize, from: f32, frames: u32) {
    let mut jumped = false;
    for _ in 0..frames {
        let now = !jumped && stage.0.dogs[dog].pos[2] >= from && stage.0.dogs[dog].grounded();
        jumped |= now;
        let mut keys = [Keys::default(); 2];
        keys[dog] = Keys {
            x: 0.0,
            z: 1.0,
            hold: true,
        };
        let mut jump = [false; 2];
        jump[dog] = now;
        stage.frame(keys, jump);
    }
}

/// Those who walk about (the park's hedgehogs): a dog that walks into
/// one is back at the meeting place and the hedgehog walks on; a dog
/// that comes down on one has squashed it, and goes up again.
#[test]
fn one_who_walks_is_squashed_from_above_and_not_touched_from_the_side() {
    let mut stage = Direct::on(6);
    stand(&mut stage, 20);
    let at = stage.0.mobs[0].pos;
    put(&mut stage, 0, [at[0] + 1.6, 0.0, at[2]]);
    let mut frames = 0;
    while stage.0.falls == 0 {
        let keys = Keys {
            x: -1.0,
            z: 0.0,
            hold: false,
        };
        stage.frame([keys, Keys::default()], [false; 2]);
        frames += 1;
        assert!(frames < 120, "walked into it and nothing happened");
    }
    assert!(stage.0.mobs[0].alive && stage.0.squashed == 0);

    let mut stage = Direct::on(6);
    stand(&mut stage, 20);
    let at = stage.0.mobs[1].pos;
    let way = stage.0.course.mobs[1];
    // Above where it will be when the dog has come down.
    let ahead = if way.b[0] > way.a[0] { 0.9 } else { -0.9 };
    put(&mut stage, 0, [at[0] + ahead, 3.0, at[2]]);
    let mut up = false;
    for _ in 0..60 {
        stage.frame([Keys::default(); 2], [false; 2]);
        let d = stage.0.dogs[0];
        up |= !stage.0.mobs[1].alive && d.vel[1] > 3.0 && !d.grounded();
    }
    assert!(!stage.0.mobs[1].alive, "came down on it and it walks on");
    assert!(up, "the dog did not go up again");
    assert_eq!((stage.0.squashed, stage.0.falls), (1, 0));
}

/// One in a dog's hat is that dog's: the other bounces off it and it
/// sleeps on, on a button that then nobody can stand on (the park).
#[test]
fn one_in_a_hat_is_that_dogs_own() {
    let mut stage = Direct::on(6);
    let course = stage.0.course.clone();
    let k = 2;
    assert_eq!(course.mobs[k].only, Some(Who::Lakrits));
    let at = course.mobs[k].a;
    assert!(
        course.plates.iter().any(|p| p.at == at),
        "it sleeps on a button"
    );
    put(&mut stage, 0, [at[0], 2.5, at[2]]);
    let mut bounced = false;
    for _ in 0..40 {
        stage.frame([Keys::default(); 2], [false; 2]);
        bounced |= stage.0.dogs[0].vel[1] > 3.0;
    }
    assert!(bounced && stage.0.mobs[k].alive, "Kex is not to wake it");
    // Kex walks onto the button it sleeps on.
    put(&mut stage, 0, [at[0] + 1.5, 0.0, at[2]]);
    for _ in 0..80 {
        let keys = Keys {
            x: -1.0,
            z: 0.0,
            hold: false,
        };
        stage.frame([keys, Keys::default()], [false; 2]);
    }
    assert_eq!(stage.0.falls, 1, "the button is not to be stood on");
    assert!(!stage.0.chan[usize::from(course.plates[0].channel)].latched);
    put(&mut stage, 1, [at[0], 2.5, at[2]]);
    stand(&mut stage, 40);
    assert!(!stage.0.mobs[k].alive, "Lakrits wakes it");
    assert_eq!(stage.0.falls, 1);
}

/// The tall are not reached from the ground: a dog alone runs at the
/// farm's scarecrow and jumps from every place a jump may be made from,
/// and never squashes it. (From the other's head it does:
/// `every_course_can_be_finished_together`.) And a bounce off a low one
/// is not a way up either: it ends below where a tall one is squashed
/// from.
#[test]
fn the_tall_are_reached_only_from_the_others_head() {
    let course = Course::build(8);
    let k = course
        .mobs
        .iter()
        .position(|m| m.kind == MobKind::Tall)
        .unwrap();
    let at = course.mobs[k].a;
    for n in 0..60 {
        let mut stage = Direct::on(8);
        put(&mut stage, 0, [at[0], at[1], at[2] - 7.0]);
        put(&mut stage, 1, [at[0] + 3.0, at[1], at[2] - 9.0]);
        run_and_jump(&mut stage, 0, at[2] - 5.0 + 0.08 * n as f32, 150);
        assert!(stage.0.mobs[k].alive, "squashed alone, jumping from {n}");
    }
    // Up from a low one: 1 up at most, from 0.8.
    let (low, tall) = (mob_size(MobKind::Walker).1, mob_size(MobKind::Tall).1);
    let mut stage = Direct::on(6);
    stand(&mut stage, 20);
    let m = stage.0.mobs[0].pos;
    put(&mut stage, 0, [m[0] + 0.7, 3.0, m[2]]);
    let mut top = 0.0f32;
    let mut squashed = false;
    for _ in 0..80 {
        let hold = Keys {
            x: 0.0,
            z: 0.0,
            hold: true,
        };
        stage.frame([hold, Keys::default()], [false; 2]);
        squashed |= !stage.0.mobs[0].alive;
        if squashed {
            top = top.max(stage.0.dogs[0].pos[1]);
        }
    }
    assert!(squashed && top > low + 0.6, "{top}");
    assert!(top < tall - 0.35 - 0.1, "a bounce reaches {top}");
}

/// A chaser runs at the dog in its yard and no further than the yard
/// goes (the farm's goose).
#[test]
fn a_chaser_keeps_to_its_yard() {
    let mut stage = Direct::on(8);
    let m = stage.0.course.mobs[0];
    assert_eq!(m.kind, MobKind::Chaser);
    let (near, far) = (m.a[2].min(m.b[2]), m.a[2].max(m.b[2]));
    let mid = 0.5 * (m.a[0] + m.b[0]);
    stand(&mut stage, 200);
    assert!(!stage.0.mobs[0].chasing, "nobody is near it");
    // Just outside its yard: it comes to the edge and no nearer.
    put(&mut stage, 0, [mid, 0.0, near - 1.1]);
    for _ in 0..300 {
        stage.frame([Keys::default(); 2], [false; 2]);
        let c = stage.0.mobs[0];
        assert!(
            c.pos[2] >= near - 1e-3 && c.pos[2] <= far + 1e-3,
            "{:?}",
            c.pos
        );
    }
    assert!(stage.0.mobs[0].chasing);
    assert!(
        (stage.0.mobs[0].pos[2] - near).abs() < 0.03,
        "{:?} {:?}",
        stage.0.mobs[0].pos,
        stage.0.dogs[0].pos
    );
    assert_eq!(stage.0.falls, 0);
    // In its yard: it gets the one who stands there.
    put(&mut stage, 0, [mid, 0.0, far - 0.5]);
    stand(&mut stage, 200);
    assert_eq!(stage.0.falls, 1);
}

/// A belt that runs is not got up by one dog, running or jumping; with
/// the other on its button it stands, and is a floor (the factory). And
/// the ones that run sideways carry what stands on them off the edge.
#[test]
fn a_belt_that_runs_is_not_outrun() {
    let mut stage = Direct::on(14);
    let mut far = 0.0f32;
    for _ in 0..900 {
        let d = stage.0.dogs[0];
        let keys = Keys {
            x: if d.pos[0] > 0.2 {
                -1.0
            } else if d.pos[0] < -0.2 {
                1.0
            } else {
                0.0
            },
            z: 1.0,
            hold: true,
        };
        // Every jump there is to make.
        stage.frame([keys, Keys::default()], [d.grounded(), false]);
        far = far.max(stage.0.dogs[0].pos[2]);
    }
    assert!(far > 8.5 && far < 13.0, "alone it got to {far}");
    assert_eq!(stage.0.falls, 0);
    let mut stage = Direct::on(14);
    bot::play(
        &mut stage,
        &[
            Do::Go(1, -3.5, 5.5),
            Do::Go(0, 0.0, 7.0),
            Do::Go(0, 0.0, 18.5),
        ],
    )
    .unwrap();
    // Sideways.
    let mut stage = Direct::on(14);
    put(&mut stage, 0, [0.0, 0.0, 33.5]);
    put(&mut stage, 1, [0.0, 0.0, 28.0]);
    stand(&mut stage, 30);
    assert!(stage.0.dogs[0].pos[0] > 1.5, "{:?}", stage.0.dogs[0].pos);
    stand(&mut stage, 200);
    assert_eq!(stage.0.falls, 1);
}

/// The boss alone: it runs at the dog on its floor, into the wall when
/// no barrier is up, and that is no way to its button; its top is not
/// reached by one dog from the floor or from the ledge; dazed, it wakes
/// again; and the button for the second hit is Lakrits's.
#[test]
fn the_boss_takes_two() {
    let def = Course::build(15).boss.unwrap();
    let home = def.home;
    // A dog on its floor and no barrier: into the wall, and home again.
    let mut stage = Direct::on(15);
    put(&mut stage, 0, [-4.6, 0.0, 34.2]);
    let mut moods = std::vec::Vec::new();
    for _ in 0..700 {
        stage.frame([Keys::default(); 2], [false; 2]);
        let mood = stage.0.boss.unwrap().mood;
        if moods.last() != Some(&mood) {
            moods.push(mood);
        }
    }
    assert_eq!(
        moods[..5],
        [
            Mood::Aim,
            Mood::Charge,
            Mood::Dazed,
            Mood::Return,
            Mood::Wait
        ],
        "{moods:?}"
    );
    assert_eq!(stage.0.falls, 1, "it ran over the one who stood there");
    assert_eq!(stage.0.hits(), 0);

    // Dazed in the middle of its floor, and dazed against the ledge:
    // one dog, every jump.
    for (pos, start, run) in [
        (home, [0.0, 0.0, home[2] - 7.0], [0.0, 1.0]),
        (
            [def.yard.min[0] + 1.3, 0.0, 40.0],
            [def.yard.min[0] - 2.6, 0.3, 40.0],
            [1.0, 0.0],
        ),
    ] {
        for n in 0..60 {
            let mut stage = Direct::on(15);
            stage.0.daze_boss(0, pos);
            put(&mut stage, 0, start);
            put(&mut stage, 1, [9.0, 0.3, 40.0]);
            let from = 0.06 * n as f32;
            let mut jumped = false;
            for _ in 0..110 {
                let d = stage.0.dogs[0];
                let gone = (d.pos[0] - start[0]).abs() + (d.pos[2] - start[2]).abs();
                let now = !jumped && gone >= from && d.grounded();
                jumped |= now;
                let keys = Keys {
                    x: run[0],
                    z: run[1],
                    hold: true,
                };
                stage.frame([keys, Keys::default()], [now, false]);
                assert_ne!(stage.0.dogs[0].ground, Ground::Boss, "alone, from {n}");
            }
            assert_eq!(stage.0.hits(), 0);
        }
    }

    // Dazed, it wakes again, and nothing is broken.
    let mut stage = Direct::on(15);
    stage.0.daze_boss(0, [0.0, 0.0, 40.0]);
    stand(&mut stage, STUN_MS as u32 / 16 - 10);
    assert_eq!(stage.0.boss.unwrap().mood, Mood::Stunned);
    stand(&mut stage, 30);
    let b = stage.0.boss.unwrap();
    assert_eq!((b.mood, b.hits, b.broken), (Mood::Return, 0, [false; 2]));

    // The second button is Lakrits's: Kex on it does nothing.
    let mut stage = Direct::on(15);
    stage.0.daze_boss(1, home);
    put(&mut stage, 0, [home[0], BOSS_TALL + 0.3, home[2]]);
    stand(&mut stage, 60);
    assert_eq!(stage.0.dogs[0].ground, Ground::Boss);
    assert_eq!(stage.0.hits(), 1);
    put(&mut stage, 0, [9.0, 0.3, 46.0]);
    put(&mut stage, 1, [home[0], BOSS_TALL + 0.3, home[2]]);
    stand(&mut stage, 30);
    let b = stage.0.boss.unwrap();
    assert_eq!((b.hits, b.mood), (2, Mood::Hit));
    assert!(!stage.0.dogs[1].grounded(), "it throws off the one on it");
}

/// The boss's little ones sleep until its first hit, and what it holds
/// shut opens at the third and not before (the whole fight is
/// `every_course_can_be_finished_together`).
#[test]
fn the_boss_holds_the_way_out_until_it_is_done() {
    let course = Course::build(15);
    let def = course.boss.unwrap();
    assert!(course.mobs.iter().all(|m| m.wakes == 1));
    let gate = course
        .movers
        .iter()
        .position(|m| m.drive == Drive::Latch(def.done))
        .unwrap();
    // Before a hit: a dog where one of them will walk is not touched,
    // on the ledge side of its line where the boss does not look.
    let mut stage = Direct::on(15);
    let at = course.mobs[0].a;
    put(&mut stage, 0, [at[0], 0.0, at[2]]);
    stand(&mut stage, 60);
    assert_eq!(stage.0.falls, 0);
    for hits in 0..3u8 {
        let mut stage = Direct::on(15);
        stage.0.daze_boss(hits, def.home);
        stand(&mut stage, 100);
        assert_eq!(stage.0.movers[gate].t, 0.0, "open after {hits} hits");
    }
    let mut stage = Direct::on(15);
    stage.0.daze_boss(2, def.home);
    put(&mut stage, 0, [def.home[0], BOSS_TALL + 0.3, def.home[2]]);
    stand(&mut stage, 200);
    assert_eq!(stage.0.boss.unwrap().mood, Mood::Done);
    assert_eq!(stage.0.movers[gate].t, 1.0);
    // Awake after the first hit: the same place is not to be stood on.
    let mut stage = Direct::on(15);
    stage.0.daze_boss(1, def.home);
    put(&mut stage, 0, [at[0], 0.0, at[2]]);
    stand(&mut stage, 60);
    assert_eq!(stage.0.falls, 1);
}
