//! Granskning 0102 (Arena 25, grenen vapenset): each faction's own
//! weapons, tried by someone who did not write them. A test marked
//! `#[ignore = "fynd N"]` fails on the branch as reviewed and shows
//! finding N of `docs/reviews/0102-vapenset.md`; the others hold on it.

use crate::faction::{self, BARBARIANS, CHEMISTS, CYBORGS, INFILTRATORS, MAGES};
use crate::geo::{FIGURE, M, P};
use crate::maps::{look, MAPS};
use crate::nade::{self, BOLT};
use crate::weapons::{self, gear, Slot, AXE, NONE, RAIL, SILENCED, STAFF};
use crate::{hap, mode, shot, trig, wire, Hap, Input, Phase, Setup, State, FREEZE, FULL, HAPS};
use crate::{SLOTS, TEAM_HARM_NADE};
use std::string::String;
use std::vec::Vec;

const T: i32 = M / 10;
/// The quay of Kanalen by the north bridge, 2.5 m up (as `tests25`).
const QUAY: i32 = 50 * M / 20;

fn at(x: i32, y: i32) -> P {
    (x * T, y * T)
}

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

fn setup(fill: bool) -> Setup {
    setup_on(kanalen(), fill)
}

fn setup_on(map: u8, fill: bool) -> Setup {
    Setup {
        bots: 1,
        fill,
        takeover: true,
        ..Setup::on(map)
    }
}

/// A room on Kanalen with `n` people and no bots, in the time to buy, the
/// first person's team of faction `a` and the other of `b`, everyone
/// given what its faction gives: the first person, and the others of its
/// team and of the other.
fn room_of(a: u8, b: u8, n: usize) -> (State, usize, Vec<usize>, Vec<usize>) {
    room_on(kanalen(), a, b, n)
}

/// The same on map `map`, in the game of two teams it plays.
fn room_on(map: u8, a: u8, b: u8, n: usize) -> (State, usize, Vec<usize>, Vec<usize>) {
    let mut s = State::new();
    s.open(102);
    let me = s.join_with(b"Prov", Some(setup_on(map, false))).unwrap();
    let names: [&[u8]; 9] = [
        b"Bo", b"Cy", b"Di", b"Ek", b"Fu", b"Gi", b"Ho", b"Ik", b"Jo",
    ];
    for name in names.iter().take(n - 1) {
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
    let mates = (0..SLOTS)
        .filter(|&j| j != me && s.fig[j].present && s.fig[j].team == team)
        .collect();
    let foes = (0..SLOTS)
        .filter(|&j| s.fig[j].present && s.fig[j].team != team)
        .collect();
    (s, me, mates, foes)
}

/// The play begun, everyone at full health without a vest.
fn play(s: &mut State) {
    s.advance(s.t.max(FREEZE) + 1_000);
    assert_eq!(s.phase, Phase::Play);
    for f in s.fig.iter_mut() {
        f.hp = FULL;
        f.armour = 0;
        f.helmet = false;
        f.trigger = false;
    }
}

fn shot_input(seq: u16, t: i64, yaw: u16, pitch: i16) -> Input {
    Input::Shot {
        seq,
        t,
        yaw,
        pitch,
        force: 0,
    }
}

/// The yaw and pitch from figure `i`'s eye to the point `to`.
fn aim_at(s: &State, i: usize, to: (i64, i64, i64)) -> (u16, i16) {
    let eye = s.eye_at(i, s.t);
    let (dx, dy, dz) = (to.0 - eye.0, to.1 - eye.1, to.2 - eye.2);
    let flat = crate::geo::isqrt(dx * dx + dy * dy);
    (trig::yaw_of(dx, dy), trig::pitch_of(flat, dz))
}

/// Figure `i` fires once at figure `j`'s chest where it stands.
fn shoot_at(s: &mut State, i: usize, j: usize, seq: u16) {
    let to = shot::chest_of(&s.shown_at(j, s.t));
    let (yaw, pitch) = aim_at(s, i, to);
    let t = s.t;
    s.input(i, shot_input(seq, t, yaw, pitch));
}

/// Figure `j` placed `ahead` east of figure `i`, facing it; `i` facing
/// east (or with `behind`, `j` facing away from `i`).
fn before(s: &mut State, i: usize, j: usize, ahead: i32, behind: bool) {
    let p = s.fig[i].pos(s.t);
    let z = s.fig[i].body(s.t).z;
    s.place_on(
        j,
        (p.0 + ahead, p.1),
        z,
        if behind { 16_384 } else { 49_152 },
    );
    s.place_on(i, p, z, 16_384);
}

/// The happenings since `seen`, oldest first.
fn haps_since(s: &State, seen: &mut u32) -> Vec<Hap> {
    let n = s.hap_seq.wrapping_sub(*seen).min(HAPS as u32);
    let out = (0..n)
        .rev()
        .map(|k| s.haps[s.hap_seq.wrapping_sub(k + 1) as usize % HAPS])
        .collect();
    *seen = s.hap_seq;
    out
}

fn name(w: u8) -> &'static str {
    if w == NONE {
        "nothing"
    } else {
        weapons::get(w).name
    }
}

fn faction_name(f: u8) -> &'static str {
    [
        "Infiltratörerna",
        "Barbarerna",
        "Magikerna",
        "Kemisterna",
        "Cyborgerna",
    ]
    .get(usize::from(f))
    .copied()
    .unwrap_or("ingen")
}

