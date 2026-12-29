//! The room and its pages, without a server: over a wire that is slow and
//! loses what it is given.

use super::*;

/// A game of nothing much: one walks, strikes, and has a life.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ask {
    way: i8,
    strikes: bool,
}
crate::wire!(struct Ask { way, strikes });
#[derive(Clone, Debug, PartialEq)]
enum Order {
    Begins,
    Named(u8),
}
crate::wire!(enum Order { 0 => Begins, 1 => Named(n) });
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Body {
    here: bool,
    at: i32,
    life: u8,
    struck: u32,
}
crate::wire!(struct Body { here, at, life, struck });
#[derive(Clone, Debug, PartialEq, Default)]
struct World {
    t: u32,
    begun: u8,
    name: u8,
    all: [Body; 3],
    count: u32,
    happened: Vec<(u32, u8)>,
}
crate::wire!(struct World { t, begun, name, all, count, happened });
struct Game;
impl Rules<3> for Game {
    const VERSION: u8 = 7;
    type World = World;
    type Ask = Ask;
    type Order = Order;
    type News = (u32, u8);
    type Kept = u8;
    fn opens(seed: u64) -> World {
        World {
            name: seed as u8,
            ..World::default()
        }
    }
    fn step(w: &mut World, asks: &[Ask; 3]) {
        w.t += 1;
        for (i, (b, a)) in w.all.iter_mut().zip(asks).enumerate() {
            if !b.here {
                continue;
            }
            b.at += i32::from(a.way);
            if a.strikes {
                b.struck += 1;
                w.count += 1;
                w.happened.push((w.count, i as u8));
            }
        }
        // A world tells of what has happened lately, not of all.
        let old = w.happened.len().saturating_sub(12);
        w.happened.drain(..old);
    }
    fn joins(w: &mut World, seat: usize, _: &[u8], back: Option<u8>) {
        w.all[seat] = Body {
            here: true,
            life: back.unwrap_or(100),
            ..Body::default()
        };
    }
    fn knows(w: &mut World, seat: usize, _: &Account, back: Option<u8>) {
        w.all[seat].life = back.unwrap_or(w.all[seat].life);
    }
    fn leaves(w: &mut World, seat: usize) -> u8 {
        core::mem::take(&mut w.all[seat]).life
    }
    fn does(w: &mut World, _: usize, order: Order) {
        match order {
            Order::Begins => w.begun += 1,
            Order::Named(n) => w.name = n,
        }
    }
    fn held(a: Ask) -> Ask {
        Ask {
            strikes: false,
            ..a
        }
    }
    fn both(a: Ask, b: Ask) -> Ask {
        Ask {
            strikes: a.strikes || b.strikes,
            ..b
        }
    }
    fn replaces(old: &Order, new: &Order) -> bool {
        matches!((old, new), (Order::Named(_), Order::Named(_)))
    }
    fn count(w: &World) -> u32 {
        w.count
    }
    fn news(w: &World, after: u32, out: &mut Vec<(u32, u8)>) {
        out.extend(w.happened.iter().filter(|h| h.0 > after));
    }
}
type Page = Mirror<Game, 3>;

struct Dice(u32);
impl Dice {
    fn of(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 8) % n
    }
}

fn came(room: &mut Room<Game, 3>, now: i64, who: u64) -> (Page, World) {
    let seat = room.joins(now, who, &[]).expect("a seat");
    let mut out = Vec::new();
    room.sync(now, seat, &Page::first(), &mut out);
    Page::new(&out).unwrap_or_else(|why| panic!("no world: {why:?}"))
}

/// One page over a wire: questions and answers with the time they come.
struct Player {
    page: Page,
    world: World,
    asks: Vec<(i64, Vec<u8>)>,
    words: Vec<(i64, Vec<u8>)>,
    news: Vec<(u32, u8)>,
    pressed: u32,
}

