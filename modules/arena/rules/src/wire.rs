//! What a page and its room say to each other, as bytes.
//!
//! A page's question is the revision it already has and then what its
//! player asks for; the room's answer is a few numbers for that player and,
//! when the page's revision is not the room's, the world. Little-endian,
//! times as `u32` milliseconds since the room opened. A world says where
//! things were and how they move, not where they are: the page works out
//! the rest for whatever moment it draws.

use crate::geo::P;
use crate::{Input, Phase, State, DRAIN, HAPS, MAX_SHOTS, NAME, NOBODY, SLOTS};

/// The version of the answer's layout, its first byte.
pub const VERSION: u8 = 1;
/// The most bytes an answer has.
pub const MAX_VIEW: usize = 4096;
/// The most bytes of a question that are read.
pub const MAX_ASK: usize = 256;

const NEVER32: u32 = u32::MAX;

pub mod ask {
    pub const MOVE: u8 = 1;
    pub const AIM: u8 = 2;
    pub const TRIGGER: u8 = 3;
    pub const ADD_BOT: u8 = 4;
    pub const REMOVE_BOT: u8 = 5;
}

pub mod flag {
    pub const ALIVE: u8 = 1;
    pub const BOT: u8 = 2;
    pub const IN_ROUND: u8 = 4;
    pub const DRAIN: u8 = 8;
    pub const TRIGGER: u8 = 16;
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

struct Out<'a> {
    buf: &'a mut [u8],
    n: usize,
}

impl Out<'_> {
    fn bytes(&mut self, b: &[u8]) {
        self.buf[self.n..self.n + b.len()].copy_from_slice(b);
        self.n += b.len();
    }
    fn u8(&mut self, v: u8) {
        self.bytes(&[v]);
    }
    fn u16(&mut self, v: u16) {
        self.bytes(&v.to_le_bytes());
    }
    fn i16(&mut self, v: i16) {
        self.bytes(&v.to_le_bytes());
    }
    fn u32(&mut self, v: u32) {
        self.bytes(&v.to_le_bytes());
    }
    fn i32(&mut self, v: i32) {
        self.bytes(&v.to_le_bytes());
    }
    fn time(&mut self, t: i64) {
        self.u32(if t == i64::MAX { NEVER32 } else { t as u32 });
    }
    fn point(&mut self, p: P) {
        self.i32(p.0);
        self.i32(p.1);
    }
    fn step(&mut self, p: P) {
        self.i16(p.0 as i16);
        self.i16(p.1 as i16);
    }
}

struct In<'a> {
    buf: &'a [u8],
    n: usize,
}

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let b = self.buf.get(self.n..self.n + N)?;
        self.n += N;
        b.try_into().ok()
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn i16(&mut self) -> Option<i16> {
        self.take().map(i16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn i32(&mut self) -> Option<i32> {
        self.take().map(i32::from_le_bytes)
    }
    fn time(&mut self) -> Option<i64> {
        self.u32()
            .map(|t| if t == NEVER32 { i64::MAX } else { i64::from(t) })
    }
    fn point(&mut self) -> Option<P> {
        Some((self.i32()?, self.i32()?))
    }
    fn step(&mut self) -> Option<P> {
        Some((i32::from(self.i16()?), i32::from(self.i16()?)))
    }
}

/// Write a question: the revision the page has, then what its player
/// asks for. The count of bytes written; `out` holds 4 and 7 for each
/// input at least.
pub fn write_ask(have: u32, inputs: &[Input], out: &mut [u8]) -> usize {
    let mut o = Out { buf: out, n: 0 };
    o.u32(have);
    for input in inputs {
        match *input {
            Input::Move { seq, d } => {
                o.u8(ask::MOVE);
                o.u16(seq);
                o.i16(d.0);
                o.i16(d.1);
            }
            Input::Aim(x, y) => {
                o.u8(ask::AIM);
                o.i16(x);
                o.i16(y);
            }
            Input::Trigger { on, aim } => {
                o.u8(ask::TRIGGER);
                o.u8(on as u8);
                o.i16(aim.0);
                o.i16(aim.1);
            }
            Input::AddBot => o.u8(ask::ADD_BOT),
            Input::RemoveBot => o.u8(ask::REMOVE_BOT),
        }
    }
    o.n
}

/// Read a question: the revision the page has, and each input in turn
/// to `each`. Reading stops at the first byte that is not understood.
pub fn read_ask(bytes: &[u8], mut each: impl FnMut(Input)) -> u32 {
    let mut i = In {
        buf: &bytes[..bytes.len().min(MAX_ASK)],
        n: 0,
    };
    let Some(have) = i.u32() else {
        return 0;
    };
    let next = |i: &mut In<'_>| -> Option<Input> {
        Some(match i.u8()? {
            ask::MOVE => Input::Move {
                seq: i.u16()?,
                d: (i.i16()?, i.i16()?),
            },
            ask::AIM => Input::Aim(i.i16()?, i.i16()?),
            ask::TRIGGER => Input::Trigger {
                on: i.u8()? != 0,
                aim: (i.i16()?, i.i16()?),
            },
            ask::ADD_BOT => Input::AddBot,
            ask::REMOVE_BOT => Input::RemoveBot,
            _ => return None,
        })
    };
    while let Some(input) = next(&mut i) {
        each(input);
    }
    have
}

