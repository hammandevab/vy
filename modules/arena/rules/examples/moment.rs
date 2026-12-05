//! One moment of a game, as the bytes a room answers with: what the
//! conformance cases of the page give it as its server's answers
//! (`conformance/cases.toml`, the `arena` cases).
//!
//!   cargo run -p arena-rules --example moment -- <seed> <ms into the room> [bots]
//!
//! prints the answer to a player's `join` and to its `sync`, in
//! hexadecimal, and what the moment holds. The room is one player, who
//! stands still, and bots.

use arena_rules::{wire, Input, Phase, State};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize, or: u64| args.get(i).and_then(|a| a.parse().ok()).unwrap_or(or);
    let (seed, at, bots) = (number(0, 1), number(1, 20_000) as i64, number(2, 6));
    let mut room = State::new();
    room.open(seed);
    let slot = room.join("Mes 80".as_bytes()).expect("a place");
    for _ in 0..bots {
        room.input(slot, Input::AddBot);
    }
    room.advance(at);
    let mut view = [0u8; wire::MAX_VIEW];
    let n = wire::write_view(&room, slot as u8, 0, &mut view);

    // What `vy-serve` answers a join with: a ticket, the place, the code.
    let mut joined = vec![0x11u8; 16];
    joined.extend_from_slice(&[slot as u8, 4]);
    joined.extend_from_slice(b"PROV");
    println!("join: {}", hex(&joined));
    println!("sync: {}", hex(&view[..n]));

    let phase = match room.phase {
        Phase::Lobby => "lobby",
        Phase::Countdown => "countdown",
        Phase::Play => "play",
        Phase::RoundEnd => "round end",
        Phase::MatchEnd => "match end",
    };
    let (ring, _, _) = room.ring(at);
    eprintln!(
        "{phase}, round {}, ring {} m, {} shots, {} happenings, {n} bytes",
        room.round + 1,
        ring / 64_000,
        room.n_shots,
        room.hap_seq
    );
    for (i, f) in room.fig.iter().enumerate().filter(|(_, f)| f.present) {
        let p = f.pos(at);
        eprintln!(
            "  {i} {:<8} {} strength {:>3} at {:>6.1}, {:>6.1}",
            String::from_utf8_lossy(&f.name[..f.name_len as usize]),
            if f.alive { "up " } else { "out" },
            f.strength(at).max(0) / 1000,
            p.0 as f32 / 64_000.0,
            p.1 as f32 / 64_000.0
        );
    }
}