impl Player {
    fn frame(
        &mut self,
        now: i64,
        ask: Ask,
        room: &mut Room<Game, 3>,
        dice: &mut Dice,
        slow: u32,
        lost: u32,
    ) {
        let due = |all: &mut Vec<(i64, Vec<u8>)>| {
            let (come, wait): (Vec<_>, Vec<_>) = all.drain(..).partition(|a| a.0 <= now);
            *all = wait;
            come
        };
        for (_, q) in due(&mut self.asks) {
            let mut out = Vec::new();
            room.sync(now, self.page.me, &q, &mut out);
            if dice.of(100) >= lost {
                self.words
                    .push((now + i64::from(slow / 2 + dice.of(slow + 1)), out));
            }
        }
        for (_, word) in due(&mut self.words) {
            self.page.hears(&word);
            self.news.extend(self.page.news());
        }
        let some = self.page.some();
        self.page.catches(&mut self.world, some);
        if self.page.step(&mut self.world, ask) {
            self.pressed += u32::from(ask.strikes);
        }
        if now % 32 < 16 && dice.of(100) >= lost {
            let at = now + i64::from(slow / 2 + dice.of(slow + 1));
            self.asks.push((at, self.page.question()));
        }
    }
}

#[test]
fn three_pages_come_to_the_rooms_world_over_a_bad_wire() {
    for (slow, lost) in [(0, 0), (30, 0), (100, 5), (180, 15)] {
        let mut dice = Dice(11 + slow);
        let mut room = Room::<Game, 3>::new(World::default());
        let mut all: Vec<Player> = (0..3)
            .map(|i| {
                let (page, world) = came(&mut room, 0, i + 1);
                Player {
                    page,
                    world,
                    asks: Vec::new(),
                    words: Vec::new(),
                    news: Vec::new(),
                    pressed: 0,
                }
            })
            .collect();
        for f in 0..1800i64 {
            let now = f * 1000 / 60;
            for (i, p) in all.iter_mut().enumerate() {
                // The last seconds all stand still, and all is heard.
                let ask = Ask {
                    way: if f < 1500 {
                        ((f / 40 + i as i64) % 3 - 1) as i8
                    } else {
                        0
                    },
                    strikes: f < 1500 && dice.of(30) == 0,
                };
                p.frame(now, ask, &mut room, &mut dice, slow, lost);
            }
        }
        for (i, p) in all.iter().enumerate() {
            assert_eq!(p.world.all, room.world.all, "{slow} ms, {lost} %");
            // No press is lost, and none is struck twice.
            assert_eq!(p.pressed, room.world.all[i].struck, "{slow} ms, {lost} %");
            // By the room's word each thing happened once, in its order.
            let ns: Vec<u32> = p.news.iter().map(|n| n.0).collect();
            let ever: Vec<u32> = (1..=room.world.count).collect();
            assert_eq!(ns, ever, "{slow} ms, {lost} %");
        }
    }
}

#[test]
fn what_one_does_is_seen_in_the_same_step() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    let hits = Ask {
        way: 1,
        strikes: true,
    };
    assert!(page.step(&mut world, hits));
    assert_eq!((world.all[0].at, world.all[0].struck), (1, 1));
    // It is a guess still: no news.
    assert!(page.news().is_empty() && room.world.all[0].struck == 0);
}

#[test]
fn one_who_plays_alone_is_never_put_right() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    let mut way = VecDeque::new();
    for f in 1..600i64 {
        // The wire is three frames long, each way together.
        way.push_back(page.question());
        if way.len() > 3 {
            let mut out = Vec::new();
            room.sync(
                f * 1000 / 60,
                0,
                &way.pop_front().unwrap_or_default(),
                &mut out,
            );
            assert_eq!(page.hears(&out), Heard::Taken);
            let was = page.catches(&mut world, usize::MAX).expect("all at once");
            assert_eq!(was.all, world.all, "{f}");
        }
        let ask = Ask {
            way: if f > 20 { (f / 9 % 3 - 1) as i8 } else { 0 },
            strikes: f > 20 && f % 50 == 0,
        };
        page.step(&mut world, ask);
    }
    assert!(world.all[0].struck > 10);
}

