//! What each weapon and knife is made of: boxes and round bars, in
//! metres, the grip at the origin and the barrel or blade along +z, y up.
//! The page builds its models of them (`models::weapon`, `models::knife`)
//! and draws the picture in the shop from them, from the side
//! ([`side`]), so that the two cannot differ.

use alloc::vec::Vec;
use arena_rules::weapons::{self, blade};

pub type Rgb = [u8; 3];

/// One piece of a weapon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    /// A box about its middle `c`, `s` across, tilted by `tilt` radians
    /// about the x axis: a positive tilt raises its front (+z) end.
    Block {
        c: [f32; 3],
        s: [f32; 3],
        tilt: f32,
        col: Rgb,
    },
    /// A round bar along z from `z0` to `z1`, `r` thick, about (`x`, `y`).
    Bar {
        x: f32,
        y: f32,
        z0: f32,
        z1: f32,
        r: f32,
        col: Rgb,
    },
}

fn block(out: &mut Vec<Piece>, c: [f32; 3], s: [f32; 3], col: Rgb) {
    out.push(Piece::Block {
        c,
        s,
        tilt: 0.0,
        col,
    });
}

fn tilted(out: &mut Vec<Piece>, c: [f32; 3], s: [f32; 3], tilt: f32, col: Rgb) {
    out.push(Piece::Block { c, s, tilt, col });
}

#[allow(clippy::too_many_arguments)]
fn bar(out: &mut Vec<Piece>, x: f32, y: f32, z0: f32, z1: f32, r: f32, col: Rgb) {
    out.push(Piece::Bar {
        x,
        y,
        z0,
        z1,
        r,
        col,
    });
}

const STEEL: Rgb = [112, 116, 122];
const WOOD: Rgb = [146, 98, 60];
const BLACK: Rgb = [58, 60, 64];
const DARK: Rgb = [84, 88, 94];
const BRIGHT: Rgb = [206, 210, 216];
const BRASS: Rgb = [198, 160, 78];

/// A trigger guard under a gun's body, from `z0` back to `z1` (its
/// front and back), hanging from `top` down by `deep`, with the trigger
/// in it: a loop, not a plate, so that the light comes through it.
fn guard(out: &mut Vec<Piece>, top: f32, deep: f32, z0: f32, z1: f32, col: Rgb) {
    let low = top - deep;
    block(
        out,
        [0.0, low, (z0 + z1) / 2.0],
        [0.008, 0.005, z0 - z1],
        col,
    );
    tilted(
        out,
        [0.0, low + deep / 2.0, z0 - 0.003],
        [0.008, deep, 0.005],
        -0.25,
        col,
    );
    // The trigger, curved back.
    tilted(
        out,
        [0.0, top - deep * 0.42, z1 + (z0 - z1) * 0.45],
        [0.006, deep * 0.7, 0.006],
        0.35,
        BLACK,
    );
}

/// Grooves across both sides of a slide or a receiver, `n` of them from
/// `z0` on, `gap` apart, at height `y` and `high` tall, on a body `wide`
/// across.
#[allow(clippy::too_many_arguments)]
fn grooves(
    out: &mut Vec<Piece>,
    wide: f32,
    y: f32,
    high: f32,
    z0: f32,
    gap: f32,
    n: usize,
    col: Rgb,
) {
    for k in 0..n {
        for side in [-1.0f32, 1.0] {
            block(
                out,
                [side * (wide / 2.0 + 0.0004), y, z0 + k as f32 * gap],
                [0.0016, high, gap * 0.4],
                col,
            );
        }
    }
}

/// A rail on top of a long gun from `z0` to `z1` at height `y`: a bar
/// with its teeth.
fn rail(out: &mut Vec<Piece>, y: f32, z0: f32, z1: f32) {
    block(
        out,
        [0.0, y, (z0 + z1) / 2.0],
        [0.02, 0.008, z1 - z0],
        BLACK,
    );
    let n = ((z1 - z0) / 0.012) as usize;
    for k in 0..n {
        block(
            out,
            [0.0, y + 0.006, z0 + 0.006 + k as f32 * 0.012],
            [0.022, 0.004, 0.006],
            BLACK,
        );
    }
}

/// The point of a blade `high` high whose end is at `end`: its back
/// falls and its edge rises to it over `long`.
fn point(out: &mut Vec<Piece>, end: [f32; 3], high: f32, long: f32, col: Rgb) {
    let c = [end[0], end[1], end[2] + long / 2.0 - 0.004];
    let tilt = libm::atanf(high / 2.0 / long);
    let s = [0.005, high / 2.0, long];
    tilted(out, [c[0], c[1] + high / 4.0, c[2]], s, -tilt, col);
    tilted(out, [c[0], c[1] - high / 4.0, c[2]], s, tilt, col);
    // What is between the two at the back.
    block(
        out,
        [c[0], c[1], end[2] + long / 4.0],
        [0.005, high / 2.0, long / 2.0],
        col,
    );
}

