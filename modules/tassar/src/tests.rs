//! Tassar's own tests: every course can be finished by two and not by
//! one, the keys are a dog's each, and the page builds and draws its
//! world within what a frame may.

use super::*;
use crate::bot::{self, Do, Stage};
use crate::course::{Block, Drive, Kind, MobKind, Skin, Who, CHANNELS, COURSES};
use crate::math::{add, Aabb, V3};
use crate::three::{self, Three};
use crate::world::{mob_size, Ground, Input as Keys, Mood, BOSS_TALL, LEASH, PLATE, STUN_MS, TALL};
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
    // Nor by stepping off its edge and jumping before the fall, from
    // either side and with every delay there is (review 0043:4).
    for side in [-1.0f32, 1.0] {
        for delay in 0..7 {
            let mut stage = Direct::on(14);
            put(&mut stage, 0, [side * 1.2, 0.0, 7.0]);
            let mut far = 0.0f32;
            for _ in 0..600 {
                let d = stage.0.dogs[0];
                let off = !d.grounded() && d.vel[1] <= 0.0 && d.air_ms >= 16 * delay;
                let keys = Keys {
                    // Out over the edge on the belt, back over it in
                    // the air.
                    x: if d.grounded() && d.pos[2] > 8.3 {
                        side
                    } else if d.grounded() {
                        0.0
                    } else {
                        -side
                    },
                    z: 1.0,
                    hold: true,
                };
                stage.frame([keys, Keys::default()], [off && d.air_ms <= 96, false]);
                far = far.max(stage.0.dogs[0].pos[2]);
            }
            assert!(far < 13.0, "off the edge ({side}, {delay}) it got to {far}");
        }
    }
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
        moods.get(..5),
        Some(
            &[
                Mood::Aim,
                Mood::Charge,
                Mood::Dazed,
                Mood::Return,
                Mood::Wait
            ][..]
        ),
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
    assert_eq!(
        stage.0.boss.unwrap().mood,
        Mood::Stunned,
        "it woke before its time"
    );
    stand(&mut stage, 30);
    let b = stage.0.boss.unwrap();
    assert_eq!(
        (b.mood, b.hits, b.broken),
        (Mood::Return, 0, [false; 2]),
        "it wakes, goes home, and nothing is hit or broken"
    );

    // The second button is Lakrits's: Kex on it does nothing.
    let mut stage = Direct::on(15);
    stage.0.daze_boss(1, home);
    put(&mut stage, 0, [home[0], BOSS_TALL + 0.3, home[2]]);
    stand(&mut stage, 60);
    assert_eq!(stage.0.dogs[0].ground, Ground::Boss, "Kex stands on it");
    assert_eq!(
        stage.0.hits(),
        1,
        "the second button is Lakrits's: Kex on it is no hit"
    );
    put(&mut stage, 0, [9.0, 0.3, 46.0]);
    put(&mut stage, 1, [home[0], BOSS_TALL + 0.3, home[2]]);
    stand(&mut stage, 30);
    let b = stage.0.boss.unwrap();
    assert_eq!(
        (b.hits, b.mood),
        (2, Mood::Hit),
        "Lakrits on it is the second hit"
    );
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

/// A hat is on the ones the lines at the bottom say, on every course:
/// it decides who goes first.
#[test]
fn the_hats_are_whose_the_lines_say() {
    let (k, l) = (Some(Who::Kex), Some(Who::Lakrits));
    let hats: [(u8, &[Option<Who>]); 10] = [
        (6, &[None, None, l, k, None, None]),
        (7, &[None, None, None, None, l]),
        (8, &[None, l, None, None]),
        (9, &[l, k]),
        (10, &[l, k, None, None]),
        (11, &[None, None, None, None]),
        (12, &[None, None, None, l, k]),
        (13, &[None]),
        (14, &[k]),
        (15, &[None, None]),
    ];
    for (number, want) in hats {
        let got: std::vec::Vec<Option<Who>> =
            Course::build(number).mobs.iter().map(|m| m.only).collect();
        assert_eq!(got, want, "course {number}");
    }
    for number in 1..=5 {
        assert!(Course::build(number).mobs.is_empty(), "course {number}");
    }
}

