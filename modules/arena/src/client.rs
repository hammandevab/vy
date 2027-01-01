//! What the page knows of its room, and what it makes of it between the
//! room's answers.
//!
//! The room decides everything. An answer says where each figure was and
//! how it walks, so the page can draw any moment after it without asking.
//! This file keeps the last answer and the room's clock, and makes a game
//! over a network feel like one at the keyboard:
//!
//! - The player's own figure walks the moment a key goes down: the page
//!   walks it by the room's own rule from the last course the room has
//!   for it, through every move the room has not taken yet. Each move is
//!   stamped with the room's time as the page sees it, and the room walks
//!   the figure from that moment (`arena_rules::LAG`), so the two agree.
//! - A shot is fired, seen and heard at once; it is stamped too, and the
//!   room tests it against where everyone was when the player saw them.
//! - Another's figure that turns out to have turned a moment ago glides
//!   to its new course instead of jumping.
//! - Everything the room has not taken is said again in every question,
//!   with its number, so a question lost on the way costs only time.
//!
//! Nothing here touches the host: the tests drive it against the rules
//! themselves.

use crate::music::Tune;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::geo::{Body, Ground, Struck, Want, M, P};
use arena_rules::motion::{self, Motion};
use arena_rules::wire::{self, flag, FigureView, World};
use arena_rules::{
    hap, maps, mode, nade, newer, out, race, shot, trig, want_of, weapons, Blocks, Course, Input,
    Phase, Setup, NOBODY, SLOTS,
};

/// How long a line of the feed shows, in ms.
pub const FEED_MS: i64 = 6_000;
/// How long a tracer shows.
pub const TRACER_MS: i64 = 70;
/// How long a mark on a wall stays, and a puff of dust or blood.
pub const MARK_MS: i64 = 6_000;
pub const PUFF_MS: i64 = 220;
/// A change of direction while moving is sent at most this often.
const MOVE_EVERY: i64 = 30;
/// A move the room turns out not to have is said again after this long.
const RESAY_MS: i64 = 250;
/// The way the player looks is sent at most this often.
const AIM_EVERY: i64 = 50;
/// The others in the way the page keeps of those it picked last.
const PICKED: usize = 8;
/// One of them: the answer, the moment, the body and what it wants it
/// was picked for, with what that body became (lifted onto another) and
/// the others.
type Picked = (u32, i64, Body, Want, Body, Blocks);
/// The moments of another's course the page keeps where it walked it to
/// (`Client::course_body`): a frame asks for the moment it draws and,
/// for those about the player's own figure, three before it
/// ([`walk_among`]).
const WALKED: usize = 6;

/// How far the page has walked a figure's course: the map, what of it is
/// gone and the course, which are all the walk goes by, and the bodies it
/// was at some moments of it. A frame walks on from the latest of them at
/// or before the moment it asks for, and not from the course's start:
/// with no answer for a while each frame walked every figure all the way
/// again, and a figure in another's way takes its steps a ms at a time
/// (Arena 35: a third of a frame from the town's tower with three others
/// close by).
#[derive(Clone, Copy)]
struct Walked {
    map: u8,
    gone: u64,
    course: Course,
    at: [(i64, Body); WALKED],
    next: usize,
}

impl Walked {
    const NONE: Walked = Walked {
        map: u8::MAX,
        gone: 0,
        course: Course::EMPTY,
        at: [(i64::MIN, Body::REST); WALKED],
        next: 0,
    };
}

/// How long another's figure takes to glide onto a new course.
const GLIDE_MS: f32 = 110.0;
/// How long the player's own figure takes to be set right.
const MEND_MS: f32 = 80.0;
/// The most marks kept.
const MARKS: usize = 48;
/// A weapon this slow to fire again, in ms, or slower, shows when its
/// next shot is ready.
pub const SLOW_SHOT: u16 = 400;
/// How many of the player's own spent cases are in the air at once.
pub const CASES: usize = 3;
/// The room's clock is taken from the quickest of this many latest
/// answers, and the page's is moved towards it by at most this much an
/// answer: an answer that waited on the way neither moves it nor makes
/// the figures jump.
const CLOCK_SAMPLES: usize = 24;
const CLOCK_SLEW: i64 = 3;
/// How long a grenade is held for the hardest throw, and what a throw is
/// at the least: a tap tosses it, held it goes far.
pub const CHARGE_MS: i64 = 700;
const LEAST_FORCE: i64 = 80;
/// How long the knife's quick slash and its heavy blow are seen to
/// swing.
pub const SLASH_MS: i64 = 260;
/// How long into a swing the knife is heard meeting what it reaches; the
/// heavy blow is drawn back first, and is out a quarter of a second in
/// (`three::knife_swing`; granskning 0089, fynd 2).
const BLADE_MEETS_MS: i64 = 90;
const HEAVY_MEETS_MS: i64 = 250;
pub const BLOW_MS: i64 = 520;
/// How long a look over the weapon in hand takes.
pub const INSPECT_MS: i64 = 2_600;
/// How far into a look its next trick begins when one is asked for: the
/// trick is done by then, and the weapon is not lowered.
pub const INSPECT_CHAIN: f32 = 0.86;
/// How long the page waits before it asks again for a weapon it asked to
/// take by itself.
const PICK_AGAIN_MS: i64 = 600;

/// The teams' names.
pub const TEAMS: [&str; 2] = ["Blå", "Röd"];

/// How hard a grenade held back for `held` ms is thrown, of
/// [`arena_rules::FORCE`]: a tap tosses it three quarters as fast as a
/// bot throws, about half as far; the time [`CHARGE_MS`] gives the
/// hardest throw.
pub fn throw_force(held: i64) -> u8 {
    let most = i64::from(arena_rules::FORCE);
    let part = held.clamp(0, CHARGE_MS);
    (LEAST_FORCE + (most - LEAST_FORCE) * part / CHARGE_MS) as u8
}

/// A line a shot drew, in metres of the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tracer {
    pub from: [f32; 3],
    pub to: [f32; 3],
    pub since: i64,
}

/// Where a shot ended: a mark on a wall, or a puff of blood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub at: [f32; 3],
    pub since: i64,
    pub blood: bool,
    /// The way the face it is on faces, a unit long (y up): up on the
    /// ground.
    pub n: [f32; 3],
    /// What it is on: a look of the map's solids (`maps::look`), or
    /// [`GROUND`].
    pub on: u8,
}

/// How high a figure that stands as `b` is drawn: as the rules see it
/// and hit it ([`shot::shown`]), on the slope of a ramp where it stands
/// on one of the ramp's steps; the eye goes with it.
pub fn drawn_z(ground: &Ground, b: &Body) -> i32 {
    shot::shown(ground, b).z
}

/// What a mark on the ground is on.
pub const GROUND: u8 = 255;
/// What a mark is on that lies on nothing: a shot that ended in the air,
/// or a knife's blow. Nothing is drawn for it.
pub const NOWHERE: u8 = 254;

/// The face of what stands at `at` (metres, y up) on `ground` that the
/// point lies on or nearest within two centimetres, and what that is: the
/// way it faces and its look; the ground when the point is at it and
/// nothing is nearer, and `None` when nothing is that near. The page asks
/// its own ground, without what is gone ([`Client::ground`], granskning
/// 0095, fynd 5).
pub fn surface(ground: &Ground, at: [f32; 3]) -> Option<([f32; 3], u8)> {
    let u = |v: f32| (v * M as f32) as i32;
    let (px, py, pz) = (u(at[0]), u(at[2]), u(at[1]));
    let near = M / 50;
    let mut best: Option<(i32, [f32; 3], u8)> =
        (pz.abs() <= near).then_some((pz.abs(), [0.0, 1.0, 0.0], GROUND));
    for s in ground.near((px, py)) {
        if px < s.x0 - near || px > s.x1 + near || py < s.y0 - near || py > s.y1 + near {
            continue;
        }
        if pz < s.z0 - near || pz > s.z1 + near {
            continue;
        }
        // Each face, the way it faces in the page's terms (x, y up, z).
        let faces = [
            ((px - s.x0).abs(), [-1.0, 0.0, 0.0]),
            ((px - s.x1).abs(), [1.0, 0.0, 0.0]),
            ((py - s.y0).abs(), [0.0, 0.0, -1.0]),
            ((py - s.y1).abs(), [0.0, 0.0, 1.0]),
            ((pz - s.z0).abs(), [0.0, -1.0, 0.0]),
            ((pz - s.z1).abs(), [0.0, 1.0, 0.0]),
        ];
        for (d, n) in faces {
            if d <= near && best.is_none_or(|b| d < b.0) {
                best = Some((d, n, s.look));
            }
        }
    }
    best.map(|(_, n, on)| (n, on))
}

/// Where a hole `r` wide from its middle is laid for a mark at `at`
/// (metres, y up) on a face that faces `n`, and how wide: moved in from
/// the edges of the face of what stands there, so that none of it hangs
/// out past them, and narrower on a face too small for it. Where no
/// such face is found (the ground), as it is.
pub fn on_face(ground: &Ground, at: [f32; 3], n: [f32; 3], r: f32) -> ([f32; 3], f32) {
    let Some(axis) = (0..3).find(|&i| n[i] != 0.0) else {
        return (at, r);
    };
    let u = |v: f32| (v * M as f32) as i32;
    let near = 0.02;
    let mut best: Option<([[f32; 2]; 3], f32)> = None;
    for s in ground.near((u(at[0]), u(at[2]))) {
        let m = |v: i32| v as f32 / M as f32;
        // The solid from corner to corner in the page's terms.
        let b = [[m(s.x0), m(s.x1)], [m(s.z0), m(s.z1)], [m(s.y0), m(s.y1)]];
        let plane = if n[axis] < 0.0 {
            b[axis][0]
        } else {
            b[axis][1]
        };
        if (at[axis] - plane).abs() > near {
            continue;
        }
        let mut room = f32::MAX;
        for i in (0..3).filter(|&i| i != axis) {
            if at[i] < b[i][0] - near || at[i] > b[i][1] + near {
                room = -1.0;
                break;
            }
            room = room.min((at[i] - b[i][0]).min(b[i][1] - at[i]));
        }
        if room >= -0.5 * near && best.is_none_or(|(_, r)| room > r) {
            best = Some((b, room));
        }
    }
    let Some((b, _)) = best else {
        return (at, r);
    };
    let mut r = r;
    for i in (0..3).filter(|&i| i != axis) {
        r = r.min((b[i][1] - b[i][0]) / 2.0);
    }
    let mut c = at;
    for i in (0..3).filter(|&i| i != axis) {
        c[i] = c[i].clamp(b[i][0] + r, b[i][1] - r);
    }
    (c, r)
}

/// A line of the feed: who put out whom with what, how
/// (`arena_rules::out`), and who helped, by taking health or by blinding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feed {
    pub by: String,
    pub by_team: u8,
    pub out: String,
    pub out_team: u8,
    pub weapon: u8,
    pub how: i32,
    pub assist: Option<(String, u8)>,
    pub flash: Option<(String, u8)>,
    /// It concerns the player: the player put out, was put out or helped.
    pub mine: bool,
    pub since: i64,
}

/// Something to be heard: which sound (`crate::sound::cue`), from where
/// in the world (`None` for what is the player's own and has no place),
/// and how strong.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub kind: usize,
    pub at: Option<[f32; 3]>,
    pub gain: f32,
}

/// A sound of a figure's hands, to be heard at `due` (the page's time) if
/// the figure has begun nothing else since it was planned.
#[derive(Clone, Copy, Debug)]
struct Later {
    due: i64,
    kind: usize,
    who: u8,
    act: u32,
    gain: f32,
}

/// The village's answer to a figure's salvo: heard at `due` (the page's
/// time) unless the figure fires again first.
#[derive(Clone, Copy, Debug)]
struct Tail {
    due: i64,
    kind: usize,
    at: Option<[f32; 3]>,
}

/// How often the page looks for whom the player's team sees, in ms; how
/// long one seen stays on the map after, and how far and how wide a
/// figure sees: 80 m, and 55 degrees either side of the way it faces
/// (the cosine).
const SPOT_EVERY_MS: i64 = 100;
const SPOT_KEEP_MS: i64 = 1_500;
const SPOT_REACH_M: i64 = 80;
/// How near the team sees one of the other in its shadow on the map in
/// the corner, in metres: as near as a bot sees one (Arena 23).
const SHADOW_SEEN_M: f64 = 4.0;
const SPOT_WIDE: f64 = 0.57;

/// A salvo has ended when this long has passed after a shot beyond the
/// weapon's own interval between shots, in ms.
const TAIL_AFTER_MS: i64 = 90;

/// A bullet that passes the player's ear closer than this, in metres,
/// is heard going past.
const WHIZ_M: f32 = 2.5;

/// The tune before a round is played when at least this much of the
/// pause is left, in ms: it leads up to the round's beginning.
const BUY_TUNE_MS: i64 = 5_200;

/// A figure runs at least this fast, in metres a second, for its steps
/// to be heard: one that sneaks or ducks goes quietly.
const LOUD_STEPS: f32 = 2.9;

/// A bike goes at least this fast, in metres a second, for its rolling
/// to be heard (Arena 21).
const ROLL_SPEED: f32 = 1.5;

/// A bike skids when it goes sideways at least this fast, in metres a
/// second, and its squeal is begun again every so many ms while it does
/// (a take is 0.8 s): sideways on the keys it goes 8 m/s, and slantwise
/// forward 5.7 sideways (Arena 21).
const SKID_SIDE: f32 = 3.0;
const SCREECH_EVERY: i64 = 600;

/// A grenade in the air as the page follows it: where it was at the
/// beat before `at` and how fast, where it is at `at`, and whether it
/// lies still.
#[derive(Clone, Copy, Debug)]
struct Flight {
    id: u16,
    kind: u8,
    p: (i32, i32, i32),
    v: (i32, i32, i32),
    q: (i32, i32, i32),
    w: (i32, i32, i32),
    at: i64,
    lies: bool,
    /// `q` and `w` are worked out, and whether it lies after them.
    primed: bool,
    lies_next: bool,
}

impl Flight {
    const NONE: Flight = Flight {
        id: 0,
        kind: nade::FREE,
        p: (0, 0, 0),
        v: (0, 0, 0),
        q: (0, 0, 0),
        w: (0, 0, 0),
        at: i64::MAX,
        lies: true,
        primed: false,
        lies_next: false,
    };
}

/// A grenade that went off, for the page to show: where, which kind
/// (`arena_rules::nade`), and when.
#[derive(Clone, Copy, Debug)]
pub struct Blast {
    pub at: [f32; 3],
    pub kind: u8,
    pub since: i64,
}

/// How long a burst and a flash are shown.
pub const BLAST_MS: i64 = 420;

/// How a figure moves, for how it is drawn: worked out once a frame from
/// where it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Pace {
    was: [f32; 3],
    /// Its speed along the floor, in metres a second (x and z), smoothed,
    /// and how fast it rises.
    pub vel: [f32; 2],
    pub rise: f32,
    /// How far through a stride it is: a whole one is a turn.
    pub stride: f32,
    /// How much in the air, 0 to 1.
    pub air: f32,
    /// When it last fired, was hit and went out of the round, on the
    /// page's clock.
    pub fired_at: i64,
    pub hurt_at: i64,
    pub out_at: i64,
    alive: bool,
}

impl Pace {
    const REST: Pace = Pace {
        was: [0.0; 3],
        vel: [0.0; 2],
        rise: 0.0,
        stride: 0.0,
        air: 0.0,
        fired_at: i64::MIN / 2,
        hurt_at: i64::MIN / 2,
        out_at: i64::MIN / 2,
        alive: false,
    };

    /// Its speed along the floor.
    pub fn speed(&self) -> f32 {
        libm::sqrtf(self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1])
    }
}

/// How long what a hit took stays light on the health bar, and how
/// fast it goes after that, in health a second.
pub const TRAIL_HOLD_MS: i64 = 400;
/// How long the ears ring at the hardest, in ms, and how many shots near
/// the player within [`LOUD_MS`] ring them a little (within [`LOUD_M`]).
pub const DEAF_MS: i64 = 3_000;
pub const LOUD_SHOTS: usize = 12;
pub const LOUD_MS: i64 = 2_000;
pub const LOUD_M: f32 = 6.0;
/// How long a bike let go takes to fall onto its side.
pub const BIKE_FALL_MS: i64 = 450;
/// How long the eye follows whoever put the player out, before it goes
/// to the player's own team.
pub const KILLER_MS: i64 = 5_000;
/// How loud an infiltrator's steps are, of anyone else's (Arena 23).
pub const STEPS_SOFT: f32 = 0.3;
pub const TRAIL_PER_S: i64 = 90;

/// The page's picture of its room.
pub struct Client {
    pub world: World,
    /// An answer with a world has come.
    pub live: bool,
    pub you: u8,

    /// The room's clock less the page's own, and whether it is known.
    offset: i64,
    synced: bool,
    /// How long the answer took that the clock was last set by.
    offset_rtt: i64,
    /// The room's clock as the page had it when it was last set: it
    /// never goes back from there, but waits for the time to catch up.
    floor: i64,
    /// The latest answers: how long each took there and back, and what
    /// it said of the clocks; the next to be written.
    samples: [(i64, i64); CLOCK_SAMPLES],
    n_samples: usize,
    /// Answers of late, in ms there and back: the mean and the quickest.
    pub rtt: i64,
    pub rtt_least: i64,
    /// When the latest answers came, on the page's clock, for how many
    /// come a second.
    heard: [i64; 64],
    n_heard: usize,
    /// Answers taken, and the others in the way the page last picked for
    /// its own figure: by answer, moment and body (`Client::blocks_at`).
    /// A frame asks where the figure is several times over.
    answers: u32,
    blocks_kept: core::cell::RefCell<(usize, [Picked; PICKED])>,
    /// Where each figure's course was walked to (`Client::course_body`).
    walks_kept: core::cell::RefCell<Vec<Walked>>,
    /// The ms of courses walked, for a test of what a frame walks.
    #[cfg(test)]
    pub walked_ms: core::cell::Cell<i64>,

    seq: u16,
    /// Inputs the room has not taken yet, oldest first.
    queue: Vec<Input>,

    /// What the player's keys ask for: a direction of 256 to the turn,
    /// whether to move, whether to walk, whether to duck.
    dir: u8,
    moving: bool,
    walking: bool,
    duck: bool,
    /// The player asks to sprint (Arena 20): from a press of its key, or
    /// two of forward, while forward is held.
    pub sprint: bool,
    /// What the last move said of it.
    sprint_sent: bool,
    /// The duck was pressed a second time in quick succession: the move
    /// that presses it asks for a slide (Arena 21).
    slide_asked: bool,
    /// The key that builds a barricade is held, as the page said it
    /// (Arena 22).
    building: bool,
    move_sent: i64,
    /// The bodies of all the figures at one moment of the room's clock,
    /// worked out once a frame, and how high each is drawn: a step up a
    /// stair is not a jerk.
    at: i64,
    bodies: [Body; SLOTS],
    pub height: [f32; SLOTS],
    /// In the air: how much lower than where the rules have it each
    /// figure left the ground, drawn on a ramp's slope; it comes to
    /// nothing in a few frames (`place`).
    lift: [f32; SLOTS],
    /// How far each is down in a duck, 0 to 1, and when each last left
    /// the ground and came down on it.
    pub low: [f32; SLOTS],
    pub off_at: [i64; SLOTS],
    pub down_at: [i64; SLOTS],
    /// When each one's bike was last heard skidding, on the page's clock
    /// (Arena 21).
    screech_at: [i64; SLOTS],
    /// The slide of each figure last heard, by when it began, and whether
    /// the player's own breath running out was heard (Arena 20).
    slid_at: [i64; SLOTS],
    gasped: bool,
    /// The player's own barricade and the blow of the hammer last heard
    /// at it while building, by the second (granskning 0095, fynd 10).
    hammered: Option<(u8, i64)>,
    was_air: [bool; SLOTS],
    pub pace: [Pace; SLOTS],