/// The pieces of weapon `id` of the rules; the knife's is the one every
/// figure has ([`knife`] for the others).
pub fn weapon(id: u8) -> Vec<Piece> {
    let mut m = Vec::new();
    let m = &mut m;
    match id {
        weapons::KNIFE => return knife(0),
        // Pistols: a grip, a slide over a frame, a guard, sights. They
        // are told apart at a glance: the pistol has a sand-coloured frame
        // and grip under a black slide; the heavy one is longer, with a
        // bright steel slide over a black frame and grips of wood.
        weapons::PISTOL | weapons::HEAVY_PISTOL => {
            let heavy = id == weapons::HEAVY_PISTOL;
            let long = if heavy { 1.28 } else { 1.0 };
            let sand: Rgb = [178, 150, 104];
            let bright: Rgb = [196, 200, 206];
            let (grip, frame, slide) = if heavy {
                (WOOD, BLACK, bright)
            } else {
                (sand, sand, [44, 46, 50])
            };
            block(m, [0.0, -0.055, -0.012], [0.03, 0.11, 0.05], grip);
            if heavy {
                // The grip's panels of wood on a black frame.
                block(m, [0.0, -0.055, -0.012], [0.024, 0.112, 0.052], BLACK);
                block(m, [0.0, -0.058, -0.012], [0.033, 0.09, 0.042], WOOD);
            }
            block(m, [0.0, 0.0, 0.05 * long], [0.03, 0.03, 0.17 * long], frame);
            block(
                m,
                [0.0, 0.026, 0.055 * long],
                [0.034, 0.03, 0.2 * long],
                slide,
            );
            bar(m, 0.0, 0.026, 0.14 * long, 0.165 * long, 0.009, BLACK);
            guard(m, -0.014, 0.03, 0.07, 0.012, frame);
            block(m, [0.0, 0.046, 0.14 * long], [0.006, 0.01, 0.012], BLACK);
            block(m, [0.0, 0.046, -0.03], [0.02, 0.01, 0.01], BLACK);
            // Grooves at the back of the slide to pull it by, the port the
            // cases fly from, and the magazine's foot under the grip.
            grooves(m, 0.034, 0.026, 0.022, -0.036, 0.0065, 5, BLACK);
            block(
                m,
                [0.0175, 0.032, 0.055 * long],
                [0.002, 0.014, 0.04],
                BLACK,
            );
            block(m, [0.0, -0.113, -0.012], [0.033, 0.008, 0.054], BLACK);
        }
        // The machine pistol: a box of a body, a long magazine, a short
        // barrel, a folding stock, a sight rail.
        weapons::SMG => {
            block(m, [0.0, 0.02, 0.08], [0.048, 0.07, 0.3], DARK);
            block(m, [0.0, -0.09, 0.07], [0.028, 0.17, 0.04], BLACK);
            block(m, [0.0, -0.05, -0.03], [0.03, 0.09, 0.045], BLACK);
            bar(m, 0.0, 0.03, 0.23, 0.36, 0.012, BLACK);
            rail(m, 0.06, -0.01, 0.2);
            guard(m, -0.015, 0.03, 0.03, -0.01, BLACK);
            grooves(m, 0.048, 0.03, 0.03, 0.14, 0.01, 4, BLACK);
            block(m, [0.0, 0.02, -0.16], [0.02, 0.02, 0.2], STEEL);
            block(m, [0.0, -0.01, -0.26], [0.03, 0.09, 0.02], STEEL);
        }
        // The shotgun: a long barrel over a magazine tube, a pump, a
        // receiver, a wooden stock.
        weapons::SHOTGUN => {
            bar(m, 0.0, 0.035, 0.05, 0.62, 0.014, DARK);
            bar(m, 0.0, 0.006, 0.05, 0.5, 0.013, STEEL);
            block(m, [0.0, 0.004, 0.26], [0.044, 0.044, 0.17], WOOD);
            grooves(m, 0.044, 0.004, 0.03, 0.2, 0.016, 8, [100, 66, 40]);
            block(m, [0.0, 0.016, -0.03], [0.044, 0.075, 0.2], DARK);
            guard(m, -0.021, 0.03, 0.02, -0.04, BLACK);
            block(m, [0.0225, 0.03, -0.01], [0.002, 0.02, 0.06], BLACK);
            block(m, [0.0, -0.04, -0.07], [0.028, 0.07, 0.04], BLACK);
            block(m, [0.0, -0.012, -0.26], [0.04, 0.085, 0.27], WOOD);
            block(m, [0.0, -0.03, -0.39], [0.042, 0.11, 0.02], BLACK);
        }
        // The carbine: a body, a barrel with a sight, a wooden handguard,
        // a curved magazine, a grip, a wooden stock.
        weapons::RIFLE => {
            block(m, [0.0, 0.02, 0.04], [0.046, 0.075, 0.32], DARK);
            bar(m, 0.0, 0.03, 0.2, 0.62, 0.011, BLACK);
            block(m, [0.0, 0.022, 0.3], [0.05, 0.055, 0.2], WOOD);
            block(m, [0.0, 0.07, 0.52], [0.008, 0.04, 0.012], BLACK);
            // The gas tube over the barrel, the cover's ribs, the guard.
            bar(m, 0.0, 0.056, 0.2, 0.5, 0.007, DARK);
            grooves(m, 0.046, 0.03, 0.03, -0.08, 0.012, 3, BLACK);
            guard(m, -0.0175, 0.03, 0.04, -0.03, BLACK);
            block(m, [0.0, -0.075, 0.1], [0.03, 0.12, 0.055], BLACK);
            block(m, [0.0, -0.15, 0.125], [0.03, 0.06, 0.05], BLACK);
            block(m, [0.0, -0.05, -0.06], [0.03, 0.1, 0.04], BLACK);
            block(m, [0.0, 0.0, -0.26], [0.04, 0.09, 0.26], WOOD);
            block(m, [0.0, 0.068, 0.0], [0.016, 0.022, 0.05], BLACK);
        }
        // The heavy rifle: a long barrel with a brake, a scope on rings,
        // a magazine, a stock with a cheek rest.
        weapons::SNIPER => {
            let green: Rgb = [66, 80, 62];
            block(m, [0.0, 0.02, 0.05], [0.05, 0.075, 0.4], green);
            bar(m, 0.0, 0.03, 0.25, 0.86, 0.012, BLACK);
            bar(m, 0.0, 0.03, 0.82, 0.9, 0.019, BLACK);
            bar(m, 0.0, 0.105, -0.1, 0.24, 0.022, BLACK);
            bar(m, 0.0, 0.105, 0.22, 0.28, 0.03, BLACK);
            bar(m, 0.0, 0.105, -0.14, -0.09, 0.027, BLACK);
            block(m, [0.0, 0.07, 0.0], [0.014, 0.03, 0.02], BLACK);
            block(m, [0.0, 0.07, 0.15], [0.014, 0.03, 0.02], BLACK);
            guard(m, -0.0175, 0.032, 0.0, -0.06, BLACK);
            grooves(m, 0.05, 0.02, 0.05, 0.16, 0.014, 5, [52, 64, 50]);
            block(m, [0.0, -0.07, 0.08], [0.032, 0.1, 0.07], BLACK);
            block(m, [0.0, -0.05, -0.08], [0.03, 0.1, 0.04], BLACK);
            block(m, [0.0, 0.0, -0.3], [0.046, 0.11, 0.3], green);
            block(m, [0.0, 0.06, -0.26], [0.04, 0.03, 0.14], green);
        }
        // The revolver: a grip of wood raked back, a black frame, the
        // cylinder of steel, a long barrel over its lug, the hammer.
        weapons::REVOLVER => {
            tilted(m, [0.0, -0.058, -0.022], [0.032, 0.1, 0.044], -0.28, WOOD);
            block(m, [0.0, 0.006, 0.025], [0.03, 0.046, 0.09], BLACK);
            bar(m, 0.0, 0.012, 0.0, 0.058, 0.024, STEEL);
            bar(m, 0.0, 0.03, 0.058, 0.23, 0.01, DARK);
            block(m, [0.0, 0.014, 0.14], [0.02, 0.016, 0.16], DARK);
            block(m, [0.0, 0.042, -0.024], [0.01, 0.02, 0.016], BLACK);
            guard(m, -0.017, 0.028, 0.05, 0.004, BLACK);
            grooves(m, 0.048, 0.012, 0.03, 0.006, 0.0115, 5, DARK);
            block(m, [0.0, 0.046, 0.215], [0.006, 0.012, 0.012], BLACK);
        }
        // The automatic rifle: black, with a sand-coloured handguard and
        // stock; a rail on top with sights, a flash hider, a straight
        // magazine.
        weapons::AUTO_RIFLE => {
            let tan: Rgb = [156, 134, 98];
            block(m, [0.0, 0.02, 0.04], [0.044, 0.07, 0.32], BLACK);
            block(m, [0.0, 0.022, 0.3], [0.05, 0.056, 0.22], tan);
            bar(m, 0.0, 0.03, 0.2, 0.64, 0.01, BLACK);
            bar(m, 0.0, 0.03, 0.62, 0.68, 0.014, DARK);
            rail(m, 0.062, -0.09, 0.33);
            guard(m, -0.015, 0.032, 0.04, -0.03, BLACK);
            grooves(m, 0.05, 0.022, 0.036, 0.22, 0.02, 8, [126, 108, 80]);
            block(m, [0.0, 0.084, -0.06], [0.02, 0.024, 0.03], BLACK);
            block(m, [0.0, 0.086, 0.38], [0.008, 0.026, 0.014], BLACK);
            tilted(m, [0.0, -0.085, 0.11], [0.026, 0.13, 0.05], 0.16, DARK);
            tilted(m, [0.0, -0.05, -0.06], [0.03, 0.1, 0.04], -0.3, BLACK);
            bar(m, 0.0, 0.02, -0.28, -0.1, 0.014, BLACK);
            block(m, [0.0, -0.002, -0.3], [0.042, 0.09, 0.15], tan);
        }
        // The light machine gun: a big body, a long barrel in a shroud, a
        // box of rounds under it, a handle, a folded bipod, a stock.
        weapons::LMG => {
            let olive: Rgb = [72, 84, 58];
            block(m, [0.0, 0.02, 0.02], [0.06, 0.09, 0.4], DARK);
            block(m, [0.0, 0.074, 0.02], [0.05, 0.02, 0.2], BLACK);
            bar(m, 0.0, 0.03, 0.22, 0.52, 0.024, STEEL);
            bar(m, 0.0, 0.03, 0.2, 0.8, 0.013, BLACK);
            bar(m, 0.0, 0.03, 0.78, 0.84, 0.018, BLACK);
            block(m, [0.0, 0.1, 0.25], [0.012, 0.02, 0.12], BLACK);
            guard(m, -0.025, 0.032, 0.0, -0.065, BLACK);
            grooves(m, 0.06, 0.03, 0.04, -0.12, 0.016, 4, BLACK);
            block(m, [0.0, -0.09, 0.06], [0.09, 0.1, 0.13], olive);
            block(m, [0.0, 0.0, 0.66], [0.03, 0.012, 0.2], BLACK);
            tilted(m, [0.0, -0.06, -0.08], [0.03, 0.1, 0.04], -0.3, BLACK);
            block(m, [0.0, 0.0, -0.32], [0.05, 0.1, 0.26], BLACK);
        }
        // The hunting rifle: a long stock and forend of wood, a slim
        // barrel, a scope on rings, a bolt with its knob, a short
        // magazine.
        weapons::HUNTER => {
            block(m, [0.0, -0.01, -0.22], [0.04, 0.085, 0.34], WOOD);
            tilted(m, [0.0, -0.045, -0.05], [0.032, 0.08, 0.05], -0.35, WOOD);
            block(m, [0.0, 0.012, 0.22], [0.04, 0.04, 0.36], WOOD);
            bar(m, 0.0, 0.026, -0.06, 0.12, 0.018, STEEL);
            bar(m, 0.0, 0.03, 0.1, 0.84, 0.009, BLACK);
            bar(m, 0.0, 0.088, -0.08, 0.2, 0.017, BLACK);
            bar(m, 0.0, 0.088, 0.2, 0.27, 0.024, BLACK);
            bar(m, 0.0, 0.088, -0.13, -0.08, 0.021, BLACK);
            block(m, [0.0, 0.058, -0.02], [0.012, 0.03, 0.016], BLACK);
            block(m, [0.0, 0.058, 0.14], [0.012, 0.03, 0.016], BLACK);
            block(m, [0.03, 0.026, -0.04], [0.04, 0.01, 0.01], STEEL);
            block(m, [0.05, 0.026, -0.04], [0.016, 0.016, 0.016], BLACK);
            block(m, [0.0, -0.035, 0.07], [0.026, 0.04, 0.06], BLACK);
            guard(m, -0.052, 0.026, 0.03, -0.025, BLACK);
        }
        // The grenade launcher: a short fat barrel over a drum of four
        // rounds, a frame with a raked grip, a fore-grip under the barrel,
        // a folding stock, a ladder sight; olive and black.
        weapons::LAUNCHER => {
            let olive: Rgb = [78, 90, 62];
            // The barrel and its muzzle, the drum behind it.
            bar(m, 0.0, 0.05, 0.1, 0.42, 0.03, BLACK);
            bar(m, 0.0, 0.05, 0.38, 0.42, 0.034, DARK);
            bar(m, 0.0, 0.03, 0.0, 0.11, 0.058, olive);
            grooves(m, 0.09, 0.02, 0.01, 0.1, 0.016, 4, BLACK);
            bar(m, 0.0, 0.03, -0.012, 0.0, 0.03, STEEL);
            // The frame, the raked grip, the guard and trigger.
            block(m, [0.0, 0.0, -0.06], [0.04, 0.05, 0.12], BLACK);
            tilted(m, [0.0, -0.06, -0.06], [0.032, 0.1, 0.044], -0.3, BLACK);
            guard(m, -0.025, 0.03, -0.02, -0.08, BLACK);
            // The fore-end under the barrel, along it, for the other hand
            // (granskning 0086, fynd 5).
            block(m, [0.0, 0.0, 0.24], [0.044, 0.04, 0.18], olive);
            // The ladder sight and the front post.
            block(m, [0.0, 0.098, 0.04], [0.03, 0.028, 0.02], BLACK);
            block(m, [0.0, 0.112, 0.04], [0.024, 0.006, 0.016], olive);
            block(m, [0.0, 0.092, 0.39], [0.006, 0.024, 0.008], BLACK);
            // The stock, folded out: two bars and a butt.
            bar(m, 0.022, 0.0, -0.36, -0.1, 0.008, BLACK);
            bar(m, -0.022, 0.0, -0.36, -0.1, 0.008, BLACK);
            block(m, [0.0, -0.02, -0.37], [0.03, 0.12, 0.02], olive);
        }
        // The infiltrators' silenced pistol (Arena 25): the pistol all
        // black, a long can on its muzzle.
        weapons::SILENCED => {
            let matt: Rgb = [40, 42, 46];
            block(m, [0.0, -0.055, -0.012], [0.03, 0.11, 0.05], matt);
            block(m, [0.0, 0.0, 0.05], [0.03, 0.03, 0.17], matt);
            block(m, [0.0, 0.026, 0.055], [0.034, 0.03, 0.2], BLACK);
            guard(m, -0.014, 0.03, 0.07, 0.012, matt);
            block(m, [0.0, 0.046, -0.03], [0.02, 0.01, 0.01], BLACK);
            grooves(m, 0.034, 0.026, 0.022, -0.036, 0.0065, 5, matt);
            block(m, [0.0, -0.113, -0.012], [0.033, 0.008, 0.054], BLACK);
            // The can: a tube twice the slide's length, rings at its ends.
            bar(m, 0.0, 0.026, 0.15, 0.36, 0.019, matt);
            bar(m, 0.0, 0.026, 0.15, 0.17, 0.021, DARK);
            bar(m, 0.0, 0.026, 0.34, 0.36, 0.021, DARK);
        }
        // The barbarians' battle axe (Arena 25): a haft of dark wood bound
        // with leather, a broad bearded head with a bright edge, a spike
        // behind it.
        weapons::AXE => {
            let haft: Rgb = [92, 62, 40];
            let leather: Rgb = [70, 44, 30];
            let iron: Rgb = [92, 96, 102];
            block(m, [0.0, 0.0, 0.13], [0.03, 0.034, 0.5], haft);
            block(m, [0.0, 0.0, 0.0], [0.034, 0.038, 0.12], leather);
            block(m, [0.0, 0.0, -0.12], [0.038, 0.042, 0.024], iron);
            // The head: its socket round the haft, the blade below, the
            // bright edge at its foot, and the spike above.
            block(m, [0.0, 0.0, 0.34], [0.04, 0.05, 0.06], iron);
            block(m, [0.0, -0.075, 0.34], [0.014, 0.1, 0.07], iron);
            block(m, [0.0, -0.125, 0.34], [0.016, 0.04, 0.13], iron);
            block(m, [0.0, -0.15, 0.34], [0.008, 0.016, 0.15], BRIGHT);
            point(m, [0.0, 0.06, 0.34], 0.03, 0.05, iron);
        }
        // The mages' staff (Arena 25): a long crooked staff of pale wood,
        // wound with bronze, a crystal held in a claw at its head that
        // glows.
        weapons::STAFF => {
            let ash: Rgb = [176, 150, 112];
            let bronze: Rgb = [170, 120, 60];
            let glow: Rgb = [150, 120, 255];
            bar(m, 0.0, 0.0, -0.3, 0.42, 0.016, ash);
            bar(m, 0.0, 0.0, -0.02, 0.02, 0.019, bronze);
            bar(m, 0.0, 0.0, 0.2, 0.23, 0.019, bronze);
            bar(m, 0.0, 0.0, 0.4, 0.43, 0.021, bronze);
            block(m, [0.014, 0.0, 0.47], [0.006, 0.006, 0.08], bronze);
            block(m, [-0.014, 0.0, 0.47], [0.006, 0.006, 0.08], bronze);
            block(m, [0.0, 0.014, 0.47], [0.006, 0.006, 0.08], bronze);
            block(m, [0.0, 0.0, 0.5], [0.03, 0.03, 0.05], glow);
            point(m, [0.0, 0.0, 0.53], 0.03, 0.03, glow);
        }
        // The cyborgs' rail gun (Arena 25): a long white body, two rails
        // along it with blue coils between, a battery under it, a grip
        // and a short stock.
        weapons::RAIL => {
            let white: Rgb = [214, 218, 224];
            let blue: Rgb = [70, 150, 240];
            block(m, [0.0, 0.02, 0.06], [0.05, 0.07, 0.34], white);
            block(m, [0.016, 0.03, 0.4], [0.012, 0.03, 0.42], DARK);
            block(m, [-0.016, 0.03, 0.4], [0.012, 0.03, 0.42], DARK);
            for k in 0..4 {
                block(
                    m,
                    [0.0, 0.03, 0.3 + 0.08 * k as f32],
                    [0.02, 0.022, 0.03],
                    blue,
                );
            }
            block(m, [0.0, -0.045, 0.08], [0.04, 0.05, 0.12], DARK);
            block(m, [0.0, -0.04, 0.0], [0.02, 0.012, 0.03], blue);
            tilted(m, [0.0, -0.06, -0.06], [0.03, 0.1, 0.04], -0.3, BLACK);
            guard(m, -0.025, 0.03, -0.02, -0.08, BLACK);
            block(m, [0.0, 0.09, 0.08], [0.02, 0.02, 0.12], BLACK);
            block(m, [0.0, 0.0, -0.24], [0.04, 0.09, 0.2], white);
        }
        _ => return knife(0),
    }
    core::mem::take(m)
}

