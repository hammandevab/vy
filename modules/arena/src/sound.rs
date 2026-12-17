//! What the game sounds like, but its music.
//!
//! The sounds are recorded: made by `res/make_sounds.py` and kept in the
//! page itself (`res/ljud.vyl`, QOA), as the music is (`music.rs`). The
//! client has no decoder for any sound format and plays only what a page
//! hands it (ABI 1.3), so the page decodes them, a little in each calm
//! frame ([`Bank::work`]), and hands each to the client once.
//!
//! Each sound has a few takes ([`Bank::pick`] plays them in turn, never
//! the same twice in a row), so that a salvo or a run is not one sound
//! over and over. A step sounds of what the foot comes down on
//! ([`ground`]), and a shot that ends in something of what it ends in. A
//! shot from far off is its own sound ([`cue::FAR`]): the high of it is
//! lost on the way and the village answers more. The hands' work on a
//! weapon is a row of sounds the page plays in turn while it lasts
//! ([`reload_plan`], [`cycle_plan`]).
//!
//! The page plays them where things happen ([`Ear`]): louder the nearer,
//! and more to the left or the right the further off to that side.

use alloc::vec::Vec;
use arena_rules::maps::look;
use arena_rules::weapons;
use vy_sdk::qoa::Qoa;
use vy_sdk::snd::{self, SoundId};
use vy_sdk::VyError;

/// The sounds, by number, as `res/make_sounds.py` lists them.
pub mod cue {
    use arena_rules::weapons::WEAPONS;

