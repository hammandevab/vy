//! Loading in frames that cost no more than a frame may, place for place, and
//! never more held than the client holds: for what a page makes itself, a
//! world built in parts or a file of its own. Bodies from `vy-dev import` are
//! loaded by [`crate::store`], which knows what they cost.
//!
//! Only the reckoning, with no call to the host: the page does what
//! [`Loader::next`] says and tells [`Loader::did`].
//!
//! - A [`Job`] is a file to read, something to build or something to hand to
//!   the client. It says which places need it, what it is made from, and how
//!   many bytes the client holds for it.
//! - What a job weighs is found by its **name**, so that a new one moves no
//!   other's weight. One that no one has weighed gets a frame of its own, and
//!   [`Loader::unweighed`] tells a test which those are.
//! - [`Loader::goes`] drops what only other places need, the longest left
//!   first, and no more than it must (SPEC-D.4.4). A place too much would be
//!   refused by the client in every frame, for good.
//!
//! The weights are measured, not guessed: a page built with vy-sdk's feature
//! `spans` marks each job as it is done, and `vy-cli weigh` writes the table
//! from a run of it (docs/SDK.md).
//!
//! ```ignore
//! for k in loader.goes(TOWN) { m3::drop_model(self.ids[k])?; }
//! // In each frame: what it has taken on already, for what it draws.
//! loader.begins(drawn);
//! while let Some(step) = loader.next(TOWN, |k| self.has_come(k)) {
//!     self.does(step)?;
//!     loader.did(step);
//! }
//! ```

use alloc::vec;
use alloc::vec::Vec;

/// A bit for each place a page has, 64 at most.
pub type Places = u64;
/// Needed everywhere, and never dropped.
pub const ALL: Places = u64::MAX;
/// What a frame that shows only that it loads may take on, in fuel, of the
/// eight million it has (SPEC-5.3.3): what the page draws meanwhile needs
/// the rest.
pub const A_FRAME: u32 = 6_400_000;
/// What a frame has (SPEC-5.3.3). One that takes more is told of, and two of
/// them in a row are the page's last.
pub(crate) const BUDGET: u32 = 8_000_000;

/// Place `place` as a bit; none for one no page has.
fn bit(place: u32) -> Places {
    1u64.checked_shl(place).unwrap_or(0)
}

/// Less room than this in a frame is not worth reading a part of a file in.
const SLICE: u32 = 400_000;

/// Something to do before a place can be shown.
#[derive(Clone, Copy, Debug)]
pub struct Job {
    /// Its own, and the same from build to build: weights are found by it.
    pub name: &'static str,
    /// The places that need it: bit `n` for place `n`.
    pub places: Places,
    /// The names of the jobs it is made from: all before it in the list.
    pub from: &'static [&'static str],
    /// It may be done a part at a time: a file, read with `res::read_at`.
    pub parts: bool,
    /// The bytes the client holds when it is done (a model's `len`).
    pub holds: u32,
    /// The page keeps it for good, so that it is never done again when what
    /// was made from it is dropped: a file that was read and is not let go of.
    pub keeps: bool,
}

impl Job {
    /// A file, read a part at a time and kept.
    pub const fn file(name: &'static str, places: Places) -> Self {
        Job {
            name,
            places,
            from: &[],
            parts: true,
            holds: 0,
            keeps: true,
        }
    }

    /// A model made from `from` and handed to the client, which then holds
    /// `holds` bytes for it.
    pub const fn model(
        name: &'static str,
        places: Places,
        from: &'static [&'static str],
        holds: u32,
    ) -> Self {
        Job {
            name,
            places,
            from,
            parts: false,
            holds,
            keeps: false,
        }
    }
}

/// What a frame may take on in fuel, what a job no one has weighed counts as (a
/// whole frame), and the most bytes the client may hold.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// Fuel: [`A_FRAME`], and less while something is played.
    pub frame: u32,
    /// Bytes of models: 64 MiB in all (SPEC-D.4.4), less what the page
    /// holds beside these jobs.
    pub held: u64,
}

/// Something to do now: `weighs` is all of what is left of the job, or as much
/// of it as this frame has room for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Do {
    /// The job's place in the list.
    pub job: usize,
    /// Fuel: [`Loader::did`] adds it to what the frame has taken on.
    pub weighs: u32,
    /// From this share of the job to that one, in thousandths: a file of `n`
    /// bytes is read from `n * from / 1000` to `n * to / 1000`.
    pub from: u16,
    /// See `from`; 1000 when the job is done with this.
    pub to: u16,
}

