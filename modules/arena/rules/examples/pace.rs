//! How a round of bots goes on each map: when the first shot is fired
//! and the first figure put out, counted from the end of the freeze, and
//! how long the round lasts.
//!
//!   cargo run --release -p arena-rules --example pace

use arena_rules::{hap, Phase, State, HAPS};

fn main() {
    let mut rows: Vec<(u8, i64, i64, i64)> = Vec::new();
    for seed in 0..6 {
        let mut room = State::new();
        room.open(seed);
        room.join(b"Prov").unwrap();
        let mut seen = 0u32;
        let (mut play, mut shot, mut out) = (0i64, 0i64, 0i64);
        let mut was = room.phase;
        while room.t < 900_000 {
            let next = room.next_event();
            room.t = next - 1;
            room.tick();
            if room.phase != was {
                if room.phase == Phase::Play {
                    play = room.t;
                    shot = 0;
                    out = 0;
                }
                if was == Phase::Play {
                    rows.push((room.map, shot - play, out - play, room.t - play));
                }
                was = room.phase;
            }
            while seen != room.hap_seq {
                let h = room.haps[seen as usize % HAPS];
                seen = seen.wrapping_add(1);
                if h.kind == hap::SHOT && shot == 0 {
                    shot = h.t;
                }
                if h.kind == hap::OUT && out == 0 {
                    out = h.t;
                }
            }
        }
    }
    for map in 0..3u8 {
        let of: Vec<_> = rows.iter().filter(|r| r.0 == map).collect();
        let n = of.len().max(1) as i64;
        let mean = |f: fn(&(u8, i64, i64, i64)) -> i64| of.iter().map(|r| f(r)).sum::<i64>() / n;
        let least = of.iter().map(|r| r.1).min().unwrap_or(0);
        println!(
            "map {map}: {} rounds; first shot after {} ms (soonest {least}), first out after {} ms, a round {} ms",
            of.len(),
            mean(|r| r.1),
            mean(|r| r.2),
            mean(|r| r.3)
        );
    }
}