/// What figure `i` may carry having bought only what its faction sells:
/// a weapon of the arsenal, the faction's first pistol, or nothing.
fn may_carry(s: &State, i: usize) -> Result<(), String> {
    let fac = s.faction_of(i);
    let f = &s.fig[i];
    for w in [f.primary, f.secondary] {
        if w != NONE && w != faction::first_pistol(fac) && !faction::arsenal(fac).contains(&w) {
            return Err(std::format!(
                "{} of {} carries {}",
                i,
                faction_name(fac),
                name(w)
            ));
        }
    }
    Ok(())
}

// ---- what a shop sells ------------------------------------------------------

/// Every item number, bought by either team's player in the time to buy,
/// in the play and after the round, with all the money there is, as an
/// input and as the bytes a page sends: no figure ever has a weapon its
/// faction's shop does not sell (other than the pistol it began with),
/// for every pair of factions; and the room's price of each weapon the
/// shop does not sell is none. (Green.)
#[test]
fn review_0102_no_input_buys_what_the_faction_does_not_sell() {
    let mut bought = 0;
    for a in 0..faction::COUNT {
        for b in 0..faction::COUNT {
            if a == b {
                continue;
            }
            let (mut s, me, _, foes) = room_of(a, b, 4);
            let who = [me, foes[0]];
            for i in who {
                for w in 0..weapons::WEAPONS.len() as u8 {
                    let fac = s.faction_of(i);
                    if !faction::arsenal(fac).contains(&w) {
                        assert_eq!(s.price(i, w), None, "{} {}", faction_name(fac), name(w));
                    }
                }
            }
            let mut seq = [1u16; SLOTS];
            for stage in 0..3 {
                if stage == 1 {
                    s.advance(FREEZE + 500);
                    assert_eq!(s.phase, Phase::Play);
                }
                if stage == 2 {
                    // The other team out: the round is over.
                    for &j in &foes[1..] {
                        let by = me;
                        if s.fig[j].alive {
                            s.put_out(j, by, weapons::KNIFE, 0);
                        }
                    }
                }
                for item in 0..=255u8 {
                    for (k, &i) in who.iter().enumerate() {
                        if !s.fig[i].alive {
                            continue;
                        }
                        s.fig[i].money = 16_000;
                        if (usize::from(item) + k) % 2 == 0 {
                            s.input(i, Input::Buy { seq: seq[i], item });
                        } else {
                            // As the page's bytes.
                            let mut q = [0u8; wire::MAX_ASK];
                            let n = wire::write_ask(
                                (0, wire::NO_AIM),
                                &[Input::Buy { seq: seq[i], item }],
                                &mut q,
                            );
                            let room = &mut s;
                            assert!(wire::read_ask(&q[..n], |input| room.input(i, input)));
                        }
                        seq[i] += 1;
                        if s.fig[i].money < 16_000 {
                            bought += 1;
                        }
                        if let Err(e) = may_carry(&s, i) {
                            panic!("stage {stage}, item {item}: {e}");
                        }
                    }
                }
            }
        }
    }
    assert!(bought > 0);
}

/// Every figure has its faction's first pistol, with that pistol's
/// rounds, whenever it begins with nothing: at the start of each of
/// twenty matches (the factions drawn anew each time, so that the
/// infiltrators come and go on both sides), in the round after it was put
/// out, and in the round after it came in while one was played; and no
/// figure begins a match with a weapon of another faction. (Green.)
#[test]
fn review_0102_everyone_has_the_faction_s_pistol_at_every_start() {
    let check = |s: &State, at: &str| {
        for i in 0..SLOTS {
            let f = &s.fig[i];
            if !f.present {
                continue;
            }
            let fac = s.faction_of(i);
            may_carry(s, i).unwrap_or_else(|e| panic!("{at}: {e}"));
            if !f.bot {
                let first = faction::first_pistol(fac);
                assert_eq!(f.secondary, first, "{at}: {} of {}", i, faction_name(fac));
                assert_eq!(f.mag[1], weapons::get(first).magazine, "{at}");
                assert_eq!(f.spare[1], weapons::get(first).spare, "{at}");
            }
        }
    };
    let mut s = State::new();
    s.open(7);
    let me = s.join_with(b"Prov", Some(setup(true))).unwrap();
    let mut silenced_sides = [false; 2];
    for m in 0..20 {
        s.start_match(false);
        check(&s, &std::format!("match {m}"));
        for (side, fac) in silenced_sides.iter_mut().zip(s.faction) {
            *side |= fac == INFILTRATORS;
        }
        // Put out in the play; the next round.
        s.advance(s.t + FREEZE + 1_000);
        if s.fig[me].alive {
            let by = (0..SLOTS).find(|&j| s.foes(me, j)).unwrap();
            s.put_out(me, by, weapons::RIFLE, 0);
        }
        let round = s.round;
        while s.round == round {
            s.advance(s.t + 500);
        }
        check(&s, &std::format!("match {m}, round {}", s.round));
    }
    assert_eq!(
        silenced_sides,
        [true, true],
        "the infiltrators on both sides"
    );

    // One who comes in while a round is played has the pistol of its
    // team's faction in the next.
    for fac in [INFILTRATORS, CYBORGS] {
        let (mut s, _, _, _) = room_of(fac, MAGES, 2);
        s.advance(FREEZE + 500);
        let late = s.join(b"Sen").unwrap();
        assert!(!s.fig[late].alive);
        let team = usize::from(s.fig[late].team);
        let round = s.round;
        // The round ended by putting out everyone of one team.
        for j in 0..SLOTS {
            if s.fig[j].present && s.fig[j].alive && s.fig[j].team == 1 {
                let by = (0..SLOTS)
                    .find(|&k| s.fig[k].present && s.fig[k].team == 0)
                    .unwrap();
                s.put_out(j, by, weapons::RIFLE, 0);
            }
        }
        while s.round == round {
            s.advance(s.t + 500);
        }
        let want = faction::first_pistol(s.faction[team]);
        assert_eq!(
            s.fig[late].secondary,
            want,
            "{}",
            faction_name(s.faction[team])
        );
    }
}

