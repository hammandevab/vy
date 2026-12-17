//! One moment of a game, as the bytes a room answers with: what the
//! conformance cases of the page give it as its server's answers
//! (`conformance/cases.toml`, the `arena` cases).
//!
//!   cargo run -p arena-rules --example moment -- <seed> <ms into the room> [map:<k>] [buy] [zones] [nades] [smoke] [scope] [heavy] [weapon:<id>] [blade:<k>] [ground] [out] [cloud:<x>,<y>]… [fire:<x>,<y>]… [shot:<x>,<y>,<z>]… [holes:<n>] [helmets] [hp:<n>] [at:<x>,<y>,<yaw>]
//!
//! prints the answer to a player's `join` and to its `sync`, in
//! hexadecimal, and what the moment holds. The room is one player, who
//! stands still at the start, and bots, on the map the seed opens it on
//! or with `map:<k>` on that one (of the zone game, then, where only that
//! is played on it). With `buy` the player buys a rifle
//! and a vest with a helmet first; with `zones` the room plays the zone
//! game; with `nades` the player buys one grenade of each kind; with
//! `smoke` the player buys a smoke grenade and throws it straight ahead
//! as the round begins, or with `smoke:<yaw>` that way (65 536 to a
//! turn). With `at:<x>,<y>,<yaw>` the player has been stood at that
//! place (in tenths of a metre) facing that way, at the moment itself,
//! and with `at:<x>,<y>,<yaw>,<z>` on the floor that far up (a floor of a
//! house, the lookout of the tower); and stands, whatever befell it. On
//! a map of the game where the last one standing wins (`map:2`, Staden) the
//! room plays that game.
//! With `scope` the player has the long rifle, with its scope up; with
//! `heavy` the heavy pistol in hand. With `out` the player has been put
//! out at the moment, and the eye follows the team.
//! With `cloud:<x>,<y>` a cloud of smoke stands at that place at the
//! moment, full grown, as if a grenade had gone off on the ground there
//! two seconds before; as many of them as a room holds. With
//! `fire:<x>,<y>` napalm burns there, full grown, a second and a half on.
//! With `shot:<x>,<y>,<z>` a bot of the other team has just fired a shot
//! that ended at that point (in tenths of a metre, z up) and hit nobody:
//! the page draws where it took. With `holes:<n>` as many such shots
//! have just ended where the player looks, spread a little about it and
//! below it. With `helmets` everyone wears a vest and a helmet. With
//! `hp:<n>` the player has that much health left.
//! With `feed` five figures have been put out in the last three seconds,
//! in every way the feed shows: in the head through a wall with help,
//! two with one shot by the player with help by blinding, through smoke
//! from a rifle with a scope without it up by one who was blinded, and
//! by a grenade with the player's help.
//! On Staden (`map:2`), with `ride` the player rides the bike that
//! stood nearest it, and with `riders` each of a crowd (`crowd`) rides
//! one, where it stands (Arena 19).
//! With `sprint` the player sprints the way it faces for the 400 ms up
//! to the moment, which comes that much later; with `breath:<n>` its
//! breath is that much when it begins (Arena 20).
//! With `built` every barricade of the map is built, and with `worn`
//! everything that breaks is half worn down; with `building` the player
//! has been building the barricade where it stands for 1.5 s (Arena 22).
//! With `faction:<a>,<b>` the player's team is of faction `a` and the
//! other of `b`; with `shadow` the first of the player's team (`crowd`)
//! is in its shadow, with `cry` those of the team near the player are
//! tougher for a war cry, with `scan` the other team is shown through
//! walls, with `fireball` the player has thrown its fireball 200 ms
//! before, and with `gas:<x>,<y>` a cloud of the other team's gas
//! stands there (Arena 23).
//! With `mine:<x>,<y>` an armed mine of the player's team lies there, up
//! to three, and with `mines` the player holds three mines; with
//! `roll:<x>,<y>,<way>` a bike left by the player at a bike's full speed
//! rolls from there the way `way` says, in 256ths of a turn (Arena 24).
//! With `fire` the player fires what it holds once, the way it faces,
//! 150 ms before the moment, which comes that much later (Arena 25: a
//! staff's bolt in the air).
//! On Gården (`map:3`) the room plays the game of the flag (Arena 26):
//! with `carry` the player carries the flag; with `theycarry:<x>,<y>,<yaw>`
//! the other player stands there facing that way, carrying it; with
//! `flagat:<x>,<y>` it lies there, fallen two seconds before; and with
//! `back` the player was put out a second before the moment, and comes
//! back two seconds after it.
//! With `c4` the player holds explosive, and with `c4at:<x>,<y>` explosive
//! set by the player lies there, two seconds from going off (Arena 27).
//! On Virveln (`map:8`) the room races (Arena 32): with `seat:<n>` the
//! player asks for a rider's seat (1) or a passenger's (2); `at:` stands
//! the player's bike there; with `still` every bike stands where it is;
//! with `pack:<x>,<y>,<yaw>` the other five bikes stand in a pack about
//! that place facing that way; with `lap:<n>`, `item:<k>`, `boosts:<n>`
//! and `money:<n>` the player's bike has ridden so many laps, carries
//! that item, so many boosts and so much money; with `boost` it rides a
//! boost begun 300 ms before; with `oil:<x>,<y>` oil lies there; and with
//! `drone:<x>,<y>,<yaw>` a drone flies there that way.

