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

/// How much fuel what is green may have in a frame whose rest costs `rest`.
pub fn green(rest: f32) -> f32 {
    let crowd = ((rest - ALONE) / (CROWD - ALONE)).clamp(0.0, 1.0);
    (CALM + (MOST - CALM) * crowd - rest).max(LEAST)
}

/// Keeps count from frame to frame.
#[derive(Clone, Copy, Debug)]
pub struct Thrift {
    left: f32,
    ease: f32,
    begun: bool,
}

impl Default for Thrift {
    fn default() -> Self {
        Thrift {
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
        self.left = green(rest);
        let goal = ((PLENTY - self.left) / (PLENTY - SCANT)).clamp(0.0, 1.0);
        // Half a second to grow plainer, and longer to grow fine again. The
        // first frame of all has nothing to go over from.
        let most = if goal > self.ease { 2.0 } else { 0.7 } * dt;
        let most = if self.begun { most } else { 1.0 };
        self.ease += (goal - self.ease).clamp(-most, most);
        self.begun = true;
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