/// Where everyone is on their own nothing is bought, and what lies on
/// the map is none of the factions' own: in a million draws of each kind
/// of place. (Green.)
#[test]
fn review_0102_no_faction_s_own_weapon_lies_where_everyone_is_on_their_own() {
    let mut k = 0x0102_u64;
    for _ in 0..1_000_000 {
        k = k
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        for good in [false, true] {
            let (w, _, _) = crate::drops::loot(k, good);
            assert!(![SILENCED, AXE, STAFF, RAIL].contains(&w), "{}", name(w));
        }
    }
}

// ---- bots -------------------------------------------------------------------

/// Bot `mate` of faction `f` buying with `money`, skill 3, in round
/// `round` with the room's chance `seed`: what it has in its hands.
fn bot_buys(f: u8, money: u16, round: u8, seed: u64) -> (u8, u8) {
    let (mut s, _, mates, _) = room_of(f, (f + 1) % faction::COUNT, 4);
    let mate = mates[0];
    s.rng = seed;
    s.round = round;
    let g = &mut s.fig[mate];
    g.bot = true;
    g.mind.skill = 3;
    g.money = money;
    g.primary = NONE;
    crate::bot::buy(&mut s, mate);
    (s.fig[mate].primary, s.fig[mate].secondary)
}

/// Fynd 5. A skilled bot with money to spare buys a long weapon whatever
/// its faction, as it did before Arena 25: one round in four it wants the
/// sniper rifle (`bot::buy`), and a faction whose shop sells neither it
/// nor the rail gun nor the hunting rifle, the barbarians and the
/// chemists, has nothing in its place (`bot::instead`), so the bot goes
/// into the round with its pistol.
#[test]
fn review_0102_a_rich_skilled_bot_buys_a_long_weapon_whatever_its_faction() {
    let mut without = Vec::new();
    for f in 0..faction::COUNT {
        let mut n = 0;
        for seed in 0..40u64 {
            let (primary, _) = bot_buys(f, 16_000, (seed % 7) as u8, seed * 7_919 + 1);
            if primary == NONE {
                n += 1;
            }
        }
        if n > 0 {
            without.push(std::format!("{}: {n} of 40", faction_name(f)));
        }
    }
    assert!(without.is_empty(), "no long weapon bought: {without:?}");
}

/// The notes say no bot buys the rail gun; a skilled cyborg bot with the
/// money buys it where another would buy the sniper rifle
/// (`bot::instead`). Green: this is what the code does, and the notes
/// are to say so (fynd 5).
#[test]
fn review_0102_a_skilled_cyborg_bot_buys_the_rail_gun_in_the_sniper_s_place() {
    let rails = (0..40u64)
        .filter(|&seed| bot_buys(CYBORGS, 16_000, (seed % 7) as u8, seed * 7_919 + 1).0 == RAIL)
        .count();
    println!("cyborg bots with the rail gun: {rails} of 40");
    assert!(rails > 0);
    for f in [INFILTRATORS, BARBARIANS, MAGES, CHEMISTS] {
        for seed in 0..40u64 {
            let (p, _) = bot_buys(f, 16_000, (seed % 7) as u8, seed * 7_919 + 1);
            assert!(![AXE, STAFF, RAIL].contains(&p), "{}", faction_name(f));
        }
    }
}

/// Fynd 6. A bot does not take up a launcher (granskning 0086, fynd 3:
/// it fired it as a rifle at a foe close by), and is not to take up the
/// staff, whose bolts burst as the launcher's rounds do, nor the axe,
/// which it never swings: a bot holds the best weapon it has rounds for
/// (`bot::best`), and an axe has none. A bot with no long weapon that
/// stands where one lies takes either (`State::drop_for`).
#[test]
fn review_0102_a_bot_takes_up_neither_a_staff_nor_an_axe() {
    let mut taken = Vec::new();
    for w in [weapons::LAUNCHER, STAFF, AXE] {
        let (mut s, me, _, foes) = room_of(BARBARIANS, MAGES, 4);
        play(&mut s);
        let bot = foes[0];
        s.fig[bot].bot = true;
        s.fig[bot].primary = NONE;
        s.give(me, w);
        let b = s.fig[bot].body(s.t);
        s.let_fall(me, 0, (b.p.0, b.p.1, b.z));
        if s.drop_for(bot).is_some() {
            taken.push(name(w));
        }
    }
    assert!(taken.is_empty(), "a bot takes up {taken:?}");
}

