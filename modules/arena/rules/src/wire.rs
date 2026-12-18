//! What a page and its room say to each other, as bytes.
//!
//! A page's question is where its player looks and then what the player
//! asks for that the room has not taken yet ([`Input`], each with its
//! number). The room's answer is the whole room as the player may see it:
//! where each figure was and how it walks, not where it is, so the page
//! works out the rest for whatever moment it draws; and the latest
//! happenings. Little-endian, times as `u32` milliseconds since the room
//! opened.

use crate::drops::{Drop, DROPS};
use crate::flag::Flag;
use crate::geo::{Body, Solid, Want};
use crate::motion::Motion;
use crate::nade::{Cloud, Fire, Landmine, Nade, CLOUDS, FIRES, FREE, KINDS, MINE, MINES, NADES};
use crate::race::{Oil, Race, BIKES, COUNT_BOXES, COUNT_COINS, OILS};
use crate::storm::Storm;
use crate::{Blocks, Course, Hap, Input, Phase, Setup, State, BLOCKS, HAPS, NAME, NOBODY, SLOTS};

/// The version of both layouts, their first byte. (11 since a view may
/// carry 64 weapons on the ground, Arena 13: a page that reads 48 at most
/// leaves the room as one of another version, and is not left with
/// answers it cannot read. 12 since it carries the fires of napalm and a
/// fourth grenade, Arena 14. 13 since weapon 11 is the grenade launcher
/// and grenade kind 4 its round, 14 since map 10 is Staden, Arena 18,
/// and 15 since a view may carry 80 things on the ground, Staden's bikes
/// among them, each with its `mag` and `spare` (a bike's way and paint),
/// and a figure's hand may be its bike, Arena 19. 16 since the maps are
/// three, Kanalen, Varvet and Staden, numbered 0, 1 and 2, later in Arena
/// 19: a page of 15 would draw another map than the room plays. 17 since
/// a move may ask for a sprint and a figure carries its breath, Arena
/// 20. 18 since a slide is asked for with two quick presses of the duck,
/// a flag of the move, Arena 21. 19 since an answer says what breaks and
/// is gone, Arena 22. 20 since a view says each team's faction and the
/// abilities, Arena 23. 21 since the mines are the fifth grenade, and a
/// view carries those its player may know of, Arena 24. 22 since a
/// grenade may be a bike rolling on by itself, its paint in `v.2`: a page
/// of 21 would draw it as a grenade. 23 since weapons 12 to 15 are the
/// factions' own, and grenade kind 9 a staff's bolt, Arena 25. 24 since
/// a view says where the flag is and who carries it, and when its player
/// comes back, Arena 26. 25 since a player's own part says whether it
/// carries explosive, its hand may hold it (8), and what lies may be
/// explosive set (kind 10), Arena 27. 26 since map 4 is Fabriken, which a
/// page of 25 does not have, Arena 28. 27 since map 5 is Djungeln,
/// Arena 29. 28 since map 6 is Fjället, Arena 30. 29 since map 7 is
/// Skärgården, Arena 31. 30 since a room has twelve places, game 4 is
/// the race and map 8 Virveln, a view of a race says where each bike is
/// in it, and a page says which seat its player wants, Arena 32. 31 since
/// map 9 is Lavinen, where the bikes are skis, and a view of a race says
/// each bike's pace by the slope, Arena 33. 32 since a view of a race
/// says where each sits by the place it came in at, as a person may go
/// over to another bike, and happening 8 of a race is that, Arena 34.)
pub const VERSION: u8 = 32;
/// The first byte of what a page says of its player when it comes in,
/// when the page also says what the player wants the room to play: the
/// four bytes of a [`Setup`] follow it, and then the name. Without it
/// the whole is the name (no name begins with this byte).
pub const JOIN_SETUP: u8 = 1;
/// The same for a public room: one that plays what its first player
/// asked for, and has no host (`State::public`).
pub const JOIN_OPEN: u8 = 2;
/// The most bytes an answer has. (6 144 since a view may carry 80
/// things on the ground, Arena 19; 4 096 before.)
pub const MAX_VIEW: usize = 6144;
/// The most bytes of a question that are read.
pub const MAX_ASK: usize = 480;
/// Happenings an answer carries: the latest.
pub const VIEW_HAPS: usize = 24;

const NEVER32: u32 = u32::MAX;

pub mod ask {
    pub const MOVE: u8 = 1;
    pub const SHOT: u8 = 2;
    pub const RELOAD: u8 = 3;
    pub const HAND: u8 = 4;
    pub const SCOPE: u8 = 5;
    pub const BUY: u8 = 6;
    pub const SETUP: u8 = 7;
    pub const TAKE: u8 = 8;
    pub const DROP: u8 = 9;
    pub const PICK: u8 = 10;
    pub const RESTART: u8 = 11;
    pub const BUILD: u8 = 12;
    pub const ABILITY: u8 = 13;
}

/// What a faction's ability does to a figure now (Arena 23): a bit
/// each.
pub mod fx {
    /// An infiltrator in its shadow.
    pub const SHADOW: u8 = 1;
    /// Tougher for a war cry.
    pub const TOUGH: u8 = 2;
    /// Shown through walls to the other team by its scan.
    pub const SCANNED: u8 = 4;
}

pub mod flag {
    pub const ALIVE: u8 = 1;
    pub const BOT: u8 = 2;
    pub const TEAM: u8 = 4;
    pub const SCOPED: u8 = 8;
    pub const RELOADING: u8 = 16;
    pub const HELMET: u8 = 32;
    pub const WALKING: u8 = 64;
    pub const MOVING: u8 = 128;
}

/// A name as the room keeps it: at most [`NAME`] bytes of letters,
/// digits, spaces and a few signs, whole characters only. What follows
/// bytes that are no text is not part of the name. The count of bytes
/// written to `out`.
pub fn clean_name(name: &[u8], out: &mut [u8; NAME]) -> usize {
    let text = match core::str::from_utf8(name) {
        Ok(text) => text,
        Err(e) => core::str::from_utf8(&name[..e.valid_up_to()]).unwrap_or(""),
    };
    let mut n = 0;
    for c in text.trim().chars() {
        let ok = c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.');
        if !ok {
            continue;
        }
        let len = c.len_utf8();
        if n + len > NAME {
            break;
        }
        c.encode_utf8(&mut out[n..n + len]);
        n += len;
    }
    n
}