#[test]
fn an_order_is_done_once_however_often_it_is_said() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    assert!(page.order(Order::Begins));
    let same = page.question();
    let mut out = Vec::new();
    for k in 0..5 {
        room.sync(20 * k, 0, &same, &mut out);
    }
    assert_eq!(room.world.begun, 1);
    // What is asked for next waits for that, and the last name counts.
    for n in 1..=9 {
        page.order(Order::Named(n));
    }
    assert_eq!(page.waits(), 2);
    assert_eq!(page.hears(&out), Heard::Taken);
    page.catches(&mut world, usize::MAX);
    assert_eq!(page.waits(), 1);
    room.sync(200, 0, &page.question(), &mut out);
    // An old question comes late: nothing is done anew.
    room.sync(220, 0, &same, &mut out);
    assert_eq!((room.world.begun, room.world.name), (1, 9));
}

#[test]
fn orders_are_told_apart_when_their_numbers_begin_again() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    let mut out = Vec::new();
    for k in 0..700i64 {
        assert!(page.order(Order::Named((k % 200) as u8)));
        room.sync(20 * k, 0, &page.question(), &mut out);
        assert_eq!(room.world.name, (k % 200) as u8, "{k}");
        assert_eq!(page.hears(&out), Heard::Taken);
        page.catches(&mut world, usize::MAX);
        assert_eq!(page.waits(), 0);
    }
}

#[test]
fn an_older_word_and_one_that_comes_too_soon_are_passed_over() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    let (mut old, mut new) = (Vec::new(), Vec::new());
    for _ in 0..30 {
        page.step(&mut world, Ask::default());
    }
    room.sync(100, 0, &Page::first(), &mut old);
    room.sync(200, 0, &Page::first(), &mut new);
    assert_eq!(page.hears(&new), Heard::Taken);
    assert!(page.catches(&mut world, 1).is_none() && page.behind());
    assert_eq!(page.hears(&new), Heard::Passed);
    while page.behind() {
        page.catches(&mut world, 1);
    }
    assert_eq!(page.hears(&old), Heard::Passed);
}

#[test]
fn a_little_at_a_time_comes_to_the_same_as_all_at_once() {
    let mut room = Room::<Game, 3>::new(World::default());
    let run = |room: &mut Room<Game, 3>, most: usize| {
        let (mut page, mut world) = {
            let mut out = Vec::new();
            room.sync(0, 0, &Page::first(), &mut out);
            Page::new(&out).unwrap_or_else(|why| panic!("no world: {why:?}"))
        };
        for k in 0..40 {
            let ask = Ask {
                way: k % 5 - 2,
                strikes: k % 7 == 0,
            };
            page.step(&mut world, ask);
        }
        let mut out = Vec::new();
        room.sync(0, 0, &Page::first(), &mut out);
        assert_eq!(page.hears(&out), Heard::Taken);
        while page.behind() {
            page.catches(&mut world, most);
        }
        world
    };
    room.joins(0, 1, &[]);
    let whole = run(&mut room, usize::MAX);
    for most in [1, 3, 7, 40] {
        assert_eq!(run(&mut room, most), whole);
    }
}

#[test]
fn another_version_is_told_from_what_cannot_be_read() {
    let mut room = Room::<Game, 3>::new(World::default());
    room.joins(0, 1, &[]);
    let mut out = Vec::new();
    room.sync(0, 0, &Page::first(), &mut out);
    for n in 0..out.len() {
        assert_eq!(Page::new(&out[..n]).err(), Some(Heard::Broken), "{n}");
    }
    out[0] = 8;
    assert_eq!(Page::new(&out).err(), Some(Heard::Version(8)));
    // And the room does nothing that such a page asks for.
    room.sync(100, 0, &[8, 1, 1, 0, 1, 0, 0, 0, 0], &mut out);
    assert_eq!(room.world.begun, 0);
}

#[test]
fn a_room_reads_anything() {
    let mut dice = Dice(5);
    let mut room = Room::<Game, 3>::new(World::default());
    room.joins(0, 1, &[]);
    let mut out = Vec::new();
    for k in 0..20_000i64 {
        let mut q: Vec<u8> = (0..dice.of(40)).map(|_| dice.of(256) as u8).collect();
        if let Some(v) = q.first_mut().filter(|_| k % 2 == 0) {
            *v = 7;
        }
        room.sync(k, dice.of(5) as usize, &q, &mut out);
        assert_eq!(out[0], 7);
    }
}

