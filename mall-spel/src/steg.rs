//! How the two figures go, as `vy-dev gait` measured it in their files: how
//! far a round of steps brings them and when each foot comes down. With a
//! figure of your own, run it again and write the numbers here:
//!
//! ```sh
//! vy-dev gait res/hjalte.vyt
//! ```

use vy_sdk::gait::Measure;
use vy_sdk::moves::Steps;

/// `hjalte.vyt`: its three gaits, metres a round and seconds, `Ga`, `Spring`
/// and `Rusa`.
pub const HERO: Steps = Steps {
    walk: [1.337, 1.2],
    run: [3.702, 0.733],
    rush: [4.094, 0.6],
};

/// `vakt.vyt`: its run, `Spring`, and its walk, `Ga`.
pub const GUARD_RUNS: Measure = Measure {
    long: 0.73333335,
    round: 3.3454754,
    falls: [0.0, 0.5],
    slips: 0.78298557,
    sole: [0.016818123, 0.6075008],
};

pub const GUARD_WALKS: Measure = Measure {
    long: 1.2,
    round: 1.488,
    falls: [0.0, 0.54],
    slips: 0.153,
    sole: [-0.024, 0.103],
};
