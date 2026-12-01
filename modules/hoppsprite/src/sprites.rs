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

/// The figure from eight sides in six poses (`res/figur.png`): resource 1.
pub const FIGURE_SHEET: ResourceId = ResourceId(1);
/// The foes, one kind a row (`res/fiender.png`): resource 2.
pub const FOE_SHEET: ResourceId = ResourceId(2);
/// The coin turning and the heart (`res/ting.png`): resource 3.
pub const THING_SHEET: ResourceId = ResourceId(3);
/// The sheets' sizes, as the draft gives them (SPEC-8.1.2); the tests
/// tell the test host and hold the PNGs to them.
#[cfg(test)]
pub const SHEETS: [(u32, u32); 3] = [(480, 768), (448, 216), (432, 48)];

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
    anchor: (40.0, 77.0),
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

/// How far above its feet the figure is measured: a unit is as large in
/// the window as it is there, about the middle of its height.
pub const MIDDLE: f32 = 0.6;

/// The figure's poses, the columns of its sheet: standing, four steps of
/// a run as the swing of the feet, and in the air.
pub const STAND: u16 = 0;
/// The swing of the feet in each step of a run, columns 1 to 4.
pub const RUN_SWINGS: [f32; 4] = [-0.18, -0.06, 0.06, 0.18];
/// See [`STAND`].
pub const AIR: u16 = 5;
/// The sides the figure is seen from, the rows of its sheet: facing away
/// from the eye, then each eighth of a turn to the right. Every side is
/// drawn, not mirrored: the light comes from the left, so a side to the
/// left mirrored would be lit from the right (granskning 0032:1).
#[cfg(test)]
pub const SIDES: u16 = 8;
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

/// The row of the figure's sheet for a figure facing `(fx, fz)`: facing
/// away from the eye is row 0, to the right 2, towards the eye 4, to the
/// left 6, and the rows between are the eighths between. Without
/// trigonometry, as the rest of the page.
pub fn side(face: (f32, f32)) -> u16 {
    let (fx, fz) = face;
    let (ax, az) = (fx.abs(), fz.abs());
    if ax <= az * TAN_EIGHTH {
        if fz >= 0.0 {
            0
        } else {
            4
        }
    } else if az <= ax * TAN_EIGHTH {
        if fx >= 0.0 {
            2
        } else {
            6
        }
    } else {
        match (fx > 0.0, fz > 0.0) {
            (true, true) => 1,
            (true, false) => 3,
            (false, false) => 5,
            (false, true) => 7,
        }
    }
}

/// How tall the figure is against its height standing, squashed to
/// `tall` as it lands: Hopp squashes the body and keeps the feet, the
/// head and the antenna (`figure` in `hopp`'s `actors.rs`), so of the
/// figure's 1.135 units only the body's 0.38 shrink.
pub fn squashed(tall: f32) -> f32 {
    (0.755 + 0.38 * tall) / 1.135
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

    /// The eight ways the figure can face, and the row drawn for each:
    /// facing away is row 0, and each eighth of a turn to the right the
    /// next; and the row for any way it faces is the nearest eighth.
    #[test]
    fn the_side_the_figure_is_seen_from() {
        let d = core::f32::consts::FRAC_1_SQRT_2;
        let cases = [
            ((0.0, 1.0), 0),
            ((d, d), 1),
            ((1.0, 0.0), 2),
            ((d, -d), 3),
            ((0.0, -1.0), 4),
            ((-d, -d), 5),
            ((-1.0, 0.0), 6),
            ((-d, d), 7),
        ];
        for (face, want) in cases {
            assert_eq!(side(face), want, "{face:?}");
        }
        for n in 0..3600 {
            let deg = n as f32 / 10.0;
            let a = deg * core::f32::consts::PI / 180.0;
            let nearest = ((deg + 22.5) / 45.0) as u16 % SIDES;
            // Within a hair of an edge either side will do.
            let edge = ((deg + 22.5) % 45.0).min(45.0 - (deg + 22.5) % 45.0) < 0.01;
            if !edge {
                assert_eq!(side((a.sin(), a.cos())), nearest, "{deg} degrees");
            }
        }
    }

    /// Squashed, the figure loses height only in its body, as in `hopp`.
    #[test]
    fn the_figure_squashes_as_hopp_does() {
        assert_eq!(squashed(1.0), 1.0);
        // Hopp's head top with the antenna: 0.14 + 0.38 t + 0.36 + 0.255.
        for t in [0.6f32, 0.75, 0.9] {
            let hopp = (0.14 + 0.38 * t + 0.36 + 0.255) / 1.135;
            assert!((squashed(t) - hopp).abs() < 1.0e-6);
            assert!(squashed(t) > t, "less than the whole image would");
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
        assert_eq!(value("SIDES"), "[0, 45, 90, 135, 180, 225, 270, 315]");
        assert_eq!(SIDES, 8);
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
        assert_eq!(SHEETS[0], (6 * 80, u32::from(SIDES) * 96));
        // The ids are the draft's order of its resources (SPEC-4.5.1), and
        // the sizes it gives are these: a sheet numbered wrong would draw
        // nothing, which the test host would not see (granskning 0032:12).
        let draft = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../conformance/manifests/hoppsprite.json"),
        )
        .unwrap();
        let listed: Vec<&str> = draft
            .split("\"path\": \"")
            .skip(1)
            .map(|rest| rest.split('"').next().unwrap())
            .collect();
        let sheets = [
            (FIGURE_SHEET, "figur.png"),
            (FOE_SHEET, "fiender.png"),
            (THING_SHEET, "ting.png"),
        ];
        assert_eq!(listed.len(), sheets.len(), "{listed:?}");
        for (n, (id, file)) in sheets.iter().enumerate() {
            assert_eq!(usize::from(id.0), n + 1, "{file}");
            assert!(
                listed[n].ends_with(&std::format!("res/{file}")),
                "{listed:?}"
            );
            let size = SHEETS[n];
            let declared = std::format!("\"w\": {}, \"h\": {}", size.0, size.1);
            let entry = draft.split("\"path\": \"").nth(n + 1).unwrap();
            assert!(
                entry.split('}').next().unwrap().contains(&declared),
                "{file}: {declared}"
            );
        }
        assert_eq!(SHEETS[1], (4 * 112, 3 * 72));
        assert_eq!(SHEETS[2], ((u32::from(COIN_TURNS) + 1) * 48, 48));
    }
}
