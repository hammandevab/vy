//! How rounds of bots go: for each game, level of the bots and map, how
//! long the rounds last, who wins them and why. Two people stand out of
//! it, one in each team, so the room is open and the teams are four bots
//! each.
//!
//!   cargo run --release -p arena-rules --example rounds -- [rounds]

use arena_rules::{hap, maps, mode, Phase, Setup, State, ANY_MAP};

fn main() {
    let only: Option<u8> = std::env::args().nth(2).and_then(|a| a.parse().ok());
    // A third argument: another chance than the tests', to see how much
    // of what is seen is chance.
    let other: u64 = std::env::args()
        .nth(3)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let rounds: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(30);
    for game in [mode::OUT, mode::ZONES] {
        for bots in 0..3u8 {
            for map in 0..maps::MAPS.len() as u8 {
                if only.is_some_and(|o| o != map) || !maps::MAPS[usize::from(map)].plays(game) {
                    continue;
                }
                let s = arena_rules::sim::play(
                    Setup {
                        mode: game,
                        map,
                        bots,
                        fill: true,
                        takeover: true,
                    },
                    7 + u64::from(map) + 1000 * other,
                    rounds,
                );
                println!(
                    "{} bots {bots} {:9}: rounds {:3}  median {:3} s  shortest {:3} s  longest {:3} s  under 15 s {:2}  attackers won {:2}  by zone {:2}  by time {:2}",
                    if game == mode::ZONES { "zones" } else { "out  " },
                    maps::MAPS[usize::from(map)].name,
                    s.n,
                    s.median() / 1000,
                    s.lengths().iter().min().unwrap_or(&0) / 1000,
                    s.lengths().iter().max().unwrap_or(&0) / 1000,
                    s.under(15_000),
                    s.attackers,
                    s.by_zone,
                    s.by_time,
                );
            }
        }
    }
    let _ = (hap::ROUND, Phase::Play, ANY_MAP, State::new());
}
