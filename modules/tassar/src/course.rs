//! The courses: fifteen places, what stands still in each, what moves and
//! what makes it move, who walks about there, where the two meet and
//! where they are going.
//!
//! A course runs away from the eye along z, level or upwards: what is
//! behind the dogs is then never in the way of the eye. A dog jumps 1.7
//! high and 3 far; from the other's head it reaches a ledge up to 3 up.
//! What two must do together is built from that: ledges of 2.6, gaps of
//! 6 and more with a bridge that a button holds out, floors that carry
//! only one of them.
//!
//! The places are on the ground, each its own: a garden with a stream
//! and a pond, a harbour of piers at sunset, a house whose floor belongs
//! to the cleaning robots, the roofs of a town at night, and a mountain
//! in snow. Then ten more (`more`), where someone lives: a park, a
//! beach, a farm, a fairground, a forest, a mine, a bay in winter, a
//! railway station, a factory, and the workshop of the largest robot.

use crate::math::{Aabb, V3};
use alloc::vec::Vec;

/// How many courses there are.
pub const COURSES: u8 = 15;
/// The wires a course may have: a button and what it moves share one,
/// and are painted in its colour.
pub const CHANNELS: usize = 5;

/// The two dogs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    /// The fair one with the orange scarf: W, A, S, D and Space.
    Kex,
    /// The dark one with the blue scarf: the arrows and right Ctrl.
    Lakrits,
}

impl Who {
    pub const BOTH: [Who; 2] = [Who::Kex, Who::Lakrits];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            Who::Kex => "Kex",
            Who::Lakrits => "Lakrits",
        }
    }
}

/// What a block is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skin {
    /// A lawn, earth under it.
    Grass,
    /// A lawn on a wall of stone: a terrace.
    Terrace,
    Hedge,
    Stone,
    /// Planks: a pier, a table.
    Wood,
    /// A shipping container.
    Crate,
    /// A floor of wood in a house, and its walls.
    Parquet,
    Plaster,
    /// A bookcase, and what one sits on.
    Books,
    Cloth,
    /// A kitchen counter.
    Counter,
    /// A house in a town, seen from its roof.
    Roof,
    /// Snow on rock.
    Snow,
    Sand,
    /// Bales of straw.
    Hay,
    /// Trodden earth: a farmyard, a path in a forest.
    Dirt,
    /// The rock of a mine.
    Rock,
    /// A floe.
    Ice,
    /// Gravel with rails on it.
    Track,
    /// The floor of a factory.
    Metal,
    /// A belt that runs: its top carries what stands on it.
    Belt,
    /// A floor in one dog's colour: it carries that dog and is air to
    /// the other.
    Only(Who),
}

/// Something that stands still.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub at: Aabb,
    pub skin: Skin,
}

/// What makes a mover go from its `a` to its `b`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    /// At `b` while the wire is on, and back when it is off.
    Hold(u8),
    /// To `b` once the wire has been on, and there it stays.
    Latch(u8),
    /// Back and forth for ever, resting `rest_ms` at each end.
    Loop { rest_ms: i32 },
    /// Back and forth while the wire is off; where it is, still and
    /// harmless, while the wire is on.
    Unless(u8),
}

/// What a mover is, to the eye and to a dog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Planks that slide out: over a gap, or as a step.
    Bridge,
    /// A slab that goes up and down.
    Lift,
    /// A slab that goes up so fast that what stands on it flies on.
    Thrower,
    /// Planks that carry across: a raft, a cable car.
    Ferry,
    /// A cleaning robot: a dog that touches it while it runs is back at
    /// the meeting place. Stopped, it is something to stand on.
    Robot,
    /// A barrier that comes up out of the floor, too high to climb, and
    /// not to be stood on while it is up.
    Barrier,
    /// A goods wagon on its track: it stands in the way, and rolls
    /// aside while its signal is on.
    Wagon,
}

/// Something that moves between two places.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub size: V3,
    /// Its corner with the smallest coordinates, at rest and gone out.
    pub a: V3,
    pub b: V3,
    /// Units a second towards `b`, and back towards `a`.
    pub out: f32,
    pub back: f32,
    pub drive: Drive,
    pub kind: Kind,
}

/// A button in the ground: on while a dog stands on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    /// The middle of it, at the height of the ground it lies on.
    pub at: V3,
    pub channel: u8,
}

/// How a wire reads its buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wire {
    /// On only while every one of its buttons is stood on: one dog each.
    pub all: bool,
    /// On for this long after the last button is let up.
    pub linger_ms: i32,
}

/// A line the page shows while the two are between `from` and `to` along
/// the course.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hint {
    pub from: f32,
    pub to: f32,
    pub text: &'static str,
}

/// What sends a dog that touches it back to the meeting place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Harm {
    /// Water up to the top of the zone.
    Water,
    Thorns,
    /// A stove that is on, its top at the top of the zone.
    Heat,
    /// Molten rock, its top at the top of the zone.
    Lava,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zone {
    pub at: Aabb,
    pub harm: Harm,
}