fn time32(t: i64) -> u32 {
    if t == i64::MAX {
        NEVER32
    } else {
        t.clamp(0, i64::from(NEVER32 - 1)) as u32
    }
}

fn time64(t: u32) -> i64 {
    if t == NEVER32 {
        i64::MAX
    } else {
        i64::from(t)
    }
}

/// Writes little-endian numbers into a buffer, and notes when it is full.
pub struct Out<'a> {
    buf: &'a mut [u8],
    pub n: usize,
    pub full: bool,
}

impl<'a> Out<'a> {
    pub fn new(buf: &'a mut [u8]) -> Self {
        Out {
            buf,
            n: 0,
            full: false,
        }
    }

    pub fn bytes(&mut self, b: &[u8]) {
        if self.n + b.len() > self.buf.len() {
            self.full = true;
            return;
        }
        self.buf[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }

    pub fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    pub fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn i16(&mut self, v: i16) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }
}

/// Reads what [`Out`] writes; `None` past the end.
pub struct In<'a> {
    buf: &'a [u8],
    at: usize,
}

impl<'a> In<'a> {
    pub fn new(buf: &'a [u8]) -> Self {
        In { buf, at: 0 }
    }

    pub fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.buf.get(self.at..self.at + n)?;
        self.at += n;
        Some(b)
    }
    pub fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }
    pub fn u16(&mut self) -> Option<u16> {
        Some(u16::from_le_bytes(self.bytes(2)?.try_into().ok()?))
    }
    pub fn i16(&mut self) -> Option<i16> {
        Some(i16::from_le_bytes(self.bytes(2)?.try_into().ok()?))
    }
    pub fn u32(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }
    pub fn i32(&mut self) -> Option<i32> {
        Some(i32::from_le_bytes(self.bytes(4)?.try_into().ok()?))
    }
    pub fn done(&self) -> bool {
        self.at == self.buf.len()
    }
}

/// The seat a page asks for its player in a race, in bits 2 and 3 of a
/// setup's last byte when it comes in (Arena 32): 0 either, 1 a rider's,
/// 2 a passenger's (`State::join_seat`).
pub const SEAT_SHIFT: u8 = 2;

/// A setup as four bytes: the game, the map, the bots' level, and
/// whether bots fill the teams.
pub fn setup_bytes(s: Setup) -> [u8; 4] {
    [
        s.mode,
        s.map,
        s.bots,
        u8::from(s.fill) | u8::from(s.takeover) << 1,
    ]
}

/// The setup four bytes say, made a choice where they are none.
pub fn setup_of(b: &[u8]) -> Setup {
    Setup {
        mode: b.first().copied().unwrap_or(0),
        map: b.get(1).copied().unwrap_or(crate::ANY_MAP),
        bots: b.get(2).copied().unwrap_or(1),
        fill: b.get(3).copied().unwrap_or(3) & 1 != 0,
        takeover: b.get(3).copied().unwrap_or(3) & 2 != 0,
    }
    .clean()
}

/// What a page says of its player when it comes in: what the player
/// wants the room to play, and the name. The count of bytes written.
pub fn write_join(setup: Setup, open: bool, name: &[u8], out: &mut [u8]) -> usize {
    write_join_seat(setup, open, 0, name, out)
}

/// The same, with the seat the player wants in a race ([`SEAT_SHIFT`]).
pub fn write_join_seat(setup: Setup, open: bool, seat: u8, name: &[u8], out: &mut [u8]) -> usize {
    let mut w = Out::new(out);
    w.u8(if open { JOIN_OPEN } else { JOIN_SETUP });
    let mut b = setup_bytes(setup);
    b[3] |= (seat & 3) << SEAT_SHIFT;
    w.bytes(&b);
    w.bytes(name);
    if w.full {
        0
    } else {
        w.n
    }
}

/// What a page said of its player: the setup, if it gave one, and the
/// name as given.
pub fn read_join(buf: &[u8]) -> (Option<Setup>, &[u8]) {
    match buf {
        [JOIN_SETUP | JOIN_OPEN, rest @ ..] if rest.len() >= 4 => {
            (Some(setup_of(&rest[..4])), &rest[4..])
        }
        _ => (None, buf),
    }
}

/// The seat a page asked for its player ([`SEAT_SHIFT`]): 0 when it said
/// none.
pub fn join_seat(buf: &[u8]) -> u8 {
    match buf {
        [JOIN_SETUP | JOIN_OPEN, rest @ ..] if rest.len() >= 4 => (rest[3] >> SEAT_SHIFT) & 3,
        _ => 0,
    }
}

/// Whether a page asked for a public room ([`JOIN_OPEN`]).
pub fn join_is_open(buf: &[u8]) -> bool {
    matches!(buf, [JOIN_OPEN, rest @ ..] if rest.len() >= 4)
}

/// The pitch of a question from a page that does not know yet which way
/// its figure looks: it says no aim, and the room keeps the figure's.
pub const NO_AIM: i16 = i16::MIN;