/// What is to be done by two is not done by one, where a review found a
/// way (0043): the forest's clearings are further apart than a dog
/// jumps, and the station's wagons are not jumped: they are passed only
/// while their signal is held, and close on the one who stays between
/// them. (The snowman: `the_tall_are_not_got_past_alone`.)
#[test]
fn where_one_got_through_alone() {
    // The forest: from Kex's clearing towards the other, every jump
    // from a unit before its edge to as far past it as a jump is still
    // made.
    let course = Course::build(10);
    let edge = course
        .blocks
        .iter()
        .map(|b| b.at)
        .find(|at| at.min[0] < -5.5 && at.max[0] > -5.5 && at.min[2] < 20.0 && at.max[2] > 20.0)
        .unwrap()
        .max[0];
    for row in 0..9 {
        // Along the whole clearing, its far end too.
        let z = 17.4 + 1.025 * row as f32;
        for n in 0..80 {
            let mut stage = Direct::on(10);
            put(&mut stage, 0, [edge - 2.0, 0.0, z]);
            let from = edge - 1.0 + 0.02 * n as f32;
            let (mut jumped, mut over) = (false, false);
            for _ in 0..150 {
                let d = stage.0.dogs[0];
                let now = !jumped && d.pos[0] >= from;
                jumped |= now;
                let keys = Keys {
                    x: if stage.0.falls == 0 { 1.0 } else { 0.0 },
                    z: 0.0,
                    hold: true,
                };
                stage.frame([keys, Keys::default()], [now, false]);
                over |= stage.0.falls == 0 && stage.0.dogs[0].grounded() && d.pos[0] > 0.0;
            }
            assert!(
                !over && stage.0.falls == 1,
                "over the brook between the clearings at z {z}, from {from}"
            );
        }
    }

    // The station: at the wagons, every jump; then with the signal.
    let course = Course::build(13);
    let wagons: std::vec::Vec<usize> = (0..course.movers.len())
        .filter(|&i| course.movers[i].kind == Kind::Wagon)
        .collect();
    assert_eq!(wagons.len(), 4);
    for n in 0..60 {
        for x in [-8.6, -4.0, 0.0, 4.0, 8.6] {
            let mut stage = Direct::on(13);
            put(&mut stage, 0, [x, 0.0, 10.5]);
            put(&mut stage, 1, [1.5, 0.0, 11.0]);
            run_and_jump(&mut stage, 0, 10.6 + 0.06 * n as f32, 120);
            assert!(
                stage.0.dogs[0].pos[2] < 17.0,
                "over the wagons at x {x}, jumping from {n}"
            );
        }
    }
    // Nor is there a way round their ends, along the platform's edge.
    for side in [-1.0f32, 1.0] {
        for n in 0..=100 {
            let mut stage = Direct::on(13);
            put(&mut stage, 0, [side * (8.9 + 0.005 * n as f32), 0.0, 12.0]);
            put(&mut stage, 1, [1.5, 0.0, 11.0]);
            run_and_jump(&mut stage, 0, 99.0, 120);
            assert!(
                stage.0.dogs[0].pos[2] < 17.0,
                "round the wagons' end at {side}, {n}"
            );
        }
    }
    // Nor does the one who held the signal get through before they
    // have closed: from the button's nearest corner, on every heading.
    let near = course.plates[0].at;
    for n in 0..=40 {
        for turn in [13.0, 14.0, 15.0, 99.0] {
            let mut stage = Direct::on(13);
            put(
                &mut stage,
                0,
                [near[0] + PLATE - 0.01, 0.0, near[2] + PLATE - 0.01],
            );
            put(&mut stage, 1, [1.5, 0.0, 11.0]);
            stand(&mut stage, 80);
            assert_eq!(stage.0.movers[wagons[0]].t, 1.0);
            for _ in 0..120 {
                let d = stage.0.dogs[0];
                let keys = Keys {
                    x: if d.pos[0] < -0.05 && d.pos[2] < turn {
                        0.05 * n as f32
                    } else {
                        0.0
                    },
                    z: 1.0,
                    hold: true,
                };
                stage.frame([keys, Keys::default()], [false; 2]);
            }
            assert!(
                stage.0.dogs[0].pos[2] < 17.0,
                "alone through the wagons on heading {n}, straight from {turn}"
            );
        }
    }
    let mut stage = Direct::on(13);
    put(&mut stage, 0, near);
    put(&mut stage, 1, [0.6, 0.0, 12.6]);
    stand(&mut stage, 80);
    assert_eq!(stage.0.movers[wagons[0]].t, 1.0);
    bot::play(&mut stage, &[Do::Go(1, 0.6, 15.5)]).unwrap();
    // The signal is let go with Lakrits between them.
    put(&mut stage, 0, [near[0], 0.0, 10.6]);
    stand(&mut stage, 120);
    assert_eq!(stage.0.falls, 1, "the wagons close on the one between them");
    assert_eq!(stage.0.movers[wagons[0]].t, 0.0);
    // The last ones stay apart a moment after their signal.
    let mut stage = Direct::on(13);
    stage.0.mobs[0].alive = false;
    put(&mut stage, 0, [-3.0, 0.0, 27.2]);
    put(&mut stage, 1, [3.0, 0.0, 27.2]);
    stand(&mut stage, 60);
    put(&mut stage, 0, [-3.0, 0.0, 25.0]);
    stand(&mut stage, 150);
    assert_eq!(
        stage.0.movers[wagons[2]].t, 1.0,
        "the last wagons are to stand apart 2.4 s after their button"
    );
    stand(&mut stage, 80);
    assert!(
        stage.0.movers[wagons[2]].t < 1.0,
        "the last wagons still stand apart 3.7 s after their button"
    );
}

