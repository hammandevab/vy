//! How games of the last one standing go between bots on Staden: how long
//! each lasts, how many have a weapon after half a minute and a minute,
//! how many the ring puts out, and who wins. One person stands out of it,
//! so the room is open and the other nine are bots on the level asked.
//!
//!   cargo run --release -p arena-rules --example last -- [games] [level]

use arena_rules::{hap, maps, mode, weapons, Phase, Setup, State, HAPS, SLOTS};

fn main() {
    let games: u64 = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(20);
    let bots: u8 = std::env::args()
        .nth(2)
        .and_then(|a| a.parse().ok())
        .unwrap_or(1);
    let map = maps::MAPS
        .iter()
        .position(|m| m.name == "Staden")
        .expect("the map Staden") as u8;
    let mut lengths = Vec::new();
    let (mut armed30, mut armed60, mut by_ring, mut outs) = (0, 0, 0, 0);
    for seed in 0..games {
        let mut s = State::new();
        s.open(seed);
        let me = s
            .join_with(
                b"Ute",
                Some(Setup {
                    mode: mode::LAST,
                    map,
                    bots,
                    fill: true,
                    takeover: false,
                }),
            )
            .unwrap();
        let armed = |s: &State| {
            (0..SLOTS)
                .filter(|&i| {
                    i != me
                        && (s.fig[i].primary != weapons::NONE
                            || s.fig[i].secondary != weapons::NONE)
                })
                .count()
        };
        let (mut now, mut seen, mut start) = (0, s.hap_seq, None);
        let mut end = None;
        while now < 600_000 && end.is_none() {
            now += 100;
            s.advance(now);
            if s.phase == Phase::Freeze && s.fig[me].alive {
                s.fig[me].alive = false;
                s.fig[me].hp = 0;
            }
            if start.is_none() && s.phase == Phase::Play {
                start = Some(s.t);
            }
            if let Some(t0) = start {
                if s.t - t0 == 30_000 {
                    armed30 += armed(&s);
                }
                if s.t - t0 == 60_000 {
                    armed60 += armed(&s);
                }
            }
            while seen != s.hap_seq {
                let h = s.haps[seen as usize % HAPS];
                seen = seen.wrapping_add(1);
                if h.kind == hap::OUT && usize::from(h.b) != me {
                    outs += 1;
                    if h.c == weapons::STORM {
                        by_ring += 1;
                    }
                }
                if h.kind == hap::ROUND {
                    end = Some((h.t - start.unwrap_or(h.t), h.a));
                }
            }
        }
        let (t, winner) = end.expect("a game that ends");
        println!("game {seed:2}: {:3} s, won by slot {winner}", t / 1000);
        lengths.push(t / 1000);
    }
    lengths.sort_unstable();
    let n = lengths.len() as f64;
    println!(
        "{} games: median {} s, shortest {} s, longest {} s; armed of nine after 30 s {:.1}, after 60 s {:.1}; put out by the ring {} of {}",
        lengths.len(),
        lengths[lengths.len() / 2],
        lengths[0],
        lengths[lengths.len() - 1],
        armed30 as f64 / n,
        armed60 as f64 / n,
        by_ring,
        outs
    );
}
