//! The fifth round of the rules held against themselves: the four new
//! weapons, the knives of other makes, weapons on the ground, and the
//! health grenades took.

use crate::drops::{self, Drop, DROPS};
use crate::weapons::{blade, gear, Slot};
use crate::*;

/// A room with one person in it, bots filling the teams, the round on and
/// the buying time not over; everyone but the person and one bot of the
/// other team out of the way, and the person in its yard.
fn room() -> (State, usize, usize) {
    let mut s = State::new();
    s.open(5);
    let me = s.join_with(b"Prov", Some(Setup::on(0))).unwrap();
    s.advance(FREEZE + 1);
    assert_eq!(s.phase, Phase::Play);
    s.without_factions();
    let foe = (0..SLOTS)
        .find(|&j| s.fig[j].team != s.fig[me].team)
        .unwrap();
    for j in 0..SLOTS {
        s.fig[j].trigger = false;
        if j != me && j != foe {
            s.fig[j].alive = false;
        }
    }
    s.fig[foe].bot = false;
    // What the bots let fall when they bought.
    s.drops = [Drop::NONE; DROPS];
    assert!(s.may_buy(me));
    (s, me, foe)
}

fn input(s: &mut State, i: usize, f: impl FnOnce(u16) -> Input) {
    let seq = s.fig[i].ack.wrapping_add(1);
    s.input(i, f(seq));
}

fn lying(s: &State) -> Vec<Drop> {
    s.drops.iter().copied().filter(|d| d.lies()).collect()
}

/// The four new weapons: where each is carried, what it costs, and the
/// two with a scope stray as little as their scope says only with it up.
#[test]
fn the_new_weapons_are_bought_and_carried() {
    let table = [
        (weapons::REVOLVER, "Revolver", Slot::Secondary, 600),
        (weapons::AUTO_RIFLE, "Automatkarbin", Slot::Primary, 3100),
        (weapons::LMG, "Lätt kulspruta", Slot::Primary, 5200),
        (weapons::HUNTER, "Jaktgevär", Slot::Primary, 1700),
    ];
    for (id, name, slot, price) in table {
        let w = weapons::get(id);
        assert_eq!((w.name, w.slot, w.price), (name, slot, price));
        let (mut s, me, _) = room();
        s.fig[me].money = 16_000;
        input(&mut s, me, |seq| Input::Buy { seq, item: id });
        let f = &s.fig[me];
        let carried = if slot == Slot::Primary {
            f.primary
        } else {
            f.secondary
        };
        assert_eq!(carried, id, "{name}");
        assert_eq!(f.money, 16_000 - price, "{name}");
        assert_eq!(f.mag[drops::slot_of(id)], w.magazine, "{name}");
    }
    // A grenade is told as one past every weapon.
    assert_eq!(
        usize::from(weapons::nade::AS_WEAPON),
        weapons::WEAPONS.len()
    );
    // Only the two rifles with a scope have one.
    for id in 0..weapons::WEAPONS.len() as u8 {
        assert_eq!(
            weapons::scoped(id),
            id == weapons::SNIPER || id == weapons::HUNTER
        );
    }
    let hunter = weapons::get(weapons::HUNTER);
    assert_eq!(
        weapons::spread(weapons::HUNTER, true, 0, 0, false, false),
        i32::from(hunter.scope)
    );
    assert_eq!(
        weapons::spread(weapons::HUNTER, false, 0, 0, false, false),
        i32::from(hunter.spread)
    );
    // The hunting rifle raises its scope, and goes slower with it up.
    let (mut s, me, _) = room();
    s.fig[me].money = 16_000;
    input(&mut s, me, |seq| Input::Buy {
        seq,
        item: weapons::HUNTER,
    });
    input(&mut s, me, |seq| Input::Scope { seq, on: true });
    assert!(s.fig[me].scoped);
    assert!(s.fig[me].speed() < hunter.speed);
    // The light machine gun holds a hundred rounds.
    assert_eq!(weapons::get(weapons::LMG).magazine, 100);
}

/// A knife of another make costs what its make costs and is kept,
/// whatever happens: put out, in the next round and in the next match
/// (the owner: the knives went after a round).
#[test]
fn a_knife_of_another_make_is_kept() {
    let (mut s, me, _) = room();
    s.fig[me].money = 2_000;
    for k in 1..blade::KINDS as u8 {
        input(&mut s, me, |seq| Input::Buy {
            seq,
            item: gear::BLADE + k,
        });
        assert_eq!(s.fig[me].blade, k);
    }
    let all: u16 = blade::PRICE.iter().sum();
    assert_eq!(all, 100 + 250 + 400 + 150 + 200 + 300 + 350);
    assert_eq!(s.fig[me].money, 2_000 - all);
    // The same again costs nothing and does nothing; nor does the one
    // every figure has, nor one past the last.
    let last = blade::KINDS as u8 - 1;
    assert_eq!(gear::BLADE + last, gear::LAST_BLADE);
    assert_eq!(s.price(me, gear::LAST_BLADE), None);
    assert_eq!(s.price(me, gear::BLADE), None);
    assert_eq!(s.price(me, gear::LAST_BLADE + 1), None);
    // Put out, it still has it, to the end of the round.
    let p = s.fig[me].pos(s.t);
    s.put_out(me, me, weapons::KNIFE, 0);
    assert_eq!(s.fig[me].blade, last);
    let _ = p;
    let mut now = s.t;
    while s.round == 1 {
        now += 1_000;
        s.advance(now);
    }
    assert_eq!(s.fig[me].blade, last, "in the next round");
    let matches = s.matches;
    while s.matches == matches {
        now += 1_000;
        s.advance(now);
    }
    assert_eq!(s.fig[me].blade, last, "in the next match");
}

