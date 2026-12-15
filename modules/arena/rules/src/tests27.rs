//! Arena 27: barricades that hold, and explosive that breaks them.

use crate::geo::{M, P};
use crate::maps::{look, MAPS};
use crate::nade::{self, C4, C4_FUSE};
use crate::weapons::{self, gear, C4_HAND};
use crate::{hap, mode, wire, Input, Phase, Setup, State, BARRICADE_SHOT, FREEZE, SLOTS};

const T: i32 = M / 10;
/// The quay of Kanalen by the north bridge, 2.5 m up.
const QUAY: i32 = 50 * M / 20;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

/// A room on Kanalen with one person and no bots, in the time to buy.
fn room() -> (State, usize) {
    let mut s = State::new();
    s.open(27);
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::OUT,
                map: kanalen(),
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    assert_eq!(s.phase, Phase::Freeze);
    (s, me)
}

/// The barricade at the town end of the north bridge, built: its number
/// and its place in the map's list.
fn barricade(s: &mut State) -> (usize, usize) {
    let map = s.the_map();
    let (b, k) = map
        .break_ids()
        .find(|&(_, k)| map.solids[k].look == look::BARRICADE && map.solids[k].x0 == -62 * T)
        .unwrap();
    s.gone &= !(1 << b);
    (b, k)
}

fn buy(s: &mut State, i: usize, seq: u16, item: u8) {
    s.input(i, Input::Buy { seq, item });
}

fn hand(s: &mut State, i: usize, seq: u16, slot: u8) {
    s.input(i, Input::Hand { seq, slot });
}

