//! A game's whole sound on top of the sound list (ABI 1.10, SPEC appendix
//! M): shots and lasting voices with a place, buses, ducking, music in
//! layers that changes on the bar, and what walls and rooms do.
//!
//! The client mixes, streams and places the voices; this is only what a
//! page wants to say of them, and it costs a page a few thousand fuel a
//! frame. A [`Desk`] is told each frame what sounds and writes the list:
//!
//! ```ignore
//! // Once:
//! let steps = Clip::open(STEPS)?;          // a QOA file of the package
//! desk.duck_over(SPEECH, MUSIC, 0.3, DuckTimes::SPEECH); // music steps back
//! desk.music.play(Tune::new(vec![CALM, DRUMS], 120.0, 4), now);
//! // Each frame:
//! desk.frame(now_ms());
//! desk.listener = Listener { at: eye, forward: look, up: [0.0, 1.0, 0.0] };
//! if stepped { desk.shot(Voice::new(steps).at(foot).echo(0.2)); }
//! desk.hold(engine_name, Voice::new(motor).looped().at(car).pitch(rev));
//! desk.send().ok();                        // Gesture until the first press
//! if desk.moving() { request_frame(); }
//! ```
//!
//! What the desk holds goes on in the client while the page sleeps: music
//! and lasting sounds need no frames.
//!
//! The manifest must say `"abi": "1.10"` or later (SPEC-4.3.4).

use alloc::vec::Vec;

use crate::error::VyError;
use crate::math::{sin_cos, sqrt};
use crate::snd::{self, SoundId};
use crate::ResourceId;
use vy_abi::scene;

/// A sound and what a page needs to know of it. `Clip::default()` is no
/// sound at all: what plays it is silent, so a page goes on without a
/// sound it could not have (`Clip::open(id).unwrap_or_default()`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Clip {
    /// Its id.
    pub id: SoundId,
    /// Samples of each channel.
    pub samples: u32,
    /// Samples a second.
    pub rate: u32,
}

impl Clip {
    /// A QOA file of the package, of one channel or two (`snd_open`,
    /// SPEC-M.2.1). The client decodes it as it plays: however long, it
    /// costs the page the reading of its first twelve bytes. Only one of
    /// one channel can have a place.
    pub fn open(id: ResourceId) -> Result<Clip, VyError> {
        let sound = snd::open(id)?;
        let mut head = [0; 12];
        crate::res::read_at(id, 0, &mut head)?;
        let [_, _, _, _, a, b, c, d, _, e, f, g] = head;
        Ok(Clip {
            id: sound,
            samples: u32::from_be_bytes([a, b, c, d]),
            rate: u32::from_be_bytes([0, e, f, g]),
        })
    }

    /// Samples the page has made itself, of one channel ([`snd::sample`]).
    pub fn sample(pcm: &[i16], rate: u32) -> Result<Clip, VyError> {
        Ok(Clip {
            id: snd::sample(pcm, rate)?,
            samples: pcm.len() as u32,
            rate,
        })
    }

    /// How long it is at its own pitch, in milliseconds.
    pub fn ms(&self) -> f32 {
        self.samples as f32 * 1000.0 / self.rate.max(1) as f32
    }
}

/// A group of voices with a strength of its own: 0 to 7, named by the
/// page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bus(pub u8);

/// How many buses there are.
pub const BUSES: usize = 8;

/// Where a voice is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// The same wherever the listener is: −1 left to 1 right.
    Pan(f32),
    /// In the world.
    At([f32; 3]),
}

/// How a sound is played.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Voice {
    clip: Clip,
    place: Place,
    near: f32,
    far: f32,
    strength: f32,
    pitch: f32,
    muffle: f32,
    echo: f32,
    bus: Bus,
    priority: u8,
    looped: Option<(u32, u32)>,
    part: Option<(u32, u32)>,
}

impl Voice {
    /// `clip` once, as it is, without a place.
    pub fn new(clip: Clip) -> Voice {
        Voice {
            clip,
            place: Place::Pan(0.0),
            near: 1.0,
            far: 60.0,
            strength: 1.0,
            pitch: 1.0,
            muffle: 0.0,
            echo: 0.0,
            bus: Bus(0),
            priority: 100,
            looped: None,
            part: None,
        }
    }