/// Who walks about in a course. A dog that touches one from the side is
/// back at the meeting place; a dog that comes down on one from above
/// has squashed it, and bounces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobKind {
    /// Goes between its `a` and its `b`, or sleeps where it is.
    Walker,
    /// Runs after the dog that comes into its yard, whose corners are
    /// its `a` and its `b`.
    Chaser,
    /// Too tall to jump onto from the ground: from the other's head.
    Tall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mob {
    pub kind: MobKind,
    /// The middle of its feet at the two ends of its walk.
    pub a: V3,
    pub b: V3,
    pub speed: f32,
    /// It wears this dog's scarf: only that dog squashes it, and the
    /// other bounces off it.
    pub only: Option<Who>,
    /// It sleeps out of sight until the boss has been hit this often.
    pub wakes: u8,
}

/// A block whose top runs: what stands on it is carried along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Belt {
    pub block: u16,
    /// Units a second along x and z.
    pub vel: [f32; 2],
    /// It stands still while this wire is on.
    pub stop: Option<u8>,
}

/// The largest robot, in its yard. It runs at the dog it finds on its
/// floor; run into a barrier it is dazed and can be stood on, and what
/// then comes down on the button on its top, from the other's head, is a
/// hit. Three hits and it is done.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boss {
    /// Where it waits: the middle of its underside.
    pub home: V3,
    /// The floor it keeps to.
    pub yard: Aabb,
    /// The barriers (movers) that stop it before its first and its
    /// second hit; each is broken by the run that ends in it.
    pub traps: [u16; 2],
    /// The wire that cuts its power before the third.
    pub cut: u8,
    /// The wire it lets go of when it is done: what holds the way out.
    pub done: u8,
}

/// Something to look at that nobody reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropKind {
    Tree,
    Pine,
    /// A cottage.
    House,
    /// A lamp on a post: its light is on.
    Lamp,
    /// A house in a town, `size` wide and as tall as it is placed.
    Tower,
    Boat,
    Lighthouse,
    /// A mountain far off.
    Peak,
    /// A window on a wall of a room, facing the middle of it.
    Window,
    /// A striped tent or a parasol, `size` wide.
    Tent,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub kind: PropKind,
    /// The middle of its foot.
    pub at: V3,
    pub size: f32,
}

/// The light of a course.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sky {
    Day,
    Evening,
    /// Lamps in a room.
    Indoor,
    Night,
    /// A bright day over snow.
    Snow,
    /// Under trees when the sun is nearly down.
    Dusk,
    /// Lamps far apart under rock.
    Cave,
}

/// What lies under everything, as far as the eye sees: a pond, the sea,
/// a street far below.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Under {
    pub y: f32,
    pub colour: [u8; 3],
    /// It glitters: it is water.
    pub gloss: f32,
}

pub struct Course {
    pub number: u8,
    pub name: &'static str,
    pub sky: Sky,
    pub under: Under,
    pub blocks: Vec<Block>,
    pub movers: Vec<Mover>,
    pub plates: Vec<Plate>,
    pub wires: [Wire; CHANNELS],
    /// The meeting places; the first is where the course starts.
    pub spots: Vec<V3>,
    pub bones: Vec<V3>,
    pub zones: Vec<Zone>,
    /// The mat in front of the kennel: the course is done when both
    /// stand on it.
    pub goal: V3,
    pub hints: Vec<Hint>,
    pub props: Vec<Prop>,
    /// Below this a dog has fallen.
    pub floor: f32,
    pub mobs: Vec<Mob>,
    /// The colours of those who walk about here: the walkers, the
    /// chasers and the tall.
    pub critter: [[u8; 3]; 3],
    pub belts: Vec<Belt>,
    pub boss: Option<Boss>,
}

/// From and to along an axis.
type Span = (f32, f32);

impl Course {
    fn new(number: u8, name: &'static str, sky: Sky, under: Under, floor: f32) -> Self {
        Course {
            number,
            name,
            sky,
            under,
            blocks: Vec::new(),
            movers: Vec::new(),
            plates: Vec::new(),
            wires: [Wire::default(); CHANNELS],
            spots: Vec::new(),
            bones: Vec::new(),
            zones: Vec::new(),
            goal: [0.0; 3],
            hints: Vec::new(),
            props: Vec::new(),
            floor,
            mobs: Vec::new(),
            critter: [[0x9A, 0x6E, 0x4C]; 3],
            belts: Vec::new(),
            boss: None,
        }
    }

    fn block(&mut self, skin: Skin, x: Span, z: Span, y: Span) {
        self.blocks.push(Block {
            at: Aabb {
                min: [x.0, y.0, z.0],
                max: [x.1, y.1, z.1],
            },
            skin,
        });
    }

    /// Ground of `skin` with its top at `top`, down to under what lies
    /// under the course.
    fn ground(&mut self, skin: Skin, x: Span, z: Span, top: f32) {
        let low = self.under.y - 1.5;
        self.block(skin, x, z, (low, top));
    }

    fn plate(&mut self, channel: u8, x: f32, z: f32, y: f32) {
        self.plates.push(Plate {
            at: [x, y, z],
            channel,
        });
    }

    /// Planks over `x` and `z` with their top just under `top`, which
    /// rest `hide` away (in what they slide out of).
    fn bridge(&mut self, drive: Drive, x: Span, z: Span, top: f32, hide: V3) {
        let b = [x.0, top - 0.39, z.0];
        self.movers.push(Mover {
            size: [x.1 - x.0, 0.35, z.1 - z.0],
            a: [b[0] + hide[0], b[1] + hide[1], b[2] + hide[2]],
            b,
            out: 5.0,
            back: 5.0,
            drive,
            kind: Kind::Bridge,
        });
    }