/// A knife is not bought where nothing is: out of the yard, or after the
/// buying time.
#[test]
fn a_knife_is_bought_only_where_weapons_are() {
    let (mut s, me, _) = room();
    s.fig[me].money = 1_000;
    s.advance(s.round_t0 + BUY_TIME + 1);
    input(&mut s, me, |seq| Input::Buy {
        seq,
        item: gear::BLADE + 1,
    });
    assert_eq!((s.fig[me].blade, s.fig[me].money), (0, 1_000));
}

/// A figure put out lets fall its long weapon with its rounds, or its
/// pistol when it has no long one; another takes it up where it lies,
/// into an empty slot or for what it has there.
#[test]
fn a_weapon_falls_from_who_is_put_out_and_is_taken_up() {
    let (mut s, me, foe) = room();
    s.fig[foe].primary = weapons::RIFLE;
    s.fig[foe].mag[0] = 17;
    s.fig[foe].spare[0] = 40;
    s.fig[foe].hand = 0;
    let at = s.fig[foe].body(s.t);
    s.put_out(foe, me, weapons::PISTOL, 0);
    let d = lying(&s);
    assert_eq!(d.len(), 1);
    assert_eq!(
        (d[0].weapon, d[0].mag, d[0].spare),
        (weapons::RIFLE, 17, 40)
    );
    assert_eq!((d[0].p.0, d[0].p.1), at.p);
    assert_eq!(d[0].by, foe as u8);
    let f = s.fig[foe];
    assert_eq!(f.primary, weapons::NONE);
    assert_ne!(f.hand, 0, "nothing in hand that is not carried");

    // Too far off, nothing is taken.
    let id = d[0].id;
    s.place(me, (at.p.0 + 3 * geo::M, at.p.1), 0);
    input(&mut s, me, |seq| Input::Pick { seq, id });
    assert_eq!(s.fig[me].primary, weapons::NONE);
    assert_eq!(s.drop_for(me), None);
    // Where it lies, it is the page's to ask for, and taken.
    s.place(me, at.p, 0);
    assert_eq!(s.drop_for(me), Some(id));
    let hand = s.fig[me].hand;
    input(&mut s, me, |seq| Input::Pick { seq, id });
    let f = s.fig[me];
    assert_eq!((f.primary, f.mag[0], f.spare[0]), (weapons::RIFLE, 17, 40));
    assert_eq!(f.hand, hand, "taken into an empty slot, it stays carried");
    assert!(lying(&s).is_empty());

    // With a pistol of its own, it gives that for another.
    let (mut s, me, foe) = room();
    s.fig[foe].secondary = weapons::REVOLVER;
    s.fig[foe].mag[1] = 5;
    let at = s.fig[foe].body(s.t).p;
    s.put_out(foe, me, weapons::PISTOL, 0);
    let id = lying(&s)[0].id;
    assert_eq!(lying(&s)[0].weapon, weapons::REVOLVER);
    s.place(me, at, 0);
    assert_eq!(s.drop_for(me), None, "a page does not take it by itself");
    input(&mut s, me, |seq| Input::Pick { seq, id });
    let f = s.fig[me];
    assert_eq!((f.secondary, f.mag[1], f.hand), (weapons::REVOLVER, 5, 1));
    let d = lying(&s);
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].weapon, d[0].by), (weapons::PISTOL, me as u8));
    assert_ne!(d[0].id, id, "what lies there now is another");
    assert_eq!((d[0].p.0, d[0].p.1), at);
}