    /// Only `samples` samples of the clip from sample `from` on: one take of
    /// a file that holds many. A file is a line of the manifest and one of
    /// the page's sounds, a take in it is neither.
    ///
    /// What does not begin with the clip is faded in over 5 ms (SPEC
    /// appendix M), so it begins that much before, for its first stroke to
    /// be whole: leave 10 ms of silence between two takes, and begin each at
    /// a frame of the file (a multiple of 5 120 samples).
    ///
    /// Beyond the end of the file, or of no samples, it is its last one or its
    /// first: nothing one hears, and a list the client takes.
    pub fn part(self, from: u32, samples: u32) -> Voice {
        let all = self.clip.samples.max(1);
        let from = from.min(all - 1);
        let part = (from, from.saturating_add(samples.max(1)).min(all));
        Voice {
            looped: match self.looped {
                Some(all) if all == (0, self.clip.samples) => Some(part),
                other => other,
            },
            part: Some(part),
            ..self
        }
    }

    /// How long it is heard, in milliseconds, when it is not looped.
    pub fn ms(&self) -> f32 {
        let samples = match self.part {
            Some((from, to)) => to.saturating_sub(from),
            None => self.clip.samples,
        };
        samples as f32 * 1000.0 / self.clip.rate.max(1) as f32 / self.pitch
    }

    /// At `place` in the world, in the axes of the listener.
    pub fn at(self, place: [f32; 3]) -> Voice {
        Voice {
            place: Place::At(place),
            ..self
        }
    }

    /// Whole within `near` of the listener and silent from `far`; 1 and 60
    /// when not said. Half the strength for each doubling between.
    pub fn reach(self, near: f32, far: f32) -> Voice {
        let near = near.clamp(scene::LEAST_NEAR, scene::MOST / 2.0);
        Voice {
            near,
            far: far.clamp(near * 1.01, scene::MOST),
            ..self
        }
    }

    /// Without a place, −1 to the left to 1 to the right.
    pub fn pan(self, pan: f32) -> Voice {
        Voice {
            place: Place::Pan(pan.clamp(-1.0, 1.0)),
            ..self
        }
    }

    /// 0 to 1.
    pub fn strength(self, strength: f32) -> Voice {
        Voice { strength, ..self }
    }

    /// 0.25 to 4, 1 is the clip's own.
    pub fn pitch(self, pitch: f32) -> Voice {
        Voice {
            pitch: pitch.clamp(0.25, 4.0),
            ..self
        }
    }

    /// What is in the way: 0 nothing to 1 a thick wall ([`behind`]).
    pub fn muffle(self, muffle: f32) -> Voice {
        Voice { muffle, ..self }
    }

    /// How much of it goes to the echo, 0 to 1.
    pub fn echo(self, echo: f32) -> Voice {
        Voice { echo, ..self }
    }

    /// The bus it goes through.
    pub fn bus(self, bus: Bus) -> Voice {
        Voice { bus, ..self }
    }

    /// Who is heard when more than 64 sound: the highest. 100 when not
    /// said.
    pub fn priority(self, priority: u8) -> Voice {
        Voice { priority, ..self }
    }

    /// Around and around the whole clip, or its [part](Voice::part).
    pub fn looped(self) -> Voice {
        let (from, to) = self.part.unwrap_or((0, self.clip.samples));
        self.around(from, to)
    }

    /// From the start and then around and around from sample `from` up to
    /// sample `to`, at least 64 samples.
    pub fn around(self, from: u32, to: u32) -> Voice {
        Voice {
            looped: Some((from, to)),
            ..self
        }
    }

    /// The voice of the list, as strong as its bus lets it.
    fn listed(&self, key: u32, bus: f32) -> scene::Voice {
        let whole = |v: f32| (v.clamp(0.0, 1.0) * f32::from(scene::WHOLE) + 0.5) as u16;
        let (placed, place, near, far) = match self.place {
            Place::Pan(x) => (false, [x, 0.0, 0.0], 0.0, 0.0),
            Place::At(at) => (true, at, self.near, self.far),
        };
        // Shorter than the client goes round: it is heard once.
        let round = |(from, to): &(u32, u32)| to.saturating_sub(*from) >= scene::MIN_LOOP;
        let looped = self.looped.filter(round);
        let (loop_from, loop_to) = looped.unwrap_or((0, 0));
        let (from, until) = match self.part {
            Some((from, to)) => {
                let fade = FADE_MS / 1000.0 * self.clip.rate as f32 * self.pitch;
                let from = from.saturating_sub(crate::math::ceil(fade) as u32);
                // One that goes round has no end.
                (from, if looped.is_some() { 0 } else { to })
            }
            None => (0, 0),
        };
        scene::Voice {
            key,
            sound: self.clip.id.0,
            after: 0,
            at: 0,
            from,
            until,
            loop_from,
            loop_to,
            strength: whole(self.strength.clamp(0.0, 1.0) * bus),
            pitch: (self.pitch * 1000.0 + 0.5) as u16,
            muffle: whole(self.muffle),
            echo: whole(self.echo),
            priority: self.priority,
            placed,
            place,
            near,
            far,
        }
    }
}

