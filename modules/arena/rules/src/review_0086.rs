//! Granskning 0086 (PR #40, granatkastare): Arena 18's grenade launcher,
//! its rounds (`nade::SHELL`, `State::launch`, `State::shell_hits`) and
//! where they burst.
//!
//! Written by the reviewer of PR 40, who did not write the code. A test
//! marked `#[ignore = "granskning 0086, fynd N"]` fails on the branch as
//! reviewed and shows finding N of `docs/reviews/0086-granatkastaren.md`;
//! the others held on it, and hold what the review found to be right.

use crate::drops::Drop;
use crate::geo::{Solid, M, P, STAND};
use crate::nade::{self, Nade};
use crate::{
    hap, shot, trig, weapons, Hap, Input, Setup, State, FREEZE, FULL, HAPS, NOBODY, SLOTS,
};

/// A room of two on the first map (Hamnen), in play, nobody else in it.
fn two() -> (State, usize, usize) {
    let mut s = State::new();
    s.open(8);
    let setup = Setup {
        map: 0,
        fill: false,
        ..Setup::DEFAULT
    };
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    s.advance(FREEZE + 500);
    (s, a, b)
}

/// The happenings since `from` (a `hap_seq`), oldest first.
fn since(s: &State, from: u32) -> Vec<Hap> {
    let n = s.hap_seq.wrapping_sub(from).min(HAPS as u32);
    (0..n)
        .map(|k| s.haps[s.hap_seq.wrapping_sub(n - k) as usize % HAPS])
        .collect()
}

/// A place on the level floor from which ten metres along y are free, a
/// metre to either side, outside the yards (as `tests9::open_place`):
/// the place returned is three metres into it.
fn open_place(s: &State) -> P {
    let ground = s.ground();
    let (hx, hy) = (ground.hx / M - 2, ground.hy / M - 2);
    for yards in [false, true] {
        for y in -hy..hy - 10 {
            for x in -hx..hx {
                let flat = (0..=20).all(|k| {
                    (-2..=2).all(|dx| {
                        let p = (x * M + dx * M / 2, y * M + k * M / 2);
                        ground.fits(p, 0, STAND)
                            && ground.support(p, 0) == 0
                            && (yards || !ground.in_yard(p))
                    })
                });
                if flat {
                    return (x * M, (y + 3) * M);
                }
            }
        }
    }
    panic!("an open place");
}

/// Figure `i` holds a full launcher, ready to fire.
fn arm(s: &mut State, i: usize) {
    let f = &mut s.fig[i];
    f.primary = weapons::LAUNCHER;
    f.mag[0] = weapons::get(weapons::LAUNCHER).magazine;
    f.spare[0] = weapons::get(weapons::LAUNCHER).spare;
    f.hand = 0;
    f.ready = s.t;
    f.next_shot = s.t;
    f.reload_end = i64::MAX;
}

fn fire(s: &mut State, i: usize, seq: u16, yaw: u16, pitch: i16) {
    let t = s.t;
    s.input(
        i,
        Input::Shot {
            seq,
            t,
            yaw,
            pitch,
            force: 0,
        },
    );
}

/// Finding 1. A shot passes a teammate whose middle is nearer the
/// shooter's eye than `MATE_ROOM` (granskning 0061, fynd 1: figures walk
/// through each other, and bots of a side often stand in each other).
/// A launcher's round does not: it meets the teammate at the muzzle and
/// bursts there, in the shooter's face.
#[test]
fn review_0086_a_round_passes_a_teammate_the_shooter_stands_in() {
    let mut burst = Vec::new();
    // The teammate stands in the shooter, a little ahead (yaw 0 is +y),
    // nearer than `MATE_ROOM`; the shooter aims level, or a little down
    // or up.
    for ahead in [15, 30, 45] {
        for pitch in [-2_000i16, 0, 2_000] {
            let (mut s, a, b) = two();
            let p = open_place(&s);
            s.fig[b].team = s.fig[a].team;
            s.place(a, p, 0);
            s.place(b, (p.0, p.1 + ahead * M / 100), 0);
            arm(&mut s, a);
            let seen = s.hap_seq;
            fire(&mut s, a, 1, 0, pitch);
            let t = s.t;
            s.advance(t + 60);
            if since(&s, seen).iter().any(|h| h.kind == hap::BANG) {
                burst.push((ahead, pitch, s.fig[a].hp, s.fig[b].hp));
            }
        }
    }
    assert!(
        burst.is_empty(),
        "burst at the muzzle (cm ahead, pitch, the shooter's hp, the teammate's): {burst:?}"
    );
}