#[test]
fn a_question_is_never_longer_than_a_server_takes() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    page.order(Order::Named(3));
    while page.step(&mut world, Ask::default()) {
        assert!(page.question().len() <= QUESTION);
    }
    // The room has been silent for a second: the world stands still.
    assert_eq!(page.ahead(), ASKS);
}

#[test]
fn a_room_no_one_asked_has_not_gone_on() {
    let mut room = Room::<Game, 3>::new(World::default());
    room.joins(0, 1, &[]);
    room.advance(60_000);
    assert_eq!(room.tick(), 30);
    room.advance(60_100);
    assert_eq!(room.tick(), 36);
}

#[test]
fn no_one_gets_whole_by_the_door() {
    let mut room = Room::<Game, 3>::new(World::default());
    let seat = room.joins(0, 42, &[]).expect("a seat");
    room.world.all[seat].life = 9;
    room.leaves(10, seat);
    // Another who takes the place has nothing of it.
    let other = room.joins(20, 43, &[]).expect("a seat");
    assert_eq!((other, room.world.all[other].life), (seat, 100));
    let back = room.joins(30, 42, &[]).expect("a seat");
    assert_eq!(room.world.all[back].life, 9);
    assert_eq!(room.joins(40, 0, &[]), Some(2));
    assert_eq!(room.joins(50, 0, &[]), None);
}

#[test]
fn a_link_asks_often_and_never_too_much() {
    let mut link = Link::default();
    let (mut sent, mut most) = (0, 0);
    // Nothing comes back.
    for _ in 0..60 {
        if link.frame(1.0 / 60.0, false) == Now::Ask {
            sent += 1;
            link.sent(sent);
        }
        most = most.max(link.flying.len());
    }
    assert_eq!((sent, most), (5, 5));
    assert_eq!(link.answered(99, 200), None);
    assert_eq!(link.answered(1, 200), Some(Now::Nothing));
    assert_eq!(link.frame(0.02, false), Now::Ask);
}

#[test]
fn a_link_goes_back_by_itself_once_and_then_says_so() {
    let mut link = Link::default();
    let mut said = Vec::new();
    for f in 0..60 * 60 {
        let now = link.frame(1.0 / 60.0, false);
        if matches!(now, Now::Return | Now::Lost) {
            said.push((f / 60, now));
        }
    }
    let what: Vec<Now> = said.iter().map(|s| s.1).collect();
    // Ten seconds between them; the page may go back alone after 25.
    assert_eq!(what[..4], [Now::Return, Now::Lost, Now::Lost, Now::Return]);
    // The seat went to someone else: that is told of at once.
    let mut link = Link::default();
    link.sent(1);
    assert_eq!(link.answered(1, 410), Some(Now::Return));
}

#[test]
fn who_reads_a_place_in_keeps_the_seat() {
    let mut link = Link::default();
    let mut asked = 0;
    for f in 0..60 * 15 {
        if link.frame(1.0 / 60.0, true) == Now::Ask {
            asked += 1;
            link.sent(f);
            link.answered(f, 200);
        }
    }
    assert!((25..=31).contains(&asked), "{asked}");
    assert_eq!(link.frame(1.0 / 60.0, false), Now::Ask);
}

#[test]
fn who_was_guessed_wrong_slides_and_does_not_leap() {
    let mut s = Slide::default();
    s.moved([3.0, 0.0, 0.0], [0.0; 3], 9.0);
    assert_eq!(s.0, [3.0, 0.0, 0.0]);
    let mut before = 3.0;
    for _ in 0..90 {
        s.fades(0.22);
        assert!(before - s.0[0] <= 0.2201 && s.0[0] <= before);
        before = s.0[0];
    }
    assert_eq!(s, Slide::default());
    // One who has been put elsewhere is there.
    s.moved([30.0, 0.0, 0.0], [0.0; 3], 9.0);
    assert_eq!(s, Slide::default());
}