    /// A slab over `x` and `z` that lies on the ground at `low` and goes
    /// up until its top is at `high`.
    fn lift(&mut self, drive: Drive, x: Span, z: Span, low: f32, high: f32) {
        self.movers.push(Mover {
            size: [x.1 - x.0, 0.25, z.1 - z.0],
            a: [x.0, low, z.0],
            b: [x.0, high - 0.25, z.0],
            out: 2.6,
            back: 2.6,
            drive,
            kind: Kind::Lift,
        });
    }

    /// A slab on the ground at `low` that goes up `rise` so fast that a
    /// dog on it flies about 2.6 higher still.
    fn thrower(&mut self, channel: u8, x: Span, z: Span, low: f32, rise: f32) {
        self.movers.push(Mover {
            size: [x.1 - x.0, 0.25, z.1 - z.0],
            a: [x.0, low, z.0],
            b: [x.0, low + rise, z.0],
            out: 13.0,
            back: 2.0,
            drive: Drive::Hold(channel),
            kind: Kind::Thrower,
        });
    }

    /// Planks three by three that go along z from `from` to `to`, their
    /// top just under `top`, and come `back` at that speed.
    fn ferry(&mut self, drive: Drive, from: f32, to: f32, top: f32, back: f32) {
        self.movers.push(Mover {
            size: [3.0, 0.35, 3.0],
            a: [-1.5, top - 0.39, from],
            b: [-1.5, top - 0.39, to],
            out: 2.6,
            back,
            drive,
            kind: Kind::Ferry,
        });
    }

    /// A cleaning robot that goes between `a` and `b` (the middle of its
    /// underside).
    fn robot(&mut self, drive: Drive, a: V3, b: V3, speed: f32) {
        let corner = |p: V3| [p[0] - 0.7, p[1], p[2] - 0.7];
        self.movers.push(Mover {
            size: [1.4, 0.5, 1.4],
            a: corner(a),
            b: corner(b),
            out: speed,
            back: speed,
            drive,
            kind: Kind::Robot,
        });
    }

    /// A barrier `high` over `x` and `z`, down in the floor at `floor`
    /// until its wire is on. Its number among the movers.
    fn barrier(&mut self, channel: u8, x: Span, z: Span, floor: f32, high: f32) -> u16 {
        self.movers.push(Mover {
            size: [x.1 - x.0, high, z.1 - z.0],
            a: [x.0, floor - high - 0.03, z.0],
            b: [x.0, floor, z.0],
            // Slower than what throws (`world::THROW_MIN`).
            out: 5.0,
            back: 5.0,
            drive: Drive::Hold(channel),
            kind: Kind::Barrier,
        });
        (self.movers.len() - 1) as u16
    }

    /// A wagon over `x` and `z` standing on a track at `top`, which rolls
    /// `aside` along x while the wire is on, and back slower.
    fn wagon(&mut self, channel: u8, x: Span, z: Span, top: f32, aside: f32) {
        self.movers.push(Mover {
            size: [x.1 - x.0, 2.4, z.1 - z.0],
            a: [x.0, top, z.0],
            b: [x.0 + aside, top, z.0],
            out: 5.0,
            back: 3.0,
            drive: Drive::Hold(channel),
            kind: Kind::Wagon,
        });
    }

    /// One who walks between (`from`, `z0`) and (`to`, `z1`) on ground at
    /// `y`; with no speed it sleeps at the first.
    fn mob(&mut self, kind: MobKind, a: (f32, f32), b: (f32, f32), y: f32, speed: f32) {
        self.mobs.push(Mob {
            kind,
            a: [a.0, y, a.1],
            b: [b.0, y, b.1],
            speed,
            only: None,
            wakes: 0,
        });
    }

    /// The last one put in wears `who`'s scarf.
    fn scarf(&mut self, who: Who) {
        if let Some(m) = self.mobs.last_mut() {
            m.only = Some(who);
        }
    }

    /// The last one put in sleeps until the boss has been hit `hits`
    /// times.
    fn wakes(&mut self, hits: u8) {
        if let Some(m) = self.mobs.last_mut() {
            m.wakes = hits;
        }
    }

    /// The last block put in is a belt that runs at `vel`, and stands
    /// while the wire `stop` is on.
    fn belt(&mut self, vel: [f32; 2], stop: Option<u8>) {
        self.belts.push(Belt {
            block: (self.blocks.len() - 1) as u16,
            vel,
            stop,
        });
    }

    fn spot(&mut self, x: f32, z: f32, y: f32) {
        self.spots.push([x, y, z]);
    }

    fn bone(&mut self, x: f32, z: f32, ground: f32) {
        self.bones.push([x, ground + 0.9, z]);
    }

    fn zone(&mut self, harm: Harm, x: Span, z: Span, y: Span) {
        self.zones.push(Zone {
            at: Aabb {
                min: [x.0, y.0, z.0],
                max: [x.1, y.1, z.1],
            },
            harm,
        });
    }

    fn hint(&mut self, from: f32, to: f32, text: &'static str) {
        self.hints.push(Hint { from, to, text });
    }