    /// A shot of each weapon of the rules, by the weapon's number: the
    /// knife's is its swish.
    pub const SHOT: usize = 0;
    /// A shot heard from far off, by [`super::far_of`]: a light weapon's,
    /// a rifle's, a heavy one's.
    pub const FAR: usize = SHOT + WEAPONS.len();
    /// The village's answer to a salvo, heard once when it has ended, by
    /// the same three weights ([`super::far_of`]): a shot itself is its
    /// blast and the room close about it, without the long echo (Arena 14).
    pub const TAIL: usize = FAR + 3;
    /// A foot coming down, both feet coming down after a jump, and a shot
    /// that ends in something: each by what it meets ([`super::ground`]).
    pub const STEP: usize = TAIL + 3;
    pub const LAND: usize = STEP + super::ground::COUNT;
    pub const IMPACT: usize = LAND + super::ground::COUNT;
    pub const JUMP: usize = IMPACT + super::ground::COUNT;
    /// A bullet going past near the player's ear.
    pub const WHIZ: usize = JUMP + 1;
    /// The hands' work on a weapon: a rifle's magazine out and in and its
    /// bolt drawn; a pistol's magazine out and in and its slide let go; a
    /// shell into a shotgun and its pump; a rifle's bolt opened and
    /// closed; a revolver's cylinder out and in; the lid of the machine
    /// gun and its belt; a weapon taken in hand; the trigger of an empty
    /// one.
    pub const MAG_OUT: usize = WHIZ + 1;
    pub const MAG_IN: usize = MAG_OUT + 1;
    pub const BOLT: usize = MAG_OUT + 2;
    pub const PISTOL_OUT: usize = MAG_OUT + 3;
    pub const PISTOL_IN: usize = MAG_OUT + 4;
    pub const SLIDE: usize = MAG_OUT + 5;
    pub const SHELL: usize = MAG_OUT + 6;
    pub const PUMP: usize = MAG_OUT + 7;
    pub const BOLT_OPEN: usize = MAG_OUT + 8;
    pub const BOLT_CLOSE: usize = MAG_OUT + 9;
    pub const CYL_OPEN: usize = MAG_OUT + 10;
    pub const CYL_CLOSE: usize = MAG_OUT + 11;
    pub const LID: usize = MAG_OUT + 12;
    pub const BELT: usize = MAG_OUT + 13;
    pub const DRAW: usize = MAG_OUT + 14;
    pub const DRY: usize = MAG_OUT + 15;
    /// The player's shot hit someone, and hit a head.
    pub const HIT: usize = MAG_OUT + 16;
    pub const HEAD: usize = HIT + 1;
    /// The player was hit.
    pub const HURT: usize = HIT + 2;
    pub const BUY: usize = HIT + 3;
    /// A round begins; it was won; it was lost.
    pub const ROUND: usize = HIT + 4;
    pub const WON: usize = HIT + 5;
    pub const LOST: usize = HIT + 6;
    /// Someone was put out.
    pub const OUT: usize = HIT + 7;
    /// A grenade is thrown; one bursts, one blinds, one begins to smoke.
    pub const THROW: usize = HIT + 8;
    pub const BOOM: usize = HIT + 9;
    pub const POP: usize = HIT + 10;
    pub const HISS: usize = HIT + 11;
    /// A zone is being taken: a tick for those who take it, and a call
    /// for those who are to stop them.
    pub const TICK: usize = HIT + 12;
    pub const ALARM: usize = HIT + 13;
    /// The ringing in the ears of one who was blinded.
    pub const RING: usize = HIT + 14;
    /// A weapon is taken up from the ground; one is dropped.
    pub const PICK: usize = HIT + 15;
    pub const DROP: usize = HIT + 16;
    /// Napalm catching, and a fire burning: two seconds of it, faded in
    /// and out, played again and again while it burns (Arena 14).
    pub const IGNITE: usize = HIT + 17;
    pub const BURN: usize = HIT + 18;
    /// The knife meeting a wall or the floor, by what it is
    /// ([`super::ground`]), and meeting a body (Arena 19): the swish is
    /// the knife's [`SHOT`].
    pub const BLADE: usize = HIT + 19;
    pub const FLESH: usize = BLADE + super::ground::COUNT;
    /// A slide along the ground, by what it is ([`super::ground`]); the
    /// player's own breath running out; and the hands and feet on an
    /// edge a jump climbs (Arena 20).
    pub const SKID: usize = FLESH + 1;
    pub const BREATH: usize = SKID + super::ground::COUNT;
    pub const CLIMB: usize = BREATH + 1;
    /// A bike rolling, once a half turn of its cranks; and its tyres
    /// squealing when it goes sideways (Arena 21).
    pub const RIDE: usize = CLIMB + 1;
    pub const SCREECH: usize = RIDE + 1;
    /// Wood that breaks (a door, a barricade), plaster that comes down,
    /// and nails driven into a barricade as it is built (Arena 22).
    pub const SPLINTER: usize = SCREECH + 1;
    pub const CRUMBLE: usize = SPLINTER + 1;
    pub const HAMMER: usize = CRUMBLE + 1;
    /// The factions' abilities (Arena 23): a shadow drawn about one, a
    /// war cry, a fireball let go and a scan.
    pub const SHADOW: usize = HAMMER + 1;
    pub const CRY: usize = SHADOW + 1;
    pub const WHOOSH: usize = CRY + 1;
    pub const SCAN: usize = WHOOSH + 1;
    /// The ears ringing after a blast near by or a hard fight (the
    /// owner, 14 December).
    pub const DEAF: usize = SCAN + 1;
    pub const COUNT: usize = DEAF + 1;
}

/// What a foot comes down on, or a shot ends in.
pub mod ground {
    pub const GRASS: usize = 0;
    pub const SAND: usize = 1;
    /// Stone, brick, concrete, asphalt.
    pub const HARD: usize = 2;
    pub const WOOD: usize = 3;
    pub const METAL: usize = 4;
    pub const COUNT: usize = 5;
}

