//! The page's picture of its room held against the room itself: the
//! rules run here, and the client talks to them through the bytes of
//! the wire, late and out of step as a network is.

use crate::client::{walk_wanting, Client};
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::wire;
use arena_rules::{trig, want_of, weapons, Input, Phase, State, FREEZE};

/// Turn the player to look along the yard where it begins: of sixteen
/// ways, the one it runs furthest along in three seconds, so that the
/// trials that walk do it where nothing is in the way. (North, yaw 0,
/// until Arena 19: the first maps' yards were open that way; on
/// Kanalen's a wall stands two metres north of where they begin.)
fn along_the_yard(c: &mut Client) -> u16 {
    let me = usize::from(c.you).min(arena_rules::SLOTS - 1);
    let b = c.body(me, c.world.now);
    let g = c.map().ground();
    let far = |yaw: u16| {
        let w = want_of(weapons::PISTOL, (yaw >> 8) as u8, true, false, false, false);
        let e = g.walk(b, &w, 3_000);
        let (dx, dy) = (i64::from(e.p.0 - b.p.0), i64::from(e.p.1 - b.p.1));
        dx * dx + dy * dy
    };
    let yaw = (0..16u16)
        .map(|k| k * 4_096)
        .max_by_key(|&y| far(y))
        .unwrap();
    c.turn(f64::from(yaw) - c.yaw, 0.0);
    yaw
}

/// `metres` ahead of `at` the way `yaw` looks.
fn ahead(at: arena_rules::geo::P, yaw: u16, metres: i32) -> arena_rules::geo::P {
    let (x, y) = trig::flat(yaw);
    (
        at.0 + (i64::from(x) * i64::from(metres * M) / i64::from(trig::ONE)) as i32,
        at.1 + (i64::from(y) * i64::from(metres * M) / i64::from(trig::ONE)) as i32,
    )
}

/// The map a room opened with `seed` plays the trials on: Kanalen, the
/// map of the game of two teams since Arena 19. (The one the seed opened
/// a room on when there were three maps before: Hamnen, Kvarteret or
/// Ruinen.)
fn first_map(_seed: u64) -> u8 {
    arena_rules::maps::first_for(arena_rules::mode::OUT)
}

/// A room with the client's player in it, and a way to carry a question
/// to it and its answer back.
struct Net {
    room: State,
    slot: usize,
    /// The page's clock less the room's.
    skew: i64,
    /// One way, in ms.
    delay: i64,
}

impl Net {
    fn new(seed: u64) -> Net {
        let mut room = State::new();
        room.open(seed);
        // On the map the room opened on by this seed when there were the
        // first three maps only: the trials here were made on them.
        room.map = first_map(seed);
        let slot = room.join(b"Prov").unwrap();
        // (Of before the factions' own weapons, Arena 25.)
        room.without_factions();
        Net {
            room,
            slot,
            skew: 5_000,
            delay: 30,
        }
    }

    /// The client asks at the page's `now`; the room takes the question
    /// `delay` later and answers, and the answer comes `delay` after that.
    /// The page's clock when it came.
    fn round_trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - self.skew + self.delay;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 2 * self.delay;
        assert!(c.answer(&view[..m], now, back));
        back
    }
}

#[test]
fn the_page_learns_the_room_s_clock_and_its_player() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let back = net.round_trip(&mut c, 10_000);
    assert!(c.live);
    assert_eq!(usize::from(c.you), net.slot);
    // Half the way there and back is the room's time then.
    assert_eq!(c.room_now(back), net.room.t + net.delay);
    assert_eq!(c.world.phase, Phase::Freeze);
    assert!(c.alive());
    assert_eq!(c.weapon(), weapons::PISTOL);
}

/// The player's own figure walks, jumps and ducks at once on the page,
/// and the room, taking the same moves later, takes it the same way.
#[test]
fn the_page_walks_the_player_as_the_room_will() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    // Past the freeze.
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let start = c.my_pos(c.room_now(now));
    // Forward for a while, turning now and then, ducking for a stretch
    // and jumping twice; the page asks every 40 ms and its answers take
    // 60. On the way the figure is seen off the ground and ducked.
    let (mut flew, mut ducked) = (false, false);
    for k in 0..90 {
        now += 16;
        if k % 15 == 0 {
            c.turn(2_000.0, 0.0);
        }
        let duck = (40..60).contains(&k);
        let jump = k == 20 || k == 70;
        c.keys(now, (1, i32::from(k % 20 > 12)), false, duck, jump, false);
        c.place(now, 16.0);
        let b = c.my_body(c.room_now(now));
        flew |= b.air && b.z > M / 2;
        ducked |= b.ducked;
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    assert!(flew && ducked, "it jumped ({flew}) and ducked ({ducked})");
    c.keys(now, (0, 0), false, false, false, false);
    // Once the room has taken every move, the two agree to the unit.
    for _ in 0..4 {
        now += 40;
        now = net.round_trip(&mut c, now);
    }
    let room_now = c.room_now(now);
    net.room.advance(room_now);
    assert_eq!(c.my_body(room_now), net.room.body_at(net.slot, room_now));
    let mine = c.my_pos(room_now);
    let moved = arena_rules::geo::dist2(start, mine);
    assert!(moved > i64::from(M).pow(2), "it walked: {moved}");
}

/// Another figure in the way stops the player's own on the page as in
/// the room (Arena 9): walking at one that stands, the figure never comes
/// into it, not even before the room has answered, and once the room
/// has taken every move the two agree to the unit.
#[test]
fn the_page_walks_the_player_into_nobody() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    // Everyone else out but one, who stands two metres ahead.
    let me = net.slot;
    let other = (0..arena_rules::SLOTS).find(|&j| j != me).unwrap();
    for j in 0..arena_rules::SLOTS {
        let f = &mut net.room.fig[j];
        f.mind.think_at = i64::MAX;
        f.trigger = false;
        if j != me && j != other {
            f.alive = false;
        }
    }
    let yaw = along_the_yard(&mut c);
    let at = net.room.fig[me].pos(net.room.t);
    net.room.place(other, ahead(at, yaw, 2), 0);
    for _ in 0..3 {
        now += 40;
        now = net.round_trip(&mut c, now);
    }
    let touch = arena_rules::geo::FIGURE + arena_rules::BLOCK_HALF;
    let mut nearest = i32::MAX;
    for k in 0..90 {
        now += 16;
        c.keys(now, (1, 0), false, false, false, false);
        let room = c.room_now(now);
        let (mine, theirs) = (c.my_body(room).p, c.course_body(other, room).p);
        nearest = nearest.min((mine.0 - theirs.0).abs().max((mine.1 - theirs.1).abs()));
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    assert!(nearest >= touch - 2, "came into the other: {nearest} apart");
    assert!(nearest < touch + M / 10, "stopped short: {nearest} apart");
    c.keys(now, (0, 0), false, false, false, false);
    for _ in 0..4 {
        now += 40;
        now = net.round_trip(&mut c, now);
    }
    let room_now = c.room_now(now);
    net.room.advance(room_now);
    assert_eq!(c.my_body(room_now), net.room.body_at(me, room_now));
}

#[test]
fn shots_are_stamped_spaced_and_said_until_taken() {
    let mut net = Net::new(7);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.room_now(now) < FREEZE + 100 {
        now += 100;
        now = net.round_trip(&mut c, now);
    }
    assert_eq!(c.world.phase, Phase::Play);
    let (mag, _) = c.rounds();
    // A pistol fires once a pull. The page asks as it fires, every few
    // frames, as it does when it plays.
    c.trigger(true);
    let mut fired = 0;
    let mut first = None;
    for _ in 0..20 {
        now += 16;
        if c.fire(now) {
            fired += 1;
            first.get_or_insert(now);
        }
    }
    assert_eq!(fired, 1, "one pull, one shot");
    assert_eq!(c.rounds().0, mag - 1);
    c.trigger(false);
    // Pulled again too soon after the shot, the weapon is not ready; a
    // moment later it is.
    let first = first.unwrap();
    let interval = i64::from(weapons::get(weapons::PISTOL).interval);
    c.trigger(true);
    assert!(!c.fire(first + interval / 2));
    assert!(c.fire(first + interval + 1));
    c.trigger(false);
    let now = first + interval + 1;
    // The question carries the shot until the room has it.
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let mut shots = Vec::new();
    wire::read_ask(&q[..n], |i| {
        if let Input::Shot { t, .. } = i {
            shots.push(t)
        }
    });
    assert_eq!(shots.len(), 2);
    let now = net.round_trip(&mut c, now + 10);
    let n = c.ask(now, &mut q);
    let mut left = 0;
    wire::read_ask(&q[..n], |i| {
        left += u32::from(matches!(i, Input::Shot { .. }))
    });
    assert_eq!(left, 0, "taken: not said again");
    assert_eq!(net.room.fig[net.slot].mag[1], mag - shots.len() as u8);
}

#[test]
fn keys_move_the_way_the_player_faces() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let now = net.round_trip(&mut c, 10_000);
    c.yaw = 16_384.0;
    c.keys(now, (1, 0), false, false, false, false);
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let mut dirs = Vec::new();
    wire::read_ask(&q[..n], |i| {
        if let Input::Move { dir, moving, .. } = i {
            dirs.push((dir, moving));
        }
    });
    // Facing +x, forward is a quarter turn: 64 of 256.
    assert_eq!(dirs, [(64, true)]);
    let (x, y) = trig::flat(64 << 8);
    assert!(x > 16_000 && y.abs() < 200);
}

#[test]
fn walking_waits_for_the_freeze_to_end() {
    let map = arena_rules::maps::get(0);
    let ground = map.ground();
    let b = ground.stand(map.spawn(0, 0), map.spawn_z);
    let go = want_of(weapons::PISTOL, 64, true, false, false, false);
    let stay = want_of(weapons::PISTOL, 64, false, false, false, false);
    // Wanting to walk from 0, but walking only from 1000.
    let at = walk_wanting(&ground, b, &[(0, go, false)], 1_000, 1_500);
    assert_eq!(at, ground.walk(b, &go, 500));
    assert_ne!(at.p, b.p);
    // Two wants: the second from 1200.
    let at = walk_wanting(
        &ground,
        b,
        &[(0, go, false), (1_200, stay, false)],
        1_000,
        1_500,
    );
    assert_eq!(at.p, ground.walk(b, &go, 200).p);
    // A jump before the freeze ends is none; one after it is.
    let at = walk_wanting(&ground, b, &[(0, stay, true)], 1_000, 1_200);
    assert!(!at.air);
    let at = walk_wanting(
        &ground,
        b,
        &[(0, stay, false), (1_100, stay, true)],
        1_000,
        1_300,
    );
    assert!(at.air && at.z > b.z);
}

/// The room refuses a move that would push the figure's recent past out
/// of its memory (so that nobody is hard to hit for sending many). A
/// page whose move was refused finds out from the room's answer and says
/// it again: the keys and the room do not stay apart.
#[test]
fn a_move_the_room_did_not_take_is_said_again() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    // More moves in a moment than the room remembers, the last of them
    // a stop: the page runs, turns a little for every move, and stops.
    for k in 0..40 {
        now += 1;
        c.yaw = f64::from(k) * 700.0;
        c.keys(now, (1, 0), k % 2 == 0, false, false, false);
    }
    now += 1;
    c.keys(now, (0, 0), false, false, false, false);
    now = net.round_trip(&mut c, now);
    let me = net.slot;
    assert!(
        net.room.fig[me].moving,
        "the room did not take the stop: this is what the test is about"
    );
    // The keys are still up. Within a few answers the room stands too.
    for _ in 0..12 {
        now += 50;
        c.keys(now, (0, 0), false, false, false, false);
        now = net.round_trip(&mut c, now);
    }
    assert!(!net.room.fig[me].moving, "the stop was said again");
    let room_now = c.room_now(now);
    net.room.advance(room_now);
    assert_eq!(c.my_body(room_now), net.room.body_at(me, room_now));
}

/// What happens is to be heard, and from where: the round beginning,
/// the player's own steps (which have no place) and the others' (which
/// have one), a jump and its landing, a shot and where it ends, an empty
/// weapon taken in hand. Nothing is heard of one who sneaks.
#[test]
fn what_happens_is_to_be_heard() {
    use crate::client::Cue;
    use crate::sound::cue;
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    let _ = along_the_yard(&mut c);
    let mut heard: Vec<Cue> = Vec::new();
    let mut placed = now;
    // Through the freeze and into the round: forward once it begins,
    // with a jump on the way.
    let mut frame = 0;
    while c.room_now(now) < FREEZE + 4_000 {
        now += 16;
        frame += 1;
        let go = c.world.phase == Phase::Play;
        let jump = go && c.room_now(now) > FREEZE + 1_000 && frame % 40 == 0;
        c.keys(now, (i32::from(go), 0), false, false, jump, false);
        c.place(now, (now - placed) as f32);
        placed = now;
        if frame % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
        heard.append(&mut c.cues);
    }
    let step = |q: &Cue| (cue::STEP..cue::LAND).contains(&q.kind);
    assert!(heard.iter().any(|q| q.kind == cue::ROUND && q.at.is_none()));
    let (mine, theirs) = (
        heard.iter().filter(|q| step(q) && q.at.is_none()).count(),
        heard.iter().filter(|q| step(q) && q.at.is_some()).count(),
    );
    assert!(
        mine >= 4 && theirs >= 4,
        "steps: {mine} of mine, {theirs} of others"
    );
    // The steps sound of the yard's ground, and so does the landing.
    let floor = crate::sound::ground_of(None, c.map().theme);
    assert!(heard
        .iter()
        .filter(|q| step(q) && q.at.is_none())
        .all(|q| q.kind == cue::STEP + floor));
    assert!(heard.iter().any(|q| q.kind == cue::JUMP && q.at.is_none()));
    assert!(heard
        .iter()
        .any(|q| q.kind == cue::LAND + floor && q.at.is_none()));
    // Sneaking: the same way on, quietly.
    for _ in 0..40 {
        now += 16;
        c.keys(now, (1, 0), true, false, false, false);
        c.place(now, 16.0);
    }
    c.cues.clear();
    for _ in 0..60 {
        now += 16;
        c.keys(now, (1, 0), true, false, false, false);
        c.place(now, 16.0);
    }
    assert!(
        !c.cues.iter().any(|q| step(q) && q.at.is_none()),
        "{:?}",
        c.cues
    );
    // A shot: the weapon's own sound, and where it ended.
    c.cues.clear();
    now = net.round_trip(&mut c, now);
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    let shot = cue::SHOT + usize::from(weapons::PISTOL);
    assert!(c.cues.iter().any(|q| q.kind == shot && q.at.is_none()));
    assert!(c.cues.iter().any(|q| is_impact(q.kind) && q.at.is_some()));
    // Another weapon taken in hand is heard.
    c.cues.clear();
    c.take(now, 2);
    assert_eq!(c.cues.len(), 1);
    assert_eq!(c.cues[0].kind, cue::DRAW);
}

/// What a figure does shows in how it is drawn: its pace follows where
/// it is drawn, its stride goes on while it walks and stands still when
/// it does, and going out of the round is noted.
#[test]
fn the_page_knows_how_each_figure_moves() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    let me = net.slot;
    let _ = along_the_yard(&mut c);
    c.place(now, 0.0);
    assert!(c.pace[me].speed() < 0.01);
    let stride = c.pace[me].stride;
    let mut placed = now;
    for k in 0..40 {
        now += 16;
        c.keys(now, (1, 0), false, false, false, false);
        c.place(now, (now - placed) as f32);
        placed = now;
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    // A pistol in hand: about 4.8 m/s.
    let speed = c.pace[me].speed();
    assert!((4.0..5.6).contains(&speed), "it runs at {speed} m/s");
    assert_ne!(c.pace[me].stride, stride);
    c.keys(now, (0, 0), false, false, false, false);
    for _ in 0..40 {
        now += 16;
        c.place(now, 16.0);
    }
    assert!(
        c.pace[me].speed() < 0.05,
        "it stands: {}",
        c.pace[me].speed()
    );
    // The eye is where the rules have it, standing and ducked.
    assert!((c.eye_height(me) - 1.6).abs() < 0.01);
    c.keys(now, (0, 0), false, true, false, false);
    for _ in 0..40 {
        now += 16;
        c.place(now, 16.0);
    }
    assert!(
        (c.eye_height(me) - 1.1).abs() < 0.02,
        "{}",
        c.eye_height(me)
    );
}

// ---- review 0050 -----------------------------------------------------------

/// The reviewer's dice.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % n.max(1)
    }
    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// What a play of [`played`] saw.
#[derive(Default, Debug)]
struct Played {
    /// Questions the room took, and of them those where the page's own
    /// figure, as the page had it for that moment, was the room's.
    asked: u32,
    same: u32,
    /// The furthest the two were apart, in units, along the floor and in
    /// height.
    apart: i64,
    apart_up: i64,
    lost: u32,
    jumps: u32,
    ducked: u32,
    high: u32,
    quiet: u32,
}

/// The page plays against a room over a net that takes `delay` ms each
/// way and loses one question or answer in `lose`. The player follows the
/// bots' ways to the spots of the map (up the stairs), jumps and ducks,
/// and strafes. Every time a question reaches the room, the body the page
/// had for its own figure at that moment is held against the room's
/// after it has taken the question.
fn played(seed: u64, delay: i64, lose: u64, frames: u32) -> Played {
    use arena_rules::geo::dist2;
    use arena_rules::{nav, SLOTS};
    let mut out = Played::default();
    let mut net = Net::new(seed);
    net.delay = delay;
    let mut dice = Dice(seed * 31 + delay as u64);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    // The bots stand still: the player is here to walk.
    for j in 0..SLOTS {
        if j != net.slot {
            net.room.fig[j].trigger = false;
            net.room.fig[j].mind.think_at = i64::MAX;
        }
    }
    let map = arena_rules::maps::get(net.room.map);
    let mut ways = alloc::boxed::Box::new(nav::Nav::new());
    ways.build(map);
    let mut goal = dice.below(map.spot_count() as u64) as usize;
    // The question on its way: when its answer comes, and the answer, if
    // neither was lost.
    let mut flying: Option<(i64, i64, Option<Vec<u8>>)> = None;
    let mut asked = now;
    let (mut right, mut duck, mut walking) = (0i32, false, false);
    for frame in 0..frames {
        now += 16;
        if let Some((back, sent, view)) = flying.take() {
            if now >= back {
                if let Some(view) = view {
                    assert!(c.answer(&view, sent, now));
                }
            } else {
                flying = Some((back, sent, view));
            }
        }
        let room = c.room_now(now);
        let me = c.my_body(room);
        if dist2(me.p, map.spot(goal)) < i64::from(2 * M).pow(2) || dice.one_in(600) {
            goal = dice.below(map.spot_count() as u64) as usize;
        }
        // The last second it stands still, so that everything is taken.
        let still = frame + 60 >= frames;
        if frame % 8 == 0 {
            let q = ways.toward(me.p, goal, 3).unwrap_or(map.spot(goal));
            c.yaw = f64::from(trig::yaw_of(
                i64::from(q.0 - me.p.0),
                i64::from(q.1 - me.p.1),
            ));
        }
        if dice.one_in(40) {
            right = dice.below(3) as i32 - 1;
        }
        if dice.one_in(50) {
            duck = !duck && dice.one_in(2);
        }
        if dice.one_in(90) {
            walking = !walking && dice.one_in(3);
        }
        let jump = dice.one_in(45) && !still;
        out.jumps += u32::from(jump && !me.air);
        if still {
            c.keys(now, (0, 0), false, false, false, false);
        } else {
            c.keys(now, (1, right), walking, duck, jump, false);
        }
        c.place(now, 16.0);
        out.ducked += u32::from(me.ducked);
        out.high += u32::from(!me.air && me.z >= M / 2);
        if flying.is_none() && now - asked >= 14 {
            asked = now;
            let mut q = [0u8; wire::MAX_ASK];
            let n = c.ask(now, &mut q);
            if dice.one_in(lose) {
                // The question never came: the page hears of it late.
                out.lost += 1;
                flying = Some((now + 250, now, None));
                continue;
            }
            let at = now - net.skew + delay;
            let mine = c.my_body(at);
            net.room.advance(at.max(net.room.t));
            let slot = net.slot;
            let the_room = &mut net.room;
            assert!(wire::read_ask(&q[..n], |i| the_room.input(slot, i)));
            let theirs = net.room.body_at(slot, at);
            out.asked += 1;
            out.same += u32::from(mine == theirs);
            out.apart = out
                .apart
                .max(arena_rules::geo::isqrt(dist2(mine.p, theirs.p)));
            out.apart_up = out.apart_up.max(i64::from((mine.z - theirs.z).abs()));
            let mut view = [0u8; wire::MAX_VIEW];
            let m = wire::write_view(&net.room, slot as u8, &mut view);
            if dice.one_in(lose) {
                out.lost += 1;
                flying = Some((now + 250, now, None));
            } else {
                flying = Some((now + 2 * delay, now, Some(view[..m].to_vec())));
            }
        }
    }
    // Standing still with everything taken, the two are the same.
    for _ in 0..6 {
        now += 2 * delay + 20;
        now = net.round_trip(&mut c, now);
    }
    let room_now = c.room_now(now);
    net.room.advance(room_now);
    assert_eq!(
        c.my_body(room_now),
        net.room.body_at(net.slot, room_now),
        "seed {seed}, {delay} ms each way"
    );
    out.quiet = 1;
    out
}

/// The author's trial of the page against the room is one walk of a
/// second and a half on level ground, 30 ms each way, and it compares the
/// two once, at the end. Here the player goes about each map by the
/// bots' ways, up the stairs and onto the ledges, for twenty seconds a
/// time, and the two are compared at every question the room takes.
///
/// Over a net that loses nothing and takes up to 90 ms each way the
/// page's own figure is the room's to the unit at all but a few of those
/// moments, and never further off than a quarter of a metre. The few:
/// in the air the room remembers a figure's course anew every 200 ms
/// (`KEEP_MS`), the page walks a move the room has not taken from the
/// course it was last told, and when that course is newer than the
/// move's stamp the page begins the move, or the jump, some tens of ms
/// later than the room will. The next answer sets it right.
///
/// With 150 ms each way, or with questions lost, a move can be older
/// than `LAG` when the room takes it, and the two part for a moment by
/// more; standing still at the end they are the same again, which
/// `played` holds every time.
#[test]
fn review_the_page_s_own_figure_is_the_room_s_at_every_question() {
    let (mut asked, mut same, mut jumps, mut high, mut ducked) = (0u32, 0u32, 0u32, 0u32, 0u32);
    // Three rooms: on the first three maps until Arena 19, one each; on
    // Kanalen, the one map of the game a room opens on, since.
    for seed in 1..=3u64 {
        for delay in [8, 30, 90] {
            let p = played(seed, delay, u64::MAX, 1_250);
            assert!(
                p.apart <= i64::from(M / 4) && p.apart_up <= i64::from(M / 4),
                "seed {seed}, {delay} ms each way: {p:?}"
            );
            asked += p.asked;
            same += p.same;
            jumps += p.jumps;
            high += p.high;
            ducked += p.ducked;
        }
        // A slow net and one that loses every eighth question or answer:
        // the two come together again.
        let slow = played(seed, 150, u64::MAX, 1_250);
        let lossy = played(seed, 30, 8, 1_250);
        assert!(slow.quiet == 1 && lossy.quiet == 1 && lossy.lost > 20);
    }
    assert!(
        same * 100 >= asked * 98 && asked > 3_000,
        "the same at {same} of {asked} questions"
    );
    assert!(
        jumps > 60 && high > 100 && ducked > 500,
        "{jumps} jumps, {high} frames on something half a metre up, {ducked} ducked"
    );
}

/// A ramp's steps are drawn as one slope (Arena 17): the top of each step
/// is a slope from half a step under its top at its low end to half a
/// step over it at its high end, which is where the next step's slope
/// begins; so a ramp's slope begins on what it rises from (the floor,
/// the shipyard's scaffold) and ends at the top of what it leads up to. Its sides go up to the slope, and nothing of a
/// step is drawn higher than the slope over it.
#[test]
fn models_draw_a_ramp_as_a_slope() {
    use crate::models::{self, Lay};
    use arena_rules::maps::{look, MAPS};
    let units = |v: f32| -> i32 { libm::roundf(v * (M as f32) / 100.0) as i32 * 100 };
    let mut ramps = 0;
    for map in MAPS.iter() {
        for l in (0..look::LOOKS as u8).filter(|&l| look::ramp(l).is_some()) {
            let steps: Vec<_> = map.solids.iter().filter(|s| s.look == l).collect();
            if steps.is_empty() {
                continue;
            }
            let way = look::ramp(l).unwrap();
            let (axis, up) = (
                usize::from(way / 2),
                if way.is_multiple_of(2) { 1 } else { -1 },
            );
            let mut model = vy_sdk::m3::Model::new();
            for part in 0..models::LOOK_PARTS as u8 {
                let m = models::solids(
                    map.solids,
                    l,
                    part,
                    Lay::World { tile: 3.2 },
                    map.hx,
                    map.hy,
                );
                model.positions.extend_from_slice(&m.positions);
            }
            let r = look::RAMP_RISE;
            for s in &steps {
                let (lo, hi) = match (axis, up > 0) {
                    (0, true) => (s.x0, s.x1),
                    (0, false) => (s.x1, s.x0),
                    (_, true) => (s.y0, s.y1),
                    (_, false) => (s.y1, s.y0),
                };
                // Every corner of the model over this step's floor is at
                // the slope's height at its place along the ramp, or
                // lower (its sides).
                for p in model.positions.iter() {
                    let (x, y, z) = (units(p[0]), units(p[2]), units(p[1]));
                    if x <= s.x0 || x >= s.x1 || y <= s.y0 || y >= s.y1 {
                        continue;
                    }
                    let a = if axis == 0 { x } else { y };
                    let slope = s.z1 - r / 2 + r * (a - lo) / (hi - lo);
                    assert!(
                        z <= slope + 100,
                        "{}: {s:?} drawn at {z} over {slope}",
                        map.name
                    );
                }
                // The slope goes on where the step it rises from ends:
                // on the floor at the lowest, and the top of what the
                // highest leads up to.
                let before = steps.iter().find(|t| {
                    if axis == 0 {
                        (if up > 0 { t.x1 } else { t.x0 }) == lo && t.y0 == s.y0
                    } else {
                        (if up > 0 { t.y1 } else { t.y0 }) == lo && t.x0 == s.x0
                    }
                });
                match before {
                    Some(t) => assert_eq!(t.z1 + r / 2, s.z1 - r / 2, "{}", map.name),
                    None => {
                        // What a figure stands on just past the foot of
                        // the ramp, clear of its steps.
                        let back = -up * (arena_rules::geo::FIGURE + M / 20);
                        let at = if axis == 0 {
                            (lo + back, (s.y0 + s.y1) / 2)
                        } else {
                            ((s.x0 + s.x1) / 2, lo + back)
                        };
                        let base = map.ground().stand(at, s.z1).z;
                        assert_eq!(s.z1 - r / 2, base, "{}: {s:?} begins off {base}", map.name);
                    }
                }
                let after = steps.iter().any(|t| {
                    if axis == 0 {
                        (if up > 0 { t.x0 } else { t.x1 }) == hi && t.y0 == s.y0
                    } else {
                        (if up > 0 { t.y0 } else { t.y1 }) == hi && t.x0 == s.x0
                    }
                });
                if !after {
                    ramps += 1;
                    let at = if axis == 0 {
                        (hi + up * M / 20, (s.y0 + s.y1) / 2)
                    } else {
                        ((s.x0 + s.x1) / 2, hi + up * M / 20)
                    };
                    let top = map.ground().stand(at, 10 * M).z;
                    assert_eq!(top, s.z1 + r / 2, "{}: {s:?} ends at {top}", map.name);
                }
            }
        }
    }
    assert!(ramps >= 4, "{ramps} ramps");
}

/// A figure on a ramp is drawn on its slope, as the eye is: the rules
/// stand it on the highest step under any of its square, up to a step and
/// a half over the slope under its middle, and the page draws it where
/// the slope is under its middle, never higher than the rules stand it.
/// Where its square reaches the top the ramp leads up to, it stands on
/// that and is drawn there (granskning 0082, fynd 1). Up the ramp of the
/// canal's yard it is drawn higher and higher, from the floor to the top,
/// by no more than a step at a time.
#[test]
fn a_figure_on_a_ramp_is_drawn_on_its_slope() {
    use arena_rules::maps::MAPS;
    let map = MAPS.iter().find(|m| m.name == "Kanalen").unwrap();
    let ground = map.ground();
    let (foot, top) = (-35 * M, -30 * M);
    let mut was = 0;
    let mut x = foot - M;
    while x <= top + M {
        let b = ground.stand((x, 0), 10 * M);
        let z = crate::client::drawn_z(&map.ground(), &b);
        assert!(z <= b.z, "{x}: {z} over {}", b.z);
        let slope = (i64::from(x - foot) * i64::from(5 * M / 2) / i64::from(top - foot))
            .clamp(0, i64::from(5 * M / 2)) as i32;
        if x > foot && x <= top - arena_rules::geo::FIGURE {
            assert!(
                (z - slope).abs() <= M / 100,
                "{x}: drawn at {z}, the slope is at {slope}, stands at {}",
                b.z
            );
        } else if x > foot && x < top {
            assert_eq!(z, 5 * M / 2, "{x}: on the top");
        }
        assert!(z >= was && z - was <= M / 4, "{x}: {was} to {z}");
        was = z;
        x += M / 20;
    }
    assert_eq!(was, 5 * M / 2);
}

/// Arena 17: the settings and the keys follow the player's Vy-ID account
/// (`account.rs`). The page asks its server's ID service for a nonce at
/// once, and the client signs it only after a press in a menu, where it
/// must ask the player; with the assertion the server opens a session,
/// and what it kept takes the place of what the client had. What changes
/// after is saved there. A server that keeps nothing is asked once, and a
/// player who says no is not asked again.
#[test]
fn the_settings_and_keys_follow_the_account() {
    let kept_on_server = {
        let keys = crate::keys::Keys::new();
        let mut menu = vec![4u8, 77, 35, 1, 0, 0, 0, 2, 1, 0, 60, 3];
        menu.extend_from_slice(b"Ada");
        let keys = keys.blob();
        let mut b = vec![1u8, menu.len() as u8];
        b.extend_from_slice(&menu);
        b.push(keys.len() as u8);
        b.extend_from_slice(&keys);
        b
    };
    let mut t = Table::new();
    t.keeping = Some(kept_on_server.clone());
    mock::with(|h| {
        h.caps.identity = true;
        h.id_refusal = vy_sdk::VyError::Gesture.code();
    });
    t.frames(3);
    // The nonce came, and the client would have to ask: it waits.
    assert!(mock::with(|h| h.id_challenges.is_empty()));
    assert!(matches!(
        t.page.account.step,
        crate::account::Step::Ready { .. }
    ));
    // A press in the menu: it signs after it, in the next frame.
    mock::with(|h| h.id_refusal = 0);
    t.key(key::SHIFT_LEFT);
    t.frames(1);
    assert_eq!(mock::with(|h| h.id_challenges.clone()), vec![vec![7u8; 88]]);
    mock::with(|h| h.id_waiting = false);
    t.page.event(Event::IdSigned {
        request: 1,
        assertion: Ok(b"VYA1 an assertion"),
    });
    t.frames(2);
    assert!(matches!(
        t.page.account.step,
        crate::account::Step::Open { .. }
    ));
    // What the server kept is the page's now, and the client's store's.
    assert_eq!(t.page.menu.volume(), 0.35);
    assert!(t.page.menu.inverted());
    assert_eq!(t.page.menu.account_blob(), kept_on_server);
    assert_eq!(
        mock::with(|h| h.state.get(b"arena".as_slice()).cloned()),
        Some(kept_on_server[2..2 + usize::from(kept_on_server[1])].to_vec())
    );
    // A change is saved there.
    t.page.menu.sense_step(true);
    t.frames(2);
    assert_eq!(t.keeping.as_ref(), Some(&t.page.menu.account_blob()));
    assert_ne!(t.keeping.as_ref(), Some(&kept_on_server));

    // A server that keeps nothing: asked once, and never again.
    let mut t = Table::new();
    mock::with(|h| h.caps.identity = true);
    t.frames(200);
    t.key(key::SHIFT_LEFT);
    t.frames(10);
    assert_eq!(t.page.account.step, crate::account::Step::Off);
    let asked = t.urls.iter().filter(|u| u.ends_with("/_vy/id/nonce"));
    assert_eq!(asked.count(), 1);
    assert!(mock::with(|h| h.id_challenges.is_empty()));

    // A player who says no: the page stops, and asks nothing more.
    let mut t = Table::new();
    t.keeping = Some(kept_on_server);
    mock::with(|h| h.caps.identity = true);
    t.frames(3);
    t.page.event(Event::IdSigned {
        request: 1,
        assertion: Err(vy_sdk::VyError::Denied),
    });
    t.frames(200);
    t.key(key::SHIFT_LEFT);
    assert_eq!(t.page.account.step, crate::account::Step::Off);
    assert_eq!(mock::with(|h| h.id_challenges.len()), 1);
}

/// The models of a map's solids ([`crate::models::solids`]) leave out
/// what cannot be seen. This holds them against a rule that knows
/// nothing of how they are made: a place on a face of a solid can be
/// seen when the point just outside it is in no other solid, and it is
/// drawn when a rectangle of the model lies over it in the face's plane,
/// facing the same way. Every solid's corners are on a lattice of a tenth
/// of a metre along the floor and a twentieth upwards, so one place in
/// the middle of every square of that lattice on every face is all of
/// them: the two must agree at each. The sides that face away from the
/// floor at its edge, and the undersides of what stands on the floor,
/// are never drawn.
#[test]
fn review_the_models_of_a_map_hold_what_can_be_seen_and_nothing_else() {
    use crate::models::{self, Lay};
    use alloc::collections::BTreeMap;
    use arena_rules::geo::Solid;
    use arena_rules::maps::{look, MAPS};
    const A: i32 = M / 10;
    const Z: i32 = M / 20;
    // Units from the model's metres, to the nearest hundred.
    let units = |v: f32| -> i32 { libm::roundf(v * (M as f32) / 100.0) as i32 * 100 };
    let (mut seen, mut hidden) = (0u64, 0u64);
    for map in MAPS.iter() {
        // (What breaks is drawn by itself, and hides nothing of the map,
        // Arena 22.)
        let kept: Vec<Solid> = map
            .solids
            .iter()
            .filter(|s| !crate::models::breaks(s))
            .copied()
            .collect();
        let all = &kept[..];
        // (A ramp's steps are half a twentieth off it: Arena 17.)
        let ramp = |s: &Solid| look::ramp(s.look).is_some();
        for s in all {
            assert!(
                [s.x0, s.x1, s.y0, s.y1].iter().all(|v| v % A == 0)
                    && s.z0 % Z == 0
                    && (s.z1 % Z == 0 || ramp(s) && s.z1 % (Z / 2) == 0),
                "{}: {s:?} is off the lattice",
                map.name
            );
        }
        // The rectangles drawn, by the way they face (0 and 1 across x, 2
        // and 3 across y, 4 up, 5 down) and their plane: for a side,
        // along the wall and up; for a level, x and y.
        let mut drawn: BTreeMap<(u8, i32), Vec<[i32; 4]>> = BTreeMap::new();
        // A ramp's steps are drawn as the slope they make, which this
        // rule does not know: they are held to it nowhere, and they hide
        // what stands against them up to the lowest of their slope
        // (`models::hides_to`). The slope is `models_draw_a_ramp_as_a_slope`'s.
        // (A rail is drawn as posts and bars, Arena 28: its faces are held
        // to nothing, and what it stands against is hidden as by any.)
        for l in (0..look::LOOKS as u8).filter(|&l| {
            look::ramp(l).is_none() && l != look::RAIL && l != look::RACK && l != look::CABLE
        }) {
            let lay = if l == look::CRATE {
                Lay::Each
            } else {
                Lay::World { tile: 2.0 }
            };
            // (All the models of the look, as one: a look of many solids
            // is built in parts, `models::LOOK_PARTS`.)
            let mut model = vy_sdk::m3::Model::new();
            for part in 0..models::LOOK_PARTS as u8 {
                let m = models::solids(all, l, part, lay, map.hx, map.hy);
                let base = model.positions.len() as u16;
                model.positions.extend_from_slice(&m.positions);
                model.normals.extend_from_slice(&m.normals);
                model.uvs.extend_from_slice(&m.uvs);
                model.colors.extend_from_slice(&m.colors);
                model.indices.extend(m.indices.iter().map(|i| i + base));
            }
            assert!(model.vertices() < 60_000, "{}: look {l}", map.name);
            assert_eq!(model.indices.len() % 6, 0);
            for quad in model.indices.chunks(6) {
                let n = model.normals[usize::from(quad[0])];
                let p = quad.map_or_all(&model.positions);
                let lo = |k: usize| p.iter().map(|v| units(v[k])).min().unwrap();
                let hi = |k: usize| p.iter().map(|v| units(v[k])).max().unwrap();
                // (The jungle's crowns over its blocks, Arena 29, are
                // rounds and trunks, held to nothing here: the faces of
                // its blocks are the quads flat across an axis. So are
                // the tops of the mountain's firs, Arena 30, and the archipelago's
                // pines, Arena 31.)
                if (l == look::JUNGLE || l == look::FIRS || l == look::PINES)
                    && (0..3).all(|k| lo(k) != hi(k))
                {
                    continue;
                }
                // The model's x is the rules' x, its y is up, its z is
                // the rules' y.
                let (face, plane, rect) = if n[0] != 0.0 {
                    assert_eq!(lo(0), hi(0));
                    (u8::from(n[0] > 0.0), lo(0), [lo(2), lo(1), hi(2), hi(1)])
                } else if n[2] != 0.0 {
                    assert_eq!(lo(2), hi(2));
                    (
                        2 + u8::from(n[2] > 0.0),
                        lo(2),
                        [lo(0), lo(1), hi(0), hi(1)],
                    )
                } else {
                    assert_eq!(lo(1), hi(1));
                    (
                        4 + u8::from(n[1] < 0.0),
                        lo(1),
                        [lo(0), lo(2), hi(0), hi(2)],
                    )
                };
                drawn.entry((face, plane)).or_default().push(rect);
            }
        }
        let is_drawn = |face: u8, plane: i32, a: i32, b: i32| -> bool {
            drawn.get(&(face, plane)).is_some_and(|rects| {
                rects
                    .iter()
                    .any(|r| r[0] < a && a < r[2] && r[1] < b && b < r[3])
            })
        };
        for (i, s) in all.iter().enumerate().filter(|(_, s)| {
            !ramp(s) && s.look != look::RAIL && s.look != look::RACK && s.look != look::CABLE
        }) {
            // The others that touch it: only they can hold a point just
            // outside it. (Not a cable car's cable, drawn as a rod that
            // hides nothing it touches, Arena 30.)
            let near: Vec<&Solid> = all
                .iter()
                .enumerate()
                .filter(|(j, t)| {
                    *j != i
                        && t.look != look::CABLE
                        && t.x0 <= s.x1
                        && t.x1 >= s.x0
                        && t.y0 <= s.y1
                        && t.y1 >= s.y0
                        && t.z0 <= s.z1
                        && t.z1 >= s.z0
                })
                .map(|(_, t)| t)
                .collect();
            let free = |x: i32, y: i32, z: i32| -> bool {
                !near.iter().any(|t| {
                    let top = if ramp(t) {
                        t.z1 - look::RAMP_RISE / 2
                    } else {
                        t.z1
                    };
                    t.x0 < x && x < t.x1 && t.y0 < y && y < t.y1 && t.z0 < z && z < top
                })
            };
            let mut hold = |want: bool, face: u8, plane: i32, a: i32, b: i32| {
                assert_eq!(
                    is_drawn(face, plane, a, b),
                    want,
                    "{}: face {face} of {s:?} at ({a}, {b}) in the plane {plane}",
                    map.name
                );
                seen += u64::from(want);
                hidden += u64::from(!want);
            };
            // The four sides.
            for (face, plane, out) in [
                (0u8, s.x0, s.x0 - 1),
                (1, s.x1, s.x1 + 1),
                (2, s.y0, s.y0 - 1),
                (3, s.y1, s.y1 + 1),
            ] {
                let across_x = face < 2;
                let edge = if across_x { map.hx } else { map.hy };
                let away = if face % 2 == 1 {
                    plane >= edge
                } else {
                    plane <= -edge
                };
                let (a0, a1) = if across_x { (s.y0, s.y1) } else { (s.x0, s.x1) };
                let mut a = a0 + A / 2;
                while a < a1 {
                    let mut z = s.z0 + Z / 2;
                    while z < s.z1 {
                        let open = if across_x {
                            free(out, a, z)
                        } else {
                            free(a, out, z)
                        };
                        hold(open && !away, face, plane, a, z);
                        z += Z;
                    }
                    a += A;
                }
            }
            // The top and the underside.
            let mut x = s.x0 + A / 2;
            while x < s.x1 {
                let mut y = s.y0 + A / 2;
                while y < s.y1 {
                    hold(free(x, y, s.z1 + 1), 4, s.z1, x, y);
                    hold(s.z0 > 0 && free(x, y, s.z0 - 1), 5, s.z0, x, y);
                    y += A;
                }
                x += A;
            }
        }
    }
    // Both kinds were met in plenty: the trial is not empty.
    assert!(
        seen > 500_000 && hidden > 100_000,
        "{seen} seen, {hidden} hidden"
    );
}

/// The four corners of a quad of a model, by its six indices.
trait Corners {
    fn map_or_all(&self, positions: &[[f32; 3]]) -> Vec<[f32; 3]>;
}

impl Corners for [u16] {
    fn map_or_all(&self, positions: &[[f32; 3]]) -> Vec<[f32; 3]> {
        self.iter().map(|&i| positions[usize::from(i)]).collect()
    }
}

/// What quick hands cost since the room refuses a move that would push
/// a figure's recent past out of its memory (review 0050, finding 3):
/// the moves the page sent, those the room did not take, and those of
/// them that asked for a jump from the ground.
#[derive(Default, Debug)]
struct Hands {
    moves: u32,
    refused: u32,
    jumps_lost: u32,
}

/// A player with quick hands plays for `frames` frames, 30 ms each way
/// to the room. The mouse turns a little every frame while the figure
/// runs (so the page says a new direction every 30 ms, as it does for
/// anyone who runs and looks about), and every `tap` frames a key goes
/// down or up: run, duck, sneak in turn, with a jump every third time
/// and, with `arms`, another weapon every twelfth.
fn quick_hands(seed: u64, tap: u32, arms: bool, frames: u32) -> Hands {
    use arena_rules::SLOTS;
    let mut out = Hands::default();
    let mut net = Net::new(seed);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    for j in 0..SLOTS {
        if j != net.slot {
            net.room.fig[j].trigger = false;
            net.room.fig[j].mind.think_at = i64::MAX;
        }
    }
    let slot = net.slot;
    let mut flying: Option<(i64, i64, Vec<u8>)> = None;
    let mut asked = now;
    let (mut run, mut duck, mut walking, mut taps) = (true, false, false, 0u32);
    for frame in 0..frames {
        now += 16;
        if flying.as_ref().is_some_and(|f| now >= f.0) {
            let (_, sent, view) = flying.take().unwrap();
            assert!(c.answer(&view, sent, now));
        }
        c.turn(if frame / 40 % 2 == 0 { 260.0 } else { -260.0 }, 0.0);
        let mut jump = false;
        if frame % tap == 0 {
            taps += 1;
            match taps % 3 {
                0 => run = !run,
                1 => duck = !duck,
                _ => walking = !walking,
            }
            jump = taps % 3 == 0;
            if arms && taps % 12 == 0 {
                c.take(now, 1 + (taps / 12 % 2) as u8);
            }
        }
        c.keys(now, (i32::from(run), 0), walking, duck, jump, false);
        c.place(now, 16.0);
        if flying.is_none() && now - asked >= 14 {
            asked = now;
            let mut q = [0u8; wire::MAX_ASK];
            let n = c.ask(now, &mut q);
            let at = now - net.skew + net.delay;
            net.room.advance(at.max(net.room.t));
            let room = &mut net.room;
            assert!(wire::read_ask(&q[..n], |i| {
                let before = room.fig[slot];
                room.input(slot, i);
                if let Input::Move {
                    seq,
                    jump,
                    dir,
                    moving,
                    walking,
                    duck,
                    ..
                } = i
                {
                    if arena_rules::newer(seq, before.ack) {
                        let f = &room.fig[slot];
                        out.moves += 1;
                        // A move the room takes begins a course, or
                        // changes the newest; one it refuses leaves all
                        // as it was, its keys too. (In a slide a move it
                        // takes may change no course: the slide goes its
                        // own way, Arena 20.)
                        let had = (before.dir, before.moving, before.walking, before.duck);
                        let kept = (f.dir, f.moving, f.walking, f.duck);
                        let refused = if before.motion.sliding_at(room.t) {
                            kept == had && (dir, moving, walking, duck) != had
                        } else {
                            f.course() == before.course() && f.settled == before.settled
                        };
                        if refused {
                            out.refused += 1;
                            out.jumps_lost += u32::from(jump && !before.body(room.t).air);
                        }
                    }
                }
            }));
            let mut view = [0u8; wire::MAX_VIEW];
            let m = wire::write_view(&net.room, slot as u8, &mut view);
            flying = Some((now + 2 * net.delay, now, view[..m].to_vec()));
        }
    }
    out
}

/// Finding 3, the other side of its mending: does a player with quick
/// hands have moves refused? Not at any pace a hand can keep. Running
/// and looking about is a move every 30 ms; with a key going down or up
/// every 96, 48 or 32 ms besides (10 to 31 a second), jumps among them,
/// with and without changes of weapon, the room takes every move. The
/// room remembers 24 courses for 400 ms, and it takes some 65 moves a
/// second to fill them.
#[test]
fn review_quick_hands_have_no_move_refused() {
    let mut moves = 0;
    for tap in [6, 3, 2] {
        for (seed, arms) in [(1, false), (2, true), (3, false)] {
            let h = quick_hands(seed, tap, arms, 1_000);
            assert_eq!(h.refused, 0, "a key every {} ms: {h:?}", tap * 16);
            moves += h.moves;
        }
    }
    assert!(moves > 3_000, "{moves} moves");
}

/// A grenade in the air is drawn where the room's own rule has it, from
/// what the room last said, also when the room says nothing for a second.
/// The page takes it there a few beats a frame, from where it last had
/// it: not the whole way from the room's last word every frame, which
/// was fifty beats a grenade a frame when answers were late and more
/// than a frame may cost (granskning 0052, fynd 4). After frames that
/// did not come it catches up over the next few.
#[test]
fn a_grenade_in_the_air_is_followed_as_the_room_flies_it() {
    use arena_rules::nade;
    let mut net = Net::new(4);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    // The player throws a smoke grenade, a little upwards.
    let slot = net.slot;
    net.room.fig[slot].nades = [0, 0, 1, 0, 0];
    net.room.fig[slot].hand = nade::SLOT + nade::SMOKE;
    let (t, yaw) = (net.room.t, net.room.fig[slot].yaw);
    net.room.input(
        slot,
        Input::Shot {
            seq: 9_000,
            t,
            yaw,
            pitch: 2_500,
            force: 0,
        },
    );
    now = net.round_trip(&mut c, now + 16);
    assert_eq!(c.world.n_nades, 1, "thrown");
    let thrown = c.world.nades[0];
    assert!(thrown.step_at != i64::MAX, "in the air");
    // Where the room's rule has it at the room's time `at`, from what
    // the room said.
    let ground = arena_rules::maps::get(c.world.map).ground();
    let place = |p: (i32, i32, i32)| {
        [
            crate::client::m(i64::from(p.0)),
            crate::client::m(i64::from(p.2)),
            crate::client::m(i64::from(p.1)),
        ]
    };
    let ruled = |at: i64| {
        let (mut p, mut v, mut next) = (thrown.p, thrown.v, thrown.step_at);
        while next <= at {
            if nade::step(&ground, &mut p, &mut v) {
                return place(p);
            }
            next += nade::BEAT;
        }
        let (mut q, mut w) = (p, v);
        nade::step(&ground, &mut q, &mut w);
        let part = 1.0 - (next - at) as f32 / nade::BEAT as f32;
        let (a, b) = (place(p), place(q));
        [
            a[0] + (b[0] - a[0]) * part,
            a[1] + (b[1] - a[1]) * part,
            a[2] + (b[2] - a[2]) * part,
        ]
    };
    let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 2e-3);
    // Frame by frame for most of a second, the room silent.
    let first = c.nade_drawn(0, c.room_now(now));
    for _ in 0..55 {
        now += 16;
        c.age(now, 16.0);
        let room = c.room_now(now);
        let (drawn, want) = (c.nade_drawn(0, room), ruled(room));
        assert!(near(drawn, want), "at {room}: {drawn:?}, the rule {want:?}");
    }
    let far = c.nade_drawn(0, c.room_now(now));
    assert!(
        (far[0] - first[0]).abs() + (far[2] - first[2]).abs() > 3.0,
        "it has flown: {first:?} to {far:?}"
    );
    // A quarter of a second without a frame, then frames again: behind at
    // first, and where the rule has it within a few of them.
    now += 250;
    c.age(now, 250.0);
    let room = c.room_now(now);
    assert!(
        !near(c.nade_drawn(0, room), ruled(room)),
        "it does not leap"
    );
    for _ in 0..6 {
        now += 16;
        c.age(now, 16.0);
    }
    let room = c.room_now(now);
    assert!(near(c.nade_drawn(0, room), ruled(room)));
}

/// An answer from the room puts a grenade in the air where the room has
/// it, at once: the page does not go on from where it last had it. After
/// a quarter of a second without a frame the page is a dozen beats
/// behind, and by itself it catches up four a frame; the first frame
/// after an answer has the grenade where the room does (granskning 0052,
/// fynd U5: nothing held this, for it is not seen while the page keeps
/// up).
#[test]
fn an_answer_puts_a_grenade_in_the_air_where_the_room_has_it() {
    use arena_rules::nade;
    let mut net = Net::new(4);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let slot = net.slot;
    net.room.fig[slot].nades = [0, 0, 1, 0, 0];
    net.room.fig[slot].hand = nade::SLOT + nade::SMOKE;
    let (t, yaw) = (net.room.t, net.room.fig[slot].yaw);
    net.room.input(
        slot,
        Input::Shot {
            seq: 9_000,
            t,
            yaw,
            pitch: 2_500,
            force: 0,
        },
    );
    now = net.round_trip(&mut c, now + 16);
    assert_eq!(c.world.n_nades, 1, "thrown");
    let ground = arena_rules::maps::get(c.world.map).ground();
    let place = |p: (i32, i32, i32)| {
        [
            crate::client::m(i64::from(p.0)),
            crate::client::m(i64::from(p.2)),
            crate::client::m(i64::from(p.1)),
        ]
    };
    // Where the room's rule has it at the room's time `at`, from what
    // the room said of it in `said`.
    let ruled = |said: &arena_rules::nade::Nade, at: i64| {
        let (mut p, mut v, mut next) = (said.p, said.v, said.step_at);
        while next <= at {
            if nade::step(&ground, &mut p, &mut v) {
                return place(p);
            }
            next += nade::BEAT;
        }
        let (mut q, mut w) = (p, v);
        nade::step(&ground, &mut q, &mut w);
        let part = 1.0 - (next - at) as f32 / nade::BEAT as f32;
        let (a, b) = (place(p), place(q));
        [
            a[0] + (b[0] - a[0]) * part,
            a[1] + (b[1] - a[1]) * part,
            a[2] + (b[2] - a[2]) * part,
        ]
    };
    let off = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max);
    for _ in 0..6 {
        now += 16;
        c.age(now, 16.0);
    }
    // A quarter of a second without a frame: the page is well behind.
    let first = c.world.nades[0];
    now += 250;
    c.age(now, 250.0);
    let room = c.room_now(now);
    assert!(
        off(c.nade_drawn(0, room), ruled(&first, room)) > 0.5,
        "behind the room's rule"
    );
    // The room answers, and the next frame has it where the room does.
    now = net.round_trip(&mut c, now);
    assert_eq!(c.world.n_nades, 1, "still in the air");
    let said = c.world.nades[0];
    assert!(said.step_at != i64::MAX && said.p != first.p);
    now += 8;
    c.age(now, 8.0);
    let room = c.room_now(now);
    let (drawn, want) = (c.nade_drawn(0, room), ruled(&said, room));
    assert!(
        off(drawn, want) < 2e-3,
        "at {room}: {drawn:?}, the room's rule from its answer {want:?}"
    );
}

// ---- granskning 0051 (docs/reviews/0051-abi-1.3-ljud.md) -------------------

/// Past the freeze of the first round, with nothing waiting to be heard.
fn into_the_round(net: &mut Net, c: &mut Client) -> i64 {
    let mut now = net.round_trip(c, 10_000);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 200 {
        now += 50;
        now = net.round_trip(c, now);
    }
    c.cues.clear();
    now
}

fn is_shot(kind: usize) -> bool {
    (crate::sound::cue::SHOT..crate::sound::cue::FAR).contains(&kind)
}

fn is_step(kind: usize) -> bool {
    (crate::sound::cue::STEP..crate::sound::cue::LAND).contains(&kind)
}

fn is_impact(kind: usize) -> bool {
    (crate::sound::cue::IMPACT..crate::sound::cue::JUMP).contains(&kind)
}

/// Granskning 0051: the player's own shot is heard once. The page plays
/// it when the trigger is pulled, without a place; when the room's word
/// of the same shot comes back, it is not played again from where the
/// player stands, and neither is where it ended. The same for loading:
/// asked for twice, it is heard once, and not again when the room says
/// that the player is loading.
#[test]
fn review_0051_the_players_own_shot_and_reload_are_heard_once() {
    use crate::sound::cue;
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let me = usize::from(c.you);
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    let fired = now;
    let muzzle = c.muzzle(c.room_now(now));
    let mut heard = Vec::new();
    heard.append(&mut c.cues);
    let ended: Vec<[f32; 3]> = heard
        .iter()
        .filter(|q| is_impact(q.kind))
        .filter_map(|q| q.at)
        .collect();
    assert_eq!(ended.len(), 1, "where the shot ended, once");
    // The room takes the shot and tells of it in the answers after.
    for _ in 0..10 {
        now += 16;
        c.place(now, 16.0);
        now = net.round_trip(&mut c, now);
        heard.append(&mut c.cues);
    }
    assert!(c.pace[me].fired_at > fired, "the room's word came back");
    let near = |a: [f32; 3], b: [f32; 3], within: f32| {
        (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>() < within * within
    };
    let own: Vec<_> = heard
        .iter()
        .filter(|q| is_shot(q.kind) && q.at.is_none())
        .collect();
    assert_eq!(own.len(), 1, "{own:?}");
    assert_eq!(own[0].kind, cue::SHOT + usize::from(weapons::PISTOL));
    assert!(
        !heard
            .iter()
            .any(|q| is_shot(q.kind) && q.at.is_some_and(|p| near(p, muzzle, 1.5))),
        "the player's own shot, again, from where the player stands"
    );
    let again = heard
        .iter()
        .filter(|q| is_impact(q.kind) && q.at.is_some_and(|p| near(p, ended[0], 0.5)))
        .count();
    assert_eq!(again, 1, "where it ended, once");

    // Loading: R twice, heard once, each of the hands' sounds of it in
    // its turn (changed when the reload became a row of sounds, Arena
    // 12); the room's answers add nothing.
    heard.clear();
    c.reload(now);
    c.reload(now + 5);
    heard.append(&mut c.cues);
    let until = now + i64::from(weapons::get(weapons::PISTOL).reload);
    while now < until {
        now += 16;
        c.place(now, 16.0);
        c.reload(now);
        if now % 48 < 16 {
            now = net.round_trip(&mut c, now);
        }
        heard.append(&mut c.cues);
    }
    let plan: Vec<usize> = crate::sound::reload_plan(weapons::PISTOL)
        .iter()
        .map(|p| p.1)
        .collect();
    let loads: Vec<_> = heard.iter().filter(|q| plan.contains(&q.kind)).collect();
    let own: Vec<usize> = loads
        .iter()
        .filter(|q| q.at.is_none())
        .map(|q| q.kind)
        .collect();
    assert_eq!(own, plan, "{loads:?}");
    assert!(
        !loads
            .iter()
            .any(|q| q.at.is_some_and(|p| near(p, muzzle, 1.5))),
        "the player's own loading, again, from where the player stands"
    );
}

/// Granskning 0051: steps come with the feet and not with the frames. A
/// run of three seconds gives the same steps whether the page draws
/// every 4, 16 or 33 ms: never two of one figure's in a frame, left and
/// right in turn, and no more of them than feet can make.
#[test]
fn review_0051_steps_come_with_the_feet_and_not_with_the_frames() {
    use crate::sound::cue;
    let mut counts = Vec::new();
    for frame_ms in [4i64, 16, 33] {
        let mut net = Net::new(3);
        let mut c = Client::new();
        let mut now = into_the_round(&mut net, &mut c);
        let _ = along_the_yard(&mut c);
        let (start, mut asked) = (now, now);
        let mut mine = Vec::new();
        while now - start < 3_000 {
            now += frame_ms;
            c.keys(now, (1, 0), false, false, false, false);
            c.place(now, frame_ms as f32);
            if now - asked >= 48 {
                now = net.round_trip(&mut c, now);
                asked = now;
            }
            let own: Vec<usize> = c
                .cues
                .iter()
                .filter(|q| is_step(q.kind) && q.at.is_none())
                .map(|q| q.kind)
                .collect();
            assert!(own.len() <= 1, "{} steps in a frame", own.len());
            mine.extend(own);
            c.cues.clear();
        }
        // Each of the yard's ground (changed when a step came to sound
        // of what the foot is on, Arena 12: left and right in turn are
        // now the takes the page plays in turn, never the same twice).
        let floor = cue::STEP + crate::sound::ground_of(None, c.map().theme);
        assert!(mine.iter().all(|&k| k == floor), "{mine:?}");
        counts.push(mine.len());
    }
    // Three seconds: a few steps, and at most five a second.
    assert!(counts.iter().all(|n| (4..=15).contains(n)), "{counts:?}");
    let (least, most) = (counts.iter().min().unwrap(), counts.iter().max().unwrap());
    assert!(most - least <= 1, "by the frame time: {counts:?}");
}

/// Granskning 0051: what is to be heard does not pile up while the page
/// draws nothing (a hidden tab gets no frames, and answers may still
/// come). It is held to fewer than a frame may play (SPEC-F.2.4: 64),
/// so that the frame after plays all of it and is refused none.
#[test]
fn review_0051_what_is_to_be_heard_is_held_to_what_a_frame_may_play() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let mut most = 0;
    // Ten seconds of a round in which nothing takes what is to be heard.
    for k in 0..600 {
        now += 16;
        c.keys(now, (1, 0), false, false, k % 40 == 0, false);
        c.trigger(k % 10 == 0);
        c.fire(now);
        c.place(now, 16.0);
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
        most = most.max(c.cues.len());
    }
    assert!(most >= 40, "the run was heard: {most}");
    // `vy_abi::snd::MAX_PLAYS_PER_FRAME`, which the page does not link.
    const A_FRAME_MAY_PLAY: usize = 64;
    assert!(most < A_FRAME_MAY_PLAY, "{most} to be played in one frame");
}

/// Granskning 0051 (fynd 12): what was to be heard while the page was
/// not shown is old when it is shown again, and is not played then: a
/// tab that comes back does not begin with the shots of a minute ago.
#[test]
fn what_was_to_be_heard_while_hidden_is_not_played_later() {
    use vy_sdk::{App, Event, Window};
    vy_sdk::mock::reset();
    crate::skar_tests::hand_over();
    let mut page = crate::Page::init(
        Window {
            width: 1280.0,
            height: 720.0,
            scale: 1.0,
        },
        3,
    )
    .unwrap();
    let shot = || crate::client::Cue {
        kind: crate::sound::cue::SHOT + 1,
        at: None,
        gain: 1.0,
    };
    page.client.cues.push(shot());
    page.event(Event::Visibility { visible: false });
    assert!(page.client.cues.is_empty(), "hidden: nothing is kept");
    // An answer that was on its way comes while the page is hidden.
    page.client.cues.push(shot());
    page.event(Event::Visibility { visible: true });
    assert!(page.client.cues.is_empty(), "shown again: nothing old");
}

// ---- granskning 0051, uppföljning (9efd504) -------------------------------

/// Granskning 0051, uppföljning: the client holds the sum of what a page
/// plays to what one play at full strength of a full sample gives
/// (SPEC-11.3.6), and turns all of it down there. The game's loudest
/// moments stay under it, so nothing of the game dips: the player's own salvo
/// with each automatic weapon, every shot at full strength as the page
/// plays them, the player's steps, and two others firing the same
/// weapon three and eight metres straight ahead, where both ears hear
/// them most.
#[test]
fn review_0051_a_firefight_stays_under_the_clients_own_loudness() {
    use crate::sound::{cue, Bank, Ear};
    let ceiling = 32_767i64 * 1_000;
    let ear = Ear {
        at: [0.0, 1.6, 0.0],
        yaw: 0.0,
    };
    let rate = Bank::rate() as usize;
    let at = |ms: usize| ms * rate / 1_000;
    for (weapon, interval) in [
        (weapons::SMG, 75),
        (weapons::RIFLE, 100),
        (weapons::LMG, 80),
        (weapons::AUTO_RIFLE, 90),
    ] {
        let k = cue::SHOT + usize::from(weapon);
        // (Each shot a take in turn, as the page plays them.)
        let shots = Bank::decoded(k);
        let step = &Bank::decoded(cue::STEP + crate::sound::ground::HARD)[0];
        let own = i64::from(ear.hear(k, None, 1.0).unwrap().0);
        let near = i64::from(ear.hear(k, Some([0.0, 1.6, 3.0]), 1.0).unwrap().0);
        let far = i64::from(ear.hear(k, Some([0.0, 1.6, 8.0]), 1.0).unwrap().0);
        let feet = i64::from(ear.hear(cue::STEP, None, 0.5).unwrap().0);
        assert!(own == 1_000 && near > 700 && far > 400 && feet > 100);
        let mut sum = alloc::vec![0i64; at(20 * interval + 1_000)];
        let mut add = |pcm: &[i16], strength: i64, from: usize| {
            for (v, s) in sum[from..].iter_mut().zip(pcm) {
                *v += i64::from(*s) * strength;
            }
        };
        for shot_no in 0..20 {
            let t = shot_no * interval;
            let take = |k: usize| &shots[(shot_no + k) % shots.len()];
            add(take(0), own, at(t));
            add(take(1), near, at(t + 20));
            add(take(2), far, at(t + 50));
            if shot_no % 4 == 0 {
                add(step, feet, at(t));
            }
        }
        let peak = sum.iter().map(|v| v.abs()).max().unwrap();
        assert!(peak > ceiling / 2, "weapon {weapon}: a loud moment");
        assert!(
            peak < ceiling,
            "weapon {weapon}: {} % of what the client lets through",
            peak * 100 / ceiling
        );
    }
}

/// Granskning 0051, uppföljning (fynd 12): the sound of a purchase is
/// heard for a purchase, once, and for nothing else that happens to the
/// player's money. Money the room gives is none; and when a match ends
/// and the next begins, with everyone's money back at what a match
/// begins with, less than the player had and in the time to buy,
/// nothing was bought and nothing is heard of it.
#[test]
fn review_0051_a_purchase_is_heard_and_a_new_match_is_not_one() {
    use crate::sound::cue;
    use arena_rules::START_MONEY;
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.round_trip(&mut c, 10_000);
    assert!(c.world.phase == Phase::Freeze && c.may_buy());
    let turns = |net: &mut Net, c: &mut Client, mut now: i64| {
        let mut bought = 0;
        for _ in 0..6 {
            now += 40;
            now = net.round_trip(c, now);
            bought += c.cues.iter().filter(|q| q.kind == cue::BUY).count();
            c.cues.clear();
        }
        (now, bought)
    };
    // A purchase.
    c.buy(weapons::gear::VEST);
    let (after, bought) = turns(&mut net, &mut c, now);
    now = after;
    assert_eq!(
        c.me().unwrap().money,
        START_MONEY - weapons::gear::VEST_PRICE
    );
    assert_eq!(bought, 1, "a purchase is heard once");
    // Money given.
    net.room.fig[net.slot].money = 9_000;
    let (after, bought) = turns(&mut net, &mut c, now);
    now = after;
    assert_eq!((c.me().unwrap().money, bought), (9_000, 0));
    // The match ends, and the next begins.
    let matches = net.room.matches;
    net.room.phase = Phase::MatchEnd;
    net.room.phase_end = net.room.t;
    let (after, bought) = turns(&mut net, &mut c, now);
    now = after;
    assert_ne!(net.room.matches, matches, "a new match");
    assert!(c.world.phase == Phase::Freeze && c.may_buy());
    assert_eq!(c.me().unwrap().money, START_MONEY, "less than before");
    assert_eq!(bought, 0, "a new match is no purchase");
    // And a purchase in it is heard as ever.
    c.buy(weapons::gear::VEST);
    let (_, bought) = turns(&mut net, &mut c, now);
    assert_eq!(bought, 1);
}

// ---- granskning 0052 (docs/reviews/0052-arena-2.md) -------------------------
//
// Written by the reviewer of PR 52, who did not write the page. The page
// itself is run here, whole: `Page` against the SDK's stand-in for the
// client (`vy_sdk::mock`, which refuses what the client refuses and keeps
// what was drawn) and a room of the rules that answers its requests. A
// test that is red on the branch as reviewed is ignored and names its
// finding.

use arena_rules::{mode, Setup};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Window};

/// The page at a table of its own: the client's stand-in, and a server
/// with rooms of the rules by their codes.
struct Table {
    page: crate::Page,
    /// The page's clock, and the frames run.
    now: i64,
    frames: u32,
    /// The rooms by their codes, each with when it was opened and the
    /// place of the page's player in it.
    rooms: Vec<(std::string::String, State, i64, usize)>,
    /// The room the page is in.
    at: Option<usize>,
    /// What the server answers a request to come in with, if not a room:
    /// a status.
    refuse_join: Option<i32>,
    /// What the server keeps under the player's account, when it is an
    /// ID service that keeps things for its pages (Arena 17); none when
    /// it is not, and answers the page's nonce with 404.
    keeping: Option<Vec<u8>>,
    /// Every address the page asked, in order.
    urls: Vec<std::string::String>,
    /// The server answers nothing.
    silent: bool,
    /// The codes the page has asked for, in order.
    asked: Vec<std::string::String>,
    /// The rooms opened to be listed (`LISTED`), by code.
    shown: Vec<std::string::String>,
    locked: bool,
    /// What was drawn: the most meshes in a frame, the most rectangles
    /// that cover the window without being opaque in one, the frames
    /// with more than one such, and what the page said it would not do.
    most_meshes: usize,
    /// What the last frame drew, when asked to keep it.
    keep_ops: bool,
    last_ops: Vec<Op>,
    most_veils: usize,
    frames_with_veils: u32,
    refused: Vec<std::string::String>,
}

const W: f32 = 1280.0;
const H: f32 = 800.0;

impl Table {
    fn new() -> Table {
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.net = true;
            h.caps.storage = true;
        });
        Self::open()
    }

    /// The page begun with settings kept at an earlier visit: how quick
    /// the mouse is (1 to 100), how loud the sound (0 to 100), whether
    /// the mouse is turned round. (`menu::Menu::blob`: the version, the
    /// three, the game, the map, the bots, and a name of no length.)
    fn kept(sense: u8, volume: u8, inverted: bool) -> Table {
        Self::with_store(&[1, sense, volume, u8::from(inverted), 0, 0, 2, 0])
    }

    /// The page begun in a client of its own with `bytes` in the store
    /// under the page's key.
    fn with_store(bytes: &[u8]) -> Table {
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.net = true;
            h.caps.storage = true;
            h.state.insert(b"arena".to_vec(), bytes.to_vec());
        });
        Self::open()
    }

    /// The page begun in the client as it stands.
    fn open() -> Table {
        let page = crate::Page::init(
            Window {
                width: W,
                height: H,
                scale: 1.0,
            },
            3,
        )
        .unwrap();
        Table {
            page,
            now: 1_000,
            frames: 0,
            rooms: Vec::new(),
            at: None,
            refuse_join: None,
            keeping: None,
            urls: Vec::new(),
            silent: false,
            asked: Vec::new(),
            shown: Vec::new(),
            locked: false,
            most_meshes: 0,
            keep_ops: false,
            last_ops: Vec::new(),
            most_veils: 0,
            frames_with_veils: 0,
            refused: Vec::new(),
        }
    }

    /// The room the page is in.
    fn room(&mut self) -> &mut State {
        &mut self.rooms[self.at.expect("in a room")].1
    }

    fn slot(&self) -> usize {
        self.rooms[self.at.expect("in a room")].3
    }

    /// What the page asked the client for is answered: the mouse lock,
    /// and its requests to the server.
    fn serve(&mut self) {
        for on in mock::with(|h| core::mem::take(&mut h.lock_calls)) {
            if on == 1 && !self.locked && mock::with(|h| h.lock_refusal) == 0 {
                self.locked = true;
                self.page.event(Event::PointerLock {
                    locked: true,
                    why: 0,
                });
            } else if on == 0 && self.locked {
                self.locked = false;
                self.page.event(Event::PointerLock {
                    locked: false,
                    why: lock::BY_PAGE,
                });
            }
        }
        if self.silent {
            return;
        }
        let open: Vec<(i32, std::string::String, Vec<u8>)> = mock::with(|h| {
            h.fetches
                .iter()
                .filter(|f| f.answer.is_none())
                .map(|f| (f.id, f.url.clone(), f.body.clone()))
                .collect()
        });
        for (id, url, body) in open {
            self.urls.push(url.clone());
            let (status, answer) = self.answer(&url, &body);
            mock::with(|h| h.answer_fetch(id, answer.clone()));
            self.page.event(Event::FetchDone {
                request: id,
                status,
                bytes: answer.len() as i32,
            });
        }
    }

    /// What the server answers: as `vy-room` does, with Arena's rules as
    /// the room.
    fn answer(&mut self, url: &str, body: &[u8]) -> (i32, Vec<u8>) {
        let now = self.now;
        if url.ends_with("/join") {
            // The length, and whether the room may be counted (`LISTED`):
            // the page says so of its open rooms, which are those with no
            // host here.
            let n = usize::from(body[0] & !crate::LISTED);
            let code = std::string::String::from_utf8_lossy(&body[1..1 + n]).into_owned();
            self.asked.push(code.clone());
            let shown = body[0] & crate::LISTED != 0;
            if let Some(status) = self.refuse_join {
                return (status, Vec::new());
            }
            let said = &body[1 + n..];
            let (setup, name) = wire::read_join(said);
            let k = match self.rooms.iter().position(|r| r.0 == code) {
                Some(k) => k,
                None => {
                    let mut room = State::new();
                    room.open(7 + self.rooms.len() as u64);
                    // (The trials here of the last one standing were made
                    // on Staden: a room that opened on Fabriken turns to
                    // Fjället for that game since Arena 30.)
                    if code.starts_with("SIST") {
                        room.map = staden();
                    }
                    self.rooms.push((code.clone(), room, now, 0));
                    if shown {
                        self.shown.push(code.clone());
                    }
                    self.rooms.len() - 1
                }
            };
            let (_, room, opened, slot) = &mut self.rooms[k];
            room.advance(now - *opened);
            let Some(i) =
                room.join_seat(name, setup, wire::join_is_open(said), wire::join_seat(said))
            else {
                return (503, Vec::new());
            };
            // (What these trials hold to is what every faction has:
            // the weapons and the pistol of before Arena 25.)
            room.without_factions();
            *slot = i;
            self.at = Some(k);
            let mut answer = vec![0x11u8; 16];
            answer.push(i as u8);
            answer.push(code.len() as u8);
            answer.extend_from_slice(code.as_bytes());
            (200, answer)
        } else if url.ends_with("/list") {
            // The rooms, as `vy-room` lists them: only those opened to be
            // listed, here those with no host and those opened so
            // (granskning 0064, fynd 1), each with what it says of
            // itself.
            assert!(body.is_empty(), "a list is asked for with nothing");
            let mut answer = vec![0u8];
            for (code, room, opened, _) in &mut self.rooms {
                if room.host().is_some() && !self.shown.contains(code) {
                    continue;
                }
                room.advance(now - *opened);
                let mut info = [0u8; wire::INFO_BYTES];
                wire::write_info(room, &mut info);
                answer[0] += 1;
                answer.push(code.len() as u8);
                answer.extend_from_slice(code.as_bytes());
                answer.push(room.people() as u8);
                answer.push(info.len() as u8);
                answer.extend_from_slice(&info);
            }
            (200, answer)
        } else if url.ends_with("/sync") {
            let Some(k) = self.at else {
                return (410, Vec::new());
            };
            let (_, room, opened, slot) = &mut self.rooms[k];
            room.advance(now - *opened);
            let slot = *slot;
            let _ = wire::read_ask(&body[16..], |i| room.input(slot, i));
            let mut view = [0u8; wire::MAX_VIEW];
            let n = wire::write_view(room, slot as u8, &mut view);
            (200, view[..n].to_vec())
        } else if url.ends_with("/_vy/id/nonce") {
            // The ID service's nonce, and what a password costs: the
            // nonce is sevens, here.
            match &self.keeping {
                None => (404, Vec::new()),
                Some(_) => {
                    let mut a = vec![1u8];
                    a.extend_from_slice(&[7u8; 88]);
                    a.extend_from_slice(&[0u8; 12]);
                    (200, a)
                }
            }
        } else if url.ends_with("/_vy/keep/arena/open") {
            // A session, its token fives, and what is kept.
            let Some(kept) = &self.keeping else {
                return (404, Vec::new());
            };
            assert_eq!(body[0], 1);
            assert_eq!(&body[1..89], &[7u8; 88][..], "the nonce signed");
            let mut a = vec![1u8];
            a.extend_from_slice(&[5u8; 32]);
            a.extend_from_slice(&(kept.len() as u16).to_le_bytes());
            a.extend_from_slice(kept);
            (200, a)
        } else if url.ends_with("/_vy/keep/arena/save") {
            assert_eq!(
                &body[..33],
                &[&[1u8][..], &[5u8; 32]].concat()[..],
                "the token"
            );
            self.keeping = Some(body[33..].to_vec());
            (200, vec![1])
        } else {
            if let Some(k) = self.at.take() {
                let (_, room, opened, slot) = &mut self.rooms[k];
                room.advance(now - *opened);
                room.leave(*slot);
            }
            (200, Vec::new())
        }
    }

    /// One frame, 16 ms on: the page draws, and the client refuses
    /// nothing of it.
    fn frame(&mut self) {
        self.now += 16;
        self.frames += 1;
        mock::with(|h| h.now_ms = self.now);
        let drawn = mock::run_frame(&mut self.page, 16);
        let (ops, refusals) = mock::with(|h| {
            let ops = h.frame_ops().to_vec();
            h.ops.clear();
            h.logs.clear();
            (ops, core::mem::take(&mut h.refusals))
        });
        for r in refusals {
            // Storage and the net may be denied a page; what it draws
            // and plays may not be refused.
            if !r.starts_with("state_")
                && !r.starts_with("fetch_")
                && !r.starts_with("pointer_lock")
            {
                self.refused.push(format!("frame {}: {r}", self.frames));
            }
        }
        if let Err(e) = drawn {
            self.refused.push(format!(
                "frame {}: the frame gave {}",
                self.frames,
                e.name()
            ));
        }
        let meshes = ops.iter().filter(|o| matches!(o, Op::Mesh { .. })).count();
        let veils = ops
            .iter()
            .filter(|o| {
                matches!(o, Op::Rect { x, y, w, h, color, .. }
                    if *x <= 0.0 && *y <= 0.0 && x + w >= W && y + h >= H && color & 0xFF != 0xFF)
            })
            .count();
        self.most_meshes = self.most_meshes.max(meshes);
        if self.keep_ops {
            self.last_ops = ops.clone();
        }
        self.most_veils = self.most_veils.max(veils);
        self.frames_with_veils += u32::from(veils > 1);
        self.serve();
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn key(&mut self, code: i32) {
        self.page.event(Event::KeyDown {
            code,
            modifiers: Modifiers::default(),
            repeat: false,
        });
        self.page.event(Event::KeyUp {
            code,
            modifiers: Modifiers::default(),
        });
        self.serve();
    }

    fn click(&mut self, x: f32, y: f32) {
        for down in [true, false] {
            let (button, modifiers) = (button::PRIMARY, Modifiers::default());
            self.page.event(if down {
                Event::PointerDown {
                    x,
                    y,
                    button,
                    modifiers,
                }
            } else {
                Event::PointerUp {
                    x,
                    y,
                    button,
                    modifiers,
                }
            });
        }
        self.serve();
    }

    /// Escape with the mouse locked is the client's: it lets the mouse
    /// go and tells the page (SPEC-E.2.4).
    fn escape_from_lock(&mut self) {
        assert!(self.locked);
        self.locked = false;
        self.page.event(Event::PointerLock {
            locked: false,
            why: lock::BY_USER,
        });
        self.serve();
    }

    /// Escape as the client hands it out: with the mouse locked it is
    /// the client's and lets the mouse go, and the page hears of that
    /// and not of the key (SPEC-E.2.4); with the mouse free it is the
    /// page's key.
    fn escape(&mut self) {
        if self.locked {
            self.escape_from_lock();
        } else {
            self.key(key::ESCAPE);
        }
    }

    /// Escape until the start menu is up: how many presses that took.
    fn escape_to_the_menu(&mut self) -> u32 {
        for presses in 1..=3 {
            self.escape();
            if self.page.menu_shown() == Some(crate::menu::Shown::Start) {
                return presses;
            }
        }
        panic!("three presses of Escape and no start menu");
    }

    /// From the start menu into a room and its round, the mouse locked.
    fn enter_a_room(&mut self) {
        self.frames(70);
        assert_eq!(self.page.menu_shown(), Some(crate::menu::Shown::Start));
        self.key(key::ENTER);
        self.frames(8);
        assert!(self.page.client.live, "in a room");
        self.click(W / 2.0, H / 2.0);
        assert!(self.locked && self.page.locked);
    }
}

/// The text the page drew in the last frame it drew.
fn says(t: &mut Table, what: &str) -> bool {
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let found = mock::with(|h| {
        let found = h
            .frame_ops()
            .iter()
            .any(|o| matches!(o, Op::Text { text, .. } if text.contains(what)));
        h.ops.clear();
        found
    });
    t.serve();
    found
}

/// What a whole game looks like to the client: the page from its start
/// menu into a room of the zone game with bots, through `frames` frames
/// in which the player walks, turns, fires, buys, throws grenades of
/// every kind (at its own feet too, so that it stands in smoke, is
/// blinded and has explosions before its eyes), looks at the score,
/// pauses and comes back. The room keeps the player standing and in
/// grenades, which a room does not do, so that there is something to
/// draw all the while.
fn a_whole_game(frames: u32, seed: u64) -> Table {
    let mut dice = Dice(seed);
    let mut t = Table::new();
    t.frames(70);
    // The zone game.
    t.page.menu.show_setup(Setup {
        mode: mode::ZONES,
        ..Setup::DEFAULT
    });
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    assert_eq!(t.asked, ["ZON1"]);
    t.click(W / 2.0, H / 2.0);
    assert!(t.locked);
    let me = t.slot();
    let (mut bangs, mut clouds, mut blind, mut in_smoke, mut both) =
        (0u32, 0usize, 0u32, 0u32, 0u32);
    let mut held: Vec<i32> = Vec::new();
    for _ in 0..frames {
        let room = t.room();
        if room.fig[me].alive {
            room.fig[me].hp = 100;
            room.fig[me].nades = [1, 1, 1, 0, 0];
        }
        // The keys held: walk about, sneak, duck.
        if dice.one_in(40) {
            held.clear();
            for k in [crate::KEY_W, crate::KEY_A, crate::KEY_D, crate::KEY_S] {
                if dice.one_in(3) {
                    held.push(k);
                }
            }
            if dice.one_in(5) {
                held.push(crate::KEY_CTRL[0]);
            }
            if dice.one_in(5) {
                held.push(crate::KEY_SHIFT[0]);
            }
            if dice.one_in(6) {
                held.push(key::TAB);
            }
            mock::with(|h| h.keys_down = held.clone());
        }
        if t.locked {
            if dice.one_in(6) {
                t.page.event(Event::PointerDelta {
                    dx: dice.below(1_801) as f32 - 900.0,
                    dy: dice.below(1_201) as f32 - 500.0,
                    buttons: 0,
                    modifiers: Modifiers::default(),
                });
            }
            match dice.below(240) {
                0..=7 => t.click(W / 2.0, H / 2.0),
                // A grenade in hand, and thrown when the hand has it.
                8..=13 => {
                    let k = dice.below(3) as i32;
                    t.key(crate::KEY_4 + k);
                    // Down at its own feet half the time.
                    if dice.one_in(2) {
                        t.page.event(Event::PointerDelta {
                            dx: 0.0,
                            dy: 3_000.0,
                            buttons: 0,
                            modifiers: Modifiers::default(),
                        });
                    }
                    t.frames(26);
                    t.click(W / 2.0, H / 2.0);
                }
                14 => t.key(key::SPACE),
                15 => t.key(crate::KEY_R),
                16 => t.key(crate::KEY_1 + dice.below(3) as i32),
                // The shop: buy something, and back.
                17 => {
                    t.key(crate::KEY_B);
                    t.frames(3);
                    t.key(crate::KEY_1 + dice.below(10) as i32);
                    t.frames(3);
                    t.key(crate::KEY_B);
                    t.click(W / 2.0, H / 2.0);
                }
                // The pause menu, and back with Escape.
                18 => {
                    t.escape_from_lock();
                    t.frames(5);
                    t.escape();
                }
                _ => {}
            }
        } else if dice.one_in(20) {
            t.click(W / 2.0, H / 2.0);
        }
        t.frame();
        let c = &t.page.client;
        let room_now = c.room_now(t.now);
        bangs += u32::from(!c.blasts.is_empty());
        clouds = clouds.max(c.world.clouds.iter().filter(|k| k.until > room_now).count());
        let eye = t.page.eye(t.now);
        let (b, s) = (c.blinded(room_now), c.smoke_over(eye.at, room_now));
        blind += u32::from(b > 0.0);
        in_smoke += u32::from(s > 0.0);
        both += u32::from(b > 0.0 && b < 1.0 && s > 0.0 && s < 1.0);
    }
    println!(
        "{} frames: an explosion shown in {bangs}, {clouds} clouds at once, blinded in {blind}, in smoke in {in_smoke}, \
         both half-way in {both}; most meshes {}, most veils {} ({} frames with more than one), {} refused",
        t.frames,
        t.most_meshes,
        t.most_veils,
        t.frames_with_veils,
        t.refused.len()
    );
    assert!(
        bangs > 100 && clouds >= 2 && blind > 100 && in_smoke > 100,
        "it was that game"
    );
    t
}

/// Nothing the page draws in a whole game is refused by the client, and
/// no frame fails: not a mesh (SPEC-D.5.4: the matrix, the tint within 0
/// to 2, the gloss, the flags; SPEC-D.4.3: their number), not a scene,
/// not a play of a sound (SPEC-F.2.4). The author found late that the
/// fire of a bursting grenade was refused and cost the whole frame, and
/// no test drew; this one draws.
#[test]
fn review_0052_the_client_refuses_nothing_the_page_draws_in_a_whole_game() {
    let t = a_whole_game(9_000, 52);
    assert!(
        t.refused.is_empty(),
        "{} refused: {:?}",
        t.refused.len(),
        &t.refused[..t.refused.len().min(5)]
    );
    // Far from what a list holds (SPEC-D.4.3: 4 096).
    assert!(
        t.most_meshes > 150 && t.most_meshes < 1_000,
        "{}",
        t.most_meshes
    );
}

/// A frame is drawn within the client's budget for drawing (SPEC-5.3.3)
/// only with room to spare, and the page has little: the world costs 40
/// to 60 % of it where the cases measure it, and a rectangle over the
/// whole window that is not opaque costs 24 % more (16 units a pixel
/// against 64 a pixel for everything). The page lays up to three of
/// them over the world at once: the grey of smoke about the eye, the
/// light of an explosion near by, and the white of a blinding grenade as
/// it fades. Two are too many wherever the world costs more than half
/// the budget: the client then leaves out the rest of the frame, the
/// whole screen of numbers with it, and stops the page at the second
/// such frame in a row.
///
/// Held here: no frame of a whole game has more than one. What cannot
/// be held here, since nothing is rasterized natively: that one of them
/// and the puffs of a cloud at arm's length fit together (they do not:
/// see the review).
#[test]
fn review_0052_no_frame_lays_two_sheets_that_are_not_opaque_over_the_window() {
    let t = a_whole_game(9_000, 52);
    assert!(
        t.most_veils <= 1,
        "as many as {} at once, and more than one in {} of {} frames",
        t.most_veils,
        t.frames_with_veils,
        t.frames
    );
}

/// An explosion is shown for [`crate::client::BLAST_MS`] and no longer,
/// whether the server answers meanwhile or not. The page forgets one
/// only when an answer comes (`Client::happenings`), and draws it for as
/// long as it remembers it, with a size worked out from its age: a
/// second without an answer, and the fire is a red ball six metres wide
/// with a black one about it; they grow until an answer comes.
#[test]
fn review_0052_an_explosion_is_over_when_its_time_is_whatever_the_server_says() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    // A bursting grenade goes off ten metres from the player.
    let room = t.room();
    let p = room.fig[me].pos(room.t);
    room.nades[0] = arena_rules::nade::Nade {
        kind: arena_rules::nade::HE,
        by: me as u8,
        team: room.fig[me].team,
        id: 1,
        p: (p.0, p.1 + 10 * M, arena_rules::nade::R),
        v: (0, 0, 0),
        step_at: i64::MAX,
        fuse: room.t + 40,
    };
    t.frames(6);
    assert_eq!(t.page.client.blasts.len(), 1, "it is shown");
    // The server says nothing for a second and a half.
    t.silent = true;
    t.frames(((crate::client::BLAST_MS + 1_000) / 16) as u32);
    assert!(
        t.page.client.blasts.is_empty(),
        "shown still, {} ms old",
        t.now - t.page.client.blasts[0].since
    );
}

/// No way through the menus leaves the player without a way on: a
/// server that does not answer, a room that is full, every open room
/// full, a net the page may not use, a mouse the client takes back or
/// will not lock, a room that has forgotten the player. Escape leads
/// back from everywhere but the start menu, where there is nowhere to
/// go back to.
#[test]
fn review_0052_no_way_through_the_menus_leaves_the_player_stuck() {
    use crate::menu::Shown;
    // A server that never answers the request to come in: the page says
    // it is on its way, for as long as it takes, and Escape leads back.
    let mut t = Table::new();
    t.silent = true;
    t.frames(70);
    assert_eq!(t.page.menu_shown(), Some(Shown::Start));
    t.escape();
    assert_eq!(
        t.page.menu_shown(),
        Some(Shown::Start),
        "nowhere to go back to"
    );
    t.key(key::ENTER);
    assert!(
        t.locked,
        "the mouse is asked for at the press that chose the room"
    );
    t.frames(60 * 20);
    assert_eq!(t.page.menu_shown(), None);
    assert!(says(&mut t, "Ansluter") && says(&mut t, "Escape: tillbaka till menyn"));
    // (Arena 10: besides, the start menu asked once how many play in
    // the open rooms.)
    assert_eq!(
        mock::with(|h| h
            .fetches
            .iter()
            .filter(|f| f.url.ends_with("/join"))
            .count()),
        1,
        "one request, and no more for waiting"
    );
    // Escape leads back: the first lets the mouse go, which is the
    // client's doing, and the second is the page's.
    assert!(t.escape_to_the_menu() <= 2);
    assert!(!t.locked && !t.page.locked);
    // The answer that comes late is nobody's: the page stays in its menu.
    t.silent = false;
    t.frames(3);
    assert_eq!(t.page.menu_shown(), Some(Shown::Start));
    assert!(!t.page.client.live && t.page.code.is_empty());
    assert_eq!(
        mock::with(|h| h.fetches.len()),
        0,
        "and it is read to its end"
    );
    // And then in, as if nothing had been.
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live);

    // A room of one's own that is full: back in the menu, which says so.
    let mut t = Table::new();
    t.frames(70);
    t.refuse_join = Some(503);
    t.page.menu.set_code("katt");
    t.page.enter(true, t.now);
    t.frames(5);
    assert_eq!(t.asked, ["KATT"]);
    assert_eq!(t.page.menu_shown(), Some(Shown::Start));
    assert!(says(&mut t, "Det är fullt just nu."));
    assert!(!t.locked && !t.page.locked, "in the menu the mouse is free");
    // Every open room full: the next one, as far as they go, and then
    // the menu, which says so.
    t.asked.clear();
    t.key(key::ENTER);
    t.frames(40);
    assert_eq!(
        t.asked,
        ["UT1", "UT2", "UT3", "UT4", "UT5", "UT6", "UT7", "UT8", "UT9"]
    );
    assert_eq!(t.page.menu_shown(), Some(Shown::Start));
    assert!(says(&mut t, "Det är fullt just nu."));
    assert!(!t.locked && !t.page.locked);
    // Any other answer: the menu, and why.
    for (status, why) in [
        (404, "inga rum"),
        (500, "inte som väntat"),
        (-7, "Ingen kontakt"),
    ] {
        t.refuse_join = Some(status);
        t.key(key::ENTER);
        t.frames(5);
        assert_eq!(t.page.menu_shown(), Some(Shown::Start), "{status}");
        assert!(says(&mut t, why), "{status}: {why}");
        assert!(!t.locked && !t.page.locked, "{status}");
    }
    t.refuse_join = None;
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live && t.locked, "in, and with the mouse");

    // A client that does not give the mouse at that press: into the
    // room all the same, and the next click asks again.
    let mut t = Table::new();
    t.frames(70);
    mock::with(|h| h.lock_refusal = vy_sdk::VyError::Gesture.code());
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live && !t.locked);
    assert!(says(&mut t, "Klicka för att spela"));
    mock::with(|h| h.lock_refusal = 0);
    t.click(W / 2.0, H / 2.0);
    assert!(t.locked);

    // A net the page may not use: it says so and tries again; Escape
    // leads back; and when the user lets it, it is in at once.
    let mut t = Table::new();
    mock::with(|h| h.caps.net = false);
    t.frames(70);
    t.key(key::ENTER);
    t.frames(5);
    assert!(t.page.denied && t.page.menu_shown().is_none());
    assert!(says(&mut t, "Arena behöver nå sin server"));
    assert!(t.escape_to_the_menu() <= 2);
    assert!(!t.locked && !t.page.locked);
    assert!(says(&mut t, "Sidan får inte nå sin server"));
    t.key(key::ENTER);
    t.frames(5);
    mock::with(|h| h.caps.net = true);
    t.page.event(Event::Capability {
        cap: vy_sdk::event::Capability::Net,
        granted: true,
    });
    t.frames(8);
    assert!(t.page.client.live && !t.page.denied);

    // In a room. The client takes the mouse back (another window): the
    // pause menu; its first button, or Escape, goes back to the game.
    let mut t = Table::new();
    t.enter_a_room();
    t.locked = false;
    t.page.event(Event::PointerLock {
        locked: false,
        why: lock::BY_CLIENT,
    });
    t.frames(2);
    assert_eq!(
        t.page.menu_shown(),
        Some(Shown::Pause { host: false }),
        "an open room has no host"
    );
    t.escape();
    assert!(t.page.menu_shown().is_none() && t.locked);
    // Escape under the lock is the client's, and brings the pause menu.
    t.escape_from_lock();
    assert!(t.page.paused);
    // A click beside the menu goes back too.
    t.click(4.0, H - 4.0);
    assert!(t.page.menu_shown().is_none() && t.locked);
    // A client that will not lock the mouse now: no menu in the way, and
    // the next click asks again.
    t.escape_from_lock();
    mock::with(|h| h.lock_refusal = vy_sdk::VyError::Gesture.code());
    t.escape();
    assert!(t.page.menu_shown().is_none() && !t.locked);
    assert!(says(&mut t, "Klicka för att spela"));
    mock::with(|h| h.lock_refusal = 0);
    t.click(W / 2.0, H / 2.0);
    assert!(t.locked);
    // The shop keeps the mouse: it is worked with a pointer of the page's
    // own, and its key shuts it again. Nothing in it asks for a click to
    // play on.
    t.key(crate::KEY_B);
    assert!(t.page.shop && t.locked && !t.page.paused);
    t.key(crate::KEY_B);
    assert!(!t.page.shop && t.locked && t.page.menu_shown().is_none());
    // Escape with the shop open is the client's too: the pause menu, and
    // the shop is shut.
    t.key(crate::KEY_B);
    t.escape_from_lock();
    assert!(t.page.paused && !t.page.shop);
    t.escape();
    assert!(t.page.menu_shown().is_none() && t.locked);
    // From the pause menu out of the room, to the start menu; the room
    // is told.
    t.escape_from_lock();
    assert!(t.page.paused);
    t.page.leave(t.now);
    t.serve();
    assert_eq!(t.page.menu_shown(), Some(Shown::Start));
    assert!(t.at.is_none(), "the room was told");
    assert!(!t.page.client.live && !t.locked);

    // A room that has forgotten the player (410): the page comes in
    // anew by itself.
    let mut t = Table::new();
    t.enter_a_room();
    t.at = None;
    t.frames(12);
    assert!(t.at.is_some() && t.page.client.live, "in again");
    assert_eq!(t.asked, ["UT1", "UT1"]);
    // A server gone quiet: the page keeps what it has, and the player
    // can still leave by the pause menu.
    t.silent = true;
    t.frames(60 * 15);
    t.escape_from_lock();
    assert!(t.page.paused);
    t.page.leave(t.now);
    assert_eq!(t.page.menu_shown(), Some(Shown::Start));
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// What the page keeps between visits is taken up again as it was kept,
/// and whatever else lies in the store under its key is taken for what
/// it can be: no rubbish there stops the page, puts a setting outside
/// what its control goes to, or is drawn so that the client refuses it.
#[test]
fn review_0052_what_is_kept_is_taken_up_and_rubbish_in_the_store_is_not() {
    // Kept and taken up.
    let mut t = Table::new();
    t.frames(3);
    t.page.menu.sense_step(true);
    t.page.menu.sense_step(true);
    t.page.menu.show_setup(Setup {
        mode: mode::ZONES,
        map: 2,
        bots: 2,
        fill: true,
        takeover: true,
    });
    let (sense, setup) = (t.page.menu.sense_shown(), t.page.menu.setup());
    t.page.menu.keep();
    let kept = mock::with(|h| h.state.get(&b"arena"[..]).cloned()).expect("kept");
    let mut again = Table::with_store(&kept);
    assert_eq!(
        (again.page.menu.sense_shown(), again.page.menu.setup()),
        (sense, setup)
    );
    again.frames(3);
    assert!(again.refused.is_empty());
    // A page that may keep nothing goes on as if nothing were kept.
    mock::reset();
    crate::skar_tests::hand_over();
    mock::with(|h| h.caps.net = true);
    let mut none = Table::open();
    none.page.menu.sense_step(false);
    none.page.menu.keep();
    none.frames(3);
    assert!(none.refused.is_empty());
    assert!(mock::with(|h| h.state.is_empty()));
    // Rubbish: what was kept with bytes changed, cut short and drawn
    // out, and bytes that were never kept.
    let mut dice = Dice(8);
    for round in 0..600u32 {
        let mut b = match round % 3 {
            0 => kept.clone(),
            1 => (0..dice.below(90)).map(|_| dice.below(256) as u8).collect(),
            _ => {
                let mut b = vec![1u8];
                b.extend((0..7 + dice.below(60)).map(|_| dice.below(256) as u8));
                b
            }
        };
        if round % 3 == 0 {
            for _ in 0..1 + dice.below(4) {
                let at = dice.below(b.len() as u64) as usize;
                b[at] = dice.below(256) as u8;
            }
            b.truncate(1 + dice.below(b.len() as u64 + 20) as usize);
        }
        // A name of signs no key writes, now and then.
        if round % 7 == 0 && b.len() >= 8 {
            b.truncate(8);
            b[0] = 1;
            let name = [
                "\u{0}\u{1}\n",
                "\t\r\u{7f}",
                "\u{202e}abc",
                "a\u{0}b",
                "💣💣💣💣",
            ][dice.below(5) as usize];
            b[7] = name.len() as u8;
            b.extend_from_slice(name.as_bytes());
        }
        let mut t = Table::with_store(&b);
        let m = &t.page.menu;
        assert!((1..=100).contains(&m.sense_shown()), "{b:?}");
        assert!((crate::menu::SENSE_LEAST..=crate::menu::SENSE_MOST + 1e-6).contains(&m.sense()));
        assert!((0.0..=1.0).contains(&m.volume()), "{b:?}");
        assert_eq!(m.setup(), m.setup().clean(), "{b:?}");
        t.frames(2);
        assert!(t.refused.is_empty(), "{b:?}: {:?}", t.refused);
        // And into a room with it, name and all.
        if round % 40 == 0 {
            t.frames(70);
            t.key(key::ENTER);
            t.frames(8);
            assert!(t.page.client.live, "{b:?}");
            assert!(t.refused.is_empty(), "{b:?}: {:?}", t.refused);
        }
    }
}

/// The settings do what they say. The sound is as loud as its control
/// says: silent at nothing, and at half each play is half as strong as
/// at full. The mouse pulled back looks down, and up when it is turned
/// round. Quicker is quicker.
#[test]
fn review_0052_the_settings_do_what_they_say() {
    let heard = |volume: u8| {
        let mut t = Table::kept(44, volume, false);
        assert_eq!(t.page.menu.volume(), f32::from(volume) / 100.0);
        t.enter_a_room();
        // (Once every sound is made: the models of the room's map come
        // first, and it may not be the one the page began with. Twice
        // as many frames since the takes are at 48 000 a second, and more
        // since a match's factions are dressed before the sounds, Arena
        // 24, and the factions' own weapons' shots, Arena 25.)
        for _ in 0..1_200 {
            if t.page.bank.done() {
                break;
            }
            t.frame();
        }
        assert!(t.page.bank.done());
        // (Nobody else heard: the others out. Since Arena 25 these trials
        // are without factions, and an infiltrator's quiet steps were
        // under what is played.)
        let me = t.slot();
        for (j, f) in t.room().fig.iter_mut().enumerate() {
            if j != me {
                f.alive = false;
            }
        }
        t.frames(2);
        mock::with(|h| h.plays.clear());
        t.page.client.cues.clear();
        // The same things to hear, at this loudness.
        for kind in [
            crate::sound::cue::SHOT + 1,
            crate::sound::cue::BOOM,
            crate::sound::cue::DRAW,
        ] {
            t.page.client.cues.push(crate::client::Cue {
                kind,
                at: None,
                gain: 1.0,
            });
        }
        t.frame();
        mock::with(|h| h.plays.clone())
    };
    let (full, half, none) = (heard(100), heard(50), heard(0));
    assert_eq!(full.len(), 3, "{full:?}");
    assert_eq!(half.len(), 3);
    for (f, h) in full.iter().zip(&half) {
        assert!(f.1 > 300, "{f:?}");
        assert!(
            (h.1 * 2 - f.1).abs() <= 2 && (h.2 * 2 - f.2).abs() <= 2,
            "{f:?} {h:?}"
        );
    }
    assert!(none.iter().all(|p| p.1 == 0 && p.2 == 0), "{none:?}");

    let looks = |inverted: bool, sense: u8| {
        let mut t = Table::kept(sense, 80, inverted);
        assert_eq!(t.page.menu.inverted(), inverted);
        t.enter_a_room();
        let (yaw, pitch) = (t.page.client.yaw, t.page.client.pitch);
        t.page.event(Event::PointerDelta {
            dx: 100.0,
            dy: 100.0,
            buttons: 0,
            modifiers: Modifiers::default(),
        });
        (t.page.client.yaw - yaw, t.page.client.pitch - pitch)
    };
    let (plain, inverted, quick) = (looks(false, 44), looks(true, 44), looks(false, 60));
    assert!(plain.0 > 0.0 && plain.1 < 0.0, "right and down: {plain:?}");
    assert_eq!(
        (inverted.0, inverted.1),
        (plain.0, -plain.1),
        "the same, and up"
    );
    assert!(quick.0 > plain.0 * 1.3, "{quick:?}");
}

/// The keys. With the shop open digits buy and take nothing in hand;
/// with it shut 4, 5 and 6 take the grenades and buy nothing. Ctrl ducks
/// and Shift sneaks, in the room as on the page. A grenade is thrown by
/// the left button once the hand has it, and the weapon is back.
#[test]
fn review_0052_the_keys_do_one_thing_each() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    // Into the round, with money and one grenade of each.
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    t.room().fig[me].money = 5_000;
    t.room().fig[me].nades = [1, 1, 1, 0, 0];
    t.frames(10);
    assert!(t.page.client.has_nade(0) && t.page.client.may_buy());
    // The shop open: 3 and 2 buy the second thing of the third group,
    // the rifle (as 4 alone did before Arena 5 gave the shop groups).
    t.key(crate::KEY_B);
    assert!(t.page.shop);
    t.key(crate::KEY_1 + 2);
    t.key(crate::KEY_1 + 1);
    t.frames(10);
    let f = t.room().fig[me];
    assert_eq!(f.primary, weapons::RIFLE, "bought");
    assert_eq!(f.nade_in_hand(), None, "and no grenade taken");
    assert_eq!(f.money, 5_000 - weapons::get(weapons::RIFLE).price);
    // 5 and 3: the smoke grenade, which it has: nothing bought (0 was
    // that before).
    t.key(crate::KEY_1 + 4);
    t.key(crate::KEY_1 + 2);
    t.frames(10);
    assert_eq!(t.room().fig[me].money, f.money);
    t.key(crate::KEY_B);
    t.click(W / 2.0, H / 2.0);
    assert!(!t.page.shop && t.locked);
    // The shop shut: 5 takes the blinding grenade, and buys nothing.
    t.key(crate::KEY_4 + 1);
    t.frames(10);
    let f = t.room().fig[me];
    assert_eq!(f.nade_in_hand(), Some(arena_rules::nade::FLASH));
    assert_eq!(
        (f.primary, f.money),
        (weapons::RIFLE, 5_000 - weapons::get(weapons::RIFLE).price)
    );
    // The left button throws it when the hand has it, and not before:
    // a click as it is taken throws nothing, on the page as in the room.
    t.click(W / 2.0, H / 2.0);
    assert_eq!(
        t.page.client.nade_in_hand(),
        Some(arena_rules::nade::FLASH),
        "not yet"
    );
    t.frames(3);
    assert_eq!(t.room().fig[me].nades, [1, 1, 1, 0, 0]);
    // And then the rifle is back.
    t.frames(30);
    t.click(W / 2.0, H / 2.0);
    t.frames(10);
    let f = t.room().fig[me];
    assert_eq!(
        (f.nades, f.hand),
        ([1, 0, 1, 0, 0], 0),
        "thrown, the rifle in hand"
    );
    assert_eq!(t.page.client.hand, 0);
    // Ctrl ducks and Shift sneaks.
    mock::with(|h| h.keys_down = vec![crate::KEY_W, crate::KEY_CTRL[0]]);
    t.frames(30);
    let f = t.room().fig[me];
    assert!(f.moving && f.duck && !f.walking, "ducking along");
    assert!(f.body(t.room().t).ducked);
    mock::with(|h| h.keys_down = vec![crate::KEY_W, crate::KEY_SHIFT[0]]);
    t.frames(40);
    let f = t.room().fig[me];
    assert!(f.moving && f.walking && !f.duck, "sneaking");
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// `docs/EXEMPEL.md` and the instructions of the trial build say that
/// the mouse is locked when the player comes into a room. It is not: the
/// page is in the room with the mouse free and "Klicka för att spela" on
/// the screen, and locks at the next click. The page could ask for the
/// lock at the press that chose the room (a lock is given within a
/// second of a press, SPEC-E.2.1), or the texts could say what happens;
/// whichever is chosen, this test or the texts go.
#[test]
fn review_0052_the_mouse_is_locked_when_the_player_comes_into_a_room() {
    let mut t = Table::new();
    t.frames(70);
    // "Spela nu", by its key and by a click where the button is.
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    assert!(
        t.locked,
        "in the room with the mouse free; the page says \"Klicka för att spela\": {}",
        says(&mut t, "Klicka för att spela")
    );
}

// ---- granskning 0052, efter rättningarna (c0d0fa6) --------------------------

/// "Play now" goes into an open room of the chosen game and past every
/// room under an open room's code that is not one: a room somebody made
/// by hand under that code, and an open room of the other game that a
/// page of somebody's own opened there. The player ends up in the next
/// code, in an open room without a host that plays what every open room
/// of its game plays. Before the mending of finding 5 the player was let
/// into whatever the first code held.
#[test]
fn review_0052_play_now_goes_past_rooms_that_are_not_open_rooms_of_its_game() {
    let odd = Setup {
        mode: mode::OUT,
        map: 2,
        bots: 2,
        fill: false,
        takeover: true,
    };
    let zones = Setup {
        mode: mode::ZONES,
        ..Setup::DEFAULT
    };
    let mut t = Table::new();
    // `UT1` is somebody's own room, `UT2` an open room of the zone game.
    for (k, (code, setup, open)) in [("UT1", odd, false), ("UT2", zones, true)]
        .into_iter()
        .enumerate()
    {
        let mut room = State::new();
        room.open(40 + k as u64);
        room.join_as(b"Annan", Some(setup), open).unwrap();
        t.rooms.push((code.into(), room, t.now, 0));
    }
    t.frames(70);
    t.key(key::ENTER);
    t.frames(12);
    // (After granskning 0064 the server counts only open rooms: `UT2`, one
    // there, is tried first, and `UT1` not at all.)
    assert_eq!(t.asked, ["UT2", "UT3"]);
    assert!(t.page.client.live && t.locked);
    assert_eq!(t.page.code, "UT3");
    let room = t.room();
    assert!(room.public && room.host().is_none());
    assert_eq!(room.setup, Setup::DEFAULT);
    assert_eq!(room.people(), 1);
    // Nobody came into the two rooms it went past.
    assert_eq!((t.rooms[0].1.people(), t.rooms[1].1.people()), (1, 1));
    // The next one who plays now comes into the same open room, and one
    // who writes its code by hand does too; one who plays the zone game
    // now goes to the open room of that.
    let room = t.room();
    assert!(room.join_as(b"Bo", Some(Setup::DEFAULT), true).is_some());
    assert!(room.join_as(b"Cy", Some(odd), false).is_some());
    assert_eq!((room.people(), room.setup), (3, Setup::DEFAULT));
    assert!(t.rooms[1].1.join_as(b"Di", Some(zones), true).is_some());

    // All nine codes of a game taken: the menu says that it is full, as
    // it does when they are full of players, and the mouse is free.
    let mut t = Table::new();
    for k in 1..=9u64 {
        let mut room = State::new();
        room.open(k);
        room.join_as(b"Annan", Some(odd), false).unwrap();
        t.rooms.push((format!("UT{k}"), room, t.now, 0));
    }
    t.frames(70);
    t.key(key::ENTER);
    t.frames(40);
    assert_eq!(t.asked.len(), 9);
    assert_eq!(t.page.menu_shown(), Some(crate::menu::Shown::Start));
    assert!(says(&mut t, "Det är fullt just nu.") && !t.locked);
    // The other game is not shut by that.
    t.page.menu.show_setup(zones);
    t.key(key::ENTER);
    t.frames(12);
    assert!(t.page.client.live);
    assert_eq!(t.page.code, "ZON1");
}

/// The mouse is asked for at the press that chooses a room (finding 7).
/// When the page may not reach its server there is no room to come
/// into, and the screen tells the player to change that in the address
/// field: the mouse is free for it. As it is, the page holds the mouse
/// on that screen until the player presses Escape.
#[test]
fn review_0052_the_mouse_is_free_while_the_page_may_not_reach_its_server() {
    let mut t = Table::new();
    mock::with(|h| h.caps.net = false);
    t.frames(70);
    t.key(key::ENTER);
    t.frames(5);
    assert!(t.page.denied);
    assert!(says(&mut t, "ändrar du det i adressfältet"));
    assert!(
        !t.locked,
        "the mouse is locked on the screen that asks for a click in the address field"
    );
}

/// On the way into a room the page says "Escape: tillbaka till menyn".
/// With the mouse locked, as it now is from the press that chose the
/// room, the first Escape is the client's and only lets the mouse go
/// (SPEC-E.2.4): the page hears that the user took the mouse back, and
/// stays where it is, saying the same. That press is the player's wish
/// to go back; a second one should not be needed.
#[test]
fn review_0052_escape_on_the_way_into_a_room_leads_back_at_once() {
    let mut t = Table::new();
    t.silent = true;
    t.frames(70);
    t.key(key::ENTER);
    t.frames(120);
    assert!(t.locked && says(&mut t, "Escape: tillbaka till menyn"));
    assert_eq!(t.escape_to_the_menu(), 1, "presses of Escape to come back");
}

/// The meshes of the frame the page draws next that are a model set
/// straight and widened along the three ways, as a ball of smoke is: the
/// model, the middle and the three half-widths, in metres as the page
/// has the world.
fn balls(t: &mut Table) -> Vec<Ball> {
    scene_and_balls(t).1
}

/// Whether a ball of half-widths `s` is a puff of smoke: one flattened
/// to 0.82 of its width (`three::thrown`), and nothing else is.
fn is_a_puff(s: [f32; 3]) -> bool {
    // A cloud's heap and the puffs about it are flatter than round, an
    // explosion's balls are round (Arena 18: the puffs low on a cloud
    // are flatter than those on its top).
    s[0] > 0.3 && s[0] == s[2] && s[1] / s[0] > 0.5 && s[1] / s[0] < 0.9
}

/// How many of the straight lines from `eye` to the places `to` are
/// stopped on the way by one of `balls` (middle and half-widths): what
/// stands at those places is hidden by them. With the eye inside a ball
/// every line is stopped, by its far side.
fn stopped(eye: [f32; 3], to: &[[f32; 3]], balls: &[([f32; 3], [f32; 3])]) -> usize {
    let dot = |a: [f32; 3], b: [f32; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    to.iter()
        .filter(|q| {
            balls.iter().any(|(c, s)| {
                // In the ball's own measure it is a ball of radius one.
                let e = [
                    (eye[0] - c[0]) / s[0],
                    (eye[1] - c[1]) / s[1],
                    (eye[2] - c[2]) / s[2],
                ];
                let d = [
                    (q[0] - eye[0]) / s[0],
                    (q[1] - eye[1]) / s[1],
                    (q[2] - eye[2]) / s[2],
                ];
                let (a, b, c) = (dot(d, d), 2.0 * dot(e, d), dot(e, e) - 1.0);
                let under = b * b - 4.0 * a * c;
                if under < 0.0 || a == 0.0 {
                    return false;
                }
                let root = libm::sqrtf(under);
                let (near, far) = ((-b - root) / (2.0 * a), (-b + root) / (2.0 * a));
                (near > 0.0 && near <= 1.0) || (far > 0.0 && far <= 1.0)
            })
        })
        .count()
}

/// What a cloud of smoke hides it hides whatever other clouds there
/// are: smoke that hides a place from the bots, and from a player who
/// stands in the open, hides it from a player who stands beside another
/// cloud too.
///
/// After the mending of finding 1 the puffs of all the clouds are drawn
/// nearest first for as long as an estimate of their cost is within ten
/// windows, and the rest are left out. The estimate counts a puff
/// whether or not it is in the view, and a cloud near by takes all ten:
/// with the middle of a cloud 3.7 metres behind the player's back, which
/// is outside it and where the air about the eye is clear, or with a
/// cloud four metres off on either hand, no puff of a cloud twelve
/// metres ahead is drawn. A player who stands by a cloud of his own sees
/// through everybody else's.
///
/// The test does not count puffs. It asks how many of the straight
/// lines from the eye to places in the middle of the cloud ahead are
/// stopped by a ball of smoke on the way, with the cloud alone on the
/// map and with other clouds near the player, and wants as many: a
/// mending is free to draw a cloud that is far off with fewer balls, as
/// long as they hide what the cloud hid. In each arrangement the eye is
/// outside every ball, so it is not the inside of a puff that hides.
#[test]
fn review_0052_a_cloud_hides_what_it_hides_whatever_other_clouds_are_near_the_eye() {
    use arena_rules::nade::{Cloud, CLOUDS, CLOUD_MS, CLOUD_R, CLOUD_UP, R};
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    for f in t.room().fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    t.frames(20);
    let room = t.room();
    let p = room.fig[me].pos(room.t);
    let (fx, fy) = trig::flat(room.fig[me].yaw);
    // The middle of a cloud so many tenths of a metre ahead of the
    // player and to his right.
    let place = |ahead: i32, right: i32| {
        let (d, o) = (
            i64::from(ahead) * i64::from(M) / 10,
            i64::from(right) * i64::from(M) / 10,
        );
        let one = i64::from(trig::ONE);
        (
            p.0 + ((i64::from(fx) * d + i64::from(fy) * o) / one) as i32,
            p.1 + ((i64::from(fy) * d - i64::from(fx) * o) / one) as i32,
            R + CLOUD_UP,
        )
    };
    let metres = |p: (i32, i32, i32)| {
        [
            crate::client::m(i64::from(p.0)),
            crate::client::m(i64::from(p.2)),
            crate::client::m(i64::from(p.1)),
        ]
    };
    let set = |t: &mut Table, at: &[(i32, i32, i32)]| {
        let room = t.room();
        room.clouds = [Cloud::NONE; CLOUDS];
        for (k, p) in at.iter().enumerate() {
            room.clouds[k] = Cloud {
                p: *p,
                t0: room.t - 3_000,
                until: room.t + CLOUD_MS,
                ..Cloud::NONE
            };
        }
        t.frames(6);
    };
    // What is asked about: the cloud twelve metres ahead, and places in
    // the middle of it, across it and up and down, seen from the eye.
    let far = place(120, 0);
    let mid = metres(far);
    let r = crate::client::m(i64::from(CLOUD_R));
    let look = |t: &mut Table| {
        let all = balls(t);
        let eye = t.page.eye(t.now).at;
        let puffs: Vec<([f32; 3], [f32; 3])> = all
            .iter()
            .filter(|(_, _, s)| is_a_puff(*s))
            .map(|(_, c, s)| (*c, *s))
            .collect();
        let inside = puffs.iter().any(|(c, s)| {
            (0..3)
                .map(|k| ((eye[k] - c[k]) / s[k]).powi(2))
                .sum::<f32>()
                <= 1.0
        });
        if inside {
            return None;
        }
        // Across the line of sight, on the ground's level.
        let (dx, dz) = (mid[0] - eye[0], mid[2] - eye[2]);
        let len = libm::sqrtf(dx * dx + dz * dz);
        let (sx, sz) = (dz / len, -dx / len);
        let mut to = Vec::new();
        for side in [-0.6f32, -0.3, 0.0, 0.3, 0.6] {
            for up in [-0.2f32, 0.1, 0.4] {
                to.push([
                    mid[0] + sx * side * r,
                    (mid[1] + up * r).max(0.3),
                    mid[2] + sz * side * r,
                ]);
            }
        }
        // Every ball of smoke, whatever its shape: the puffs, and the
        // heaps as the ball each holds (`models::LUMPS`, the first).
        let inner = crate::models::LUMPS[0].1;
        let smoke: Vec<([f32; 3], [f32; 3])> = all
            .iter()
            .filter(|(m, _, s)| {
                (t.page.three.ball_is(*m) || t.page.three.heap_is(*m)) && s[0] > 0.3
            })
            .map(|(m, c, s)| {
                if t.page.three.heap_is(*m) {
                    (*c, s.map(|v| v * inner))
                } else {
                    (*c, *s)
                }
            })
            .collect();
        Some((stopped(eye, &to, &smoke), to.len()))
    };
    // The puffs drift, each its own way and back in under six seconds:
    // when one has drifted over the eye the question is asked a little
    // later, when it has not.
    let hides = |t: &mut Table| {
        for _ in 0..40 {
            if let Some(found) = look(t) {
                return found;
            }
            t.frames(9);
        }
        panic!("the eye is inside a puff for six seconds: the arrangement shows nothing");
    };
    set(&mut t, &[far]);
    let (alone, of) = hides(&mut t);
    assert!(
        alone >= of - 1,
        "the cloud ahead, alone on the map, hides {alone} of {of}"
    );
    let mut seen_through = Vec::new();
    for (what, near) in [
        (
            "a cloud 3.7 metres behind the player's back",
            vec![place(-37, 0)],
        ),
        (
            "a cloud 4.1 metres behind the player's back",
            vec![place(-41, 0)],
        ),
        ("a cloud 4.1 metres off on one hand", vec![place(0, 41)]),
        (
            "a cloud 4.1 metres off on either hand",
            vec![place(0, 41), place(0, -41)],
        ),
        (
            "a cloud ahead on either hand, 5.8 metres off",
            vec![place(30, 50), place(30, -50)],
        ),
    ] {
        let mut at = vec![far];
        at.extend(near);
        set(&mut t, &at);
        let (with, _) = hides(&mut t);
        println!("{what}: {with} of {of} lines to the cloud ahead are stopped");
        if with < alone {
            seen_through.push((what, with));
        }
    }
    assert!(
        seen_through.is_empty(),
        "the cloud ahead stops {alone} of {of} lines alone on the map; fewer with {seen_through:?}"
    );
}

/// What the balls of a frame cost the client to draw, the smoke's, the
/// puffs' and the explosions' together, is within their share of the
/// frame however the clouds lie and wherever the player stands and
/// looks (granskning 0052, fynd U3): the page counts what the client
/// will charge for each before it draws it (`three::Shape::charge`).
///
/// The arrangements are the dearest the review found (six clouds before
/// the player, an explosion two metres off), the three nearest of those
/// clouds alone, and two hundred by the dice: up to six clouds within
/// fourteen metres, up to three explosions within eight, the player
/// looking any way, every third time through the scope of the long
/// rifle, where the world costs more and the balls have less. The cost
/// is counted here as the client counts it (SPEC-9.3.3), a triangle at
/// a time, in a window of one and of two pixels to the page's one.
#[test]
fn the_balls_of_a_frame_cost_no_more_than_their_share() {
    use crate::client::Blast;
    use crate::math::{mul, shift, sized};
    use crate::three::tests::charged_by_the_client;
    use arena_rules::nade::{self, Cloud, CLOUDS, CLOUD_MS, CLOUD_UP, R};
    // A cloud's place in the room, and an explosion's in tenths of a
    // metre from the player.
    type Place = (i32, i32, i32);
    type Beside = (i32, i32);
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    for f in t.room().fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    t.frames(20);
    let room = t.room();
    let p = room.fig[me].pos(room.t);
    let model = crate::models::sphere();
    let lumps = crate::models::cloud();
    let mut dice = 0x9E37_79B9u32;
    let mut next = |n: u32| {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        (dice >> 8) % n
    };
    // So many tenths of a metre from the player along x and y.
    let off = |dx: i32, dy: i32| (p.0 + dx * (M / 10), p.1 + dy * (M / 10), R + CLOUD_UP);
    let full = crate::three::Three::shares(&t.page.eye(t.now), t.page.window.scale);
    let (mut dearest, mut drawn, mut thick, mut scoped) = ([0.0f64; 3], 0, 0, 0);
    for round in 0..203 {
        let (clouds, bangs): (Vec<Place>, Vec<Beside>) = match round {
            // Six clouds before the player, as the review had them, and
            // an explosion two metres off; then the three nearest of
            // them alone, which are drawn.
            0..=2 => (
                [(45, 20), (45, -20), (80, 0), (80, 40), (80, -35), (120, 0)]
                    [..if round == 2 { 3 } else { 6 }]
                    .iter()
                    .map(|&(x, y)| off(x, y))
                    .collect(),
                if round == 1 {
                    alloc::vec![(20, 3)]
                } else {
                    Vec::new()
                },
            ),
            _ => (
                (0..=next(6))
                    .map(|_| off(next(280) as i32 - 140, next(280) as i32 - 140))
                    .collect(),
                (0..next(4))
                    .map(|_| (next(160) as i32 - 80, next(160) as i32 - 80))
                    .collect(),
            ),
        };
        let room = t.room();
        room.clouds = [Cloud::NONE; CLOUDS];
        for (k, at) in clouds.iter().enumerate() {
            room.clouds[k] = Cloud {
                p: *at,
                t0: room.t - 3_000,
                until: room.t + CLOUD_MS,
                ..Cloud::NONE
            };
        }
        // Every third time through the scope of the long rifle, where
        // the balls have less.
        let scope = round > 2 && round % 3 == 0;
        room.fig[me].primary = if scope {
            weapons::SNIPER
        } else {
            weapons::RIFLE
        };
        room.fig[me].hand = 0;
        room.fig[me].scoped = scope;
        t.frames(6);
        t.page.client.scoped = scope;
        if round > 2 {
            t.page.client.yaw = f64::from(next(65_536));
            t.page.client.pitch = f64::from(next(16_000)) - 8_000.0;
        } else {
            // Towards +x, where the six clouds are.
            t.page.client.yaw = 16_384.0;
            t.page.client.pitch = 0.0;
        }
        for (k, &(dx, dy)) in bangs.iter().enumerate() {
            t.page.client.blasts.push(Blast {
                at: [
                    crate::client::m(i64::from(p.0)) + dx as f32 / 10.0,
                    0.1,
                    crate::client::m(i64::from(p.1)) + dy as f32 / 10.0,
                ],
                kind: if k == 2 { nade::FLASH } else { nade::HE },
                since: t.now - i64::from(next(300)),
            });
        }
        let all = balls(&mut t);
        let eye = t.page.eye(t.now);
        let shares = crate::three::Three::shares(&eye, t.page.window.scale);
        if scope {
            assert!(
                eye.focal > 1_500.0 && shares[0] < full[0],
                "the scope is up"
            );
            scoped += 1;
        } else {
            assert_eq!(shares, full);
        }
        // The clouds' own balls, the puffs on them, and the explosions',
        // in a window of one pixel to the page's one and of two.
        let mut cost = [[0.0f64; 2]; 3];
        let mut n = 0;
        for (id, c, s) in &all {
            // Not the grenades themselves, which are a hand's width, nor
            // the sun, which is a ball far off and a part of the world.
            let far = (0..3).map(|k| (c[k] - eye.at[k]).powi(2)).sum::<f32>();
            let heap = t.page.three.heap_is(*id);
            if !(t.page.three.ball_is(*id) || heap) || s[0] < 0.2 || far > 60.0 * 60.0 {
                continue;
            }
            n += 1;
            let which = match (is_a_puff(*s), s[0] > 2.0) {
                (true, true) => 0,
                (true, false) => 1,
                (false, _) => 2,
            };
            let m = mul(&shift(*c), &sized(*s));
            let shape = if heap { &lumps } else { &model };
            for (k, scale) in [1.0, 2.0].into_iter().enumerate() {
                cost[which][k] += charged_by_the_client(shape, &m, &eye, scale);
            }
        }
        for (k, what) in ["the clouds' balls", "the puffs", "the explosions"]
            .into_iter()
            .enumerate()
        {
            let cost = cost[k][0].max(cost[k][1]);
            assert!(
                cost <= f64::from(shares[k]),
                "round {round}: {what} cost {cost} windows of {}; clouds {clouds:?}, explosions {bangs:?}",
                shares[k]
            );
            if !scope {
                dearest[k] = dearest[k].max(cost);
            }
        }
        drawn += usize::from(n > 0);
        // No ball of smoke though clouds stand outside the eye: the air
        // was thick instead.
        thick += usize::from(!clouds.is_empty() && !all.iter().any(|(_, _, s)| is_a_puff(*s)));
        t.page.client.blasts.clear();
    }
    println!(
        "the dearest without the scope: the clouds' balls {:.2} windows of {}, the puffs {:.2} of {}, the explosions {:.2} of {}; {drawn} of 203 arrangements had balls, {thick} had no ball of their smoke; {scoped} were seen through the scope",
        dearest[0], full[0], dearest[1], full[1], dearest[2], full[2]
    );
    // The shares are used, and most arrangements are drawn as they are.
    assert!(
        dearest[0] > 6.0 && dearest[1] > 0.5 && dearest[2] > 1.0 && drawn > 150 && thick < 80,
        "{dearest:?} {drawn} {thick}"
    );
    assert!(scoped > 60);
}

// ---- granskning 0052, tredje omgången (e8a3078) -------------------------------

/// The rule the page's tests count a ball's cost by
/// (`three::tests::charged_by_the_client`) is what the client charges.
///
/// The page keeps the balls of a frame within their shares by counting
/// what the client will charge for each (`three::Shape::charge`), and
/// `the_balls_of_a_frame_cost_no_more_than_their_share` and
/// `the_page_counts_what_the_client_charges_for_a_ball` hold that count
/// against the rule as it is written out here in the tests. That the
/// written rule is the client's own was compared for one eye, looking
/// level. These twenty are from the client itself: the headless client
/// (`vy-cli conformance --stats`, built to print the raster's part of
/// the budget to a hundredth of a per cent) drew a moment with one
/// cloud and the same moment without it, with a copy of the page that
/// draws no small puffs, and the difference is what it charged for the
/// cloud's ball. The eyes stand on all three maps and look up and down
/// as far as sixty degrees; the windows are of three sizes and of one
/// and two pixels to the page's one; three are seen through the scope;
/// some balls are cut by the window, and some by the nearest the scene
/// is drawn from. Over all 130 that were measured the rule and the
/// client differed by a hundredth of a window at most, which is what
/// two readings of a hundredth of a per cent can tell apart, and the
/// page's own count was above the client's every time.
///
/// If this fails, the rule in the tests, the ball (`models::sphere`) or
/// where the eye is no longer what the measurements were made with:
/// measure again before trusting the tests that count by the rule.
#[test]
fn review_0052_the_rule_the_tests_count_by_is_what_the_client_charged() {
    use crate::math::{mul, shift, sized};
    use crate::models::{metres, sphere};
    use crate::three::tests::charged_by_the_client;
    use crate::three::Eye;
    use arena_rules::nade::{CLOUD_R, CLOUD_UP};
    use core::f32::consts::TAU;
    // The window, in the page's pixels, and the client's pixels to one
    // of them; whether the scope is up; where the player stands, in the
    // room's units; the way the eye looks, round and up, in 65 536ths of
    // a turn; where the cloud's grenade went off; and what the client
    // charged for the cloud's ball, in windows.
    type Row = (f32, f32, f64, bool, i32, i32, f64, f64, i32, i32, f64);
    #[rustfmt::skip]
    const MEASURED: [Row; 20] = [
        (1280.0, 800.0, 1.0, false, -768000, 0, 1536.0, 0.000, -564221, 41690, 3.7683), // Hamnen
        (1280.0, 800.0, 1.0, false, -768000, 0, 1536.0, 0.000, -832139, 313506, 3.4406), // Hamnen
        (800.0, 600.0, 1.0, false, 512000, 704000, 47616.0, 0.000, 275634, 575997, 4.1663), // Hamnen
        (800.0, 600.0, 1.0, false, 512000, 704000, 47616.0, 0.000, -1070682, 469231, 0.1258), // Hamnen
        (1920.0, 1080.0, 1.0, false, -1408000, -256000, 18176.0, -1750.195, -1300294, -441382, 3.0592), // Hamnen
        (800.0, 600.0, 2.0, false, -192000, 1088000, 22272.0, 1750.195, 15776, 1097639, 3.7120), // Ruinen
        (800.0, 600.0, 2.0, false, -192000, 1088000, 22272.0, 1750.195, 17443, 1042166, 4.8512), // Ruinen
        (1280.0, 800.0, 1.0, false, -1280000, -64000, 46336.0, -4375.488, -1581586, 42982, 2.2675), // Kvarteret
        (1280.0, 800.0, 1.0, true, -768000, 0, 2560.0, 1312.646, -856125, 724258, 1.7039), // Hamnen
        (1280.0, 800.0, 1.0, true, -768000, 0, 2560.0, 1312.646, -579499, 1330715, 1.3894), // Hamnen
        (1280.0, 800.0, 1.0, false, 512000, 704000, 7168.0, -10938.719, 714257, 632872, 3.7618), // Hamnen
        (800.0, 600.0, 1.0, false, -1408000, -256000, 47616.0, 10938.719, -1648427, -135799, 1.9993), // Hamnen
        (1920.0, 1080.0, 1.0, false, -192000, 1088000, 44544.0, 0.000, -385815, 996332, 4.0960), // Ruinen
        (800.0, 600.0, 2.0, false, -1280000, -64000, 44544.0, -656.323, -1569276, -200817, 4.1280), // Kvarteret
        (800.0, 600.0, 1.0, false, -192000, 1088000, 62720.0, 1750.195, -362298, 1228538, 5.0192), // Ruinen
        (800.0, 600.0, 2.0, false, -768000, 0, 50688.0, 4375.488, -995906, 33806, 4.9856), // Hamnen
        (1280.0, 800.0, 1.0, true, -1408000, -256000, 54784.0, 3281.616, -1925699, 92371, 2.4838), // Hamnen
        (1280.0, 800.0, 1.0, false, -1408000, -256000, 768.0, -1750.195, -1432497, -14036, 4.9545), // Hamnen
        (1280.0, 800.0, 1.0, false, -1280000, -64000, 8960.0, -4375.488, -1282836, 143980, 2.6542), // Kvarteret
        (800.0, 600.0, 1.0, false, -768000, 0, 15616.0, 4375.488, -321213, 32956, 1.4540), // Hamnen
    ];
    let model = sphere();
    for (w, h, scale, scoped, x, y, yaw, pitch, cx, cy, client) in MEASURED {
        // The eye as `Arena::eye` has it for a player who stands still
        // on the ground.
        let eye = Eye {
            at: [
                metres(x),
                crate::client::m(arena_rules::shot::EYE),
                metres(y),
            ],
            yaw: yaw as f32 / 65_536.0 * TAU,
            pitch: pitch as f32 / 65_536.0 * TAU,
            focal: h / 2.0 / 0.7536 * if scoped { 4.0 } else { 1.0 },
            centre: [w / 2.0, h / 2.0],
        };
        // The cloud's ball as `three::puff` places it.
        let r = metres(CLOUD_R);
        let mid = [metres(cx), metres(CLOUD_UP), metres(cy)];
        let ball = mul(
            &shift([mid[0], mid[1] + 0.12 * r, mid[2]]),
            &sized([r, r * 0.82, r]),
        );
        let rule = charged_by_the_client(&model, &ball, &eye, scale);
        // What two readings of a hundredth of a per cent of the budget
        // are apart at most, in windows (SPEC-5.3.3: 64 units a pixel,
        // and 64 times two to the twentieth at the least).
        let pixels = f64::from(w) * f64::from(h) * scale * scale;
        let fine = 0.0001 * (64.0 * pixels).max(67_108_864.0) / pixels;
        assert!(
            (rule - client).abs() <= fine + 0.0005,
            "a cloud at {cx}, {cy} from {x}, {y} in {w} x {h} at {scale}: the rule says \
             {rule:.4} windows, the client charged {client:.4}"
        );
    }
}

/// A ball in a frame: the model, the middle and the three half-widths.
type Ball = (i32, [f32; 3], [f32; 3]);

/// The scene of the frame the page draws next (its 43 numbers as
/// SPEC-D.6.1 lists them) and the balls in it, as [`balls`] has them.
fn scene_and_balls(t: &mut Table) -> ([f32; 43], Vec<Ball>) {
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let found = mock::with(|h| {
        let scene = h
            .frame_ops()
            .iter()
            .find_map(|o| match o {
                Op::Scene(s) => Some(*s),
                _ => None,
            })
            .expect("a scene");
        let all = h
            .frame_ops()
            .iter()
            .filter_map(|o| {
                // A glass is laid out as a mesh up to its tint.
                let (model, args): (&i32, &[u8]) = match o {
                    Op::Mesh { model, args } => (model, &args[..]),
                    Op::Glass { model, args } => (model, &args[..]),
                    _ => return None,
                };
                let f = |i: usize| {
                    f32::from_le_bytes([
                        args[4 * i],
                        args[4 * i + 1],
                        args[4 * i + 2],
                        args[4 * i + 3],
                    ])
                };
                let straight = [1, 2, 4, 6, 8, 9].iter().all(|&i| f(i) == 0.0);
                straight.then(|| (*model, [f(3), f(7), f(11)], [f(0), f(5), f(10)]))
            })
            .collect();
        h.ops.clear();
        (scene, all)
    });
    t.serve();
    found
}

/// How much of the colour of what is at `q` the scene's fog takes, 0 to
/// 1: by how far `q` is along the line of sight (SPEC-D.7.6), between
/// `fog_start` and `fog_full`, times `fog_most`.
fn fogged(scene: &[f32; 43], q: [f32; 3]) -> f32 {
    let along = scene[8] * q[0] + scene[9] * q[1] + scene[10] * q[2] + scene[11];
    let (start, full, most) = (scene[32], scene[33], scene[34]);
    ((along - start) / (full - start).max(1e-6)).clamp(0.0, 1.0) * most
}

/// Four clouds before the player so near that their balls would cost
/// more than their share, so that the air is thick instead and no ball
/// is drawn: three ahead, 5.6 metres off, and one 5.5 metres off at 48
/// degrees to the right, near the right edge of the window, which is the
/// nearest of them. For each cloud, in that order, how much the frame
/// hides of what stands 0.6 metres inside it on the line from the eye to
/// its middle, at the height of the eye: 1 if a ball of smoke is in the
/// way, and else what the fog takes of it.
fn hidden_in_thick_air() -> [f32; 4] {
    use arena_rules::nade::{Cloud, CLOUDS, CLOUD_MS, CLOUD_R, CLOUD_UP, R};
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    for f in t.room().fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    t.frames(20);
    let room = t.room();
    let p = room.fig[me].pos(room.t);
    let (fx, fy) = trig::flat(room.fig[me].yaw);
    // So many tenths of a metre ahead of the player and to his right.
    let place = |ahead: i32, right: i32| {
        let (d, o) = (
            i64::from(ahead) * i64::from(M) / 10,
            i64::from(right) * i64::from(M) / 10,
        );
        let one = i64::from(trig::ONE);
        (
            p.0 + ((i64::from(fx) * d + i64::from(fy) * o) / one) as i32,
            p.1 + ((i64::from(fy) * d - i64::from(fx) * o) / one) as i32,
            R + CLOUD_UP,
        )
    };
    let at = [place(55, -12), place(56, 0), place(55, 12), place(37, 41)];
    room.clouds = [Cloud::NONE; CLOUDS];
    for (k, p) in at.iter().enumerate() {
        room.clouds[k] = Cloud {
            p: *p,
            t0: room.t - 3_000,
            until: room.t + CLOUD_MS,
            ..Cloud::NONE
        };
    }
    t.frames(6);
    let (scene, all) = scene_and_balls(&mut t);
    let eye = t.page.eye(t.now).at;
    let puffs: Vec<([f32; 3], [f32; 3])> = all
        .iter()
        .filter(|(_, _, s)| is_a_puff(*s))
        .map(|(_, c, s)| (*c, *s))
        .collect();
    assert!(puffs.is_empty(), "the air is thick: no ball of smoke");
    let r = crate::client::m(i64::from(CLOUD_R));
    at.map(|p| {
        let mid = [
            crate::client::m(i64::from(p.0)),
            eye[1],
            crate::client::m(i64::from(p.1)),
        ];
        let (dx, dz) = (mid[0] - eye[0], mid[2] - eye[2]);
        let far = libm::sqrtf(dx * dx + dz * dz);
        let to = (far - r + 0.6) / far;
        let q = [eye[0] + dx * to, eye[1], eye[2] + dz * to];
        if stopped(eye, &[q], &puffs) == 1 {
            1.0
        } else {
            fogged(&scene, q)
        }
    })
}

/// With many clouds near, the page draws none of their balls and makes
/// the air thick instead: the scene's fog is full from where the
/// nearest cloud begins (`Three::draw`). What stands in the clouds ahead
/// is then hidden by the fog as the balls would have hidden it. Nothing
/// else in the page's tests says that the fog is there when the balls
/// are not: with the fog left where the weather has it, or with the
/// weather's own thinness, every test was green (planted faults P7 and
/// P8 of the review's third round).
#[test]
fn review_0052_thick_air_hides_what_stands_in_the_clouds_ahead() {
    let hidden = hidden_in_thick_air();
    for (k, part) in hidden[..3].iter().enumerate() {
        assert!(
            *part >= 0.99,
            "0.6 metres inside cloud {k} ahead: the frame hides {part} of it"
        );
    }
}

/// The same for a cloud at the edge of the window. The fog is measured
/// along the line of sight, not from the eye (SPEC-D.7.6): the place
/// where it is full is a flat wall across the view, and at the edge of a
/// window that is 100 degrees wide the wall is half as far off again as
/// in the middle. A figure that stands in the near side of the nearest
/// cloud, off to the side, is seen through air that hides it when the
/// player turns to face it: here the fog takes a third of what stands
/// 0.6 metres inside the cloud, where the cloud's ball would have hidden
/// it whole. The wall is to be so near that it hides from where the
/// nearest cloud begins all the way out to the window's corners.
#[test]
fn review_0052_thick_air_hides_what_stands_in_a_cloud_at_the_edge_of_the_window() {
    let hidden = hidden_in_thick_air();
    assert!(
        hidden[3] >= 0.9,
        "0.6 metres inside the cloud at the edge of the window: the frame hides {} of it",
        hidden[3]
    );
}

/// The scene of the frame the page draws next and every mesh in it: the
/// model, where its middle is, and its tint.
fn scene_and_meshes(t: &mut Table) -> ([f32; 43], Vec<Ball>) {
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let found = mock::with(|h| {
        let scene = h
            .frame_ops()
            .iter()
            .find_map(|o| match o {
                Op::Scene(s) => Some(*s),
                _ => None,
            })
            .expect("a scene");
        let all = h
            .frame_ops()
            .iter()
            .filter_map(|o| {
                // A glass is laid out as a mesh up to its tint.
                let (model, args): (&i32, &[u8]) = match o {
                    Op::Mesh { model, args } => (model, &args[..]),
                    Op::Glass { model, args } => (model, &args[..]),
                    _ => return None,
                };
                let f = |i: usize| {
                    f32::from_le_bytes([
                        args[4 * i],
                        args[4 * i + 1],
                        args[4 * i + 2],
                        args[4 * i + 3],
                    ])
                };
                Some((*model, [f(3), f(7), f(11)], [f(13), f(14), f(15)]))
            })
            .collect();
        h.ops.clear();
        (scene, all)
    });
    t.serve();
    found
}

/// The client warns a page whose frame cost more than a frame may, in
/// fuel or to rasterize, and stops it at the second in a row
/// (SPEC-5.3.3). The shares of the balls keep the page from getting
/// there by smoke and explosions, but they are not all that costs, and
/// what the world costs depends on the window (granskning 0052, fynd
/// V2). So the page takes the warning: for three seconds after it the
/// scene is drawn without what it can be drawn without. No ball of
/// smoke (the air is thick from where the nearest cloud in the view
/// begins instead, so that nothing is seen that smoke hides), no puffs,
/// no explosions, no lines of light. Then everything is back.
#[test]
fn after_the_client_s_warning_the_scene_is_drawn_sparely() {
    use crate::client::{Blast, Tracer};
    use arena_rules::nade::{self, Cloud, CLOUDS, CLOUD_MS, CLOUD_R, CLOUD_UP, R};
    use vy_sdk::Event;
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    for f in t.room().fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    t.frames(20);
    // A cloud twelve metres ahead of the player.
    let room = t.room();
    let p = room.fig[me].pos(room.t);
    let (fx, fy) = trig::flat(room.fig[me].yaw);
    let d = 12 * i64::from(M);
    let one = i64::from(trig::ONE);
    let mid = (
        p.0 + (i64::from(fx) * d / one) as i32,
        p.1 + (i64::from(fy) * d / one) as i32,
        R + CLOUD_UP,
    );
    room.clouds = [Cloud::NONE; CLOUDS];
    room.clouds[0] = Cloud {
        p: mid,
        t0: room.t - 3_000,
        until: room.t + CLOUD_MS,
        ..Cloud::NONE
    };
    t.frames(6);
    // What a frame shows of the smoke, of an explosion eight metres
    // ahead and of a line of light going by two metres to one side:
    // balls of smoke, balls of fire, lines, and where the fog is full.
    let look = |t: &mut Table| {
        let eye = t.page.eye(t.now);
        let (right, _, ahead) = eye.axes();
        let off = |a: f32, r: f32| {
            [
                eye.at[0] + ahead[0] * a + right[0] * r,
                eye.at[1] + ahead[1] * a + right[1] * r,
                eye.at[2] + ahead[2] * a + right[2] * r,
            ]
        };
        t.page.client.blasts.push(Blast {
            at: [off(8.0, 0.0)[0], 0.1, off(8.0, 0.0)[2]],
            kind: nade::HE,
            since: t.now - 80,
        });
        t.page.client.tracers.push(Tracer {
            from: off(1.0, 2.0),
            to: off(14.0, 2.0),
            since: t.now,
        });
        let (scene, all) = scene_and_meshes(t);
        let near = |a: [f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3);
        let smoke = all
            .iter()
            .filter(|(id, _, tint)| {
                (t.page.three.ball_is(*id) || t.page.three.heap_is(*id))
                    && near(*tint, crate::three::lin([0.5, 0.5, 0.515]))
            })
            .count();
        let fire = all
            .iter()
            // (Not the sun, which is a ball of light too, and paler.)
            .filter(|(id, _, tint)| t.page.three.ball_is(*id) && tint[0] > 4.0)
            .count();
        let lines = all
            .iter()
            .filter(|(_, _, tint)| near(*tint, [4.0, 3.4, 2.0]))
            .count();
        t.page.client.blasts.clear();
        t.page.client.tracers.clear();
        // (A line is drawn in pieces: whether there is any of it.)
        (smoke, fire, usize::from(lines > 0), scene[33], scene[34])
    };
    let (smoke, fire, lines, full, _) = look(&mut t);
    assert_eq!((smoke, fire, lines), (1, 1, 1), "as it is drawn at first");
    assert!(full > 30.0, "the weather's own haze: full at {full} m");
    // The warning.
    t.page.event(Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    });
    t.serve();
    let r = crate::client::m(i64::from(CLOUD_R));
    for frame in 0..180 {
        let (smoke, fire, lines, full, most) = look(&mut t);
        assert_eq!(
            (smoke, fire, lines),
            (0, 0, 0),
            "frame {frame} after the warning"
        );
        // The cloud begins 8.5 metres off: nothing from there on is seen.
        assert!(
            full <= 12.0 - r && most >= 0.99,
            "frame {frame}: the fog is full at {full} m, {most} of it"
        );
    }
    // Three seconds on.
    t.frames(20);
    let (smoke, fire, lines, full, _) = look(&mut t);
    assert_eq!((smoke, fire, lines), (1, 1, 1), "as before");
    assert!(full > 30.0);
}

// ---- granskning 0053 ------------------------------------------------------------

/// The rule the page's tests count by (`three::tests::charged_by_the_client`)
/// is what the client charges for the cube too: the marks of shots, the
/// blood and the lines of light are cubes, and the page's reckoning of
/// them (`three::cube_cost`, `three::bar_cost`) is held against that
/// rule by `what_a_shot_leaves_costs_what_its_box_says_at_most`. For
/// the ball the rule was measured against the client in the review of
/// the branch before (`review_0052_the_rule_the_tests_count_by_is_what_the_client_charged`);
/// for the cube it had not been.
///
/// Measured as there: the headless client drew a moment with twenty
/// marks and the same moment without them, in a copy of the page that
/// takes the happenings of the first answer as new, and the difference
/// is what it charged for the twenty cubes. Three arrangements (a
/// metre before the eye, two to three metres, and out by the window's
/// edges) in four windows, one of them of two pixels to the page's one.
/// The rule and the client differ by less than two readings of a
/// hundredth of a per cent can tell apart. (The page's own reckoning of
/// the same marks was seven to eight times the client's: it is a bound,
/// and a loose one.)
#[test]
fn review_0053_the_rule_is_what_the_client_charged_for_cubes_too() {
    use crate::math::{mul, shift, sized};
    use crate::models::{cube, metres};
    use crate::three::tests::charged_by_the_client;
    use crate::three::Eye;
    // The marks of an arrangement: so many tenths of a metre ahead of
    // the player, to his right, and above the ground.
    let near = |k: usize| {
        (
            9.0 + 0.5 * (k % 4) as f64,
            (k % 5) as f64 * 1.5 - 3.0,
            14.0 + (k / 5) as f64 * 1.5,
        )
    };
    let mid = |k: usize| {
        (
            15.0 + 3.0 * (k % 5) as f64,
            ((k % 4) as f64 - 1.5) * 6.0,
            6.0 + (k / 4) as f64 * 3.5,
        )
    };
    let edge = |k: usize| {
        (
            10.0 + 2.0 * (k % 3) as f64,
            if k % 2 == 1 { 1.0 } else { -1.0 } * (9.0 + (k % 5) as f64),
            10.0 + (k / 4) as f64 * 2.5,
        )
    };
    type Marks<'a> = &'a dyn Fn(usize) -> (f64, f64, f64);
    // The window and the client's pixels to one of the page's, the
    // arrangement, and what the client charged for its twenty marks, in
    // windows.
    let measured: [(f32, f32, f64, Marks, f64); 12] = [
        (1280.0, 800.0, 1.0, &near, 0.1901),
        (1280.0, 800.0, 1.0, &mid, 0.0655),
        (1280.0, 800.0, 1.0, &edge, 0.2097),
        (1920.0, 1080.0, 1.0, &near, 0.1600),
        (1920.0, 1080.0, 1.0, &mid, 0.0512),
        (1920.0, 1080.0, 1.0, &edge, 0.2048),
        (800.0, 600.0, 2.0, &near, 0.2176),
        (800.0, 600.0, 2.0, &mid, 0.0704),
        (800.0, 600.0, 2.0, &edge, 0.1536),
        (2048.0, 512.0, 1.0, &near, 0.0832),
        (2048.0, 512.0, 1.0, &mid, 0.0256),
        (2048.0, 512.0, 1.0, &edge, 0.1024),
    ];
    let model = cube();
    // The player stood on Hamnen at -12, 0 metres, looking along x.
    let (px, py) = (-120.0f64, 0.0f64);
    let units = |tenths: f64| (tenths * 6_400.0) as i32;
    for (w, h, scale, marks, client) in measured {
        let eye = Eye {
            at: [
                metres(units(px)),
                crate::client::m(arena_rules::shot::EYE),
                metres(units(py)),
            ],
            yaw: 16_384.0 / 65_536.0 * core::f32::consts::TAU,
            pitch: 0.0,
            focal: h / 2.0 / 0.7536,
            centre: [w / 2.0, h / 2.0],
        };
        let rule: f64 = (0..20)
            .map(|k| {
                let (ahead, right, up) = marks(k);
                let at = [
                    metres(units(px + ahead)),
                    metres(units(up)),
                    metres(units(py - right)),
                ];
                let mark = mul(&shift(at), &sized([0.07, 0.07, 0.07]));
                charged_by_the_client(&model, &mark, &eye, scale)
            })
            .sum();
        let pixels = f64::from(w) * f64::from(h) * scale * scale;
        let fine = 0.0001 * (64.0 * pixels).max(67_108_864.0) / pixels;
        assert!(
            (rule - client).abs() <= fine + 0.0005,
            "twenty marks in {w} x {h} at {scale}: the rule says {rule:.4} windows, \
             the client charged {client:.4}"
        );
    }
}

/// What the page reckons the world to cost at most (`three::world`) is
/// what the shares of a frame are made from (`three::Shares::of`): what
/// is left of the budget when the world has had that, the screen its
/// part and a fiftieth is kept. The reckoning was fitted to the dearest
/// views of 1280 x 800 as they cost in 22 windows. In another window
/// another view is the dearest, as the note of the branch says it may
/// be, and two were found that cost more than the page reckons, both on
/// Ruinen with the look a little lowered: from the south-west corner
/// across the map in windows that are tall and narrow, and from the
/// middle of the south side in windows that are wide and low. Measured
/// through the client like the rest (`vy-cli conformance --stats`, 405
/// views about each place in three windows; 24 of the 810 were over).
///
/// The test takes the measured cost, the shares the page gives in that
/// window and the screen's part as `Shares::of` has it, and asks that
/// the fiftieth the page means to keep is still there. It is not much
/// that is missing; but the reckoning is what everything else stands
/// on, and it is to hold in the windows a player can make.
#[test]
fn review_0053_the_world_costs_no_more_than_the_page_reckons_in_any_window() {
    use crate::three::{Eye, Shares};
    // The window, the client's pixels to one of the page's, and the
    // dearest the world was measured to cost in it, in hundredths of the
    // budget.
    let measured = [
        (724.0f32, 1448.0f32, 1.0f32, 74.98f64),
        (600.0, 1748.0, 1.0, 74.28),
        (362.0, 724.0, 2.0, 78.98),
        (2048.0, 512.0, 1.0, 83.75),
        (2400.0, 440.0, 1.0, 89.94),
    ];
    for (w, h, scale, part) in measured {
        let eye = Eye {
            at: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            focal: h / 2.0 / 0.7536,
            centre: [w / 2.0, h / 2.0],
        };
        let shares = Shares::of(&eye, scale);
        let left = f64::from(shares.smoke + shares.puffs + shares.blasts + shares.sparks);
        let pixels = f64::from(w) * f64::from(h) * f64::from(scale * scale);
        let all = 64.0 * pixels.max(1_048_576.0);
        let screen = 1.5e6 * f64::from(scale * scale);
        let kept = all - part / 100.0 * all - screen - left * pixels;
        assert!(
            kept >= all / 50.0,
            "{w} x {h} at {scale}: with the world at {part} % and the shares at {left:.2} \
             windows, {:.2} % of the budget is kept, not 2",
            kept / all * 100.0
        );
    }
}

// ---- Arena 4 ------------------------------------------------------------------

/// What the page asks the room for, without sending it.
fn asked_of(c: &mut Client, now: i64) -> Vec<Input> {
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let mut got = Vec::new();
    assert!(wire::read_ask(&q[..n], |i| got.push(i)));
    got
}

/// A grenade is held back while the trigger is held and thrown when it
/// is let go, the harder the longer it was held: a tap tosses it, the
/// time of the hardest throw throws as hard as an arm can; another
/// weapon taken in hand meanwhile throws nothing.
#[test]
fn a_grenade_goes_as_hard_as_it_was_held() {
    use arena_rules::nade;
    let throw = |held: i64| {
        let mut net = Net::new(3);
        let mut c = Client::new();
        let mut now = into_the_round(&mut net, &mut c);
        let me = net.slot;
        net.room.fig[me].nades = [1, 1, 1, 0, 0];
        now = net.round_trip(&mut c, now);
        c.take(now, nade::SLOT + nade::SMOKE);
        now = net.round_trip(&mut c, now);
        now += 1_000;
        now = net.round_trip(&mut c, now);
        c.trigger(true);
        c.fire(now);
        assert!(c.charge(now).is_some(), "held back");
        now += held;
        c.fire(now);
        assert!(!asked_of(&mut c, now)
            .iter()
            .any(|i| matches!(i, Input::Shot { .. })));
        c.trigger(false);
        assert!(c.fire(now), "thrown when let go");
        asked_of(&mut c, now)
            .into_iter()
            .find_map(|i| match i {
                Input::Shot { force, .. } => Some(force),
                _ => None,
            })
            .unwrap()
    };
    let (tap, long, longer) = (throw(0), throw(crate::client::CHARGE_MS), throw(5_000));
    assert!(tap < arena_rules::nade::BOT_FORCE, "a tap tosses it: {tap}");
    assert_eq!((long, longer), (arena_rules::FORCE, arena_rules::FORCE));
    assert!(throw(crate::client::CHARGE_MS / 2) > tap);
    // Taken from the hand while held back: nothing is thrown.
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    net.room.fig[net.slot].nades = [1, 1, 1, 0, 0];
    now = net.round_trip(&mut c, now);
    c.take(now, nade::SLOT + nade::HE);
    now = net.round_trip(&mut c, now);
    now += 1_000;
    now = net.round_trip(&mut c, now);
    c.trigger(true);
    c.fire(now);
    c.take(now, 1);
    c.trigger(false);
    c.fire(now + 20);
    assert!(!asked_of(&mut c, now)
        .iter()
        .any(|i| matches!(i, Input::Shot { .. })));
}

/// With the knife in hand the first button slashes and the other
/// strikes hard: the room is told which, the heavy blow comes no sooner
/// than its own time allows, and the slashes go right and left in turn.
#[test]
fn the_knife_slashes_and_strikes_hard() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    c.take(now, 2);
    now = net.round_trip(&mut c, now);
    now += 1_000;
    now = net.round_trip(&mut c, now);
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    let (first, heavy) = (c.swings, c.swing_heavy);
    assert!(!heavy);
    now += 600;
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    assert_eq!(c.swings, first + 1, "the other way");
    now += 600;
    assert!(c.heavy(now));
    assert!(c.swing_heavy);
    assert!(!c.heavy(now + 300), "not again before its time");
    let forces: Vec<u8> = asked_of(&mut c, now)
        .into_iter()
        .filter_map(|i| match i {
            Input::Shot { force, .. } => Some(force),
            _ => None,
        })
        .collect();
    assert_eq!(forces, [0, 0, arena_rules::FORCE]);
}

/// Out of the round the eye follows the team: the next of it that
/// stands, then the next and the one before at the buttons; a bot of it
/// is taken over when the room allows that, and the player stands where
/// it stood, facing its way.
#[test]
fn out_the_eye_follows_the_team_and_takes_over_a_bot() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let me = net.slot;
    assert_eq!(c.followed(), None, "standing, it follows nobody");
    net.room.fig[me].alive = false;
    net.room.fig[me].hp = 0;
    now = net.round_trip(&mut c, now);
    let first = c.followed().expect("a mate stands");
    assert_eq!(net.room.fig[first].team, net.room.fig[me].team);
    c.follow_next(false);
    let second = c.followed().unwrap();
    assert_ne!(second, first);
    c.follow_next(true);
    assert_eq!(c.followed(), Some(first));
    // The one followed is a bot: taken over.
    assert_eq!(c.may_take_over(), Some(first));
    let (place, yaw) = (net.room.pos_at(first, net.room.t), net.room.fig[first].yaw);
    assert!(c.take_over());
    now = net.round_trip(&mut c, now);
    now = net.round_trip(&mut c, now);
    assert!(c.alive(), "standing again");
    assert!(!net.room.fig[first].alive);
    assert_eq!(c.followed(), None);
    let p = c.my_pos(c.room_now(now));
    assert!(
        (i64::from(p.0) - i64::from(place.0)).abs() < i64::from(M)
            && (i64::from(p.1) - i64::from(place.1)).abs() < i64::from(M),
        "where the bot stood"
    );
    assert_eq!(c.yaw as u16 / 256, yaw / 256, "its way");
    // A room that does not allow it: the page offers nothing.
    let mut net = Net::new(4);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    net.room.setup.takeover = false;
    net.room.fig[net.slot].alive = false;
    now = net.round_trip(&mut c, now);
    assert!(c.followed().is_some());
    assert_eq!(c.may_take_over(), None);
    assert!(!c.take_over());
    let _ = now;
}

/// The room's clock is taken from the quickest of the latest answers:
/// an answer that waited on its way there does not move the page's
/// clock by more than a step, nor are the figures seen to jump.
#[test]
fn an_answer_that_waited_does_not_move_the_clock() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = 10_000;
    for _ in 0..30 {
        now = net.round_trip(&mut c, now + 20);
    }
    // A question that waits 400 ms on its way to the room, and comes
    // back at once.
    let back = now + 410;
    let before = c.room_now(back);
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let at = now - net.skew + 400;
    net.room.advance(at.max(net.room.t));
    let slot = net.slot;
    let room = &mut net.room;
    assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
    let mut view = [0u8; wire::MAX_VIEW];
    let m = wire::write_view(&net.room, slot as u8, &mut view);
    assert!(c.answer(&view[..m], now, back));
    let after = c.room_now(back);
    assert!((after - before).abs() <= 3, "{before} {after}");
    assert_eq!(c.rtt_least, 60);
}

/// What each act does is the player's to set: the jump set to another
/// key jumps with that key, and the old one does nothing.
#[test]
fn a_key_set_in_the_menu_does_its_act() {
    use crate::keys::act;
    let mut t = Table::new();
    t.enter_a_room();
    let k = 0x0E; // K
    t.page.menu.keys.bind(act::JUMP, 0, k);
    let me = t.slot();
    for _ in 0..1_000 {
        if t.room().phase == Phase::Play {
            break;
        }
        t.frame();
    }
    t.frames(10);
    assert_eq!(t.room().phase, Phase::Play);
    let air = |t: &mut Table| {
        let room = t.room();
        room.fig[me].body(room.t).air
    };
    t.key(key::SPACE);
    t.frames(4);
    assert!(!air(&mut t), "space does nothing now");
    t.key(k);
    t.frames(4);
    assert!(air(&mut t), "K jumps");
}

/// The shop is worked with the mouse locked: its key opens it with the
/// page's own pointer in the middle, the locked mouse moves that, and a
/// click buys what is under it. The mouse is never let go.
#[test]
fn the_shop_is_worked_with_the_locked_mouse() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    t.room().fig[me].money = 9_000;
    t.key(crate::KEY_B);
    assert!(t.page.shop && t.locked);
    // To the carbine's row, the second of the rifles.
    let row = t.page.shop_row(2, 1);
    let (x, y) = t.page.cursor;
    t.page.event(Event::PointerDelta {
        dx: row.x + 20.0 - x,
        dy: row.y + row.h / 2.0 - y,
        buttons: 0,
        modifiers: Modifiers::default(),
    });
    t.click(1.0, 1.0);
    t.frames(4);
    assert_eq!(t.room().fig[me].primary, weapons::RIFLE);
    assert!(t.locked && t.page.shop);
    t.key(crate::KEY_B);
    assert!(!t.page.shop && t.locked);
}

// ---- Review 0054 (`docs/reviews/0054-arena-4.md`) ------------------------------

/// Finding 1, the page's half. The page lets the heavy blow come the
/// slash's interval after a slash (450 ms), and waits the heavy blow's
/// own (1 000 ms) after it; the room does the other way round
/// (`review_0054_after_the_heavy_blow_the_knife_waits_its_time`). A heavy
/// blow 600 ms after a slash is swung and heard on the page, and the
/// room does not take it.
#[test]
fn review_0054_a_heavy_blow_the_page_swings_is_one_the_room_takes() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let me = net.slot;
    c.take(now, 2);
    now = net.round_trip(&mut c, now);
    now += 1_000;
    now = net.round_trip(&mut c, now);
    let before = net.room.fig[me].shots;
    c.trigger(true);
    assert!(c.fire(now), "a slash");
    c.trigger(false);
    now = net.round_trip(&mut c, now);
    now += 600 - 2 * net.delay;
    assert!(c.heavy(now), "the page swings the heavy blow");
    assert!(c.swing_heavy);
    now = net.round_trip(&mut c, now);
    let _ = net.round_trip(&mut c, now + 20);
    assert_eq!(
        net.room.fig[me].shots.wrapping_sub(before),
        2,
        "the room took the slash and not the heavy blow"
    );
}

/// The keys the game begins with set the up and down arrows to go
/// forward and back, and the page turns the view with the arrows
/// whatever is set (`keys.rs`, and the frame in `lib.rs`).
fn review_0054_held(t: &mut Table, code: i32, frames: u32) -> (f64, (i32, i32)) {
    let me = t.slot();
    let room = t.room();
    let before = room.pos_at(me, room.t);
    let pitch = t.page.client.pitch;
    mock::with(|h| h.keys_down.push(code));
    t.page.event(Event::KeyDown {
        code,
        modifiers: Modifiers::default(),
        repeat: false,
    });
    t.frames(frames);
    mock::with(|h| h.keys_down.retain(|&k| k != code));
    t.page.event(Event::KeyUp {
        code,
        modifiers: Modifiers::default(),
    });
    t.frames(20);
    let room = t.room();
    let after = room.pos_at(me, room.t);
    (
        t.page.client.pitch - pitch,
        (after.0 - before.0, after.1 - before.1),
    )
}

/// Finding 3. Held for a second with the keys the game begins with, the
/// up arrow walks the player forward (4.6 m) and also tilts the view up
/// by 42 degrees: the arrow is "Framåt" in the menu, and it turns the
/// view as it did before.
#[test]
fn review_0054_the_up_arrow_walks_or_turns_but_not_both() {
    let mut t = Table::new();
    t.enter_a_room();
    for _ in 0..1_000 {
        if t.room().phase == Phase::Play {
            break;
        }
        t.frame();
    }
    t.frames(10);
    assert_eq!(t.room().phase, Phase::Play);
    assert_eq!(
        t.page.menu.keys.act_of(crate::KEY_UP),
        Some(crate::keys::act::FORWARD)
    );
    let (turned, moved) = review_0054_held(&mut t, crate::KEY_UP, 60);
    let walked = moved.0 != 0 || moved.1 != 0;
    assert!(
        !(walked && turned.abs() > 100.0),
        "walked {moved:?} and turned the view {turned:.0} of 65 536"
    );
}

/// The mouse stays locked through rounds in which the shop is opened,
/// used and closed each time: no click is asked for at the start of a
/// round, and the page never lets the mouse go itself.
#[test]
fn review_0054_rounds_with_the_shop_need_no_click() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    let mut rounds = 0;
    let mut last_round = t.room().round;
    for _ in 0..6_000 {
        t.frame();
        assert!(t.locked && t.page.locked, "the mouse was let go");
        let shop = t.page.shop;
        let room = t.room();
        if room.round != last_round {
            last_round = room.round;
        }
        if room.phase == Phase::Freeze && !shop && room.fig[me].alive {
            room.fig[me].money = 9_000;
            t.key(crate::KEY_B);
            assert!(t.page.shop && t.locked);
            let row = t.page.shop_row(0, 2);
            let (x, y) = t.page.cursor;
            t.page.event(Event::PointerDelta {
                dx: row.x + 10.0 - x,
                dy: row.y + row.h / 2.0 - y,
                buttons: 0,
                modifiers: Modifiers::default(),
            });
            t.click(1.0, 1.0);
            t.key(crate::KEY_B);
            assert!(!t.page.shop && t.locked);
            // The round is decided: the other team falls.
            let team = t.room().fig[me].team;
            let end = t.room().phase_end;
            while t.room().t < end + 50 {
                t.frame();
            }
            for f in t.room().fig.iter_mut() {
                if f.team != team {
                    f.alive = false;
                    f.hp = 0;
                }
            }
            rounds += 1;
            if rounds == 3 {
                break;
            }
        }
    }
    assert_eq!(rounds, 3, "three rounds with the shop");
    let asked = mock::with(|h| core::mem::take(&mut h.lock_calls));
    assert!(!asked.contains(&0), "the page let the mouse go: {asked:?}");
}

/// The keys kept between visits, as rubbish: whatever the store holds
/// under the keys' name, every place is a key that may be set or none,
/// and Escape is never one. (Rubbish of the right length can set one key
/// to several acts, which `bind` never does; see the review.)
#[test]
fn review_0054_rubbish_in_the_kept_keys_sets_no_key_that_may_not_be() {
    use crate::keys::{act, settable, Keys, NONE};
    let mut dice = 0x0054u64;
    let mut next = || {
        dice = dice
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (dice >> 33) as u8
    };
    let len = 2 + 4 * act::ACTS;
    for k in 0..400 {
        let n = match k % 4 {
            0 => len,
            1 => len + 1,
            2 => usize::from(next()),
            _ => len - 1,
        };
        let mut b: Vec<u8> = (0..n).map(|_| next()).collect();
        if k % 2 == 0 && b.len() >= 2 {
            b[0] = 1;
            b[1] = act::ACTS as u8;
        }
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.storage = true;
            h.state.insert(b"arena-keys".to_vec(), b.clone());
        });
        let keys = Keys::load();
        for place in &keys.set {
            for &c in place {
                assert!(c == NONE || settable(c), "{c:#x} from {b:?}");
                assert_ne!(c, key::ESCAPE);
            }
        }
    }
}

/// How long the page's clock takes to come right after a first answer
/// that waited on its way, and that it never jumps by more than its step
/// once it is set. Measured for the review: the first question waits
/// 280 ms on its way to the room (as one that waits for the server to
/// wake might), the rest go at once.
#[test]
fn review_0054_the_clock_after_a_first_answer_that_waited() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let now = 10_000;
    // The first: 280 ms on the way there.
    let mut q = [0u8; wire::MAX_ASK];
    let n = c.ask(now, &mut q);
    let at = now - net.skew + 280;
    net.room.advance(at.max(net.room.t));
    let slot = net.slot;
    let room = &mut net.room;
    assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
    let mut view = [0u8; wire::MAX_VIEW];
    let m = wire::write_view(&net.room, slot as u8, &mut view);
    let mut now = now + 280 + net.delay;
    assert!(c.answer(&view[..m], now - 280 - net.delay, now));
    let skew = net.skew;
    let wrong = |c: &Client, now: i64| c.room_now(now) - (now - skew);
    let first = wrong(&c, now);
    let mut answers = 0;
    let mut before = c.room_now(now);
    while wrong(&c, now).abs() > 10 && answers < 1_000 {
        now = net.round_trip(&mut c, now + 4);
        answers += 1;
        let r = c.room_now(now);
        assert!(r - before >= 0, "the clock went back");
        before = r;
    }
    std::eprintln!(
        "the clock was {first} ms ahead after the first answer, and {answers} answers later within 10 ms"
    );
    assert!(answers < 1_000);
}

// ---- Arena 5: weapons on the ground, the shop's groups, looking over ----

/// A weapon on the ground where the figure walks, of a slot it has
/// nothing in, is asked for by the page by itself and taken; one the
/// player dropped is not, until the player presses for it. The key to
/// drop sends the weapon in hand to the ground and the pistol to the
/// hand.
#[test]
fn a_weapon_is_taken_up_by_walking_over_it_and_dropped_with_a_key() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let me = net.slot;
    let at = net.room.fig[me].body(net.room.t);
    // A carbine on the ground at the figure's feet, someone else's; and
    // nothing else (the bots let their pistols fall when they bought).
    net.room.drop_seq = 40;
    net.room.drops = [arena_rules::drops::Drop::NONE; arena_rules::drops::DROPS];
    net.room.drops[0] = arena_rules::drops::Drop {
        id: 41,
        weapon: weapons::RIFLE,
        mag: 12,
        spare: 30,
        by: 9,
        t: net.room.t,
        p: (at.p.0, at.p.1, at.z),
    };
    now = net.round_trip(&mut c, now + 16);
    assert_eq!(c.drop_near(now), Some((0, true)));
    c.pick_by_itself(now);
    now = net.round_trip(&mut c, now + 16);
    now = net.round_trip(&mut c, now + 16);
    let f = net.room.fig[me];
    assert_eq!((f.primary, f.mag[0], f.spare[0]), (weapons::RIFLE, 12, 30));
    assert_eq!(c.world.n_drops, 0);
    assert!(c.cues.iter().any(|q| q.kind == crate::sound::cue::PICK));
    // In hand, and dropped: the pistol is in hand on the page and in the
    // room, and the carbine lies before the figure, the player's own.
    c.take(now, 0);
    now = net.round_trip(&mut c, now + 1_000);
    c.drop_held(now);
    assert_eq!(c.hand, 1);
    now = net.round_trip(&mut c, now + 16);
    let f = net.room.fig[me];
    assert_eq!((f.primary, f.hand), (weapons::NONE, 1));
    assert_eq!(c.world.n_drops, 1);
    assert_eq!(c.world.drops[0].by, me as u8);
    // Standing on it, the page does not take it by itself.
    let d = c.world.drops[0];
    net.room.place(me, (d.p.0, d.p.1), 0);
    now = net.round_trip(&mut c, now + 16);
    assert_eq!(c.drop_near(now), Some((0, true)));
    c.pick_by_itself(now);
    now = net.round_trip(&mut c, now + 16);
    assert_eq!(net.room.fig[me].primary, weapons::NONE);
    // Pressed for, it does.
    assert!(c.pick_up(now));
    now = net.round_trip(&mut c, now + 16);
    let _ = net.round_trip(&mut c, now + 16);
    assert_eq!(net.room.fig[me].primary, weapons::RIFLE);
}

/// The shop sells in groups: a digit picks one, the next buys from it,
/// and 0 goes back. A knife of another make is bought like anything
/// else and shows in the hand's panel; the weapon under the pointer is
/// drawn.
#[test]
fn the_shop_sells_in_groups_and_shows_what_is_under_the_pointer() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    t.room().fig[me].money = 9_000;
    t.key(crate::KEY_B);
    assert!(t.page.shop);
    // 6 picks the knives, 0 goes back, 6 again, and 7 buys the curved
    // knife, the dearest and the last.
    t.key(crate::KEY_1 + 5);
    assert_eq!(t.page.shop_group, Some(5));
    t.key(crate::KEY_0);
    assert_eq!(t.page.shop_group, None);
    t.key(crate::KEY_1 + 5);
    t.key(crate::KEY_1 + 6);
    t.frames(6);
    assert_eq!(t.room().fig[me].blade, 3);
    assert_eq!(t.room().fig[me].money, 9_000 - 400);
    // The pointer over the hunting rifle: its picture and its name.
    let row = t.page.shop_row(2, 0);
    let (x, y) = t.page.cursor;
    t.page.event(Event::PointerDelta {
        dx: row.x + 20.0 - x,
        dy: row.y + row.h / 2.0 - y,
        buttons: 0,
        modifiers: Modifiers::default(),
    });
    // Before the scene can be drawn, the picture is drawn flat. (The
    // room's map is made before now since Arena 17 added a map, and the
    // seed's map is one of few looks: the page begins again without its
    // models.)
    let map = usize::from(t.page.client.world.map);
    t.page.three = crate::three::Three::new();
    assert!(
        !t.page.three.ready(map),
        "the test begins before the map is made"
    );
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let (paths, named) = mock::with(|h| {
        let ops = h.frame_ops();
        let paths = ops.iter().filter(|o| matches!(o, Op::Path { .. })).count();
        let named = ops
            .iter()
            .any(|o| matches!(o, Op::Text { text, .. } if text.contains("kikarsikte")));
        h.ops.clear();
        (paths, named)
    });
    t.serve();
    assert!(
        paths >= 2 * crate::arms::weapon(weapons::HUNTER).len(),
        "{paths}"
    );
    assert!(named);
    // Arena 14: with the scene, the picture is the rifle's own model, a
    // hand's width before the eye, and the shop's panel has a hole where
    // it is; nothing is drawn flat over it.
    // (And the rifle's model: since Arena 19, on Kanalen, it comes a few
    // frames after the map is made.)
    while !t.page.three.ready(map) || t.page.three.arm_id(weapons::HUNTER, 0).is_none() {
        t.frames(10);
    }
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let model = t.page.three.arm_id(weapons::HUNTER, 0).expect("made");
    let pic = t.page.showcase().expect("a picture").r;
    let (shown, covered, named) = mock::with(|h| {
        let ops = h.frame_ops();
        let shown = ops
            .iter()
            .any(|o| matches!(o, Op::Mesh { model: m, .. } if *m == model));
        let (cx, cy) = (pic.x + pic.w / 2.0, pic.y + pic.h / 2.0);
        // No rectangle over it, and not the flat picture's paths (the
        // HUD has a few of its own).
        let paths = ops.iter().filter(|o| matches!(o, Op::Path { .. })).count();
        let covered = paths >= 2 * crate::arms::weapon(weapons::HUNTER).len()
            || ops.iter().any(|o| match o {
                Op::Rect { x, y, w, h, .. } => *x <= cx && cx <= x + w && *y <= cy && cy <= y + h,
                _ => false,
            });
        let named = ops
            .iter()
            .any(|o| matches!(o, Op::Text { text, .. } if text.contains("kikarsikte")));
        h.ops.clear();
        (shown, covered, named)
    });
    t.serve();
    assert!(shown, "the rifle's model");
    assert!(!covered, "the picture is not drawn over");
    assert!(named);
    t.key(crate::KEY_B);
    assert!(!t.page.shop);
    // The knife in hand is named by its make.
    t.key(crate::KEY_1 + 2);
    t.frames(30);
    assert!(says(&mut t, "Böjd kniv"));
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// The key to look the weapon over starts it, and it goes on for its
/// time unless the weapon fires, is reloaded or is put away.
#[test]
fn a_weapon_is_looked_over_until_it_is_used() {
    let mut net = Net::new(5);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    c.inspect(now);
    assert_eq!(c.inspecting(now), Some(0.0));
    assert!(c.inspecting(now + 1_000).is_some());
    assert_eq!(c.inspecting(now + crate::client::INSPECT_MS), None);
    now = net.round_trip(&mut c, now + 100);
    c.inspect(now);
    c.trigger(true);
    assert!(c.fire(now + 1));
    c.trigger(false);
    assert_eq!(c.inspect_at, None, "a shot ends it");
    c.inspect(now + 400);
    c.take(now + 400, 2);
    assert_eq!(c.inspect_at, None, "so does another weapon");
}

/// Each knife is looked over in its own ways, the butterfly knife and
/// the curved one in the most: each look is the next trick, and the key
/// pressed again while it looks has the next follow on without the knife
/// being lowered (Arena 9).
#[test]
fn each_knife_has_its_own_tricks() {
    use crate::three::{inspected, trick, Trick};
    for make in 0..weapons::blade::KINDS as u8 {
        let ways: Vec<Trick> = (0..6).map(|k| trick(weapons::KNIFE, make, k)).collect();
        let kinds = ways.iter().filter(|w| **w != ways[0]).count();
        assert!(kinds > 0, "knife {make} has more than one trick");
    }
    assert_eq!(
        trick(weapons::RIFLE, 7, 3),
        Trick::Sides,
        "a gun shows its sides"
    );
    let tricks_of = |make: u8| {
        let mut seen: Vec<Trick> = Vec::new();
        for k in 0..12 {
            let w = trick(weapons::KNIFE, make, k);
            if !seen.contains(&w) {
                seen.push(w);
            }
        }
        seen.len()
    };
    assert!(
        tricks_of(7) >= 3 && tricks_of(3) >= 3,
        "the butterfly and the curved knife"
    );
    // The butterfly knife's blade turns between its handles mid-flip,
    // and is open again at the end.
    let half = inspected(Trick::Flip(1), 0.46, false).fold;
    let end = inspected(Trick::Flip(1), 0.95, false).fold;
    assert!(
        (half - core::f32::consts::PI).abs() < 0.6,
        "shut mid-flip: {half}"
    );
    assert!(
        (end - core::f32::consts::TAU).abs() < 1e-3,
        "open again: {end}"
    );
    // Its parts are the knife.
    let mut whole = crate::arms::butterfly(false);
    whole.extend(crate::arms::butterfly(true));
    assert_eq!(whole, crate::arms::knife(7));

    // Chained looks on the page.
    let mut net = Net::new(5);
    let mut c = Client::new();
    let now = into_the_round(&mut net, &mut c);
    c.inspect(now);
    let (first, _, chained) = c.inspect_state(now).unwrap();
    assert!(!chained);
    c.inspect(now + 500);
    let chain = (crate::client::INSPECT_CHAIN * crate::client::INSPECT_MS as f32) as i64;
    let (next, t, chained) = c.inspect_state(now + chain + 26).unwrap();
    assert_eq!(next, first.wrapping_add(1));
    assert!(chained && t < 0.02, "{t}");
    // A fresh look later is the trick after that.
    let later = now + 3 * crate::client::INSPECT_MS;
    assert_eq!(c.inspect_state(later), None);
    c.inspect(later);
    assert_eq!(c.inspect_state(later).unwrap().0, first.wrapping_add(2));
}

/// Every weapon and knife has pieces, each a box or a bar of some size,
/// and a picture from the side that is wider than high; the knives of
/// other makes are models of their own.
#[test]
fn every_weapon_and_knife_has_a_shape_and_a_picture() {
    for id in 0..weapons::WEAPONS.len() as u8 {
        let p = crate::arms::weapon(id);
        assert!(p.len() >= 4, "{id}");
        let [z0, y0, z1, y1] = crate::arms::bounds(&crate::arms::side(&p));
        assert!(z1 - z0 > y1 - y0, "{id}");
        assert!(crate::models::weapon(id).triangles() > 0);
    }
    for make in 0..weapons::blade::KINDS as u8 {
        let p = crate::arms::knife(make);
        let [z0, y0, z1, y1] = crate::arms::bounds(&crate::arms::side(&p));
        assert!(z1 - z0 > y1 - y0 && z1 - z0 < 0.4, "{make}");
        assert!(crate::models::knife(make).triangles() > 0);
    }
    assert_eq!(crate::arms::knife(0), crate::arms::weapon(weapons::KNIFE));
    assert_ne!(crate::arms::knife(1), crate::arms::knife(2));
}

// ---- granskning 0055 (docs/reviews/0055-arena-5.md) -------------------------
//
// Written by the reviewer of PR 55, who did not write the page. A test
// that is red on the branch as reviewed is ignored and names its finding.

/// Finding 2. Each of the four new weapons has a shot of its own
/// (`sound::make` 7 to 10), but the page plays the sound of weapon
/// `wid.min(6)`, the heavy rifle's, for the player's own shots
/// (`Client::pull_with`) and for everyone else's (`Client::happenings`):
/// the new sounds are made and never heard.
#[test]
fn review_0055_each_new_weapon_is_heard_as_itself() {
    use crate::sound::cue;
    let mut heard = Vec::new();
    for id in [
        weapons::REVOLVER,
        weapons::AUTO_RIFLE,
        weapons::LMG,
        weapons::HUNTER,
    ] {
        let mut net = Net::new(3);
        let mut c = Client::new();
        let mut now = into_the_round(&mut net, &mut c);
        let me = net.slot;
        let w = weapons::get(id);
        let slot = arena_rules::drops::slot_of(id);
        let f = &mut net.room.fig[me];
        if slot == 0 {
            f.primary = id;
        } else {
            f.secondary = id;
        }
        f.mag[slot] = w.magazine;
        f.spare[slot] = w.spare;
        now = net.round_trip(&mut c, now + 16);
        c.take(now, slot as u8);
        for _ in 0..30 {
            now = net.round_trip(&mut c, now + 50);
        }
        c.cues.clear();
        c.trigger(true);
        assert!(c.fire(now), "{}", w.name);
        c.trigger(false);
        let shots: Vec<usize> = c
            .cues
            .iter()
            .map(|q| q.kind)
            .filter(|&k| k < cue::STEP)
            .collect();
        heard.push((w.name, shots));
    }
    for (name, shots) in &heard {
        let id = weapons::WEAPONS
            .iter()
            .position(|w| w.name == *name)
            .unwrap();
        assert_eq!(shots, &[cue::SHOT + id], "{name}: {heard:?}");
    }
}

/// Granskning 0052's test of the keys (`review_0052_the_keys_do_one_thing_each`)
/// pressed 4 with the shop open: a key that takes a grenade outside it.
/// Arena 5 has it press 3 and 2, which take no grenade anywhere. Its
/// meaning, again: with the shop open 4, 5 and 6 pick a group and take
/// nothing in hand.
#[test]
fn review_0055_in_the_shop_4_5_and_6_take_no_grenade() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    t.room().fig[me].money = 5_000;
    t.room().fig[me].nades = [1, 1, 1, 0, 0];
    t.frames(10);
    assert!(t.page.client.may_buy());
    let hand = t.page.client.hand;
    t.key(crate::KEY_B);
    assert!(t.page.shop);
    for k in 3..6 {
        t.key(crate::KEY_1 + k);
        assert_eq!(t.page.shop_group, Some(k as usize));
        t.key(crate::KEY_0);
        t.frames(10);
        let f = t.room().fig[me];
        assert_eq!(f.nade_in_hand(), None, "{}", k + 1);
        assert_eq!(t.page.client.hand, hand, "{}", k + 1);
        assert_eq!(f.money, 5_000);
    }
}

/// A weapon on the ground at the figure's feet that the room does not
/// give (here: no answers come at all) is asked for again after a while,
/// not in every frame: over three seconds of frames, at most six times.
#[test]
fn review_0055_the_page_asks_for_a_weapon_by_itself_now_and_then() {
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let me = net.slot;
    let at = net.room.fig[me].body(net.room.t);
    net.room.drops = [arena_rules::drops::Drop::NONE; arena_rules::drops::DROPS];
    net.room.drops[0] = arena_rules::drops::Drop {
        id: 7,
        weapon: weapons::RIFLE,
        mag: 30,
        spare: 90,
        by: 9,
        t: net.room.t,
        p: (at.p.0, at.p.1, at.z),
    };
    now = net.round_trip(&mut c, now + 16);
    assert_eq!(c.drop_near(now), Some((0, true)));
    // (Nothing is answered, so what was asked is asked again in every
    // question: each pick is counted once, by its number.)
    let mut asked: Vec<u16> = Vec::new();
    for _ in 0..180 {
        now += 16;
        c.pick_by_itself(now);
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let _ = wire::read_ask(&q[..n], |i| {
            if let Input::Pick { seq, .. } = i {
                if !asked.contains(&seq) {
                    asked.push(seq);
                }
            }
        });
    }
    assert!((1..=6).contains(&asked.len()), "{asked:?}");
}

/// Running over a weapon on the ground, straight over it or passing it
/// a little to the side, the page asks for it and the room gives it: as
/// the room's rule and the page's agree on where the figure is.
#[test]
fn review_0055_a_weapon_run_over_is_taken() {
    let mut missed = Vec::new();
    for side in [0, 30, 60, 90] {
        let mut net = Net::new(3);
        let mut c = Client::new();
        let mut now = into_the_round(&mut net, &mut c);
        let me = net.slot;
        let ground = net.room.ground();
        let open =
            |p: (i32, i32)| ground.fits(p, 0, arena_rules::geo::STAND) && ground.support(p, 0) == 0;
        // Level open ground, eight metres along x and a metre and a half
        // to each side.
        let start = (-25..25)
            .flat_map(|y| (-25..25).map(move |x| (x * M, y * M)))
            .find(|&p| (0..=16).all(|k| (-3..=3).all(|j| open((p.0 + k * M / 2, p.1 + j * M / 2)))))
            .expect("open ground");
        net.room.place(me, start, 16_384);
        net.room.fig[me].primary = weapons::NONE;
        net.room.drops = [arena_rules::drops::Drop::NONE; arena_rules::drops::DROPS];
        net.room.drops[0] = arena_rules::drops::Drop {
            id: 99,
            weapon: weapons::SMG,
            mag: 30,
            spare: 60,
            by: 8,
            t: net.room.t,
            p: (start.0 + 4 * M, start.1 + side * M / 100, 0),
        };
        now = net.round_trip(&mut c, now + 16);
        now = net.round_trip(&mut c, now + 16);
        c.yaw = 16_384.0;
        // Forward at a run, a frame every 16 ms and a question every
        // third, for two seconds.
        for k in 0..125 {
            now += 16;
            c.keys(now, (1, 0), false, false, false, false);
            c.pick_by_itself(now);
            if k % 3 == 0 {
                now = net.round_trip(&mut c, now);
            }
        }
        now = net.round_trip(&mut c, now + 16);
        let _ = net.round_trip(&mut c, now + 16);
        let ran = net.room.fig[me].pos(net.room.t).0 - start.0;
        assert!(ran > 6 * M, "ran {} m", ran / M);
        if net.room.fig[me].primary != weapons::SMG {
            missed.push(side);
        }
    }
    assert!(missed.is_empty(), "passing at {missed:?} cm to the side");
}

/// Finding 7. The shop is to stand under the line in the middle of the
/// screen ("Rundan börjar om ..."), so that the time left to buy is
/// seen. From 768 pixels high it does; in 1280 x 720 it covers two
/// thirds of the line.
#[test]
fn review_0055_the_shop_stands_under_the_line_from_720_high() {
    let mut over = Vec::new();
    for (w, h) in [
        (1280.0f32, 720.0f32),
        (1366.0, 768.0),
        (1280.0, 800.0),
        (1920.0, 1080.0),
    ] {
        let l = crate::shop::layout(w, h, |ph| crate::shop_top(h, ph));
        // The line is 36 high at a quarter of the way down, and more.
        let line_end = h * 0.26 + 36.0;
        if l.panel.y < line_end {
            over.push(format!(
                "{w} x {h}: the shop's top at {}, the line to {line_end}",
                l.panel.y
            ));
        }
        assert!(l.panel.y + l.panel.h <= h, "{w} x {h}");
    }
    assert!(over.is_empty(), "{over:#?}");
}

/// Finding 8. Keys kept before Arena 5 with F as the first key that
/// fires, set so by the player (here with the left button second): after
/// Arena 5 F looks the weapon over instead. Only the second key of the
/// fire, which a new game had as F, was meant to move (`Keys::read`);
/// with F alone set to fire, nothing fires.
#[test]
fn review_0055_a_fire_key_set_by_the_player_is_kept() {
    use crate::keys::{act, Keys, MOUSE, NONE};
    let mut set = Keys::new().set;
    set[act::FIRE] = [0x09, MOUSE + 1];
    let mut b = alloc::vec![1u8, 20];
    for place in &set[..20] {
        for code in place {
            b.extend_from_slice(&(*code as u16).to_le_bytes());
        }
    }
    mock::reset();
    crate::skar_tests::hand_over();
    mock::with(|h| {
        h.caps.storage = true;
        h.state.insert(b"arena-keys".to_vec(), b.clone());
    });
    let k = Keys::load();
    assert_eq!(k.act_of(0x09), Some(act::FIRE), "{:?}", k.set[act::FIRE]);
    let _ = NONE;
}

// ---- granskning 0057 (docs/reviews/0057-arena-6.md) -------------------------
//
// Written by the reviewer of PR 57, who did not write the page. A test
// that is red on the branch as reviewed is ignored and names its finding.
// (The stand-in measures text as wide as `vy_sdk::mock::CHAR_WIDTH_FACTOR`
// says, a little wider than the client's font; what is seen in the
// client is in the review.)

/// The page in a room, the round on, the window `w` by `h`.
fn review_0057_in_a_round(w: f32, h: f32) -> Table {
    let mut t = Table::new();
    t.enter_a_room();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    t.page.resize(Window {
        width: w,
        height: h,
        scale: 1.0,
    });
    t.frames(2);
    t
}

/// What the page drew in one frame.
fn review_0057_ops(t: &mut Table) -> Vec<Op> {
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let ops = mock::with(|h| {
        let ops = h.frame_ops().to_vec();
        h.ops.clear();
        ops
    });
    t.serve();
    ops
}

/// A line of the feed, shown from `since`.
fn review_0057_line(
    by: &str,
    assist: Option<&str>,
    flash: Option<&str>,
    out: &str,
    weapon: u8,
    how: i32,
    since: i64,
) -> crate::client::Feed {
    use alloc::string::String;
    crate::client::Feed {
        by: String::from(by),
        by_team: 1,
        out: String::from(out),
        out_team: 0,
        weapon,
        how,
        assist: assist.map(|a| (String::from(a), 1)),
        flash: flash.map(|f| (String::from(f), 1)),
        mine: false,
        since,
    }
}

/// Finding 3. The feed is drawn over the rounds and the time at the top
/// in the middle, and covers them, when its lines are wider than the room
/// between that panel and the window's right edge: in 800 x 600 already
/// with the bots' names of the case `-flode` (236 points are free; in
/// the client a line with a helper is 300 to 370 wide). In 1280 x 800
/// the client's font covers the panel with names of twelve letters, as
/// players may have; the stand-in's is a little narrower there and
/// leaves eight tenths of a point.
#[test]
fn review_0057_the_feed_leaves_the_rounds_and_the_time_be() {
    use arena_rules::out;
    let mut covered = Vec::new();
    for (w, h, names) in [
        (800.0f32, 600.0f32, ["Skruv", "Kugge", "Bricka"]),
        (
            1280.0,
            800.0,
            ["Skjutmastare", "Hjalpredan12", "Offerlammet1"],
        ),
    ] {
        let mut t = review_0057_in_a_round(w, h);
        let now = t.now;
        t.page.client.feed = alloc::vec![
            review_0057_line(
                names[0],
                Some(names[1]),
                None,
                names[2],
                weapons::RIFLE,
                out::WALL | out::HEAD,
                now,
            ),
            review_0057_line(
                "Mes 80",
                Some("Nit"),
                None,
                "Lager",
                weapons::SNIPER,
                out::BODY,
                now
            ),
        ];
        let ops = review_0057_ops(&mut t);
        // The panel with the rounds and the time: 300 wide in the middle,
        // from 8 to 58.
        let (sx0, sx1) = ((w - 300.0) / 2.0, (w + 300.0) / 2.0);
        for o in &ops {
            if let Op::Rect {
                x, y, w: rw, h: rh, ..
            } = o
            {
                let feed_row = *rh == 24.0 && ((*y - 11.0) / 28.0).fract() == 0.0 && *y < 58.0;
                if feed_row && *x < sx1 && x + rw > sx0 {
                    covered.push(format!(
                        "{w} x {h}: a line of the feed from {x} to {}, the panel from {sx0} to {sx1}",
                        x + rw
                    ));
                }
            }
        }
    }
    assert!(covered.is_empty(), "{covered:#?}");
}

/// Finding 4. The score table's new column "assist" takes its width
/// from the names: in 800 x 600 a name has 68 points less than before,
/// and the player's own name of twelve letters breaks onto a second line
/// over the next row ("Skjutmas" / "tare" over "Vev (bot)").
#[test]
fn review_0057_a_name_of_twelve_letters_fits_the_table_in_800_x_600() {
    let mut t = review_0057_in_a_round(800.0, 600.0);
    let me = t.slot();
    let name = b"Skjutmastare";
    t.room().fig[me].name[..name.len()].copy_from_slice(name);
    t.room().fig[me].name_len = name.len() as u8;
    t.frames(4);
    let tab = t.page.menu.keys.set[crate::keys::act::SCORES][0];
    mock::with(|h| h.keys_down = alloc::vec![tab]);
    let ops = review_0057_ops(&mut t);
    let (max_w, size) = ops
        .iter()
        .find_map(|o| match o {
            Op::Text {
                text,
                max_w,
                style_id,
                ..
            } if text == "Skjutmastare" => Some((*max_w, *style_id)),
            _ => None,
        })
        .unwrap_or_else(|| {
            let texts: Vec<&str> = ops
                .iter()
                .filter_map(|o| match o {
                    Op::Text { text, .. } => Some(text.as_str()),
                    _ => None,
                })
                .collect();
            panic!("the table shows the player's name: {texts:?}")
        });
    let wide = mock::with(|h| {
        h.styles[usize::try_from(size - 1).unwrap()].size_px * mock::CHAR_WIDTH_FACTOR
    }) * name.len() as f32;
    assert!(
        wide <= max_w,
        "the name is {wide} wide and has {max_w} before the first column"
    );
}

/// Finding 5. One who both took the health and blinded is named twice in
/// the line: "Skruv + Kugge + (light) Kugge". The rules count it once.
#[test]
fn review_0057_a_helper_is_named_once_in_the_feed() {
    let mut t = review_0057_in_a_round(1280.0, 800.0);
    let now = t.now;
    t.page.client.feed = alloc::vec![review_0057_line(
        "Skruv",
        Some("Kugge"),
        Some("Kugge"),
        "Bricka",
        weapons::RIFLE,
        arena_rules::out::BLIND_OUT,
        now,
    )];
    let ops = review_0057_ops(&mut t);
    let named = ops
        .iter()
        .filter(|o| matches!(o, Op::Text { text, .. } if text == "Kugge"))
        .count();
    assert_eq!(named, 1);
}

/// The knives in the shop: with the group picked, the digits 1 to 7 buy
/// the seven in the order the rows show them, and 8 and 9 buy nothing.
#[test]
fn review_0057_the_shop_s_digits_buy_each_of_the_seven_knives() {
    use arena_rules::weapons::gear;
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    t.room().fig[me].money = 9_000;
    t.frames(4);
    assert!(t.page.client.may_buy());
    t.key(crate::KEY_B);
    assert!(t.page.shop);
    let knives = crate::shop::GROUPS[5].1;
    assert_eq!(knives.len(), 7);
    let mut money = 9_000;
    for (k, ware) in knives.iter().enumerate() {
        t.key(crate::KEY_1 + 5);
        assert_eq!(t.page.shop_group, Some(5));
        t.key(crate::KEY_1 + k as i32);
        t.frames(6);
        let make = ware.item - gear::BLADE;
        assert_eq!(t.room().fig[me].blade, make, "{}: {}", k + 1, ware.name);
        money -= weapons::blade::PRICE[usize::from(make)];
        assert_eq!(t.room().fig[me].money, money, "{}", ware.name);
    }
    t.key(crate::KEY_1 + 5);
    for digit in [7, 8] {
        t.key(crate::KEY_1 + digit);
        t.frames(6);
        assert_eq!(t.page.shop_group, Some(5), "{}", digit + 1);
        assert_eq!(t.room().fig[me].money, money);
    }
    // The prices go up from 1 to 7, as the notes say.
    let prices: Vec<u16> = knives
        .iter()
        .map(|w| crate::shop::price(w.item, arena_rules::faction::NONE))
        .collect();
    assert!(prices.windows(2).all(|p| p[0] < p[1]), "{prices:?}");
}

// ---- Arena 7: the last one standing (on Byn until Arena 19, on Staden) -------

fn staden() -> u8 {
    arena_rules::maps::MAPS
        .iter()
        .position(|m| m.name == "Staden")
        .unwrap() as u8
}

/// From the start menu into a room of the last one standing on Byn, its
/// game under way.
fn alone_in_town(w: f32, h: f32) -> Table {
    let mut t = Table::new();
    t.frames(70);
    t.page.menu.show_setup(Setup {
        mode: mode::LAST,
        map: staden(),
        ..Setup::DEFAULT
    });
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    assert_eq!(t.asked, ["SIST1"]);
    t.click(W / 2.0, H / 2.0);
    assert!(t.locked);
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    t.page.resize(Window {
        width: w,
        height: h,
        scale: 1.0,
    });
    t.frames(2);
    t
}

/// Skärgården in its own dress (Arena 36), played from the menu on: the page
/// goes into a room there, is drawn, walks, shoots, takes the flag and brings it
/// home, a weapon dropped in the sea floats, the gulls are heard, and the
/// client refuses nothing of it.
#[test]
fn the_archipelago_is_played_in_its_own_dress() {
    let map = (0..arena_rules::maps::MAPS.len())
        .find(|&k| crate::skar::on(k))
        .unwrap() as u8;
    let mut t = Table::new();
    t.frames(70);
    t.page.menu.show_setup(Setup {
        mode: mode::FLAG,
        map,
        ..Setup::DEFAULT
    });
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live && t.page.client.world.map == map);
    t.click(W / 2.0, H / 2.0);
    assert!(t.locked);
    let mut waited = 0;
    while !t.page.three.ready(usize::from(map)) {
        t.frames(1);
        waited += 1;
        assert!(waited < 150, "the map is there in two seconds and a half");
    }
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    let me = t.slot();
    for j in (0..arena_rules::SLOTS).filter(|&j| j != me) {
        t.room().fig[j].mind.think_at = i64::MAX;
    }
    // It walks the way it looks.
    let stands = |t: &mut Table| {
        let room = t.room();
        room.fig[me].body(room.t).p
    };
    let from = stands(&mut t);
    mock::with(|h| h.keys_down = vec![crate::KEY_W]);
    t.frames(60);
    mock::with(|h| h.keys_down.clear());
    let to = stands(&mut t);
    let far = f64::from(to.0 - from.0).hypot(f64::from(to.1 - from.1)) / f64::from(M);
    assert!(far > 2.0, "{far:.1} m in a second");
    // The place is in the list: its ground, its trees and its water.
    t.keep_ops = true;
    t.frames(1);
    let many = |t: &Table, what: fn(&Op) -> bool| t.last_ops.iter().filter(|o| what(o)).count();
    assert!(many(&t, |o| matches!(o, Op::Mesh { .. })) > 20);
    assert!(many(&t, |o| matches!(o, Op::Many { .. })) > 5);
    assert!(many(&t, |o| matches!(o, Op::Water { .. })) > 0);
    // A shot.
    let left = t.page.client.rounds().0;
    t.click(W / 2.0, H / 2.0);
    t.frames(20);
    assert!(t.page.client.rounds().0 < left, "a shot was fired");
    // The flag, and home with it.
    let flag = t.room().flag.p;
    t.room().place_on(me, (flag.0, flag.1), flag.2 + M / 2, 0);
    t.frames(250);
    assert_eq!(usize::from(t.room().flag.by), me, "the flag is carried");
    let team = t.room().fig[me].team;
    let side = t.room().side(team);
    let home = t.room().the_map().spawn(side, 2);
    let won = t.room().score[usize::from(team)];
    t.room().place_on(me, home, M, 0);
    t.frames(60);
    assert_eq!(t.room().score[usize::from(team)], won + 1);
    // The gulls and the swell were made, and are heard.
    assert!(!t.page.airs.work());
    assert!(mock::with(|h| !h.plays.is_empty()));
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// The menu has five games, the last one standing third, with Staden
/// its map: no map of the other games is played alone. (Byn, Bruket and
/// Staden until Arena 19.) The flag fourth, on Gården (Arena 26) and
/// Skärgården (Arena 31); the race fifth, on Virveln (Arena 32).
#[test]
fn the_menu_offers_the_last_one_standing_on_staden() {
    assert_eq!(
        crate::menu::GAMES,
        [mode::OUT, mode::ZONES, mode::LAST, mode::FLAG, mode::RACE]
    );
    assert_eq!(crate::menu::choice_of(mode::LAST), 2);
    // (And Fjället since Arena 30.)
    let fjallet = arena_rules::maps::MAPS
        .iter()
        .position(|m| m.name == "Fjället")
        .unwrap() as u8;
    assert_eq!(crate::menu::maps_of(2), [staden(), fjallet]);
    for small in [0, 1, 3] {
        assert!(!crate::menu::maps_of(small).contains(&staden()));
    }
    let garden = arena_rules::maps::MAPS
        .iter()
        .position(|m| m.name == "Gården")
        .unwrap() as u8;
    let archipelago = arena_rules::maps::MAPS
        .iter()
        .position(|m| m.name == "Skärgården")
        .unwrap() as u8;
    assert_eq!(crate::menu::choice_of(mode::FLAG), 3);
    assert_eq!(crate::menu::maps_of(3), [garden, archipelago]);
}

/// In the game the page shows how many stand and the ring's time, the
/// map in the corner and the feed under it; there is no shop to open
/// and no bot to take over, and the table counts each on its own.
#[test]
fn the_last_one_standing_shows_who_stands_and_has_no_shop() {
    let mut t = alone_in_town(1280.0, 720.0);
    let me = t.slot();
    assert!(says(&mut t, "kvar"));
    assert!(says(&mut t, "utslagna"));
    assert!(says(&mut t, "ringen krymper om"));
    assert!(!t.page.client.may_buy());
    t.key(crate::KEY_B);
    assert!(!t.page.shop, "no shop where everyone is on their own");
    assert_eq!(t.page.client.weapon(), weapons::KNIFE);
    // The table: each on its own, no teams.
    mock::with(|h| h.keys_down = vec![key::TAB]);
    let ops = review_0057_ops(&mut t);
    let names = ops
        .iter()
        .filter(|o| matches!(o, Op::Text { text, .. } if text.ends_with("(bot)")))
        .count();
    assert!(names >= arena_rules::SIDES - 1, "{names} bots in the table");
    assert!(!ops
        .iter()
        .any(|o| matches!(o, Op::Text { text, .. } if text.contains("Lag "))));
    mock::with(|h| h.keys_down.clear());
    // Put out, the player follows a bot and may not take it over.
    let room = t.room();
    room.fig[me].hp = 1;
    room.fig[me].alive = false;
    t.frames(30);
    assert!(!t.page.client.alive());
    assert_eq!(t.page.client.may_take_over(), None);
}

/// Out of the ring the page says so, and how far in it is.
#[test]
fn outside_the_ring_the_page_says_how_far_in_it_is() {
    let mut t = alone_in_town(1280.0, 720.0);
    let me = t.slot();
    let room = t.room();
    room.storm.c = [(0, 0); arena_rules::storm::PHASES + 1];
    for j in 0..arena_rules::SLOTS {
        room.fig[j].mind.think_at = i64::MAX;
    }
    let corner = arena_rules::maps::get(staden()).hx - 6 * M;
    room.place(me, (-corner, -corner), 0);
    // Time passes until the ring has closed its first step.
    let until = room.storm.t0 + arena_rules::storm::WAIT[0] + arena_rules::storm::CLOSE[0];
    while t.room().t < until {
        t.now += 500;
        t.room().fig[me].hp = 100;
        t.frames(1);
    }
    t.frames(4);
    assert!(says(&mut t, "Utanför ringen"));
}

// ---- Review 0058 (docs/reviews/0058-arena-7.md) ----

/// Finding 2. The ring harms the player as a hit by the player on the
/// player (`hap::HIT` with `a == b`, `State::storm_beat`). The page takes
/// every hit whose `a` is the player as one the player dealt: the mark
/// about the crosshair that says "you hit someone" and its sound, every
/// second outside the ring. And the red at the edge that says where a
/// shot came from points the way of `yaw_of(0, 0)`, the same way of the
/// map whichever way the ring lies.
#[test]
fn review_0058_the_ring_s_harm_is_no_hit_of_the_player_s() {
    let mut t = alone_in_town(1280.0, 720.0);
    let me = t.slot();
    let room = t.room();
    room.storm.c = [(0, 0); arena_rules::storm::PHASES + 1];
    for j in 0..arena_rules::SLOTS {
        room.fig[j].mind.think_at = i64::MAX;
        room.fig[j].trigger = false;
    }
    let corner = arena_rules::maps::get(staden()).hx - 6 * M;
    room.place(me, (-corner, -corner), 0);
    // Past the first step, the ring is closing: the player is outside it.
    let until = room.storm.t0 + arena_rules::storm::WAIT[0] + arena_rules::storm::CLOSE[0];
    while t.room().t < until {
        t.now += 500;
        t.room().fig[me].hp = 100;
        t.frames(1);
    }
    let (hit, hurt) = (t.page.client.hit_at, t.page.client.hurt_at);
    let hp = t.room().fig[me].hp;
    for _ in 0..12 {
        t.now += 250;
        t.frames(1);
    }
    assert!(t.room().fig[me].hp < hp, "the ring harmed the player");
    assert_ne!(t.page.client.hurt_at, hurt, "the page took the harm");
    assert_eq!(
        t.page.client.hit_at, hit,
        "the mark (and the sound) of a hit the player dealt"
    );
    // And no red at an edge: the harm came from no way.
    assert!(t.page.client.hurt_self);
}

/// Finding 1. What a frame on Byn costs to rasterize, measured through
/// the client as the page's cases are (`vy-cli conformance --stats`, the
/// whole frame, the screen's text included, in hundredths of the
/// budget; 100 where the client cut the frame short), against what the
/// page reckons the world may cost (`three::world`): the shares of the
/// clouds and of what shots leave are what is left when the world has
/// had that, the screen its part and a fiftieth is kept (`Shares::of`,
/// as `review_0053_the_world_costs_no_more_than_the_page_reckons_in_any_window`
/// asks it). The reckoning was measured on the maps before Byn. The
/// views: from the tower's lookout (20.5, 21.5, nine metres up) looking
/// a little down (dy 900 at the first sensitivity, 22 degrees) north-
/// east, south-east and south-west; from a house's upper floor; on the
/// ground with smoke near by. Where the client cuts a frame short it
/// draws nothing of the screen (the map, health, the weapon) and half
/// the village, and a second such frame in a row stops the page
/// (SPEC-5.3.3); a player who stands in the lookout and looks down is
/// stopped. The cases are made as `tools/arena_cases.py` makes them,
/// with `map:6 at:205,215,<yaw>,90` and the pointer moved down 900.
#[test]
fn review_0058_byn_costs_no_more_to_draw_than_the_page_reckons() {
    use crate::three::{Eye, Shares};
    // Measured again after the fix: Byn's sun stands almost in the south
    // (`three::weather`), so that the faces of the village, which lie
    // along the world's axes, lie along the shadow map's too, and no
    // long face is charged a box across the map (SPEC-9.3.3). The
    // reviewer's views, and the dearest of eight ways from the lookout
    // in each window.
    let measured: [(f32, f32, f64, &str); 16] = [
        (1280.0, 800.0, 45.0, "lookout, yaw 8192"),
        (1280.0, 800.0, 47.0, "lookout, yaw 24576"),
        (1280.0, 800.0, 49.0, "lookout, yaw 40960"),
        (1280.0, 800.0, 51.0, "lookout, yaw 57344, the dearest way"),
        (
            1280.0,
            800.0,
            44.0,
            "lookout, yaw 40960, dy 500 (arena-1280x800@1-tornet)",
        ),
        (1366.0, 768.0, 46.0, "lookout, yaw 8192"),
        (
            1366.0,
            768.0,
            52.0,
            "lookout, yaw 57344 (arena-1366x768@1-utkik)",
        ),
        (1280.0, 720.0, 47.0, "lookout, the dearest way"),
        (1920.0, 540.0, 52.0, "lookout, the dearest way"),
        (2048.0, 512.0, 54.0, "lookout, the dearest way"),
        (800.0, 600.0, 31.0, "lookout, the dearest way"),
        (
            1280.0,
            800.0,
            39.0,
            "upper floor at (17.8, 25.2), yaw 16384",
        ),
        (1280.0, 800.0, 28.0, "the square (arena-1280x800@1-byn)"),
        (1280.0, 800.0, 38.0, "the square, four clouds near"),
        (1920.0, 540.0, 43.0, "(15, 5) yaw 16384, three clouds near"),
        (1920.0, 540.0, 40.0, "(15, 5) yaw 16384, no smoke"),
    ];
    let mut over = Vec::new();
    for (w, h, part, what) in measured {
        let eye = Eye {
            at: [0.0; 3],
            yaw: 0.0,
            pitch: 0.0,
            focal: h / 2.0 / 0.7536,
            centre: [w / 2.0, h / 2.0],
        };
        let shares = Shares::of(&eye, 1.0);
        let left = f64::from(shares.smoke + shares.puffs + shares.blasts + shares.sparks);
        let pixels = f64::from(w) * f64::from(h);
        let all = 64.0 * pixels.max(1_048_576.0);
        // What the page reckons the world and the screen together at
        // most, in hundredths: what `Shares::of` did not leave over.
        let reckoned = (all - left * pixels - all / 50.0) / all * 100.0;
        if part > reckoned {
            over.push(format!(
                "{w} x {h}, {what}: {part} % against {reckoned:.1} %"
            ));
        }
    }
    assert!(over.is_empty(), "{over:#?}");
}

// ---- Grafik 1: the sky, the shade at the foot of things -----------------------

/// Each map's sky is lighter towards its sun than away from it, warmer by
/// it, and leaves room for the page's tint (no corner past white away
/// from the sun).
#[test]
fn each_sky_glows_towards_its_sun() {
    use crate::math::dot;
    for (k, map) in arena_rules::maps::MAPS.iter().enumerate() {
        let sun = crate::three::sun_of(map.theme);
        let m = crate::models::dome(150.0, 32, 10, sun);
        let l = libm::sqrtf(dot(sun, sun));
        let toward = |i: usize| {
            let p = m.positions[i];
            dot(p, sun) / (150.0 * l)
        };
        let (mut near, mut far) = (0.0f32, 2.0f32);
        for i in 0..m.vertices() {
            let c = m.colors[i];
            let b = (f32::from(c[0]) + f32::from(c[1]) + f32::from(c[2])) / 765.0;
            if toward(i) > 0.97 {
                near = near.max(b);
                assert!(c[2] <= c[0], "{k}: warmer by the sun");
            }
            if toward(i) < 0.0 {
                far = far.min(b);
                assert!(b < 0.86, "{k}: room for the tint away from the sun");
            }
        }
        assert!(near > far + 0.15, "{k}: {near} by the sun, {far} away");
    }
}

/// The skirts lie just over the floor, facing up, grey from dark at the
/// foot of what stands there to the floor's own white; each piece is no
/// longer than `SKIRT_PIECE` along and a skirt's width across, and none
/// lies in a solid that has skirts of its own.
#[test]
fn the_floor_is_shaded_at_the_foot_of_what_stands_on_it() {
    let metres = crate::models::metres;
    for map in arena_rules::maps::MAPS.iter() {
        let (mut tris, mut darkest) = (0, 255u8);
        for part in 0..crate::models::SKIRT_PARTS {
            let m = crate::models::skirts(map, 4.0, part);
            for n in 0..m.vertices() {
                assert!(
                    (m.positions[n][1] - 0.015).abs() < 1e-6,
                    "just over the floor"
                );
                assert!(m.normals[n] == [0.0, 1.0, 0.0]);
                let c = m.colors[n];
                assert!(c[0] == c[1] && c[1] == c[2] && c[0] >= 150, "{c:?}");
                darkest = darkest.min(c[0]);
            }
            for t in m.indices.chunks(3) {
                let p = [0, 1, 2].map(|k| m.positions[usize::from(t[k])]);
                let span = |a: usize| {
                    let (lo, hi) = p
                        .iter()
                        .fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v[a]), h.max(v[a])));
                    hi - lo
                };
                let (dx, dz) = (span(0), span(2));
                assert!(
                    dx.max(dz) <= 3.0 + 0.76 && dx.min(dz) <= 0.75 + 1e-3,
                    "{dx} by {dz}"
                );
                let mid = [
                    (p[0][0] + p[1][0] + p[2][0]) / 3.0,
                    (p[0][2] + p[1][2] + p[2][2]) / 3.0,
                ];
                // (A step of a race track's banking has no skirts, Arena
                // 32, and a skirt may lie under one: the step hides it.)
                let inside = map.solids.iter().any(|s| {
                    s.z0 == 0
                        && !crate::models::breaks(s)
                        && metres(s.z1) >= 0.3
                        && s.look != arena_rules::maps::look::BANK
                        && metres(s.x0) < mid[0] - 0.01
                        && mid[0] + 0.01 < metres(s.x1)
                        && metres(s.y0) < mid[1] - 0.01
                        && mid[1] + 0.01 < metres(s.y1)
                });
                assert!(
                    !inside,
                    "{}: a skirt's piece at {mid:?} in a solid",
                    map.name
                );
                tris += 1;
            }
        }
        assert!(tris > 200, "{}: {tris}", map.name);
        assert!(darkest < 160, "{}: {darkest}", map.name);
    }
}

/// The horizon's parts are together what it was in one: every thing out
/// there once.
#[test]
fn the_horizon_in_parts_is_whole() {
    for theme in 0..4u8 {
        let n: usize = (0..crate::models::HORIZON_PARTS)
            .map(|p| crate::models::horizon(theme, 30.0, 25.0, p).vertices())
            .sum();
        assert!(n > 0);
        let a = crate::models::horizon(theme, 30.0, 25.0, 0);
        let b = crate::models::horizon(theme, 30.0, 25.0, 1);
        // No position of one part is in the other.
        for p in &a.positions {
            assert!(!b.positions.contains(p) || p[1] == 0.0);
        }
    }
}

// ---- Review 0059 (docs/reviews/0059-grafik-1.md) ----

/// The skirts of a map (`models::skirts`, every part) as polygons on the
/// floor: x and z of their corners, turned so that they go round
/// anticlockwise. (They were quads when this review was written; since
/// the fix they are triangles, and are read as such.)
fn r59_skirts(map: &arena_rules::maps::Map) -> Vec<Vec<[f64; 2]>> {
    let mut out = Vec::new();
    for part in 0..crate::models::SKIRT_PARTS {
        let m = crate::models::skirts(map, 4.0, part);
        assert!(m.vertices() < 65_536, "{}: {}", map.name, m.vertices());
        for t in m.indices.chunks(3) {
            let mut c: Vec<[f64; 2]> = t
                .iter()
                .map(|&i| {
                    let p = m.positions[usize::from(i)];
                    [f64::from(p[0]), f64::from(p[2])]
                })
                .collect();
            if r59_area(&c) < 0.0 {
                c.reverse();
            }
            out.push(c);
        }
    }
    out
}

/// The area of a polygon, positive anticlockwise.
fn r59_area(p: &[[f64; 2]]) -> f64 {
    let n = p.len();
    (0..n)
        .map(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum::<f64>()
        / 2.0
}

/// What of the polygon `p` lies in the convex polygon `c` (anticlockwise).
fn r59_clip(p: &[[f64; 2]], c: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let side = |a: [f64; 2], b: [f64; 2], q: [f64; 2]| {
        (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0])
    };
    let mut out: Vec<[f64; 2]> = p.to_vec();
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        if (b[0] - a[0]).abs() + (b[1] - a[1]).abs() < 1e-9 {
            continue;
        }
        let input = core::mem::take(&mut out);
        for k in 0..input.len() {
            let (s, e) = (input[k], input[(k + 1) % input.len()]);
            let (ds, de) = (side(a, b, s), side(a, b, e));
            if ds >= 0.0 {
                out.push(s);
            }
            if (ds >= 0.0) != (de >= 0.0) {
                let t = ds / (ds - de);
                out.push([s[0] + (e[0] - s[0]) * t, s[1] + (e[1] - s[1]) * t]);
            }
        }
        if out.is_empty() {
            break;
        }
    }
    out
}

/// Whether the point `p` of the floor is in the convex polygon `q`.
fn r59_in(q: &[[f64; 2]], p: [f64; 2]) -> bool {
    let n = q.len();
    (0..n).all(|i| {
        let (a, b) = (q[i], q[(i + 1) % n]);
        (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) >= -1e-9
    })
}

/// Whether something stands at `p` that hides a skirt there, 1.5 cm
/// over the floor.
fn r59_hidden(map: &arena_rules::maps::Map, p: [f64; 2]) -> bool {
    let m = |u: i32| f64::from(crate::models::metres(u));
    map.solids.iter().any(|s| {
        !crate::models::breaks(s)
            && m(s.z0) <= 0.015
            && m(s.z1) > 0.015
            && m(s.x0) < p[0]
            && p[0] < m(s.x1)
            && m(s.y0) < p[1]
            && p[1] < m(s.y1)
    })
}

/// The floor a tenth of a metre out from the foot of every side that has
/// a skirt, every five centimetres along it, where nothing stands there:
/// the points no skirt covers, as (point, whether the floor just past
/// the nearer end of the side, on the solid's side of it, is under
/// another solid). The second is false at an outer corner of the solid,
/// and true where another solid goes on from it.
fn r59_bare_feet(map: &arena_rules::maps::Map) -> Vec<([f64; 2], bool)> {
    let m = |u: i32| f64::from(crate::models::metres(u));
    let quads = r59_skirts(map);
    let (hx, hy) = (m(map.hx), m(map.hy));
    let mut bare = Vec::new();
    for s in map.solids {
        // (What breaks is in no model of the map, Arena 22.)
        if s.z0 != 0 || m(s.z1 - s.z0) < 0.3 || crate::models::breaks(s) {
            continue;
        }
        for (axis, sign) in [(0usize, -1i32), (0, 1), (1, -1), (1, 1)] {
            let plane = match (axis, sign > 0) {
                (0, false) => s.x0,
                (0, true) => s.x1,
                (_, false) => s.y0,
                (_, true) => s.y1,
            };
            // As `models::skirts`: no side that faces away from the floor
            // at its edge.
            if sign * plane >= if axis == 0 { map.hx } else { map.hy } {
                continue;
            }
            let (a0, a1) = if axis == 0 {
                (m(s.y0), m(s.y1))
            } else {
                (m(s.x0), m(s.x1))
            };
            let out = m(plane) + f64::from(sign) * 0.1;
            let within = m(plane) - f64::from(sign) * 0.05;
            let mut t = a0 + 0.025;
            while t < a1 - 0.025 {
                let p = if axis == 0 { [out, t] } else { [t, out] };
                let open = p[0].abs() < hx && p[1].abs() < hy && !r59_hidden(map, p);
                if open && !quads.iter().any(|q| r59_in(q, p)) {
                    let end = if t - a0 < a1 - t {
                        a0 - 0.05
                    } else {
                        a1 + 0.05
                    };
                    let past = if axis == 0 {
                        [within, end]
                    } else {
                        [end, within]
                    };
                    bare.push((p, r59_hidden(map, past)));
                }
                t += 0.05;
            }
        }
    }
    bare
}

/// Finding 1. The note says the corners are cut at a slant "so that the
/// skirts of two sides meet without one lying over the other". Where two
/// solids meet in a corner that goes in (a wall against a wall, the
/// corners of the map, a room's corners in Byn's houses) or stand closer
/// than a skirt is wide, the skirt of one runs on over the skirt of the
/// other: both lie 1.5 cm over the floor, in one plane, with other
/// shades. Which of them is seen is down to how depth rounds: in the
/// headless picture a lighter streak runs out of the corner, where the
/// shade should be darkest; on a graphics card two surfaces in one plane
/// may flicker as the eye moves.
#[test]
fn review_0059_no_two_skirts_lie_over_each_other() {
    let mut found = Vec::new();
    for map in arena_rules::maps::MAPS.iter() {
        let quads = r59_skirts(map);
        let boxes: Vec<[f64; 4]> = quads
            .iter()
            .map(|q| {
                q.iter()
                    .fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| {
                        [
                            b[0].min(p[0]),
                            b[1].min(p[1]),
                            b[2].max(p[0]),
                            b[3].max(p[1]),
                        ]
                    })
            })
            .collect();
        let (mut n, mut area, mut first) = (0, 0.0, None);
        for i in 0..quads.len() {
            for j in i + 1..quads.len() {
                let (a, b) = (boxes[i], boxes[j]);
                if a[2] <= b[0] || b[2] <= a[0] || a[3] <= b[1] || b[3] <= a[1] {
                    continue;
                }
                let both = r59_clip(&quads[i], &quads[j]);
                if both.len() < 3 {
                    continue;
                }
                let a = r59_area(&both).abs();
                if a < 1e-3 {
                    continue;
                }
                let k = both.len() as f64;
                let mid = both
                    .iter()
                    .fold([0.0, 0.0], |s, p| [s[0] + p[0] / k, s[1] + p[1] / k]);
                if r59_hidden(map, mid) {
                    continue;
                }
                n += 1;
                area += a;
                first.get_or_insert(mid);
            }
        }
        if let Some(at) = first {
            found.push(format!(
                "{}: {n} places where two skirts lie over each other, {area:.1} m² in all, one at ({:.2}, {:.2})",
                map.name, at[0], at[1]
            ));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// Finding 2. At an outer corner of a solid the skirts of its two sides
/// do not meet: each is cut at a slant inwards, from the corner at the
/// foot to a skirt's width in from it at the outer edge, and neither
/// reaches out past the corner. So a wedge of bare floor reaches right to
/// the corner, with a hard edge where the shade is darkest (40 % darker
/// at the foot, `FOOT_DARK`). At the end of a thin wall, a side shorter
/// than two skirts' width, the skirt is a lopsided triangle: dark on one
/// side, bare on the other. Cut outwards, the two skirts would meet on
/// the corner's diagonal, as the note says.
#[test]
fn review_0059_the_shade_goes_round_an_outer_corner() {
    let mut found = Vec::new();
    for map in arena_rules::maps::MAPS.iter() {
        let bare: Vec<[f64; 2]> = r59_bare_feet(map)
            .into_iter()
            .filter(|(_, goes_on)| !goes_on)
            .map(|(p, _)| p)
            .collect();
        if let Some(p) = bare.first() {
            found.push(format!(
                "{}: {} bare points by outer corners, one at ({:.2}, {:.2})",
                map.name,
                bare.len(),
                p[0],
                p[1]
            ));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// Finding 2. Where two solids stand in a row with their faces in one
/// plane (a wall built of lengths, the piece under a window and the wall
/// beside it, two crates side by side), both skirts are cut at a slant at
/// the place where they meet, as if each ended at a corner: a notch of
/// bare floor in the shade of a straight wall, as wide at the skirt's
/// outer edge as two skirts are wide.
#[test]
fn review_0059_the_shade_runs_on_where_two_solids_stand_in_a_row() {
    let mut found = Vec::new();
    for map in arena_rules::maps::MAPS.iter() {
        let bare: Vec<[f64; 2]> = r59_bare_feet(map)
            .into_iter()
            .filter(|(_, goes_on)| *goes_on)
            .map(|(p, _)| p)
            .collect();
        if let Some(p) = bare.first() {
            found.push(format!(
                "{}: {} bare points where a solid goes on, one at ({:.2}, {:.2})",
                map.name,
                bare.len(),
                p[0],
                p[1]
            ));
        }
    }
    assert!(found.is_empty(), "{found:#?}");
}

/// No skirt lies past the floor where nothing stands over it: there the
/// ground beyond (`models::outskirts`) is lower and of another tint, or
/// there is none.
#[test]
fn review_0059_no_skirt_lies_past_the_floor_in_the_open() {
    let m = |u: i32| f64::from(crate::models::metres(u));
    let mut found = Vec::new();
    for map in arena_rules::maps::MAPS.iter() {
        let (hx, hy) = (m(map.hx) + 0.01, m(map.hy) + 0.01);
        for q in r59_skirts(map) {
            for k in 0..25 {
                let (u, v) = (0.1 + 0.2 * (k % 5) as f64, 0.1 + 0.2 * (k / 5) as f64);
                let lerp = |a: [f64; 2], b: [f64; 2], t: f64| {
                    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                };
                // Spread over the triangle.
                let (u, v) = if u + v > 1.0 {
                    (1.0 - u, 1.0 - v)
                } else {
                    (u, v)
                };
                let p = lerp(lerp(q[0], q[1], u), q[2], v);
                if (p[0].abs() > hx || p[1].abs() > hy) && !r59_hidden(map, p) {
                    found.push(format!("{}: ({:.2}, {:.2})", map.name, p[0], p[1]));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} points: {:?}",
        found.len(),
        &found[..found.len().min(8)]
    );
}

/// The cases give the page sixty frames (fifty until Arena 19) from Enter to ask for its room
/// (`tools/arena_cases.py`: Enter after the first frame, the answer to
/// the join after fifty more); a `fetch_done` with nothing asked fails
/// the case. The map the page begins on (Hamnen) and what every map
/// needs are built one model a frame before it asks: 45 frames before
/// this branch, 48 with it (a sky, a second part of the horizon and two
/// parts of skirts for every map, the shared sky gone). Byn, which a
/// room can change to, takes 57 (54 before). Arena 15's hand under a
/// fore-end (`models::part::HAND_ON_FORE`, a model for each team) makes
/// it 49 of the 50 (granskning 0077, fynd 4): one model more of what the
/// first map needs, and the cases must give the page more frames. Of
/// Arena 18's six agents only the first of each side is in what a map
/// needs (`three::first_parts`); the others come after. Since Arena 19
/// the page begins on Kanalen, twice the floor of Hamnen: 56 frames, and
/// the cases give the page 60.
#[test]
fn review_0059_the_first_map_is_ready_before_the_cases_ask_for_a_room() {
    vy_sdk::mock::reset();
    crate::skar_tests::hand_over();
    let mut three = crate::three::Three::new();
    let mut frames = 0;
    while !three.ready(0) {
        assert!(three.build(0, true).unwrap());
        frames += 1;
    }
    assert!(frames <= 60, "{frames} frames");
}

// ---- Grafik 2: vapnen, flammorna och det skotten lämnar ----

/// A weapon's boxes have their edges taken off and keep a plain box's
/// corners: every corner of a model of one box lies on the box, and the
/// corners a face shares with its strips have that face's own normal.
#[test]
fn a_worked_box_has_a_plain_box_s_corners_and_soft_edges() {
    use crate::arms::Piece;
    for tilt in [0.0f32, 0.3] {
        let piece = Piece::Block {
            c: [0.01, 0.02, 0.1],
            s: [0.02, 0.04, 0.2],
            tilt,
            col: [100, 100, 100],
        };
        let m = crate::models::built_for_tests(&[piece]);
        assert_eq!(m.vertices(), 24, "as many corners as a plain box");
        assert_eq!(m.triangles(), 6 * 2 + 12 * 2 + 8);
        for n in m.normals.iter() {
            let l = n[0] * n[0] + n[1] * n[1] + n[2] * n[2];
            assert!((l - 1.0).abs() < 1e-4, "{n:?}");
        }
        // Untilted, the corners are on the box, and no face's corner is
        // at the box's own corner: the edges are taken off.
        if tilt == 0.0 {
            for p in m.positions.iter() {
                let d = [
                    (p[0] - 0.01).abs() / 0.01,
                    (p[1] - 0.02).abs() / 0.02,
                    (p[2] - 0.1).abs() / 0.1,
                ];
                assert!(d.iter().all(|v| *v <= 1.0 + 1e-4), "{p:?}");
                assert_eq!(
                    d.iter().filter(|v| (**v - 1.0).abs() < 1e-4).count(),
                    1,
                    "{p:?}"
                );
            }
        }
    }
}

/// The flash of a shot is turned and sized anew for every shot, and the
/// same for the same one.
#[test]
fn every_flash_is_turned_its_own_way() {
    let a = crate::models::flash_turn(1_000);
    assert_eq!(a, crate::models::flash_turn(1_000));
    let turns: Vec<_> = (0..8)
        .map(|k| crate::models::flash_turn(1_000 + 97 * k))
        .collect();
    for i in 0..turns.len() {
        for j in i + 1..turns.len() {
            assert_ne!(turns[i], turns[j]);
        }
    }
    // Hot where it starts and orange at its ends.
    let m = crate::models::flash();
    let hottest = m.colors.iter().map(|c| u32::from(c[2])).max().unwrap();
    let coolest = m.colors.iter().map(|c| u32::from(c[2])).min().unwrap();
    assert!(hottest > 200 && coolest < 60, "{hottest} {coolest}");
}

/// A shot's mark knows the face it lies on: on a wall that face's way
/// and look, on the ground up, and in the air nothing.
#[test]
fn a_mark_lies_on_the_face_it_took() {
    use crate::client::{surface, GROUND};
    use arena_rules::maps::look;
    // On Staden since Arena 19 (on Hamnen's quay and its red container
    // before).
    let town = &arena_rules::maps::MAPS[usize::from(staden())];
    // The town's wall in the south, y −62 to −60 m, 3.5 m high: its face
    // towards +y, which is +z in the page's terms.
    assert_eq!(
        surface(&town.ground(), [10.0, 2.0, -60.0]),
        Some(([0.0, 0.0, 1.0], look::CONCRETE))
    );
    // The blue container in the yard by it, x 33 to 39 m, y −57.5 to
    // −55 m, its face towards +y.
    assert_eq!(
        surface(&town.ground(), [36.0, 2.0, -55.0]),
        Some(([0.0, 0.0, 1.0], look::CONTAINER_BLUE))
    );
    // Its side towards +x, a centimetre off it.
    assert_eq!(
        surface(&town.ground(), [39.01, 2.0, -56.0]),
        Some(([1.0, 0.0, 0.0], look::CONTAINER_BLUE))
    );
    // The ground, in the open: the main street.
    assert_eq!(
        surface(&town.ground(), [-20.0, 0.0, 2.0]),
        Some(([0.0, 1.0, 0.0], GROUND))
    );
    // In the air.
    assert_eq!(surface(&town.ground(), [-20.0, 1.5, 2.0]), None);
}

/// The hole a shot leaves is flat, within a unit of its middle, and
/// dark there.
#[test]
fn a_hole_is_flat_and_dark_in_its_middle() {
    let m = crate::models::hole();
    assert!(m.triangles() > 0);
    assert!(m
        .positions
        .iter()
        .all(|p| p[2] == 0.0 && p[0].abs() <= 1.0 && p[1].abs() <= 1.0));
    assert!(m.normals.iter().all(|n| *n == [0.0, 0.0, 1.0]));
    let middle = m.colors[0][0];
    assert!(m.colors.iter().all(|c| c[0] >= middle) && middle < 40);
}

/// Each of the player's shots throws out its case, the last few in the
/// air at once.
#[test]
fn every_shot_throws_out_its_case() {
    let mut net = Net::new(7);
    let mut c = Client::new();
    let mut now = 10_000;
    now = net.round_trip(&mut c, now);
    while c.room_now(now) < FREEZE + 100 {
        now += 100;
        now = net.round_trip(&mut c, now);
    }
    let interval = i64::from(weapons::get(weapons::PISTOL).interval);
    let mut shots = Vec::new();
    for _ in 0..4 {
        now += interval + 1;
        c.trigger(true);
        assert!(c.fire(now));
        c.trigger(false);
        shots.push(now);
    }
    let n = crate::client::CASES;
    let last: Vec<i64> = shots.iter().rev().take(n).copied().collect();
    assert_eq!(c.cases.to_vec(), last);
}

// ---- Review 0060 (docs/reviews/0060-grafik-2.md) ----
//
// Written by the reviewer of PR 60, who did not write the page. A test
// that is red on the branch as reviewed is ignored and names its finding.

/// A room in play at the table, the bots standing still, the player
/// alive where it began.
fn review_0060_table() -> Table {
    let mut t = Table::new();
    t.enter_a_room();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    for f in t.room().fig.iter_mut() {
        f.mind.think_at = i64::MAX;
    }
    t.frames(20);
    t
}

/// One frame: every mesh drawn in it, its model and its place (the
/// twelve numbers of the matrix, by rows).
fn review_0060_meshes(t: &mut Table) -> Vec<(i32, [f32; 12])> {
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let all = mock::with(|h| {
        let all = h
            .frame_ops()
            .iter()
            .filter_map(|o| {
                // A glass is laid out as a mesh up to its tint.
                let (model, args): (&i32, &[u8]) = match o {
                    Op::Mesh { model, args } => (model, &args[..]),
                    Op::Glass { model, args } => (model, &args[..]),
                    _ => return None,
                };
                let f = |i: usize| {
                    f32::from_le_bytes([
                        args[4 * i],
                        args[4 * i + 1],
                        args[4 * i + 2],
                        args[4 * i + 3],
                    ])
                };
                Some((*model, core::array::from_fn(f)))
            })
            .collect();
        h.ops.clear();
        all
    });
    t.serve();
    all
}

/// The flat thing laid at `at` on a face that faces `n`: a mesh whose
/// middle is within six centimetres of `at`, whose third axis lies along
/// `n` and whose first two are as long as it (a disc turned and sized on
/// the face, as `three` lays a shot's hole).
fn review_0060_hole_at(
    meshes: &[(i32, [f32; 12])],
    at: [f32; 3],
    n: [f32; 3],
) -> Option<[f32; 12]> {
    let len = |v: [f32; 3]| libm::sqrtf(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]);
    meshes.iter().map(|(_, m)| *m).find(|m| {
        let mid = [m[3] - at[0], m[7] - at[1], m[11] - at[2]];
        let (a, b, c) = ([m[0], m[4], m[8]], [m[1], m[5], m[9]], [m[2], m[6], m[10]]);
        let s = len(c);
        len(mid) < 0.06
            && s > 0.004
            && s < 0.2
            && (c[0] * n[0] + c[1] * n[1] + c[2] * n[2]) / s > 0.99
            && (len(a) / s - 1.0).abs() < 0.01
            && (len(b) / s - 1.0).abs() < 0.01
    })
}

/// Turn the player's look to `p` (page metres).
fn review_0060_look_at(t: &mut Table, p: [f32; 3]) {
    let e = t.page.eye(t.now).at;
    let (dx, dy, dz) = (p[0] - e[0], p[1] - e[1], p[2] - e[2]);
    let tau = core::f64::consts::TAU;
    let yaw = f64::from(libm::atan2f(dx, dz)).rem_euclid(tau);
    let pitch = f64::from(libm::atan2f(dy, libm::sqrtf(dx * dx + dz * dz)));
    t.page.client.yaw = yaw / tau * 65_536.0;
    t.page.client.pitch = pitch / tau * 65_536.0;
    t.frames(2);
}

/// A rules point (units, z up) in the page's terms (metres, y up).
fn review_0060_page(p: (i64, i64, i64)) -> [f32; 3] {
    use crate::client::m;
    [m(p.0), m(p.2), m(p.1)]
}

/// Finding 1. A new client's cases are thrown at `i64::MIN`, and
/// `Three::held` takes that from the page's clock: built with overflow
/// checks, as `cargo test` builds the page for `tools/test_modules.sh`,
/// every frame that draws a weapon in the hands panics until the player
/// has fired three shots (20 of the page's own tests are red there).
/// Here: how long ago each case was thrown can be counted at any time
/// of the page's clock.
#[test]
fn review_0060_a_case_never_thrown_can_be_aged() {
    let c = Client::new();
    for now in [0i64, 1_000, 10_000_000] {
        assert!(
            c.cases.iter().all(|&when| now.checked_sub(when).is_some()),
            "at {now} ms the page's clock less a case's time overflows: {:?}",
            c.cases
        );
    }
}

/// Twelve marks across and two high on a wall `d` metres before the
/// eye, facing it, shot from `since` on, a millisecond apart, the
/// newest last.
fn review_0060_wall_of_marks(t: &Table, d: f32, since: i64) -> Vec<crate::client::Mark> {
    let eye = t.page.eye(t.now);
    let (right, up, ahead) = eye.axes();
    (0..24)
        .map(|k| {
            let (x, y) = (
                -0.55 + 0.1 * (k % 12) as f32,
                if k < 12 { 0.12 } else { -0.12 },
            );
            crate::client::Mark {
                at: core::array::from_fn(|i| eye.at[i] + ahead[i] * d + right[i] * x + up[i] * y),
                since: since + k as i64,
                blood: false,
                n: [-ahead[0], -ahead[1], -ahead[2]],
                on: arena_rules::maps::look::CONCRETE,
            }
        })
        .collect()
}

/// Finding 2. The marks are walked oldest first, and what does not fit
/// in the share (`Shares::sparks`) is left out: close to a wall the
/// first marks' holes and dust take the whole share, and the newest
/// shots leave nothing to be seen. Here 24 shots (as many as one answer
/// carries) have just ended on a wall 1.5 m before the eye.
#[test]
fn review_0060_the_newest_shot_is_drawn_however_many_marks_are_fresh() {
    let mut t = review_0060_table();
    let fresh = review_0060_wall_of_marks(&t, 1.5, t.now - 40);
    t.page.client.marks = fresh.clone();
    t.page.client.tracers.clear();
    let meshes = review_0060_meshes(&mut t);
    let drawn: Vec<bool> = fresh
        .iter()
        .map(|k| review_0060_hole_at(&meshes, k.at, k.n).is_some())
        .collect();
    let count = drawn.iter().filter(|d| **d).count();
    assert!(
        drawn[23],
        "the newest shot's hole is not drawn; {count} of 24 are, the oldest first: {drawn:?}"
    );
}

/// Finding 2, the lines of light: they come after the marks in the same
/// share, but a piece of one costs little, and it is drawn in what the
/// holes leave over. Here 24 holes from two seconds ago lie on a wall
/// 1.2 m before the eye (13 of them are drawn), and a shot has just gone
/// by 8 m off. Green; it is to stay so when the marks are mended.
#[test]
fn review_0060_a_line_of_light_is_drawn_with_holes_close_by() {
    use crate::client::Tracer;
    let mut t = review_0060_table();
    t.page.client.marks = review_0060_wall_of_marks(&t, 1.2, t.now - 2_000);
    let eye = t.page.eye(t.now);
    let (right, up, ahead) = eye.axes();
    let on = |d: f32, x: f32, y: f32| -> [f32; 3] {
        core::array::from_fn(|k| eye.at[k] + ahead[k] * d + right[k] * x + up[k] * y)
    };
    let (from, to) = (on(8.0, 30.0, 0.5), on(8.0, -1.0, 0.5));
    t.page.client.tracers = alloc::vec![Tracer {
        from,
        to,
        since: t.now - 10,
    }];
    let meshes = review_0060_meshes(&mut t);
    let along = |p: [f32; 3]| {
        let d: [f32; 3] = core::array::from_fn(|k| to[k] - from[k]);
        let w: [f32; 3] = core::array::from_fn(|k| p[k] - from[k]);
        let dd = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        let s = ((w[0] * d[0] + w[1] * d[1] + w[2] * d[2]) / dd).clamp(0.0, 1.0);
        let q: [f32; 3] = core::array::from_fn(|k| from[k] + d[k] * s - p[k]);
        libm::sqrtf(q[0] * q[0] + q[1] * q[1] + q[2] * q[2])
    };
    let pieces = meshes
        .iter()
        .filter(|(_, m)| along([m[3], m[7], m[11]]) < 0.02)
        .count();
    let holes = t
        .page
        .client
        .marks
        .iter()
        .filter(|k| review_0060_hole_at(&meshes, k.at, k.n).is_some())
        .count();
    assert!(
        pieces > 0,
        "the line of light of a shot that has just gone by is not drawn; {holes} of 24 holes are"
    );
}

/// Finding 3. A shot that ends where the page finds no face is drawn as
/// on the ground: a hole lying flat in the air, and dust and chips
/// thrown out of nothing. The knife's every blow ends so when it hits
/// nothing (its reach, 1.7 m, ahead), and so does every shot that goes
/// as far as it reaches (the shotgun's 40 m). Here the player's own
/// knife has struck at the air ahead and above.
#[test]
fn review_0060_a_shot_that_ends_in_the_air_leaves_nothing_there() {
    use arena_rules::{hap, maps::MAPS, Hap, HAPS, NOBODY};
    let mut t = review_0060_table();
    let me = t.slot();
    let map = &MAPS[usize::from(t.page.client.world.map) % MAPS.len()];
    let f = t.room().fig[me];
    let eye = arena_rules::shot::eye_of(&f.b);
    let reach = i64::from(weapons::get(weapons::KNIFE).reach);
    let one = i64::from(trig::ONE);
    let pitch = 5_461i16;
    let (yaw, end) = (0..16u16)
        .map(|k| {
            let yaw = f.yaw.wrapping_add(k * 4_096);
            let d = trig::dir(yaw, pitch);
            let end = (
                eye.0 + i64::from(d.0) * reach / one,
                eye.1 + i64::from(d.1) * reach / one,
                eye.2 + i64::from(d.2) * reach / one,
            );
            (yaw, end)
        })
        .find(|(_, end)| crate::client::surface(&map.ground(), review_0060_page(*end)).is_none())
        .expect("air somewhere about the player");
    let at = review_0060_page(end);
    t.page.client.yaw = f64::from(yaw);
    t.page.client.pitch = f64::from(pitch);
    let room = t.room();
    let seq = room.hap_seq;
    room.haps[seq as usize % HAPS] = Hap {
        t: room.t,
        kind: hap::SHOT,
        a: me as u8,
        b: NOBODY,
        c: weapons::KNIFE,
        at: (end.0 as i32, end.1 as i32, end.2 as i32),
    };
    room.hap_seq += 1;
    t.frames(5);
    assert!(
        t.page
            .client
            .marks
            .iter()
            .any(|k| { (0..3).all(|i| (k.at[i] - at[i]).abs() < 0.01) }),
        "the page heard of the blow"
    );
    let meshes = review_0060_meshes(&mut t);
    let there: Vec<[f32; 3]> = meshes
        .iter()
        .map(|(_, m)| [m[3], m[7], m[11]])
        .filter(|p| {
            let d: [f32; 3] = core::array::from_fn(|i| p[i] - at[i]);
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 0.4 * 0.4
        })
        .collect();
    assert!(
        there.is_empty(),
        "a knife's blow into the air at {at:?} leaves {} things drawn there: {there:?}",
        there.len()
    );
}

/// Finding 4. A hole in the ground lies 3 mm over the floor, and the
/// shade at the foot of what stands there (`models::skirts`, 1.5 cm) and
/// what is painted on the floor (2 cm) lie over it: a shot into the
/// ground within 0.3 to 0.75 m of a wall or a crate, or on a painted
/// line, throws up its dust and leaves no hole to be seen. Here a shot
/// has ended on the ground 20 cm from the foot of something that stands
/// on the floor near the player.
#[test]
fn review_0060_a_hole_in_the_ground_lies_over_the_shade_and_the_paint() {
    use crate::client::{surface, Mark, GROUND};
    use arena_rules::maps::MAPS;
    let mut t = review_0060_table();
    let k = usize::from(t.page.client.world.map) % MAPS.len();
    let map = &MAPS[k];
    let skirts: Vec<vy_sdk::m3::Model> = (0..crate::models::skirt_parts(map))
        .map(|p| crate::models::skirts(map, 1.0, p))
        .collect();
    // How high a skirt lies over the floor at (x, z), if one is there.
    let skirt_at = |x: f32, z: f32| -> Option<f32> {
        for s in &skirts {
            for tri in s.indices.chunks_exact(3) {
                let p = [tri[0], tri[1], tri[2]].map(|i| s.positions[usize::from(i)]);
                let side = |a: [f32; 3], b: [f32; 3]| {
                    (b[0] - a[0]) * (z - a[2]) - (b[2] - a[2]) * (x - a[0])
                };
                let (u, v, w) = (side(p[0], p[1]), side(p[1], p[2]), side(p[2], p[0]));
                if (u >= 0.0 && v >= 0.0 && w >= 0.0) || (u <= 0.0 && v <= 0.0 && w <= 0.0) {
                    return Some(p[0][1].max(p[1][1]).max(p[2][1]));
                }
            }
        }
        None
    };
    let eye = t.page.eye(t.now).at;
    let far = |p: [f32; 3]| libm::sqrtf((p[0] - eye[0]).powi(2) + (p[2] - eye[2]).powi(2));
    let (at, under) = map
        .solids
        .iter()
        .filter(|s| s.z0 == 0 && s.z1 >= M && s.x1 - s.x0 >= M / 2)
        .filter_map(|s| {
            let p = [
                crate::client::m(i64::from(s.x0 + s.x1) / 2),
                0.0,
                crate::client::m(i64::from(s.y1 + M / 5)),
            ];
            let free = surface(&map.ground(), p) == Some(([0.0, 1.0, 0.0], GROUND));
            let inside = p[0].abs() < crate::client::m(i64::from(map.hx)) - 1.0
                && p[2].abs() < crate::client::m(i64::from(map.hy)) - 1.0;
            let skirt = skirt_at(p[0], p[2])?;
            (free && inside && far(p) > 2.0).then_some((p, skirt))
        })
        .min_by(|a, b| far(a.0).total_cmp(&far(b.0)))
        .expect("a place on the floor by the foot of something");
    let painted = crate::models::markings(k, None);
    let paint = painted
        .positions
        .iter()
        .map(|p| p[1])
        .fold(0.0f32, f32::max);
    review_0060_look_at(&mut t, at);
    t.page.client.marks = alloc::vec![Mark {
        at,
        since: t.now - 2_000,
        blood: false,
        n: [0.0, 1.0, 0.0],
        on: GROUND,
    }];
    let meshes = review_0060_meshes(&mut t);
    let hole = review_0060_hole_at(&meshes, at, [0.0, 1.0, 0.0]).expect("the hole is drawn");
    let high = hole[7];
    assert!(
        high > under && high > paint,
        "the hole at {at:?} lies {:.1} mm over the floor, the shade there {:.1} mm and the paint {:.1} mm",
        high * 1000.0,
        under * 1000.0,
        paint * 1000.0
    );
}

/// Finding 5. A hole is a disc 4.5 cm about the point the shot took, laid
/// on the face as if the face went on: where a shot takes a face within
/// that of its edge (the top of a crate one ducks behind, the corner of
/// a container one looks round), part of the hole stands out past the
/// edge, in the air. Here a shot has taken the top edge of the front of
/// something low that stands on the floor near the player.
#[test]
fn review_0060_a_hole_at_an_edge_keeps_to_its_face() {
    use crate::client::{m, surface, Mark};
    use arena_rules::maps::MAPS;
    let mut t = review_0060_table();
    let map = &MAPS[usize::from(t.page.client.world.map) % MAPS.len()];
    let eye = t.page.eye(t.now).at;
    let far = |p: [f32; 3]| libm::sqrtf((p[0] - eye[0]).powi(2) + (p[2] - eye[2]).powi(2));
    let (s, at, face) = map
        .solids
        .iter()
        .filter(|s| s.z0 == 0 && s.z1 >= M / 2 && s.z1 <= 3 * M / 2 && s.x1 - s.x0 >= M / 2)
        .filter_map(|s| {
            let x = m(i64::from(s.x0 + s.x1) / 2);
            let (top, front) = (m(i64::from(s.z1)), m(i64::from(s.y0)));
            let at = [x, top, front];
            let face = surface(&map.ground(), at)?;
            // Its front faces -y in the rules, -z in the page's terms;
            // nothing lies on it or stands before it.
            let alone = surface(&map.ground(), [x, top + 0.03, front]).is_none()
                && surface(&map.ground(), [x, top / 2.0, front - 0.03]).is_none();
            (face.0 == [0.0, 0.0, -1.0] && alone && far(at) > 1.5).then_some((*s, at, face))
        })
        .min_by(|a, b| far(a.1).total_cmp(&far(b.1)))
        .expect("something low that stands alone near the player");
    review_0060_look_at(&mut t, at);
    t.page.client.marks = alloc::vec![Mark {
        at,
        since: t.now - 2_000,
        blood: false,
        n: face.0,
        on: face.1,
    }];
    let meshes = review_0060_meshes(&mut t);
    let hole = review_0060_hole_at(&meshes, at, face.0).expect("the hole is drawn");
    let model = crate::models::hole();
    let place = |p: [f32; 3]| -> [f32; 3] {
        core::array::from_fn(|r| {
            hole[4 * r] * p[0] + hole[4 * r + 1] * p[1] + hole[4 * r + 2] * p[2] + hole[4 * r + 3]
        })
    };
    let (top, x0, x1) = (m(i64::from(s.z1)), m(i64::from(s.x0)), m(i64::from(s.x1)));
    let over = model
        .positions
        .iter()
        .map(|p| {
            let w = place(*p);
            (w[1] - top).max(x0 - w[0]).max(w[0] - x1)
        })
        .fold(0.0f32, f32::max);
    assert!(
        over <= 0.005,
        "the hole at the top edge at {at:?} stands {:.1} cm out past the edge of its face",
        over * 100.0
    );
}

/// A worked box (`models::bevelled`, through `built`) is closed: every
/// side of every triangle is a side of one other, no triangle is
/// without area, each faces the way its corners' normals say, and every
/// corner lies on the box, also tilted and also for a box thinner than
/// the bevel would be.
#[test]
fn review_0060_a_worked_box_is_closed_and_lies_on_its_box() {
    use crate::arms::Piece;
    use alloc::collections::BTreeMap;
    let cases = [
        ([0.02f32, 0.04, 0.2], 0.0f32),
        ([0.02, 0.04, 0.2], 0.3),
        ([0.003, 0.002, 0.1], 0.0),
        ([0.3, 0.1, 0.05], -0.5),
        ([0.05, 0.05, 0.05], 1.2),
    ];
    for (s, tilt) in cases {
        let c = [0.01, -0.02, 0.1];
        let m = crate::models::built_for_tests(&[Piece::Block {
            c,
            s,
            tilt,
            col: [90, 90, 90],
        }]);
        let mut sides: BTreeMap<(u16, u16), u32> = BTreeMap::new();
        for t in m.indices.chunks_exact(3) {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
            let p = [t[0], t[1], t[2]].map(|i| m.positions[usize::from(i)]);
            let (u, v) = (
                [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]],
                [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]],
            );
            let x = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let area = libm::sqrtf(x[0] * x[0] + x[1] * x[1] + x[2] * x[2]);
            assert!(area > 0.0, "{s:?} {tilt}: a triangle without area");
            let n = [t[0], t[1], t[2]]
                .map(|i| m.normals[usize::from(i)])
                .iter()
                .fold([0.0f32; 3], |a, n| [a[0] + n[0], a[1] + n[1], a[2] + n[2]]);
            let ln = libm::sqrtf(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
            let along = (x[0] * n[0] + x[1] * n[1] + x[2] * n[2]) / (area * ln);
            assert!(
                along.abs() > 0.5,
                "{s:?} {tilt}: a triangle across its normals ({along})"
            );
        }
        assert!(
            sides.values().all(|&k| k == 2),
            "{s:?} {tilt}: a side that is not shared by two triangles"
        );
        // Untilted again, every corner is on the box.
        let (sn, cs) = (libm::sinf(tilt), libm::cosf(tilt));
        for p in m.positions.iter() {
            let (y, z) = (p[1] - c[1], p[2] - c[2]);
            let back = [p[0] - c[0], y * cs - z * sn, y * sn + z * cs];
            let d: Vec<f32> = (0..3).map(|i| back[i].abs() / (s[i] / 2.0)).collect();
            assert!(d.iter().all(|v| *v <= 1.0 + 1e-3), "{s:?} {tilt}: {p:?}");
            assert!(
                d.iter().any(|v| (*v - 1.0).abs() < 1e-3),
                "{s:?} {tilt}: {p:?}"
            );
        }
    }
}

// ---- Arena 8 ----

/// In play the page builds none of the other maps' models: a frame of
/// play has room for little besides drawing. After the client's warning
/// that a frame took longer than a frame may (SPEC-5.3.3) it builds
/// nothing for a while: a second such frame in a row would stop it.
#[test]
fn after_a_warning_the_page_builds_nothing_for_a_while() {
    let mut t = Table::new();
    t.enter_a_room();
    let map = usize::from(t.page.client.world.map);
    // Before play, between rounds: the other maps' models come.
    assert_ne!(t.room().phase, Phase::Play);
    let before = t.page.three.built;
    t.frames(5);
    assert!(t.page.three.built > before, "nothing built before play");
    // A warning: nothing for a while, and then on again.
    t.page.event(Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    });
    let before = t.page.three.built;
    t.frames(60);
    assert_eq!(t.page.three.built, before, "built after the warning");
    // In play: never another map's.
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    let others = crate::three::tests::other_maps_built(&t.page.three, map);
    t.frames(200);
    assert_eq!(
        crate::three::tests::other_maps_built(&t.page.three, map),
        others
    );
}

/// Delete is a key like any other in the keys' menu; Backspace empties a
/// place.
#[test]
fn delete_can_be_set_to_do_something() {
    let mut t = Table::new();
    let m = &mut t.page.menu;
    m.wait_for(crate::keys::act::USE, 1);
    assert!(m.press(0x4C));
    assert_eq!(m.keys.set[crate::keys::act::USE][1], 0x4C);
    m.wait_for(crate::keys::act::USE, 1);
    assert!(m.press(0x2A));
    assert_eq!(m.keys.set[crate::keys::act::USE][1], crate::keys::NONE);
}

/// A weapon slow to fire again shows how far its next shot is from
/// ready, until it is; a quick one shows nothing.
#[test]
fn a_slow_weapon_shows_when_its_next_shot_is_ready() {
    let mut t = Table::new();
    t.enter_a_room();
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
    let me = t.slot();
    let room = t.page.client.room_now(t.now);
    assert_eq!(t.page.client.next_shot(room), None, "a pistol is quick");
    {
        let f = &mut t.room().fig[me];
        f.primary = weapons::HUNTER;
        f.mag[0] = 5;
        f.spare[0] = 20;
    }
    t.frames(5);
    t.key(0x1E);
    t.frames(2);
    // Being taken out, it is not ready either.
    let room = t.page.client.room_now(t.now);
    assert!(t.page.client.next_shot(room).is_some(), "while it is drawn");
    t.frames(60);
    assert_eq!(t.page.client.weapon(), weapons::HUNTER);
    t.click(W / 2.0, H / 2.0);
    t.frames(2);
    let room = t.page.client.room_now(t.now);
    let part = t
        .page
        .client
        .next_shot(room)
        .expect("its next shot is not ready");
    assert!(part < 0.2, "{part}");
    t.frames(100);
    let room = t.page.client.room_now(t.now);
    assert_eq!(t.page.client.next_shot(room), None, "ready again");
}

// ---- granskning 0061 ----

/// The next frame, as the client has it.
fn review_0061_ops(t: &mut Table) -> Vec<Op> {
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let ops = mock::with(|h| {
        let ops = h.frame_ops().to_vec();
        h.ops.clear();
        ops
    });
    t.serve();
    ops
}

/// The rectangles of a frame: left, top, width, height and corner.
fn review_0061_rects(ops: &[Op]) -> Vec<[f32; 5]> {
    ops.iter()
        .filter_map(|o| match o {
            Op::Rect {
                x, y, w, h, radius, ..
            } => Some([*x, *y, *w, *h, *radius]),
            _ => None,
        })
        .collect()
}

/// Whether two rectangles share any of their inside.
fn review_0061_meet(a: [f32; 4], b: [f32; 4]) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

/// Into a room and its round, with the play begun.
fn review_0061_in_play(t: &mut Table) {
    while t.room().phase != Phase::Play {
        t.frames(10);
    }
}

/// Finding 6. The page builds none of the other maps' models in play.
/// `after_a_warning_the_page_builds_nothing_for_a_while` means to show it,
/// but in its room every model is built in the 368 frames before the
/// round's play begins (379 of 379), so it holds without the change too:
/// with `build(map, true)` in `Page::frame` it is green. Here the page is
/// in play with nothing built: its own map and what every map needs come,
/// and nothing of another map. (Red with `build(map, true)`.)
#[test]
fn review_0061_in_play_the_page_builds_no_other_map() {
    let mut t = Table::new();
    t.enter_a_room();
    review_0061_in_play(&mut t);
    let map = usize::from(t.page.client.world.map);
    t.page.three = crate::three::Three::new();
    let mut played = 0;
    while played < 300 && t.room().phase == Phase::Play {
        t.frames(1);
        played += 1;
    }
    assert!(played >= 250, "{played} frames of play");
    assert!(t.page.three.ready(map), "the map's own models came");
    assert!(t.page.three.nades_ready(), "and what comes after them");
    assert_eq!(
        crate::three::tests::other_maps_built(&t.page.three, map),
        0,
        "other maps' models built in play"
    );
}

/// Finding 4. After the client's warning the page says so on a plate
/// 72 to 96 pixels down, in the middle. In the zone game the zones' panel
/// is there (62 to 114 down, 340 wide): the plate covers the zones'
/// line and their bars.
#[test]
fn review_0061_the_warning_leaves_the_zones_be() {
    let mut t = Table::new();
    t.frames(70);
    t.page.menu.show_setup(Setup {
        mode: mode::ZONES,
        ..Setup::DEFAULT
    });
    t.key(key::ENTER);
    t.frames(8);
    t.click(W / 2.0, H / 2.0);
    review_0061_in_play(&mut t);
    t.page.event(Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    });
    let ops = review_0061_ops(&mut t);
    let said = ops
        .iter()
        .position(|o| matches!(o, Op::Text { text, .. } if text.starts_with("Datorn hann inte")))
        .expect("the warning is said");
    let plate = review_0061_rects(&ops[..said])
        .last()
        .copied()
        .expect("its plate");
    let zones = review_0061_rects(&ops)
        .into_iter()
        .find(|r| r[2] == 340.0 && r[1] == 62.0)
        .expect("the zones' panel");
    assert!(
        !review_0061_meet(
            [plate[0], plate[1], plate[2], plate[3]],
            [zones[0], zones[1], zones[2], zones[3]]
        ),
        "the warning's plate {plate:?} lies over the zones' panel {zones:?}"
    );
}

/// Finding 2. What the player carries is shown with the first key of
/// each on its left, and the picture 30 pixels (a weapon) or 24 (a
/// grenade) from the edge, however wide the key's name is: "Mus 5", a
/// side button of the mouse, which many set for a grenade, and "Delete",
/// which can be set now, run into the picture (as "Num 4" and
/// "Mittenknappen" do).
#[test]
fn review_0061_a_key_s_name_stays_clear_of_its_picture() {
    use crate::keys::{act, MOUSE};
    let mut t = Table::new();
    t.page.menu.keys.bind(act::FLASH, 0, MOUSE + 5);
    t.page.menu.keys.bind(act::KNIFE, 0, 0x4C);
    t.enter_a_room();
    let me = t.slot();
    t.room().fig[me].nades = [0, 1, 0, 0, 0];
    t.frames(5);
    let ops = review_0061_ops(&mut t);
    let mut over = Vec::new();
    for name in ["Mus 5", "Delete"] {
        let k = ops
            .iter()
            .position(|o| matches!(o, Op::Text { text, .. } if text == name))
            .unwrap_or_else(|| panic!("{name} is shown"));
        let Op::Text { x, style_id, .. } = &ops[k] else {
            unreachable!()
        };
        let wide = vy_sdk::text_measure(vy_sdk::StyleId(*style_id), 0.0, name)
            .unwrap()
            .w;
        // The picture: what is drawn after the name, up to the next box
        // or text.
        let mut left = f32::MAX;
        for o in &ops[k + 1..] {
            match o {
                Op::Text { .. } => break,
                Op::Rect { radius, .. } if *radius >= 6.0 => break,
                Op::Rect { x, .. } => left = left.min(*x),
                Op::Path { bytes, .. } => {
                    for c in bytes.chunks(9).filter(|c| c[0] <= 2) {
                        left = left.min(f32::from_le_bytes([c[1], c[2], c[3], c[4]]));
                    }
                }
                _ => {}
            }
        }
        if x + wide > left {
            over.push((name, x + wide - left));
        }
    }
    assert!(
        over.is_empty(),
        "a key's name runs this far into its picture, in pixels: {over:?}"
    );
}

/// Finding 3. A teammate put out by the player costs him a kill and
/// 300 $, but the page says it as it says a foe put out ("Du slog ut
/// …", "Huvudskott! Du slog ut …"), with the same mark and sound of a
/// hit: the player is not told that it was one of his own, or what it
/// cost.
#[test]
fn review_0061_a_teammate_put_out_is_said_as_such() {
    let mut t = Table::new();
    t.enter_a_room();
    review_0061_in_play(&mut t);
    let me = t.slot();
    let team = t.room().fig[me].team;
    let mate = (0..arena_rules::SLOTS)
        .find(|&j| j != me && t.room().fig[j].team == team && t.room().fig[j].alive)
        .expect("a teammate");
    let money = t.room().fig[me].money;
    // Everyone stands still; the teammate two metres before the player,
    // who looks along the yard, with one point of health left.
    for j in 0..arena_rules::SLOTS {
        if j != me {
            let f = &mut t.room().fig[j];
            f.mind.think_at = i64::MAX;
            f.trigger = false;
        }
    }
    let yaw = along_the_yard(&mut t.page.client);
    t.frames(30);
    let at = {
        let room = t.room();
        room.fig[me].pos(room.t)
    };
    t.room()
        .place(mate, ahead(at, yaw, 2), yaw.wrapping_add(32_768));
    t.room().fig[mate].hp = 1;
    t.room().fig[mate].armour = 0;
    t.frames(5);
    t.click(W / 2.0, H / 2.0);
    t.frames(10);
    assert!(!t.room().fig[mate].alive, "the teammate is put out");
    assert!(t.room().fig[me].money < money, "and it cost the player");
    let (text, _) = t.page.client.message.clone().expect("something is said");
    assert!(
        text.contains("lagkamrat") || text.contains("300"),
        "said as for a foe: {text:?}"
    );
}

/// Finding 5. What the player carries stands over the weapon in four
/// rows, with a long weapon and grenades from 604 to 720 down in
/// 1280 x 800. The shop is drawn over it and reaches 648
/// down and to 1180 across: the stack's upper rows lie half under the
/// shop's corner, their keys hidden. (The score table at 800 x 600 does
/// the same to the pistol's row: `arena-800x600@1-tabell`.)
#[test]
fn review_0061_what_is_carried_is_not_half_under_the_shop() {
    let mut t = Table::new();
    t.enter_a_room();
    let me = t.slot();
    assert_eq!(t.room().phase, Phase::Freeze);
    {
        let f = &mut t.room().fig[me];
        f.primary = weapons::RIFLE;
        f.mag[0] = 30;
        f.spare[0] = 90;
        f.nades = [1, 1, 1, 0, 0];
    }
    t.frames(5);
    t.key(0x05);
    assert!(t.page.shop, "the shop is open");
    let ops = review_0061_ops(&mut t);
    let p = t.page.shop_layout().panel;
    let panel = [p.x, p.y, p.w, p.h];
    let inside = |r: [f32; 4]| {
        r[0] >= panel[0]
            && r[1] >= panel[1]
            && r[0] + r[2] <= panel[0] + panel[2]
            && r[1] + r[3] <= panel[1] + panel[3]
    };
    let half: Vec<[f32; 5]> = review_0061_rects(&ops)
        .into_iter()
        .filter(|r| r[4] == 6.0 && r[3] == 26.0 && (r[2] == 176.0 || r[2] == 52.0))
        .filter(|r| {
            let r4 = [r[0], r[1], r[2], r[3]];
            review_0061_meet(r4, panel) && !inside(r4)
        })
        .collect();
    assert!(
        half.is_empty(),
        "rows of what is carried half under the shop {panel:?}: {half:?}"
    );
}

// ---- granskning 0062 ----

/// The red side's chest rig has its straps down the back to its pack
/// (`figures`, the chest of the first red agent, Arena 18; Grafik 3 had
/// them crossed): they lie on the back, and nothing of the chest stands
/// out further behind than the pack, 0.16 m behind the middle and 0.045
/// m deep from there. Straps turned the wrong way stood up and out over
/// the top of the pack like a board (granskning 0062, fynd 1).
#[test]
fn review_0062_the_straps_on_the_back_lie_on_it() {
    use crate::models::{figure_part, part};
    let m = figure_part(part::CHEST, crate::figures::TO_A_SIDE);
    let pack_back = -(0.16 + 0.045) - 0.006;
    let out: Vec<[f32; 3]> = m
        .positions
        .iter()
        .copied()
        .filter(|p| p[2] < pack_back)
        .collect();
    let furthest = out.iter().map(|p| p[2]).fold(0.0f32, f32::min);
    assert!(
        out.is_empty(),
        "{} corners of the red chest stand behind its pack ({pack_back} m), out to {furthest:.3} m",
        out.len()
    );
}

/// No two faces of a figure's part lie side by side in one plane, facing
/// the same way, in different colours: the client cannot tell which is
/// in front (SPEC-D.7.2), and where they overlap the one shows through
/// the other in specks that change as the figure moves. The heel of a
/// boot of boxes was as wide as the boot, so their sides lay in one
/// plane at the heel: on the side of the boot there were dark specks of
/// the sole's colour (granskning 0062, fynd 2). The sculpted figures
/// (Arena 18) are one surface each, and this holds that they stay so.
/// (Tops and bottoms are left out: where two boxes stand on each other
/// the faces between them are inside, and are not seen.)
#[test]
fn review_0062_no_two_sides_of_a_part_lie_in_one_plane() {
    use crate::models::{figure_part, part};
    use alloc::collections::BTreeMap;
    type P = [f64; 3];
    // A side: its corners, its colour and its normal.
    type Side = ([P; 3], [u8; 3], P);
    let sub = |a: P, b: P| [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
    let dot = |a: P, b: P| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let normal = |t: &[P; 3]| {
        let (u, v) = (sub(t[1], t[0]), sub(t[2], t[0]));
        let n = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let l = dot(n, n).sqrt();
        (l > 1e-9).then(|| [n[0] / l, n[1] / l, n[2] / l])
    };
    // The signed area of a polygon in the plane.
    let area = |poly: &[[f64; 2]]| {
        (0..poly.len())
            .map(|k| {
                let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum::<f64>()
            / 2.0
    };
    // What two triangles in one plane have in common, in square metres:
    // the one clipped by the other's edges.
    let common = |a: &[[f64; 2]], b: &[[f64; 2]]| {
        let turn = area(b).signum();
        let mut poly = a.to_vec();
        for k in 0..3 {
            let (e0, e1) = (b[k], b[(k + 1) % 3]);
            let side = |q: [f64; 2]| {
                turn * ((e1[0] - e0[0]) * (q[1] - e0[1]) - (e1[1] - e0[1]) * (q[0] - e0[0]))
            };
            let mut out = Vec::new();
            for j in 0..poly.len() {
                let (s, e) = (poly[j], poly[(j + 1) % poly.len()]);
                let (fs, fe) = (side(s), side(e));
                if fs >= 0.0 {
                    out.push(s);
                }
                if (fs >= 0.0) != (fe >= 0.0) {
                    let r = fs / (fs - fe);
                    out.push([s[0] + (e[0] - s[0]) * r, s[1] + (e[1] - s[1]) * r]);
                }
            }
            poly = out;
        }
        if poly.len() < 3 {
            0.0
        } else {
            area(&poly).abs()
        }
    };
    let mut found = Vec::new();
    for agent in 0..crate::figures::AGENTS {
        for k in 0..part::PARTS {
            let m = figure_part(k, agent);
            // The sides by the plane they lie in, rounded: only those in
            // one bucket can lie in one plane.
            let mut planes: BTreeMap<[i64; 4], Vec<Side>> = BTreeMap::new();
            for i in m.indices.chunks_exact(3) {
                let at = |j: u16| m.positions[usize::from(j)].map(f64::from);
                let t = [at(i[0]), at(i[1]), at(i[2])];
                let Some(n) = normal(&t) else { continue };
                if n[1].abs() >= 0.5 {
                    continue;
                }
                let d = dot(n, t[0]);
                let key = [
                    (n[0] * 200.0).round() as i64,
                    (n[1] * 200.0).round() as i64,
                    (n[2] * 200.0).round() as i64,
                    (d * 5e3).round() as i64,
                ];
                planes
                    .entry(key)
                    .or_default()
                    .push((t, m.colors[usize::from(i[0])], n));
            }
            for tris in planes.values() {
                for (a, (ta, ca, na)) in tris.iter().enumerate() {
                    let d = dot(*na, ta[0]);
                    for (tb, cb, nb) in &tris[a + 1..] {
                        if ca == cb
                            || dot(*na, *nb) < 0.999
                            || tb.iter().any(|q| (dot(*na, *q) - d).abs() > 2e-5)
                        {
                            continue;
                        }
                        let ax = if na[0].abs() > na[2].abs() { 0 } else { 2 };
                        let flat = |t: &[P; 3]| t.map(|q| [q[(ax + 1) % 3], q[(ax + 2) % 3]]);
                        let both = common(&flat(ta), &flat(tb));
                        if both > 1e-6 {
                            found.push(format!(
                                "agent {agent} part {k}: {ca:?} and {cb:?} at {d:.3} m along {na:.2?}, {:.0} mm2",
                                both * 1e6
                            ));
                        }
                    }
                }
            }
        }
    }
    found.dedup();
    assert!(
        found.is_empty(),
        "faces side by side in one plane:\n{}",
        found.join("\n")
    );
}

/// A helmet leaves the eyes free: nothing of it before the face comes
/// lower than the top of the whites of the eyes, of every agent's head
/// as it is worn under a helmet (`part::HEAD_BARE`). A rim over the
/// eyes and the brows has a figure look out through a slit (granskning
/// 0062, fynd 3).
#[test]
fn review_0062_the_helmet_leaves_the_eyes_free() {
    use crate::figures::{corners_of, stuff, AGENTS};
    use crate::models::{figure_part, part};
    for agent in 0..AGENTS {
        let eyes = corners_of(agent, part::HEAD_BARE, stuff::EYE)
            .iter()
            .map(|p| p[1])
            .fold(f32::MIN, f32::max);
        assert!(eyes > 0.1 && eyes < 0.2, "the eyes' top at {eyes}");
        let helmet = figure_part(part::HELMET, agent);
        // Before the face: forward of the cheeks and between the eyes'
        // outer corners.
        let lowest = helmet
            .positions
            .iter()
            .filter(|p| p[2] > 0.085 && p[0].abs() < 0.06)
            .map(|p| p[1])
            .fold(f32::MAX, f32::min);
        assert!(
            lowest >= eyes,
            "agent {agent}: the helmet comes down to {lowest:.4} m before the face, \
             the whites of the eyes reach up to {eyes:.4} m"
        );
    }
}

// ---- granskning 0063 ----

/// Finding 3. What the page works out for its own figure does not grow
/// with the time since the room last answered. On the branch the page
/// walks its figure a tenth of a second at a time among the others from
/// the room's last course on (`walk_among`, `Client::blocks_at`), each
/// step asking where every other one is, and its eight answers kept do
/// not hold a frame's steps: 3.3 s after the last answer, running out of
/// the yard with the team, one question costs many times what it did
/// 0.2 s after. In the client, Hamnen with W held and no answer for 3.5 s
/// draws a frame over the budget, twice, and the page is stopped
/// (`conformance --stats`, the case `arena-1280x800@1-runda` with W
/// held; the code before the branch stays at 27 %).
#[test]
fn review_0063_the_page_s_own_figure_costs_no_more_the_longer_an_answer_takes() {
    use std::time::Instant;
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = net.round_trip(&mut c, 10_000);
    while c.world.phase == Phase::Freeze || c.room_now(now) < FREEZE + 50 {
        now += 50;
        now = net.round_trip(&mut c, now);
    }
    // Out of the yard with the team, and no answer after this one.
    c.keys(now, (1, 0), false, false, false, false);
    now = net.round_trip(&mut c, now);
    let cost = |at: i64| {
        let room = c.room_now(at);
        (0..7)
            .map(|_| {
                let t0 = Instant::now();
                let b = c.my_body(room);
                let spent = t0.elapsed().as_nanos();
                core::hint::black_box(b);
                spent
            })
            .min()
            .unwrap()
    };
    let soon = cost(now + 200);
    let late = cost(now + 3_500);
    // (Timed: the least of seven, against three times the first. On the
    // branch, here: about 1 us 0.2 s after the answer, 11 to 18 us 3.5 s
    // after, 15 us 5 s after.)
    assert!(
        late <= 3 * soon.max(500),
        "{soon} ns 0.2 s after the answer, {late} ns 3.5 s after"
    );
}

/// Finding 8. A look over a weapon that follows another without the
/// weapon being lowered (`INSPECT_CHAIN`) begins where the one before
/// it left the weapon. On the branch the weapon jumps at the moment one
/// trick goes into the next whenever one of the two shows the sides or
/// is played round the ring and the other is not: every gun, which
/// shows its sides, and four knives of the eight.
#[test]
fn review_0063_a_chained_look_goes_on_from_where_the_last_left_the_weapon() {
    use crate::client::INSPECT_CHAIN;
    use crate::three::{inspected, trick};
    let mut jumps = Vec::new();
    let weapons_to_try = [(weapons::RIFLE, 0u8), (weapons::PISTOL, 0)];
    let knives = (0..weapons::blade::KINDS as u8).map(|k| (weapons::KNIFE, k));
    for (wid, make) in weapons_to_try.into_iter().chain(knives) {
        for k in 0..6u8 {
            // The end of one (itself chained or not) and the start of the
            // next, chained.
            // Where the hand is and where the knife is in it, both.
            let end = inspected(trick(wid, make, k), INSPECT_CHAIN, k % 2 == 1);
            let start = inspected(trick(wid, make, k.wrapping_add(1)), 0.0, true);
            let apart = end
                .hand
                .iter()
                .zip(&start.hand)
                .chain(end.in_hand.iter().zip(&start.in_hand))
                .map(|(a, b)| (a - b).abs())
                .fold(0.0f32, f32::max);
            let turned = libm::fabsf(libm::remainderf(
                end.fold - start.fold,
                core::f32::consts::TAU,
            ));
            if apart > 0.02 || turned > 0.05 {
                jumps.push((wid, make, k, apart));
            }
        }
    }
    assert!(jumps.is_empty(), "weapon, make, trick, how far: {jumps:?}");
}

/// Finding 9. A page whose room answers every question, but in another
/// version of the wire (a page kept from before an update meeting the
/// room after it, or the other way), does not say that the server does
/// not answer. On the branch, as before it, the answers are thrown away
/// unread and the page says "Servern svarar inte …" until it gives up
/// after twelve seconds and comes in again; the room keeps a figure that
/// stands still for it all the while.
#[test]
fn review_0063_a_room_of_another_wire_is_not_said_to_be_silent() {
    let mut t = Table::new();
    t.frames(70);
    t.key(key::ENTER);
    let mut said_silent = false;
    for _ in 0..250 {
        t.now += 16;
        mock::with(|h| h.now_ms = t.now);
        let _ = mock::run_frame(&mut t.page, 16);
        said_silent |= mock::with(|h| {
            let found = h.frame_ops().iter().any(
                |o| matches!(o, Op::Text { text, .. } if text.contains("Servern svarar inte")),
            );
            h.ops.clear();
            h.logs.clear();
            h.refusals.clear();
            found
        });
        // The server answers every question; the room's answers begin
        // with the version before this one.
        let open: Vec<(i32, std::string::String, Vec<u8>)> = mock::with(|h| {
            h.fetches
                .iter()
                .filter(|f| f.answer.is_none())
                .map(|f| (f.id, f.url.clone(), f.body.clone()))
                .collect()
        });
        for (id, url, body) in open {
            let (status, mut answer) = t.answer(&url, &body);
            if url.ends_with("/sync") && !answer.is_empty() {
                answer[0] = wire::VERSION - 1;
            }
            mock::with(|h| h.answer_fetch(id, answer.clone()));
            t.page.event(Event::FetchDone {
                request: id,
                status,
                bytes: answer.len() as i32,
            });
        }
    }
    assert!(
        !said_silent,
        "the page says the server does not answer, and it answers every question"
    );
}

/// The start menu lists the open rooms where people play, the fullest
/// first; a click on one goes into it, and "Spela nu" goes into the
/// fullest of its game with a place (Arena 10).
#[test]
fn the_start_menu_lists_where_people_play() {
    let mut t = Table::new();
    let now = t.now;
    for (code, game, people) in [("UT2", mode::OUT, 1usize), ("ZON3", mode::ZONES, 2)] {
        let mut room = State::new();
        room.open(3);
        let setup = Setup {
            mode: game,
            map: arena_rules::ANY_MAP,
            bots: 1,
            fill: true,
            takeover: true,
        };
        for k in 0..people {
            room.join_as(format!("P{k}").as_bytes(), Some(setup), true)
                .unwrap();
        }
        t.rooms
            .push((std::string::String::from(code), room, now, 0));
    }
    t.frames(70);
    assert_eq!(t.page.menu.played[0][1], 1, "UT2");
    assert_eq!(t.page.menu.played[1][2], 2, "ZON3");
    assert!(says(&mut t, "Öppet rum 3"), "listed");
    assert!(says(&mut t, "Öppet rum 2"), "listed");
    // The fullest first: a click chooses it, and "Gå med" goes in.
    let places = t.page.menu.places(W, H, crate::menu::Shown::Start);
    let first = t.page.menu.room_row(&places, 0);
    t.click(first.x + first.w / 2.0, first.y + first.h / 2.0);
    t.frames(2);
    assert!(t.asked.is_empty(), "only chosen");
    t.click(places.join.x + 10.0, places.join.y + 10.0);
    t.frames(4);
    assert_eq!(
        t.asked.last().map(|c| c.as_str()),
        Some("ZON3"),
        "{:?}",
        t.asked
    );
    assert!(t.page.client.live, "in the room");
    // Out, and "Spela nu" with Utslagning chosen: the fullest of its
    // open rooms with a place.
    t.page.leave(t.now);
    t.page.menu.set_game(0);
    t.frames(4);
    t.key(key::ENTER);
    t.frames(4);
    assert_eq!(t.asked.last().map(|c| c.as_str()), Some("UT2"));
}

/// The host of a room of one's own starts the match afresh from the
/// pause menu, and everyone is told (Arena 10).
#[test]
fn the_host_starts_the_match_afresh_from_the_pause_menu() {
    let mut t = Table::new();
    // A room of the player's own: an open room has no host.
    t.frames(70);
    let now = t.now;
    t.page.enter(true, now);
    t.frames(8);
    t.click(W / 2.0, H / 2.0);
    t.frames(200);
    let before = t.room().matches;
    assert!(t.page.client.hosts(), "the only person is the host");
    t.key(key::ESCAPE);
    t.frames(2);
    assert_eq!(
        t.page.menu_shown(),
        Some(crate::menu::Shown::Pause { host: true })
    );
    let r = t
        .page
        .menu
        .places(W, H, crate::menu::Shown::Pause { host: true })
        .restart;
    // Once asks (granskning 0064), again starts it afresh.
    t.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
    t.frames(10);
    assert_eq!(t.room().matches, before, "asked first");
    assert!(says(&mut t, "Klicka igen för att starta om"));
    t.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
    t.frames(10);
    assert_eq!(t.room().matches, before.wrapping_add(1), "a new match");
    let (text, _) = t.page.client.message.clone().expect("said");
    assert_eq!(text, "Värden startade om matchen");
}

/// "Spela nu" into the fullest open room, which has filled since the
/// server last said: on to the next, and round from the last to the
/// first, rather than "Det är fullt just nu" with places left
/// (granskning 0064, smått).
#[test]
fn play_now_goes_round_from_the_last_open_room_to_the_first() {
    let mut t = Table::new();
    let mut room = State::new();
    room.open(9);
    for k in 0..arena_rules::SIDES - 1 {
        room.join_as(format!("P{k}").as_bytes(), Some(Setup::DEFAULT), true)
            .unwrap();
    }
    t.rooms.push(("UT9".into(), room, t.now, 0));
    t.frames(70);
    assert_eq!(t.page.menu.played[0][8], 9, "UT9, as the server said");
    t.rooms[0]
        .1
        .join_as(b"Sist", Some(Setup::DEFAULT), true)
        .unwrap();
    t.key(key::ENTER);
    t.frames(12);
    assert_eq!(t.asked, ["UT9", "UT1"]);
    assert!(t.page.client.live && t.page.code == "UT1");
}

/// A key set for one act that another act had is taken from it, and the
/// keys' page says so, so that nobody finds it gone later (Arena 10).
#[test]
fn a_key_taken_from_another_act_is_said() {
    use crate::keys::act;
    let mut t = Table::new();
    t.frames(5);
    let use_key = t.page.menu.keys.set[act::USE][0];
    assert_ne!(use_key, crate::keys::NONE);
    t.page.menu.open_keys();
    t.page.menu.wait_for(act::JUMP, 1);
    assert!(t.page.menu.press(use_key));
    assert_eq!(t.page.menu.keys.set[act::JUMP][1], use_key);
    assert_eq!(
        t.page.menu.keys.set[act::USE][0],
        crate::keys::NONE,
        "taken"
    );
    let said = format!(
        "{} gjorde förut \"{}\": den rutan är nu tom.",
        crate::keys::key_name(use_key),
        crate::keys::NAMES[act::USE]
    );
    assert!(says(&mut t, &said), "{said}");
}

// ---- granskning 0064 ----
//
// Written by the reviewer of PR 17 (docs/reviews/0064-arena-10.md), who
// did not write the page. A test that is red on the branch as reviewed is
// ignored and names its finding.

/// Answer every request the page has open, as the table does, and say
/// how many of them asked how many play in the open rooms. (The table
/// is to be `silent`, so that this is the only one that answers.)
fn review_0064_serve(t: &mut Table) -> usize {
    let open: Vec<(i32, std::string::String, Vec<u8>)> = mock::with(|h| {
        h.fetches
            .iter()
            .filter(|f| f.answer.is_none())
            .map(|f| (f.id, f.url.clone(), f.body.clone()))
            .collect()
    });
    let mut counts = 0;
    for (id, url, body) in open {
        counts += usize::from(url.ends_with("/list"));
        let (status, answer) = t.answer(&url, &body);
        mock::with(|h| h.answer_fetch(id, answer.clone()));
        t.page.event(Event::FetchDone {
            request: id,
            status,
            bytes: answer.len() as i32,
        });
    }
    counts
}

/// `n` frames, the table answering; how many asked how many play.
fn review_0064_frames(t: &mut Table, n: u32) -> usize {
    (0..n)
        .map(|_| {
            t.frame();
            review_0064_serve(t)
        })
        .sum()
}

/// Answer the page's open questions of how many play with `status` and
/// `body`, as a server of one's own choosing would.
fn review_0064_answer_counts(t: &mut Table, status: i32, body: &[u8]) {
    let open: Vec<i32> = mock::with(|h| {
        h.fetches
            .iter()
            .filter(|f| f.answer.is_none() && f.url.ends_with("/list"))
            .map(|f| f.id)
            .collect()
    });
    for id in open {
        mock::with(|h| h.answer_fetch(id, body.to_vec()));
        t.page.event(Event::FetchDone {
            request: id,
            status,
            bytes: body.len() as i32,
        });
    }
}

/// A room of `people`, playing `game`, under `code`: an open room or one
/// of their own (`public`).
fn review_0064_room(t: &mut Table, code: &str, game: u8, people: usize, public: bool) {
    let mut room = State::new();
    room.open(3 + t.rooms.len() as u64);
    let setup = Setup {
        mode: game,
        map: arena_rules::ANY_MAP,
        bots: 1,
        fill: true,
        takeover: true,
    };
    for k in 0..people {
        room.join_as(format!("P{k}").as_bytes(), Some(setup), public)
            .expect("a place");
    }
    let now = t.now;
    t.rooms
        .push((std::string::String::from(code), room, now, 0));
}

/// The start menu asks how many play only while it is up, every four
/// seconds and one question at a time: not in a room, not paused in it,
/// and not again while a question has had no answer (green).
#[test]
fn review_0064_the_start_menu_asks_how_many_play_only_while_it_is_up() {
    let mut t = Table::new();
    t.silent = true;
    assert_eq!(review_0064_frames(&mut t, 70), 1, "at once");
    assert_eq!(review_0064_frames(&mut t, 250), 1, "four seconds on");
    t.key(key::ENTER);
    review_0064_serve(&mut t);
    let mut asked = review_0064_frames(&mut t, 8);
    t.click(W / 2.0, H / 2.0);
    asked += review_0064_serve(&mut t);
    assert!(t.page.client.live);
    asked += review_0064_frames(&mut t, 600);
    t.escape();
    asked += review_0064_serve(&mut t);
    assert!(matches!(
        t.page.menu_shown(),
        Some(crate::menu::Shown::Pause { .. })
    ));
    asked += review_0064_frames(&mut t, 300);
    assert_eq!(asked, 0, "in a room, paused or not");
    t.page.leave(t.now);
    assert_eq!(
        review_0064_frames(&mut t, 200),
        1,
        "back in the start menu, at once"
    );
    // Nobody answers: one question on its way, and no other after it.
    let before = mock::with(|h| h.last_fetch);
    t.frames(1_000);
    let open = mock::with(|h| {
        h.fetches
            .iter()
            .filter(|f| f.url.ends_with("/list") && f.id > before)
            .count()
    });
    assert_eq!(open, 1, "one without an answer");
}

/// Whatever the server answers how many play (an older server's 404,
/// too few bytes, nonsense, no contact), the start menu stands and
/// "Spela nu" goes into a room (green).
#[test]
fn review_0064_the_start_menu_stands_whatever_the_server_says_of_who_plays() {
    let answers: [(i32, Vec<u8>); 4] = [
        (404, b"not found\n".to_vec()),
        (200, vec![1; 5]),
        (200, vec![255; 27]),
        (-1, Vec::new()),
    ];
    for (status, body) in answers {
        let mut t = Table::new();
        t.silent = true;
        for _ in 0..70 {
            t.frame();
            review_0064_answer_counts(&mut t, status, &body);
        }
        assert!(t.refused.is_empty(), "{status}: {:?}", t.refused);
        assert_eq!(t.page.menu_shown(), Some(crate::menu::Shown::Start));
        t.silent = false;
        t.key(key::ENTER);
        t.frames(8);
        assert!(t.page.client.live, "{status}: in a room");
        assert_eq!(t.asked.last().map(|c| c.as_str()), Some("UT1"), "{status}");
    }
}

/// Finding 3. Every room the start menu lists is one a click goes into:
/// a click on a row either does nothing or takes the player into the
/// room the row names. On the branch the list shows a room some friends
/// made by hand under an open room's code ("Utslagning 1 · 3 spelare"),
/// and an open room that is full ("Zoner 1 · 10 spelare"); a click on
/// either is refused by the room, and the page goes on to the next code
/// and puts the player in an empty room (UT2, ZON2) without a word.
#[test]
fn review_0064_the_start_menu_lists_only_rooms_a_click_goes_into() {
    for (code, game, people, public, row) in [
        ("UT1", mode::OUT, 3, false, "Öppet rum 1"),
        ("ZON1", mode::ZONES, arena_rules::SIDES, true, "Fullt"),
    ] {
        let mut t = Table::new();
        review_0064_room(&mut t, code, game, people, public);
        t.frames(70);
        if !says(&mut t, row) {
            continue;
        }
        // Arena 14: the row is chosen, and "Gå med" goes in; or a click
        // on the row chosen.
        let places = t.page.menu.places(W, H, crate::menu::Shown::Start);
        let first = t.page.menu.room_row(&places, 0);
        let asked = t.asked.len();
        t.click(first.x + first.w / 2.0, first.y + first.h / 2.0);
        t.frames(2);
        t.click(places.join.x + 10.0, places.join.y + 10.0);
        t.frames(2);
        t.click(first.x + first.w / 2.0, first.y + first.h / 2.0);
        t.frames(8);
        if t.asked.len() > asked {
            let at = t.at.map(|k| t.rooms[k].0.clone());
            assert_eq!(
                at.as_deref(),
                Some(code),
                "a click on \"{row}\" asked for {:?}",
                &t.asked[asked..]
            );
        }
    }
}

/// The others in a room of one's own have no button to start the match
/// afresh, and a click where the host has it does nothing; when the host
/// starts it afresh, or changes the game, they are told (green).
#[test]
fn review_0064_the_others_are_told_of_the_host_s_restart_and_have_no_button_for_it() {
    let mut t = Table::new();
    let mut room = State::new();
    room.open(4);
    let setup = Setup {
        mode: mode::OUT,
        map: arena_rules::ANY_MAP,
        bots: 0,
        fill: false,
        takeover: true,
    };
    let ada = room.join_with(b"Ada", Some(setup)).unwrap();
    let now = t.now;
    t.rooms
        .push((std::string::String::from("KATT"), room, now, 0));
    t.frames(70);
    t.page.menu.set_code("KATT");
    let now = t.now;
    t.page.enter(true, now);
    t.frames(8);
    t.click(W / 2.0, H / 2.0);
    assert!(t.page.client.live && !t.page.client.hosts());
    t.escape();
    assert_eq!(
        t.page.menu_shown(),
        Some(crate::menu::Shown::Pause { host: false })
    );
    assert!(!says(&mut t, "Starta om matchen"));
    let r = t
        .page
        .menu
        .places(W, H, crate::menu::Shown::Pause { host: true })
        .restart;
    let matches = t.room().matches;
    t.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
    t.frames(10);
    assert_eq!(t.room().matches, matches, "nothing started afresh");
    t.page.resume();
    t.frames(10);
    t.room().input(ada, Input::Restart { seq: 1 });
    t.frames(10);
    let said = t.page.client.message.clone().map(|m| m.0);
    assert_eq!(said.as_deref(), Some("Värden startade om matchen"));
    let zones = Setup {
        mode: mode::ZONES,
        ..setup
    };
    t.room().input(
        ada,
        Input::Setup {
            seq: 2,
            setup: zones,
        },
    );
    t.frames(10);
    let said = t.page.client.message.clone().map(|m| m.0);
    assert_eq!(said.as_deref(), Some("Värden har bytt spel: ny match"));
}

/// Finding 4. A host whose page is of the branch, in a room run by the
/// rules of Arena 9 (as a server runs them until it is started again
/// after an update, docs/multiplayer/README.md), presses "Starta om
/// matchen" and then walks: the figure walks, or the page says that the
/// server runs another version. Here the room is one of Arena 9: it
/// reads questions of version 9 up to an input it does not know (the
/// restart, 11) and answers in version 9. On the branch the restart is
/// never taken, the page says it again in every question, nothing after
/// it is taken either, and the figure stands where it stood, without a
/// word.
#[test]
fn review_0064_a_restart_in_a_room_of_the_wire_before_leaves_nobody_stuck() {
    /// Answer the page's open requests; questions as a room of Arena 9.
    fn serve_as_9(t: &mut Table) {
        let open: Vec<(i32, std::string::String, Vec<u8>)> = mock::with(|h| {
            h.fetches
                .iter()
                .filter(|f| f.answer.is_none())
                .map(|f| (f.id, f.url.clone(), f.body.clone()))
                .collect()
        });
        for (id, url, body) in open {
            let (status, answer) = match (url.ends_with("/sync"), t.at) {
                (true, Some(k)) => {
                    let now = t.now;
                    let (_, room, opened, slot) = &mut t.rooms[k];
                    room.advance(now - *opened);
                    let slot = *slot;
                    let ask = &body[16..];
                    if ask.first() == Some(&9) {
                        let mut unknown = false;
                        let _ = wire::read_ask(ask, |i| {
                            unknown |= matches!(i, Input::Restart { .. });
                            if !unknown {
                                room.input(slot, i);
                            }
                        });
                    }
                    let mut view = [0u8; wire::MAX_VIEW];
                    let n = wire::write_view(room, slot as u8, &mut view);
                    view[0] = 9;
                    (200, view[..n].to_vec())
                }
                _ => t.answer(&url, &body),
            };
            mock::with(|h| h.answer_fetch(id, answer.clone()));
            t.page.event(Event::FetchDone {
                request: id,
                status,
                bytes: answer.len() as i32,
            });
        }
    }
    let mut t = Table::new();
    t.page.menu.show_setup(Setup {
        mode: mode::OUT,
        map: arena_rules::ANY_MAP,
        bots: 0,
        fill: false,
        takeover: true,
    });
    t.frames(70);
    let now = t.now;
    t.page.enter(true, now);
    t.silent = true;
    let step = |t: &mut Table, n: u32| {
        for _ in 0..n {
            t.frame();
            serve_as_9(t);
        }
    };
    step(&mut t, 8);
    t.click(W / 2.0, H / 2.0);
    serve_as_9(&mut t);
    // A page that tells the room's version from its own is not let in.
    let mut moved = false;
    if t.page.client.live {
        assert!(t.page.client.hosts());
        for _ in 0..100 {
            if t.room().phase == Phase::Play {
                break;
            }
            step(&mut t, 10);
        }
        t.escape();
        serve_as_9(&mut t);
        let r = t
            .page
            .menu
            .places(W, H, crate::menu::Shown::Pause { host: true })
            .restart;
        t.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
        serve_as_9(&mut t);
        step(&mut t, 5);
        let me = t.slot();
        let at = t.room().t;
        let before = t.room().pos_at(me, at);
        let forward = t.page.menu.keys.set[crate::keys::act::FORWARD][0];
        mock::with(|h| h.keys_down.push(forward));
        t.page.event(Event::KeyDown {
            code: forward,
            modifiers: Modifiers::default(),
            repeat: false,
        });
        step(&mut t, 120);
        let at = t.room().t;
        let after = t.room().pos_at(me, at);
        moved = arena_rules::geo::dist2(before, after) > i64::from(M).pow(2);
    }
    let said = says(&mut t, "annan version");
    assert!(
        moved || said,
        "two seconds of W: the figure stood still and nothing was said"
    );
}

/// Finding 5. The start menu says what the chosen game is (three games,
/// and this is the only place that tells them apart) also while people
/// play. On the branch the list of rooms takes the description's place
/// whenever anyone plays in an open room.
#[test]
fn review_0064_the_start_menu_says_what_the_game_is_also_while_people_play() {
    let mut t = Table::new();
    review_0064_room(&mut t, "UT1", mode::OUT, 2, true);
    t.frames(70);
    assert!(says(&mut t, "Öppet rum 1"));
    assert!(says(&mut t, "Två lag om fem"));
}

/// Finding 5. In a window 800 wide every row of the list fits in its
/// button, as the client measures text. On the branch "Utslagning 1 · 10
/// spelare", a full room, is wider than its button: in the client it
/// runs over the button's edges at both ends. Arena 14 lists the rooms in
/// columns: each cell of the widest rows fits its column.
#[test]
fn review_0064_every_row_of_the_list_fits_its_button_800_wide() {
    let mut t = Table::new();
    t.page.resize(Window {
        width: 800.0,
        height: 600.0,
        scale: 1.0,
    });
    review_0064_room(&mut t, "UT9", mode::OUT, arena_rules::SIDES, true);
    review_0064_room(&mut t, "SIST1", mode::LAST, 2, true);
    review_0064_room(&mut t, "ZON8", mode::ZONES, 9, true);
    t.frames(70);
    // The widest a room's state and its people can be said.
    let mut info = arena_rules::wire::Info {
        mode: mode::ZONES,
        map: 3,
        phase: arena_rules::Phase::Play as u8,
        round: 12,
        score: [4, 4],
        figures: 10,
        bots: 9,
        standing: 10,
    };
    let mut rooms = t.page.menu.rooms.clone();
    for r in &mut rooms {
        if r.open.is_some_and(|(g, _)| g == 1) {
            r.info = Some(info);
        }
    }
    info.mode = mode::OUT;
    rooms.push(crate::menu::Listed {
        code: "WWWWWWWW".into(),
        open: None,
        players: 1,
        info: Some(info),
    });
    t.page.menu.told(rooms);
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let ops = mock::with(|h| {
        let ops = h.frame_ops().to_vec();
        h.ops.clear();
        ops
    });
    let places = t.page.menu.places(800.0, 600.0, crate::menu::Shown::Start);
    let list = places.list;
    // (A list beside the games does not show them all.)
    let starts: Vec<f32> = (0..5)
        .map(|k| (k, crate::menu::column_x(list.w, k)))
        .filter(|(k, x)| *k == 0 || *x > 0.0)
        .map(|(_, x)| list.x + 12.0 + x)
        .collect();
    let mut over = Vec::new();
    let mut cells = 0;
    for o in &ops {
        if let Op::Text {
            x,
            y,
            text,
            style_id,
            ..
        } = o
        {
            if *y < list.y || *y > list.bottom() {
                continue;
            }
            let Some(k) = starts.iter().position(|s| (s - x).abs() < 0.5) else {
                continue;
            };
            cells += 1;
            let wide = vy_sdk::text_measure(vy_sdk::StyleId(*style_id), 0.0, text)
                .unwrap()
                .w;
            // The stand-in measures 0.6 of the size a letter; the
            // client's font comes to about 0.57 for these words.
            let wide = wide * 0.95;
            let end = starts.get(k + 1).map_or(list.right() - 12.0, |s| s - 8.0);
            if x + wide > end {
                over.push((k, text.clone(), wide, end - x));
            }
        }
    }
    // (The room, its game and its players, beside the games at this width.)
    assert!(cells >= 4 * 3, "{cells} cells");
    assert!(over.is_empty(), "{over:?}");
}

// ---- the music -------------------------------------------------------------

/// The game asks for its tunes: before a round when most of the pause
/// is left, when a round is won or lost (as the game's own short sound
/// for it says), and when a match is.
#[test]
fn the_game_asks_for_its_tunes() {
    use crate::music::Tune;
    use crate::sound::cue;
    let mut net = Net::new(3);
    let mut c = Client::new();
    // Came in as the pause before the first round began (the room's
    // clock is the page's less five seconds): its tune.
    let mut now = net.round_trip(&mut c, 5_000);
    assert_eq!(c.world.phase, Phase::Freeze);
    assert_eq!(c.tune.take(), Some(Tune::Buy));
    let (mut rounds, mut pauses, mut matches) = (0, 0, 0);
    let mut phase = c.world.phase;
    while matches == 0 {
        now += 250;
        now = net.round_trip(&mut c, now);
        let cues: Vec<usize> = c.cues.drain(..).map(|q| q.kind).collect();
        let tune = c.tune.take();
        let was = core::mem::replace(&mut phase, c.world.phase);
        match (was, phase) {
            (Phase::Play, Phase::RoundEnd) => {
                rounds += 1;
                let said = if cues.contains(&cue::WON) {
                    Some(Tune::Won)
                } else if cues.contains(&cue::LOST) {
                    Some(Tune::Lost)
                } else {
                    None
                };
                assert_eq!(tune, said, "round {rounds}");
            }
            (Phase::RoundEnd, Phase::MatchEnd) => {
                matches += 1;
                let mine = c.me().unwrap().team();
                let want = if net.room.winner == mine {
                    Tune::MatchWon
                } else {
                    Tune::MatchLost
                };
                assert_eq!(tune, Some(want));
            }
            (Phase::RoundEnd | Phase::MatchEnd, Phase::Freeze) => {
                pauses += 1;
                assert_eq!(tune, Some(Tune::Buy));
            }
            _ => assert_eq!(tune, None, "{was:?} to {phase:?}"),
        }
        assert!(now < 60 * 60_000, "a match ends");
    }
    assert!(
        rounds >= 5 && pauses >= 4,
        "{rounds} rounds, {pauses} pauses"
    );
    // One who comes in when the pause is nearly over hears no tune for
    // it: the tune leads up to the round's beginning.
    let mut net = Net::new(3);
    let mut late = Client::new();
    net.round_trip(&mut late, 5_000 + FREEZE - 2_000);
    assert_eq!(late.world.phase, Phase::Freeze);
    assert_eq!(late.tune, None);
}

/// The strength of a play of music with the sliders at their first
/// places: the music's 0.6 of the sound's 0.8 of the music's most
/// (`music::FULL`, 620).
const MUSIC_AT_FIRST: i32 = 297;

/// The page plays its music: the menu's tune from when its first part
/// is made, made a little a frame with nothing refused; a room ends it,
/// and the pause before the round has its own; a round won is heard as
/// its tune, in place of the game's own short sound for it.
#[test]
fn the_page_plays_its_music() {
    use crate::music::Tune;
    use crate::sound::cue;
    let mut t = Table::new();
    let mut frames = 0;
    while !t.page.music.made(Tune::MatchLost) {
        t.frame();
        frames += 1;
        assert!(frames < 900, "the music is made in the menu");
    }
    assert!(t.refused.is_empty(), "{:?}", t.refused);
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    assert!(!plays.is_empty());
    assert!(
        plays
            .iter()
            .all(|p| (p.1, p.2, p.3) == (MUSIC_AT_FIRST, MUSIC_AT_FIRST, 1000)),
        "{plays:?}"
    );
    assert_eq!(t.page.music.tune(), Some(Tune::Menu));
    // Into a room.
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    assert_eq!(t.page.music.tune(), None);
    assert!(
        !t.page.music.made(Tune::Menu),
        "the part that played was silenced"
    );
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    assert_eq!(plays.len(), 1, "the tune of the pause: {plays:?}");
    assert_eq!(plays[0].1, MUSIC_AT_FIRST);
    // A round won.
    let won = crate::client::Cue {
        kind: cue::WON,
        at: None,
        gain: 1.0,
    };
    t.page.client.cues.push(won);
    t.page.client.tune = Some(Tune::Won);
    t.frame();
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert!(t.page.bank.kind_of(plays[0].0 as u32) != Some(cue::WON));
    assert_eq!(plays[0].1, MUSIC_AT_FIRST);
    assert!(t.refused.is_empty(), "{:?}", t.refused);
    // Back in the menu its tune begins again, once its part is made
    // again.
    t.page.leave(t.now);
    t.frames(40);
    assert_eq!(t.page.music.tune(), Some(Tune::Menu));
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    assert!(plays.iter().any(|p| p.1 == MUSIC_AT_FIRST), "{plays:?}");
}

/// With the music off nothing of it is played, and a round won is heard
/// as the game's own sound. The strength is kept with the other
/// settings; what an earlier version kept has the music where it
/// stands at first.
#[test]
fn the_music_can_be_turned_off_and_is_kept() {
    use crate::music::Tune;
    use crate::sound::cue;
    // The fourth layout: the version, the mouse, the sound, the mouse
    // turned, the game, two maps, the bots, taking over, the third map,
    // the music, and a name of no length.
    let mut t = Table::with_store(&[4, 44, 80, 0, 0, 0, 0, 2, 1, 0, 0, 0]);
    assert_eq!(t.page.menu.music(), 0.0);
    let mut frames = 0;
    while !t.page.music.made(Tune::MatchLost) {
        t.frame();
        frames += 1;
        assert!(frames < 900);
    }
    assert!(mock::with(|h| h.plays.is_empty()));
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    assert!(mock::with(|h| h.plays.is_empty()));
    t.page.client.cues.push(crate::client::Cue {
        kind: cue::WON,
        at: None,
        gain: 1.0,
    });
    t.page.client.tune = Some(Tune::Won);
    t.frame();
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    assert_eq!(plays.len(), 1, "{plays:?}");
    assert_eq!(t.page.bank.kind_of(plays[0].0 as u32), Some(cue::WON));
    // Kept by the third layout: everything as it was, and the music as
    // at first.
    let t = Table::with_store(&[3, 30, 55, 1, 1, 0, 1, 3, 0, 0, 0]);
    assert_eq!(t.page.menu.music(), 0.6);
    assert_eq!(t.page.menu.volume(), 0.55);
    assert!(t.page.menu.inverted());
    let t = Table::with_store(&[4, 30, 55, 1, 1, 0, 1, 3, 0, 0, 35, 0]);
    assert_eq!(t.page.menu.music(), 0.35);
    assert_eq!(t.page.menu.volume(), 0.55);
}

// ---- granskning 0066 ----
//
// Written by the reviewer of PR 19 (docs/reviews/0066-arena-musik.md),
// who did not write the page. A test that is red on the branch as
// reviewed is ignored and names its finding.

/// The plays the client has answered since the last look, apart: those
/// of the game's own sounds by their kind (`sound::cue`), and those of
/// the music by how long their sound is in ms and how loud.
fn review_0066_plays(t: &Table) -> (Vec<usize>, Vec<(i64, i32)>) {
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    let (mut cues, mut music) = (Vec::new(), Vec::new());
    for p in plays {
        match t.page.bank.kind_of(p.0 as u32) {
            Some(kind) => cues.push(kind),
            None => {
                // (A part that was silenced since is no longer there.)
                let (bytes, rate) = mock::with(|h| h.sounds.get(&p.0).copied()).unwrap_or((0, 1));
                music.push((bytes as i64 * 500 / i64::from(rate), p.1));
            }
        }
    }
    (cues, music)
}

/// The frames of a `Table` until `done` says so, `most` at the most.
fn review_0066_until(t: &mut Table, most: u32, mut done: impl FnMut(&mut Table) -> bool) -> u32 {
    let mut frames = 0;
    while !done(t) {
        t.frame();
        frames += 1;
        assert!(frames <= most, "{most} frames and not there");
    }
    frames
}

/// The page with all its music made, in the start menu: how many frames
/// that took.
fn review_0066_made(t: &mut Table) -> u32 {
    review_0066_until(t, 900, |t| t.page.music.made(crate::music::Tune::MatchLost))
}

/// Put figures of the room out: `whom` says which, by place and team.
fn review_0066_fell(room: &mut State, whom: impl Fn(usize, u8) -> bool) {
    for (i, f) in room.fig.iter_mut().enumerate() {
        if f.present && whom(i, f.team) {
            f.alive = false;
            f.hp = 0;
        }
    }
}

/// What the player is to hear of an answer in which the room went from
/// `was` to `is`, as the page's documents have it (docs/EXEMPEL.md,
/// docs/notes/arena-musik.md): the tune, and the game's own short sound.
fn review_0066_due(
    room: &State,
    slot: usize,
    alone: bool,
    (was, is): (Phase, Phase),
    left: i64,
) -> (Option<crate::music::Tune>, Option<usize>) {
    use crate::music::Tune;
    use crate::sound::cue;
    let mine = if alone {
        slot as u8
    } else {
        room.fig[slot].team
    };
    match (was, is) {
        (Phase::Play, Phase::RoundEnd) if room.winner == mine => (Some(Tune::Won), Some(cue::WON)),
        // Another won; alone, also when nobody stands at the end.
        (Phase::Play, Phase::RoundEnd) if alone || room.winner < 2 => {
            (Some(Tune::Lost), Some(cue::LOST))
        }
        (Phase::RoundEnd, Phase::MatchEnd) if room.winner == mine => (Some(Tune::MatchWon), None),
        (Phase::RoundEnd, Phase::MatchEnd) if !alone && room.winner < 2 => {
            (Some(Tune::MatchLost), None)
        }
        (was, Phase::Freeze) if was != Phase::Freeze && left >= 5_200 => (Some(Tune::Buy), None),
        _ => (None, None),
    }
}

/// Claim 5, the game's side. In each of the three games, with answers
/// 60 ms apart and 1.3 s apart, through rounds the player's side wins,
/// loses, draws and plays out by itself (the player standing, out or
/// in): every answer asks for the tune the documents promise and for no
/// other, the game's own short sound for a round comes with the round's
/// tune and says the same, and no tune is asked for twice. A drawn
/// round between teams has neither; alone, a game nobody is left
/// standing in is lost by all.
#[test]
fn review_0066_each_game_asks_for_the_tune_the_player_is_due_and_no_other() {
    use crate::music::Tune;
    use crate::sound::cue;
    for (game, every) in [
        (mode::OUT, 60i64),
        (mode::OUT, 1_300),
        (mode::ZONES, 60),
        (mode::LAST, 60),
        (mode::LAST, 1_300),
    ] {
        let alone = game == mode::LAST;
        let mut room = State::new();
        room.open(66 + u64::from(game));
        let setup = Setup {
            mode: game,
            ..Setup::DEFAULT
        };
        let slot = room.join_as(b"Prov", Some(setup), false).unwrap();
        let mut net = Net {
            room,
            slot,
            skew: 5_000,
            delay: 30,
        };
        let mut c = Client::new();
        let mut now = net.round_trip(&mut c, 5_000);
        assert_eq!(
            (c.world.phase, c.tune.take()),
            (Phase::Freeze, Some(Tune::Buy))
        );
        let mut phase = Phase::Freeze;
        let mut heard = [0u32; crate::music::TUNES];
        let (mut draws, mut rounds, mut matches) = (0, 0u32, 0);
        while matches < if alone { 9 } else { 3 } {
            now += every;
            now = net.round_trip(&mut c, now);
            let cues: Vec<usize> = c
                .cues
                .drain(..)
                .map(|q| q.kind)
                .filter(|k| [cue::WON, cue::LOST].contains(k))
                .collect();
            let tune = c.tune.take();
            let was = core::mem::replace(&mut phase, c.world.phase);
            let left = c.world.phase_end - c.room_now(now);
            let due = review_0066_due(&net.room, slot, alone, (was, phase), left);
            assert_eq!(
                (tune, cues.as_slice()),
                (due.0, due.1.as_slice()),
                "game {game} every {every}: {was:?} to {phase:?} at {now}, winner {}",
                net.room.winner
            );
            if let Some(tune) = tune {
                heard[tune as usize] += 1;
            }
            if was != phase {
                match phase {
                    Phase::Play => {
                        // The round is decided at once, three times in
                        // four: for the player's side, against it, for
                        // nobody. The fourth goes to the player's side
                        // in the first match and against it in the
                        // second, and is played out in the third (alone,
                        // where a match is a round, in every fourth).
                        rounds += 1;
                        let team = net.room.fig[slot].team;
                        let turn = match (rounds % 4, matches) {
                            (0, 0) if !alone => 1,
                            (0, 1) if !alone => 2,
                            (turn, _) => turn,
                        };
                        match turn {
                            1 if alone => review_0066_fell(&mut net.room, |i, _| i != slot),
                            1 => review_0066_fell(&mut net.room, |_, t| t != team),
                            2 if alone => review_0066_fell(&mut net.room, |i, _| i == slot),
                            2 => review_0066_fell(&mut net.room, |_, t| t == team),
                            3 => review_0066_fell(&mut net.room, |_, _| true),
                            _ => {}
                        }
                    }
                    Phase::RoundEnd => draws += u32::from(net.room.winner == arena_rules::NOBODY),
                    Phase::MatchEnd => matches += 1,
                    _ => {}
                }
            }
            assert!(now < 3 * 60 * 60_000, "the matches end");
        }
        // Every tune there is was due, and a draw was seen.
        let [_, buy, won, lost, match_won, match_lost] = heard;
        assert!(won >= 2 && lost >= 2 && draws >= 2, "{heard:?}");
        // The pause's tune is asked for when the answer that tells of
        // the pause comes within 0.8 s of its beginning: always with
        // answers 60 ms apart, now and then with answers 1.3 s apart.
        // (Now and then is not every game: a round decided here is
        // decided at an answer, so every pause after one begins as far
        // from the answers as the others, and in the last one standing
        // with Arena 11's runs, whose games go otherwise, none of nine
        // came within the 0.8 s. Whether one does is chance; that it is
        // asked for when it does is the check above, at every answer.)
        if every == 60 {
            assert!(buy >= 8, "game {game}: {heard:?}");
        }
        assert!(match_won >= 1, "game {game}: {heard:?}");
        assert_eq!(match_lost >= 1, !alone, "game {game}: {heard:?}");
    }
}

/// The plays of a `Table` frame by frame through a match: what the room
/// went from and to, what the game then asked for, and what was played
/// in the frame after.
struct Review0066Heard {
    /// `(the page's clock, what the room came to, the tune asked for)`.
    asked: Vec<(i64, Phase, crate::music::Tune)>,
    /// `(the page's clock, how long the sound is in ms, how loud)` of
    /// each play of music.
    music: Vec<(i64, i64, i32)>,
    /// The plays of the game's own short sounds for a round won or lost.
    signals: Vec<(i64, usize)>,
    /// The most sounds the client held, and the most bytes.
    held: (usize, usize),
}

/// Play rounds at a `Table` that is in a room: each is decided as soon
/// as it begins, for the player's team and against it in turn, until
/// `matches` matches are over and the pause after the last has begun.
/// `each` is called before every frame.
fn review_0066_play(
    t: &mut Table,
    matches: u32,
    mut each: impl FnMut(&mut Table),
) -> Review0066Heard {
    use crate::sound::cue;
    let me = t.slot();
    let mut heard = Review0066Heard {
        asked: Vec::new(),
        music: Vec::new(),
        signals: Vec::new(),
        held: (0, 0),
    };
    let mut phase = t.room().phase;
    let (mut rounds, mut over, mut done) = (0, 0, false);
    for _ in 0..40_000 {
        each(t);
        t.frame();
        let now = t.now;
        let (cues, music) = review_0066_plays(t);
        heard
            .music
            .extend(music.into_iter().map(|(ms, gain)| (now, ms, gain)));
        heard.signals.extend(
            cues.into_iter()
                .filter(|k| [cue::WON, cue::LOST].contains(k))
                .map(|k| (now, k)),
        );
        let held = mock::with(|h| (h.sounds.len(), h.sounds.values().map(|s| s.0).sum()));
        heard.held = (heard.held.0.max(held.0), heard.held.1.max(held.1));
        if done {
            return heard;
        }
        // What the answer that came after the frame asks for.
        let is = t.room().phase;
        if let Some(tune) = t.page.client.tune {
            heard.asked.push((now, is, tune));
        }
        if is != phase {
            phase = is;
            match is {
                Phase::Play => {
                    rounds += 1;
                    let team = t.room().fig[me].team;
                    let lose = rounds % 2 == 0;
                    review_0066_fell(t.room(), |_, of| (of != team) != lose);
                }
                Phase::MatchEnd => over += 1,
                // One frame more, for what the pause asks for.
                Phase::Freeze if over == matches => done = true,
                _ => {}
            }
        }
    }
    panic!("the matches did not end");
}

/// The strength of a play of music with the sliders where they are at
/// first. (372 as reviewed; since the review the sound's own strength,
/// 0.8 at first, is the strength of the music too, fynd 3.)
const REVIEW_0066_AT_FIRST: i32 = 297;

/// The bytes of everything the page hands the client, once: the game's
/// takes and the music's parts. (9 018 862 until the takes were at
/// 48 000 a second, Arena 14, 11 648 870 before napalm's two,
/// 12 137 330 before the grenade launcher's, Arena 18, 12 216 324
/// before the knife's meeting walls and bodies, Arena 19, 12 486 402
/// before the slide, the breath and the climb, Arena 20, and 13 503 522
/// before a bike's rolling and squeal, Arena 21, and 13 892 562 before
/// wood and plaster breaking and a barricade nailed up, Arena 22, and
/// 14 551 324 before the factions' four, Arena 23, and 15 302 458 before
/// the ears ringing, and 15 546 014 before the shots of the factions' own
/// weapons, Arena 25.)
const REVIEW_0066_HELD_BYTES: usize = 15_900_778;

/// Claim 5, the page's side, with the music on and made. A whole match
/// of nine rounds, won and lost in turn and won at the last: each
/// round's end is heard as its tune and never as the game's own short
/// sound too; each pause before a round has its tune; the match's end
/// has its tune in two parts, the second 4.75 s after the first, and
/// the pause after it its own. Nothing is asked for twice and nothing
/// is played twice; in all 20 plays of music, each in the frame after
/// it was asked for.
#[test]
fn review_0066_a_match_is_heard_tune_by_tune_and_nothing_twice() {
    use crate::music::Tune;
    let mut t = Table::new();
    let frames = review_0066_made(&mut t);
    // "About four seconds after the page was opened" (docs/EXEMPEL.md),
    // at 16 ms a frame.
    // (Five since the game's sounds became recorded takes, Arena 12,
    // six or seven since they are at 48 000 a second, Arena 14, and a
    // little more with the agents and the launcher, Arena 18.)
    // (And a little more since Arena 19: the knife's twelve takes, and the
    // page begins on Kanalen; and since Arena 20 the sprint's fourteen;
    // and since Arena 21 and 22 a bike's and what breaks, twelve.)
    // (And since Arena 37 what lies behind the menu is made before them.)
    assert!((280..=680).contains(&frames), "{frames} frames");
    t.enter_a_room();
    // The menu's tune was played in the menu, and its part was silenced
    // at the door; the pause the room was in has its tune.
    let (_, before) = review_0066_plays(&t);
    assert_eq!(before.last().map(|p| p.0), Some(7_500));
    assert_eq!(t.page.music.tune(), None);
    let heard = review_0066_play(&mut t, 1, |_| {});
    assert!(t.refused.is_empty(), "{:?}", t.refused);
    // What was asked for: a round lost or won and the pause after it,
    // up to the last round (the ninth before Arena 26, the nineteenth
    // since), the match, the pause.
    let asked: Vec<Tune> = heard.asked.iter().map(|a| a.2).collect();
    let last = 2 * u32::from(arena_rules::WIN) - 1;
    let mut due = Vec::new();
    for round in 1..=last {
        due.push(if round % 2 == 1 {
            Tune::Won
        } else {
            Tune::Lost
        });
        due.push(if round < last {
            Tune::Buy
        } else {
            Tune::MatchWon
        });
    }
    due.push(Tune::Buy);
    assert_eq!(asked, due);
    // What was played: each tune in the frame after it was asked for, at
    // the slider's strength, and the match's second part a step later.
    let mut plays = heard.music.iter();
    for (at, _, tune) in &heard.asked {
        let ms = match tune {
            Tune::Won | Tune::Lost => 7_000,
            Tune::MatchWon | Tune::MatchLost => 7_750,
            _ => 7_500,
        };
        assert_eq!(
            plays.next(),
            Some(&(at + 16, ms, REVIEW_0066_AT_FIRST)),
            "{tune:?}"
        );
        if *tune == Tune::MatchWon {
            let second = plays.next().unwrap();
            assert!(
                (4_750..4_750 + 16).contains(&(second.0 - at - 16)),
                "{second:?}"
            );
            assert_eq!((second.1, second.2), (7_750, REVIEW_0066_AT_FIRST));
        }
    }
    assert_eq!(plays.next(), None);
    // Each round's tune and pause, and the match's second part (20 when
    // a match was nine rounds).
    assert_eq!(
        heard.music.len(),
        2 * (2 * usize::from(arena_rules::WIN) - 1) + 2
    );
    assert_eq!(heard.signals, []);
    // Nothing was silenced to make room for the next (each tune's music
    // is over when the next is due), so nothing had to be made again
    // but the menu's part: the game's takes and the music's 15 parts,
    // 12.5 MB of the 16 MiB a page may hold (SPEC-F.2.2). (50 sounds and
    // 6.0 MB before the game's sounds became recorded takes, Arena 12;
    // 9.0 MB before they were at 48 000 a second, Arena 14.)
    let held = t.page.bank.takes() + 15;
    assert_eq!(heard.held, (held, REVIEW_0066_HELD_BYTES));
    assert_eq!(mock::with(|h| h.last_sound), held as i32 + 1);
}

/// Claim 5, the other two states. With the music off, and with the
/// music on but not yet made (the client has warned of the budget all
/// along, so nothing was built), a round's end is heard as the game's
/// own short sound, once, and no music is played; never both and never
/// neither.
#[test]
fn review_0066_with_the_music_off_or_not_made_a_round_ends_with_the_game_s_own_sound() {
    use crate::music::Tune;
    use crate::sound::cue;
    for off in [true, false] {
        let mut t = if off {
            Table::with_store(&[4, 44, 80, 0, 0, 0, 0, 2, 1, 0, 0, 0])
        } else {
            Table::new()
        };
        // The game's own sounds are made; then, with the music on, the
        // client warns every other second from here on.
        review_0066_until(&mut t, 540, |t| t.page.bank.done());
        let warn = |t: &mut Table| {
            if !off && t.frames.is_multiple_of(100) {
                t.page.event(Event::Budget {
                    used_ms: 9,
                    allowed_ms: 8,
                    last_warning: false,
                });
            }
        };
        if off {
            review_0066_made(&mut t);
        } else {
            warn(&mut t);
        }
        t.key(key::ENTER);
        for _ in 0..8 {
            warn(&mut t);
            t.frame();
        }
        assert!(t.page.client.live, "in a room");
        t.click(W / 2.0, H / 2.0);
        mock::with(|h| h.plays.clear());
        let heard = review_0066_play(&mut t, 1, warn);
        assert_eq!(t.page.music.made(Tune::Won), off);
        assert_eq!(heard.music, [], "music off: {off}");
        // A match of rounds won and lost in turn (nine before Arena 26,
        // nineteen since): as many signals, each in the frame after the
        // game asked for the round's tune.
        let kinds: Vec<usize> = heard.signals.iter().map(|s| s.1).collect();
        let due: Vec<usize> = (1..=2 * u32::from(arena_rules::WIN) - 1)
            .map(|r| if r % 2 == 1 { cue::WON } else { cue::LOST })
            .collect();
        assert_eq!(kinds, due, "music off: {off}");
        let asked: Vec<i64> = heard
            .asked
            .iter()
            .filter(|a| matches!(a.2, Tune::Won | Tune::Lost))
            .map(|a| a.0 + 16)
            .collect();
        assert_eq!(heard.signals.iter().map(|s| s.0).collect::<Vec<_>>(), asked);
        assert!(t.refused.is_empty(), "{:?}", t.refused);
    }
}

/// Fynd 2. Before the user has pressed anything in the page the client
/// plays nothing (SPEC-F.2.5), and the page is told: a play is answered
/// `E_GESTURE`. The menu's tune asks again in every frame all the same,
/// from when its first part is made until the first press. Each refusal
/// is a line in the client's log of the page. The window shows the last
/// 200 lines of a tab (`vy-shell`, `MAX_TAB_LOGS`): after three seconds
/// they are all this one, and whatever else the page logged is gone
/// from them. The tab's own log keeps 10 000 lines and then no more
/// (`vy_runtime::MAX_LOG_ENTRIES`): a page left on its menu untouched
/// fills it in under three minutes, and nothing the page logs after
/// that is kept. Held here: ten seconds of the menu with nobody
/// pressing ask a handful of times at the most. (The press that lets
/// the page play is one the page is told of, so it can wait for it.)
#[test]
fn review_0066_before_the_first_press_the_page_does_not_ask_to_play_in_every_frame() {
    let mut t = Table::new();
    mock::with(|h| h.play_refusal = vy_sdk::VyError::Gesture.code());
    t.frames(625);
    let asked = t.refused.iter().filter(|r| r.contains("snd_play")).count();
    assert!(
        asked <= 10,
        "{asked} plays asked for and refused in ten seconds: {:.0} a second, and the log holds 10 000",
        asked as f32 / 10.0
    );
}

/// Claim 3, `E_GESTURE`, what does hold: nothing is played before the
/// press, the tune begins in the first frame after it, from its first
/// part, and the beat is counted from there.
#[test]
fn review_0066_the_menu_s_tune_begins_at_the_first_press() {
    let mut t = Table::new();
    mock::with(|h| h.play_refusal = vy_sdk::VyError::Gesture.code());
    review_0066_made(&mut t);
    t.frames(200);
    assert!(mock::with(|h| h.plays.is_empty()));
    // A press anywhere in the page that is no button.
    mock::with(|h| h.play_refusal = 0);
    t.click(W / 2.0, 30.0);
    t.refused.clear();
    t.frame();
    let pressed = t.now;
    assert_eq!(review_0066_plays(&t).1, [(7_500, REVIEW_0066_AT_FIRST)]);
    let mut second = None;
    for _ in 0..400 {
        t.frame();
        if !review_0066_plays(&t).1.is_empty() {
            second.get_or_insert(t.now);
        }
    }
    assert_eq!(second, Some(pressed + 5_008));
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// Claim 4, the order of the making, as far as it shows without the
/// client's count of fuel (that is in the review: the cases and a long
/// run of the round's end). The music is made after the game's sounds,
/// a part handed over in a frame of its own with frames of decoding
/// between (nine in the menu, eighteen in a room); nothing is made for
/// three seconds after the client's warning; and nothing is made while
/// a round is played.
#[test]
fn review_0066_the_music_is_made_in_calm_frames_only_and_never_in_a_round() {
    let mut t = Table::new();
    let held = || mock::with(|h| h.sounds.len());
    review_0066_until(&mut t, 540, |t| t.page.bank.done());
    let takes = t.page.bank.takes();
    assert_eq!(held(), takes);
    // In the menu: a part every ten frames.
    let mut gaps = Vec::new();
    let (mut last, mut since) = (held(), 0);
    while held() < takes + 3 {
        t.frame();
        since += 1;
        assert!(held() <= last + 1);
        if held() > last {
            gaps.push(since);
            (last, since) = (held(), 0);
        }
    }
    assert_eq!(gaps, [10, 10, 10]);
    // The client warns: three seconds without a part, and then on.
    t.frames(3);
    t.page.event(Event::Budget {
        used_ms: 9,
        allowed_ms: 8,
        last_warning: false,
    });
    let quiet = review_0066_until(&mut t, 400, |_| held() > takes + 3);
    // The 187 frames that begin within the three seconds, and then the
    // seven that were left of the part: six of decoding and its own.
    assert_eq!(crate::SPARE_MS, 3_000);
    assert_eq!(quiet, 187 + 7);
    // Into a room, and warned until its round is on: then left alone.
    t.key(key::ENTER);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    t.click(W / 2.0, H / 2.0);
    while t.room().phase != Phase::Play || !t.page.client.live {
        if t.frames.is_multiple_of(100) {
            t.page.event(Event::Budget {
                used_ms: 9,
                allowed_ms: 8,
                last_warning: false,
            });
        }
        t.frame();
    }
    t.frames((crate::SPARE_MS / 16) as u32 + 10);
    assert_eq!(t.page.client.world.phase, Phase::Play);
    let before = mock::with(|h| h.last_sound);
    assert!(
        before < (t.page.bank.takes() + 15) as i32,
        "there is music left to make"
    );
    // Ten seconds of the round: not a part.
    t.frames(625);
    assert_eq!(t.page.client.world.phase, Phase::Play);
    assert_eq!(mock::with(|h| h.last_sound), before);
    // The round ends: the making goes on, a part every nineteen frames
    // or twenty (a part of 7.75 s is a frame of QOA longer).
    let me = t.slot();
    let team = t.room().fig[me].team;
    review_0066_fell(t.room(), |_, of| of != team);
    review_0066_until(&mut t, 20, |t| t.page.client.world.phase == Phase::RoundEnd);
    let mut gaps = Vec::new();
    let (mut last, mut since) = (mock::with(|h| h.last_sound), 0);
    while t.page.client.world.phase == Phase::RoundEnd {
        t.frame();
        since += 1;
        let now = mock::with(|h| h.last_sound);
        assert!(now <= last + 1);
        if now > last {
            gaps.push(since);
            (last, since) = (now, 0);
        }
    }
    // (How many parts are left for the round's end depends on how many
    // calm frames there were in the room before its first warning; at
    // least six since the game's sounds became recorded takes, Arena
    // 12, and ten before.)
    assert!(
        gaps.len() >= 6 && gaps[1..].iter().all(|g| (18..=20).contains(g)),
        "{gaps:?}"
    );
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// The controls the page drew in its last frame, by their ids, and
/// where "Musik" is written over its slider.
fn review_0066_drawn(t: &mut Table) -> (Vec<(i32, vy_sdk::Rect)>, Option<vy_sdk::Rect>) {
    use vy_sdk::Rect;
    // The settings have a tab of their own (Arena 14).
    t.page.menu.tab = crate::menu::Tab::Settings;
    t.now += 16;
    mock::with(|h| h.now_ms = t.now);
    let _ = mock::run_frame(&mut t.page, 16);
    let nodes = mock::with(|h| {
        h.sem
            .iter()
            .filter(|n| n.id < 0)
            .map(|n| (n.id, Rect::new(n.x, n.y, n.w, n.h)))
            .collect()
    });
    let written = mock::with(|h| {
        h.frame_ops().iter().find_map(|o| match o {
            Op::Text {
                x,
                y,
                text,
                style_id,
                ..
            } if text == "Musik" => Some((*x, *y, *style_id)),
            _ => None,
        })
    });
    let label = written.map(|(x, y, style)| {
        let m = vy_sdk::text_measure(vy_sdk::StyleId(style), 0.0, "Musik").unwrap();
        Rect::new(x, y, m.w, m.h)
    });
    mock::with(|h| h.ops.clear());
    t.serve();
    (nodes, label)
}

/// Claim 6, the slider's place. In the start menu and in the pause
/// menu, in windows of 1280 by 800, 800 by 600, the smallest the page
/// is made for (400 by 600) and the largest (1600 by 1000): the
/// settings stand under each other in their column in the order mouse,
/// sound, music, the mouse turned, the keys; none of them touches
/// another control or leaves the window, and "Musik" is written between
/// the sound's slider and its own.
#[test]
fn review_0066_the_music_s_slider_has_a_place_of_its_own_in_both_menus() {
    use vy_sdk::Rect;
    let apart = |a: Rect, b: Rect| {
        a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y
    };
    for paused in [false, true] {
        for (w, h) in [
            (1280.0, 800.0),
            (800.0, 600.0),
            (400.0, 600.0),
            (1600.0, 1000.0),
        ] {
            let mut t = Table::new();
            if paused {
                t.enter_a_room();
                t.escape_from_lock();
                assert!(matches!(
                    t.page.menu_shown(),
                    Some(crate::menu::Shown::Pause { .. })
                ));
            } else {
                t.frames(70);
            }
            t.page.resize(Window {
                width: w,
                height: h,
                scale: 1.0,
            });
            t.frames(2);
            let (nodes, label) = review_0066_drawn(&mut t);
            let at = |id: i32| {
                nodes
                    .iter()
                    .find(|n| n.0 == id)
                    .unwrap_or_else(|| panic!("no control {id}"))
                    .1
            };
            // The mouse, the sound, the music and the mouse turned, by
            // their ids. (The keys have a tab of their own, Arena 14.)
            let column = [-40, -41, -44, -42];
            for pair in column.windows(2) {
                let (above, below) = (at(pair[0]), at(pair[1]));
                assert!(above.y + above.h < below.y, "{w} by {h}: {pair:?}");
                assert_eq!((above.x, above.w), (below.x, below.w));
            }
            for id in column {
                let r = at(id);
                assert!(
                    r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= w && r.y + r.h <= h,
                    "{w} by {h}: control {id} at {r:?}"
                );
                for (other, o) in &nodes {
                    assert!(
                        *other == id || apart(r, *o),
                        "{w} by {h}, paused {paused}: {id} at {r:?} and {other} at {o:?}"
                    );
                }
            }
            let label = label.expect("the slider is named");
            let (sound, music) = (at(-41), at(-44));
            assert!(
                label.y >= sound.y + sound.h && label.y + label.h <= music.y + 1.0,
                "{w} by {h}: {label:?} between {sound:?} and {music:?}"
            );
        }
    }
}

/// Claim 6, what is kept. The slider's place is kept when it is moved,
/// in the fourth layout, and taken up at the next visit; the three
/// layouts before are read as they were, with the music where it stands
/// at first; and whatever bytes the store holds, of any length, the
/// page begins, the music's strength is one the slider has, and what
/// the page then keeps is read back as the same.
#[test]
fn review_0066_the_music_s_strength_is_kept_and_rubbish_in_the_store_is_not_taken() {
    // Moved with a click, and kept.
    let mut t = Table::new();
    t.frames(70);
    let (nodes, _) = review_0066_drawn(&mut t);
    let slider = nodes.iter().find(|n| n.0 == -44).unwrap().1;
    t.click(slider.x + slider.w * 0.25, slider.y + slider.h / 2.0);
    t.frames(2);
    let level = t.page.menu.music();
    assert!((0.15..=0.35).contains(&level), "{level}");
    // Kept when the player goes into a room, as the other settings are
    // (see `review_0066_the_music_turned_off_in_the_start_menu_stays_off`).
    t.key(key::ENTER);
    let kept = mock::with(|h| h.state.get(b"arena".as_slice()).cloned()).expect("kept");
    assert_eq!((kept[0], kept[10]), (4, (level * 100.0).round() as u8));
    let t = Table::with_store(&kept);
    assert_eq!(t.page.menu.music(), level);
    // The layouts before: the version, then what each had.
    for (old, volume) in [
        (vec![1u8, 30, 55, 1, 0, 0, 2, 0], 0.55f32),
        (vec![2, 30, 45, 1, 1, 0, 1, 3, 0, 0], 0.45),
        (vec![3, 30, 35, 1, 1, 0, 1, 3, 0, 0, 0], 0.35),
    ] {
        let t = Table::with_store(&old);
        assert_eq!((t.page.menu.music(), t.page.menu.volume()), (0.6, volume));
        assert!(t.page.menu.inverted());
    }
    // The fourth, a byte short: nothing of it is taken.
    let t = Table::with_store(&[4, 30, 35, 1, 1, 0, 1, 3, 0, 0, 0]);
    assert_eq!((t.page.menu.music(), t.page.menu.volume()), (0.6, 0.8));
    // Any bytes.
    let mut dice = Dice(66);
    for _ in 0..600 {
        let n = dice.below(65) as usize;
        let mut bytes: Vec<u8> = (0..n).map(|_| dice.below(256) as u8).collect();
        if n > 0 && !dice.one_in(4) {
            bytes[0] = 1 + dice.below(5) as u8;
        }
        if n > 10 && dice.one_in(2) {
            bytes[10] = [0, 1, 99, 100, 101, 255][dice.below(6) as usize];
        }
        let mut t = Table::with_store(&bytes);
        let music = t.page.menu.music();
        assert!((0.0..=1.0).contains(&music), "{bytes:?}: {music}");
        if bytes.first() == Some(&4) && n >= 12 {
            // The nearest place the slider has: it goes in fives.
            let kept = f32::from(bytes[10].min(100));
            let shown = (music * 100.0).round();
            assert!(
                (shown - kept).abs() <= 2.5 && shown % 5.0 == 0.0,
                "{kept}: {shown}"
            );
        } else if bytes.first() != Some(&4) {
            assert_eq!(music, 0.6, "{bytes:?}");
        }
        t.frame();
        assert!(t.refused.is_empty(), "{bytes:?}: {:?}", t.refused);
        // What the page keeps of it is read back as the same.
        t.page.menu.set_code("X");
        t.page.menu.keep();
        let now = (
            t.page.menu.music(),
            t.page.menu.volume(),
            t.page.menu.sense(),
            t.page.menu.inverted(),
        );
        if let Some(kept) = mock::with(|h| h.state.get(b"arena".as_slice()).cloned()) {
            if kept != bytes {
                assert_eq!(kept[0], 4);
                let t = Table::with_store(&kept);
                let m = &t.page.menu;
                assert_eq!((m.music(), m.volume(), m.sense(), m.inverted()), now);
            }
        }
    }
}

/// Fynd 4. The music plays in the start menu, and its slider is there;
/// but what the slider is set to is kept only when the player goes into
/// a room or back into the game from the pause menu, as the other
/// settings always were. One who turns the music off in the start menu
/// and closes the tab has it on again at the next visit.
#[test]
fn review_0066_the_music_turned_off_in_the_start_menu_stays_off() {
    let mut t = Table::new();
    t.frames(70);
    let (nodes, _) = review_0066_drawn(&mut t);
    let slider = nodes.iter().find(|n| n.0 == -44).unwrap().1;
    t.click(slider.x + 1.0, slider.y + slider.h / 2.0);
    assert_eq!(t.page.menu.music(), 0.0);
    // A minute in the menu, and the tab is closed.
    t.frames(3_750);
    let kept = mock::with(|h| h.state.get(b"arena".as_slice()).cloned());
    let again = Table::with_store(&kept.unwrap_or_default());
    assert_eq!(again.page.menu.music(), 0.0, "on again at the next visit");
}

/// Claim 6, the rest. The slider is drawn along in the start menu while
/// the menu's tune plays: nothing new is heard while it moves or for a
/// quarter of a second after it came to rest; then one play, of the
/// tune's next part, at the strength the slider shows, and the part
/// that played is silenced and made again.
#[test]
fn review_0066_the_slider_is_heard_a_quarter_of_a_second_after_it_rests() {
    let mut t = Table::new();
    review_0066_made(&mut t);
    t.click(W / 2.0, 30.0);
    t.frames(30);
    let (_, before) = review_0066_plays(&t);
    assert_eq!(before, [(7_500, REVIEW_0066_AT_FIRST)]);
    let (nodes, _) = review_0066_drawn(&mut t);
    let slider = nodes.iter().find(|n| n.0 == -44).unwrap().1;
    let y = slider.y + slider.h / 2.0;
    let modifiers = Modifiers::default();
    // Down on the slider, along it for twenty frames, and up. The page
    // sees where the slider is in each frame: `rested` is the last frame
    // in which it had moved.
    t.page.event(Event::PointerDown {
        x: slider.x + slider.w * 0.5,
        y,
        button: button::PRIMARY,
        modifiers,
    });
    let (mut level, mut rested) = (t.page.menu.music(), t.now);
    for k in 0..20 {
        t.page.event(Event::PointerMove {
            x: slider.x + slider.w * (0.5 + 0.02 * k as f32),
            y,
            buttons: button::mask(button::PRIMARY),
            modifiers,
        });
        t.frame();
        if t.page.menu.music() != level {
            (level, rested) = (t.page.menu.music(), t.now);
        }
    }
    t.page.event(Event::PointerUp {
        x: slider.x + slider.w * 0.88,
        y,
        button: button::PRIMARY,
        modifiers,
    });
    assert_eq!(t.page.menu.music(), level);
    assert_eq!(review_0066_plays(&t).1, []);
    assert!(level > 0.8, "{level}");
    let mut heard = Vec::new();
    for _ in 0..200 {
        t.frame();
        let now = t.now;
        heard.extend(
            review_0066_plays(&t)
                .1
                .into_iter()
                .map(|p| (now - rested, p.1)),
        );
    }
    assert_eq!(heard.len(), 1, "{heard:?}");
    let (after, gain) = heard[0];
    assert!(
        (250..250 + 16).contains(&after),
        "{after} ms after it rested"
    );
    // (Since the review the sound's own strength is the strength of the
    // music too, fynd 3.)
    assert_eq!(gain, (level * t.page.menu.volume() * 620.0) as i32);
    assert!(t.page.music.made(crate::music::Tune::Menu), "made again");
    assert_eq!(mock::with(|h| h.sounds.len()), t.page.bank.takes() + 15);
    assert!(t.refused.is_empty(), "{:?}", t.refused);
}

/// Fynd 3 (ägarens beslut). The menu has "Ljudstyrka" and under it
/// "Musik". The first is the strength of the game's own sounds only:
/// with it at nothing the music plays as before. A player who turns
/// the sound down to nothing has a page that still sounds.
#[test]
fn review_0066_with_the_sound_turned_to_nothing_the_page_is_silent() {
    // The fourth layout with the sound at 0 and the music at 60.
    let mut t = Table::with_store(&[4, 44, 0, 0, 0, 0, 0, 2, 1, 0, 60, 0]);
    assert_eq!((t.page.menu.volume(), t.page.menu.music()), (0.0, 0.6));
    review_0066_made(&mut t);
    t.frames(60);
    let plays = mock::with(|h| core::mem::take(&mut h.plays));
    assert!(
        plays.iter().all(|p| p.1 == 0 && p.2 == 0),
        "played with the sound at nothing: {plays:?}"
    );
}

/// Claim 5, nothing stale. A tune the game asked for is not played
/// when the player left the room before the next frame, or when the
/// tab was hidden then: the menu's tune plays in the menu, and when the
/// tab is shown again nothing of what happened while it was hidden is
/// heard. The menu's tune begins again at its first part when the tab
/// is shown.
#[test]
fn review_0066_nothing_of_a_room_is_heard_in_the_menu_or_after_a_hidden_tab() {
    use crate::music::Tune;
    use crate::sound::cue;
    let mut t = Table::new();
    review_0066_made(&mut t);
    t.enter_a_room();
    review_0066_until(&mut t, 600, |t| {
        t.room().phase == Phase::Play && t.page.music.made(Tune::Menu)
    });
    t.frames(20);
    review_0066_plays(&t);
    // The round is won, and the answer that says so has come.
    let me = t.slot();
    let team = t.room().fig[me].team;
    review_0066_fell(t.room(), |_, of| of != team);
    review_0066_until(&mut t, 20, |t| t.page.client.tune == Some(Tune::Won));
    assert!(t.page.client.cues.iter().any(|c| c.kind == cue::WON));
    // Out of the room before the next frame.
    t.page.leave(t.now);
    t.frames(3);
    let (cues, music) = review_0066_plays(&t);
    assert_eq!(t.page.music.tune(), Some(Tune::Menu));
    assert_eq!(
        music,
        [(7_500, REVIEW_0066_AT_FIRST)],
        "the menu's tune and no other"
    );
    // (The game's own sound for the round was on its way and is heard:
    // as before the branch.)
    assert!(cues.iter().all(|k| *k == cue::WON), "{cues:?}");

    // The same with the tab hidden in place of the room left.
    let mut t = Table::new();
    review_0066_made(&mut t);
    t.enter_a_room();
    review_0066_until(&mut t, 600, |t| {
        t.room().phase == Phase::Play && t.page.music.made(Tune::Menu)
    });
    t.frames(20);
    review_0066_plays(&t);
    let me = t.slot();
    let team = t.room().fig[me].team;
    review_0066_fell(t.room(), |_, of| of != team);
    review_0066_until(&mut t, 20, |t| t.page.client.tune == Some(Tune::Won));
    t.page.event(Event::Visibility { visible: false });
    t.serve();
    assert_eq!(t.page.client.tune, None);
    // Shown again while the round's end still lasts: silence.
    t.now += 2_000;
    t.page.event(Event::Visibility { visible: true });
    t.frames(40);
    let (cues, music) = review_0066_plays(&t);
    assert_eq!((cues.len(), music.len()), (0, 0), "{cues:?} {music:?}");

    // In the menu: hidden in the tune's second part, shown ten seconds
    // later. The tune begins at its first part, in the first frame.
    let mut t = Table::new();
    review_0066_made(&mut t);
    review_0066_plays(&t);
    review_0066_until(&mut t, 400, |t| !review_0066_plays(t).1.is_empty());
    t.frames(60);
    let first = mock::with(|h| h.plays.clone());
    assert!(first.is_empty());
    t.page.event(Event::Visibility { visible: false });
    t.now += 10_000;
    t.page.event(Event::Visibility { visible: true });
    t.frame();
    assert_eq!(review_0066_plays(&t).1, [(7_500, REVIEW_0066_AT_FIRST)]);
    // And on the beat from there.
    let shown = t.now;
    let at = review_0066_until(&mut t, 400, |t| !review_0066_plays(t).1.is_empty());
    assert_eq!(i64::from(at) * 16, 5_008, "from {shown}");
    assert_eq!(mock::with(|h| h.sounds.len()), t.page.bank.takes() + 15);
}

/// Claim 3, the 32 voices. The client lets 32 of a page's plays sound
/// at once, and one more silences the one that has sounded longest
/// (SPEC-F.2.6), which is the music whenever music plays. Two rounds
/// where a team is put out, one of the zones and a game of the last
/// one standing, with the bots at it and the player standing where it
/// began, every play followed for as long as its sound lasts, through
/// the rounds' ends and the pauses after them: no play of music is ever
/// the one that gives way. (17 sounded at once at the most in a round
/// and 9 outside one; since the game's sounds became recorded takes with
/// their echo, Arena 12, 23 and 17, and the page counts its plays and
/// leaves room for the music's.) (Six rounds of each team game and four games
/// of the last one standing were run for the review: 20 at once at the
/// most, 10 outside a round, and no music gave way.)
#[test]
fn review_0066_the_music_never_gives_way_to_the_game_s_sounds() {
    for (game, play) in [(mode::OUT, 2), (mode::ZONES, 1), (mode::LAST, 1)] {
        let mut t = Table::new();
        review_0066_made(&mut t);
        t.page.menu.show_setup(Setup {
            mode: game,
            ..Setup::DEFAULT
        });
        t.key(key::ENTER);
        t.frames(8);
        assert!(t.page.client.live, "in a room");
        t.click(W / 2.0, H / 2.0);
        mock::with(|h| h.plays.clear());
        // The voices: when each was born (in turn), when its sound
        // ends, and whether it is music.
        let mut voices: Vec<(u64, i64, bool)> = Vec::new();
        let (mut born, mut most, mut most_outside, mut music, mut gave_way) = (0u64, 0, 0, 0, 0);
        // Until the round after the last of them begins: their ends
        // and the pauses after them are in it.
        let (mut begun, mut phase) = (0, t.room().phase);
        while begun <= play {
            t.frame();
            let now = t.now;
            voices.retain(|v| v.1 > now);
            for p in mock::with(|h| core::mem::take(&mut h.plays)) {
                let own = t.page.bank.kind_of(p.0 as u32).is_some();
                let (bytes, rate) =
                    mock::with(|h| h.sounds.get(&p.0).copied()).unwrap_or((0, 24_000));
                let lasts = bytes as i64 * 500 / i64::from(rate) * 1_000 / i64::from(p.3);
                if voices.len() >= 32 {
                    let oldest = (0..voices.len()).min_by_key(|&k| voices[k].0).unwrap();
                    gave_way += u32::from(voices.remove(oldest).2);
                }
                born += 1;
                music += u32::from(!own);
                voices.push((born, now + lasts, !own));
            }
            most = most.max(voices.len());
            let is = t.room().phase;
            if is != Phase::Play {
                most_outside = most_outside.max(voices.len());
            }
            if is != phase {
                phase = is;
                begun += u32::from(is == Phase::Play);
            }
            assert!(t.frames < 60_000, "the rounds end");
        }
        assert!(music >= 2, "game {game}: {music} plays of music");
        assert_eq!(gave_way, 0, "game {game}");
        assert!(
            most < 32 && most_outside < 32,
            "game {game}: {most} at once, {most_outside} outside a round"
        );
        assert!(t.refused.is_empty(), "{:?}", t.refused);
    }
}

/// Claim 3, a long session in the page. Twenty times into a room and
/// out again, with the slider moved in the menu each time: the client
/// never holds more than the game's takes and the music's 15 parts and
/// their 9.0 MB, no call is refused, and at the end everything is made
/// again. Every time a part was silenced it took a new id: 3 a visit
/// here, of the 2^31 the client has. (Written as fifty sounds and 6.0
/// MB, before the game's sounds became recorded takes, Arena 12.)
#[test]
fn review_0066_twenty_rooms_in_a_row_leave_no_more_sounds_with_the_client() {
    use crate::music::Tune;
    let mut t = Table::new();
    review_0066_made(&mut t);
    t.click(W / 2.0, 30.0);
    let (nodes, _) = review_0066_drawn(&mut t);
    let slider = nodes.iter().find(|n| n.0 == -44).unwrap().1;
    let mut most = (0, 0);
    let mut look = |t: &mut Table, frames: u32| {
        for _ in 0..frames {
            t.frame();
            let held = mock::with(|h| {
                (
                    h.sounds.len(),
                    h.sounds.values().map(|s| s.0).sum::<usize>(),
                )
            });
            most = (most.0.max(held.0), most.1.max(held.1));
        }
    };
    for trip in 0..20 {
        // The slider somewhere else, and long enough in the menu for
        // the tune to take it up.
        t.page.menu.tab = crate::menu::Tab::Settings;
        t.click(
            slider.x + slider.w * (0.15 + 0.04 * trip as f32),
            slider.y + slider.h / 2.0,
        );
        look(&mut t, 40);
        assert_eq!(t.page.music.tune(), Some(Tune::Menu));
        t.key(key::ENTER);
        look(&mut t, 8);
        assert!(t.page.client.live, "trip {trip}: in a room");
        look(&mut t, 200);
        t.page.leave(t.now);
        look(&mut t, 60);
    }
    look(&mut t, 400);
    assert_eq!(most, (t.page.bank.takes() + 15, REVIEW_0066_HELD_BYTES));
    assert!(
        t.refused.is_empty(),
        "{:?}",
        &t.refused[..t.refused.len().min(5)]
    );
    for tune in [Tune::Menu, Tune::Buy, Tune::Won, Tune::MatchLost] {
        assert!(t.page.music.made(tune), "{tune:?}");
    }
    let ids = mock::with(|h| h.last_sound);
    // The part of the menu's tune the slider silenced, the one the door
    // silenced, and most times the pause's tune, silenced on the way
    // out: 58 parts made again in twenty visits. (57 with Arena 13's
    // narrower slider, where one more trip set the level the trip
    // before had set.)
    assert_eq!(ids, (t.page.bank.takes() + 15) as i32 + 58);
}

/// Claim 7. What is heard is no part of what is drawn (SPEC-F.2.1), and
/// the music does not change it: the page with the music off and the
/// page with it on draw the same list in every frame of the same
/// minute in a room, through a pause, a round and its end, and the
/// same page run twice plays the same sounds in the same frames.
#[test]
fn review_0066_the_music_changes_nothing_that_is_drawn() {
    let run = |music: u8| {
        let mut t = Table::with_store(&[4, 44, 80, 0, 0, 0, 0, 2, 1, 0, music, 0]);
        review_0066_made(&mut t);
        // And every model: the agents' parts as seen from far off come
        // after the music, and a figure is drawn with them once they are
        // up (granskning 0087, fynd 1).
        while !t.page.three.all_built(usize::from(crate::skar::behind())) {
            t.frames(1);
        }
        // (Behind the menu no other map is made, Arena 37: a room makes its
        // own when there is room for it, which the music takes some of.)
        while t.page.three.build(0, true).unwrap() {}
        t.enter_a_room();
        let me = t.slot();
        let (mut drawn, mut played) = (Vec::new(), Vec::new());
        for frame in 0..1_500 {
            // The round is decided a second after it began.
            if t.room().phase == Phase::Play && t.room().t > t.room().phase_end - 104_000 {
                let team = t.room().fig[me].team;
                review_0066_fell(t.room(), |_, of| of != team);
            }
            t.now += 16;
            mock::with(|h| h.now_ms = t.now);
            mock::run_frame(&mut t.page, 16).unwrap();
            drawn.push(mock::with(|h| {
                let ops = h.frame_ops().to_vec();
                h.ops.clear();
                (ops, h.sem.len())
            }));
            played.extend(
                mock::with(|h| core::mem::take(&mut h.plays))
                    .into_iter()
                    .map(|p| (frame, p)),
            );
            t.serve();
        }
        assert!(matches!(
            t.page.client.world.phase,
            Phase::Freeze | Phase::Play
        ));
        (drawn, played)
    };
    let (off, silent) = run(0);
    let (on, heard) = run(60);
    assert!(silent.iter().all(|(_, p)| p.1 != REVIEW_0066_AT_FIRST));
    assert!(heard.iter().any(|(_, p)| p.1 == REVIEW_0066_AT_FIRST));
    for (frame, (a, b)) in off.iter().zip(&on).enumerate() {
        assert!(a == b, "frame {frame} is drawn otherwise with the music on");
    }
    let (again, heard_again) = run(60);
    assert!(again == on && heard_again == heard);
}

// ---- Arena 11: the health bar, the red edges, and after a round ----------

/// The rectangles of the last frame of a colour, as (x, y, w, h).
fn rects_of(t: &Table, color: u32) -> Vec<(f32, f32, f32, f32)> {
    t.last_ops
        .iter()
        .filter_map(|o| match *o {
            Op::Rect {
                x,
                y,
                w,
                h,
                color: c,
                ..
            } if c == color => Some((x, y, w, h)),
            _ => None,
        })
        .collect()
}

/// The player harmed by the ring in a corner of Byn, nobody else
/// thinking: as `review_0058_the_ring_s_harm_is_no_hit_of_the_player_s`.
fn harmed_in_town() -> Table {
    let mut t = alone_in_town(1280.0, 800.0);
    let me = t.slot();
    let room = t.room();
    room.storm.c = [(0, 0); arena_rules::storm::PHASES + 1];
    for j in 0..arena_rules::SLOTS {
        room.fig[j].mind.think_at = i64::MAX;
        room.fig[j].trigger = false;
    }
    let corner = arena_rules::maps::get(staden()).hx - 6 * M;
    room.place(me, (-corner, -corner), 0);
    let until = room.storm.t0 + arena_rules::storm::WAIT[0] + arena_rules::storm::CLOSE[0];
    while t.room().t < until {
        t.now += 500;
        t.room().fig[me].hp = 100;
        t.frames(1);
    }
    t
}

/// Health runs along the bottom edge of the screen, as long as the
/// window is wide less a margin: green when whole. What a hit took is
/// shown light beside it for a moment and then goes; the edges of the
/// screen go red with the hit and fade. Low on health the bar is red and
/// the edges glow.
#[test]
fn the_health_bar_shows_what_a_hit_took_and_lets_it_go() {
    use crate::client::{TRAIL_HOLD_MS, TRAIL_PER_S};
    let mut t = harmed_in_town();
    let me = t.slot();
    t.keep_ops = true;
    let bar = |t: &Table, color: u32| {
        rects_of(t, color)
            .into_iter()
            .find(|r| r.1 == H - 9.0 && r.3 == 5.0)
            .map(|r| r.2)
    };
    let green = vy_sdk::Color::rgb(0x5C, 0xE0, 0x7A).0;
    let light = vy_sdk::Color::rgba(0xFF, 0xE4, 0xD8, 0xE0).0;
    let full = W - 28.0;
    let part = |v: u8| full * f32::from(v) / 100.0;
    // Inside the ring and whole again: nothing light once what the ring
    // took has gone.
    let room_t = t.room().t;
    let corner = t.room().body_at(me, room_t).p;
    t.room().place(me, (0, 0), 0);
    t.room().fig[me].hp = 100;
    t.now += 3_000;
    t.frames(3);
    let near = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 0.01);
    assert!(near(bar(&t, green), full), "whole");
    assert_eq!(bar(&t, light), None);
    // Out in the corner again the ring takes its part, every second.
    t.room().place(me, corner, 0);
    let hp = t.page.client.world.me().unwrap().hp;
    let mut k = 0;
    while t.page.client.world.me().unwrap().hp == hp && k < 40 {
        t.now += 100;
        t.frames(1);
        k += 1;
    }
    let shown = t.page.client.world.me().unwrap().hp;
    assert!(shown < hp, "the ring harmed the player");
    assert_eq!(t.page.client.hurt_took, hp - shown);
    t.frames(1);
    assert!(near(bar(&t, light), part(hp)), "what it took, light");
    let red_edge = |t: &Table| {
        t.last_ops.iter().any(|o| {
            matches!(*o, Op::Rect { x, y, w, color, .. }
                if x == 0.0 && y == 0.0 && w == W && color >> 8 == 0xE01008)
        })
    };
    assert!(red_edge(&t), "the edges red");
    // A moment on the light part is still there; later it is gone, and
    // so is the red.
    let gone_ms =
        (TRAIL_HOLD_MS + i64::from(hp - shown) * 1_000 / TRAIL_PER_S).max(crate::HURT_MS) + 100;
    t.now += gone_ms;
    t.room().fig[me].hp = shown;
    t.room().place(me, (0, 0), 0);
    t.frames(2);
    // (In the ring's middle, where it harms nobody: what is checked is
    // checked every time, granskning 0072.)
    assert_eq!(t.page.client.world.me().unwrap().hp, shown);
    assert_eq!(bar(&t, light), None, "let go");
    assert!(!red_edge(&t), "and the edges as they were");
    // Low: the bar red, the edges glowing.
    t.room().fig[me].hp = 20;
    t.frames(30);
    let red = vy_sdk::Color::rgb(0xF0, 0x3C, 0x2C).0;
    assert!(near(bar(&t, red), part(20)), "red");
    assert!(red_edge(&t), "low on health, the edges glow");
}

/// After the round is won the player may still fire: the page sends the
/// shot, and the room takes it (Arena 11, `State::may_fight`).
#[test]
fn the_player_fires_after_the_round_is_won() {
    let mut t = alone_in_town(1280.0, 800.0);
    let me = t.slot();
    for j in 0..arena_rules::SLOTS {
        if j != me {
            t.room().fig[j].alive = false;
        }
        t.room().fig[j].mind.think_at = i64::MAX;
    }
    t.room().fig[me].secondary = weapons::PISTOL;
    t.room().fig[me].hand = 1;
    t.room().fig[me].mag[1] = 10;
    t.frames(10);
    assert_eq!(t.room().phase, Phase::RoundEnd, "the last one standing");
    let before = t.room().fig[me].mag[1];
    t.click(W / 2.0, H / 2.0);
    t.frames(10);
    assert!(t.room().fig[me].mag[1] < before, "a shot after the round");
}

// ---- granskning 0072 (Arena 11) ---------------------------------------------
//
// Written by the reviewer of PR 24, who did not write the code. A test
// that is red on the branch as reviewed is ignored and names its finding
// in `docs/reviews/0072-arena-11.md`.

/// The page told that the round is won, then nothing more while the room
/// passes the end of the seconds after it: the player fires. The room
/// takes no shot then (`State::may_fight`), but the page draws it, plays
/// it and counts it off the magazine it shows, for as long as the room's
/// word is on its way. The page knows when the seconds end
/// (`World::phase_end`) and its own reckoning of the room's clock.
#[test]
fn review_0072_the_page_fires_no_shot_the_room_will_not_take() {
    let mut t = alone_in_town(W, H);
    let me = t.slot();
    for j in 0..arena_rules::SLOTS {
        if j != me {
            t.room().fig[j].alive = false;
        }
        t.room().fig[j].mind.think_at = i64::MAX;
    }
    t.room().fig[me].secondary = weapons::PISTOL;
    t.room().fig[me].hand = 1;
    t.room().fig[me].mag[1] = 10;
    t.frames(10);
    assert_eq!(t.room().phase, Phase::RoundEnd);
    // On to a frame before the end, as the room has it; then the server
    // is quiet for a fifth of a second past it.
    let k = t.at.unwrap();
    let opened = t.rooms[k].2;
    let end = opened + t.room().phase_end;
    while t.now < end - 40 {
        t.frames(1);
    }
    assert_eq!(t.page.client.world.phase, Phase::RoundEnd);
    t.silent = true;
    while t.now < end + 200 {
        t.frames(1);
    }
    let past = t.page.client.room_now(t.now) - t.page.client.world.phase_end;
    assert!(past > 0, "the page reckons the round's seconds over");
    let tracers = t.page.client.tracers.len();
    t.click(W / 2.0, H / 2.0);
    t.frames(1);
    let drawn = t.page.client.tracers.len() > tracers;
    t.silent = false;
    t.frames(5);
    assert_ne!(t.room().phase, Phase::RoundEnd);
    assert_eq!(t.room().fig[me].mag[1], 10, "the room took no shot");
    assert!(
        !drawn,
        "the page drew a shot {past} ms after the round's seconds, as it reckons them"
    );
}

/// The light part of the bar is what the hits took, from where the bar
/// stood before the first of them: two hits in a row show both, light
/// from the health before the first; once it has gone a third shows only
/// its own. Health that comes back (a new game) shows none, and the
/// bar's parts are never wider than the bar nor narrower than nothing.
/// (Green.)
#[test]
fn review_0072_the_light_part_is_what_the_hits_in_a_row_took() {
    use crate::client::{TRAIL_HOLD_MS, TRAIL_PER_S};
    let mut t = alone_in_town(W, H);
    let me = t.slot();
    for j in 0..arena_rules::SLOTS {
        t.room().fig[j].mind.think_at = i64::MAX;
        t.room().fig[j].trigger = false;
    }
    t.room().place(me, (0, 0), 0);
    t.keep_ops = true;
    let full = W - 28.0;
    let part = |v: u8| full * f32::from(v) / 100.0;
    let bar = |t: &Table, color: u32| {
        rects_of(t, color)
            .into_iter()
            .find(|r| r.1 == H - 9.0 && r.3 == 5.0)
            .map(|r| r.2)
    };
    let light = vy_sdk::Color::rgba(0xFF, 0xE4, 0xD8, 0xE0).0;
    let green = vy_sdk::Color::rgb(0x5C, 0xE0, 0x7A).0;
    let yellow = vy_sdk::Color::rgb(0xF2, 0xC2, 0x30).0;
    let red = vy_sdk::Color::rgb(0xF0, 0x3C, 0x2C).0;
    let near = |a: Option<f32>, b: f32| a.is_some_and(|a| (a - b).abs() < 0.01);
    let set = |t: &mut Table, hp: u8, ms: i64| {
        t.room().fig[me].hp = hp;
        let until = t.now + ms;
        while t.now < until {
            t.frames(1);
        }
        assert_eq!(t.page.client.world.me().unwrap().hp, hp);
    };
    set(&mut t, 100, 100);
    assert!(
        near(bar(&t, green), full) && bar(&t, light).is_none(),
        "whole"
    );
    set(&mut t, 70, 100);
    assert!(near(bar(&t, light), part(100)) && near(bar(&t, green), part(70)));
    assert_eq!(t.page.client.hurt_took, 30);
    set(&mut t, 40, 100);
    assert!(
        near(bar(&t, light), part(100)),
        "light from before the first hit"
    );
    assert!(near(bar(&t, yellow), part(40)));
    assert_eq!(t.page.client.hurt_took, 30);
    // Gone in its time: held, then 90 a second.
    set(&mut t, 40, TRAIL_HOLD_MS + 60 * 1_000 / TRAIL_PER_S + 50);
    assert!(bar(&t, light).is_none(), "let go");
    set(&mut t, 20, 50);
    assert!(near(bar(&t, light), part(40)) && near(bar(&t, red), part(20)));
    // Every part of the bar within it.
    for color in [light, green, yellow, red] {
        for r in rects_of(&t, color).into_iter().filter(|r| r.1 == H - 9.0) {
            assert!(
                r.0 >= 14.0 && r.2 >= 0.0 && r.0 + r.2 <= 14.0 + full + 0.01,
                "{r:?}"
            );
        }
    }
    // A new game: whole, and nothing light (everyone put out by the
    // test, the game over, the next begun).
    for j in 0..arena_rules::SLOTS {
        t.room().fig[j].hp = 0;
        t.room().fig[j].alive = false;
    }
    let mut k = 0;
    while t.page.client.alive() && k < 100 {
        t.frames(1);
        k += 1;
    }
    assert!(!t.page.client.alive(), "out");
    while !(t.page.client.alive() && t.room().phase == Phase::Play) && k < 2_000 {
        t.frames(5);
        k += 1;
    }
    t.frames(3);
    assert!(t.page.client.alive(), "in the next game");
    assert_eq!(t.page.client.world.me().unwrap().hp, 100);
    assert!(
        near(bar(&t, green), full) && bar(&t, light).is_none(),
        "whole again, nothing light"
    );
}

/// The bar, the red edges and the arc of a hit are drawn inside the
/// window, small or large, and the edges, glowing with health low, cost
/// under a tenth of what the client lets a frame draw (its raster budget:
/// 64 layers of the window, at least 64 × 2^20 units; a translucent
/// pixel 16 units, an op 64). (Green.)
#[test]
fn review_0072_the_bar_and_the_red_stay_in_the_window_and_cost_little() {
    let mut t = harmed_in_town();
    let me = t.slot();
    t.keep_ops = true;
    for (w, h) in [
        (480.0f32, 320.0f32),
        (800.0, 600.0),
        (1280.0, 800.0),
        (2560.0, 1440.0),
    ] {
        t.page.resize(Window {
            width: w,
            height: h,
            scale: 1.0,
        });
        t.room().place(me, (0, 0), 0);
        t.room().fig[me].hp = 20;
        t.frames(3);
        let edges: Vec<(f32, f32, f32, f32)> = t
            .last_ops
            .iter()
            .filter_map(|o| match *o {
                Op::Rect {
                    x, y, w, h, color, ..
                } if color >> 8 == 0xE01008 => Some((x, y, w, h)),
                _ => None,
            })
            .collect();
        assert_eq!(edges.len(), 16, "{w} × {h}: the edges glow");
        let mut units = 0f64;
        for r in &edges {
            assert!(
                r.0 >= 0.0
                    && r.1 >= 0.0
                    && r.2 > 0.0
                    && r.3 > 0.0
                    && r.0 + r.2 <= w
                    && r.1 + r.3 <= h,
                "{w} × {h}: {r:?}"
            );
            units += f64::from(r.2) * f64::from(r.3) * 16.0 + 64.0;
        }
        let budget = (f64::from(w) * f64::from(h) * 64.0).max(f64::from(64u32 << 20));
        assert!(
            units < budget / 10.0,
            "{w} × {h}: the edges cost {:.1} % of the budget",
            100.0 * units / budget
        );
        // The bar, along the bottom, inside.
        let bar: Vec<(f32, f32, f32, f32)> = t
            .last_ops
            .iter()
            .filter_map(|o| match *o {
                Op::Rect {
                    x, y, w: rw, h: rh, ..
                } if y == h - 9.0 && rh == 5.0 => Some((x, y, rw, rh)),
                _ => None,
            })
            .collect();
        assert!(!bar.is_empty(), "{w} × {h}: the bar");
        for r in bar {
            assert!(
                r.0 >= 0.0 && r.0 + r.2 <= w && r.1 + r.3 <= h,
                "{w} × {h}: {r:?}"
            );
        }
    }
}

// ---- Arena 12: the sounds ----

/// Byn with the player as good as alone: the ring still, the bots
/// minding nothing, every sound made and nothing of the beginning left
/// to hear.
fn heard_in_town() -> Table {
    let mut t = alone_in_town(1280.0, 800.0);
    let room = t.room();
    room.storm.c = [(0, 0); arena_rules::storm::PHASES + 1];
    for j in 0..arena_rules::SLOTS {
        room.fig[j].mind.think_at = i64::MAX;
        room.fig[j].trigger = false;
    }
    let mut n = 0;
    while !t.page.bank.done() {
        t.frame();
        n += 1;
        assert!(n < 600, "the sounds are made");
    }
    mock::with(|h| h.plays.clear());
    t
}

/// The game's own sounds the client played since the last look, by
/// kind.
fn kinds_played(t: &Table) -> Vec<usize> {
    mock::with(|h| core::mem::take(&mut h.plays))
        .iter()
        .filter_map(|p| t.page.bank.kind_of(p.0 as u32))
        .collect()
}

/// A place in Staden (Byn until Arena 19) where a figure on the floor or
/// on what is under it at
/// the height `z` or lower can run `metres` towards `yaw` (0, a quarter,
/// a half, three quarters) on the same ground, open or under a roof:
/// `on` is what it stands on and `roofed` whether a floor or a roof is
/// over its head.
fn a_run_in_town(on: Option<u8>, roofed: bool, z: i32, metres: i32) -> (arena_rules::geo::P, u16) {
    use arena_rules::geo::STAND;
    use arena_rules::maps::look;
    let map = arena_rules::maps::get(staden());
    let g = map.ground();
    let is = |q: arena_rules::geo::P| {
        let b = g.stand(q, z);
        g.fits(q, b.z, STAND)
            && g.underfoot(q, b.z) == on
            && matches!(g.above(q, b.z + STAND), Some(look::FLOOR | look::ROOF)) == roofed
    };
    let step = M / 4;
    for x in (-map.hx + 2 * M..map.hx - 2 * M).step_by(M as usize) {
        for y in (-map.hy + 2 * M..map.hy - 2 * M).step_by(M as usize) {
            for (yaw, d) in [
                (0u16, (0, 1)),
                (16_384, (1, 0)),
                (32_768, (0, -1)),
                (49_152, (-1, 0)),
            ] {
                if (0..=metres * 4).all(|k| is((x + d.0 * k * step, y + d.1 * k * step))) {
                    return ((x, y), yaw);
                }
            }
        }
    }
    panic!("no run of {metres} m on {on:?}, roofed {roofed}");
}

/// The player put at `p`, on what is there at the height `z` or lower,
/// facing `yaw`, runs ahead for `ms`: the steps it heard of its own.
fn steps_heard(t: &mut Table, p: arena_rules::geo::P, z: i32, yaw: u16, ms: i64) -> Vec<usize> {
    use crate::sound::cue;
    let me = t.slot();
    t.room().place_on(me, p, z, yaw);
    t.frames(6);
    let c = &mut t.page.client;
    c.turn(f64::from(yaw) - c.yaw, 0.0);
    t.frames(2);
    kinds_played(t);
    mock::with(|h| h.keys_down = vec![crate::KEY_W]);
    t.frames((ms / 16) as u32);
    mock::with(|h| h.keys_down.clear());
    t.frames(2);
    kinds_played(t)
        .into_iter()
        .filter(|k| (cue::STEP..cue::LAND).contains(k))
        .collect()
}

/// Arena 12: a step sounds of what the foot comes down on. In Staden
/// (Byn until Arena 19, with its grass): the town's hard floor out in the
/// open, the boards of a house's floor (its own since Arena 13), boards
/// up on its upper floor, and the floor under a roof that has no floor of
/// its own (granskning 0074, fynd 2).
#[test]
fn a_step_sounds_of_what_the_foot_is_on() {
    use crate::sound::{cue, ground};
    use arena_rules::maps::look;
    let mut t = heard_in_town();
    let (open, yaw) = a_run_in_town(None, false, 0, 6);
    let steps = steps_heard(&mut t, open, 0, yaw, 1_100);
    assert!(steps.len() >= 2, "{steps:?}");
    assert!(
        steps.iter().all(|&k| k == cue::STEP + ground::HARD),
        "{steps:?}"
    );
    let boards = M / 20;
    let (inside, yaw) = a_run_in_town(Some(look::FLOOR), true, boards, 4);
    let steps = steps_heard(&mut t, inside, boards, yaw, 750);
    assert!(!steps.is_empty(), "{steps:?}");
    assert!(
        steps.iter().all(|&k| k == cue::STEP + ground::WOOD),
        "{steps:?}"
    );
    let (barn, yaw) = a_run_in_town(None, true, 0, 4);
    let steps = steps_heard(&mut t, barn, 0, yaw, 750);
    assert!(!steps.is_empty(), "{steps:?}");
    assert!(
        steps.iter().all(|&k| k == cue::STEP + ground::HARD),
        "{steps:?}"
    );
    let up = 60 * M / 20;
    let (upstairs, yaw) = a_run_in_town(Some(look::FLOOR), true, up, 4);
    let steps = steps_heard(&mut t, upstairs, up, yaw, 750);
    assert!(!steps.is_empty(), "{steps:?}");
    assert!(
        steps.iter().all(|&k| k == cue::STEP + ground::WOOD),
        "{steps:?}"
    );
}

/// Arena 12: the player's shot ends in the ground at its feet and is
/// heard as the ground; one into the sky ends nowhere and nothing is
/// heard of its end. Each is the weapon's own shot.
#[test]
fn a_shot_is_heard_ending_in_what_it_meets() {
    use crate::sound::{cue, ground};
    let mut t = heard_in_town();
    let (open, yaw) = a_run_in_town(None, false, 0, 6);
    let me = t.slot();
    t.room().place_on(me, open, 0, yaw);
    // (The last one standing begins with the knife alone.)
    let w = weapons::get(weapons::PISTOL);
    let f = &mut t.room().fig[me];
    f.secondary = weapons::PISTOL;
    f.mag[1] = w.magazine;
    f.spare[1] = w.spare;
    t.frames(10);
    t.page.client.take(t.now, 1);
    t.frames(60);
    let fired = |t: &mut Table, pitch: f64| {
        let c = &mut t.page.client;
        c.turn(f64::from(yaw) - c.yaw, c.pitch - pitch);
        c.cues.clear();
        c.trigger(true);
        assert!(c.fire(t.now));
        c.trigger(false);
        let kinds: Vec<usize> = c.cues.iter().map(|q| q.kind).collect();
        t.frames(40);
        kinds
    };
    let down = fired(&mut t, -12_000.0);
    assert!(
        down.contains(&(cue::SHOT + usize::from(weapons::PISTOL))),
        "{down:?}"
    );
    assert!(down.contains(&(cue::IMPACT + ground::HARD)), "{down:?}");
    let up = fired(&mut t, 12_000.0);
    assert!(
        up.contains(&(cue::SHOT + usize::from(weapons::PISTOL))),
        "{up:?}"
    );
    assert!(
        !up.iter().any(|k| (cue::IMPACT..cue::JUMP).contains(k)),
        "{up:?}"
    );
}

/// Arena 12: a bullet heard going past. One of another's that passes a
/// metre from the player's ear is heard there; one that ends before it
/// comes to the ear, one that passes five metres off and one that ends
/// in the player are not.
#[test]
fn a_bullet_that_passes_near_is_heard_going_past() {
    use crate::sound::cue;
    let mut net = Net::new(3);
    let mut c = Client::new();
    let now = into_the_round(&mut net, &mut c);
    let room = c.room_now(now);
    let me = usize::from(c.you);
    let p = c.my_drawn(room);
    let ear = [p[0], p[1] + c.eye_height(me), p[2]];
    let at = |dx: f32, dy: f32, dz: f32| [ear[0] + dx, ear[1] + dy, ear[2] + dz];
    let heard = |c: &mut Client, from: [f32; 3], to: [f32; 3]| {
        c.cues.clear();
        c.whiz(from, to, room);
        c.cues
            .iter()
            .filter(|q| q.kind == cue::WHIZ)
            .map(|q| q.at)
            .collect::<Vec<_>>()
    };
    let past = heard(&mut c, at(-20.0, 1.0, 0.0), at(20.0, 1.0, 0.0));
    assert_eq!(past.len(), 1);
    let w = past[0].unwrap();
    assert!(
        (w[0] - ear[0]).abs() < 0.1 && (w[1] - ear[1] - 1.0).abs() < 0.1,
        "{w:?}"
    );
    assert!(heard(&mut c, at(-20.0, 1.0, 0.0), at(-2.0, 1.0, 0.0)).is_empty());
    assert!(heard(&mut c, at(-20.0, 5.0, 0.0), at(20.0, 5.0, 0.0)).is_empty());
    assert!(heard(&mut c, at(-20.0, 0.0, 0.0), ear).is_empty());
}

/// Arena 12: a reload is heard as the hands' work on the weapon, each
/// sound in its turn over the reload's time; another weapon taken in
/// hand cuts the rest of it short. A shotgun's shot is followed by its
/// pump.
#[test]
fn the_hands_are_heard_at_their_work() {
    use crate::sound::{cue, reload_plan};
    let mut net = Net::new(3);
    let mut c = Client::new();
    let mut now = into_the_round(&mut net, &mut c);
    let run = |c: &mut Client, net: &mut Net, now: &mut i64, ms: i64| {
        let mut heard = Vec::new();
        let until = *now + ms;
        while *now < until {
            *now += 16;
            c.place(*now, 16.0);
            if *now % 48 < 16 {
                *now = net.round_trip(c, *now);
            }
            heard.extend(c.cues.drain(..).filter(|q| q.at.is_none()).map(|q| q.kind));
        }
        heard
    };
    // A pistol shot, then the reload of the magazine.
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    run(&mut c, &mut net, &mut now, 300);
    c.reload(now);
    let heard = run(&mut c, &mut net, &mut now, 2_400);
    let plan: Vec<usize> = reload_plan(weapons::PISTOL).iter().map(|p| p.1).collect();
    let hands: Vec<usize> = heard.into_iter().filter(|k| plan.contains(k)).collect();
    assert_eq!(hands, plan);
    // Again, and the knife taken in hand after the first sound of it:
    // the rest is not heard.
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    run(&mut c, &mut net, &mut now, 300);
    c.reload(now);
    let first = run(&mut c, &mut net, &mut now, 600);
    assert!(first.contains(&cue::PISTOL_OUT), "{first:?}");
    c.take(now, 2);
    let rest = run(&mut c, &mut net, &mut now, 2_400);
    assert!(rest.contains(&cue::DRAW), "{rest:?}");
    assert!(!rest.iter().any(|k| plan.contains(k)), "{rest:?}");
    // A shotgun: its shot, and its pump a moment after.
    let me = net.slot;
    let w = weapons::get(weapons::SHOTGUN);
    let f = &mut net.room.fig[me];
    f.primary = weapons::SHOTGUN;
    f.mag[0] = w.magazine;
    f.spare[0] = w.spare;
    now = net.round_trip(&mut c, now + 16);
    c.take(now, 0);
    run(&mut c, &mut net, &mut now, 1_500);
    c.trigger(true);
    assert!(c.fire(now));
    c.trigger(false);
    let after = run(&mut c, &mut net, &mut now, 700);
    let shot = cue::SHOT + usize::from(weapons::SHOTGUN);
    let (s, p) = (
        after.iter().position(|&k| k == shot),
        after.iter().position(|&k| k == cue::PUMP),
    );
    assert!(s.is_some() && p.is_some() && s < p, "{after:?}");
}

/// Arena 12: a shot from far off is heard as one: its own sound, of its
/// kind, quieter the further off. Near by it is the weapon's own shot.
#[test]
fn a_shot_from_far_off_is_heard_as_one() {
    use crate::sound::{cue, far_of};
    let mut t = heard_in_town();
    let eye = t.page.client.my_drawn(t.page.client.room_now(t.now));
    let shot = cue::SHOT + usize::from(weapons::SNIPER);
    let heard = |t: &mut Table, metres: f32| {
        t.page.client.cues.clear();
        t.page.client.cues.push(crate::client::Cue {
            kind: shot,
            at: Some([eye[0] + metres, eye[1] + 1.6, eye[2]]),
            gain: 1.0,
        });
        mock::with(|h| h.plays.clear());
        t.frame();
        let plays = mock::with(|h| h.plays.clone());
        let kinds: Vec<usize> = plays
            .iter()
            .filter_map(|p| t.page.bank.kind_of(p.0 as u32))
            .collect();
        let loud = plays.iter().map(|p| p.1.max(p.2)).max().unwrap_or(0);
        (kinds, loud)
    };
    let (near, _) = heard(&mut t, 10.0);
    assert!(near.contains(&shot), "{near:?}");
    let far = cue::FAR + far_of(weapons::SNIPER);
    let (k1, at_50) = heard(&mut t, 50.0);
    let (k2, at_120) = heard(&mut t, 120.0);
    assert!(k1.contains(&far) && k2.contains(&far), "{k1:?} {k2:?}");
    assert!(at_50 > at_120 && at_120 > 0, "{at_50} {at_120}");
}

/// Arena 12: however much happens at once, the page never has more of
/// its own sounds sounding than leave room for the music's (SPEC-F.2.6:
/// a play over 32 silences the one that has sounded longest, the
/// music's). Forty loud shots a frame for ten frames.
#[test]
fn the_page_leaves_room_for_the_music() {
    use crate::sound::cue;
    let mut t = heard_in_town();
    let mut sounding: Vec<i64> = Vec::new();
    let mut most = 0;
    for _ in 0..10 {
        for k in 0..40 {
            t.page.client.cues.push(crate::client::Cue {
                kind: cue::SHOT + 1 + k % 10,
                at: None,
                gain: 1.0,
            });
        }
        t.frame();
        let now = t.now;
        sounding.retain(|&end| end > now);
        for p in mock::with(|h| core::mem::take(&mut h.plays)) {
            if t.page.bank.kind_of(p.0 as u32).is_some() {
                let (bytes, rate) = mock::with(|h| h.sounds.get(&p.0).copied()).unwrap();
                sounding.push(now + bytes as i64 * 500 / i64::from(rate) * 1_000 / i64::from(p.3));
            }
        }
        most = most.max(sounding.len() + t.page.music.voices());
    }
    assert!(most > 20, "{most}: many at once");
    assert!(most < 32, "{most} with the music's");
}

/// What touches a solid is looked for in the squares of a grid it reaches
/// into (Arena 13): on every map, each solid that touches another is
/// among those in its squares, so the models of the looks are what they
/// were when every solid was tried against every other.
#[test]
fn every_solid_that_touches_another_shares_a_square_with_it() {
    let mut maybe = Vec::new();
    for map in arena_rules::maps::MAPS.iter() {
        // (But a prop's solids, which are drawn as its shape and hide
        // nothing: they are in no square, Arena 18.)
        let grid = crate::models::Grid::of(map.solids, map.props);
        // (Nor what breaks, which is drawn by itself and hides nothing,
        // Arena 22.)
        let hidden =
            |j: usize| crate::props::hidden(map.props, j) || crate::models::breaks(&map.solids[j]);
        for (i, s) in map.solids.iter().enumerate() {
            grid.about(s, &mut maybe);
            assert!(
                maybe.windows(2).all(|w| w[0] < w[1]),
                "{}: in order, once",
                map.name
            );
            for (j, t) in map.solids.iter().enumerate() {
                let touches = t.x0 <= s.x1
                    && t.x1 >= s.x0
                    && t.y0 <= s.y1
                    && t.y1 >= s.y0
                    && t.z0 <= s.z1
                    && t.z1 >= s.z0;
                if touches && !hidden(i) && !hidden(j) {
                    assert!(maybe.contains(&(j as u16)), "{}: solid {j}", map.name);
                }
            }
        }
    }
}

/// Arena 14: a salvo is heard as its shots and then, once, the village's
/// answer to it, a moment after the last shot: three shots of the pistol
/// in quick turn are one tail and not three, and a shot after a pause is
/// answered again. A shot itself carries no long echo (`sound::cue::TAIL`).
#[test]
fn a_salvo_is_answered_by_the_village_once_when_it_ends() {
    use crate::sound::{cue, far_of};
    let mut t = heard_in_town();
    let (open, yaw) = a_run_in_town(None, false, 0, 6);
    let me = t.slot();
    t.room().place_on(me, open, 0, yaw);
    let w = weapons::get(weapons::PISTOL);
    let f = &mut t.room().fig[me];
    f.secondary = weapons::PISTOL;
    f.mag[1] = w.magazine;
    f.spare[1] = w.spare;
    t.frames(10);
    t.page.client.take(t.now, 1);
    t.frames(60);
    kinds_played(&t);
    let tail = cue::TAIL + far_of(weapons::PISTOL);
    let shot = cue::SHOT + usize::from(weapons::PISTOL);
    let fire = |t: &mut Table| {
        let c = &mut t.page.client;
        c.trigger(true);
        assert!(c.fire(t.now));
        c.trigger(false);
    };
    for _ in 0..3 {
        fire(&mut t);
        // The pistol's interval, and not the 90 ms more that end a salvo.
        t.frames((u32::from(w.interval) + 40) / 16);
    }
    t.frames(30);
    let heard = kinds_played(&t);
    assert_eq!(heard.iter().filter(|k| **k == shot).count(), 3, "{heard:?}");
    assert_eq!(heard.iter().filter(|k| **k == tail).count(), 1, "{heard:?}");
    // The tail comes after the last shot.
    let last_shot = heard.iter().rposition(|k| *k == shot).unwrap();
    assert!(heard.iter().position(|k| *k == tail).unwrap() > last_shot);
    fire(&mut t);
    t.frames(40);
    let heard = kinds_played(&t);
    assert_eq!(heard.iter().filter(|k| **k == tail).count(), 1, "{heard:?}");
}

/// The mouse's wheel can be set to an act (the owner: "man kan inte
/// binda scrollhjulet"): up and down are each a place of their own,
/// named in the menu, and a notch is the act pressed and let go. Unset,
/// a notch goes through what the player carries, as before; a pad's
/// small turns make a notch together.
#[test]
fn the_wheel_can_be_set_to_an_act() {
    use crate::keys::{act, key_name, settable, WHEEL_DOWN, WHEEL_UP};
    assert!(settable(WHEEL_UP) && settable(WHEEL_DOWN));
    assert_eq!(key_name(WHEEL_UP), "Hjul upp");
    assert_eq!(key_name(WHEEL_DOWN), "Hjul ner");
    let mut t = Table::new();
    t.enter_a_room();
    t.frames(30);
    assert!(t.page.locked);
    let turn = |t: &mut Table, dy: f32, lines: bool| {
        t.page.event(Event::Scroll {
            dx: 0.0,
            dy,
            lines,
            modifiers: Modifiers::default(),
        });
        t.frames(2);
    };
    // Unset: through what is carried, the pistol and the knife here.
    let now = t.now;
    t.page.client.take(now, 2);
    t.frames(20);
    turn(&mut t, -1.0, true);
    t.frames(20);
    assert_eq!(t.page.client.hand, 1, "the pistol after the knife");
    // A pad's turn of a few pixels is not a notch; several are.
    turn(&mut t, 15.0, false);
    assert_eq!(t.page.client.hand, 1);
    turn(&mut t, 15.0, false);
    turn(&mut t, 15.0, false);
    t.frames(20);
    assert_eq!(t.page.client.hand, 2, "the knife after the pistol");
    // Set to the knife and the pistol: down takes the knife, up the
    // pistol, whatever was in hand.
    let taken = t.page.menu.keys.bind(act::KNIFE, 1, WHEEL_DOWN);
    assert_eq!(taken, None);
    t.page.menu.keys.bind(act::PISTOL, 1, WHEEL_UP);
    turn(&mut t, -1.0, true);
    t.frames(20);
    assert_eq!(t.page.client.hand, 2, "the knife");
    turn(&mut t, 1.0, true);
    t.frames(20);
    assert_eq!(t.page.client.hand, 1, "the pistol");
    assert_eq!(t.page.menu.keys.act_of(WHEEL_UP), Some(act::PISTOL));
}

/// Napalm burning in front of the player is drawn: the ground blackened
/// under it and tongues of fire on it, unlit; when it has gone out, not.
#[test]
fn burning_napalm_is_drawn() {
    use vy_sdk::mock::Op;
    let mut t = Table::new();
    t.enter_a_room();
    t.frames(200);
    let me = t.slot();
    let now_t = t.room().t;
    let at = t.room().fig[me].pos(now_t);
    let yaw = t.room().fig[me].yaw;
    let (fx, fy) = arena_rules::trig::flat(yaw);
    let one = arena_rules::trig::ONE;
    let ahead = |f: i32| (i64::from(6 * M) * i64::from(f) / i64::from(one)) as i32;
    let p = (at.0 + ahead(fx), at.1 + ahead(fy));
    let room_t = t.room().t;
    t.room().fires[0] = arena_rules::nade::Fire {
        p: (p.0, p.1, 0),
        t0: room_t,
        until: room_t + arena_rules::nade::FIRE_MS,
        by: me as u8,
        team: 0,
    };
    let c = &mut t.page.client;
    c.turn(f64::from(yaw) - c.yaw, 0.0);
    t.keep_ops = true;
    t.frames(30);
    let flame = t.page.three.flame_id().expect("the flame is made");
    let count = |t: &Table| {
        t.last_ops
            .iter()
            .filter(|o| matches!(o, Op::Mesh { model, .. } | Op::Glass { model, .. } if *model == flame))
            .count()
    };
    assert!(count(&t) >= 10, "{} tongues", count(&t));
    t.room().fires[0].until = t.room().t;
    t.frames(10);
    assert_eq!(count(&t), 0);
}

/// ABI 1.5 (Arena 16): the frame is drawn in linear light, with a glow
/// (`LOOK`); burning napalm lights what is about it (a `LIGHT` over the
/// fire) and its tongues add their light to what is behind them (additive
/// `GLASS`); and the glass comes after every mesh, the farthest first, so
/// that each is laid over what is behind it.
#[test]
fn a_fire_lights_its_surroundings_and_glass_is_drawn_far_to_near() {
    use vy_sdk::mock::Op;
    let mut t = Table::new();
    t.enter_a_room();
    t.frames(200);
    let me = t.slot();
    let now_t = t.room().t;
    let at = t.room().fig[me].pos(now_t);
    let yaw = t.room().fig[me].yaw;
    let (fx, fy) = arena_rules::trig::flat(yaw);
    let one = arena_rules::trig::ONE;
    let ahead = |f: i32| (i64::from(6 * M) * i64::from(f) / i64::from(one)) as i32;
    let p = (at.0 + ahead(fx), at.1 + ahead(fy));
    let room_t = t.room().t;
    t.room().fires[0] = arena_rules::nade::Fire {
        p: (p.0, p.1, 0),
        t0: room_t,
        until: room_t + arena_rules::nade::FIRE_MS,
        by: me as u8,
        team: 0,
    };
    let c = &mut t.page.client;
    c.turn(f64::from(yaw) - c.yaw, 0.0);
    t.keep_ops = true;
    t.frames(30);
    let ops = &t.last_ops;
    let look = ops.iter().position(|o| matches!(o, Op::Look(_)));
    let look = look.expect("the frame is drawn in linear light");
    let Op::Look(v) = ops[look] else {
        unreachable!()
    };
    assert!(v[1] > 0.0, "with a glow: {v:?}");
    assert!(
        ops[..look]
            .iter()
            .all(|o| !matches!(o, Op::Light(_) | Op::Glass { .. })),
        "the look comes right after the meshes"
    );
    assert!(
        ops[look..].iter().all(|o| !matches!(o, Op::Mesh { .. })),
        "no mesh after the look"
    );
    // A light over the fire, orange.
    let fire = [
        crate::client::m(i64::from(p.0)),
        0.0,
        crate::client::m(i64::from(p.1)),
    ];
    let lit = ops.iter().any(|o| match o {
        Op::Light(l) => {
            let d = ((l[0] - fire[0]).powi(2) + (l[2] - fire[2]).powi(2)).sqrt();
            d < 0.5 && l[1] > 0.3 && l[3] > l[4] && l[4] > l[5]
        }
        _ => false,
    });
    assert!(
        lit,
        "{:?}",
        ops.iter()
            .filter(|o| matches!(o, Op::Light(_)))
            .collect::<Vec<_>>()
    );
    // The tongues: additive glass of the flame.
    let flame = t.page.three.flame_id().expect("the flame is made");
    let eye = t.page.eye(t.now).at;
    let mut far = f32::MAX;
    let mut tongues = 0;
    for o in ops {
        let Op::Glass { model, args } = o else {
            continue;
        };
        let f = |i: usize| f32::from_le_bytes(args[4 * i..4 * i + 4].try_into().unwrap());
        let at = [f(3), f(7), f(11)];
        let d =
            ((at[0] - eye[0]).powi(2) + (at[1] - eye[1]).powi(2) + (at[2] - eye[2]).powi(2)).sqrt();
        assert!(
            d <= far + 1e-3,
            "the glass from the farthest to the nearest"
        );
        far = d;
        if *model == flame {
            tongues += 1;
            let flags = i32::from_le_bytes(args[72..76].try_into().unwrap());
            assert_eq!(flags & 2, 2, "added: bit 1 (SPEC-H.2.5)");
        }
    }
    assert!(tongues >= 10, "{tongues} tongues");
}

/// ABI 1.6 (SPEC-I.2.1): a frame in a room lays how light falls and how
/// the picture is finished, once each, then a relief for every image with
/// a height, after the lights and before the glass; the shafts are off on
/// the grey day and on where the sun is low.
#[test]
fn a_frame_lays_how_light_falls_and_the_reliefs() {
    use vy_sdk::mock::Op;
    let mut t = Table::new();
    t.enter_a_room();
    t.keep_ops = true;
    t.frames(160);
    let ops = &t.last_ops;
    let at = |want: fn(&Op) -> bool| ops.iter().position(want);
    let shade = at(|o| matches!(o, Op::Shade(_))).expect("a SHADE");
    let grade = at(|o| matches!(o, Op::Grade(_))).expect("a GRADE");
    let look = at(|o| matches!(o, Op::Look(_))).expect("a LOOK");
    assert!(look < shade && shade + 1 == grade, "{look} {shade} {grade}");
    assert!(ops[look..shade]
        .iter()
        .skip(1)
        .all(|o| matches!(o, Op::Light(_))));
    let reliefs: Vec<(i32, f32)> = ops[grade + 1..]
        .iter()
        .take_while(|o| matches!(o, Op::Relief { .. }))
        .map(|o| match o {
            Op::Relief { image, depth } => (*image, *depth),
            _ => unreachable!(),
        })
        .collect();
    // The page's own, then those of the hands and of what they hold.
    let own = t.page.three.hands.images();
    assert!(!own.is_empty(), "the hands are not in view yet");
    assert_eq!(reliefs.len(), crate::three::RELIEFS.len() + own.len());
    for ((image, _), [want, _]) in reliefs[crate::three::RELIEFS.len()..].iter().zip(&own) {
        assert_eq!(*image, i32::from(want.0));
    }
    for ((image, depth), (want_image, want_depth)) in reliefs.iter().zip(crate::three::RELIEFS) {
        assert_eq!((*image, *depth), (i32::from(want_image), want_depth));
    }
    assert!(ops[grade + 1 + reliefs.len()..]
        .iter()
        .all(|o| matches!(o, Op::Glass { .. }) || !is_layer(o)));
    let Op::Shade(args) = &ops[shade] else {
        unreachable!()
    };
    let shafts = f32::from_le_bytes(args[16..20].try_into().unwrap());
    let theme = arena_rules::maps::MAPS[usize::from(t.room().map)].theme;
    assert_eq!(shafts == 0.0, theme == 4, "theme {theme}: shafts {shafts}");
}

/// An op of the 3D part.
fn is_layer(o: &vy_sdk::mock::Op) -> bool {
    use vy_sdk::mock::Op;
    matches!(
        o,
        Op::Scene(_)
            | Op::Mesh { .. }
            | Op::Look(_)
            | Op::Light(_)
            | Op::Shade(_)
            | Op::Grade(_)
            | Op::Relief { .. }
            | Op::Glass { .. }
    )
}

/// Arena 32: a race, as the page plays it from the carrier. The player
/// asked for a passenger's seat in the menu and has one; the page says no
/// moves for it, puts its eye over its rider's head, opens the race's
/// shop, and the key of the ability uses the bike's item.
#[test]
fn the_page_races_on_a_carrier() {
    let mut t = Table::new();
    t.page.menu.set_game(4);
    t.page.menu.seat.selected = 2;
    t.enter_a_room();
    let k = t.slot();
    assert_eq!(k % 2, 1, "a passenger's seat");
    assert!(t.page.client.race() && t.page.client.carried());
    assert!(says(&mut t, "Loppet börjar om"));
    while t.page.client.world.phase != Phase::Play {
        t.frame();
    }
    t.frames(30);
    assert!(says(&mut t, "varv"));
    // No move is asked for: the bike goes where its rider takes it.
    let moves = |t: &Table| {
        t.page
            .client
            .queue_for_tests()
            .iter()
            .filter(|i| matches!(i, Input::Move { .. }))
            .count()
    };
    mock::with(|h| h.keys_down = vec![0x1A]);
    t.frames(4);
    assert_eq!(moves(&t), 0);
    mock::with(|h| h.keys_down.clear());
    // The eye: over the rider's, behind it the way the player looks.
    let now = t.now;
    let eye = t.page.eye(now);
    let rider = t.page.client.drawn(k - 1, t.page.client.room_now(now));
    let back = ((eye.at[0] - rider[0]).powi(2) + (eye.at[2] - rider[2]).powi(2)).sqrt();
    assert!((back - 0.35).abs() < 0.05, "{back}");
    // The shop: the race's.
    t.key(crate::KEY_B);
    assert!(t.page.shop);
    assert!(says(&mut t, "Cykeln"));
    t.key(crate::KEY_B);
    // The item: used with the ability's key, once the first seconds are
    // over.
    while t.page.client.room_now(t.now) < FREEZE + arena_rules::race::HOLD_FIRE + 500 {
        t.frame();
    }
    let bike = k / 2;
    t.room().race.item[bike] = arena_rules::race::item::NITRO;
    t.frames(6);
    let had = t.room().race.boosts[bike];
    t.key(0x1B);
    t.frames(6);
    assert_eq!(t.room().race.item[bike], arena_rules::race::item::NONE);
    assert!(t.room().race.boosts[bike] > had.min(3));
}

/// Arena 32: a race from the saddle. Forward rides the bike, the sprint's
/// key boosts it once a press, and the page walks its rider as the room
/// does, boost and all.
#[test]
fn the_page_rides_and_boosts_in_a_race() {
    let mut t = Table::new();
    t.page.menu.set_game(4);
    t.page.menu.seat.selected = 1;
    t.enter_a_room();
    let k = t.slot();
    assert_eq!(k % 2, 0, "a rider's seat");
    assert!(t.page.client.riding());
    while t.page.client.world.phase != Phase::Play {
        t.frame();
    }
    let room_t = t.room().t;
    let start = t.room().fig[k].pos(room_t);
    mock::with(|h| h.keys_down = vec![0x1A]);
    t.frames(60);
    let room_t = t.room().t;
    let went = t.room().fig[k].pos(room_t);
    assert!(
        i64::from(went.0 - start.0).abs() + i64::from(went.1 - start.1).abs() > 4 * 64_000,
        "{start:?} {went:?}"
    );
    let bike = k / 2;
    let had = t.room().race.boosts[bike];
    assert!(had > 0);
    t.key(0x19);
    t.frames(20);
    assert_eq!(t.room().race.boosts[bike], had - 1);
    // The page has its rider where the room has it, boosted.
    t.frames(5);
    let room_t = t.room().t;
    let theirs = t.room().fig[k].pos(room_t);
    let mine = t.page.client.my_pos(room_t);
    let off = i64::from(mine.0 - theirs.0).abs() + i64::from(mine.1 - theirs.1).abs();
    assert!(off < 64_000, "{mine:?} {theirs:?}");
    mock::with(|h| h.keys_down.clear());
}

/// Arena 32: Virveln's paint, built once with the map: the chequered
/// line across the front straight at the first gate, a box on the grid
/// for each bike, the pads and their arrows, and the toll's stripes;
/// nothing of it on the other maps.
#[test]
fn the_race_s_track_is_painted() {
    use arena_rules::maps::MAPS;
    use arena_rules::virveln::{GATES, GRID, PADS};
    let k = MAPS.iter().position(|m| m.name == "Virveln").unwrap();
    let paint = crate::models::markings(k, None);
    let bare = crate::models::markings(usize::MAX, None);
    let line = 2 * ((GATES[0].y1 - GATES[0].y0 - 2 * M) / (M / 2)) as usize;
    let grid = 3 * GRID.len();
    let pads = PADS.len() * 7;
    assert!(
        paint.triangles() >= 2 * (line + grid + pads),
        "{}",
        paint.triangles()
    );
    assert_eq!(bare.triangles(), 0);
}

/// The owner's wish (Arena 32): after every lap the two on a bike change
/// places. The page's rider comes over the line: it sits behind now, the
/// page says so, its eye goes back over the new rider's head in a moment,
/// and it asks for no more moves of the bike.
#[test]
fn the_page_changes_places_after_a_lap() {
    use arena_rules::virveln::GATES;
    let mut t = Table::new();
    t.page.menu.set_game(4);
    t.page.menu.seat.selected = 1;
    t.enter_a_room();
    let me = t.slot();
    assert_eq!(me % 2, 0, "the rider's seat");
    while t.page.client.world.phase != Phase::Play {
        t.frame();
    }
    t.frames(10);
    assert!(!t.page.client.carried());
    let k = me / 2;
    let g = GATES[0];
    t.room().race.gate[k] = 0;
    t.room().place(me, g.at, g.yaw);
    let mut said = false;
    for _ in 0..40 {
        said |= says(&mut t, "Byte! Du skjuter nu");
        if said && t.page.client.carried() {
            break;
        }
    }
    let r = t.room().race;
    assert!(
        said,
        "the page said it: lap {} seats {:?} you {}",
        r.lap[k], r.seat, t.page.client.you
    );
    assert_eq!(usize::from(t.page.client.you), me ^ 1);
    assert!(t.page.client.carried());
    assert_eq!(t.room().seat_of(me), me ^ 1);
    // The eye goes over: at first near the rider's place, then behind.
    let rider = |t: &Table| {
        let now = t.now;
        t.page.client.drawn(2 * k, t.page.client.room_now(now))
    };
    let back = |t: &Table| {
        let eye = t.page.eye(t.now);
        let r = rider(t);
        ((eye.at[0] - r[0]).powi(2) + (eye.at[2] - r[2]).powi(2)).sqrt()
    };
    t.frames(40);
    assert!((back(&t) - 0.35).abs() < 0.05, "{}", back(&t));
    // Behind, it sends no moves of the bike.
    t.page.client.queue_for_tests();
    mock::with(|h| h.keys_down = vec![0x1A]);
    t.frames(4);
    let moves = t
        .page
        .client
        .queue_for_tests()
        .iter()
        .filter(|i| matches!(i, Input::Move { .. }))
        .count();
    mock::with(|h| h.keys_down.clear());
    assert_eq!(moves, 0);
}

/// Arena 34: two who ride with a bot each ride one bike from the next
/// line (granskning 0121, fynd 1). The page's player comes over its line
/// while another person rides another bike with a bot, a lap ahead: it
/// goes over to that bike, in the bot's seat (the one behind comes
/// forward, granskning 0136, fynd 1). It is the same player in the same
/// race: the page says who it rides with now, and its view of the room
/// goes on.
#[test]
fn the_page_goes_over_to_ride_with_another() {
    use arena_rules::virveln::GATES;
    let mut t = Table::new();
    t.page.menu.set_game(4);
    t.page.menu.seat.selected = 1;
    t.enter_a_room();
    let me = t.slot();
    let k = me / 2;
    while t.page.client.world.phase != Phase::Play {
        t.frame();
    }
    t.frames(10);
    // A friend rides behind it, a third rides another bike, and the
    // friend goes: the third and the page's player ride with a bot each.
    let friend = t
        .room()
        .join_seat("Vän".as_bytes(), None, false, 1)
        .unwrap();
    let third = t.room().join_seat(b"Tre", None, false, 1).unwrap();
    t.room().leave(friend);
    let j = arena_rules::race::bike_of(t.room().seat_of(third));
    assert_ne!(j, k);
    let matches = t.page.client.world.matches;
    t.room().race.lap[j] = 2;
    t.frames(10);
    let g = GATES[0];
    t.room().race.gate[k] = 0;
    t.room().place(me, g.at, g.yaw);
    let mut said = false;
    for _ in 0..40 {
        said |= says(&mut t, "Nu åker du med Tre");
        if said {
            break;
        }
    }
    assert!(said, "the page said it");
    assert_eq!(t.room().race.lap[k], 1, "at its line");
    let seat = t.room().seat_of(me);
    assert_eq!(arena_rules::race::bike_of(seat), j);
    assert_eq!(usize::from(t.page.client.you), seat);
    assert_eq!(t.page.client.world.matches, matches);
}

/// From the start menu into a room of the player's own, as the menu has
/// it set up (an open room plays every map in turn), the mouse locked.
fn enter_own_room(t: &mut Table) {
    t.frames(70);
    let now = t.now;
    t.page.enter(true, now);
    t.frames(8);
    assert!(t.page.client.live, "in a room");
    t.click(W / 2.0, H / 2.0);
}

/// Arena 33: a race on Lavinen, on skis. The page's rider skis (its hand
/// is its bike's, and the page draws skis and poles), the lines say so,
/// and the race's item from a box is ice, not oil.
#[test]
fn the_page_races_on_skis_on_lavinen() {
    let mut t = Table::new();
    t.page.menu.set_game(4);
    t.page.menu.set_map(2);
    t.page.menu.seat.selected = 1;
    enter_own_room(&mut t);
    assert_eq!(t.page.client.map().name, "Lavinen");
    assert!(t.page.client.skis());
    assert!(says(&mut t, "Du åker: styr med musen"));
    while t.page.client.world.phase != Phase::Play {
        t.frame();
    }
    t.frames(10);
    let c = &t.page.client;
    assert!(c.riding() && c.on_skis(c.hand), "on skis");
    assert_eq!(c.shop_kind(), crate::shop::RACE_SKIS);
    let k = c.bike();
    t.room().race.item[k] = arena_rules::race::item::OIL;
    t.frames(10);
    assert!(says(&mut t, "is"));
    assert_eq!(
        crate::race_hud::item_name(arena_rules::race::item::OIL, true),
        "is"
    );
    assert_eq!(
        crate::race_hud::item_name(arena_rules::race::item::OIL, false),
        "olja"
    );
}

/// Arena 33: the passenger in a race on skis sits in the sled behind: the
/// page says so, its shop is the sled's (ice, and the skier's vest), and
/// the eye is the room's, over the skier's head, as on a bike.
#[test]
fn the_page_s_passenger_on_lavinen_sits_in_the_sled() {
    let mut t = Table::new();
    t.page.menu.set_game(4);
    t.page.menu.set_map(2);
    t.page.menu.seat.selected = 2;
    enter_own_room(&mut t);
    assert!(t.page.client.carried() && t.page.client.skis());
    assert!(says(&mut t, "Du sitter i släden"));
    let fac = t.page.client.shop_kind();
    assert_eq!(crate::shop::group_name(fac, 2), "Släden");
    let names: Vec<&str> = crate::shop::wares(fac, 2).iter().map(|w| w.name).collect();
    assert_eq!(names, ["Nitro", "Is", "Mina", "Drönare"]);
    assert!(crate::shop::words(arena_rules::race::shop::OIL, true)[0].contains("släden"));
    assert!(crate::shop::words(arena_rules::race::shop::OIL, false)[0].contains("cykeln"));
    // On Virveln's shop, the bike's.
    assert_eq!(crate::shop::group_name(crate::shop::RACE, 2), "Cykeln");
}

// The sled lies behind the tails of the skis, and the passenger sits in it
// with its feet at its front (Arena 33).
const _: () =
    assert!(crate::rig::SLED_FRONT < -0.8 && crate::rig::SLED[2] < crate::rig::SLED_FRONT);

/// Arena 33: Lavinen's paint: its line, grid, pads and toll, and its
/// gorge; the pads up the climb lie on the slope, each end as high as
/// the slope there, and Virveln's pads lie flat as before.
#[test]
fn lavinen_s_track_is_painted_and_its_pads_lie_on_the_climb() {
    use arena_rules::maps::MAPS;
    let k = MAPS.iter().position(|m| m.name == "Lavinen").unwrap();
    let map = &MAPS[k];
    let track = map.track.unwrap();
    let paint = crate::models::markings(k, None);
    let g = track.gates[0];
    let line = 2 * ((g.y1 - g.y0 - 2 * M) / (M / 2)) as usize;
    let pads = track.pads.len() * 7;
    assert!(
        paint.triangles() >= 2 * (line + 3 * 6 + pads),
        "{}",
        paint.triangles()
    );
    let m = |v: i32| v as f32 / M as f32;
    let up = |x: i32, y: i32| crate::models::painted_y(map.solids, m(x), m(y));
    let climb = track.pads[0];
    let (low, high) = (
        up(climb.x0 + M / 2, climb.y0),
        up(climb.x0 + M / 2, climb.y1 - M / 50),
    );
    let (low, high) = (low.expect("on the ramp"), high.expect("on the ramp"));
    assert!(high - low > 0.5 && high - low < 1.0, "{low} {high}");
    let virveln = MAPS.iter().find(|m| m.name == "Virveln").unwrap();
    for p in virveln.track.unwrap().pads {
        for (x, y) in [(p.x0, p.y0), (p.x1 - 1, p.y1 - 1)] {
            assert_eq!(crate::models::painted_y(virveln.solids, m(x), m(y)), None);
        }
    }
}
