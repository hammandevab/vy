//! What a minute of a room costs to compute: one player who stands still
//! and nine bots, asked every `gap` ms.
//!
//!   cargo run --release -p arena-rules --example cost -- [gap]

use arena_rules::State;
use std::time::Instant;

fn main() {
    let gap: i64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(10_000);
    let mut total = std::time::Duration::ZERO;
    let mut worst = std::time::Duration::ZERO;
    for seed in 0..4 {
        let mut room = State::new();
        room.open(seed);
        room.join(b"Prov").unwrap();
        let mut now = 0;
        while now < 300_000 {
            now += gap;
            let start = Instant::now();
            room.advance(now);
            let took = start.elapsed();
            total += took;
            worst = worst.max(took);
        }
    }
    println!("20 minutes: {total:?}; the dearest {gap} ms: {worst:?}");
}