/// What a solid of `look` is to a foot or a shot; `None` for the floor of
/// a map of `theme`, which is what the theme lays on it (`three.rs`):
/// asphalt and cobbles, sand, and the grass of the village and the
/// works. (A house of Byn has a floor of boards of its own, Arena 13; a
/// roof over the floor makes it no other, granskning 0074, fynd 2.)
pub fn ground_of(solid: Option<u8>, theme: u8) -> usize {
    let Some(l) = solid else {
        return match theme {
            // (And the mountain's snow, which crunches, Arena 30, and
            // Lavinen's, Arena 33.)
            2 | 5 | 10 | 13 => ground::SAND,
            // (The jungle's earth and fallen leaves, Arena 29; the sea a
            // hand deep, soft as they are until it has a sound of its own,
            // Arena 31.)
            6 | 7 | 9 | 11 => ground::GRASS,
            _ => ground::HARD,
        };
    };
    match l {
        // The doors and barricades that break are of boards too (granskning
        // 0095, fynd 6).
        look::CRATE
        | look::WOOD
        | look::FLOOR
        | look::DOOR
        | look::BARRICADE
        | look::RACK
        | look::FALU => ground::WOOD,
        look::CONTAINER_BLUE
        | look::CONTAINER_RED
        | look::CONTAINER_GREEN
        | look::METAL
        | look::WELDED..=look::LAMP => ground::METAL,
        // (The jungle's water a hand deep is soft underfoot too: it has
        // no sound of its own yet, Arena 29.)
        look::LEAVES | look::HAY | look::JUNGLE | look::WATER | look::FIRS | look::PINES => {
            ground::GRASS
        }
        look::SNOW => ground::SAND,
        look::CABLE | look::GONDOLA => ground::METAL,
        _ => ground::HARD,
    }
}

/// Which of the shots heard from far off is weapon `id`'s: a light
/// weapon's (the pistols and the submachine gun), a heavy one's (the
/// shotgun and the rifles with a scope), or a rifle's.
pub fn far_of(id: u8) -> usize {
    match id {
        // (The launcher's dull thump too: no crack far off, granskning
        // 0086, fynd 6.)
        weapons::PISTOL
        | weapons::HEAVY_PISTOL
        | weapons::SMG
        | weapons::REVOLVER
        | weapons::LAUNCHER
        | weapons::STAFF => 0,
        weapons::SHOTGUN | weapons::SNIPER | weapons::HUNTER | weapons::RAIL => 2,
        _ => 1,
    }
}

/// A shot further off than this, in metres, is heard as one from far
/// off.
pub const FAR_M: f32 = 32.0;

/// The hands' work on weapon `id` as it is reloaded: each sound and when
/// it is heard, in thousandths of the reload's time. The last is heard
/// well before the reload ends, so that one that ends a little early in
/// the room's answers has had it.
pub fn reload_plan(id: u8) -> &'static [(u16, usize)] {
    use cue::*;
    match id {
        weapons::PISTOL | weapons::HEAVY_PISTOL | weapons::SILENCED => {
            &[(110, PISTOL_OUT), (540, PISTOL_IN), (840, SLIDE)]
        }
        weapons::REVOLVER => &[(90, CYL_OPEN), (430, SHELL), (820, CYL_CLOSE)],
        // The launcher's drum: opened, four rounds in, closed.
        weapons::LAUNCHER => &[
            (90, CYL_OPEN),
            (300, SHELL),
            (450, SHELL),
            (600, SHELL),
            (750, SHELL),
            (880, CYL_CLOSE),
        ],
        weapons::SHOTGUN => &[
            (130, SHELL),
            (290, SHELL),
            (450, SHELL),
            (610, SHELL),
            (830, PUMP),
        ],
        // The staff's chamber opened, its crystal in, closed (granskning
        // 0102, fynd 8: it had the rifle's magazine).
        weapons::STAFF => &[(120, CYL_OPEN), (480, SHELL), (840, CYL_CLOSE)],
        weapons::SNIPER | weapons::HUNTER | weapons::RAIL => &[
            (90, BOLT_OPEN),
            (300, MAG_OUT),
            (580, MAG_IN),
            (830, BOLT_CLOSE),
        ],
        weapons::LMG => &[
            (80, LID),
            (240, MAG_OUT),
            (480, MAG_IN),
            (610, BELT),
            (760, LID),
            (880, BOLT),
        ],
        weapons::KNIFE | weapons::AXE => &[],
        _ => &[(110, MAG_OUT), (540, MAG_IN), (840, BOLT)],
    }
}