/// Write the answer for the player at `you` who has revision `have`.
/// The count of bytes written; `out` holds [`MAX_VIEW`].
pub fn write_view(s: &State, you: u8, have: u32, out: &mut [u8]) -> usize {
    let now = s.t;
    let mut o = Out { buf: out, n: 0 };
    let fresh = have != s.rev;
    o.u8(VERSION);
    o.u8(you);
    o.u8(fresh as u8);
    o.u16(s.fig.get(you as usize).map_or(0, |f| f.ack));
    o.time(now);
    o.u32(s.rev);
    if !fresh {
        return o.n;
    }
    o.u8(s.phase as u8);
    o.u8(s.round);
    o.u8(s.winner);
    o.time(s.phase_end);
    let (r, loss, left) = s.ring(now);
    o.point(s.ring_c);
    o.u32(r as u32);
    o.u16(loss as u16);
    o.time(if left == i64::MAX { left } else { now + left });

    o.u8(s.present() as u8);
    for (i, f) in s.fig.iter().enumerate().filter(|(_, f)| f.present) {
        o.u8(i as u8);
        let mut flags = 0;
        for (on, bit) in [
            (f.alive, flag::ALIVE),
            (f.bot, flag::BOT),
            (f.in_round, flag::IN_ROUND),
            (f.drain, flag::DRAIN),
            (f.trigger, flag::TRIGGER),
        ] {
            if on {
                flags |= bit;
            }
        }
        o.u8(flags);
        o.u8(f.score);
        o.u8(f.outs);
        o.u8(f.name_len);
        o.bytes(&f.name[..f.name_len as usize]);
        o.i32(f.hp);
        o.time(f.hp_t);
        o.point(f.p);
        o.time(f.t);
        o.step(f.step());
        o.i16(f.aim.0);
        o.i16(f.aim.1);
    }
    o.u8(s.n_shots as u8);
    for shot in &s.shots[..s.n_shots] {
        o.u16(shot.id);
        o.u8(shot.owner);
        o.point(shot.q);
        o.time(shot.t0);
        o.step(shot.u);
        o.time(shot.end);
    }
    o.u32(s.hap_seq);
    let n = (s.hap_seq as usize).min(HAPS);
    o.u8(n as u8);
    for k in (s.hap_seq as usize - n)..s.hap_seq as usize {
        let h = &s.haps[k % HAPS];
        o.time(h.t);
        o.u8(h.kind);
        o.u8(h.a);
        o.u8(h.b);
        o.point(h.at);
    }
    o.n
}

/// A figure as a page is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FigureView {
    pub slot: u8,
    pub flags: u8,
    pub score: u8,
    pub outs: u8,
    pub name: [u8; NAME],
    pub name_len: u8,
    pub hp: i32,
    pub hp_t: i64,
    pub p: P,
    pub t: i64,
    pub step: P,
    pub aim: (i16, i16),
}

impl FigureView {
    const EMPTY: FigureView = FigureView {
        slot: NOBODY,
        flags: 0,
        score: 0,
        outs: 0,
        name: [0; NAME],
        name_len: 0,
        hp: 0,
        hp_t: 0,
        p: (0, 0),
        t: 0,
        step: (0, 0),
        aim: (0, 1),
    };

    pub fn is(&self, bit: u8) -> bool {
        self.flags & bit != 0
    }

    /// Where it is at `at`, if nothing has changed since the view.
    pub fn pos(&self, at: i64) -> P {
        let k = (at - self.t).max(0);
        (
            self.p.0 + (i64::from(self.step.0) * k) as i32,
            self.p.1 + (i64::from(self.step.1) * k) as i32,
        )
    }

    /// Its strength at `at`, never below nothing.
    pub fn strength(&self, at: i64) -> i32 {
        if self.is(flag::DRAIN) {
            (i64::from(self.hp) - i64::from(DRAIN) * (at - self.hp_t).max(0)).max(0) as i32
        } else {
            self.hp.max(0)
        }
    }

    pub fn name(&self) -> &str {
        core::str::from_utf8(&self.name[..self.name_len as usize]).unwrap_or("")
    }
}

/// A shot as a page is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShotView {
    pub id: u16,
    pub owner: u8,
    pub q: P,
    pub t0: i64,
    pub u: P,
    pub end: i64,
}

impl ShotView {
    const EMPTY: ShotView = ShotView {
        id: 0,
        owner: 0,
        q: (0, 0),
        t0: 0,
        u: (0, 0),
        end: 0,
    };

    pub fn pos(&self, at: i64) -> P {
        let k = (at - self.t0).max(0);
        (
            self.q.0 + (i64::from(self.u.0) * k) as i32,
            self.q.1 + (i64::from(self.u.1) * k) as i32,
        )
    }
}

/// A happening as a page is told of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HapView {
    pub seq: u32,
    pub t: i64,
    pub kind: u8,
    pub a: u8,
    pub b: u8,
    pub at: P,
}

