//! Granskning 0097 (Arena 24, grenen smasaker): the page's side of the
//! branch, tried by someone who did not write it: the eye on the one who
//! put the player out, the ringing ears, and two faces in one place.

use crate::client::Client;
use crate::sound::cue;
use arena_rules::geo::M;
use arena_rules::maps::MAPS;
use arena_rules::{hap, mode, weapons, wire, Hap, Phase, Setup, State, FREEZE, HAPS, SLOTS};

/// A room on Kanalen of the player and bots, and its answers to a page:
/// the room's clock 5 s behind the page's, 20 ms each way.
struct Net {
    room: State,
    slot: usize,
}

impl Net {
    fn new(takeover: bool) -> Net {
        let mut room = State::new();
        room.open(97);
        let kanalen = MAPS.iter().position(|m| m.name == "Kanalen").unwrap() as u8;
        let slot = room
            .join_with(
                b"Prov",
                Some(Setup {
                    mode: mode::OUT,
                    map: kanalen,
                    bots: 1,
                    fill: true,
                    takeover,
                }),
            )
            .unwrap();
        Net { room, slot }
    }

    fn trip(&mut self, c: &mut Client, now: i64) -> i64 {
        let mut q = [0u8; wire::MAX_ASK];
        let n = c.ask(now, &mut q);
        let at = now - 5_000 + 20;
        self.room.advance(at.max(self.room.t));
        let slot = self.slot;
        let room = &mut self.room;
        assert!(wire::read_ask(&q[..n], |i| room.input(slot, i)));
        let mut view = [0u8; wire::MAX_VIEW];
        let m = wire::write_view(&self.room, slot as u8, &mut view);
        let back = now + 40;
        assert!(c.answer(&view[..m], now, back));
        back
    }

    /// The page at the room's play, a little after it began; the others
    /// stand where they are and do nothing.
    fn playing(&mut self, c: &mut Client) -> i64 {
        let mut now = self.trip(c, 10_000);
        while c.world.phase != Phase::Play || c.room_now(now) < FREEZE + 200 {
            now += 50;
            now = self.trip(c, now);
        }
        for j in 0..SLOTS {
            if j != self.slot {
                self.room.fig[j].mind.think_at = i64::MAX;
                self.room.fig[j].trigger = false;
            }
        }
        now
    }

    fn happen(&mut self, kind: u8, a: u8, b: u8, c: u8, at: (i32, i32, i32)) {
        let k = self.room.hap_seq as usize % HAPS;
        self.room.haps[k] = Hap {
            t: self.room.t,
            kind,
            a,
            b,
            c,
            at,
        };
        self.room.hap_seq += 1;
    }

    /// The player put out by `by`.
    fn put_out_by(&mut self, by: usize) {
        let me = self.slot;
        self.room.fig[me].alive = false;
        self.room.fig[me].hp = 0;
        self.happen(hap::OUT, by as u8, me as u8, weapons::PISTOL, (0, 0, 0));
    }

    fn bot_of(&self, ours: bool) -> usize {
        let team = self.room.fig[self.slot].team;
        (0..SLOTS)
            .find(|&j| {
                let f = &self.room.fig[j];
                j != self.slot && f.present && f.bot && f.alive && (f.team == team) == ours
            })
            .unwrap()
    }
}

// ---- fynd 1: the other team's bot offered to take over ---------------------

