//! A drawing of each map from above, as a PPM on standard output: how
//! high the ground is piled at each point (darker is higher), roofs
//! hatched, the squares the bots can walk to dotted, where the teams
//! begin and the spots.
//!
//!   cargo run -p arena-rules --example plan -- 0 > /tmp/hamnen.ppm

use arena_rules::geo::M;
use arena_rules::{maps, nav};

fn main() {
    let k: usize = std::env::args()
        .nth(1)
        .and_then(|a| a.parse().ok())
        .unwrap_or(0);
    let map = &maps::MAPS[k % maps::MAPS.len()];
    let mut nav = nav::Nav::new();
    nav.build(map);
    let px = 12; // a metre
    let (w, h) = (
        (2 * map.hx / M) as usize * px,
        (2 * map.hy / M) as usize * px,
    );
    println!("P3\n{w} {h}\n255");
    for row in 0..h {
        for col in 0..w {
            let x = -map.hx + (col as i32 * M) / px as i32 + M / (2 * px as i32);
            let y = map.hy - (row as i32 * M) / px as i32 - M / (2 * px as i32);
            // The pile at the point, and whether something hangs over it.
            let (mut top, mut roof) = (0, false);
            let mut order: Vec<_> = map.solids.iter().collect();
            order.sort_by_key(|s| s.z0);
            for s in order {
                if x > s.x0 && x < s.x1 && y > s.y0 && y < s.y1 {
                    if s.z0 <= top + 115_200 {
                        top = top.max(s.z1);
                    } else {
                        roof = true;
                    }
                }
            }
            let metres = top as f32 / M as f32;
            let mut c = if metres <= 0.0 {
                [236, 232, 220]
            } else if metres <= 1.3 {
                let t = metres / 1.3;
                [
                    (200.0 - 60.0 * t) as u8,
                    (214.0 - 40.0 * t) as u8,
                    (170.0 - 60.0 * t) as u8,
                ]
            } else if metres <= 3.2 {
                let t = (metres - 1.3) / 1.9;
                [
                    (230.0 - 60.0 * t) as u8,
                    (170.0 - 70.0 * t) as u8,
                    (90.0 - 40.0 * t) as u8,
                ]
            } else {
                [70, 70, 80]
            };
            if roof && (row + col) % 4 == 0 {
                c = [120, 60, 160];
            }
            if let Some(cell) = nav.cell((x, y)) {
                let mid = nav.middle(cell);
                let near = (x - mid.0).abs() < M / 10 && (y - mid.1).abs() < M / 10;
                if near && nav.open(cell) {
                    c = [40, 120, 220];
                }
            }
            for team in 0..2u8 {
                for j in 0..5 {
                    let p = map.spawn(team, j);
                    if (x - p.0).abs() < M / 3 && (y - p.1).abs() < M / 3 {
                        c = if team == 0 {
                            [30, 60, 220]
                        } else {
                            [220, 40, 30]
                        };
                    }
                }
            }
            for s in 0..map.spot_count() {
                let p = map.spot(s);
                if (x - p.0).abs() < M / 4 && (y - p.1).abs() < M / 4 {
                    c = [20, 160, 60];
                }
            }
            print!("{} {} {} ", c[0], c[1], c[2]);
        }
        println!();
    }
}
