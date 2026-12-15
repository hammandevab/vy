//! The small pictures of the feed: how a figure was put out (in the
//! head, through a wall, through another figure, through smoke, without
//! the scope) and who was blinded. Each is drawn in a square of [`SIZE`]
//! logical pixels with paths, so it is as sharp at every scale.

use vy_sdk::prelude::*;

/// The side of the square a picture is drawn in.
pub const SIZE: f32 = 16.0;

/// A picture of the feed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A shot in the head: a head and shoulders.
    Head,
    /// Through a wall: an arrow through a wall of bricks.
    Wall,
    /// Through another figure: an arrow through two heads.
    Body,
    /// Through smoke: a cloud.
    Smoke,
    /// Without the scope: a scope struck through.
    Noscope,
    /// Blinded: a burst of light.
    Blind,
}

impl Mark {
    /// The colour it is drawn in.
    pub fn color(self) -> Color {
        match self {
            Mark::Head => Color::rgb(0xF0, 0x64, 0x52),
            Mark::Body => Color::rgb(0xFF, 0xC8, 0x5A),
            Mark::Blind => Color::rgb(0xFF, 0xF4, 0xC4),
            Mark::Smoke => Color::rgb(0xB8, 0xBC, 0xC6),
            Mark::Wall | Mark::Noscope => Color::rgb(0xD0, 0xD4, 0xDE),
        }
    }
}

/// A circle about `(cx, cy)` as eight quadratic pieces.
fn circle(p: &mut Path, cx: f32, cy: f32, r: f32) {
    // The control points lie on a circle a little larger, at the middle
    // of each eighth: 1 / cos(22.5°).
    let k = r * 1.082_392_2;
    let at = |n: i32, rr: f32| {
        let a = core::f32::consts::FRAC_PI_4 * n as f32;
        (cx + rr * libm::cosf(a), cy + rr * libm::sinf(a))
    };
    let (x, y) = at(0, r);
    p.move_to(x, y);
    for n in 0..8 {
        let c = {
            let a = core::f32::consts::FRAC_PI_4 * (n as f32 + 0.5);
            (cx + k * libm::cosf(a), cy + k * libm::sinf(a))
        };
        let e = at(n + 1, r);
        p.quad_to(c.0, c.1, e.0, e.1);
    }
    p.close();
}

/// An arrow from `(x0, y)` to `(x1, y)`, pointing right.
fn arrow(p: &mut Path, x0: f32, x1: f32, y: f32) {
    p.move_to(x0, y).line_to(x1, y);
    p.move_to(x1 - 3.5, y - 3.0)
        .line_to(x1, y)
        .line_to(x1 - 3.5, y + 3.0);
}

