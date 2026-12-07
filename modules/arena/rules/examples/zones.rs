//! For each map and zone: whether a figure can stand at its middle, how
//! many of the squares the bots walk on lie in it, and how far each
//! side has to go to it.
//!
//!   cargo run -p arena-rules --example zones

use arena_rules::geo::{self, M};
use arena_rules::{maps, nav};

fn main() {
    for map in maps::MAPS.iter() {
        let ground = map.ground();
        let mut nav = nav::Nav::new();
        nav.build(map);
        for k in 0..2 {
            let c = map.zones[k];
            let cell = nav.cell(c);
            let open = cell.is_some_and(|c| nav.open(c));
            let fits = ground.fits(c, 0, geo::STAND);
            // Squares of half a metre in the zone that can be stood on.
            let mut inside = 0;
            let mut all = 0;
            let r = maps::ZONE_R;
            let mut y = c.1 - r;
            while y <= c.1 + r {
                let mut x = c.0 - r;
                while x <= c.0 + r {
                    if map.in_zone(k, (x, y), 0) {
                        all += 1;
                        if ground.fits((x, y), 0, geo::STAND) {
                            inside += 1;
                        }
                    }
                    x += M / 2;
                }
                y += M / 2;
            }
            let spot = map.zone_spot(k);
            let far = |side: u8, nav: &mut nav::Nav| nav.distance(map.spawn(side, 2), spot);
            let (a, d) = (far(0, &mut nav), far(1, &mut nav));
            println!(
                "{} zone {}: ({:.1}, {:.1}) open {open} fits {fits} standable {inside}/{all} attackers {a} defenders {d}",
                map.name,
                ["A", "B"][k],
                c.0 as f32 / M as f32,
                c.1 as f32 / M as f32,
            );
        }
    }
}
