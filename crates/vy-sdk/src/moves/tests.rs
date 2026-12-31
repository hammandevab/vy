//! Held to a real figure: the hero of `modules/kullen`.

use std::vec::Vec;

use super::*;
use crate::ResourceId;
use vy_rules::fight::{Ask, Blow, GUARDS, HEAVY, HEWS, LEAPS as LEAP, ROLLS, RUSHES};

const DT: f32 = 1.0 / 60.0;
const STEPS: Steps = Steps {
    walk: [1.483, 1.2],
    run: [4.152, 0.733],
    rush: [4.529, 0.6],
};

fn hero() -> &'static [u8] {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../modules/kullen/res/hjalte.vyt"
    );
    std::vec::Vec::leak(std::fs::read(path).expect("the hero of modules/kullen"))
}

/// One who fights on flat ground, and is drawn.
struct Play {
    fig: Figure<'static>,
    moves: Moves,
    f: Fighter,
    b: Stands,
    vy: f32,
    time: f32,
}

impl Play {
    fn new() -> Self {
        let fig = Figure::new(hero(), ResourceId(1)).expect("it can be read");
        let moves = Moves::new(fig.asset(), &Clips::SWORD, STEPS).expect("the usual names");
        Play {
            fig,
            moves,
            f: Fighter::new(),
            b: Stands::default(),
            vy: 0.0,
            time: 0.0,
        }
    }

    fn step(&mut self, ask: &Ask) {
        let footed = self.b.y == 0.0;
        let out = self.f.step(&Arms::SWORD, ask, footed, DT);
        if out.leap {
            self.vy = LEAPS;
        }
        for k in 0..2 {
            self.b.at[k] += DT * out.go[k];
        }
        self.b.y = (self.b.y + DT * self.vy).max(0.0);
        self.vy = if self.b.y > 0.0 {
            self.vy - 15.0 * DT
        } else {
            0.0
        };
        self.time += DT;
        self.moves
            .frame(
                &mut self.fig,
                (&self.f, &Arms::SWORD),
                &self.b,
                &|_| 0.0,
                (self.time, DT),
            )
            .expect("every clip is there");
    }

    fn at(&self, name: &str) -> V3 {
        self.fig.point(name, [0.0; 3])
    }
}

#[test]
fn a_blow_is_where_its_clip_bites_when_the_rules_say_so() {
    for (n, cut) in Clips::SWORD.quick.iter().enumerate() {
        let s = Arms::SWORD.swing(n);
        let at = |t: f32| Now::of(cut, t, (s.bite, s.long), false).at(&cut.at);
        assert!((at(s.bite) - cut.at[2]).abs() < 1.0e-3, "{}", cut.clip);
        assert!((at(s.long) - cut.at[4]).abs() < 1.0e-3, "{}", cut.clip);
        // It never goes back in its clip, and is at its fastest near the bite.
        let all: Vec<f32> = (0..=200).map(|k| at(s.long * k as f32 / 200.0)).collect();
        assert!(
            all.windows(2).all(|w| w[1] >= w[0] - 1.0e-4),
            "{}",
            cut.clip
        );
    }
}

#[test]
fn the_feet_stay_while_the_weight_goes_over_them() {
    let p = Play::new();
    let asset = p.fig.asset();
    let cut = &Clips::SWORD.quick[0];
    let mut pose = p.fig.clip(cut.clip, cut.at[2], None).unwrap();
    let ankles = |pose: &Pose| p.moves.legs.legs.map(|l| l.points(asset, pose)[2]);
    let had = ankles(&pose);
    let hips = |pose: &Pose| p.moves.legs.legs[0].points(asset, pose)[0];
    let was = hips(&pose);
    let now = Now::of(cut, 0.15, (0.15, 0.4), false);
    planted(&mut pose, asset, &p.moves.legs, |pose| {
        bears(pose, asset, cut, &now, 1.0, 1.0);
    });
    assert!(crate::space::length(sub(hips(&pose), was)) > 0.05);
    for (a, b) in had.into_iter().zip(ankles(&pose)) {
        assert!(crate::space::length(sub(a, b)) < 0.03, "{a:?} {b:?}");
    }
}

