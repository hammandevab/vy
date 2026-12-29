//! The table against a room behind the functions a server calls, over the
//! mock host's requests: what `vy-room` does with HTTP is done by hand here.

use super::*;
use crate::mock;
use crate::room::{Account, Served};
use crate::wire;
use std::vec::Vec;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Ask {
    way: i8,
    strikes: bool,
}
wire!(struct Ask { way, strikes });
#[derive(Clone, Debug, PartialEq)]
struct Named(u8);
#[derive(Clone, Debug, Default, PartialEq)]
struct World {
    at: [i32; 2],
    here: [bool; 2],
    name: [String; 2],
    count: u32,
    sign: u8,
}
wire!(struct World { at, here, name, count, sign });
#[derive(Clone, Debug, PartialEq)]
enum Order {
    Sign(u8),
}
wire!(enum Order { 0 => Sign(n) });

struct Game;
impl Rules<2> for Game {
    const VERSION: u8 = 3;
    type World = World;
    type Ask = Ask;
    type Order = Order;
    type News = Named;
    type Kept = i32;
    fn opens(_: u64) -> World {
        World::default()
    }
    fn step(w: &mut World, asks: &[Ask; 2]) {
        for (i, ask) in asks.iter().enumerate().filter(|a| w.here[a.0]) {
            w.at[i] += i32::from(ask.way);
            w.count += u32::from(ask.strikes);
        }
    }
    fn joins(w: &mut World, seat: usize, hello: &[u8], back: Option<i32>) {
        w.here[seat] = true;
        w.at[seat] = back.unwrap_or(0);
        w.name[seat] = String::from_utf8_lossy(hello).into_owned();
    }
    fn leaves(w: &mut World, seat: usize) -> i32 {
        w.here[seat] = false;
        w.at[seat]
    }
    fn knows(w: &mut World, seat: usize, account: &Account, _: Option<i32>) {
        w.name[seat] = account.name.clone();
    }
    fn does(w: &mut World, _: usize, Order::Sign(n): Order) {
        w.sign = n;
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
    fn count(w: &World) -> u32 {
        w.count
    }
    fn news(w: &World, after: u32, out: &mut Vec<Named>) {
        out.extend((after + 1..=w.count).map(|n| Named(n as u8)));
    }
}

const DT: f32 = 1.0 / 60.0;

/// A server with one room, and what it answers in place of one.
struct Server {
    room: Served<Game, 2>,
    now: i64,
    refuses: Option<i32>,
}

impl Server {
    fn new() -> Self {
        mock::reset();
        mock::with(|h| h.caps.net = true);
        let mut room = Served::new();
        room.open(1);
        Server {
            room,
            now: 0,
            refuses: None,
        }
    }

    /// Answers all the page has asked, as `vy-room` would.
    fn answers(&mut self, table: &mut Table<Game, 2>) {
        let asked: Vec<(i32, String, Vec<u8>)> = mock::with(|h| {
            let new = h.fetches.iter().filter(|f| f.answer.is_none());
            new.map(|f| (f.id, f.url.clone(), f.body.clone())).collect()
        });
        for (id, url, body) in asked {
            let what = url.rsplit('/').next().unwrap();
            let mut write = |bytes: &[u8]| {
                let to = self
                    .room
                    .alloc(bytes.len() as i32)
                    .expect("room for a question");
                to.copy_from_slice(bytes);
                bytes.len()
            };
            let (status, said) = match (self.refuses, what) {
                (Some(status), _) => (status, Vec::new()),
                (_, "join") => {
                    assert_eq!(url, "http://localhost:8080/_vy/room/game/join");
                    let n = usize::from(body[0]);
                    let len = write(&body[1 + n..]);
                    match self.room.join(self.now, len) {
                        -1 => (503, Vec::new()),
                        seat => {
                            let mut said = std::vec![seat as u8 + 40; TICKET];
                            said.extend_from_slice(&[seat as u8, 4]);
                            said.extend_from_slice(b"KULL");
                            (200, said)
                        }
                    }
                }
                (_, "sync") => {
                    let len = write(&body[TICKET..]);
                    let slot = i32::from(body[0]) - 40;
                    (200, self.room.sync(self.now, slot, len).to_vec())
                }
                (_, "leave") => {
                    self.room.leave(self.now, i32::from(body[0]) - 40);
                    (200, Vec::new())
                }
                (_, "nonce") => {
                    assert_eq!(body, [1]);
                    let mut said = std::vec![1u8];
                    said.extend_from_slice(&[7; NONCE]);
                    (200, said)
                }
                (_, "who") => {
                    assert_eq!(body[TICKET..TICKET + NONCE], [7; NONCE]);
                    assert_eq!(&body[TICKET + NONCE..], b"signed");
                    let mut who = std::vec![9u8; 16];
                    who.extend_from_slice("Åsa".as_bytes());
                    let len = write(&who);
                    self.room.who(self.now, i32::from(body[0]) - 40, len);
                    (200, Vec::new())
                }
                other => panic!("{other:?}"),
            };
            mock::with(|h| h.answer_fetch(id, said));
            let done = Event::FetchDone {
                request: id,
                status,
                bytes: 0,
            };
            table.event(&done);
        }
    }