/// The hands' work on weapon `id` after each shot, in ms after it: the
/// pump of the shotgun, the bolt of the rifles that have one.
pub fn cycle_plan(id: u8) -> &'static [(u16, usize)] {
    match id {
        weapons::SHOTGUN => &[(380, cue::PUMP)],
        weapons::SNIPER => &[(480, cue::BOLT_OPEN), (860, cue::BOLT_CLOSE)],
        weapons::HUNTER => &[(420, cue::BOLT_OPEN), (760, cue::BOLT_CLOSE)],
        _ => &[],
    }
}

/// How loud a sound is at its source, in thousandths, and how far it
/// reaches, in metres: that far off it is a quarter as loud.
pub fn reach(k: usize) -> (f32, f32) {
    use cue::*;
    match k {
        0 => (500.0, 4.0),
        // The axe as the knife, the silenced pistol near (Arena 25).
        k if k == SHOT + weapons::AXE as usize => (500.0, 4.0),
        k if k == SHOT + weapons::SILENCED as usize => (600.0, 6.0),
        1..FAR => (1_000.0, 20.0),
        FAR..TAIL => (350.0, 60.0),
        TAIL..STEP => (450.0, 60.0),
        STEP..LAND => (420.0, 5.0),
        LAND..IMPACT => (600.0, 6.0),
        IMPACT..JUMP => (600.0, 7.0),
        JUMP => (300.0, 5.0),
        WHIZ => (750.0, 3.0),
        MAG_OUT..HIT => (520.0, 5.0),
        PICK => (500.0, 5.0),
        DROP => (500.0, 6.0),
        OUT => (700.0, 10.0),
        THROW => (450.0, 5.0),
        BOOM => (1_000.0, 30.0),
        POP => (1_000.0, 22.0),
        HISS => (600.0, 10.0),
        IGNITE => (1_000.0, 25.0),
        BURN => (650.0, 10.0),
        BLADE..FLESH => (650.0, 6.0),
        FLESH => (700.0, 7.0),
        SKID..BREATH => (650.0, 7.0),
        BREATH => (500.0, 1.0),
        CLIMB => (550.0, 6.0),
        RIDE => (380.0, 5.0),
        SCREECH => (550.0, 14.0),
        SPLINTER => (950.0, 22.0),
        CRUMBLE => (900.0, 18.0),
        HAMMER => (700.0, 10.0),
        SHADOW => (400.0, 3.0),
        CRY => (900.0, 18.0),
        WHOOSH => (700.0, 10.0),
        SCAN => (500.0, 4.0),
        DEAF => (500.0, 1.0),
        _ => (700.0, 1.0),
    }
}

/// Whether sound `k` tells the player something rather than being a
/// thing in the world: it is played at its own pitch, never a little
/// higher or lower.
pub fn is_signal(k: usize) -> bool {
    use cue::*;
    matches!(
        k,
        HIT | HEAD | BUY | ROUND | WON | LOST | TICK | ALARM | RING
    )
}

/// Where the player hears from: the eye, and which way it faces.
#[derive(Clone, Copy, Debug)]
pub struct Ear {
    pub at: [f32; 3],
    /// Radians, turned right from +z.
    pub yaw: f32,
}

impl Ear {
    /// How far `p` is from the ear, in metres.
    pub fn far(&self, p: [f32; 3]) -> f32 {
        let d = [p[0] - self.at[0], p[1] - self.at[1], p[2] - self.at[2]];
        libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2])
    }

    /// How sound `k` from `from` is heard: the strength left and right,
    /// in thousandths, or `None` when it is too faint to play. A sound
    /// without a place (`None`) is heard as it is, in the middle.
    pub fn hear(&self, k: usize, from: Option<[f32; 3]>, gain: f32) -> Option<(i32, i32)> {
        let (loud, reach) = reach(k);
        let Some(p) = from else {
            let g = (loud * gain).clamp(0.0, 1_000.0) as i32;
            return Some((g, g));
        };
        let d = [p[0] - self.at[0], p[1] - self.at[1], p[2] - self.at[2]];
        let far = libm::sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
        let near = reach / (reach + far);
        let g = loud * gain * near * near;
        if g < 25.0 {
            return None;
        }
        // To the right of the way the ear faces: 1, to the left: −1.
        let flat = libm::sqrtf(d[0] * d[0] + d[2] * d[2]);
        let side = if flat < 0.3 {
            0.0
        } else {
            (d[0] * libm::cosf(self.yaw) - d[2] * libm::sinf(self.yaw)) / flat
        };
        let left = g * (1.0 - 0.75 * side.max(0.0));
        let right = g * (1.0 + 0.75 * side.min(0.0));
        Some((
            left.clamp(0.0, 1_000.0) as i32,
            right.clamp(0.0, 1_000.0) as i32,
        ))
    }
}