    /// Where the player looks, in 65 536ths of a turn, kept finer than
    /// that; and when it was last sent.
    pub yaw: f64,
    /// When the player last changed places on its bike, and whether it
    /// sat behind before (Arena 32: the two change places after every
    /// lap); the eye goes over from the one place to the other.
    pub swapped_at: i64,
    pub sat_behind: bool,
    pub pitch: f64,
    aim_sent: i64,
    /// The aim the last question said, which the room has the figure face
    /// as it takes the moves of the next (granskning 0094, fynd 2).
    asked_yaw: Option<u16>,

    /// The weapon in hand as the page has it, and the scope.
    pub hand: u8,
    pub scoped: bool,
    /// The trigger is held; it was pulled since the last shot.
    trigger: bool,
    pulled: bool,
    /// A grenade held back to be thrown: since when, on the page's clock.
    pub charge_at: Option<i64>,
    /// The knife's latest swing, on the page's clock, whether it was the
    /// heavy blow, and how many there have been: they go right and left
    /// in turn.
    pub swing_at: i64,
    pub swing_heavy: bool,
    pub swings: u32,
    /// The weapon in hand is being looked over, since then, on the
    /// page's clock ([`INSPECT_MS`]): which of its weapon's tricks it is
    /// (counted on from look to look), whether it follows another without
    /// the weapon being lowered between, and whether another is to
    /// follow it.
    pub inspect_at: Option<i64>,
    pub inspect_trick: u8,
    inspect_chained: bool,
    inspect_more: bool,
    /// The weapon on the ground the page last asked to take by itself,
    /// and when.
    picked: (u16, i64),
    /// When the player last got on a bike (Arena 19).
    mounted_at: i64,
    /// While out: the figure of the team the eye follows, or `NOBODY`.
    pub follow: u8,
    /// Who put the player out last, and until when (the room's time) the
    /// eye follows it.
    pub killer: (u8, i64),
    /// When the page first saw each thing on the ground, by its number:
    /// a bike let go falls over from then (the owner, 14 December).
    pub fell: Vec<(u16, i64)>,
    /// When the tyres of each bike rolling on by itself were last heard,
    /// by its number (granskning 0101, fynd 6).
    bike_heard: Vec<(u16, i64)>,
    /// Explosive set (Arena 27): by its id, the room's moment its last
    /// beep was heard for.
    c4_heard: Vec<(u16, i64)>,
    /// When the player's ears began to ring and how hard, 0 to 1; and when
    /// the last shots near it were fired, a fight's worth (the owner, 14
    /// December).
    deaf: (i64, f32),
    loud: [i64; LOUD_SHOTS],
    /// The latest round's most valuable player, as the room said.
    pub mvp: Option<u8>,
    /// The bots taken over this round: they are not drawn where they
    /// stood, for a player stands there now.
    pub taken: [bool; SLOTS],
    /// On the room's clock: the last shot, the next one allowed, the
    /// weapon ready after taking it, a reload's end.
    last_fire: i64,
    next_fire: i64,
    ready: i64,
    pub reload_until: i64,
    burst: u8,
    /// How far the last shots threw the view, in 65 536ths of a turn: it
    /// goes back by itself.
    pub punch: (f32, f32),
    /// Shots since the last answer the room has not taken: the magazine
    /// shows that many fewer.
    pub flash_until: i64,
    /// When the player's last shots were fired, by the page's clock: each
    /// throws out its case.
    pub cases: [i64; CASES],

    /// How far from its course each figure is drawn, in metres, and the
    /// player's own.
    slip: [[f32; 2]; SLOTS],
    mend: [f32; 2],
    seen_hap: u32,
    pub tracers: Vec<Tracer>,
    pub marks: Vec<Mark>,
    pub feed: Vec<Feed>,
    /// When the player last hit someone, and whether in the head.
    pub hit_at: i64,
    pub hit_head: bool,
    /// When the player was last hit, and from which way (a yaw).
    pub hurt_at: i64,
    pub hurt_from: u16,
    /// Whether the last harm was of the player on itself (the ring, its
    /// own grenade): it came from no way.
    pub hurt_self: bool,
    /// What the last harm took of the player's health; and the health
    /// the bar along the bottom of the screen shows light (what harm took
    /// and the bar has not yet let go), from when ([`Client::trail`]).
    pub hurt_took: u8,
    pub hp_trail: (u8, i64),
    /// A line in the middle of the screen, and since when.
    pub message: Option<(String, i64)>,
    /// What is to be heard that the page has not played yet.
    pub cues: Vec<Cue>,
    /// The tune the game asks for, until the page has taken it: a round
    /// is about to begin, a round or a match was won or lost.
    pub tune: Option<Tune>,
    /// Which figures were reloading at the last answer, and the
    /// player's money then.
    reloading: [bool; SLOTS],
    /// The hands' work still to be heard (a reload, a pump after a
    /// shot), and for each figure the count of what it began: work of
    /// an earlier count was cut short (another weapon taken, the figure
    /// put out, the reload broken off) and is not heard. The weapon each
    /// figure held when last looked at.
    later: Vec<Later>,
    acts: [u32; SLOTS],
    /// The village's answer to each figure's salvo, heard when it has
    /// ended: when, which weight, and from where (Arena 14).
    tails: [Option<Tail>; SLOTS],
    /// Until when each figure stays on the map as seen by the player's
    /// team (the page's time), and when that was last looked at
    /// ([`Client::spot`]).
    seen_until: [i64; SLOTS],
    spotted_at: i64,
    /// Each fire burning, by when it began, and when its sound is next
    /// played again.
    burning: Vec<(i64, i64)>,
    held: [u8; SLOTS],
    /// Grenades that went off a moment ago, and when the player last
    /// threw one.
    pub blasts: Vec<Blast>,
    pub threw_at: i64,
    /// The grenades in the air as the page follows them between the
    /// room's answers, and the answer they were last put right by.
    flights: [Flight; nade::NADES],
    flown: i64,
    /// The zones as last heard: whether each was being taken, and when
    /// the tick or the call for one was last played.
    zone_was: [bool; 2],
    zone_cue: i64,
    money: u16,
}

impl Default for Client {
    fn default() -> Self {
        Self::new()
    }
}

/// How loud a silenced pistol's shot is against another's (Arena 25).
pub const QUIET_GAIN: f32 = 0.35;

/// Units as metres.
pub fn m(v: i64) -> f32 {
    v as f32 / M as f32
}

impl Client {
    pub fn new() -> Client {
        Client {
            world: World::new(),
            live: false,
            you: NOBODY,
            offset: 0,
            synced: false,
            offset_rtt: i64::MAX,
            floor: i64::MIN,
            samples: [(i64::MAX, 0); CLOCK_SAMPLES],
            n_samples: 0,
            rtt: 0,
            rtt_least: 0,
            heard: [i64::MIN / 2; 64],
            n_heard: 0,
            answers: 0,
            blocks_kept: core::cell::RefCell::new((
                0,
                [(
                    u32::MAX,
                    0,
                    Body::REST,
                    Want::NOTHING,
                    Body::REST,
                    Blocks::NONE,
                ); PICKED],
            )),
            walks_kept: core::cell::RefCell::new(Vec::new()),
            #[cfg(test)]
            walked_ms: core::cell::Cell::new(0),
            seq: 0,
            queue: Vec::new(),
            dir: 0,
            moving: false,
            walking: false,
            duck: false,
            sprint: false,
            sprint_sent: false,
            slide_asked: false,
            building: false,
            move_sent: i64::MIN / 2,
            at: i64::MIN,
            bodies: [Body::REST; SLOTS],
            height: [0.0; SLOTS],
            lift: [0.0; SLOTS],
            low: [0.0; SLOTS],
            off_at: [i64::MIN / 2; SLOTS],
            down_at: [i64::MIN / 2; SLOTS],
            screech_at: [i64::MIN / 2; SLOTS],
            slid_at: [i64::MAX; SLOTS],
            gasped: false,
            hammered: None,
            was_air: [false; SLOTS],
            pace: [Pace::REST; SLOTS],
            yaw: 0.0,
            swapped_at: i64::MIN / 2,
            sat_behind: false,
            pitch: 0.0,
            aim_sent: i64::MIN / 2,
            asked_yaw: None,
            hand: 1,
            scoped: false,
            trigger: false,
            pulled: false,
            charge_at: None,
            swing_at: i64::MIN / 2,
            swing_heavy: false,
            inspect_at: None,
            // The first look is the first trick.
            inspect_trick: u8::MAX,
            inspect_chained: false,
            inspect_more: false,
            picked: (0, i64::MIN / 2),
            mounted_at: i64::MIN / 2,
            swings: 0,
            follow: NOBODY,
            killer: (NOBODY, 0),
            fell: Vec::new(),
            bike_heard: Vec::new(),
            c4_heard: Vec::new(),
            deaf: (i64::MIN / 2, 0.0),
            loud: [i64::MIN / 2; LOUD_SHOTS],
            mvp: None,
            taken: [false; SLOTS],
            last_fire: i64::MIN / 2,
            next_fire: 0,
            ready: 0,
            reload_until: 0,
            burst: 0,
            punch: (0.0, 0.0),
            flash_until: 0,
            // Long ago, but not so long that the clock less it overflows.
            cases: [i64::MIN / 2; CASES],
            slip: [[0.0; 2]; SLOTS],
            mend: [0.0; 2],
            seen_hap: 0,
            tracers: Vec::new(),
            marks: Vec::new(),
            feed: Vec::new(),
            hit_at: i64::MIN / 2,
            hit_head: false,
            hurt_at: i64::MIN / 2,
            hurt_from: 0,
            hurt_self: false,
            hurt_took: 0,
            hp_trail: (0, i64::MIN / 2),
            message: None,
            cues: Vec::new(),
            tune: None,
            reloading: [false; SLOTS],
            later: Vec::new(),
            acts: [0; SLOTS],
            tails: [None; SLOTS],
            seen_until: [i64::MIN; SLOTS],
            spotted_at: i64::MIN,
            burning: Vec::new(),
            held: [weapons::NONE; SLOTS],
            blasts: Vec::new(),
            threw_at: i64::MIN / 2,
            flights: [Flight::NONE; nade::NADES],
            flown: i64::MIN,
            zone_was: [false; 2],
            zone_cue: i64::MIN / 2,
            money: 0,
        }
    }

    /// Start over, for another room.
    pub fn forget(&mut self) {
        let (yaw, pitch) = (self.yaw, self.pitch);
        *self = Client::new();
        self.yaw = yaw;
        self.pitch = pitch;
    }

    /// The room's clock at the page's `now`.
    pub fn room_now(&self, now: i64) -> i64 {
        if self.synced {
            (now + self.offset).max(self.world.now).max(self.floor)
        } else {
            self.world.now
        }
    }

    /// How many answers came in the last two seconds, a second.
    pub fn answers_a_second(&self, now: i64) -> f32 {
        let n = self.heard.iter().filter(|&&t| now - t <= 2_000).count();
        n as f32 / 2.0
    }

