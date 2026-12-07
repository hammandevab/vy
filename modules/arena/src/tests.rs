//! The page's picture of its room held against the room itself: the
//! rules run here, and the client talks to them through the bytes of
//! the wire, late and out of step as a network is.

use crate::client::{walk_wanting, Client};
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::wire;
use arena_rules::{trig, want_of, weapons, Input, Phase, State, FREEZE};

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
        let slot = room.join(b"Prov").unwrap();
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
        c.keys(now, (1, i32::from(k % 20 > 12)), false, duck, jump);
        c.place(now, 16.0);
        let b = c.my_body(c.room_now(now));
        flew |= b.air && b.z > M / 2;
        ducked |= b.ducked;
        if k % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
    }
    assert!(flew && ducked, "it jumped ({flew}) and ducked ({ducked})");
    c.keys(now, (0, 0), false, false, false);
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
    c.keys(now, (1, 0), false, false, false);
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
        c.keys(now, (1, 0), k % 2 == 0, false, false);
    }
    now += 1;
    c.keys(now, (0, 0), false, false, false);
    now = net.round_trip(&mut c, now);
    let me = net.slot;
    assert!(
        net.room.fig[me].moving,
        "the room did not take the stop: this is what the test is about"
    );
    // The keys are still up. Within a few answers the room stands too.
    for _ in 0..12 {
        now += 50;
        c.keys(now, (0, 0), false, false, false);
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
        c.keys(now, (i32::from(go), 0), false, false, jump);
        c.place(now, (now - placed) as f32);
        placed = now;
        if frame % 3 == 0 {
            now = net.round_trip(&mut c, now);
        }
        heard.append(&mut c.cues);
    }
    let step = |q: &Cue| q.kind == cue::STEP || q.kind == cue::STEP_B;
    assert!(heard.iter().any(|q| q.kind == cue::ROUND && q.at.is_none()));
    let (mine, theirs) = (
        heard.iter().filter(|q| step(q) && q.at.is_none()).count(),
        heard.iter().filter(|q| step(q) && q.at.is_some()).count(),
    );
    assert!(
        mine >= 4 && theirs >= 4,
        "steps: {mine} of mine, {theirs} of others"
    );
    assert!(
        heard.iter().any(|q| q.kind == cue::STEP) && heard.iter().any(|q| q.kind == cue::STEP_B)
    );
    assert!(heard.iter().any(|q| q.kind == cue::JUMP && q.at.is_none()));
    assert!(heard.iter().any(|q| q.kind == cue::LAND && q.at.is_none()));
    // Sneaking: the same way on, quietly.
    for _ in 0..40 {
        now += 16;
        c.keys(now, (1, 0), true, false, false);
        c.place(now, 16.0);
    }
    c.cues.clear();
    for _ in 0..60 {
        now += 16;
        c.keys(now, (1, 0), true, false, false);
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
    assert!(c
        .cues
        .iter()
        .any(|q| q.kind == cue::IMPACT && q.at.is_some()));
    // Another weapon in hand clicks.
    c.cues.clear();
    c.take(now, 2);
    assert_eq!(c.cues.len(), 1);
    assert_eq!(c.cues[0].kind, cue::CLICK);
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
    c.place(now, 0.0);
    assert!(c.pace[me].speed() < 0.01);
    let stride = c.pace[me].stride;
    let mut placed = now;
    for k in 0..40 {
        now += 16;
        c.keys(now, (1, 0), false, false, false);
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
    c.keys(now, (0, 0), false, false, false);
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
    c.keys(now, (0, 0), false, true, false);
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
            c.keys(now, (0, 0), false, false, false);
        } else {
            c.keys(now, (1, right), walking, duck, jump);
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
    let mut maps_seen = [false; 3];
    let (mut asked, mut same, mut jumps, mut high, mut ducked) = (0u32, 0u32, 0u32, 0u32, 0u32);
    let mut seed = 0u64;
    while maps_seen.contains(&false) {
        seed += 1;
        let map = {
            let mut room = State::new();
            room.open(seed);
            usize::from(room.map)
        };
        if maps_seen[map] {
            continue;
        }
        maps_seen[map] = true;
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
        let all = map.solids;
        for s in all {
            assert!(
                [s.x0, s.x1, s.y0, s.y1].iter().all(|v| v % A == 0)
                    && s.z0 % Z == 0
                    && s.z1 % Z == 0,
                "{}: {s:?} is off the lattice",
                map.name
            );
        }
        // The rectangles drawn, by the way they face (0 and 1 across x, 2
        // and 3 across y, 4 up, 5 down) and their plane: for a side,
        // along the wall and up; for a level, x and y.
        let mut drawn: BTreeMap<(u8, i32), Vec<[i32; 4]>> = BTreeMap::new();
        for l in 0..look::LOOKS as u8 {
            let lay = if l == look::CRATE {
                Lay::Each
            } else {
                Lay::World { tile: 2.0 }
            };
            let model = models::solids(all, l, lay, map.hx, map.hy);
            assert!(model.vertices() < 60_000, "{}: look {l}", map.name);
            assert_eq!(model.indices.len() % 6, 0);
            for quad in model.indices.chunks(6) {
                let n = model.normals[usize::from(quad[0])];
                let p = quad.map_or_all(&model.positions);
                let lo = |k: usize| p.iter().map(|v| units(v[k])).min().unwrap();
                let hi = |k: usize| p.iter().map(|v| units(v[k])).max().unwrap();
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
        for (i, s) in all.iter().enumerate() {
            // The others that touch it: only they can hold a point just
            // outside it.
            let near: Vec<&Solid> = all
                .iter()
                .enumerate()
                .filter(|(j, t)| {
                    *j != i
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
                !near
                    .iter()
                    .any(|t| t.x0 < x && x < t.x1 && t.y0 < y && y < t.y1 && t.z0 < z && z < t.z1)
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
        c.keys(now, (i32::from(run), 0), walking, duck, jump);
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
                if let Input::Move { seq, jump, .. } = i {
                    if arena_rules::newer(seq, before.ack) {
                        let f = &room.fig[slot];
                        out.moves += 1;
                        // A move the room takes begins a course, or
                        // changes the newest; one it refuses leaves all
                        // as it was.
                        if f.course() == before.course() && f.settled == before.settled {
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
    (crate::sound::cue::SHOT..crate::sound::cue::SHOT + 7).contains(&kind)
}

fn is_step(kind: usize) -> bool {
    kind == crate::sound::cue::STEP || kind == crate::sound::cue::STEP_B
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
        .filter(|q| q.kind == cue::IMPACT)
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
        .filter(|q| q.kind == cue::IMPACT && q.at.is_some_and(|p| near(p, ended[0], 0.5)))
        .count();
    assert_eq!(again, 1, "where it ended, once");

    // Loading: R twice, heard once; the room's answers add nothing.
    heard.clear();
    c.reload(now);
    c.reload(now + 5);
    heard.append(&mut c.cues);
    for _ in 0..10 {
        now += 16;
        c.place(now, 16.0);
        c.reload(now);
        now = net.round_trip(&mut c, now);
        heard.append(&mut c.cues);
    }
    let loads: Vec<_> = heard.iter().filter(|q| q.kind == cue::RELOAD).collect();
    assert_eq!(
        loads.iter().filter(|q| q.at.is_none()).count(),
        1,
        "{loads:?}"
    );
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
        let (start, mut asked) = (now, now);
        let mut mine = Vec::new();
        while now - start < 3_000 {
            now += frame_ms;
            c.keys(now, (1, 0), false, false, false);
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
        assert!(
            mine.windows(2).all(|w| w[0] != w[1]),
            "left and right in turn: {mine:?}"
        );
        assert!(mine.contains(&cue::STEP) && mine.contains(&cue::STEP_B));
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
        c.keys(now, (1, 0), false, false, k % 40 == 0);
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
/// (SPEC-11.3.6), and cuts it flat there. The game's loudest moments
/// stay under it, so nothing of the game is cut: the player's own salvo
/// with each automatic weapon, every shot at full strength as the page
/// plays them, the player's steps, and two others firing the same
/// weapon three and eight metres straight ahead, where both ears hear
/// them most.
#[test]
fn review_0051_a_firefight_stays_under_the_clients_own_loudness() {
    use crate::sound::{cue, make, Ear, RATE};
    let ceiling = 32_767i64 * 1_000;
    let ear = Ear {
        at: [0.0, 1.6, 0.0],
        yaw: 0.0,
    };
    let at = |ms: usize| ms * RATE as usize / 1_000;
    for (weapon, interval) in [(weapons::SMG, 75), (weapons::RIFLE, 100)] {
        let k = cue::SHOT + usize::from(weapon);
        let (shot, step) = (make(k), make(cue::STEP));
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
            add(&shot, own, at(t));
            add(&shot, near, at(t + 20));
            add(&shot, far, at(t + 50));
            if shot_no % 4 == 0 {
                add(&step, feet, at(t));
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