fn pull(s: &mut State, i: usize, seq: u16, yaw: u16, pitch: i16) {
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

/// A shot takes a tenth of what it took of a barricade: a rifle's full
/// magazine into it leaves it standing; a door is as it was.
#[test]
fn a_barricade_holds_against_shots() {
    let (mut s, me) = room();
    s.give(me, weapons::RIFLE);
    let (b, _) = barricade(&mut s);
    s.advance(FREEZE + 500);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    s.advance(s.t + 1_000);
    let w = weapons::get(weapons::RIFLE);
    for k in 0..w.magazine {
        let f = s.fig[me];
        s.fig[me].ready = s.t;
        s.fig[me].next_shot = s.t;
        pull(&mut s, me, 10 + u16::from(k), f.yaw, 0);
        s.advance(s.t + i64::from(w.interval) + 10);
    }
    assert!(s.gone & 1 << b == 0, "it stands");
    let worn = s.wear[b];
    let most = look::breaks(look::BARRICADE).unwrap();
    assert!(worn > 0 && worn < most / 2, "{worn} of {most}");
    assert!(u32::from(worn) * u32::from(BARRICADE_SHOT) >= u32::from(w.damage) * 20);
}

/// A bursting grenade takes a quarter of its burst of a barricade: one
/// does not break it, as it did; three do.
#[test]
fn a_barricade_takes_three_grenades() {
    let (mut s, _) = room();
    let (b, k) = barricade(&mut s);
    let w = s.the_map().solids[k];
    let mid = (
        i64::from((w.x0 + w.x1) / 2),
        i64::from(w.y1 + M),
        i64::from(w.z0 + M / 2),
    );
    s.burst_walls(mid, nade::HE_REACH);
    assert!(s.gone & 1 << b == 0, "one grenade");
    s.burst_walls(mid, nade::HE_REACH);
    s.burst_walls(mid, nade::HE_REACH);
    assert!(s.gone & 1 << b != 0, "three grenades");
}

/// Explosive is bought once, taken in hand with its own slot, and the
/// trigger sets it on the floor before the feet: it lies there, seen by
/// everyone, and goes off four seconds later. Everything that breaks
/// within four metres is gone, and the one who stands by it is put out.
#[test]
fn explosive_is_set_and_breaks_the_barricade() {
    let (mut s, me) = room();
    s.fig[me].money = 16_000;
    assert_eq!(s.price(me, gear::C4), Some(gear::C4_PRICE));
    buy(&mut s, me, 1, gear::C4);
    assert_eq!(s.fig[me].c4, 1);
    assert_eq!(s.price(me, gear::C4), None, "one at most");
    let (b, _) = barricade(&mut s);
    s.advance(FREEZE + 500);
    s.place_on(me, at(-75, 140), QUAY, 16_384);
    hand(&mut s, me, 2, C4_HAND);
    assert_eq!(s.fig[me].hand, C4_HAND);
    s.advance(s.t + 600);
    pull(&mut s, me, 3, 16_384, 0);
    let set = s.t;
    assert_eq!(s.fig[me].c4, 0);
    assert_ne!(s.fig[me].hand, C4_HAND, "the weapon again");
    let n = s.nades.iter().find(|n| n.kind == C4).copied().expect("set");
    assert_eq!(n.fuse, set + C4_FUSE);
    let mut buf = [0u8; 1 << 16];
    let len = wire::write_view(&s, me as u8, &mut buf);
    let w = wire::read_view(&buf[..len]).unwrap();
    assert!(w.nades[..w.n_nades].iter().any(|n| n.kind == C4));
    // Gone off: the barricade with it, and the one who stood by it.
    s.advance(set + C4_FUSE - 1);
    assert!(s.gone & 1 << b == 0);
    s.advance(set + C4_FUSE);
    assert!(s.gone & 1 << b != 0, "broken");
    assert!(!s.fig[me].alive, "the one who stood on it");
    assert!(s
        .haps
        .iter()
        .any(|h| h.kind == hap::BANG && h.b == C4 && h.t == set + C4_FUSE));
}

/// The player's own part says whether it carries explosive; nobody else
/// is told.
#[test]
fn the_view_says_the_explosive_carried() {
    let (mut s, me) = room();
    s.fig[me].money = 16_000;
    let mut buf = [0u8; 1 << 16];
    let len = wire::write_view(&s, me as u8, &mut buf);
    assert_eq!(wire::read_view(&buf[..len]).unwrap().mine.c4, 0);
    buy(&mut s, me, 1, gear::C4);
    let len = wire::write_view(&s, me as u8, &mut buf);
    let w = wire::read_view(&buf[..len]).unwrap();
    assert_eq!(w.mine.c4, 1);
    assert_eq!(w.mine.nades, [0; weapons::nade::KINDS]);
}

/// Where everyone is on their own nothing is bought, explosive neither.
#[test]
fn no_explosive_where_everyone_is_on_their_own() {
    let mut s = State::new();
    s.open(27);
    let staden = MAPS.iter().position(|m| m.name == "Staden").unwrap() as u8;
    let me = s
        .join_with(
            b"Prov",
            Some(Setup {
                mode: mode::LAST,
                map: staden,
                bots: 1,
                fill: false,
                takeover: false,
            }),
        )
        .unwrap();
    assert_eq!(s.price(me, gear::C4), None);
}

/// The engine without ticks with explosive set by a bot of the other
/// team at a barricade it meets, among bots: the same room every 50 ms.
#[test]
fn a_bot_sets_explosive_at_a_barricade_and_events_are_ticks() {
    let (mut s, me) = room();
    let (b, k) = barricade(&mut s);
    s.advance(FREEZE + 500);
    // A bot of the other team, on the bridge before the first team's
    // barricade, facing it, with explosive.
    let bot = (0..SLOTS)
        .find(|&j| !s.fig[j].present && j % 2 == 1)
        .unwrap();
    s.seat(bot, true, b"Bom");
    s.fig[bot].alive = true;
    s.fig[bot].c4 = 1;
    let w = s.the_map().solids[k];
    s.place_on(
        bot,
        ((w.x0 + w.x1) / 2 + 3 * M / 2, (w.y0 + w.y1) / 2),
        QUAY,
        49_152,
    );
    s.place_on(me, at(-300, -200), 0, 0);
    s.fig[bot].mind.think_at = s.t;
    s.fig[bot].dir = 192;
    let mut slow = s.clone();
    let mut fast = s;
    let mut t = slow.t;
    let mut set = false;
    for _ in 0..140 {
        t += 50;
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "at {t}");
        set |= slow.nades.iter().any(|n| n.kind == C4);
    }
    assert!(set, "the bot set it");
    assert!(slow.gone & 1 << b != 0, "and it broke the barricade");
}
