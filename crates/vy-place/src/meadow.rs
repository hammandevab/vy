//! What is low and grows, or lies on the ground: grass, ferns, heather,
//! leaves, gravel. Thousands of them, of a few sorts, each sort in three
//! forms for near by, further off and far away.

use alloc::vec::Vec;
use core::cell::{Cell, RefCell};

use super::{half, word};
use vy_sdk::error::VyError;
use vy_sdk::frame::Frame;
use vy_sdk::m3::{Instance, Many, ModelId};
use vy_sdk::math::sqrt;
use vy_sdk::prelude::ResourceId;
use vy_sdk::sight::{Block, Sight};
use vy_sdk::space::{add, place_sized, scale, sub, M34, TAU, V3};
use vy_sdk::thrift::{INSTANCE, THING};

/// The sorts in the order of `orter.bin`: to how far off each has its first
/// form and its second, and where the last of it is gone, metres.
const SORTS: [(f32, f32, f32); 11] = [
    (5.5, 14.0, 44.0),
    (6.5, 16.0, 50.0),
    (5.5, 13.0, 46.0),
    (8.0, 20.0, 50.0),
    (8.0, 20.0, 42.0),
    (6.0, 16.0, 42.0),
    (6.0, 14.0, 34.0),
    (6.0, 13.0, 26.0),
    (5.0, 11.0, 24.0),
    (5.0, 9.0, 15.0),
    (6.0, 12.0, 22.0),
];
/// Those from here on have no picture and do not sway: sticks and gravel.
const BARE: usize = 9;
const FORMS: usize = 3;
/// How far off the last of it is seen.
const MOST: f32 = 50.0;
/// How wide the squares are that it is drawn and left out by, metres.
pub const SQUARE: f32 = 2.6;
/// How far from its middle what grows in a square may be.
const REACHES: f32 = 0.75 * SQUARE + 0.6;
/// How many squares each way a field is, which is left out by one look.
const FIELD: usize = 4;
/// How many bytes a plant is in the file, and how many are read in a frame.
const EACH: usize = 11;
const SOWS: usize = 2400;
/// How many of one sort go in one part of the list.
const PART: usize = 1000;
/// How far in it may be drawn, as a share of how far it reaches at its best;
/// and how fast it goes there, a second, and out again.
const NEAREST: f32 = 0.30;
const PACE: (f32, f32) = (0.9, 0.35);
/// How much more than its fuel it may take while it draws in: what a client
/// gives a frame is further off than that, and a view that turns fast is not
/// to have grass that jumps.
const SLACK: f32 = 180_000.0;
/// What it costs the page to look at a plant and leave it out.
const PASSED: f32 = 70.0;

/// How much there is of each sort so far off, how wide and high each is then,
/// its form, and how much of it still has the form before: a bed goes over
/// from one form to the next plant by plant. `FADES` steps to a metre.
type Fade = [(f32, f32, f32, usize, f32); SORTS.len()];
const FADES: f32 = 5.0;

fn fade(d: f32) -> Fade {
    SORTS.map(|(first, second, gone)| {
        let left = ((gone - d) / (gone - first)).clamp(0.0, 1.0);
        let share = left * (0.06 + 0.94 * left * left);
        // Over from a sixth before the bound to a sixth after it.
        let over = |at: f32| ((d / at - 0.84) / 0.32).clamp(0.0, 1.0);
        let (one, two) = (over(first), over(second));
        let (form, still) = if two > 0.0 {
            (2, 1.0 - two)
        } else {
            (1, 1.0 - one)
        };
        (
            share,
            1.35 - 0.35 * share,
            1.15 - 0.15 * share,
            form,
            still * share,
        )
    })
}

/// The ground a plant is set on: how high it is, and what is put down there
/// leaned the way it slopes.
pub trait Bed {
    /// How high it is at `p`.
    fn height(&self, p: [f32; 2]) -> f32;

    /// Half as wide as all of it is.
    fn half(&self) -> f32;

