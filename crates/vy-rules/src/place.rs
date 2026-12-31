//! The ground of a place made from a recipe (`smide/ny_plats.py` in the vy2
//! repository): how high it is, what one cannot walk through, and where one
//! begins. The page draws the same file, and a room walks on it.
//!
//! ```ignore
//! let ground = Ground::read(&bytes)?;         // the package's `plats.bin`
//! let mut hero = Walker::new(ground.start());
//! hero.step(&ground, &Gait::HUMAN, &ask);
//! hero.at = ground.keeps(hero.at);
//! ```

use alloc::vec::Vec;

use crate::math::sqrt;
use crate::walk::{Land, Solid, V2};

/// What the file begins with.
const MAGIC: &[u8; 4] = b"PLT1";
/// Four bytes for the name and eleven numbers.
const HEAD: usize = 48;
/// How high a trunk is for an eye, metres, how high a stone is for how wide it
/// is, and how far from either an eye keeps.
const TALL: f32 = 9.0;
const LOW: f32 = 1.4;
const ROOM: f32 = 0.12;

fn number(b: &[u8], k: usize) -> f32 {
    b.get(4 * k..4 * k + 4)
        .and_then(|b| b.first_chunk::<4>())
        .map_or(0.0, |b| f32::from_le_bytes(*b))
}

/// The ground, and what stands in the way on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ground {
    heights: Vec<u16>,
    row: usize,
    step: f32,
    half: f32,
    deep: f32,
    per: f32,
    start: V2,
    yaw: f32,
    wide: f32,
    /// Where each is, how wide from its middle, and how high it stands.
    posts: Vec<(V2, f32, f32)>,
    /// How many bytes of the file were the ground's: what stands on it and is
    /// only drawn comes after.
    read: usize,
}

impl Ground {
    /// The ground in `b`, or `None` when it is no such file or cut short.
    pub fn read(b: &[u8]) -> Option<Self> {
        if b.get(..4)? != MAGIC {
            return None;
        }
        let n = |k: usize| number(b, k);
        // As many heights each way and as many posts as a page has room for.
        let row = n(1) as usize;
        let posts = n(10) as usize;
        let sizes = [n(2), n(4)].iter().all(|v| v.is_finite() && *v > 0.0);
        if !(2..=1024).contains(&row) || posts > 4096 || !sizes {
            return None;
        }
        let one = HEAD + 2 * row * row;
        let two = one + 12 * posts;
        let heights = b.get(HEAD..one)?.chunks_exact(2);
        let near = b.get(one..two)?.chunks_exact(12);
        Some(Ground {
            heights: heights.map(|b| u16::from_le_bytes([b[0], b[1]])).collect(),
            row,
            step: n(2),
            half: 0.5 * n(2) * (row - 1) as f32,
            deep: n(3),
            per: 1.0 / n(4),
            start: [n(5), n(6)],
            yaw: n(7),
            wide: n(8),
            // A trunk goes on up; a stone and a trunk that lies, which are
            // written with their width below nothing, are lower than wide.
            posts: near
                .map(|b| {
                    let wide = number(b, 2);
                    let high = if wide < 0.0 { -LOW * wide } else { TALL };
                    ([number(b, 0), number(b, 1)], wide.abs(), high)
                })
                .collect(),
            read: two,
        })
    }

    /// How high the ground is at `p`; past its edge as high as the edge.
    pub fn height(&self, p: V2) -> f32 {
        let last = self.row as f32 - 1.001;
        let along = |v: f32| ((v + self.half) / self.step).clamp(0.0, last);
        let (x, z) = (along(p[0]), along(p[1]));
        let (i, j) = (x as usize, z as usize);
        let (u, v) = (x - i as f32, z - j as f32);
        let pair = |k: usize| match self.heights.get(k..k + 2) {
            Some(h) => f32::from(h[0]) + (f32::from(h[1]) - f32::from(h[0])) * u,
            None => 0.0,
        };
        let (near, far) = (pair(j * self.row + i), pair((j + 1) * self.row + i));
        self.deep + (near + (far - near) * v) * self.per
    }

    /// Where one begins, and which way one looks there.
    pub fn start(&self) -> V2 {
        self.start
    }

    /// See [`Ground::start`].
    pub fn yaw(&self) -> f32 {
        self.yaw
    }

    /// Half as wide as the ground is.
    pub fn half(&self) -> f32 {
        self.half
    }