/// Where the trigger hand closes round gun `id`'s grip: the middle of
/// the grip where the hand's middle finger goes, in the weapon's frame,
/// and how far the grip is raked back (as [`Piece::Block`]'s tilt).
pub fn grip(id: u8) -> ([f32; 3], f32) {
    match id {
        weapons::PISTOL | weapons::HEAVY_PISTOL => ([0.0, -0.058, -0.012], 0.0),
        weapons::REVOLVER => ([0.0, -0.056, -0.02], -0.28),
        weapons::SMG => ([0.0, -0.054, -0.03], 0.0),
        weapons::SHOTGUN => ([0.0, -0.046, -0.07], 0.0),
        weapons::SNIPER => ([0.0, -0.054, -0.08], 0.0),
        weapons::AUTO_RIFLE => ([0.0, -0.054, -0.06], -0.3),
        weapons::LMG => ([0.0, -0.064, -0.08], -0.3),
        weapons::HUNTER => ([0.0, -0.046, -0.05], -0.35),
        weapons::LAUNCHER | weapons::RAIL => ([0.0, -0.058, -0.056], -0.3),
        weapons::SILENCED => ([0.0, -0.058, -0.012], 0.0),
        weapons::STAFF => ([0.0, 0.0, -0.02], 0.0),
        _ => ([0.0, -0.054, -0.06], 0.0),
    }
}