/// Write a question: where the player looks, then the inputs.
pub fn write_ask(aim: (u16, i16), inputs: &[Input], out: &mut [u8]) -> usize {
    let mut w = Out::new(out);
    w.u8(VERSION);
    w.u16(aim.0);
    w.i16(aim.1);
    let mut count = 0u8;
    let count_at = w.n;
    w.u8(0);
    for input in inputs {
        let before = w.n;
        match *input {
            Input::Move {
                seq,
                t,
                dir,
                moving,
                walking,
                duck,
                jump,
                sprint,
                slide,
            } => {
                w.u8(ask::MOVE);
                w.u16(seq);
                w.u32(time32(t));
                w.u8(dir);
                w.u8(u8::from(moving)
                    | u8::from(walking) << 1
                    | u8::from(duck) << 2
                    | u8::from(jump) << 3
                    | u8::from(sprint) << 4
                    | u8::from(slide) << 5);
            }
            Input::Shot {
                seq,
                t,
                yaw,
                pitch,
                force,
            } => {
                w.u8(ask::SHOT);
                w.u16(seq);
                w.u32(time32(t));
                w.u16(yaw);
                w.i16(pitch);
                w.u8(force);
            }
            Input::Reload { seq } => {
                w.u8(ask::RELOAD);
                w.u16(seq);
            }
            Input::Hand { seq, slot } => {
                w.u8(ask::HAND);
                w.u16(seq);
                w.u8(slot);
            }
            Input::Scope { seq, on } => {
                w.u8(ask::SCOPE);
                w.u16(seq);
                w.u8(u8::from(on));
            }
            Input::Buy { seq, item } => {
                w.u8(ask::BUY);
                w.u16(seq);
                w.u8(item);
            }
            Input::Setup { seq, setup } => {
                w.u8(ask::SETUP);
                w.u16(seq);
                w.bytes(&setup_bytes(setup));
            }
            Input::Take { seq, slot } => {
                w.u8(ask::TAKE);
                w.u16(seq);
                w.u8(slot);
            }
            Input::Drop { seq } => {
                w.u8(ask::DROP);
                w.u16(seq);
            }
            Input::Pick { seq, id } => {
                w.u8(ask::PICK);
                w.u16(seq);
                w.u16(id);
            }
            Input::Restart { seq } => {
                w.u8(ask::RESTART);
                w.u16(seq);
            }
            Input::Build { seq, t, on } => {
                w.u8(ask::BUILD);
                w.u16(seq);
                w.u32(time32(t));
                w.u8(u8::from(on));
            }
            Input::Ability { seq, yaw, pitch } => {
                w.u8(ask::ABILITY);
                w.u16(seq);
                w.u16(yaw);
                w.i16(pitch);
            }
            Input::Aim { .. } => continue,
        }
        if w.full {
            // What does not fit is asked next time.
            w.full = false;
            w.n = before;
            break;
        }
        count += 1;
        if count == u8::MAX {
            break;
        }
    }
    let n = w.n;
    if n > count_at {
        out[count_at] = count;
    }
    n
}

/// Read a question and hand each input to `apply`, the aim last. False
/// when it is not a question of this version; what was read up to a
/// fault has been applied.
pub fn read_ask(buf: &[u8], mut apply: impl FnMut(Input)) -> bool {
    let mut r = In::new(buf);
    let Some(VERSION) = r.u8() else {
        return false;
    };
    let (Some(yaw), Some(pitch), Some(count)) = (r.u16(), r.i16(), r.u8()) else {
        return false;
    };
    for _ in 0..count {
        let Some(kind) = r.u8() else {
            return false;
        };
        let Some(seq) = r.u16() else {
            return false;
        };
        let input = match kind {
            ask::MOVE => {
                let (Some(t), Some(dir), Some(flags)) = (r.u32(), r.u8(), r.u8()) else {
                    return false;
                };
                Input::Move {
                    seq,
                    t: time64(t),
                    dir,
                    moving: flags & 1 != 0,
                    walking: flags & 2 != 0,
                    duck: flags & 4 != 0,
                    jump: flags & 8 != 0,
                    sprint: flags & 16 != 0,
                    slide: flags & 32 != 0,
                }
            }
            ask::SHOT => {
                let (Some(t), Some(yaw), Some(pitch), Some(force)) =
                    (r.u32(), r.u16(), r.i16(), r.u8())
                else {
                    return false;
                };
                Input::Shot {
                    seq,
                    t: time64(t),
                    yaw,
                    pitch,
                    force,
                }
            }
            ask::RELOAD => Input::Reload { seq },
            ask::HAND => match r.u8() {
                Some(slot) => Input::Hand { seq, slot },
                None => return false,
            },
            ask::SCOPE => match r.u8() {
                Some(on) => Input::Scope { seq, on: on != 0 },
                None => return false,
            },
            ask::BUY => match r.u8() {
                Some(item) => Input::Buy { seq, item },
                None => return false,
            },
            ask::SETUP => match r.bytes(4) {
                Some(b) => Input::Setup {
                    seq,
                    setup: setup_of(b),
                },
                None => return false,
            },
            ask::TAKE => match r.u8() {
                Some(slot) => Input::Take { seq, slot },
                None => return false,
            },
            ask::DROP => Input::Drop { seq },
            ask::RESTART => Input::Restart { seq },
            ask::ABILITY => match (r.u16(), r.i16()) {
                (Some(yaw), Some(pitch)) => Input::Ability { seq, yaw, pitch },
                _ => return false,
            },
            ask::BUILD => match (r.u32(), r.u8()) {
                (Some(t), Some(on)) => Input::Build {
                    seq,
                    t: time64(t),
                    on: on != 0,
                },
                _ => return false,
            },
            ask::PICK => match r.u16() {
                Some(id) => Input::Pick { seq, id },
                None => return false,
            },
            _ => return false,
        };
        apply(input);
    }
    if pitch != NO_AIM {
        apply(Input::Aim { yaw, pitch });
    }
    r.done()
}

/// One figure as an answer gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureView {
    pub present: bool,
    pub flags: u8,
    pub name: [u8; NAME],
    pub name_len: u8,
    pub hp: u8,
    pub armour: u8,
    pub money: u16,
    pub kills: u8,
    pub deaths: u8,
    pub assists: u8,
    /// Health taken from the other team this round and this match, and
    /// the rounds of this match it was the most valuable player of.
    pub dmg_round: u16,
    pub dmg_match: u16,
    pub mvps: u8,
    /// Those it put out this round.
    pub kills_round: u8,
    /// The health its grenades took from the other team this match.
    pub nade_match: u16,
    /// The make of its knife (`weapons::blade`).
    pub blade: u8,
    pub primary: u8,
    pub secondary: u8,
    pub hand: u8,
    pub yaw: u16,
    pub pitch: i16,
    pub course: Course,
    pub dir: u8,
    /// How it runs, and whether its player asks it to sprint (Arena 20).
    pub motion: Motion,
    pub sprint: bool,
    /// What its faction's ability does to it now ([`fx`], Arena 23).
    pub fx: u8,
    /// Its bike in a race, its place's (`race::bike_of`, Arena 32), else
    /// [`NOBODY`]: its team there.
    pub bike: u8,
}

impl FigureView {
    pub const EMPTY: FigureView = FigureView {
        present: false,
        flags: 0,
        name: [0; NAME],
        name_len: 0,
        hp: 0,
        armour: 0,
        money: 0,
        kills: 0,
        deaths: 0,
        assists: 0,
        dmg_round: 0,
        dmg_match: 0,
        mvps: 0,
        kills_round: 0,
        nade_match: 0,
        blade: 0,
        primary: crate::weapons::NONE,
        secondary: crate::weapons::NONE,
        hand: 2,
        yaw: 0,
        pitch: 0,
        course: Course::EMPTY,
        dir: 0,
        motion: Motion::REST,
        sprint: false,
        fx: 0,
        bike: NOBODY,
    };