    /// The map played.
    pub fn map(&self) -> &'static maps::Map {
        maps::get(self.world.map)
    }

    /// The track of the race on the map played: its own, or Virveln's on
    /// a map without one, as the room has it (`State::track`, Arena 33).
    pub fn track(&self) -> &'static arena_rules::race::Track {
        self.map().track.unwrap_or(&arena_rules::virveln::TRACK)
    }

    /// Whether the room races on skis, each passenger on a sled behind
    /// (Lavinen, Arena 33).
    pub fn skis(&self) -> bool {
        self.race() && self.track().skis
    }

    /// Whether a figure with `hand` in it rides a pair of skis: skis'
    /// own (`weapons::SKIS`, Arena 30), or a bike's in a race on skis.
    pub fn on_skis(&self, hand: u8) -> bool {
        weapons::skis(hand) || (self.skis() && weapons::rides(hand))
    }

    pub fn ground(&self) -> Ground<'static> {
        self.map().ground().without(self.gone())
    }

    /// What of the map that breaks is gone, as the room last said; before
    /// it has said anything, as at the start of a round: the barricades
    /// are not built, and the doors stand.
    pub fn gone(&self) -> u64 {
        if self.live {
            self.world.gone
        } else {
            self.map().unbuilt()
        }
    }

    /// Whether the room takes a shot at its time `room`, as far as the
    /// page can tell: in a round and in the seconds after one, until they
    /// are over by the page's reckoning of the room's clock, and not only
    /// once the room has said so (granskning 0072, fynd 5).
    pub fn may_fight(&self, room: i64) -> bool {
        self.world.may_fight()
            && !(self.world.phase == Phase::RoundEnd && room >= self.world.phase_end)
    }

    /// The player's own figure.
    pub fn me(&self) -> Option<&FigureView> {
        self.world.me()
    }

    pub fn alive(&self) -> bool {
        self.me().is_some_and(|f| f.alive())
    }

    /// The weapon in the player's hand.
    pub fn weapon(&self) -> u8 {
        let Some(f) = self.me() else {
            return weapons::KNIFE;
        };
        match self.hand {
            0 => f.primary,
            1 => f.secondary,
            h if weapons::rides(h) => weapons::BIKE,
            _ => weapons::KNIFE,
        }
    }

    /// Whether the player rides a bike (Arena 19), as the page has it.
    pub fn riding(&self) -> bool {
        weapons::rides(self.hand) && self.alive()
    }

    /// Whether the room races (Arena 32).
    pub fn race(&self) -> bool {
        self.world.setup.mode == mode::RACE
    }

    /// Whether the player sits on the carrier of a bike in a race: its
    /// figure goes where its rider's does, and it says no moves.
    pub fn carried(&self) -> bool {
        self.race() && self.you % 2 == 1 && self.me().is_some()
    }

    /// Whose shop the player buys in: its faction's, or the race's
    /// (Arena 32, `shop::RACE`).
    pub fn shop_kind(&self) -> u8 {
        if self.race() {
            if self.skis() {
                crate::shop::RACE_SKIS
            } else {
                crate::shop::RACE
            }
        } else {
            self.faction()
        }
    }

    /// The bike of the player in a race.
    pub fn bike(&self) -> usize {
        race::bike_of(usize::from(self.you)).min(race::BIKES - 1)
    }

    /// The player's own pace at the room's `t` in a race, as the room
    /// will have it: the boost and the slip its bike has, of what the
    /// room last said (none for a passenger, or out of a race).
    fn my_pace(&self, t: i64) -> i32 {
        if !self.race() || self.carried() {
            return 1000;
        }
        let (k, r) = (self.bike(), &self.world.race);
        // (On skis by the slope too, Arena 33: 1000 on bikes.)
        race::pace_at(r.boost[k], r.slip[k], t) * r.hill[k] / 1000
    }

    /// The first moment after `t` at which the player's pace changes.
    fn my_pace_change(&self, t: i64) -> i64 {
        if !self.race() || self.carried() {
            return i64::MAX;
        }
        let (k, r) = (self.bike(), &self.world.race);
        race::change_after(r.boost[k], r.slip[k], t)
    }

    /// The bike the figure stands at, if it stands at one and rides none:
    /// the nearest, by its place in the room's list.
    pub fn bike_near(&self, now: i64) -> Option<usize> {
        let f = self.me()?;
        if !f.alive()
            || self.riding()
            || !(self.world.phase == Phase::Freeze || self.world.may_fight())
        {
            return None;
        }
        let b = self.my_body(self.room_now(now));
        let w = &self.world;
        (0..w.n_drops)
            .filter(|&k| {
                let d = &w.drops[k];
                d.weapon == weapons::gear::BIKE && arena_rules::drops::within(b.p, b.z, d)
            })
            .min_by_key(|&k| {
                let d = &w.drops[k];
                let (dx, dy) = (i64::from(d.p.0 - b.p.0), i64::from(d.p.1 - b.p.1));
                dx * dx + dy * dy
            })
    }

    /// Whether the player got on its bike in the last few seconds: the
    /// key that gets off it is shown that long.
    pub fn just_mounted(&self, now: i64) -> bool {
        self.riding() && now - self.mounted_at < 4_000
    }

    /// Get on the bike `k` of the room's list: the figure has it in hand,
    /// of its paint, as the room will have it.
    fn mount(&mut self, now: i64, k: usize) {
        let d = self.world.drops[k];
        let id = d.id;
        self.push(|seq| Input::Pick { seq, id });
        self.picked = (id, now);
        self.mounted_at = now;
        self.hand = weapons::BIKE_HAND + d.spare.min(weapons::BIKE_PAINTS - 1);
        self.scoped = false;
        self.burst = 0;
        self.inspect_at = None;
        self.trigger = false;
        self.charge_at = None;
        self.reload_until = 0;
        self.cue(crate::sound::cue::PICK, None, 1.0);
        self.moving_again(now);
    }

    /// Get off the bike: it stands where it was ridden, and the figure
    /// has its long weapon in hand, else its pistol, else its knife, as
    /// the room will have it.
    pub fn get_off(&mut self, now: i64) {
        let Some(f) = self.me().copied() else {
            return;
        };
        // (Nobody gets off in a race, Arena 32.)
        if !self.riding() || self.race() {
            return;
        }
        self.push(|seq| Input::Drop { seq });
        self.hand = if f.primary != weapons::NONE {
            0
        } else if f.secondary != weapons::NONE {
            1
        } else {
            2
        };
        let room = self.room_now(now);
        self.ready = room + i64::from(weapons::get(self.weapon()).draw);
        self.cue(crate::sound::cue::DROP, None, 1.0);
        self.moving_again(now);
    }

    /// The grenade in the player's hand, if that is what is there.
    pub fn nade_in_hand(&self) -> Option<u8> {
        let k = self.hand.checked_sub(nade::SLOT)?;
        (usize::from(k) < nade::KINDS).then_some(k)
    }

    /// How many mines the player carries, as the room last said (Arena
    /// 24).
    pub fn mines_carried(&self) -> u8 {
        self.world.mine.nades[usize::from(nade::MINE)]
    }

    /// How many of grenade `k` the player carries, as the room last said:
    /// one at most but for mines, and a chemist's napalm (Arena 25).
    pub fn nades_carried(&self, k: u8) -> u8 {
        self.world
            .mine
            .nades
            .get(usize::from(k))
            .copied()
            .unwrap_or(0)
    }

    /// Whether the player carries grenade `k`, as the room last said.
    pub fn has_nade(&self, k: u8) -> bool {
        self.world
            .mine
            .nades
            .get(usize::from(k))
            .is_some_and(|n| *n > 0)
    }

    /// The host says what the room is to play.
    pub fn set_up(&mut self, setup: Setup) {
        self.push(|seq| Input::Setup { seq, setup });
    }

    /// The host starts the match afresh.
    pub fn restart(&mut self) {
        self.push(|seq| Input::Restart { seq });
    }

    /// Whether the player is the room's host.
    pub fn hosts(&self) -> bool {
        self.live && self.world.host == self.you
    }

    fn push(&mut self, make: impl FnOnce(u16) -> Input) {
        self.seq = self.seq.wrapping_add(1);
        let input = make(self.seq);
        self.queue.push(input);
    }

    // ---- the answer --------------------------------------------------------

    /// An answer came to a question sent at the page's `sent`; it came at
    /// `now`. False when it cannot be read.
    pub fn answer(&mut self, body: &[u8], sent: i64, now: i64) -> bool {
        let Some(world) = wire::read_view(body) else {
            return false;
        };
        let rtt = (now - sent).max(0);
        // What lies on the ground: what the page sees for the first time
        // fell now, but what was there at the first answer.
        let fresh = if self.live { now } else { i64::MIN / 2 };
        self.fell
            .retain(|&(id, _)| world.drops[..world.n_drops].iter().any(|d| d.id == id));
        for d in &world.drops[..world.n_drops] {
            if !self.fell.iter().any(|&(id, _)| id == d.id) {
                self.fell.push((d.id, fresh));
            }
        }
        // The clock from the quickest of the latest answers: the room's
        // time then was half the way there. One that waited somewhere on
        // the way says the clocks are further apart than they are, by
        // half its wait; the quickest of many has waited least. The page
        // moves its clock to that a little at a time, so that a change
        // of it is not seen as the figures jumping; a long way off, at
        // once.
        let offset = world.now + rtt / 2 - now;
        if self.synced {
            self.floor = self.room_now(now);
        }
        self.samples[self.n_samples % CLOCK_SAMPLES] = (rtt, offset);
        self.n_samples += 1;
        let (least, best) = self
            .samples
            .iter()
            .copied()
            .min_by_key(|(r, _)| *r)
            .unwrap_or((rtt, offset));
        // (A much quicker answer than the one it was set by sets it at
        // once: the first answers may have waited.)
        if !self.synced || (best - self.offset).abs() > 300 || least + 20 < self.offset_rtt {
            self.offset = best;
            self.synced = true;
        } else {
            self.offset += (best - self.offset).clamp(-CLOCK_SLEW, CLOCK_SLEW);
        }
        self.offset_rtt = least;
        self.rtt_least = least;
        self.rtt = if self.rtt == 0 {
            rtt
        } else {
            (self.rtt * 7 + rtt) / 8
        };
        self.heard[self.n_heard % self.heard.len()] = now;
        self.n_heard += 1;
        let room = self.room_now(now);
        // Where things were drawn a moment ago, to glide from.
        let before: [Option<P>; SLOTS] = core::array::from_fn(|i| {
            (self.live && i != usize::from(self.you)).then(|| self.course_body(i, room).p)
        });
        let me_before = self.live.then(|| self.my_body(room).p);
        // In a race the two on a bike change places after every lap, and
        // one who rides with a bot goes over to another who does: the
        // player is the same, in another place of the same race (Arena 32
        // and 34).
        let swapped = self.live
            && world.setup.mode == mode::RACE
            && usize::from(world.you) < SLOTS
            && usize::from(self.you) < SLOTS
            && world.you != self.you;
        let first = !self.live
            || (world.you != self.you && !swapped)
            || world.matches != self.world.matches;
        // A new match in the room the player was in.
        let new_match = self.live && world.you == self.you && world.matches != self.world.matches;
        // What the room has taken is not said again.
        let ack = world.ack;
        self.queue.retain(|input| {
            let seq = match *input {
                Input::Move { seq, .. }
                | Input::Shot { seq, .. }
                | Input::Reload { seq }
                | Input::Hand { seq, .. }
                | Input::Scope { seq, .. }
                | Input::Buy { seq, .. }
                | Input::Setup { seq, .. }
                | Input::Take { seq, .. }
                | Input::Drop { seq }
                | Input::Ability { seq, .. }
                | Input::Pick { seq, .. }
                | Input::Restart { seq }
                | Input::Build { seq, .. } => seq,
                Input::Aim { .. } => return false,
            };
            newer(seq, ack)
        });
        let round_before = self.world.round;
        let place_before = self.you;
        let phase_before = self.world.phase;
        let was_out = self.live && self.world.me().is_some_and(|f| !f.alive());
        let hp_before = self.world.me().map(|f| f.hp);
        // A mine of the team new in the room's word, laid by another of
        // it a moment ago: heard where it lies (Arena 24; the room says
        // nothing else of it, granskning 0100, fynd 1).
        if self.live && !first {
            let team = self.world.me().map(|f| f.team());
            let room = world.now;
            for mine in &world.mines[..world.n_mines] {
                let new = !self.world.mines[..self.world.n_mines]
                    .iter()
                    .any(|k| k.p == mine.p && k.armed == mine.armed);
                let laid = mine.armed - nade::MINE_ARM;
                let alone = world.setup.mode == mode::LAST;
                let ours = !alone && Some(mine.team) == team && mine.by != world.you;
                if new && ours && room - laid < 1_000 {
                    let p = mine.p;
                    let at = [m(i64::from(p.0)), m(i64::from(p.2)), m(i64::from(p.1))];
                    self.cue(crate::sound::cue::DROP, Some(at), 0.8);
                }
            }
        }
        self.world = world;
        // Harm: what it took is shown light on the bar for a moment,
        // from where the bar stood (a second hit before the first has
        // let go adds to it); health that comes back is shown at once.
        if let (Some(before), Some(hp)) = (hp_before, self.world.me().map(|f| f.hp)) {
            if hp < before && !new_match {
                self.hp_trail = (self.trail(now, before).max(before), now);
                self.hurt_took = before - hp;
            } else if hp > before {
                self.hp_trail = (hp, now);
            }
        }
        self.answers = self.answers.wrapping_add(1);
        self.you = self.world.you;
        // The two on the bike changed places: the new rider takes the bar
        // facing the way the bike goes, and the new passenger looks the
        // same way; what was held for the other place is let go.
        if self.live && self.race() && self.you != place_before && place_before != NOBODY {
            let k = self.bike();
            let rider = self.world.fig[2 * k];
            if let Some(f) = self.world.me().copied() {
                self.yaw = f64::from(rider.yaw);
                self.pitch = 0.0;
                self.hand = f.hand;
                self.dir = rider.dir;
                self.moving = false;
                self.duck = false;
            }
            self.swapped_at = now;
            self.sat_behind = usize::from(place_before) % 2 == 1;
        }
        self.live = true;
        if first {
            self.seen_hap = self.world.hap_seq;
            // Begun by the host: said, as its happening is not played.
            if new_match {
                let w = &self.world;
                let said = w.haps[..w.n_haps]
                    .iter()
                    .rev()
                    .find(|h| matches!(h.kind, hap::SETUP | hap::RESTART) && w.now - h.t < 1_500)
                    .map(|h| h.kind);
                self.message = match said {
                    Some(hap::SETUP) => Some((String::from("Värden har bytt spel: ny match"), now)),
                    Some(_) => Some((String::from("Värden startade om matchen"), now)),
                    None => self.message.take(),
                };
            }
            // Come in a moment after someone was put out: the feed says so
            // for the rest of its time, as for those who were there.
            let w = &self.world;
            let lines: Vec<Feed> = w.haps[..w.n_haps]
                .iter()
                .filter(|h| h.kind == hap::OUT && w.now - h.t < FEED_MS)
                .map(|h| self.feed_of(h, now - (w.now - h.t)))
                .collect();
            self.feed = lines;
            // Come in at the end of a round: its most valuable player is
            // still to be seen.
            self.mvp = None;
            if self.world.phase == Phase::RoundEnd {
                let w = &self.world;
                self.mvp = w.haps[..w.n_haps]
                    .iter()
                    .rev()
                    .find(|h| h.kind == hap::ROUND)
                    .and_then(|h| (usize::from(h.c) < SLOTS).then_some(h.c));
            }
            if let Some(f) = self.world.me() {
                self.yaw = f64::from(f.yaw);
                self.pitch = 0.0;
                self.hand = f.hand;
                self.dir = f.dir;
                self.moving = false;
                self.duck = false;
            }
        }
        // Without inputs of its own on the way the room's word on the
        // weapon is the page's.
        let taken = !self.queue.iter().any(|i| {
            matches!(
                i,
                Input::Shot { .. }
                    | Input::Hand { .. }
                    | Input::Reload { .. }
                    | Input::Drop { .. }
                    | Input::Pick { .. }
            )
        });
        if let Some(f) = self.world.me().copied() {
            if taken {
                self.hand = f.hand;
                self.scoped = f.has(flag::SCOPED);
                let mine = self.world.mine;
                self.next_fire = mine.next_shot;
                self.ready = mine.ready;
                self.reload_until = if mine.reload_end == i64::MAX {
                    0
                } else {
                    mine.reload_end
                };
            }
            if !f.alive() {
                self.trigger = false;
                self.scoped = false;
                self.charge_at = None;
            }
        }
        // Out, and standing again in the same round: the player took over
        // a bot. The figure is where the bot was, faces its way, and holds
        // what it held; the eye is not set right from where it was.
        let took = !first
            && was_out
            && self.world.round == round_before
            && self.world.me().is_some_and(|f| f.alive());
        if took {
            if let Some(f) = self.world.me().copied() {
                self.yaw = f64::from(f.yaw);
                self.pitch = f64::from(f.pitch);
                self.hand = f.hand;
                self.dir = f.dir;
                self.moving = false;
                self.duck = false;
                self.walking = false;
            }
            self.charge_at = None;
            self.follow = NOBODY;
            self.killer = (NOBODY, 0);
        }
        // A new round: the figure stands where the room put it and faces
        // the way the team faces at its end of the map. (Not the way the
        // room has it: a question sent before the page heard of the new
        // round may have turned it back already.)
        if self.world.round != round_before && !first {
            if let Some(f) = self.world.me() {
                let side = if self.world.setup.mode == mode::ZONES {
                    u8::from(f.team() != self.world.attack)
                } else {
                    f.team()
                };
                // Where everyone is on their own, each wakes facing its
                // own way: the room's.
                self.yaw = if self.world.setup.mode == mode::LAST {
                    f64::from(f.yaw)
                } else {
                    f64::from(self.map().facing(side))
                };
                self.pitch = 0.0;
            }
            self.punch = (0.0, 0.0);
            self.marks.clear();
            self.taken = [false; SLOTS];
        }
        let room = self.room_now(now);
        for (i, was) in before.iter().enumerate() {
            let Some(was) = was else {
                continue;
            };
            let at = self.course_body(i, room).p;
            let d = [m(i64::from(was.0 - at.0)), m(i64::from(was.1 - at.1))];
            let near = d[0] * d[0] + d[1] * d[1] < 9.0;
            self.slip[i] = if near && !first {
                [self.slip[i][0] + d[0], self.slip[i][1] + d[1]]
            } else {
                [0.0; 2]
            };
        }
        self.at = i64::MIN;
        if let Some(was) = me_before {
            let at = self.my_body(room).p;
            let d = [m(i64::from(was.0 - at.0)), m(i64::from(was.1 - at.1))];
            self.mend = if d[0] * d[0] + d[1] * d[1] < 4.0 && !first && !took {
                [self.mend[0] + d[0], self.mend[1] + d[1]]
            } else {
                [0.0; 2]
            };
        }
        self.happenings(now);
        // What is heard of the answer besides: the round beginning,
        // others loading their weapons, the player's own purchase.
        // The seconds before a round have their tune, when most of them
        // are left: one who comes in late hears none.
        if (first || phase_before != Phase::Freeze)
            && self.world.phase == Phase::Freeze
            && self.world.phase_end - self.room_now(now) >= BUY_TUNE_MS
        {
            self.tune = Some(Tune::Buy);
        }
        if !first {
            if phase_before == Phase::Freeze && self.world.phase == Phase::Play {
                self.cue(crate::sound::cue::ROUND, None, 1.0);
            }
            if self.world.me().is_some_and(|f| f.money < self.money) && self.may_buy() {
                self.cue(crate::sound::cue::BUY, None, 1.0);
            }
        }
        for i in 0..SLOTS {
            let f = &self.world.fig[i];
            let loading = f.present && f.alive() && f.has(flag::RELOADING);
            if loading && !self.reloading[i] && !first && i != usize::from(self.you) {
                let id = f.weapon();
                self.plan_reload(i, id, now, 0.8);
            } else if !loading && self.reloading[i] && i != usize::from(self.you) {
                // Over, or broken off: what was still to come of it is
                // not heard.
                self.acts[i] = self.acts[i].wrapping_add(1);
            }
            self.reloading[i] = loading;
        }
        self.money = self.world.me().map_or(0, |f| f.money);
        true
    }

    /// Something is to be heard.
    /// A happening of the race (Arena 32): what the player hears and is
    /// told of it.
    fn race_hap(&mut self, h: &arena_rules::Hap, now: i64) {
        use crate::sound::cue;
        use race::what;
        let mine = usize::from(h.a) == self.bike() && self.me().is_some();
        let text = match h.b {
            what::GO => {
                self.cue(cue::ALARM, None, 1.0);
                Some(String::from("Kör!"))
            }
            what::LAP if mine => {
                self.cue(cue::TICK, None, 1.0);
                Some(if h.c + 1 >= race::LAPS {
                    String::from("Sista varvet!")
                } else {
                    format!("Varv {} av {}", h.c + 1, race::LAPS)
                })
            }
            what::ITEM if mine => {
                self.cue(cue::PICK, None, 1.0);
                Some(format!(
                    "Ni fick {}",
                    crate::race_hud::item_name(h.c, self.skis())
                ))
            }
            what::SLIP if mine => {
                self.cue(cue::SCREECH, None, 1.0);
                Some(String::from("Ni halkar!"))
            }
            what::TOLL if mine => {
                self.cue(cue::BUY, None, 1.0);
                Some(if h.c == 1 {
                    // (In Lavinen's mine, Arena 33.)
                    let toll = if self.skis() { "Gruvtull" } else { "Vägtull" };
                    format!("{toll}: {} $", race::TOLL_PRICE)
                } else {
                    String::from("Inga pengar till tullen!")
                })
            }
            what::USED if h.c == race::item::JAMMER => {
                self.cue(cue::BOOM, None, 0.6);
                let by = race::bike_of(usize::from(h.a));
                Some(String::from(match (by == self.bike(), self.skis()) {
                    (true, false) => "Störsändaren slog ut alla andras cyklar",
                    (true, true) => "Störsändaren slog ut alla andras slädar",
                    (false, false) => "Störsändare! Cykeln tappar kraften",
                    (false, true) => "Störsändare! Släden tappar kraften",
                }))
            }
            what::USED if race::bike_of(usize::from(h.a)) == self.bike() => {
                self.cue(cue::WHOOSH, None, 0.8);
                None
            }
            // (One came over to ride with the other, Arena 34.)
            what::PAIR if mine => {
                self.cue(cue::ALARM, None, 0.7);
                let mate = self.world.fig[usize::from(self.you) ^ 1].name();
                Some(format!("Nu åker du med {mate}"))
            }
            what::SWAP if mine => {
                self.cue(cue::ALARM, None, 0.7);
                Some(String::from(if self.carried() {
                    "Byte! Du skjuter nu"
                } else if self.skis() {
                    "Byte! Du åker nu"
                } else {
                    "Byte! Du kör nu"
                }))
            }
            _ => None,
        };
        if let Some(text) = text {
            self.message = Some((text, now));
        }
    }

    fn cue(&mut self, kind: usize, at: Option<[f32; 3]>, gain: f32) {
        // More than a frame can play is not kept.
        if self.cues.len() < 48 {
            self.cues.push(Cue { kind, at, gain });
        }
    }

    /// The work of figure `i`'s hands on weapon `id` as it reloads, heard
    /// from `now` over the reload's time; what they were at before is cut
    /// short.
    fn plan_reload(&mut self, i: usize, id: u8, now: i64, gain: f32) {
        let w = weapons::get(id);
        self.acts[i] = self.acts[i].wrapping_add(1);
        for &(at, kind) in crate::sound::reload_plan(id) {
            let due = now + i64::from(w.reload) * i64::from(at) / 1_000;
            self.plan(i, due, kind, gain);
        }
    }

    /// The work of figure `i`'s hands on weapon `id` after a shot: the
    /// pump, the bolt.
    fn plan_cycle(&mut self, i: usize, id: u8, now: i64, gain: f32) {
        for &(ms, kind) in crate::sound::cycle_plan(id) {
            self.plan(i, now + i64::from(ms), kind, gain);
        }
    }

    fn plan(&mut self, i: usize, due: i64, kind: usize, gain: f32) {
        if i < SLOTS && self.later.len() < 64 {
            self.later.push(Later {
                due,
                kind,
                who: i as u8,
                act: self.acts[i],
                gain,
            });
        }
    }

    /// Whom the player's team sees, looked for every [`SPOT_EVERY_MS`]: a
    /// figure of the other team that a figure of the player's (the player
    /// too) has in front of it, near enough, with nothing between the
    /// one's eyes and the other's chest. One seen stays seen on the map
    /// for [`SPOT_KEEP_MS`]. Where everyone is on their own nobody is.
    #[inline(never)]
    pub fn spot(&mut self, now: i64, room: i64) {
        if now < self.spotted_at.saturating_add(SPOT_EVERY_MS) {
            return;
        }
        self.spotted_at = now;
        let w = &self.world;
        if w.setup.mode == mode::LAST {
            return;
        }
        let me = usize::from(self.you);
        let Some(mine) = w.fig.get(me).map(|f| f.team()) else {
            return;
        };
        let g = self.ground();
        let chemists = self.faction_of_team(mine) == arena_rules::faction::CHEMISTS;
        let reach = SPOT_REACH_M * i64::from(arena_rules::geo::M);
        let bodies: Vec<_> = (0..SLOTS).map(|i| self.course_body(i, room)).collect();
        for j in 0..SLOTS {
            let them = &w.fig[j];
            if !(them.present && them.alive()) || them.team() == mine {
                continue;
            }
            let chest = shot::chest_of(&bodies[j]);
            // One in its shadow is seen only near, as the bots see it; and a
            // team of chemists sees through smoke (granskning 0096, fynd 4).
            let shadow = them.fx & arena_rules::wire::fx::SHADOW != 0;
            let seen = (0..SLOTS).any(|i| {
                let us = &w.fig[i];
                if !(us.present && us.alive()) || us.team() != mine {
                    return false;
                }
                let eye = shot::eye_of(&bodies[i]);
                let (dx, dy) = (chest.0 - eye.0, chest.1 - eye.1);
                let far = libm::sqrt((dx * dx + dy * dy) as f64);
                if far > reach as f64 || (shadow && far > SHADOW_SEEN_M * f64::from(M)) {
                    return false;
                }
                let yaw = if i == me { self.yaw as u16 } else { us.yaw };
                let (fx, fy) = arena_rules::trig::flat(yaw);
                let one = f64::from(arena_rules::trig::ONE);
                let ahead = (dx as f64 * f64::from(fx) + dy as f64 * f64::from(fy)) / one;
                (far < f64::from(arena_rules::geo::M) || ahead > SPOT_WIDE * far)
                    && shot::clear(&g, eye, chest)
                    && (chemists || !arena_rules::nade::hidden(&w.clouds, room, eye, chest))
            });
            if seen {
                self.seen_until[j] = now + SPOT_KEEP_MS;
            }
        }
    }

    /// Whether figure `i` is on the map as seen by the player's team.
    pub fn seen(&self, i: usize, now: i64) -> bool {
        self.seen_until.get(i).is_some_and(|&t| now < t)
    }

    /// Figure `i` fired weapon `id` from `at` (`None`: the player's own):
    /// the village answers when the salvo has ended, unless it fires
    /// again before that. Not the knife's.
    fn tail_after(&mut self, i: usize, id: u8, at: Option<[f32; 3]>, now: i64) {
        if i >= SLOTS || weapons::melee(id) {
            return;
        }
        let w = weapons::get(id);
        self.tails[i] = Some(Tail {
            due: now + i64::from(w.interval) + TAIL_AFTER_MS,
            kind: crate::sound::cue::TAIL + crate::sound::far_of(id),
            at,
        });
    }

    /// The hands' work that is due, heard from where each figure is, if
    /// the figure has not begun anything else since and is still in; and
    /// the village's answer to each salvo that has ended, from where it
    /// was fired.
    #[inline(never)]
    fn hear_later(&mut self, now: i64, room: i64) {
        // Each fire is heard burning, a play every 1.7 s of its two.
        let fires = self.world.fires;
        self.burning
            .retain(|(t0, _)| fires.iter().any(|f| f.t0 == *t0 && f.until > room));
        for f in fires.iter().filter(|f| f.until > room && f.t0 <= room) {
            let at = [
                m(i64::from(f.p.0)),
                m(i64::from(f.p.2)) + 0.5,
                m(i64::from(f.p.1)),
            ];
            match self.burning.iter().position(|(t0, _)| *t0 == f.t0) {
                Some(k) if now >= self.burning[k].1 => {
                    self.burning[k].1 = now + 1_700;
                    self.cue(crate::sound::cue::BURN, Some(at), 1.0);
                }
                Some(_) => {}
                None => {
                    // The first after its catching.
                    self.burning.push((f.t0, now + 600));
                }
            }
        }
        for i in 0..SLOTS {
            if let Some(t) = self.tails[i].filter(|t| t.due <= now) {
                self.tails[i] = None;
                self.cue(t.kind, t.at, 1.0);
            }
        }
        if self.later.is_empty() {
            return;
        }
        let mut due = Vec::new();
        self.later.retain(|l| {
            let is = l.due <= now;
            if is {
                due.push(*l);
            }
            !is
        });
        let me = usize::from(self.you);
        for l in due {
            let i = usize::from(l.who);
            let f = &self.world.fig[i];
            if l.act != self.acts[i] || !(f.present && f.alive()) {
                continue;
            }
            let at = if i == me {
                None
            } else {
                let p = self.drawn(i, room);
                Some([p[0], p[1] + 1.2, p[2]])
            };
            self.cue(l.kind, at, l.gain);
        }
    }

    /// A shot that ended at `end` (the room's units: along the floor,
    /// then up), which is `at` in the page's metres, heard as what it
    /// ended in. One that ended in the air, at the end of its reach, is
    /// not heard.
    fn impact(&mut self, end: (i64, i64, i64), at: [f32; 3]) {
        if let Some(g) = self.met(end) {
            self.cue(crate::sound::cue::IMPACT + g, Some(at), 0.7);
        }
    }

    /// Whether another figure stands in the swing of a knife from `eye`
    /// along `d` reaching `reach`, as the room finds whom a blow lands on
    /// (`arena_rules::KNIFE_CONE`): its chest or head within the reach,
    /// not more than about 32 degrees off, with nothing between.
    #[inline(never)]
    fn someone_in_swing(&self, room: i64, eye: shot::V, d: (i32, i32, i32), reach: i32) -> bool {
        let ground = self.ground();
        (0..SLOTS).any(|j| {
            let f = &self.world.fig[j];
            if j == usize::from(self.you) || !f.present || !f.alive() {
                return false;
            }
            let b = self.body(j, room);
            [shot::chest_of(&b), shot::head_of(&b)]
                .into_iter()
                .any(|to| {
                    let v = (to.0 - eye.0, to.1 - eye.1, to.2 - eye.2);
                    let far = arena_rules::geo::isqrt(v.0 * v.0 + v.1 * v.1 + v.2 * v.2);
                    if far == 0 || far > i64::from(reach) + shot::BODY_R {
                        return false;
                    }
                    let along =
                        (v.0 * i64::from(d.0) + v.1 * i64::from(d.1) + v.2 * i64::from(d.2)) * 1000
                            / (far * i64::from(trig::ONE));
                    along >= arena_rules::KNIFE_CONE && shot::clear(&ground, eye, to)
                })
        })
    }

    /// What a shot or the knife that ended at `end` met, to the ear
    /// ([`crate::sound::ground`]): none when it ended in the air.
    fn met(&self, end: (i64, i64, i64)) -> Option<usize> {
        let solid = match self.ground().struck(end) {
            Struck::Air => return None,
            Struck::Floor => None,
            Struck::Solid(l) => Some(l),
        };
        Some(self.ground_of(solid))
    }

    /// What `solid` (or the map's floor, `None`) is to a foot or a shot
    /// ([`crate::sound::ground_of`]).
    fn ground_of(&self, solid: Option<u8>) -> usize {
        crate::sound::ground_of(solid, self.map().theme)
    }

    /// A bullet from `from` to `to` that passes the player's ear near
    /// enough is heard going past, where it passed nearest. One that ends
    /// before it comes to the ear, or in the player, is not.
    pub(crate) fn whiz(&mut self, from: [f32; 3], to: [f32; 3], room: i64) {
        let me = usize::from(self.you);
        if me >= SLOTS || !self.alive() {
            return;
        }
        let p = self.my_drawn(room);
        let ear = [p[0], p[1] + self.eye_height(me), p[2]];
        let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let len2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
        if len2 < 1.0 {
            return;
        }
        let e = [ear[0] - from[0], ear[1] - from[1], ear[2] - from[2]];
        let t = (e[0] * d[0] + e[1] * d[1] + e[2] * d[2]) / len2;
        if t <= 0.0 || t >= 1.0 {
            return;
        }
        let c = [from[0] + d[0] * t, from[1] + d[1] * t, from[2] + d[2] * t];
        let off = [ear[0] - c[0], ear[1] - c[1], ear[2] - c[2]];
        let near = libm::sqrtf(off[0] * off[0] + off[1] * off[1] + off[2] * off[2]);
        if (0.3..WHIZ_M).contains(&near) {
            self.cue(crate::sound::cue::WHIZ, Some(c), 1.0 - 0.6 * near / WHIZ_M);
        }
    }

    /// The line of the feed for the happening `h`, of kind `hap::OUT`, as
    /// shown from `since` on.
    fn feed_of(&self, h: &arena_rules::Hap, since: i64) -> Feed {
        let w = &self.world;
        let name = |i: u8| {
            w.fig
                .get(usize::from(i))
                .map(|f| String::from(f.name()))
                .unwrap_or_default()
        };
        // Where everyone is on their own, the player is of one colour and
        // everyone else of the other.
        let alone = w.setup.mode == mode::LAST;
        let you = self.you;
        let team = |i: u8| {
            if alone {
                u8::from(i != you)
            } else {
                w.fig.get(usize::from(i)).map_or(0, |f| f.team())
            }
        };
        let (assist, flash) = (out::assist(h.at.2), out::flash(h.at.2));
        let helper = |i: u8| (usize::from(i) < SLOTS).then(|| (name(i), team(i)));
        Feed {
            // Put out by the ring (or its own grenade): nobody put it out.
            by: if h.a == h.b { String::new() } else { name(h.a) },
            by_team: team(h.a),
            out: name(h.b),
            out_team: team(h.b),
            weapon: h.c,
            how: out::how(h.at.2),
            assist: helper(assist),
            flash: helper(flash),
            mine: you < NOBODY && [h.a, h.b, assist, flash].contains(&you),
            since,
        }
    }

    /// What happened since the last answer: tracers and marks of others'
    /// shots, hits, the feed and the lines in the middle.
    fn happenings(&mut self, now: i64) {
        let w = self.world.clone();
        let n = w.n_haps as u32;
        let first = w.hap_seq.wrapping_sub(n);
        let mut haps = Vec::new();
        for k in 0..n {
            let seq = first.wrapping_add(k);
            if seq.wrapping_sub(self.seen_hap) < 0x8000_0000 {
                haps.push(w.haps[k as usize]);
            }
        }
        self.seen_hap = w.hap_seq;
        let room = self.room_now(now);
        for h in haps {
            let at = [
                m(i64::from(h.at.0)),
                m(i64::from(h.at.2)),
                m(i64::from(h.at.1)),
            ];
            match h.kind {
                hap::SHOT => {
                    // A mage sees the one who fired, but not a silenced
                    // pistol (granskning 0102, fynd 2).
                    if !weapons::quiet(h.c & !weapons::HEAVY) {
                        if let Some(p) = self.pace.get_mut(usize::from(h.a)) {
                            p.fired_at = now;
                        }
                    }
                    // A hard fight about the player rings its ears a little:
                    // a dozen shots of others near it within two seconds. Not
                    // its own: a magazine of its own rang them twice, the
                    // light machine gun's every second (granskning 0097, fynd
                    // 5, the builder's decision).
                    let quiet = weapons::quiet(h.c & !weapons::HEAVY);
                    if usize::from(h.a) < SLOTS && h.a != self.you && !quiet {
                        let from = self.drawn(usize::from(h.a), room);
                        if self.near(from, LOUD_M, room) > 0.0 {
                            self.loud.rotate_left(1);
                            self.loud[LOUD_SHOTS - 1] = now;
                            if now - self.loud[0] < LOUD_MS {
                                self.deafen(now, 0.45);
                                self.loud = [i64::MIN / 2; LOUD_SHOTS];
                            }
                        }
                    }
                    // (The knife's heavy blow is said with a bit of its
                    // own; it is heard as the knife.)
                    let wid = h.c & !weapons::HEAVY;
                    // A launcher's round flies and is drawn as it does
                    // (`nade::SHELL`), and a staff's bolt (Arena 25): no
                    // line of light, nothing hit.
                    let flies = weapons::flies(wid).is_some();
                    if h.a != self.you && flies {
                        let from = self.muzzle_of(usize::from(h.a), room);
                        self.cue(crate::sound::cue::SHOT + usize::from(wid), Some(from), 1.0);
                        self.tail_after(usize::from(h.a), wid, Some(from), now);
                    } else if h.a != self.you {
                        let from = self.muzzle_of(usize::from(h.a), room);
                        // A silenced pistol's shot is not seen, heard
                        // little and answered by no echo (Arena 25).
                        if !quiet {
                            self.tracers.push(Tracer {
                                from,
                                to: at,
                                since: now,
                            });
                        }
                        let wid = wid.min(weapons::WEAPONS.len() as u8 - 1);
                        let gain = if quiet { QUIET_GAIN } else { 1.0 };
                        self.cue(crate::sound::cue::SHOT + usize::from(wid), Some(from), gain);
                        if !quiet {
                            self.tail_after(usize::from(h.a), wid, Some(from), now);
                        }
                        let end = (i64::from(h.at.0), i64::from(h.at.1), i64::from(h.at.2));
                        if weapons::melee(wid) {
                            // Another's knife: on a body, or on what it
                            // reached, or the swish alone (Arena 19); an
                            // axe too (Arena 25).
                            if h.b != NOBODY {
                                self.cue(crate::sound::cue::FLESH, Some(at), 1.0);
                            } else if let Some(g) = self.met(end) {
                                self.cue(crate::sound::cue::BLADE + g, Some(at), 0.9);
                            }
                        } else if h.b == NOBODY {
                            self.impact(end, at);
                        }
                        // (Not one that hit the player: it is felt, not
                        // heard going past, granskning 0074, fynd 3.)
                        if wid != weapons::KNIFE && h.b != self.you {
                            self.whiz(from, at, room);
                        }
                        self.plan_cycle(usize::from(h.a), wid, now, 0.8);
                    }
                    // The player's own knife on a body, as the room says.
                    if h.a == self.you && weapons::melee(wid) && h.b != NOBODY {
                        self.cue(crate::sound::cue::FLESH, Some(at), 1.0);
                    }
                    if !flies {
                        self.mark(at, h.b != NOBODY, weapons::melee(wid), now);
                    }
                }
                hap::HIT => {
                    if let Some(p) = self.pace.get_mut(usize::from(h.b)) {
                        p.hurt_at = now;
                    }
                    // The ring's harm, and a figure's own grenade, is a
                    // hit of the figure on itself: no hit the player dealt.
                    if h.a == self.you && h.b != self.you {
                        self.hit_at = now;
                        self.hit_head = h.at.2 == 1;
                        let kind = if self.hit_head {
                            crate::sound::cue::HEAD
                        } else {
                            crate::sound::cue::HIT
                        };
                        self.cue(kind, None, 1.0);
                    }
                    if h.b == self.you {
                        self.cue(crate::sound::cue::HURT, None, 1.0);
                        self.hurt_at = now;
                        let me = self.my_body(room).p;
                        let them = self.course_body(usize::from(h.a), room).p;
                        self.hurt_from =
                            trig::yaw_of(i64::from(them.0 - me.0), i64::from(them.1 - me.1));
                        // Harm from nowhere in particular has no way.
                        self.hurt_self = h.a == h.b;
                    }
                }
                hap::OUT => {
                    if usize::from(h.b) < SLOTS && h.b != self.you {
                        let p = self.drawn(usize::from(h.b), room);
                        self.cue(crate::sound::cue::OUT, Some([p[0], p[1] + 0.8, p[2]]), 1.0);
                    }
                    let name = |i: u8| {
                        w.fig
                            .get(usize::from(i))
                            .map(|f| String::from(f.name()))
                            .unwrap_or_default()
                    };
                    let how = out::how(h.at.2);
                    let (assist, flash) = (out::assist(h.at.2), out::flash(h.at.2));
                    self.feed.push(self.feed_of(&h, now));
                    if h.b == self.you && h.c == weapons::STORM {
                        self.message = Some((String::from("Ringen slog ut dig"), now));
                    } else if h.b == self.you {
                        let by = name(h.a);
                        self.message = Some((format!("{by} slog ut dig"), now));
                        // The eye goes to whoever put the player out, for a
                        // while (the owner, 14 December).
                        if usize::from(h.a) < SLOTS && h.a != self.you {
                            self.killer = (h.a, h.t + KILLER_MS);
                        }
                    } else if h.a == self.you {
                        // The player's own: said in the middle, a shot in
                        // the head by its name, and one through another
                        // figure.
                        let out = name(h.b);
                        // One of the player's own team: said as such,
                        // with what it cost (granskning 0061, fynd 3).
                        let mate = self.world.setup.mode != mode::LAST
                            && h.a != h.b
                            && w.fig.get(usize::from(h.a)).map(FigureView::team)
                                == w.fig.get(usize::from(h.b)).map(FigureView::team);
                        let text = if mate {
                            format!(
                                "Du slog ut din lagkamrat {out} – {} $",
                                arena_rules::TEAM_KILL_COST
                            )
                        } else if how & out::BODY != 0 {
                            format!("Genom två! Du slog ut {out}")
                        } else if how & out::HEAD != 0 {
                            format!("Huvudskott! Du slog ut {out}")
                        } else {
                            format!("Du slog ut {out}")
                        };
                        self.message = Some((text, now));
                    } else if flash == self.you {
                        let out = name(h.b);
                        self.message = Some((format!("Bländassist: {out} är ute"), now));
                    } else if assist == self.you {
                        let out = name(h.b);
                        self.message = Some((format!("Assist: {out} är ute"), now));
                    }
                }
                // The race (Arena 32): the lights, laps, items, slips,
                // the toll, and who won.
                hap::RACE => self.race_hap(&h, now),
                hap::MATCH if self.race() => {
                    let won = usize::from(h.a) == self.bike() && self.me().is_some();
                    if self.me().is_some() {
                        self.tune = Some(if won { Tune::MatchWon } else { Tune::MatchLost });
                    }
                    let text = if won {
                        String::from("Ni vann loppet!")
                    } else if usize::from(h.a) < race::BIKES {
                        format!(
                            "{} vann loppet",
                            crate::race_hud::bike_name(&w, usize::from(h.a))
                        )
                    } else {
                        String::from("Loppet är slut")
                    };
                    self.message = Some((text, now));
                }
                hap::ROUND if self.world.setup.mode == mode::LAST => {
                    // The last one standing: the winner, by its place.
                    self.mvp = (usize::from(h.a) < SLOTS).then_some(h.a);
                    let won = h.a == self.you;
                    if self.me().is_some() {
                        let kind = if won {
                            crate::sound::cue::WON
                        } else {
                            crate::sound::cue::LOST
                        };
                        self.cue(kind, None, 1.0);
                        self.tune = Some(if won { Tune::Won } else { Tune::Lost });
                    }
                    let name = w
                        .fig
                        .get(usize::from(h.a))
                        .map(|f| String::from(f.name()))
                        .unwrap_or_default();
                    let text = if won {
                        String::from("Du är sist kvar!")
                    } else if usize::from(h.a) < SLOTS {
                        format!("{name} är sist kvar")
                    } else {
                        String::from("Ingen står kvar")
                    };
                    self.message = Some((text, now));
                }
                hap::ROUND => {
                    self.mvp = (usize::from(h.c) < SLOTS).then_some(h.c);
                    if let (0 | 1, Some(me)) = (h.a, self.me()) {
                        let won = me.team() == h.a;
                        let kind = if won {
                            crate::sound::cue::WON
                        } else {
                            crate::sound::cue::LOST
                        };
                        self.cue(kind, None, 1.0);
                        self.tune = Some(if won { Tune::Won } else { Tune::Lost });
                    }
                    // Who won, and in the zone game how: by holding a
                    // zone (2) or by keeping them until the time was
                    // out (1).
                    let zones = self.world.setup.mode == arena_rules::mode::ZONES;
                    let flag = self.world.setup.mode == mode::FLAG;
                    let text = match (h.a, h.b) {
                        (0 | 1, 2) => {
                            format!("{} höll zonen och vann rundan", TEAMS[usize::from(h.a)])
                        }
                        // The game of the flag: brought home (3), or the
                        // time out with nobody's (Arena 26).
                        (0 | 1, 3) => {
                            format!(
                                "{} tog hem flaggan och vann rundan",
                                TEAMS[usize::from(h.a)]
                            )
                        }
                        (_, 1) if flag => String::from("Tiden är ute: ingen tog hem flaggan"),
                        (0 | 1, 1) if zones => {
                            format!(
                                "Tiden är ute: {} försvarade zonerna",
                                TEAMS[usize::from(h.a)]
                            )
                        }
                        (0 | 1, _) => format!("{} vann rundan", TEAMS[usize::from(h.a)]),
                        _ => String::from("Ingen vann rundan"),
                    };
                    self.message = Some((text, now));
                }
                // The last one standing has won a game of one round: it
                // hears so; the others have heard that they lost.
                hap::MATCH if self.world.setup.mode == mode::LAST => {
                    if h.a == self.you && self.me().is_some() {
                        self.tune = Some(Tune::MatchWon);
                    }
                }
                hap::MATCH => {
                    if let (0 | 1, Some(me)) = (h.a, self.me()) {
                        self.tune = Some(if me.team() == h.a {
                            Tune::MatchWon
                        } else {
                            Tune::MatchLost
                        });
                    }
                    let text = match h.a {
                        0 | 1 => format!("{} vann matchen", TEAMS[usize::from(h.a)]),
                        // Seven rounds of the flag and even (granskning
                        // 0103, fynd 7).
                        _ if self.world.setup.mode == mode::FLAG => {
                            String::from("Oavgjort efter sju rundor")
                        }
                        _ => String::from("Matchen är slut"),
                    };
                    self.message = Some((text, now));
                }
                hap::TAKE => {
                    if let Some(t) = self.taken.get_mut(usize::from(h.b)) {
                        *t = true;
                    }
                    let name = |i: u8| {
                        w.fig
                            .get(usize::from(i))
                            .map(|f| String::from(f.name()))
                            .unwrap_or_default()
                    };
                    let text = if h.a == self.you {
                        format!("Du tog över {}", name(h.b))
                    } else {
                        format!("{} tog över {}", name(h.a), name(h.b))
                    };
                    self.message = Some((text, now));
                }
                // The flag (Arena 26): taken, fallen, or back in the
                // middle by itself; brought home is the round's.
                hap::FLAG => {
                    let mine = self.me().map(FigureView::team);
                    let theirs = w.fig.get(usize::from(h.a)).filter(|f| f.present);
                    let ours = theirs.is_some_and(|f| Some(f.team()) == mine);
                    let name = theirs.map(|f| String::from(f.name())).unwrap_or_default();
                    let text = match h.b {
                        arena_rules::flag::what::TAKEN if h.a == self.you => {
                            self.cue(crate::sound::cue::PICK, None, 1.0);
                            Some(String::from("Du har flaggan – bär hem den till din start"))
                        }
                        arena_rules::flag::what::TAKEN => {
                            let kind = if ours {
                                crate::sound::cue::TICK
                            } else {
                                crate::sound::cue::ALARM
                            };
                            self.cue(kind, None, 1.0);
                            Some(format!("{name} tog flaggan"))
                        }
                        arena_rules::flag::what::DROPPED => {
                            self.cue(crate::sound::cue::DROP, Some(at), 1.0);
                            (h.a != self.you).then(|| String::from("Flaggan föll"))
                        }
                        arena_rules::flag::what::RETURNED => {
                            self.cue(crate::sound::cue::TICK, None, 1.0);
                            Some(String::from("Flaggan är tillbaka i mitten"))
                        }
                        _ => None,
                    };
                    if let Some(text) = text {
                        self.message = Some((text, now));
                    }
                }
                // Explosive set is heard as something laid down (Arena
                // 27).
                hap::THROW if h.a != self.you && h.b == nade::C4 => {
                    self.cue(crate::sound::cue::DROP, Some(at), 1.0);
                }
                hap::THROW if h.a != self.you => {
                    self.cue(crate::sound::cue::THROW, Some(at), 1.0);
                }
                hap::BANG => {
                    let kind = match h.b {
                        nade::HE | nade::SHELL | nade::C4 => crate::sound::cue::BOOM,
                        nade::FLASH | nade::BOLT => crate::sound::cue::POP,
                        nade::FIRE | nade::FIREBALL => crate::sound::cue::IGNITE,
                        _ => crate::sound::cue::HISS,
                    };
                    self.cue(kind, Some(at), 1.0);
                    // A launcher's round bursts as a grenade does, and a
                    // fireball too, smaller (Arena 23).
                    // (And explosive, Arena 27.)
                    let bursts = matches!(h.b, nade::HE | nade::SHELL | nade::FIREBALL | nade::C4);
                    self.blasts.push(Blast {
                        at,
                        kind: if bursts { nade::HE } else { h.b },
                        since: now,
                    });
                    // A blast near by rings the ears (the owner, 14
                    // December).
                    if bursts {
                        let near = self.near(at, 9.0, room);
                        if near > 0.15 {
                            self.deafen(now, near.min(1.0));
                        }
                    }
                    // An explosion near by throws the view.
                    if bursts {
                        let near = self.near(at, 12.0, room);
                        self.punch.0 += 900.0 * near * if h.t % 2 == 0 { 1.0 } else { -1.0 };
                        self.punch.1 += 1_400.0 * near;
                    }
                    // Blinded for a while: the ears ring.
                    let mine = self.world.mine;
                    if h.b == nade::FLASH && mine.blind - mine.blind_t > 900 && mine.blind > room {
                        self.cue(crate::sound::cue::RING, None, 0.8);
                    }
                }
                // What breaks breaks, and a barricade is nailed up (Arena 22).
                hap::BROKE => {
                    let kind = if matches!(
                        h.c,
                        arena_rules::maps::look::PANEL | arena_rules::maps::look::WELDED
                    ) {
                        crate::sound::cue::CRUMBLE
                    } else {
                        crate::sound::cue::SPLINTER
                    };
                    self.cue(kind, Some(at), 1.0);
                }
                hap::BUILT => {
                    self.cue(crate::sound::cue::HAMMER, Some(at), 1.0);
                }
                // A faction's ability used (Arena 23): heard where it was,
                // the player's own in its ears.
                hap::ABILITY => {
                    use arena_rules::faction;
                    let kind = match h.b {
                        faction::INFILTRATORS => crate::sound::cue::SHADOW,
                        faction::BARBARIANS => crate::sound::cue::CRY,
                        faction::MAGES => crate::sound::cue::WHOOSH,
                        faction::CYBORGS => crate::sound::cue::SCAN,
                        _ => crate::sound::cue::THROW,
                    };
                    let place = (h.a != self.you).then_some(at);
                    self.cue(kind, place, 1.0);
                }
                hap::SETUP => {
                    self.message = Some((String::from("Värden har bytt spel: ny match"), now));
                }
                hap::RESTART => {
                    self.message = Some((String::from("Värden startade om matchen"), now));
                }
                _ => {}
            }
        }
        if self.feed.len() > 6 {
            let extra = self.feed.len() - 6;
            self.feed.drain(..extra);
        }
        self.blasts.retain(|b| now - b.since < BLAST_MS);
        self.zones_heard(now);
    }

    /// The zone game's sounds: a tick each second for those who take a
    /// zone, and a call for those who defend when one begins to be
    /// taken, and again every few seconds while it is.
    #[inline(never)]
    fn zones_heard(&mut self, now: i64) {
        let w = &self.world;
        let on = w.setup.mode == mode::ZONES && w.phase == Phase::Play;
        let up = if on { w.zone_up } else { [false; 2] };
        let Some(team) = self.me().map(|f| f.team()) else {
            self.zone_was = up;
            return;
        };
        let any = up[0] || up[1];
        let began = (up[0] && !self.zone_was[0]) || (up[1] && !self.zone_was[1]);
        self.zone_was = up;
        if !any {
            return;
        }
        if team == self.world.attack {
            if now - self.zone_cue >= 1_000 {
                self.zone_cue = now;
                self.cue(crate::sound::cue::TICK, None, 0.6);
            }
        } else if began || now - self.zone_cue >= 4_000 {
            self.zone_cue = now;
            self.cue(crate::sound::cue::ALARM, None, 0.8);
        }
    }

    /// Follow the grenades in the air on to the room's time `room`, from
    /// where the page last had them: a beat or two a frame, by the room's
    /// own rule (`nade::step`). An answer from the room puts each back
    /// where the room has it. The page does not take a flight from the
    /// room's last word every frame: when answers are late that is fifty
    /// beats a grenade a frame, and more than a frame may cost.
    fn fly(&mut self, room: i64) {
        let fresh = self.flown != self.world.now;
        self.flown = self.world.now;
        let ground = self.ground();
        for k in 0..self.world.n_nades.min(nade::NADES) {
            let n = self.world.nades[k];
            let f = &mut self.flights[k];
            if fresh || f.id != n.id || f.kind != n.kind {
                *f = Flight {
                    id: n.id,
                    kind: n.kind,
                    p: n.p,
                    v: n.v,
                    q: n.p,
                    w: n.v,
                    at: n.step_at,
                    lies: n.step_at == i64::MAX,
                    primed: false,
                    lies_next: false,
                };
            }
            if f.lies {
                continue;
            }
            // Where it is a beat on, once; then as many beats as have
            // gone, a few at most: one that is far behind catches up over
            // the next frames.
            for _ in 0..4 {
                if !f.primed && f.kind == nade::BIKE_ROLL {
                    // A bike rolling on by itself goes along the floor,
                    // slower each beat, as the room rolls it, and stops
                    // where the room stops it (Arena 24; granskning 0101,
                    // fynd 4); the room says whom it ran into.
                    let (p, v) = (f.p, f.v);
                    let w = arena_rules::ride::slowed((v.0, v.1));
                    let on = arena_rules::ride::rolled(&ground, p, (v.0, v.1));
                    f.q = on.unwrap_or(p);
                    f.w = (w.0, w.1, v.2);
                    f.lies_next = on.is_none();
                    f.primed = true;
                }
                if !f.primed && f.kind == nade::DRONE {
                    // A drone of the race flies level, as the room
                    // last steered it (Arena 32).
                    let b = nade::BEAT as i32;
                    f.q = (f.p.0 + f.v.0 * b, f.p.1 + f.v.1 * b, f.p.2);
                    f.w = f.v;
                    f.lies_next = false;
                    f.primed = true;
                }
                if !f.primed {
                    (f.q, f.w) = (f.p, f.v);
                    // A launcher's round, and a mage's fireball, stops
                    // where it meets something: the room bursts it there
                    // (granskning 0096, fynd 6).
                    let shell = nade::flies(f.kind);
                    let (lies, met) = nade::flight(&ground, &mut f.q, &mut f.w, shell);
                    f.lies_next = lies || (shell && met);
                    f.primed = true;
                }
                if f.at > room {
                    break;
                }
                (f.p, f.v) = (f.q, f.w);
                if f.lies_next {
                    f.lies = true;
                    break;
                }
                f.at += nade::BEAT;
                f.primed = false;
            }
        }
    }

    /// The tyres of a bike rolling on by itself heard where it is drawn,
    /// as a rider's are, the slower the seldomer and the softer.
    #[inline(never)]
    fn hear_rolling(&mut self, now: i64, room: i64) {
        let w = &self.world;
        let rolling: Vec<(usize, u16, i32)> = (0..w.n_nades.min(nade::NADES))
            .filter(|&k| w.nades[k].kind == nade::BIKE_ROLL && !self.flights[k].lies)
            .map(|k| {
                let v = self.flights[k].v;
                (k, w.nades[k].id, arena_rules::ride::speed((v.0, v.1)))
            })
            .collect();
        self.bike_heard
            .retain(|&(id, _)| rolling.iter().any(|&(_, n, _)| n == id));
        for (k, id, fast) in rolling {
            if fast <= 0 {
                continue;
            }
            // A tyre's turn heard every metre and a half it goes.
            let every = i64::from(3 * M / 2) / i64::from(fast);
            let last = self.bike_heard.iter().find(|h| h.0 == id).map(|h| h.1);
            if last.is_some_and(|t| now - t < every) {
                continue;
            }
            self.bike_heard.retain(|h| h.0 != id);
            self.bike_heard.push((id, now));
            let at = self.nade_drawn(k, room);
            let gain = (fast as f32 / arena_rules::weapons::BIKE_SPEED as f32).clamp(0.3, 1.0);
            self.cue(crate::sound::cue::RIDE, Some(at), gain);
        }
    }

    /// Explosive set beeps: once a second, and five times a second in its
    /// last (Arena 27). The beeps are the room's moments, so each is heard
    /// once whatever the frames.
    #[inline(never)]
    fn hear_c4(&mut self, room: i64) {
        let w = &self.world;
        let set: Vec<(usize, u16, i64)> = (0..w.n_nades.min(nade::NADES))
            .filter(|&k| w.nades[k].kind == nade::C4)
            .map(|k| (k, w.nades[k].id, w.nades[k].fuse))
            .collect();
        self.c4_heard
            .retain(|&(id, _)| set.iter().any(|&(_, n, _)| n == id));
        for (k, id, fuse) in set {
            let left = fuse - room;
            if left <= 0 {
                continue;
            }
            let every = if left > 1_000 { 1_000 } else { 200 };
            let beep = fuse - (left + every - 1) / every * every;
            let last = self.c4_heard.iter().find(|h| h.0 == id).map(|h| h.1);
            if last.is_some_and(|t| t >= beep) {
                continue;
            }
            self.c4_heard.retain(|h| h.0 != id);
            self.c4_heard.push((id, room));
            let at = self.nade_drawn(k, room);
            self.cue(crate::sound::cue::TICK, Some(at), 1.0);
        }
    }

    /// Whether grenade `k` lies still on the ground.
    pub fn nade_lies(&self, k: usize) -> bool {
        self.flights[k.min(nade::NADES - 1)].lies
    }

    /// The way grenade `k` flies, in the page's axes (x, up, z); none
    /// when it does not move.
    pub fn nade_way(&self, k: usize) -> Option<[f32; 3]> {
        let v = self.flights[k.min(nade::NADES - 1)].v;
        let w = [v.0 as f32, v.2 as f32, v.1 as f32];
        let l = libm::sqrtf(w[0] * w[0] + w[1] * w[1] + w[2] * w[2]);
        (l > 1.0).then(|| [w[0] / l, w[1] / l, w[2] / l])
    }

    /// Where the grenade in place `k` of the room's list is at the room's
    /// time `room`: between where it was a beat ago and where it is a
    /// beat on, straight (`Client::fly` keeps the two).
    pub fn nade_drawn(&self, k: usize, room: i64) -> [f32; 3] {
        let place = |p: (i32, i32, i32)| [m(i64::from(p.0)), m(i64::from(p.2)), m(i64::from(p.1))];
        let f = &self.flights[k.min(nade::NADES - 1)];
        if f.lies || !f.primed {
            return place(f.p);
        }
        let part = (1.0 - (f.at - room) as f32 / nade::BEAT as f32).clamp(0.0, 1.0);
        let (a, b) = (place(f.p), place(f.q));
        [
            a[0] + (b[0] - a[0]) * part,
            a[1] + (b[1] - a[1]) * part,
            a[2] + (b[2] - a[2]) * part,
        ]
    }

    /// How much of the view smoke takes, 0 to 1, for an eye at `eye`: all
    /// of it well inside a cloud, and none outside.
    pub fn smoke_over(&self, eye: [f32; 3], room: i64) -> f32 {
        let r = m(i64::from(nade::CLOUD_R));
        let mut most = 0.0f32;
        for c in self.world.clouds.iter().filter(|c| c.until > room) {
            let mid = [
                m(i64::from(c.p.0)),
                m(i64::from(c.p.2)),
                m(i64::from(c.p.1)),
            ];
            let far = libm::sqrtf(
                (eye[0] - mid[0]) * (eye[0] - mid[0])
                    + (eye[1] - mid[1]) * (eye[1] - mid[1])
                    + (eye[2] - mid[2]) * (eye[2] - mid[2]),
            );
            // As the heap rolls out (`three::smoke_in_view`, granskning
            // 0085, fynd 7): quickly at first.
            let rise = 1.0 - ((room - c.t0) as f32 / 700.0).min(1.0);
            let grown = (1.0 - rise * rise * rise) * ((c.until - room) as f32 / 1_500.0).min(1.0);
            // None a little outside the cloud's puffs, all of it where
            // the puffs are no longer drawn (`three::thrown`): there is
            // no way in on which the world is seen through the cloud.
            most = most.max(((r * 1.05 - far) / (r * 0.15)).clamp(0.0, 1.0) * grown);
        }
        most
    }

    /// How near the player's figure is to `at`: 1 there, and 0 from
    /// `reach` metres on.
    pub fn near(&self, at: [f32; 3], reach: f32, room: i64) -> f32 {
        let me = self.my_drawn(room);
        let far = libm::sqrtf(
            (me[0] - at[0]) * (me[0] - at[0])
                + (me[1] + 1.2 - at[1]) * (me[1] + 1.2 - at[1])
                + (me[2] - at[2]) * (me[2] - at[2]),
        );
        (1.0 - far / reach).clamp(0.0, 1.0)
    }

    /// The light of the explosions near by on the screen, 0 to 1: bright
    /// at once, and gone in a third of a second.
    pub fn glare(&self, now: i64, room: i64) -> f32 {
        self.blasts
            .iter()
            .filter(|b| b.kind == nade::HE)
            .map(|b| {
                let t = ((now - b.since) as f32 / 320.0).clamp(0.0, 1.0);
                self.near(b.at, 14.0, room) * (1.0 - t) * (1.0 - t)
            })
            .fold(0.0, f32::max)
    }

    /// How blinded the player is, 0 to 1: wholly for the first half of
    /// the time, and then less and less.
    pub fn blinded(&self, room: i64) -> f32 {
        let mine = &self.world.mine;
        if room >= mine.blind || mine.blind <= mine.blind_t {
            return 0.0;
        }
        let left = (mine.blind - room) as f32 / (mine.blind - mine.blind_t) as f32;
        (left * 2.0).min(1.0)
    }

    /// The seconds zone `k` has been held, as the page shows them: what
    /// the room last said, and what has been added to it since if it was
    /// being taken then.
    pub fn zone_held(&self, k: usize, now: i64) -> f32 {
        let w = &self.world;
        let since = (self.room_now(now) - w.now).clamp(0, 500) as f32;
        let ms = w.zone[k] as f32 + if w.zone_up[k] { since } else { 0.0 };
        (ms / 1000.0).min(arena_rules::HOLD as f32 / 1000.0)
    }

    fn mark(&mut self, at: [f32; 3], blood: bool, knife: bool, now: i64) {
        // A shot that ends where the page finds no face ended in the air
        // (the knife's reach, the shotgun's, the edge of a yard), and a
        // knife leaves no hole: nothing is drawn there.
        let (n, on) = match surface(&self.ground(), at) {
            Some(face) if !knife => face,
            _ => ([0.0, 1.0, 0.0], NOWHERE),
        };
        self.marks.push(Mark {
            at,
            since: now,
            blood,
            n,
            on,
        });
        if self.marks.len() > MARKS {
            self.marks.remove(0);
        }
    }

    /// Work out where every figure is at the page's `now`, once for the
    /// frame, and how it is drawn: its height follows a stair smoothly,
    /// its duck takes a moment, and when it left the ground and came
    /// down is noted.
    pub fn place(&mut self, now: i64, dt: f32) {
        let room = self.room_now(now);
        self.at = i64::MIN;
        let bodies: [Body; SLOTS] = core::array::from_fn(|i| {
            if !self.world.fig[i].present {
                Body::REST
            } else if i == usize::from(self.you) {
                self.my_body(room)
            } else {
                self.course_body(i, room)
            }
        });
        let ground = self.ground();
        for (i, b) in bodies.iter().enumerate() {
            let z = m(i64::from(drawn_z(&ground, b)));
            let gap = z - self.height[i];
            // In the air and after a long way it is where it is; on the
            // ground it comes to its height in a few frames. Off the
            // ground from a ramp's slope, a little under where the rules
            // have it in the air, it comes up to that in a few frames
            // too, and not in one (granskning 0082, fynd 1).
            let before = self.bodies[i];
            let from_slope = !before.air && drawn_z(&ground, &before) < before.z;
            if b.air && !self.was_air[i] && from_slope && gap.abs() <= 0.7 && dt > 0.0 {
                self.lift[i] = -gap;
            }
            self.height[i] = if b.air && dt > 0.0 {
                self.lift[i] *= libm::expf(-dt / 55.0);
                z + self.lift[i]
            } else if b.air || gap.abs() > 0.7 || dt <= 0.0 {
                self.lift[i] = 0.0;
                z
            } else {
                self.lift[i] = 0.0;
                z - gap * libm::expf(-dt / 55.0)
            };
            let want = if b.ducked { 1.0 } else { 0.0 };
            let k = if dt <= 0.0 {
                0.0
            } else {
                libm::expf(-dt / 60.0)
            };
            self.low[i] = want + (self.low[i] - want) * k;
            if b.air && !self.was_air[i] {
                self.off_at[i] = now;
            }
            if !b.air && self.was_air[i] {
                self.down_at[i] = now;
            }
            self.was_air[i] = b.air;
        }
        self.bodies = bodies;
        self.at = room;
        // How each moves: from where it is drawn now and was a frame ago.
        let mut steps: [Option<usize>; SLOTS] = [None; SLOTS];
        let mut rolls = [false; SLOTS];
        // (A race on skis: its riders' skis, and their sound, Arena 33.)
        let race_skis = self.skis();
        for (i, body) in bodies.iter().enumerate() {
            let fig = &self.world.fig[i];
            let at = self.drawn(i, room);
            let alive = fig.present && fig.alive();
            let p = &mut self.pace[i];
            let d = [at[0] - p.was[0], at[1] - p.was[1], at[2] - p.was[2]];
            let far = d[0] * d[0] + d[2] * d[2] > 4.0;
            if dt <= 0.0 || far || !fig.present {
                // Not a move: a new round, a new room, a long pause.
                p.vel = [0.0; 2];
                p.rise = 0.0;
                p.air = if body.air { 1.0 } else { 0.0 };
            } else {
                let k = libm::expf(-dt / 80.0);
                let v = [d[0] / dt * 1000.0, d[2] / dt * 1000.0];
                p.vel = [v[0] + (p.vel[0] - v[0]) * k, v[1] + (p.vel[1] - v[1]) * k];
                let rise = d[1] / dt * 1000.0;
                p.rise = rise + (p.rise - rise) * libm::expf(-dt / 40.0);
                let air = if body.air { 1.0 } else { 0.0 };
                p.air = air + (p.air - air) * libm::expf(-dt / 70.0);
                let step = libm::sqrtf(d[0] * d[0] + d[2] * d[2]);
                let before = p.stride;
                // On a bike the stride is the turn of the cranks, and it is
                // not heard (Arena 19).
                let skis = fig.riding()
                    && (arena_rules::weapons::skis(fig.hand)
                        || (race_skis && arena_rules::weapons::rides(fig.hand)));
                let per_metre = if skis {
                    // On skis a push of the poles (Arena 30).
                    core::f32::consts::TAU / crate::rig::skis::PUSH
                } else if fig.riding() {
                    core::f32::consts::TAU / crate::rig::bike::TURN
                } else {
                    crate::rig::turn_per_metre(p.speed(), self.low[i])
                };
                p.stride = (p.stride + step * per_metre) % core::f32::consts::TAU;
                // A foot comes down twice a stride; a run is heard.
                let half = core::f32::consts::PI;
                let foot = (before / half) as i32 != (p.stride / half) as i32;
                if foot
                    && alive
                    && !fig.riding()
                    && !body.air
                    && p.speed() > LOUD_STEPS
                    && self.low[i] < 0.5
                {
                    steps[i] = Some(if p.stride < half { 0 } else { 1 });
                }
                // A bike rolling is heard each half turn of its cranks
                // (Arena 21); skis each push of the poles, in a race on them
                // (Arena 33) and on Fjället (Arena 34).
                let push = p.stride < before;
                let heard = if skis { push } else { foot };
                rolls[i] = heard && alive && fig.riding() && !body.air && p.speed() > ROLL_SPEED;
            }
            p.was = at;
            if p.alive && !alive && fig.present {
                p.out_at = now;
            }
            if !p.alive && !alive {
                // Out before the page saw it: it lies already.
                p.out_at = p.out_at.min(now - 10_000);
            }
            p.alive = alive;
        }
        // The player's own building is heard as it goes: a few blows each
        // second, until the room says it stands, whose blows all hear
        // (granskning 0095, fynd 10).
        let m = &self.world.mine;
        if self.building && m.build != arena_rules::NO_BUILD && room >= m.build_t0 {
            let blow = ((room - m.build_t0) / 1_000).min(arena_rules::BUILD_MS / 1_000 - 1);
            if self.hammered.is_none_or(|(b, k)| b != m.build || blow > k) {
                self.hammered = Some((m.build, blow));
                self.cue(crate::sound::cue::HAMMER, None, 0.6);
            }
        } else if !self.building {
            self.hammered = None;
        }
        // What is heard of it: steps, and leaving and meeting the ground.
        let me = usize::from(self.you);
        for (i, step) in steps.into_iter().enumerate() {
            let fig = &self.world.fig[i];
            if !(fig.present && fig.alive()) || dt <= 0.0 {
                continue;
            }
            let (riding, fig_yaw, fig_dir, fig_moving) =
                (fig.riding(), fig.yaw, fig.dir, fig.has(flag::MOVING));
            let skis = arena_rules::weapons::skis(fig.hand)
                || (race_skis && arena_rules::weapons::rides(fig.hand));
            // An infiltrator's steps are hardly heard (Arena 23).
            let soft = if self.faction_of_team(fig.team()) == arena_rules::faction::INFILTRATORS {
                STEPS_SOFT
            } else {
                1.0
            };
            let p = self.drawn(i, room);
            let (at, gain) = if i == me { (None, 0.5) } else { (Some(p), 1.0) };
            let b = &bodies[i];
            let under = self.ground_of(self.ground().underfoot(b.p, b.z));
            let m = if i == me {
                self.my_motion(room)
            } else {
                fig.motion
            };
            if step.is_some() {
                self.cue(crate::sound::cue::STEP + under, at, gain * soft);
            }
            // A bike: its tyres heard rolling, and squealing when it goes
            // sideways, as a car's that drifts; on grass and sand they
            // scrape as a slide does (Arena 21).
            if riding && !b.air {
                // (Skis glide over the snow: in a race on them, Arena 33,
                // and a pair of Fjället's, Arena 34.)
                if rolls[i] && skis {
                    let snow = crate::sound::cue::SKID + crate::sound::ground::SAND;
                    self.cue(snow, at, gain * 0.5);
                } else if rolls[i] {
                    self.cue(crate::sound::cue::RIDE, at, gain);
                }
                // Across the way it faces by the way its keys send it, at
                // the speed it goes: a turn of the mouse going forward is
                // no skid (granskning 0094, fynd 3).
                let (faces, goes, moving) = if i == me {
                    (self.yaw as f32, f32::from(self.dir) * 256.0, self.moving)
                } else {
                    (f32::from(fig_yaw), f32::from(fig_dir) * 256.0, fig_moving)
                };
                let off = (goes - faces) / 65_536.0 * core::f32::consts::TAU;
                let side = if moving {
                    libm::sinf(off).abs() * self.pace[i].speed()
                } else {
                    0.0
                };
                if side > SKID_SIDE && now - self.screech_at[i] >= SCREECH_EVERY {
                    self.screech_at[i] = now;
                    let soft =
                        under == crate::sound::ground::GRASS || under == crate::sound::ground::SAND;
                    let cue = if soft {
                        crate::sound::cue::SKID + under
                    } else {
                        crate::sound::cue::SCREECH
                    };
                    self.cue(cue, at, gain);
                }
            }
            // A jump that climbs an edge begins faster: the hands and
            // feet on it are heard (Arena 20).
            if self.off_at[i] == now && self.pace[i].rise > 1.0 {
                let climb = b.air && b.vz > arena_rules::geo::JUMP;
                let cue = if climb {
                    crate::sound::cue::CLIMB
                } else {
                    crate::sound::cue::JUMP
                };
                self.cue(cue, at, gain);
            }
            // A slide, once, as it begins.
            if m.slide != i64::MAX && m.slide != self.slid_at[i] && room - m.slide < 400 {
                self.slid_at[i] = m.slide;
                self.cue(crate::sound::cue::SKID + under, at, gain);
            }
            // The player's own breath running out, and its coming back.
            if i == me {
                let breath = m.stamina_at(room);
                if breath == 0 && !self.gasped && m.since > room - 400 {
                    self.gasped = true;
                    self.cue(crate::sound::cue::BREATH, None, 0.45);
                } else if breath >= motion::START_BREATH {
                    self.gasped = false;
                }
            }
            if self.down_at[i] == now {
                self.cue(crate::sound::cue::LAND + under, at, gain);
            }
        }
        // What a figure's hands were at is cut short when it takes another
        // weapon or is put out; what is due of the rest is heard.
        for i in 0..SLOTS {
            let f = &self.world.fig[i];
            let held = if !(f.present && f.alive()) {
                weapons::NONE
            } else if i == me {
                self.weapon()
            } else {
                f.weapon()
            };
            if held != self.held[i] {
                self.held[i] = held;
                self.acts[i] = self.acts[i].wrapping_add(1);
            }
        }
        self.hear_later(now, room);
        self.spot(now, room);
    }

    /// The body of figure `i` at the room's `at`: the frame's own when
    /// `at` is the frame's moment.
    pub fn body(&self, i: usize, at: i64) -> Body {
        if at == self.at {
            self.bodies[i]
        } else if i == usize::from(self.you) && !self.carried() {
            self.my_body(at)
        } else {
            self.course_body(i, at)
        }
    }

    /// Let go of what has shown long enough, and take the grenades in
    /// the air on.
    #[inline(never)]
    pub fn age(&mut self, now: i64, dt: f32) {
        // An explosion is over when its time is, whatever the room says
        // or does not say meanwhile: it is drawn by its age.
        self.blasts.retain(|b| now - b.since < BLAST_MS);
        if self.live {
            let room = self.room_now(now);
            self.fly(room);
            self.hear_rolling(now, room);
            self.hear_c4(room);
        }
        self.tracers.retain(|t| now - t.since < TRACER_MS);
        self.marks
            .retain(|k| now - k.since < if k.blood { PUFF_MS } else { MARK_MS });
        self.feed.retain(|f| now - f.since < FEED_MS);
        if self
            .message
            .as_ref()
            .is_some_and(|(_, at)| now - at > 3_500)
        {
            self.message = None;
        }
        let k = libm::expf(-dt / GLIDE_MS);
        for s in self.slip.iter_mut() {
            *s = [s[0] * k, s[1] * k];
        }
        let k = libm::expf(-dt / MEND_MS);
        self.mend = [self.mend[0] * k, self.mend[1] * k];
        // The view comes back after a shot.
        let k = libm::expf(-dt / 140.0);
        self.punch = (self.punch.0 * k, self.punch.1 * k);
    }

    // ---- where things are --------------------------------------------------

    /// The body figure `i` is at the room's `at` by its course.
    pub(crate) fn course_body(&self, i: usize, at: i64) -> Body {
        let c = self.world.fig[i].course;
        let ground = self.ground();
        let at = at.max(c.t);
        let (map, gone) = (self.world.map, self.gone());
        let mut kept = self.walks_kept.borrow_mut();
        if kept.len() <= i {
            kept.resize(SLOTS.max(i + 1), Walked::NONE);
        }
        let k = &mut kept[i];
        if k.map != map || k.gone != gone || k.course != c {
            *k = Walked {
                map,
                gone,
                course: c,
                ..Walked::NONE
            };
        }
        // The latest moment kept at or before `at`, else the course's
        // start. (The walk a ms at a time is the same however it is cut:
        // `Ground::walk` goes by the body alone.)
        let (t, b) =
            k.at.iter()
                .filter(|e| e.0 >= c.t && e.0 <= at)
                .max_by_key(|e| e.0)
                .copied()
                .unwrap_or((c.t, c.b));
        if t == at {
            return b;
        }
        #[cfg(test)]
        self.walked_ms.set(self.walked_ms.get() + (at - t));
        let b = c.ground(&ground).walk(b, &c.w, at - t);
        k.at[k.next] = (at, b);
        k.next = (k.next + 1) % WALKED;
        b
    }

    /// The others in the way of the player's own figure when it is the
    /// body `b` at the room's `at`, as the room picks them
    /// (`arena_rules::blocks_among`), from where the page has them.
    fn blocks_at(&self, at: i64, b: &mut Body, w: &Want) -> Blocks {
        // The bikes of a race ride through each other (Arena 32).
        if self.race() {
            return Blocks::NONE;
        }
        let key = (self.answers, at, *b, *w);
        let found = self
            .blocks_kept
            .borrow()
            .1
            .iter()
            .find(|e| (e.0, e.1, e.2, e.3) == key)
            .copied();
        if let Some((_, _, _, _, after, blocks)) = found {
            *b = after;
            return blocks;
        }
        let blocks = self.pick_blocks(at, b, w);
        let mut cache = self.blocks_kept.borrow_mut();
        let k = cache.0;
        cache.1[k] = (key.0, key.1, key.2, key.3, *b, blocks);
        cache.0 = (k + 1) % PICKED;
        blocks
    }

    #[inline(never)]
    fn pick_blocks(&self, at: i64, b: &mut Body, w: &Want) -> Blocks {
        let map = self.ground();
        let mut others = [(0u8, Body::REST, Course::EMPTY, None, None); SLOTS];
        let mut n = 0;
        for (j, f) in self.world.fig.iter().enumerate() {
            if j == usize::from(self.you) || !f.present || !f.alive() {
                continue;
            }
            // Too far to be near however it goes: not walked. One that
            // stands still on its course is where its course began.
            let c = f.course;
            let still = !c.b.air && c.w.d == [(0, 0); 2];
            let go = if still {
                0
            } else {
                (at - c.t).max(0) * arena_rules::FASTEST
            };
            let far = arena_rules::BLOCK_NEAR + go;
            if (i64::from(c.b.p.0) - i64::from(b.p.0)).abs() > far
                || (i64::from(c.b.p.1) - i64::from(b.p.1)).abs() > far
            {
                continue;
            }
            others[n] = (j as u8, self.course_body(j, at), c, None, None);
            n += 1;
        }
        arena_rules::blocks_among(&map, b, w, &others[..n])
    }

    /// Where figure `i` is drawn at the room's `at`, in metres: x, how
    /// high its feet are, and the rules' y; glided.
    pub fn drawn(&self, i: usize, at: i64) -> [f32; 3] {
        // A passenger is drawn where its rider is (Arena 32).
        if i == usize::from(self.you) && self.carried() && i > 0 {
            return self.drawn(i - 1, at);
        }
        let p = self.body(i, at).p;
        let slip = if i == usize::from(self.you) {
            self.mend
        } else {
            self.slip[i]
        };
        [
            m(i64::from(p.0)) + slip[0],
            self.height[i],
            m(i64::from(p.1)) + slip[1],
        ]
    }

    /// The player's own figure, drawn.
    pub fn my_drawn(&self, at: i64) -> [f32; 3] {
        self.drawn(usize::from(self.you).min(SLOTS - 1), at)
    }

    /// How high above its feet figure `i`'s eye is drawn, in metres.
    pub fn eye_height(&self, i: usize) -> f32 {
        let (up, down) = (m(shot::EYE), m(shot::EYE_DUCKED));
        up + (down - up) * self.low[i]
    }

    /// The muzzle of figure `i`, roughly: in front of its eye.
    fn muzzle_of(&self, i: usize, at: i64) -> [f32; 3] {
        let p = self.drawn(i, at);
        let f = &self.world.fig[i];
        let (x, z) = trig::flat(f.yaw);
        let k = 0.5 / trig::ONE as f32;
        [
            p[0] + x as f32 * k,
            p[1] + self.eye_height(i) - 0.18,
            p[2] + z as f32 * k,
        ]
    }

    /// The body the player's own figure is at the room's `at`: the room's
    /// last course for it, taken through every move the room has not
    /// taken yet, as the room will take it.
    pub fn my_body(&self, at: i64) -> Body {
        let w = &self.world;
        let Some(f) = w.me() else {
            return Body::REST;
        };
        let ground = self.ground();
        // From when it may walk: after the freeze, and never outside a
        // round.
        let from = match w.phase {
            Phase::Freeze => w.phase_end,
            Phase::Play | Phase::RoundEnd => i64::MIN,
            _ => i64::MAX,
        };
        let (wants, _) = self.my_wants(at);
        walk_among(
            &ground,
            f.course.b,
            &wants,
            from,
            at,
            !weapons::rides(f.hand),
            f.course.blocks,
            |t, b, w| self.blocks_at(t, b, w),
        )
    }

    /// How the player's own figure runs at the room's `at`: its breath,
    /// and whether it sprints or slides, as the room will have it.
    pub fn my_motion(&self, at: i64) -> Motion {
        self.my_wants(at).1.settled(at)
    }

    /// What the player's own figure wants of the ground from each moment
    /// on until `at`, and with a jump at some: the room's course first,
    /// then each move and shot the room has not taken yet, and between
    /// them the moments its breath runs out or its slide goes on (Arena
    /// 20), as the room takes them ([`Motion::take`]); and how it runs at
    /// the last of them. A sprint goes the way the figure faces, as the
    /// room will have it when the page's next question reaches it.
    fn my_wants(&self, at: i64) -> (Vec<(i64, Want, bool)>, Motion) {
        let w = &self.world;
        let mut wants: Vec<(i64, Want, bool)> = Vec::with_capacity(8);
        let Some(f) = w.me() else {
            return (wants, Motion::REST);
        };
        let alive = f.alive();
        let wid = self.weapon();
        let scoped = self.scoped;
        let riding = weapons::rides(f.hand);
        let walks = matches!(w.phase, Phase::Play | Phase::RoundEnd);
        let yaw = self.yaw as u16;
        let c = f.course;
        // The keys as the room has them: direction, moving, walking,
        // ducking and sprinting. (A slide wants to duck whatever the
        // keys say: after it the page's own word is the one.)
        let mut m = f.motion;
        let mut keys = (
            f.dir,
            f.has(flag::MOVING) && alive,
            f.has(flag::WALKING),
            if m.sliding_at(c.t) {
                self.duck
            } else {
                c.w.duck
            },
            f.sprint,
        );
        let want_at = |m: &Motion, t: i64, k: (u8, bool, bool, bool, bool)| {
            let plain = want_of(wid, k.0, k.1, k.2, scoped, k.3);
            let w = if walks { m.want(t, wid, plain) } else { plain };
            // A bike's pace in a race (Arena 32).
            match self.my_pace(t) {
                1000 => w,
                pace => race::paced(w, pace),
            }
        };
        let may_slide =
            |k: (u8, bool, bool, bool, bool)| k.1 && !k.2 && !scoped && !riding && alive && walks;
        let may = |k: (u8, bool, bool, bool, bool)| {
            may_slide(k) && motion::within(k.0, yaw, motion::SPRINT_ANGLE)
        };
        // What it wants from each moment on: the room's course first. In
        // the freeze the room's course stands still, and walks as the
        // keys were when the freeze ends.
        let first = if w.phase == Phase::Freeze {
            want_of(wid, keys.0, keys.1, keys.2, scoped, c.w.duck)
        } else {
            c.w
        };
        wants.push((c.t, first, false));
        let mut since = c.t;
        // The moments its breath or slide changes what it wants: the room
        // takes its course afresh at each and changes nothing else.
        let events = |wants: &mut Vec<(i64, Want, bool)>,
                      m: &Motion,
                      since: &mut i64,
                      until: i64,
                      k: (u8, bool, bool, bool, bool)| {
            loop {
                let next = m.next_change(*since).min(self.my_pace_change(*since));
                if next > until || next == i64::MAX {
                    break;
                }
                wants.push((next, want_at(m, next, k), false));
                *since = next;
            }
        };
        // A move is taken where its stamp says, as far back as the room
        // lets it reach: past the room's own moments too (granskning 0092,
        // fynd 5). The page has the figure's body only from the room's
        // last course on, and walks what the move wants from there.
        let mut last = w.mine.settled;
        for input in &self.queue {
            let stamp = match *input {
                Input::Move { t, .. } | Input::Shot { t, .. } => t,
                _ => continue,
            };
            let taken = stamp
                .max(last)
                .max(w.now - arena_rules::LAG)
                .min(at.max(c.t));
            last = taken;
            let t = taken.max(c.t);
            events(&mut wants, &m, &mut since, t - 1, keys);
            match *input {
                Input::Move {
                    dir,
                    moving,
                    walking,
                    duck,
                    jump,
                    sprint,
                    slide,
                    ..
                } => {
                    let pressed = duck && alive && !keys.3 && slide;
                    keys = (dir, moving && alive, walking, duck && alive, sprint);
                    let ask = motion::Ask {
                        sprint,
                        may: may(keys),
                        duck: keys.3,
                        pressed,
                        may_slide: may_slide(keys),
                        dir,
                    };
                    m = m.take(taken.max(m.since), ask);
                    if jump && m.sliding_at(taken) {
                        m = m.stopped(taken);
                    }
                    wants.push((t, want_at(&m, t, keys), jump && alive));
                }
                // A pull of the trigger ends a sprint (granskning 0092,
                // fynd 1).
                _ => {
                    if !(alive && walks && !riding && m.sprints_at(t)) {
                        continue;
                    }
                    m = m.stopped(t);
                    wants.push((t, want_at(&m, t, keys), false));
                }
            }
            since = t;
        }
        events(&mut wants, &m, &mut since, at, keys);
        (wants, m)
    }

    /// The inputs the room has not taken yet.
    #[cfg(test)]
    pub fn queue_for_tests(&self) -> Vec<Input> {
        self.queue.clone()
    }

    /// Where the player's own figure is at the room's `at`.
    #[cfg(test)]
    pub fn my_pos(&self, at: i64) -> P {
        self.my_body(at).p
    }

    // ---- what the player does ------------------------------------------------

    /// Turn the view by `(dx, dy)` 65 536ths of a turn: right and down.
    pub fn turn(&mut self, dx: f64, dy: f64) {
        self.yaw = wrap(self.yaw + dx);
        let most = f64::from(trig::PITCH_MAX);
        self.pitch = (self.pitch - dy).clamp(-most, most);
    }

    /// The way the player looks, as the room has it.
    pub fn aim(&self) -> (u16, i16) {
        (self.yaw as u16, self.pitch as i16)
    }

    /// The keys ask to go `forward` (−1, 0, 1) and `right`, walking or
    /// running, ducking or not; with `jump`, to leave the ground now. A
    /// change is a move, stamped with the room's time.
    pub fn keys(
        &mut self,
        now: i64,
        (forward, right): (i32, i32),
        walking: bool,
        duck: bool,
        jump: bool,
        sprint: bool,
    ) {
        // A passenger says no moves: it goes with its bike (Arena 32).
        if self.carried() {
            return;
        }
        let alive = self.alive();
        let moving = (forward != 0 || right != 0) && alive;
        // In a race the rider asks for a boost with the sprint's key or
        // with the walk's, as long as it holds one (Arena 32).
        let race = self.race();
        let (sprint, walking) = if race {
            (sprint || walking, false)
        } else {
            (sprint, walking)
        };
        // A sprint is asked for with forward held, running, no scope up,
        // no bike and the trigger let go. It is asked no more once the
        // room would have it end or not begin: the breath has run out or
        // is too little, a shot or a turn ended it, the round has not
        // begun (granskning 0092, fynd 4). A duck in it is a slide; after
        // each it is asked for afresh.
        let room = self.room_now(now);
        let may =
            forward == 1 && !walking && !self.scoped && !self.riding() && alive && !self.trigger;
        if race {
            self.sprint = sprint && alive;
        } else {
            if sprint && may {
                self.sprint = true;
            }
            if !may || (self.sprint && self.sprint_sent && !self.my_motion(room).sprints_at(room)) {
                self.sprint = false;
            }
        }
        let sprinting = self.sprint;
        if sprinting && duck {
            self.sprint = false;
        }
        // Nobody ducks on a bike: asked for, the room's no would have the
        // move said again and again (granskning 0088, fynd 4).
        let duck = duck && alive && !self.riding();
        // The second of two quick presses of the duck, if this is it.
        let slide = core::mem::take(&mut self.slide_asked) && duck && !self.duck;
        // A jump only from the ground, as the page has it.
        let jump = jump && alive && !self.my_body(self.room_now(now)).air;
        // The direction of the keys, turned by the way the player faces.
        let rel = match (forward, right) {
            (1, 0) => 0.0,
            (1, 1) => 8_192.0,
            (0, 1) => 16_384.0,
            (-1, 1) => 24_576.0,
            (-1, 0) => 32_768.0,
            (-1, -1) => 40_960.0,
            (0, -1) => 49_152.0,
            (1, -1) => 57_344.0,
            _ => 0.0,
        };
        let a = wrap(self.yaw + rel);
        let dir = (((a + 128.0) as i64 >> 8) & 255) as u8;
        // On a bike back goes at half the speed (granskning 0088, fynd 8)
        // and sideways at full speed (Arena 21), as the room tells them
        // apart: by the way the figure faces as the room has it when it
        // takes the move, which is the aim of the question before
        // (granskning 0094, fynd 2).
        let walking = walking
            || (self.riding()
                && moving
                && motion::within(
                    dir.wrapping_add(128),
                    self.judged_yaw(),
                    motion::SPRINT_ANGLE,
                ));
        let dir = if moving { dir } else { self.dir };
        let changed_dir = moving && dir != self.dir;
        let big = moving != self.moving
            || walking != self.walking
            || duck != self.duck
            || jump
            || sprinting != self.sprint_sent;
        // The room takes no more moves than it can remember
        // (`arena_rules::HIST`): when none is on its way and the room
        // has the figure doing something else than the keys ask, the
        // move is said again.
        let on_its_way = self.queue.iter().any(|i| matches!(i, Input::Move { .. }));
        let unsaid = !on_its_way
            && now - self.move_sent >= RESAY_MS
            && self.me().is_some_and(|f| {
                f.alive()
                    && (f.has(flag::MOVING) != self.moving
                        || (self.moving && f.dir != self.dir)
                        || f.has(flag::WALKING) != self.walking
                        || f.sprint != self.sprint_sent
                        || (f.course.w.duck != self.duck && !f.motion.sliding_at(room)))
            });
        if big || unsaid || (changed_dir && now - self.move_sent >= MOVE_EVERY) {
            self.dir = dir;
            self.moving = moving;
            self.walking = walking;
            self.duck = duck;
            self.sprint_sent = sprinting;
            self.move_sent = now;
            // A step ends a building, in the room as here (granskning
            // 0095, fynd 8): the key is let go and held again to build.
            if moving {
                self.building = false;
            }
            let t = self.room_now(now);
            self.push(|seq| Input::Move {
                seq,
                t,
                dir,
                moving,
                walking,
                duck,
                jump,
                sprint: sprinting,
                slide,
            });
            self.at = i64::MIN;
        }
    }

    /// The key that builds is held (`on`) or let go (Arena 22): held at a
    /// place for a barricade, as the room last said there is one, the room
    /// builds it while it is held; let go, it stops.
    pub fn build(&mut self, now: i64, on: bool) {
        if on && (self.building || self.world.mine.may_build == arena_rules::NO_BUILD) {
            return;
        }
        if !on && !self.building {
            return;
        }
        self.building = on;
        let t = self.room_now(now);
        self.push(|seq| Input::Build { seq, t, on });
    }

    /// How far the player's barricade is built, from 0 to 1, at the room's
    /// `room`; `None` while it builds none (Arena 22).
    pub fn built_share(&self, room: i64) -> Option<f32> {
        let m = &self.world.mine;
        if m.build == arena_rules::NO_BUILD || !self.building {
            return None;
        }
        let done = (room - m.build_t0) as f32 / arena_rules::BUILD_MS as f32;
        Some(done.clamp(0.0, 1.0))
    }

    /// The player's ears ring at `now` as hard as `level` (0 to 1), when
    /// that is more than they ring already: the ringing is heard.
    fn deafen(&mut self, now: i64, level: f32) {
        if level > self.deafness(now) + 0.1 {
            self.deaf = (now, level);
            self.cue(crate::sound::cue::DEAF, None, level);
        }
    }

    /// How hard the player's ears ring at `now`, 0 to 1: other sounds are
    /// heard that much less.
    pub fn deafness(&self, now: i64) -> f32 {
        let (at, level) = self.deaf;
        let gone = (now - at) as f32 / (DEAF_MS as f32 * level.max(0.2));
        (level * (1.0 - gone)).clamp(0.0, 1.0)
    }

    /// How far over a bike lying on the ground leans, in radians, at the
    /// page's `now`: one the map laid stands on its stand; one a rider let
    /// go falls over onto its side in half a second, and bounces a little
    /// (the owner, 14 December).
    pub fn bike_lean(&self, d: &arena_rules::drops::Drop, now: i64) -> f32 {
        const STAND: f32 = 0.1;
        const LIES: f32 = 1.42;
        if d.by == NOBODY {
            return STAND;
        }
        let since = self
            .fell
            .iter()
            .find(|&&(id, _)| id == d.id)
            .map_or(i64::MAX / 4, |&(_, at)| now - at);
        let t = since as f32 / BIKE_FALL_MS as f32;
        if t >= 1.0 {
            let after = (since - BIKE_FALL_MS) as f32 / 1000.0;
            let bounce = 0.08 * libm::expf(-after * 9.0) * libm::sinf(after * 40.0).abs();
            return LIES - bounce;
        }
        STAND + (LIES - STAND) * t.max(0.0) * t.max(0.0)
    }

    /// The faction of team `team` for the match, or none (Arena 23).
    pub fn faction_of_team(&self, team: u8) -> u8 {
        if self.live {
            self.world.faction[usize::from(team) & 1]
        } else {
            arena_rules::faction::NONE
        }
    }

    /// The player's own faction (Arena 23).
    pub fn faction(&self) -> u8 {
        self.me().map_or(arena_rules::faction::NONE, |f| {
            self.faction_of_team(f.team())
        })
    }

    /// How ready the player's ability is at the room's `room`, from 0 to
    /// 1: 1 when it may be used; `None` with no faction (Arena 23).
    pub fn ability_share(&self, room: i64) -> Option<f32> {
        let fac = self.faction();
        if fac == arena_rules::faction::NONE {
            return None;
        }
        let ready = self.world.mine.ability_ready;
        if room >= ready {
            return Some(1.0);
        }
        let wait = arena_rules::faction::wait(fac) as f32;
        Some((1.0 - (ready - room) as f32 / wait).clamp(0.0, 1.0))
    }

    /// The player uses its faction's ability: the room says whether it
    /// may (Arena 23).
    pub fn ability(&mut self, now: i64) {
        let room = self.room_now(now);
        // In a race the key uses the bike's item, from either seat
        // (Arena 32).
        if self.race() {
            if self.alive() && self.world.race.item[self.bike()] != race::item::NONE {
                let (yaw, pitch) = self.aim();
                self.push(|seq| Input::Ability { seq, yaw, pitch });
            }
            return;
        }
        if !self.alive() || self.ability_share(room) != Some(1.0) || self.riding() {
            return;
        }
        // With the aim it was pressed with: the fireball and the gas go
        // that way (granskning 0096, fynd 3).
        let (yaw, pitch) = self.aim();
        self.push(|seq| Input::Ability { seq, yaw, pitch });
    }

    /// Whether the room says the player may build a barricade where it
    /// stands, and it builds none now (Arena 22).
    pub fn may_build(&self) -> bool {
        self.world.mine.may_build != arena_rules::NO_BUILD && !self.building
    }

    /// The duck was pressed a second time in quick succession: a slide,
    /// if the figure runs (Arena 21). The next move that presses the duck
    /// says so.
    pub fn ask_slide(&mut self) {
        self.slide_asked = true;
    }

    /// The trigger is pulled or let go.
    pub fn trigger(&mut self, down: bool) {
        if down && !self.trigger {
            self.pulled = true;
        }
        self.trigger = down;
    }

    /// Rounds in the magazine of the weapon in hand, as the page has it:
    /// the room's count less the shots it has not taken yet.
    pub fn rounds(&self) -> (u8, u8) {
        let slot = usize::from(self.hand.min(1));
        let mine = &self.world.mine;
        let fired = self
            .queue
            .iter()
            .filter(|i| matches!(i, Input::Shot { .. }))
            .count();
        (
            mine.mag[slot].saturating_sub(fired.min(255) as u8),
            mine.spare[slot],
        )
    }

    /// Fire if the trigger asks for it and the weapon allows: at most one
    /// shot a call. What the shot hit is the room's to say; the page draws
    /// the shot at once, to where the line of the aim meets a solid.
    pub fn fire(&mut self, now: i64) -> bool {
        let room = self.room_now(now);
        // Hands on the bar: one who rides fires nothing.
        if !self.alive() || !self.may_fight(room) || self.riding() {
            self.pulled = false;
            return false;
        }
        if self.hand == weapons::C4_HAND {
            // Explosive is set at once, where the player faces (Arena
            // 27), and the weapon is in hand again.
            if !(self.pulled && room >= self.ready) {
                return false;
            }
            self.pulled = false;
            let (yaw, pitch) = self.aim();
            self.push(|seq| Input::Shot {
                seq,
                t: room,
                yaw,
                pitch,
                force: 0,
            });
            self.cue(crate::sound::cue::DROP, None, 1.0);
            self.hand = match self.me() {
                Some(f) if f.primary != weapons::NONE => 0,
                Some(f) if f.secondary != weapons::NONE => 1,
                _ => 2,
            };
            self.ready = room + i64::from(weapons::get(self.weapon()).draw);
            self.moving_again(now);
            return true;
        }
        if self.nade_in_hand() == Some(nade::MINE) {
            // A mine is laid at once, where the player faces (Arena 24);
            // the next is in hand a moment after, or after the last the
            // weapon.
            if !(self.pulled && room >= self.ready) {
                return false;
            }
            self.pulled = false;
            let (yaw, pitch) = self.aim();
            self.push(|seq| Input::Shot {
                seq,
                t: room,
                yaw,
                pitch,
                force: 0,
            });
            self.cue(crate::sound::cue::DROP, None, 1.0);
            self.ready = room + nade::MINE_AGAIN;
            if self.mines_carried() <= 1 {
                // After the last, the weapon, drawn as after a throw
                // (granskning 0100, fynd 9).
                self.hand = match self.me() {
                    Some(f) if f.primary != weapons::NONE => 0,
                    Some(f) if f.secondary != weapons::NONE => 1,
                    _ => 2,
                };
                self.ready = room + i64::from(weapons::get(self.weapon()).draw);
                self.moving_again(now);
            }
            return true;
        }
        if self.nade_in_hand().is_some() {
            // A grenade in hand is held back while the trigger is, once
            // the hand has it, and thrown when it is let go: the longer
            // it was held, the harder ([`throw_force`]). The room throws
            // it where the player looks, and the weapon is in hand again.
            if self.charge_at.is_none() {
                if self.pulled && room >= self.ready {
                    self.pulled = false;
                    self.charge_at = Some(now);
                }
                return false;
            }
            if self.trigger {
                return false;
            }
            let force = throw_force(now - self.charge_at.take().unwrap_or(now));
            let (yaw, pitch) = self.aim();
            self.push(|seq| Input::Shot {
                seq,
                t: room,
                yaw,
                pitch,
                force,
            });
            self.cue(crate::sound::cue::THROW, None, 1.0);
            self.threw_at = now;
            // Back to the long weapon, the pistol, or with neither the
            // knife (granskning 0055, fynd 3).
            self.hand = match self.me() {
                Some(f) if f.primary != weapons::NONE => 0,
                Some(f) if f.secondary != weapons::NONE => 1,
                _ => 2,
            };
            self.ready = room + i64::from(weapons::get(self.weapon()).draw);
            self.moving_again(now);
            return true;
        }
        let wid = self.weapon();
        let w = *weapons::get(wid);
        if !(self.pulled || (self.trigger && w.automatic)) {
            return false;
        }
        let fired = self.pull_with(now, room, wid, w, 0);
        if fired {
            self.inspect_at = None;
        }
        fired
    }

    /// The knife's heavy blow, when the knife is in hand and may strike.
    pub fn heavy(&mut self, now: i64) -> bool {
        let room = self.room_now(now);
        if !self.alive() || !self.may_fight(room) || self.weapon() != weapons::KNIFE {
            return false;
        }
        let w = weapons::pull(weapons::KNIFE, arena_rules::FORCE);
        let struck = self.pull_with(now, room, weapons::KNIFE, w, arena_rules::FORCE);
        if struck {
            self.inspect_at = None;
        }
        struck
    }

    /// Fire `w` (weapon `wid`, pulled with `force`) if it may fire now.
    fn pull_with(&mut self, now: i64, room: i64, wid: u8, w: weapons::Weapon, force: u8) -> bool {
        if room < self.next_fire || room < self.ready || room < self.reload_until {
            return false;
        }
        let (mag, spare) = self.rounds();
        if w.magazine > 0 && mag == 0 {
            if self.pulled {
                self.cue(crate::sound::cue::DRY, None, 1.0);
            }
            self.pulled = false;
            if spare > 0 {
                self.reload(now);
            }
            return false;
        }
        self.pulled = false;
        if room - self.last_fire > i64::from(w.interval) + weapons::SETTLE_MS {
            self.burst = 0;
        } else {
            self.burst = (self.burst + 1).min(29);
        }
        self.last_fire = room;
        self.next_fire = room + i64::from(w.interval);
        let (yaw, pitch) = self.aim();
        self.push(|seq| Input::Shot {
            seq,
            t: room,
            yaw,
            pitch,
            force,
        });
        if weapons::melee(wid) {
            self.swing_at = now;
            self.swing_heavy = force > 0;
            self.swings = self.swings.wrapping_add(1);
        }
        // The shot as the page sees it, and the kick.
        let kick = weapons::kick(&w, self.burst);
        let y = (i32::from(yaw) + kick.0) as u16;
        let p = (i32::from(pitch) + kick.1).clamp(-15_000, 15_000) as i16;
        let d = trig::dir(y, p);
        let eye = shot::eye_of(&self.my_body(room));
        let end = shot::ray_ground(&self.ground(), eye, d, i64::from(w.reach))
            .unwrap_or(shot::Frac::ZERO)
            .at(eye, d);
        let to = [m(end.0), m(end.2), m(end.1)];
        let from = self.muzzle(room);
        // The knife is heard meeting what it reaches, as the blow gets
        // there: the swish alone when it meets nothing (Arena 19). Whom
        // it meets the room says (`hap::SHOT`): with someone in the swing
        // the page does not guess the wall behind (granskning 0089, fynd
        // 1).
        if weapons::melee(wid) && !self.someone_in_swing(room, eye, d, w.reach) {
            if let Some(g) = self.met(end) {
                let me = usize::from(self.you).min(SLOTS - 1);
                let ms = if force > 0 {
                    HEAVY_MEETS_MS
                } else {
                    BLADE_MEETS_MS
                };
                self.plan(me, now + ms, crate::sound::cue::BLADE + g, 0.9);
            }
        }
        // (A launcher's round flies, and is drawn as it does; a staff's
        // bolt too, and a silenced pistol's shot is not seen, Arena 25.)
        let flies = weapons::flies(wid).is_some();
        let quiet = weapons::quiet(wid);
        if w.magazine > 0 && !flies {
            if !quiet {
                self.tracers.push(Tracer {
                    from,
                    to,
                    since: now,
                });
            }
            self.impact(end, to);
        }
        let wid = wid.min(weapons::WEAPONS.len() as u8 - 1);
        let gain = if quiet { QUIET_GAIN } else { 1.0 };
        self.cue(crate::sound::cue::SHOT + usize::from(wid), None, gain);
        let me = usize::from(self.you).min(SLOTS - 1);
        if !quiet {
            self.tail_after(me, wid, None, now);
        }
        self.plan_cycle(me, wid, now, 1.0);
        let throw = 1.0 + f32::from(w.kick) / 16.0;
        self.punch = (
            self.punch.0 + kick.0 as f32 * 0.08 * throw,
            self.punch.1 + 18.0 * throw + (kick.1 as f32 * 0.06),
        );
        self.flash_until = now + 45;
        if w.magazine > 0 && !flies {
            self.cases.rotate_right(1);
            self.cases[0] = now;
        }
        if w.magazine > 0 && mag == 1 && spare > 0 {
            self.reload_until = room + i64::from(w.reload);
            let me = usize::from(self.you).min(SLOTS - 1);
            self.plan_reload(me, wid, now, 1.0);
        }
        true
    }

    /// The muzzle of the player's own weapon, in front of the eye, right
    /// and down a little.
    pub fn muzzle(&self, room: i64) -> [f32; 3] {
        let p = self.my_drawn(room);
        let up = self.eye_height(usize::from(self.you).min(SLOTS - 1));
        let yaw = self.yaw as f32 / 65_536.0 * core::f32::consts::TAU;
        let pitch = self.pitch as f32 / 65_536.0 * core::f32::consts::TAU;
        let (sy, cy) = (libm::sinf(yaw), libm::cosf(yaw));
        let (sp, cp) = (libm::sinf(pitch), libm::cosf(pitch));
        let ahead = 0.6;
        [
            p[0] + sy * cp * ahead + cy * 0.12,
            p[1] + up + sp * ahead - 0.12,
            p[2] + cy * cp * ahead - sy * 0.12,
        ]
    }

    pub fn reload(&mut self, now: i64) {
        let w = weapons::get(self.weapon());
        let (mag, spare) = self.rounds();
        let room = self.room_now(now);
        if !self.alive() || w.magazine == 0 || mag >= w.magazine || spare == 0 {
            return;
        }
        if room < self.reload_until {
            return;
        }
        self.reload_until = room + i64::from(w.reload);
        self.scoped = false;
        self.inspect_at = None;
        let me = usize::from(self.you).min(SLOTS - 1);
        self.plan_reload(me, self.weapon(), now, 1.0);
        self.push(|seq| Input::Reload { seq });
    }

    /// How far a grenade held back has come to the hardest throw, 0 to
    /// 1; `None` when none is.
    pub fn charge(&self, now: i64) -> Option<f32> {
        self.charge_at
            .map(|at| ((now - at) as f32 / CHARGE_MS as f32).clamp(0.0, 1.0))
    }

    /// Let go of a grenade held back without throwing it: the page has
    /// lost the mouse, or a menu came up.
    pub fn hold_back(&mut self) {
        self.charge_at = None;
        self.trigger = false;
        self.pulled = false;
    }

    /// While out: the figure of the team the eye follows, if one of them
    /// stands. The one followed before while it stands, else the next.
    pub fn followed(&self) -> Option<usize> {
        let me = self.me()?;
        if me.alive() || !matches!(self.world.phase, Phase::Play | Phase::RoundEnd) {
            return None;
        }
        // First, for a while, the one who put the player out, as long as it
        // stands.
        let (by, until) = self.killer;
        let k = usize::from(by);
        if k < SLOTS && self.world.now < until {
            let f = &self.world.fig[k];
            if f.present && f.alive() {
                return Some(k);
            }
        }
        let team = me.team();
        // Where everyone is on their own, any who stands.
        let anyone = self.world.setup.mode == mode::LAST;
        let stands = |j: usize| {
            let f = &self.world.fig[j];
            j != usize::from(self.you) && f.present && f.alive() && (anyone || f.team() == team)
        };
        let k = usize::from(self.follow);
        if k < SLOTS && stands(k) {
            return Some(k);
        }
        (0..SLOTS)
            .map(|d| (k.min(SLOTS) + 1 + d) % SLOTS)
            .find(|&j| stands(j))
    }

    /// Follow the next figure of the team that stands, or the one before.
    pub fn follow_next(&mut self, back: bool) {
        let Some(at) = self.followed() else {
            return;
        };
        let Some(me) = self.me().copied() else {
            return;
        };
        let anyone = self.world.setup.mode == mode::LAST;
        let stands = |j: usize| {
            let f = &self.world.fig[j];
            j != usize::from(self.you)
                && f.present
                && f.alive()
                && (anyone || f.team() == me.team())
        };
        let next = (1..SLOTS)
            .map(|d| {
                if back {
                    (at + SLOTS - d) % SLOTS
                } else {
                    (at + d) % SLOTS
                }
            })
            .find(|&j| stands(j))
            .unwrap_or(at);
        self.follow = next as u8;
        // The player chose: no more of the one who put it out.
        self.killer = (NOBODY, 0);
    }

    /// Whether the player, out, may take over the figure followed: a bot
    /// of the team, in a room that allows it, while the round is on.
    pub fn may_take_over(&self) -> Option<usize> {
        let j = self.followed()?;
        let allowed = self.world.setup.takeover
            && self.world.setup.mode != mode::LAST
            && self.world.phase == Phase::Play;
        // Only one of the team: the eye follows the other team's who put
        // the player out for a while (granskning 0097, fynd 1).
        let mate = self
            .me()
            .is_some_and(|m| self.world.fig[j.min(SLOTS - 1)].team() == m.team());
        (allowed && mate && crate::three::is_bot(self, j)).then_some(j)
    }

    /// Take over the bot followed, if the player may.
    pub fn take_over(&mut self) -> bool {
        let Some(j) = self.may_take_over() else {
            return false;
        };
        let slot = j as u8;
        self.push(|seq| Input::Take { seq, slot });
        true
    }

    /// Take the weapon of `slot` in hand.
    pub fn take(&mut self, now: i64, slot: u8) {
        let Some(f) = self.me().copied() else {
            return;
        };
        let has = match slot {
            0 => f.primary != weapons::NONE,
            1 => f.secondary != weapons::NONE,
            2 => true,
            s if (nade::SLOT..nade::SLOT + nade::KINDS as u8).contains(&s) => {
                self.has_nade(s - nade::SLOT)
            }
            weapons::C4_HAND => self.world.mine.c4 > 0,
            _ => false,
        };
        if !has || slot == self.hand || !f.alive() {
            return;
        }
        self.hand = slot;
        self.scoped = false;
        self.burst = 0;
        self.charge_at = None;
        self.inspect_at = None;
        self.cue(crate::sound::cue::DRAW, None, 0.8);
        let room = self.room_now(now);
        self.ready = room
            + i64::from(if slot >= nade::SLOT {
                nade::DRAW
            } else {
                weapons::get(self.weapon()).draw
            });
        self.reload_until = 0;
        self.push(|seq| Input::Hand { seq, slot });
        // The speed changes with the weapon: the moves say so.
        self.moving_again(now);
    }

    /// For a weapon slow to fire again (a bolt to work, a pump), how far
    /// the next shot is from ready, 0 just after a shot or as it is taken
    /// out to 1 ready; `None` for a quick one, and when it is ready.
    pub fn next_shot(&self, room: i64) -> Option<f32> {
        let w = weapons::get(self.weapon());
        if w.magazine == 0 || w.interval < SLOW_SHOT {
            return None;
        }
        // While it is still being taken out, the time that takes
        // (granskning 0061).
        let (until, span) = if self.ready > self.next_fire {
            (self.ready, w.draw)
        } else {
            (self.next_fire, w.interval)
        };
        if room >= until {
            return None;
        }
        let left = (until - room) as f32 / f32::from(span.max(1));
        Some((1.0 - left).clamp(0.0, 1.0))
    }

    /// Raise or lower the scope, on a weapon that has one.
    pub fn scope(&mut self, now: i64) {
        if !weapons::scoped(self.weapon()) || !self.alive() {
            return;
        }
        self.inspect_at = None;
        let room = self.room_now(now);
        if room < self.reload_until {
            return;
        }
        self.scoped = !self.scoped;
        let on = self.scoped;
        self.push(|seq| Input::Scope { seq, on });
        self.moving_again(now);
    }

    fn moving_again(&mut self, now: i64) {
        if self.moving {
            let (dir, moving, walking, duck) = (self.dir, self.moving, self.walking, self.duck);
            let t = self.room_now(now);
            self.push(|seq| Input::Move {
                seq,
                t,
                dir,
                moving,
                walking,
                duck,
                jump: false,
                sprint: false,
                slide: false,
            });
        }
    }

    pub fn buy(&mut self, item: u8) {
        self.push(|seq| Input::Buy { seq, item });
    }

    /// Look the weapon in hand over: turned to show one side and the
    /// other, or the knife played with in the fingers, each knife in its
    /// own ways. Each look is the weapon's next trick; asked again while
    /// it looks, the next follows on without the weapon being lowered
    /// (`three::trick`).
    pub fn inspect(&mut self, now: i64) {
        if !self.alive()
            || self.riding()
            || self.nade_in_hand().is_some()
            || self.charge_at.is_some()
        {
            return;
        }
        let room = self.room_now(now);
        if room < self.reload_until || self.scoped {
            return;
        }
        self.settle_inspect(now);
        if self.inspecting(now).is_some() {
            self.inspect_more = true;
        } else {
            self.inspect_trick = self.inspect_trick.wrapping_add(1);
            self.inspect_at = Some(now);
            self.inspect_chained = false;
            self.inspect_more = false;
        }
    }

    /// A trick that has gone on into the next: the next is the one now.
    fn settle_inspect(&mut self, now: i64) {
        let Some(at) = self.inspect_at else {
            return;
        };
        let chain = (INSPECT_CHAIN * INSPECT_MS as f32) as i64;
        if self.inspect_more && now - at >= chain {
            self.inspect_at = Some(at + chain);
            self.inspect_trick = self.inspect_trick.wrapping_add(1);
            self.inspect_chained = true;
            self.inspect_more = false;
        }
    }

    /// How far a look over the weapon has come, 0 to 1; `None` when the
    /// weapon is not being looked over.
    pub fn inspecting(&self, now: i64) -> Option<f32> {
        self.inspect_state(now).map(|(_, t, _)| t)
    }

    /// The look over the weapon now: which trick (counted on from look to
    /// look), how far it has come, 0 to 1, and whether it follows another
    /// without the weapon being lowered between.
    pub fn inspect_state(&self, now: i64) -> Option<(u8, f32, bool)> {
        let at = self.inspect_at?;
        let t = (now - at) as f32 / INSPECT_MS as f32;
        if self.inspect_more && t >= INSPECT_CHAIN {
            let t = t - INSPECT_CHAIN;
            return (t < 1.0).then_some((self.inspect_trick.wrapping_add(1), t, true));
        }
        (0.0..1.0)
            .contains(&t)
            .then_some((self.inspect_trick, t, self.inspect_chained))
    }

    /// Drop the weapon in hand, the long one or the pistol: the figure
    /// takes the other in hand, or the knife.
    pub fn drop_held(&mut self, now: i64) {
        let Some(f) = self.me().copied() else {
            return;
        };
        let has = match self.hand {
            0 => f.primary != weapons::NONE,
            1 => f.secondary != weapons::NONE,
            _ => false,
        };
        if !f.alive() || !has || !(self.world.phase == Phase::Freeze || self.world.may_fight()) {
            return;
        }
        self.push(|seq| Input::Drop { seq });
        self.hand = match self.hand {
            0 if f.secondary != weapons::NONE => 1,
            1 if f.primary != weapons::NONE => 0,
            _ => 2,
        };
        self.scoped = false;
        self.burst = 0;
        self.inspect_at = None;
        self.trigger = false;
        let room = self.room_now(now);
        let draw = match self.hand {
            0 => weapons::get(f.primary).draw,
            1 => weapons::get(f.secondary).draw,
            _ => weapons::get(weapons::KNIFE).draw,
        };
        self.ready = room + i64::from(draw);
        self.reload_until = 0;
        self.cue(crate::sound::cue::DROP, None, 1.0);
        self.moving_again(now);
    }

    /// The weapon on the ground the figure stands at, if one lies there:
    /// its place in the room's list, and whether the figure has nothing
    /// of its slot, so that it is taken without giving anything for it.
    pub fn drop_near(&self, now: i64) -> Option<(usize, bool)> {
        let f = self.me()?;
        // One who rides takes up nothing (`State::pick`).
        if !f.alive()
            || self.riding()
            || !(self.world.phase == Phase::Freeze || self.world.may_fight())
        {
            return None;
        }
        let b = self.my_body(self.room_now(now));
        let w = &self.world;
        // Gear (where everyone is on their own) is taken only when the
        // figure has none of it, and never in exchange.
        let wants = |d: &arena_rules::drops::Drop| {
            if d.weapon == weapons::gear::VEST_HELMET {
                f.armour < 100 || !f.has(flag::HELMET)
            } else {
                let k = usize::from(d.weapon.wrapping_sub(weapons::gear::NADE));
                w.mine.nades.get(k).is_some_and(|&n| n == 0)
            }
        };
        let empty = |d: &arena_rules::drops::Drop| {
            if arena_rules::drops::is_gear(d.weapon) {
                return wants(d);
            }
            let slot = arena_rules::drops::slot_of(d.weapon);
            (if slot == 0 { f.primary } else { f.secondary }) == weapons::NONE
        };
        let near = |k: &usize| {
            let d = &w.drops[*k];
            arena_rules::drops::within(b.p, b.z, d)
                && (!arena_rules::drops::is_gear(d.weapon) || wants(d))
        };
        // One for an empty slot first; else the nearest.
        (0..w.n_drops)
            .filter(near)
            .find(|&k| empty(&w.drops[k]))
            .map(|k| (k, true))
            .or_else(|| {
                (0..w.n_drops)
                    .filter(near)
                    .min_by_key(|&k| {
                        let d = &w.drops[k];
                        let (dx, dy) = (i64::from(d.p.0 - b.p.0), i64::from(d.p.1 - b.p.1));
                        dx * dx + dy * dy
                    })
                    .map(|k| (k, false))
            })
    }

    /// Take up the weapon the figure stands at: for the one it has of
    /// that slot, if it has one. What the player presses for.
    pub fn pick_up(&mut self, now: i64) -> bool {
        // On a bike, the key gets off it; at one, it gets on it, when no
        // weapon lies there to take (Arena 19).
        if self.riding() {
            self.get_off(now);
            return true;
        }
        let Some((k, _)) = self.drop_near(now) else {
            if let Some(k) = self.bike_near(now) {
                self.mount(now, k);
                return true;
            }
            return false;
        };
        let id = self.world.drops[k].id;
        self.push(|seq| Input::Pick { seq, id });
        self.picked = (id, now);
        self.inspect_at = None;
        self.cue(crate::sound::cue::PICK, None, 1.0);
        true
    }

    /// Take up by itself a weapon the figure walks over, of a slot it has
    /// nothing in, as in the game Arena follows; not one the player
    /// dropped, which it takes up only when asked. Asked again after a
    /// while if the room did not take it.
    pub fn pick_by_itself(&mut self, now: i64) {
        let Some((k, true)) = self.drop_near(now) else {
            return;
        };
        let d = self.world.drops[k];
        if d.by == self.you {
            return;
        }
        if self.picked.0 == d.id && now - self.picked.1 < PICK_AGAIN_MS {
            return;
        }
        let id = d.id;
        self.push(|seq| Input::Pick { seq, id });
        self.picked = (id, now);
        self.cue(crate::sound::cue::PICK, None, 1.0);
    }

    /// The health the bar shows light at `now`, above the health `hp`:
    /// what harm took stays a moment ([`TRAIL_HOLD_MS`]) and then goes
    /// at [`TRAIL_PER_S`] a second.
    pub fn trail(&self, now: i64, hp: u8) -> u8 {
        let (from, since) = self.hp_trail;
        // (Ten seconds are more than any health takes to go.)
        let gone =
            (now.saturating_sub(since) - TRAIL_HOLD_MS).clamp(0, 10_000) * TRAIL_PER_S / 1_000;
        (i64::from(from) - gone).clamp(i64::from(hp), 255) as u8
    }

    /// Whether the player may buy now, as the room last said.
    pub fn may_buy(&self) -> bool {
        self.world.mine.may_buy
    }

    /// Whether there is anything to say that cannot wait for the next
    /// regular question.
    pub fn pressing(&self, now: i64) -> bool {
        !self.queue.is_empty() || now - self.aim_sent > AIM_EVERY
    }

    /// The question: where the player looks and what the room has not
    /// taken yet.
    pub fn ask(&mut self, now: i64, out: &mut [u8]) -> usize {
        self.aim_sent = now;
        // Before the first answer the page does not know which way its
        // figure faces, and says no aim: the room keeps the figure's.
        let aim = if self.live {
            self.asked_yaw = Some(self.aim().0);
            self.aim()
        } else {
            (0, wire::NO_AIM)
        };
        wire::write_ask(aim, &self.queue, out)
    }

    /// The way the room has the player's figure face when it takes the
    /// next move: the aim of the last question, which it took after that
    /// question's moves; before any, the room's own word.
    fn judged_yaw(&self) -> u16 {
        self.asked_yaw
            .unwrap_or_else(|| self.me().map_or(self.yaw as u16, |f| f.yaw))
    }

    /// How far a shot of the player's would stray now, in 65 536ths of a
    /// turn: the crosshair opens with it.
    pub fn spread(&self, room: i64) -> f32 {
        let wid = self.weapon();
        let b = self.body(usize::from(self.you).min(SLOTS - 1), room);
        let speed = if self.moving && self.alive() {
            let d = want_of(wid, self.dir, true, self.walking, self.scoped, false).d
                [usize::from(b.ducked)];
            libm::sqrtf((d.0 * d.0 + d.1 * d.1) as f32) as i32
        } else {
            0
        };
        let w = weapons::get(wid);
        let burst = if room - self.last_fire <= i64::from(w.interval) + weapons::SETTLE_MS {
            self.burst
        } else {
            0
        };
        weapons::spread(wid, self.scoped, speed, burst, b.ducked, b.air) as f32
    }
}