/// Where the other hand closes round long gun `id`, under its fore-end
/// or pump, in the weapon's frame.
pub fn fore(id: u8) -> [f32; 3] {
    match id {
        weapons::SMG => [0.0, 0.0, 0.17],
        weapons::SHOTGUN => [0.0, 0.0, 0.26],
        weapons::SNIPER => [0.0, 0.0, 0.2],
        weapons::LMG => [0.0, 0.03, 0.26],
        weapons::HUNTER => [0.0, 0.008, 0.22],
        weapons::LAUNCHER => [0.0, 0.0, 0.26],
        weapons::RAIL => [0.0, -0.01, 0.12],
        weapons::STAFF => [0.0, 0.0, 0.22],
        _ => [0.0, 0.016, 0.26],
    }
}

/// The pieces of knife `make` (`weapons::blade`).
pub fn knife(make: u8) -> Vec<Piece> {
    let mut m = Vec::new();
    let m = &mut m;
    match usize::from(make).min(blade::KINDS - 1) {
        // The folding knife: scales of dark wood between brass bolsters,
        // a slim blade with a dropped point, a stud to open it by.
        1 => {
            let walnut: Rgb = [104, 64, 38];
            block(m, [0.0, 0.0, 0.0], [0.026, 0.03, 0.11], walnut);
            block(m, [0.0, 0.0, 0.06], [0.028, 0.032, 0.012], BRASS);
            block(m, [0.0, 0.0, -0.057], [0.028, 0.032, 0.01], BRASS);
            block(m, [0.0, 0.004, 0.118], [0.005, 0.03, 0.104], BRIGHT);
            point(m, [0.0, 0.004, 0.17], 0.03, 0.045, BRIGHT);
            block(m, [0.006, 0.017, 0.076], [0.006, 0.006, 0.006], BRASS);
        }
        // The hunting knife: a handle of bone with dark spacers, a brass
        // guard and pommel, a broad blade with a groove and a clipped
        // point.
        2 => {
            let bone: Rgb = [224, 212, 182];
            block(m, [0.0, 0.0, 0.0], [0.03, 0.036, 0.12], bone);
            block(m, [0.0, 0.0, 0.03], [0.031, 0.037, 0.006], BLACK);
            block(m, [0.0, 0.0, -0.03], [0.031, 0.037, 0.006], BLACK);
            block(m, [0.0, 0.0, -0.066], [0.034, 0.04, 0.012], BRASS);
            block(m, [0.0, 0.0, 0.066], [0.014, 0.07, 0.012], BRASS);
            block(m, [0.0, 0.004, 0.15], [0.006, 0.042, 0.16], BRIGHT);
            block(m, [0.0, 0.012, 0.14], [0.0068, 0.006, 0.11], STEEL);
            point(m, [0.0, 0.004, 0.23], 0.042, 0.06, BRIGHT);
        }
        // The curved knife: a black handle with a red stripe and a brass
        // ring at its end for a finger; a blade that bends down to its
        // point like a claw.
        3 => {
            let red: Rgb = [150, 36, 34];
            tilted(
                m,
                [0.0, 0.0, 0.0],
                [0.028, 0.032, 0.1],
                CURVED_HANDLE,
                BLACK,
            );
            tilted(m, [0.0, 0.0, 0.0], [0.03, 0.005, 0.1], CURVED_HANDLE, red);
            block(m, [0.0, -0.012, -0.068], [0.012, 0.008, 0.036], BRASS);
            block(m, [0.0, -0.044, -0.068], [0.012, 0.008, 0.036], BRASS);
            block(m, [0.0, -0.028, -0.086], [0.012, 0.04, 0.008], BRASS);
            block(m, [0.0, -0.028, -0.05], [0.012, 0.04, 0.008], BRASS);
            // The blade in pieces along a bend, each a little longer than
            // its share so that they meet.
            let mut at = [0.0f32, 0.01, 0.049];
            let pieces = [
                (0.04, 0.03),
                (0.04, 0.027),
                (0.038, 0.023),
                (0.034, 0.018),
                (0.03, 0.011),
            ];
            for (k, (len, high)) in pieces.into_iter().enumerate() {
                let a = -0.12 - 0.3 * k as f32;
                let (sn, cs) = (libm::sinf(a), libm::cosf(a));
                let c = [0.0, at[1] + len / 2.0 * sn, at[2] + len / 2.0 * cs];
                tilted(m, c, [0.005, high, len * 1.2], a, BRIGHT);
                at = [0.0, at[1] + len * sn, at[2] + len * cs];
            }
        }
        // The dagger: a grip wound with dark leather between steel rings,
        // a round pommel, a long cross guard, and a blade with two edges
        // and a ridge down its middle to a point in line with the grip.
        4 => {
            let leather: Rgb = [74, 48, 32];
            block(m, [0.0, 0.0, 0.0], [0.026, 0.03, 0.1], leather);
            for z in [-0.03f32, 0.0, 0.03] {
                block(m, [0.0, 0.0, z], [0.028, 0.032, 0.006], DARK);
            }
            block(m, [0.0, 0.0, -0.06], [0.034, 0.034, 0.022], BRIGHT);
            block(m, [0.0, 0.0, 0.058], [0.014, 0.088, 0.012], STEEL);
            block(m, [0.0, 0.04, 0.058], [0.016, 0.012, 0.016], BRIGHT);
            block(m, [0.0, -0.04, 0.058], [0.016, 0.012, 0.016], BRIGHT);
            block(m, [0.0, 0.0, 0.135], [0.006, 0.036, 0.14], BRIGHT);
            block(m, [0.0, 0.0, 0.13], [0.0072, 0.005, 0.13], STEEL);
            point(m, [0.0, 0.0, 0.205], 0.036, 0.055, BRIGHT);
        }
        // The bayonet: an olive handle with grooves across it, a pommel
        // with its catch, a guard with the ring that goes over a muzzle,
        // and a dark blade with teeth along its back and a bright edge.
        5 => {
            let olive: Rgb = [92, 100, 62];
            let coat: Rgb = [70, 72, 78];
            block(m, [0.0, 0.0, 0.0], [0.03, 0.034, 0.11], olive);
            for z in [-0.032f32, -0.012, 0.008, 0.028] {
                block(m, [0.0, 0.0, z], [0.031, 0.035, 0.004], [62, 68, 42]);
            }
            block(m, [0.0, 0.0, -0.064], [0.034, 0.038, 0.018], DARK);
            block(m, [0.0, 0.018, -0.064], [0.012, 0.008, 0.01], BRIGHT);
            block(m, [0.0, 0.0, 0.062], [0.014, 0.07, 0.012], DARK);
            bar(m, 0.0, 0.046, 0.054, 0.07, 0.013, STEEL);
            block(m, [0.0, -0.002, 0.14], [0.006, 0.034, 0.15], coat);
            block(m, [0.0, -0.016, 0.14], [0.0065, 0.006, 0.14], BRIGHT);
            for k in 0..6 {
                let z = 0.09 + k as f32 * 0.016;
                tilted(m, [0.0, 0.016, z], [0.0062, 0.008, 0.012], 0.6, coat);
            }
            point(m, [0.0, -0.002, 0.215], 0.034, 0.045, coat);
            block(m, [0.0, -0.016, 0.222], [0.0065, 0.005, 0.03], BRIGHT);
        }
        // The machete: a black grip with orange inlays and a lip, and a
        // long blade that widens towards its end, a bright edge along it.
        6 => {
            let rubber: Rgb = [40, 40, 44];
            let orange: Rgb = [214, 112, 40];
            block(m, [0.0, 0.0, 0.0], [0.03, 0.036, 0.12], rubber);
            block(m, [0.0, 0.0, -0.02], [0.032, 0.01, 0.05], orange);
            block(m, [0.0, 0.0, 0.03], [0.032, 0.01, 0.02], orange);
            block(m, [0.0, -0.004, 0.064], [0.034, 0.048, 0.01], rubber);
            let blade: Rgb = [100, 104, 110];
            block(m, [0.0, -0.004, 0.15], [0.005, 0.048, 0.17], blade);
            block(m, [0.0, -0.008, 0.265], [0.005, 0.058, 0.07], blade);
            block(m, [0.0, -0.032, 0.19], [0.0055, 0.008, 0.24], BRIGHT);
            point(m, [0.0, -0.008, 0.295], 0.058, 0.04, blade);
            block(m, [0.0, 0.016, 0.15], [0.0055, 0.004, 0.16], STEEL);
        }
        // The butterfly knife: its handles and its blade
        // ([`butterfly`]).
        7 => {
            m.extend(butterfly(false));
            m.extend(butterfly(true));
        }
        // The knife every figure has: a handle, a guard and a blade.
        _ => {
            block(m, [0.0, 0.0, 0.0], [0.028, 0.034, 0.11], BLACK);
            block(m, [0.0, 0.0, 0.06], [0.012, 0.06, 0.012], STEEL);
            block(m, [0.0, 0.006, 0.15], [0.006, 0.034, 0.17], BRIGHT);
            block(m, [0.0, -0.002, 0.245], [0.005, 0.018, 0.03], BRIGHT);
        }
    }
    core::mem::take(m)
}