/// What an account has kept is the account's: no page gets it by saying a
/// number, and the same player gets it whatever their page says.
#[test]
fn what_an_account_left_is_no_ones_by_a_number() {
    let mut room = Room::<Game, 3>::new(World::default());
    let account = |n: u8| Account {
        id: [n; 16],
        name: "Åsa".into(),
    };
    let seat = room.joins(0, 42, &[]).unwrap();
    room.knows(5, seat, &account(1));
    room.world.all[seat].life = 9;
    room.leaves(10, seat);
    // The number the page said does no longer bring it back.
    let other = room.joins(20, 42, &[]).unwrap();
    assert_eq!(room.world.all[other].life, 100);
    room.knows(25, other, &account(2));
    assert_eq!(room.world.all[other].life, 100);
    // Another page, another number, the same account.
    let back = room.joins(30, 7, &[]).unwrap();
    room.knows(35, back, &account(1));
    assert_eq!(room.world.all[back].life, 9);
    // And no seat, no harm.
    room.knows(40, 9, &account(1));
}

/// The functions a server calls: a whole visit through them.
#[test]
fn a_room_is_served_by_its_functions() {
    let mut served = Served::<Game, 3>::new();
    let write = |s: &mut Served<Game, 3>, bytes: &[u8]| -> usize {
        s.alloc(bytes.len() as i32).unwrap().copy_from_slice(bytes);
        bytes.len()
    };
    // Before it is opened there is no room to come in to.
    assert_eq!(served.join(0, 0), -1);
    assert!(served.sync(0, 0, 0).is_empty() && served.info().is_empty());
    served.open(77);
    let mut hello = 5u64.to_le_bytes().to_vec();
    hello.extend_from_slice("Bo".as_bytes());
    let n = write(&mut served, &hello);
    assert_eq!(served.join(0, n), 0);
    let n = write(&mut served, &Page::first());
    let (page, world) =
        Page::new(served.sync(20, 0, n)).unwrap_or_else(|why| panic!("no world: {why:?}"));
    assert_eq!((page.me, world.name), (0, 77));
    let mut who = [3u8; 18];
    who[16..].copy_from_slice(b"Bo");
    let n = write(&mut served, &who);
    served.who(30, 0, n);
    served.leave(40, 0);
    served.leave(40, -1);
    served.who(50, 200, n);
    assert!(served.alloc(QUESTION as i32).is_some());
    assert!(served.alloc(QUESTION as i32 + 1).is_none() && served.alloc(-1).is_none());
}

/// Two questions in the same step, and their answers in the wrong order: no
/// order is lost, and nothing is told of twice.
#[test]
fn two_answers_of_the_same_step_may_come_in_any_order() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    page.step(
        &mut world,
        Ask {
            strikes: true,
            way: 0,
        },
    );
    let (mut first, mut second) = (Vec::new(), Vec::new());
    room.sync(100, 0, &page.question(), &mut first);
    assert!(page.order(Order::Begins));
    room.sync(100, 0, &page.question(), &mut second);
    assert_eq!(page.hears(&second), Heard::Taken);
    page.catches(&mut world, usize::MAX);
    assert_eq!(page.hears(&first), Heard::Passed);
    page.catches(&mut world, usize::MAX);
    assert_eq!(page.news(), [(1, 0)]);
    // The next one is a new one to the room as well.
    assert!(page.order(Order::Named(5)));
    room.sync(120, 0, &page.question(), &mut first);
    assert_eq!((room.world.begun, room.world.name), (1, 5));

    // And over a wire that turns everything about, many times.
    for seed in 0..60 {
        let mut dice = Dice(seed);
        let mut room = Room::<Game, 3>::new(World::default());
        let (mut page, mut world) = came(&mut room, 0, 1);
        let mut wire: Vec<Vec<u8>> = Vec::new();
        let (mut given, mut told) = (0u8, Vec::new());
        for k in 0..400i64 {
            let ask = Ask {
                strikes: dice.of(6) == 0,
                way: 1,
            };
            page.step(&mut world, ask);
            if dice.of(12) == 0 && page.order(Order::Begins) {
                given += 1;
            }
            for _ in 0..dice.of(3) {
                let mut out = Vec::new();
                room.sync(17 * (k / 2), 0, &page.question(), &mut out);
                wire.push(out);
            }
            while !wire.is_empty() && dice.of(2) == 0 {
                let which = dice.of(wire.len() as u32) as usize;
                page.hears(&wire.swap_remove(which));
                page.catches(&mut world, usize::MAX);
                told.extend(page.news());
            }
        }
        for k in 0..60 {
            let mut out = Vec::new();
            room.sync(17 * (200 + k), 0, &page.question(), &mut out);
            page.hears(&out);
            page.catches(&mut world, usize::MAX);
            told.extend(page.news());
        }
        assert_eq!((room.world.begun, page.waits()), (given, 0), "{seed}");
        assert!(told.windows(2).all(|w| w[0].0 < w[1].0), "{seed}: {told:?}");
        assert_eq!(told.len() as u32, room.world.count, "{seed}");
    }
}

