//! The pictures this copy of Hopp draws as sprites (ABI 1.1, SPEC appendix
//! D): the figure, the foes, the coins and the hearts. Each is a cell of
//! one of three sheets that `res/generate.py` rendered from the very boxes
//! `hopp` draws them with, from the camera's tilt; here a cell is chosen
//! for the way a thing faces and the step it is in, and laid over the
//! window where the thing stands, as large as a unit of the world is
//! there.
//!
//! A sheet's pixel is a 72nd of a unit, and every cell has an anchor:
//! where the thing stands on the ground (the figure, the foes) or its
//! middle (the coin, the heart). These numbers are `generate.py`'s and the
//! two must agree; a test reads the script and holds them to it.

use vy_sdk::prelude::*;

/// The figure from five sides in six poses (`res/figur.png`): resource 1.
pub const FIGURE_SHEET: ResourceId = ResourceId(1);
/// The foes, one kind a row (`res/fiender.png`): resource 2.
pub const FOE_SHEET: ResourceId = ResourceId(2);
/// The coin turning and the heart (`res/ting.png`): resource 3.
pub const THING_SHEET: ResourceId = ResourceId(3);
/// The sheets' sizes, as the draft gives them (SPEC-8.1.2); the tests
/// tell the test host and hold the PNGs to them.
#[cfg(test)]
pub const SHEETS: [(u32, u32); 3] = [(480, 480), (448, 216), (432, 48)];

/// Pixels of a sheet a unit of the world is.
pub const UNIT: f32 = 72.0;

/// A cell of a sheet: its size and its anchor, in the sheet's pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// Width and height.
    pub size: (u16, u16),
    /// Where in the cell the thing stands, or its middle.
    pub anchor: (f32, f32),
}

/// A figure's cell.
pub const FIGURE: Cell = Cell {
    size: (80, 96),
    anchor: (40.0, 80.0),
};
/// A foe's cell.
pub const FOE: Cell = Cell {
    size: (112, 72),
    anchor: (56.0, 60.0),
};
/// A coin's or a heart's cell.
pub const THING: Cell = Cell {
    size: (48, 48),
    anchor: (24.0, 24.0),
};

/// The figure's poses, the columns of its sheet: standing, four steps of
/// a run as the swing of the feet, and in the air.
pub const STAND: u16 = 0;
/// The swing of the feet in each step of a run, columns 1 to 4.
pub const RUN_SWINGS: [f32; 4] = [-0.18, -0.06, 0.06, 0.18];
/// See [`STAND`].
pub const AIR: u16 = 5;
/// The sides the figure is seen from, the rows of its sheet: from
/// behind, behind and to the right, from the right, in front and to the
/// right, from in front. The sides to the left are these mirrored.
#[cfg(test)]
pub const SIDES: u16 = 5;
/// The walker's steps, columns of row 0 of the foes' sheet, as the swing
/// `hopp` gives its feet.
pub const WALKER_STEPS: [f32; 4] = [1.0, 0.38, -0.38, -1.0];
/// The flyer's wing beats, columns of row 2, as the lift of the tips.
pub const FLAPS: [f32; 4] = [-0.2, -0.07, 0.07, 0.2];
/// The coin's steps through half a turn, cells 0 to 7 of the things'
/// sheet; the heart is cell 8.
pub const COIN_TURNS: u16 = 8;
/// See [`COIN_TURNS`].
pub const HEART_CELL: u16 = 8;

/// `tan` of 22.5 degrees and its inverse: where one side seen ends and the
/// next begins.
const TAN_EIGHTH: f32 = 0.414_213_57;

/// The row of the figure's sheet for a figure facing `(fx, fz)`, and
/// whether it is mirrored: facing away from the eye is row 0, towards it
/// row 4, to the right row 2; to the left is the right mirrored. Without
/// trigonometry, as the rest of the page.
pub fn side(face: (f32, f32)) -> (u16, bool) {
    let (fx, fz) = face;
    let (ax, az) = (fx.abs(), fz.abs());
    let row = if ax <= az * TAN_EIGHTH {
        if fz >= 0.0 {
            0
        } else {
            4
        }
    } else if az <= ax * TAN_EIGHTH {
        2
    } else if fz >= 0.0 {
        1
    } else {
        3
    };
    (row, fx < 0.0 && row != 0 && row != 4)
}

/// The column nearest `v` among `steps`.
pub fn nearest(v: f32, steps: &[f32]) -> u16 {
    let mut best = 0;
    for (i, s) in steps.iter().enumerate() {
        if (v - s).abs() < (v - steps[best]).abs() {
            best = i;
        }
    }
    best as u16
}

/// `cos` of 1, 3, 5, ... 15 sixteenths of a half turn: the edges between
/// the coin's steps.
const COIN_EDGES: [f32; 8] = [
    0.980_785_3,
    0.831_469_6,
    0.555_570_2,
    0.195_090_3,
    -0.195_090_3,
    -0.555_570_2,
    -0.831_469_6,
    -0.980_785_3,
];

