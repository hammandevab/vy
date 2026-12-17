//! The shop: what it sells, in groups as the game Arena follows has
//! them, where each group and each thing is on the screen, and the
//! picture of the weapon under the pointer.
//!
//! A digit picks a group and a second digit buys from it (0 goes back to
//! the groups); a click buys what is under the pointer, of any group.

use crate::arms;
use alloc::string::String;
use alloc::vec::Vec;
use arena_rules::weapons::{self, blade, gear, nade};
use vy_sdk::prelude::*;

/// One thing the shop sells: an item of the rules (`Input::Buy`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ware {
    pub item: u8,
    pub name: &'static str,
}

const fn ware(item: u8, name: &'static str) -> Ware {
    Ware { item, name }
}

/// The groups, in the order of their digits, and what each sells.
pub const GROUPS: [(&str, &[Ware]); 6] = [
    (
        "Pistoler",
        &[
            ware(weapons::PISTOL, "Pistol"),
            ware(weapons::SILENCED, "Ljuddämpad pistol"),
            ware(weapons::REVOLVER, "Revolver"),
            ware(weapons::HEAVY_PISTOL, "Tung pistol"),
        ],
    ),
    (
        "Tunga",
        &[
            ware(weapons::SHOTGUN, "Hagelgevär"),
            ware(weapons::SMG, "K-pist"),
            ware(weapons::LMG, "Lätt kulspruta"),
            ware(weapons::LAUNCHER, "Granatkastare"),
            ware(weapons::AXE, "Stridsyxa"),
        ],
    ),
    (
        "Gevär",
        &[
            ware(weapons::HUNTER, "Jaktgevär"),
            ware(weapons::RIFLE, "Karbin"),
            ware(weapons::AUTO_RIFLE, "Automatkarbin"),
            ware(weapons::SNIPER, "Prickskyttegevär"),
            ware(weapons::STAFF, "Stav"),
            ware(weapons::RAIL, "Rälsgevär"),
        ],
    ),
    (
        "Utrustning",
        &[
            ware(gear::VEST, "Väst"),
            ware(gear::VEST_HELMET, "Väst och hjälm"),
            // (Arena 27.)
            ware(gear::C4, "Sprängdeg"),
        ],
    ),
    (
        "Granater",
        &[
            ware(gear::NADE + nade::HE, "Spränggranat"),
            ware(gear::NADE + nade::FLASH, "Bländgranat"),
            ware(gear::NADE + nade::SMOKE, "Rökgranat"),
            ware(gear::NADE + nade::FIRE, "Napalm"),
            ware(gear::NADE + nade::MINE, "Landminor (3)"),
        ],
    ),
    (
        "Knivar",
        &[
            ware(gear::BLADE + 1, blade::NAMES[1]),
            ware(gear::BLADE + 4, blade::NAMES[4]),
            ware(gear::BLADE + 5, blade::NAMES[5]),
            ware(gear::BLADE + 2, blade::NAMES[2]),
            ware(gear::BLADE + 6, blade::NAMES[6]),
            ware(gear::BLADE + 7, blade::NAMES[7]),
            ware(gear::BLADE + 3, blade::NAMES[3]),
        ],
    ),
];

/// The race's shop (Arena 32), as a faction's of its own: what a
/// passenger buys while its bike rides.
pub const RACE: u8 = 250;

/// The race's groups, in the places of the first three.
const RACE_GROUPS: [(&str, &[Ware]); 3] = [
    (
        "Vapen",
        &[
            ware(weapons::HEAVY_PISTOL, "Tung pistol"),
            ware(weapons::SMG, "K-pist"),
            ware(weapons::SHOTGUN, "Hagelgevär"),
            ware(weapons::AUTO_RIFLE, "Automatkarbin"),
            ware(weapons::LAUNCHER, "Granatkastare"),
        ],
    ),
    (
        "Granater och skydd",
        &[
            ware(gear::NADE + nade::HE, "Spränggranat"),
            ware(gear::NADE + nade::FLASH, "Bländgranat"),
            ware(gear::NADE + nade::FIRE, "Napalm"),
            ware(gear::VEST_HELMET, "Skydd åt föraren"),
        ],
    ),
    (
        "Cykeln",
        &[
            ware(arena_rules::race::shop::NITRO, "Nitro"),
            ware(arena_rules::race::shop::OIL, "Olja"),
            ware(arena_rules::race::shop::MINE, "Mina"),
            ware(arena_rules::race::shop::DRONE, "Drönare"),
        ],
    ),
];