/// The first solid of the map that a figure can stand under: over the
/// floor, higher than a figure, with room to stand below its middle.
fn overhang(s: &State) -> Solid {
    let g = s.ground();
    g.all()
        .find(|so| {
            let mid = ((so.x0 + so.x1) / 2, (so.y0 + so.y1) / 2);
            so.z0 >= STAND + M / 5
                && so.z0 <= 3 * M
                && so.y1 - so.y0 >= 3 * M
                && g.support(mid, 0) == 0
                && g.fits(mid, 0, STAND)
                && g.fits((mid.0, mid.1 + M), 0, STAND)
        })
        .expect("Hamnen has passages under its containers")
}

/// Finding 2. A burst is reckoned from a quarter of a metre above where
/// the round is (`goes_off`): right for a grenade lying on the floor, but
/// a round that meets the underside of something bursts inside it, and
/// nothing is clear from there. One fired into the roof of a passage
/// under the containers of Hamnen harms nobody under it, a metre off.
#[test]
fn review_0086_a_round_that_meets_a_roof_from_below_harms_who_stands_under_it() {
    let (mut s, a, b) = two();
    let roof = overhang(&s);
    let mid = ((roof.x0 + roof.x1) / 2, (roof.y0 + roof.y1) / 2);
    s.place(b, mid, 0);
    s.fig[b].armour = 0;
    // A metre beside it and a metre under the roof, straight up.
    s.nades[0] = Nade {
        kind: nade::SHELL,
        by: a as u8,
        team: s.fig[a].team,
        id: 7,
        p: (mid.0, mid.1 + M, roof.z0 - M),
        v: (0, 0, nade::SHELL_SPEED),
        step_at: s.t + nade::BEAT,
        fuse: s.t + nade::SHELL_LIFE,
    };
    let seen = s.hap_seq;
    let t = s.t;
    s.advance(t + 200);
    let haps = since(&s, seen);
    let bang = haps
        .iter()
        .find(|h| h.kind == hap::BANG)
        .expect("it burst on the roof");
    assert!(
        bang.at.2 < roof.z0 && bang.at.2 > roof.z0 - M / 4,
        "under the roof: {bang:?}"
    );
    // Reckoned from under the roof it would take some 55 to 60.
    assert!(
        s.fig[b].hp < FULL - 30,
        "under the roof, a metre and a half from the burst: hp {}",
        s.fig[b].hp
    );
}

/// Finding 3. Bots do not buy the launcher, but they take one up from the
/// ground when they have no long weapon (`drop_for`, `wanted_drop`), and
/// then fire it as a rifle: at a foe two and a half metres off, and the
/// burst takes them too.
#[test]
fn review_0086_a_bot_does_not_burst_a_launcher_s_round_on_itself() {
    let mut s = State::new();
    s.open(4);
    let a = s.join(b"Ett").unwrap();
    s.advance(FREEZE + 10);
    let p = open_place(&s);
    let team = s.fig[a].team;
    let bot = (0..SLOTS)
        .find(|&j| s.fig[j].bot && s.fig[j].team != team)
        .unwrap();
    for j in 0..SLOTS {
        if j != a && j != bot {
            s.fig[j].alive = false;
        }
        s.fig[j].mind.think_at = i64::MAX;
        s.fig[j].trigger = false;
    }
    // The bot with its pistol only, a launcher a player let fall at its
    // feet; the player stands two and a half metres before it.
    s.place(bot, p, 0);
    s.place(a, (p.0, p.1 + 5 * M / 2), 32_768);
    s.fig[bot].primary = weapons::NONE;
    s.fig[bot].hand = 1;
    s.drops[0] = Drop {
        id: 9,
        weapon: weapons::LAUNCHER,
        mag: 4,
        spare: 8,
        by: NOBODY,
        t: s.t,
        p: (p.0, p.1, 0),
    };
    s.fig[bot].mind.think_at = s.t;
    let seen = s.hap_seq;
    let mut fired = false;
    for _ in 0..100 {
        let t = s.t;
        s.advance(t + 50);
        // The player stands, and lives.
        s.fig[a].hp = FULL;
        let haps = since(&s, seen);
        fired |= haps
            .iter()
            .any(|h| h.kind == hap::SHOT && h.a == bot as u8 && h.c == weapons::LAUNCHER);
        let own = haps
            .iter()
            .find(|h| h.kind == hap::HIT && h.a == bot as u8 && h.b == bot as u8);
        assert!(
            own.is_none(),
            "fired the launcher ({fired}) and was hit by its own round: {own:?}"
        );
    }
}