/// The sounds as the page was built with them.
static PACK: &[u8] = include_bytes!("../res/ljud.vyl");

/// How much is decoded in one call to [`Bank::work`], in frames of QOA
/// (5 120 samples each, 0.64 ms of a frame's 8 by Vy's measure): in the
/// menu, where little else is done, and in a room, where a frame draws a
/// world.
pub const MENU_PACE: usize = 4;
pub const ROOM_PACE: usize = 2;

/// The longest a take may be, in samples: three seconds.
const TAKE_MAX: u32 = 144_000;

/// One take of a sound.
struct Take {
    data: &'static [u8],
    /// How long it sounds, in ms at its own pitch.
    len: i64,
    /// The sum of its samples, as the one who made it decoded them: the
    /// tests hold the page's decoder against it.
    #[cfg(test)]
    sum: u32,
    id: Option<SoundId>,
    /// Not a sound: it is not tried again.
    broken: bool,
}

/// What a file of sounds holds: each sound's first take, and the takes
/// of all sounds in a row. `None` for a file that is not whole or not of
/// these sounds.
fn takes_of(pack: &'static [u8]) -> Option<(Vec<usize>, Vec<Take>)> {
    let u32_at = |at: usize| -> Option<u32> {
        let b = pack.get(at..at + 4)?;
        Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if pack.get(..4)? != b"VYL1" || usize::from(*pack.get(4)?) != cue::COUNT {
        return None;
    }
    let mut at = 5;
    let mut first = Vec::with_capacity(cue::COUNT + 1);
    first.push(0);
    let mut table = Vec::new();
    for _ in 0..cue::COUNT {
        let n = usize::from(*pack.get(at)?);
        at += 1;
        if n == 0 {
            return None;
        }
        for _ in 0..n {
            table.push((u32_at(at)?, u32_at(at + 4)?));
            at += 8;
        }
        first.push(table.len());
    }
    let mut takes = Vec::with_capacity(table.len());
    for (size, _sum) in table {
        let data = pack.get(at..at.checked_add(size as usize)?)?;
        at += size as usize;
        let q = Qoa::open(data)?;
        if q.samples() == 0 || q.samples() > TAKE_MAX || !(8_000..=48_000).contains(&q.rate()) {
            return None;
        }
        takes.push(Take {
            data,
            len: i64::from(q.samples()) * 1000 / i64::from(q.rate()),
            #[cfg(test)]
            sum: _sum,
            id: None,
            broken: false,
        });
    }
    (at == pack.len()).then_some((first, takes))
}

/// The sounds, as the page makes them and hands them to the client.
pub struct Bank {
    first: Vec<usize>,
    takes: Vec<Take>,
    /// The take being decoded, and what there is of it.
    making: Option<(usize, Qoa<'static>, Vec<i16>)>,
    /// The take of each sound played last.
    last: Vec<u8>,
    /// Calls to [`Bank::work`] still to pass before the decoded take the
    /// client had no room for is offered it again.
    offer_in: u32,
}

/// A decoded take the client had no room for is offered again after this
/// many calls to [`Bank::work`].
const OFFER_AGAIN: u32 = 120;

impl Bank {
    pub fn new() -> Bank {
        Bank::from(PACK)
    }

    /// A page with the sounds in `pack`: none at all if the file is not
    /// whole.
    fn from(pack: &'static [u8]) -> Bank {
        let (first, takes) = takes_of(pack).unwrap_or((alloc::vec![0; cue::COUNT + 1], Vec::new()));
        Bank {
            first,
            takes,
            making: None,
            last: alloc::vec![u8::MAX; cue::COUNT],
            offer_in: 0,
        }
    }

    /// Whether every take that can be a sound is with the client.
    pub fn done(&self) -> bool {
        self.making.is_none() && self.takes.iter().all(|t| t.id.is_some() || t.broken)
    }

    /// A little of the making: `pace` frames of QOA decoded, and each
    /// take that is whole handed to the client. False when there was
    /// nothing to do.
    pub fn work(&mut self, pace: usize) -> bool {
        if self.offer_in > 0 {
            self.offer_in -= 1;
            return false;
        }
        let mut left = pace.max(1);
        let mut did = false;
        while left > 0 {
            let (k, mut q, mut pcm) = match self.making.take() {
                Some(m) => m,
                None => {
                    let Some(k) = self.takes.iter().position(|t| t.id.is_none() && !t.broken)
                    else {
                        return did;
                    };
                    let Some(q) = Qoa::open(self.takes[k].data) else {
                        self.takes[k].broken = true;
                        did = true;
                        continue;
                    };
                    let pcm = Vec::with_capacity(q.samples() as usize);
                    (k, q, pcm)
                }
            };
            did = true;
            while left > 0 && q.left() > 0 {
                left -= 1;
                if !q.frame(&mut pcm) {
                    break;
                }
            }
            if q.left() > 0 {
                self.making = Some((k, q, pcm));
                return true;
            }
            if pcm.len() < q.samples() as usize {
                // A file that ended before it said it would is no sound.
                self.takes[k].broken = true;
                continue;
            }
            match snd::sample(&pcm, q.rate()) {
                Ok(id) => self.takes[k].id = Some(id),
                // No room with the client just now: kept, and offered
                // again in a while.
                Err(VyError::Quota) => {
                    self.making = Some((k, q, pcm));
                    self.offer_in = OFFER_AGAIN;
                    return true;
                }
                Err(_) => self.takes[k].broken = true,
            }
        }
        did
    }

    /// A take of sound `k` to play, and how long it sounds in ms at its
    /// own pitch: the takes in turn from one `salt` picks, never the one
    /// played last. `None` when none is made yet.
    pub fn pick(&mut self, k: usize, salt: u32) -> Option<(SoundId, i64)> {
        let r = *self.first.get(k)?..*self.first.get(k + 1)?;
        let n = r.len();
        if n == 0 {
            return None;
        }
        let mut i = salt as usize % n;
        if n > 1 && i == usize::from(self.last[k]) {
            i = (i + 1) % n;
        }
        // The first take that is made, from that one on.
        let i = (0..n)
            .map(|j| (i + j) % n)
            .find(|&j| self.takes[r.start + j].id.is_some())?;
        self.last[k] = i as u8;
        let t = &self.takes[r.start + i];
        Some((t.id?, t.len))
    }
}

#[cfg(test)]
impl Bank {
    /// Every take of sound `k`, decoded as the page decodes it.
    pub fn decoded(k: usize) -> Vec<Vec<i16>> {
        let (first, takes) = takes_of(PACK).expect("the sounds as the page was built with them");
        takes[first[k]..first[k + 1]]
            .iter()
            .map(|t| vy_sdk::qoa::decode(t.data).expect("a take").0)
            .collect()
    }

    /// The sound a take the client knows by `id` is of.
    pub fn kind_of(&self, id: u32) -> Option<usize> {
        let t = self
            .takes
            .iter()
            .position(|t| t.id.map(|s| s.0) == Some(id))?;
        (0..cue::COUNT).find(|&k| (self.first[k]..self.first[k + 1]).contains(&t))
    }

    /// How many takes there are in all.
    pub fn takes(&self) -> usize {
        self.takes.len()
    }

    /// The rate every take is kept at.
    pub fn rate() -> u32 {
        let (_, takes) = takes_of(PACK).unwrap();
        Qoa::open(takes[0].data).unwrap().rate()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FNV-1a over the samples, low byte first, as `res/make_sounds.py`
    /// sums them.
    fn sum_of(pcm: &[i16]) -> u32 {
        pcm.iter()
            .flat_map(|s| s.to_le_bytes())
            .fold(0x811C_9DC5u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            })
    }

    /// Every sound is in the file, in the page's order, with a take or
    /// more; each take is decoded by the page as its maker decoded it, has
    /// a length worth hearing, begins in silence and ends near it so that
    /// it does not click, and uses its range without sticking to its
    /// limits.
    #[test]
    fn every_sound_is_in_the_file_and_fits() {
        let (first, takes) = takes_of(PACK).expect("the sounds as the page was built with them");
        assert_eq!(first.len(), cue::COUNT + 1);
        for k in 0..cue::COUNT {
            let r = first[k]..first[k + 1];
            assert!(!r.is_empty(), "sound {k} has a take");
            for t in &takes[r] {
                let (pcm, rate) = vy_sdk::qoa::decode(t.data).unwrap();
                assert_eq!(rate, 48_000);
                assert_eq!(sum_of(&pcm), t.sum, "sound {k}: decoded as its maker did");
                assert!(pcm.len() >= 48_000 / 25, "sound {k}: {} samples", pcm.len());
                let peak = pcm.iter().map(|v| i32::from(*v).abs()).max().unwrap();
                assert!((9_000..=32_768).contains(&peak), "sound {k}: peak {peak}");
                // (Silence in QOA is a sample or two either way.)
                assert!(
                    pcm[..20].iter().all(|v| v.abs() <= 4),
                    "sound {k} begins in silence: {:?}",
                    &pcm[..20]
                );
                let last = i32::from(*pcm.last().unwrap()).abs();
                assert!(last < 600, "sound {k}: ends at {last}");
                let crossings = pcm.windows(2).filter(|w| (w[0] < 0) != (w[1] < 0)).count();
                assert!(crossings > 20, "sound {k}: {crossings} crossings");
            }
        }
        // A heavier weapon's salvo rings longer: the village's answer to
        // it, which is a sound of its own since Arena 14 (a shot is its
        // blast and the room close about it).
        let len = |k: usize| Bank::decoded(k)[0].len();
        let tail = |id: u8| len(cue::TAIL + far_of(id));
        assert!(tail(weapons::SNIPER) > tail(weapons::RIFLE));
        assert!(tail(weapons::RIFLE) > tail(weapons::SMG));
        // A shot alone is short: under 0.6 s, so that a salvo is not
        // shots over each other's echo.
        for k in 1..weapons::WEAPONS.len() {
            assert!(
                len(cue::SHOT + k) < 48_000 * 6 / 10,
                "shot {k}: {}",
                len(cue::SHOT + k)
            );
        }
        // Steps and shots heard often have several takes.
        assert!(first[cue::STEP + 1] - first[cue::STEP] >= 4);
        assert!(first[cue::SHOT + 4] - first[cue::SHOT + 3] >= 3);
    }

    /// The bank makes every take within a few hundred calls, a little at
    /// a time, and plays the takes of a sound in turn, never the same
    /// twice in a row.
    #[test]
    fn the_bank_makes_its_takes_and_plays_them_in_turn() {
        let mut b = Bank::new();
        assert!(b.pick(cue::STEP, 0).is_none(), "nothing is made yet");
        let mut calls = 0;
        while b.work(MENU_PACE) {
            calls += 1;
            assert!(calls < 1_000);
        }
        assert!(b.done());
        assert!(calls > 50, "a little at a time: {calls}");
        let mut last = None;
        let mut seen = alloc::collections::BTreeSet::new();
        for salt in [0u32, 0, 0, 7, 7, 3, 1, 1, 9, 4] {
            let (id, ms) = b.pick(cue::STEP + ground::WOOD, salt).unwrap();
            assert!(ms > 100 && ms < 600, "{ms}");
            assert_ne!(Some(id), last, "the same take twice in a row");
            last = Some(id);
            seen.insert(id.0);
        }
        assert!(seen.len() >= 3, "{seen:?}");
    }

    /// A file that is cut short, or of other sounds, gives no sounds at
    /// all, and the game goes on without them.
    #[test]
    fn a_broken_file_is_no_sounds() {
        let cut: &'static [u8] = Vec::leak(PACK[..PACK.len() - 1].to_vec());
        assert!(takes_of(cut).is_none());
        let mut other = PACK.to_vec();
        other[4] = 3;
        assert!(takes_of(Vec::leak(other)).is_none());
        let mut b = Bank::from(cut);
        assert!(!b.work(MENU_PACE));
        assert!(b.pick(cue::SHOT + 1, 0).is_none());
    }

    /// A step sounds of what the foot is on: the village's grass, the
    /// boards of a house, a container's roof; the floor of a map is what
    /// its theme lays on it, under a roof as well.
    #[test]
    fn a_foot_comes_down_on_what_is_under_it() {
        assert_eq!(ground_of(None, 6), ground::GRASS);
        assert_eq!(ground_of(None, 7), ground::GRASS);
        assert_eq!(ground_of(None, 2), ground::SAND);
        assert_eq!(ground_of(None, 0), ground::HARD);
        assert_eq!(ground_of(Some(look::FLOOR), 6), ground::WOOD);
        assert_eq!(ground_of(Some(look::CONTAINER_RED), 0), ground::METAL);
        assert_eq!(ground_of(Some(look::ROOF), 6), ground::HARD);
        assert_eq!(ground_of(Some(look::HAY), 6), ground::GRASS);
    }

    /// Each weapon with a magazine has a reload heard from its beginning
    /// to well before its end, in order; the knife has none.
    #[test]
    fn every_reload_is_heard_in_order() {
        for (id, w) in weapons::WEAPONS.iter().enumerate() {
            let plan = reload_plan(id as u8);
            if w.magazine == 0 {
                assert!(plan.is_empty());
                continue;
            }
            assert!(plan.len() >= 3, "{}", w.name);
            assert!(plan.windows(2).all(|p| p[0].0 < p[1].0), "{}", w.name);
            assert!(plan.iter().all(|p| (50..=900).contains(&p.0)), "{}", w.name);
            // Each after-shot sound comes before the weapon may fire again.
            for (ms, _) in cycle_plan(id as u8) {
                assert!(u32::from(*ms) + 150 < u32::from(w.interval), "{}", w.name);
            }
        }
    }

    /// A sound is louder the nearer it is, to the side it is on, and not
    /// played at all from far away; one without a place is in the middle.
    #[test]
    fn a_sound_is_heard_from_where_it_is() {
        let ear = Ear {
            at: [0.0, 1.6, 0.0],
            yaw: 0.0,
        };
        let near = ear.hear(1, Some([0.0, 1.6, 3.0]), 1.0).unwrap();
        let far = ear.hear(1, Some([0.0, 1.6, 30.0]), 1.0).unwrap();
        assert_eq!(near.0, near.1, "straight ahead");
        assert!(near.0 > 2 * far.0 && far.0 > 100, "{near:?} {far:?}");
        // +x is to the right of an ear that faces +z.
        let right = ear.hear(1, Some([5.0, 1.6, 0.0]), 1.0).unwrap();
        assert!(right.1 > 3 * right.0, "{right:?}");
        let left = ear.hear(1, Some([-5.0, 1.6, 0.0]), 1.0).unwrap();
        assert_eq!((left.0, left.1), (right.1, right.0));
        // Turned a quarter to the right, what was to the right is ahead.
        let turned = Ear {
            yaw: core::f32::consts::TAU / 4.0,
            ..ear
        };
        let ahead = turned.hear(1, Some([5.0, 1.6, 0.0]), 1.0).unwrap();
        assert!((ahead.0 - ahead.1).abs() <= 1, "{ahead:?}");
        // A step is not heard across the ground; a shot is, as one from
        // far off.
        assert!(ear.hear(cue::STEP, Some([0.0, 0.0, 60.0]), 1.0).is_none());
        assert!(ear
            .hear(cue::FAR + 1, Some([0.0, 0.0, 120.0]), 1.0)
            .is_some());
        assert_eq!(ear.hear(cue::HIT, None, 1.0), Some((700, 700)));
        // Never over full strength.
        let most = ear.hear(6, Some([0.0, 1.6, 0.0]), 3.0).unwrap();
        assert_eq!(most, (1_000, 1_000));
    }
}
