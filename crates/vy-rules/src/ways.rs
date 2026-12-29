//! Which way to go round what stands between: a wall, a hole, a house.
//!
//! A few points are laid out by hand where one turns, at the corners of what
//! is in the way. [`Ways`] knows once and for all how far it is between those
//! that see each other; [`Ways::to`] reckons how far each is from a goal, once
//! for all who hunt the same one, and [`Goal::from`] says where to go first.
//! The one question it asks is `clear(a, b)`: whether one may go straight
//! from a place to another ([`walk::clear`](crate::walk::clear) answers it of
//! a [`Land`](crate::walk::Land)).
//!
//! It is for places of up to a few dozen such points. [`Ways::blind`] finds
//! the places from which none of them is seen: a foe there would stand and
//! push against a wall, so let a test ask it of every place one can be.

use crate::math::sqrt;
use crate::walk::V2;

/// Further than anything.
const NEVER: f32 = f32::MAX;

fn far(a: V2, b: V2) -> f32 {
    let (x, z) = (b[0] - a[0], b[1] - a[1]);
    sqrt(x * x + z * z)
}

/// `N` points where one turns, and how far it is between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ways<const N: usize> {
    points: [V2; N],
    far: [[f32; N]; N],
}

/// Where to go first, and how far it is in all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    /// Straight there: the goal itself, or a point where one turns.
    pub to: V2,
    /// Metres to the goal the whole way round.
    pub far: f32,
}

impl<const N: usize> Ways<N> {
    /// Reckons all of it: `N` times `N` questions, once.
    pub fn new(points: [V2; N], clear: &dyn Fn(V2, V2) -> bool) -> Self {
        let mut all = [[NEVER; N]; N];
        for a in 0..N {
            all[a][a] = 0.0;
            for b in 0..a {
                if clear(points[a], points[b]) {
                    let d = far(points[a], points[b]);
                    (all[a][b], all[b][a]) = (d, d);
                }
            }
        }
        for k in 0..N {
            for a in 0..N {
                for b in 0..N {
                    let d = all[a][k] + all[k][b];
                    if d < all[a][b] {
                        all[a][b] = d;
                    }
                }
            }
        }
        Ways { points, far: all }
    }

    /// How far each point is from `goal`: for all who hunt it, this step. It
    /// is a place one can stand at: no way leads to the middle of a fountain,
    /// and [`Goal::from`] is `None` everywhere, so give a place beside it.
    pub fn to(&self, goal: V2, clear: &dyn Fn(V2, V2) -> bool) -> Goal<'_, N> {
        let last = self
            .points
            .map(|p| if clear(p, goal) { far(p, goal) } else { NEVER });
        let left = core::array::from_fn(|a| {
            let all = self.far[a].iter().zip(&last);
            all.map(|(d, l)| d + l).fold(NEVER, f32::min)
        });
        Goal {
            ways: self,
            at: goal,
            left,
        }
    }

    /// Whether no point is seen from `p`: lay another out.
    pub fn blind(&self, p: V2, clear: &dyn Fn(V2, V2) -> bool) -> bool {
        !self.points.iter().any(|q| clear(p, *q))
    }
}

/// A goal, and how far it is from each point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal<'a, const N: usize> {
    ways: &'a Ways<N>,
    at: V2,
    left: [f32; N],
}

