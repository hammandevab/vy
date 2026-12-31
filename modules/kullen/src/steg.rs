//! How the figures go: how far a round of steps brings them, and when each
//! foot comes down. Written by `verktyg/steg.py` out of the movements.

use vy_sdk::gait::Measure;
use vy_sdk::moves::{Clips, Cut, Steps};

/// The hero's three gaits, metres a round and seconds: `vy-dev gait hjalte.vyt`.
pub const HERO: Steps = Steps {
    walk: [1.486, 1.100],
    run: [3.264, 0.700],
    rush: [4.063, 0.567],
};

/// The hero's clips, each made in the rules' own time by `verktyg/svard.py`.
pub static BLADE: Clips = Clips {
    ready: "Vakt",
    idle: "Star",
    walk: "Ga",
    run: "Spring",
    rush: "Rusa",
    guard: ("Skydd", 0.0),
    leap: ("Hopp", [0.0, 0.6, 0.6, 1.15]),
    roll: ("Rulla", [0.0, 0.07, 0.38, 0.5]),
    slam: ("Nedslag", [0.16, 0.28, 0.74]),
    falls: ("Faller", [0.0, 0.0, 1.7]),
    quick: &[
        Cut {
            clip: "Hugg",
            at: [0.0, 0.058, 0.15, 0.275, 0.95],
            side: 1.0,
            down: 0.5,
            lets: [0.5, 0.0],
        },
        Cut {
            clip: "Hugg2",
            at: [0.0, 0.05, 0.15, 0.27, 1.0],
            side: 1.0,
            down: 0.5,
            lets: [0.5, 0.0],
        },
        Cut {
            clip: "Hugg3",
            at: [0.0, 0.105, 0.26, 0.385, 1.25],
            side: 1.0,
            down: 0.5,
            lets: [0.5, 0.0],
        },
    ],
    heavy: Cut {
        clip: "Tungt",
        at: [0.32, 0.39, 0.62, 0.76, 1.7],
        side: 1.0,
        down: 0.5,
        lets: [0.5, 0.0],
    },
    parry: Some("Varj"),
    own: true,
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