/// Fynd 6. A bot that has the axe (taken up, as above) does not swing it
/// at a foe in its reach: it fires its pistol, and with no pistol it
/// strikes with the knife. Nor does it buy a long weapon while it keeps
/// the axe (`bot::buy` buys one only with none).
#[test]
fn review_0102_a_bot_with_an_axe_swings_it() {
    let (mut s, me, _, foes) = room_of(CYBORGS, BARBARIANS, 4);
    play(&mut s);
    let bot = foes[0];
    s.fig[bot].bot = true;
    s.give(bot, AXE);
    s.fig[bot].secondary = NONE;
    s.place_on(bot, at(-95, 140), QUAY, 16_384);
    before(&mut s, bot, me, 17 * M / 10, false);
    s.fig[bot].mind.think_at = s.t;
    let mut seen = s.hap_seq;
    let mut swung = std::collections::BTreeMap::new();
    for _ in 0..60 {
        s.fig[me].hp = FULL;
        s.advance(s.t + 50);
        for h in haps_since(&s, &mut seen) {
            if h.kind == hap::SHOT && usize::from(h.a) == bot {
                *swung.entry(name(h.c & !weapons::HEAVY)).or_insert(0) += 1;
            }
        }
    }
    println!("the bot's blows: {swung:?}");
    assert!(swung.contains_key("Stridsyxa"), "{swung:?}");
    // And it keeps the axe and buys no long weapon: at its start, in the
    // time to buy, where it may (the rättning: it buys one).
    s.fig[bot].money = 16_000;
    let home = s.the_map().spawn(s.side(s.fig[bot].team), 0);
    s.place(bot, home, 0);
    s.round_t0 = s.t;
    crate::bot::buy(&mut s, bot);
    assert_ne!(s.fig[bot].primary, AXE, "it kept the axe");
}

/// The bot of a mage that does not see a foe goes for one that just fired
/// (`bot::known`), but not for one that fired a silenced pistol. Whether
/// the shot was silenced is told by the weapon in the foe's hand when the
/// bot thinks, not by the shot: from behind a wall.
fn mage_bot_goes_for(first: u8, then: u8) -> bool {
    let (mut s, me, _, foes) = room_of(INFILTRATORS, MAGES, 4);
    play(&mut s);
    s.give(me, weapons::RIFLE);
    let (x, y0, y1, z) = wall(&s);
    let bot = foes[0];
    s.fig[bot].bot = true;
    // It thinks when it is told to here, and not before.
    s.fig[bot].mind.think_at = i64::MAX / 2;
    s.place_on(foes[1], at(-95, 140), QUAY, 0);
    let slot = |w: u8| if w == SILENCED { 1 } else { 0 };
    s.input(
        me,
        Input::Hand {
            seq: 1,
            slot: slot(first),
        },
    );
    s.advance(s.t + 1_200);
    s.place_on(me, (x, y0 - 2 * M), z, 0);
    s.place_on(bot, (x, y1 + FIGURE + M), z, 32_768);
    s.fig[bot].mind.lead_t = 0;
    s.fig[bot].mind.foe = crate::NOBODY;
    assert_eq!(s.fig[me].weapon(), first);
    // A shot away from the wall, at nothing; the other weapon in hand at
    // once, and the bot thinks.
    let t = s.t;
    s.input(me, shot_input(2, t, 32_768, 3_000));
    assert_eq!(s.fig[me].last_shot, t, "fired");
    s.input(
        me,
        Input::Hand {
            seq: 3,
            slot: slot(then),
        },
    );
    assert_eq!(s.fig[me].weapon(), then);
    crate::bot::think(&mut s, bot);
    let m = s.fig[bot].mind;
    assert_eq!(m.foe, crate::NOBODY, "it does not see the player");
    m.lead_t == t && m.lead == s.fig[me].pos(s.t)
}

/// Fynd 7. A mage's bot goes for one that fired a rifle, whatever that
/// one took in hand after the shot, and not for one that fired the
/// silenced pistol, whatever it took in hand after it.
#[test]
fn review_0102_a_mage_bot_hears_the_shot_and_not_the_hand() {
    // The two that hold on the branch: the same weapon before and after.
    assert!(mage_bot_goes_for(weapons::RIFLE, weapons::RIFLE));
    assert!(!mage_bot_goes_for(SILENCED, SILENCED));
    // The two that do not.
    let loud_then_quiet = mage_bot_goes_for(weapons::RIFLE, SILENCED);
    let quiet_then_loud = mage_bot_goes_for(SILENCED, weapons::RIFLE);
    assert!(
        loud_then_quiet && !quiet_then_loud,
        "a rifle's shot and then the silenced pistol in hand heard: {loud_then_quiet}; \
         the silenced pistol's shot and then the rifle in hand heard: {quiet_then_loud}"
    );
}

// ---- the axe ----------------------------------------------------------------

/// A wall on the map of `s` that a pistol's shot does not go through and
/// a rail gun's does, with room to stand on its floor on both sides (as
/// `tests25::wall`): its middle along x, its two faces and its floor.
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

