//! Arena 25: each faction's own weapons, what its shop sells.

use crate::faction::{self, BARBARIANS, CHEMISTS, CYBORGS, INFILTRATORS, MAGES};
use crate::geo::{FIGURE, M, P};
use crate::maps::{look, MAPS};
use crate::nade::{self, BOLT, BOLT_MOST};
use crate::weapons::{self, gear, AXE, RAIL, SILENCED, STAFF};
use crate::{mode, shot, trig, wire, Input, Phase, Setup, State, FREEZE, FULL, SLOTS};

const T: i32 = M / 10;
/// The quay of Kanalen by the north bridge, 2.5 m up.
const QUAY: i32 = 50 * M / 20;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn setup() -> Setup {
    Setup {
        mode: mode::OUT,
        map: MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8,
        bots: 1,
        fill: false,
        takeover: false,
    }
}

/// A room on Kanalen with four people and no bots, in the time to buy,
/// the first team of faction `a` and the second of `b`, each figure
/// given what its faction gives when a round begins: the first person,
/// one of its team and two of the other.
fn room(a: u8, b: u8) -> (State, usize, usize, [usize; 2]) {
    let mut s = State::new();
    s.open(25);
    let me = s.join_with(b"Prov", Some(setup())).unwrap();
    for name in [b"Bo", b"Cy", b"Di"] {
        s.join(name).unwrap();
    }
    assert_eq!(s.phase, Phase::Freeze);
    let team = s.fig[me].team;
    s.faction[usize::from(team)] = a;
    s.faction[usize::from(1 - team)] = b;
    for i in 0..SLOTS {
        if s.fig[i].present {
            s.gifts(i);
        }
    }
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].present && s.fig[j].team == team)
        .unwrap();
    let mut foes = (0..SLOTS).filter(|&j| s.fig[j].present && s.fig[j].team != team);
    let foes = [foes.next().unwrap(), foes.next().unwrap()];
    (s, me, mate, foes)
}

fn buy(s: &mut State, i: usize, seq: u16, item: u8) {
    s.input(i, Input::Buy { seq, item });
}

/// The play begun, everyone at full health without a vest.
fn play(s: &mut State) {
    s.advance(FREEZE + 1_000);
    assert_eq!(s.phase, Phase::Play);
    for f in s.fig.iter_mut() {
        f.hp = FULL;
        f.armour = 0;
        f.helmet = false;
        f.trigger = false;
    }
}