/// The race on skis' shop (Lavinen, Arena 33): the race's, for the
/// skier and the sled, with ice where Virveln has oil.
pub const RACE_SKIS: u8 = 251;

const SKI_GROUPS: [(&str, &[Ware]); 3] = [
    RACE_GROUPS[0],
    (
        "Granater och skydd",
        &[
            ware(gear::NADE + nade::HE, "Spränggranat"),
            ware(gear::NADE + nade::FLASH, "Bländgranat"),
            ware(gear::NADE + nade::FIRE, "Napalm"),
            ware(gear::VEST_HELMET, "Skydd åt åkaren"),
        ],
    ),
    (
        "Släden",
        &[
            ware(arena_rules::race::shop::NITRO, "Nitro"),
            ware(arena_rules::race::shop::OIL, "Is"),
            ware(arena_rules::race::shop::MINE, "Mina"),
            ware(arena_rules::race::shop::DRONE, "Drönare"),
        ],
    ),
];

/// A race's groups, for one of `faction`: none where it is no race's.
fn race_groups(faction: u8) -> Option<&'static [(&'static str, &'static [Ware]); 3]> {
    match faction {
        RACE => Some(&RACE_GROUPS),
        RACE_SKIS => Some(&SKI_GROUPS),
        _ => None,
    }
}

/// The name of group `g` for one of `faction`: none for a group the
/// race's shop has not.
pub fn group_name(faction: u8, g: usize) -> &'static str {
    if let Some(groups) = race_groups(faction) {
        groups.get(g).map_or("", |r| r.0)
    } else {
        GROUPS[g].0
    }
}

/// The most rows a group has: one that sells more has them in two
/// columns (the knives). Five since the mines are a fifth grenade (Arena
/// 24): in two columns the grenades left the vests no room.
pub const MOST: usize = 5;
/// The most a group sells.
pub const MOST_WARES: usize = 2 * MOST;

/// What group `g` of the shop sells to one of `faction`: its weapons
/// of the faction's arsenal, and all else (Arena 25).
pub fn wares(faction: u8, g: usize) -> Vec<Ware> {
    if let Some(groups) = race_groups(faction) {
        return groups.get(g).map_or(Vec::new(), |r| r.1.to_vec());
    }
    GROUPS[g]
        .1
        .iter()
        .copied()
        .filter(|w| arena_rules::faction::sells(faction, w.item))
        .collect()
}

/// The most rows group `g` has for any faction, or none: one that has
/// more than [`MOST`] for one has two columns for all.
fn most_in(g: usize) -> usize {
    (0..arena_rules::faction::COUNT)
        .chain([arena_rules::faction::NONE])
        .map(|f| wares(f, g).len())
        .max()
        .unwrap_or(0)
}

/// What `item` costs one of `faction`: a grenade half for a chemist
/// (Arena 25).
pub fn price(item: u8, faction: u8) -> u16 {
    if race_groups(faction).is_some() {
        return arena_rules::race::price_of(item).unwrap_or(0);
    }
    match item {
        gear::VEST => gear::VEST_PRICE,
        gear::VEST_HELMET => gear::VEST_HELMET_PRICE,
        gear::C4 => gear::C4_PRICE,
        b if b > gear::BLADE && b < gear::BLADE + blade::KINDS as u8 => {
            blade::PRICE[usize::from(b - gear::BLADE)]
        }
        n if n >= gear::NADE => {
            arena_rules::faction::nade_price(faction, usize::from(n - gear::NADE) % nade::KINDS)
        }
        w => weapons::get(w).price,
    }
}

/// The weapon an item is, with the make of the knife, for its picture:
/// none for what is not a weapon.
pub fn weapon_of(item: u8) -> Option<(u8, u8)> {
    if item > gear::BLADE && item < gear::BLADE + blade::KINDS as u8 {
        Some((weapons::KNIFE, item - gear::BLADE))
    } else if usize::from(item) < weapons::WEAPONS.len() && item != weapons::KNIFE {
        Some((item, 0))
    } else {
        None
    }
}

/// Where the shop is drawn in a window `ww` by `wh` with its top at
/// `top`: the panel, each group's box and each thing's row, and the
/// place for the picture and the words on what is under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub panel: Rect,
    pub groups: [Rect; GROUPS.len()],
    pub rows: [[Rect; MOST_WARES]; GROUPS.len()],
    pub preview: Rect,
    pub help: Rect,
}