/// A thin wall on Kanalen, at most half a metre through across y and
/// higher than a figure, of what breaks or not, with room to stand on its
/// floor close to both faces: its middle along x, its two faces and its
/// floor.
fn thin_wall(s: &State, breaks: bool) -> Option<(i32, i32, i32, i32)> {
    let g = s.ground();
    let off = FIGURE + M / 20;
    s.the_map()
        .solids
        .iter()
        .filter(|w| {
            (M / 10..=M / 2).contains(&(w.y1 - w.y0))
                && w.x1 - w.x0 >= 2 * M
                && w.z1 - w.z0 >= 2 * M + M / 2
                && look::breaks(w.look).is_some() == breaks
        })
        .flat_map(|w| {
            let n = (w.x1 - w.x0) / M;
            (1..n).map(move |k| (w.x0 + k * M, w.y0, w.y1, w.z0))
        })
        .find(|&(x, y0, y1, z)| {
            let (a, b) = ((x, y0 - off), (x, y1 + off));
            g.support(a, z) == z
                && g.support(b, z) == z
                && g.fits(a, z, crate::geo::STAND)
                && g.fits(b, z, crate::geo::STAND)
        })
}

/// The axe, as the shop says: one swing of a barbarian's takes 82
/// through a vest, from as far as two metres and a little more; one from
/// behind puts out; a teammate takes a third; and neither the axe nor the
/// knife strikes through a thin wall that does not break. How far it
/// reaches, and what a wall of planks does, is printed. (Green.)
#[test]
fn review_0102_the_axe_reaches_as_the_shop_says_and_not_through_a_wall() {
    let cut = |d: i32, behind: bool, mate: bool, vest: bool| -> u8 {
        let (mut s, me, mates, foes) = room_of(BARBARIANS, CYBORGS, 4);
        s.give(me, AXE);
        play(&mut s);
        let j = if mate { mates[0] } else { foes[0] };
        s.place_on(me, at(-95, 140), QUAY, 16_384);
        before(&mut s, me, j, d, behind);
        if vest {
            s.fig[j].armour = 100;
        }
        s.advance(s.t + 1_000);
        assert_eq!(s.fig[me].weapon(), AXE);
        shoot_at(&mut s, me, j, 2);
        FULL - s.fig[j].hp
    };
    let reach = (10..40)
        .rev()
        .find(|&k| cut(k * M / 10, false, false, false) > 0)
        .unwrap();
    println!("an axe's swing lands from {},{} m", reach / 10, reach % 10);
    assert!(reach >= 22, "the shop says 2,2 m");
    // (A barbarian's blow puts out one at full health since the
    // rättning of fynd 1: 105 of its 100.)
    assert_eq!(cut(2 * M, false, false, true), FULL, "through a vest");
    assert_eq!(cut(2 * M, true, false, false), FULL, "from behind");
    assert!(cut(2 * M, false, true, false) < FULL / 2, "a teammate");

    // A thin wall between that does not break: nothing, with the axe or
    // the knife (on the first map of two teams that has one). One of
    // Kanalen's that breaks: the knife breaks it and strikes through, the
    // axe does not (fynd 8).
    for breaks in [false, true] {
        let found = (0..MAPS.len() as u8)
            .filter(|&k| !maps_alone(k))
            .find_map(|k| {
                let (s, _, _, _) = room_on(k, BARBARIANS, CYBORGS, 4);
                thin_wall(&s, breaks).map(|w| (k, w))
            });
        let Some((map, (x, y0, y1, z))) = found else {
            println!("no thin wall that breaks: {breaks}");
            continue;
        };
        for w in [AXE, weapons::KNIFE] {
            let (mut s, me, _, foes) = room_on(map, BARBARIANS, CYBORGS, 4);
            if w == AXE {
                s.give(me, AXE);
            }
            play(&mut s);
            if w != AXE {
                s.input(me, Input::Hand { seq: 1, slot: 2 });
            }
            let off = FIGURE + M / 20;
            s.place_on(me, (x, y0 - off), z, 0);
            s.place_on(foes[0], (x, y1 + off), z, 32_768);
            s.advance(s.t + 1_000);
            assert_eq!(s.fig[me].weapon(), w);
            let mut first = None;
            for k in 0..6 {
                s.advance(s.t + 700);
                shoot_at(&mut s, me, foes[0], 2 + k);
                if first.is_none() && s.fig[foes[0]].hp < FULL {
                    first = Some(k + 1);
                }
            }
            println!(
                "{} through {} cm of {} that breaks ({breaks}): harmed at swing {first:?}",
                name(w),
                (y1 - y0) * 100 / M,
                MAPS[usize::from(map)].name
            );
            if !breaks {
                assert_eq!(first, None, "{} through the wall", name(w));
            }
        }
    }
}

/// Whether map `k` is played only where everyone is on their own.
fn maps_alone(k: u8) -> bool {
    let m = crate::maps::get(k);
    !m.plays(mode::OUT) && !m.plays(mode::ZONES)
}

/// Fynd 8. A blade splits what can break three times as a shot of its
/// harm does (`shot::wall_harm`, Arena 22); the axe is no blade there,
/// and takes 55 of a barricade where the knife takes 120.
#[test]
fn review_0102_the_axe_splits_wood_at_least_as_the_knife_does() {
    let knife = shot::wall_harm(weapons::get(weapons::KNIFE), weapons::KNIFE);
    let axe = shot::wall_harm(weapons::get(AXE), AXE);
    assert!(axe >= knife, "the axe {axe}, the knife {knife}");
}

// ---- the staff --------------------------------------------------------------

