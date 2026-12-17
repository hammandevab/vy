//! The race's part of the screen (Arena 32): top middle the bike's place,
//! the race's time and its lap; bottom middle its boosts and its item
//! with the keys for them; and the lines in the middle at the start, when
//! the bike is back on the track, and at the end.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use arena_rules::race::{self, item, BIKES, LAPS};
use arena_rules::wire::World;
use arena_rules::{Phase, FREEZE};
use vy_sdk::{Color, Frame, Rect, VyError};

use crate::keys::act;
use crate::{Page, PANEL, PLATE};

/// What each item is called ([`item`]).
pub const ITEM_NAMES: [&str; item::KINDS as usize] = [
    "",
    "olja",
    "en mina",
    "en drönare",
    "en sköld",
    "nitro",
    "en pengapåse",
    "en störsändare",
];

/// What item `it` is called; on skis oil is ice (Lavinen, Arena 33).
pub fn item_name(it: u8, skis: bool) -> &'static str {
    match it {
        item::OIL if skis => "is",
        _ => ITEM_NAMES[usize::from(it).min(ITEM_NAMES.len() - 1)],
    }
}

/// A bike by who rides it: its rider and its passenger; on skis a sled.
pub fn bike_name(w: &World, k: usize) -> String {
    let name = |i: usize| w.fig.get(i).filter(|f| f.present).map(|f| f.name());
    let skis = arena_rules::maps::get(w.map).track.is_some_and(|t| t.skis);
    match (name(2 * k), name(2 * k + 1)) {
        (Some(a), Some(b)) => format!("{a} och {b}"),
        (Some(a), None) | (None, Some(a)) => String::from(a),
        _ if skis => format!("Släde {}", k + 1),
        _ => format!("Cykel {}", k + 1),
    }
}

/// A place in Swedish: 1:a, 2:a, 3:e …
pub fn ordinal(n: usize) -> String {
    let end = if n % 10 == 1 || n % 10 == 2 { "a" } else { "e" };
    format!("{n}:{end}")
}

/// A bike's paint as the page draws its frame: the bikes' six paints
/// (`props::shape::BIKE_PAINT`), for the marks on the screen.
const PAINTS: [Color; BIKES] = [
    Color::rgb(0xD8, 0x3A, 0x2E),
    Color::rgb(0x2E, 0x6C, 0xD8),
    Color::rgb(0x3A, 0xB0, 0x4E),
    Color::rgb(0xF0, 0xC0, 0x2A),
    Color::rgb(0xE8, 0xE8, 0xE8),
    Color::rgb(0x2A, 0x2A, 0x2E),
];

impl Page {
    /// The place of each bike in the race, first first, as the page has
    /// the riders now.
    fn race_order(&self, room: i64) -> [u8; BIKES] {
        let c = &self.client;
        race::order_of(c.track(), &c.world.race, |k| c.body(2 * k, room).p)
    }