/// The picture's place: beside the groups in a wide window, under them
/// in a narrow one, and none where there is no room for it.
const PREVIEW: f32 = 100.0;
const SIDE: f32 = 270.0;
/// A wide window: the picture beside the groups.
const WIDE: f32 = 1000.0;
/// How much wider than the others a group in two columns is, three in
/// a row.
const WIDER: f32 = 1.36;

pub fn layout(ww: f32, wh: f32, top: impl Fn(f32) -> f32) -> Layout {
    let wide = ww >= WIDE;
    let cols = if ww >= 720.0 { 3 } else { 2 };
    let grid_rows = GROUPS.len().div_ceil(cols);
    let pad = 14.0;
    // As high as the room under the line in the middle of the screen
    // (`shop_top`) and over the panels at the bottom allows, rows of 22
    // to 28; in a narrow window the picture under the groups, if it fits
    // in the window at all.
    let room = wh - 70.0 - (wh * 0.26 + 46.0);
    let grid =
        |row: f32| grid_rows as f32 * (34.0 + MOST as f32 * row) + (grid_rows - 1) as f32 * 10.0;
    let fixed = 54.0 + 8.0 + 30.0;
    let under = if wide { 0.0 } else { PREVIEW };
    let row = ((room - fixed - under - (grid_rows - 1) as f32 * 10.0) / grid_rows as f32 - 34.0)
        / MOST as f32;
    let row = row.clamp(22.0, 28.0);
    let under = if !wide && fixed + grid(row) + PREVIEW > wh - 8.0 {
        0.0
    } else {
        under
    };
    // A window too low for rows of 22 has lower ones, as low as fit in
    // it, down to 16 (640 by 480 since the mines, granskning 0100, fynd 6).
    let fit = (wh - 4.0 - fixed - under - (grid_rows - 1) as f32 * 10.0 - 34.0 * grid_rows as f32)
        / (MOST * grid_rows) as f32;
    let row = row.min(fit.max(16.0));
    let ph = fixed + grid(row) + under;
    let pw = (ww - 24.0).min(if wide { 1080.0 } else { 780.0 });
    let panel = Rect::new((ww - pw) / 2.0, top(ph), pw, ph);
    let groups_w = if wide { pw - SIDE - pad } else { pw };
    let gw = (groups_w - pad * (cols as f32 + 1.0)) / cols as f32;
    let gh = 34.0 + MOST as f32 * row;
    let mut groups = [Rect::default(); GROUPS.len()];
    let mut rows = [[Rect::default(); MOST_WARES]; GROUPS.len()];
    // Three in a row: a group in two columns is wider, and the others in
    // its row share what is left.
    let two = |g: usize| most_in(g) > MOST;
    let weight = |g: usize| {
        let row0 = g / cols * cols;
        let wide_ones = (row0..(row0 + cols).min(GROUPS.len()))
            .filter(|&h| two(h))
            .count();
        if cols < 3 || wide_ones == 0 {
            1.0
        } else if two(g) {
            WIDER
        } else {
            (cols as f32 - WIDER * wide_ones as f32) / (cols - wide_ones) as f32
        }
    };
    for g in 0..GROUPS.len() {
        let (cx, cy) = (g % cols, g / cols);
        let before: f32 = (g - cx..g).map(weight).sum();
        let r = Rect::new(
            panel.x + pad + before * gw + cx as f32 * pad,
            panel.y + 54.0 + cy as f32 * (gh + 10.0),
            gw * weight(g),
            gh,
        );
        groups[g] = r;
        let col_w = if two(g) {
            (r.w - 12.0 - 6.0) / 2.0
        } else {
            r.w - 12.0
        };
        for (k, row_r) in rows[g].iter_mut().enumerate() {
            let (col, at) = (k / MOST, k % MOST);
            *row_r = Rect::new(
                r.x + 6.0 + col as f32 * (col_w + 6.0),
                r.y + 30.0 + at as f32 * row,
                col_w,
                row - 3.0,
            );
        }
    }
    let preview = if wide {
        Rect::new(panel.x + pw - SIDE - pad, panel.y + 54.0, SIDE, grid(row))
    } else {
        let below = panel.y + 54.0 + grid(row) + 8.0;
        Rect::new(panel.x + pad, below, pw - 2.0 * pad, (under - 6.0).max(0.0))
    };
    let help = Rect::new(panel.x, panel.y + ph - 28.0, pw, 20.0);
    Layout {
        panel,
        groups,
        rows,
        preview,
        help,
    }
}