/// Put out by a bot of the other team in a room where a player who is out
/// may take over a bot of its own, the eye follows that bot first, and
/// `Client::may_take_over` asks only whether the one followed is a bot:
/// the page offers "E: ta över boten" for the other team's bot, and the
/// room refuses the take-over without a word (`State::take_over`:
/// `b.team != f.team`). For the five seconds the eye is on it, the player
/// can take over none of its own.
#[test]
fn review_0097_the_page_does_not_offer_to_take_over_the_one_who_put_it_out() {
    let mut net = Net::new(true);
    let mut c = Client::new();
    let mut now = net.playing(&mut c);
    let me = net.slot;
    let foe = net.bot_of(false);
    net.put_out_by(foe);
    now = net.trip(&mut c, now + 50);
    assert_eq!(c.followed(), Some(foe), "the eye on the one who put it out");
    let team = net.room.fig[me].team;
    let teams: Vec<u8> = net.room.fig.iter().map(|f| f.team).collect();
    let ours = |j: usize| teams[j] == team;
    // What the room does with the press the page offers: nothing.
    if c.may_take_over() == Some(foe) {
        assert!(c.take_over());
        net.trip(&mut c, now + 50);
        assert!(!net.room.fig[me].alive, "the room refuses it");
    }
    assert!(
        c.may_take_over().is_none_or(ours),
        "the page offers to take over {:?}, of the other team",
        c.may_take_over()
    );
}

// ---- what holds: the eye on the one who put the player out ---------------

/// The eye leaves the one who put the player out when it falls or leaves
/// the room, for the player's own team.
#[test]
fn review_0097_the_eye_leaves_the_one_who_put_it_out_when_it_falls_or_goes() {
    for how in ["falls", "goes"] {
        let mut net = Net::new(false);
        let mut c = Client::new();
        let mut now = net.playing(&mut c);
        let foe = net.bot_of(false);
        net.put_out_by(foe);
        now = net.trip(&mut c, now + 50);
        assert_eq!(
            c.followed(),
            Some(foe),
            "{how}: first the one who put it out"
        );
        if how == "falls" {
            net.room.fig[foe].alive = false;
            net.room.fig[foe].hp = 0;
        } else {
            net.room.fig[foe].present = false;
        }
        net.trip(&mut c, now + 50);
        let team = net.room.fig[net.slot].team;
        assert!(
            c.followed().is_some_and(|j| net.room.fig[j].team == team),
            "{how}: then its own team, not {:?}",
            c.followed()
        );
    }
}

// ---- fynd 5: one's own magazine rang one's ears ---------------------------

/// "A dozen shots near it within two seconds, its own too": the player's
/// own shots counted, nobody else's needed. How often the ears ring while
/// the player alone fires a whole magazine, every shot as the room tells
/// it, with nobody else about: the carbine (30 at 100 ms) and the light
/// machine gun (100 at 80 ms). The ringing is a tone of 3.2 s each time,
/// and every other sound is a third weaker while it lasts.
/// Rättat så: only the shots of others count (byggagenten, the owner may
/// say otherwise), and a whole magazine of one's own rings nothing.
#[test]
fn review_0097_one_s_own_magazine_does_not_ring_one_s_ears() {
    let mut rings = Vec::new();
    for w in [weapons::RIFLE, weapons::LMG] {
        let mut net = Net::new(false);
        let mut c = Client::new();
        let mut now = net.playing(&mut c);
        let me = net.slot;
        let gun = weapons::get(w);
        let mut rang = 0;
        let mut dull = 0.0f32;
        for _ in 0..gun.magazine {
            let p = net.room.fig[me].pos(net.room.t);
            net.happen(
                hap::SHOT,
                me as u8,
                arena_rules::NOBODY,
                w,
                (p.0 + 20 * M, p.1, M),
            );
            c.cues.clear();
            now = net.trip(&mut c, now + i64::from(gun.interval) - 40);
            rang += c.cues.iter().filter(|q| q.kind == cue::DEAF).count();
            dull = dull.max(c.deafness(now));
        }
        std::println!(
            "{}: {} shots, the ears rang {rang} times, at most {dull:.2}",
            gun.name,
            gun.magazine
        );
        rings.push(rang);
    }
    assert_eq!(rings, [0, 0], "the carbine's and the light machine gun's");
}

// ---- what holds: no face cut where nothing else is drawn -------------------