/// Finding 4. The crosshair opens with the launcher's `spread` and
/// `running` (`Client::spread`, `weapons::spread`), but the rules never
/// ask them for it: every round flies along the aim and its kick. Either
/// the rounds stray as the crosshair says, or the crosshair stays shut.
#[test]
fn review_0086_a_launcher_s_rounds_stray_as_its_crosshair_opens() {
    let (mut s, a, _) = two();
    let p = open_place(&s);
    s.place(a, p, 0);
    arm(&mut s, a);
    let open = s.spread(a, s.t);
    let mut strays = false;
    for k in 0..4u16 {
        let f = &mut s.fig[a];
        f.ready = s.t;
        f.next_shot = s.t;
        f.hp = FULL;
        s.nades = [Nade::NONE; nade::NADES];
        let w = *weapons::get(weapons::LAUNCHER);
        fire(&mut s, a, k + 1, 0, 600);
        let n = s
            .nades
            .iter()
            .find(|n| n.kind == nade::SHELL)
            .copied()
            .expect("a round");
        // Where the aim and its kick alone send it.
        let kick = weapons::kick(&w, s.fig[a].burst);
        let d = trig::dir(kick.0 as u16, (600 + kick.1) as i16);
        let v = (
            d.0 * nade::SHELL_SPEED / trig::ONE,
            d.1 * nade::SHELL_SPEED / trig::ONE,
            d.2 * nade::SHELL_SPEED / trig::ONE,
        );
        strays |= n.v != v;
        let t = s.t;
        s.advance(t + 1_100);
    }
    assert!(
        open == 0 || strays,
        "the crosshair opens {open} (65 536ths of a turn), and no round strays"
    );
}

/// Right: a round does not go through a thin wall at its speed. The
/// flight is followed as a stretch each beat (`nade::flight`), so a
/// round fired square at any solid of any map that is thinner than a
/// beat's way (0,625 m) bursts on the near side of it.
#[test]
fn review_0086_a_round_does_not_go_through_a_thin_wall() {
    let mut tried = 0;
    for map in 0..crate::maps::MAPS.len() as u8 {
        let mut s = State::new();
        s.open(3);
        let setup = Setup {
            map,
            fill: false,
            ..Setup::DEFAULT
        };
        s.join_with(b"Ett", Some(setup)).unwrap();
        let g = s.ground();
        for so in g.all() {
            let (wx, wy) = (so.x1 - so.x0, so.y1 - so.y0);
            if so.z0 > M / 2 || so.z1 < 3 * M / 2 {
                continue;
            }
            // Across its thin way, from 1,5 m before its face, a metre up.
            for (axis, thin, long) in [(0, wx, wy), (1, wy, wx)] {
                if thin > 5 * M / 8 || long < M {
                    continue;
                }
                let face = if axis == 0 { so.x0 } else { so.y0 };
                let mid = if axis == 0 {
                    (so.y0 + so.y1) / 2
                } else {
                    (so.x0 + so.x1) / 2
                };
                let start = face - 3 * M / 2;
                let (mut p, mut v) = if axis == 0 {
                    ((start, mid, M), (nade::SHELL_SPEED, 0, 0))
                } else {
                    ((mid, start, M), (0, nade::SHELL_SPEED, 0))
                };
                tried += 1;
                let mut met = false;
                for _ in 0..6 {
                    let (_, m) = nade::flight(&g, &mut p, &mut v, true);
                    if m {
                        met = true;
                        break;
                    }
                }
                let along = if axis == 0 { p.0 } else { p.1 };
                assert!(met, "map {map}: through {so:?} to {p:?}");
                assert!(
                    along <= face - nade::R,
                    "map {map}: {so:?} met at {p:?}, past its face"
                );
            }
        }
    }
    assert!(tried > 100, "{tried} walls");
}

/// Right: a round fired level at a figure six metres off bursts on its
/// near side; it does not pass through a body between two beats.
#[test]
fn review_0086_a_round_does_not_go_through_a_body() {
    let (mut s, a, b) = two();
    let p = open_place(&s);
    s.place(a, p, 0);
    s.place(b, (p.0, p.1 + 6 * M), 32_768);
    arm(&mut s, a);
    let eye = shot::eye_of(&s.fig[a].body(s.t));
    let chest = shot::chest_of(&s.fig[b].body(s.t));
    let pitch = trig::pitch_of(
        chest.1 - eye.1,
        chest.2 - eye.2 + i64::from(M) / 5, // a little over it: it falls
    );
    let seen = s.hap_seq;
    fire(&mut s, a, 1, 0, pitch);
    let t = s.t;
    s.advance(t + 400);
    let haps = since(&s, seen);
    let bang = haps.iter().find(|h| h.kind == hap::BANG).expect("it burst");
    let near = i64::from(bang.at.1) - chest.1;
    assert!(
        (-shot::BODY_R - i64::from(M) / 20..=0).contains(&near),
        "on its near side: {bang:?}, chest at {chest:?}"
    );
    assert!(!s.fig[b].alive || s.fig[b].hp < 20, "hp {}", s.fig[b].hp);
}
