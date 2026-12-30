//! How the figures go: how far a round of steps brings them, and when each
//! foot comes down. Written by `verktyg/steg.py` out of the movements.

use vy_sdk::gait::Measure;

pub const HERO_RUNS: Measure = Measure {
    long: 0.6333,
    round: 3.044,
    falls: [0.0, 0.5],
    slips: 0.0,
    sole: [0.0, 0.354],
};

pub const HERO_WALKS: Measure = Measure {
    long: 1.067,
    round: 1.379,
    falls: [0.0, 0.5],
    slips: 0.0,
    sole: [0.0, 0.0631],
};

pub const GUARD_RUNS: Measure = Measure {
    long: 0.8,
    round: 2.762,
    falls: [0.0, 0.5],
    slips: 0.0,
    sole: [0.0, 0.222],
};

pub const GUARD_WALKS: Measure = Measure {
    long: 1.267,
    round: 1.731,
    falls: [0.0, 0.5],
    slips: 0.0,
    sole: [0.0, 0.0766],
};