/// Figure `i` shoots once at figure `j`'s chest where it stands.
fn shoot_at(s: &mut State, i: usize, j: usize, seq: u16) {
    let t = s.t;
    let eye = s.eye_at(i, t);
    let to = shot::chest_of(&s.shown_at(j, t));
    let yaw = trig::yaw_of(to.0 - eye.0, to.1 - eye.1);
    let flat = geo_len(to.0 - eye.0, to.1 - eye.1);
    let pitch = trig::pitch_of(flat, to.2 - eye.2);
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

fn geo_len(x: i64, y: i64) -> i64 {
    crate::geo::isqrt(x * x + y * y)
}

/// Each faction's shop sells its own arsenal and nothing else of the
/// weapons: its own weapon, and no other faction's; and what is not a
/// weapon to all. Every faction has a pistol, something for near and
/// something for far.
#[test]
fn each_faction_s_shop_sells_its_own_weapons() {
    let own = [
        (INFILTRATORS, SILENCED),
        (BARBARIANS, AXE),
        (MAGES, STAFF),
        (CYBORGS, RAIL),
    ];
    for f in 0..faction::COUNT {
        let arsenal = faction::arsenal(f);
        assert!(arsenal.len() >= 6, "{f}");
        for (g, w) in own {
            assert_eq!(arsenal.contains(&w), f == g, "{f} and {w}");
        }
        assert!(arsenal
            .iter()
            .any(|&w| weapons::get(w).slot == weapons::Slot::Secondary));
        assert!(arsenal.iter().any(|&w| matches!(
            w,
            weapons::SMG | weapons::SHOTGUN | weapons::LMG | weapons::AXE
        )));
        assert!(arsenal.iter().any(|&w| matches!(
            w,
            weapons::RIFLE
                | weapons::AUTO_RIFLE
                | weapons::HUNTER
                | weapons::SNIPER
                | weapons::RAIL
        )));
        assert!(faction::sells(f, gear::VEST_HELMET));
        assert!(faction::sells(f, gear::NADE + nade::HE));
    }
    // No two the same.
    for a in 0..faction::COUNT {
        for b in a + 1..faction::COUNT {
            assert_ne!(faction::arsenal(a), faction::arsenal(b));
        }
    }
    // Without a faction, none of the factions' own.
    for w in [SILENCED, AXE, STAFF, RAIL] {
        assert!(!faction::sells(faction::NONE, w));
    }

    // In a room: a barbarian buys the axe and not the staff; the other
    // team, mages, the staff and not the axe.
    let (mut s, me, _, foes) = room(BARBARIANS, MAGES);
    s.fig[me].money = 16_000;
    s.fig[foes[0]].money = 16_000;
    assert_eq!(s.price(me, STAFF), None);
    buy(&mut s, me, 1, STAFF);
    assert_eq!(s.fig[me].primary, weapons::NONE);
    buy(&mut s, me, 2, AXE);
    assert_eq!(s.fig[me].primary, AXE);
    assert_eq!(s.fig[me].money, 16_000 - 1_500);
    buy(&mut s, foes[0], 1, AXE);
    assert_eq!(s.fig[foes[0]].primary, weapons::NONE);
    buy(&mut s, foes[0], 2, STAFF);
    assert_eq!(s.fig[foes[0]].primary, STAFF);
}

/// The infiltrators begin with the silenced pistol in place of the one
/// every figure has; the others with that one.
#[test]
fn the_infiltrators_begin_with_their_silenced_pistol() {
    let (s, me, mate, foes) = room(INFILTRATORS, CYBORGS);
    for i in [me, mate] {
        assert_eq!(s.fig[i].secondary, SILENCED);
        assert_eq!(s.fig[i].mag[1], weapons::get(SILENCED).magazine);
    }
    for i in foes {
        assert_eq!(s.fig[i].secondary, weapons::PISTOL);
    }
    assert!(weapons::quiet(SILENCED));
    assert!(!weapons::quiet(weapons::PISTOL));
}

/// The chemists buy every grenade for half, mines for what they cost,
/// and two napalm, which they throw one at a time; the room's answer
/// says they carry two.
#[test]
fn the_chemists_buy_grenades_for_half_and_carry_two_napalm() {
    let (mut s, me, _, foes) = room(CHEMISTS, BARBARIANS);
    let napalm = gear::NADE + nade::FIRE;
    assert_eq!(s.price(me, napalm), Some(400));
    assert_eq!(s.price(me, gear::NADE + nade::HE), Some(150));
    assert_eq!(s.price(me, gear::NADE + nade::MINE), Some(3_000));
    assert_eq!(s.price(foes[0], napalm), Some(800));
    s.fig[me].money = 1_000;
    buy(&mut s, me, 1, napalm);
    assert_eq!(s.fig[me].nades[usize::from(nade::FIRE)], 2);
    assert_eq!(s.fig[me].money, 600);
    let mut out = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut out);
    let w = wire::read_view(&out[..n]).unwrap();
    assert_eq!(w.mine.nades[usize::from(nade::FIRE)], 2);
    play(&mut s);
    // One thrown, one left; not a third bought.
    s.input(
        me,
        Input::Hand {
            seq: 2,
            slot: weapons::nade::SLOT + nade::FIRE,
        },
    );
    s.advance(s.t + 500);
    let (t, yaw) = (s.t, s.fig[me].yaw);
    s.input(
        me,
        Input::Shot {
            seq: 3,
            t,
            yaw,
            pitch: 0,
            force: 100,
        },
    );
    assert_eq!(s.fig[me].nades[usize::from(nade::FIRE)], 1);
    let n = wire::write_view(&s, me as u8, &mut out);
    let w = wire::read_view(&out[..n]).unwrap();
    assert_eq!(w.mine.nades[usize::from(nade::FIRE)], 1);
}

/// A figure placed `ahead` east of figure `i`, which faces it.
fn before(s: &mut State, i: usize, j: usize, ahead: i32) {
    let p = s.fig[i].pos(s.t);
    let z = s.fig[i].body(s.t).z;
    s.place_on(j, (p.0 + ahead, p.1), z, 49_152);
    s.place_on(i, p, z, 16_384);
}

/// The barbarians' axe strikes as the knife does, further: one two
/// metres off is struck, through its vest, and a barbarian's blade cuts
/// half again as deep; the knife does not reach.
#[test]
fn the_axe_reaches_further_than_the_knife_and_cuts_deep() {
    let (mut s, me, _, foes) = room(BARBARIANS, CYBORGS);
    s.fig[me].money = 16_000;
    buy(&mut s, me, 1, AXE);
    play(&mut s);
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    before(&mut s, me, foes[0], 2 * M);
    s.fig[foes[0]].armour = 100;
    s.advance(s.t + 1_000);
    shoot_at(&mut s, me, foes[0], 2);
    let cut = u32::from(weapons::get(AXE).damage) * u32::from(faction::BARBARIAN_KNIFE) / 1000;
    // (Since granskning 0102, fynd 1, more than a full health: one blow.)
    assert!(cut > u32::from(FULL));
    assert_eq!(s.fig[foes[0]].hp, 0);
    assert!(!s.fig[foes[0]].alive);
    assert_eq!(s.fig[foes[0]].armour, 100, "through the vest");
    // The knife from as far: nothing.
    let (mut s, me, _, foes) = room(BARBARIANS, CYBORGS);
    play(&mut s);
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    before(&mut s, me, foes[0], 2 * M);
    s.input(me, Input::Hand { seq: 1, slot: 2 });
    s.advance(s.t + 1_000);
    shoot_at(&mut s, me, foes[0], 2);
    assert_eq!(s.fig[foes[0]].hp, FULL);
    assert!(weapons::melee(AXE) && weapons::melee(weapons::KNIFE));
}

