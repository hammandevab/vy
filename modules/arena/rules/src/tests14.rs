//! Arena 14: the napalm grenade, its burst and its fire.

use crate::nade::{self, Nade};
use crate::{wire, Setup, State, FREEZE};

/// A room of two on the first map, in play, nobody else in it.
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

fn lying(s: &mut State, by: usize, p: (i32, i32)) {
    s.nades[0] = Nade {
        kind: nade::FIRE,
        by: by as u8,
        team: s.fig[by].team,
        id: 1,
        p: (p.0, p.1, nade::R),
        v: (0, 0, 0),
        step_at: i64::MAX,
        fuse: s.t + 1,
    };
}

/// It costs 800, and is a fourth grenade a figure may carry in its own
/// slot (and the mines a fifth since Arena 24).
#[test]
fn napalm_is_a_fourth_grenade_for_800() {
    assert_eq!(nade::FIRE, 3);
    assert_eq!(nade::KINDS, 5);
    assert_eq!(nade::PRICE[usize::from(nade::FIRE)], 800);
    let (mut s, a, _) = two();
    s.fig[a].nades[usize::from(nade::FIRE)] = 1;
    s.take(a, nade::SLOT + nade::FIRE);
    assert_eq!(s.fig[a].nade_in_hand(), Some(nade::FIRE));
}

/// At one's feet it burns at once (its burst, and then the fire, a beat
/// at a time), and one 20 m off is not touched. The fire spreads from a
/// metre to three, burns for seven seconds and is out; while it burns
/// the room is looked at every beat, and not after.
#[test]
fn a_fire_harms_those_in_it_a_beat_at_a_time_while_it_burns() {
    let (mut s, a, b) = two();
    let pb = s.fig[b].pos(s.t);
    let hp = s.fig[b].hp;
    lying(&mut s, a, pb);
    let t0 = s.t + 1;
    s.advance(t0);
    let fire = *s.fires.iter().find(|f| f.until > s.t).expect("a fire");
    assert_eq!((fire.t0, fire.until), (t0, t0 + nade::FIRE_MS));
    assert_eq!(fire.r(t0), nade::FIRE_FIRST_R);
    assert_eq!(fire.r(t0 + nade::FIRE_GROW), nade::FIRE_R);
    assert_eq!(fire.r(t0 + nade::FIRE_MS), 0);
    // The burst: at its middle the most, a metre from a chest 18.
    let after_burst = s.fig[b].hp;
    assert!(
        (15..=35).contains(&(hp - after_burst)),
        "{hp} {after_burst}"
    );
    assert!(s.next_event() <= t0 + nade::FIRE_BEAT);
    // Four beats in it.
    s.advance(t0 + 4 * nade::FIRE_BEAT);
    assert_eq!(s.fig[b].hp, after_burst - 4 * nade::FIRE_HARM);
    // Out of it, nothing more.
    let hp_out = s.fig[b].hp;
    let out = (pb.0 + 10 * crate::geo::M, pb.1);
    s.place(b, out, 0);
    s.advance(t0 + 8 * nade::FIRE_BEAT);
    assert_eq!(s.fig[b].hp, hp_out);
    // It goes out, and the beats end.
    s.place(b, pb, 0);
    s.advance(t0 + nade::FIRE_MS + nade::FIRE_BEAT);
    assert!(s.fires.iter().all(|f| f.until <= s.t));
    assert_eq!(s.fire_at, i64::MAX);
    assert!(s.next_event() > s.t + nade::FIRE_BEAT || s.next_event() == s.t + 1);
}

/// Before a round, in the freeze, it burns and harms nobody.
#[test]
fn a_fire_in_the_freeze_harms_nobody() {
    let mut s = State::new();
    s.open(8);
    let setup = Setup {
        map: 0,
        fill: false,
        ..Setup::DEFAULT
    };
    let a = s.join_with(b"Ett", Some(setup)).unwrap();
    let b = s.join(b"Tva").unwrap();
    s.advance(FREEZE / 2);
    let pb = s.fig[b].pos(s.t);
    let hp = s.fig[b].hp;
    lying(&mut s, a, pb);
    s.advance(s.t + 1 + 3 * nade::FIRE_BEAT);
    assert!(s.fires.iter().any(|f| f.until > s.t));
    assert_eq!(s.fig[b].hp, hp);
}

/// The page is told of the fire and of the fourth grenade in hand.
#[test]
fn the_wire_carries_the_fires_and_the_fourth_grenade() {
    let (mut s, a, b) = two();
    s.fig[a].nades[usize::from(nade::FIRE)] = 1;
    let pb = s.fig[b].pos(s.t);
    lying(&mut s, a, pb);
    s.advance(s.t + 1);
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, a as u8, &mut view);
    let w = wire::read_view(&view[..n]).unwrap();
    let fire = s.fires.iter().find(|f| f.until > s.t).unwrap();
    assert!(w.fires.iter().any(|f| f == fire));
    assert_eq!(w.mine.nades[usize::from(nade::FIRE)], 1);
}

/// What a room is, for the server's list of rooms: written and read back
/// as it is; anything else is not read.
#[test]
fn a_room_says_what_it_is_for_the_list() {
    let (s, _, _) = two();
    let mut b = [0u8; wire::INFO_BYTES];
    wire::write_info(&s, &mut b);
    let info = wire::read_info(&b).unwrap();
    assert_eq!(
        (info.mode, info.map, info.phase, info.round),
        (s.setup.mode, s.map, s.phase as u8, s.round)
    );
    assert_eq!((info.figures, info.bots, info.standing), (2, 0, 2));
    assert_eq!(wire::read_info(&b[..9]), None);
    // (Another version, before or after: 1 until Arena 19.)
    for v in [wire::INFO_VERSION - 1, wire::INFO_VERSION + 1] {
        let mut other = b;
        other[0] = v;
        assert_eq!(wire::read_info(&other), None);
    }
}

/// The owner (Arena 14's test build): napalm could not be bought. The
/// price was there and the shop showed it, but the rules sold only the
/// items up to the smoke grenade's. Every grenade is bought as the
/// player buys it, with its price, once.
#[test]
fn every_grenade_is_bought_napalm_too() {
    use crate::weapons::{gear, nade as kinds};
    use crate::Input;
    let mut s = State::new();
    s.open(8);
    let me = s.join(b"Ett").unwrap();
    assert_eq!(s.phase, crate::Phase::Freeze, "in the time to buy");
    for kind in 0..kinds::KINDS as u8 {
        // (Three mines are 3 000, Arena 24.)
        let money = kinds::PRICE[usize::from(kind)].max(1_000);
        s.fig[me].money = money;
        s.input(
            me,
            Input::Buy {
                seq: u16::from(kind) * 2 + 1,
                item: gear::NADE + kind,
            },
        );
        let one = if kind == kinds::MINE {
            kinds::MINES_BOUGHT
        } else {
            1
        };
        assert_eq!(s.fig[me].nades[usize::from(kind)], one, "kind {kind}");
        assert_eq!(
            s.fig[me].money,
            money - kinds::PRICE[usize::from(kind)],
            "kind {kind}"
        );
        // Once: a second is not bought.
        s.input(
            me,
            Input::Buy {
                seq: u16::from(kind) * 2 + 2,
                item: gear::NADE + kind,
            },
        );
        assert_eq!(s.fig[me].money, money - kinds::PRICE[usize::from(kind)]);
    }
    assert_eq!(gear::LAST_NADE, gear::NADE + kinds::MINE);
}
