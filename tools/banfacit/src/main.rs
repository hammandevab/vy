//! The solids of one of Arena's maps as the rules have them, in metres:
//!
//! ```text
//! cargo run --manifest-path tools/banfacit/Cargo.toml -- Skärgården > skargarden.json
//! ```
//!
//! A place made from a recipe (`docs/PLATS.md` in the project's smithy) stands on these: what
//! hides a figure in the rules hides it in the picture. Nothing is copied by
//! hand, and `modules/arena/src/skar_tests.rs` holds the two against each other.

use arena_rules::geo::M;
use arena_rules::maps::{look, MAPS};

fn name(l: u8) -> String {
    let named = [
        (look::GRANITE, "granit"),
        (look::PINES, "tallar"),
        (look::WOOD, "tra"),
        (look::FALU, "panel"),
        (look::ROOF, "tak"),
        (look::PLASTER, "knut"),
        // What Fjället is made of besides.
        (look::ROCK, "berg"),
        (look::SNOW, "snö"),
        (look::ICE, "is"),
        (look::FIRS, "granar"),
        (look::FLOOR, "golv"),
        (look::SANDSTONE, "sandsten"),
        (look::STEEL, "stål"),
        (look::CABLE, "vajer"),
        (look::GONDOLA, "korg"),
        (look::CONTAINER_RED, "röd"),
        (look::METAL, "metall"),
        // And what Staden is made of besides.
        (look::CONCRETE, "betong"),
        (look::PAVING, "gatsten"),
        (look::HOUSE_PLASTER, "puts"),
        (look::HOUSE_BRICK, "husteglet"),
        (look::BRICK, "tegel"),
        (look::SANDSTONE, "sandsten"),
        (look::LEAVES, "löv"),
        (look::CRATE, "lår"),
        (look::HAY, "duk"),
        (look::CONTAINER_BLUE, "blå"),
        (look::CONTAINER_GREEN, "grön"),
    ];
    if let Some(way) = look::ramp(l) {
        return format!("slant{way}");
    }
    named
        .iter()
        .find(|n| n.0 == l)
        .map_or(format!("sort{l}"), |n| n.1.into())
}

fn main() {
    let wanted = std::env::args().nth(1).unwrap_or_default();
    let Some(map) = MAPS.iter().find(|m| m.name == wanted) else {
        let all: Vec<&str> = MAPS.iter().map(|m| m.name).collect();
        eprintln!("no map is called {wanted:?}; there are {}", all.join(", "));
        std::process::exit(2);
    };
    let m = |v: i32| f64::from(v) / f64::from(M);
    println!(
        "{{\"bana\": {:?}, \"halva\": [{}, {}],",
        map.name,
        m(map.hx),
        m(map.hy)
    );
    println!(" \"klossar\": [");
    let rows: Vec<String> = map
        .solids
        .iter()
        .map(|s| {
            format!(
                "  [{}, {}, {}, {}, {}, {}, {:?}]",
                m(s.x0),
                m(s.y0),
                m(s.x1),
                m(s.y1),
                m(s.z0),
                m(s.z1),
                name(s.look)
            )
        })
        .collect();
    println!("{}\n ],", rows.join(",\n"));
    // What is drawn as a thing of its own and not as its solids: which kind,
    // the first of them, how many, whether it stands along x, and its look.
    println!(" \"saker\": [");
    let things: Vec<String> = map
        .props
        .iter()
        .map(|p| {
            format!(
                "  [{}, {}, {}, {}, {:?}]",
                p.kind,
                p.first,
                p.solids,
                p.along_x,
                name(p.tint)
            )
        })
        .collect();
    println!("{}\n ]}}", things.join(",\n"));
}