/// Who hears.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    /// Where the ears are.
    pub at: [f32; 3],
    /// Where the face is turned, of any length but 0.
    pub forward: [f32; 3],
    /// Up, not along `forward`.
    pub up: [f32; 3],
}

impl Default for Listener {
    fn default() -> Listener {
        Listener {
            at: [0.0; 3],
            forward: [0.0, 0.0, 1.0],
            up: [0.0, 1.0, 0.0],
        }
    }
}

/// The room every voice's [`Voice::echo`] goes to ([`Room::echo`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Echo {
    /// Milliseconds until it has fallen 60 dB, 0 to 10 000; 0 is none.
    pub decay_ms: f32,
    /// How much faster its treble falls, 0 to 1.
    pub damp: f32,
}

/// A shot the desk keeps in the list until it is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot(u32);

#[derive(Clone, Copy, Debug)]
struct Fired {
    key: u32,
    voice: Voice,
    left_ms: f32,
}

#[derive(Clone, Copy, Debug)]
struct Duck {
    by: usize,
    what: usize,
    to: f32,
    now: f32,
    times: DuckTimes,
    waits: f32,
}

/// How a bus steps back while another is heard, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DuckTimes {
    /// How long it takes to step back.
    pub down: f32,
    /// How long it takes to come again.
    pub up: f32,
    /// How long it waits before it does, after the last that was heard: so
    /// that it does not pump between two sentences.
    pub wait: f32,
}

impl DuckTimes {
    /// At once and at once again: what [`Desk::duck`] does.
    pub const QUICK: DuckTimes = DuckTimes {
        down: 80.0,
        up: 400.0,
        wait: 0.0,
    };
    /// Music under one who speaks.
    pub const SPEECH: DuckTimes = DuckTimes {
        down: 220.0,
        up: 1_800.0,
        wait: 900.0,
    };
}

/// What does not begin with its clip is faded in so long (SPEC appendix M).
const FADE_MS: f32 = 5.0;
/// A shot stays in the list so long past its end: the client's clock is
/// not the page's.
const AFTER_MS: f32 = 200.0;
/// The keys of what a page holds, of music, and below them of shots.
const HELD: u32 = 1 << 31;
const MUSIC: u32 = 1 << 30;

/// Everything a page's sound is, written as a list each frame.
#[derive(Clone, Debug)]
pub struct Desk {
    /// Who hears.
    pub listener: Listener,
    /// The one echo.
    pub echo: Echo,
    /// The music.
    pub music: Music,
    /// How much of all of it is heard, 0 to 1, the echo's tail with it: 0
    /// while the page shows something that is to be silent.
    pub gate: f32,
    buses: [f32; BUSES],
    ducks: Vec<Duck>,
    shots: Vec<Fired>,
    held: Vec<(u32, Voice)>,
    last_shot: u32,
    now_ms: Option<i64>,
    /// The buses something is about to be heard on.
    soon: [bool; BUSES],
}

impl Default for Desk {
    fn default() -> Desk {
        Desk::new()
    }
}

impl Desk {
    /// Silence.
    pub fn new() -> Desk {
        Desk {
            listener: Listener::default(),
            echo: Echo::default(),
            music: Music::default(),
            gate: 1.0,
            buses: [1.0; BUSES],
            ducks: Vec::new(),
            shots: Vec::new(),
            held: Vec::new(),
            last_shot: 0,
            now_ms: None,
            soon: [false; BUSES],
        }
    }

    /// How strong `bus` is, 0 to 1: the user's own setting for speech or
    /// music, say.
    pub fn set_bus(&mut self, bus: Bus, strength: f32) {
        self.buses[usize::from(bus.0) % BUSES] = strength.clamp(0.0, 1.0);
    }

    /// While anything of `by` sounds, `what` is `to` of itself.
    pub fn duck(&mut self, by: Bus, what: Bus, to: f32) {
        self.duck_over(by, what, to, DuckTimes::QUICK);
    }