    pub fn has(&self, f: u8) -> bool {
        self.flags & f != 0
    }
    pub fn alive(&self) -> bool {
        self.has(flag::ALIVE)
    }
    pub fn team(&self) -> u8 {
        if self.bike != NOBODY {
            self.bike
        } else {
            u8::from(self.has(flag::TEAM))
        }
    }
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..usize::from(self.name_len)]).unwrap_or("")
    }
    /// The weapon in its hand.
    pub fn weapon(&self) -> u8 {
        match self.hand {
            0 => self.primary,
            1 => self.secondary,
            h if crate::weapons::rides(h) => crate::weapons::BIKE,
            _ => crate::weapons::KNIFE,
        }
    }

    /// Whether it rides a bike (Arena 19).
    pub fn riding(&self) -> bool {
        crate::weapons::rides(self.hand)
    }
}

/// What only the player's own figure is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mine {
    pub mag: [u8; 2],
    pub spare: [u8; 2],
    pub ready: i64,
    pub next_shot: i64,
    pub reload_end: i64,
    pub burst: u8,
    pub last_shot: i64,
    pub shots: u16,
    pub settled: i64,
    pub may_buy: bool,
    /// The grenades carried, and from when until when the player is
    /// blinded.
    pub nades: [u8; KINDS],
    /// The explosive carried (Arena 27).
    pub c4: u8,
    pub blind_t: i64,
    pub blind: i64,
    /// The barricade the player is building and since when, and the one it
    /// may build where it stands; each by its number, or
    /// [`crate::NO_BUILD`] (Arena 22).
    pub build: u8,
    pub build_t0: i64,
    pub may_build: u8,
    /// When the player's faction's ability is ready (Arena 23).
    pub ability_ready: i64,
}

impl Mine {
    pub const EMPTY: Mine = Mine {
        mag: [0; 2],
        spare: [0; 2],
        ready: 0,
        next_shot: 0,
        reload_end: i64::MAX,
        burst: 0,
        last_shot: 0,
        shots: 0,
        settled: 0,
        may_buy: false,
        nades: [0; KINDS],
        c4: 0,
        blind_t: 0,
        blind: 0,
        build: crate::NO_BUILD,
        build_t0: 0,
        may_build: crate::NO_BUILD,
        ability_ready: i64::MAX,
    };
}

/// A room as an answer gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub you: u8,
    pub now: i64,
    pub phase: Phase,
    pub phase_end: i64,
    pub round_t0: i64,
    pub round: u8,
    pub map: u8,
    pub score: [u8; 2],
    pub winner: u8,
    pub matches: u16,
    pub ack: u16,
    pub mine: Mine,
    pub fig: [FigureView; SLOTS],
    /// The number of the newest happening and one more, and the latest
    /// ones, oldest first: `haps[k]` is number `hap_seq - n_haps + k`.
    pub hap_seq: u32,
    pub haps: [Hap; VIEW_HAPS],
    pub n_haps: usize,
    /// What the room plays, and who its host is.
    pub setup: Setup,
    pub host: u8,
    /// The zone game: who attacks, how long each zone has been held (ms)
    /// and whether it is being taken.
    pub attack: u8,
    pub zone: [i32; 2],
    pub zone_up: [bool; 2],
    /// The grenades that have not gone off, the first `n_nades` of them,
    /// and the clouds of smoke (`until` 0 for none).
    pub nades: [Nade; NADES],
    pub n_nades: usize,
    /// The mines the player may know of, the first `n_mines` of them
    /// (Arena 24): its own, and its team's.
    pub mines: [Landmine; MINES],
    pub n_mines: usize,
    pub clouds: [Cloud; CLOUDS],
    /// The fires of napalm burning (`until` 0 for none).
    pub fires: [Fire; FIRES],
    /// The weapons on the ground, the first `n_drops` of them.
    pub drops: [Drop; DROPS],
    pub n_drops: usize,
    /// Where everyone is on their own: the plan of the ring, and how many
    /// woke when the game began.
    pub storm: Storm,
    pub woke: u8,
    /// What of the map that breaks is gone, a bit for each by its number,
    /// and how worn each is, in 256ths of what it takes (Arena 22).
    pub gone: u64,
    pub wear: [u8; crate::geo::MOST_BREAKS],
    /// Each team's faction for the match (Arena 23, `crate::faction`).
    pub faction: [u8; 2],
    /// The game of the flag (Arena 26): the flag, and when the player,
    /// put out, comes back (never when it stands, or does not).
    pub flag: Flag,
    pub back_at: i64,
    /// The race (Arena 32): each bike's laps, gates, boosts, slips, item
    /// and finish, and what lies on the track. Its coins and boxes that
    /// lie are back at 0, those taken at never; the shells' marks are the
    /// room's alone.
    pub race: Race,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    /// [`crate::State::may_fight`], as the room last said its phase.
    pub fn may_fight(&self) -> bool {
        matches!(self.phase, Phase::Play | Phase::RoundEnd)
    }

    pub const fn new() -> World {
        World {
            you: NOBODY,
            now: 0,
            phase: Phase::Lobby,
            phase_end: i64::MAX,
            round_t0: 0,
            round: 0,
            map: 0,
            score: [0; 2],
            winner: NOBODY,
            matches: 0,
            ack: 0,
            mine: Mine::EMPTY,
            fig: [FigureView::EMPTY; SLOTS],
            hap_seq: 0,
            haps: [Hap {
                t: 0,
                kind: 0,
                a: 0,
                b: 0,
                c: 0,
                at: (0, 0, 0),
            }; VIEW_HAPS],
            n_haps: 0,
            setup: Setup::DEFAULT,
            host: NOBODY,
            attack: 0,
            zone: [0; 2],
            zone_up: [false; 2],
            nades: [Nade::NONE; NADES],
            n_nades: 0,
            mines: [Landmine::NONE; MINES],
            n_mines: 0,
            clouds: [Cloud::NONE; CLOUDS],
            fires: [Fire::NONE; FIRES],
            drops: [Drop::NONE; DROPS],
            n_drops: 0,
            storm: Storm::NONE,
            woke: 0,
            gone: 0,
            wear: [0; crate::geo::MOST_BREAKS],
            faction: [crate::faction::NONE; 2],
            flag: Flag::NONE,
            back_at: i64::MAX,
            race: Race::NEW,
        }
    }

    /// Which end of the map `team` begins at (`State::side`).
    pub fn side(&self, team: u8) -> u8 {
        if self.setup.mode == crate::mode::ZONES {
            u8::from(team != self.attack)
        } else {
            team
        }
    }

    /// The player's own figure.
    pub fn me(&self) -> Option<&FigureView> {
        self.fig.get(usize::from(self.you)).filter(|f| f.present)
    }
}