/// How far the curved knife's handle is tilted up at its front.
pub const CURVED_HANDLE: f32 = 0.2;

/// The middle of the ring at the curved knife's handle's end, which a
/// finger goes through when it is spun (`three::Trick::Ring`).
pub const RING: [f32; 3] = [0.0, -0.028, -0.068];

/// Where the butterfly knife's blade turns between its handles: about
/// the line along x through this point, its pins.
pub const PIVOT: [f32; 3] = [0.0, 0.0, 0.059];

/// The butterfly knife's blade, or (`blade` false) the rest of it: two
/// handles of blue steel with windows through them on either side of
/// the slim blade, bright pins at the pivot ([`PIVOT`]) and a catch at
/// the end. In the hand the blade turns between the handles as the knife
/// is flipped open and shut.
pub fn butterfly(blade: bool) -> Vec<Piece> {
    let mut m = Vec::new();
    let m = &mut m;
    if blade {
        block(m, [0.0, 0.002, 0.12], [0.005, 0.026, 0.11], BRIGHT);
        block(m, [0.0, 0.008, 0.12], [0.0058, 0.004, 0.09], STEEL);
        point(m, [0.0, 0.002, 0.175], 0.026, 0.04, BRIGHT);
    } else {
        let blue: Rgb = [56, 96, 176];
        let hole: Rgb = [24, 28, 40];
        for x in [-0.009f32, 0.009] {
            block(m, [x, 0.0, 0.0], [0.009, 0.026, 0.12], blue);
            for z in [-0.035f32, -0.01, 0.015] {
                block(m, [x, 0.0, z], [0.0095, 0.01, 0.016], hole);
            }
        }
        bar(m, 0.0, 0.0, 0.054, 0.064, 0.011, BRASS);
        block(m, [0.0, 0.0, -0.064], [0.03, 0.012, 0.008], BRIGHT);
    }
    core::mem::take(m)
}