/// Draw `mark` with its top left at `(x, y)`.
pub fn draw(f: &mut Frame, mark: Mark, x: f32, y: f32) -> Result<(), VyError> {
    let col = mark.color();
    let (cx, cy) = (x + SIZE / 2.0, y + SIZE / 2.0);
    let mut p = Path::new();
    match mark {
        Mark::Head => {
            circle(&mut p, cx, cy - 3.0, 3.8);
            p.move_to(cx - 6.5, cy + 7.5)
                .line_to(cx + 6.5, cy + 7.5)
                .line_to(cx + 4.0, cy + 1.5)
                .line_to(cx - 4.0, cy + 1.5)
                .close();
            f.path(&p, col, 0.0)?;
        }
        Mark::Wall => {
            // Three courses of bricks, the middle one offset.
            let (wx, ww) = (cx - 3.5, 7.0);
            p.move_to(wx, y + 1.0)
                .line_to(wx + ww, y + 1.0)
                .line_to(wx + ww, y + SIZE - 1.0)
                .line_to(wx, y + SIZE - 1.0)
                .close();
            for k in 1..3 {
                let yy = y + 1.0 + k as f32 * (SIZE - 2.0) / 3.0;
                p.move_to(wx, yy).line_to(wx + ww, yy);
            }
            f.path(&p, col, 1.2)?;
            let mut a = Path::new();
            arrow(&mut a, x, x + SIZE, cy);
            f.path(&a, Mark::Body.color(), 1.6)?;
        }
        Mark::Body => {
            circle(&mut p, cx - 3.5, cy, 3.4);
            circle(&mut p, cx + 3.0, cy, 3.4);
            f.path(&p, col, 1.2)?;
            let mut a = Path::new();
            arrow(&mut a, x, x + SIZE, cy);
            f.path(&a, col, 1.6)?;
        }
        Mark::Smoke => {
            circle(&mut p, cx - 3.5, cy + 2.0, 3.6);
            circle(&mut p, cx + 0.5, cy - 1.5, 4.6);
            circle(&mut p, cx + 4.0, cy + 2.0, 3.6);
            p.move_to(cx - 3.5, cy + 5.6)
                .line_to(cx + 4.0, cy + 5.6)
                .line_to(cx + 4.0, cy + 2.0)
                .line_to(cx - 3.5, cy + 2.0)
                .close();
            f.path(&p, col, 0.0)?;
        }
        Mark::Noscope => {
            circle(&mut p, cx, cy, 6.0);
            p.move_to(cx - 6.0, cy).line_to(cx + 6.0, cy);
            p.move_to(cx, cy - 6.0).line_to(cx, cy + 6.0);
            f.path(&p, col, 1.2)?;
            let mut slash = Path::new();
            slash
                .move_to(cx + 6.5, cy - 6.5)
                .line_to(cx - 6.5, cy + 6.5);
            f.path(&slash, Mark::Head.color(), 1.8)?;
        }
        Mark::Blind => {
            circle(&mut p, cx, cy, 3.2);
            f.path(&p, col, 0.0)?;
            let mut rays = Path::new();
            for n in 0..8 {
                let a = core::f32::consts::FRAC_PI_4 * n as f32 + 0.39;
                let (s, c) = (libm::sinf(a), libm::cosf(a));
                rays.move_to(cx + 4.6 * c, cy + 4.6 * s)
                    .line_to(cx + 7.6 * c, cy + 7.6 * s);
            }
            f.path(&rays, col, 1.4)?;
        }
    }
    Ok(())
}

/// The pictures that say how a figure was put out, in the order the
/// feed shows them after the weapon (`arena_rules::out`).
pub fn of_how(how: i32) -> impl Iterator<Item = Mark> {
    use arena_rules::out;
    [
        (out::NOSCOPE, Mark::Noscope),
        (out::SMOKE, Mark::Smoke),
        (out::WALL, Mark::Wall),
        (out::BODY, Mark::Body),
        (out::HEAD, Mark::Head),
    ]
    .into_iter()
    .filter(move |(bit, _)| how & bit != 0)
    .map(|(_, m)| m)
}

/// Explosive (Arena 27): a block in tape, two wires and a red lamp.
pub fn c4(f: &mut Frame, r: Rect) -> Result<(), VyError> {
    let (w, h) = (r.w.min(r.h * 1.1), r.h * 0.5);
    let (x, y) = (r.x + (r.w - w) / 2.0, r.y + (r.h - h) / 2.0 + 2.0);
    f.rect(Rect::new(x, y, w, h), 2.0, Color::rgb(0xC2, 0xAE, 0x7C))?;
    f.rect(
        Rect::new(x + w * 0.42, y, w * 0.16, h),
        0.0,
        Color::rgb(0x2A, 0x2A, 0x2E),
    )?;
    f.rect(
        Rect::new(x + 2.0, y - 3.0, w * 0.5, 1.5),
        0.0,
        Color::rgb(0xD0, 0x30, 0x24),
    )?;
    f.rect(
        Rect::new(x + 2.0, y - 6.0, w * 0.6, 1.5),
        0.0,
        Color::rgb(0x2C, 0x52, 0xC8),
    )?;
    f.rect(
        Rect::new(x + w - 6.0, y - 5.0, 4.0, 4.0),
        2.0,
        Color::rgb(0xFF, 0x3A, 0x2A),
    )
}

