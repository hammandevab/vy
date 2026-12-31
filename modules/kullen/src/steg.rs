//! How the figures go: how far a round of steps brings them, and when each
//! foot comes down. Written by `verktyg/steg.py` out of the movements.

use vy_sdk::gait::Measure;
use vy_sdk::moves::Steps;

/// The hero's three gaits, metres a round and seconds: `vy-dev gait hjalte.vyt`.
pub const HERO: Steps = Steps {
    walk: [1.483, 1.200],
    run: [4.153, 0.733],
    rush: [4.527, 0.600],
};

pub const GUARD_RUNS: Measure = Measure {
    long: 0.8,
    round: 2.7847,
    falls: [0.0, 0.5],
    slips: 0.0,
    sole: [0.0, 0.2013],
};

pub const GUARD_WALKS: Measure = Measure {
    long: 1.2667,
    round: 1.7317,
    falls: [0.0, 0.5],
    slips: 0.0,
    sole: [0.0, 0.0838],
};