/// Why the list is not one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// Two jobs have this name.
    Twice(&'static str),
    /// It is made from something that is not before it in the list.
    Before(&'static str),
    /// Some place needs it and not what it is made from.
    Without(&'static str),
    /// This place needs more than the client holds, whatever is dropped.
    TooMuch {
        /// Which place.
        place: u32,
        /// The bytes it needs.
        holds: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Waits,
    /// So many thousandths of it are done.
    Begun(u16),
    There,
}

/// Which jobs are done, and which is next.
#[derive(Clone, Debug)]
pub struct Loader {
    jobs: Vec<Job>,
    /// What each is made from, by place in the list.
    made: Vec<Vec<usize>>,
    weighs: Vec<Option<u32>>,
    /// What is made from each.
    heirs: Vec<Vec<usize>>,
    state: Vec<State>,
    /// When a place that needs it was last gone to.
    used: Vec<u32>,
    limits: Limits,
    held: u64,
    turn: u32,
    /// The place one is at or on the way to.
    here: u32,
    /// What this frame has taken on, how many steps of it were jobs, and
    /// whether the frame before took on more than a frame has.
    spent: u32,
    steps: u32,
    over: bool,
    /// How many times it has said that the frame is full, and been asked again.
    full: u8,
    /// All jobs before this one are done or not for `on`: they are not looked
    /// through for every step.
    on: Places,
    passed: usize,
}

impl Loader {
    /// `weights` are in fuel, by name, in any order; those of jobs that are no
    /// longer there do no harm.
    pub fn new(jobs: &[Job], weights: &[(&str, u32)], limits: Limits) -> Result<Self, Wrong> {
        let mut names: Vec<_> = jobs.iter().map(|j| j.name).collect();
        names.sort_unstable();
        if let Some(two) = names.windows(2).find(|w| w[0] == w[1]) {
            return Err(Wrong::Twice(two[0]));
        }
        let mut made = Vec::with_capacity(jobs.len());
        for (k, job) in jobs.iter().enumerate() {
            let mut of = Vec::with_capacity(job.from.len());
            for &from in job.from {
                let Some(f) = jobs[..k].iter().position(|j| j.name == from) else {
                    return Err(Wrong::Before(job.name));
                };
                if job.places & !jobs[f].places != 0 {
                    return Err(Wrong::Without(job.name));
                }
                of.push(f);
            }
            made.push(of);
        }
        for place in 0..64 {
            let needs = jobs.iter().filter(|j| j.places & bit(place) != 0);
            let holds: u64 = needs.map(|j| u64::from(j.holds)).sum();
            if holds > limits.held {
                return Err(Wrong::TooMuch { place, holds });
            }
        }
        let mut heirs = vec![Vec::new(); jobs.len()];
        for (k, of) in made.iter().enumerate() {
            of.iter().for_each(|&f: &usize| heirs[f].push(k));
        }
        let mut sorted = weights.to_vec();
        sorted.sort_unstable();
        let of = |j: &Job| {
            let k = sorted.binary_search_by(|w| w.0.cmp(j.name)).ok()?;
            Some(sorted[k].1.max(1))
        };
        Ok(Loader {
            weighs: jobs.iter().map(of).collect(),
            heirs,
            state: vec![State::Waits; jobs.len()],
            used: vec![0; jobs.len()],
            jobs: jobs.to_vec(),
            made,
            limits,
            held: 0,
            turn: 0,
            here: u32::MAX,
            spent: 0,
            steps: 0,
            over: false,
            full: 0,
            on: 0,
            passed: 0,
        })
    }

    /// The jobs no one has weighed: a test says that there are none before
    /// anything is given out.
    pub fn unweighed(&self) -> impl Iterator<Item = &'static str> + '_ {
        let all = self.jobs.iter().zip(&self.weighs);
        all.filter(|(_, w)| w.is_none()).map(|(j, _)| j.name)
    }

    /// Those that weigh more than a frame: each takes one of its own that is
    /// too dear, so make two of it.
    pub fn too_heavy(&self) -> impl Iterator<Item = &'static str> + '_ {
        let all = self.jobs.iter().zip(&self.weighs);
        all.filter(|(j, w)| !j.parts && w.is_some_and(|w| w > self.limits.frame))
            .map(|(j, _)| j.name)
    }

    fn weight(&self, k: usize) -> u32 {
        self.weighs[k].unwrap_or(self.limits.frame)
    }

    /// One is on the way to `place`: what has to be dropped for there to be room
    /// for all of it, before anything of it is read. Drop them with the client
    /// at once; they are read again when a place needs them.
    pub fn goes(&mut self, place: u32) -> Vec<usize> {
        let bit = bit(place);
        self.here = place;
        self.turn += 1;
        let mut needs = 0;
        for (k, job) in self.jobs.iter().enumerate() {
            if job.places & bit != 0 {
                self.used[k] = self.turn;
                if self.state[k] != State::There {
                    needs += u64::from(job.holds);
                }
            }
        }
        let mut free: Vec<usize> = (0..self.jobs.len())
            .filter(|&k| {
                let j = &self.jobs[k];
                j.holds > 0 && j.places & bit == 0 && self.state[k] == State::There
            })
            .collect();
        free.sort_by_key(|&k| self.used[k]);
        let mut dropped = Vec::new();
        for k in free {
            if self.held + needs <= self.limits.held {
                break;
            }
            self.held -= u64::from(self.jobs[k].holds);
            self.forgets(k);
            dropped.push(k);
        }
        self.on = 0;
        dropped
    }

    /// `k` is to be done again, and so is what it was made from: the page has
    /// not kept that.
    fn forgets(&mut self, k: usize) {
        self.state[k] = State::Waits;
        for n in 0..self.made[k].len() {
            let from = self.made[k][n];
            let job = &self.jobs[from];
            // What the client holds is still there, and what the page keeps.
            if job.holds == 0 && !job.keeps && self.state[from] == State::There {
                self.forgets(from);
            }
        }
    }

    /// Whether all that `place` needs is there.
    pub fn is_there(&self, place: u32) -> bool {
        (0..self.jobs.len()).all(|k| self.is_over(k, place))
    }

    /// Whether `place` has nothing more to do with it.
    fn is_over(&self, k: usize, place: u32) -> bool {
        self.jobs[k].places & bit(place) == 0
            || self.state[k] == State::There
            || self.is_spent(k, place)
    }

    /// Something that was only made to make others from, and they are there: it
    /// was forgotten with another place's and is not needed here.
    fn is_spent(&self, k: usize, place: u32) -> bool {
        let needs = |&&h: &&usize| self.jobs[h].places & bit(place) != 0;
        let mut heirs = self.heirs[k].iter().filter(needs).peekable();
        self.jobs[k].holds == 0
            && heirs.peek().is_some()
            && heirs.all(|&h| self.state[h] == State::There)
    }

    /// A new frame, that takes on `drawn` fuel for something else: what the
    /// page draws and plays while it loads.
    pub fn begins(&mut self, drawn: u32) {
        self.over = self.spent > BUDGET;
        (self.spent, self.steps, self.full) = (drawn, 0, 0);
    }

    /// What this frame has taken on, all of it.
    pub fn spent(&self) -> u32 {
        self.spent
    }

    /// The next thing to do for `place` in this frame, or none: then the frame
    /// is full, or all is there. `ready` is whether a file has come
    /// (`res::ready`).
    ///
    /// A frame always comes a step on the way, or a place where much is drawn
    /// would never be there: a job heavier than what is left is done alone,
    /// and when it takes the frame past what one has, then no two in a row.
    ///
    /// A page that never says [`Loader::begins`] would stand still for ever;
    /// asked for the third time after it has said that a frame is full it
    /// takes it to be another one.
    pub fn next(&mut self, place: u32, ready: impl Fn(usize) -> bool) -> Option<Do> {
        if self.full > 1 {
            self.begins(0);
        }
        let found = self.choose(place, self.steps == 0, u64::MAX, ready);
        self.full = if found.is_none() { self.full + 1 } else { 0 };
        self.marks(found)
    }

    /// The same for a place one may go to later, while something else is played:
    /// only what there is room for, in the frame and with the client. What the
    /// place one is at still waits for has its room kept.
    pub fn ahead(&mut self, place: u32, ready: impl Fn(usize) -> bool) -> Option<Do> {
        let mut keeps = 0;
        if place != self.here {
            for k in 0..self.jobs.len() {
                if !self.is_over(k, self.here) {
                    keeps += u64::from(self.jobs[k].holds);
                }
            }
        }
        let most = self.limits.held.saturating_sub(self.held + keeps);
        let found = self.choose(place, false, most, ready);
        self.marks(found)
    }

    /// Where a job begins and where the last one ended, for `vy-cli weigh`:
    /// only in a build with the feature `spans`.
    fn marks(&self, found: Option<Do>) -> Option<Do> {
        #[cfg(feature = "spans")]
        match &found {
            Some(d) => {
                let of = d.to - d.from;
                let name = self.jobs[d.job].name;
                crate::begins_a_part(&alloc::format!("span: job {of} {name}"));
            }
            None => crate::begins_a_part("span: "),
        }
        found
    }

    /// The client said that a frame went past its budget
    /// ([`Event::Budget`](crate::Event::Budget)): the weights are too low
    /// for it, or the page draws more than it thought. Every frame from here
    /// on takes on a quarter less, down to a quarter of what it did.
    pub fn too_much(&mut self) {
        let least = self.limits.frame.min(A_FRAME / 4);
        self.limits.frame = (self.limits.frame / 4 * 3).max(least);
    }

    /// `most` is how many bytes more the client may hold.
    fn choose(
        &mut self,
        place: u32,
        must: bool,
        most: u64,
        ready: impl Fn(usize) -> bool,
    ) -> Option<Do> {
        let bit = bit(place);
        if self.on != bit {
            (self.on, self.passed) = (bit, 0);
        }
        while self.passed < self.jobs.len() && self.is_over(self.passed, place) {
            self.passed += 1;
        }
        let room = self.limits.frame.saturating_sub(self.spent);
        let alone = |left: u32| must && (!self.over || self.spent.saturating_add(left) <= BUDGET);
        for k in self.passed..self.jobs.len() {
            let job = &self.jobs[k];
            let made = |&f: &usize| self.state[f] == State::There;
            if !self.made[k].iter().all(made) || self.is_over(k, place) || !ready(k) {
                continue;
            }
            if u64::from(job.holds) > most {
                continue;
            }
            let done = match self.state[k] {
                State::Begun(done) => done,
                _ => 0,
            };
            let whole = u64::from(self.weight(k));
            let left = (whole * u64::from(1000 - done)).div_ceil(1000) as u32;
            if left <= room || !job.parts && alone(left) {
                return Some(Do {
                    job: k,
                    weighs: left,
                    from: done,
                    to: 1000,
                });
            }
            // A slice of a file, however full the frame is, when nothing else
            // is done in it.
            let slice = SLICE.min(self.limits.frame);
            let room = if alone(slice) { room.max(slice) } else { room };
            if job.parts && room >= slice {
                let part = (u64::from(room) * 1000 / whole).min(u64::from(1000 - done)) as u16;
                if part > 0 {
                    return Some(Do {
                        job: k,
                        weighs: room.min(left),
                        from: done,
                        to: done + part,
                    });
                }
            }
        }
        None
    }

    /// `step` has been done, in this frame.
    pub fn did(&mut self, step: Do) {
        self.spent = self.spent.saturating_add(step.weighs);
        self.steps += 1;
        if self.state[step.job] == State::There {
            return;
        }
        self.state[step.job] = if step.to >= 1000 {
            self.held += u64::from(self.jobs[step.job].holds);
            State::There
        } else {
            State::Begun(step.to)
        };
    }

    /// The bytes the client holds.
    pub fn held(&self) -> u64 {
        self.held
    }

    /// How much of `place` is there, 0 to 1, by weight: for what is shown while
    /// one waits.
    pub fn share(&self, place: u32) -> f32 {
        let (mut done, mut all) = (0.0, 0.0);
        for (k, job) in self.jobs.iter().enumerate() {
            if job.places & bit(place) == 0 {
                continue;
            }
            let w = self.weight(k) as f32;
            all += w;
            done += match self.state[k] {
                State::There => w,
                _ if self.is_spent(k, place) => w,
                State::Begun(d) => w * f32::from(d) / 1000.0,
                State::Waits => 0.0,
            };
        }
        if all > 0.0 {
            done / all
        } else {
            1.0
        }
    }
}

#[cfg(test)]
mod tests;