fn phase_of(b: u8) -> Option<Phase> {
    Some(match b {
        0 => Phase::Lobby,
        1 => Phase::Freeze,
        2 => Phase::Play,
        3 => Phase::RoundEnd,
        4 => Phase::MatchEnd,
        _ => return None,
    })
}

/// What a room is now, for the list of rooms a server gives a page
/// (`room_info`, docs/multiplayer/README.md): its first byte
/// [`INFO_VERSION`], then the game, the map, the phase, the round, the
/// two teams' rounds won, and how many figures are in it, how many of
/// them are bots and how many stand. [`INFO_BYTES`] in all. (2 since
/// the maps are three and numbered anew, Arena 19: a page that reads 1
/// would name them by its own list; granskning 0090, fynd 3.)
pub const INFO_VERSION: u8 = 2;
pub const INFO_BYTES: usize = 10;

/// A room as [`write_info`] says it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Info {
    pub mode: u8,
    pub map: u8,
    pub phase: u8,
    pub round: u8,
    pub score: [u8; 2],
    pub figures: u8,
    pub bots: u8,
    pub standing: u8,
}

pub fn write_info(s: &State, out: &mut [u8; INFO_BYTES]) {
    let present = s.fig.iter().filter(|f| f.present);
    let (mut figures, mut bots, mut standing) = (0u8, 0u8, 0u8);
    for f in present {
        figures += 1;
        bots += u8::from(f.bot);
        standing += u8::from(f.alive);
    }
    // A race says the lap its first bike rides, of how many (Arena 32).
    let (round, score) = if s.race() {
        let lead = usize::from(s.race_leader()).min(BIKES - 1);
        (
            (s.race.lap[lead] + 1).min(crate::race::LAPS),
            [crate::race::LAPS, 0],
        )
    } else {
        (s.round, s.score)
    };
    *out = [
        INFO_VERSION,
        s.setup.mode,
        s.map,
        s.phase as u8,
        round,
        score[0],
        score[1],
        figures,
        bots,
        standing,
    ];
}

/// What [`write_info`] wrote; none for another version or length.
pub fn read_info(b: &[u8]) -> Option<Info> {
    if b.len() != INFO_BYTES || b[0] != INFO_VERSION {
        return None;
    }
    Some(Info {
        mode: b[1],
        map: b[2],
        phase: b[3],
        round: b[4],
        score: [b[5], b[6]],
        figures: b[7],
        bots: b[8],
        standing: b[9],
    })
}

