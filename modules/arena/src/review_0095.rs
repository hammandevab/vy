//! Granskning 0095 (Arena 22): the page's side of what breaks and of the
//! barricades, against the room, tried by someone who did not write them.

use crate::client::Client;
use alloc::vec::Vec;
use arena_rules::geo::M;
use arena_rules::maps::{look, MAPS};
use arena_rules::{hap, mode, wire, Hap, Input, Phase, Setup, State, BUILD_MS, FREEZE, NO_BUILD};

/// A tenth of a metre along the floor, as the maps are written.
const T: i32 = M / 10;
/// The quay by Kanalen's north bridge, 2.5 m up.
const QUAY: i32 = 50 * M / 20;

fn kanalen() -> u8 {
    MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8
}

/// A room on Kanalen with one player and no bots, and its answers to a
/// page, 20 ms each way.
struct Room {
    room: State,
    slot: usize,
}

impl Room {
    fn new() -> Room {
        let mut room = State::new();
        room.open(95);
        let slot = room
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
        Room { room, slot }
    }

    /// The page asks at `now`, the room (its clock the page's less five
    /// seconds) takes it 20 ms later and answers, and the answer comes
    /// 20 ms after that: the page's clock then.
    fn trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - 5_000 + 20;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

    /// Trips until the game is on.
    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = 10_000;
        now = self.trip(c, now);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        now
    }

    /// The barricade at the town end of the north bridge: its number and
    /// its place in the map's list.
    fn north_bridge(&self) -> (usize, usize) {
        let map = self.room.the_map();
        map.break_ids()
            .find(|&(_, k)| map.solids[k].look == look::BARRICADE && map.solids[k].x0 == -62 * T)
            .unwrap()
    }
}

/// Fynd 5: what the page draws and finds with the map's ground or its
/// solids, not the room's (`client::surface`, `client::on_face`,
/// `Three::fires`, `Page::behind`, `Page::corner_map`): a door is always
/// there to them and a barricade never. A shot that the room says ended
/// on the face of a built barricade (a pellet in one of the doorways of
/// Varvet's hall, whose planks are thick enough to stop one) leaves no
/// mark on it: the page finds no face there.
#[test]
fn review_0095_a_shot_that_ends_on_a_built_barricade_leaves_a_mark_on_it() {
    let mut net = Room::new();
    let mut c = Client::new();
    let now = net.playing(&mut c);
    let (b, k) = net.north_bridge();
    net.room.gone &= !(1 << b);
    let bar = net.room.the_map().solids[k];
    // A shot of the player's that stopped on its west face.
    let at = (bar.x0, (bar.y0 + bar.y1) / 2, (bar.z0 + bar.z1) / 2);
    let seq = net.room.hap_seq;
    net.room.haps[seq as usize % arena_rules::HAPS] = Hap {
        t: net.room.t,
        kind: hap::SHOT,
        a: net.slot as u8,
        b: arena_rules::NOBODY,
        c: arena_rules::weapons::SHOTGUN,
        at,
    };
    net.room.hap_seq += 1;
    let now = net.trip(&mut c, now + 50);
    let _ = now;
    assert!(c.world.gone & 1 << b == 0, "built, as the page knows");
    let mark = c.marks.last().copied().expect("a mark");
    assert_eq!(
        mark.on,
        look::BARRICADE,
        "the mark of a shot on the barricade is on {}",
        mark.on
    );
}

/// Fynd 6: a shot into a door or a barricade, and a knife meeting one,
/// sound of stone: the page's sounds know wood by the looks of crates,
/// wood and floors only (`sound::ground_of`), and the marks' chips the
/// same (`three::struck`). Plaster is stone to them, rightly.
#[test]
fn review_0095_a_shot_into_wood_that_breaks_sounds_of_wood() {
    use crate::sound::{ground, ground_of};
    for theme in [0, 1] {
        assert_eq!(ground_of(Some(look::PANEL), theme), ground::HARD);
        assert_eq!(ground_of(Some(look::DOOR), theme), ground::WOOD, "a door");
        assert_eq!(
            ground_of(Some(look::BARRICADE), theme),
            ground::WOOD,
            "a barricade"
        );
    }
}