/// A player drops what is in hand before the figure, and takes the
/// other weapon in hand; with nothing, the knife. Not the knife.
#[test]
fn a_player_drops_what_is_in_hand() {
    let (mut s, me, _) = room();
    s.fig[me].money = 16_000;
    input(&mut s, me, |seq| Input::Buy {
        seq,
        item: weapons::AUTO_RIFLE,
    });
    assert_eq!(s.fig[me].hand, 0);
    let b = s.fig[me].body(s.t);
    input(&mut s, me, |seq| Input::Drop { seq });
    let f = s.fig[me];
    assert_eq!((f.primary, f.hand), (weapons::NONE, 1));
    let d = lying(&s);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].weapon, weapons::AUTO_RIFLE);
    let (dx, dy) = (i64::from(d[0].p.0 - b.p.0), i64::from(d[0].p.1 - b.p.1));
    let apart = geo::isqrt(dx * dx + dy * dy);
    assert!(apart > i64::from(geo::M) / 2, "before the figure: {apart}");
    input(&mut s, me, |seq| Input::Drop { seq });
    assert_eq!((s.fig[me].secondary, s.fig[me].hand), (weapons::NONE, 2));
    input(&mut s, me, |seq| Input::Drop { seq });
    assert_eq!(lying(&s).len(), 2, "the knife is kept");
    // A new round: nothing of the last lies (what the bots let fall
    // when they bought may), and a figure that stood the round through
    // has what it had, as in the game Arena follows: no pistol.
    let mut now = s.t;
    while s.round == 1 {
        now += 1_000;
        s.advance(now);
    }
    assert!(lying(&s)
        .iter()
        .all(|d| d.by != me as u8 && d.t >= s.round_t0));
    assert_eq!((s.fig[me].secondary, s.fig[me].hand), (weapons::NONE, 2));
}

/// A weapon bought over another lets that one fall, as the game Arena
/// follows does; and no more than [`DROPS`] lie at once, the one that
/// has lain longest giving way.
#[test]
fn a_weapon_bought_over_another_falls_and_the_ground_holds_so_many() {
    let (mut s, me, _) = room();
    s.fig[me].money = 16_000;
    input(&mut s, me, |seq| Input::Buy {
        seq,
        item: weapons::HEAVY_PISTOL,
    });
    let d = lying(&s);
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].weapon, weapons::PISTOL);
    // (Fifty ms apart: a figure takes no more courses in a moment than a
    // hand makes, `HIST` in `LAG`, and the ground holds more than that.)
    for k in 0..DROPS + 3 {
        s.advance(s.t + 50);
        s.fig[me].primary = weapons::SMG;
        s.fig[me].hand = 0;
        input(&mut s, me, |seq| Input::Drop { seq });
        assert_eq!(lying(&s).len(), (k + 2).min(DROPS));
    }
    assert!(lying(&s).iter().all(|d| d.weapon == weapons::SMG));
}

/// The health a figure's grenade takes from the other team is counted
/// as grenade damage, and as damage; a bullet's is not grenade damage,
/// nor is what the grenade takes from its own team.
#[test]
fn what_a_grenade_takes_is_counted_apart() {
    let (mut s, me, foe) = room();
    let mate = (0..SLOTS)
        .find(|&j| j != me && s.fig[j].team == s.fig[me].team)
        .unwrap();
    s.dealt_by_nade(me, foe, 40);
    s.dealt_by_nade(me, mate, 30);
    s.dealt_by_nade(me, me, 20);
    s.dealt(me, foe, 25);
    let f = s.fig[me];
    assert_eq!((f.nade_round, f.nade_match), (40, 40));
    assert_eq!((f.dmg_round, f.dmg_match), (65, 65));
    let mut now = s.t;
    while s.round == 1 {
        now += 1_000;
        s.advance(now);
    }
    let f = s.fig[me];
    assert_eq!((f.nade_round, f.nade_match), (0, 40));
}

/// What is new on the wire reads back as it was written: the weapons on
/// the ground, a figure's grenade damage and the make of its knife, and
/// the two new inputs.
#[test]
fn what_is_new_on_the_wire_reads_back() {
    let (mut s, me, foe) = room();
    s.fig[me].nade_match = 321;
    s.fig[me].blade = 2;
    s.fig[foe].primary = weapons::LMG;
    s.put_out(foe, me, weapons::PISTOL, 0);
    s.drops[5] = Drop {
        id: 999,
        weapon: weapons::HUNTER,
        mag: 3,
        spare: 4,
        by: 7,
        t: s.t,
        p: (-1_234_567, 7_654_321, 64_000),
    };
    let mut out = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&s, me as u8, &mut out);
    assert!(n > 0);
    let w = wire::read_view(&out[..n]).unwrap();
    let mine = w.me().unwrap();
    assert_eq!((mine.nade_match, mine.blade), (321, 2));
    assert_eq!(w.n_drops, 2);
    type Seen = (u16, u8, u8, (i32, i32, i32));
    let seen: Vec<Seen> = w.drops[..w.n_drops]
        .iter()
        .map(|d| (d.id, d.weapon, d.by, d.p))
        .collect();
    let want: Vec<Seen> = lying(&s)
        .iter()
        .map(|d| (d.id, d.weapon, d.by, d.p))
        .collect();
    assert_eq!(seen, want);
    // The inputs.
    let asked = [Input::Drop { seq: 4 }, Input::Pick { seq: 5, id: 999 }];
    let mut q = [0u8; wire::MAX_ASK];
    let n = wire::write_ask((1, 2), &asked, &mut q);
    let mut got = Vec::new();
    assert!(wire::read_ask(&q[..n], |i| got.push(i)));
    assert_eq!(&got[..2], &asked);
}