/// Write the answer for the player at `you` ([`NOBODY`] for none), whose
/// last input the room has taken is `ack`. The count of bytes written;
/// `out` holds [`MAX_VIEW`].
pub fn write_view(s: &State, you: u8, out: &mut [u8]) -> usize {
    // The place the person sits in now: in a race the two on a bike
    // change places after every lap (`State::seat_of`).
    let you = if usize::from(you) < SLOTS {
        s.seat_of(usize::from(you)) as u8
    } else {
        you
    };
    let mut w = Out::new(out);
    w.u8(VERSION);
    w.u8(you);
    w.u32(time32(s.t));
    w.u8(s.phase as u8);
    w.u32(time32(s.phase_end));
    w.u32(time32(s.round_t0));
    w.u8(s.round);
    w.u8(s.map);
    w.u8(s.score[0]);
    w.u8(s.score[1]);
    w.u8(s.winner);
    w.u16(s.matches);
    w.bytes(&setup_bytes(s.setup));
    w.u8(s.host().map_or(NOBODY, |i| i as u8));
    w.u8(s.attack);
    w.u16(s.zone[0].clamp(0, i32::from(u16::MAX)) as u16);
    w.u16(s.zone[1].clamp(0, i32::from(u16::MAX)) as u16);
    w.u8(u8::from(s.zone_up[0]) | u8::from(s.zone_up[1]) << 1);
    // The plan of the ring, where everyone is on their own.
    w.u32(time32(s.storm.t0));
    for c in s.storm.c {
        w.i32(c.0);
        w.i32(c.1);
    }
    w.u8(s.woke);
    let me = s.fig.get(usize::from(you)).filter(|f| f.present);
    w.u16(me.map_or(0, |f| f.ack));
    match me {
        Some(f) => {
            w.u8(f.mag[0]);
            w.u8(f.mag[1]);
            w.u8(f.spare[0]);
            w.u8(f.spare[1]);
            w.u32(time32(f.ready));
            w.u32(time32(f.next_shot));
            w.u32(time32(f.reload_end));
            w.u8(f.burst);
            w.u32(time32(f.last_shot));
            w.u16(f.shots);
            w.u32(time32(f.settled));
            w.u8(u8::from(s.may_buy(usize::from(you))));
            // One bit for each grenade, and two for how many mines.
            // (Bit 6: a chemist's second napalm, Arena 25.)
            w.u8(f.nades[0].min(1)
                | f.nades[1].min(1) << 1
                | f.nades[2].min(1) << 2
                | f.nades[3].min(1) << 3
                | f.nades[usize::from(MINE)].min(3) << 4
                | u8::from(f.nades[3] >= 2) << 6
                | f.c4.min(1) << 7);
            w.u32(time32(f.blind_t));
            w.u32(time32(f.blind));
            w.u8(f.build);
            w.u32(time32(f.build_t0));
            let may = s
                .buildable(usize::from(you))
                .map_or(crate::NO_BUILD, |(n, _)| n as u8);
            w.u8(may);
            w.u32(time32(f.ability_ready));
        }
        None => {
            w.bytes(&[0; 37]);
            w.u8(crate::NO_BUILD);
            w.u32(0);
            w.u8(crate::NO_BUILD);
            w.u32(time32(i64::MAX));
        }
    }
    let n = s.fig.iter().filter(|f| f.present).count();
    w.u8(n as u8);
    for (i, f) in s.fig.iter().enumerate() {
        if !f.present {
            continue;
        }
        w.u8(i as u8);
        let flags = if f.alive { flag::ALIVE } else { 0 }
            | if f.bot { flag::BOT } else { 0 }
            | if f.team == 1 { flag::TEAM } else { 0 }
            | if f.scoped { flag::SCOPED } else { 0 }
            | if f.reload_end != i64::MAX {
                flag::RELOADING
            } else {
                0
            }
            | if f.helmet { flag::HELMET } else { 0 }
            | if f.walking { flag::WALKING } else { 0 }
            | if f.moving { flag::MOVING } else { 0 };
        w.u8(flags);
        w.u8(f.name_len);
        w.bytes(&f.name[..usize::from(f.name_len)]);
        w.u8(f.hp);
        w.u8(f.armour);
        w.u16(f.money);
        w.u8(f.kills);
        w.u8(f.deaths);
        w.u8(f.assists);
        w.u16(f.dmg_round);
        w.u16(f.dmg_match);
        w.u8(f.mvps);
        w.u8(f.kills_round);
        w.u16(f.nade_match);
        w.u8(f.blade);
        w.u8(f.primary);
        w.u8(f.secondary);
        w.u8(f.hand);
        w.u16(f.yaw);
        w.i16(f.pitch);
        let c = f.course();
        w.u32(time32(c.t));
        w.i32(c.b.p.0);
        w.i32(c.b.p.1);
        w.i32(c.b.z);
        w.i16(c.b.vz as i16);
        w.u8(c.b.beat);
        w.u8(u8::from(c.b.air) | u8::from(c.b.ducked) << 1 | u8::from(c.w.duck) << 2);
        for d in c.w.d {
            w.i16(d.0 as i16);
            w.i16(d.1 as i16);
        }
        w.u8(c.blocks.n);
        for (b, who) in c.blocks.solids().iter().zip(c.blocks.who) {
            for v in [b.x0, b.y0, b.x1, b.y1, b.z0, b.z1] {
                w.i32(v);
            }
            w.u8(who);
        }
        w.u8(f.dir);
        // How it runs (Arena 20): its breath, and its sprint or slide.
        let m = f.motion;
        w.i16(m.stamina);
        w.u32(time32(m.since));
        w.u8(u8::from(m.sprint) | u8::from(f.sprint) << 1);
        w.u32(time32(m.slide));
        w.u8(m.slide_dir);
        // What its faction's ability does to it now (Arena 23).
        let fx = if s.shadowed(i) { fx::SHADOW } else { 0 }
            | if s.t < f.tough_until { fx::TOUGH } else { 0 }
            | if s.t < f.scanned_until {
                fx::SCANNED
            } else {
                0
            };
        w.u8(fx);
    }
    w.u8(s.nades.iter().filter(|n| n.kind != FREE).count() as u8);
    for n in s.nades.iter().filter(|n| n.kind != FREE) {
        w.u8(n.kind);
        w.u16(n.id);
        w.u8(n.by);
        w.i32(n.p.0);
        w.i32(n.p.1);
        w.i32(n.p.2);
        w.i16(n.v.0 as i16);
        w.i16(n.v.1 as i16);
        w.i16(n.v.2 as i16);
        w.u32(time32(n.step_at));
        w.u32(time32(n.fuse));
    }
    // The mines the player may know of (Arena 24): its own, and its
    // team's where there are teams; of the others', those within
    // `MINE_SEEN` of its figure standing (granskning 0100, fynd 4).
    let team = me.map(|f| f.team);
    let near = me.filter(|f| f.present && f.alive).map(|f| f.pos(s.t));
    let known = |m: &&Landmine| {
        // (In a race every mine lies in the open, Arena 32.)
        let ours = m.by == you || (!s.alone() && team == Some(m.team)) || s.race();
        let seen = near.is_some_and(|p| {
            let (dx, dy) = (i64::from(m.p.0 - p.0), i64::from(m.p.1 - p.1));
            dx * dx + dy * dy <= i64::from(crate::nade::MINE_SEEN).pow(2)
        });
        m.lies() && (ours || seen)
    };
    w.u8(s.mines.iter().filter(known).count() as u8);
    for m in s.mines.iter().filter(known) {
        w.i32(m.p.0);
        w.i32(m.p.1);
        w.i32(m.p.2);
        w.u8(m.by);
        w.u8(m.team);
        w.u32(time32(m.armed));
    }
    w.u8(s.clouds.iter().filter(|c| c.until > s.t).count() as u8);
    for c in s.clouds.iter().filter(|c| c.until > s.t) {
        w.i32(c.p.0);
        w.i32(c.p.1);
        w.i32(c.p.2);
        w.u32(time32(c.t0));
        w.u32(time32(c.until));
        w.u8(u8::from(c.gas) | c.team << 1);
    }
    w.u8(s.fires.iter().filter(|f| f.until > s.t).count() as u8);
    for f in s.fires.iter().filter(|f| f.until > s.t) {
        w.i32(f.p.0);
        w.i32(f.p.1);
        w.i32(f.p.2);
        w.u32(time32(f.t0));
        w.u32(time32(f.until));
        w.u8(f.by);
        w.u8(f.team);
    }
    w.u8(s.drops.iter().filter(|d| d.lies()).count() as u8);
    for d in s.drops.iter().filter(|d| d.lies()) {
        w.u16(d.id);
        w.u8(d.weapon);
        // (A bike's way and paint, Arena 19; a weapon's rounds.)
        w.u8(d.mag);
        w.u8(d.spare);
        w.u8(d.by);
        w.i32(d.p.0);
        w.i32(d.p.1);
        w.i32(d.p.2);
    }
    // What breaks: what is gone, and each one's wear (Arena 22).
    w.u32(s.gone as u32);
    w.u32((s.gone >> 32) as u32);
    w.u8(s.faction[0]);
    w.u8(s.faction[1]);
    // The flag, and when the player comes back (Arena 26).
    w.i32(s.flag.p.0);
    w.i32(s.flag.p.1);
    w.i32(s.flag.p.2);
    w.u8(s.flag.by);
    w.u32(time32(s.flag.since));
    w.u32(time32(me.map_or(i64::MAX, |f| f.back_at)));
    write_race(s, &mut w);
    let map = s.the_map();
    let n = map.break_ids().count();
    w.u8(n as u8);
    for (b, id) in map.break_ids() {
        let most = crate::maps::look::breaks(map.solids[id].look)
            .unwrap_or(1)
            .max(1);
        w.u8((u32::from(s.wear[b]) * 255 / u32::from(most)) as u8);
    }
    let n = (s.hap_seq as usize).min(VIEW_HAPS).min(HAPS);
    w.u32(s.hap_seq);
    w.u8(n as u8);
    for k in 0..n {
        let seq = s.hap_seq.wrapping_sub((n - k) as u32);
        let h = s.haps[seq as usize % HAPS];
        w.u32(time32(h.t));
        w.u8(h.kind);
        w.u8(h.a);
        w.u8(h.b);
        w.u8(h.c);
        w.i32(h.at.0);
        w.i32(h.at.1);
        w.i32(h.at.2);
    }
    if w.full {
        return 0;
    }
    w.n
}