    /// `p`, or where one who would go further out than one may stays.
    pub fn keeps(&self, p: V2) -> V2 {
        let r = sqrt(p[0] * p[0] + p[1] * p[1]);
        if r <= self.wide {
            return p;
        }
        p.map(|v| v * self.wide / r)
    }

    /// Whether an eye may be at `p`: over the ground and in no trunk or stone.
    pub fn open(&self, p: [f32; 3]) -> bool {
        let at = [p[0], p[2]];
        let over = p[1] - self.height(at);
        let inside = |(mid, wide, high): &(V2, f32, f32)| {
            let (x, z) = (at[0] - mid[0], at[1] - mid[1]);
            let wide = wide + ROOM;
            over < high + ROOM && x * x + z * z < wide * wide
        };
        over > 0.25 && !self.posts.iter().any(inside)
    }

    /// How many bytes of the file the ground was.
    pub fn bytes(&self) -> usize {
        self.read
    }
}

impl Land for Ground {
    fn ground(&self, p: V2) -> Option<f32> {
        Some(self.height(p))
    }

    fn water(&self, _: V2) -> f32 {
        -1000.0
    }

    fn solids(&self, p: V2, reach: f32, each: &mut dyn FnMut(&Solid)) {
        for &(at, wide, _) in &self.posts {
            let near = wide + reach;
            if (at[0] - p[0]).abs() < near && (at[1] - p[1]).abs() < near {
                each(&Solid::Post(at, wide));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walk::{Ask, Gait, Walker};
    use std::vec::Vec;

    /// Three by three heights two metres apart, higher to the east, with a
    /// post in the middle.
    fn file() -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        for v in [3.0f32, 2.0, -1.0, 100.0, -1.5, 0.0, 0.5, 1.9, 0.0, 1.0, 0.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        for _ in 0..3 {
            for h in [100u16, 150, 200] {
                b.extend_from_slice(&h.to_le_bytes());
            }
        }
        for v in [0.0f32, 0.0, 0.3] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b
    }

    #[test]
    fn it_is_as_high_as_it_says_and_even_between() {
        let g = Ground::read(&file()).expect("a ground");
        assert!((g.height([-2.0, 0.0]) - 0.0).abs() < 1e-3);
        assert!((g.height([1.0, 0.7]) - 0.75).abs() < 1e-3);
        assert!((g.height([99.0, 0.0]) - g.height([2.0, 0.0])).abs() < 1e-2);
        assert_eq!(g.bytes(), file().len());
    }

    #[test]
    fn one_goes_round_the_post_and_not_out_of_it() {
        let g = Ground::read(&file()).expect("a ground");
        let mut hero = Walker::new(g.start());
        for _ in 0..600 {
            let go = [3.0, 0.0];
            hero.step(
                &g,
                &Gait::HUMAN,
                &Ask {
                    go,
                    ..Ask::default()
                },
            );
            hero.at = g.keeps(hero.at);
            let far = sqrt(hero.at[0] * hero.at[0] + hero.at[1] * hero.at[1]);
            assert!(far > 0.6 && far < 1.91, "{far}");
        }
    }

    /// An eye goes over a stone and round a trunk, however thin it is.
    #[test]
    fn an_eye_goes_over_a_stone_and_not_through_a_trunk() {
        let mut b = file();
        let trunk = Ground::read(&b).expect("a ground");
        let last = b.len() - 4;
        b[last..].copy_from_slice(&(-0.3f32).to_le_bytes());
        let stone = Ground::read(&b).expect("a ground");
        let over = |g: &Ground, y: f32| g.open([0.0, g.height([0.0, 0.0]) + y, 0.0]);
        assert!(!over(&trunk, 1.5) && !over(&trunk, 0.4));
        assert!(over(&stone, 1.5) && !over(&stone, 0.4));
        assert!(!over(&stone, 0.1), "the ground itself");
        // One walks round both.
        for g in [&trunk, &stone] {
            let mut n = 0;
            g.solids([0.5, 0.0], 0.4, &mut |s| {
                n += usize::from(matches!(s, Solid::Post(_, w) if *w == 0.3));
            });
            assert_eq!(n, 1);
        }
    }

    #[test]
    fn what_is_cut_short_is_no_ground() {
        let b = file();
        for n in 0..b.len() {
            assert!(Ground::read(&b[..n]).is_none(), "{n}");
        }
    }
}