    /// Top middle in a race: the bike's place, the race's time, its lap.
    pub(crate) fn race_scores(&self, f: &mut Frame, ww: f32, room: i64) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let k = c.bike();
        let place = self
            .race_order(room)
            .iter()
            .position(|&b| usize::from(b) == k)
            .unwrap_or(0);
        let began = w.round_t0 + FREEZE;
        let ran = match w.phase {
            Phase::Play => (room - began).max(0),
            Phase::MatchEnd => (w.phase_end - arena_rules::MATCH_END - began).max(0),
            _ => 0,
        };
        let secs = ran / 1000;
        let lap = (w.race.lap[k] + 1).min(LAPS);
        let pw = 300.0;
        let x = (ww - pw) / 2.0;
        f.rect(Rect::new(x, 8.0, pw, 50.0), 10.0, PANEL)?;
        f.text_centred(
            Rect::new(x, 10.0, 100.0, 30.0),
            self.s.team_big[0],
            &ordinal(place + 1),
        )?;
        f.text_centred(
            Rect::new(x, 38.0, 100.0, 16.0),
            self.s.dim,
            &format!("av {BIKES}"),
        )?;
        f.text_centred(
            Rect::new(x + 100.0, 10.0, 100.0, 30.0),
            self.s.mid,
            &format!("{}:{:02}", secs / 60, secs % 60),
        )?;
        f.text_centred(
            Rect::new(x + 100.0, 38.0, 100.0, 16.0),
            self.s.dim,
            crate::three::map_name(c),
        )?;
        f.text_centred(
            Rect::new(x + 200.0, 10.0, 100.0, 30.0),
            self.s.team_big[1],
            &format!("{lap}/{LAPS}"),
        )?;
        f.text_centred(Rect::new(x + 200.0, 38.0, 100.0, 16.0), self.s.dim, "varv")?;
        // The bikes in their order, a mark of each paint under the
        // panel, the player's own larger.
        let (mw, gap) = (14.0, 6.0);
        let mx = (ww - (mw + gap) * BIKES as f32 + gap) / 2.0;
        for (n, &b) in self.race_order(room).iter().enumerate() {
            let own = usize::from(b) == k;
            let (h, y) = if own { (10.0, 62.0) } else { (6.0, 64.0) };
            f.rect(
                Rect::new(mx + n as f32 * (mw + gap), y, mw, h),
                2.0,
                PAINTS[usize::from(b)],
            )?;
        }
        Ok(())
    }

    /// Bottom middle in a race: the bike's boosts, the boost it rides on,
    /// and its item, with the keys that use them.
    pub(crate) fn race_bottom(
        &self,
        f: &mut Frame,
        ww: f32,
        wh: f32,
        room: i64,
    ) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let k = c.bike();
        let r = &w.race;
        let (pw, ph) = (300.0, 54.0);
        let x = (ww - pw) / 2.0;
        let y = wh - ph - 10.0;
        f.rect(Rect::new(x, y, pw, ph), 8.0, PANEL)?;
        // The boosts: a square each, and the one ridden on draining.
        let boost_key = self.menu.keys.first(act::SPRINT);
        let label = if c.carried() {
            String::from("boost")
        } else {
            format!("{boost_key} – boost")
        };
        f.text(x + 12.0, y + 6.0, 0.0, self.s.dim, &label)?;
        for n in 0..race::MOST_BOOSTS {
            let lit = n < r.boosts[k];
            let col = if lit {
                Color::rgb(0x4C, 0xD8, 0xF0)
            } else {
                Color::rgba(0xFF, 0xFF, 0xFF, 0x30)
            };
            f.rect(
                Rect::new(x + 12.0 + f32::from(n) * 20.0, y + 26.0, 16.0, 16.0),
                3.0,
                col,
            )?;
        }
        let (from, until) = r.boost[k];
        if room >= from && room < until {
            let part = (until - room) as f32 / race::BOOST_MS as f32;
            f.rect(
                Rect::new(x + 12.0, y + 46.0, 116.0 * part.min(1.0), 3.0),
                1.5,
                Color::rgb(0x4C, 0xD8, 0xF0),
            )?;
        }
        // The item, and the key that uses it.
        let it = r.item[k];
        let use_key = self.menu.keys.first(act::ABILITY);
        let (title, name) = if it == item::NONE {
            let over = if c.skis() {
                "åk över en låda"
            } else {
                "kör över en låda"
            };
            (String::from("ingen sak"), String::from(over))
        } else {
            (
                format!("{use_key} – använd"),
                String::from(item_name(it, c.skis())),
            )
        };
        f.text(x + 150.0, y + 6.0, 0.0, self.s.dim, &title)?;
        f.text(x + 150.0, y + 24.0, pw - 160.0, self.s.read, &name)?;
        Ok(())
    }

    /// The table in a race (Tab): the bikes in their places, each with
    /// who rides it, its lap, how many its passenger put out and its
    /// money.
    pub(crate) fn table_race(&self, f: &mut Frame, ww: f32, wh: f32) -> Result<(), VyError> {
        let c = &self.client;
        let w = &c.world;
        let room = c.room_now(vy_sdk::now_ms());
        let pw = (ww - 40.0).min(720.0);
        let ph = 96.0 + BIKES as f32 * 30.0;
        let panel = Rect::new((ww - pw) / 2.0, (wh - ph) / 2.0, pw, ph);
        f.rect(panel, 0.0, PLATE)?;
        f.text_centred(
            Rect::new(panel.x, panel.y + 10.0, pw, 28.0),
            self.s.mid,
            &format!(
                "{} – {LAPS} varv, först i mål vinner",
                crate::three::map_name(c)
            ),
        )?;
        let cols = [("varv", 220.0), ("slog ut", 140.0), ("pengar", 60.0)];
        let y0 = panel.y + 52.0;
        for (head, from_right) in cols {
            f.text(panel.right() - from_right, y0, 0.0, self.s.dim, head)?;
        }
        for (n, &b) in self.race_order(room).iter().enumerate() {
            let k = usize::from(b);
            let y = y0 + 26.0 + n as f32 * 30.0;
            let own = k == c.bike();
            let style = if own { self.s.read } else { self.s.small };
            f.rect(
                Rect::new(panel.x + 16.0, y + 2.0, 6.0, 16.0),
                1.0,
                PAINTS[k],
            )?;
            f.text(panel.x + 30.0, y, 0.0, style, &ordinal(n + 1))?;
            f.text(panel.x + 76.0, y, pw - 320.0, style, &bike_name(w, k))?;
            let passenger = &w.fig[2 * k + 1];
            let cells = [
                format!("{}/{LAPS}", (w.race.lap[k] + 1).min(LAPS)),
                format!("{}", passenger.kills),
                format!("$ {}", passenger.money),
            ];
            for ((_, from_right), cell) in cols.iter().zip(cells) {
                f.text(panel.right() - from_right, y, 0.0, style, &cell)?;
            }
        }
        Ok(())
    }

    /// The lines in the middle of a race: the lights before it, the bike
    /// on its way back to the track, and who won.
    pub(crate) fn race_lines(&self, room: i64, lines: &mut Vec<String>) {
        let c = &self.client;
        let w = &c.world;
        match w.phase {
            Phase::Freeze => {
                let left = ((w.phase_end - room).max(0) + 999) / 1000;
                lines.push(format!("Loppet börjar om {left}"));
                let key = |a: usize| self.menu.keys.first(a);
                // (On skis the passenger sits in the sled and the rider
                // skis, Arena 33.)
                let (behind, front) = if c.skis() {
                    ("Du sitter i släden", "Du åker")
                } else {
                    ("Du sitter bak", "Du kör")
                };
                lines.push(if c.carried() {
                    format!(
                        "{behind}: sikta och skjut, {} köper, {} använder saker",
                        key(act::SHOP),
                        key(act::ABILITY)
                    )
                } else {
                    // (Both on a bike use its item, the rider too: one
                    // person alone on a bike rides it, granskning 0117,
                    // fynd 8.)
                    format!(
                        "{front}: styr med musen och {}, {} hoppar, {} boostar, {} använder saker",
                        key(act::FORWARD),
                        key(act::JUMP),
                        key(act::SPRINT),
                        key(act::ABILITY)
                    )
                });
            }
            Phase::Play if c.me().is_some_and(|f| !f.alive()) && w.back_at != i64::MAX => {
                let left = ((w.back_at - room).max(0) + 999) / 1000;
                let fell = if c.skis() { "Släden" } else { "Cykeln" };
                lines.push(format!("{fell} föll – tillbaka på banan om {left}"));
            }
            _ => {}
        }
    }
}