    fn prop(&mut self, kind: PropKind, x: f32, y: f32, z: f32, size: f32) {
        self.props.push(Prop {
            kind,
            at: [x, y, z],
            size,
        });
    }

    /// A course of `blocks` alone, the two starting at `start`: for
    /// measuring what a dog can do (tests).
    #[cfg(test)]
    pub fn bare(blocks: Vec<Block>, start: V3) -> Course {
        let under = Under {
            y: -20.0,
            colour: [0; 3],
            gloss: 0.0,
        };
        let mut c = Course::new(1, "", Sky::Day, under, -6.0);
        c.blocks = blocks;
        c.spots.push(start);
        c.goal = [0.0, -100.0, 0.0];
        c
    }

    /// Course `number`, 1 to [`COURSES`]; the first for any other.
    pub fn build(number: u8) -> Course {
        match number {
            2 => harbour(),
            3 => house(),
            4 => roofs(),
            5 => mountain(),
            6 => more::park(),
            7 => more::beach(),
            8 => more::farm(),
            9 => more::fair(),
            10 => more::forest(),
            11 => more::mine(),
            12 => more::bay(),
            13 => more::station(),
            14 => more::factory(),
            15 => more::workshop(),
            _ => garden(),
        }
    }

    /// The line to show when the two are at `z` along the course.
    pub fn hint_at(&self, z: f32) -> Option<&'static str> {
        self.hints
            .iter()
            .find(|h| z >= h.from && z < h.to)
            .map(|h| h.text)
    }
}

const YELLOW: u8 = 0;
const CYAN: u8 = 1;
const PINK: u8 = 2;
const LIME: u8 = 3;
/// The wire nobody stands on: what the boss holds shut.
const WHITE: u8 = 4;

mod more;