/// Read an answer; `None` when it is not one of this version.
pub fn read_view(buf: &[u8]) -> Option<World> {
    let mut r = In::new(buf);
    if r.u8()? != VERSION {
        return None;
    }
    let mut world = World::new();
    world.you = r.u8()?;
    world.now = time64(r.u32()?);
    world.phase = phase_of(r.u8()?)?;
    world.phase_end = time64(r.u32()?);
    world.round_t0 = time64(r.u32()?);
    world.round = r.u8()?;
    world.map = r.u8()?;
    world.score = [r.u8()?, r.u8()?];
    world.winner = r.u8()?;
    world.matches = r.u16()?;
    world.setup = setup_of(r.bytes(4)?);
    world.host = r.u8()?;
    world.attack = r.u8()? & 1;
    world.zone = [i32::from(r.u16()?), i32::from(r.u16()?)];
    let up = r.u8()?;
    world.zone_up = [up & 1 != 0, up & 2 != 0];
    world.storm.t0 = time64(r.u32()?);
    for c in world.storm.c.iter_mut() {
        *c = (r.i32()?, r.i32()?);
    }
    world.woke = r.u8()?;
    world.ack = r.u16()?;
    // (The explosive carried is the grenades' byte's last bit, Arena 27.)
    let c4;
    world.mine = Mine {
        mag: [r.u8()?, r.u8()?],
        spare: [r.u8()?, r.u8()?],
        ready: time64(r.u32()?),
        next_shot: time64(r.u32()?),
        reload_end: time64(r.u32()?),
        burst: r.u8()?,
        last_shot: time64(r.u32()?),
        shots: r.u16()?,
        settled: time64(r.u32()?),
        may_buy: r.u8()? != 0,
        nades: {
            let b = r.u8()?;
            c4 = b >> 7;
            [
                b & 1,
                b >> 1 & 1,
                b >> 2 & 1,
                (b >> 3 & 1) + (b >> 6 & 1),
                b >> 4 & 3,
            ]
        },
        c4,
        blind_t: time64(r.u32()?),
        blind: time64(r.u32()?),
        build: r.u8()?,
        build_t0: time64(r.u32()?),
        may_build: r.u8()?,
        ability_ready: time64(r.u32()?),
    };
    let n = r.u8()?;
    for _ in 0..n {
        let i = usize::from(r.u8()?);
        let mut f = FigureView::EMPTY;
        f.present = true;
        f.flags = r.u8()?;
        f.name_len = r.u8()?.min(NAME as u8);
        let name = r.bytes(usize::from(f.name_len))?;
        f.name[..name.len()].copy_from_slice(name);
        f.hp = r.u8()?;
        f.armour = r.u8()?;
        f.money = r.u16()?;
        f.kills = r.u8()?;
        f.deaths = r.u8()?;
        f.assists = r.u8()?;
        f.dmg_round = r.u16()?;
        f.dmg_match = r.u16()?;
        f.mvps = r.u8()?;
        f.kills_round = r.u8()?;
        f.nade_match = r.u16()?;
        f.blade = r.u8()?;
        f.primary = r.u8()?;
        f.secondary = r.u8()?;
        f.hand = r.u8()?;
        f.yaw = r.u16()?;
        f.pitch = r.i16()?;
        let t = time64(r.u32()?);
        let (p, z) = ((r.i32()?, r.i32()?), r.i32()?);
        let (vz, beat, bits) = (i32::from(r.i16()?), r.u8()?, r.u8()?);
        let mut d = [(0, 0); 2];
        for step in d.iter_mut() {
            *step = (i32::from(r.i16()?), i32::from(r.i16()?));
        }
        f.course = Course {
            t,
            b: Body {
                p,
                z,
                vz,
                air: bits & 1 != 0,
                beat,
                ducked: bits & 2 != 0,
            },
            w: Want {
                d,
                duck: bits & 4 != 0,
            },
            blocks: Blocks::NONE,
        };
        for _ in 0..usize::from(r.u8()?).min(BLOCKS) {
            let mut v = [0; 6];
            for x in v.iter_mut() {
                *x = r.i32()?;
            }
            let [x0, y0, x1, y1, z0, z1] = v;
            let who = r.u8()?;
            f.course.blocks.push(
                Solid {
                    x0,
                    y0,
                    x1,
                    y1,
                    z0,
                    z1,
                    look: 0,
                },
                who,
            );
        }
        f.dir = r.u8()?;
        let stamina = r.i16()?;
        let since = time64(r.u32()?);
        let bits = r.u8()?;
        f.motion = Motion {
            stamina,
            since,
            sprint: bits & 1 != 0,
            slide: time64(r.u32()?),
            slide_dir: r.u8()?,
        };
        f.sprint = bits & 2 != 0;
        f.fx = r.u8()?;
        *world.fig.get_mut(i)? = f;
    }
    let n = usize::from(r.u8()?);
    if n > NADES {
        return None;
    }
    for k in 0..n {
        world.nades[k] = Nade {
            kind: r.u8()?,
            id: r.u16()?,
            by: r.u8()?,
            team: 0,
            p: (r.i32()?, r.i32()?, r.i32()?),
            v: (
                i32::from(r.i16()?),
                i32::from(r.i16()?),
                i32::from(r.i16()?),
            ),
            step_at: time64(r.u32()?),
            fuse: time64(r.u32()?),
        };
    }
    world.n_nades = n;
    let n = usize::from(r.u8()?);
    if n > MINES {
        return None;
    }
    for k in 0..n {
        world.mines[k] = Landmine {
            p: (r.i32()?, r.i32()?, r.i32()?),
            by: r.u8()?,
            team: r.u8()?,
            armed: time64(r.u32()?),
            since: 0,
        };
    }
    world.n_mines = n;
    let n = usize::from(r.u8()?);
    if n > CLOUDS {
        return None;
    }
    for k in 0..n {
        world.clouds[k] = Cloud {
            p: (r.i32()?, r.i32()?, r.i32()?),
            t0: time64(r.u32()?),
            until: time64(r.u32()?),
            ..Cloud::NONE
        };
        let bits = r.u8()?;
        world.clouds[k].gas = bits & 1 != 0;
        world.clouds[k].team = bits >> 1 & 1;
    }
    let n = usize::from(r.u8()?);
    if n > FIRES {
        return None;
    }
    for k in 0..n {
        world.fires[k] = Fire {
            p: (r.i32()?, r.i32()?, r.i32()?),
            t0: time64(r.u32()?),
            until: time64(r.u32()?),
            by: r.u8()?,
            team: r.u8()?,
        };
    }
    let n = usize::from(r.u8()?);
    if n > DROPS {
        return None;
    }
    for k in 0..n {
        world.drops[k] = Drop {
            id: r.u16()?,
            weapon: r.u8()?,
            mag: r.u8()?,
            spare: r.u8()?,
            by: r.u8()?,
            p: (r.i32()?, r.i32()?, r.i32()?),
            ..Drop::NONE
        };
    }
    world.n_drops = n;
    world.gone = u64::from(r.u32()?) | u64::from(r.u32()?) << 32;
    world.faction = [r.u8()?, r.u8()?];
    world.flag = Flag {
        p: (r.i32()?, r.i32()?, r.i32()?),
        by: r.u8()?,
        since: time64(r.u32()?),
    };
    world.back_at = time64(r.u32()?);
    read_race(&mut r, &mut world.race)?;
    if world.setup.mode == crate::mode::RACE {
        for (i, f) in world.fig.iter_mut().enumerate() {
            f.bike = crate::race::bike_of(i) as u8;
        }
    }
    let n = usize::from(r.u8()?);
    if n > crate::geo::MOST_BREAKS {
        return None;
    }
    for k in 0..n {
        world.wear[k] = r.u8()?;
    }
    world.hap_seq = r.u32()?;
    let n = usize::from(r.u8()?).min(VIEW_HAPS);
    for k in 0..n {
        world.haps[k] = Hap {
            t: time64(r.u32()?),
            kind: r.u8()?,
            a: r.u8()?,
            b: r.u8()?,
            c: r.u8()?,
            at: (r.i32()?, r.i32()?, r.i32()?),
        };
    }
    world.n_haps = n;
    r.done().then_some(world)
}