    /// The same in a time of its own.
    pub fn duck_over(&mut self, by: Bus, what: Bus, to: f32, times: DuckTimes) {
        self.ducks.push(Duck {
            by: usize::from(by.0) % BUSES,
            what: usize::from(what.0) % BUSES,
            to: to.clamp(0.0, 1.0),
            now: 1.0,
            times,
            waits: 0.0,
        });
    }

    /// Something of `by` is about to be heard: what steps back for it begins
    /// to, and is there by the first word. Say it in every frame until then;
    /// said no more, it is as if it never was.
    pub fn soon(&mut self, by: Bus) {
        self.soon[usize::from(by.0) % BUSES] = true;
    }

    /// A new frame, with the client's clock ([`crate::api::now_ms`]):
    /// shots that are over go, buses glide, and nothing is held until it
    /// is again.
    pub fn frame(&mut self, now_ms: i64) {
        let since = self.now_ms.map_or(0, |was| (now_ms - was).max(0)) as f32;
        self.now_ms = Some(now_ms);
        // What was in the last list decides who steps back.
        for d in &mut self.ducks {
            let of = |v: &Voice| usize::from(v.bus.0) % BUSES == d.by;
            let speaks = self.soon[d.by]
                || self
                    .shots
                    .iter()
                    .any(|s| s.left_ms > AFTER_MS && of(&s.voice))
                || self.held.iter().any(|(_, v)| of(v));
            let way = since * (1.0 - d.to);
            if speaks {
                d.now = (d.now - way / d.times.down.max(1.0)).max(d.to);
                d.waits = d.times.wait;
            } else if d.waits > 0.0 {
                d.waits -= since;
            } else {
                d.now = (d.now + way / d.times.up.max(1.0)).min(1.0);
            }
        }
        self.soon = [false; BUSES];
        self.shots.retain_mut(|s| {
            s.left_ms -= since;
            s.left_ms > 0.0
        });
        self.held.clear();
        self.music.frame(now_ms, since);
    }

    /// `voice` from now to its end, or until it is [stopped](Desk::stop)
    /// when it is looped. Returns what to move or stop it by.
    pub fn shot(&mut self, voice: Voice) -> Shot {
        self.last_shot = self.last_shot % (MUSIC - 1) + 1;
        let left_ms = if voice.looped.is_some() {
            f32::INFINITY
        } else {
            voice.ms() + AFTER_MS
        };
        self.shots.push(Fired {
            key: self.last_shot,
            voice,
            left_ms,
        });
        Shot(self.last_shot)
    }

    /// The voice of a shot, to change; none when it is over. Its clip and
    /// its pitch are best left as they are.
    pub fn voice(&mut self, shot: Shot) -> Option<&mut Voice> {
        let fired = self.shots.iter_mut().find(|s| s.key == shot.0);
        fired.map(|s| &mut s.voice)
    }

    /// The shot goes out now.
    pub fn stop(&mut self, shot: Shot) {
        self.shots.retain(|s| s.key != shot.0);
    }

    /// A lasting voice of this frame, by a name of the page's own (below
    /// 2^31): it sounds as long as each frame holds it, and goes out with
    /// the first that does not. The last of a name counts.
    pub fn hold(&mut self, name: u32, voice: Voice) {
        let key = name | HELD;
        match self.held.iter_mut().find(|(k, _)| *k == key) {
            Some(held) => held.1 = voice,
            None => self.held.push((key, voice)),
        }
    }

    /// The desk needs a frame soon without anything new happening: a bus
    /// glides, a shot will be over, or the music changes. Lasting voices
    /// and music that goes on need none.
    pub fn moving(&self) -> bool {
        self.music.moving()
            || self.shots.iter().any(|s| s.left_ms.is_finite())
            || self.ducks.iter().any(|d| d.now < 1.0)
    }

    /// How strong `bus` is now, with what steps back.
    pub fn bus(&self, bus: Bus) -> f32 {
        let bus = usize::from(bus.0) % BUSES;
        self.ducks
            .iter()
            .filter(|d| d.what == bus)
            .fold(self.buses[bus] * self.gate.clamp(0.0, 1.0), |all, d| {
                all * d.now
            })
    }

