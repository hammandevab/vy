//! What a page and its room say to each other, as bytes.
//!
//! A page's question is where its player looks and then what the player
//! asks for that the room has not taken yet ([`Input`], each with its
//! number). The room's answer is the whole room as the player may see it:
//! where each figure was and how it walks, not where it is, so the page
//! works out the rest for whatever moment it draws; and the latest
//! happenings. Little-endian, times as `u32` milliseconds since the room
//! opened.

use crate::geo::{Body, Want};
use crate::{Course, Hap, Input, Phase, State, HAPS, NAME, NOBODY, SLOTS};

/// The version of both layouts, their first byte.
pub const VERSION: u8 = 3;
/// The most bytes an answer has.
pub const MAX_VIEW: usize = 4096;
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
            } => {
                w.u8(ask::MOVE);
                w.u16(seq);
                w.u32(time32(t));
                w.u8(dir);
                w.u8(u8::from(moving)
                    | u8::from(walking) << 1
                    | u8::from(duck) << 2
                    | u8::from(jump) << 3);
            }
            Input::Shot { seq, t, yaw, pitch } => {
                w.u8(ask::SHOT);
                w.u16(seq);
                w.u32(time32(t));
                w.u16(yaw);
                w.i16(pitch);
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
                }
            }
            ask::SHOT => {
                let (Some(t), Some(yaw), Some(pitch)) = (r.u32(), r.u16(), r.i16()) else {
                    return false;
                };
                Input::Shot {
                    seq,
                    t: time64(t),
                    yaw,
                    pitch,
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
            _ => return false,
        };
        apply(input);
    }
    apply(Input::Aim { yaw, pitch });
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
    pub primary: u8,
    pub secondary: u8,
    pub hand: u8,
    pub yaw: u16,
    pub pitch: i16,
    pub course: Course,
    pub dir: u8,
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
        primary: crate::weapons::NONE,
        secondary: crate::weapons::NONE,
        hand: 2,
        yaw: 0,
        pitch: 0,
        course: Course::EMPTY,
        dir: 0,
    };

    pub fn has(&self, f: u8) -> bool {
        self.flags & f != 0
    }
    pub fn alive(&self) -> bool {
        self.has(flag::ALIVE)
    }
    pub fn team(&self) -> u8 {
        u8::from(self.has(flag::TEAM))
    }
    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..usize::from(self.name_len)]).unwrap_or("")
    }
    /// The weapon in its hand.
    pub fn weapon(&self) -> u8 {
        match self.hand {
            0 => self.primary,
            1 => self.secondary,
            _ => crate::weapons::KNIFE,
        }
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
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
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

/// Write the answer for the player at `you` ([`NOBODY`] for none), whose
/// last input the room has taken is `ack`. The count of bytes written;
/// `out` holds [`MAX_VIEW`].
pub fn write_view(s: &State, you: u8, out: &mut [u8]) -> usize {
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
        }
        None => w.bytes(&[0; 28]),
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
        w.u8(f.dir);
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
    world.ack = r.u16()?;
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
        };
        f.dir = r.u8()?;
        *world.fig.get_mut(i)? = f;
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