/// The server has not seen yet that one is gone, and one comes again: what is
/// in the old seat goes along, and the old one does nothing more.
#[test]
fn one_who_comes_again_takes_along_what_is_in_the_old_seat() {
    let mut room = Room::<Game, 3>::new(World::default());
    let seat = room.joins(0, 42, &[]).unwrap();
    room.world.all[seat].life = 40;
    let new = room.joins(10, 42, &[]).unwrap();
    assert_ne!(new, seat);
    assert_eq!(room.world.all[new].life, 40);
    assert!(!room.world.all[seat].here);
    // What the old one's page still says is said to nobody.
    let mut out = Vec::new();
    let question = [7u8, 1, 1, 0, 1, 0, 0, 0, 1, 1, 1];
    room.sync(20, seat, &question, &mut out);
    assert!(matches!(Page::new(&out), Err(Heard::Gone)));
    room.advance(100);
    assert_eq!((room.world.begun, room.world.all[seat].struck), (0, 0));
    // The server lets go of it at last: that takes nothing from the new one.
    room.leaves(200, seat);
    room.world.all[new].life = 30;
    room.leaves(210, new);
    let back = room.joins(220, 42, &[]).unwrap();
    assert_eq!(room.world.all[back].life, 30);
    // A full room keeps what it has: there is no seat to go to.
    let mut room = Room::<Game, 3>::new(World::default());
    for who in 1..=3 {
        assert!(room.joins(0, who, &[]).is_some());
    }
    assert_eq!(room.joins(10, 2, &[]), None);
    assert!(room.world.all.iter().all(|b| b.here));
}

/// A page that is loaded anew says another number and the same account.
#[test]
fn an_account_takes_over_the_seat_it_left_and_no_other() {
    let account = Account {
        id: [1; 16],
        name: "Åsa".into(),
    };
    for (silent, life) in [(2_000, 40), (200, 100)] {
        let mut room = Room::<Game, 3>::new(World::default());
        let old = room.joins(0, 42, &[]).unwrap();
        room.knows(0, old, &account);
        room.world.all[old].life = 40;
        let mut out = Vec::new();
        room.sync(1_000, old, &Page::first(), &mut out);
        let new = room.joins(1_000 + silent, 7, &[]).unwrap();
        room.knows(1_000 + silent, new, &account);
        assert_eq!(room.world.all[new].life, life);
        // One that plays is another of their devices, and stays.
        assert_eq!(room.world.all[old].here, life == 100);
    }
}

/// Coming and going costs nothing, so it pushes out nobody's account.
#[test]
fn many_who_come_and_go_push_out_no_account() {
    let mut room = Room::<Game, 3>::new(World::default());
    let account = Account {
        id: [1; 16],
        name: "Åsa".into(),
    };
    let seat = room.joins(0, 42, &[]).unwrap();
    room.knows(0, seat, &account);
    room.world.all[seat].life = 9;
    room.leaves(0, seat);
    for who in 100..200 {
        let seat = room.joins(0, who, &[]).unwrap();
        room.leaves(0, seat);
    }
    let seat = room.joins(0, 7, &[]).unwrap();
    room.knows(0, seat, &account);
    assert_eq!(room.world.all[seat].life, 9);
}

/// One whose page is reading in a place, or whose wire broke, stops.
#[test]
fn what_nobody_holds_any_more_is_let_go() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut page, mut world) = came(&mut room, 0, 1);
    page.step(
        &mut world,
        Ask {
            way: 1,
            strikes: false,
        },
    );
    let mut out = Vec::new();
    for k in 0..200 {
        room.sync(100 * k, 0, &page.question(), &mut out);
    }
    let at = room.world.all[0].at;
    assert!((10..=17).contains(&at), "{at}");
}

