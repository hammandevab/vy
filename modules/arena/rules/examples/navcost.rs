//! What the ways of a map cost to work out: once, and to every spot.
use arena_rules::{maps, nav};

fn main() {
    let mut n = nav::Nav::new();
    let mut sum = 0u64;
    for _ in 0..20 {
        for map in maps::MAPS.iter() {
            n.build(map);
            for k in 0..map.spot_count() {
                sum += u64::from(n.distance(map.spawn(0, 0), k));
            }
        }
    }
    println!("{sum}");
}