/// A staff's bolt: what it does to the one it meets in the open, with and
/// without a vest; to the mage when it bursts on a wall a metre before
/// it; and nothing to one close behind a thin wall it bursts on. The
/// numbers are printed. (Green.)
#[test]
fn review_0102_a_bolt_harms_as_said_and_not_through_a_thin_wall() {
    let hit = |vest: bool| -> (u8, u8) {
        let (mut s, me, _, foes) = room_of(MAGES, CYBORGS, 4);
        s.give(me, STAFF);
        play(&mut s);
        s.place_on(me, at(-95, 140), QUAY, 16_384);
        before(&mut s, me, foes[0], 8 * M, false);
        if vest {
            s.fig[foes[0]].armour = 100;
        }
        s.advance(s.t + 1_000);
        shoot_at(&mut s, me, foes[0], 2);
        s.advance(s.t + 1_000);
        (FULL - s.fig[foes[0]].hp, 100 - s.fig[foes[0]].armour)
    };
    let (bare, _) = hit(false);
    let (vested, worn) = hit(true);
    println!("a bolt on the chest: {bare}; with a vest {vested}, the vest {worn}");
    assert!(bare > 0 && i64::from(bare) <= nade::BOLT_MOST);

    // On a thin wall with one close behind it, and on a wall a metre
    // before the mage.
    let (map, (x, y0, y1, z)) = [false, true]
        .into_iter()
        .find_map(|breaks| {
            (0..MAPS.len() as u8)
                .filter(|&k| !maps_alone(k))
                .find_map(|k| {
                    let (s, _, _, _) = room_on(k, MAGES, CYBORGS, 4);
                    thin_wall(&s, breaks).map(|w| (k, w))
                })
        })
        .expect("a thin wall");
    let (mut s, me, _, foes) = room_on(map, MAGES, CYBORGS, 4);
    s.give(me, STAFF);
    play(&mut s);
    let off = FIGURE + M / 20;
    s.place_on(me, (x, y0 - M), z, 0);
    s.place_on(foes[0], (x, y1 + off), z, 32_768);
    s.advance(s.t + 1_000);
    shoot_at(&mut s, me, foes[0], 2);
    s.advance(s.t + 1_000);
    println!(
        "a bolt on a wall of {} cm a metre before the mage, on {}: the mage {}, the one behind it {}",
        (y1 - y0) * 100 / M,
        MAPS[usize::from(map)].name,
        FULL - s.fig[me].hp,
        FULL - s.fig[foes[0]].hp
    );
    assert_eq!(s.fig[foes[0]].hp, FULL, "through the wall");
    let own = crate::team_harm(nade::BOLT_MOST as u8, TEAM_HARM_NADE);
    println!("a teammate at a bolt's burst takes at most {own}");
}

/// Fynd 4. The room has twelve places for what flies and lies
/// (`nade::NADES`), for both teams: grenades, the launcher's rounds,
/// fireballs, gas, rolling bikes, and since Arena 25 the staff's bolts. A
/// bolt that meets nothing flies two and a half seconds, and a staff
/// fires one every 450 ms: three mages firing their magazines into the
/// sky fill the twelve, and then a grenade thrown by anyone is not
/// thrown, a mage's fireball is lost with its twenty seconds, and further
/// bolts are spent with nothing flying. (Fired along the canal at a
/// pitch of 1 200 the bolts meet something soon enough: at most 7 places
/// are taken, and nothing is lost.)
#[test]
fn review_0102_bolts_leave_room_for_a_grenade_and_a_fireball() {
    // Without the bolts the grenade is thrown and the fireball flies.
    let (_, _, thrown, fireball) = volleys(false);
    assert!(thrown && fireball, "without bolts: {thrown} {fireball}");
    let (most, spent, thrown, fireball) = volleys(true);
    println!(
        "places taken at most {most} of {}; bolts spent with nothing flying {spent} of 18; \
         the other team's grenade thrown {thrown}; the fireball {fireball}",
        nade::NADES
    );
    assert!(spent == 0 && thrown && fireball);
}

