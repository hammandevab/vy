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
pub const SLOW_LAYERS: u8 = 2;

/// The pages whose last layers were slow, by their image cache's id, which
/// is another one when a page is opened anew.
#[derive(Debug, Default)]
pub struct LayerTimes(HashMap<u64, u8>);

impl LayerTimes {
    /// A layer of `page` took so long on the card.
    pub fn took(&mut self, page: u64, took: Duration) {
        if took <= SLOW_LAYER {
            // Those that are left out stay so: nothing more of them is timed.
            if !self.left_out(page) {
                self.0.remove(&page);
            }
            return;
        }
        let n = self.0.entry(page).or_insert(0);
        *n = n.saturating_add(1);
    }

    /// The layers of `page` are drawn no more.
    pub fn left_out(&self, page: u64) -> bool {
        self.0.get(&page).is_some_and(|n| *n >= SLOW_LAYERS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-11.3.4: two slow layers in a row leave a page's layers out, and
    /// only that page's; a quick one between them starts the count anew.
    #[test]
    fn spec_11_3_4_two_slow_layers_in_a_row_are_enough() {
        let (slow, quick) = (SLOW_LAYER + Duration::from_millis(1), SLOW_LAYER);
        let mut t = LayerTimes::default();
        t.took(1, slow);
        assert!(!t.left_out(1), "one is not enough");
        t.took(1, quick);
        t.took(1, slow);
        assert!(!t.left_out(1), "nor two with a quick one between");
        t.took(2, slow);
        t.took(1, slow);
        assert!(t.left_out(1));
        assert!(!t.left_out(2));
        // What was on its way when it was left out changes nothing.
        t.took(1, quick);
        assert!(t.left_out(1));
    }
}