    /// `m`, which stands at `p`, leaned the way the ground does there.
    fn leaned(&self, mut m: M34, p: [f32; 2]) -> M34 {
        let e = 0.5;
        let y = self.height(p);
        let sx = (self.height([p[0] + e, p[1]]) - y) / e;
        let sz = (self.height([p[0], p[1] + e]) - y) / e;
        for k in 0..3 {
            m[4 + k] += sx * m[k] + sz * m[8 + k];
        }
        m
    }
}

/// All of it.
#[derive(Default)]
pub struct Meadow {
    /// A square after the other, each plant with its sort and its turn when
    /// only a share of them is seen; where each square begins and its middle.
    plants: Vec<(Instance, u8, f32)>,
    squares: Vec<usize>,
    middles: Vec<V3>,
    /// The squares that have any, those of a field of [`FIELD`] each way after
    /// those of another; and for each field the box round it and where it ends.
    sown_in: Vec<u16>,
    fields: Vec<(Block, usize)>,
    fades: Vec<Fade>,
    /// What a plant costs so far off, one with another, in steps as `fades`:
    /// drawn, and looked at.
    costs: Vec<f32>,
    /// The forms, three of each sort, and the fuel one of each costs.
    forms: Vec<(ModelId, f32)>,
    sown: Option<(Vec<u8>, usize)>,
    /// What is drawn of each form this time, and the squares that are seen,
    /// kept from frame to frame: they are large.
    beds: RefCell<Vec<Vec<Instance>>>,
    seen: RefCell<Vec<(usize, f32)>>,
    /// How far it reached the last time, a share of its best, or 0 before the
    /// first; and what it cost then, over what it was counted to.
    reach: Cell<f32>,
    right: Cell<f32>,
}

impl Meadow {
    /// The next of its forms, in the order of `orter.bin`.
    pub fn takes(&mut self, form: (ModelId, f32)) {
        self.forms.push(form);
    }

    /// Some more of what grows, out of `vaxter.bin`: how many squares there
    /// are each way, how many plants each has, and for each its sort, its
    /// turn, where, how large, its colour and how high over the ground. True
    /// when all of it stands.
    pub fn grows(
        &mut self,
        read: impl FnOnce() -> Result<Vec<u8>, VyError>,
        bed: &impl Bed,
    ) -> Result<bool, VyError> {
        let Some((bytes, done)) = &mut self.sown else {
            let bytes = read()?;
            let across = (word(&bytes, 0) as usize).min(256);
            let mut at = 0;
            self.squares.push(0);
            let mid = |n: usize| (n as f32 + 0.5 - 0.5 * across as f32) * SQUARE;
            for k in 0..across * across {
                let p = [mid(k % across), mid(k / across)];
                self.middles.push([p[0], bed.height(p) + 0.3, p[1]]);
                at += half(&bytes, 4 + 2 * k) as usize;
                self.squares.push(at);
            }
            self.fades = (0..(MOST * FADES) as usize)
                .map(|k| fade((k as f32 + 0.5) / FADES))
                .collect();
            self.plants.reserve_exact(at.min(200_000));
            self.sown = Some((bytes, 0));
            return Ok(false);
        };
        let (bytes, from) = (core::mem::take(bytes), *done);
        let head = 4 + 2 * (self.squares.len() - 1);
        let rest = bytes.get(head + EACH * from..).unwrap_or_default();
        let wide = 2.0 * bed.half() / 65_535.0;
        let mut square = self.squares.partition_point(|&at| at <= from) - 1;
        for (k, b) in rest.chunks_exact(EACH).take(SOWS).enumerate() {
            let k = from + k;
            while self.squares.get(square + 1).is_some_and(|&at| at <= k) {
                square += 1;
            }
            // They come in no order: the first share of them is spread as all
            // are, and what is drawn of a square is its first share.
            let begin = self.squares[square];
            let all = self.squares.get(square + 1).map_or(1, |to| to - begin);
            let along = |k: usize| half(b, k) * wide - bed.half();
            let p = [along(2), along(4)];
            let up = 0.005 * f32::from(b[10]);
            let at = place_sized(
                [p[0], bed.height(p) + up, p[1]],
                TAU * f32::from(b[1]) / 256.0,
                0.01 * f32::from(b[6]),
            );
            let plant = Instance {
                matrix: if b[10] > 0 { at } else { bed.leaned(at, p) },
                tint: [b[7], b[8], b[9]].map(|v| f32::from(v) / 110.0),
            };
            let turn = (k - begin) as f32 / all.max(1) as f32;
            self.plants
                .push((plant, b[0].min(SORTS.len() as u8 - 1), turn));
        }
        let all = *self.squares.last().unwrap_or(&0);
        if self.plants.len() < all && !rest.is_empty() {
            self.sown = Some((bytes, from + SOWS));
            return Ok(false);
        }
        self.sown = None;
        self.weighs();
        self.parcels();
        Ok(true)
    }