/// Three mages fire their staffs into the sky (or not, without `fire`),
/// and after the fifth shot of each, one of the other team throws a
/// grenade and a fourth mage its fireball: the most places taken, the
/// bolts spent with nothing flying, whether the grenade was thrown and
/// whether the fireball flies.
fn volleys(fire: bool) -> (usize, usize, bool, bool) {
    let (mut s, me, mates, foes) = room_of(MAGES, CYBORGS, 8);
    let mages = [me, mates[0], mates[1]];
    for &i in &mages {
        s.give(i, STAFF);
    }
    // One of the other team with a grenade to throw.
    let thrower = foes[0];
    s.fig[thrower].money = 1_000;
    s.input(
        thrower,
        Input::Buy {
            seq: 1,
            item: gear::NADE + nade::HE,
        },
    );
    play(&mut s);
    for (k, &i) in mages.iter().enumerate() {
        s.place_on(i, at(-95 + 10 * k as i32, 140), QUAY, 32_768);
    }
    s.place_on(mates[2], at(-65, 140), QUAY, 32_768);
    s.input(
        thrower,
        Input::Hand {
            seq: 2,
            slot: weapons::nade::SLOT + nade::HE,
        },
    );
    s.advance(s.t + 1_000);
    let mut seq = [10u16; SLOTS];
    let (mut spent, mut most) = (0, 0);
    let (mut thrown, mut fireball) = (true, true);
    // Each fires its magazine into the sky, a shot every 450 ms; after
    // the fifth, the other team's grenade, and the fourth mage's
    // fireball.
    for volley in 0..6 {
        for &i in mages.iter().filter(|_| fire) {
            let before = s.nades.iter().filter(|n| n.kind == BOLT).count();
            let t = s.t;
            let mag = s.fig[i].mag[0];
            s.input(i, shot_input(seq[i], t, 32_768, 8_000));
            seq[i] += 1;
            assert_eq!(s.fig[i].mag[0], mag - 1, "fired");
            if s.nades.iter().filter(|n| n.kind == BOLT).count() == before {
                spent += 1;
            }
        }
        most = most.max(s.nades.iter().filter(|n| n.kind != nade::FREE).count());
        if volley == 4 {
            let t = s.t;
            s.input(
                thrower,
                Input::Shot {
                    seq: 3,
                    t,
                    yaw: 0,
                    pitch: 0,
                    force: 200,
                },
            );
            thrown = s.fig[thrower].nades[usize::from(nade::HE)] == 0;
            let mage = mates[2];
            s.fig[mage].ability_ready = s.t;
            s.use_ability(mage);
            fireball = s.nades.iter().any(|n| n.kind == nade::FIREBALL);
            assert!(
                s.fig[mage].ability_ready > s.t,
                "the fireball's time is gone"
            );
        }
        s.advance(s.t + 460);
    }
    (most, spent, thrown, fireball)
}

// ---- the rail gun -----------------------------------------------------------

/// The rail gun through four in a line: the first three harmed and the
/// fourth not (`BODIES`); and through a wall a pistol does not go
/// through, what is left of its harm. The numbers are printed. (Green.)
#[test]
fn review_0102_the_rail_goes_through_three_in_a_line() {
    let (mut s, me, _, foes) = room_of(CYBORGS, MAGES, 8);
    s.give(me, RAIL);
    play(&mut s);
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    let p = s.fig[me].pos(s.t);
    for (k, &j) in foes.iter().enumerate() {
        s.place_on(j, (p.0 + (3 + k as i32) * M, p.1), QUAY, 49_152);
    }
    s.advance(s.t + 1_500);
    shoot_at(&mut s, me, foes[0], 2);
    let harm: Vec<u8> = foes.iter().map(|&j| FULL - s.fig[j].hp).collect();
    println!("the rail gun through four in a line: {harm:?}");
    // (Each is struck lower than the one before, where the harm may be
    // more: the line goes down from the eye.)
    assert!(harm[..3].iter().all(|&h| h > 0));
    assert_eq!(harm[3], 0);

    let (mut s, me, _, foes) = room_of(CYBORGS, MAGES, 4);
    s.give(me, RAIL);
    play(&mut s);
    let (x, y0, y1, z) = wall(&s);
    s.place_on(me, (x, y0 - 2 * M), z, 0);
    s.place_on(foes[0], (x, y1 + FIGURE + M), z, 32_768);
    s.advance(s.t + 1_500);
    shoot_at(&mut s, me, foes[0], 2);
    println!(
        "through a wall of {} cm that stops a pistol: {}",
        (y1 - y0) * 100 / M,
        FULL - s.fig[foes[0]].hp
    );
}

/// What each faction's shop sells, by slot, and how each long weapon
/// kills: shots to put out one at 100 without a vest, at the chest, and
/// how long that takes. Printed for the review's table. (Green.)
#[test]
fn review_0102_what_each_faction_has() {
    for f in 0..faction::COUNT {
        let mut row = std::format!("{:16}", faction_name(f));
        for slot in [Slot::Secondary, Slot::Primary] {
            let names: Vec<&str> = faction::arsenal(f)
                .iter()
                .filter(|&&w| weapons::get(w).slot == slot)
                .map(|&w| name(w))
                .collect();
            row.push_str(&std::format!(" | {}", names.join(", ")));
        }
        println!("{row}");
    }
    for w in 1..weapons::WEAPONS.len() as u8 {
        let x = weapons::get(w);
        if x.damage == 0 {
            continue;
        }
        let per = u32::from(x.damage) * u32::from(x.pellets);
        let shots = 100u32.div_ceil(per.max(1));
        println!(
            "{:20} {:5} $ {:4} per pull, {} pulls, {} ms",
            x.name,
            x.price,
            per,
            shots,
            (shots - 1) * u32::from(x.interval)
        );
    }
}

// ---- what the own weapons are worth --------------------------------------