impl<const N: usize> Goal<'_, N> {
    /// Where one at `from` goes first. `None` when there is no way.
    pub fn from(&self, from: V2, clear: &dyn Fn(V2, V2) -> bool) -> Option<Way> {
        if clear(from, self.at) {
            return Some(Way {
                to: self.at,
                far: far(from, self.at),
            });
        }
        let mut best: Option<Way> = None;
        for (p, left) in self.ways.points.iter().zip(self.left) {
            let there = far(from, *p) + left;
            // It asks only of those that would be better, and not of the one
            // it stands at: from there it goes on to the next.
            let better = best.is_none_or(|b| there < b.far) && left < NEVER;
            if better && far(from, *p) > 0.05 && clear(from, *p) {
                best = Some(Way { to: *p, far: there });
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the way from `a` to `b` misses the boxes, a hand's breadth
    /// round them.
    fn clear(a: V2, b: V2) -> bool {
        // A wall with a door at each end, and a box.
        let walls = [[-4.0, -0.3, 3.2, 0.3], [1.0, 2.0, 3.0, 4.0]];
        let n = 200;
        (0..=n).all(|k| {
            let u = k as f32 / n as f32;
            let p = [a[0] + u * (b[0] - a[0]), a[1] + u * (b[1] - a[1])];
            p[0].abs() <= 5.0
                && p[1].abs() <= 5.0
                && walls
                    .iter()
                    .all(|w| p[0] < w[0] || p[0] > w[2] || p[1] < w[1] || p[1] > w[3])
        })
    }

    fn yard() -> Ways<8> {
        let points = [
            [-4.1, -0.4],
            [-4.1, 0.4],
            [3.3, -0.4],
            [3.3, 0.4],
            [0.9, 1.9],
            [3.1, 1.9],
            [0.9, 4.1],
            [3.1, 4.1],
        ];
        Ways::new(points, &clear)
    }

    /// The shortest way over a fine grid, for each place: what the answer is
    /// held to.
    fn grid(goal: V2) -> std::vec::Vec<f32> {
        const M: usize = 51;
        let at = |k: usize| [(k % M) as f32 * 0.2 - 5.0, (k / M) as f32 * 0.2 - 5.0];
        let mut d = std::vec![NEVER; M * M];
        let start = (0..M * M).min_by(|a, b| far(at(*a), goal).total_cmp(&far(at(*b), goal)));
        d[start.unwrap()] = 0.0;
        let mut again = true;
        while again {
            again = false;
            for k in 0..M * M {
                if d[k] == NEVER {
                    continue;
                }
                for (x, z) in [
                    (1i32, 0i32),
                    (0, 1),
                    (1, 1),
                    (1, -1),
                    (2, 1),
                    (1, 2),
                    (2, -1),
                    (1, -2),
                ] {
                    for s in [1, -1] {
                        let (i, j) = ((k % M) as i32 + s * x, (k / M) as i32 + s * z);
                        if i < 0 || j < 0 || i >= M as i32 || j >= M as i32 {
                            continue;
                        }
                        let n = j as usize * M + i as usize;
                        let to = d[k] + far(at(k), at(n));
                        if to < d[n] - 1.0e-4 && clear(at(k), at(n)) {
                            d[n] = to;
                            again = true;
                        }
                    }
                }
            }
        }
        d
    }

    #[test]
    fn from_everywhere_one_comes_there_and_nearly_the_shortest_way() {
        let ways = yard();
        for goal in [[0.0, -3.0], [0.0, 3.0], [4.6, 4.6]] {
            let best = grid(goal);
            let to = ways.to(goal, &clear);
            for (k, best) in best.iter().enumerate().step_by(7) {
                let start = [(k % 51) as f32 * 0.2 - 5.0, (k / 51) as f32 * 0.2 - 5.0];
                if *best == NEVER {
                    continue;
                }
                assert!(
                    clear(start, goal) || !ways.blind(start, &clear),
                    "{start:?}"
                );
                // It goes the way it is told, turn by turn.
                let (mut p, mut gone) = (start, 0.0);
                for _ in 0..10 {
                    let way = to.from(p, &clear).expect("a way");
                    assert!(clear(p, way.to), "{p:?} {way:?}");
                    if gone == 0.0 {
                        assert!(way.far < 1.05 * best + 0.35, "{start:?} {way:?} {best}");
                    }
                    gone += far(p, way.to);
                    p = way.to;
                    if p == goal {
                        break;
                    }
                }
                assert_eq!(p, goal, "from {start:?}");
            }
        }
    }

    #[test]
    fn where_there_is_no_way_it_says_so() {
        let shut = |a: V2, b: V2| (a[1] > 0.0) == (b[1] > 0.0);
        let ways = Ways::new([[0.0, 1.0], [0.0, -1.0]], &shut);
        let to = ways.to([3.0, 3.0], &shut);
        assert_eq!(to.from([0.0, -4.0], &shut), None);
        assert_eq!(to.from([0.0, 4.0], &shut).unwrap().to, [3.0, 3.0]);
        // Without a point there is only straight ahead.
        let none = Ways::new([], &shut);
        assert!(none.to([1.0, 1.0], &shut).from([2.0, 2.0], &shut).is_some());
    }
}