impl Layout {
    /// The group and the place in it of what is under `(x, y)`.
    pub fn at(&self, x: f32, y: f32) -> Option<(usize, usize)> {
        (0..GROUPS.len()).find_map(|g| {
            (0..most_in(g)).find_map(|k| self.rows[g][k].contains(x, y).then_some((g, k)))
        })
    }
}

/// The weapon `id` (of make `make`, for the knife) drawn from the side
/// as large as `r` allows, the barrel to the right.
pub fn picture(f: &mut Frame, r: Rect, id: u8, make: u8) -> Result<(), VyError> {
    let flats = arms::side(&arms::pieces_of(id, make));
    let [z0, y0, z1, y1] = arms::bounds(&flats);
    let (w, h) = ((z1 - z0).max(0.01), (y1 - y0).max(0.01));
    let k = ((r.w - 16.0) / w).min((r.h - 16.0) / h);
    let (ox, oy) = (r.x + (r.w - w * k) / 2.0, r.y + (r.h - h * k) / 2.0);
    let to = |p: [f32; 2]| (ox + (p[0] - z0) * k, oy + (y1 - p[1]) * k);
    for flat in &flats {
        let mut path = Path::new();
        let (x, y) = to(flat.p[0]);
        path.move_to(x, y);
        for p in &flat.p[1..] {
            let (x, y) = to(*p);
            path.line_to(x, y);
        }
        path.close();
        let c = flat.col;
        let lit = |v: u8, by: u16| (u16::from(v) * by / 100).min(255) as u8;
        f.path(
            &path,
            Color::rgb(lit(c[0], 125), lit(c[1], 125), lit(c[2], 125)),
            0.0,
        )?;
        f.path(
            &path,
            Color::rgb(lit(c[0], 55), lit(c[1], 55), lit(c[2], 55)),
            1.0,
        )?;
        if flat.round {
            // The light along the top of a round bar.
            let (a, b) = (flat.p[3], flat.p[2]);
            let mid = |p: [f32; 2], q: [f32; 2]| [p[0], p[1] - (p[1] - q[1]) * 0.3];
            let mut shine = Path::new();
            let (x0, y0) = to(a);
            let (x1, y1) = to(b);
            let (x2, y2) = to(mid(b, flat.p[1]));
            let (x3, y3) = to(mid(a, flat.p[0]));
            shine
                .move_to(x0, y0)
                .line_to(x1, y1)
                .line_to(x2, y2)
                .line_to(x3, y3)
                .close();
            f.path(
                &shine,
                Color::rgb(lit(c[0], 170), lit(c[1], 170), lit(c[2], 170)),
                0.0,
            )?;
        }
    }
    Ok(())
}