/// An angle in 65 536ths of a turn, brought into one turn.
fn wrap(a: f64) -> f64 {
    a - 65_536.0 * libm::floor(a / 65_536.0)
}

/// Take a body through a list of what was wanted of it, each from its
/// moment on (the first at the start) and some with a jump at that
/// moment, until `at`; before `from` it does not walk or jump, though it
/// ducks and falls.
#[cfg(test)]
pub fn walk_wanting(
    ground: &Ground<'_>,
    b: Body,
    wants: &[(i64, Want, bool)],
    from: i64,
    at: i64,
) -> Body {
    walk_among(ground, b, wants, from, at, true, Blocks::NONE, |_, _, _| {
        Blocks::NONE
    })
}

/// [`walk_wanting`] with others in the way: `first` for the first
/// [`arena_rules::BLOCK_EVERY`] of the first want, which is the room's
/// course, and then, as the room takes a course afresh, what `pick`
/// says for the body at each moment a want begins and every
/// `BLOCK_EVERY` after while it goes or has others in its way. A body
/// that stands with nobody in its way is not asked about again until it
/// sets out: nobody's coming changes where it is. With `climb`, a jump
/// against an edge climbs it; without (on a bike), it is a plain jump.
#[allow(clippy::too_many_arguments)]
pub fn walk_among(
    ground: &Ground<'_>,
    mut b: Body,
    wants: &[(i64, Want, bool)],
    from: i64,
    at: i64,
    climb: bool,
    first: Blocks,
    pick: impl Fn(i64, &mut Body, &Want) -> Blocks,
) -> Body {
    let every = arena_rules::BLOCK_EVERY;
    // The others are asked about only in the last moments before `at`:
    // where they are long after the room's last word is a guess, and
    // asking all the way would cost more the longer an answer takes
    // (granskning 0063, fynd 3). Before that the last picked hold.
    let asked_from = at - 3 * every;
    let mut held = first;
    for (k, &(t, want, jump)) in wants.iter().enumerate() {
        let end = wants.get(k + 1).map_or(at, |&(t, _, _)| t).min(at);
        // A jump against an edge climbs it, as the room has it (Arena 20);
        // a bike's does not (granskning 0092, fynd 6).
        if jump && t >= from {
            if climb {
                let d = want.d[usize::from(b.ducked)];
                ground.leap(&mut b, d);
            } else {
                b.jump();
            }
        }
        let still = Want {
            d: [(0, 0); 2],
            ..want
        };
        // The stretch before `from`, standing, and the rest; each a
        // `BLOCK_EVERY` at a time with the others in the way then.
        let turn = from.clamp(t, end.max(t));
        let mut now = t;
        while now < end.max(t) || now == t {
            let blocks = if (k == 0 && now == t) || now < asked_from {
                held
            } else {
                pick(now, &mut b, if turn > now { &still } else { &want })
            };
            held = blocks;
            let g = ground.with(blocks.solids());
            let last = end.max(t);
            let quiet = blocks.n == 0 && !b.air && want.duck == b.ducked;
            let stop = if now < asked_from {
                // Not asked about: on in one walk to where they are.
                asked_from.min(last)
            } else if quiet && (want.d == [(0, 0); 2] || turn >= last) {
                last
            } else if quiet && turn > now {
                turn
            } else {
                (now + every).min(last)
            };
            if turn > now {
                let upto = turn.min(stop);
                b = g.walk(b, &still, upto - now);
            }
            let start = turn.max(now);
            if stop > start {
                b = g.walk(b, &want, stop - start);
            }
            if stop <= now {
                break;
            }
            now = stop;
        }
        if end >= at {
            break;
        }
    }
    b
}
