//! How long the runs of a room of bots are: the engine is cheap when
//! they are long.
//!
//!   cargo run --release -p arena-rules --example runs

use arena_rules::geo::Mode;
use arena_rules::State;

fn main() {
    let _ = Mode::Stay;
    let mut hist = [0u64; 8];
    let mut short: std::collections::HashMap<String, u64> = Default::default();
    for seed in 0..3 {
        let mut room = State::new();
        room.open(seed);
        room.join(b"Prov").unwrap();
        while room.t < 300_000 {
            let next = room.next_event();
            room.t = next - 1;
            room.tick();
            for (i, f) in room.fig.iter().enumerate() {
                if f.present && f.t == room.t {
                    let n = if f.run_end == i64::MAX {
                        i64::MAX
                    } else {
                        f.run_end - f.t - 1
                    };
                    let k = match n {
                        0 => 0,
                        1 => 1,
                        2..=9 => 2,
                        10..=49 => 3,
                        50..=199 => 4,
                        200..=999 => 5,
                        i64::MAX => 7,
                        _ => 6,
                    };
                    hist[k] += 1;
                    if n <= 1 {
                        let b = f.b;
                        let key = format!(
                            "map {} air {} z {} at ({}, {}) step {:?} want {:?}",
                            room.map,
                            b.air,
                            b.z / 3200,
                            b.p.0 / 32000,
                            b.p.1 / 32000,
                            f.run.0,
                            f.want.d[0]
                        );
                        *short.entry(key).or_default() += 1;
                        let _ = i;
                    }
                }
            }
        }
    }
    println!("runs of 0, 1, 2-9, 10-49, 50-199, 200-999, more, without end: {hist:?}");
    let mut v: Vec<_> = short.into_iter().collect();
    v.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (k, n) in v.iter().take(14) {
        println!("{n:8}  {k}");
    }
}
