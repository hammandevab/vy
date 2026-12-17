//! The figures the rules play themselves.
//!
//! A bot buys what its money allows when a round begins, and then makes up
//! its mind every tenth of a second or so: it looks for a figure of the
//! other team it can see, turns towards it and fires once it has had the
//! time a person needs to react, with an aim that gets better while it
//! keeps looking; with a long weapon and a foe far off it ducks to fire.
//! Seeing nobody, it goes to a place worth going to (a spot of the map),
//! or to where it last saw or was hit by someone, and jumps when it has
//! not got further for a while. In the zone game it goes to its zone
//! instead and stays there: the attackers' bots to the zone of the round,
//! or to the one a person of their team stands in; the defenders' bots
//! to the two zones, three and two, and all of them to a zone that is
//! being taken. A blinded bot sees nobody, and none sees through smoke.
//! How quick and how sure they are is the room's choice of three. Its
//! chance is the room's, so a room with bots is as repeatable as one
//! without.

use crate::byn::Spot;
use crate::geo::{dist2, isqrt, Body, Mode, M, P, STAND, STEP};
use crate::shot::{self, V};
use crate::weapons::{self, gear, NONE};
use crate::{faction, mode, nade, trig, Phase, State, NOBODY, SLOTS};

const NAMES: [&str; SLOTS] = [
    "Mutter", "Skruv", "Bricka", "Kugge", "Nit", "Bult", "Vev", "Lager", "Sprint", "Fjäder",
    "Ventil", "Pedal",
];

/// The name of the bot at place `slot`.
pub fn name(slot: usize) -> &'static [u8] {
    NAMES[slot % SLOTS].as_bytes()
}

/// What a bot of faction `fac` buys for `wanted`: it, or what its
/// faction sells in its place (Arena 25), or nothing.
fn instead(fac: u8, wanted: u8) -> Option<u8> {
    let like: &[u8] = match wanted {
        // (And a rifle where the faction sells no long one that aims,
        // granskning 0102, fynd 5.)
        weapons::SNIPER => &[
            weapons::SNIPER,
            weapons::RAIL,
            weapons::HUNTER,
            weapons::AUTO_RIFLE,
            weapons::RIFLE,
        ],
        weapons::AUTO_RIFLE => &[weapons::AUTO_RIFLE, weapons::RIFLE],
        weapons::RIFLE => &[weapons::RIFLE, weapons::AUTO_RIFLE],
        weapons::SHOTGUN => &[weapons::SHOTGUN, weapons::SMG],
        weapons::SMG => &[weapons::SMG, weapons::SHOTGUN],
        weapons::HEAVY_PISTOL => &[weapons::HEAVY_PISTOL, weapons::REVOLVER],
        _ => &[],
    };
    like.iter().copied().find(|&w| faction::sells(fac, w))
}

/// A bot buys at the start of a round: what its faction's shop sells
/// (Arena 25).
pub fn buy(s: &mut State, i: usize) {
    let f = s.fig[i];
    let money = f.money;
    let fac = s.faction_of(i);
    // An axe or a staff (taken over from a player) is no long weapon to a
    // bot: it buys one in its place (granskning 0102, fynd 6).
    if f.primary == NONE || matches!(f.primary, weapons::AXE | weapons::STAFF) {
        let choice = if money >= 4_750 + 1_000 && f.mind.skill == 3 && s.below(4) == 0 {
            instead(fac, weapons::SNIPER)
        } else if money >= 3_100 + 650 && (i + usize::from(s.round)).is_multiple_of(3) {
            // A third of them, in turn, the dearer rifle when they can.
            instead(fac, weapons::AUTO_RIFLE)
        } else if money >= 2_700 + 650 {
            instead(fac, weapons::RIFLE)
        } else if money >= 1_250 + 650 {
            instead(
                fac,
                if s.below(3) == 0 {
                    weapons::SHOTGUN
                } else {
                    weapons::SMG
                },
            )
        } else {
            None
        };
        if let Some(w) = choice {
            s.buy(i, w);
        } else if money >= 700 && f.secondary == faction::first_pistol(fac) && s.below(3) == 0 {
            if let Some(w) = instead(fac, weapons::HEAVY_PISTOL) {
                s.buy(i, w);
            }
        }
    }
    // Explosive now and then, for the other team's barricades (Arena 27):
    // only where the other team has a person, as only people build them
    // (granskning 0104, fynd 8).
    let builders = (0..SLOTS).any(|j| {
        let g = &s.fig[j];
        g.present && !g.bot && s.foes(i, j)
    });
    if s.setup.bots > 0
        && builders
        && f.mind.skill >= 2
        && s.fig[i].money >= gear::C4_PRICE + 1_000
        && s.below(3) == 0
    {
        s.buy(i, gear::C4);
    }
    if s.fig[i].armour < 100 {
        let item = if s.fig[i].money >= gear::VEST_HELMET_PRICE {
            gear::VEST_HELMET
        } else {
            gear::VEST
        };
        s.buy(i, item);
    }
    // With money over they take grenades, as players do: a bursting
    // one most often, a blinding one and smoke now and then; not in a
    // room of easy bots (Arena 9: they took a bursting one only, and
    // seldom).
    if s.setup.bots > 0 {
        // A chemist takes napalm half the time, two for its price
        // (granskning 0102, fynd 5).
        let fire = if fac == faction::CHEMISTS { 2 } else { 0 };
        for (kind, least, one_in) in [
            (nade::HE, 1_000, 2),
            (nade::FLASH, 900, 2),
            (nade::SMOKE, 1_200, 3),
            (nade::FIRE, 600, fire),
        ] {
            if one_in > 0 && s.fig[i].money >= least && s.below(one_in) == 0 {
                s.buy(i, gear::NADE + kind);
            }
        }
    }
}

/// How a bot of `skill` fights in a room whose bots are of `level`: how
/// long it takes to react, how far its aim strays when it first sees
/// someone and when it has looked its fill (65 536ths of a turn), how
/// long that takes, and one time in how many it aims for the head (0:
/// never). The hard ones are what the bots once all were.
fn tune(level: u8, skill: u8) -> (i64, i32, i32, i32, u32) {
    let k = usize::from(skill.clamp(1, 3) - 1);
    match level {
        0 => ([1100, 900, 750][k], [3000, 2500, 2000][k], 420, 1400, 0),
        1 => (
            [800, 650, 500][k],
            [2200, 1700, 1300][k],
            230,
            1100,
            [0, 0, 6][k],
        ),
        _ => (
            [450, 330, 230][k],
            [1100, 800, 500][k],
            40,
            600,
            [0, 0, 2][k],
        ),
    }
}

/// Whether bot `i` at `eye` facing `yaw` sees figure `j` (Arena 23): one
/// in its shadow it sees only near; a chemist sees through smoke. (One
/// its team's scan shows it does not see: it knows where it is,
/// [`known`].)
fn sees_figure(s: &State, i: usize, eye: V, yaw: u16, j: usize) -> bool {
    let now = s.t;
    let b = s.fig[j].body(now);
    if s.shadowed(j) && dist2(b.p, (eye.0 as i32, eye.1 as i32)) > i64::from(SHADOW_SEEN).pow(2) {
        return false;
    }
    sees(s, eye, yaw, &b, s.faction_of(i) != faction::CHEMISTS)
}

