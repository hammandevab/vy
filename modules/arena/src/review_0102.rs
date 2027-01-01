//! Granskning 0102 (Arena 25, grenen vapenset): the page's side of each
//! faction's own weapons, tried by someone who did not write it. A test
//! marked `#[ignore = "fynd N"]` fails on the branch as reviewed and
//! shows finding N of `docs/reviews/0102-vapenset.md`; the others hold on
//! it.

use crate::shop::{self, GROUPS};
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::faction::{self, CYBORGS, INFILTRATORS, MAGES};
use arena_rules::weapons::{self, gear};
use arena_rules::{wire, Input, Phase, State, SLOTS};
use vy_sdk::event::{button, key, lock, Modifiers};
use vy_sdk::mock::{self, Op};
use vy_sdk::{App, Event, Window};

const W: f32 = 1280.0;
const H: f32 = 800.0;

/// The five windows the shop is tried in (as granskning 0100).
const WINDOWS: [(f32, f32); 5] = [
    (1280.0, 800.0),
    (1280.0, 720.0),
    (800.0, 600.0),
    (640.0, 480.0),
    (400.0, 600.0),
];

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

/// The shop of every faction, and with none, in every window: each thing
/// it sells has a row of its own in the window and in its group, and the
/// row is where the pointer finds it; and each faction's shop shows its
/// own weapon and no other faction's. (Green.)
#[test]
fn review_0102_the_shop_of_every_faction_fits_every_window() {
    let own = [
        (INFILTRATORS, weapons::SILENCED),
        (faction::BARBARIANS, weapons::AXE),
        (MAGES, weapons::STAFF),
        (CYBORGS, weapons::RAIL),
    ];
    let mut out = Vec::new();
    for (w, h) in WINDOWS {
        let l = shop::layout(w, h, |ph| crate::shop_top(h, ph));
        for fac in (0..faction::COUNT).chain([faction::NONE]) {
            for g in 0..GROUPS.len() {
                let wares = shop::wares(fac, g);
                assert!(wares.len() <= shop::MOST_WARES);
                for (k, ware) in wares.iter().enumerate() {
                    let r = l.rows[g][k];
                    let box_ = l.groups[g];
                    let inside = r.x >= 0.0
                        && r.y >= 0.0
                        && r.right() <= w
                        && r.bottom() <= h
                        && r.x >= box_.x
                        && r.right() <= box_.right()
                        && r.bottom() <= box_.bottom();
                    let found = l.at(r.x + r.w / 2.0, r.y + r.h / 2.0) == Some((g, k));
                    if !inside || !found {
                        out.push(alloc::format!(
                            "{w} x {h}, {}: {} at {:?} (found {found})",
                            faction_name(fac),
                            ware.name,
                            (r.x, r.y, r.w, r.h)
                        ));
                    }
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
    for f in (0..faction::COUNT).chain([faction::NONE]) {
        let all: Vec<u8> = (0..GROUPS.len())
            .flat_map(|g| shop::wares(f, g))
            .map(|w| w.item)
            .collect();
        for (g, weapon) in own {
            assert_eq!(
                all.contains(&weapon),
                f == g,
                "{} {}",
                faction_name(f),
                weapon
            );
        }
    }
}

/// What the shop says each thing costs one of a faction is what the room
/// asks of a figure of it that has bought nothing, for every faction and
/// everything the room sells it. (Green.)
#[test]
fn review_0102_the_shop_s_prices_are_the_room_s() {
    for a in 0..faction::COUNT {
        let mut room = State::new();
        room.open(3);
        let me = room.join(b"Prov").unwrap();
        let other = room.join(b"Bo").unwrap();
        let team = room.fig[me].team;
        room.faction[usize::from(team)] = a;
        room.faction[usize::from(1 - team)] = (a + 1) % faction::COUNT;
        room.gifts(me);
        room.gifts(other);
        assert_eq!(room.phase, Phase::Freeze);
        let mut asked = 0;
        for g in 0..GROUPS.len() {
            for ware in shop::wares(a, g) {
                if let Some(p) = room.price(me, ware.item) {
                    assert_eq!(
                        shop::price(ware.item, a),
                        p,
                        "{}: {}",
                        faction_name(a),
                        ware.name
                    );
                    asked += 1;
                }
            }
        }
        assert!(asked > 15, "{asked}");
    }
}

// ---- the page with a room of the rules ---------------------------------------

/// The page with a server of rooms, as the page's own tests have it
/// (`tests::Table`), but whose room keeps the factions it is given:
/// the player's team of `mine`, the other of `theirs`.
struct Desk {
    page: crate::Page,
    now: i64,
    room: Option<(State, i64, usize)>,
    factions: (u8, u8),
    locked: bool,
    last_ops: Vec<Op>,
    /// What the client refused of the page, and frames that failed.
    refused: Vec<String>,
}

impl Desk {
    fn new(mine: u8, theirs: u8) -> Desk {
        mock::reset();
        crate::skar_tests::hand_over();
        mock::with(|h| {
            h.caps.net = true;
            h.caps.storage = true;
        });
        let page = crate::Page::init(
            Window {
                width: W,
                height: H,
                scale: 1.0,
            },
            3,
        )
        .unwrap();
        Desk {
            page,
            now: 1_000,
            room: None,
            factions: (mine, theirs),
            locked: false,
            last_ops: Vec::new(),
            refused: Vec::new(),
        }
    }

    fn room(&mut self) -> &mut State {
        &mut self.room.as_mut().expect("in a room").0
    }

    fn slot(&self) -> usize {
        self.room.as_ref().expect("in a room").2
    }

    fn serve(&mut self) {
        for on in mock::with(|h| core::mem::take(&mut h.lock_calls)) {
            if on == 1 && !self.locked {
                self.locked = true;
                self.page.event(Event::PointerLock {
                    locked: true,
                    why: 0,
                });
            } else if on == 0 && self.locked {
                self.locked = false;
                self.page.event(Event::PointerLock {
                    locked: false,
                    why: lock::BY_PAGE,
                });
            }
        }
        let open: Vec<(i32, String, Vec<u8>)> = mock::with(|h| {
            h.fetches
                .iter()
                .filter(|f| f.answer.is_none())
                .map(|f| (f.id, f.url.clone(), f.body.clone()))
                .collect()
        });
        for (id, url, body) in open {
            let (status, answer) = self.answer(&url, &body);
            mock::with(|h| h.answer_fetch(id, answer.clone()));
            self.page.event(Event::FetchDone {
                request: id,
                status,
                bytes: answer.len() as i32,
            });
        }
    }

    fn answer(&mut self, url: &str, body: &[u8]) -> (i32, Vec<u8>) {
        let now = self.now;
        if url.ends_with("/join") {
            let n = usize::from(body[0] & !crate::LISTED);
            let code = String::from_utf8_lossy(&body[1..1 + n]).into_owned();
            let said = &body[1 + n..];
            let (setup, name) = wire::read_join(said);
            let mut room = State::new();
            room.open(25);
            let Some(i) = room.join_as(name, setup, wire::join_is_open(said)) else {
                return (503, Vec::new());
            };
            let team = usize::from(room.fig[i].team);
            room.faction[team] = self.factions.0;
            room.faction[1 - team] = self.factions.1;
            for j in 0..SLOTS {
                if room.fig[j].present {
                    room.gifts(j);
                }
            }
            self.room = Some((room, now, i));
            let mut answer = alloc::vec![0x11u8; 16];
            answer.push(i as u8);
            answer.push(code.len() as u8);
            answer.extend_from_slice(code.as_bytes());
            (200, answer)
        } else if url.ends_with("/list") {
            (200, alloc::vec![0u8])
        } else if url.ends_with("/sync") {
            let Some((room, opened, slot)) = self.room.as_mut() else {
                return (410, Vec::new());
            };
            room.advance(now - *opened);
            let slot = *slot;
            let _ = wire::read_ask(&body[16..], |i| room.input(slot, i));
            let mut view = [0u8; wire::MAX_VIEW];
            let n = wire::write_view(room, slot as u8, &mut view);
            (200, view[..n].to_vec())
        } else if url.ends_with("/_vy/id/nonce") {
            (404, Vec::new())
        } else {
            (200, Vec::new())
        }
    }

    fn frame(&mut self) {
        self.now += 16;
        mock::with(|h| h.now_ms = self.now);
        let drawn = mock::run_frame(&mut self.page, 16);
        let (ops, refusals) = mock::with(|h| {
            let ops = h.frame_ops().to_vec();
            h.ops.clear();
            h.logs.clear();
            (ops, core::mem::take(&mut h.refusals))
        });
        self.last_ops = ops;
        for r in refusals {
            if !r.starts_with("state_")
                && !r.starts_with("fetch_")
                && !r.starts_with("pointer_lock")
            {
                self.refused.push(r);
            }
        }
        if let Err(e) = drawn {
            self.refused
                .push(alloc::format!("the frame gave {}", e.name()));
        }
        self.serve();
    }

    fn frames(&mut self, n: u32) {
        for _ in 0..n {
            self.frame();
        }
    }

    fn key(&mut self, code: i32) {
        self.page.event(Event::KeyDown {
            code,
            modifiers: Modifiers::default(),
            repeat: false,
        });
        self.page.event(Event::KeyUp {
            code,
            modifiers: Modifiers::default(),
        });
        self.serve();
    }

    fn click(&mut self, x: f32, y: f32) {
        for down in [true, false] {
            let (button, modifiers) = (button::PRIMARY, Modifiers::default());
            self.page.event(if down {
                Event::PointerDown {
                    x,
                    y,
                    button,
                    modifiers,
                }
            } else {
                Event::PointerUp {
                    x,
                    y,
                    button,
                    modifiers,
                }
            });
        }
        self.serve();
    }

    /// From the start menu into a room, the mouse locked.
    fn enter_a_room(&mut self) {
        self.frames(70);
        self.key(key::ENTER);
        self.frames(8);
        assert!(self.page.client.live, "in a room");
        self.click(W / 2.0, H / 2.0);
        assert!(self.locked);
    }

    /// The texts of the last frame.
    fn texts(&self) -> Vec<(String, f32, f32)> {
        self.last_ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, x, y, .. } => Some((text.clone(), *x, *y)),
                _ => None,
            })
            .collect()
    }
}

/// For every faction: the shop opened with its key shows, in each group,
/// what that faction's shop sells, each in the row the layout gives it;
/// and a group's digit and then a thing's buys that very thing in the
/// room, at the room's price. (Green.)
#[test]
fn review_0102_the_digits_buy_what_the_shop_shows_for_every_faction() {
    let mut out = Vec::new();
    for fac in 0..faction::COUNT {
        let mut d = Desk::new(fac, (fac + 1) % faction::COUNT);
        d.enter_a_room();
        let me = d.slot();
        d.frames(4);
        assert_eq!(d.page.client.faction(), fac);
        assert_eq!(d.room().phase, Phase::Freeze);
        d.key(crate::KEY_B);
        assert!(d.page.shop);
        d.frames(2);
        let l = d.page.shop_layout();
        let texts = d.texts();
        for g in 0..GROUPS.len() {
            for (k, ware) in shop::wares(fac, g).iter().enumerate() {
                let r = l.rows[g][k];
                let shown = texts.iter().any(|(t, x, y)| {
                    t == ware.name
                        && *x >= r.x
                        && *x <= r.right()
                        && *y >= r.y - 4.0
                        && *y <= r.bottom()
                });
                if !shown {
                    out.push(alloc::format!(
                        "{}: {} not drawn in its row",
                        faction_name(fac),
                        ware.name
                    ));
                }
            }
        }
        for g in 0..GROUPS.len() {
            for (k, ware) in shop::wares(fac, g).iter().enumerate() {
                d.room().fig[me].money = 16_000;
                d.frames(2);
                let price = d.room().price(me, ware.item);
                d.key(crate::KEY_1 + g as i32);
                d.key(crate::KEY_1 + k as i32);
                d.frames(8);
                let f = d.room().fig[me];
                let got = match ware.item {
                    w if usize::from(w) < weapons::WEAPONS.len() => {
                        f.primary == w || f.secondary == w
                    }
                    b if (gear::BLADE..=gear::LAST_BLADE).contains(&b) => {
                        f.blade == b - gear::BLADE
                    }
                    _ => true,
                };
                let paid = price.map_or(f.money == 16_000, |p| f.money == 16_000 - p);
                if !got || !paid {
                    out.push(alloc::format!(
                        "{}: digits {} {} for {}: has it {got}, paid {} of {price:?}",
                        faction_name(fac),
                        g + 1,
                        k + 1,
                        ware.name,
                        16_000 - i32::from(f.money)
                    ));
                }
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// The marks the page draws over a foe a mage's team knows of: "12 m"
/// and the like.
fn marks(d: &Desk) -> usize {
    d.texts()
        .iter()
        .filter(|(t, _, _)| {
            t.strip_suffix(" m")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .count()
}

/// Whether a mage's page marks the infiltrator in front of it, after the
/// infiltrator fires `weapon` (or nothing) into the sky.
fn marked_after(weapon: Option<u8>) -> bool {
    let mut d = Desk::new(MAGES, INFILTRATORS);
    d.enter_a_room();
    let me = d.slot();
    while d.room().phase != Phase::Play {
        d.frames(10);
    }
    d.frames(10);
    let foe = (0..SLOTS)
        .find(|&j| d.room().fig[j].present && d.room().fig[j].alive && d.room().foes(me, j))
        .expect("a foe");
    // (A bot takes no inputs: this one is a person's now.)
    d.room().fig[foe].bot = false;
    // The foe eight metres before the player's eye, the way it looks.
    let (yaw, _) = d.page.client.aim();
    let t = d.room().t;
    let p = d.room().fig[me].pos(t);
    let z = d.room().fig[me].body(t).z;
    let ahead = arena_rules::trig::flat(yaw);
    let one = i64::from(arena_rules::trig::ONE);
    let m = i64::from(arena_rules::geo::M);
    let q = (
        p.0 + (i64::from(ahead.0) * 8 * m / one) as i32,
        p.1 + (i64::from(ahead.1) * 8 * m / one) as i32,
    );
    d.room().place_on(foe, q, z, yaw.wrapping_add(32_768));
    if let Some(w) = weapon {
        d.room().give(foe, w);
        d.room().advance(t + 1_000);
        let t = d.room().t;
        let f = d.room().fig[foe];
        d.room().fig[foe].ready = t;
        d.room().fig[foe].next_shot = t;
        let slot = if weapons::get(w).slot == weapons::Slot::Primary {
            0
        } else {
            1
        };
        d.room().input(
            foe,
            Input::Hand {
                seq: f.ack.wrapping_add(1),
                slot,
            },
        );
        d.room().advance(t + 600);
        let t = d.room().t;
        assert_eq!(d.room().fig[foe].weapon(), w);
        d.room().input(
            foe,
            Input::Shot {
                seq: f.ack.wrapping_add(2),
                t,
                yaw: f.yaw,
                pitch: 8_000,
                force: 0,
            },
        );
        assert_eq!(d.room().fig[foe].last_shot, t, "fired");
    }
    let mut most = 0;
    for _ in 0..30 {
        d.frame();
        most = most.max(marks(&d));
    }
    most > 0
}

/// Fynd 2. A mage sees for a while those of the other team that fired
/// (Arena 23), but not one that fired the silenced pistol (the notes:
/// "magikerna ser inte den som skjuter med den"). The page marks every
/// one that fired, whatever the weapon: it takes the time of each shot
/// the room tells of (`Pace::fired_at`), and the room tells of the
/// silenced pistol's too.
#[test]
fn review_0102_a_mage_sees_no_mark_over_one_who_fires_a_silenced_pistol() {
    assert!(!marked_after(None), "a mark over one who did not fire");
    assert!(marked_after(Some(weapons::PISTOL)), "no mark over a pistol");
    assert!(
        !marked_after(Some(weapons::SILENCED)),
        "a mark over the silenced pistol"
    );
}

/// How many texts "2" the page draws once the player of `fac` has bought
/// napalm and the round is played.
fn twos_with_napalm(fac: u8) -> usize {
    let mut d = Desk::new(fac, (fac + 1) % faction::COUNT);
    d.enter_a_room();
    let me = d.slot();
    d.frames(4);
    d.room().fig[me].money = 16_000;
    d.key(crate::KEY_B);
    d.key(crate::KEY_1 + 4);
    d.key(crate::KEY_1 + 3);
    d.frames(8);
    let napalm = usize::from(arena_rules::nade::FIRE);
    let carried = d.room().fig[me].nades[napalm];
    assert_eq!(
        carried,
        faction::nades_bought(fac, napalm),
        "{}",
        faction_name(fac)
    );
    d.key(crate::KEY_B);
    while d.room().phase != Phase::Play {
        d.frames(10);
    }
    d.frames(4);
    d.texts().iter().filter(|(t, _, _)| t == "2").count()
}

/// A chemist's two napalm: the room says two, and the corner of the
/// screen where the grenades are says "2" beside the napalm, where one
/// of another faction, who carries one, has no number. (Green.)
#[test]
fn review_0102_a_chemist_s_two_napalm_are_counted_in_the_corner() {
    let chemist = twos_with_napalm(faction::CHEMISTS);
    let barbarian = twos_with_napalm(faction::BARBARIANS);
    assert_eq!(chemist, barbarian + 1, "{chemist} and {barbarian}");
}

/// A round of mages with the staff against cyborgs with the rail gun,
/// with an axe and the silenced pistol among them, seen from the page as
/// the player fires its staff: bolts fly, burst and are drawn, rail guns
/// are fired, and the client refuses nothing the page draws or plays.
/// (Green; the page's own long trials are played without factions since
/// Arena 25.)
#[test]
fn review_0102_a_round_with_the_own_weapons_is_drawn_without_refusal() {
    let mut d = Desk::new(MAGES, CYBORGS);
    d.enter_a_room();
    let me = d.slot();
    while d.room().phase != Phase::Play {
        d.frames(10);
    }
    let team = d.room().fig[me].team;
    for j in 0..SLOTS {
        let f = d.room().fig[j];
        if !f.present || !f.alive || j == me {
            continue;
        }
        let w = match (f.team == team, j % 3) {
            (true, 0) => weapons::AXE,
            (true, _) => weapons::STAFF,
            (false, 0) => weapons::SILENCED,
            (false, _) => weapons::RAIL,
        };
        d.room().give(j, w);
    }
    d.room().give(me, weapons::STAFF);
    let mut bolts = 0;
    let mut rails = 0;
    let mut seen = d.room().hap_seq;
    for k in 0..1_500 {
        if k % 30 == 0 && d.room().fig[me].alive {
            d.click(W / 2.0, H / 2.0);
        }
        d.frame();
        let room = d.room();
        let n = room
            .hap_seq
            .wrapping_sub(seen)
            .min(arena_rules::HAPS as u32);
        for back in (0..n).rev() {
            let h = room.haps[room.hap_seq.wrapping_sub(back + 1) as usize % arena_rules::HAPS];
            if h.kind == arena_rules::hap::BANG && h.b == arena_rules::nade::BOLT {
                bolts += 1;
            }
            if h.kind == arena_rules::hap::SHOT && h.c == weapons::RAIL {
                rails += 1;
            }
        }
        seen = room.hap_seq;
    }
    println!("bolts burst {bolts}, rail shots {rails}");
    assert!(bolts > 0, "no bolt burst");
    assert!(d.refused.is_empty(), "{:#?}", d.refused);
}