    /// Puts the squares that have anything in the order of the fields.
    fn parcels(&mut self) {
        let across = (sqrt(self.middles.len() as f32) + 0.5) as usize;
        let field = |k: usize| (k / across / FIELD, k % across / FIELD);
        let mut all: Vec<u16> = (0..self.middles.len().min(65_536))
            .filter(|&k| self.squares[k] < self.squares[k + 1])
            .map(|k| k as u16)
            .collect();
        all.sort_by_key(|&k| field(usize::from(k)));
        let mut from = 0;
        for some in all.chunk_by(|a, b| field(usize::from(*a)) == field(usize::from(*b))) {
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for &k in some {
                let mid = self.middles[usize::from(k)];
                for i in 0..3 {
                    low[i] = low[i].min(mid[i] - REACHES);
                    high[i] = high[i].max(mid[i] + REACHES);
                }
            }
            from += some.len();
            let half = scale(sub(high, low), 0.5);
            self.fields.push(((add(low, half), half), from));
        }
        self.sown_in = all;
    }

    /// What a plant costs at each distance, as they are mixed here.
    fn weighs(&mut self) {
        let mut mix = [0.0f32; SORTS.len()];
        for (_, sort, _) in &self.plants {
            mix[usize::from(*sort)] += 1.0 / self.plants.len() as f32;
        }
        let form = |k: usize| self.forms.get(k).map_or(0.0, |f| f.1) + INSTANCE;
        self.costs = self
            .fades
            .iter()
            .map(|seen| {
                let most = seen.iter().fold(0.0f32, |most, s| most.max(s.0));
                let drawn = |(k, &(share, _, _, now, still)): (usize, &(f32, _, _, usize, f32))| {
                    let still = still.min(share);
                    mix[k]
                        * (still * form(FORMS * k + now - 1)
                            + (share - still) * form(FORMS * k + now))
                };
                most * PASSED + seen.iter().enumerate().map(drawn).sum::<f32>()
            })
            .collect();
    }

    /// What the squares in `seen` cost when it reaches so far.
    fn cost(&self, seen: &[(usize, f32)], reach: f32) -> f32 {
        let step = FADES / reach;
        let one = |&(k, off): &(usize, f32)| {
            let many = self.squares[k + 1] - self.squares[k];
            many as f32 * self.costs.get((off * step) as usize).unwrap_or(&0.0)
        };
        seen.iter().map(one).sum::<f32>() * self.right()
    }

    fn right(&self) -> f32 {
        let right = self.right.get();
        if right > 0.0 {
            right
        } else {
            1.0
        }
    }

    /// How far it may reach for `fuel`, at most `best`.
    fn reaches(&self, seen: &[(usize, f32)], fuel: f32, best: f32) -> f32 {
        if self.cost(seen, best) <= fuel {
            return best;
        }
        let (mut low, mut high) = (NEAREST, best.max(NEAREST));
        for _ in 0..5 {
            let mid = 0.5 * (low + high);
            if self.cost(seen, mid) <= fuel {
                low = mid;
            } else {
                high = mid;
            }
        }
        low
    }