/// A few words on what `item` is: for a weapon its numbers. In a race on
/// skis, of the sled and the skier (Arena 33).
pub fn words(item: u8, skis: bool) -> Vec<String> {
    let mut out = Vec::new();
    let sled: &[&str] = match item {
        arena_rules::race::shop::NITRO => &["En boost till åt åkaren.", "Högst fem."],
        arena_rules::race::shop::OIL => &["Läggs bakom släden.", "Den som åker över den halkar."],
        arena_rules::race::shop::MINE => &["Läggs bakom släden.", "Smäller när någon åker nära."],
        arena_rules::race::shop::DRONE => {
            &["Radiostyrd: flyger längs", "banan till släden framför."]
        }
        gear::VEST_HELMET => &["Väst och hjälm åt åkaren:", "slädens hälsa är åkarens."],
        _ => &[],
    };
    if skis && !sled.is_empty() {
        return sled.iter().map(|&l| String::from(l)).collect();
    }
    let race: &[&str] = match item {
        arena_rules::race::shop::NITRO => &["En boost till åt föraren.", "Högst fem."],
        arena_rules::race::shop::OIL => &["Läggs bakom cykeln.", "Den som kör över den halkar."],
        arena_rules::race::shop::MINE => &["Läggs bakom cykeln.", "Smäller när någon kör nära."],
        arena_rules::race::shop::DRONE => {
            &["Radiostyrd: flyger längs", "banan till cykeln framför."]
        }
        gear::VEST_HELMET => &["Väst och hjälm åt föraren:", "cykelns hälsa är förarens."],
        _ => &[],
    };
    if !race.is_empty() {
        return race.iter().map(|&l| String::from(l)).collect();
    }
    match weapon_of(item) {
        Some((weapons::KNIFE, _)) => {
            out.push(String::from("Skär som kniven du har."));
            out.push(String::from("Din rundan ut, vad som än händer."));
        }
        Some((weapons::LAUNCHER, _)) => {
            let w = weapons::get(weapons::LAUNCHER);
            out.push(String::from("Granater som smäller där de slår i."));
            out.push(alloc::format!(
                "Skada upp till {} · trumma {}",
                arena_rules::nade::SHELL_MOST,
                w.magazine
            ));
            out.push(String::from("I en båge: sikta högre långt bort."));
        }
        // The factions' own (Arena 25).
        Some((weapons::AXE, _)) => {
            let w = weapons::get(weapons::AXE);
            let tenths = w.reach * 10 / arena_rules::geo::M;
            out.push(alloc::format!(
                "Hugger som kniven, {},{} m långt.",
                tenths / 10,
                tenths % 10
            ));
            // What it takes in a barbarian's hand, the only ones who buy
            // it (granskning 0102, fynd 8).
            let barbarian =
                u32::from(w.damage) * u32::from(arena_rules::faction::BARBARIAN_KNIFE) / 1000;
            out.push(alloc::format!("Skada {barbarian} · genom västen"));
            out.push(String::from("Barbarernas egen."));
        }
        Some((weapons::STAFF, _)) => {
            let w = weapons::get(weapons::STAFF);
            out.push(String::from(
                "Lysande skott som smäller lite där de träffar.",
            ));
            out.push(alloc::format!(
                "Skada upp till {} · magasin {}",
                arena_rules::nade::BOLT_MOST,
                w.magazine
            ));
            out.push(String::from("Magikernas egen."));
        }
        Some((weapons::RAIL, _)) => {
            let w = weapons::get(weapons::RAIL);
            out.push(alloc::format!(
                "Skada {} · magasin {}",
                w.damage,
                w.magazine
            ));
            out.push(String::from("Skjuter genom de flesta väggar."));
            out.push(String::from("Cyborgernas egen."));
        }
        Some((weapons::SILENCED, _)) => {
            let w = weapons::get(weapons::SILENCED);
            out.push(alloc::format!(
                "Skada {} · magasin {}",
                w.damage,
                w.magazine
            ));
            out.push(String::from("Hörs knappt, och skottet syns inte."));
            out.push(String::from("Infiltratörernas egen."));
        }
        Some((id, _)) => {
            let w = weapons::get(id);
            let per_minute = 60_000 / u32::from(w.interval.max(1));
            let pellets = if w.pellets > 1 {
                alloc::format!(" × {}", w.pellets)
            } else {
                String::new()
            };
            out.push(alloc::format!(
                "Skada {}{pellets} · magasin {}",
                w.damage,
                w.magazine
            ));
            out.push(alloc::format!(
                "{per_minute} skott/min{}",
                if w.automatic { " · automat" } else { "" }
            ));
            let speed =
                alloc::format!("{:.1}", w.speed as f32 * 1000.0 / 64_000.0).replace('.', ",");
            out.push(alloc::format!(
                "{speed} m/s{}",
                if w.scope > 0 { " · kikarsikte" } else { "" }
            ));
        }
        None => match item {
            gear::VEST => out.push(String::from("Tar det mesta av skadan i kroppen.")),
            gear::VEST_HELMET => out.push(String::from("Väst, och hjälm mot skott i huvudet.")),
            gear::C4 => {
                out.push(String::from("Läggs på marken och smäller efter 4 s."));
                out.push(String::from("Spränger barrikader, dörrar och väggar."));
                out.push(String::from("Skadar alla inom 5 m. Tangent 9."));
            }
            n if n == gear::NADE + nade::HE => {
                out.push(String::from("Skadar alla nära där den smäller."))
            }
            n if n == gear::NADE + nade::FLASH => {
                out.push(String::from("Bländar dem som ser den smälla."))
            }
            n if n == gear::NADE + nade::FIRE => out.push(String::from(
                "Brinner där den landar och skadar den som står i elden.",
            )),
            n if n == gear::NADE + nade::MINE => {
                out.push(String::from(
                    "Tre minor att lägga på marken framför fötterna.",
                ));
                out.push(String::from(
                    "En sekund och en halv efter smäller de under den i det andra laget som kliver på.",
                ));
            }
            _ => out.push(String::from("Ett moln som ingen ser igenom.")),
        },
    }
    out
}