/// The boss, what the fight rests on. A barrier stops it only when it
/// was up before the run began; a barrier that is up is not stood on;
/// one that has stopped it and brought a hit is broken; its button is
/// pressed only while it is dazed, the third by Kex, whoever else stands
/// there; it is not to be touched on its way home; it leaves alone the
/// one on the ledge; and its power is cut only after two hits, for
/// twelve seconds after the buttons are let go.
#[test]
fn the_boss_and_its_barriers() {
    let course = Course::build(15);
    let def = course.boss.unwrap();
    let home = def.home;
    let trap = usize::from(def.traps[0]);
    let yellow = course.plates[0].at;
    for k in def.traps {
        let m = &course.movers[usize::from(k)];
        assert_eq!(m.kind, Kind::Barrier);
        // Higher than a dog gets up on alone (1.72 and a step of 0.3).
        assert!(
            m.size[1] >= 2.2,
            "a barrier {} high is not too high to climb",
            m.size[1]
        );
    }
    let moods = |stage: &mut Direct, frames: u32| {
        let mut seen = std::vec::Vec::new();
        for _ in 0..frames {
            stage.frame([Keys::default(); 2], [false; 2]);
            let mood = stage.0.boss.unwrap().mood;
            if seen.last() != Some(&mood) {
                seen.push(mood);
            }
        }
        seen
    };

    // The barrier comes up only once it runs: it runs on.
    let mut stage = Direct::on(15);
    put(&mut stage, 0, [-4.6, 0.0, 34.2]);
    put(&mut stage, 1, [yellow[0], 0.3, yellow[2] + 3.0]);
    while stage.0.boss.unwrap().mood != Mood::Charge {
        stage.frame([Keys::default(); 2], [false; 2]);
    }
    put(&mut stage, 1, yellow);
    let seen = moods(&mut stage, 200);
    assert!(
        !seen.contains(&Mood::Stunned),
        "stopped by a barrier that came up after it began to run, or by a wall: {seen:?}"
    );
    // Half up when the run begins: it runs on.
    let mut stage = Direct::on(15);
    put(&mut stage, 0, [-4.6, 0.0, 34.2]);
    put(&mut stage, 1, [yellow[0], 0.3, yellow[2] + 3.0]);
    loop {
        stage.frame([Keys::default(); 2], [false; 2]);
        let b = stage.0.boss.unwrap();
        if b.mood == Mood::Aim && b.ms >= 1_500 - 200 {
            break;
        }
    }
    put(&mut stage, 1, yellow);
    let seen = moods(&mut stage, 200);
    assert!(
        seen.contains(&Mood::Charge) && !seen.contains(&Mood::Stunned),
        "stopped by a barrier that was half up when it began to run: {seen:?}"
    );
    // Up before: it stops there, dazed.
    let mut stage = Direct::on(15);
    put(&mut stage, 1, yellow);
    stand(&mut stage, 40);
    put(&mut stage, 0, [-4.6, 0.0, 34.2]);
    let seen = moods(&mut stage, 200);
    assert_eq!(
        seen,
        [Mood::Aim, Mood::Charge, Mood::Stunned],
        "a barrier that was up before it ran is to stop it"
    );
    assert_eq!(stage.0.falls, 0, "nobody was touched");
    // Dazed for nine seconds.
    let dazed = stage.0.boss.unwrap().ms;
    stand(&mut stage, (8_500 - dazed) as u32 / 16);
    assert_eq!(
        stage.0.boss.unwrap().mood,
        Mood::Stunned,
        "it is to be dazed still, 8.5 s after it ran into the barrier"
    );
    stand(&mut stage, 1_000 / 16);
    assert_ne!(
        stage.0.boss.unwrap().mood,
        Mood::Stunned,
        "it is to be awake, 9.5 s after it ran into the barrier"
    );
    // And the next run is its own: the barrier that was up for the last
    // one and comes up only during this one does not stop it.
    put(&mut stage, 1, [yellow[0], 0.3, yellow[2] + 3.0]);
    let mut frames = 0;
    while stage.0.boss.unwrap().mood != Mood::Charge {
        stage.frame([Keys::default(); 2], [false; 2]);
        frames += 1;
        assert!(frames < 2_000, "it does not run again");
    }
    put(&mut stage, 1, yellow);
    let seen = moods(&mut stage, 200);
    assert!(
        !seen.contains(&Mood::Stunned),
        "stopped by a barrier that was up for the run before: {seen:?}"
    );

    // On the barrier's place when it comes up, and down onto it when it
    // is up: back to the balcony.
    for from_above in [false, true] {
        let mut stage = Direct::on(15);
        let top = [-4.0, if from_above { 4.0 } else { 0.0 }, 38.0];
        if from_above {
            put(&mut stage, 1, yellow);
            stand(&mut stage, 40);
        }
        put(&mut stage, 0, top);
        // Dazed where it is, so that it does not come for the one on
        // its floor.
        stage.0.daze_boss(0, home);
        put(&mut stage, 1, yellow);
        let mut lifted = 0.0f32;
        for _ in 0..90 {
            stage.frame([Keys::default(); 2], [false; 2]);
            if stage.0.falls == 0 && !from_above {
                lifted = lifted.max(stage.0.dogs[0].pos[1]);
            }
        }
        assert_eq!(stage.0.falls, 1, "stood on a barrier that is up");
        assert_eq!(stage.0.hits(), 0, "a hit from a barrier");
        // Nor is it a lift: the one on its place is not taken up first.
        assert!(lifted < 0.3, "the barrier lifted a dog to {lifted}");
    }

    // The fight to its first hit: that barrier is broken and stays down.
    let mut stage = Direct::on(15);
    let way = bot::way(15);
    let first = way.iter().position(|d| *d == Do::Boss(Mood::Hit)).unwrap();
    bot::play(&mut stage, &way[..=first]).unwrap();
    assert_eq!(
        stage.0.boss.unwrap().broken,
        [true, false],
        "the barrier that brought the hit is broken, the other is not"
    );
    put(&mut stage, 0, yellow);
    put(&mut stage, 1, [yellow[0], 0.3, yellow[2] - 4.0]);
    stand(&mut stage, 60);
    assert_eq!(stage.0.movers[trap].t, 0.0, "a broken barrier came up");

    // Its button counts only while it is dazed.
    for mood in [Mood::Wait, Mood::Dazed, Mood::Return] {
        let mut stage = Direct::on(15);
        stage.0.boss_in(mood, [0.0, 0.0, 42.0]);
        put(&mut stage, 0, [0.0, BOSS_TALL + 0.2, 42.0]);
        stand(&mut stage, 40);
        assert_eq!(stage.0.hits(), 0, "{mood:?}");
        assert_eq!(stage.0.falls, 1, "{mood:?}: it is not to be touched");
    }
    // Beside it: dazed it harms nobody, on its way home it does.
    for (mood, falls) in [(Mood::Stunned, 0), (Mood::Return, 1)] {
        let mut stage = Direct::on(15);
        stage.0.daze_boss(0, [0.0, 0.0, 40.0]);
        stage.0.boss_in(mood, [0.0, 0.0, 40.0]);
        put(&mut stage, 0, [1.3 + 0.36, 0.0, 39.0]);
        stand(&mut stage, 12);
        assert_eq!(stage.0.falls, falls, "{mood:?}");
    }

    // The second is Lakrits's, and Kex beside Lakrits on it is no
    // hindrance.
    let mut stage = Direct::on(15);
    stage.0.daze_boss(1, home);
    put(&mut stage, 0, [home[0] - 0.5, BOSS_TALL + 0.2, home[2]]);
    stand(&mut stage, 40);
    assert_eq!(
        (stage.0.hits(), stage.0.dogs[0].ground),
        (1, Ground::Boss),
        "the second button is Lakrits's: Kex on it is no hit"
    );
    put(&mut stage, 1, [home[0] + 0.5, BOSS_TALL + 0.2, home[2]]);
    stand(&mut stage, 40);
    assert_eq!(
        stage.0.hits(),
        2,
        "Lakrits beside Kex on it is the second hit"
    );
    // The third is Kex's, and Lakrits beside Kex on it is no hindrance.
    let mut stage = Direct::on(15);
    stage.0.daze_boss(2, home);
    put(&mut stage, 1, [home[0] - 0.5, BOSS_TALL + 0.2, home[2]]);
    stand(&mut stage, 40);
    assert_eq!(
        (stage.0.hits(), stage.0.dogs[1].ground),
        (2, Ground::Boss),
        "the third button is Kex's: Lakrits on it is no hit"
    );
    put(&mut stage, 0, [home[0] + 0.5, BOSS_TALL + 0.2, home[2]]);
    stand(&mut stage, 40);
    assert_eq!(
        stage.0.boss.unwrap().mood,
        Mood::Done,
        "Kex beside Lakrits on it is the third hit"
    );

    // The one on the ledge it leaves alone.
    let mut stage = Direct::on(15);
    put(&mut stage, 0, [def.yard.min[0] - 1.5, 0.3, 40.0]);
    put(&mut stage, 1, [def.yard.max[0] + 1.5, 0.3, 40.0]);
    assert_eq!(
        moods(&mut stage, 300),
        [Mood::Wait],
        "it went for one on the ledge"
    );

    // The pink buttons before two hits: nothing. After: its power is
    // gone while they are held and twelve seconds more.
    let pink: std::vec::Vec<V3> = course
        .plates
        .iter()
        .filter(|p| p.channel == def.cut)
        .map(|p| p.at)
        .collect();
    assert_eq!(pink.len(), 2, "pink buttons");
    for hits in 0..3u8 {
        let mut stage = Direct::on(15);
        stage.0.daze_boss(hits, home);
        stand(&mut stage, STUN_MS as u32 / 16 + 30);
        assert_eq!(
            stage.0.boss.unwrap().mood,
            Mood::Wait,
            "awake again at home"
        );
        put(&mut stage, 0, pink[0]);
        put(&mut stage, 1, pink[1]);
        stand(&mut stage, 60);
        let cut = stage.0.boss.unwrap().mood == Mood::Stunned;
        assert_eq!(
            cut,
            hits == 2,
            "the pink buttons cut its power after {hits} hits"
        );
        if cut {
            put(&mut stage, 0, add(pink[0], [0.0, 0.0, -3.0]));
            put(&mut stage, 1, add(pink[1], [0.0, 0.0, -3.0]));
            stand(&mut stage, 11_500 / 16);
            assert_eq!(
                stage.0.boss.unwrap().mood,
                Mood::Stunned,
                "its power is to be gone still, 11.5 s after the pink buttons"
            );
            stand(&mut stage, 1_500 / 16);
            assert_ne!(
                stage.0.boss.unwrap().mood,
                Mood::Stunned,
                "its power is to be back, 13 s after the pink buttons"
            );
        }
    }
}

