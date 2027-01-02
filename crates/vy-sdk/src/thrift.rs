//! What a frame costs, and who gives way when it costs too much.
//!
//! A client gives a frame 8 000 000 fuel and stops a page that goes on past
//! that (SPEC-5.3.3). The page cannot ask how much is left, but it knows what
//! it draws. The figures come first and are never drawn worse, so they are
//! counted first. What is green has the rest: trees take their plain form
//! nearer, stones sooner, and the meadow ends nearer, all of it little by
//! little, so that nobody sees a step.

/// What the client asks for a triangle, for an instance of a model there is
/// many of, and for a joint of a model that is bent, each with what the page
/// itself spends on writing it. Counted with `vy-cli conformance --frames`.
pub const TRIANGLE: f32 = 8.0;
/// See [`TRIANGLE`].
pub const INSTANCE: f32 = 640.0;
/// See [`TRIANGLE`].
pub const JOINT: f32 = 620.0;
/// What one more thing in the list costs, a mesh or a model there is many of.
pub const THING: f32 = 1_600.0;
/// What a pose costs: the movement read, the feet put down, every joint placed.
pub const POSE: f32 = 190_000.0;

/// What a frame is to cost with one figure in it, when the rest of it costs
/// `ALONE`, and what it may cost at most, when the rest costs `CROWD`.
const CALM: f32 = 5_600_000.0;
const MOST: f32 = 6_900_000.0;
const ALONE: f32 = 2_300_000.0;
const CROWD: f32 = 5_400_000.0;
/// What is green has this much whatever happens: a place with nothing on it is
/// no place.
const LEAST: f32 = 300_000.0;
/// From how much it is drawn as well as it can be, and how much less is as
/// little as there is a form for.
const PLENTY: f32 = 3_200_000.0;
const SCANT: f32 = 1_800_000.0;

/// How large a stone is in the window, from its middle to its edge in pixels of
/// one 690 high, down to which it has its whole form: a block, and a crag,
/// whose layers a plainer form does not have. Down to the last it has its
/// plain one, which is a block's own picture and shape with fewer triangles,
/// and under it the plainest.
const BLOCK: f32 = 60.0;
const CRAG: f32 = 38.0;
const PLAIN: f32 = 20.0;
/// How much larger it has to be for each where there is least fuel.
const PLAINER: f32 = 0.7;

/// Which of its three forms a stone has that is `wide` pixels in the window,
/// where what is green has [`Thrift::ease`] `ease`.
pub fn stone(crag: bool, wide: f32, ease: f32) -> usize {
    let wide = wide / (1.0 + PLAINER * ease);
    let whole = if crag { CRAG } else { BLOCK };
    usize::from(wide < whole) + usize::from(wide < PLAIN)
}

/// How much fuel what is green may have in a frame whose rest costs `rest`.
pub fn green(rest: f32) -> f32 {
    let crowd = ((rest - ALONE) / (CROWD - ALONE)).clamp(0.0, 1.0);
    (CALM + (MOST - CALM) * crowd - rest).max(LEAST)
}

/// The most of what is green that trees and stones may take before they grow
/// plainer: the rest is the meadow's. A thick wood does not need a crowd in it
/// to cost too much.
const STANDS: f32 = 0.60;
/// What trees and stones cost before they grow a little plainer though there is
/// fuel for more, and how much plainer at the most: a page is not to take all a
/// client gives it only because it may.
const WOOD: f32 = 1_100_000.0;
const A_LITTLE: f32 = 0.5;

/// Keeps count from frame to frame.
#[derive(Clone, Copy, Debug)]
pub struct Thrift {
    /// What there was for what is green, and what is left of it.
    green: f32,
    left: f32,
    ease: f32,
    begun: bool,
}

impl Default for Thrift {
    fn default() -> Self {
        Thrift {
            green: PLENTY,
            left: PLENTY,
            ease: 0.0,
            begun: false,
        }
    }
}

