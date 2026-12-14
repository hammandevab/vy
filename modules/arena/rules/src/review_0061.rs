//! Granskning 0061 (Arena 8): friendly fire where two figures stand in
//! each other.

use crate::*;

fn room(seed: u64) -> (State, usize) {
    let mut s = State::new();
    s.open(seed);
    let me = s.join(b"Prov").expect("a place");
    s.advance(s.t + 10);
    (s, me)
}

/// An open stretch of the floor six metres long, along y (as in
/// `tests8`).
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

/// Finding 1. Figures walk through each other, and bots of a team often
/// stand in one another: they go for the same spot and the same foe. A
/// shot begins at the shooter's eye, and when that is inside a teammate's
/// body (`shot::BODY_R`, 0.3 m about its middle) the shot meets the
/// teammate at once, whatever way it goes. Here the player fires at a
/// foe six metres off while a teammate stands a tenth of a metre ahead
/// of, beside or behind him: the teammate is not in the way of the shot,
/// and is not to be harmed by it.
#[test]
fn review_0061_a_shot_from_inside_a_mate_passes_it() {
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
    let mut harmed = Vec::new();
    for (seq, (dx, dy)) in [(0, M / 10), (M / 10, 0), (0, -M / 10)]
        .into_iter()
        .enumerate()
    {
        // (A bot that was hit turns to fight: none does here.)
        for j in [mate, foe] {
            s.fig[j].hp = FULL;
            s.fig[j].mind.think_at = i64::MAX;
            s.fig[j].trigger = false;
        }
        s.place(me, a, 0);
        s.place(mate, (a.0 + dx, a.1 + dy), 0);
        s.place(foe, b, 32_768);
        s.advance(s.t + 1_000);
        let t = s.t;
        let eye = s.eye_at(me, t);
        let yaw = trig::yaw_of(i64::from(b.0) - eye.0, i64::from(b.1) - eye.1);
        let flat = geo::isqrt((i64::from(b.0) - eye.0).pow(2) + (i64::from(b.1) - eye.1).pow(2));
        let pitch = trig::pitch_of(flat, (shot::UP.top + shot::UP.stomach) / 2 - shot::EYE);
        s.input(
            me,
            Input::Shot {
                seq: seq as u16 + 1,
                t,
                yaw,
                pitch,
                force: 0,
            },
        );
        assert!(s.fig[foe].hp < FULL, "the foe ahead is hit");
        if s.fig[mate].hp < FULL {
            harmed.push(((dx, dy), FULL - s.fig[mate].hp));
        }
    }
    assert!(
        harmed.is_empty(),
        "a teammate the shot begins in takes harm (where he stood from the shooter, in 1/64 000 m, and the harm): {harmed:?}"
    );
}

/// Finding 1, as it comes out in play: rooms of bots alone, four a team
/// (two people stand out of every round, as in `sim::play`), the game
/// where a team puts out the other on the four maps that play it, 25
/// rounds each (since Arena 19 the hundred on Kanalen, the one that is
/// left). On the branch bots put out 19 of their own in these 100
/// rounds; nine of ten such stood in the shooter. With a shot that passes
/// a teammate it begins in (my trial: a teammate whose middle is nearer
/// the eye than two bodies' width, 0.6 m, is not met), 3. At most one in
/// 25 rounds is asked.
#[test]
fn review_0061_bots_seldom_put_out_their_own() {
    let (mut rounds, mut own, mut foes) = (0, 0, 0);
    for map in 0..maps::MAPS.len() as u8 {
        if !maps::MAPS[usize::from(map)].plays(mode::OUT) {
            continue;
        }
        let setup = Setup {
            mode: mode::OUT,
            map,
            bots: 1,
            fill: true,
            takeover: true,
        };
        let mut s = State::new();
        s.open(7 + u64::from(map));
        let a = s.join_with(b"Ett", Some(setup)).unwrap();
        let b = s.join(b"Tva").unwrap();
        let mut seen = s.hap_seq;
        let mut played = 0;
        let mut now = 0;
        // (A hundred rounds in all: 25 on each of the four maps that
        // played it, and since Arena 19 all of them on Kanalen.)
        let each = 100 / maps::for_game(mode::OUT).count();
        while played < each && now < 3_600_000 * each as i64 / 25 {
            now += 10;
            s.advance(now);
            if s.phase == Phase::Freeze {
                for i in [a, b] {
                    s.fig[i].alive = false;
                    s.fig[i].hp = 0;
                }
            }
            assert!(s.hap_seq.wrapping_sub(seen) as usize <= HAPS, "haps lost");
            while seen != s.hap_seq {
                let h = s.haps[seen as usize % HAPS];
                seen = seen.wrapping_add(1);
                match h.kind {
                    hap::ROUND => played += 1,
                    hap::OUT if h.a != h.b => {
                        if s.fig[usize::from(h.a)].team == s.fig[usize::from(h.b)].team {
                            own += 1;
                        } else {
                            foes += 1;
                        }
                    }
                    _ => {}
                }
            }
        }
        rounds += played;
    }
    assert!(rounds >= 100, "{rounds} rounds");
    assert!(
        own * 25 <= rounds,
        "in {rounds} rounds bots put out {own} of their own (and {foes} of the other team)"
    );
}