    /// `frames` of them at sixty a second, the page asking for `ask`.
    fn plays(&mut self, table: &mut Table<Game, 2>, frames: u32, ask: Ask) {
        for _ in 0..frames {
            self.now += 17;
            table.frame(DT, false, |_| ask);
            self.answers(table);
        }
    }
}

const RIGHT: Ask = Ask {
    way: 1,
    strikes: false,
};
const STILL: Ask = Ask {
    way: 0,
    strikes: false,
};

/// Alone nothing goes over a wire, and the same calls play the same game.
#[test]
fn one_plays_alone_with_the_same_calls() {
    mock::reset();
    let mut table = Table::<Game, 2>::new("game");
    assert_eq!(
        (table.seat(), table.me(), table.code()),
        (Seat::Alone, 0, "")
    );
    let mut strikes = true;
    for _ in 0..30 {
        table.frame(DT, false, |_| Ask {
            way: 1,
            strikes: core::mem::take(&mut strikes),
        });
    }
    assert!((29..=30).contains(&table.world().at[0]));
    assert_eq!(table.news(), [Named(1)]);
    assert!(table.news().is_empty() && table.order(Order::Sign(4)));
    assert_eq!(table.world().sign, 4);
    // While a place is read in the world stands still, and after a long
    // stop it goes on from where it was.
    let at = table.world().at[0];
    table.frame(DT, true, |_| RIGHT);
    assert_eq!(table.world().at[0], at);
    table.frame(30.0, false, |_| RIGHT);
    assert!(table.world().at[0] <= at + 7);
    assert!(mock::with(|h| h.fetches.is_empty()));
}

/// Two pages come to one room, see each other, and each thing that happens
/// is told of once.
#[test]
fn two_pages_are_in_the_same_world() {
    let mut server = Server::new();
    let mut a = Table::<Game, 2>::new("game");
    a.joins("KULL", b"Bo").unwrap();
    assert_eq!(a.seat(), Seat::Joins);
    server.plays(&mut a, 5, STILL);
    assert_eq!((a.seat(), a.code(), a.me()), (Seat::Plays, "KULL", 0));
    assert_eq!(a.world().name[0], "Bo");
    let mut b = Table::<Game, 2>::new("game");
    b.joins("", b"My").unwrap();
    server.plays(&mut b, 5, STILL);
    assert_eq!((b.seat(), b.me()), (Seat::Plays, 1));
    // A third has no seat, and says so.
    let mut c = Table::<Game, 2>::new("game");
    c.joins("", b"").unwrap();
    server.plays(&mut c, 2, STILL);
    assert_eq!(c.seat(), Seat::Lost(Why::Full));
    // One walks and strikes; it is seen at once there, and then by the other.
    let before = a.world().at[0];
    a.frame(DT * 1.01, false, |_| Ask {
        way: 1,
        strikes: true,
    });
    assert_eq!(a.world().at[0], before + 1);
    assert!(a.news().is_empty(), "a guess is no news");
    server.answers(&mut a);
    server.plays(&mut a, 40, RIGHT);
    // Standing still, or the other's guess is that one goes on.
    server.plays(&mut a, 20, STILL);
    server.plays(&mut b, 40, STILL);
    assert_eq!(b.world().at[0], server.room_at(0));
    assert!(b.world().at[0] > 30);
    assert_eq!(
        (a.news(), b.news()),
        (std::vec![Named(1)], std::vec![Named(1)])
    );
    assert!(a.order(Order::Sign(9)));
    server.plays(&mut a, 10, STILL);
    server.plays(&mut b, 10, STILL);
    assert_eq!((a.world().sign, b.world().sign), (9, 9));
    // Out by the door: the other sees it, and one is alone again.
    a.alone(0, b"");
    server.answers(&mut a);
    server.plays(&mut b, 10, STILL);
    assert_eq!(b.world().here, [false, true]);
    assert_eq!((a.seat(), a.world().at), (Seat::Alone, [0, 0]));
    // Every answer was read: the host holds none for a page that forgot it.
    let mine = |h: &mut mock::MockHost| h.fetches.iter().filter(|f| f.answer.is_some()).count();
    assert_eq!(mock::with(mine), 0);
}

impl Server {
    /// Where the one in `seat` is, by the room's own word.
    fn room_at(&mut self, seat: usize) -> i32 {
        let mut one = Mirror::<Game, 2>::first();
        self.room
            .alloc(one.len() as i32)
            .unwrap()
            .copy_from_slice(&one);
        one = self.room.sync(self.now, 0, one.len()).to_vec();
        let (_, world) = Mirror::<Game, 2>::new(&one).ok().unwrap();
        world.at[seat]
    }
}

/// A seat that is gone: the page goes back by itself and has what it left,
/// and when it is lost again at once the player is told.
#[test]
fn a_lost_seat_is_taken_again_once() {
    let mut server = Server::new();
    let mut table = Table::<Game, 2>::new("game");
    table.joins("KULL", b"Bo").unwrap();
    server.plays(&mut table, 30, RIGHT);
    let at = table.world().at[0];
    assert!(at > 10);
    // The server let go of it: every question is answered 410.
    server.room.leave(server.now, 0);
    server.refuses = Some(410);
    for _ in 0..4 {
        if table.seat() == Seat::Plays {
            table.frame(DT, false, |_| STILL);
            server.answers(&mut table);
        }
    }
    assert_eq!(table.seat(), Seat::Joins);
    server.refuses = None;
    server.plays(&mut table, 10, STILL);
    assert_eq!(table.seat(), Seat::Plays);
    assert!(
        (table.world().at[0] - at).abs() <= 8,
        "{} of {at}",
        table.world().at[0]
    );
    server.refuses = Some(410);
    server.plays(&mut table, 5, STILL);
    assert_eq!(table.seat(), Seat::Lost(Why::Dropped));
}

/// What does not go is said with why, and a page without `net` asks
/// nothing.
#[test]
fn why_one_did_not_come_in() {
    for (status, why) in [
        (404, Why::NoRooms),
        (503, Why::Full),
        (-9, Why::Silent),
        (429, Why::Status(429)),
        (200, Why::Status(200)),
    ] {
        let mut server = Server::new();
        server.refuses = Some(status);
        let mut table = Table::<Game, 2>::new("game");
        table.joins("", b"").unwrap();
        server.answers(&mut table);
        assert_eq!(table.seat(), Seat::Lost(why));
        assert!(!table.order(Order::Sign(1)));
    }
    mock::reset();
    let mut table = Table::<Game, 2>::new("game");
    assert_eq!(table.joins("too-long-", b""), Err(VyError::Arg));
    assert_eq!(table.joins("a b", b""), Err(VyError::Arg));
    assert_eq!(table.seat(), Seat::Alone);
    table.joins("", b"").unwrap();
    assert_eq!(table.seat(), Seat::Lost(Why::Denied));
}

/// A room of another version is told of with its number.
#[test]
fn another_version_is_told_of() {
    let mut server = Server::new();
    let mut table = Table::<Game, 2>::new("game");
    table.joins("", b"").unwrap();
    server.answers(&mut table);
    table.frame(DT, false, |_| STILL);
    let id = mock::with(|h| h.fetches.last().unwrap().id);
    mock::with(|h| h.answer_fetch(id, std::vec![4, 0, 0]));
    assert!(table.event(&Event::FetchDone {
        request: id,
        status: 200,
        bytes: 3
    }));
    assert_eq!(table.seat(), Seat::Lost(Why::Version(4)));
    // Someone else's request is not the table's.
    assert!(!table.event(&Event::FetchDone {
        request: 9_999,
        status: 200,
        bytes: 0
    }));
}

/// The room hears whose account it is, by the server's word, and a no is a
/// guest who plays on.
#[test]
fn the_room_is_told_who_the_player_is() {
    for says_yes in [true, false] {
        let mut server = Server::new();
        mock::with(|h| h.caps.identity = true);
        let mut table = Table::<Game, 2>::new("game");
        table.says_who();
        table.joins("", b"guest").unwrap();
        server.plays(&mut table, 4, STILL);
        let Says::Signs(request, _) = table.says else {
            panic!("it asked for no signature");
        };
        let assertion = if says_yes {
            Ok(&b"signed"[..])
        } else {
            Err(VyError::Denied)
        };
        assert!(table.event(&Event::IdSigned { request, assertion }));
        server.plays(&mut table, 10, STILL);
        assert_eq!(table.is_known(), says_yes);
        assert_eq!(
            table.world().name[0],
            if says_yes { "Åsa" } else { "guest" }
        );
        assert_eq!(table.seat(), Seat::Plays);
    }
}

/// Pressed twice, or gone before the first answer came: the seat one did not
/// wait for is given back, and what was in it goes along.
#[test]
fn a_seat_nobody_waited_for_is_given_back() {
    let mut server = Server::new();
    let mut table = Table::<Game, 2>::new("game");
    table.joins("", b"one").unwrap();
    table.joins("", b"one").unwrap();
    server.plays(&mut table, 10, STILL);
    assert_eq!(table.seat(), Seat::Plays);
    let here = table.world().here;
    assert_eq!(here.iter().filter(|h| **h).count(), 1, "{here:?}");
    // There is room for another.
    let mut other = Table::<Game, 2>::new("game");
    other.joins("", b"two").unwrap();
    server.plays(&mut other, 10, STILL);
    assert_eq!(other.seat(), Seat::Plays);
}

/// What the service could not do just then is done a little later, and an old
/// signature is still the table's.
#[test]
fn who_one_is_is_said_again_when_nothing_answered() {
    let mut server = Server::new();
    mock::with(|h| h.caps.identity = true);
    let mut table = Table::<Game, 2>::new("game");
    table.joins("", b"guest").unwrap();
    server.plays(&mut table, 4, STILL);
    table.says_who();
    server.refuses = Some(503);
    server.plays(&mut table, 1, STILL);
    server.refuses = None;
    assert!(matches!(table.says, Says::Wants(wait) if wait > 1.0));
    server.plays(&mut table, 200, STILL);
    let Says::Signs(old, _) = table.says else {
        panic!("it did not ask again")
    };
    // It moves to another room meanwhile.
    table.joins("AB", b"guest").unwrap();
    let assertion: Result<&[u8], VyError> = Ok(b"signed");
    assert!(table.event(&Event::IdSigned {
        request: old,
        assertion
    }));
    assert!(!table.event(&Event::IdSigned {
        request: old,
        assertion
    }));
}

/// A room that answers with what is no world is left, and says so.
#[test]
fn a_room_without_a_world_is_left() {
    let mut server = Server::new();
    let mut table = Table::<Game, 2>::new("game");
    table.joins("", b"one").unwrap();
    server.plays(&mut table, 4, STILL);
    assert_eq!(table.seat(), Seat::Plays);
    assert!(table.order(Order::Sign(3)));
    for _ in 0..200 {
        table.frame(DT, false, |_| STILL);
        let asked: Vec<i32> = mock::with(|h| {
            let new = h.fetches.iter().filter(|f| f.answer.is_none());
            new.map(|f| f.id).collect()
        });
        for id in asked {
            mock::with(|h| h.answer_fetch(id, std::vec![3, 0, 0]));
            table.event(&Event::FetchDone {
                request: id,
                status: 200,
                bytes: 3,
            });
        }
    }
    assert_eq!(table.seat(), Seat::Lost(Why::Broken));
}

/// Back in a room that is full of one's own old seat: it waits until the
/// server has let go of that.
#[test]
fn one_who_comes_back_to_a_full_room_waits_a_little() {
    let mut server = Server::new();
    let mut table = Table::<Game, 2>::new("game");
    table.joins("", b"one").unwrap();
    server.plays(&mut table, 4, STILL);
    // The seat is lost, and the room says that it is full for a while.
    server.refuses = Some(410);
    while table.seat() == Seat::Plays {
        server.plays(&mut table, 1, STILL);
    }
    server.refuses = Some(503);
    server.plays(&mut table, 300, STILL);
    assert_eq!(table.seat(), Seat::Joins);
    server.refuses = None;
    server.plays(&mut table, 120, STILL);
    assert_eq!(table.seat(), Seat::Plays);
    // One who never was there is told at once.
    let mut other = Table::<Game, 2>::new("game");
    other.joins("", b"two").unwrap();
    server.refuses = Some(503);
    server.plays(&mut other, 3, STILL);
    assert_eq!(other.seat(), Seat::Lost(Why::Full));
}