/// Bot `i` uses its faction's ability when it is ready and serves
/// (Arena 23): the war cry, the fireball and the gas at a foe it sees
/// and faces, within 25 m; the scan when it has seen nobody for a while
/// into the round; the shadow sometimes on its way, with no foe in sight.
fn use_ability(s: &mut State, i: usize, foe: Option<usize>) {
    let now = s.t;
    let me = s.fig[i];
    let fac = s.faction_of(i);
    // The easiest bots leave it be.
    if fac == faction::NONE || now < me.ability_ready || s.setup.bots == 0 {
        return;
    }
    let into = now - (s.round_t0 + crate::FREEZE);
    let go = match (fac, foe) {
        (faction::BARBARIANS | faction::MAGES | faction::CHEMISTS, Some(j)) => {
            let at = s.fig[j].body(now).p;
            let p = me.body(now).p;
            let (vx, vy) = (
                i64::from(at.0) - i64::from(p.0),
                i64::from(at.1) - i64::from(p.1),
            );
            let aim = trig::yaw_of(vx, vy);
            let off = i32::from(me.yaw.wrapping_sub(aim) as i16).abs();
            // A fireball bursts where it lands, on whoever is there: not
            // with one of its own team on the way or near the foe, nor at
            // a foe so near that the bot is in it (granskning 0097, fynd
            // 3). Gas harms the other team only (fynd 4).
            let near = vx * vx + vy * vy < i64::from(FIREBALL_NEAREST).pow(2);
            let clear = fac != faction::MAGES
                || !near && {
                    let eye = shot::eye_of(&me.body(now));
                    no_mate_near(s, i, j, eye, at)
                        && !(0..SLOTS).any(|k| {
                            let g = &s.fig[k];
                            k != i
                                && g.present
                                && g.alive
                                && g.team == me.team
                                && dist2(g.body(now).p, at) < i64::from(4 * M).pow(2)
                        })
                };
            vx * vx + vy * vy < i64::from(25 * M).pow(2) && off < 2_000 && clear
        }
        (faction::CYBORGS, None) => into > 8_000,
        (faction::INFILTRATORS, None) => into > 5_000 && me.moving && s.below(6) == 0,
        _ => false,
    };
    if go {
        s.use_ability(i);
    }
}

/// Where the nearest of the other team stands that bot `i` at `p` knows
/// of without seeing it (Arena 23): one its team's scan shows, and to a
/// mage one that fired within [`MAGE_HEARS_MS`], not with a silenced
/// pistol (Arena 25).
fn known(s: &State, i: usize, p: P) -> Option<P> {
    let now = s.t;
    let mage = s.faction_of(i) == faction::MAGES;
    (0..SLOTS)
        .filter(|&j| {
            let g = &s.fig[j];
            g.present
                && g.alive
                && s.foes(i, j)
                && (now < g.scanned_until
                    || (mage && now - g.last_shot < MAGE_HEARS_MS && !g.quiet))
        })
        .map(|j| s.fig[j].pos(now))
        .min_by_key(|&q| dist2(p, q))
}

/// How long a mage knows where one of the other team who fired stands:
/// as the page shows it to a player (`MAGE_SEES_MS`).
const MAGE_HEARS_MS: i64 = 2_000;

/// The nearest a mage bot throws its fireball at a foe: past its burst.
const FIREBALL_NEAREST: i32 = 4 * M;

/// How long a bot may go about within [`HEADWAY`] of where it was,
/// moving, before it gives up on what it makes for, and how long it then
/// leaves that place be.
const NO_HEADWAY_MS: i64 = 6_000;
const HEADWAY: i32 = 4 * M;
const GIVE_UP_MS: i64 = 30_000;

/// Whether bot `i` at `p` has gone about within a few metres for
/// [`NO_HEADWAY_MS`], moving all the while: it is not getting to what it
/// makes for, by whatever way it tries (seen: under a weapon on a floor,
/// and between two weapons, one up and one down).
fn no_headway(s: &mut State, i: usize, p: P) -> bool {
    let now = s.t;
    let moving = s.fig[i].moving;
    let m = &mut s.fig[i].mind;
    let home = (m.track.0, m.track.1);
    if !moving || m.track.2 == i32::MIN || dist2(p, home) > i64::from(HEADWAY).pow(2) {
        m.track = (p.0, p.1, 0);
        m.track_t = now;
        return false;
    }
    if now - m.track_t > NO_HEADWAY_MS {
        m.track = (p.0, p.1, 0);
        m.track_t = now;
        return true;
    }
    false
}

/// How far off the next spot a bot goes to is, at least, when it can be.
const SPOT_APART: i32 = 15 * M;

/// How near a bot sees one in its shadow (Arena 23).
const SHADOW_SEEN: i32 = 4 * M;

/// Whether a bot at `eye` facing `yaw` sees the figure that is the body
/// `b`: nothing stands between, and it is in front, or very near; and
/// no smoke between, where `smoke` hides.
fn sees(s: &State, eye: V, yaw: u16, b: &Body, smoke: bool) -> bool {
    let p = b.p;
    let (vx, vy) = (i64::from(p.0) - eye.0, i64::from(p.1) - eye.1);
    let far = vx * vx + vy * vy;
    // Where everyone is on their own the map is wide: a bot does not
    // make out anyone further off than seventy metres. (Who shoots it
    // from there it still turns to.)
    if s.alone() && far > i64::from(70 * M).pow(2) {
        return false;
    }
    if far >= i64::from(8 * M).pow(2) {
        // In front: within 80 degrees of the way it faces, where the
        // cosine is above 0.17 (11/64).
        let (fx, fy) = trig::flat(yaw);
        let dot = i128::from(fx) * i128::from(vx) + i128::from(fy) * i128::from(vy);
        if dot <= 0 {
            return false;
        }
        let one = i128::from(trig::ONE);
        if dot * dot * 64 * 64 < 11 * 11 * one * one * i128::from(far) {
            return false;
        }
    }
    let ground = s.ground();
    // As it is seen: on a ramp's slope (`shot::shown`).
    let b = &shot::shown(&ground, b);
    let (chest, head) = (shot::chest_of(b), shot::head_of(b));
    (shot::clear(&ground, eye, chest) && !(smoke && s.smoked(eye, chest)))
        || (shot::clear(&ground, eye, head) && !(smoke && s.smoked(eye, head)))
}

/// The slot of the best weapon figure `f` has rounds for: the long one,
/// the pistol, or the knife. An axe needs none (granskning 0102, fynd 6).
fn best(f: &crate::Figure) -> u8 {
    let rounds = |slot: usize| u32::from(f.mag[slot]) + u32::from(f.spare[slot]) > 0;
    if f.primary != NONE && (rounds(0) || weapons::melee(f.primary)) {
        0
    } else if f.secondary != NONE && rounds(1) {
        1
    } else {
        2
    }
}

/// Whether bot `i`, a defender posted at the other zone, goes over to
/// zone `z` that is being taken: every other one of those posted with
/// it, by their places in the team (`ZONE_SHARE`), so that half of them
/// go whichever zone it is and whichever match; and any of them when
/// none of the team but it and those at `z` is alive.
fn goes_over(s: &State, i: usize, z: usize) -> bool {
    let me = s.fig[i];
    let theirs = |g: &crate::Figure| g.present && g.alive && g.team == me.team;
    let at_z = |g: &crate::Figure| usize::from(g.mind.zone % 2) == z;
    let before = (0..i)
        .filter(|&j| theirs(&s.fig[j]) && !at_z(&s.fig[j]))
        .count();
    let others = (0..SLOTS)
        .filter(|&j| j != i && theirs(&s.fig[j]) && !at_z(&s.fig[j]))
        .count();
    others == 0 || before % 2 == ZONE_SHARE
}

/// Which of those posted at the other zone go over to one being taken:
/// those of an odd place among them (1), the second and the fourth; or
/// of an even (0), the first and the third.
const ZONE_SHARE: usize = 1;

