//! `vy-dev import --moves`: the clips of one figure laid on another whose
//! joints have the same names. A figure from a picture service comes with a
//! skeleton and perhaps a step or two; this gives it every movement a
//! finished figure has.
//!
//! What is lent is how each joint is turned from rest, in the ways of the
//! room. A joint's own ways may lie differently in the two, and an arm or a
//! leg may point another way at rest: both are made up for, and each key
//! stays a key, so nothing is sampled anew. The hips go as far as the legs
//! are long. All else keeps its own length.

use anyhow::{anyhow, bail, Result};
use vy_sdk::asset::{Asset, Clip, Path};

use super::{index16, too_large, Writer};

type V3 = [f64; 3];
type Quat = [f64; 4];

/// The limbs, and the joint each points to. The back, the neck and the head
/// stand upright in every figure at rest.
pub(super) const LIMBS: [(&str, &str); 8] = [
    ("LeftArm", "LeftForeArm"),
    ("LeftForeArm", "LeftHand"),
    ("RightArm", "RightForeArm"),
    ("RightForeArm", "RightHand"),
    ("LeftUpLeg", "LeftLeg"),
    ("LeftLeg", "LeftFoot"),
    ("RightUpLeg", "RightLeg"),
    ("RightLeg", "RightFoot"),
];

fn mul(a: Quat, b: Quat) -> Quat {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn back([x, y, z, w]: Quat) -> Quat {
    [-x, -y, -z, w]
}

fn unit<const N: usize>(v: [f64; N]) -> [f64; N] {
    let long = v.iter().map(|v| v * v).sum::<f64>().sqrt();
    v.map(|v| v / long.max(1.0e-12))
}

fn turned(q: Quat, [x, y, z]: V3) -> V3 {
    let [x, y, z, _] = mul(mul(q, [x, y, z, 0.0]), back(q));
    [x, y, z]
}

fn less(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn long(v: V3) -> f64 {
    v.iter().map(|v| v * v).sum::<f64>().sqrt()
}

/// The shortest turn that brings the way `a` to the way `b`.
fn swing(a: V3, b: V3) -> Quat {
    let (a, b) = (unit(a), unit(b));
    let along = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if along < -0.9999 {
        // Right round, about anything across it.
        let across = if a[0].abs() < 0.9 {
            [0.0, -a[2], a[1]]
        } else {
            [a[2], 0.0, -a[0]]
        };
        let [x, y, z] = unit(across);
        return [x, y, z, 0.0];
    }
    unit([
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
        1.0 + along,
    ])
}

/// A skeleton at rest, in the room.
struct Rest<'a> {
    names: Vec<&'a str>,
    up: Vec<Option<usize>>,
    at: Vec<V3>,
    turn: Vec<Quat>,
    size: Vec<V3>,
}

impl<'a> Rest<'a> {
    fn of(asset: &Asset<'a>) -> Self {
        let mut r = Rest {
            names: Vec::new(),
            up: Vec::new(),
            at: Vec::new(),
            turn: Vec::new(),
            size: Vec::new(),
        };
        for n in &asset.nodes {
            let (t, q, s) = (
                n.rest.t.map(f64::from),
                unit(n.rest.r.map(f64::from)),
                n.rest.s.map(f64::from),
            );
            // A parent stands before its children (`vy_sdk::asset`).
            let up = n.parent.map(usize::from);
            let (at, turn, size) = match up {
                None => (t, q, s),
                Some(p) => (
                    r.place(p, t),
                    mul(r.turn[p], q),
                    core::array::from_fn(|i| r.size[p][i] * s[i]),
                ),
            };
            r.names.push(n.name);
            r.up.push(up);
            r.at.push(at);
            r.turn.push(turn);
            r.size.push(size);
        }
        r
    }

    /// Where `t` in the ways of joint `p` is.
    fn place(&self, p: usize, t: V3) -> V3 {
        let v = turned(
            self.turn[p],
            core::array::from_fn(|i| t[i] * self.size[p][i]),
        );
        core::array::from_fn(|i| self.at[p][i] + v[i])
    }

    fn joint(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| *n == name)
    }

    /// The name of the joint that joint `k` hangs from.
    fn over(&self, k: usize) -> &'a str {
        self.up[k].map_or("nothing", |p| self.names[p])
    }

    /// How long a leg is, or how high the hips are where there is none.
    fn leg(&self) -> Option<f64> {
        let at = |name| self.joint(name).map(|k| self.at[k]);
        match (at("LeftUpLeg"), at("LeftLeg"), at("LeftFoot")) {
            (Some(hip), Some(knee), Some(foot)) => {
                Some(long(less(hip, knee)) + long(less(knee, foot)))
            }
            _ => at("Hips").map(|h| h[1]),
        }
    }
}

