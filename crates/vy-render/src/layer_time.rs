//! How long the graphics card itself takes over a page's 3D layer
//! (SPEC-11.3.4). The budget counts what a layer may ask for (SPEC-9.3.3)
//! and not what a card can do: a list just under it can cover the window
//! some hundred times over, and a slow card then stands still for every
//! page in the window. So the window times the layer on the card, and one
//! that takes too long, twice in a row, is left out from then on.

use std::collections::HashMap;
use std::time::Duration;

/// How long a layer may take: two pictures a second is no longer one that
/// moves, and a card that is busy for some seconds is one the system takes
/// to have hung.
pub const SLOW_LAYER: Duration = Duration::from_millis(500);
/// How many in a row that are slower leave the page's layers out. One may
/// be: its models and images are on their way to the card.
pub const SLOW_LAYERS: usize = 2;
/// And how many among so many of its last. Else a page that lays a light
/// one after each heavy one would hold the window for as long as it likes.
pub const SLOW_AMONG: (usize, u64) = (3, 600);

/// One page's layers: how many were timed, which of the last were slow,
/// and whether that was enough.
#[derive(Debug, Default)]
struct Page {
    timed: u64,
    slow: Vec<u64>,
    out: bool,
}

/// The pages whose last layers were slow, by their image cache's id, which
/// is another one when a page is opened anew.
#[derive(Debug, Default)]
pub struct LayerTimes(HashMap<u64, Page>);

impl LayerTimes {
    /// A layer of `page` took so long on the card.
    pub fn took(&mut self, page: u64, took: Duration) {
        let slow = took > SLOW_LAYER;
        if !slow && !self.0.contains_key(&page) {
            return;
        }
        let p = self.0.entry(page).or_default();
        p.timed += 1;
        let now = p.timed;
        p.slow.retain(|at| now - at < SLOW_AMONG.1);
        if slow {
            p.slow.push(now);
        }
        // Those that are left out stay so: nothing more of them is timed.
        p.out |= p.slow.len() >= SLOW_AMONG.0
            || p.slow
                .windows(SLOW_LAYERS)
                .any(|w| w[SLOW_LAYERS - 1] - w[0] == SLOW_LAYERS as u64 - 1);
        if p.slow.is_empty() && !p.out {
            self.0.remove(&page);
        }
    }

    /// The layers of `page` are drawn no more.
    pub fn left_out(&self, page: u64) -> bool {
        self.0.get(&page).is_some_and(|p| p.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOW: Duration = Duration::from_millis(501);
    const QUICK: Duration = SLOW_LAYER;

    /// SPEC-11.3.4: two slow layers in a row leave a page's layers out, and
    /// only that page's.
    #[test]
    fn spec_11_3_4_two_slow_layers_in_a_row_are_enough() {
        let mut t = LayerTimes::default();
        t.took(1, SLOW);
        assert!(!t.left_out(1), "one is not enough");
        t.took(1, QUICK);
        t.took(1, SLOW);
        assert!(!t.left_out(1), "nor two with a quick one between");
        t.took(2, SLOW);
        t.took(1, SLOW);
        assert!(t.left_out(1));
        assert!(!t.left_out(2));
        // What was on its way when it was left out changes nothing.
        for _ in 0..1000 {
            t.took(1, QUICK);
        }
        assert!(t.left_out(1));
    }

    /// SPEC-11.3.4: nor does a page get away with a quick layer after each
    /// slow one: three among its last 600 are enough. Three that are
    /// further apart are not.
    #[test]
    fn spec_11_3_4_quick_ones_between_do_not_hide_the_slow() {
        let slow_ones_before_out = |quick_between: u64| {
            let mut t = LayerTimes::default();
            for n in 1..=50 {
                t.took(1, SLOW);
                if t.left_out(1) {
                    return Some(n);
                }
                (0..quick_between).for_each(|_| t.took(1, QUICK));
            }
            None
        };
        assert_eq!(slow_ones_before_out(0), Some(2));
        assert_eq!(slow_ones_before_out(1), Some(3));
        assert_eq!(slow_ones_before_out(200), Some(3));
        assert_eq!(slow_ones_before_out(300), None);
    }
}