/// Where the bot at `i` is to be in the zone game: its place at the
/// zone it goes to, and whether it stands in that zone now.
pub(crate) fn zone_post(s: &State, i: usize, p: (i32, i32), z: i32) -> ((i32, i32), bool) {
    let me = &s.fig[i];
    let map = s.the_map();
    let now = s.t;
    let attacks = me.team == s.attack;
    let mut k = usize::from(me.mind.zone % 2);
    if attacks {
        // To the zone a person of the team stands in, if one does.
        for z in 0..2 {
            let held = s.fig.iter().any(|g| {
                g.present && g.alive && !g.bot && g.team == me.team && {
                    let b = g.body(now);
                    map.in_zone(z, b.p, b.z)
                }
            });
            if held {
                k = z;
            }
        }
        // And to the zone the team is taking: there it is to be held.
        if let Some(z) = (0..2).find(|&z| s.zone_up[z]) {
            k = z;
        }
    } else if s.zone_up[k] {
        // Its own zone is being taken: it holds it.
    } else if let Some(z) = (0..2).find(|&z| s.zone_up[z]) {
        // The other zone is being taken: of those posted at this one half
        // go over, and the last of the team whichever it holds; the rest
        // hold their own (granskning 0112, fynd 1, 2 and 4).
        if goes_over(s, i, z) {
            k = z;
        }
    } else {
        // To the zone two or more of the attackers are coming at: those
        // who stand there call for the others.
        for z in 0..2 {
            let c = map.zones[z];
            let coming = s
                .fig
                .iter()
                .filter(|g| {
                    g.present
                        && g.alive
                        && g.team != me.team
                        && dist2(g.pos(now), c) < i64::from(18 * M).pow(2)
                })
                .count();
            if coming >= 2 {
                k = z;
            }
        }
    }
    let c = map.zones[k];
    // Its own place about the middle, so that they do not stand in a
    // heap: two metres out, an eighth of a turn for each number.
    let turn = u16::from(me.mind.post).wrapping_mul(8_192);
    let (fx, fy) = trig::flat(turn);
    let out = i64::from(2 * M);
    let post = (
        c.0 + (i64::from(fx) * out / i64::from(trig::ONE)) as i32,
        c.1 + (i64::from(fy) * out / i64::from(trig::ONE)) as i32,
    );
    // Somewhere it can stand, or the middle.
    let post = if s.ground().fits(post, 0, crate::geo::STAND) {
        post
    } else {
        c
    };
    (post, map.in_zone(k, p, z))
}