    /// The list of this frame's sound.
    fn list(&self) -> (scene::Head, Vec<scene::Voice>) {
        let head = scene::Head {
            at: self.listener.at,
            forward: self.listener.forward,
            up: self.listener.up,
            decay: (self.echo.decay_ms * self.gate.clamp(0.0, 1.0))
                .clamp(0.0, f32::from(scene::MAX_DECAY)) as u16,
            damp: (self.echo.damp.clamp(0.0, 1.0) * f32::from(scene::WHOLE)) as u16,
        };
        let mut voices = self.music.listed(self.bus(self.music.bus));
        let held = self.held.iter().map(|(key, v)| (*key, v));
        let shots = self.shots.iter().map(|s| (s.key, &s.voice));
        voices.extend(
            held.chain(shots)
                .filter(|(_, v)| v.clip.samples > 0)
                .map(|(key, v)| v.listed(key, self.bus(v.bus))),
        );
        let most = scene::MAX_VOICES as usize;
        if voices.len() > most {
            // The least important go, the oldest shots first among them;
            // the client would not have had them heard either.
            voices.sort_by_key(|v| core::cmp::Reverse((v.priority, v.key)));
            voices.truncate(most);
        }
        (head, voices)
    }

    /// Hand the client this frame's list (`snd_scene`). `Gesture` until
    /// the user has pressed a button or a key in the page (SPEC-F.2.5):
    /// shots until then are dropped, and the music begins with the first
    /// list that is taken.
    pub fn send(&mut self) -> Result<(), VyError> {
        let (head, voices) = self.list();
        // A shot there was no room for is over: heard later it would begin
        // from its beginning.
        self.shots.retain(|s| {
            s.voice.looped.is_some()
                || s.voice.clip.samples == 0
                || voices.iter().any(|v| v.key == s.key)
        });
        let sent = snd::scene(&head, &voices);
        match sent {
            Ok(()) => self.music.sent(self.now_ms.unwrap_or(0)),
            Err(VyError::Gesture) => self.shots.clear(),
            Err(_) => {}
        }
        sent
    }
}

/// Music: clips of the same length and rate that go together, a bar, and
/// where it goes round.
#[derive(Clone, Debug, PartialEq)]
pub struct Tune {
    layers: Vec<Clip>,
    bar: f64,
    around: Option<(u32, u32)>,
}

/// The most layers of a tune.
pub const LAYERS: usize = 8;

impl Tune {
    /// `layers` around and around, at most [`LAYERS`] of one length and
    /// rate, `beats` beats to a bar and `bpm` beats a minute. A clip is
    /// best a whole number of bars.
    pub fn new(mut layers: Vec<Clip>, bpm: f32, beats: u32) -> Tune {
        layers.truncate(LAYERS);
        let first = layers.iter().find(|c| c.samples > 0);
        let (rate, samples) = first.map_or((48_000, 0), |c| (c.rate, c.samples));
        let bar = f64::from(rate) * 60.0 * f64::from(beats.max(1)) / f64::from(bpm.max(1.0));
        Tune {
            layers,
            bar,
            around: Some((0, samples)),
        }
    }

    /// It begins at the beginning and goes round from sample `from` to
    /// sample `to`: an intro, and a loop.
    pub fn around(self, from: u32, to: u32) -> Tune {
        Tune {
            around: Some((from, to)),
            ..self
        }
    }

    /// Once, and then silence.
    pub fn once(self) -> Tune {
        Tune {
            around: None,
            ..self
        }
    }

    fn rate(&self) -> f64 {
        self.layers
            .iter()
            .find(|c| c.samples > 0)
            .map_or(48.0, |c| f64::from(c.rate) / 1000.0)
    }

    /// Samples until its longest layer is over.
    fn length(&self) -> f64 {
        let samples = self.layers.iter().map(|c| c.samples).max();
        f64::from(samples.unwrap_or(0))
    }

    /// The sample it is at when it has played `ms` milliseconds.
    fn sample(&self, ms: f64) -> f64 {
        let at = ms.max(0.0) * self.rate();
        match self.around {
            Some((from, to)) if at >= f64::from(to) && to > from => {
                let (from, to) = (f64::from(from), f64::from(to));
                from + (at - from) % (to - from)
            }
            _ => at,
        }
    }
}

/// A tune that plays or is about to.
#[derive(Clone, Debug)]
struct Going {
    tune: Tune,
    /// The key of its first layer.
    key: u32,
    /// When it began by the page's clock; none before a list was taken.
    since: Option<f64>,
    /// It ends at this sample, at this time, and the next begins there.
    ends: Option<(u32, f64)>,
    /// How far in it has faded, 0 to 1, and how much a millisecond.
    faded: f32,
    fades: f32,
}