/// A button that one in a hat sleeps on is not pressed by the other dog,
/// wherever on it that dog is put and from whichever side it walks in:
/// it is as wide as the button, with what a dog is wide.
#[test]
fn a_button_slept_on_is_not_stood_on_beside_the_sleeper() {
    let mut buttons = 0;
    for number in 1..=COURSES {
        let course = Course::build(number);
        for (k, m) in course.mobs.iter().enumerate() {
            let Some(plate) = course.plates.iter().find(|p| p.at == m.a) else {
                continue;
            };
            let (Some(only), true) = (m.only, m.a == m.b) else {
                continue;
            };
            buttons += 1;
            let other = usize::from(only == Who::Kex);
            let channel = usize::from(plate.channel);
            let pressed = |stage: &mut Direct, keys: Keys, frames: u32| {
                let mut on = false;
                for _ in 0..frames {
                    let mut both = [Keys::default(); 2];
                    both[other] = keys;
                    stage.frame(both, [false; 2]);
                    on |= stage.0.chan[channel].on;
                }
                on
            };
            for i in 0..=32 {
                for j in 0..=32 {
                    let (dx, dz) = (0.05 * (i - 16) as f32, 0.05 * (j - 16) as f32);
                    let mut stage = Direct::on(number);
                    put(&mut stage, other, add(plate.at, [dx, 0.0, dz]));
                    put(&mut stage, 1 - other, add(plate.at, [0.0, 0.0, -6.0]));
                    assert!(
                        !pressed(&mut stage, Keys::default(), 6) && stage.0.mobs[k].alive,
                        "course {number}: beside the sleeper at {dx}, {dz}"
                    );
                }
            }
            for (x, z) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                for n in 0..12 {
                    let mut stage = Direct::on(number);
                    let from = 1.6 + 0.004 * n as f32;
                    put(
                        &mut stage,
                        other,
                        add(plate.at, [-from * x, 0.0, -from * z]),
                    );
                    put(&mut stage, 1 - other, add(plate.at, [0.0, 0.0, -6.0]));
                    let keys = Keys { x, z, hold: false };
                    assert!(
                        !pressed(&mut stage, keys, 60),
                        "course {number}: walked in on the sleeper from {x}, {z}"
                    );
                }
            }
        }
    }
    assert_eq!(buttons, 7, "buttons that are slept on");
}