/// The race's part of a view (Arena 32): a byte, 0 where the room does
/// not race; else for each bike its laps, next gate and when it passed
/// the last, its boosts and the boost and slip it rides, its item and
/// when it finished, when its two last changed places and its pace by the
/// slope (Arena 33); where each sits by the place it came in at (Arena
/// 34); the coins and boxes of the track that lie, a bit each; and the oil
/// on the track.
fn write_race(s: &State, w: &mut Out<'_>) {
    if !s.race() {
        w.u8(0);
        return;
    }
    w.u8(1);
    let r = &s.race;
    for k in 0..BIKES {
        w.u8(r.lap[k]);
        w.u8(r.gate[k]);
        w.u32(time32(r.gate_t[k]));
        w.u8(r.boosts[k]);
        w.u32(time32(r.boost[k].0));
        w.u32(time32(r.boost[k].1));
        w.u32(time32(r.slip[k].0));
        w.u32(time32(r.slip[k].1));
        w.u8(r.item[k]);
        w.u32(time32(r.done[k]));
        w.u32(time32(r.swap_t[k]));
        w.u16(r.hill[k].clamp(0, i32::from(u16::MAX)) as u16);
    }
    for &i in &r.seat {
        w.u8(i);
    }
    let track = s.track();
    let coins = (0..track.coins.len().min(COUNT_COINS))
        .filter(|&c| r.coin_at[c] <= s.t)
        .fold(0u64, |m, c| m | 1 << c);
    let boxes = (0..track.boxes.len().min(COUNT_BOXES))
        .filter(|&c| r.box_at[c] <= s.t)
        .fold(0u32, |m, c| m | 1 << c);
    w.u32(coins as u32);
    w.u32((coins >> 32) as u32);
    w.u32(boxes);
    let oil = r.oil.iter().filter(|o| o.lies(s.t));
    w.u8(oil.clone().count() as u8);
    for o in oil {
        w.i32(o.p.0);
        w.i32(o.p.1);
        w.i32(o.p.2);
        w.u32(time32(o.t));
        w.u32(time32(o.until));
        w.u8(o.by);
    }
}

fn read_race(r: &mut In<'_>, race: &mut Race) -> Option<()> {
    *race = Race::NEW;
    if r.u8()? == 0 {
        return Some(());
    }
    for k in 0..BIKES {
        race.lap[k] = r.u8()?;
        race.gate[k] = r.u8()?;
        race.gate_t[k] = time64(r.u32()?);
        race.boosts[k] = r.u8()?;
        race.boost[k] = (time64(r.u32()?), time64(r.u32()?));
        race.slip[k] = (time64(r.u32()?), time64(r.u32()?));
        race.item[k] = r.u8()?;
        race.done[k] = time64(r.u32()?);
        race.swap_t[k] = time64(r.u32()?);
        race.hill[k] = i32::from(r.u16()?);
        race.hill_was[k] = race.hill[k];
    }
    for i in race.seat.iter_mut() {
        *i = r.u8()?;
        if usize::from(*i) >= SLOTS {
            return None;
        }
    }
    let coins = u64::from(r.u32()?) | u64::from(r.u32()?) << 32;
    for c in 0..COUNT_COINS {
        race.coin_at[c] = if coins & 1 << c != 0 { 0 } else { i64::MAX };
    }
    let boxes = r.u32()?;
    for c in 0..COUNT_BOXES {
        race.box_at[c] = if boxes & 1 << c != 0 { 0 } else { i64::MAX };
    }
    let n = usize::from(r.u8()?);
    if n > OILS {
        return None;
    }
    for k in 0..n {
        race.oil[k] = Oil {
            p: (r.i32()?, r.i32()?, r.i32()?),
            t: time64(r.u32()?),
            until: time64(r.u32()?),
            by: r.u8()?,
        };
    }
    Some(())
}