/// 1, a garden: a stream to jump, a pond with a bridge that a button
/// holds out, a terrace too high for one and a lift, and two buttons
/// that want a dog each.
fn garden() -> Course {
    let water = Under {
        y: -0.5,
        colour: [0x3E, 0x9C, 0xDA],
        gloss: 0.5,
    };
    let mut c = Course::new(1, "Trädgården", Sky::Day, water, -1.3);
    let wide = (-12.0, 12.0);
    c.ground(Skin::Grass, wide, (-14.0, -2.0), 0.0);
    c.ground(Skin::Grass, wide, (-2.0, 9.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.bone(0.0, 6.5, 0.0);
    c.hint(
        -99.0,
        9.6,
        "Kex springer med WASD och hoppar med mellanslag. Lakrits springer med piltangenterna och hoppar med höger Ctrl. Hoppa över bäcken!",
    );
    // The stream.
    c.ground(Skin::Grass, wide, (11.2, 19.0), 0.0);
    c.plate(YELLOW, -2.6, 15.0, 0.0);
    c.bone(2.6, 16.0, 0.0);
    c.hint(
        9.6,
        22.0,
        "Dammen är för bred. Ställ en hund på den gula knappen, så åker bron ut för den andra.",
    );
    // The pond, and the bridge the yellow buttons hold out, one on each
    // side.
    c.bridge(
        Drive::Hold(YELLOW),
        (-1.2, 1.2),
        (19.0, 26.0),
        0.0,
        [0.0, 0.0, -7.0],
    );
    c.ground(Skin::Grass, wide, (26.0, 36.0), 0.0);
    c.plate(YELLOW, 2.6, 27.8, 0.0);
    c.spot(0.0, 30.5, 0.0);
    c.hint(
        22.0,
        31.5,
        "Håll bron ute från den här sidan tills kompisen är över. Samlas sedan på mötesplatsen: där börjar ni om när någon ramlar i.",
    );
    // The terrace: too high for one, and a lift for the one left below.
    c.ground(Skin::Terrace, wide, (36.0, 47.0), 2.6);
    c.lift(Drive::Hold(CYAN), (1.4, 3.4), (33.9, 35.9), 0.0, 2.6);
    c.plate(CYAN, -2.4, 38.2, 2.6);
    c.bone(0.0, 40.5, 2.6);
    c.hint(
        31.5,
        37.0,
        "Muren är för hög för en hund. Hoppa upp på kompisens huvud och därifrån upp på terrassen.",
    );
    c.hint(
        37.0,
        41.5,
        "Den turkosa knappen kör hissen. Hjälp upp den som blev kvar där nere.",
    );
    // Two buttons, a dog on each, and the bridge over the basin stays
    // out. Roses along the hedge.
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -3.0, 44.0, 2.6);
    c.plate(PINK, 3.0, 44.0, 2.6);
    c.zone(Harm::Thorns, (9.2, 11.3), (38.0, 46.0), (2.6, 3.3));
    c.zone(Harm::Thorns, (-11.3, -9.2), (38.0, 46.0), (2.6, 3.3));
    c.hint(
        41.5,
        48.0,
        "De rosa knapparna vill ha en hund var, på samma gång.",
    );
    c.ground(Skin::Stone, wide, (47.0, 54.0), 1.2);
    c.zone(Harm::Water, wide, (47.0, 54.0), (1.2, 1.9));
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (47.0, 54.0),
        2.6,
        [0.0, 0.0, -7.0],
    );
    c.ground(Skin::Terrace, wide, (54.0, 68.0), 2.6);
    c.bone(-2.6, 56.0, 2.6);
    c.goal = [0.0, 2.6, 58.5];
    c.hint(48.0, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    // Hedges round it all, a low one behind the start, and what stands
    // beyond them.
    c.block(Skin::Hedge, (-12.0, 12.0), (-6.4, -5.2), (-1.0, 2.0));
    c.block(Skin::Hedge, (-13.6, -12.0), (-14.0, 69.6), (-1.0, 5.0));
    c.block(Skin::Hedge, (12.0, 13.6), (-14.0, 69.6), (-1.0, 5.0));
    c.block(Skin::Hedge, (-13.6, 13.6), (68.0, 69.6), (2.0, 5.6));
    for (n, z) in [-4.0f32, 8.0, 21.0, 33.0, 46.0, 60.0]
        .into_iter()
        .enumerate()
    {
        c.prop(PropKind::Tree, -16.0, 0.0, z, 2.6 + 0.3 * (n % 3) as f32);
        c.prop(
            PropKind::Tree,
            16.0,
            0.0,
            z + 5.0,
            2.4 + 0.3 * (n % 2) as f32,
        );
    }
    c.prop(PropKind::House, 0.0, 2.6, 76.0, 5.0);
    c.prop(PropKind::Tree, -8.0, 2.6, 75.0, 3.0);
    c.prop(PropKind::Tree, 9.0, 2.6, 74.0, 2.6);
    c
}

/// 2, a harbour at sunset: a raft that one sends over for the other, a
/// springboard up onto the quay, and a drawbridge that stays down only
/// a moment.
fn harbour() -> Course {
    let sea = Under {
        y: -0.9,
        colour: [0x4C, 0x5C, 0xB8],
        gloss: 0.6,
    };
    let mut c = Course::new(2, "Hamnen", Sky::Evening, sea, -1.9);
    let pier = (-4.0, 4.0);
    let quay = (-6.0, 6.0);
    c.ground(Skin::Wood, pier, (-12.0, 10.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    // The raft: at the far pier while a green button is held, and back
    // when it is let up, fast: the one who let the button up does not
    // catch it on its way and get over alone.
    c.ferry(Drive::Hold(LIME), 10.3, 15.7, 0.0, 6.0);
    c.plate(LIME, 2.8, 7.5, 0.0);
    c.bone(0.0, 13.0, 0.0);
    c.bone(0.0, 17.0, 0.0);
    c.hint(
        -99.0,
        18.8,
        "Flotten går över medan någon står på en grön knapp, och kommer tillbaka när knappen släpps.",
    );
    c.hint(
        18.8,
        22.5,
        "Nu är en av er över. Släpp knappen så kommer flotten tillbaka, och skicka över den igen från andra sidan.",
    );
    c.ground(Skin::Wood, pier, (19.0, 31.0), 0.0);
    c.plate(LIME, -2.8, 21.5, 0.0);
    c.spot(0.0, 24.5, 0.0);
    // The springboard up onto the quay, a yellow button below and one
    // above.
    c.thrower(YELLOW, (-1.0, 1.0), (28.9, 30.9), 0.0, 2.2);
    c.plate(YELLOW, 2.8, 26.0, 0.0);
    c.bone(0.0, 30.2, 3.9);
    c.hint(
        22.5,
        31.0,
        "Språngbrädan skjuter upp den som står på den när kompisen trampar på den gula knappen. Håll framåt i luften!",
    );
    c.ground(Skin::Stone, quay, (31.0, 43.0), 4.2);
    c.plate(YELLOW, -2.8, 33.5, 4.2);
    c.block(Skin::Crate, (-6.0, -4.0), (37.5, 42.0), (4.2, 6.2));
    c.block(Skin::Crate, (4.2, 6.0), (32.0, 36.0), (4.2, 6.0));
    c.spot(0.0, 37.0, 4.2);
    c.hint(
        31.0,
        38.5,
        "Det finns en gul knapp här uppe också. Skjut upp kompisen.",
    );
    // The drawbridge: down while the blue button is held and a moment
    // after.
    c.wires[usize::from(CYAN)].linger_ms = 1_600;
    c.plate(CYAN, 2.6, 40.5, 4.2);
    c.bridge(
        Drive::Hold(CYAN),
        (-1.3, 1.3),
        (43.0, 52.0),
        4.2,
        [0.0, 0.0, 9.0],
    );
    c.bone(0.0, 47.5, 4.2);
    c.hint(
        38.5,
        52.0,
        "Vindbryggan ligger kvar en liten stund efter att den turkosa knappen släppts. Den som höll den får springa!",
    );
    c.ground(Skin::Stone, quay, (52.0, 66.0), 4.2);
    c.block(Skin::Crate, (-6.0, -3.6), (60.0, 65.0), (4.2, 6.4));
    c.goal = [0.0, 4.2, 57.5];
    c.hint(52.0, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    c.prop(PropKind::Boat, -9.5, -0.9, 12.0, 1.0);
    c.prop(PropKind::Boat, 10.5, -0.9, 24.0, 1.2);
    c.prop(PropKind::Boat, -12.0, -0.9, 46.0, 1.4);
    c.prop(PropKind::Lighthouse, 15.0, -0.9, 68.0, 1.0);
    for z in [32.0, 42.0, 53.0, 65.0] {
        c.prop(PropKind::Lamp, -5.6, 4.2, z, 1.0);
        c.prop(PropKind::Lamp, 5.6, 4.2, z, 1.0);
    }
    c
}

/// 3, a house: a passage where the robots clean until a button stops
/// them, the furniture as a way over the floor, a drawer for a step, a
/// sink to jump, and two buttons for the last bridge.
fn house() -> Course {
    let below = Under {
        y: -2.0,
        colour: [0x2A, 0x22, 0x26],
        gloss: 0.0,
    };
    let mut c = Course::new(3, "Huset", Sky::Indoor, below, -4.0);
    let room = (-8.0, 8.0);
    c.block(Skin::Parquet, (-9.0, 9.0), (-14.0, 36.0), (-1.0, 0.0));
    c.block(Skin::Parquet, (-9.0, 9.0), (36.0, 85.0), (-1.0, 0.0));
    c.block(Skin::Plaster, (-9.0, -8.0), (-14.0, 85.0), (0.0, 4.8));
    c.block(Skin::Plaster, (8.0, 9.0), (-14.0, 85.0), (0.0, 4.8));
    c.block(Skin::Plaster, (-9.0, 9.0), (84.0, 85.0), (0.0, 6.4));
    // A low bookcase across the room behind the start.
    c.block(Skin::Books, room, (-6.4, -5.2), (0.0, 2.0));
    c.spot(0.0, 2.5, 0.0);
    // The passage between the bookcases: three robots in a row, too
    // long a row to jump.
    c.block(Skin::Books, (-8.0, -0.8), (10.0, 19.4), (0.0, 2.2));
    c.block(Skin::Books, (0.8, 8.0), (10.0, 19.4), (0.0, 2.2));
    for z in [11.2, 13.4, 15.6] {
        c.robot(
            Drive::Unless(YELLOW),
            [0.0, 0.0, z],
            [0.0, 0.0, z + 2.4],
            2.4,
        );
    }
    c.plate(YELLOW, -3.0, 7.8, 0.0);
    // The far button at the mouth of the passage, where the eye sees it
    // between the bookcases.
    c.plate(YELLOW, 0.0, 21.5, 0.0);
    c.bone(0.0, 15.0, 0.6);
    c.hint(
        -99.0,
        20.5,
        "Dammsugarna städar gången. En gul knapp stannar dem: lampan blir grön, och då går de att hoppa upp på.",
    );
    c.spot(0.0, 26.5, 0.0);
    c.hint(
        20.5,
        29.0,
        "Stanna dem från den här sidan också, så att kompisen kommer igenom.",
    );
    // The floor is the robots': over the pouf, the sofa and the chest.
    c.block(Skin::Cloth, (-1.4, 1.4), (29.5, 32.0), (0.0, 1.4));
    c.block(Skin::Cloth, (-4.0, 4.0), (33.0, 36.5), (0.0, 2.0));
    c.block(Skin::Cloth, (-5.0, -4.0), (33.0, 36.5), (0.0, 2.3));
    c.block(Skin::Wood, (-2.2, 2.2), (38.9, 44.0), (0.0, 2.0));
    c.robot(
        Drive::Loop { rest_ms: 400 },
        [-6.0, 0.0, 37.7],
        [6.0, 0.0, 37.7],
        3.4,
    );
    c.robot(
        Drive::Loop { rest_ms: 400 },
        [-6.5, 0.0, 32.8],
        [-6.5, 0.0, 43.0],
        2.6,
    );
    c.robot(
        Drive::Loop { rest_ms: 400 },
        [6.5, 0.0, 43.0],
        [6.5, 0.0, 29.5],
        2.6,
    );
    c.bone(0.0, 34.7, 2.0);
    c.bone(0.0, 37.7, 2.4);
    c.hint(
        29.0,
        41.0,
        "De här dammsugarna stannar inte. Ta vägen över möblerna: puffen, soffan och kistan.",
    );
    // The counter: up by the other's head, and a drawer for the one
    // left on the chest.
    c.block(Skin::Counter, room, (44.0, 51.0), (0.0, 4.6));
    c.bridge(
        Drive::Latch(CYAN),
        (-1.2, 1.2),
        (41.8, 44.0),
        3.3,
        [0.0, 0.0, 2.2],
    );
    c.plate(CYAN, -3.5, 46.5, 4.6);
    c.spot(1.5, 47.5, 4.6);
    c.hint(
        41.0,
        48.5,
        "Köksbänken är hög. Upp via kompisens huvud, och den turkosa knappen drar ut en låda att kliva på.",
    );
    // The sink.
    c.block(Skin::Stone, room, (51.0, 53.4), (0.0, 3.8));
    c.zone(Harm::Water, room, (51.0, 53.4), (3.8, 4.25));
    c.block(Skin::Counter, room, (53.4, 63.0), (0.0, 4.6));
    c.bone(0.0, 52.2, 4.9);
    c.hint(48.5, 54.5, "Hoppa över diskhon. Den är full.");
    // Two buttons, and the cutting board slides out to the shelf, over
    // the stove, which is on.
    c.block(Skin::Stone, room, (63.0, 69.0), (0.0, 4.0));
    c.zone(Harm::Heat, room, (63.0, 69.0), (4.0, 4.3));
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -3.5, 56.0, 4.6);
    c.plate(PINK, 3.5, 56.0, 4.6);
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (63.0, 69.0),
        4.6,
        [0.0, 0.0, -6.0],
    );
    c.hint(
        54.5,
        64.0,
        "Spisen är på. De rosa knapparna vill ha en hund var, på samma gång: då åker skärbrädan ut över den.",
    );
    c.block(Skin::Wood, room, (69.0, 84.0), (0.0, 4.6));
    c.goal = [0.0, 4.6, 74.0];
    c.hint(64.0, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    for (x, z) in [
        (-8.0, 4.0),
        (8.0, 26.0),
        (-8.0, 38.0),
        (8.0, 50.0),
        (-8.0, 62.0),
        (8.0, 76.0),
    ] {
        c.prop(PropKind::Window, x, 2.2, z, 2.4);
    }
    c.prop(PropKind::Lamp, -7.2, 0.0, 25.5, 1.0);
    c.prop(PropKind::Lamp, 7.2, 0.0, 3.0, 1.0);
    c
}

/// 4, the roofs of a town at night: bridges of light that carry only
/// the dog whose colour they have, so that the other rides, and at the
/// end a roof each, where each holds out the other's bridge.
fn roofs() -> Course {
    let street = Under {
        y: -26.0,
        colour: [0x22, 0x26, 0x40],
        gloss: 0.1,
    };
    let mut c = Course::new(4, "Taken", Sky::Night, street, -8.0);
    let roof = (-5.0, 5.0);
    c.ground(Skin::Roof, roof, (-10.0, 12.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    c.block(Skin::Only(Who::Kex), (-1.2, 1.2), (12.0, 19.0), (-0.3, 0.0));
    c.bone(0.0, 15.5, 0.0);
    c.hint(
        -99.0,
        19.0,
        "Den orange ljusbron bär bara Kex. Lakrits: hoppa upp på Kex huvud och åk med över.",
    );
    c.ground(Skin::Roof, roof, (19.0, 31.0), 0.0);
    // A meeting place right where a bridge ends: the two come there
    // together, one on the other's head, and it is theirs at once.
    c.spot(0.0, 21.0, 0.0);
    c.block(
        Skin::Only(Who::Lakrits),
        (-1.2, 1.2),
        (31.0, 38.0),
        (-0.3, 0.0),
    );
    c.bone(0.0, 34.5, 0.0);
    c.hint(
        19.0,
        38.0,
        "Den blå bron bär bara Lakrits. Nu är det Kex som får åka.",
    );
    c.ground(Skin::Roof, (-8.0, 8.0), (38.0, 50.0), 0.0);
    c.spot(0.0, 40.0, 0.0);
    // A way each, to a roof each.
    c.block(
        Skin::Only(Who::Kex),
        (-5.0, -3.0),
        (50.0, 62.0),
        (-0.3, 0.0),
    );
    c.block(
        Skin::Only(Who::Lakrits),
        (3.0, 5.0),
        (50.0, 62.0),
        (-0.3, 0.0),
    );
    c.bone(-4.0, 56.0, 0.0);
    c.bone(4.0, 56.0, 0.0);
    c.hint(38.0, 62.0, "Här går vägarna isär. Var och en tar sin färg.");
    c.ground(Skin::Roof, (-6.5, -1.5), (62.0, 72.0), 0.0);
    c.ground(Skin::Roof, (1.5, 6.5), (62.0, 72.0), 0.0);
    // The button on one roof holds out the bridge from the other.
    c.plate(CYAN, -4.0, 70.0, 0.0);
    c.plate(YELLOW, 4.0, 70.0, 0.0);
    c.bridge(
        Drive::Hold(CYAN),
        (2.8, 5.2),
        (72.0, 78.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.bridge(
        Drive::Hold(YELLOW),
        (-5.2, -2.8),
        (72.0, 78.0),
        0.0,
        [0.0, 0.0, -6.0],
    );
    c.hint(
        62.0,
        78.0,
        "Knappen på ditt tak håller ut kompisens bro. Den som kommer över först håller sedan ut den andra från sista taket.",
    );
    c.ground(Skin::Roof, (-8.0, 8.0), (78.0, 93.0), 0.0);
    c.plate(YELLOW, -4.0, 79.6, 0.0);
    c.plate(CYAN, 4.0, 79.6, 0.0);
    c.goal = [0.0, 0.0, 85.5];
    c.hint(78.0, 999.0, "Kojan! Ställ er båda på mattan framför den.");
    for (x, top, z, size) in [
        (-15.0, 4.0, 4.0, 7.0),
        (14.0, -3.0, 16.0, 6.0),
        (-13.0, -5.0, 30.0, 6.0),
        (17.0, 6.0, 40.0, 8.0),
        (-19.0, 8.0, 56.0, 9.0),
        (15.0, 2.0, 66.0, 5.0),
        (-17.0, -2.0, 82.0, 7.0),
        (18.0, 9.0, 92.0, 8.0),
        (0.0, 5.0, 108.0, 10.0),
    ] {
        c.prop(PropKind::Tower, x, top, z, size);
    }
    c
}

/// 5, a mountain in snow: everything once more, closer together. A
/// ledge for two with a step of ice, a bridge of each colour with a
/// rock between them to change places on, a cable car, and a geyser up
/// to the top.
fn mountain() -> Course {
    let valley = Under {
        y: -30.0,
        colour: [0xD8, 0xE4, 0xF2],
        gloss: 0.0,
    };
    let mut c = Course::new(5, "Fjället", Sky::Snow, valley, -8.0);
    let path = (-6.0, 5.0);
    // The mountainside along the left of the path.
    c.block(Skin::Snow, (-14.0, -6.0), (-12.0, 49.0), (-31.5, 10.5));
    c.block(Skin::Snow, (-14.0, -6.0), (49.0, 110.0), (-31.5, 10.5));
    c.ground(Skin::Snow, path, (-12.0, 10.0), 0.0);
    c.spot(0.0, 2.5, 0.0);
    // A ledge for two, and a step of ice for the one left below.
    c.ground(Skin::Snow, path, (10.0, 22.0), 2.6);
    c.bridge(
        Drive::Latch(CYAN),
        (1.0, 3.4),
        (7.8, 10.0),
        1.3,
        [0.0, 0.0, 2.2],
    );
    c.plate(CYAN, -3.5, 12.5, 2.6);
    c.spot(0.0, 16.0, 2.6);
    c.bone(2.2, 8.9, 1.6);
    c.hint(
        -99.0,
        17.0,
        "Ni kan det här nu: upp via kompisens huvud, och den turkosa knappen skjuter ut ett trappsteg av is.",
    );
    // A bridge of each colour, and a rock between them to change on.
    c.block(Skin::Only(Who::Kex), (-1.2, 1.2), (22.0, 28.0), (2.3, 2.6));
    c.ground(Skin::Snow, (-1.9, 1.9), (28.0, 31.4), 2.6);
    c.spot(0.0, 29.7, 2.6);
    c.block(
        Skin::Only(Who::Lakrits),
        (-1.2, 1.2),
        (31.4, 37.0),
        (2.3, 2.6),
    );
    c.bone(0.0, 25.0, 2.6);
    c.bone(0.0, 34.0, 2.6);
    c.hint(
        17.0,
        37.0,
        "Först bär Kex, sedan Lakrits. Byt plats på klippan mittemellan: den är en mötesplats.",
    );
    c.ground(Skin::Snow, path, (37.0, 49.0), 2.6);
    c.spot(0.0, 38.9, 2.6);
    // The cable car over the ravine goes by itself.
    c.ferry(Drive::Loop { rest_ms: 1_400 }, 49.3, 60.7, 2.6, 2.6);
    c.bone(0.0, 53.0, 2.6);
    c.bone(0.0, 59.0, 2.6);
    c.hint(
        37.0,
        64.0,
        "Linbanan går av sig själv. Kliv på tillsammans när den står vid kanten.",
    );
    c.ground(Skin::Snow, path, (64.0, 76.0), 2.6);
    c.spot(0.0, 67.0, 2.6);
    // The geyser up to the top.
    c.thrower(YELLOW, (-1.0, 1.0), (73.9, 75.9), 2.6, 2.2);
    c.plate(YELLOW, 2.8, 70.5, 2.6);
    c.hint(
        64.0,
        76.0,
        "Gejsern skjuter upp den som står på den när kompisen trampar på den gula knappen. Håll framåt i luften!",
    );
    c.ground(Skin::Snow, (-6.0, 6.0), (76.0, 88.0), 6.8);
    c.plate(YELLOW, -2.8, 78.5, 6.8);
    c.bone(0.0, 75.2, 6.5);
    // Two buttons, and the last bridge over the crevasse.
    c.wires[usize::from(PINK)].all = true;
    c.plate(PINK, -3.5, 84.0, 6.8);
    c.plate(PINK, 3.5, 84.0, 6.8);
    c.bridge(
        Drive::Latch(PINK),
        (-1.2, 1.2),
        (88.0, 94.0),
        6.8,
        [0.0, 0.0, -6.0],
    );
    c.hint(
        76.0,
        89.0,
        "Skjut upp kompisen från den gula knappen här uppe. Sedan de rosa: en hund var.",
    );
    c.ground(Skin::Snow, (-6.0, 6.0), (94.0, 108.0), 6.8);
    c.goal = [0.0, 6.8, 99.0];
    c.hint(
        89.0,
        999.0,
        "Kojan på toppen! Ställ er båda på mattan framför den.",
    );
    for (n, z) in [0.0f32, 14.0, 30.0, 44.0, 58.0, 72.0, 86.0, 100.0]
        .into_iter()
        .enumerate()
    {
        c.prop(
            PropKind::Pine,
            -8.0 - (n % 3) as f32 * 1.6,
            10.5,
            z,
            2.2 + 0.4 * (n % 2) as f32,
        );
    }
    c.prop(PropKind::Pine, 4.0, 6.8, 105.0, 2.4);
    c.prop(PropKind::Pine, -4.5, 6.8, 106.0, 2.0);
    c.prop(PropKind::Peak, 34.0, -30.0, 70.0, 26.0);
    c.prop(PropKind::Peak, 44.0, -30.0, 120.0, 34.0);
    c.prop(PropKind::Peak, 22.0, -30.0, 150.0, 30.0);
    c
}
