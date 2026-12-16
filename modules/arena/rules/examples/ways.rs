//! The places and the ways of the maps of the game where the last one
//! standing wins (`arena_rules::ways`), as Rust for `src/ways_staden.rs`:
//!
//!   cargo run --release -p arena-rules --example ways Staden > /tmp/ways.rs
//!
//! and then over `src/ways_staden.rs`.
//!
//! (Into a file of its own first, and then over the old: the rules are
//! built with the file being written.)
//!
//! The places are those the buildings name and those of the lattice out
//! in the open where a figure stands on the floor and is not within a
//! metre and a half of a named one; between two places near enough there
//! is a way when a figure walks straight from the one to the other
//! (`ways::walks`). The test `the_ways_of_the_town_are_what_its_ground_says`
//! works them out again in the same way.

use arena_rules::byn::Spot;
use arena_rules::{byn, maps, ways};

fn main() {
    let name = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "Staden".to_string());
    let map = maps::MAPS
        .iter()
        .find(|m| m.name == name)
        .expect("a map of the game where the last one standing wins");
    let free = byn::free_of(&name).expect("drawn building by building");
    let ground = map.ground();
    let at: Vec<Spot> =
        ways::places(&ground, free.marks(), map.hx, ways::levels(map.name)).collect();
    let to: Vec<Vec<u16>> = (0..at.len())
        .map(|k| ways::ways_from(&ground, &at, k).collect())
        .collect();
    let mut start = vec![0u16];
    let mut flat = Vec::new();
    for t in &to {
        flat.extend(t.iter().copied());
        start.push(flat.len() as u16);
    }
    let mut back: Vec<Vec<u16>> = vec![Vec::new(); at.len()];
    for (k, t) in to.iter().enumerate() {
        for &j in t {
            back[usize::from(j)].push(k as u16);
        }
    }
    let mut back_start = vec![0u16];
    let mut back_flat = Vec::new();
    let mut back_len = Vec::new();
    for (k, b) in back.iter().enumerate() {
        back_flat.extend(b.iter().copied());
        back_len.extend(b.iter().map(|&j| ways::length(at[usize::from(j)], at[k])));
        back_start.push(back_flat.len() as u16);
    }
    let list = |v: &[u16]| {
        v.iter()
            .map(|x| x.to_string())
            .collect::<Vec<_>>()
            .chunks(20)
            .map(|c| format!("    {},", c.join(", ")))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let spots = |v: &[Spot]| {
        v.iter()
            .map(|s| format!("    ({}, {}, {}),", s.0, s.1, s.2))
            .collect::<Vec<_>>()
            .join("\n")
    };
    println!("//! The places and the ways of {name}, as `examples/ways.rs` worked them out");
    println!("//! (`crate::ways`); `tests7` works them out again and holds them to this.");
    println!("//! Written by that example: not by hand.");
    println!();
    println!("use crate::byn::Spot;");
    println!("use crate::ways::Ways;");
    println!();
    println!("const AT: [Spot; {}] = [\n{}\n];", at.len(), spots(&at));
    println!(
        "const START: [u16; {}] = [\n{}\n];",
        start.len(),
        list(&start)
    );
    println!("const TO: [u16; {}] = [\n{}\n];", flat.len(), list(&flat));
    println!(
        "const BACK_START: [u16; {}] = [\n{}\n];",
        back_start.len(),
        list(&back_start)
    );
    println!(
        "const BACK: [u16; {}] = [\n{}\n];",
        back_flat.len(),
        list(&back_flat)
    );
    println!(
        "const BACK_LEN: [u16; {}] = [\n{}\n];",
        back_len.len(),
        list(&back_len)
    );
    println!();
    // (In letters a name of Rust may have: Fjället's is FJALLET_WAYS.)
    let ident = name
        .to_uppercase()
        .replace(['Ä', 'Å'], "A")
        .replace('Ö', "O");
    println!("pub const {ident}_WAYS: Ways = Ways {{");
    println!("    at: &AT,");
    println!("    start: &START,");
    println!("    to: &TO,");
    println!("    back_start: &BACK_START,");
    println!("    back: &BACK,");
    println!("    back_len: &BACK_LEN,");
    println!("}};");
}