/// The bot at `i` decides what to do until it next thinks.
pub fn think(s: &mut State, i: usize) {
    // The race's bots ride and shoot by its own rules (Arena 32).
    if s.race() {
        crate::race_bot::think(s, i);
        return;
    }
    let now = s.t;
    let me = s.fig[i];
    if !me.alive || !matches!(s.phase, Phase::Play | Phase::Freeze) {
        s.fig[i].trigger = false;
        s.fig[i].mind.think_at = now + 400;
        if (me.moving || me.duck) && me.alive {
            s.moved(i, now, (me.dir, false, false, false), false, false);
        }
        return;
    }
    if s.phase == Phase::Freeze {
        // They do not all set off at once: some wait a moment. Those who
        // defend a zone wait less: they are to be there first.
        let wait = i64::from(s.below(1_900));
        let defends = s.setup.mode == mode::ZONES && me.team != s.attack;
        s.fig[i].mind.think_at = s.phase_end + 100 + if defends { wait / 4 } else { wait };
        return;
    }
    // A weapon on the ground where it stands, of a slot it has nothing
    // in: it takes it, and fights on with the best it has.
    if let Some(id) = s.drop_for(i) {
        s.pick(i, id);
        let want = best(&s.fig[i]);
        if s.fig[i].hand != want && s.fig[i].hand < 3 {
            s.take(i, want);
        }
    }
    let me = s.fig[i];
    let body = me.body(now);
    let p = body.p;
    let eye = shot::eye_of(&shot::shown(&s.ground(), &body));
    let zones = s.setup.mode == mode::ZONES;
    let (react, first_error, rest_error, settle, head) = tune(s.setup.bots, me.mind.skill);
    // Blinded, it sees nobody and stays where it is.
    let blind = now < me.blind;

    // Explosive set within its reach and half a metre, its own team's or
    // the other's: it runs straight away from it and does nothing else
    // until it is out of it (granskning 0104, fynd 2: bots put out their
    // own team with it).
    let near_c4 = s
        .nades
        .iter()
        .filter(|n| n.kind == nade::C4 && n.fuse > now)
        .map(|n| (n.p.0, n.p.1))
        .find(|&q| dist2(q, p) < i64::from(nade::C4_REACH + M / 2).pow(2));
    if let Some(c) = near_c4 {
        let (dx, dy) = (
            i64::from(p.0) - i64::from(c.0),
            i64::from(p.1) - i64::from(c.1),
        );
        let away = if dx == 0 && dy == 0 {
            me.yaw.wrapping_add(32_768)
        } else {
            trig::yaw_of(dx, dy)
        };
        let dir = (away >> 8) as u8;
        if !me.moving || turned(me.dir, dir, 3) || me.duck {
            s.moved(i, now, (dir, true, false, false), false, false);
        }
        s.fig[i].trigger = false;
        s.fig[i].mind.think_at = now + 150;
        return;
    }

    // The foe it fights, while it still sees it; else two others, in
    // turn, so that each is looked for a few times a second.
    let is_foe =
        |s: &State, j: usize| j < SLOTS && s.fig[j].present && s.fig[j].alive && s.foes(i, j);
    let mut foe: Option<(i64, usize)> = None;
    let current = usize::from(me.mind.foe);
    if blind {
        // Nobody.
    } else if is_foe(s, current) && sees_figure(s, i, eye, me.yaw, current) {
        foe = Some((0, current));
    } else {
        let mut looked = 0;
        let mut k = usize::from(me.mind.look);
        for _ in 0..SLOTS {
            k = (k + 1) % SLOTS;
            if !is_foe(s, k) || k == current {
                continue;
            }
            looked += 1;
            if sees_figure(s, i, eye, me.yaw, k) {
                foe = Some((0, k));
                break;
            }
            if looked == 2 {
                break;
            }
        }
        s.fig[i].mind.look = k as u8;
    }

    // Where everyone is on their own, one with nothing but its knife
    // does not go for a foe further off than a few steps: it looks for a
    // weapon first.
    if let Some((_, j)) = foe {
        let bare = me.primary == NONE && me.secondary == NONE;
        if s.alone() && bare && dist2(p, s.fig[j].pos(now)) > i64::from(6 * M).pow(2) {
            foe = None;
        }
    }
    // Its faction's ability, when it serves (Arena 23).
    if !blind {
        use_ability(s, i, foe.map(|(_, j)| j));
    }
    // Seeing nobody, it goes to the nearest it knows of: one its team's
    // scan shows, or to a mage one that just fired (granskning 0096,
    // fynd 1: it shot through walls at those the scan showed).
    if foe.is_none() && !blind {
        if let Some(q) = known(s, i, p) {
            s.fig[i].mind.lead = q;
            s.fig[i].mind.lead_t = now;
        }
    }
    let skill = me.mind.skill;
    if let Some((_, j)) = foe {
        let m = &mut s.fig[i].mind;
        if m.foe != j as u8 {
            m.foe = j as u8;
            m.seen = now;
            m.burst = 0;
        }
        let g = s.fig[j];
        let there = shot::shown(&s.ground(), &g.body(now));
        // Where the foe will be a moment on.
        let step = g.step();
        let q = (there.p.0 + step.0 * 60, there.p.1 + step.1 * 60);
        s.fig[i].mind.lead = q;
        s.fig[i].mind.lead_t = now;
        let aim_z = if head > 0 && s.below(head) == 0 {
            shot::head_of(&there).2
        } else {
            shot::chest_of(&there).2
        };
        let dx = i64::from(q.0) - eye.0;
        let dy = i64::from(q.1) - eye.1;
        let flat = crate::geo::isqrt(dx * dx + dy * dy);
        let yaw = trig::yaw_of(dx, dy);
        let pitch = trig::pitch_of(flat, aim_z - eye.2);
        // The error shrinks from its first size to a tenth of it, and
        // what never leaves it, while it looks.
        let looked = (now - s.fig[i].mind.seen).clamp(0, i64::from(settle)) as i32;
        let whole = settle + settle / 10;
        let e = first_error * (whole - looked) / whole + rest_error;
        let ex = s.below(2 * e as u32 + 1) as i32 - e;
        let ey = s.below(e as u32 + 1) as i32 - e / 2;
        s.fig[i].yaw = (i32::from(yaw) + ex) as u16;
        s.fig[i].pitch = (i32::from(pitch) + ey).clamp(-15_000, 15_000) as i16;

        // A sniper scopes; the best weapon it has rounds for in hand,
        // and a magazine in it: two that have fired theirs empty at
        // each other do not stand and look at each other.
        let want = best(&s.fig[i]);
        if s.fig[i].hand != want {
            s.take(i, want);
        }
        {
            let f = s.fig[i];
            let slot = usize::from(f.hand.min(1));
            if f.hand < 2 && f.mag[slot] == 0 && f.reload_end == i64::MAX {
                s.reload(i);
            }
        }
        if weapons::scoped(s.fig[i].weapon()) && !s.fig[i].scoped {
            s.scope(i, true);
        }
        let w = weapons::get(s.fig[i].weapon());
        let ready = now - s.fig[i].mind.seen >= react;
        let in_reach = dist2(p, q) <= i64::from(w.reach).pow(2);
        // Friendly fire is on: it holds its fire while one of its own
        // team stands near the line to the foe, nearer than the foe (with
        // room for how its shots stray).
        let clear = no_mate_near(s, i, j, eye, there.p);
        // Before it has taken its aim it may still try a shot, as a
        // player does who snaps at someone just seen: one, with the aim
        // as far off as it still is (Arena 9).
        let snap = !ready && w.magazine > 0 && s.below(SNAP[usize::from(s.setup.bots.min(2))]) == 0;
        let f = &mut s.fig[i];
        let loaded = w.magazine == 0 || f.mag[usize::from(f.hand.min(1))] > 0;
        if (ready || snap) && in_reach && loaded && clear && f.reload_end == i64::MAX {
            if !f.trigger {
                f.trigger = true;
                f.mind.burst = if w.automatic && ready {
                    3 + (now % 4) as u8
                } else {
                    1
                };
            }
        } else {
            f.trigger = false;
        }
        // Stand to fire a long weapon; step aside with a short one.
        let side = f.mind.side;
        let (moving, dir) = match w.slot {
            weapons::Slot::Primary if w.automatic && w.speed >= 300 => (true, side),
            weapons::Slot::Primary => (false, side),
            _ => (true, side),
        };
        let walk_yaw = (i32::from(yaw) + i32::from(dir) * 16_384) as u16;
        let knife = w.magazine == 0;
        let (dir8, moving) = if knife {
            ((yaw >> 8) as u8, true)
        } else {
            ((walk_yaw >> 8) as u8, moving)
        };
        // In the game of the flag it stands to fight only one near and in
        // its reach, and nobody while it carries the flag: else it goes on
        // for the flag or home, aiming and firing as it goes (Arena 26).
        let carries = s.flag.by == i as u8;
        let near = dist2(p, q) <= i64::from(FLAG_FIGHT).pow(2);
        let (dir8, moving) = if s.flag_game() && (carries || !in_reach || !near) {
            flag_walk(s, i, p).unwrap_or((dir8, moving))
        } else {
            (dir8, moving)
        };
        if s.below(5) == 0 {
            s.fig[i].mind.side = -side;
        }
        // Standing to fire at someone far off, the better of them duck.
        let far = dist2(p, q) > i64::from(12 * M).pow(2);
        let duck = !moving && far && skill >= 2;
        // A way a hair off the one it goes is kept, and one that stands
        // has no way: nothing to take afresh (granskning 0063, fynd 1).
        let f = s.fig[i];
        if (moving && turned(f.dir, dir8, 3)) || f.moving != moving || f.duck != duck {
            s.moved(i, now, (dir8, moving, false, duck), false, false);
        }
        s.fig[i].mind.stuck = 0;
        s.fig[i].mind.think_at = now + 80 + i64::from(s.below(40));
        return;
    }

    // Nobody in sight.
    {
        let f = &mut s.fig[i];
        f.trigger = false;
        f.mind.foe = NOBODY;
    }
    // A barricade built across its way: one of the other team's it
    // stands and shoots down, its best weapon in hand, when none of its
    // own stands near the line; at one of its own team's it goes
    // somewhere else (Arena 22, granskning 0095, fynd 2).
    let ahead = barricade_ahead(s, i, &body);
    if let Some((_, true)) = ahead {
        s.fig[i].mind.stuck = s.fig[i].mind.stuck.max(6);
    }
    // One of the other team's: a shot barely wears it since Arena 27.
    // With explosive the bot sets it there and gets away from it (the
    // flight above); without, it shoots it down as before, which takes
    // a while (granskning 0104, fynd 1: its way to a zone, or to the flag,
    // goes through it again however often it goes somewhere else).
    if let Some((mid, false)) = ahead {
        let f = s.fig[i];
        if f.c4 > 0 {
            if f.hand != weapons::C4_HAND {
                s.take(i, weapons::C4_HAND);
            } else if now >= f.ready {
                let yaw = trig::yaw_of(mid.0 - eye.0, mid.1 - eye.1);
                s.set_c4(i, yaw);
                s.fig[i].mind.stuck = s.fig[i].mind.stuck.max(6);
            }
            if s.fig[i].moving {
                let dir = s.fig[i].dir;
                s.moved(i, now, (dir, false, false, false), false, false);
            }
            s.fig[i].mind.think_at = now + 150;
            return;
        }
        // Where it goes to a spot it goes somewhere else, which gets it
        // past sooner: a shot barely wears a barricade.
        if !zones && !s.flag_game() {
            s.fig[i].mind.stuck = s.fig[i].mind.stuck.max(6);
        } else if zones && s.fig[i].team == s.attack && s.fig[i].mind.zone & 0x80 == 0 {
            // An attacker goes for the other zone, once a round (the
            // high bit says it has): its way to this one goes through
            // the barricade however often it goes somewhere else.
            s.fig[i].mind.zone = (s.fig[i].mind.zone ^ 1) | 0x80;
            s.fig[i].mind.stuck = s.fig[i].mind.stuck.max(6);
        } else if !no_mate_near(s, i, NOBODY_SLOT, eye, (mid.0 as i32, mid.1 as i32)) {
            let dir = s.fig[i].dir;
            if s.fig[i].moving {
                s.moved(i, now, (dir, false, false, false), false, false);
            }
            s.fig[i].mind.think_at = now + 200;
            return;
        } else {
            let want = best(&s.fig[i]);
            if s.fig[i].hand != want {
                s.take(i, want);
            }
            let f = s.fig[i];
            let slot = usize::from(f.hand.min(1));
            if f.hand < 2 && f.mag[slot] == 0 && f.reload_end == i64::MAX {
                s.reload(i);
            }
            let (dx, dy) = (mid.0 - eye.0, mid.1 - eye.1);
            let flat = isqrt(dx * dx + dy * dy);
            let f = &mut s.fig[i];
            f.yaw = trig::yaw_of(dx, dy);
            f.pitch = trig::pitch_of(flat, mid.2 - eye.2);
            f.trigger = true;
            f.mind.burst = 3;
            if f.moving {
                let dir = f.dir;
                s.moved(i, now, (dir, false, false, false), false, false);
            }
            s.fig[i].mind.think_at = now + 150;
            return;
        }
    }
    if s.fig[i].scoped {
        s.scope(i, false);
    }
    let f = s.fig[i];
    let slot = usize::from(f.hand.min(1));
    let w = weapons::get(f.weapon());
    if f.hand < 2
        && w.magazine > 0
        && u32::from(f.mag[slot]) * 3 < u32::from(w.magazine)
        && f.spare[slot] > 0
    {
        s.reload(i);
    } else if f.nade_in_hand().is_none() && f.hand != best(&f) {
        s.take(i, best(&f));
    }
    let map = s.the_map();
    let spots = s.nav.spots();
    // With a grenade and a foe just lost from sight: a blinding one to
    // go after it, a bursting one where it hides, or, badly hurt, smoke
    // between them to get away. One already in hand that still fits is
    // thrown. (The easy ones do not: they carry none.)
    if !blind && s.setup.bots > 0 && f.mind.lead_t > 0 {
        if let Some(kind) = nade_for(s, i, p) {
            if f.nade_in_hand() != Some(kind) {
                s.take(i, nade::SLOT + kind);
                s.fig[i].mind.think_at = now + i64::from(nade::DRAW) + 20;
                return;
            }
            let lead = f.mind.lead;
            // Smoke goes a few steps towards the foe, the others to it.
            let far = isqrt(dist2(p, lead));
            let to = if kind == nade::SMOKE {
                far.min(i64::from(4 * M))
            } else {
                far
            };
            let yaw = trig::yaw_of(
                i64::from(lead.0) - i64::from(p.0),
                i64::from(lead.1) - i64::from(p.1),
            );
            // Higher the further it is to go: a tenth of a turn at most.
            let metres = (to / i64::from(M)) as i32;
            let pitch = (600 + metres * 260).min(6_500) as i16;
            s.throw(i, yaw, pitch, crate::nade::BOT_FORCE);
            s.fig[i].mind.lead_t = 0;
            s.fig[i].mind.think_at = now + 300;
            return;
        }
    }
    if !blind && spray(s, i, body) {
        return;
    }
    if f.nade_in_hand().is_some() {
        s.take(i, best(&f));
    }
    if s.alone() {
        go_alone(s, i, body, blind);
        return;
    }
    // In the zone game it has a place to be, and does not leave its zone
    // to look for someone.
    let post = zones.then(|| zone_post(s, i, p, body.z));
    // In the game of the flag it goes for the flag, home with it, or
    // after the one who has it (Arena 26).
    let flag = s.flag_game().then(|| s.flag_goal(i));
    let carries = flag.is_some_and(|(_, c)| c);
    let chases = match post {
        Some((_, true)) => false,
        Some(_) => now - f.mind.lead_t < 2_000,
        None => now - f.mind.lead_t < 4_000,
    };
    // Where it is going: where it last saw someone, while that is fresh,
    // else its place at its zone, or its spot, and another spot once it
    // is there.
    let target = if blind {
        p
    } else if let Some((goal, _)) = flag {
        // (Not after one lost from sight: the flag is what it is about.)
        goal
    } else if chases && f.mind.lead_t > 0 {
        f.mind.lead
    } else if let Some((post, _)) = post {
        post
    } else {
        let goal = usize::from(f.mind.goal) % spots.max(1);
        let spot = map.spot(goal);
        // At its spot it looks about for a moment, and then goes on to
        // another.
        // Not back to one near by: a bot that went to and fro between two
        // spots a few metres apart was seen to run the same way back and
        // forth (the owner, 14 December). A few draws for one
        // [`SPOT_APART`] off, the last kept as it falls.
        if dist2(p, spot) < i64::from(2 * M).pow(2) && s.below(8) == 0 {
            let mut next = s.below(spots.max(1) as u32) as u8;
            for _ in 0..3 {
                let there = map.spot(usize::from(next) % spots.max(1));
                if dist2(there, spot) >= i64::from(SPOT_APART).pow(2) {
                    break;
                }
                next = s.below(spots.max(1) as u32) as u8;
            }
            s.fig[i].mind.goal = next;
        }
        map.spot(usize::from(s.fig[i].mind.goal) % spots.max(1))
    };
    // The spot nearest the target, and the way there.
    let mut best = (u16::MAX, 0usize);
    for k in 0..spots {
        let d = dist2(map.spot(k), target);
        let close = (d / i64::from(M).pow(2)).min(i64::from(u16::MAX - 1)) as u16;
        if close < best.0 {
            best = (close, k);
        }
    }
    let mut by_way = false;
    // (To the flag it goes all the way: it is taken within a metre.)
    let there = if flag.is_some() && !carries {
        M / 3
    } else {
        2 * M
    };
    let toward = if dist2(p, target) < i64::from(there).pow(2) {
        None
    } else if flag.is_some() && !blind {
        Some(flag_way(s, p, body.z, target))
    } else if dist2(map.spot(best.1), target) < dist2(p, target) {
        by_way = true;
        s.nav.toward(p, best.1, 3)
    } else {
        Some(target)
    };
    // Led along a way it thinks again when it is where it was sent: the
    // way turns there, and walking on would take it past the turn.
    let arrive = match toward {
        Some(q) if by_way => {
            let far = isqrt(dist2(p, q));
            (far / i64::from(f.speed().max(1))).max(80)
        }
        _ => i64::MAX,
    };
    let (moving, dir8, yaw) = match toward {
        Some(q) => {
            let yaw = trig::yaw_of(
                i64::from(q.0) - i64::from(p.0),
                i64::from(q.1) - i64::from(p.1),
            );
            // 64 ways to walk: a bot does not turn for every square.
            (true, ((yaw.wrapping_add(512) >> 10) << 2) as u8, yaw)
        }
        None if post.is_some() && !blind => {
            // At its place by the zone: it watches the way the others
            // come from, the end of the map they began at, and a little
            // to each side of it.
            s.fig[i].mind.lead_t = 0;
            let their = s.the_map().facing(s.side(1 - f.team)).wrapping_add(32_768);
            let wide = if f.team == s.attack { 20_000 } else { 12_000 };
            (
                false,
                f.dir,
                their
                    .wrapping_add(s.below(wide) as u16)
                    .wrapping_sub((wide / 2) as u16),
            )
        }
        None => {
            // There: look about.
            s.fig[i].mind.lead_t = 0;
            (
                false,
                f.dir,
                f.yaw
                    .wrapping_add(s.below(16_384) as u16)
                    .wrapping_sub(8_192),
            )
        }
    };
    // Those who defend a zone duck at their place by it.
    let hold = !moving && post.is_some() && f.team != s.attack && !blind;
    s.fig[i].yaw = yaw;
    s.fig[i].pitch = 0;
    // On its way and no further than it was: something low is in the
    // way. It jumps, and after a few jumps it goes somewhere else.
    let mut jump = false;
    {
        let m = &mut s.fig[i].mind;
        if moving && dist2(p, m.was) < i64::from(M / 4).pow(2) {
            m.stuck = m.stuck.saturating_add(1);
            jump = m.stuck.is_multiple_of(2);
        } else {
            m.stuck = 0;
        }
        m.was = p;
    }
    if s.fig[i].mind.stuck >= 6 {
        s.fig[i].mind.stuck = 0;
        s.fig[i].mind.lead_t = 0;
        s.fig[i].mind.goal = s.below(spots.max(1) as u32) as u8;
    }
    let f = s.fig[i];
    if (moving && turned(f.dir, dir8, 1))
        || f.moving != moving
        || f.walking
        || f.duck != hold
        || jump
    {
        s.moved(i, now, (dir8, moving, false, hold), jump, false);
    }
    s.fig[i].mind.think_at = now + (180 + i64::from(s.below(100))).min(arrive);
    slide_past(s, i);
}