    /// Draws it as seen from `eye`, for about `fuel`, with `image` for
    /// what has a picture. All that is meant for near by is taken `best` times
    /// as far where there is fuel for it, and less far where there is not.
    /// Further off there are fewer of them, and each is wider: one that is to
    /// go sinks into the ground on the way, so that none is there at one step
    /// and gone at the next.
    #[inline(never)]
    pub fn draws(
        &self,
        f: &mut Frame,
        sight: &Sight,
        eye: V3,
        image: ResourceId,
        (dt, fuel, best): (f32, f32, f32),
    ) -> Result<(), VyError> {
        vy_sdk::span!("meadow chosen");
        if self.plants.is_empty() {
            return Ok(());
        }
        let mut seen = self.seen.borrow_mut();
        seen.clear();
        let mut from = 0;
        for (field, to) in &self.fields {
            let some = from..*to;
            from = *to;
            if !sight.sees_block(field) {
                continue;
            }
            for &k in self.sown_in.get(some).unwrap_or_default() {
                let mid = self.middles[usize::from(k)];
                let d = [mid[0] - eye[0], mid[2] - eye[2]];
                let off = d[0] * d[0] + d[1] * d[1];
                if off < MOST * MOST * best * best && sight.sees(mid, REACHES) {
                    seen.push((usize::from(k), sqrt(off)));
                }
            }
        }
        // It goes to where it can be paid for little by little, but it is
        // never further than there is fuel for.
        let goal = self.reaches(&seen, 0.94 * fuel, best);
        let was = self.reach.get();
        let reach = if was > 0.0 {
            goal.clamp(was - PACE.0 * dt, was + PACE.1 * dt)
        } else {
            goal
        };
        let reach = if reach > goal {
            reach.min(self.reaches(&seen, fuel + SLACK, best))
        } else {
            reach
        };
        self.reach.set(reach);
        let mut beds = self.beds.borrow_mut();
        beds.resize(SORTS.len() * FORMS, Vec::new());
        beds.iter_mut().for_each(Vec::clear);
        let mut passed = 0;
        for &(k, off) in seen.iter() {
            // One measure for the whole square, so that a plant costs next to
            // nothing.
            let Some(as_seen) = self.fades.get((off * FADES / reach) as usize) else {
                continue;
            };
            let (from, to) = (self.squares[k], self.squares[k + 1]);
            let share = as_seen.iter().fold(0.0f32, |most, s| most.max(s.0));
            let to = to.min(from + (share * (to - from) as f32) as usize + 1);
            passed += to - from;
            for (plant, sort, turn) in self.plants.get(from..to).unwrap_or_default() {
                let sort = usize::from(*sort) % SORTS.len();
                let (share, wide, high, form, still) = as_seen[sort];
                let up = 7.0 * (share - turn);
                if up <= 0.0 {
                    continue;
                }
                let up = up.min(1.0);
                let (wide, high) = (wide * up, high * up);
                let [a, b, c, x, d, e, g, y, h, i, j, z] = plant.matrix;
                #[rustfmt::skip]
                let matrix = [
                    a * wide, b * high, c * wide, x,
                    d * wide, e * high, g * wide, y,
                    h * wide, i * high, j * wide, z,
                ];
                let form = form - usize::from(*turn < still);
                beds[FORMS * sort + form].push(Instance {
                    matrix,
                    tint: plant.tint,
                });
            }
        }
        vy_sdk::span!("meadow listed");
        let mut cost = PASSED * passed as f32;
        for (k, bed) in beds.iter().enumerate() {
            let Some((id, each)) = self.forms.get(k) else {
                break;
            };
            cost += (each + INSTANCE) * bed.len() as f32;
            for instances in bed.chunks(PART) {
                cost += THING;
                f.many(
                    *id,
                    &Many {
                        image: (k / FORMS < BARE).then_some(image),
                        gloss: 0.0,
                        unlit: false,
                        casts: false,
                        receives: true,
                        lined: false,
                        instances,
                    },
                )?;
            }
        }
        // What stands here is not mixed as all of it is: what this frame cost
        // over what it was counted to is what the next is counted with.
        let counted = self.cost(&seen, reach) / self.right();
        if counted > 0.0 {
            let now = (cost / counted).clamp(0.5, 2.5);
            let before = self.right();
            self.right.set(if was > 0.0 {
                before + 0.3 * (now - before)
            } else {
                now
            });
        }
        Ok(())
    }

    /// How far it reaches now, as a share of its best.
    pub fn reach(&self) -> f32 {
        self.reach.get()
    }
}