/// The coin's cell for a turn whose cosine and sine are `(cos, sin)`: a
/// turn and a half turn more look alike, so the sine is made positive,
/// and the step is how many edges the cosine is below.
pub fn coin_step(cos: f32, sin: f32) -> u16 {
    let c = if sin < 0.0 { -cos } else { cos };
    let below = COIN_EDGES.iter().filter(|e| c < **e).count() as u16;
    below % COIN_TURNS
}

/// Where the cell `col`, `row` of a sheet of `cell`s is.
pub fn source(cell: Cell, col: u16, row: u16) -> Source {
    Source::cell(col, row, cell.size.0, cell.size.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;
    use std::vec::Vec;

    extern crate std;

    /// The eight ways the figure can face, and what is drawn for each:
    /// facing away is seen from behind, towards the eye from in front,
    /// and the left is the right mirrored.
    #[test]
    fn the_side_the_figure_is_seen_from() {
        let d = core::f32::consts::FRAC_1_SQRT_2;
        let cases = [
            ((0.0, 1.0), (0, false)),
            ((d, d), (1, false)),
            ((1.0, 0.0), (2, false)),
            ((d, -d), (3, false)),
            ((0.0, -1.0), (4, false)),
            ((-d, -d), (3, true)),
            ((-1.0, 0.0), (2, true)),
            ((-d, d), (1, true)),
        ];
        for (face, want) in cases {
            assert_eq!(side(face), want, "{face:?}");
        }
        // Every row is one of the sheet's.
        for n in 0..360 {
            let a = n as f32 * core::f32::consts::PI / 180.0;
            assert!(side((a.sin(), a.cos())).0 < SIDES);
        }
    }

    /// The coin's step goes round once a half turn, one step at a time,
    /// and a turn and a half turn more look alike.
    #[test]
    fn the_coin_turns_a_step_at_a_time() {
        let mut was = coin_step(1.0, 0.0);
        assert_eq!(was, 0);
        let mut changes = 0;
        for n in 1..=720 {
            let a = n as f32 * core::f32::consts::PI / 360.0;
            let (c, s) = (a.cos(), a.sin());
            let now = coin_step(c, s);
            assert_eq!(now, coin_step(-c, -s), "a half turn on");
            if now != was {
                assert_eq!(now, (was + 1) % COIN_TURNS, "{n}");
                changes += 1;
            }
            was = now;
        }
        assert_eq!(changes, 2 * COIN_TURNS);
    }

    /// The numbers here are `res/generate.py`'s, and the sheets are as
    /// large as the draft says: a cell or an anchor that moved in one and
    /// not the other would put every sprite in the wrong place.
    #[test]
    fn the_sheets_are_what_the_script_made() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("res");
        let script = std::fs::read_to_string(root.join("generate.py")).unwrap();
        let value = |name: &str| -> String {
            let line = script
                .lines()
                .find(|l| l.starts_with(&std::format!("{name} = ")))
                .unwrap_or_else(|| panic!("{name} in generate.py"));
            String::from(line.split_once(" = ").unwrap().1)
        };
        let pair = |c: Cell| std::format!("({}, {})", c.size.0, c.size.1);
        let anchor = |c: Cell| std::format!("({}, {})", c.anchor.0, c.anchor.1);
        assert_eq!(value("UNIT"), std::format!("{UNIT:.1}"));
        assert_eq!(value("FIGURE_CELL"), pair(FIGURE));
        assert_eq!(value("ANCHOR_FIGURE"), anchor(FIGURE));
        assert_eq!(value("FOE_CELL"), pair(FOE));
        assert_eq!(value("ANCHOR_FOE"), anchor(FOE));
        assert_eq!(value("THING_CELL"), pair(THING));
        assert_eq!(value("ANCHOR_THING"), anchor(THING));
        assert_eq!(value("COIN_TURNS"), std::format!("{COIN_TURNS}"));
        assert_eq!(value("SIDES"), "[0, 45, 90, 135, 180]");
        assert_eq!(SIDES, 5);
        let list = |v: &[f32]| {
            let parts: Vec<String> = v.iter().map(|x| std::format!("{x:?}")).collect();
            std::format!("[{}]", parts.join(", "))
        };
        assert_eq!(value("WALKER_STEPS"), list(&WALKER_STEPS));
        assert_eq!(value("FLAPS"), list(&FLAPS));
        let mut poses: Vec<String> = std::vec![String::from("(0.0, False)")];
        poses.extend(RUN_SWINGS.iter().map(|s| std::format!("({s:?}, False)")));
        poses.push(std::format!("({:?}, True)", RUN_SWINGS[1]));
        assert_eq!(value("POSES"), std::format!("[{}]", poses.join(", ")));
        assert_eq!((STAND, AIR), (0, 5));
        // The PNG headers: width and height at bytes 16 to 24.
        for (name, size) in ["figur.png", "fiender.png", "ting.png"].iter().zip(SHEETS) {
            let png = std::fs::read(root.join(name)).unwrap();
            let be =
                |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
            assert_eq!((be(16), be(20)), size, "{name}");
        }
        assert_eq!(SHEETS[0], (6 * 80, 5 * 96));
        assert_eq!(SHEETS[1], (4 * 112, 3 * 72));
        assert_eq!(SHEETS[2], ((u32::from(COIN_TURNS) + 1) * 48, 48));
    }
}