/// How near a foe a bot stands to fight it in the game of the flag.
const FLAG_FIGHT: i32 = 12 * M;

/// Which way bot `i` at `p` walks in the game of the flag, as it fights:
/// to the flag, after the one who carries it, or home with it, by the
/// ways where a spot is nearer there than it is; `None` there.
fn flag_walk(s: &mut State, i: usize, p: P) -> Option<(u8, bool)> {
    let (goal, carries) = s.flag_goal(i);
    let there = if carries { 2 * M } else { M / 3 };
    if dist2(p, goal) < i64::from(there).pow(2) {
        return None;
    }
    let z = s.fig[i].body(s.t).z;
    let q = flag_way(s, p, z, goal);
    let yaw = trig::yaw_of(
        i64::from(q.0) - i64::from(p.0),
        i64::from(q.1) - i64::from(p.1),
    );
    Some(((yaw >> 8) as u8, true))
}

/// The next point on a bot's way from `p` (its feet at `z`) to `goal` in
/// the game of the flag: straight there when nothing stands between at
/// the waist, else by the bots' lattice to the goal itself
/// (`nav::Nav::toward_point`). A bot used to head for the spot nearest
/// the goal, and stop there or behind a wall (granskning 0103, fynd 2).
fn flag_way(s: &mut State, p: P, z: i32, goal: P) -> P {
    let ground = s.ground();
    // The goal's height: the flag's where it lies (on the balcony, say),
    // else the bot's own.
    let gz = if (s.flag.p.0, s.flag.p.1) == goal {
        s.flag.p.2
    } else {
        z
    };
    let at_waist = |q: P, z: i32| (i64::from(q.0), i64::from(q.1), i64::from(z + M / 2));
    if (gz - z).abs() <= STEP && shot::clear(&ground, at_waist(p, z), at_waist(goal, gz)) {
        return goal;
    }
    s.nav
        .toward_point(p, goal, 3)
        .filter(|&q| dist2(q, p) > i64::from(M / 4).pow(2))
        .unwrap_or(goal)
}