impl Going {
    /// As strong together with one that goes the other way as either alone.
    fn strength(&self) -> f32 {
        crate::math::sin(core::f32::consts::FRAC_PI_2 * self.faded.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug)]
struct Layer {
    now: f32,
    to: f32,
    a_ms: f32,
}

/// The music of a [`Desk`]: one tune at a time, in layers each as strong
/// as the page says, changed on the bar.
#[derive(Clone, Debug)]
pub struct Music {
    /// The bus it goes through.
    pub bus: Bus,
    /// How strong it is on its bus, 0 to 1.
    pub strength: f32,
    layers: [Layer; LAYERS],
    going: Option<Going>,
    next: Option<Going>,
    /// Those that fade out, the last of them last.
    leaves: Vec<Going>,
    wanted: Option<Tune>,
    last_key: u32,
}

impl Default for Music {
    fn default() -> Music {
        Music {
            bus: Bus(0),
            strength: 1.0,
            layers: [Layer {
                now: 1.0,
                to: 1.0,
                a_ms: 0.0,
            }; LAYERS],
            going: None,
            next: None,
            leaves: Vec::new(),
            wanted: None,
            last_key: 0,
        }
    }
}

/// How far ahead a change is asked for: the list is on its way for a
/// frame or two, and the device's clock is not the page's.
const AHEAD_MS: f64 = 120.0;
/// How much the two clocks may differ, of the time that has gone.
const DRIFT: f64 = 0.000_5;

impl Music {
    fn new_going(&mut self, tune: Tune) -> Going {
        // Room for the layers of each, around in the 30 bits below.
        self.last_key = (self.last_key + LAYERS as u32) % MUSIC;
        Going {
            tune,
            key: MUSIC | self.last_key,
            since: None,
            ends: None,
            faded: 1.0,
            fades: 0.0,
        }
    }

    /// `tune` from now; what plays goes out at once.
    pub fn play(&mut self, tune: Tune) {
        self.next = None;
        self.wanted = None;
        self.leaves.clear();
        self.going = Some(self.new_going(tune));
    }

    /// `tune` from now over `ms` milliseconds, while what plays goes out in
    /// the same time: from one place to another, where a bar has no say.
    /// Asked for again in the middle of it, what is heard then goes out.
    pub fn fade_to(&mut self, tune: Tune, ms: f32) {
        self.fade_out(ms);
        let mut new = self.new_going(tune);
        if !self.leaves.is_empty() {
            (new.faded, new.fades) = (0.0, 1.0 / ms.max(1.0));
        }
        self.going = Some(new);
    }

    /// Silence, over `ms` milliseconds.
    pub fn fade_out(&mut self, ms: f32) {
        (self.next, self.wanted) = (None, None);
        for g in &mut self.leaves {
            g.fades = g.fades.min(-1.0 / ms.max(1.0));
        }
        if let Some(mut g) = self.going.take() {
            (g.ends, g.fades) = (None, -1.0 / ms.max(1.0));
            self.leaves.push(g);
        }
        // More than three at a time is a mess, and layers are few.
        while self.leaves.len() > 3 {
            self.leaves.remove(0);
        }
    }

    /// `tune` from the next bar of what plays, to the sample; at once
    /// when nothing does. While a change is on its way this waits for the
    /// bar after it, and the last one asked for counts.
    pub fn next(&mut self, tune: Tune) {
        if self.going.is_none() {
            self.play(tune);
        } else {
            self.wanted = Some(tune);
        }
    }

    /// Layer `layer` goes to `strength`, 0 to 1, over `ms`. It is so for
    /// the tunes to come too.
    pub fn layer(&mut self, layer: usize, strength: f32, ms: f32) {
        if let Some(l) = self.layers.get_mut(layer) {
            l.to = strength.clamp(0.0, 1.0);
            l.a_ms = if ms > 0.0 {
                (l.to - l.now) / ms
            } else {
                l.now = l.to;
                0.0
            };
        }
    }

    /// Silence, at once: what plays goes out.
    pub fn stop(&mut self) {
        (self.going, self.next, self.wanted) = (None, None, None);
        self.leaves.clear();
    }

    /// Whether anything plays or is about to. A tune that goes
    /// [once](Tune::once) does until a frame after its end.
    pub fn playing(&self) -> bool {
        self.going.is_some() || !self.leaves.is_empty()
    }

    fn moving(&self) -> bool {
        self.wanted.is_some()
            || self.next.is_some()
            || !self.leaves.is_empty()
            || self.going.as_ref().is_some_and(|g| g.faded < 1.0)
            || self.layers.iter().any(|l| l.now != l.to)
    }