/// The branch's test proves that no two faces are drawn in one place. The
/// other half: where a face of a solid is open to the air, something is
/// drawn there, so that cutting a face for another in its plane
/// (`first_of_two`) makes no hole. On every map, every side face of every
/// solid drawn as a box (not a ramp's step, a prop or what breaks), laid
/// on the same grid of 20 cm: each square whose outside no solid fills is
/// covered by some face drawn the same way. (Squares outside which a
/// ramp's step stands are left out: a step hides only up to its slope.)
#[test]
fn review_0097_no_face_is_cut_where_nothing_else_is_drawn() {
    use crate::models::{self, Grid, Lay};
    use arena_rules::geo::Solid;
    use arena_rules::maps::look;
    use std::collections::{HashMap, HashSet};
    const CELL: f32 = 0.2;
    let mut holes_all = 0usize;
    let mut report = String::new();
    for map in MAPS.iter() {
        let grid = Grid::of(map.solids, map.props);
        // (page axis, sign, plane in mm) to the squares covered.
        let mut planes: HashMap<(usize, i32, i32), HashSet<(i32, i32)>> = HashMap::new();
        for l in 0..look::LOOKS as u8 {
            let w = models::look_weights(map.solids, map.props, &grid, l);
            for part in 0..models::LOOK_PARTS as u8 {
                let ms = models::solids_by(
                    map.solids,
                    map.props,
                    &grid,
                    &w,
                    l,
                    part,
                    Lay::World { tile: 2.0 },
                    map.hx,
                    map.hy,
                    crate::three::sun_of(map.theme),
                );
                for m in ms.iter() {
                    for t in m.indices.chunks(3) {
                        let n = m.normals[usize::from(t[0])];
                        let axis = if n[0].abs() > 0.99 {
                            0
                        } else if n[2].abs() > 0.99 {
                            2
                        } else {
                            continue;
                        };
                        let sign = if n[axis] > 0.0 { 1 } else { -1 };
                        let p: [[f32; 3]; 3] =
                            core::array::from_fn(|c| m.positions[usize::from(t[c])]);
                        let plane = (p[0][axis] * 1000.0).round() as i32;
                        let other = 2 - axis;
                        let uv = |q: &[f32; 3]| (q[other], q[1]);
                        let (a, b, c) = (uv(&p[0]), uv(&p[1]), uv(&p[2]));
                        let lo = (a.0.min(b.0).min(c.0), a.1.min(b.1).min(c.1));
                        let hi = (a.0.max(b.0).max(c.0), a.1.max(b.1).max(c.1));
                        let squares = planes.entry((axis, sign, plane)).or_default();
                        let side = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| {
                            (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0)
                        };
                        for i in (lo.0 / CELL).floor() as i32..(hi.0 / CELL).ceil() as i32 {
                            for j in (lo.1 / CELL).floor() as i32..(hi.1 / CELL).ceil() as i32 {
                                let q = ((i as f32 + 0.437) * CELL, (j as f32 + 0.613) * CELL);
                                let (d0, d1, d2) = (side(a, b, q), side(b, c, q), side(c, a, q));
                                if (d0 > 0.0 && d1 > 0.0 && d2 > 0.0)
                                    || (d0 < 0.0 && d1 < 0.0 && d2 < 0.0)
                                {
                                    squares.insert((i, j));
                                }
                            }
                        }
                    }
                }
            }
        }
        // The solids drawn as boxes, and those that fill the space about
        // them, by squares of 4 m.
        let drawn: Vec<&Solid> = map
            .solids
            .iter()
            .enumerate()
            .filter(|&(i, s)| !crate::props::hidden(map.props, i) && !models::breaks(s))
            .map(|(_, s)| s)
            .collect();
        let bucket = 4 * M;
        let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
        for (k, t) in drawn.iter().enumerate() {
            for bx in t.x0.div_euclid(bucket)..=t.x1.div_euclid(bucket) {
                for by in t.y0.div_euclid(bucket)..=t.y1.div_euclid(bucket) {
                    cells.entry((bx, by)).or_default().push(k);
                }
            }
        }
        // What fills the point: nothing, a box, or a ramp's step.
        let fills = |x: i32, y: i32, z: i32| -> (bool, bool) {
            let mut out = (false, false);
            for &k in cells
                .get(&(x.div_euclid(bucket), y.div_euclid(bucket)))
                .map_or(&[][..], |v| &v[..])
            {
                let t = drawn[k];
                if t.x0 <= x && x < t.x1 && t.y0 <= y && y < t.y1 && t.z0 <= z && z < t.z1 {
                    if look::ramp(t.look).is_some() {
                        out.1 = true;
                    } else {
                        out.0 = true;
                    }
                }
            }
            out
        };
        let mut holes = 0usize;
        let mut open = 0usize;
        let mut coplanar = 0usize;
        let mut first = None;
        // (A rail is drawn as posts and bars, Arena 28.)
        for s in drawn.iter().filter(|s| {
            look::ramp(s.look).is_none()
                && s.look != look::RAIL
                && s.look != look::RACK
                && s.look != look::CABLE
        }) {
            for (axis, sign) in [(0usize, -1i32), (0, 1), (1, -1), (1, 1)] {
                let plane = match (axis, sign > 0) {
                    (0, false) => s.x0,
                    (0, true) => s.x1,
                    (_, false) => s.y0,
                    (_, true) => s.y1,
                };
                if sign * plane >= if axis == 0 { map.hx } else { map.hy } {
                    continue;
                }
                let (a0, a1) = if axis == 0 {
                    (s.y0, s.y1)
                } else {
                    (s.x0, s.x1)
                };
                let page_axis = if axis == 0 { 0 } else { 2 };
                let mm = (models::metres(plane) * 1000.0).round() as i32;
                let (ma0, ma1) = (models::metres(a0), models::metres(a1));
                let (mz0, mz1) = (models::metres(s.z0), models::metres(s.z1));
                // The point just outside the face, as `solids_by` asks.
                let out_at = if sign > 0 { plane } else { plane - 1 };
                for i in (ma0 / CELL).floor() as i32..(ma1 / CELL).ceil() as i32 {
                    for j in (mz0 / CELL).floor() as i32..(mz1 / CELL).ceil() as i32 {
                        let q = ((i as f32 + 0.437) * CELL, (j as f32 + 0.613) * CELL);
                        let edge = 0.001;
                        if q.0 < ma0 + edge
                            || q.0 > ma1 - edge
                            || q.1 < mz0 + edge
                            || q.1 > mz1 - edge
                        {
                            continue;
                        }
                        let (qa, qz) = ((q.0 * M as f32) as i32, (q.1 * M as f32) as i32);
                        let (x, y) = if axis == 0 {
                            (out_at, qa)
                        } else {
                            (qa, out_at)
                        };
                        let (boxed, stepped) = fills(x, y, qz);
                        if boxed || stepped {
                            continue;
                        }
                        open += 1;
                        let covered = planes
                            .get(&(page_axis, sign, mm))
                            .is_some_and(|sq| sq.contains(&(i, j)));
                        if !covered {
                            holes += 1;
                            // Another face in the plane, the same way, there.
                            let other = drawn.iter().any(|t| {
                                let (t0, t1, b0, b1) = if axis == 0 {
                                    (t.x0, t.x1, t.y0, t.y1)
                                } else {
                                    (t.y0, t.y1, t.x0, t.x1)
                                };
                                !core::ptr::eq(*t, *s)
                                    && (if sign > 0 { t1 } else { t0 }) == plane
                                    && b0 <= qa
                                    && qa < b1
                                    && t.z0 <= qz
                                    && qz < t.z1
                            });
                            coplanar += usize::from(other);
                            first.get_or_insert((axis, sign, plane, qa, qz, s.look, other));
                        }
                    }
                }
            }
        }
        std::println!(
            "{}: {open} squares open to the air, {holes} drawn by nothing, {coplanar} of them \
             where another face lies in the plane; the first {first:?}",
            map.name
        );
        assert!(open > 10_000, "{}: {open}", map.name);
        if holes > 0 {
            report += &format!("{}: {holes} ({coplanar} coplanar) {first:?}; ", map.name);
        }
        holes_all += holes;
    }
    assert_eq!(holes_all, 0, "{report}");
}
