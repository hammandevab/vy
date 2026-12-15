//! Arena 8: friendly fire, and a new round's weapons full.

use crate::*;

fn room(seed: u64) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    // On Kanalen, as these were written (a seed opens Fabriken too since
    // Arena 28).
    s.map = 0;
    let me = s.join(b"Prov").expect("a place");
    s.advance(s.t + 10);
    (s, me)
}

/// An open stretch of the floor six metres long, along y.
fn stretch(s: &State) -> (P, P) {
    let ground = s.ground();
    for y in -15..15 {
        for x in -25..25 {
            let a = (x * M, y * M);
            let b = (x * M, (y + 6) * M);
            let eye_a = (i64::from(a.0), i64::from(a.1), shot::EYE);
            let eye_b = (i64::from(b.0), i64::from(b.1), shot::EYE);
            let flat = |p: P| ground.fits(p, 0, geo::STAND) && ground.support(p, 0) == 0;
            if flat(a) && flat(b) && shot::clear(&ground, eye_a, eye_b) {
                return (a, b);
            }
        }
    }
    panic!("an open stretch");
}

/// A shot from `me` at the chest of whoever stands at `b`, stamped now.
fn shoot_at(s: &mut State, me: usize, b: P, seq: u16) {
    let t = s.t;
    let eye = s.eye_at(me, t);
    let yaw = trig::yaw_of(i64::from(b.0) - eye.0, i64::from(b.1) - eye.1);
    let flat = geo::isqrt((i64::from(b.0) - eye.0).pow(2) + (i64::from(b.1) - eye.1).pow(2));
    let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
    s.input(
        me,
        Input::Shot {
            seq,
            t,
            yaw,
            pitch,
            force: 0,
        },
    );
}

/// Friendly fire is on: a shot meets one of the shooter's own team in
/// its way and takes a third of what it would take from a foe; a
/// teammate put out costs the shooter a kill and money.
#[test]
fn a_shot_harms_the_shooter_s_own_team_in_part() {
    let (mut s, me) = room(3);
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    let team = s.fig[me].team;
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == team)
        .unwrap();
    let foe = (0..SLOTS).find(|&j| s.fig[j].team != team).unwrap();
    for j in 0..SLOTS {
        if j != me && j != mate && j != foe {
            s.fig[j].alive = false;
        }
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
        s.fig[j].armour = 0;
    }
    let (a, b) = stretch(&s);
    s.place(me, a, 0);
    // The mate halfway; the foe off the line, to keep the round going.
    let mid = (b.0, (a.1 + b.1) / 2);
    s.place(mate, mid, 32_768);
    s.place(foe, (a.0 - 3 * M, a.1), 0);
    shoot_at(&mut s, me, mid, 1);
    let taken = FULL - s.fig[mate].hp;
    assert!(taken > 0, "the mate is hit");
    // A third of it: the same shot at the foe where the mate stood, the
    // mate out of the way.
    s.place(mate, (a.0 + 3 * M, a.1), 0);
    s.place(foe, mid, 32_768);
    s.fig[foe].hp = FULL;
    s.advance(s.t + 1_000);
    shoot_at(&mut s, me, mid, 2);
    let at_foe = FULL - s.fig[foe].hp;
    assert!(at_foe > 0, "the foe is hit");
    assert_eq!(
        u16::from(taken),
        (u16::from(at_foe) * u16::from(TEAM_HARM) / 100).max(1)
    );
    // A bot of the mate's team that was hit by its own does not turn on
    // it; a teammate put out costs the kill and money.
    let (kills, money) = (s.fig[me].kills, s.fig[me].money);
    s.place(foe, (a.0 - 3 * M, a.1), 0);
    s.place(mate, mid, 32_768);
    s.fig[mate].hp = 1;
    s.advance(s.t + 1_000);
    shoot_at(&mut s, me, mid, 3);
    assert!(!s.fig[mate].alive);
    assert_eq!(s.fig[me].kills, kills.saturating_sub(1));
    assert_eq!(s.fig[me].money, money - TEAM_KILL_COST);
}