    fn frame(&mut self, now_ms: i64, since: f32) {
        let now = now_ms as f64;
        for l in &mut self.layers {
            let step = l.a_ms * since;
            let left = l.to - l.now;
            if step == 0.0 || step.abs() >= left.abs() {
                l.now = if step == 0.0 { l.now } else { l.to };
            } else {
                l.now += step;
            }
        }
        for g in self.leaves.iter_mut().chain(&mut self.going) {
            g.faded = (g.faded + g.fades * since).min(1.0);
        }
        self.leaves.retain(|g| g.faded > 0.0);
        // The change has been: the one that ended leaves the list.
        let over = self.going.as_ref().and_then(|g| g.ends);
        if over.is_some_and(|(_, at)| now > at + 2.0 * AHEAD_MS) && self.next.is_some() {
            self.going = self.next.take();
        }
        // A tune that goes once has gone.
        let gone = |g: &Going| {
            g.tune.around.is_none()
                && g.since
                    .is_some_and(|began| now - began >= g.tune.length() / g.tune.rate())
        };
        if self.next.is_none() && self.going.as_ref().is_some_and(gone) {
            self.going = None;
        }
        if self.next.is_some() || self.wanted.is_none() {
            return;
        }
        let Some((tune, began)) = self
            .going
            .as_ref()
            .and_then(|g| Some((g.tune.clone(), g.since?)))
        else {
            // Nothing of it has been heard yet.
            if let Some(tune) = self.wanted.take() {
                self.play(tune);
            }
            return;
        };
        let place = tune.sample(now - began);
        let ahead = (AHEAD_MS + (now - began) * DRIFT) * tune.rate();
        let mut at = crate::math::ceil(((place + ahead) / tune.bar) as f32);
        // (Bars are few: whole numbers of them are exact in 32 bits.)
        if f64::from(at) * tune.bar < place + ahead {
            at += 1.0;
        }
        let mut at = f64::from(at) * tune.bar;
        if tune.around.is_none() {
            // Or where it ends, if that is before.
            at = at.min(tune.length().max(place));
        }
        let mut sample = (at + 0.5) as u32;
        if let Some((from, to)) = tune.around {
            if sample > to && to > from {
                sample = from + (sample - from) % (to - from);
            }
        }
        let when = now + (at - place) / tune.rate();
        if let Some(g) = &mut self.going {
            g.ends = Some((sample, when));
        }
        if let Some(tune) = self.wanted.take() {
            let mut next = self.new_going(tune);
            next.since = Some(when);
            self.next = Some(next);
        }
    }

    fn sent(&mut self, now_ms: i64) {
        if let Some(g) = &mut self.going {
            g.since.get_or_insert(now_ms as f64);
        }
    }