/// Where everyone is on their own, the bot at `i` sees nobody: it goes
/// into the ring as it will be in a little while if it is outside it;
/// else after someone it just lost sight of; else to a weapon or gear it
/// wants that lies within reach; else about the map, to places of its
/// ways inside the ring the ring closes to. It goes by the ways
/// ([`step_alone`]).
fn go_alone(s: &mut State, i: usize, body: Body, blind: bool) {
    let now = s.t;
    let f = s.fig[i];
    let (p, z) = (body.p, body.z);
    let ways = crate::ways::of(s.map);
    let (c, r) = s.storm.ring(now + 10_000);
    let (nc, nr) = s.storm.next(now);
    let out = |q: P, cc: P, rr: i32| dist2(q, cc) > i64::from((rr - 3 * M).max(0)).pow(2);
    let target: Option<Spot> = if blind {
        None
    } else if out(p, c, r) {
        Some((c.0, c.1, 0))
    } else if f.mind.lead_t > 0 && now - f.mind.lead_t < 4_000 {
        Some((f.mind.lead.0, f.mind.lead.1, z))
    } else if let Some(d) = wanted_drop(s, i, p, z) {
        Some(d)
    } else if ways.is_empty() {
        None
    } else {
        let mut w = usize::from(f.mind.way) % ways.len();
        let at = ways.at[w];
        let here = dist2(p, (at.0, at.1)) < i64::from(2 * M).pow(2) && (z - at.2).abs() < M;
        if here || out((at.0, at.1), nc, nr) {
            for _ in 0..8 {
                let k = s.below(ways.len() as u32) as usize;
                let a = ways.at[k];
                if !out((a.0, a.1), nc, nr) {
                    w = k;
                    break;
                }
            }
            s.fig[i].mind.way = w as u16;
        }
        Some(ways.at[w])
    };
    // What it makes for, it comes nearer to; or after a while it gives up
    // on it and goes elsewhere.
    let target = match target {
        Some(t) if no_headway(s, i, p) => {
            let m = &mut s.fig[i].mind;
            (m.gave_up, m.gave_up_until) = ((t.0, t.1), now + GIVE_UP_MS);
            m.avoid = m.heading;
            m.lead_t = 0;
            if !ways.is_empty() {
                let w = s.below(ways.len() as u32) as u16;
                s.fig[i].mind.way = w;
                Some(ways.at[usize::from(w) % ways.len()])
            } else {
                None
            }
        }
        t => t,
    };
    let toward = target.and_then(|t| step_alone(s, i, p, z, t));
    let (moving, dir8, yaw) = match toward {
        Some(q) => {
            let yaw = trig::yaw_of(
                i64::from(q.0) - i64::from(p.0),
                i64::from(q.1) - i64::from(p.1),
            );
            (true, (yaw.wrapping_add(128) >> 8) as u8, yaw)
        }
        None => {
            s.fig[i].mind.lead_t = 0;
            (
                false,
                f.dir,
                f.yaw
                    .wrapping_add(s.below(16_384) as u16)
                    .wrapping_sub(8_192),
            )
        }
    };
    s.fig[i].yaw = yaw;
    s.fig[i].pitch = 0;
    let mut jump = false;
    {
        let m = &mut s.fig[i].mind;
        if moving && dist2(p, m.was) < i64::from(M / 4).pow(2) {
            m.stuck = m.stuck.saturating_add(1);
            jump = m.stuck.is_multiple_of(2);
            // The place it was making for is not to be got to from here
            // as it looked: another, until it is at a place.
            if m.heading != u16::MAX {
                m.avoid = m.heading;
            }
        } else {
            m.stuck = 0;
        }
        m.was = p;
    }
    if s.fig[i].mind.stuck >= 6 && !ways.is_empty() {
        s.fig[i].mind.stuck = 0;
        s.fig[i].mind.lead_t = 0;
        s.fig[i].mind.way = s.below(ways.len() as u32) as u16;
    }
    // On its way it thinks again when it is where it was sent.
    let arrive = match toward {
        Some(q) => (isqrt(dist2(p, q)) / i64::from(f.speed().max(1))).max(80),
        None => i64::MAX,
    };
    let f = s.fig[i];
    // A way within a step of the one it goes is kept: from a little
    // further on, the way to the same place is a hair to one side, and
    // nothing is gained by setting out afresh.
    let same_way = f.moving && moving && !turned(f.dir, dir8, 1);
    if !same_way || f.walking || f.duck || jump {
        s.moved(i, now, (dir8, moving, false, false), jump, false);
    }
    // The further the nearest other is, the less often it looks about:
    // on its way it still thinks when it is where it was sent.
    let nearest = (0..SLOTS)
        .filter(|&j| j != i && s.fig[j].alive)
        .map(|j| dist2(p, s.fig[j].pos(now)))
        .min()
        .unwrap_or(i64::MAX);
    let (every, more) = if nearest < i64::from(15 * M).pow(2) {
        (180, 100)
    } else if nearest < i64::from(40 * M).pow(2) {
        (260, 120)
    } else {
        (450, 180)
    };
    s.fig[i].mind.think_at = now + (every + i64::from(s.below(more))).min(arrive);
    slide_past(s, i);
}

/// Whether the way `to` is more than `keep` of the 256 ways off `from`.
fn turned(from: u8, to: u8, keep: u8) -> bool {
    (from.wrapping_sub(to) as i8).unsigned_abs() > keep
}

/// A bot that walks into something slides along it with what of its step
/// goes that way, and the rules take such a slide a millisecond at a time
/// (granskning 0063, fynd 1). One that slides at less than half its pace
/// goes aslant instead, half a quarter of a turn towards where it slides:
/// it gets past sooner, and its steps are alike for long again. It thinks
/// again a little sooner.
fn slide_past(s: &mut State, i: usize) {
    let now = s.t;
    let f = s.fig[i];
    // A slow slide is taken a step or two at a time: a longer stretch of
    // steps alike is no slow slide.
    if !f.moving || f.run_end > now + 2 {
        return;
    }
    let b = f.body(now);
    let map = s.ground();
    let d = f.want.d[usize::from(b.ducked)];
    let slow = match f.course().ground(&map).choose(&b, d, b.height()) {
        Mode::AlongX => 2 * d.0.abs() < d.1.abs(),
        Mode::AlongY => 2 * d.1.abs() < d.0.abs(),
        _ => false,
    };
    if !slow {
        return;
    }
    let yaw = trig::yaw_of(i64::from(d.0.signum()), i64::from(d.1.signum()));
    let dir8 = (yaw.wrapping_add(128) >> 8) as u8;
    s.moved(i, now, (dir8, true, f.walking, f.duck), false, false);
    let m = &mut s.fig[i].mind;
    m.think_at = m.think_at.min(now + 120);
}

