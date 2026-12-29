//! What happened is seen and heard once.
//!
//! The rules keep a list of what happened: what, where, when, and by whom.
//! The picture and the sound read it every frame, and the same thing is in it
//! for many. In a room it comes twice as well: first as the page guessed it
//! and then as the room says it was, at nearly the same time. [`Once`] lets
//! each through once. [`Takes`] picks another recording than the last.
//!
//! ```ignore
//! for h in &rules.happened {
//!     // Two of the same by the same one closer than a tenth of a second are
//!     // one; what is older than half a second is not heard at all.
//!     if self.once.is_new((h.what, h.who), h.at, rules.time) { self.plays(h); }
//! }
//! ```

use alloc::vec::Vec;

use crate::space::chance;

/// What has been let through.
#[derive(Clone, Debug, PartialEq)]
pub struct Once<K> {
    had: Vec<(K, f32)>,
    same: f32,
    old: f32,
}

impl<K: PartialEq> Once<K> {
    /// Two of the same within `same` seconds are one, and what is older than
    /// `old` is too late. `same` is to be shorter than the time between two
    /// real ones: let `K` say who did it, and best also the event's own
    /// number when the rules give it one.
    pub const fn new(same: f32, old: f32) -> Self {
        Once {
            had: Vec::new(),
            same,
            old,
        }
    }

    /// Whether this is the first time: `what` happened at `at`, and it is
    /// `now`, both in the rules' seconds.
    pub fn is_new(&mut self, what: K, at: f32, now: f32) -> bool {
        // A world that began again is another one: nothing in it was heard.
        let keeps = self.old + self.same;
        self.had.retain(|(_, t)| (now - t).abs() <= keeps);
        if now - at > self.old || at - now > self.old {
            return false;
        }
        let known = |(k, t): &&mut (K, f32)| *k == what && (at - *t).abs() < self.same;
        match self.had.iter_mut().find(known) {
            // It is where it was last said to be: put right again and again
            // it does not come apart.
            Some(had) => {
                had.1 = at;
                false
            }
            None => {
                self.had.push((what, at));
                true
            }
        }
    }

    /// Another place, another world.
    pub fn forget(&mut self) {
        self.had.clear();
    }
}

/// Which recording of a sound comes next: never the same twice in a row, and
/// each a little higher or lower than it was made.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Takes {
    last: Vec<(u32, u32)>,
    nth: u32,
}

impl Takes {
    /// Of the `count` recordings of `sound` (a number of the page's own):
    /// which one, and at what pitch.
    pub fn next(&mut self, sound: u32, count: u32) -> (u32, f32) {
        self.nth = self.nth.wrapping_add(1);
        let pitch = 0.96 + 0.08 * chance(self.nth, sound, 41);
        if count < 2 {
            return (0, pitch);
        }
        let last = match self.last.iter_mut().find(|(s, _)| *s == sound) {
            Some(last) => last,
            None => {
                self.last.push((sound, count));
                self.last.last_mut().expect("just pushed")
            }
        };
        // Of all but the last.
        let of = count - u32::from(last.1 < count);
        let mut take = ((chance(self.nth, sound, 42) * of as f32) as u32).min(of - 1);
        if last.1 < count && take >= last.1 {
            take += 1;
        }
        last.1 = take;
        (take, pitch)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn what_was_guessed_and_then_put_right_is_heard_once() {
        let mut once = Once::new(0.15, 0.6);
        assert!(once.is_new(("hit", 1), 10.0, 10.0));
        // The same list the next frame, and the room's word for it.
        assert!(!once.is_new(("hit", 1), 10.0, 10.016));
        assert!(!once.is_new(("hit", 1), 10.1, 10.12));
        assert!(!once.is_new(("hit", 1), 10.2, 10.2), "put right twice");
        // Another one's blow at the same time, and his own next.
        assert!(once.is_new(("hit", 2), 10.0, 10.02));
        assert!(once.is_new(("hit", 1), 10.5, 10.5));
        // Come too late, and from a time that is not yet.
        assert!(!once.is_new(("hit", 3), 9.0, 10.5));
        assert!(!once.is_new(("hit", 3), 12.0, 10.5));
        // The world begins again.
        assert!(once.is_new(("hit", 1), 0.1, 0.1));
        once.forget();
        assert!(once.is_new(("hit", 1), 0.1, 0.12));
    }

    #[test]
    fn no_take_comes_twice_in_a_row() {
        let mut takes = Takes::default();
        for (sound, count) in [(1, 2), (2, 3), (3, 7)] {
            let mut was = u32::MAX;
            let mut had = std::vec![false; count as usize];
            for _ in 0..200 {
                let (take, pitch) = takes.next(sound, count);
                assert!(take < count && take != was && (0.95..1.05).contains(&pitch));
                had[take as usize] = true;
                was = take;
            }
            assert!(had.iter().all(|h| *h), "{sound}: {had:?}");
        }
        assert_eq!((takes.next(9, 1).0, takes.next(9, 0).0), (0, 0));
    }
}