/// A grenade of kind `kind` (`nade`) standing in `r`: the bursting one
/// round and dark green with its lever, the blinding one a pale can, the
/// smoking one a grey-green can with a band, the napalm a squat red can
/// with a yellow band between black ones.
pub fn nade(f: &mut Frame, r: Rect, kind: u8) -> Result<(), VyError> {
    let (cx, w, h) = (r.x + r.w / 2.0, r.w.min(r.h * 0.7), r.h);
    let edge = Color::rgb(0x1A, 0x1C, 0x1E);
    // A mine (Arena 24): a flat drum seen from the side, its plate on
    // top and a light.
    if kind == arena_rules::nade::MINE {
        let w = r.w.min(r.h * 1.2);
        let body = Rect::new(cx - w * 0.46, r.y + h * 0.42, w * 0.92, h * 0.36);
        f.rect(body, 3.0, Color::rgb(0x4A, 0x52, 0x34))?;
        f.rect(body, 3.0, Color::rgba(0, 0, 0, 0))?;
        f.rect(
            Rect::new(cx - w * 0.26, r.y + h * 0.3, w * 0.52, h * 0.14),
            2.0,
            Color::rgb(0x6A, 0x70, 0x5A),
        )?;
        f.rect(
            Rect::new(cx + w * 0.3, r.y + h * 0.5, w * 0.08, h * 0.1),
            1.0,
            Color::rgb(0xE0, 0x3A, 0x2A),
        )?;
        let mut p = Path::new();
        p.move_to(body.x, body.y + body.h)
            .line_to(body.x + body.w, body.y + body.h);
        return f.path(&p, edge, 1.0);
    }
    // The cap and the lever, on top.
    let top = r.y + h * 0.18;
    f.rect(
        Rect::new(cx - w * 0.18, r.y + h * 0.06, w * 0.36, h * 0.16),
        1.0,
        Color::rgb(0x9A, 0x9C, 0xA0),
    )?;
    let mut lever = Path::new();
    lever
        .move_to(cx + w * 0.16, r.y + h * 0.1)
        .line_to(cx + w * 0.42, r.y + h * 0.22)
        .line_to(cx + w * 0.42, r.y + h * 0.5);
    f.path(&lever, Color::rgb(0x9A, 0x9C, 0xA0), 1.5)?;
    if kind == 0 {
        let body = Color::rgb(0x4A, 0x5A, 0x34);
        let mut p = Path::new();
        circle(&mut p, cx, top + (h - (top - r.y)) / 2.0, w * 0.42);
        f.path(&p, body, 0.0)?;
        f.path(&p, edge, 1.0)?;
    } else if kind == 3 {
        let can = Rect::new(
            cx - w * 0.42,
            top + h * 0.1,
            w * 0.84,
            r.y + h - top - h * 0.1,
        );
        f.rect(can, 2.0, Color::rgb(0x96, 0x28, 0x1E))?;
        for (y, col) in [
            (0.22, Color::rgb(0x1A, 0x18, 0x18)),
            (0.34, Color::rgb(0xD6, 0xAA, 0x28)),
            (0.46, Color::rgb(0x1A, 0x18, 0x18)),
        ] {
            f.rect(
                Rect::new(can.x, can.y + can.h * y, can.w, can.h * 0.12),
                0.0,
                col,
            )?;
        }
        f.rect(can, 2.0, Color::rgba(0, 0, 0, 0))?;
    } else {
        let body = if kind == 1 {
            Color::rgb(0xC8, 0xCA, 0xC6)
        } else {
            Color::rgb(0x6C, 0x78, 0x66)
        };
        let can = Rect::new(cx - w * 0.34, top, w * 0.68, r.y + h - top);
        f.rect(can, 2.0, body)?;
        if kind == 2 {
            f.rect(
                Rect::new(can.x, can.y + can.h * 0.4, can.w, can.h * 0.18),
                0.0,
                Color::rgb(0xD0, 0xC0, 0x50),
            )?;
        } else {
            f.rect(
                Rect::new(can.x, can.y + can.h * 0.3, can.w, can.h * 0.1),
                0.0,
                Color::rgb(0x50, 0x56, 0x5A),
            )?;
            f.rect(
                Rect::new(can.x, can.y + can.h * 0.62, can.w, can.h * 0.1),
                0.0,
                Color::rgb(0x50, 0x56, 0x5A),
            )?;
        }
    }
    Ok(())
}