use arena_rules::weapons::gear;
use arena_rules::{
    hap, maps, mode, nade, out, weapons, wire, Hap, Input, Phase, Setup, State, FREEZE, HAPS,
    NOBODY, SLOTS,
};

/// What the words of a moment of a race say (Arena 32): the player's
/// bike, the others about it, and what lies on the track.
fn race_moment(room: &mut State, slot: usize, args: &[String]) {
    use arena_rules::race;
    let now = room.t;
    let k = race::bike_of(slot);
    let word = |w: &str| args.iter().find_map(|a| a.strip_prefix(w));
    let nums = |w: &str| -> Vec<i32> {
        word(w).map_or(Vec::new(), |v| {
            v.split(',').filter_map(|n| n.parse().ok()).collect()
        })
    };
    if let [n] = nums("lap:")[..] {
        room.race.lap[k] = n as u8;
    }
    if let [n] = nums("item:")[..] {
        room.race.item[k] = n as u8;
    }
    if let [n] = nums("boosts:")[..] {
        room.race.boosts[k] = n as u8;
    }
    if let [n] = nums("money:")[..] {
        room.fig[2 * k + 1].money = n as u16;
    }
    if args.iter().any(|a| a == "boost") {
        room.race.boost[k] = (now - 300, now - 300 + race::BOOST_MS);
    }
    // (A last number, for the pack, the oil and the drone, is the height
    // of the floor under them in tenths of a metre, as `at:`'s: Lavinen's
    // crest, Arena 33.)
    let up = |n: &[i32], k: usize| n.get(k).map_or(64_000, |z| (z * 6_400).max(64_000));
    let pack = nums("pack:");
    if let [x, y, yaw, ..] = pack[..] {
        // In two rows of three, the first two metres apart across.
        for (n, o) in (0..race::BIKES).filter(|&o| o != k).enumerate() {
            let (row, col) = (n / 3, n % 3);
            let f = arena_rules::trig::flat(yaw as u16);
            let (fx, fy) = (i64::from(f.0), i64::from(f.1));
            let one = i64::from(arena_rules::trig::ONE);
            let ahead = -(row as i64) * 4 * 64_000;
            let side = (col as i64 - 1) * 2 * 64_000 + row as i64 * 64_000;
            let p = (
                x * 6_400 + ((fx * ahead + fy * side) / one) as i32,
                y * 6_400 + ((fy * ahead - fx * side) / one) as i32,
            );
            for i in [2 * o, 2 * o + 1] {
                room.fig[i].alive = true;
                room.fig[i].hp = 100;
                room.fig[i].yaw = yaw as u16;
            }
            room.place_on(2 * o, p, up(&pack, 3), yaw as u16);
        }
    }
    if args.iter().any(|a| a == "still") {
        for i in (0..SLOTS).step_by(2) {
            if room.fig[i].present && room.fig[i].alive {
                room.fig[i].moving = false;
                let p = room.fig[i].pos(now);
                let (z, yaw) = (room.fig[i].b.z, room.fig[i].yaw);
                room.place_on(i, p, z + 64_000 / 4, yaw);
            }
        }
    }
    let oil = nums("oil:");
    if let [x, y, ..] = oil[..] {
        let p = room.ground().stand((x * 6_400, y * 6_400), up(&oil, 2));
        room.race.oil[0] = race::Oil {
            p: (p.p.0, p.p.1, p.z),
            t: now - 2_000,
            until: now + race::OIL_MS,
            by: ((k + 1) % race::BIKES) as u8,
        };
    }
    let drone = nums("drone:");
    if let [x, y, yaw, ..] = drone[..] {
        let f = arena_rules::trig::flat(yaw as u16);
        let one = arena_rules::trig::ONE;
        let p = room.ground().stand((x * 6_400, y * 6_400), up(&drone, 3));
        room.nades[0] = nade::Nade {
            kind: nade::DRONE,
            by: (2 * ((k + 1) % race::BIKES) + 1) as u8,
            team: ((k + 1) % race::BIKES) as u8,
            id: 1,
            p: (p.p.0, p.p.1, p.z + race::DRONE_UP),
            v: (
                f.0 * race::DRONE_SPEED / one,
                f.1 * race::DRONE_SPEED / one,
                0,
            ),
            step_at: now + nade::BEAT,
            fuse: now + 3_000,
        };
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: u64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (seed, at) = (number(0, 1), number(1, 20_000) as i64);
    let has = |word: &str| args.iter().skip(2).any(|a| a == word);
    let mut room = State::new();
    room.open(seed);
    let map = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("map:").and_then(|k| k.parse::<u8>().ok()));
    let setup = match map {
        Some(k) => Some(Setup {
            mode: if maps::get(k).plays(mode::LAST) {
                mode::LAST
            } else if maps::get(k).plays(mode::RACE) {
                mode::RACE
            } else if maps::get(k).plays(mode::FLAG) {
                mode::FLAG
            } else if has("zones") || !maps::get(k).plays(mode::OUT) {
                mode::ZONES
            } else {
                mode::OUT
            },
            map: k,
            ..Setup::DEFAULT
        }),
        None => has("zones").then_some(Setup {
            mode: mode::ZONES,
            ..Setup::DEFAULT
        }),
    };
    let seat = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("seat:").and_then(|k| k.parse::<u8>().ok()))
        .unwrap_or(0);
    let slot = room
        .join_seat("Mes 80".as_bytes(), setup, false, seat)
        .expect("a place");
    let mut seq = 0;
    let mut buy = |room: &mut State, item: u8| {
        seq += 1;
        room.input(slot, Input::Buy { seq, item });
    };
    // A weapon as one bought, whatever the faction's shop sells (Arena
    // 25), paid for.
    let bought = |room: &mut State, id: u8| {
        room.fig[slot].money -= weapons::get(id).price;
        room.give(slot, id);
    };
    if has("buy") {
        room.fig[slot].money = 4_000;
        bought(&mut room, weapons::RIFLE);
        buy(&mut room, gear::VEST_HELMET);
    }
    if has("nades") {
        room.fig[slot].money += 800;
        for k in 0..nade::KINDS as u8 {
            buy(&mut room, gear::NADE + k);
        }
    }
    if has("scope") {
        room.fig[slot].money += 5_000;
        bought(&mut room, weapons::SNIPER);
    }
    if has("heavy") {
        room.fig[slot].money += 700;
        bought(&mut room, weapons::HEAVY_PISTOL);
    }
    // A weapon of the rules by number in hand, as one bought, whatever
    // the faction's shop sells (Arena 25).
    let weapon = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("weapon:").and_then(|k| k.parse::<u8>().ok()));
    if let Some(id) = weapon {
        room.give(slot, id);
    }
    // A knife of another make, in hand.
    let blade = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("blade:").and_then(|k| k.parse::<u8>().ok()));
    if let Some(k) = blade {
        room.fig[slot].money += 400;
        buy(&mut room, gear::BLADE + k);
        room.input(slot, Input::Hand { seq: 90, slot: 2 });
    }
    let smoke = args.iter().skip(2).find_map(|a| {
        a.strip_prefix("smoke")
            .map(|y| y.trim_start_matches(':').parse::<u16>().ok())
    });
    if let Some(to) = smoke {
        room.fig[slot].money += 300;
        buy(&mut room, gear::NADE + nade::SMOKE);
        room.input(
            slot,
            Input::Hand {
                seq: 100,
                slot: nade::SLOT + nade::SMOKE,
            },
        );
        room.advance(FREEZE + 400);
        let (t, yaw) = (room.t, to.unwrap_or(room.fig[slot].yaw));
        room.input(
            slot,
            Input::Shot {
                seq: 101,
                t,
                yaw,
                pitch: 1_200,
                force: nade::BOT_FORCE,
            },
        );
    }
    room.advance(at);
    if let Some(place) = args.iter().skip(2).find_map(|a| a.strip_prefix("at:")) {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        // A fourth number: the height, in tenths of a metre, of the floor
        // it stands on. One stood somewhere stands, whatever befell it.
        let (x, y, yaw, z) = match n[..] {
            [x, y, yaw] => (x, y, yaw, 0),
            [x, y, yaw, z] => (x, y, yaw, z),
            _ => (0, 0, 0, 0),
        };
        if n.len() >= 3 {
            // (A passenger's bike: its rider is stood there, Arena 32.)
            let who = if room.race() { slot & !1 } else { slot };
            room.fig[who].alive = true;
            room.fig[who].hp = 100;
            room.fig[slot].alive = true;
            room.fig[slot].hp = 100;
            room.place_on(who, (x * 6_400, y * 6_400), z * 6_400, yaw as u16);
            room.fig[slot].yaw = yaw as u16;
        }
    }
    if room.race() {
        race_moment(&mut room, slot, &args[2..]);
    }
    // Three others close about the player, alive and going about their
    // way: what a crowd costs the page (Arena 9).
    if has("crowd") {
        let b = room.fig[slot].body(room.t);
        let m = arena_rules::geo::M;
        let near = [(m, 2 * m), (-3 * m / 2, m), (m / 2, -m)];
        let mut k = 0;
        let team = room.fig[slot].team;
        for j in 0..arena_rules::SLOTS {
            if j == slot {
                continue;
            }
            if room.fig[j].team != team {
                // The other team holds still and its fire.
                room.fig[j].mind.think_at = i64::MAX;
                room.fig[j].trigger = false;
                continue;
            }
            if k == near.len() {
                continue;
            }
            room.fig[j].alive = true;
            room.fig[j].hp = 100;
            room.place_on(j, (b.p.0 + near[k].0, b.p.1 + near[k].1), b.z, 0);
            k += 1;
        }
        room.advance(room.t + 400);
        // The player looks at the first of them.
        let (me, them) = (room.fig[slot].pos(room.t), {
            let j = (0..arena_rules::SLOTS)
                .find(|&j| j != slot && room.fig[j].team == team)
                .unwrap_or(slot);
            room.fig[j].pos(room.t)
        });
        room.fig[slot].yaw = arena_rules::trig::yaw_of(
            i64::from(them.0) - i64::from(me.0),
            i64::from(them.1) - i64::from(me.1),
        );
    }
    // Bikes: the nearest ones are brought to the feet of those who are to
    // ride them, the way they face, and taken.
    let mount = |room: &mut State, j: usize| {
        let b = room.fig[j].body(room.t);
        let near = (0..arena_rules::drops::DROPS)
            .filter(|&k| room.drops[k].lies() && room.drops[k].weapon == gear::BIKE)
            .min_by_key(|&k| {
                let d = &room.drops[k];
                let (dx, dy) = (i64::from(d.p.0 - b.p.0), i64::from(d.p.1 - b.p.1));
                dx * dx + dy * dy
            });
        if let Some(k) = near {
            room.drops[k].p = (b.p.0, b.p.1, b.z);
            room.drops[k].mag = (room.fig[j].yaw >> 8) as u8;
            let id = room.drops[k].id;
            room.pick(j, id);
        }
    };
    if has("ride") {
        mount(&mut room, slot);
    }
    if has("riders") {
        let team = room.fig[slot].team;
        for j in 0..arena_rules::SLOTS {
            // (A bot rides no bike of its own will: these hold still on
            // theirs, or they would take a weapon in hand and get off;
            // and they stand, or they would run into each other, and one
            // run into would get off, Arena 24.)
            if j != slot && room.fig[j].team == team && room.fig[j].alive {
                room.fig[j].moving = false;
                mount(&mut room, j);
                room.fig[j].mind.think_at = i64::MAX;
            }
        }
        room.advance(room.t + 300);
    }
    // A sprint the way the player faces, ending at the moment.
    if has("sprint") {
        if let Some(n) = args.iter().skip(2).find_map(|a| a.strip_prefix("breath:")) {
            let n: i16 = n.parse().unwrap_or(arena_rules::motion::STAMINA as i16);
            room.fig[slot].motion.stamina = n;
            room.fig[slot].motion.since = room.t;
        }
        let dir = (room.fig[slot].yaw >> 8) as u8;
        let t = room.t;
        let go = Input::Move {
            seq: 210,
            t,
            dir,
            moving: true,
            walking: false,
            duck: false,
            jump: false,
            sprint: true,
            slide: false,
        };
        room.input(slot, go);
        room.advance(t + 400);
    }
    // Every barricade built, and with `worn` everything that breaks
    // half worn down (Arena 22).
    if has("built") {
        room.gone = 0;
    }
    if has("worn") {
        let map = room.the_map();
        for (b, k) in map.break_ids() {
            let most = arena_rules::maps::look::breaks(map.solids[k].look).unwrap_or(0);
            room.wear[b] = most / 2;
        }
    }
    if has("scope") {
        room.input(slot, Input::Scope { seq: 200, on: true });
    }
    if has("out") {
        room.fig[slot].alive = false;
        room.fig[slot].hp = 0;
    }
    // The four new weapons on the ground before the player, two to four
    // metres off and a metre and a half apart; nothing else lies there.
    if has("ground") {
        let b = room.fig[slot].body(room.t);
        let (ahead, side) = (
            arena_rules::trig::flat(room.fig[slot].yaw),
            arena_rules::trig::flat(room.fig[slot].yaw.wrapping_add(16_384)),
        );
        let one = i64::from(arena_rules::trig::ONE);
        let at = |a: i64, s: i64| {
            (
                b.p.0 + ((i64::from(ahead.0) * a + i64::from(side.0) * s) / one) as i32,
                b.p.1 + ((i64::from(ahead.1) * a + i64::from(side.1) * s) / one) as i32,
            )
        };
        room.drops = [arena_rules::drops::Drop::NONE; arena_rules::drops::DROPS];
        let m = i64::from(arena_rules::geo::M);
        let lie = [
            (weapons::AUTO_RIFLE, 2 * m, -m),
            (weapons::LMG, 3 * m, m / 2),
            (weapons::HUNTER, 4 * m, -m),
            (weapons::REVOLVER, 2 * m, 0),
        ];
        for (k, (id, a, s)) in lie.into_iter().enumerate() {
            let p = at(a, s);
            let z = room.ground().stand(p, b.z).z;
            room.drops[k] = arena_rules::drops::Drop {
                id: 300 + k as u16,
                weapon: id,
                mag: weapons::get(id).magazine,
                spare: 0,
                by: 9,
                t: room.t,
                p: (p.0, p.1, z),
            };
        }
    }
    let stood = args
        .iter()
        .skip(2)
        .filter_map(|a| a.strip_prefix("cloud:"))
        .take(nade::CLOUDS);
    for (k, place) in stood.enumerate() {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y] = n[..] {
            room.clouds[k] = nade::Cloud {
                p: (x * 6_400, y * 6_400, nade::CLOUD_UP),
                t0: room.t - 2_000,
                until: room.t - 2_000 + nade::CLOUD_MS,
                ..nade::Cloud::NONE
            };
        }
    }
    // Fires of napalm: full grown, a second and a half burning, thrown by
    // a bot of the other team.
    let burning = args
        .iter()
        .skip(2)
        .filter_map(|a| a.strip_prefix("fire:"))
        .take(nade::FIRES);
    for (k, place) in burning.enumerate() {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y] = n[..] {
            let team = room.fig[slot].team;
            let by = (0..SLOTS)
                .find(|&j| j != slot && room.fig[j].present && room.fig[j].team != team)
                .unwrap_or(slot);
            room.fires[k] = nade::Fire {
                p: (x * 6_400, y * 6_400, 0),
                t0: room.t - 1_500,
                until: room.t - 1_500 + nade::FIRE_MS,
                by: by as u8,
                team: room.fig[by].team,
            };
        }
    }
    let shots = args.iter().skip(2).filter_map(|a| a.strip_prefix("shot:"));
    for place in shots {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y, z] = n[..] {
            let team = room.fig[slot].team;
            let by = (0..SLOTS)
                .find(|&j| j != slot && room.fig[j].present && room.fig[j].team != team)
                .unwrap_or(slot);
            room.haps[room.hap_seq as usize % HAPS] = Hap {
                t: room.t - 20,
                kind: hap::SHOT,
                a: by as u8,
                b: NOBODY,
                c: weapons::RIFLE,
                at: (x * 6_400, y * 6_400, z * 6_400),
            };
            room.hap_seq += 1;
        }
    }
    let holes = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("holes:"))
        .and_then(|v| v.parse::<i32>().ok());
    if let Some(n) = holes {
        let f = room.fig[slot];
        let eye = arena_rules::shot::eye_of(&f.b);
        let ground = maps::get(room.map).ground();
        let team = f.team;
        let by = (0..SLOTS)
            .find(|&j| j != slot && room.fig[j].present && room.fig[j].team != team)
            .unwrap_or(slot);
        for k in 0..n {
            let yaw = (i32::from(f.yaw) + (k - n / 2) * 700) as u16;
            let pitch = (i32::from(f.pitch) - 300 - (k % 3) * 600) as i16;
            let d = arena_rules::trig::dir(yaw, pitch);
            let end = arena_rules::shot::ray_ground(&ground, eye, d, 60 * 64_000)
                .unwrap_or(arena_rules::shot::Frac::ZERO)
                .at(eye, d);
            room.haps[room.hap_seq as usize % HAPS] = Hap {
                t: room.t - 20,
                kind: hap::SHOT,
                a: by as u8,
                b: NOBODY,
                c: weapons::RIFLE,
                at: (end.0 as i32, end.1 as i32, end.2 as i32),
            };
            room.hap_seq += 1;
        }
    }
    if has("helmets") {
        for f in room.fig.iter_mut() {
            f.armour = 100;
            f.helmet = true;
        }
    }
    if let Some(hp) = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("hp:").and_then(|n| n.parse::<u8>().ok()))
    {
        room.fig[slot].hp = hp;
    }
    if has("feed") {
        let team = room.fig[slot].team;
        let mine: Vec<usize> = (0..SLOTS)
            .filter(|&j| j != slot && room.fig[j].team == team)
            .collect();
        let theirs: Vec<usize> = (0..SLOTS).filter(|&j| room.fig[j].team != team).collect();
        let me = slot;
        let now = room.t;
        // (ms ago, by, whom, weapon, how, helped by health, by blinding).
        let none = usize::MAX;
        let lines = [
            (
                2_600,
                theirs[0],
                mine[0],
                weapons::RIFLE,
                out::HEAD | out::WALL,
                theirs[1],
                none,
            ),
            (1_500, me, theirs[2], weapons::SNIPER, out::HEAD, none, none),
            (
                1_500,
                me,
                theirs[3],
                weapons::SNIPER,
                out::BODY | out::BLIND_OUT,
                none,
                mine[1],
            ),
            (
                900,
                theirs[4],
                mine[2],
                weapons::HUNTER,
                out::SMOKE | out::NOSCOPE | out::BLIND_BY,
                none,
                none,
            ),
            (300, mine[3], theirs[1], nade::AS_WEAPON, 0, me, none),
        ];
        for (ago, by, who, weapon, how, assist, flash) in lines {
            room.fig[who].alive = false;
            room.fig[who].hp = 0;
            let p = room.fig[who].b.p;
            let slot_of = |j: usize| if j < SLOTS { j as u8 } else { NOBODY };
            let (assist, flash) = (slot_of(assist), slot_of(flash));
            room.haps[room.hap_seq as usize % HAPS] = Hap {
                t: now - ago,
                kind: hap::OUT,
                a: by as u8,
                b: who as u8,
                c: weapon,
                at: (p.0, p.1, out::word(how, assist, flash)),
            };
            room.hap_seq += 1;
        }
    }
    // The factions and their abilities (Arena 23).
    let team = usize::from(room.fig[slot].team);
    if let Some((a, b)) = args.iter().skip(2).find_map(|a| {
        let (x, y) = a.strip_prefix("faction:")?.split_once(',')?;
        Some((x.parse::<u8>().ok()?, y.parse::<u8>().ok()?))
    }) {
        room.faction[team] = a;
        room.faction[1 - team] = b;
        // What the factions give, as if they had been so from the start
        // of the round (granskning 0096, fynd 8).
        for j in 0..SLOTS {
            if room.fig[j].present && room.fig[j].alive {
                // (The pistol of the faction drawn before goes, Arena 25.)
                if room.fig[j].secondary == weapons::SILENCED {
                    let w = weapons::get(weapons::PISTOL);
                    room.fig[j].secondary = weapons::PISTOL;
                    room.fig[j].mag[1] = w.magazine;
                    room.fig[j].spare[1] = w.spare;
                }
                room.gifts(j);
            }
        }
    }
    let now = room.t;
    if has("shadow") {
        if let Some(j) = (0..SLOTS)
            .find(|&j| j != slot && room.fig[j].present && usize::from(room.fig[j].team) == team)
        {
            room.fig[j].ability_t = now - 500;
        }
    }
    if has("cry") {
        let me = room.fig[slot].pos(now);
        for j in 0..SLOTS {
            let p = room.fig[j].pos(now);
            let (dx, dy) = (i64::from(p.0 - me.0), i64::from(p.1 - me.1));
            if usize::from(room.fig[j].team) == team
                && dx * dx + dy * dy < i64::from(arena_rules::faction::CRY_REACH).pow(2)
            {
                room.fig[j].tough_until = now + 3_000;
            }
        }
    }
    if has("scan") {
        for f in room.fig.iter_mut().filter(|f| usize::from(f.team) != team) {
            f.scanned_until = now + 2_000;
        }
    }
    for (k, place) in args
        .iter()
        .skip(2)
        .filter_map(|a| a.strip_prefix("gas:"))
        .enumerate()
        .take(2)
    {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y] = n[..] {
            room.clouds[nade::CLOUDS - 1 - k] = nade::Cloud {
                p: (x * 6_400, y * 6_400, nade::CLOUD_UP),
                t0: now - 1_500,
                until: now + nade::GAS_MS,
                gas: true,
                by: slot as u8,
                team: 1 - team as u8,
            };
        }
    }
    // Mines of the player's team lying armed (Arena 24), and three in
    // its hand to lay.
    for (k, place) in args
        .iter()
        .skip(2)
        .filter_map(|a| a.strip_prefix("mine:"))
        .enumerate()
        .take(3)
    {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y] = n[..] {
            let b = room.fig[slot].body(now);
            let on = room.ground().stand((x * 6_400, y * 6_400), b.z);
            room.mines[k] = nade::Landmine {
                p: (on.p.0, on.p.1, on.z),
                by: slot as u8,
                team: room.fig[slot].team,
                armed: now - 1_000,
                since: room.fig[slot].since,
            };
            room.mine_at = room.mine_at.min(now);
        }
    }
    // A bike rolling on by itself, of the second paint (Arena 24).
    if let Some(place) = args.iter().skip(2).find_map(|a| a.strip_prefix("roll:")) {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y, way] = n[..] {
            let b = room.fig[slot].body(now);
            let on = room.ground().stand((x * 6_400, y * 6_400), b.z);
            let v = arena_rules::step_of(way as u8, weapons::BIKE_SPEED);
            if let Some(k) = room.nades.iter().position(|n| n.kind == nade::FREE) {
                room.nades[k] = nade::Nade {
                    kind: nade::BIKE_ROLL,
                    by: slot as u8,
                    team: room.fig[slot].team,
                    id: 241,
                    p: (on.p.0, on.p.1, on.z),
                    v: (v.0, v.1, 1),
                    step_at: now + nade::BEAT,
                    fuse: i64::MAX,
                };
            }
        }
    }
    if has("mines") {
        room.fig[slot].nades[usize::from(nade::MINE)] = nade::MINES_BOUGHT;
        room.fig[slot].hand = weapons::nade::SLOT + nade::MINE;
    }
    if has("fire") {
        let f = room.fig[slot];
        room.fig[slot].ready = now;
        room.fig[slot].next_shot = now;
        room.input(
            slot,
            Input::Shot {
                seq: 241,
                t: now,
                yaw: f.yaw,
                pitch: f.pitch,
                force: 0,
            },
        );
        room.advance(now + 150);
    }
    if has("fireball") {
        room.fig[slot].ability_ready = now;
        let (yaw, pitch) = (room.fig[slot].yaw, room.fig[slot].pitch);
        room.input(
            slot,
            Input::Ability {
                seq: 240,
                yaw,
                pitch,
            },
        );
        room.advance(now + 200);
    }
    // Explosive (Arena 27).
    if has("c4") {
        room.fig[slot].c4 = 1;
        room.fig[slot].hand = weapons::C4_HAND;
    }
    if let Some(place) = args.iter().skip(2).find_map(|a| a.strip_prefix("c4at:")) {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y] = n[..] {
            let b = room.fig[slot].body(now);
            let on = room.ground().stand((x * 6_400, y * 6_400), b.z);
            if let Some(k) = room.nades.iter().position(|n| n.kind == nade::FREE) {
                room.nades[k] = nade::Nade {
                    kind: nade::C4,
                    by: slot as u8,
                    team: room.fig[slot].team,
                    id: 242,
                    p: (on.p.0, on.p.1, on.z),
                    v: (0, 0, 0),
                    step_at: i64::MAX,
                    fuse: now + 2_000,
                };
            }
        }
    }
    // The game of the flag (Arena 26).
    if has("carry") {
        room.flag.by = slot as u8;
        room.flag.since = i64::MAX;
        let b = room.fig[slot].body(now);
        room.flag.p = (b.p.0, b.p.1, b.z);
    }
    if let Some(place) = args
        .iter()
        .skip(2)
        .find_map(|a| a.strip_prefix("theycarry:"))
    {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        let other =
            (0..SLOTS).find(|&j| room.fig[j].present && room.fig[j].team != room.fig[slot].team);
        if let (&[x, y, yaw], Some(j)) = (&n[..], other) {
            room.fig[j].alive = true;
            room.fig[j].hp = 100;
            room.place_on(j, (x * 6_400, y * 6_400), 0, yaw as u16);
            room.flag.by = j as u8;
            room.flag.since = i64::MAX;
            let b = room.fig[j].body(now);
            room.flag.p = (b.p.0, b.p.1, b.z);
        }
    }
    if let Some(place) = args.iter().skip(2).find_map(|a| a.strip_prefix("flagat:")) {
        let n: Vec<i32> = place.split(',').filter_map(|v| v.parse().ok()).collect();
        if let [x, y] = n[..] {
            let on = room.ground().stand((x * 6_400, y * 6_400), 0);
            room.flag.by = NOBODY;
            room.flag.since = now - 2_000;
            room.flag.p = (on.p.0, on.p.1, on.z);
        }
    }
    if has("back") {
        let f = &mut room.fig[slot];
        f.alive = false;
        f.hp = 0;
        f.back_at = now + 2_000;
    }
    // With `building` the player has been building the barricade it may
    // build where it stands for a second and a half (Arena 22).
    if has("building") {
        if let Some((n, _)) = room.buildable(slot) {
            room.fig[slot].build = n as u8;
            room.fig[slot].build_t0 = room.t - 1_500;
        }
    }
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&room, slot as u8, &mut view);

    // What `vy-serve` answers a join with: a ticket, the place, the code.
    let mut joined = vec![0x11u8; 16];
    joined.extend_from_slice(&[slot as u8, 4]);
    joined.extend_from_slice(b"PROV");
    println!("join: {}", hex(&joined));
    println!("sync: {}", hex(&view[..n]));

    let phase = match room.phase {
        Phase::Lobby => "lobby",
        Phase::Freeze => "freeze",
        Phase::Play => "play",
        Phase::RoundEnd => "round end",
        Phase::MatchEnd => "match end",
    };
    eprintln!(
        "{}, {phase}, round {}, {}–{}, {} happenings, {n} bytes",
        maps::get(room.map).name,
        room.round,
        room.score[0],
        room.score[1],
        room.hap_seq
    );
    if room.setup.mode == mode::ZONES {
        let z = maps::get(room.map).zones;
        eprintln!(
            "  zones: team {} attacks; held {:?} ms; A at {:.1}, {:.1}; B at {:.1}, {:.1}",
            room.attack,
            room.zone,
            z[0].0 as f32 / 64_000.0,
            z[0].1 as f32 / 64_000.0,
            z[1].0 as f32 / 64_000.0,
            z[1].1 as f32 / 64_000.0
        );
    }
    for c in room.clouds.iter().filter(|c| c.until > room.t) {
        eprintln!(
            "  smoke at {:.1}, {:.1} until {}",
            c.p.0 as f32 / 64_000.0,
            c.p.1 as f32 / 64_000.0,
            c.until
        );
    }
    for (i, f) in room.fig.iter().enumerate().filter(|(_, f)| f.present) {
        let p = f.pos(at);
        eprintln!(
            "  {i} {:<8} team {} {} hp {:>3} {:<16} at {:>6.1}, {:>6.1} yaw {:>5}",
            String::from_utf8_lossy(&f.name[..f.name_len as usize]),
            f.team,
            if f.alive { "up " } else { "out" },
            f.hp,
            weapons::get(f.weapon()).name,
            p.0 as f32 / 64_000.0,
            p.1 as f32 / 64_000.0,
            f.yaw
        );
    }
}