/// The world of an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct World {
    pub phase: Phase,
    pub round: u8,
    pub winner: u8,
    pub phase_end: i64,
    pub ring_c: P,
    /// The ring's radius at `ring_t`, what it loses each ms after, and
    /// until when.
    pub ring_r: i64,
    pub ring_loss: i64,
    pub ring_t: i64,
    pub ring_until: i64,
    pub n_fig: usize,
    pub fig: [FigureView; SLOTS],
    pub n_shots: usize,
    pub shots: [ShotView; MAX_SHOTS],
    pub n_haps: usize,
    pub haps: [HapView; HAPS],
}

impl World {
    pub const fn new() -> World {
        World {
            phase: Phase::Lobby,
            round: 0,
            winner: NOBODY,
            phase_end: i64::MAX,
            ring_c: (0, 0),
            ring_r: crate::RING,
            ring_loss: 0,
            ring_t: 0,
            ring_until: i64::MAX,
            n_fig: 0,
            fig: [FigureView::EMPTY; SLOTS],
            n_shots: 0,
            shots: [ShotView::EMPTY; MAX_SHOTS],
            n_haps: 0,
            haps: [HapView {
                seq: 0,
                t: 0,
                kind: 0,
                a: 0,
                b: 0,
                at: (0, 0),
            }; HAPS],
        }
    }

    /// The figure at place `slot`.
    pub fn figure(&self, slot: u8) -> Option<&FigureView> {
        self.fig[..self.n_fig].iter().find(|f| f.slot == slot)
    }

    /// The ring's radius at `at`, if nothing has changed since the view.
    pub fn ring(&self, at: i64) -> i64 {
        let k = (at.min(self.ring_until) - self.ring_t).max(0);
        (self.ring_r - self.ring_loss * k).max(0)
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

/// The start of every answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Head {
    /// The place of the player the answer is for.
    pub you: u8,
    /// A world follows.
    pub fresh: bool,
    /// The number of the last `Move` of the player's that the room has.
    pub ack: u16,
    /// The room's clock.
    pub now: i64,
    /// The room's revision.
    pub rev: u32,
}

fn phase(v: u8) -> Option<Phase> {
    Some(match v {
        0 => Phase::Lobby,
        1 => Phase::Countdown,
        2 => Phase::Play,
        3 => Phase::RoundEnd,
        4 => Phase::MatchEnd,
        _ => return None,
    })
}

/// Read an answer. Its world, when it has one, is written to `world`;
/// when it has none, or the bytes are not an answer, `world` is as it was.
pub fn read_view(bytes: &[u8], world: &mut World) -> Option<Head> {
    let mut i = In { buf: bytes, n: 0 };
    if i.u8()? != VERSION {
        return None;
    }
    let head = Head {
        you: i.u8()?,
        fresh: i.u8()? != 0,
        ack: i.u16()?,
        now: i.time()?,
        rev: i.u32()?,
    };
    if !head.fresh {
        return Some(head);
    }
    let mut w = World::new();
    w.phase = phase(i.u8()?)?;
    w.round = i.u8()?;
    w.winner = i.u8()?;
    w.phase_end = i.time()?;
    w.ring_c = i.point()?;
    w.ring_r = i64::from(i.u32()?);
    w.ring_loss = i64::from(i.u16()?);
    w.ring_t = head.now;
    w.ring_until = i.time()?;
    w.n_fig = usize::from(i.u8()?);
    if w.n_fig > SLOTS {
        return None;
    }
    for f in &mut w.fig[..w.n_fig] {
        f.slot = i.u8()?;
        f.flags = i.u8()?;
        f.score = i.u8()?;
        f.outs = i.u8()?;
        f.name_len = i.u8()?;
        if usize::from(f.name_len) > NAME {
            return None;
        }
        for b in &mut f.name[..usize::from(f.name_len)] {
            *b = i.u8()?;
        }
        f.hp = i.i32()?;
        f.hp_t = i.time()?;
        f.p = i.point()?;
        f.t = i.time()?;
        f.step = i.step()?;
        f.aim = (i.i16()?, i.i16()?);
    }
    w.n_shots = usize::from(i.u8()?);
    if w.n_shots > MAX_SHOTS {
        return None;
    }
    for s in &mut w.shots[..w.n_shots] {
        s.id = i.u16()?;
        s.owner = i.u8()?;
        s.q = i.point()?;
        s.t0 = i.time()?;
        s.u = i.step()?;
        s.end = i.time()?;
    }
    let seq = i.u32()?;
    w.n_haps = usize::from(i.u8()?);
    if w.n_haps > HAPS || w.n_haps as u32 > seq {
        return None;
    }
    let first = seq - w.n_haps as u32;
    for (k, h) in w.haps[..w.n_haps].iter_mut().enumerate() {
        h.seq = first + k as u32;
        h.t = i.time()?;
        h.kind = i.u8()?;
        h.a = i.u8()?;
        h.b = i.u8()?;
        h.at = i.point()?;
    }
    *world = w;
    Some(head)
}