/// The mages' staff fires a bolt that flies and bursts where it meets
/// someone: no more than `BOLT_MOST`, and one of the magazine used.
#[test]
fn the_staff_fires_a_bolt_that_bursts_on_whom_it_meets() {
    let (mut s, me, _, foes) = room(MAGES, CYBORGS);
    s.fig[me].money = 16_000;
    buy(&mut s, me, 1, STAFF);
    play(&mut s);
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    before(&mut s, me, foes[0], 6 * M);
    s.advance(s.t + 1_000);
    let mag = s.fig[me].mag[0];
    shoot_at(&mut s, me, foes[0], 2);
    assert_eq!(s.fig[me].mag[0], mag - 1);
    assert!(s.nades.iter().any(|n| n.kind == BOLT), "it flies");
    s.advance(s.t + 1_000);
    assert!(!s.nades.iter().any(|n| n.kind == BOLT));
    let harm = FULL - s.fig[foes[0]].hp;
    assert!(harm > 0 && i64::from(harm) <= BOLT_MOST, "{harm}");
}

/// A wall on the map of `s` that a pistol's shot does not go through
/// and a rail gun's does (on Kanalen a stack of containers on the quay,
/// six metres through): from a third of a metre to seven metres thick
/// across y, wide and high enough, with room to stand on its floor on
/// both sides. Its middle along x, its two faces and its floor.
fn wall(s: &State) -> (i32, i32, i32, i32) {
    let g = s.ground();
    let pistol = weapons::get(weapons::PISTOL).pierce;
    s.the_map()
        .solids
        .iter()
        .filter(|w| {
            let thick = w.y1 - w.y0;
            let take = look::resist(w.look).map(|(flat, per_m)| {
                i64::from(flat) + i64::from(per_m) * i64::from(thick) / i64::from(M)
            });
            take.is_some_and(|t| t > i64::from(pistol) && t < 8_000)
                && (M / 3..=7 * M).contains(&thick)
                && w.x1 - w.x0 >= 2 * M
                && w.z1 - w.z0 >= 2 * M + M / 2
        })
        .map(|w| ((w.x0 + w.x1) / 2, w.y0, w.y1, w.z0))
        .find(|&(x, y0, y1, z)| {
            let (a, b) = ((x, y0 - 2 * M), (x, y1 + FIGURE + M));
            g.support(a, z) == z
                && g.support(b, z) == z
                && g.fits(a, z, crate::geo::STAND)
                && g.fits(b, z, crate::geo::STAND)
        })
        .expect("a wall a pistol's shot stops in")
}

/// The cyborgs' rail gun shoots through a wall a pistol's shot stops in,
/// and harms one behind it.
#[test]
fn the_rail_gun_shoots_through_a_wall() {
    for (gun, through) in [(RAIL, true), (weapons::PISTOL, false)] {
        let (mut s, me, _, foes) = room(CYBORGS, MAGES);
        s.fig[me].money = 16_000;
        if gun == RAIL {
            buy(&mut s, me, 1, RAIL);
        }
        play(&mut s);
        let (x, y0, y1, z) = wall(&s);
        s.place_on(me, (x, y0 - 2 * M), z, 0);
        s.place_on(foes[0], (x, y1 + FIGURE + M), z, 32_768);
        if gun != RAIL {
            s.input(me, Input::Hand { seq: 1, slot: 1 });
        }
        s.advance(s.t + 1_500);
        assert_eq!(s.fig[me].weapon(), gun);
        shoot_at(&mut s, me, foes[0], 2);
        let harmed = s.fig[foes[0]].hp < FULL;
        assert_eq!(harmed, through, "{}", weapons::get(gun).name);
    }
}

/// Bots buy only what their faction's shop sells, whatever money they
/// have and however skilled, and buy something of it.
#[test]
fn bots_buy_what_their_faction_sells() {
    for f in 0..faction::COUNT {
        let mut kinds = Vec::new();
        for k in 0..30u8 {
            let (mut s, _, mate, _) = room(f, (f + 1) % faction::COUNT);
            s.round = k;
            let g = &mut s.fig[mate];
            g.bot = true;
            g.mind.skill = 1 + k % 3;
            g.money = [2_000, 3_500, 4_000, 6_000, 16_000][usize::from(k % 5)];
            g.primary = weapons::NONE;
            crate::bot::buy(&mut s, mate);
            let g = &s.fig[mate];
            for w in [g.primary, g.secondary] {
                if w != weapons::NONE {
                    assert!(
                        faction::sells(f, w) || w == faction::first_pistol(f),
                        "a bot of {f} with {}",
                        weapons::get(w).name
                    );
                }
            }
            kinds.push(g.primary);
        }
        assert!(kinds.iter().any(|&w| w != weapons::NONE), "{f} buys");
    }
}
