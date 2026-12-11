//! Arena 12: what the page asks the ground for so that a step and a shot
//! sound of what they meet.

use crate::geo::{Ground, Solid, Struck, M, STAND, STEP};
use crate::maps::look;

const fn solid(x0: i32, y0: i32, x1: i32, y1: i32, z0: i32, z1: i32, look: u8) -> Solid {
    Solid {
        x0,
        y0,
        x1,
        y1,
        z0,
        z1,
        look,
    }
}

/// A crate, a container beside it, and a room: its floor of boards over
/// the open ground and its roof over that.
const PLACE: [Solid; 4] = [
    solid(0, 0, M, M, 0, M, look::CRATE),
    solid(M, 0, 4 * M, M, 0, 2 * M, look::CONTAINER_RED),
    solid(
        -6 * M,
        -6 * M,
        -2 * M,
        -2 * M,
        3 * M,
        3 * M + M / 10,
        look::FLOOR,
    ),
    solid(
        -6 * M,
        -6 * M,
        -2 * M,
        -2 * M,
        6 * M,
        6 * M + M / 5,
        look::ROOF,
    ),
];

fn place() -> Ground<'static> {
    Ground::plain(&PLACE, 20 * M, 20 * M)
}

/// A figure stands on the top of what it stands on, the one under its
/// middle where its feet are over two, and on the floor where it is on
/// nothing.
#[test]
fn the_page_learns_what_a_foot_is_on() {
    let g = place();
    assert_eq!(g.underfoot((M / 2, M / 2), M), Some(look::CRATE));
    assert_eq!(
        g.underfoot((2 * M, M / 2), 2 * M),
        Some(look::CONTAINER_RED)
    );
    // Its feet over the crate's edge and the container's top, its
    // middle over the container.
    assert_eq!(
        g.underfoot((M + M / 10, M / 2), 2 * M),
        Some(look::CONTAINER_RED)
    );
    // Beside the crate on the floor, its body half over the crate: the
    // crate is too high to be under its feet.
    assert_eq!(g.underfoot((-M / 10, M / 2), 0), None);
    // Under the boards, and on them.
    assert_eq!(g.underfoot((-4 * M, -4 * M), 0), None);
    assert_eq!(g.above((-4 * M, -4 * M), STAND), Some(look::FLOOR));
    assert_eq!(
        g.underfoot((-4 * M, -4 * M), 3 * M + M / 10),
        Some(look::FLOOR)
    );
    assert_eq!(
        g.above((-4 * M, -4 * M), 3 * M + M / 10 + STAND),
        Some(look::ROOF)
    );
    // A step's height over the boards it is still on them.
    assert_eq!(
        g.underfoot((-4 * M, -4 * M), 3 * M + M / 10 + STEP / 2),
        Some(look::FLOOR)
    );
    assert_eq!(g.above((10 * M, 10 * M), STAND), None);
}

/// A shot ends on a solid, on the floor or in the air at the end of its
/// reach; one that ends on a face is on the solid within a centimetre.
#[test]
fn the_page_learns_what_a_shot_ended_in() {
    let g = place();
    let m = i64::from(M);
    assert_eq!(g.struck((m / 2, -1, m / 2)), Struck::Solid(look::CRATE));
    assert_eq!(
        g.struck((3 * m, m / 2, 2 * m + m / 200)),
        Struck::Solid(look::CONTAINER_RED)
    );
    assert_eq!(g.struck((8 * m, 8 * m, 0)), Struck::Floor);
    assert_eq!(g.struck((8 * m, 8 * m, 3)), Struck::Floor);
    assert_eq!(g.struck((8 * m, 8 * m, m)), Struck::Air);
    // Two centimetres off a face is not on it.
    assert_eq!(g.struck((m / 2, -m / 50, m / 2)), Struck::Air);
    // Far outside the map's numbers it is still an answer.
    assert_eq!(g.struck((i64::MAX / 2, 0, m)), Struck::Air);
}