/// The tall stand in a gate, and a dog alone does not get past one: not
/// walking at it from any place across the ground before it, not
/// jumping, and not by a jump out round the gate's outside and in again
/// (the farm's scarecrow, the mine's troll from the mouth of its passage,
/// and the bay's snowman, which a review walked past: 0043).
#[test]
fn the_tall_are_not_got_past_alone() {
    #[derive(Clone, Copy, Debug)]
    enum How {
        Walk,
        Hop,
        /// A jump at this far before it, out to this side for this many
        /// frames, and in again.
        Round(f32, f32, u32),
    }
    let mut ways = std::vec![How::Walk, How::Hop];
    for before in [3.4, 2.9, 2.4, 2.0, 1.6, 1.2] {
        for side in [-1.0, 1.0] {
            for out in [2, 5, 8, 11, 14, 18] {
                ways.push(How::Round(before, side, out));
            }
        }
    }
    // The course, how far before it a dog starts, how far to each side,
    // and where the other waits.
    let gates: [(u8, f32, f32, f32, V3); 3] = [
        (8, 4.5, 9.4, 0.1, [0.0, 0.0, 30.5]),
        (11, 1.9, 0.86, 0.043, [-4.0, 6.5, 41.0]),
        (12, 3.5, 1.6, 0.05, [0.0, 0.0, 28.0]),
    ];
    for (number, before, wide, step, friend) in gates {
        let course = Course::build(number);
        let k = course
            .mobs
            .iter()
            .position(|m| m.kind == MobKind::Tall)
            .unwrap();
        let at = course.mobs[k].a;
        // The gate: on each side a block within less than a dog of it,
        // higher than a dog gets up alone, and 4 long or more, so that
        // the way round it is longer than a jump.
        for side in [-1.0f32, 1.0] {
            let beside = course.blocks.iter().map(|b| b.at).find(|b| {
                let gap = if side > 0.0 {
                    b.min[0] - (at[0] + 0.6)
                } else {
                    (at[0] - 0.6) - b.max[0]
                };
                (0.0..0.68).contains(&gap)
                    && b.min[2] < at[2]
                    && b.max[2] > at[2]
                    && b.max[1] >= at[1] + 2.3
            });
            assert!(
                beside.is_some_and(|b| b.max[2] - b.min[2] >= 4.0),
                "course {number}: the gate on side {side} is {:?}",
                beside
            );
        }
        let (mut starts, mut stood) = (0, 0);
        let mut x = -wide;
        while x <= wide {
            starts += 1;
            for &how in &ways {
                let mut stage = Direct::on(number);
                put(&mut stage, 0, [at[0] + x, at[1], at[2] - before]);
                put(&mut stage, 1, friend);
                let (mut jumped, mut air, mut past) = (false, 0u32, false);
                for f in 0..150 {
                    let d = stage.0.dogs[0];
                    stood += u32::from(f == 1 && d.grounded() && matches!(how, How::Walk));
                    let (mut keys, mut jump) = (
                        Keys {
                            x: 0.0,
                            z: 1.0,
                            hold: true,
                        },
                        false,
                    );
                    match how {
                        How::Walk => {}
                        How::Hop => jump = f % 3 == 0 && d.grounded(),
                        How::Round(from, side, out) => {
                            jump = !jumped && d.grounded() && d.pos[2] >= at[2] - from;
                            if jumped && !d.grounded() {
                                keys.x = if air < out { side } else { -side };
                                air += 1;
                            }
                            jumped |= jump;
                        }
                    }
                    stage.frame([keys, Keys::default()], [jump, false]);
                    let d = stage.0.dogs[0];
                    past |= d.grounded() && d.pos[2] > at[2] + 1.5;
                }
                assert!(
                    !past && stage.0.mobs[k].alive,
                    "course {number}: past it alone from x {x}, {how:?}"
                );
            }
            x += step;
        }
        // The sweep is of places a dog stands on.
        assert!(
            starts >= 40 && stood * 10 >= starts * 9,
            "course {number}: {stood} of {starts}"
        );
    }
}