    fn listed(&self, bus: f32) -> Vec<scene::Voice> {
        let mut out = Vec::new();
        let before = self.going.as_ref().and_then(|g| Some((g.key, g.ends?.0)));
        let goes = self.leaves.iter().chain(&self.going).map(|g| (g, None));
        for (g, waits) in goes.chain(self.next.iter().map(|g| (g, before))) {
            for (k, clip) in g.tune.layers.iter().enumerate() {
                if clip.samples == 0 {
                    continue;
                }
                let strength = self.layers[k].now * self.strength * g.strength();
                let mut v = Voice::new(*clip)
                    .strength(strength)
                    .priority(255)
                    .listed(g.key + k as u32, bus);
                let samples = clip.samples;
                if let Some((from, to)) = g.tune.around {
                    if from + scene::MIN_LOOP <= to && to <= samples {
                        (v.loop_from, v.loop_to) = (from, to);
                    }
                }
                if let Some((at, _)) = g.ends {
                    if at >= samples.min(v.loop_to.max(1)) && v.loop_to > 0 {
                        // The bar is where it would go round: it does not.
                        (v.until, v.loop_from, v.loop_to) = (v.loop_to, 0, 0);
                    } else {
                        v.until = at.min(samples);
                    }
                }
                if let Some((key, at)) = waits {
                    (v.after, v.at) = (key, at);
                }
                out.push(v);
            }
        }
        out
    }
}

/// How much the pitch of a sound at `at` moving `velocity` a second is
/// changed to a listener moving `mine`, where sound goes 343 units a
/// second (Doppler): for [`Voice::pitch`].
pub fn doppler(listener: &Listener, mine: [f32; 3], at: [f32; 3], velocity: [f32; 3]) -> f32 {
    let way = less(at, listener.at);
    let far = length(way);
    if far < 1e-3 {
        return 1.0;
    }
    let along = |v: [f32; 3]| (v[0] * way[0] + v[1] * way[1] + v[2] * way[2]) / far;
    ((343.0 + along(mine)) / (343.0 + along(velocity)).max(50.0)).clamp(0.25, 4.0)
}

fn less(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(v: [f32; 3]) -> f32 {
    sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
}

/// How much is in the way of a sound at `from` as heard at `ear`, for
/// [`Voice::muffle`]: 0 when the straight line is free, more the less
/// there is a way beside it, and 1 when there is none. `free` is a ray in
/// the page's own world, how much of the way from the first point to the
/// second is free, 0 to 1. One ray when nothing is in the way, else five;
/// `beside` is how far to the sides the others go, a metre or so.
pub fn behind(
    mut free: impl FnMut([f32; 3], [f32; 3]) -> f32,
    ear: [f32; 3],
    from: [f32; 3],
    beside: f32,
) -> f32 {
    if free(ear, from) >= 1.0 {
        return 0.0;
    }
    let way = less(from, ear);
    let flat = sqrt(way[0] * way[0] + way[2] * way[2]).max(1e-6);
    let side = [-way[2] / flat * beside, 0.0, way[0] / flat * beside];
    let blocked = [
        side,
        [-side[0], 0.0, -side[2]],
        [0.0, beside, 0.0],
        [0.0, -beside, 0.0],
    ]
    .iter()
    .filter(|d| {
        let past = [from[0] + d[0], from[1] + d[1], from[2] + d[2]];
        free(ear, past) < 1.0
    })
    .count();
    0.4 + 0.15 * blocked as f32
}

/// The directions a [`Room`] is felt in: all around, level and up.
const FEELERS: usize = 16;
/// How far a feeler reaches: past it is the open.
const REACH: f32 = 40.0;

/// How the place around the listener echoes, felt with a few rays a frame
/// in the page's own world.
#[derive(Clone, Debug)]
pub struct Room {
    /// How far it is to the wall each way; [`REACH`] is none.
    far: [f32; FEELERS],
    next: usize,
}

impl Default for Room {
    fn default() -> Room {
        Room {
            far: [REACH; FEELERS],
            next: 0,
        }
    }
}

impl Room {
    /// The next `rays` of its sixteen ways, from `ear`; `free` is as for
    /// [`behind`]. Two a frame are enough for one who walks.
    pub fn feel(
        &mut self,
        mut free: impl FnMut([f32; 3], [f32; 3]) -> f32,
        ear: [f32; 3],
        rays: usize,
    ) {
        for _ in 0..rays.min(FEELERS) {
            // Points even over the upper half of a sphere, a golden angle
            // apart, taken so that two in a row are far from each other.
            // Nobody asks downwards: there is a ground everywhere.
            let k = self.next * 5 % FEELERS;
            self.next = (self.next + 1) % FEELERS;
            let y = 1.0 - (k as f32 + 0.5) / FEELERS as f32;
            let flat = sqrt(1.0 - y * y) * REACH;
            let (sin, cos) = sin_cos(k as f32 * 2.399_963);
            let to = [ear[0] + cos * flat, ear[1] + y * REACH, ear[2] + sin * flat];
            self.far[k] = free(ear, to).clamp(0.0, 1.0) * REACH;
        }
    }

    /// How closed it is, 0 in the open to 1, and the mean way to a wall.
    fn walls(&self) -> (f32, f32) {
        let hit = self.far.iter().filter(|d| **d < REACH);
        let (n, sum) = hit.fold((0.0, 0.0), |(n, sum), d| (n + 1.0, sum + d));
        (n / FEELERS as f32, if n > 0.0 { sum / n } else { REACH })
    }

    /// The echo of it: Sabine's rule for a ball as large, whose walls take
    /// a quarter of the sound and whose openings take all.
    pub fn echo(&self) -> Echo {
        let (closed, far) = self.walls();
        if closed == 0.0 {
            return Echo::default();
        }
        let taken = 1.0 - 0.75 * closed;
        Echo {
            decay_ms: (161.0 * far / 3.0 / taken).clamp(100.0, 6_000.0),
            damp: 0.4,
        }
    }

    /// How much of a voice goes to it, for [`Voice::echo`]: most in a
    /// small closed room, nothing in the open.
    pub fn amount(&self) -> f32 {
        let (closed, far) = self.walls();
        0.5 * closed * closed / (1.0 + far / 12.0)
    }
}