/// What holds: the page holds the key at the place, the room begins at
/// once and the bar fills with the room's clock; three seconds on the
/// room has built it, the bar is gone, and the page, walking the player
/// east into it, stops it where the room does. The key let go and
/// pressed again where nothing is left to build asks nothing.
#[test]
fn review_0095_the_page_builds_with_the_room_and_walks_into_what_it_built() {
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let (b, k) = net.north_bridge();
    let bar = net.room.the_map().solids[k];
    let me = net.slot;
    assert_eq!(net.room.side(net.room.fig[me].team), 0);
    net.room.place_on(me, (-75 * T, 140 * T), QUAY, 16_384);
    now = net.trip(&mut c, now + 50);
    let (y, _) = c.aim();
    c.turn(16_384.0 - f64::from(y), 0.0);
    assert!(c.may_build(), "the room says there is a place");
    c.build(now, true);
    let begun = c.room_now(now);
    now = net.trip(&mut c, now + 16);
    assert_eq!(net.room.fig[me].build, b as u8, "the room builds");
    let mut shares = Vec::new();
    while net.room.gone & 1 << b != 0 && now < 30_000 {
        if let Some(d) = c.built_share(c.room_now(now)) {
            shares.push(d);
        }
        now = net.trip(&mut c, now + 50);
    }
    let done = net.room.t;
    assert!(net.room.gone & 1 << b == 0, "built");
    assert!((done - begun - BUILD_MS).abs() <= 60, "{} ms", done - begun);
    assert!(shares.windows(2).all(|w| w[0] <= w[1] + 1e-3));
    assert!(shares.first().is_some_and(|&d| d < 0.1));
    assert!(shares.last().is_some_and(|&d| d > 0.9));
    now = net.trip(&mut c, now + 50);
    assert_eq!(
        c.built_share(c.room_now(now)),
        None,
        "no bar once it stands"
    );
    assert_eq!(c.world.mine.build, NO_BUILD);
    assert!(!c.may_build(), "the key is still held");
    // Let go, and pressed again: nothing left here to build.
    c.build(now, false);
    now = net.trip(&mut c, now + 50);
    assert!(!c.may_build());
    c.build(now, true);
    let asked = |c: &mut Client, now: i64| {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let mut builds = 0;
        wire::read_ask(&q[..n], |i| {
            builds += u32::from(matches!(i, Input::Build { on: true, .. }))
        });
        builds
    };
    assert_eq!(
        asked(&mut c, now + 10),
        0,
        "no build asked where none may be"
    );
    // East into it: the page stops where the room does.
    for _ in 0..40 {
        c.keys(now, (1, 0), false, false, false, false);
        now = net.trip(&mut c, now + 50);
    }
    let room_x = net.room.fig[me].body(net.room.t).p.0;
    let page_x = c.my_pos(c.room_now(now)).0;
    assert!(room_x < bar.x0, "the room: stopped by it, {room_x}");
    assert!(
        (i64::from(page_x) - i64::from(room_x)).abs() < i64::from(M / 20),
        "page {page_x}, room {room_x}"
    );
}

/// Efter granskningen (fynd 10, ägarens beslut): the player hears its own
/// building as it goes, a blow of the hammer each second, three in all
/// before the room says it stands, and none after the key is let go.
#[test]
fn the_player_hears_its_own_building_as_it_goes() {
    use crate::sound::cue;
    let mut net = Room::new();
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let (b, _) = net.north_bridge();
    let me = net.slot;
    net.room.place_on(me, (-75 * T, 140 * T), QUAY, 16_384);
    now = net.trip(&mut c, now + 50);
    assert!(c.may_build());
    c.place(now, 16.0);
    c.cues.clear();
    c.build(now, true);
    let mut blows = 0;
    while net.room.gone & 1 << b != 0 && now < 60_000 {
        now = net.trip(&mut c, now + 50);
        c.place(now, 50.0);
        blows += c
            .cues
            .drain(..)
            .filter(|q| q.kind == cue::HAMMER && q.at.is_none())
            .count();
    }
    assert!(net.room.gone & 1 << b == 0, "built");
    assert_eq!(blows, (BUILD_MS / 1_000) as usize, "one each second");
    c.build(now, false);
    for _ in 0..20 {
        now = net.trip(&mut c, now + 50);
        c.place(now, 50.0);
    }
    let after = c
        .cues
        .iter()
        .filter(|q| q.kind == cue::HAMMER && q.at.is_none())
        .count();
    assert_eq!(after, 0, "none of its own once it stands");
}