/// A wall that stands at the ground's edge is not hung on: a dog that
/// jumps out past the end of the farm's hay and presses in against its
/// outside falls, and does not go along it. (A step up of 0.3 is taken
/// when the dog comes to stand on the step, not when a wall on the step
/// pushes it off again.)
#[test]
fn a_wall_at_the_grounds_edge_is_not_hung_on() {
    let course = Course::build(8);
    let hay = course
        .blocks
        .iter()
        .find(|b| b.skin == Skin::Hay)
        .unwrap()
        .at;
    // The hay stands on the ground's very edge.
    assert!(course
        .blocks
        .iter()
        .any(|b| b.at.min[0] == hay.min[0] && b.at.max[1] == hay.min[1]));
    let mut fell = 0;
    for out in 0..12 {
        let mut stage = Direct::on(8);
        put(
            &mut stage,
            0,
            [hay.min[0] - 0.3, hay.min[1], hay.min[2] - 1.5],
        );
        put(&mut stage, 1, [0.0, 0.0, hay.min[2] - 3.5]);
        let (mut jumped, mut air, mut far) = (false, 0u32, 0.0f32);
        for _ in 0..150 {
            let d = stage.0.dogs[0];
            let jump = !jumped && d.grounded() && d.pos[2] >= hay.min[2] - 0.5;
            let mut keys = Keys {
                x: 0.0,
                z: 1.0,
                hold: true,
            };
            if jumped && !d.grounded() {
                keys.x = if air < out { -1.0 } else { 1.0 };
                air += 1;
            }
            jumped |= jump;
            stage.frame([keys, Keys::default()], [jump, false]);
            if stage.0.falls == 0 {
                far = far.max(stage.0.dogs[0].pos[2]);
            }
        }
        assert!(
            far < hay.max[2],
            "out for {out} frames: along the hay to {far}"
        );
        fell += stage.0.falls;
    }
    // The one who did not turn out far enough is stopped by the hay's
    // end; the others have been outside it, and fell.
    assert!(fell >= 6, "{fell} fell");
}