/// The bytes a clip takes in an asset.
fn bytes_of(c: &Clip) -> usize {
    let channel = |path: Path, keys: usize| {
        let width = if path == Path::Rotation { 4 } else { 3 };
        8 + 4 * keys * (1 + width)
    };
    let all = c.channels.iter().map(|c| channel(c.path, c.keys()));
    8 + c.name.len() + all.sum::<usize>()
}

/// The asset `figure` with the clips of `lender` besides its own; one of the
/// same name comes in the place of its own. With `only`, those and no other.
/// Also how many it has then, and what was left out.
pub(super) fn wears(
    figure: &[u8],
    lender: &[u8],
    only: Option<&[&str]>,
) -> Result<(Vec<u8>, usize, Vec<String>)> {
    let read = |bytes, what: &str| {
        Asset::parse(bytes).map_err(|e| anyhow!("{what} is not an asset of vy-dev import: {}", e.0))
    };
    let own = Asset::parse(figure).map_err(|e| anyhow!("the figure: {}", e.0))?;
    let from = read(lender, "what --moves names")?;
    if let Some(none) = only.and_then(|o| o.iter().find(|n| from.clip(n).is_none())) {
        let has: Vec<&str> = from.clips.iter().map(|c| c.name).collect();
        bail!("--clips {none}: what --moves names has {}", has.join(", "));
    }
    let lent: Vec<&Clip> = from
        .clips
        .iter()
        .filter(|c| only.is_none_or(|o| o.contains(&c.name)))
        .collect();
    if lent.is_empty() {
        bail!("what --moves names has no clips");
    }
    let (a, b) = (Rest::of(&from), Rest::of(&own));
    let goes_as_far = match (a.leg(), b.leg()) {
        (Some(a), Some(b)) if a > 1.0e-6 => b / a,
        _ => 1.0,
    };
    // The turn that makes up for how limb `k` of the figure lies at rest, in
    // the clip `c`: none where nothing turns it.
    let lies = |c: &Clip, k: usize| -> Quat {
        let turns = |ch: &vy_sdk::asset::Channel| {
            ch.path == Path::Rotation && a.names[usize::from(ch.node)] == b.names[k]
        };
        let far = LIMBS
            .iter()
            .find(|l| l.0 == b.names[k] && c.channels.iter().any(turns))
            .map(|l| l.1);
        let way = |r: &Rest| {
            let (at, to) = (r.joint(b.names[k])?, r.joint(far?)?);
            Some(less(r.at[to], r.at[at]))
        };
        match (way(&b), way(&a)) {
            (Some(own), Some(from)) => swing(own, from),
            _ => [0.0, 0.0, 0.0, 1.0],
        }
    };

    // All but the clips stays as it is; they are last in the file.
    let clips: usize = own.clips.iter().map(bytes_of).sum();
    let mut w = Writer(figure[..figure.len() - clips].to_vec());
    let mut notes = Vec::new();
    let mut many = 0;
    let mut at = figure.len() - clips;
    for c in &own.clips {
        let long = bytes_of(c);
        if lent.iter().all(|l| l.name != c.name) {
            w.0.extend_from_slice(&figure[at..at + long]);
            many += 1;
        }
        at += long;
    }
    let (mut lacks, mut drops): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    for c in lent {
        w.name(c.name)?;
        w.f32(c.duration);
        let count_at = w.0.len();
        w.u16(0);
        let mut channels = 0u16;
        for ch in &c.channels {
            let k = usize::from(ch.node);
            let name = a.names[k];
            let Some(to) = b.joint(name) else {
                if !lacks.contains(&name) {
                    lacks.push(name);
                }
                continue;
            };
            let (over, under) = (a.up[k], b.up[to]);
            let moved = |p: usize| {
                from.clips
                    .iter()
                    .any(|c| c.channels.iter().any(|c| usize::from(c.node) == p))
            };
            // What stands still over the hips may be called anything.
            if a.over(k) != b.over(to) && over.is_some_and(moved) {
                bail!(
                    "the joint {name} hangs from {} here, and from {} in what --moves names",
                    b.over(to),
                    a.over(k)
                );
            }
            let turn_of =
                |r: &Rest, p: Option<usize>| p.map_or([0.0, 0.0, 0.0, 1.0], |p| r.turn[p]);
            let keys = (0..ch.keys()).map(|i| ch.key(i));
            let vals: Vec<f64> = match ch.path {
                Path::Rotation => {
                    let lies_over = under.map_or([0.0, 0.0, 0.0, 1.0], |p| lies(c, p));
                    let before = mul(
                        back(turn_of(&b, under)),
                        mul(back(lies_over), turn_of(&a, over)),
                    );
                    let after = mul(back(a.turn[k]), mul(lies(c, to), b.turn[to]));
                    keys.flat_map(|(_, v)| unit(mul(before, mul(unit(v.map(f64::from)), after))))
                        .collect()
                }
                // Only what the whole body hangs from goes anywhere: the
                // others are as far apart as they are in this figure.
                Path::Translation if !over.is_some_and(moved) => keys
                    .flat_map(|(_, [x, y, z, _])| {
                        let v = [x, y, z].map(f64::from);
                        let there = over.map_or(v, |p| a.place(p, v));
                        let goes = less(there, a.at[k]);
                        let there: V3 =
                            core::array::from_fn(|i| b.at[to][i] + goes_as_far * goes[i]);
                        match under {
                            None => there,
                            Some(p) => {
                                let v = turned(back(b.turn[p]), less(there, b.at[p]));
                                core::array::from_fn(|i| v[i] / b.size[p][i])
                            }
                        }
                    })
                    .collect(),
                _ => {
                    // Said only when something is lost: most keys here say
                    // what the joint is at rest.
                    let rest = &from.nodes[k].rest;
                    let still = if ch.path == Path::Scale {
                        rest.s
                    } else {
                        rest.t
                    };
                    let mut moves = keys.flat_map(|(_, v)| (0..3).map(move |i| (i, v[i])));
                    if moves.any(|(i, v)| (v - still[i]).abs() > 0.02) && !drops.contains(&name) {
                        drops.push(name);
                    }
                    continue;
                }
            };
            w.u16(index16(to, "nodes")?);
            w.u8(match ch.path {
                Path::Translation => 0,
                Path::Rotation => 1,
                Path::Scale => 2,
            });
            w.u8(u8::from(ch.step));
            w.u32(ch.keys() as u32);
            for i in 0..ch.keys() {
                w.f32(ch.key(i).0);
            }
            for v in vals {
                w.f32(v as f32);
            }
            channels += 1;
            too_large(w.0.len())?;
        }
        if channels == 0 {
            bail!(
                "no joint of the figure has the name of one that {} moves",
                c.name
            );
        }
        w.0[count_at..count_at + 2].copy_from_slice(&channels.to_le_bytes());
        many += 1;
    }
    if !lacks.is_empty() {
        notes.push(format!(
            "the figure has no joint {}: what moves there was left out",
            lacks.join(", ")
        ));
    }
    if !drops.is_empty() {
        notes.push(format!(
            "only the hips go anywhere, and nothing grows: that {} did so was left out",
            drops.join(", ")
        ));
    }
    // How many clips it has is the last of the five counts (`VYT1`).
    w.0[12..14].copy_from_slice(&index16(many, "clips")?.to_le_bytes());
    Asset::parse(&w.0).map_err(|e| anyhow!("the asset made does not read back: {}", e.0))?;
    Ok((w.0, many, notes))
}