impl Thrift {
    /// A frame of `dt` seconds begins, and all that is not green in it costs
    /// `rest`.
    pub fn begins(&mut self, dt: f32, rest: f32) {
        // What stood in the frame before says whether it is too much here.
        let spent = self.spent();
        let stood = spent / (STANDS * self.green);
        self.green = green(rest);
        self.left = self.green;
        let crowd = (PLENTY - self.left) / (PLENTY - SCANT);
        let wood = self.ease + 0.5 * (stood - 1.0);
        let thick = (self.ease + 0.5 * (spent / WOOD - 1.0)).min(A_LITTLE);
        let goal = crowd.max(wood).max(thick).clamp(0.0, 1.0);
        // Half a second to grow plainer, and longer to grow fine again. The
        // first frame of all has nothing to go over from.
        let most = if goal > self.ease { 2.0 } else { 0.7 } * dt;
        let most = if self.begun { most } else { 1.0 };
        self.ease += (goal - self.ease).clamp(-most, most);
        self.begun = true;
    }

    /// What has been spent on it this frame, or in the last one.
    pub fn spent(&self) -> f32 {
        self.green - self.left
    }

    /// How much less there is for what is green than it would have: 0 is as
    /// fine as it can be, 1 as plain.
    pub fn ease(&self) -> f32 {
        self.ease
    }

    /// Something green is drawn that costs `fuel`.
    pub fn spends(&mut self, fuel: f32) {
        self.left -= fuel;
    }

    /// What is left for the meadow, which comes last.
    pub fn left(&self) -> f32 {
        self.left.max(0.5 * LEAST)
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    /// Whatever the figures cost, as long as they leave room for anything, the
    /// whole stays well under what a client stops a page at; and one more of
    /// them never makes what is green finer.
    #[test]
    fn what_is_green_gives_way_to_the_figures() {
        let mut before = f32::INFINITY;
        for k in 0..=66 {
            let rest = 100_000.0 * k as f32;
            let green = green(rest);
            assert!(rest + green <= MOST + 1.0, "{rest}: {green}");
            assert!(green <= before && green >= LEAST);
            before = green;
        }
        assert!(ALONE + green(ALONE) <= 5_600_001.0);
    }

    /// One who plays alone never sees a large stone in its plainest form, and
    /// where it is as crowded as it can be only one that is small.
    #[test]
    fn a_large_stone_goes_last() {
        for crag in [false, true] {
            assert_eq!(stone(crag, 61.0, 0.0), 0);
            assert!(stone(crag, 21.0, 0.0) < 2 && stone(crag, 35.0, 1.0) < 2);
            for ease in [0.0, 0.5, 1.0] {
                let forms: Vec<usize> = (0..200).map(|w| stone(crag, w as f32, ease)).collect();
                assert!(forms.is_sorted_by(|a, b| a >= b), "larger is never plainer");
            }
        }
    }

    /// A wood that costs too much grows plainer until it does not, stays there
    /// without swinging to and fro, and is fine again out in the open.
    #[test]
    fn a_thick_wood_gives_way_to_the_meadow() {
        let mut thrift = Thrift::default();
        let mut last = [0.0; 2];
        for trees in [4_500_000.0, 900_000.0] {
            for k in 0..600 {
                thrift.begins(0.016, 1_800_000.0);
                thrift.spends(trees * (1.0 - 0.7 * thrift.ease()));
                last = [last[1], thrift.ease()];
                assert!(k == 0 || (last[1] - last[0]).abs() < 0.04);
            }
            assert!((last[1] - last[0]).abs() < 0.002, "it has come to rest");
            assert!(thrift.left() > 0.38 * green(1_800_000.0));
        }
        assert!(last[1] < 0.01);
    }

    #[test]
    fn it_grows_plainer_and_finer_without_a_step() {
        let mut thrift = Thrift::default();
        thrift.begins(0.016, ALONE);
        let calm = thrift.ease();
        for rest in [CROWD, ALONE] {
            let mut last = thrift.ease();
            for _ in 0..240 {
                thrift.begins(0.016, rest);
                assert!((thrift.ease() - last).abs() < 0.04);
                last = thrift.ease();
            }
            assert_eq!(last > 0.9, rest == CROWD);
        }
        assert!((thrift.ease() - calm).abs() < 0.01);
    }
}