/// The weapon `id` as the shop shows it: for a knife, of make `make`.
pub fn pieces_of(id: u8, make: u8) -> Vec<Piece> {
    if id == weapons::KNIFE {
        knife(make)
    } else {
        weapon(id)
    }
}

/// A piece seen from the side, from +x: its outline as four points (z
/// along, y up, in metres), its colour, and how near it is to the eye.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flat {
    pub p: [[f32; 2]; 4],
    pub col: Rgb,
    pub near: f32,
    /// A bar, whose middle catches the light.
    pub round: bool,
}

/// The pieces seen from the side, the furthest first: the picture of a
/// weapon in the shop.
pub fn side(pieces: &[Piece]) -> Vec<Flat> {
    let mut out: Vec<Flat> = pieces
        .iter()
        .map(|p| match *p {
            Piece::Block { c, s, tilt, col } => {
                let (sn, cs) = (libm::sinf(tilt), libm::cosf(tilt));
                let (hz, hy) = (s[2] / 2.0, s[1] / 2.0);
                let corner =
                    |dz: f32, dy: f32| [c[2] + dz * cs - dy * sn, c[1] + dz * sn + dy * cs];
                Flat {
                    p: [
                        corner(-hz, -hy),
                        corner(hz, -hy),
                        corner(hz, hy),
                        corner(-hz, hy),
                    ],
                    col,
                    near: c[0] + s[0] / 2.0,
                    round: false,
                }
            }
            Piece::Bar {
                x,
                y,
                z0,
                z1,
                r,
                col,
            } => Flat {
                p: [[z0, y - r], [z1, y - r], [z1, y + r], [z0, y + r]],
                col,
                near: x + r,
                round: true,
            },
        })
        .collect();
    out.sort_by(|a, b| a.near.total_cmp(&b.near));
    out
}

/// The box the pieces seen from the side fill: least z and y, most z
/// and y.
pub fn bounds(flats: &[Flat]) -> [f32; 4] {
    let mut b = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for f in flats {
        for p in f.p {
            b[0] = b[0].min(p[0]);
            b[1] = b[1].min(p[1]);
            b[2] = b[2].max(p[0]);
            b[3] = b[3].max(p[1]);
        }
    }
    b
}