/// Nor is the belt got up along its side edge without a jump: off the
/// edge and on again before the fall is more than a step up, with keys
/// that change every frame (the second review of 0043 got over so, 32
/// times off and on). What leaves a belt that runs takes its speed
/// along, jumped or not.
#[test]
fn a_belt_is_not_got_up_along_its_edge() {
    for vt in [0.2f32, 0.4, 0.6, 0.8, 1.0, 1.2, 1.5, 2.0] {
        for vin in [0.0f32, 0.3, 0.6, 1.0, 9.0] {
            for edge in [2.34f32, 2.30, 2.25] {
                let mut stage = Direct::on(14);
                put(&mut stage, 0, [1.2, 0.0, 7.0]);
                let mut first_jump = false;
                let mut far = 0.0f32;
                for _ in 0..1200 {
                    let d = stage.0.dogs[0];
                    if stage.0.falls > 0 {
                        break;
                    }
                    assert!(!stage.0.pressed.iter().any(|p| *p), "a button is held");
                    let out = d.vel[0];
                    let mut keys = Keys {
                        x: 0.0,
                        z: 1.0,
                        hold: true,
                    };
                    let mut jump = false;
                    if !first_jump {
                        keys.x = if 2.2 - d.pos[0] > 0.1 { 1.0 } else { 0.0 };
                        if d.grounded() && d.pos[2] >= 8.25 {
                            jump = true;
                            first_jump = true;
                        }
                    } else if d.grounded() {
                        let near = edge - d.pos[0] <= 0.1;
                        keys.x = if out < if near { vt } else { 2.0 } {
                            1.0
                        } else {
                            0.0
                        };
                    } else {
                        keys.x = if -out < vin { -1.0 } else { 0.0 };
                    }
                    stage.frame([keys, Keys::default()], [jump, false]);
                    let d = stage.0.dogs[0];
                    if stage.0.falls == 0 && d.grounded() {
                        far = far.max(d.pos[2]);
                    }
                }
                assert!(
                    far < 13.0,
                    "along the belt's edge to {far} (out below {vt}, in below {vin}, edge {edge})"
                );
            }
        }
    }
}

/// Nor are the station's wagons got round by a jump out past their end
/// and in again: they reach further past the platform's edge than a
/// jump goes out and back (the second review of 0043 got round them
/// when they ended at the edge, and nearly when they reached 0.6 past).
#[test]
fn the_wagons_are_not_jumped_round() {
    let course = Course::build(13);
    let wagon = course
        .movers
        .iter()
        .filter(|m| m.kind == Kind::Wagon)
        .map(|m| Aabb {
            min: m.a,
            max: add(m.a, m.size),
        })
        .find(|at| at.max[0] > 5.0)
        .unwrap();
    let (edge, near) = (9.0, wagon.min[2]);
    assert!(
        wagon.max[0] >= edge + 2.0,
        "the wagons end {} past the platform's edge",
        wagon.max[0] - edge
    );
    for zi in 0..15 {
        // From as near the wagon as a dog stands, and further back.
        let from = near - 0.36 - 0.12 * zi as f32;
        for x0 in [edge - 0.4, edge, edge + 0.3] {
            for late in 0..=5u32 {
                for out in 0..=5u32 {
                    for along in (0..=36u32).step_by(6) {
                        let mut stage = Direct::on(13);
                        put(&mut stage, 0, [x0, 0.0, from]);
                        put(&mut stage, 1, [1.5, 0.0, 11.0]);
                        let (mut jumped, mut off, mut air) = (false, 0u32, 0u32);
                        let mut far = 0.0f32;
                        for f in 0..110 {
                            let d = stage.0.dogs[0];
                            if stage.0.falls > 0 {
                                break;
                            }
                            let mut keys = Keys {
                                x: 1.0,
                                z: 1.0,
                                hold: true,
                            };
                            let mut jump = false;
                            if f < 2 {
                                keys = Keys::default();
                            } else if !jumped {
                                // Off the edge, and the jump this late
                                // after it.
                                if !d.grounded() {
                                    jump = off >= late;
                                    jumped = jump;
                                    off += 1;
                                }
                            } else {
                                keys.x = if air < out {
                                    1.0
                                } else if air < out + along {
                                    0.0
                                } else {
                                    -1.0
                                };
                                air += 1;
                            }
                            stage.frame([keys, Keys::default()], [jump, false]);
                            let d = stage.0.dogs[0];
                            if stage.0.falls == 0 && d.grounded() {
                                far = far.max(d.pos[2]);
                            }
                        }
                        assert!(
                            far < wagon.max[2],
                            "round the wagons' end to {far}: from {x0}, {from}, the jump {late} late, out {out}, along {along}"
                        );
                    }
                }
            }
        }
    }
}

