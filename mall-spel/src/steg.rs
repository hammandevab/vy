//! How the two figures go, as `vy-dev gait` measured it in their files: how
//! far a round of steps brings them and when each foot comes down. With a
//! figure of your own, run it again:
//!
//! ```sh
//! vy-dev gait res/hjalte.vyt --out steg.rs
//! ```

use vy_sdk::gait::Measure;

/// `hjalte.vyt`: its run, `Spring`.
pub const HERO_RUNS: Measure = Measure {
    long: 0.73333335,
    round: 3.5731535,
    falls: [0.11363637, 0.52272725],
    slips: 1.1142077,
    sole: [-0.022218773, 0.52559274],
};

/// `vakt.vyt`: its run, `Spring`.
pub const GUARD_RUNS: Measure = Measure {
    long: 0.73333335,
    round: 3.3454754,
    falls: [0.0, 0.5],
    slips: 0.78298557,
    sole: [0.016818123, 0.6075008],
};