/// A bot holds its fire while one of its own team stands in the way of
/// the shot.
#[test]
fn a_bot_holds_its_fire_with_a_mate_in_the_way() {
    let (mut s, _me) = room(5);
    s.advance(FREEZE + 1);
    let bot = (0..SLOTS).find(|&j| s.fig[j].bot).unwrap();
    let team = s.fig[bot].team;
    let mate = (0..SLOTS)
        .find(|&j| j != bot && s.fig[j].team == team)
        .unwrap();
    let foe = (0..SLOTS).find(|&j| s.fig[j].team != team).unwrap();
    for j in 0..SLOTS {
        if j != bot && j != mate && j != foe {
            s.fig[j].alive = false;
        }
        if j != bot {
            s.fig[j].mind.think_at = i64::MAX;
            s.fig[j].trigger = false;
        }
    }
    let (a, b) = stretch(&s);
    s.place(bot, a, 0);
    s.place(mate, (b.0, (a.1 + b.1) / 2), 32_768);
    s.place(foe, b, 32_768);
    let hp = s.fig[mate].hp;
    // (Stood where it is each time: a bot with a pistol steps aside, and
    // from there may have a clear shot.)
    let ahead = trig::yaw_of(0, 1);
    let shots = s.fig[bot].shots;
    for _ in 0..40 {
        s.place(bot, a, ahead);
        s.fig[bot].mind.think_at = s.t;
        s.advance(s.t + 20);
        assert_eq!(s.fig[bot].shots, shots, "the bot fires through its mate");
    }
    assert_eq!(s.fig[mate].hp, hp);
    // With the mate out of the way, it fires.
    s.place(mate, (a.0 + 4 * M, a.1), 0);
    for _ in 0..40 {
        s.place(bot, a, ahead);
        s.fig[bot].mind.think_at = s.t;
        s.advance(s.t + 20);
    }
    assert!(
        s.fig[bot].shots > shots,
        "the bot fires at a foe in plain sight"
    );
}

/// A new round: the weapons a figure kept are loaded and full.
#[test]
fn a_new_round_begins_with_full_weapons() {
    let (mut s, me) = room(3);
    s.advance(FREEZE + 1);
    let f = &mut s.fig[me];
    f.primary = weapons::RIFLE;
    f.mag = [3, 2];
    f.spare = [10, 0];
    f.reload_end = s.t + 5_000;
    s.start_round();
    let f = s.fig[me];
    let (r, p) = (weapons::get(weapons::RIFLE), weapons::get(f.secondary));
    assert_eq!(f.mag, [r.magazine, p.magazine]);
    assert_eq!(f.spare, [r.spare, p.spare]);
    assert_eq!(f.reload_end, NEVER);
}

/// A knife's blow lands on the figure before it within its reach though
/// the aim is a little off, not on one far to the side; from behind it
/// does twice the harm.
#[test]
fn a_knife_lands_a_little_off_and_twice_stood_behind() {
    let (mut s, me) = room(3);
    s.advance(FREEZE + 1);
    let team = s.fig[me].team;
    let foe = (0..SLOTS).find(|&j| s.fig[j].team != team).unwrap();
    for j in 0..SLOTS {
        if j != me && j != foe {
            s.fig[j].alive = false;
        }
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
        s.fig[j].armour = 0;
    }
    s.fig[me].hand = weapons::Slot::Knife as u8;
    let (a, _) = stretch(&s);
    let b = (a.0, a.1 + 12 * M / 10);
    s.place(me, a, 0);
    // The foe faces the player.
    let towards = trig::yaw_of(0, -1);
    s.place(foe, b, towards);
    let blow = |s: &mut State, yaw_off: i32, seq: u16| {
        let t = s.t;
        let eye = s.eye_at(me, t);
        let yaw = trig::yaw_of(i64::from(b.0) - eye.0, i64::from(b.1) - eye.1);
        let flat = geo::isqrt((i64::from(b.0) - eye.0).pow(2) + (i64::from(b.1) - eye.1).pow(2));
        let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
        s.input(
            me,
            Input::Shot {
                seq,
                t,
                yaw: (i32::from(yaw) + yaw_off) as u16,
                pitch,
                force: 0,
            },
        );
        // The foe stays still and does not answer.
        s.fig[foe].mind.think_at = i64::MAX;
        s.fig[foe].trigger = false;
    };
    // Twenty degrees off: it lands.
    blow(&mut s, 3_640, 1);
    let front = FULL - s.fig[foe].hp;
    assert!(front > 0 && s.fig[foe].alive, "a blow a little off lands");
    // Sixty degrees off: it does not.
    s.fig[foe].hp = FULL;
    s.advance(s.t + 2_000);
    blow(&mut s, 10_920, 2);
    assert_eq!(s.fig[foe].hp, FULL, "a blow far off does not land");
    // From behind: twice.
    s.place(foe, b, trig::yaw_of(0, 1));
    s.advance(s.t + 2_000);
    blow(&mut s, 0, 3);
    let back = FULL - s.fig[foe].hp;
    assert_eq!(u16::from(back), (2 * u16::from(front)).min(u16::from(FULL)));
}