#[test]
fn an_order_the_room_could_not_read_is_not_taken() {
    struct Aims;
    #[derive(Clone, Debug, PartialEq)]
    enum Aim {
        At(f32),
        Say(String),
    }
    crate::wire!(enum Aim { 0 => At(x), 1 => Say(words) });
    impl Rules<1> for Aims {
        const VERSION: u8 = 1;
        const TELLS_ASKS: bool = false;
        type World = f32;
        type Ask = ();
        type Order = Aim;
        type News = ();
        type Kept = ();
        fn opens(_: u64) -> f32 {
            0.0
        }
        fn step(_: &mut f32, _: &[(); 1]) {}
        fn joins(_: &mut f32, _: usize, _: &[u8], _: Option<()>) {}
        fn knows(_: &mut f32, _: usize, _: &Account, _: Option<()>) {}
        fn leaves(_: &mut f32, _: usize) {}
        fn does(w: &mut f32, _: usize, order: Aim) {
            if let Aim::At(x) = order {
                *w = x;
            }
        }
        fn held((): ()) {}
        fn both((): (), (): ()) {}
        fn count(_: &f32) -> u32 {
            0
        }
        fn news(_: &f32, _: u32, _: &mut Vec<()>) {}
    }
    let mut room = Room::<Aims, 1>::new(0.0);
    let seat = room.joins(0, 1, &[]).unwrap();
    let mut out = Vec::new();
    room.sync(0, seat, &Mirror::<Aims, 1>::first(), &mut out);
    let (mut page, _) = Mirror::<Aims, 1>::new(&out).unwrap();
    assert!(!page.order(Aim::At(f32::NAN)));
    assert!(!page.order(Aim::Say("a".repeat(600))));
    assert!(page.order(Aim::Say("a".repeat(200))) && page.order(Aim::At(2.0)));
    assert!(page.question().len() <= QUESTION);
    // A world no page could read is told of in a test.
    assert!(fits::<Aims, 1>(&1.0).is_ok());
    assert!(fits::<Aims, 1>(&f32::INFINITY).is_err());
}

#[test]
fn what_the_others_ask_for_may_be_a_secret() {
    let mut room = Room::<Game, 3>::new(World::default());
    let (mut one, mut world) = came(&mut room, 0, 1);
    came(&mut room, 0, 2);
    one.step(
        &mut world,
        Ask {
            way: 3,
            strikes: false,
        },
    );
    let mut out = Vec::new();
    room.sync(100, 0, &one.question(), &mut out);
    room.sync(100, 1, &Page::first(), &mut out);
    // This game tells: the other's way is in the answer, after its head.
    let asks = &out[1 + 1 + 1 + 4 + 4 + 4..];
    assert_eq!(asks[0], 3);
    assert_eq!(fits::<Game, 3>(&room.world), Ok(out.len()));
}

/// Loaded anew so quickly that the old seat did not look left: what was in it
/// comes when the server lets go of it. Two devices that both play are two.
#[test]
fn a_quick_reload_loses_nothing() {
    let account = Account {
        id: [1; 16],
        name: "Åsa".into(),
    };
    for (plays_on, life) in [(false, 40), (true, 100)] {
        let mut room = Room::<Game, 3>::new(World::default());
        let old = room.joins(0, 42, &[]).unwrap();
        room.knows(0, old, &account);
        room.world.all[old].life = 40;
        let mut out = Vec::new();
        room.sync(1_000, old, &Page::first(), &mut out);
        let new = room.joins(1_300, 7, &[]).unwrap();
        room.knows(1_400, new, &account);
        assert_eq!(room.world.all[new].life, 100);
        if plays_on {
            room.sync(3_000, old, &Page::first(), &mut out);
        }
        room.leaves(11_000, old);
        assert_eq!(room.world.all[new].life, life, "{plays_on}");
        // And it is the account's afterwards, once.
        room.leaves(12_000, new);
        let back = room.joins(13_000, 8, &[]).unwrap();
        room.knows(13_000, back, &account);
        assert_eq!(room.world.all[back].life, life);
    }
}