/// What lies within reach that the bot at `i` (at `p`, its feet at `z`)
/// wants, the nearest: a weapon of a slot it has none in, a long one
/// when it has only a pistol, a vest or a grenade it has none of; not
/// outside the ring.
fn wanted_drop(s: &State, i: usize, p: P, z: i32) -> Option<Spot> {
    let f = &s.fig[i];
    let now = s.t;
    let mut best: Option<(i64, Spot)> = None;
    for d in s.drops.iter().filter(|d| d.lies()) {
        let far = dist2(p, (d.p.0, d.p.1));
        if far > i64::from(40 * M).pow(2) || (d.p.2 - z).abs() > 4 * M {
            continue;
        }
        // Not one it gave up on getting to.
        if now < f.mind.gave_up_until && dist2((d.p.0, d.p.1), f.mind.gave_up) < i64::from(M).pow(2)
        {
            continue;
        }
        if s.storm.outside(now + 5_000, (d.p.0, d.p.1)) {
            continue;
        }
        let wants = if crate::drops::is_gear(d.weapon) {
            s.wants_gear(i, d.weapon)
        } else if crate::weapons::flies(d.weapon).is_some() {
            // (Nor a staff, Arena 25.)
            false
        } else if crate::drops::slot_of(d.weapon) == 0 {
            f.primary == NONE
        } else {
            f.primary == NONE && f.secondary == NONE
        };
        if wants && best.is_none_or(|(b, _)| far < b) {
            best = Some((far, d.p));
        }
    }
    best.map(|(_, at)| at)
}

/// Where a bot at `p`, its feet at `z`, walks next on its way to `t`: to
/// `t` itself when it is near and on the same height; else, of the
/// places of the map's ways near it on its height that it sees, to the
/// one from which the way to `t` is shortest counting the way there;
/// standing at a place, on to the next place of the way. None once it is
/// there.
fn step_alone(s: &mut State, i: usize, p: P, z: i32, t: Spot) -> Option<P> {
    let now = s.t;
    let tp = (t.0, t.1);
    let near_t = dist2(p, tp);
    if near_t < i64::from(M / 3).pow(2) && (z - t.2).abs() < M {
        return None;
    }
    let ways = crate::ways::of(s.map);
    let ground = s.ground();
    // Whether it walks straight from `a` to `b` as far as can be seen
    // cheaply: nothing just over its knees or at its head between them,
    // so no sill, crate, rail or lintel. (A line at the waist went
    // through windows.)
    let open = |a: P, za: i32, b: P, zb: i32| {
        let at = |q: P, h: i32| (i64::from(q.0), i64::from(q.1), i64::from(h));
        shot::clear(
            &ground,
            at(a, za + STEP + M / 20),
            at(b, zb + STEP + M / 20),
        ) && shot::clear(
            &ground,
            at(a, za + STAND - M / 10),
            at(b, zb + STAND - M / 10),
        )
    };
    if ways.is_empty()
        || (near_t < i64::from(6 * M).pow(2) && (z - t.2).abs() < M && open(p, z, tp, t.2))
    {
        s.fig[i].mind.heading = u16::MAX;
        return Some(tp);
    }
    let m = &mut s.fig[i].mind;
    // A spot within a metre of the last one, on its height, has the same
    // place nearest it near enough: the ring's middle moves a little at
    // every look while the ring closes.
    let same = dist2((m.aim.0, m.aim.1), tp) < i64::from(M).pow(2) && m.aim.2 == t.2;
    let goal = if same && m.aim_place != u16::MAX {
        usize::from(m.aim_place)
    } else {
        let goal = ways.nearest(tp, t.2)?;
        (m.aim, m.aim_place) = (t, goal as u16);
        goal
    };
    let avoid = s.fig[i].mind.avoid;
    let dist = s.paths.to(ways, goal, now);
    // The best few places near it, by the way to `t` through each.
    const MOST: usize = 24;
    let mut cand = [(u32::MAX, 0usize, false); MOST];
    let mut n = 0;
    for (k, a) in ways.at.iter().enumerate() {
        let far = dist2(p, (a.0, a.1));
        if far > i64::from(10 * M).pow(2) || dist[k] == crate::ways::FAR {
            continue;
        }
        let level = (a.2 - z).abs() <= 12 * M / 10;
        let score = (isqrt(far) / i64::from(M / 10)) as u32 + u32::from(dist[k]);
        let mut at = n.min(MOST - 1);
        if n == MOST && score >= cand[MOST - 1].0 {
            continue;
        }
        while at > 0 && score < cand[at - 1].0 {
            cand[at] = cand[at - 1];
            at -= 1;
        }
        cand[at] = (score, k, level);
        n = (n + 1).min(MOST);
    }
    let mut to: Option<(usize, P)> = None;
    // The place it was making for, while it is still on the way to it
    // and among the best: on a stair it is of another height than the
    // feet, and the place at the foot of the stair, which is, would turn
    // it back down (Arena 9: bots went up and down the stairs of Byn).
    let heading = usize::from(s.fig[i].mind.heading);
    if heading != usize::from(avoid)
        && cand[..n].iter().any(|&(_, k, _)| k == heading)
        && dist2(p, (ways.at[heading].0, ways.at[heading].1)) >= i64::from(6 * M / 10).pow(2)
    {
        to = Some((heading, (ways.at[heading].0, ways.at[heading].1)));
    }
    for &(_, k, level) in &cand[..n] {
        if to.is_some() || !level {
            continue;
        }
        let a = ways.at[k];
        if dist2(p, (a.0, a.1)) < i64::from(6 * M / 10).pow(2) {
            // At the place: on to the next place of the way, or to `t`.
            s.fig[i].mind.avoid = u16::MAX;
            if k == goal {
                s.fig[i].mind.heading = u16::MAX;
                return Some(tp);
            }
            to = ways
                .from(k)
                .iter()
                .map(|&j| usize::from(j))
                .min_by_key(|&j| u32::from(crate::ways::length(a, ways.at[j])) + u32::from(dist[j]))
                .map(|j| (j, (ways.at[j].0, ways.at[j].1)));
            break;
        }
        if k != usize::from(avoid) && open(p, z, (a.0, a.1), a.2) {
            to = Some((k, (a.0, a.1)));
            break;
        }
    }
    // On a stair, between heights: the best place near, of any height.
    let to = to.or_else(|| {
        cand[..n]
            .iter()
            .find(|&&(_, k, _)| k != usize::from(avoid))
            .or(cand[..n].first())
            .map(|&(_, k, _)| (k, (ways.at[k].0, ways.at[k].1)))
    });
    s.fig[i].mind.heading = to.map_or(u16::MAX, |(k, _)| k as u16);
    to.map(|(_, q)| q)
}

/// A bot fired: a single shot lets go of the trigger, and a burst of
/// an automatic weapon ends after its shots.
pub fn fired(s: &mut State, i: usize) {
    let w = weapons::get(s.fig[i].weapon());
    let f = &mut s.fig[i];
    f.mind.burst = f.mind.burst.saturating_sub(1);
    if !w.automatic || f.mind.burst == 0 {
        f.trigger = false;
    }
}