/// All that one can do, one thing after the other: no joint is nowhere, the
/// head never leaps, and what is held is never far down in the ground.
#[test]
fn nothing_snaps_between_one_thing_and_the_next() {
    let mut p = Play::new();
    let go = [0.0, 1.0];
    let ask = |go: V2, press: u8, hold: u8| Ask {
        go,
        press,
        hold,
        aim: None,
    };
    let still = [0.0; 2];
    // What is asked at first, and then for how many frames.
    let all = [
        (ask(still, 0, 0), 30),
        (ask(go, 0, 0), 50),
        (ask(go, 0, RUSHES), 50),
        (ask(go, ROLLS, 0), 40),
        (ask(still, HEWS, 0), 14),
        (ask(still, HEWS, 0), 16),
        (ask(still, HEWS, 0), 60),
        (ask(still, 0, HEAVY), 60),
        (ask(still, 0, 0), 60),
        (ask(still, 0, GUARDS), 40),
        (ask(go, LEAP, 0), 20),
        (ask(go, HEWS, 0), 70),
        (ask(still, 0, 0), 150),
    ];
    let (mut head, mut feet) = (None::<V3>, [0u32; 2]);
    let mut seen = Vec::new();
    for (first, frames) in all {
        for k in 0..frames {
            p.step(&Ask {
                press: if k == 0 { first.press } else { 0 },
                ..first
            });
            if !seen.contains(&p.f.does) {
                seen.push(p.f.does);
            }
            if let Some(foot) = p.moves.fell() {
                feet[foot] += 1;
            }
            let at = p.at("Head");
            assert!(at.iter().all(|v| v.is_finite()), "{:?}", p.f);
            let own = [at[0] - p.b.at[0], at[1], at[2] - p.b.at[1]];
            if let Some(was) = head {
                let far = crate::space::length(sub(own, was));
                // Down on them it goes all at once.
                let most = if p.f.does == Does::Slams { 0.6 } else { 0.42 };
                assert!(far < most, "{far} in {:?} at {}", p.f.does, p.f.t);
            }
            head = Some(own);
            for name in ["LeftFoot", "RightFoot", "RightHand"] {
                assert!(p.at(name)[1] > -0.05, "{name} {:?} {}", p.f.does, p.f.t);
            }
        }
    }
    assert!(
        feet[0] > 2 && feet[1] > 2 && feet[0].abs_diff(feet[1]) < 3,
        "{feet:?}"
    );
    for does in [
        Does::Hews,
        Does::Holds,
        Does::Heavy,
        Does::Guards,
        Does::Rolls,
        Does::Dives,
        Does::Slams,
    ] {
        assert!(seen.contains(&does), "{does:?}");
    }
}

#[test]
fn one_who_is_hit_goes_the_way_of_the_blow_and_comes_back() {
    let mut p = Play::new();
    for _ in 0..30 {
        p.step(&Ask::default());
    }
    let stood = p.at("Head");
    let blow = Blow {
        from: [0.0, 2.0],
        harm: 10.0,
        parry: true,
        void: false,
    };
    p.f.takes(p.b.at, &blow);
    let mut most = 0.0f32;
    for _ in 0..8 {
        p.step(&Ask::default());
        most = most.min(p.at("Head")[2] - p.b.at[1] - stood[2]);
    }
    assert!(most < -0.08, "{most}");
    for _ in 0..90 {
        p.step(&Ask::default());
    }
    let back = sub(p.at("Head"), stood);
    assert!((back[2] - p.b.at[1]).abs() < 0.05, "{back:?}");
}

/// Now and then he blinks, quickly, and sees the rest of the time; and the
/// eyes of one who lies are shut.
#[test]
fn he_blinks_now_and_then() {
    let shut: Vec<f32> = (0..60 * 60).map(|k| blink(k as f32 * DT)).collect();
    let part = shut.iter().filter(|v| **v > 0.0).count() as f32 / shut.len() as f32;
    assert!(
        (0.02..0.12).contains(&part),
        "his eyes are shut {part} of the time"
    );
    assert!(shut.iter().any(|v| *v > 0.95), "he shuts them all the way");

    let lids = |p: &Play| {
        let n = p.fig.asset().node("lock").expect("a joint for the lids");
        let z = p.fig.asset().nodes[n].name;
        let (o, a) = (p.fig.point(z, [0.0; 3]), p.fig.point(z, [0.0, 0.0, 1.0]));
        let head = |v: V3| p.fig.point("Head", v);
        let up = sub(head([0.0, 1.0, 0.0]), head([0.0; 3]));
        crate::space::dot(sub(a, o), up)
    };
    let mut p = Play::new();
    p.step(&Ask::default());
    let sees = lids(&p);
    for _ in 0..80 {
        p.step(&Ask::default());
        assert!(lids(&p) < sees + 0.02, "they never turn up into his brow");
    }
    let least = (0..20).fold(1.0f32, |m, _| {
        p.step(&Ask::default());
        m.min(lids(&p))
    });
    assert!(least < sees - 0.3, "they come down: {least} from {sees}");
}