/// How long one of faction `fac` takes to put out a foe of 100 standing
/// `d` before it, at its chest, with `weapon` (the knife for `KNIFE`),
/// firing as fast as the weapon fires: the pulls, and the time from the
/// first to the one that put it out. The foe with a vest, or without.
fn put_out_by(fac: u8, weapon: u8, d: i32, vest: bool) -> (u32, i64) {
    let (mut s, me, _, foes) = room_of(fac, if fac == CYBORGS { MAGES } else { CYBORGS }, 4);
    if weapon != weapons::KNIFE {
        s.give(me, weapon);
    }
    play(&mut s);
    let slot = match weapons::get(weapon).slot {
        Slot::Primary => 0,
        Slot::Secondary => 1,
        _ => 2,
    };
    s.input(me, Input::Hand { seq: 1, slot });
    let foe = foes[0];
    s.place_on(me, at(-95, 140), QUAY, 16_384);
    before(&mut s, me, foe, d, false);
    s.place_on(foes[1], at(-140, -100), 0, 0);
    s.advance(s.t + 1_500);
    assert_eq!(s.fig[me].weapon(), weapon);
    s.fig[foe].hp = 100;
    s.fig[foe].armour = if vest { 100 } else { 0 };
    let w = weapons::get(weapon);
    let first = s.t;
    for pull in 1..=30u32 {
        shoot_at(&mut s, me, foe, 1 + pull as u16);
        // What flies, flies.
        for _ in 0..10 {
            if !s.fig[foe].alive || weapons::flies(weapon).is_none() {
                break;
            }
            s.advance(s.t + 30);
        }
        if !s.fig[foe].alive {
            return (pull, s.fig[me].last_shot - first);
        }
        let next = s.fig[me].last_shot + i64::from(w.interval) + 1;
        s.advance(next.max(s.t + 1));
        if s.fig[me].mag[usize::from(slot.min(1))] == 0 && w.magazine > 0 {
            return (pull + 100, -1);
        }
    }
    (99, -1)
}

/// Fynd 1. The owner wants the factions to play nothing alike, and each
/// one's own weapon to be worth its money: the barbarians' axe puts out
/// one at 100 no slower than their knife, which costs nothing, and the
/// mages' staff no slower than the pistol each figure begins with. Each
/// is slower: the barbarian's knife cuts 60 every 450 ms and the axe 82
/// every 600; a bolt that meets the chest bursts half a metre from its
/// middle and takes 21 of its 48 (13 through a vest), so five bolts,
/// 1.8 s, and with a vest more than the magazine. The numbers of all
/// four, and of the weapons they stand in for, are printed.
#[test]
fn review_0102_each_faction_s_own_weapon_puts_out_one_faster_than_its_free_one() {
    let show = |fac: u8, w: u8, d: i32, vest: bool| {
        let (pulls, ms) = put_out_by(fac, w, d, vest);
        println!(
            "{:16} {:18} at {} m{}: {} pulls, {} ms",
            faction_name(fac),
            name(w),
            d / M,
            if vest { " with a vest" } else { "" },
            pulls,
            ms
        );
        (pulls, ms)
    };
    let knife = show(BARBARIANS, weapons::KNIFE, 3 * M / 2, false);
    let axe = show(BARBARIANS, AXE, 3 * M / 2, false);
    show(BARBARIANS, weapons::KNIFE, 3 * M / 2, true);
    show(BARBARIANS, AXE, 3 * M / 2, true);
    let pistol = show(MAGES, weapons::PISTOL, 8 * M, false);
    let staff = show(MAGES, STAFF, 8 * M, false);
    show(MAGES, STAFF, 8 * M, true);
    show(MAGES, weapons::AUTO_RIFLE, 8 * M, false);
    show(INFILTRATORS, SILENCED, 8 * M, false);
    show(CYBORGS, weapons::PISTOL, 8 * M, false);
    show(CYBORGS, RAIL, 8 * M, false);
    show(CYBORGS, RAIL, 8 * M, true);
    show(INFILTRATORS, weapons::SNIPER, 8 * M, false);
    assert!(
        axe.1 >= 0 && axe.1 <= knife.1 && staff.1 >= 0 && staff.1 <= pistol.1,
        "the axe {axe:?} against the knife {knife:?}; the staff {staff:?} against the pistol {pistol:?}"
    );
}

// ---- the engine without ticks ------------------------------------------------

/// The engine without ticks in a room of bots, mages with staffs against
/// cyborgs with rail guns, for twelve seconds of play: [`State::advance`]
/// and [`State::advance_by_ticks`] give the same room every 50 ms, and
/// bolts fly and burst. (Green.)
#[test]
fn review_0102_the_engine_is_the_definition_with_staffs_and_rails() {
    let mut s = State::new();
    s.open(25);
    let me = s.join_with(b"Prov", Some(setup(true))).unwrap();
    let team = s.fig[me].team;
    s.faction[usize::from(team)] = MAGES;
    s.faction[usize::from(1 - team)] = CYBORGS;
    s.advance(FREEZE + 200);
    assert_eq!(s.phase, Phase::Play);
    for i in 0..SLOTS {
        if s.fig[i].present && s.fig[i].alive && i != me {
            let w = if s.fig[i].team == team { STAFF } else { RAIL };
            s.give(i, w);
        }
    }
    let mut slow = s.clone();
    let mut fast = s;
    let mut t = slow.t;
    let (mut bolts, mut rails, mut most) = (0, 0, 0);
    let mut seen = slow.hap_seq;
    for _ in 0..240 {
        t += 50;
        slow.advance_by_ticks(t);
        fast.advance(t);
        assert_eq!(slow, fast, "at {t}");
        most = most.max(slow.nades.iter().filter(|n| n.kind != nade::FREE).count());
        for h in haps_since(&slow, &mut seen) {
            if h.kind == hap::BANG && h.b == BOLT {
                bolts += 1;
            }
            if h.kind == hap::SHOT && h.c == RAIL {
                rails += 1;
            }
        }
    }
    println!("bolts burst {bolts}, rail shots {rails}, places taken at most {most}");
    assert!(bolts > 0 && rails > 0);
}