/// A step up is undone on every side: on a bare block with a wall on
/// each of its edges, a dog put outside any wall and pressing in falls.
/// And a step of 0.3 with room to stand on is still walked up, along
/// either axis.
#[test]
fn a_step_up_is_the_same_on_every_side() {
    let block = |x: (f32, f32), z: (f32, f32), y: (f32, f32)| Block {
        at: Aabb {
            min: [x.0, y.0, z.0],
            max: [x.1, y.1, z.1],
        },
        skin: Skin::Stone,
    };
    let walled = std::vec![
        block((-3.0, 3.0), (-3.0, 3.0), (-1.0, 0.0)),
        block((2.0, 3.0), (-3.0, 3.0), (0.0, 3.0)),
        block((-3.0, -2.0), (-3.0, 3.0), (0.0, 3.0)),
        block((-3.0, 3.0), (2.0, 3.0), (0.0, 3.0)),
        block((-3.0, 3.0), (-3.0, -2.0), (0.0, 3.0)),
    ];
    for (x, z) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        for along in [0.0f32, 1.0, -1.0] {
            let course = Course::bare(walled.clone(), [0.0, 0.0, 0.0]);
            let mut stage = Direct(World::new(Rc::new(course)));
            // Outside the wall on that side, a little above the ground's
            // top, pressing in and along.
            put(&mut stage, 0, [3.4 * x + 0.5 * z, 0.2, 3.4 * z + 0.5 * x]);
            let keys = Keys {
                x: -x + along * z,
                z: -z + along * x,
                hold: true,
            };
            let mut low = 0.0f32;
            for _ in 0..60 {
                stage.frame([keys, Keys::default()], [false; 2]);
                if stage.0.falls == 0 {
                    low = low.min(stage.0.dogs[0].pos[1]);
                }
            }
            assert!(
                stage.0.falls == 1 && low < -1.0,
                "hung outside the wall on side {x}, {z} (along {along}): {low}"
            );
        }
    }
    for (x, z) in [(1.0f32, 0.0f32), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        for (room, up) in [(0.5f32, true), (0.0, false)] {
            // A floor, a step of 0.3 beside it, and a wall `room` in
            // on the step.
            let span = |from: f32, to: f32, side: f32| {
                if side > 0.0 {
                    (from, to)
                } else if side < 0.0 {
                    (-to, -from)
                } else {
                    (-3.0, 3.0)
                }
            };
            let blocks = std::vec![
                block((-9.0, 9.0), (-9.0, 9.0), (-1.0, 0.0)),
                block(span(3.0, 9.0, x), span(3.0, 9.0, z), (0.0, 0.3)),
                block(
                    span(3.0 + room, 9.0, x),
                    span(3.0 + room, 9.0, z),
                    (0.3, 3.0)
                ),
            ];
            let course = Course::bare(blocks, [0.0, 0.0, 0.0]);
            let mut stage = Direct(World::new(Rc::new(course)));
            put(&mut stage, 0, [0.0, 0.0, 0.0]);
            let keys = Keys { x, z, hold: true };
            for _ in 0..80 {
                stage.frame([keys, Keys::default()], [false; 2]);
            }
            let d = stage.0.dogs[0];
            assert_eq!(
                d.grounded() && d.pos[1] == 0.3,
                up,
                "a step of 0.3 with {room} to stand on, towards {x}, {z}: {:?}",
                d.pos
            );
        }
    }
}

/// Where a hat decides who goes first, the line at the bottom says so
/// before anyone has gone: at the last place before the crossing it
/// names the dog whose hat waits on the far side (the beach's raft, the
/// farm's bridge, the factory's belt).
#[test]
fn the_lines_say_who_goes_first() {
    for (number, before) in [(7u8, 48.0f32), (8, 11.5), (14, 7.0)] {
        let course = Course::build(number);
        let who = course
            .mobs
            .iter()
            .filter(|m| m.a[2].min(m.b[2]) > before)
            .find_map(|m| m.only)
            .unwrap_or_else(|| panic!("course {number}: nobody in a hat beyond {before}"));
        let (name, other) = match who {
            Who::Kex => ("Kex", "Lakrits"),
            Who::Lakrits => ("Lakrits", "Kex"),
        };
        let line = course.hint_at(before).unwrap_or("");
        // The last "först" of the line is the one about the dogs.
        let first = line.rfind("först").map(|at| &line[..at]);
        assert!(
            first.is_some_and(|text| text.rfind(name) > text.rfind(other)),
            "course {number}: the one in the hat is {name}'s, and the line says: {line}"
        );
    }
}