/// A bot was harmed by the ring: it thinks again soon, to get out of it.
pub fn hurt_by_storm(s: &mut State, i: usize) {
    let now = s.t;
    if s.fig[i].bot && s.fig[i].alive {
        let f = &mut s.fig[i];
        f.mind.think_at = f.mind.think_at.min(now + 120);
    }
}

/// How near the line from a bot to its foe one of its own team may stand
/// before it holds its fire: a body's width and what its shots stray.
const FRIEND_ROOM: i32 = 7 * M / 10;

/// Whether no figure of bot `i`'s own team (but `j`) stands near the
/// line from its eye to `to`, nearer than that: a body's width and what
/// shots stray ([`FRIEND_ROOM`]).
fn no_mate_near(s: &State, i: usize, j: usize, eye: V, to: P) -> bool {
    let now = s.t;
    let (x0, y0) = (eye.0, eye.1);
    let (x1, y1) = (i64::from(to.0), i64::from(to.1));
    let (dx, dy) = (x1 - x0, y1 - y0);
    let long = dx * dx + dy * dy;
    let room = i64::from(FRIEND_ROOM);
    !(0..SLOTS).any(|k| {
        let g = &s.fig[k];
        if k == i || k == j || !g.present || !g.alive || s.foes(i, k) {
            return false;
        }
        let q = g.pos(now);
        let (qx, qy) = (i64::from(q.0) - x0, i64::from(q.1) - y0);
        let along = qx * dx + qy * dy;
        if along <= 0 || along >= long {
            return false;
        }
        // Its distance from the line, squared, times the line's length
        // squared.
        let cross = i128::from(qx * dy - qy * dx);
        cross * cross < i128::from(room * room) * i128::from(long)
    })
}

/// One look in how many, by the room's level of bots, a bot that has
/// seen a foe but not yet taken its aim tries a shot all the same.
const SNAP: [u32; 3] = [8, 5, 4];

/// No figure: for [`no_mate_near`] when there is no foe to leave out.
const NOBODY_SLOT: usize = SLOTS;

/// The grenade a bot at `p` with a foe just lost from sight throws, if
/// any: smoke when it is badly hurt and the foe not too near; else, a
/// moment after, a blinding one at a foe not too near or far, one time
/// in two (or the one already in hand); else a bursting one where the
/// foe hides.
fn nade_for(s: &mut State, i: usize, p: P) -> Option<u8> {
    let f = s.fig[i];
    let since = s.t - f.mind.lead_t;
    let far = dist2(p, f.mind.lead);
    let m = |k: i32| i64::from(k * M).pow(2);
    let has = |k: u8| f.nades[usize::from(k)] > 0;
    let held = f.nade_in_hand();
    let fits = |k: u8| match k {
        nade::SMOKE => f.hp < 45 && since < 1_500 && far > m(4),
        nade::FLASH => (250..1_500).contains(&since) && far > m(6) && far < m(20),
        _ => (300..2_000).contains(&since) && far > m(5) && far < m(28),
    };
    if let Some(k) = held.filter(|&k| fits(k)) {
        return Some(k);
    }
    if has(nade::SMOKE) && fits(nade::SMOKE) {
        return Some(nade::SMOKE);
    }
    if has(nade::FLASH) && fits(nade::FLASH) && s.below(2) == 0 {
        return Some(nade::FLASH);
    }
    (has(nade::HE) && fits(nade::HE)).then_some(nade::HE)
}

/// A bot that has just lost sight of a foe may fire a few rounds where
/// it was, as players do on the chance that it is still there or behind
/// what a shot goes through: when the foe was seen a moment ago, not too
/// near or far, the weapon in hand has rounds to spare, and a shot from
/// here would get that far. It stands to fire. Whether it did.
fn spray(s: &mut State, i: usize, body: Body) -> bool {
    let now = s.t;
    let f = s.fig[i];
    let w = weapons::get(f.weapon());
    let slot = usize::from(f.hand.min(1));
    let since = now - f.mind.lead_t;
    if f.mind.lead_t <= 0
        || !(120..800).contains(&since)
        || f.hand >= 2
        || w.magazine == 0
        || u32::from(f.mag[slot]) * 3 < u32::from(w.magazine)
        || f.reload_end != i64::MAX
        || s.below(2) != 0
    {
        return false;
    }
    let eye = shot::eye_of(&shot::shown(&s.ground(), &body));
    let lead = f.mind.lead;
    let to = (
        i64::from(lead.0),
        i64::from(lead.1),
        i64::from(body.z) + shot::EYE - M as i64 / 2,
    );
    let (dx, dy) = (to.0 - eye.0, to.1 - eye.1);
    let flat = isqrt(dx * dx + dy * dy);
    if flat < i64::from(3 * M) || flat > i64::from(25 * M).min(i64::from(w.reach)) {
        return false;
    }
    let yaw = trig::yaw_of(dx, dy);
    let pitch = trig::pitch_of(flat, to.2 - eye.2);
    let d = trig::dir(yaw, pitch);
    // Only whether it gets that far counts: the ray goes no further.
    let ground = s.ground();
    let long = isqrt(flat * flat + (to.2 - eye.2).pow(2)) + i64::from(M);
    let crossed = shot::crossings(&ground, eye, d, long.min(i64::from(w.reach)));
    let (wall, _, _) = shot::pierced(&crossed, w.pierce);
    // Not through one of its own team (granskning 0063, fynd 4).
    if wall.units() < flat - i64::from(M / 2) || !no_mate_near(s, i, NOBODY_SLOT, eye, lead) {
        return false;
    }
    let f = &mut s.fig[i];
    f.yaw = yaw;
    f.pitch = pitch;
    f.trigger = true;
    f.mind.burst = if w.automatic { 2 + (now % 3) as u8 } else { 1 };
    f.mind.think_at = now + 250;
    if f.moving {
        let (dir, duck) = (f.dir, f.duck);
        s.moved(i, now, (dir, false, false, duck), false, false);
    }
    true
}

/// A bot was hit by `by`: it turns to where the shot came from.
pub fn hurt(s: &mut State, i: usize, by: usize) {
    let now = s.t;
    if !s.fig[i].bot || !s.fig[i].alive {
        return;
    }
    let q = s.fig[by].pos(now);
    let p = s.fig[i].pos(now);
    let f = &mut s.fig[i];
    f.mind.lead = q;
    f.mind.lead_t = now;
    f.yaw = trig::yaw_of(
        i64::from(q.0) - i64::from(p.0),
        i64::from(q.1) - i64::from(p.1),
    );
    f.mind.think_at = f.mind.think_at.min(now + 120);
}

/// The middle of a barricade built across the way figure `i` goes, near
/// before it, if there is one, and whether it is on its own team's half
/// (one its team built) (Arena 22): the bots' ways go where barricades
/// may stand, as none stands when a round begins.
fn barricade_ahead(s: &State, i: usize, body: &Body) -> Option<(V, bool)> {
    let f = &s.fig[i];
    let map = s.the_map();
    let ahead = crate::step_of(f.dir, 16 * M / 10);
    let at = (body.p.0 + ahead.0, body.p.1 + ahead.1);
    map.break_ids()
        .filter(|&(b, k)| {
            map.solids[k].look == crate::maps::look::BARRICADE && s.gone & 1 << b == 0
        })
        .map(|(_, k)| map.solids[k])
        .find(|w| {
            let near =
                |q: P, r: i32| q.0 > w.x0 - r && q.0 < w.x1 + r && q.1 > w.y0 - r && q.1 < w.y1 + r;
            body.z < w.z1 && body.z + body.height() > w.z0 && (near(at, M) || near(body.p, M / 2))
        })
        .map(|w| {
            let half = u8::from(w.x0 + w.x1 > 0);
            (
                (
                    i64::from((w.x0 + w.x1) / 2),
                    i64::from((w.y0 + w.y1) / 2),
                    i64::from((w.z0 + w.z1) / 2),
                ),
                half == s.side(f.team),
            )
        })
}
